//! Sound (Phase 3.5): mixed on the sound device's own thread (`Mixer`), so it
//! goes on while the game loads a screen.
//!
//! - Music: AVAudioPlayer gets MP3 data; it is decoded once (symphonia) and
//!   mixed with its volume and loop count. A movie's sound (movie.rs) is
//!   mixed the same way. Neither needs the main thread.
//! - Sound effects: the game opens a RemoteIO AudioUnit and mixes its own
//!   PCM in a render callback. That is guest code, so only for the main
//!   thread: it keeps 70 to 140 ms of effects ahead (`pump`). A screen that
//!   loads takes longer than that; the store running `LOW` is then filled
//!   from inside the load, at the game's next OS call (`relief`, from
//!   main.rs `rc_import`) or while a worker thread does the long part
//!   (`keep_fed`). An iPhone calls it from another thread at any moment, so
//!   the game is ready for that; it only reads the playing effects' samples.
//!
//! The output is 44.1 kHz stereo i16; other rates are resampled (linear).
//! `--mute` keeps everything running but sends silence; `--volume=N` (0..100)
//! scales the final mix (sound effects, music and movie sound alike).
//!
//! RE4_AUDIOLOG=1: a line each time the effects ran out (with how long, and
//! the game's frame), and the music's and effects' totals at the end.

use symphonia::core::io::MediaSourceStream;

use crate::objc::{self, Msg, NativeImp, Obj};
use crate::os::arg;
use crate::{Cpu, Host};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::{Arc, Mutex};

const OUT_RATE: u32 = 44100;
/// Keep at least this many frames of effects ahead (~70 ms), at most twice as
/// many.
const TARGET: u32 = 3072;
/// Effects that ran out fade away, and back in, over this many frames
/// (1.5 ms): no click.
const FADE: f32 = 64.0;
/// Most frames asked of the game's render callback at once.
const CHUNK: u32 = 512;

/// The handle the game gets for the one RemoteIO unit.
const UNIT: u32 = 0xA0D1_0001;
const COMPONENT: u32 = 0xA0D1_0000;

/// Every C function `call` handles (for linking).
pub const NATIVE: &[&str] = &[
    "AudioComponentFindNext", "AudioComponentInstanceNew", "AudioComponentInstanceDispose", "AudioUnitInitialize",
    "AudioUnitUninitialize", "AudioUnitSetProperty", "AudioUnitGetProperty", "AudioOutputUnitStart",
    "AudioOutputUnitStop", "AudioSessionInitialize", "AudioSessionSetActive", "AudioSessionSetProperty",
    "AudioSessionGetProperty", "AudioSessionAddPropertyListener",
];

#[derive(Clone, Copy, Default, Debug)]
struct Format {
    rate: f64,
    format_id: u32,
    flags: u32,
    bytes_per_frame: u32,
    channels: u32,
    bits: u32,
}

struct Player {
    obj: u32,
    /// Interleaved i16.
    pcm: Vec<i16>,
    rate: u32,
    channels: u32,
    /// Position in source frames.
    pos: f64,
    playing: bool,
    volume: f32,
    /// -1 = forever.
    loops: i32,
    delegate: u32,
}

/// What the sound device's thread plays. The main thread only holds its lock
/// for a moment: it decodes and renders before it takes it.
struct Mixer {
    players: Vec<Player>,
    /// The game's effects not played yet, at the output's rate.
    effects: VecDeque<(i16, i16)>,
    /// The game's effects are on (`AudioOutputUnitStart`).
    running: bool,
    /// How much of the effects is heard (`FADE`), and their last sample.
    level: f32,
    last: (i16, i16),
    mute: bool,
    volume: u32,
    /// Music that ended: player object, delegate (`pump` tells the game).
    finished: Vec<(u32, u32)>,
    frames_out: u64,
    peak: i16,
    /// Frames the effects ran out for: now, and those `pump` hasn't logged.
    dry: u64,
    dried: Vec<u64>,
    /// (Kept: no memory is asked for in the device's thread.)
    mix: Vec<(i32, i32)>,
}

pub struct Audio {
    out: Option<crate::window::AudioOut>,
    failed: bool,
    mixer: Arc<Mutex<Mixer>>,
    unit_format: Format,
    /// Formats the game set on the input / output scope (touchHLE's rules:
    /// input set -> 1 buffer at its rate; only output set -> 2 buffers with
    /// the same data, at the hardware rate, as Capcom's RE engine expects).
    input_format: Option<Format>,
    output_format: Option<Format>,
    callback: u32,
    refcon: u32,
    /// Guest buffers for the callback: AudioBufferList, data, flags, timestamp.
    bufs: Option<(u32, u32, u32, u32)>,
    sample_time: f64,
    phase: f64,
    /// Frames the effects ran out for, and how many times.
    dry: (u64, u64),
    pub log: Vec<String>,
}

/// Few effects are left (`TARGET`): the main thread is busy with something.
static LOW: AtomicBool = AtomicBool::new(false);
/// The game's callback is running (it makes OS calls too).
static FEEDING: AtomicBool = AtomicBool::new(false);
/// The game's CPU, for `keep_fed` (its callers don't have it).
static CPU: AtomicPtr<Cpu> = AtomicPtr::new(std::ptr::null_mut());

impl Mixer {
    /// Fills `out` (interleaved stereo) with what is heard next.
    fn fill(&mut self, out: &mut [i16]) {
        let n = out.len() / 2;
        let mut mix = std::mem::take(&mut self.mix);
        mix.clear();
        mix.resize(n, (0, 0));
        for m in mix.iter_mut() {
            match self.effects.pop_front() {
                Some(s) => {
                    self.level = (self.level + 1.0 / FADE).min(1.0);
                    self.last = s;
                    if self.dry > 0 {
                        self.dried.push(std::mem::take(&mut self.dry));
                    }
                }
                None => {
                    self.level = (self.level - 1.0 / FADE).max(0.0);
                    // (Not before the first ones.)
                    self.dry += (self.running && (self.level > 0.0 || self.dry > 0)) as u64;
                }
            }
            m.0 = (self.last.0 as f32 * self.level) as i32;
            m.1 = (self.last.1 as f32 * self.level) as i32;
        }
        if self.running && self.effects.len() < TARGET as usize {
            LOW.store(true, Ordering::Relaxed);
        }
        for p in self.players.iter_mut().filter(|p| p.playing) {
            let ch = p.channels.max(1) as usize;
            let frames = p.pcm.len() / ch;
            let step = p.rate as f64 / OUT_RATE as f64;
            let vol = p.volume.clamp(0.0, 1.0);
            for m in mix.iter_mut() {
                if p.pos as usize >= frames {
                    if p.loops != 0 && frames > 0 {
                        p.loops -= (p.loops > 0) as i32;
                        p.pos = 0.0;
                    } else {
                        p.playing = false;
                        p.pos = 0.0;
                        self.finished.push((p.obj, p.delegate));
                        break;
                    }
                }
                let i = p.pos as usize * ch;
                let (l, r) = (p.pcm[i], p.pcm[i + ch - 1]);
                m.0 += (l as f32 * vol) as i32;
                m.1 += (r as f32 * vol) as i32;
                p.pos += step;
            }
        }
        let gain = master_gain(self.volume);
        for (o, &(l, r)) in out.chunks_exact_mut(2).zip(&mix) {
            // Master volume before the clamp (a quieter mix clips less); the
            // peak is measured after it, before --mute.
            let v = [l, r].map(|s| apply_gain(s, gain).clamp(-32768, 32767) as i16);
            self.peak = self.peak.max(v[0].saturating_abs()).max(v[1].saturating_abs());
            o.copy_from_slice(if self.mute { &[0, 0] } else { &v });
        }
        self.frames_out += n as u64;
        self.mix = mix;
    }
}

impl Audio {
    pub fn new() -> Audio {
        let mixer = Mixer {
            players: Vec::new(),
            effects: VecDeque::with_capacity(4 * TARGET as usize),
            running: false,
            level: 0.0,
            last: (0, 0),
            mute: false,
            volume: 100,
            finished: Vec::new(),
            frames_out: 0,
            peak: 0,
            dry: 0,
            dried: Vec::new(),
            mix: Vec::new(),
        };
        Audio {
            out: None,
            failed: false,
            mixer: Arc::new(Mutex::new(mixer)),
            unit_format: Format { rate: 44100.0, format_id: 0x6C70636D, flags: 0xC, bytes_per_frame: 4, channels: 2, bits: 16 },
            input_format: None,
            output_format: None,
            callback: 0,
            refcon: 0,
            bufs: None,
            sample_time: 0.0,
            phase: 0.0,
            dry: (0, 0),
            log: Vec::new(),
        }
    }

    fn mixer(&self) -> std::sync::MutexGuard<'_, Mixer> {
        self.mixer.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_mute(&self, mute: bool) {
        self.mixer().mute = mute;
    }

    /// Master volume 0..=100 (`--volume=N`); 100 = the mix unchanged.
    pub fn set_volume(&self, volume: u32) {
        self.mixer().volume = volume;
    }

    /// The end of the game: no more sound.
    pub fn stop(&mut self) {
        self.out = None;
    }

    /// The end-of-run line.
    pub fn summary(&self) -> String {
        let m = self.mixer();
        let ms = |n: u64| n as f64 * 1000.0 / OUT_RATE as f64;
        format!(
            "audio: {} frames out, volume {}, peak {}{}; the effects ran out {} times, {:.0} ms in all",
            m.frames_out,
            m.volume,
            m.peak,
            if m.mute { " (muted)" } else { "" },
            self.dry.0,
            ms(self.dry.1)
        )
    }
}

/// MP3 (or another symphonia format) to interleaved i16: (samples, rate, channels).
fn decode(data: Vec<u8>) -> Result<(Vec<i16>, u32, u32), String> {
    let mss = MediaSourceStream::new(Box::new(std::io::Cursor::new(data)), Default::default());
    let mut probed = symphonia::default::get_probe()
        .probe(&Default::default(), mss, Default::default(), Default::default())
        .map_err(|e| format!("probe: {e}"))?;
    let track = probed
        .tracks()
        .iter()
        .find(|t| t.codec_params.as_ref().and_then(|p| p.audio()).is_some())
        .ok_or("no audio track")?;
    let id = track.id;
    let params = track.codec_params.as_ref().unwrap().audio().unwrap().clone();
    let mut dec = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &Default::default())
        .map_err(|e| format!("decoder: {e}"))?;
    let (mut out, mut rate, mut channels) = (Vec::<i16>::new(), 0, 0);
    let mut tmp = Vec::<u8>::new();
    loop {
        let packet = match probed.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) | Err(symphonia::core::errors::Error::IoError(_)) => break,
            Err(e) => return Err(format!("read: {e}")),
        };
        if packet.track_id != id {
            continue;
        }
        let Ok(buf) = dec.decode(&packet) else { continue };
        rate = buf.spec().rate();
        channels = buf.spec().channels().count() as u32;
        tmp.clear();
        buf.copy_bytes_to_vec_interleaved_as::<i16>(&mut tmp);
        out.extend(tmp.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])));
    }
    if rate == 0 {
        return Err("no audio decoded".into());
    }
    Ok((out, rate, channels))
}

fn read_format(h: &Host, a: u32) -> Format {
    Format {
        rate: f64::from_bits(h.rd32(a) as u64 | (h.rd32(a + 4) as u64) << 32),
        format_id: h.rd32(a + 8),
        flags: h.rd32(a + 12),
        bytes_per_frame: h.rd32(a + 24),
        channels: h.rd32(a + 28),
        bits: h.rd32(a + 32),
    }
}

fn write_format(h: &Host, a: u32, f: &Format) {
    let r = f.rate.to_bits();
    for (k, v) in [r as u32, (r >> 32) as u32, f.format_id, f.flags, f.bytes_per_frame, 1, f.bytes_per_frame, f.channels, f.bits, 0]
        .iter()
        .enumerate()
    {
        h.wr32(a + 4 * k as u32, *v);
    }
}

/// Calls a guest function with 6 arguments (4 in registers, 2 on the stack).
fn call6(h: &Host, c: &mut Cpu, f: u32, a: [u32; 6]) -> u32 {
    let sp = c.r[13];
    c.r[13] = sp - 16;
    h.wr32(sp - 16, a[4]);
    h.wr32(sp - 12, a[5]);
    let r = crate::guest_call(c, f, &a[..4]);
    c.r[13] = sp;
    r
}

/// Asks the game's render callback for `n` frames, resampled to the output
/// rate.
fn render_game(h: &mut Host, c: &mut Cpu, n: u32) -> Vec<(i16, i16)> {
    let a = &h.audio;
    let f = a.input_format.or(a.output_format).unwrap_or(a.unit_format);
    let two = a.input_format.is_none() && a.output_format.is_some();
    let rate = if a.input_format.is_some() { f.rate } else { OUT_RATE as f64 };
    let ch = f.channels.clamp(1, 2);
    if h.audio.bufs.is_none() {
        // List with room for 2 buffers; data = 2 x CHUNK frames x 2 ch x i16.
        let list = crate::os::alloc_zeroed(h, 28);
        let data = crate::os::alloc_zeroed(h, CHUNK * 8);
        let flags = crate::os::alloc_zeroed(h, 4);
        let ts = crate::os::alloc_zeroed(h, 64);
        h.audio.bufs = Some((list, data, flags, ts));
    }
    let (list, data, flags, ts) = h.audio.bufs.unwrap();
    let ratio = rate.max(1.0) / OUT_RATE as f64;
    let want = ((n as f64) * ratio).ceil() as u32;
    let mut got: Vec<(i16, i16)> = Vec::with_capacity(want as usize);
    let mut left = want;
    while left > 0 {
        let k = left.min(CHUNK);
        let bytes = k * ch * 2;
        // Interleaved buffer(s); the second one (if any) is ignored afterwards.
        h.wr32(list, if two { 2 } else { 1 });
        h.wr32(list + 4, ch);
        h.wr32(list + 8, bytes);
        h.wr32(list + 12, data);
        h.wr32(list + 16, ch);
        h.wr32(list + 20, bytes);
        h.wr32(list + 24, data + CHUNK * 4);
        h.wr32(flags, 0);
        let st = h.audio.sample_time.to_bits();
        h.wr32(ts, st as u32);
        h.wr32(ts + 4, (st >> 32) as u32);
        h.wr32(ts + 56, 1); // kAudioTimeStampSampleTimeValid
        call6(h, c, h.audio.callback, [h.audio.refcon, flags, ts, 0, k, list]);
        if c.halt != 0 {
            return Vec::new();
        }
        for i in 0..k {
            let s = |j: u32| { let a = data + 2 * (i * ch + j); i16::from_le_bytes([h.rd8(a), h.rd8(a + 1)]) };
            got.push(if ch == 2 { (s(0), s(1)) } else { (s(0), s(0)) });
        }
        h.audio.sample_time += k as f64;
        left -= k;
    }
    // Resample to the output rate (linear).
    let a = &mut h.audio;
    let mut p = a.phase;
    let mut out = Vec::with_capacity(n as usize);
    while (p as usize) + 1 < got.len() {
        let i = p as usize;
        let t = (p - i as f64) as f32;
        let lerp = |x: i16, y: i16| (x as f32 + (y as f32 - x as f32) * t) as i16;
        out.push((lerp(got[i].0, got[i + 1].0), lerp(got[i].1, got[i + 1].1)));
        p += ratio;
    }
    a.phase = p - (got.len().saturating_sub(1)) as f64;
    if a.phase < 0.0 {
        a.phase = 0.0;
    }
    out
}

/// Fills the effects up when fewer than `under` are left.
fn feed(h: &mut Host, c: &mut Cpu, under: u32) {
    LOW.store(false, Ordering::Relaxed);
    let (running, have) = {
        let m = h.audio.mixer();
        (m.running, m.effects.len() as u32)
    };
    if !running || h.audio.callback == 0 || h.audio.out.is_none() || have >= under || c.halt != 0 {
        return;
    }
    if FEEDING.swap(true, Ordering::Relaxed) {
        return;
    }
    let mut left = TARGET * 2 - have;
    while left > 0 && c.halt == 0 {
        let more = render_game(h, c, left.min(CHUNK));
        if more.is_empty() {
            break;
        }
        left = left.saturating_sub(more.len() as u32);
        h.audio.mixer().effects.extend(more);
    }
    FEEDING.store(false, Ordering::Relaxed);
}

/// At each OS call of the game (main.rs `rc_import`): one flag to look at,
/// unless the effects are about to run out.
#[inline]
pub fn relief(c: &mut Cpu) {
    if LOW.load(Ordering::Relaxed) && !FEEDING.load(Ordering::Relaxed) {
        feed(crate::host(), c, TARGET);
    }
}

/// Before something long that only this thread can do (a texture's upload):
/// fills the effects up, whatever is left.
pub fn top_up() {
    let c = CPU.load(Ordering::Relaxed);
    if !c.is_null() {
        // SAFETY: the game's thread, in an OS call.
        feed(crate::host(), unsafe { &mut *c }, TARGET * 2 - CHUNK);
    }
}

/// Does `work` (long, no game code: decoding a picture or music) on another
/// thread; this one, the game's, keeps the effects going meanwhile.
pub fn keep_fed<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    let c = CPU.load(Ordering::Relaxed);
    if c.is_null() {
        return work();
    }
    let main = std::thread::current();
    std::thread::scope(|s| {
        let t = s.spawn(move || {
            let r = work();
            main.unpark();
            r
        });
        while !t.is_finished() {
            // SAFETY: the game's thread, stopped in an OS call.
            relief(unsafe { &mut *c });
            std::thread::park_timeout(std::time::Duration::from_millis(5));
        }
        t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))
    })
}

/// Opens the output and feeds it: called from the run loop on every pass.
pub fn pump(h: &mut Host, c: &mut Cpu) {
    if h.audio.out.is_none() && !h.audio.failed {
        let Some(g) = h.gfx.as_ref() else { return };
        let mixer = h.audio.mixer.clone();
        let fill = move |out: &mut [i16]| mixer.lock().unwrap_or_else(|e| e.into_inner()).fill(out);
        match g.window.open_audio(OUT_RATE as i32, 2, Box::new(fill)) {
            Ok(q) => h.audio.out = Some(q),
            Err(e) => {
                h.audio.failed = true;
                h.audio.log.push(format!("audio output: {e}"));
                return;
            }
        }
        CPU.store(c, Ordering::Relaxed);
    }
    if h.audio.out.is_none() {
        return;
    }
    feed(h, c, TARGET);
    let (finished, dried) = {
        let mut m = h.audio.mixer();
        (std::mem::take(&mut m.finished), std::mem::take(&mut m.dried))
    };
    for n in dried {
        h.audio.dry.0 += 1;
        h.audio.dry.1 += n;
        if std::env::var("RE4_AUDIOLOG").is_ok_and(|v| v == "1") {
            println!("audio f{}: the effects ran out for {:.0} ms", h.gfx.as_ref().map_or(0, |g| g.frames), n as f64 * 1000.0 / OUT_RATE as f64);
        }
    }
    for (obj, d) in finished {
        if d != 0 && c.halt == 0 && objc::responds(h, d, "audioPlayerDidFinishPlaying:successfully:") {
            objc::send(h, c, d, "audioPlayerDidFinishPlaying:successfully:", &[obj, 1]);
        }
    }
}

/// Fixed-point gain (1 << 16 = unity) for a 0..=100 volume: a squared
/// curve, so 50 is -12 dB (about half as loud to the ear), 25 is -24 dB.
pub fn master_gain(volume: u32) -> i64 {
    let v = volume.min(100) as i64;
    v * v * 65536 / 10000
}

/// One mixed sample times the gain; unity returns it unchanged.
pub fn apply_gain(s: i32, gain: i64) -> i32 {
    if gain == 65536 {
        return s;
    }
    ((s as i64 * gain) >> 16) as i32
}

/// `--volume=N`: 0..=100 (clamped); None for junk.
pub fn parse_volume(v: &str) -> Option<u32> {
    v.trim().parse::<i64>().ok().map(|n| n.clamp(0, 100) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_curve() {
        assert_eq!(master_gain(100), 65536);
        assert_eq!(master_gain(0), 0);
        assert_eq!(master_gain(50), 16384);
        assert_eq!(master_gain(500), 65536);
        for s in [-40000, -32768, -1, 0, 1, 12345, 32767, 50000] {
            assert_eq!(apply_gain(s, master_gain(100)), s);
            assert_eq!(apply_gain(s, master_gain(0)), 0);
        }
        assert_eq!(apply_gain(20000, master_gain(50)), 5000);
        assert_eq!(apply_gain(-20000, master_gain(50)), -5000);
    }

    /// A mixer with two seconds of music (a steady 1000) and `effects` frames
    /// of the game's own (a steady 500).
    fn mixer(effects: usize) -> Mixer {
        let audio = Audio::new();
        let Ok(m) = Arc::try_unwrap(audio.mixer) else { unreachable!() };
        let mut m = m.into_inner().unwrap();
        m.running = true;
        m.effects.extend(std::iter::repeat_n((500, 500), effects));
        m.players.push(Player { obj: 1, pcm: vec![1000; 2 * 88200], rate: 44100, channels: 2, pos: 0.0, playing: true, volume: 1.0, loops: 0, delegate: 7 });
        m
    }

    #[test]
    fn music_goes_on_without_the_main_thread() {
        let mut m = mixer(4410);
        let mut out = vec![0i16; 2 * 44100];
        m.fill(&mut out);
        // Music and effects, then the music alone, with no jump on the way.
        assert_eq!(out[2 * 2000], 1500);
        assert_eq!(out[2 * 5000], 1000);
        assert!(out.iter().all(|&s| s >= 1000));
        let steps = out.chunks(2).zip(out[2..].chunks(2)).map(|(a, b)| (a[0] - b[0]).abs()).max();
        assert!(steps < Some(16), "{steps:?}");
        assert!(LOW.swap(false, Ordering::Relaxed));
        assert_eq!(m.dry, 44100 - 4410);
        // New effects: back in, and what was missed is noted once.
        m.effects.extend(std::iter::repeat_n((500, 500), 4410));
        let mut out = vec![0i16; 2 * 1000];
        m.fill(&mut out);
        assert_eq!((m.dried.as_slice(), m.dry), (&[44100 - 4410u64][..], 0));
        assert_eq!(out[2 * 999], 1500);
    }

    #[test]
    fn music_ends_once() {
        let mut m = mixer(0);
        let mut out = vec![0i16; 2 * 88200];
        m.fill(&mut out);
        assert!(m.finished.is_empty());
        m.fill(&mut out);
        assert_eq!(m.finished, [(1, 7)]);
        m.fill(&mut out);
        assert_eq!((m.finished.len(), out[0]), (1, 0));
    }

    #[test]
    fn mute_is_silent_but_counts() {
        let mut m = mixer(100);
        m.mute = true;
        let mut out = vec![1i16; 2 * 100];
        m.fill(&mut out);
        assert!(out.iter().all(|&s| s == 0));
        assert_eq!((m.peak, m.frames_out), (1500, 100));
    }

    #[test]
    fn volume_args() {
        assert_eq!(parse_volume("50"), Some(50));
        assert_eq!(parse_volume("150"), Some(100));
        assert_eq!(parse_volume("-5"), Some(0));
        assert_eq!(parse_volume("loud"), None);
        assert_eq!(parse_volume(""), None);
    }
}

/// AudioUnit / AudioSession C functions.
pub fn call(h: &mut Host, c: &mut Cpu, name: &str) -> bool {
    if !NATIVE.contains(&name) {
        return false;
    }
    let (a0, a1, a2, a3, a4) = (arg(h, c, 0), arg(h, c, 1), arg(h, c, 2), arg(h, c, 3), arg(h, c, 4));
    let r0 = match name {
        "AudioComponentFindNext" => COMPONENT,
        "AudioComponentInstanceNew" => {
            h.wr32(a1, UNIT);
            0
        }
        "AudioUnitSetProperty" => {
            match a1 {
                // kAudioUnitProperty_StreamFormat
                8 => {
                    let f = read_format(h, a4);
                    h.audio.log.push(format!("AudioUnit format (scope {a2}, bus {a3}): {f:?}"));
                    match a2 {
                        1 => h.audio.input_format = Some(f),
                        2 => h.audio.output_format = Some(f),
                        _ => h.audio.unit_format = f,
                    }
                }
                // kAudioUnitProperty_SetRenderCallback
                23 => {
                    h.audio.callback = h.rd32(a4);
                    h.audio.refcon = h.rd32(a4 + 4);
                    h.audio.log.push(format!("AudioUnit render callback {:#x}", h.audio.callback));
                }
                _ => {}
            }
            0
        }
        "AudioUnitGetProperty" => {
            if a1 == 8 && a4 != 0 {
                let f = match a2 {
                    1 => h.audio.input_format,
                    2 => h.audio.output_format,
                    _ => None,
                }
                .unwrap_or(h.audio.unit_format);
                write_format(h, a4, &f);
            }
            0
        }
        "AudioOutputUnitStart" => {
            h.audio.mixer().running = true;
            0
        }
        "AudioOutputUnitStop" => {
            h.audio.mixer().running = false;
            0
        }
        "AudioSessionGetProperty" => {
            // (id, *size, *data)
            let size = if a1 != 0 { h.rd32(a1) } else { 4 };
            match a0 {
                // kAudioSessionProperty_CurrentHardwareSampleRate 'chsr' (Float64)
                0x63687372 if size >= 8 => {
                    let b = (OUT_RATE as f64).to_bits();
                    h.wr32(a2, b as u32);
                    h.wr32(a2 + 4, (b >> 32) as u32);
                }
                // 'chou' output volume (Float32)
                0x63686f75 => h.wr32(a2, 1.0f32.to_bits()),
                _ => {
                    for k in 0..size.min(16) {
                        h.wr8(a2 + k, 0);
                    }
                }
            }
            0
        }
        _ => 0,
    };
    c.r[0] = r0;
    true
}

/// Puts a player in, in place of the object's last one. (What it held is
/// freed after the lock.)
fn add_player(h: &Host, p: Player) {
    let _old = remove_player(h, p.obj);
    h.audio.mixer().players.push(p);
}

fn remove_player(h: &Host, obj: u32) -> Option<Player> {
    let mut m = h.audio.mixer();
    let i = m.players.iter().position(|p| p.obj == obj)?;
    Some(m.players.remove(i))
}

/// A movie's sound (movie.rs), keyed by its player object; starts at once.
pub fn play_movie_sound(h: &mut Host, obj: u32, (pcm, rate, channels): crate::movie::Sound) {
    add_player(h, Player { obj, pcm, rate, channels, pos: 0.0, playing: true, volume: 1.0, loops: 0, delegate: 0 });
}

/// Seconds of sound sent to the output but not played yet.
pub fn queued(h: &Host) -> f64 {
    h.audio.out.as_ref().map_or(0.0, |q| q.size() as f64 / 4.0 / OUT_RATE as f64)
}

/// How far into a movie its sound is heard now (None: it ended, or there is
/// none or nothing to hear it with).
pub fn movie_heard(h: &Host, obj: u32) -> Option<f64> {
    h.audio.out.as_ref()?;
    let ahead = queued(h);
    let m = h.audio.mixer();
    let p = m.players.iter().find(|p| p.obj == obj && p.playing)?;
    Some(p.pos / p.rate as f64 - ahead)
}

/// Moves a movie's sound so that `t` seconds into it are heard now.
pub fn set_movie_sound(h: &mut Host, obj: u32, t: f64) {
    let t = t + queued(h);
    player(h, obj, |p| p.pos = (t.max(0.0) * p.rate as f64).floor());
}

/// Drops a movie's sound (it ended or was skipped).
pub fn stop_movie_sound(h: &mut Host, obj: u32) {
    let _old = remove_player(h, obj);
}

/// Does `f` with an object's player (None: it has none).
fn player<T>(h: &Host, o: u32, f: impl FnOnce(&mut Player) -> T) -> Option<T> {
    h.audio.mixer().players.iter_mut().find(|p| p.obj == o).map(f)
}

fn new_player(h: &mut Host, this: u32, data: Vec<u8>) -> u32 {
    match keep_fed(|| decode(data)) {
        Ok((pcm, rate, channels)) => {
            let secs = pcm.len() as f64 / channels.max(1) as f64 / rate as f64;
            h.audio.log.push(format!("AVAudioPlayer: {rate} Hz, {channels} ch, {secs:.1} s"));
            add_player(h, Player { obj: this, pcm, rate, channels, pos: 0.0, playing: false, volume: 1.0, loops: 0, delegate: 0 });
            this
        }
        Err(e) => {
            h.audio.log.push(format!("AVAudioPlayer: can't decode ({e})"));
            0
        }
    }
}

fn data_of(h: &Host, o: u32) -> Vec<u8> {
    match h.objc.objs.get(&o) {
        Some(Obj::Data { ptr, len, .. }) => unsafe { std::slice::from_raw_parts(h.at(*ptr), *len as usize) }.to_vec(),
        _ => Vec::new(),
    }
}

pub fn native_imp(class: &str, meta: bool, s: &str) -> Option<NativeImp> {
    if class != "AVAudioPlayer" || meta {
        return crate::touch::native_imp(class, meta, s);
    }
    Some(match s {
        "initWithData:error:" => |h: &mut Host, c: &mut Cpu, m: &Msg| {
            let d = data_of(h, m.arg(h, c, 0));
            new_player(h, m.this, d)
        },
        "initWithContentsOfURL:error:" => |h, c, m| {
            let u = m.arg(h, c, 0);
            let p = objc::string_of(h, u).unwrap_or_default();
            let p = p.strip_prefix("file://").unwrap_or(&p).to_string();
            match h.fs.read_all(&p) {
                Some(d) => new_player(h, m.this, d),
                None => 0,
            }
        },
        "prepareToPlay" => |_, _, _| 1,
        "play" => |h, _, m| {
            player(h, m.this, |p| p.playing = true).is_some() as u32
        },
        "pause" => |h, _, m| {
            player(h, m.this, |p| p.playing = false);
            0
        },
        "stop" => |h, _, m| {
            // AVAudioPlayer's stop keeps the position.
            player(h, m.this, |p| p.playing = false);
            0
        },
        "isPlaying" => |h, _, m| player(h, m.this, |p| p.playing).unwrap_or(false) as u32,
        "setVolume:" => |h, c, m| {
            let v = f32::from_bits(m.arg(h, c, 0));
            player(h, m.this, |p| p.volume = v);
            0
        },
        "volume" => |h, _, m| player(h, m.this, |p| p.volume).unwrap_or(0.0).to_bits(),
        "setNumberOfLoops:" => |h, c, m| {
            let n = m.arg(h, c, 0) as i32;
            player(h, m.this, |p| p.loops = n);
            0
        },
        "numberOfLoops" => |h, _, m| player(h, m.this, |p| p.loops).unwrap_or(0) as u32,
        "setDelegate:" => |h, c, m| {
            let d = m.arg(h, c, 0);
            player(h, m.this, |p| p.delegate = d);
            0
        },
        "delegate" => |h, _, m| player(h, m.this, |p| p.delegate).unwrap_or(0),
        "currentTime" | "duration" => |h, c, m| {
            let dur = objc::sel_name(h, m.sel) == "duration";
            let v = player(h, m.this, |p| {
                if dur {
                    p.pcm.len() as f64 / p.channels.max(1) as f64 / p.rate as f64
                } else {
                    p.pos / p.rate as f64
                }
            })
            .unwrap_or(0.0);
            let b = v.to_bits();
            c.r[1] = (b >> 32) as u32;
            b as u32
        },
        "setCurrentTime:" => |h, c, m| {
            let t = f64::from_bits(m.arg(h, c, 0) as u64 | (m.arg(h, c, 1) as u64) << 32);
            player(h, m.this, |p| p.pos = (t.max(0.0) * p.rate as f64).floor());
            0
        },
        "dealloc" => |h, _, m| {
            let _old = remove_player(h, m.this);
            0
        },
        _ => return crate::touch::native_imp(class, meta, s),
    })
}

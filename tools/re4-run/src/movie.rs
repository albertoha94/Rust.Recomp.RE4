//! The game's movies (MPMoviePlayerController): `bio4.m4v`, `res4.m4v`,
//! `buki.m4v`, `ending.m4v` in the app bundle, H.264 Baseline 480 x 320 at
//! 30 fps with AAC sound, in an MP4 file.
//!
//! The system's own H.264 and AAC decoders decode them, from memory; nothing
//! is bundled:
//! - Windows: Media Foundation (`mf` below). Two source readers: one for the
//!   sound, one for RGB32 frames.
//! - macOS: VideoToolbox and AudioToolbox (movie_mac.rs; mp4.rs finds the
//!   frames in the file), with NV12 frames.
//! - Linux: the `ffmpeg` program, if the system has it (movie_linux.rs; mp4.rs
//!   gives the frames' times), with 4:2:0 frames.
//! - Without one `open` fails and the movie is skipped (finished at once).
//!   Another decoder is a `Video` and a `decode`.
//!
//! The sound is turned into 16-bit PCM at once, played as an AVAudioPlayer-like
//! player in audio.rs (keyed by the movie player object); the frames come one
//! at a time as playback time passes (`Clock`: the picture follows the sound
//! that is heard). uikit.rs's run loop shows each new frame
//! full screen (gfx.rs `show_movie`) instead of the game's frames, and posts
//! `MPMoviePlayerPlaybackDidFinishNotification` at the end or when the player
//! skips it (a click, a tap, Enter, Space, Esc or a controller button). A file
//! that can't be decoded is skipped the same way, on macOS and Linux from its
//! middle too.
//!
//! `--no-movies` skips them at once on every system (scripted runs: a movie's
//! frames count as presented frames, so they move every scripted frame number).

/// Sound of a movie: interleaved i16, rate, channels.
pub type Sound = (Vec<i16>, u32, u32);

/// A movie's pictures from a system's decoder, read one frame ahead.
pub trait Video {
    fn size(&self) -> (u32, u32);
    /// When the frame read ahead is shown, in seconds (None: no more).
    fn next_time(&self) -> Option<f64>;
    /// The end of the last frame read so far, in seconds.
    fn end(&self) -> f64;
    /// The frame read ahead, as the decoder gave it.
    fn take(&mut self) -> Vec<u8>;
    /// Reads the next frame ahead.
    fn read_next(&mut self);
    /// A frame from `take` -> RGB rows top down.
    fn to_rgb(&self, src: &[u8], out: &mut Vec<u8>);
    /// Why the decoder gave up before the end, if it did.
    fn failed(&self) -> Option<&str> {
        None
    }
}

/// A file's pictures, and its whole sound (or why there is none).
type Decoded = (Box<dyn Video>, Result<Sound, String>);

/// The system's decoder.
#[cfg(windows)]
fn decode(data: Vec<u8>) -> Result<Decoded, String> {
    let sound = mf::sound(&data);
    Ok((Box::new(mf::Video::open(&data)?), sound))
}

#[cfg(target_os = "macos")]
fn decode(data: Vec<u8>) -> Result<Decoded, String> {
    let sound = crate::movie_mac::sound(&data);
    Ok((Box::new(crate::movie_mac::Video::open(data)?), sound))
}

#[cfg(target_os = "linux")]
fn decode(data: Vec<u8>) -> Result<Decoded, String> {
    let (video, sound) = crate::movie_linux::decode(data)?;
    Ok((Box::new(video), sound))
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn decode(_data: Vec<u8>) -> Result<Decoded, String> {
    Err("no video decoder on this system yet".into())
}

/// The sound this far from the picture (seconds): the picture goes straight
/// to it, or waits for it. Nearer, it gets there little by little (`SLEW`).
const FAR: f64 = 0.1;
const SLEW: f64 = 0.2;
/// A sound that stands still this long (seconds) isn't waited for: the sound
/// device is stuck.
const STUCK: f64 = 0.5;

/// How far into the movie the picture is, in seconds. It follows the sound
/// that is heard, so a computer that stands still for a moment (the sound
/// runs out then) doesn't leave the sound behind for the rest of the movie;
/// evenly, as what is heard moves on in steps. Without a sound (none, over,
/// no device, a stuck one) it is the computer's time that passes. Never
/// backwards.
pub struct Clock {
    t: f64,
    /// Host time of the last step.
    now: f64,
    /// What was heard then, and how long it has stood still.
    heard: Option<f64>,
    still: f64,
}

impl Clock {
    /// `heard`: how far the sound is, negative while what was queued before it
    /// still plays (None: no sound).
    pub fn new(now: f64, heard: Option<f64>) -> Clock {
        Clock { t: heard.unwrap_or(0.0).min(0.0), now, heard, still: 0.0 }
    }

    pub fn step(&mut self, now: f64, heard: Option<f64>) -> f64 {
        let passed = (now - self.now).max(0.0);
        let free = self.t + passed;
        // One long step says little about the sound: the game stood still too.
        self.still = if heard != self.heard { 0.0 } else { self.still + passed.min(0.1) };
        (self.now, self.heard) = (now, heard);
        self.t = match heard {
            Some(s) if self.still < STUCK => {
                let off = s - free;
                let t = if off.abs() > FAR { s } else { free + off * (1.0 - (-passed / SLEW).exp()) };
                t.max(self.t)
            }
            _ => free,
        };
        self.t
    }

    pub fn time(&self) -> f64 {
        self.t
    }

    /// The sound device is stuck: the sound's place is to be set to `time`, so
    /// that it is in step when the device goes on. `moved` says where it is then.
    pub fn stuck(&self) -> bool {
        self.heard.is_some() && self.still >= STUCK
    }

    pub fn moved(&mut self, heard: Option<f64>) {
        self.heard = heard;
    }
}

pub struct Movie {
    /// The MPMoviePlayerController.
    pub player: u32,
    pub name: String,
    /// The newest frame, RGB rows top down.
    pub rgb: Vec<u8>,
    pub size: (u32, u32),
    /// Length of the sound in seconds (the picture's end is known once its
    /// last frame is read).
    pub duration: f64,
    /// Host time when it started.
    pub start: f64,
    pub clock: Clock,
    pub frames_shown: u64,
    /// When the newest frame is shown, in seconds into the movie.
    pub frame_time: f64,
    video: Box<dyn Video>,
}

/// Reads a movie file: its picture stream and its decoded sound.
/// Its time starts with `begin`.
pub fn open(player: u32, name: &str, data: Vec<u8>) -> Result<(Movie, Result<Sound, String>), String> {
    let (video, sound) = decode(data)?;
    let duration = sound.as_ref().map_or(0.0, |(p, r, c)| p.len() as f64 / (*c).max(1) as f64 / (*r).max(1) as f64);
    Ok((Movie::new(player, name, video, duration), sound))
}

impl Movie {
    fn new(player: u32, name: &str, video: Box<dyn Video>, duration: f64) -> Movie {
        let size = video.size();
        let rgb = vec![0; (size.0 * size.1 * 3) as usize];
        Movie { player, name: name.to_string(), rgb, size, duration, start: 0.0, clock: Clock::new(0.0, None), frames_shown: 0, frame_time: 0.0, video }
    }

    /// It starts now: with its sound, if it has one (as in `Clock::new`).
    pub fn begin(&mut self, now: f64, heard: Option<f64>) {
        self.start = now;
        self.clock = Clock::new(now, heard);
    }

    /// Takes every frame due at `t` seconds into the movie; keeps the last
    /// one. Returns whether a new one came out.
    pub fn advance(&mut self, t: f64) -> bool {
        let mut got = false;
        while let Some(time) = self.video.next_time().filter(|&n| n <= t) {
            let f = self.video.take();
            self.video.read_next();
            // Only the last one due is converted.
            if self.video.next_time().is_none_or(|n| n > t) {
                self.video.to_rgb(&f, &mut self.rgb);
                self.frame_time = time;
                got = true;
            }
        }
        got
    }

    /// Why the decoder gave up in the middle: the movie is over then.
    pub fn failed(&self) -> Option<&str> {
        self.video.failed()
    }

    /// Seconds into the movie when it ends: after the last frame and the
    /// sound (None while frames are still to come).
    fn end(&self) -> Option<f64> {
        if self.failed().is_some() {
            return Some(0.0);
        }
        self.video.next_time().is_none().then(|| self.video.end().max(self.duration))
    }

    /// Host time of the next frame (or of the end), as far as known now.
    pub fn next_at(&self) -> Option<f64> {
        self.video.next_time().or_else(|| self.end()).map(|t| self.clock.now + t - self.clock.t)
    }

    pub fn done(&self, t: f64) -> bool {
        self.end().is_some_and(|e| t >= e)
    }
}

/// Bytes of an NV12 picture with packed rows.
#[cfg(any(target_os = "macos", target_os = "linux", test))]
pub fn nv12_len(w: usize, h: usize) -> usize {
    w * h + w.div_ceil(2) * 2 * h.div_ceil(2)
}

/// NV12 (a plane of Y, then one of Cb, Cr pairs at half size; packed rows) ->
/// RGB rows top down. BT.601, video range, as Windows shows the movies (the
/// files don't say which they are).
#[cfg(any(target_os = "macos", target_os = "linux", test))]
pub fn nv12_to_rgb(src: &[u8], (w, h): (u32, u32), out: &mut Vec<u8>) {
    let (w, h) = (w as usize, h as usize);
    out.resize(w * h * 3, 0);
    if src.len() < nv12_len(w, h) {
        return;
    }
    let (luma, chroma) = src.split_at(w * h);
    for (y, row) in out.chunks_exact_mut(w * 3).enumerate() {
        let c = &chroma[y / 2 * w.div_ceil(2) * 2..];
        for (x, o) in row.chunks_exact_mut(3).enumerate() {
            // 16.16 fixed point: 255 / 219, and BT.601's factors x 255 / 224.
            let l = (luma[y * w + x] as i32 - 16) * 76309 + 32768;
            let (u, v) = (c[x / 2 * 2] as i32 - 128, c[x / 2 * 2 + 1] as i32 - 128);
            let px = [l + 104597 * v, l - 25675 * u - 53279 * v, l + 132201 * u];
            for (o, p) in o.iter_mut().zip(px) {
                *o = (p >> 16).clamp(0, 255) as u8;
            }
        }
    }
}

#[cfg(windows)]
mod mf {
    use super::Video as _;
    use windows::core::{Interface, GUID};
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    use windows::Win32::UI::Shell::SHCreateMemStream;

    const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
    const ALL: u32 = MF_SOURCE_READER_ALL_STREAMS.0 as u32;
    const END: u32 = MF_SOURCE_READERF_ENDOFSTREAM.0 as u32;

    fn startup() -> Result<(), String> {
        static STARTED: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
        STARTED
            .get_or_init(|| unsafe {
                // Fails harmlessly if this thread already has COM (SDL).
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(|e| format!("MFStartup: {e}"))
            })
            .clone()
    }

    /// A source reader over the file in memory, with only `stream` selected.
    unsafe fn reader(data: &[u8], stream: u32, video_processing: bool) -> Result<IMFSourceReader, String> {
        startup()?;
        fn e(w: &'static str) -> impl Fn(windows::core::Error) -> String {
            move |x| format!("{w}: {x}")
        }
        let ms = SHCreateMemStream(Some(data)).ok_or("SHCreateMemStream failed")?;
        let bs = MFCreateMFByteStreamOnStream(&ms).map_err(e("byte stream"))?;
        // Without a file name, tell the source resolver what this is.
        if let Ok(a) = bs.cast::<IMFAttributes>() {
            let _ = a.SetString(&MF_BYTESTREAM_CONTENT_TYPE, windows::core::w!("video/mp4"));
        }
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 1).map_err(e("attributes"))?;
        let attrs = attrs.ok_or("no attributes")?;
        if video_processing {
            // Lets the reader convert the decoder's YUV to RGB32.
            attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).map_err(e("attributes"))?;
        }
        let r = MFCreateSourceReaderFromByteStream(&bs, &attrs).map_err(e("source reader"))?;
        r.SetStreamSelection(ALL, false).map_err(e("select"))?;
        r.SetStreamSelection(stream, true).map_err(e("select"))?;
        Ok(r)
    }

    unsafe fn media_type(major: &GUID, sub: &GUID) -> Result<IMFMediaType, String> {
        let t = MFCreateMediaType().map_err(|x| format!("media type: {x}"))?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, major).map_err(|x| x.to_string())?;
        t.SetGUID(&MF_MT_SUBTYPE, sub).map_err(|x| x.to_string())?;
        Ok(t)
    }

    /// The bytes of a sample, and its time in seconds.
    unsafe fn sample_bytes(s: &IMFSample) -> Option<(f64, Vec<u8>)> {
        let t = s.GetSampleTime().unwrap_or(0) as f64 / 1e7;
        let b = s.ConvertToContiguousBuffer().ok()?;
        let (mut p, mut n) = (std::ptr::null_mut(), 0u32);
        b.Lock(&mut p, None, Some(&mut n)).ok()?;
        let v = std::slice::from_raw_parts(p, n as usize).to_vec();
        let _ = b.Unlock();
        Some((t, v))
    }

    /// The whole sound track as 16-bit PCM at its own rate.
    pub fn sound(data: &[u8]) -> Result<super::Sound, String> {
        unsafe {
            let r = reader(data, AUDIO, false)?;
            let want = media_type(&MFMediaType_Audio, &MFAudioFormat_PCM)?;
            let _ = want.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16);
            r.SetCurrentMediaType(AUDIO, None, &want).map_err(|x| format!("PCM output: {x}"))?;
            let cur = r.GetCurrentMediaType(AUDIO).map_err(|x| x.to_string())?;
            let rate = cur.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).unwrap_or(44100);
            let channels = cur.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).unwrap_or(2);
            let mut pcm = Vec::new();
            loop {
                let (mut flags, mut sample) = (0u32, None);
                if r.ReadSample(AUDIO, 0, None, Some(&mut flags), None, Some(&mut sample)).is_err() {
                    break;
                }
                if let Some((_, b)) = sample.as_ref().and_then(|s| sample_bytes(s)) {
                    pcm.extend(b.chunks_exact(2).map(|x| i16::from_le_bytes([x[0], x[1]])));
                }
                if flags & END != 0 {
                    break;
                }
            }
            if pcm.is_empty() {
                return Err("no sound decoded".into());
            }
            Ok((pcm, rate, channels))
        }
    }

    pub struct Video {
        reader: IMFSourceReader,
        size: (u32, u32),
        /// Bytes per row of the RGB32 frames; negative: rows bottom up.
        stride: i32,
        /// The end of the last frame read so far (seconds).
        end: f64,
        /// The next frame (time in seconds, RGB32 bytes), read ahead.
        pending: Option<(f64, Vec<u8>)>,
    }

    impl Video {
        pub fn open(data: &[u8]) -> Result<Video, String> {
            unsafe {
                let reader = reader(data, VIDEO, true)?;
                let want = media_type(&MFMediaType_Video, &MFVideoFormat_RGB32)?;
                reader.SetCurrentMediaType(VIDEO, None, &want).map_err(|x| format!("RGB32 output: {x}"))?;
                let cur = reader.GetCurrentMediaType(VIDEO).map_err(|x| x.to_string())?;
                let fs = cur.GetUINT64(&MF_MT_FRAME_SIZE).map_err(|x| format!("frame size: {x}"))?;
                let size = ((fs >> 32) as u32, fs as u32);
                let stride = cur.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|s| s as i32).unwrap_or(size.0 as i32 * 4);
                let mut v = Video { reader, size, stride, end: 0.0, pending: None };
                v.read_next();
                if v.pending.is_none() {
                    return Err("no video frames".into());
                }
                Ok(v)
            }
        }
    }

    impl super::Video for Video {
        fn size(&self) -> (u32, u32) {
            self.size
        }

        fn next_time(&self) -> Option<f64> {
            self.pending.as_ref().map(|f| f.0)
        }

        fn end(&self) -> f64 {
            self.end
        }

        fn take(&mut self) -> Vec<u8> {
            self.pending.take().map(|f| f.1).unwrap_or_default()
        }

        /// Reads the next frame into `pending` (None at the end).
        fn read_next(&mut self) {
            unsafe {
                loop {
                    let (mut flags, mut sample) = (0u32, None);
                    if self.reader.ReadSample(VIDEO, 0, None, Some(&mut flags), None, Some(&mut sample)).is_err() {
                        self.pending = None;
                        return;
                    }
                    if let Some(f) = sample.as_ref().and_then(|s| sample_bytes(s)) {
                        let dur = sample.as_ref().and_then(|s| s.GetSampleDuration().ok()).unwrap_or(333_333) as f64 / 1e7;
                        self.end = self.end.max(f.0 + dur);
                        self.pending = Some(f);
                        return;
                    }
                    if flags & END != 0 {
                        self.pending = None;
                        return;
                    }
                }
            }
        }

        /// RGB32 (B, G, R, x) -> RGB rows top down.
        fn to_rgb(&self, src: &[u8], out: &mut Vec<u8>) {
            let (w, h) = (self.size.0 as usize, self.size.1 as usize);
            out.resize(w * h * 3, 0);
            let pitch = self.stride.unsigned_abs() as usize;
            for y in 0..h {
                let sy = if self.stride < 0 { h - 1 - y } else { y };
                let Some(row) = src.get(sy * pitch..sy * pitch + w * 4) else { break };
                for (o, p) in out[y * w * 3..(y + 1) * w * 3].chunks_exact_mut(3).zip(row.chunks_exact(4)) {
                    o.copy_from_slice(&[p[2], p[1], p[0]]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `left` frames at 30 fps, each one byte: its number.
    struct Fake {
        at: usize,
        left: usize,
        fail: bool,
    }

    impl Video for Fake {
        fn size(&self) -> (u32, u32) {
            (2, 2)
        }
        fn next_time(&self) -> Option<f64> {
            (self.left > 0).then_some(self.at as f64 / 30.0)
        }
        fn end(&self) -> f64 {
            (self.at + 1) as f64 / 30.0
        }
        fn take(&mut self) -> Vec<u8> {
            vec![self.at as u8]
        }
        fn read_next(&mut self) {
            self.left -= 1;
            if self.left > 0 {
                self.at += 1;
            }
        }
        fn to_rgb(&self, src: &[u8], out: &mut Vec<u8>) {
            *out = src.to_vec();
        }
        fn failed(&self) -> Option<&str> {
            (self.fail && self.left == 0).then_some("broken")
        }
    }

    fn movie(left: usize, sound: f64, fail: bool) -> Movie {
        let mut m = Movie::new(1, "test", Box::new(Fake { at: 0, left, fail }), sound);
        m.begin(10.0, None);
        m
    }

    #[test]
    fn frames_by_time() {
        let mut m = movie(30, 0.5, false);
        assert_eq!(m.next_at(), Some(10.0));
        assert!(m.advance(0.0));
        assert_eq!(m.rgb, [0]);
        // Nothing new yet; then the newest of several due.
        assert!(!m.advance(0.03));
        assert!(m.advance(0.21));
        assert_eq!(m.rgb, [6]);
        assert!(!m.done(0.9));
        assert!(m.advance(0.99));
        assert_eq!(m.rgb, [29]);
        // The last frame stays for its own time.
        assert!(!m.done(0.99) && m.done(1.0));
        assert_eq!(m.next_at(), Some(11.0));
    }

    #[test]
    fn waits_for_the_sound() {
        let mut m = movie(3, 2.0, false);
        m.advance(1.0);
        assert!(!m.done(1.9) && m.done(2.0));
        assert_eq!(m.next_at(), Some(12.0));
    }

    #[test]
    fn a_failure_ends_it() {
        let mut m = movie(3, 2.0, true);
        assert!(m.advance(0.04));
        assert!(m.failed().is_none() && !m.done(0.05));
        m.advance(0.2);
        assert!(m.failed().is_some() && m.done(0.2));
    }

    /// A movie's sound as audio.rs plays it: passes every 5 ms top a queue up
    /// to 0.14 s once it is under 0.07 s; the device takes 23 ms at a time.
    struct Sound {
        now: f64,
        len: f64,
        /// Sent to the queue so far; the queue; taken by the device.
        pos: f64,
        queue: f64,
        ticks: u64,
        /// The device takes nothing from .. to.
        dead: (f64, f64),
    }

    const TICK: f64 = 1024.0 / 44100.0;

    impl Sound {
        fn new(len: f64) -> Sound {
            let mut s = Sound { now: 0.0, len, pos: 0.0, queue: 0.1, ticks: 0, dead: (9e9, 9e9) };
            s.fill();
            s
        }
        fn fill(&mut self) {
            if self.queue < 0.07 {
                self.pos += 0.14 - self.queue;
                self.queue = 0.14;
            }
        }
        /// The next pass, `dt` later.
        fn pass(&mut self, dt: f64) {
            self.now += dt;
            while (self.ticks + 1) as f64 * TICK <= self.now {
                self.ticks += 1;
                let at = self.ticks as f64 * TICK;
                if !(self.dead.0..self.dead.1).contains(&at) {
                    self.queue = (self.queue - TICK).max(0.0);
                }
            }
            self.fill();
        }
        fn heard(&self) -> Option<f64> {
            (self.pos < self.len).then_some(self.pos - self.queue)
        }
    }

    /// Runs the clock to `until` (host time) with 5 ms passes; every step must
    /// move on, and by about the time that passed unless `steps_ok`.
    fn run(c: &mut Clock, s: &mut Sound, until: f64, even: bool) {
        while s.now < until {
            s.pass(0.005);
            let before = c.time();
            let t = c.step(s.now, s.heard());
            assert!(t >= before, "back from {before} to {t}");
            assert!(!even || (t - before - 0.005).abs() < 0.0015, "{} in one step at {}", t - before, s.now);
        }
    }

    fn off(c: &Clock, s: &Sound) -> f64 {
        (c.time() - s.heard().expect("sound")).abs()
    }

    #[test]
    fn clock_follows_the_sound() {
        let mut s = Sound::new(60.0);
        let mut c = Clock::new(0.0, s.heard());
        assert!((c.time() + 0.1).abs() < 1e-9);
        run(&mut c, &mut s, 10.0, true);
        assert!(off(&c, &s) < 0.03);
        // Stalls: a short one (nothing lost), and longer than the queue.
        for stall in [0.05, 0.15, 0.2, 0.6, 1.4, 5.0] {
            s.pass(stall);
            c.step(s.now, s.heard());
            let at = s.now;
            run(&mut c, &mut s, at + 0.3, false);
            assert!(off(&c, &s) < 0.03, "{} s off after {stall} s", off(&c, &s));
            run(&mut c, &mut s, at + 3.0, true);
        }
    }

    #[test]
    fn clock_without_a_sound() {
        let mut c = Clock::new(5.0, None);
        assert_eq!(c.time(), 0.0);
        assert!((c.step(5.5, None) - 0.5).abs() < 1e-9);
        assert!((c.step(7.0, None) - 2.0).abs() < 1e-9);
        assert!((c.step(6.0, None) - 2.0).abs() < 1e-9);
        assert!(!c.stuck());
    }

    #[test]
    fn clock_goes_on_after_the_sound() {
        // Over at 3 s: what is queued then is still heard, at the same pace.
        let mut s = Sound::new(3.0);
        let mut c = Clock::new(0.0, s.heard());
        run(&mut c, &mut s, 6.0, true);
        assert!(s.heard().is_none() && (c.time() - 5.9).abs() < 0.03, "{}", c.time());
    }

    #[test]
    fn clock_with_a_stuck_device() {
        let mut s = Sound::new(60.0);
        s.dead = (2.0, 5.0);
        let mut c = Clock::new(0.0, s.heard());
        run(&mut c, &mut s, 2.4, false);
        assert!(!c.stuck());
        while s.now < 4.9 {
            s.pass(0.005);
            c.step(s.now, s.heard());
            if c.stuck() {
                s.pos = c.time() + s.queue;
                c.moved(s.heard());
            }
        }
        // It went on without the sound, and is in step with it when it is back.
        assert!(c.stuck() && c.time() > 4.2, "{}", c.time());
        run(&mut c, &mut s, 5.3, false);
        assert!(!c.stuck() && off(&c, &s) < 0.03);
        // Stuck from the first moment: the movie still passes.
        let mut c = Clock::new(0.0, Some(-0.1));
        for i in 1..1000 {
            c.step(i as f64 * 0.01, Some(-0.1));
        }
        assert!(c.time() > 9.0);
    }

    #[test]
    fn colors() {
        let rgb = |y: u8, u: u8, v: u8| {
            let mut out = Vec::new();
            nv12_to_rgb(&[y, y, y, y, u, v], (2, 2), &mut out);
            assert!(out.chunks(3).all(|p| p == &out[..3]));
            [out[0], out[1], out[2]]
        };
        assert_eq!(rgb(16, 128, 128), [0, 0, 0]);
        assert_eq!(rgb(235, 128, 128), [255, 255, 255]);
        assert_eq!(rgb(0, 128, 128), [0, 0, 0]);
        assert_eq!(rgb(255, 128, 128), [255, 255, 255]);
        // BT.601's red, green and blue.
        for (yuv, want) in [((81, 90, 240), [255, 0, 0]), ((145, 54, 34), [0, 255, 0]), ((41, 240, 110), [0, 0, 255])] {
            let got = rgb(yuv.0, yuv.1, yuv.2);
            assert!(got.iter().zip(want).all(|(&g, w): (&u8, i32)| (g as i32 - w).abs() <= 2), "{yuv:?}: {got:?}");
        }
    }

    #[test]
    fn rows_and_columns() {
        // 4 x 2: the top row is the brighter one, the right half redder.
        let mut out = Vec::new();
        nv12_to_rgb(&[200, 200, 200, 200, 50, 50, 50, 50, 128, 128, 128, 200], (4, 2), &mut out);
        let p = |x: usize, y: usize| out[(y * 4 + x) * 3..][..3].to_vec();
        assert!(p(0, 0)[0] > p(0, 1)[0] && p(0, 0) == p(1, 0) && p(2, 0) == p(3, 0));
        assert!(p(2, 1)[0] > p(1, 1)[0] + 50);
        // A short picture: no panic.
        nv12_to_rgb(&[1, 2, 3], (4, 2), &mut out);
        assert_eq!(out.len(), 24);
    }

    /// Not a check: decodes the file RE4_MOVIE_FILE with the system's decoder
    /// into the folder RE4_MOVIE_OUT (sound.wav, every 10th frame and the last
    /// one as .ppm, times.txt), to compare two systems' decoders.
    ///   cargo test --release -p re4-run --features dll -- --ignored --nocapture movie_dump
    #[test]
    #[ignore]
    fn movie_dump() {
        let path = std::env::var("RE4_MOVIE_FILE").expect("RE4_MOVIE_FILE");
        let out = std::path::PathBuf::from(std::env::var("RE4_MOVIE_OUT").expect("RE4_MOVIE_OUT"));
        std::fs::create_dir_all(&out).unwrap();
        let data = std::fs::read(path).unwrap();
        let t0 = std::time::Instant::now();
        let (mut m, sound) = open(1, "dump", data).expect("open");
        println!("opened in {:.0} ms, {:?}, sound {:.4} s", t0.elapsed().as_secs_f64() * 1e3, m.size, m.duration);
        match sound {
            Ok((pcm, rate, ch)) => {
                let n = pcm.len() as u32 * 2;
                println!("sound: {rate} Hz, {ch} channels, {} frames, peak {}", pcm.len() as u32 / ch, pcm.iter().map(|s| s.unsigned_abs()).max().unwrap());
                let mut w = b"RIFF".to_vec();
                w.extend((n + 36).to_le_bytes());
                w.extend(b"WAVEfmt \x10\0\0\0\x01\0");
                w.extend((ch as u16).to_le_bytes());
                w.extend(rate.to_le_bytes());
                w.extend((rate * ch * 2).to_le_bytes());
                w.extend((ch as u16 * 2).to_le_bytes());
                w.extend(b"\x10\0data");
                w.extend(n.to_le_bytes());
                w.extend(pcm.iter().flat_map(|s| s.to_le_bytes()));
                std::fs::write(out.join("sound.wav"), w).unwrap();
            }
            Err(e) => println!("no sound: {e}"),
        }
        let (mut times, mut n, mut t) = (String::new(), 0, 0.0);
        while let Some(next) = m.video.next_time() {
            t = next;
            m.advance(t);
            times += &format!("{n} {t:.5}\n");
            if n % 10 == 0 || m.video.next_time().is_none() {
                let mut ppm = format!("P6 {} {} 255\n", m.size.0, m.size.1).into_bytes();
                ppm.extend(&m.rgb);
                std::fs::write(out.join(format!("{n:04}.ppm")), ppm).unwrap();
            }
            n += 1;
        }
        println!("{n} frames, last at {t:.4} s, end {:?}, failed {:?}, {:.2} s in all", m.end(), m.failed(), t0.elapsed().as_secs_f64());
        std::fs::write(out.join("times.txt"), times).unwrap();
    }
}

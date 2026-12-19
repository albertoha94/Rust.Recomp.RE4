//! The movies' decoder on Linux: the system's `ffmpeg` program (movie.rs has
//! the rest). Nothing of FFmpeg is linked, loaded or shipped. The program
//! rather than its libraries: the few options used here are old ones that stay
//! (the libraries' structs change with each major version), and a crash in a
//! decoder stays outside the game. Tried with FFmpeg 8.1.2.
//!
//! The file stays in memory: `ffmpeg` gets it as its standard input, a memfd
//! it can seek in. It writes the pictures (YUV4MPEG2: Y, then Cb, Cr at half
//! size) and the sound (WAV) to pipes. mp4.rs gives the pictures' times, and
//! refuses most damaged files before anything is started.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::os::fd::FromRawFd;
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc::{sync_channel, Receiver};
use std::time::Duration;

use crate::{movie, mp4};

/// How long `ffmpeg` may say nothing before the movie is given up.
const PATIENCE: Duration = Duration::from_secs(10);
/// Pictures decoded ahead.
const AHEAD: usize = 8;

/// A file in memory, gone when its last user closes it.
fn memory_file(data: &[u8]) -> Result<File, String> {
    let fd = unsafe { libc::memfd_create(c"re4-movie".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(format!("no memory file: {}", std::io::Error::last_os_error()));
    }
    // SAFETY: a new descriptor that nothing else owns.
    let mut f = unsafe { File::from_raw_fd(fd) };
    f.write_all(data).map_err(|e| format!("no memory file: {e}"))?;
    Ok(f)
}

/// The `ffmpeg` program in `path` (PATH's value).
fn find(path: Option<&OsStr>) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let dirs = path.unwrap_or(OsStr::new("/usr/local/bin:/usr/bin:/bin"));
    std::env::split_paths(dirs)
        .filter(|d| d.is_absolute())
        .map(|d| d.join("ffmpeg"))
        .find(|p| p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

/// A running `ffmpeg`, stopped when dropped.
struct Ffmpeg {
    child: Child,
    errors: File,
}

impl Ffmpeg {
    /// Decodes `file` as `args` say; gives its output too.
    fn start(program: &PathBuf, file: &File, args: &[&str]) -> Result<(Ffmpeg, ChildStdout), String> {
        let e = |e: std::io::Error| format!("{}: {e}", program.display());
        let errors = memory_file(&[])?;
        let mut child = Command::new(program)
            // Its standard input is the file: it must not read commands from it.
            .args(["-nostdin", "-hide_banner", "-v", "error", "-xerror", "-err_detect", "explode", "-threads", "1"])
            // Opened anew through /dev/stdin, so each one has its own place in it.
            .args(["-i", "/dev/stdin"])
            .args(args)
            .arg("pipe:1")
            // The system's program with the system's libraries: not what the
            // AppImage or Steam set for the game.
            .env_remove("LD_LIBRARY_PATH")
            .env_remove("LD_PRELOAD")
            .env_remove("FFREPORT")
            .stdin(file.try_clone().map_err(e)?)
            .stdout(Stdio::piped())
            .stderr(errors.try_clone().map_err(e)?)
            .spawn()
            .map_err(e)?;
        let out = child.stdout.take().ok_or("ffmpeg has no output")?;
        Ok((Ffmpeg { child, errors }, out))
    }

    /// Stops it, and says why it gave up: the first line it wrote about it.
    fn why(&mut self, otherwise: &str) -> String {
        self.stop();
        let mut s = Vec::new();
        let _ = self.errors.seek(SeekFrom::Start(0)).and_then(|_| (&self.errors).take(4096).read_to_end(&mut s));
        match String::from_utf8_lossy(&s).lines().map(str::trim).find(|l| !l.is_empty()) {
            Some(l) => format!("ffmpeg: {l}"),
            None => otherwise.to_string(),
        }
    }

    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Ffmpeg {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The pictures and the whole sound: two programs at once over the same file.
pub fn decode(data: Vec<u8>) -> Result<(Video, Result<movie::Sound, String>), String> {
    let track = mp4::h264_track(&data)?;
    let program = find(std::env::var_os("PATH").as_deref()).ok_or("no 'ffmpeg' program on this system; install FFmpeg to see the movies")?;
    let file = memory_file(&data)?;
    // FFmpeg would show a damaged frame as well as it can: the movie ends before.
    let damaged = track.samples.iter().position(|s| !mp4::whole(&data[s.offset..s.offset + s.len], track.nal_len));
    drop(data);
    let mut video = Video::start(&program, &file, track, damaged)?;
    let sound = sound(&program, &file);
    movie::Video::read_next(&mut video);
    match video.failed.take() {
        Some(e) => Err(e),
        None => Ok((video, sound)),
    }
}

// ---------------------------------------------------------------- pictures

pub struct Video {
    /// Before `ffmpeg`: the thread behind it ends when either goes.
    frames: Receiver<Result<Vec<u8>, String>>,
    ffmpeg: Ffmpeg,
    track: mp4::Track,
    /// The sample read next.
    at: usize,
    /// The first damaged one.
    damaged: Option<usize>,
    end: f64,
    /// The next frame (time in seconds, NV12 bytes), read ahead.
    pending: Option<(f64, Vec<u8>)>,
    failed: Option<String>,
}

impl Video {
    fn start(program: &PathBuf, file: &File, track: mp4::Track, damaged: Option<usize>) -> Result<Video, String> {
        // Each frame comes out once by itself: the movies have a fixed frame
        // rate. (Saying so takes -fps_mode from FFmpeg 5.1 on, -vsync before.)
        let args = ["-map", "0:v:0", "-pix_fmt", "yuv420p", "-f", "yuv4mpegpipe"];
        let (ffmpeg, out) = Ffmpeg::start(program, file, &args)?;
        let (send, frames) = sync_channel(AHEAD);
        let size = track.size;
        std::thread::spawn(move || {
            let mut out = BufReader::with_capacity(1 << 16, out);
            let mut next = y4m_header(&mut out, size).and_then(|there| if there { y4m_frame(&mut out, size) } else { Ok(None) });
            while let Some(f) = next.transpose() {
                let bad = f.is_err();
                if send.send(f).is_err() || bad {
                    return;
                }
                next = y4m_frame(&mut out, size);
            }
        });
        Ok(Video { frames, ffmpeg, track, at: 0, damaged, end: 0.0, pending: None, failed: None })
    }
}

fn line(r: &mut impl BufRead) -> Result<String, String> {
    let mut v = Vec::new();
    r.by_ref().take(1024).read_until(b'\n', &mut v).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&v).trim_end().to_string())
}

/// The stream's first line: the size must be the file's own. False: nothing
/// came out.
fn y4m_header(r: &mut impl BufRead, (w, h): (u32, u32)) -> Result<bool, String> {
    let l = line(r)?;
    let has = |t: String| l.split(' ').any(|x| x == t);
    if l.is_empty() {
        return Ok(false);
    }
    if !l.starts_with("YUV4MPEG2 ") || !has(format!("W{w}")) || !has(format!("H{h}")) || !l.split(' ').any(|x| x.starts_with("C420")) {
        return Err(format!("the decoder gave other pictures ({l})"));
    }
    Ok(true)
}

/// The next picture as NV12 (None: the end, or it stopped inside one).
fn y4m_frame(r: &mut impl BufRead, (w, h): (u32, u32)) -> Result<Option<Vec<u8>>, String> {
    let l = line(r)?;
    if l.is_empty() {
        return Ok(None);
    }
    if !l.starts_with("FRAME") {
        return Err("the decoder's output is damaged".into());
    }
    let (w, h) = (w as usize, h as usize);
    let mut p = vec![0; movie::nv12_len(w, h)];
    if r.read_exact(&mut p).is_err() {
        return Ok(None);
    }
    // Cb and Cr planes -> pairs.
    let half = (p.len() - w * h) / 2;
    let chroma = p.split_off(w * h);
    p.extend((0..half).flat_map(|i| [chroma[i], chroma[half + i]]));
    Ok(Some(p))
}

impl movie::Video for Video {
    fn size(&self) -> (u32, u32) {
        self.track.size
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

    fn read_next(&mut self) {
        self.pending = None;
        if self.failed.is_some() {
            return;
        }
        let Some((time, end)) = self.track.samples.get(self.at).map(|s| (s.time, s.time + s.duration)) else { return };
        if self.damaged == Some(self.at) {
            self.failed = Some(format!("damaged data, at {time:.1} s"));
            return;
        }
        match self.frames.recv_timeout(PATIENCE) {
            Ok(Ok(p)) => {
                self.at += 1;
                self.end = end;
                self.pending = Some((time, p));
            }
            e => {
                let e = match e {
                    Ok(Err(e)) => e,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => self.ffmpeg.why("ffmpeg doesn't answer"),
                    _ => self.ffmpeg.why("the pictures end too early"),
                };
                self.failed = Some(format!("{e}, at {time:.1} s"));
            }
        }
    }

    fn to_rgb(&self, src: &[u8], out: &mut Vec<u8>) {
        movie::nv12_to_rgb(src, self.track.size, out);
    }

    fn failed(&self) -> Option<&str> {
        self.failed.as_deref()
    }
}

// ---------------------------------------------------------------- sound

/// The whole sound track as 16-bit PCM at its own rate.
fn sound(program: &PathBuf, file: &File) -> Result<movie::Sound, String> {
    let (mut ffmpeg, out) = Ffmpeg::start(program, file, &["-map", "0:a:0", "-c:a", "pcm_s16le", "-f", "wav"])?;
    let (send, all) = sync_channel(1);
    std::thread::spawn(move || {
        let mut v = Vec::new();
        // A damaged track keeps what came out before the damage.
        let _ = out.take(1 << 28).read_to_end(&mut v);
        let _ = send.send(v);
    });
    let wav = all.recv_timeout(PATIENCE).map_err(|_| "ffmpeg doesn't answer")?;
    pcm(&wav).ok_or_else(|| ffmpeg.why("no sound decoded"))
}

/// The samples of a 16-bit WAV file written to a pipe (its lengths are unknown:
/// the sound goes on to the end).
fn pcm(wav: &[u8]) -> Option<movie::Sound> {
    let u32_at = |at: usize| Some(u32::from_le_bytes(wav.get(at..at + 4)?.try_into().ok()?));
    let (mut at, mut format) = (12, None);
    loop {
        let (name, len) = (wav.get(at..at + 4)?, u32_at(at + 4)? as usize);
        at += 8;
        match name {
            b"fmt " => {
                let channels = u32_at(at)? >> 16;
                format = Some((u32_at(at + 4)?, channels)).filter(|f| (8000..=192_000).contains(&f.0) && (1..=8).contains(&channels));
            }
            b"data" => break,
            _ => {}
        }
        at = at.checked_add(len)?.checked_add(len % 2)?;
    }
    let (rate, channels) = format?;
    let d = &wav[at..];
    let frame = channels as usize * 2;
    let v: Vec<i16> = d[..d.len() / frame * frame].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
    (!v.is_empty()).then_some((v, rate, channels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_from_the_pipe() {
        let frame = |y: u8| [&b"FRAME\n"[..], &[y; 4], &[7, 8]].concat();
        let d = [&b"YUV4MPEG2 W2 H2 F30:1 Ip A0:0 C420paldv XCOLORRANGE=LIMITED\n"[..], &frame(1), &frame(2)].concat();
        let mut r = &d[..];
        assert_eq!(y4m_header(&mut r, (2, 2)), Ok(true));
        assert_eq!(y4m_frame(&mut r, (2, 2)), Ok(Some(vec![1, 1, 1, 1, 7, 8])));
        assert_eq!(y4m_frame(&mut r, (2, 2)), Ok(Some(vec![2, 2, 2, 2, 7, 8])));
        assert_eq!(y4m_frame(&mut r, (2, 2)), Ok(None));
        // Another size, nothing at all, cut short.
        assert!(y4m_header(&mut &d[..], (4, 2)).is_err());
        assert_eq!(y4m_header(&mut &b""[..], (2, 2)), Ok(false));
        assert_eq!(y4m_frame(&mut &frame(1)[..9], (2, 2)), Ok(None));
        assert!(y4m_frame(&mut &b"junk\n"[..], (2, 2)).is_err());
    }

    #[test]
    fn sound_from_the_pipe() {
        let mut w = b"RIFF\xff\xff\xff\xffWAVEfmt \x10\0\0\0\x01\0\x02\0\x44\xac\0\0\x10\xb1\x02\0\x04\0\x10\0LIST\x03\0\0\0abc\0data\xff\xff\xff\xff".to_vec();
        assert_eq!(pcm(&w), None);
        w.extend([1, 0, 2, 0, 3]);
        assert_eq!(pcm(&w), Some((vec![1, 2], 44100, 2)));
        for n in 0..w.len() - 5 {
            assert_eq!(pcm(&w[..n]), None);
        }
    }

    #[test]
    fn looks_in_path_only() {
        assert_eq!(find(Some(OsStr::new("/nonexistent:relative"))), None);
    }
}

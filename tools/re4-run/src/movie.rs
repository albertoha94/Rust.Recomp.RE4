//! The game's movies (MPMoviePlayerController): `bio4.m4v`, `res4.m4v`,
//! `buki.m4v`, `ending.m4v` in the app bundle, H.264 Baseline 480 x 320 at
//! 30 fps with AAC sound, in an MP4 file.
//!
//! Windows decodes them (Media Foundation, the system's own H.264 and AAC
//! decoders; nothing is bundled). Two source readers read the file from
//! memory: one turns the sound into 16-bit PCM at once, played as an
//! AVAudioPlayer-like player in audio.rs (keyed by the movie player object);
//! the other gives RGB32 frames one at a time as playback time passes.
//! uikit.rs's run loop shows each new frame full screen (gfx.rs `show_movie`)
//! instead of the game's frames, and posts
//! `MPMoviePlayerPlaybackDidFinishNotification` at the end or when the player
//! skips it (a click, a tap, Enter, Space, Esc or a controller button).
//!
//! Other systems have no decoder here yet: `open` fails and the movie is
//! skipped (finished at once), as before.
//!
//! `--no-movies` skips them at once on every system (scripted runs: a movie's
//! frames count as presented frames, so they move every scripted frame number).

/// Sound of a movie: interleaved i16, rate, channels.
pub type Sound = (Vec<i16>, u32, u32);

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
    pub frames_shown: u64,
    #[cfg(windows)]
    video: mf::Video,
}

/// Reads a movie file: its picture stream and its decoded sound.
#[cfg(windows)]
pub fn open(player: u32, name: &str, data: Vec<u8>, now: f64) -> Result<(Movie, Option<Sound>), String> {
    let sound = mf::sound(&data).ok();
    let video = mf::Video::open(&data)?;
    let size = video.size;
    let sound_len = sound.as_ref().map_or(0.0, |(p, r, c)| p.len() as f64 / (*c).max(1) as f64 / (*r).max(1) as f64);
    let duration = sound_len;
    let movie = Movie {
        player,
        name: name.to_string(),
        rgb: vec![0; (size.0 * size.1 * 3) as usize],
        size,
        duration,
        start: now,
        frames_shown: 0,
        video,
    };
    Ok((movie, sound))
}

#[cfg(not(windows))]
pub fn open(_player: u32, _name: &str, _data: Vec<u8>, _now: f64) -> Result<(Movie, Option<Sound>), String> {
    Err("no video decoder on this system yet".into())
}

impl Movie {
    /// Takes every frame due at `t` seconds into the movie; keeps the last
    /// one. Returns whether a new one came out.
    pub fn advance(&mut self, t: f64) -> bool {
        #[cfg(windows)]
        {
            let mut got = false;
            while let Some(f) = self.video.pending.take_if(|f| f.0 <= t) {
                self.video.read_next();
                // Only the last one due is converted.
                if self.video.pending.as_ref().is_none_or(|n| n.0 > t) {
                    self.video.to_rgb(&f.1, &mut self.rgb);
                    got = true;
                }
            }
            got
        }
        #[cfg(not(windows))]
        {
            let _ = t;
            false
        }
    }

    /// Seconds into the movie when it ends: after the last frame and the
    /// sound (None while frames are still to come).
    fn end(&self) -> Option<f64> {
        #[cfg(windows)]
        return self.video.pending.is_none().then(|| self.video.end.max(self.duration));
        #[cfg(not(windows))]
        Some(self.duration)
    }

    /// Host time of the next frame (or of the end).
    pub fn next_at(&self) -> Option<f64> {
        #[cfg(windows)]
        if let Some(f) = &self.video.pending {
            return Some(self.start + f.0);
        }
        self.end().map(|e| self.start + e)
    }

    pub fn done(&self, t: f64) -> bool {
        self.end().is_some_and(|e| t >= e)
    }
}

#[cfg(windows)]
mod mf {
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
        pub size: (u32, u32),
        /// Bytes per row of the RGB32 frames; negative: rows bottom up.
        stride: i32,
        /// The end of the last frame read so far (seconds).
        pub end: f64,
        /// The next frame (time in seconds, RGB32 bytes), read ahead.
        pub pending: Option<(f64, Vec<u8>)>,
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

        /// Reads the next frame into `pending` (None at the end).
        pub fn read_next(&mut self) {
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
        pub fn to_rgb(&self, src: &[u8], out: &mut Vec<u8>) {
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

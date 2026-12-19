//! The movies' decoder on macOS: the system's own (movie.rs has the rest).
//! VideoToolbox decodes the pictures, AudioToolbox the sound, both from the
//! file in memory (nothing is written to disk) and through their C functions,
//! all there since macOS 10.10 (the app asks for 11).

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use crate::{movie, mp4};

type Ref = *const c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct CMTime {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
}

/// VTDecompressionOutputCallbackRecord
#[repr(C)]
struct OutputCallback {
    call: extern "C" fn(*mut c_void, *mut c_void, i32, u32, Ref, CMTime, CMTime),
    refcon: *mut c_void,
}

/// AudioStreamBasicDescription
#[repr(C)]
#[derive(Default)]
struct AudioFormat {
    rate: f64,
    id: u32,
    flags: u32,
    packet_bytes: u32,
    packet_frames: u32,
    frame_bytes: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}

#[repr(C)]
struct AudioBuffer {
    channels: u32,
    bytes: u32,
    data: *mut c_void,
}

/// AudioBufferList with one buffer
#[repr(C)]
struct AudioBufferList {
    count: u32,
    buffer: AudioBuffer,
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    fn CFRelease(o: Ref);
    fn CFNumberCreate(alloc: Ref, kind: isize, value: *const c_void) -> Ref;
    fn CFDictionaryCreate(alloc: Ref, keys: *const Ref, values: *const Ref, n: isize, key_calls: *const c_void, value_calls: *const c_void) -> Ref;
}

#[link(name = "CoreVideo", kind = "framework")]
extern "C" {
    static kCVPixelBufferPixelFormatTypeKey: Ref;
    fn CVPixelBufferLockBaseAddress(b: Ref, flags: u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(b: Ref, flags: u64) -> i32;
    fn CVPixelBufferGetPixelFormatType(b: Ref) -> u32;
    fn CVPixelBufferGetWidth(b: Ref) -> usize;
    fn CVPixelBufferGetHeight(b: Ref) -> usize;
    fn CVPixelBufferGetBaseAddressOfPlane(b: Ref, plane: usize) -> *const u8;
    fn CVPixelBufferGetBytesPerRowOfPlane(b: Ref, plane: usize) -> usize;
}

#[link(name = "CoreMedia", kind = "framework")]
extern "C" {
    fn CMVideoFormatDescriptionCreateFromH264ParameterSets(alloc: Ref, n: usize, sets: *const *const u8, sizes: *const usize, nal_len: i32, out: *mut Ref) -> i32;
    fn CMBlockBufferCreateWithMemoryBlock(alloc: Ref, mem: *mut c_void, len: usize, mem_alloc: Ref, source: *const c_void, at: usize, data_len: usize, flags: u32, out: *mut Ref) -> i32;
    fn CMBlockBufferReplaceDataBytes(src: *const c_void, dst: Ref, at: usize, len: usize) -> i32;
    fn CMSampleBufferCreateReady(alloc: Ref, data: Ref, format: Ref, samples: isize, timings: isize, timing: *const c_void, sizes: isize, size: *const usize, out: *mut Ref) -> i32;
}

#[link(name = "VideoToolbox", kind = "framework")]
extern "C" {
    fn VTDecompressionSessionCreate(alloc: Ref, format: Ref, spec: Ref, image: Ref, out: *const OutputCallback, session: *mut Ref) -> i32;
    fn VTDecompressionSessionDecodeFrame(session: Ref, sample: Ref, flags: u32, refcon: *mut c_void, info: *mut u32) -> i32;
    fn VTDecompressionSessionInvalidate(session: Ref);
}

#[link(name = "AudioToolbox", kind = "framework")]
extern "C" {
    fn AudioFileOpenWithCallbacks(
        client: *mut c_void,
        read: extern "C" fn(*mut c_void, i64, u32, *mut c_void, *mut u32) -> i32,
        write: *const c_void,
        size: extern "C" fn(*mut c_void) -> i64,
        set_size: *const c_void,
        hint: u32,
        out: *mut *mut c_void,
    ) -> i32;
    fn AudioFileClose(f: *mut c_void) -> i32;
    fn ExtAudioFileWrapAudioFileID(f: *mut c_void, writing: u8, out: *mut *mut c_void) -> i32;
    fn ExtAudioFileDispose(f: *mut c_void) -> i32;
    fn ExtAudioFileGetProperty(f: *mut c_void, id: u32, size: *mut u32, data: *mut c_void) -> i32;
    fn ExtAudioFileSetProperty(f: *mut c_void, id: u32, size: u32, data: *const c_void) -> i32;
    fn ExtAudioFileRead(f: *mut c_void, frames: *mut u32, buffers: *mut AudioBufferList) -> i32;
}

#[link(name = "objc")]
extern "C" {
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

const fn fourcc(s: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*s)
}

/// Video-range NV12 (kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange).
const NV12: u32 = fourcc(b"420v");

fn ok(what: &str, status: i32) -> Result<(), String> {
    if status == 0 {
        Ok(())
    } else {
        Err(format!("{what}: error {status}"))
    }
}

/// A Core Foundation object of ours, released when dropped.
struct Cf(Ref);

impl Cf {
    /// What a "Create" function gave.
    fn made(what: &str, status: i32, o: Ref) -> Result<Cf, String> {
        ok(what, status)?;
        if o.is_null() {
            return Err(format!("{what}: nothing came out"));
        }
        Ok(Cf(o))
    }
}

impl Drop for Cf {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}

/// What the system's functions autorelease is freed when this is dropped
/// (nothing else would: the game's loop has no pool of its own).
struct Pool(*mut c_void);

impl Pool {
    fn new() -> Pool {
        Pool(unsafe { objc_autoreleasePoolPush() })
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        unsafe { objc_autoreleasePoolPop(self.0) }
    }
}

// ---------------------------------------------------------------- pictures

type Picture = Option<Result<Vec<u8>, String>>;

pub struct Video {
    data: Vec<u8>,
    track: mp4::Track,
    /// The sample read next.
    at: usize,
    format: Cf,
    session: Cf,
    /// Where the decoder's callback leaves the picture: a Box's memory, freed
    /// in `drop`.
    out: *mut Picture,
    end: f64,
    /// The next frame (time in seconds, NV12 bytes), read ahead.
    pending: Option<(f64, Vec<u8>)>,
    failed: Option<String>,
}

impl Drop for Video {
    fn drop(&mut self) {
        let _pool = Pool::new();
        unsafe {
            // No callback comes after this.
            VTDecompressionSessionInvalidate(self.session.0);
            drop(Box::from_raw(self.out));
        }
    }
}

impl Video {
    pub fn open(data: Vec<u8>) -> Result<Video, String> {
        let _pool = Pool::new();
        let track = mp4::h264_track(&data)?;
        let mut v = unsafe {
            let sets: Vec<*const u8> = track.sets.iter().map(|s| s.as_ptr()).collect();
            let sizes: Vec<usize> = track.sets.iter().map(|s| s.len()).collect();
            let mut o = null();
            let st = CMVideoFormatDescriptionCreateFromH264ParameterSets(null(), sets.len(), sets.as_ptr(), sizes.as_ptr(), track.nal_len as i32, &mut o);
            let format = Cf::made("H.264 format", st, o)?;
            let number = CFNumberCreate(null(), 3 /* SInt32 */, &NV12 as *const u32 as _);
            let number = Cf::made("number", 0, number)?;
            let image = CFDictionaryCreate(null(), &kCVPixelBufferPixelFormatTypeKey, &number.0, 1, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
            let image = Cf::made("picture format", 0, image)?;
            let out: *mut Picture = Box::into_raw(Box::new(None));
            let call = OutputCallback { call: decoded, refcon: out as _ };
            let mut o = null();
            let st = VTDecompressionSessionCreate(null(), format.0, null(), image.0, &call, &mut o);
            match Cf::made("H.264 decoder", st, o) {
                Ok(session) => Video { data, track, at: 0, format, session, out, end: 0.0, pending: None, failed: None },
                Err(e) => {
                    drop(Box::from_raw(out));
                    return Err(e);
                }
            }
        };
        movie::Video::read_next(&mut v);
        match v.failed.take() {
            Some(e) => Err(e),
            None => Ok(v),
        }
    }

    /// Decodes sample `i` to NV12.
    fn decode(&mut self, i: usize) -> Result<Vec<u8>, String> {
        let _pool = Pool::new();
        let s = &self.track.samples[i];
        let bytes = &self.data[s.offset..s.offset + s.len];
        if !mp4::whole(bytes, self.track.nal_len) {
            return Err("damaged data".into());
        }
        unsafe {
            let mut o = null();
            // Memory of the block's own (flag 1: allocated now).
            let st = CMBlockBufferCreateWithMemoryBlock(null(), null_mut(), s.len, null(), null(), 0, s.len, 1, &mut o);
            let block = Cf::made("block", st, o)?;
            ok("block", CMBlockBufferReplaceDataBytes(bytes.as_ptr() as _, block.0, 0, s.len))?;
            let mut o = null();
            let st = CMSampleBufferCreateReady(null(), block.0, self.format.0, 1, 0, null(), 1, &s.len, &mut o);
            let sample = Cf::made("sample", st, o)?;
            *self.out = None;
            // Without the asynchronous flag the callback has run when this returns.
            ok("H.264 decoder", VTDecompressionSessionDecodeFrame(self.session.0, sample.0, 0, null_mut(), null_mut()))?;
            (*self.out).take().unwrap_or_else(|| Err("no picture came out".into()))
        }
    }
}

/// VideoToolbox's output: copies the picture out.
extern "C" fn decoded(refcon: *mut c_void, _: *mut c_void, status: i32, _info: u32, image: Ref, _pts: CMTime, _dur: CMTime) {
    // SAFETY: the Video's `out`, freed after its session is invalidated, and
    // only read once the decoding call has returned.
    unsafe { *(refcon as *mut Picture) = Some(ok("H.264 decoder", status).and_then(|_| copy_nv12(image))) };
}

/// The picture's two planes, rows packed.
unsafe fn copy_nv12(image: Ref) -> Result<Vec<u8>, String> {
    if image.is_null() {
        return Err("no picture came out".into());
    }
    if CVPixelBufferGetPixelFormatType(image) != NV12 {
        return Err("the decoder gave another picture format".into());
    }
    ok("picture", CVPixelBufferLockBaseAddress(image, 1 /* read only */))?;
    let (w, h) = (CVPixelBufferGetWidth(image), CVPixelBufferGetHeight(image));
    let mut v = Vec::with_capacity(movie::nv12_len(w, h));
    for (plane, row, rows) in [(0, w, h), (1, w.div_ceil(2) * 2, h.div_ceil(2))] {
        let (p, pitch) = (CVPixelBufferGetBaseAddressOfPlane(image, plane), CVPixelBufferGetBytesPerRowOfPlane(image, plane));
        if !p.is_null() && pitch >= row {
            for y in 0..rows {
                v.extend_from_slice(std::slice::from_raw_parts(p.add(y * pitch), row));
            }
        }
    }
    CVPixelBufferUnlockBaseAddress(image, 1);
    Ok(v)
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
        let (w, h) = self.track.size;
        match self.decode(self.at) {
            Ok(p) if p.len() == movie::nv12_len(w as usize, h as usize) => {
                self.at += 1;
                self.end = end;
                self.pending = Some((time, p));
            }
            Ok(_) => self.failed = Some("the decoder gave another picture size".into()),
            Err(e) => self.failed = Some(format!("{e}, at {time:.1} s")),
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

extern "C" fn read_bytes(client: *mut c_void, at: i64, want: u32, buf: *mut c_void, got: *mut u32) -> i32 {
    // SAFETY: `client` is the `data` of `sound`, alive as long as the file is open.
    unsafe {
        let data = *(client as *const &[u8]);
        let from = usize::try_from(at).unwrap_or(usize::MAX).min(data.len());
        let n = (want as usize).min(data.len() - from);
        std::ptr::copy_nonoverlapping(data.as_ptr().add(from), buf as *mut u8, n);
        *got = n as u32;
    }
    0
}

extern "C" fn byte_count(client: *mut c_void) -> i64 {
    // SAFETY: as in `read_bytes`.
    let data = unsafe { *(client as *const &[u8]) };
    data.len() as i64
}

/// The file, and the reader that decodes it.
struct SoundFile {
    file: *mut c_void,
    reader: *mut c_void,
}

impl Drop for SoundFile {
    fn drop(&mut self) {
        unsafe {
            if !self.reader.is_null() {
                ExtAudioFileDispose(self.reader);
            }
            AudioFileClose(self.file);
        }
    }
}

/// The whole sound track as 16-bit PCM at its own rate.
pub fn sound(data: &[u8]) -> Result<movie::Sound, String> {
    let _pool = Pool::new();
    unsafe {
        let client = &data as *const &[u8] as *mut c_void;
        let mut file = null_mut();
        ok("sound track", AudioFileOpenWithCallbacks(client, read_bytes, null(), byte_count, null(), fourcc(b"mp4f"), &mut file))?;
        let mut f = SoundFile { file, reader: null_mut() };
        ok("sound reader", ExtAudioFileWrapAudioFileID(f.file, 0, &mut f.reader))?;
        let (mut from, mut size) = (AudioFormat::default(), std::mem::size_of::<AudioFormat>() as u32);
        ok("sound format", ExtAudioFileGetProperty(f.reader, fourcc(b"ffmt"), &mut size, &mut from as *mut _ as _))?;
        let ch = from.channels;
        if !(8000.0..=192_000.0).contains(&from.rate) || !(1..=8).contains(&ch) {
            return Err(format!("sound format: {} Hz, {ch} channels", from.rate));
        }
        // Signed (4), packed (8), interleaved.
        let want = AudioFormat { rate: from.rate, id: fourcc(b"lpcm"), flags: 12, packet_bytes: 2 * ch, packet_frames: 1, frame_bytes: 2 * ch, channels: ch, bits: 16, reserved: 0 };
        ok("PCM output", ExtAudioFileSetProperty(f.reader, fourcc(b"cfmt"), std::mem::size_of::<AudioFormat>() as u32, &want as *const _ as _))?;
        const CHUNK: u32 = 8192;
        let mut buf = vec![0i16; (CHUNK * ch) as usize];
        let mut pcm = Vec::new();
        loop {
            let mut frames = CHUNK;
            let mut list = AudioBufferList { count: 1, buffer: AudioBuffer { channels: ch, bytes: CHUNK * ch * 2, data: buf.as_mut_ptr() as _ } };
            // A damaged track keeps what came out before the damage.
            if ExtAudioFileRead(f.reader, &mut frames, &mut list) != 0 || frames == 0 {
                break;
            }
            pcm.extend_from_slice(&buf[..(frames.min(CHUNK) * ch) as usize]);
        }
        if pcm.is_empty() {
            return Err("no sound decoded".into());
        }
        Ok((pcm, from.rate.round() as u32, ch))
    }
}

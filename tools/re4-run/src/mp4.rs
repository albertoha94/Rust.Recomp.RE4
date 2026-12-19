//! The picture track of an MP4 file in memory: where each H.264 sample is,
//! when it is shown, and the decoder's parameter sets. For movie_mac.rs:
//! VideoToolbox decodes samples but reads no files. movie_linux.rs takes the
//! times from here, and what a damaged file is (FFmpeg reads the file itself).
//!
//! Only what the game's movies use: one `avc1` track, samples shown in the
//! order they are stored (H.264 Baseline has no other), an edit list that
//! starts at 0. Anything else, or a damaged file, is an error.

pub struct Sample {
    pub offset: usize,
    pub len: usize,
    /// When it is shown and for how long, in seconds.
    pub time: f64,
    pub duration: f64,
}

pub struct Track {
    pub size: (u32, u32),
    /// Bytes of the length in front of each NAL unit (1, 2 or 4).
    pub nal_len: usize,
    /// The parameter sets (SPS, then PPS).
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub sets: Vec<Vec<u8>>,
    pub samples: Vec<Sample>,
}

fn be(d: &[u8], at: usize, n: usize) -> Result<usize, String> {
    let b = at.checked_add(n).and_then(|e| d.get(at..e)).ok_or("the file is damaged (a box is too short)")?;
    Ok(b.iter().fold(0, |v, &x| v << 8 | x as usize))
}

/// The boxes in `d`: (type, content).
fn boxes(d: &[u8]) -> Result<Vec<(&[u8], &[u8])>, String> {
    let (mut v, mut at) = (Vec::new(), 0);
    while at + 8 <= d.len() {
        let (mut n, mut head) = (be(d, at, 4)?, 8);
        if n == 1 {
            (n, head) = (be(d, at + 8, 8)?, 16);
        } else if n == 0 {
            n = d.len() - at;
        }
        let body = at.checked_add(n).filter(|_| n >= head).and_then(|e| d.get(at + head..e));
        v.push((&d[at + 4..at + 8], body.ok_or("the file is cut short or damaged")?));
        at += n;
    }
    Ok(v)
}

/// The box at `path` inside `d` (the first one of each name).
fn find<'a>(mut d: &'a [u8], path: &[&str]) -> Result<&'a [u8], String> {
    for name in path {
        d = boxes(d)?.into_iter().find(|b| b.0 == name.as_bytes()).ok_or_else(|| format!("no '{name}' box"))?.1;
    }
    Ok(d)
}

/// A table of `n` numbers of `w` bytes at `at`, `step` bytes apart.
fn table(d: &[u8], at: usize, n: usize, step: usize, w: usize) -> Result<Vec<usize>, String> {
    // The last one is checked first: a damaged count must not ask for gigabytes.
    if n > 0 {
        be(d, (n - 1).checked_mul(step).and_then(|o| o.checked_add(at)).ok_or("the file is damaged (a table's length)")?, w)?;
    }
    (0..n).map(|i| be(d, at + i * step, w)).collect()
}

/// The first H.264 track of the file.
pub fn h264_track(file: &[u8]) -> Result<Track, String> {
    let traks = boxes(find(file, &["moov"])?)?;
    let mdia = traks
        .iter()
        .filter(|b| b.0 == b"trak")
        .filter_map(|b| find(b.1, &["mdia"]).ok())
        .find(|m| find(m, &["hdlr"]).is_ok_and(|h| h.get(8..12) == Some(b"vide")))
        .ok_or("no picture track")?;
    let mdhd = find(mdia, &["mdhd"])?;
    let scale = be(mdhd, if be(mdhd, 0, 1)? == 1 { 20 } else { 12 }, 4)?.max(1) as f64;
    let stbl = find(mdia, &["minf", "stbl"])?;

    // avc1: 78 bytes of its own, then boxes.
    let avc1 = find(find(stbl, &["stsd"])?.get(8..).unwrap_or(&[]), &["avc1"])?;
    let size = (be(avc1, 24, 2)? as u32, be(avc1, 26, 2)? as u32);
    if size.0 == 0 || size.1 == 0 {
        return Err("the picture has no size".into());
    }
    let avcc = find(avc1.get(78..).unwrap_or(&[]), &["avcC"])?;
    let nal_len = (be(avcc, 4, 1)? & 3) + 1;
    let (mut sets, mut at) = (Vec::new(), 5);
    for mask in [0x1f, 0xff] {
        let n = be(avcc, at, 1)? & mask;
        at += 1;
        for _ in 0..n {
            let len = be(avcc, at, 2)?;
            be(avcc, at + 2, len)?;
            sets.push(avcc[at + 2..at + 2 + len].to_vec());
            at += 2 + len;
        }
        if n == 0 {
            return Err("no H.264 parameter sets".into());
        }
    }

    if let Ok(ctts) = find(stbl, &["ctts"]) {
        if table(ctts, 12, be(ctts, 4, 4)?, 8, 4)?.iter().any(|&o| o != 0) {
            return Err("frames out of order aren't supported".into());
        }
    }
    let stsz = find(stbl, &["stsz"])?;
    let (fixed, count) = (be(stsz, 4, 4)?, be(stsz, 8, 4)?);
    let sizes = match fixed {
        0 => table(stsz, 12, count, 4, 4)?,
        _ if count > file.len() / fixed => return Err("the file is cut short or damaged".into()),
        _ => vec![fixed; count],
    };
    let chunks = match find(stbl, &["stco"]) {
        Ok(b) => table(b, 8, be(b, 4, 4)?, 4, 4)?,
        Err(_) => {
            let b = find(stbl, &["co64"])?;
            table(b, 8, be(b, 4, 4)?, 8, 8)?
        }
    };
    let stsc = find(stbl, &["stsc"])?;
    let n = be(stsc, 4, 4)?;
    let first = table(stsc, 8, n, 12, 4)?;
    let per = table(stsc, 12, n, 12, 4)?;
    let stts = find(stbl, &["stts"])?;
    let n = be(stts, 4, 4)?;
    let mut times = table(stts, 8, n, 8, 4)?.into_iter().zip(table(stts, 12, n, 8, 4)?);

    let mut samples = Vec::with_capacity(sizes.len());
    let mut sizes = sizes.into_iter();
    let (mut run, mut run_left, mut delta, mut ticks) = (0, 0, 0, 0u64);
    for (c, &chunk) in chunks.iter().enumerate() {
        while first.get(run + 1).is_some_and(|&f| c + 1 >= f) {
            run += 1;
        }
        let mut offset = chunk;
        for len in sizes.by_ref().take(per.get(run).copied().unwrap_or(0)) {
            while run_left == 0 {
                (run_left, delta) = times.next().ok_or("the file is damaged (frames without a time)")?;
            }
            run_left -= 1;
            let end = offset.checked_add(len).filter(|&e| e <= file.len()).ok_or("the file is cut short")?;
            samples.push(Sample { offset, len, time: ticks as f64 / scale, duration: delta as f64 / scale });
            offset = end;
            ticks += delta as u64;
        }
    }
    if samples.is_empty() || sizes.next().is_some() {
        return Err("the file is damaged (frames without a place)".into());
    }
    Ok(Track { size, nal_len, sets, samples })
}

/// Whether a sample is made of whole NAL units (damaged data mostly isn't).
pub fn whole(sample: &[u8], nal_len: usize) -> bool {
    let mut at = 0;
    while at < sample.len() {
        match be(sample, at, nal_len) {
            Ok(n) if n > 0 && n <= sample.len() - at - nal_len => at += nal_len + n,
            _ => return false,
        }
    }
    at > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bx(name: &str, body: &[u8]) -> Vec<u8> {
        [&(body.len() as u32 + 8).to_be_bytes()[..], name.as_bytes(), body].concat()
    }

    fn words(w: &[u32]) -> Vec<u8> {
        w.iter().flat_map(|v| v.to_be_bytes()).collect()
    }

    /// A file of 5 samples in chunks of 2, 2 and 1: the sound's `trak` first,
    /// a 600-tick clock, 20 ticks a frame.
    fn file(sizes: [u32; 5], ctts: Option<u32>) -> Vec<u8> {
        let build = |data_at: u32| {
            let mut avc1 = vec![0; 78];
            avc1[24..28].copy_from_slice(&[0x01, 0xe0, 0x01, 0x40]);
            avc1.extend(bx("avcC", &[1, 0x42, 0xe0, 0x15, 0xff, 0xe1, 0, 3, 0x67, 1, 2, 1, 0, 2, 0x68, 3]));
            let chunks = [data_at, data_at + sizes[0] + sizes[1], data_at + sizes[..4].iter().sum::<u32>()];
            let mut stbl = [
                bx("stsd", &[words(&[0, 1]), bx("avc1", &avc1)].concat()),
                bx("stts", &words(&[0, 1, 5, 20])),
                bx("stsc", &words(&[0, 2, 1, 2, 1, 3, 1, 1])),
                bx("stsz", &[words(&[0, 0, 5]), words(&sizes)].concat()),
                bx("stco", &words(&[0, 3, chunks[0], chunks[1], chunks[2]])),
            ]
            .concat();
            if let Some(o) = ctts {
                stbl.extend(bx("ctts", &words(&[0, 1, 5, o])));
            }
            let trak = |kind: &str, rest: Vec<u8>| {
                let hdlr = [&[0; 8][..], kind.as_bytes(), &[0; 12]].concat();
                bx("trak", &bx("mdia", &[bx("mdhd", &words(&[0, 0, 0, 600, 100, 0])), bx("hdlr", &hdlr), rest].concat()))
            };
            let video = trak("vide", bx("minf", &bx("stbl", &stbl)));
            [bx("ftyp", b"mp42"), bx("moov", &[trak("soun", vec![]), video].concat())].concat()
        };
        let data_at = build(0).len() as u32 + 8;
        let data: Vec<u8> = sizes.iter().enumerate().flat_map(|(i, &n)| vec![i as u8; n as usize]).collect();
        [build(data_at), bx("mdat", &data)].concat()
    }

    #[test]
    fn samples_of_a_file() {
        let d = file([3, 1, 4, 1, 5], None);
        let t = h264_track(&d).unwrap();
        assert_eq!((t.size, t.nal_len), ((480, 320), 4));
        assert_eq!(t.sets, [vec![0x67, 1, 2], vec![0x68, 3]]);
        assert_eq!(t.samples.len(), 5);
        for (i, (s, n)) in t.samples.iter().zip([3, 1, 4, 1, 5]).enumerate() {
            assert_eq!(d[s.offset..s.offset + s.len], vec![i as u8; n]);
            assert!((s.time - i as f64 / 30.0).abs() < 1e-9 && (s.duration - 1.0 / 30.0).abs() < 1e-9);
        }
    }

    #[test]
    fn reordered_frames_are_refused() {
        assert!(h264_track(&file([3, 1, 4, 1, 5], Some(0))).is_ok());
        assert!(h264_track(&file([3, 1, 4, 1, 5], Some(20))).is_err());
    }

    /// Cut anywhere, or with any byte of it changed: an error or a track whose
    /// samples are inside the file, never a panic.
    #[test]
    fn damaged_files() {
        let d = file([3, 1, 4, 1, 5], None);
        for n in 0..d.len() {
            assert!(h264_track(&d[..n]).is_err(), "cut at {n}");
        }
        for i in 0..d.len() {
            for x in [0x01, 0x80, 0xff] {
                let mut d = d.clone();
                d[i] ^= x;
                if let Ok(t) = h264_track(&d) {
                    assert!(t.samples.iter().all(|s| s.offset + s.len <= d.len()));
                }
            }
        }
    }

    #[test]
    fn whole_nal_units() {
        assert!(whole(&[0, 0, 0, 2, 9, 9, 0, 0, 0, 1, 9], 4));
        for bad in [&[][..], &[0, 0, 0, 3, 9, 9], &[0, 0, 0, 0], &[0, 0, 0, 1, 9, 0], &[0xff, 0xff, 0xff, 0xff, 1]] {
            assert!(!whole(bad, 4));
        }
    }
}

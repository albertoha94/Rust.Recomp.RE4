//! Real-ESRGAN upscaling of the game's images, part of a release's setup.
//!
//! `re4-run <build> --prepare-textures` (run by re4-prepare after linking):
//!  1. saves the game's 2D and 3D images from the .ipa to `textures/dump`
//!     (mcts.rs);
//!  2. upscales **all of them** into `textures/load`, with the Real-ESRGAN
//!     in `realesrgan/` next to the exe (or --realesrgan=<folder>): the ones
//!     tools/textures.txt lists with the model of their kind (as in
//!     tools/upscale-textures.ps1); `sharp` images are only copied (the port
//!     enlarges them when loading) and `skip` ones are left as they are (they
//!     came out wrong). Images not listed (most of the stages, characters and
//!     items of later chapters) get `realesrgan-x4plus`, or are copied as
//!     `sharp` when tiny (64 or less on both sides: the AI invents detail);
//!  3. writes `textures/upscaled-all-v2.txt`, the marker the launcher checks:
//!     setup is done once it exists. Then `dump` is deleted. (Earlier builds
//!     did only the listed images and wrote `upscaled.txt`: with the new
//!     marker setup runs again, and only the images not in `load` yet are
//!     done.)
//!
//! When Real-ESRGAN can't run (no Vulkan GPU, say), the marker still gets
//! written and says so: the port's own upscaler (textures.rs) enlarges the
//! 2D images at run time and the 3D ones stay as they were.
//!
//! The two 2D images made at run time (text sheets) aren't in the .ipa: the
//! first time the game uploads one, `later` upscales it in the background,
//! and it loads from the next launch on.
//!
//! Progress goes to stdout as `progress <0..1> <text>` (re4-prepare passes
//! it on to the launcher). The images are made from the user's own game and
//! stay in their game folder.

use crate::textures::Kind;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

pub const MARKER: &str = "upscaled-all-v2.txt";

/// What textures.txt says to do with an image.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Job {
    Ai(&'static str, &'static str),
    Copy,
}

fn job(kind: &str) -> Option<Job> {
    Some(match kind {
        "ui" => Job::Ai("realesrgan-x4plus-anime", ""),
        "photo" | "model" => Job::Ai("realesrgan-x4plus", ""),
        "font" => Job::Ai("realesrgan-x4plus", ".font"),
        "sharp" => Job::Copy,
        _ => return None,
    })
}

/// tools/textures.txt's `skip` images: left as the game has them.
fn skipped() -> HashSet<u64> {
    include_str!("../../textures.txt")
        .lines()
        .filter_map(|l| {
            let mut it = l.split('#').next()?.split_whitespace();
            let h = u64::from_str_radix(it.next()?, 16).ok()?;
            (it.next()? == "skip").then_some(h)
        })
        .collect()
}

/// An image textures.txt doesn't list, from its dumped name
/// `<hash>_<w>x<h>[_pvrtc].png`: tiny ones are enlarged by the port itself,
/// the others go through the general model.
fn unlisted_job(name: &str) -> Job {
    let size = name.get(17..).and_then(|r| r.split(['_', '.']).next()).and_then(|wh| wh.split_once('x'));
    let tiny = size.and_then(|(w, h)| Some(w.parse::<u32>().ok()?.max(h.parse::<u32>().ok()?))).is_some_and(|m| m <= 64);
    if tiny {
        Job::Copy
    } else {
        Job::Ai("realesrgan-x4plus", "")
    }
}

/// tools/textures.txt: hash -> job (2D and 3D).
fn list() -> HashMap<u64, Job> {
    include_str!("../../textures.txt")
        .lines()
        .filter_map(|l| {
            let l = l.split('#').next()?.trim();
            let mut it = l.split_whitespace();
            let h = u64::from_str_radix(it.next()?, 16).ok()?;
            Some((h, job(it.next()?)?))
        })
        .collect()
}

/// The file name in `load/` for a dumped `<hash>_<w>x<h>[_pvrtc].png`.
fn out_name(dump_name: &str, j: Job) -> String {
    let base = dump_name.strip_suffix(".png").unwrap_or(dump_name);
    match j {
        Job::Ai(_, "") => dump_name.to_string(),
        Job::Ai(_, tag) => format!("{base}{tag}.png"),
        Job::Copy => format!("{base}.sharp.png"),
    }
}

/// Real-ESRGAN's exe: --realesrgan=<folder>, RE4_REALESRGAN, or
/// `realesrgan/` next to this exe.
pub fn tool(arg: Option<&str>) -> Option<PathBuf> {
    let dir = arg
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("RE4_REALESRGAN").map(PathBuf::from))
        .or_else(|| Some(std::env::current_exe().ok()?.parent()?.join("realesrgan")))?;
    let exe = dir.join(if cfg!(windows) { "realesrgan-ncnn-vulkan.exe" } else { "realesrgan-ncnn-vulkan" });
    exe.is_file().then_some(exe)
}

/// `\\?\D:\x` -> `D:\x`. In Windows' verbatim form `/` is not a separator,
/// and Real-ESRGAN adds `/<name>` to a folder it is given: with the game
/// folder setup 0.1.0 passed (from `canonicalize`), every batch read no
/// image ("decode image ... failed") and still exited 0.
fn plain(p: PathBuf) -> PathBuf {
    match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => p,
    }
}

/// One image through Real-ESRGAN (4x); written next to `out` first, then
/// moved there, so a half-written file is never loaded.
fn upscale(exe: &Path, model: &str, src: &Path, out: &Path) -> Result<(), String> {
    // It runs in its own folder (where its models are): paths from here must be absolute.
    let abs = |p: &Path| std::path::absolute(p).map(plain).map_err(|e| format!("{}: {e}", p.display()));
    let (exe, src, out) = (abs(exe)?, abs(src)?, abs(out)?);
    let (exe, src, out) = (exe.as_path(), src.as_path(), out.as_path());
    let tmp = out.with_extension("part.png");
    let _ = std::fs::remove_file(&tmp);
    let mut cmd = Command::new(exe);
    cmd.arg("-i").arg(src).arg("-o").arg(&tmp).args(["-n", model, "-s", "4", "-f", "png"]);
    cmd.current_dir(exe.parent().unwrap());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let r = cmd.output().map_err(|e| format!("{}: {e}", exe.display()))?;
    if !r.status.success() || !tmp.is_file() {
        let _ = std::fs::remove_file(&tmp);
        let err = String::from_utf8_lossy(&r.stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty() && !l.contains('%')).unwrap_or("no output");
        return Err(format!("exit {:?}: {}", r.status.code(), last.trim()));
    }
    std::fs::rename(&tmp, out).map_err(|e| e.to_string())
}

/// Images through Real-ESRGAN in one run: copied into `work/in` under their
/// final names, upscaled into `work/out`, then moved into place. `tick` gets
/// how many are done while it runs. Returns (done, failed).
fn upscale_many(exe: &Path, model: &str, batch: &[(&PathBuf, &PathBuf)], work: &Path, tick: impl Fn(usize)) -> (usize, usize) {
    let (dir_in, dir_out) = (work.join("in"), work.join("out"));
    let _ = std::fs::remove_dir_all(work);
    if std::fs::create_dir_all(&dir_in).and_then(|_| std::fs::create_dir_all(&dir_out)).is_err() {
        return (0, batch.len());
    }
    let name = |out: &Path| out.file_name().unwrap().to_os_string();
    for (src, out) in batch {
        let _ = std::fs::copy(src, dir_in.join(name(out)));
    }
    let run = || -> Result<(), String> {
        let abs = |p: &Path| std::path::absolute(p).map(plain).map_err(|e| format!("{}: {e}", p.display()));
        let (exe, i, o) = (abs(exe)?, abs(&dir_in)?, abs(&dir_out)?);
        let mut cmd = Command::new(&exe);
        cmd.arg("-i").arg(&i).arg("-o").arg(&o).args(["-n", model, "-s", "4", "-f", "png"]);
        cmd.current_dir(exe.parent().unwrap());
        cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = cmd.spawn().map_err(|e| format!("{}: {e}", exe.display()))?;
        let mut last = usize::MAX;
        loop {
            if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
                return if st.success() { Ok(()) } else { Err(format!("exit {:?}", st.code())) };
            }
            // The newest file may still be being written: not counted.
            let n = std::fs::read_dir(&o).map_or(0, |d| d.count()).saturating_sub(1);
            if n != last {
                last = n;
                tick(n);
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    };
    if let Err(e) = run() {
        println!("textures: Real-ESRGAN ({model}, {} images): {e}", batch.len());
    }
    // Whatever came out whole is kept (a failed run may still have done most).
    let (mut ok, mut bad) = (0, 0);
    for (_, out) in batch {
        match std::fs::rename(dir_out.join(name(out)), out) {
            Ok(()) => ok += 1,
            Err(_) => {
                println!("textures: {}: not upscaled", out.display());
                bad += 1;
            }
        }
    }
    let _ = std::fs::remove_dir_all(work);
    if ok == 0 && bad > 0 {
        println!("textures: Real-ESRGAN ({model}) made none of its {bad} images");
    }
    (ok, bad)
}

fn progress(f: f64, text: &str) {
    use std::io::Write;
    println!("progress {:.3} {text}", f.clamp(0.0, 1.0));
    let _ = std::io::stdout().flush();
}

/// `--prepare-textures`. `fs` holds the mounted .ipa.
pub fn prepare(fs: &mut crate::fs::Fs, build: &Path, tool_arg: Option<&str>) -> Result<(), String> {
    let dir = build.join("textures");
    let dump = dir.join("dump");
    let load = dir.join("load");
    let marker = dir.join(MARKER);
    let _ = std::fs::remove_file(&marker);
    std::fs::create_dir_all(&load).map_err(|e| format!("{}: {e}", load.display()))?;
    progress(0.0, "Reading the game's images");
    let n = crate::mcts::extract(fs, &dump);
    println!("textures: saved {n} images from the .ipa");
    let jobs = list();
    let skip = skipped();
    let mut all = 0;
    let mut todo: Vec<(PathBuf, PathBuf, Job)> = Vec::new();
    let mut found = HashSet::new();
    for e in std::fs::read_dir(&dump).map_err(|e| e.to_string())?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(h) = name.get(..16).and_then(|s| u64::from_str_radix(s, 16).ok()) else { continue };
        if skip.contains(&h) {
            continue;
        }
        let j = match jobs.get(&h) {
            Some(&j) => {
                found.insert(h);
                j
            }
            None => {
                all += 1;
                unlisted_job(&name)
            }
        };
        let out = load.join(out_name(&name, j));
        if !out.is_file() {
            todo.push((e.path(), out, j));
        }
    }
    // Small ones first: a 4x of a 1024 atlas takes the longest.
    todo.sort_by_key(|(p, _, _)| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0));
    let exe = tool(tool_arg);
    let mut broken: Option<String> = match &exe {
        Some(e) => {
            println!("textures: Real-ESRGAN {}", e.display());
            None
        }
        None => Some("Real-ESRGAN not found (realesrgan/ next to re4-run)".into()),
    };
    let (mut done, mut failed) = (0, 0);
    let total = todo.len().max(1);
    let say = |n: usize| progress(0.05 + 0.95 * n as f64 / total as f64, &format!("Upscaling the game's images ({n} of {})", todo.len()));
    // The small pictures: copied (the port enlarges them when loading).
    for (src, out, _) in todo.iter().filter(|t| t.2 == Job::Copy) {
        match std::fs::copy(src, out) {
            Ok(_) => done += 1,
            Err(e) => {
                println!("textures: {}: {e}", src.display());
                failed += 1;
            }
        }
    }
    let ai: Vec<&(PathBuf, PathBuf, Job)> = todo.iter().filter(|t| t.2 != Job::Copy).collect();
    // The smallest one alone first: whether Real-ESRGAN runs here at all.
    if let (Some(exe), Some((src, out, Job::Ai(model, _))), None) = (&exe, ai.first(), &broken) {
        say(done + failed);
        match upscale(exe, model, src, out) {
            Ok(()) => done += 1,
            Err(e) => {
                println!("textures: {}: {e}", src.display());
                failed += 1;
                broken = Some(format!("Real-ESRGAN could not run ({e})"));
            }
        }
    }
    // The rest, one run per model over a folder of them: starting
    // Real-ESRGAN and loading its model took longer (about 3 s) than
    // upscaling a small image, and setup did it once per image.
    if let (Some(exe), None) = (&exe, &broken) {
        for model in ["realesrgan-x4plus-anime", "realesrgan-x4plus"] {
            let batch: Vec<(&PathBuf, &PathBuf)> =
                ai.iter().skip(1).filter(|t| matches!(t.2, Job::Ai(m, _) if m == model)).map(|t| (&t.0, &t.1)).collect();
            if batch.is_empty() {
                continue;
            }
            let base = done + failed;
            let (ok, bad) = upscale_many(exe, model, &batch, &dir.join("batch"), |n| say(base + n));
            done += ok;
            failed += bad;
        }
    } else {
        failed += ai.len().saturating_sub(1);
    }
    say(done + failed);
    let missing = jobs.len() - found.len();
    let mut text = format!(
        "# Made by re4-run {} --prepare-textures. Delete this file to have setup upscale again.\nupscaled {done}, failed {failed}, already there {}, not in textures.txt {all}, left as they are {}, made at run time {missing}\n",
        env!("CARGO_PKG_VERSION"),
        found.len() + all - todo.len(),
        skip.len()
    );
    if let Some(b) = &broken {
        text += &format!("real-esrgan: off: {b}\n");
        println!("textures: {b}: the port's own upscaler is used for the 2D images");
    }
    std::fs::write(&marker, &text).map_err(|e| format!("{}: {e}", marker.display()))?;
    let _ = std::fs::remove_dir_all(&dump);
    print!("textures: {text}");
    progress(1.0, "Images upscaled");
    Ok(())
}

/// Hashes being upscaled in the background this run.
static LATER: Mutex<Option<(PathBuf, PathBuf, HashSet<u64>)>> = Mutex::new(None);

/// At start: background upscaling is on when setup upscaled with Real-ESRGAN
/// and the tool is there.
pub fn init(build: &Path) {
    let dir = build.join("textures");
    let Ok(m) = std::fs::read_to_string(dir.join(MARKER)) else { return };
    if m.contains("real-esrgan: off") {
        return;
    }
    if let Some(exe) = tool(None) {
        *LATER.lock().unwrap() = Some((exe, dir, HashSet::new()));
    }
}

/// A listed 2D image the game uploaded with no file in `load/` (pixels RGBA):
/// upscale it in the background, for the next launch.
pub fn later(key: u64, kind: Kind, w: u32, h: u32, px: &[u8]) {
    let mut st = LATER.lock().unwrap();
    let Some((exe, dir, started)) = st.as_mut() else { return };
    let j = match kind {
        Kind::Ui => job("ui"),
        Kind::Photo => job("photo"),
        Kind::Font => job("font"),
        Kind::Sharp => job("sharp"),
    };
    let Some(j) = j else { return };
    if !started.insert(key) {
        return;
    }
    let (exe, dir) = (exe.clone(), dir.clone());
    let name = format!("{key:016x}_{w}x{h}.png");
    let png = crate::textures::png_write(w, h, px);
    std::thread::spawn(move || {
        let tmp = dir.join("dump");
        let _ = std::fs::create_dir_all(&tmp);
        let src = tmp.join(&name);
        let out = dir.join("load").join(out_name(&name, j));
        let r = std::fs::write(&src, png).map_err(|e| e.to_string()).and_then(|_| match j {
            Job::Copy => std::fs::copy(&src, &out).map(|_| ()).map_err(|e| e.to_string()),
            Job::Ai(model, _) => upscale(&exe, model, &src, &out),
        });
        let _ = std::fs::remove_file(&src);
        match r {
            Ok(()) => println!("textures: upscaled {name} for the next start"),
            Err(e) => println!("textures: {name}: {e}"),
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn plain_paths() {
        use std::path::PathBuf;
        let p = |s: &str| super::plain(PathBuf::from(s));
        assert_eq!(p(r"\\?\D:\Games\Recomp Library\game"), PathBuf::from(r"D:\Games\Recomp Library\game"));
        // Not a drive path: left as it is.
        assert_eq!(p(r"\\?\UNC\server\share"), PathBuf::from(r"\\?\UNC\server\share"));
        assert_eq!(p(r"D:\x"), PathBuf::from(r"D:\x"));
    }

    #[test]
    fn names_and_list() {
        use super::{skipped, unlisted_job, Job};
        assert_eq!(super::out_name("00ab_64x64.png", Job::Ai("m", "")), "00ab_64x64.png");
        assert_eq!(super::out_name("00ab_64x64.png", Job::Ai("m", ".font")), "00ab_64x64.font.png");
        assert_eq!(super::out_name("00ab_64x64_pvrtc.png", Job::Copy), "00ab_64x64_pvrtc.sharp.png");
        let l = super::list();
        assert_eq!(l.len(), 24);
        assert_eq!(l[&0x472a77af9c172955], Job::Ai("realesrgan-x4plus", ".font"));
        assert!(!l.contains_key(&0x24d5eb8fbcfa0525) && skipped().contains(&0x24d5eb8fbcfa0525));
        assert_eq!(unlisted_job("0123456789abcdef_64x64.png"), Job::Copy);
        assert_eq!(unlisted_job("0123456789abcdef_512x256_pvrtc.png"), Job::Ai("realesrgan-x4plus", ""));
    }
}

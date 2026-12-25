//! Setup step of a release (RecompLauncher's "prepare", or run by hand): builds
//! the game on the player's PC from their own .ipa. A release holds no game
//! code; this makes it, and it never leaves that PC.
//!
//!   re4-prepare --ipa=<game.ipa> [--out=<folder>] [--jobs=N] [--cc=<compiler>]
//!
//! Next to this exe, the release has re4-analyze(.exe), dylibs/ (touchHLE's
//! open-source ARM libraries), runtime/ (rc_runtime.c, rc_cpu.h) and, on
//! Windows, clang/ (a trimmed llvm-mingw). Into --out (default: game/ next to
//! this exe) it writes:
//!   game.ipa                 a copy of the player's .ipa (the game reads its files at run time)
//!   dylibs/, lib/, recomp/   the libraries, function maps and images.json (paths relative to --out)
//!   rc_game.dll              the recompiled game (librc_game.so on Linux), loaded by re4-run
//!   rc_game.version          which build of the game it is (`BUILD`: a rerun with the same one keeps it)
//!   textures/load/           all the game's images upscaled with Real-ESRGAN (realesrgan/ next to
//!                            this exe), by `re4-run --prepare-textures`
//!   textures/upscaled-all-v2.txt  written last: setup is finished when it exists
//!   setup.version            the `BUILD` of a whole setup, written last of all: a rerun with the
//!                            same one and the same copy prints `progress 1 Already built`
//!                            (and puts back a missing game.ipa or library first)
//! The generated C and object files are deleted at the end. Without --ipa, the
//! copy kept in --out is used (a new release can rebuild without the .ipa).
//!
//! Progress goes to stdout as `progress <0..1> <text>` lines (the launcher shows
//! them); everything else also goes to <out>/prepare.log. Exit code 0 = done.
//! A .ipa that isn't the supported game prints `wrong-input game <reason>`
//! (RecompLauncher asks for the copy again) and exits with 1. `--build-id` only
//! prints what a finished setup's setup.version says.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const LIBS: [(&str, &str, Option<&str>); 3] = [
    ("libgcc_s.1.dylib", "libgcc", Some("0x700000")),
    ("libstdc++.6.0.9.dylib", "libstdc++", Some("0x800000")),
    ("libsqlite3.dylib", "libsqlite3", None),
];
const DLL: &str = if cfg!(windows) {
    "rc_game.dll"
} else if cfg!(target_os = "macos") {
    "librc_game.dylib"
} else {
    "librc_game.so"
};

/// Which game this setup makes: the release that last changed what comes out of
/// it (the recompiler, the runtime's C, the compiler options, the images). A
/// release that changes none of them keeps the player's game as it is
/// ("Already built") instead of compiling it again for minutes. The test
/// `build_follows_its_sources` fails when one of those files changes: set this
/// to the version being made, and the hash there.
const BUILD: &str = "re4-prepare 1.1.0";

static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);

fn log(s: &str) {
    if let Some(f) = LOG.lock().unwrap().as_mut() {
        let _ = writeln!(f, "{s}");
    }
}

fn say(s: &str) {
    println!("{s}");
    let _ = std::io::stdout().flush();
    log(s);
}

fn progress(f: f64, text: &str) {
    say(&format!("progress {:.3} {text}", f.clamp(0.0, 1.0)));
}

fn main() {
    if let Err(e) = run() {
        eprintln!("setup failed: {e}");
        log(&format!("setup failed: {e}"));
        std::process::exit(1);
    }
}

const NO_GAME: &str = "no game given: pass --ipa=<your Resident Evil 4 1.04.10 .ipa>";

/// Written by re4-run when the images are done (esrgan.rs `MARKER`).
const MARKER: &str = "upscaled-all-v2.txt";

/// `\\?\D:\x` -> `D:\x`. `canonicalize` gives Windows' verbatim form, where
/// `/` is not a separator: Real-ESRGAN adds `/<name>` to a folder it is
/// given, so with such a path it read no image at all (and still exited 0).
fn plain(p: PathBuf) -> PathBuf {
    match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => p,
    }
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().find_map(|a| a.strip_prefix(&format!("--{name}=")).map(str::to_string))
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("usage: re4-prepare --ipa=<game.ipa> [--out=<folder>] [--jobs=N] [--cc=<compiler>]");
        return Ok(());
    }
    if args.iter().any(|a| a == "--build-id") {
        println!("{BUILD}");
        return Ok(());
    }
    let exe_dir = std::env::current_exe().map_err(|e| e.to_string())?.parent().unwrap().to_path_buf();
    let out = arg(&args, "out").map(PathBuf::from).unwrap_or_else(|| exe_dir.join("game"));
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let out = plain(std::fs::canonicalize(&out).map_err(|e| e.to_string())?);
    *LOG.lock().unwrap() = std::fs::File::create(out.join("prepare.log")).ok();
    log(&format!("re4-prepare {} {}", env!("CARGO_PKG_VERSION"), args.join(" ")));

    // The setup is finished only when the library and the upscaled images
    // exist: take the old markers away first. A library of this same BUILD
    // from the same .ipa is kept (only the images are left to do).
    let dll = out.join(DLL);
    // (upscaled.txt: earlier builds, which did only the listed images;
    // upscaled-all.txt: 0.1.0, whose Real-ESRGAN batches could do nothing.)
    let marker = out.join("textures").join(MARKER);
    let stamp = out.join("rc_game.version");
    let stamped = |p: &Path| std::fs::read_to_string(p).is_ok_and(|s| s.trim() == BUILD);
    let given = arg(&args, "ipa").filter(|s| !s.is_empty()).map(PathBuf::from);
    let kept = out.join("game.ipa");
    let built = dll.is_file() && stamped(&stamp) && out.join("recomp/images.json").is_file();
    // A copy that can't be used is refused before anything of the setup is taken away.
    let same_copy = match &given {
        None if kept.is_file() => true,
        None => return Err(NO_GAME.into()),
        Some(ipa) if same_file(ipa, &kept) => true,
        Some(ipa) => {
            check_copy(ipa)?;
            // Only the kept copy is gone: put it back. `check_copy` takes one
            // version of the game's code, the one the library was made from.
            let only_copy_gone = built && !kept.exists();
            if only_copy_gone {
                copy_game(ipa, &kept)?;
            }
            only_copy_gone
        }
    };
    let keep = same_copy && built;
    if keep {
        copy_libs(&exe_dir, &out, true)?;
    }

    // All of it done from this copy: nothing to do (a new release, or the
    // launcher checking an install, runs this step again).
    let setup = out.join("setup.version");
    if keep && marker.is_file() && stamped(&setup) {
        progress(1.0, "Already built");
        return Ok(());
    }
    let _ = std::fs::remove_file(&setup);
    // What a cut-short run may have left (the launcher ends it with no clean-up).
    let _ = std::fs::remove_file(out.join(format!("{DLL}.tmp")));
    let _ = std::fs::remove_file(out.join("game.ipa.tmp"));
    let _ = std::fs::remove_dir_all(out.join("obj"));
    let _ = std::fs::remove_dir_all(out.join("textures").join("batch"));
    for m in [MARKER, "upscaled-all.txt", "upscaled.txt"] {
        let _ = std::fs::remove_file(out.join("textures").join(m));
    }
    if keep {
        say(&format!("{} is the one this release makes: keeping it", dll.display()));
    } else {
        let _ = std::fs::remove_file(&stamp);
        let _ = std::fs::remove_file(&dll);
        build(&args, given.as_deref(), &exe_dir, &out, &dll)?;
        std::fs::write(&stamp, BUILD).map_err(|e| e.to_string())?;
    }

    // 7. The game's images, upscaled (re4-run from the same release).
    let run = exe_dir.join(if cfg!(windows) { "re4-run.exe" } else { "re4-run" });
    progress(0.82, "Upscaling all the game's images");
    textures(&run, &out)?;
    if !marker.is_file() {
        return Err(format!("{} wasn't written", marker.display()));
    }
    std::fs::write(&setup, BUILD).map_err(|e| e.to_string())?;
    progress(1.0, "Done");
    say(&format!("set up: {}", dll.display()));
    Ok(())
}

/// Steps 1-6: the player's copy, the libraries, mapping, recompiling,
/// compiling and linking `dll`.
fn build(args: &[String], given: Option<&Path>, exe_dir: &Path, out: &Path, dll: &Path) -> Result<(), String> {
    // 1. The player's copy (a new one is checked already, one kept from before isn't).
    let kept = out.join("game.ipa");
    match given {
        Some(ipa) if !same_file(ipa, &kept) => copy_game(ipa, &kept)?,
        _ => check_copy(&kept)?,
    }

    // 2. touchHLE's libraries, copied next to it so the folder stands on its own.
    copy_libs(exe_dir, out, false)?;

    // 3. Map and recompile (re4-analyze, from the same release).
    let analyze = exe_dir.join(if cfg!(windows) { "re4-analyze.exe" } else { "re4-analyze" });
    progress(0.02, "Mapping the game's code");
    tool(&analyze, &["functions".into(), "game.ipa".into(), ".".into()], out)?;
    for (k, (file, dir, base)) in LIBS.iter().enumerate() {
        progress(0.06 + 0.02 * k as f64, &format!("Mapping {file}"));
        let mut a = vec!["functions".into(), format!("dylibs/{file}"), format!("lib/{dir}")];
        if let Some(b) = base {
            a.push(format!("--base={b}"));
        }
        tool(&analyze, &a, out)?;
    }
    progress(0.12, "Recompiling the game to C");
    let mut a: Vec<String> = vec!["recompile".into(), "game.ipa".into(), ".".into(), "all".into()];
    a.extend(LIBS.iter().map(|(_, dir, _)| format!("--lib=lib/{dir}")));
    tool(&analyze, &a, out)?;
    relative_images(out)?;

    // 4. Compile the C into the game library.
    let recomp = out.join("recomp");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&recomp)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "c"))
        .collect();
    files.sort();
    let runtime = exe_dir.join("runtime");
    files.push(runtime.join("rc_runtime.c"));
    let cc = compiler(args, exe_dir)?;
    let obj = out.join("obj");
    let _ = std::fs::remove_dir_all(&obj);
    std::fs::create_dir_all(&obj).map_err(|e| e.to_string())?;
    let jobs: usize = arg(args, "jobs")
        .and_then(|j| j.parse().ok())
        .unwrap_or_else(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8))
        .max(1);
    say(&format!("compiling {} files with {} ({jobs} at a time)", files.len(), cc.display()));
    let next = AtomicUsize::new(0);
    let finished = AtomicUsize::new(0);
    let failed: Mutex<Option<String>> = Mutex::new(None);
    progress(0.25, "Compiling the game (this takes a few minutes)");
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= files.len() || failed.lock().unwrap().is_some() {
                    break;
                }
                let src = &files[i];
                let o = obj.join(format!("{i:03}.o"));
                let mut cmd = Command::new(&cc);
                cmd.args(cflags()).arg("-I").arg(&runtime).arg("-c").arg(src).arg("-o").arg(&o);
                if let Err(e) = run_cmd(cmd, out) {
                    *failed.lock().unwrap() = Some(format!("{}: {e}", src.display()));
                    break;
                }
                let n = finished.fetch_add(1, Ordering::SeqCst) + 1;
                progress(0.25 + 0.55 * n as f64 / files.len() as f64, &format!("Compiling the game ({n} of {})", files.len()));
            });
        }
    });
    if let Some(e) = failed.into_inner().unwrap() {
        return Err(e);
    }

    // 5. Link.
    progress(0.81, "Linking");
    let tmp = out.join(format!("{DLL}.tmp"));
    let mut cmd = Command::new(&cc);
    cmd.args(ldflags()).arg("-o").arg(&tmp);
    for i in 0..files.len() {
        cmd.arg(obj.join(format!("{i:03}.o")));
    }
    run_cmd(cmd, out)?;
    std::fs::rename(&tmp, dll).map_err(|e| e.to_string())?;

    // 6. The generated C and objects aren't needed to play.
    for f in files.iter().filter(|f| f.starts_with(&recomp)) {
        let _ = std::fs::remove_file(f);
    }
    let _ = std::fs::remove_dir_all(&obj);
    Ok(())
}

/// The port only works with one game version: Ok if `ipa` is it.
fn check_copy(ipa: &Path) -> Result<(), String> {
    progress(0.0, "Checking your copy of the game");
    if !ipa.is_file() {
        return Err(format!("{} not found", ipa.display()));
    }
    re4_analyze::ipa::check_game(ipa).map_err(|e| {
        // RecompLauncher marks the copy wrong with this reason and asks again.
        say(&format!("wrong-input game {}", capitalised(&e)));
        format!("{}: {e}", ipa.display())
    })
}

/// Copies under another name first, so a cut-short copy is never taken for the game.
fn copy_game(ipa: &Path, kept: &Path) -> Result<(), String> {
    let tmp = kept.with_extension("ipa.tmp");
    std::fs::copy(ipa, &tmp).and_then(|_| std::fs::rename(&tmp, kept)).map_err(|e| format!("copying {}: {e}", ipa.display()))
}

/// The release's libraries into <out>/dylibs; `missing`: only those not there.
fn copy_libs(exe_dir: &Path, out: &Path, missing: bool) -> Result<(), String> {
    let dylibs = out.join("dylibs");
    std::fs::create_dir_all(&dylibs).map_err(|e| e.to_string())?;
    for (file, _, _) in LIBS {
        let (from, to) = (exe_dir.join("dylibs").join(file), dylibs.join(file));
        if !(missing && to.is_file()) {
            std::fs::copy(&from, &to).map_err(|e| format!("{}: {e} (is the release complete?)", from.display()))?;
        }
    }
    Ok(())
}

fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The same file (by size and contents), e.g. the launcher passing the copy kept in --out.
fn same_file(a: &Path, b: &Path) -> bool {
    if std::fs::canonicalize(a).ok().is_some_and(|x| std::fs::canonicalize(b).ok() == Some(x)) {
        return true;
    }
    let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) else { return false };
    ma.len() == mb.len() && std::fs::read(a).ok().is_some_and(|x| std::fs::read(b).ok() == Some(x))
}

/// `re4-run <out> --prepare-textures`, its progress (0..1) passed on as 0.82..1.
fn textures(run: &Path, out: &Path) -> Result<(), String> {
    use std::io::BufRead;
    let mut cmd = Command::new(run);
    cmd.arg(out).arg("--prepare-textures").current_dir(out);
    cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    log(&format!("> {} {} --prepare-textures", run.display(), out.display()));
    let mut child = cmd.spawn().map_err(|e| format!("{}: {e} (is the release complete?)", run.display()))?;
    let err = child.stderr.take().unwrap();
    let err = std::thread::spawn(move || std::io::read_to_string(err).unwrap_or_default());
    for line in std::io::BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok) {
        match line.strip_prefix("progress ").and_then(|r| r.split_once(' ')) {
            Some((f, text)) => progress(0.82 + 0.18 * f.parse::<f64>().unwrap_or(0.0), text),
            None => log(&line),
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let err = err.join().unwrap_or_default();
    log(&err);
    if !status.success() {
        return Err(format!("upscaling the images: {}", err.lines().last().unwrap_or("failed")));
    }
    Ok(())
}

/// Same rules as the developer build (tools/re4-run/build.rs): native mode,
/// -O2, and never fuse a*b+c (the game's VFP rounds each step).
fn cflags() -> Vec<&'static str> {
    let mut f = vec!["-O2", "-w", "-ffp-contract=off", "-DRC_NATIVE", "-DRC_DLL"];
    if cfg!(windows) {
        f.insert(0, "--target=x86_64-w64-mingw32");
    } else {
        f.extend(["-fPIC", "-fvisibility=hidden", "-std=gnu17"]);
    }
    f
}

fn ldflags() -> Vec<&'static str> {
    if cfg!(windows) {
        // -static: no MinGW runtime DLLs next to it (Windows 10+ has the UCRT).
        vec!["--target=x86_64-w64-mingw32", "-shared", "-static", "-fuse-ld=lld", "-s"]
    } else if cfg!(target_os = "macos") {
        vec!["-dynamiclib", "-lm"]
    } else {
        vec!["-shared", "-lm", "-s"]
    }
}

fn compiler(args: &[String], exe_dir: &Path) -> Result<PathBuf, String> {
    if let Some(c) = arg(args, "cc") {
        return Ok(PathBuf::from(c));
    }
    if cfg!(windows) {
        let c = exe_dir.join("clang/bin/clang.exe");
        return if c.is_file() { Ok(c) } else { Err(format!("{} not found (is the release complete?)", c.display())) };
    }
    Ok(PathBuf::from(std::env::var("CC").unwrap_or_else(|_| "cc".into())))
}

/// Runs re4-analyze in `dir`, its output into the log.
fn tool(exe: &Path, args: &[String], dir: &Path) -> Result<(), String> {
    let mut cmd = Command::new(exe);
    cmd.args(args);
    run_cmd(cmd, dir)
}

fn run_cmd(mut cmd: Command, dir: &Path) -> Result<(), String> {
    cmd.current_dir(dir);
    let shown = format!("{cmd:?}");
    log(&format!("> {shown}"));
    let o = cmd.output().map_err(|e| format!("{shown}: {e}"))?;
    log(&String::from_utf8_lossy(&o.stdout));
    log(&String::from_utf8_lossy(&o.stderr));
    if !o.status.success() {
        let err = String::from_utf8_lossy(&o.stderr);
        let last: Vec<&str> = err.lines().rev().take(8).collect();
        return Err(format!("{shown} failed ({}): {}", o.status, last.into_iter().rev().collect::<Vec<_>>().join(" | ")));
    }
    Ok(())
}

/// images.json with paths relative to the build folder, so it still works if
/// the launcher moves the game's folder.
fn relative_images(out: &Path) -> Result<(), String> {
    let p = out.join("recomp/images.json");
    let s = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut v: serde_json::Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    for im in v.as_array_mut().ok_or("images.json: not a list")? {
        for key in ["path", "dir"] {
            if let Some(path) = im[key].as_str() {
                let path = PathBuf::from(path);
                // (`plain`, as `out` is: up to 1.4.1 the two never matched on
                // Windows and the full paths stayed; re4-run's images.rs.)
                let full = std::fs::canonicalize(out.join(&path)).map_or(path, plain);
                if let Ok(rel) = full.strip_prefix(out) {
                    im[key] = serde_json::Value::String(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As re4-analyze writes them (`canonicalize`: `\\?\` paths on Windows).
    #[test]
    fn images_json_gets_relative_paths() {
        let out = std::env::temp_dir().join(format!("re4-prepare-images-{}", std::process::id()));
        for d in ["recomp", "dylibs"] {
            std::fs::create_dir_all(out.join(d)).unwrap();
        }
        let full = |f: &str| {
            std::fs::write(out.join(f), "").unwrap();
            std::fs::canonicalize(out.join(f)).unwrap()
        };
        let v = serde_json::json!([{ "path": full("game.ipa"), "dir": "." }, { "path": full("dylibs/a.dylib"), "dir": "lib/a" }]);
        std::fs::write(out.join("recomp/images.json"), v.to_string()).unwrap();
        relative_images(&plain(std::fs::canonicalize(&out).unwrap())).unwrap();
        let s = std::fs::read_to_string(out.join("recomp/images.json")).unwrap();
        let _ = std::fs::remove_dir_all(&out);
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!((&v[0]["path"], &v[1]["path"]), (&"game.ipa".into(), &"dylibs/a.dylib".into()), "{s}");
    }

    /// FNV-1a of the files the game is made from, whatever their line endings.
    fn sources_hash() -> u64 {
        let tools = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut files: Vec<PathBuf> = std::fs::read_dir(tools.join("re4-analyze/src")).unwrap().flatten().map(|e| e.path()).collect();
        files.sort();
        files.extend(["re4-check/runtime/rc_runtime.c", "re4-check/runtime/rc_cpu.h", "textures.txt"].map(|f| tools.join(f)));
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for f in &files {
            for b in std::fs::read(f).unwrap_or_else(|e| panic!("{}: {e}", f.display())) {
                if b != b'\r' {
                    h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
                }
            }
        }
        h
    }

    /// What the setup makes may have changed: if it has, set BUILD to the
    /// version being made (players' games are built again); then set the hash.
    #[test]
    fn build_follows_its_sources() {
        assert_eq!((BUILD, format!("{:#x}", sources_hash())), ("re4-prepare 1.1.0", "0x95362de20eb44ce2".into()));
    }
}

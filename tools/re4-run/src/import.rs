//! `--import-save=DIR`: copy a touchHLE save into the port's own home folder.
//!
//! DIR is the game's app folder copied from a device or emulator (touchHLE:
//! `touchHLE_sandbox/jp.co.capcom.res4`), or its `Documents` folder. The save
//! is `Documents/save6.dat` (1.04.10; the game converts an older version's
//! `save5.dat` itself on its first boot) plus `cloudiaDatabase.db` (and any
//! other file there); a `Library/Preferences` plist is copied too. The game
//! reads and writes the save itself, so the files are the same format as on
//! iOS.
//!
//! The source is only read. A save already in the port's home is kept, moved
//! to `Documents.before-import-<unix time>` (and the same for Preferences), so
//! an import never loses anything. The port's achievements
//! (`achievements.json`) are carried into the new Documents folder, merged
//! with any the imported folder has.

use std::fs;
use std::path::{Path, PathBuf};

/// Save names: 1.04.10's, then an older version's (converted by the game).
const SAVES: [&str; 2] = ["save6.dat", "save5.dat"];

/// The app folder that holds `Documents/save6.dat` (or `save5.dat`), from DIR
/// or DIR's parent.
fn sandbox_of(dir: &Path) -> Option<PathBuf> {
    let has = |d: &Path| SAVES.iter().any(|s| d.join(s).is_file());
    if has(&dir.join("Documents")) {
        Some(dir.to_path_buf())
    } else if has(dir) {
        dir.parent().map(Path::to_path_buf)
    } else {
        None
    }
}

/// Copies the files (not subfolders) of `from` into `to`, creating it.
fn copy_files(from: &Path, to: &Path) -> Result<Vec<String>, String> {
    fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let mut copied = Vec::new();
    let entries = fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?;
    for e in entries.flatten() {
        let p = e.path();
        if p.is_file() {
            let name = e.file_name();
            fs::copy(&p, to.join(&name)).map_err(|err| format!("{}: {err}", p.display()))?;
            copied.push(name.to_string_lossy().into_owned());
        }
    }
    copied.sort();
    Ok(copied)
}

/// Moves `dir` aside as `<dir>.before-import-<stamp>` if it holds any file.
fn keep_old(dir: &Path, stamp: u64) -> Result<Option<PathBuf>, String> {
    let has_files = fs::read_dir(dir).map(|mut r| r.next().is_some()).unwrap_or(false);
    if !has_files {
        return Ok(None);
    }
    let name = format!("{}.before-import-{stamp}", dir.file_name().map_or("old".into(), |n| n.to_string_lossy()));
    let to = dir.with_file_name(name);
    fs::rename(dir, &to).map_err(|e| format!("{} -> {}: {e}", dir.display(), to.display()))?;
    Ok(Some(to))
}

/// Imports the save at `src` into `home`. Prints what it did.
pub fn import_save(src: &Path, home: &Path) -> Result<(), String> {
    let sandbox = sandbox_of(src).ok_or_else(|| {
        format!("{}: no save6.dat or save5.dat there or in its Documents folder (expected the game's app folder, e.g. touchHLE_sandbox/jp.co.capcom.res4)", src.display())
    })?;
    let docs = home.join("Documents");
    if sandbox.join("Documents").canonicalize().ok() == docs.canonicalize().ok() {
        return Err("the source is the port's own save folder".into());
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let prefs_from = sandbox.join("Library").join("Preferences");
    let prefs_to = home.join("Library").join("Preferences");
    let mut old_docs = None;
    for (dir, wanted) in [(&docs, true), (&prefs_to, prefs_from.is_dir())] {
        if wanted {
            if let Some(old) = keep_old(dir, stamp)? {
                println!("import: kept the port's previous files in {}", old.display());
                if dir == &docs {
                    old_docs = Some(old);
                }
            }
        }
    }
    let copied = copy_files(&sandbox.join("Documents"), &docs)?;
    println!("import: {} -> {}: {}", sandbox.join("Documents").display(), docs.display(), copied.join(", "));
    // The achievements stay: unlocks are only ever added (achievements.rs).
    if let Some(old) = &old_docs {
        match crate::achievements::carry_over(old, &docs) {
            Ok(0) => {}
            Ok(n) => println!("import: kept {n} achievement unlock(s) in {}", docs.join(crate::achievements::UNLOCK_FILE).display()),
            Err(e) => println!("import: couldn't carry the achievements over ({e}); they are still in {}", old.display()),
        }
    }
    if prefs_from.is_dir() {
        let copied = copy_files(&prefs_from, &prefs_to)?;
        println!("import: {} -> {}: {}", prefs_from.display(), prefs_to.display(), copied.join(", "));
    }
    Ok(())
}

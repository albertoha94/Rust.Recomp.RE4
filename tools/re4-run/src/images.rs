//! The files listed in `<build>/recomp/images.json`: the game's .ipa and the
//! libraries.
//!
//! Setup is meant to write their paths relative to the build folder, but up to
//! 1.4.1 it wrote full ones on Windows, which are wrong once the install is
//! moved or renamed. So a full path is looked for inside the build folder
//! first, by its last parts (`dylibs/<library>`, `game.ipa`).

use std::path::{Path, PathBuf};

/// One image: where its file is, and its load address if it isn't its own.
#[derive(Debug, PartialEq)]
pub struct Image {
    pub path: PathBuf,
    pub base: Option<u32>,
}

/// Every image of the build folder, the game first. `Err` says which file is
/// missing or unreadable, for the player.
pub fn list(build: &Path) -> Result<Vec<Image>, String> {
    let file = build.join("recomp/images.json");
    let bad = |e: String| format!("{}: {e}. Run the game's setup again.", file.display());
    let text = std::fs::read_to_string(&file).map_err(|e| bad(e.to_string()))?;
    let v: Vec<serde_json::Value> = serde_json::from_str(&text).map_err(|e| bad(e.to_string()))?;
    if v.is_empty() {
        return Err(bad("no images".into()));
    }
    v.iter()
        .map(|im| {
            let listed = Path::new(im["path"].as_str().ok_or_else(|| bad("an image without a path".into()))?);
            let path = find(build, listed).ok_or_else(|| missing(build, listed))?;
            let base = im["base"].as_str().and_then(|b| u32::from_str_radix(b.trim_start_matches("0x"), 16).ok());
            Ok(Image { path, base })
        })
        .collect()
}

/// The file `listed` names, or None if it is nowhere. A full path's own place
/// comes last: a copied install must not depend on the one it was copied from,
/// and a developer build's .ipa is outside the build folder.
fn find(build: &Path, listed: &Path) -> Option<PathBuf> {
    if listed.is_relative() {
        return Some(build.join(listed)).filter(|p| p.exists());
    }
    let name = listed.file_name()?;
    let with_folder = listed.parent().and_then(Path::file_name).map(|d| build.join(d).join(name));
    with_folder.into_iter().chain([build.join(name), listed.to_path_buf()]).find(|p| p.exists())
}

fn missing(build: &Path, listed: &Path) -> String {
    let name = listed.file_name().unwrap_or(listed.as_os_str()).to_string_lossy();
    format!("{name} is missing from {}. Run the game's setup again with your copy of the game (.ipa).", build.display())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty folder of this test's own, removed at the end.
    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Temp {
            let d = std::env::temp_dir().join(format!("re4-images-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            Temp(d)
        }
        /// A build folder in it whose images.json lists `game` and `lib`.
        fn install(&self, folder: &str, game: &Path, lib: &Path) -> PathBuf {
            let b = self.0.join(folder);
            for f in ["game.ipa", "dylibs/lib.dylib"] {
                let p = b.join(f);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, folder).unwrap();
            }
            std::fs::create_dir_all(b.join("recomp")).unwrap();
            let v = serde_json::json!([{ "path": game, "base": null }, { "path": lib, "base": "0x700000" }]);
            std::fs::write(b.join("recomp/images.json"), v.to_string()).unwrap();
            b
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn own_files(b: &Path) -> Vec<Image> {
        vec![Image { path: b.join("game.ipa"), base: None }, Image { path: b.join("dylibs").join("lib.dylib"), base: Some(0x70_0000) }]
    }

    #[test]
    fn relative_paths_are_in_the_build_folder() {
        let t = Temp::new("relative");
        let b = t.install("game", Path::new("game.ipa"), Path::new("dylibs/lib.dylib"));
        assert_eq!(list(&b).unwrap(), own_files(&b));
    }

    /// Setups up to 1.4.1 on Windows: full paths, of a folder that is gone.
    #[test]
    fn a_moved_install_finds_its_own_files() {
        let t = Temp::new("moved");
        let old = t.0.join("before").join("game");
        let b = t.install("game", &old.join("game.ipa"), &old.join("dylibs").join("lib.dylib"));
        assert_eq!(list(&b).unwrap(), own_files(&b));
        // The same in Windows' long form, as setup wrote it.
        if cfg!(windows) {
            let long = PathBuf::from(format!(r"\\?\{}", old.display()));
            let b = t.install("game", &long.join("game.ipa"), &long.join("dylibs").join("lib.dylib"));
            assert_eq!(list(&b).unwrap(), own_files(&b));
        }
    }

    #[test]
    fn a_copied_install_does_not_use_the_first_one() {
        let t = Temp::new("copied");
        let first = t.install("first", Path::new("game.ipa"), Path::new("dylibs/lib.dylib"));
        let b = t.install("copy", &first.join("game.ipa"), &first.join("dylibs").join("lib.dylib"));
        assert_eq!(list(&b).unwrap(), own_files(&b));
    }

    /// Developer builds: the .ipa stays where the developer keeps it.
    #[test]
    fn a_file_outside_the_build_folder_is_used() {
        let t = Temp::new("outside");
        let ipa = t.0.join("mine.ipa");
        std::fs::write(&ipa, "").unwrap();
        let b = t.install("build", &ipa, Path::new("dylibs/lib.dylib"));
        assert_eq!(list(&b).unwrap()[0].path, ipa);
    }

    #[test]
    fn a_missing_file_is_named() {
        let t = Temp::new("missing");
        for listed in [PathBuf::from("game.ipa"), t.0.join("before").join("game.ipa")] {
            let b = t.install("game", &listed, Path::new("dylibs/lib.dylib"));
            std::fs::remove_file(b.join("game.ipa")).unwrap();
            let e = list(&b).unwrap_err();
            assert!(e.starts_with("game.ipa is missing from ") && e.contains("setup again"), "{e}");
        }
        assert!(list(&t.0).unwrap_err().contains("images.json"));
    }
}

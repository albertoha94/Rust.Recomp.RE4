//! First start (Windows): a Desktop and a Start menu shortcut with the
//! game's HD icon.
//!
//! The release holds nothing of the game, so the exe keeps the default icon.
//! Instead, the first time the game starts, the icon of the player's own .ipa
//! (`iTunesArtwork`, a 512 x 512 JPEG at the top of the .ipa) is saved as
//! `<home>/re4.ico` (one 256 x 256 PNG image), and the shortcuts start this exe
//! with the same game folder and home, using that icon.
//!
//! Done once: `<home>/shortcut.txt` records it (delete it to make the
//! shortcuts again). Skipped for scripted runs (`--frames`, `--screenshot`)
//! and with `--no-shortcut`.

use std::path::{Path, PathBuf};

/// The shortcuts' name (Desktop and Start menu > Programs).
const NAME: &str = "Resident Evil 4 (Rust.Recomp.RE4)";
/// Marker in the home folder: the shortcuts were made.
const MARKER: &str = "shortcut.txt";
/// The icon file in the home folder.
const ICON: &str = "re4.ico";
/// The icon's size in the .ico (the largest an .ico entry describes).
const SIZE: u32 = 256;

/// Makes the shortcuts if they haven't been made for this home folder.
/// Runs on its own thread: starting PowerShell takes a moment.
pub fn first_run(ipa: &Path, build: &Path, home: &Path) {
    if !cfg!(windows) || home.join(MARKER).exists() {
        return;
    }
    let (ipa, build, home) = (ipa.to_path_buf(), build.to_path_buf(), home.to_path_buf());
    std::thread::spawn(move || match make(&ipa, &build, &home) {
        Ok(()) => println!("shortcut: \"{NAME}\" added to the Desktop and the Start menu"),
        Err(e) => println!("shortcut: not made ({e})"),
    });
}

fn make(ipa: &Path, build: &Path, home: &Path) -> Result<(), String> {
    let abs = |p: &Path| std::path::absolute(p).map_err(|e| format!("{}: {e}", p.display()));
    let (build, home) = (abs(build)?, abs(home)?);
    let icon = home.join(ICON);
    std::fs::write(&icon, ico(ipa)?).map_err(|e| format!("{}: {e}", icon.display()))?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir: PathBuf = std::env::current_dir().map_err(|e| e.to_string())?;
    let args = format!("\"{}\" \"--home={}\"", build.display(), home.display());
    // The values go in through the environment: no quoting inside the script.
    let script = format!(
        "$ErrorActionPreference = 'Stop'; $sh = New-Object -ComObject WScript.Shell; \
         foreach ($d in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {{ \
         $l = $sh.CreateShortcut((Join-Path $d '{NAME}.lnk')); $l.TargetPath = $env:RE4_LNK_TARGET; \
         $l.Arguments = $env:RE4_LNK_ARGS; $l.WorkingDirectory = $env:RE4_LNK_DIR; \
         $l.IconLocation = $env:RE4_LNK_ICON + ',0'; $l.Save() }}"
    );
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .env("RE4_LNK_TARGET", &exe)
        .env("RE4_LNK_ARGS", &args)
        .env("RE4_LNK_DIR", &dir)
        .env("RE4_LNK_ICON", &icon);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window flashing up.
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(|e| format!("powershell: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let note = format!("Shortcuts \"{NAME}\" made for:\n{} {args}\nDelete this file to make them again.\n", exe.display());
    std::fs::write(home.join(MARKER), note).map_err(|e| e.to_string())
}

/// The .ipa's icon as an .ico: one 256 x 256 PNG image.
fn ico(ipa: &Path) -> Result<Vec<u8>, String> {
    let data = re4_analyze::ipa::read_root_file(ipa, "iTunesArtwork")?;
    let mut d = jpeg_decoder::Decoder::new(&data[..]);
    let px = d.decode().map_err(|e| format!("iTunesArtwork: {e}"))?;
    let info = d.info().ok_or("iTunesArtwork: no picture")?;
    if info.pixel_format != jpeg_decoder::PixelFormat::RGB24 {
        return Err("iTunesArtwork: not an RGB picture".into());
    }
    let png = crate::textures::png_write(SIZE, SIZE, &resize(&px, info.width as u32, info.height as u32));
    let mut out = Vec::with_capacity(22 + png.len());
    // ICONDIR: reserved, type 1 (icon), one image.
    out.extend_from_slice(&[0, 0, 1, 0, 1, 0]);
    // ICONDIRENTRY: width / height 0 = 256, no palette, planes 1, 32 bits,
    // the image's size and where it starts.
    out.extend_from_slice(&[0, 0, 0, 0, 1, 0, 32, 0]);
    out.extend_from_slice(&(png.len() as u32).to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes());
    out.extend_from_slice(&png);
    Ok(out)
}

/// RGB `w` x `h` to RGBA SIZE x SIZE, each output pixel the average of the
/// source pixels it covers.
fn resize(rgb: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        let (y0, y1) = (y * h / SIZE, ((y + 1) * h / SIZE).max(y * h / SIZE + 1));
        for x in 0..SIZE {
            let (x0, x1) = (x * w / SIZE, ((x + 1) * w / SIZE).max(x * w / SIZE + 1));
            let mut sum = [0u32; 3];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let i = ((sy * w + sx) * 3) as usize;
                    for c in 0..3 {
                        sum[c] += rgb[i + c] as u32;
                    }
                }
            }
            let n = (y1 - y0) * (x1 - x0);
            out.extend_from_slice(&[(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8, 255]);
        }
    }
    out
}

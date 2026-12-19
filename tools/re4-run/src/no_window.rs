//! The game can't draw: SDL finds no display, the window doesn't open, or the
//! graphics driver has no OpenGL 2.1. The run stops at once with an exit code
//! of its own, the reason on stderr and, for a player, a message box.
//!
//! No box in runs nobody watches (`RE4_HIDDEN=1`, `--frames`, scripted
//! input), nor under RecompLauncher, which shows the text its manifest has
//! for the code (tools/release/recomplauncher.json, "exit_codes").
//!
//! `RE4_FAIL_WINDOW=video|window|gl|gl1` makes each failure happen (tests):
//! no display, no window, no OpenGL context, a driver with OpenGL 1.1 only.

use std::sync::OnceLock;

/// The exit code. 1 is setup's (files missing), 2 the watchdog's, and 3 is
/// what the C runtime's `abort` gives on Windows.
pub const EXIT: i32 = 4;

const TITLE: &str = "Resident Evil 4 Mobile Edition";

/// Show the message box (main.rs: a person started the game).
pub static BOX: OnceLock<bool> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cause {
    /// SDL's video didn't start: no screen to draw on.
    Display,
    /// The window didn't open, for another reason than OpenGL.
    Window,
    /// No OpenGL 2.1.
    Graphics,
}

#[derive(Debug, PartialEq)]
pub struct Failed {
    pub cause: Cause,
    /// SDL's or the driver's own words.
    pub details: String,
}

impl Failed {
    pub fn new(cause: Cause, details: impl ToString) -> Failed {
        let details = details.to_string();
        Failed { cause, details: details.strip_prefix("SDL error: ").unwrap_or(&details).to_string() }
    }

    /// SDL asks for OpenGL already as it opens the window: its error tells
    /// the two apart.
    pub fn window(details: impl ToString) -> Failed {
        let details = details.to_string();
        let low = details.to_lowercase();
        let gl = ["opengl", "glx", "egl", "wgl", "gl library", "gl context", "pixel format", "pixelformat", "visual"].iter().any(|w| low.contains(w));
        Failed::new(if gl { Cause::Graphics } else { Cause::Window }, details)
    }

    /// What the player reads.
    pub fn text(&self) -> String {
        let driver = if cfg!(windows) { "Update the graphics driver" } else { "Update the system, which brings the graphics driver" };
        let what = match self.cause {
            Cause::Display => "The game can't start: it found no display.\n\nStart it from the desktop, with a screen connected.".to_string(),
            Cause::Window => format!("The game couldn't open its window.\n\nRestart the computer and try again. If it still fails, {}.", driver.replacen('U', "u", 1)),
            Cause::Graphics => format!("The game can't start: it needs OpenGL 2.1, and the graphics driver doesn't offer it.\n\n{driver}, then start the game again."),
        };
        format!("{what}\n\nDetails: {}", self.details)
    }
}

/// The failure `RE4_FAIL_WINDOW` asks for at this step.
pub fn forced(step: &str) -> Option<String> {
    (std::env::var("RE4_FAIL_WINDOW").ok()? == step).then(|| format!("RE4_FAIL_WINDOW={step}"))
}

/// Whether the driver's version string ("2.1 Metal - 89.4", "4.6.0 NVIDIA
/// 566.03") is OpenGL 2.1 or later.
pub fn is_gl21(version: &str) -> bool {
    let mut n = version.split(|c: char| !c.is_ascii_digit()).map(|v| v.parse::<u32>().ok());
    matches!((n.next().flatten(), n.next().flatten()), (Some(a), Some(b)) if (a, b) >= (2, 1))
}

/// Ends the run. SDL has already closed what it had opened (`Window` is
/// dropped), so no black window covers the box.
pub fn stop(f: &Failed) -> ! {
    eprintln!("{TITLE}: {}", f.text());
    crate::launcher::finish();
    if BOX.get().copied().unwrap_or(false) {
        use sdl3::messagebox::{show_simple_message_box, MessageBoxFlag};
        if let Err(e) = show_simple_message_box(MessageBoxFlag::ERROR, TITLE, &f.text(), None) {
            eprintln!("(no message box: {e})");
        }
    }
    println!("end of run: the game can't draw ({}), exit code {EXIT}", f.details);
    std::process::exit(EXIT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        for v in ["2.1 Metal - 89.4", "4.6.0 NVIDIA 566.03", "4.6 (Compatibility Profile) Mesa 24.3.0", "2.1", "3.0 Mesa", "10.0"] {
            assert!(is_gl21(v), "{v}");
        }
        for v in ["1.1.0", "1.4 (2.1 Mesa)", "2.0.6", "", "OpenGL ES 2.0", "junk"] {
            assert!(!is_gl21(v), "{v}");
        }
    }

    #[test]
    fn opengl_errors_of_the_window_are_the_driver() {
        for e in ["No matching GL pixel format available", "Couldn't find matching GLX visual", "Failed loading opengl32.dll: not found", "Could not initialize OpenGL / GLES library", "Couldn't choose an EGL config"] {
            assert_eq!(Failed::window(e).cause, Cause::Graphics, "{e}");
        }
        assert_eq!(Failed::window("Couldn't create window: Access is denied.").cause, Cause::Window);
        assert_eq!(Failed::window("").cause, Cause::Window);
        assert_eq!(Failed::window("SDL error: no pixel format").details, "no pixel format");
    }

    #[test]
    fn texts_name_the_cause_and_end_with_the_details() {
        let t = |c| Failed::new(c, "why").text();
        assert!(t(Cause::Display).contains("no display"));
        assert!(t(Cause::Graphics).contains("OpenGL 2.1"));
        assert!(!t(Cause::Window).contains("OpenGL"));
        for c in [Cause::Display, Cause::Window, Cause::Graphics] {
            assert_eq!(t(c).lines().last(), Some("Details: why"));
        }
    }

    /// RecompLauncher has a text for the code.
    #[test]
    fn the_manifest_explains_the_code() {
        let m: serde_json::Value = serde_json::from_str(include_str!("../../release/recomplauncher.json")).unwrap();
        assert!(m["exit_codes"][EXIT.to_string()].as_str().is_some_and(|t| t.len() > 20));
    }
}

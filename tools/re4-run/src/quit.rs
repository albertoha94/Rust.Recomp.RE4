//! "Quit game?" on the main menu (docs/DESIGN-BACKLOG.md item 2, mock approved
//! by the user 2026-12-15): B / Esc there asks before it closes the game. Only
//! the drawing and the places; input.rs opens it and gives it its input.

use crate::gfx::{label_width, Ui};
use crate::palette::{rgba, ACCENT, ACCENT_HI, FACE, INK, WHITE};

const PANEL: [f32; 4] = [140.0, 112.0, 200.0, 96.0];
/// The buttons: No, Yes.
const BUTTONS: [(&str, [f32; 4]); 2] = [("No", [156.0, 161.0, 78.0, 30.0]), ("Yes", [246.0, 161.0, 78.0, 30.0])];

/// The button at a point of the screen: Some(true) is Yes.
pub fn button_at(p: (f32, f32)) -> Option<bool> {
    BUTTONS.iter().position(|(_, r)| p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3]).map(|i| i == 1)
}

/// The question on the main menu.
pub const QUIT: &str = "Quit game?";

/// A question with the box on No or Yes (customize.rs asks with it too).
pub fn ui(question: &str, yes: bool) -> Vec<Ui> {
    let [x, y, w, h] = PANEL;
    let line = rgba(ACCENT_HI, 1.0);
    let centred = |text: &str, cx: f32, cy: f32, size: f32| Ui::Label((cx - label_width(text, size) / 2.0, cy), text.into(), size, rgba(WHITE, 1.0));
    let mut ui = vec![
        Ui::Rect(PANEL, rgba(INK, 0.95)),
        Ui::Rect([x, y, w, 1.0], line),
        Ui::Rect([x, y + h - 1.0, w, 1.0], line),
        centred(question, x + w / 2.0, 133.0, 21.0),
        Ui::Rect([156.0, 148.0, 168.0, 1.0], rgba(ACCENT_HI, 0.5)),
    ];
    for (name, r) in BUTTONS {
        ui.push(Ui::RoundRect(r, 3.0, line, rgba(ACCENT, 1.0)));
        ui.push(Ui::RoundRect([r[0] + 1.0, r[1] + 1.0, r[2] - 2.0, r[3] - 2.5], 2.2, rgba(FACE, 1.0), rgba(INK, 1.0)));
        ui.push(centred(name, r[0] + r[2] / 2.0, 175.5, 18.0));
    }
    ui.push(Ui::Select(BUTTONS[yes as usize].1, 1.0));
    ui
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons() {
        assert_eq!(button_at((195.0, 176.0)), Some(false));
        assert_eq!(button_at((285.0, 176.0)), Some(true));
        assert_eq!(button_at((240.0, 176.0)), None);
        assert_eq!(button_at((195.0, 130.0)), None);
    }
}

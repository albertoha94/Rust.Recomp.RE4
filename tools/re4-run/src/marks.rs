//! The signs a keyboard has on its keys and the game's font doesn't: brackets,
//! accents, "<" and the like, drawn as strokes, and letters with an accent the
//! font lacks (Czech, Turkish, ...), its own letter with the accent drawn.

use crate::gfx::{label_width, Ui};
use crate::palette::{rgba, ACCENT_HI};

/// One line of a sign, from point to point: from the sign's middle, right and
/// down, for a letter 7 points high.
type Line = &'static [(f32, f32)];

const THICK: f32 = 1.1;

/// A sign's lines.
fn lines(c: char) -> Option<&'static [Line]> {
    Some(match c {
        '[' => &[&[(1.3, -3.6), (-0.9, -3.6), (-0.9, 3.6), (1.3, 3.6)]],
        ']' => &[&[(-1.3, -3.6), (0.9, -3.6), (0.9, 3.6), (-1.3, 3.6)]],
        '{' => &[&[(1.6, -3.7), (0.3, -3.2), (0.3, -0.9), (-1.2, 0.0), (0.3, 0.9), (0.3, 3.2), (1.6, 3.7)]],
        '}' => &[&[(-1.6, -3.7), (-0.3, -3.2), (-0.3, -0.9), (1.2, 0.0), (-0.3, 0.9), (-0.3, 3.2), (-1.6, 3.7)]],
        '\\' => &[&[(-1.9, -3.5), (1.9, 3.5)]],
        '|' => &[&[(0.0, -3.9), (0.0, 3.9)]],
        '¦' => &[&[(0.0, -3.9), (0.0, -0.8)], &[(0.0, 0.8), (0.0, 3.9)]],
        '<' => &[&[(2.1, -2.7), (-2.1, 0.0), (2.1, 2.7)]],
        '>' => &[&[(-2.1, -2.7), (2.1, 0.0), (-2.1, 2.7)]],
        '«' => &[&[(-0.4, -2.3), (-2.6, 0.0), (-0.4, 2.3)], &[(2.6, -2.3), (0.4, 0.0), (2.6, 2.3)]],
        '»' => &[&[(0.4, -2.3), (2.6, 0.0), (0.4, 2.3)], &[(-2.6, -2.3), (-0.4, 0.0), (-2.6, 2.3)]],
        '_' => &[&[(-2.6, 3.2), (2.6, 3.2)]],
        '~' => &[&[(-2.8, 0.8), (-1.4, -0.7), (1.4, 0.7), (2.8, -0.8)]],
        '¬' => &[&[(-2.6, -0.8), (2.6, -0.8), (2.6, 1.6)]],
        '·' => &[&[(-0.7, 0.0), (0.7, 0.0)]],
        '¤' => &[&[(0.0, -2.0), (2.0, 0.0), (0.0, 2.0), (-2.0, 0.0), (0.0, -2.0)], &[(-2.6, -2.6), (-1.0, -1.0)], &[(2.6, -2.6), (1.0, -1.0)], &[(-2.6, 2.6), (-1.0, 1.0)], &[(2.6, 2.6), (1.0, 1.0)]],
        '¥' => &[&[(-2.3, -3.5), (0.0, -0.3), (2.3, -3.5)], &[(0.0, -0.3), (0.0, 3.5)], &[(-1.9, 0.5), (1.9, 0.5)], &[(-1.9, 2.0), (1.9, 2.0)]],
        '§' => &[
            &[(1.6, -2.9), (0.4, -3.9), (-1.3, -3.2), (-1.1, -2.0), (1.5, -0.2), (1.5, 0.8), (0.4, 1.4)],
            &[(-1.6, 2.9), (-0.4, 3.9), (1.3, 3.2), (1.1, 2.0), (-1.5, 0.2), (-1.5, -0.8), (-0.4, -1.4)],
        ],
        'µ' | 'μ' => &[&[(-1.7, -2.0), (-1.7, 3.9)], &[(-1.7, 1.2), (-0.6, 2.1), (1.7, 1.0)], &[(1.7, -2.0), (1.7, 2.3)]],
        // Accents, over a letter's place; under it.
        '´' => &[&[(1.2, -3.6), (-0.8, -1.7)]],
        '`' => &[&[(-1.2, -3.6), (0.8, -1.7)]],
        '^' => &[&[(-2.2, -1.5), (0.0, -3.7), (2.2, -1.5)]],
        'ˇ' => &[&[(-1.9, -3.7), (0.0, -1.9), (1.9, -3.7)]],
        '˘' => &[&[(-1.9, -3.6), (-1.0, -2.2), (1.0, -2.2), (1.9, -3.6)]],
        '¨' => &[&[(-2.0, -2.8), (-0.8, -2.8)], &[(0.8, -2.8), (2.0, -2.8)]],
        '˙' => &[&[(-0.6, -2.9), (0.6, -2.9)]],
        '˝' => &[&[(-0.1, -3.6), (-1.7, -1.8)], &[(2.0, -3.6), (0.4, -1.8)]],
        '˚' => &[&[(0.0, -3.8), (1.1, -2.7), (0.0, -1.6), (-1.1, -2.7), (0.0, -3.8)]],
        '¯' => &[&[(-2.0, -2.8), (2.0, -2.8)]],
        '¸' => &[&[(0.2, 1.8), (0.9, 2.8), (-0.8, 3.6)]],
        '˛' => &[&[(0.0, 1.8), (-0.8, 2.9), (0.9, 3.5)]],
        // Through a letter.
        '/' => &[&[(-1.9, 1.0), (0.7, -1.0)]],
        '-' => &[&[(-3.0, -0.2), (0.4, -0.2)]],
        _ => return None,
    })
}

/// A letter and its accent. (`-` and `/`: a line through it.)
fn parts(c: char) -> Option<(char, char)> {
    const LETTERS: [(char, &str, &str); 14] = [
        ('ˇ', "ČĎĚŇŘŤŽŠĽ", "CDENRTZSL"),
        ('˚', "ŮÅ", "UA"),
        ('˝', "ŰŐ", "UO"),
        ('˘', "ĞĂŬ", "GAU"),
        ('¸', "ŞŢĢĶĻŅ", "STGKLN"),
        ('¸', "ȘȚ", "ST"),
        ('˛', "ĄĘĮŲ", "AEIU"),
        ('˙', "İŻĖĠĊ", "IZEGC"),
        ('´', "ĆŃŚŹĹŔ", "CNSZLR"),
        ('¯', "ĀĒĪŪ", "AEIU"),
        ('^', "ĈĜĤĴŜŴŶ", "CGHJSWY"),
        ('¨', "Ÿ", "Y"),
        ('/', "Ł", "L"),
        ('-', "ĐĦ", "DH"),
    ];
    LETTERS.iter().find_map(|(mark, whole, base)| Some((base.chars().nth(whole.chars().position(|w| w == c)?)?, *mark)))
}

/// A small raised digit.
fn raised(c: char) -> Option<&'static str> {
    Some(match c {
        '¹' => "1",
        '²' => "2",
        '³' => "3",
        _ => return None,
    })
}

/// An accent alone as SDL may give it for a key that waits for a letter: the
/// sign that stands for itself.
pub fn alone(c: char) -> char {
    match c {
        '\u{300}' | 'ˋ' => '`',
        '\u{301}' | 'ˊ' | '΄' => '´',
        '\u{302}' | 'ˆ' => '^',
        '\u{303}' | '˜' => '~',
        '\u{304}' | 'ˉ' => '¯',
        '\u{306}' => '˘',
        '\u{307}' => '˙',
        '\u{308}' => '¨',
        '\u{30a}' => '˚',
        '\u{30b}' => '˝',
        '\u{30c}' => 'ˇ',
        '\u{327}' => '¸',
        '\u{328}' => '˛',
        c => c,
    }
}

/// It can be drawn here though the font (`has`) lacks it.
pub fn known(c: char, has: &dyn Fn(char) -> bool) -> bool {
    !matches!(c, '-' | '/') && lines(c).is_some() || raised(c).is_some_and(|d| d.chars().all(has)) || parts(c).is_some_and(|(b, _)| has(b))
}

fn stroke(ui: &mut Vec<Ui>, c: char, at: (f32, f32), k: f32, colour: [f32; 4]) {
    for line in lines(c).unwrap_or(&[]) {
        for (i, p) in line.windows(2).enumerate() {
            let ((ax, ay), (bx, by)) = (p[0], p[1]);
            let l = (bx - ax).hypot(by - ay).max(0.01);
            let (ux, uy) = ((bx - ax) / l * THICK / 2.0, (by - ay) / l * THICK / 2.0);
            // (A line goes half its thickness into the next: no notch at a corner.)
            let (s, e) = (if i > 0 { 1.0 } else { 0.0 }, if i + 2 < line.len() { 1.0 } else { 0.0 });
            let (ax, ay, bx, by) = (ax - ux * s, ay - uy * s, bx + ux * e, by + uy * e);
            let q = [(ax - uy, ay + ux), (bx - uy, by + ux), (bx + uy, by - ux), (ax + uy, ay - ux)];
            ui.push(Ui::Poly(q.map(|(x, y)| (at.0 + x * k, at.1 + y * k)).to_vec(), colour, colour));
        }
    }
}

/// Draws the sign `c` with its middle at `at`, beside text `size` points high.
/// False: not one of these.
pub fn draw(ui: &mut Vec<Ui>, c: char, at: (f32, f32), size: f32) -> bool {
    let colour = rgba(ACCENT_HI, 1.0);
    let k = size / 12.0;
    let mut letter = |t: String, size: f32, dy: f32| {
        let w = label_width(&t, size);
        ui.push(Ui::Label((at.0 - w / 2.0, at.1 + dy), t, size, colour));
    };
    if let Some(d) = raised(c) {
        letter(d.into(), size * 0.75, -1.6 * k);
    } else if let Some((base, mark)) = parts(c) {
        let dy = match mark {
            '¸' | '˛' => -0.9,
            '/' | '-' => 0.0,
            _ => 1.2,
        };
        letter(base.into(), size * 0.85, dy * k);
        // (Up to the cap's edge, no further.)
        stroke(ui, mark, (at.0, at.1 - (dy * k).min(k)), k * 0.85, colour);
    } else if lines(c).is_some() {
        // (An accent alone is bigger, and nearer the middle.)
        let (k, dy) = match c {
            '´' | '`' | '^' | 'ˇ' | '˘' | '¨' | '˙' | '˝' | '˚' | '¯' => (k * 1.4, 1.4 * k),
            '¸' | '˛' => (k * 1.4, -1.4 * k),
            _ => (k, 0.0),
        };
        stroke(ui, c, (at.0, at.1 + dy), k, colour);
    } else {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every sign has lines, and stays inside a keycap's face (13 x 9.5 points).
    #[test]
    fn signs_fit_a_cap() {
        for c in "[]{}\\|¦<>«»_~¬·¤¥§µ´`^ˇ˘¨˙˝˚¯¸˛ČĎŮŰĞŞŢȘĄİŻĆĀĈŁĐ²³¹".chars() {
            assert!(known(c, &|c| c.is_ascii_alphanumeric()), "{c}");
            let mut ui = Vec::new();
            assert!(draw(&mut ui, c, (0.0, 0.0), 12.0) && !ui.is_empty(), "{c}");
            for u in &ui {
                if let Ui::Poly(v, ..) = u {
                    assert!(v.iter().all(|p| p.0.abs() <= 5.0 && p.1.abs() <= 4.9), "{c} {v:?}");
                }
            }
        }
        // The font's own, and what nobody knows.
        assert!(!known('/', &|_| true) && !known('ろ', &|_| false) && !known('Č', &|_| false));
    }
}

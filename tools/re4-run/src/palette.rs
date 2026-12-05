//! The port's UI colours, in one place: every piece it draws (the selection
//! box, the pointer, the actions bar, the interact prompt) takes them from
//! here, so restyling is this table. Picked from the game's own HUD: the
//! orange of its round touch buttons (about 200, 130, 75 in a screenshot),
//! and warm dark browns for the plates.

/// Glow, keycap rim gradient end, pointer base.
pub const ACCENT: [f32; 3] = [0.80, 0.50, 0.26];
/// Bright edges, underlines, prompt letters and symbols.
pub const ACCENT_HI: [f32; 3] = [0.98, 0.72, 0.44];
/// The selection box's corner brackets.
pub const CORNER: [f32; 3] = [1.0, 0.88, 0.70];
/// Dark lines.
pub const PLATE: [f32; 3] = [0.06, 0.04, 0.02];
/// Plates (at 50 %) and button centres.
pub const INK: [f32; 3] = [0.08, 0.05, 0.03];
/// The top of a keycap's face (a gradient down to INK).
pub const FACE: [f32; 3] = [0.20, 0.12, 0.06];
/// Label text (a warm white).
pub const WHITE: [f32; 3] = [0.93, 0.93, 0.89];

/// A palette colour with an opacity.
pub const fn rgba(c: [f32; 3], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}

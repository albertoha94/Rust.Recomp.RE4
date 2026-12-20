//! Laser sight colour (`--laser=blue|green|yellow`, or the Recomp settings
//! page while the game runs; red, the game's, is the default and changes
//! nothing).
//!
//! `GM_CtrlSub_LaserSite::Draw` (0x966ac) draws two things:
//! - the beam, an `ERP_Prim` (+0xa4) without texture: `glColor4f(1, 0.125,
//!   0.125, 0.376)` (`Set_PolColor(0xff202060)` in `_Make_LaserSite`; `Frame`
//!   fades it from (128, 128, 255) to that red over a timer at +0x138);
//! - the dot, a `GM_Element_Model` (+0x14) on the hit: a cell (a red disc) of
//!   the shared effects sheet (fire, smoke, sparks, a blue disc...), drawn
//!   with `GL_REPLACE` and additive blending, so its colour is the texture's.
//!
//! main.rs runs `Draw` inside `DRAWING`; here, while it is set, the colour the
//! game gives the beam is moved from red to the chosen colour, and a textured
//! draw (the dot) uses a recoloured copy of its sheet, made once per sheet:
//! the sheet itself stays as it is for the other effects. Only the red part of
//! a colour moves (`e = r - max(g, b)`): grey and white parts, the alpha and
//! the blue flash stay as they are. Range, length and behaviour stay the game's.

use crate::gles::gl21compat_raw as gl21;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Mutex;

/// Index into COLOURS (0 = red, the game's).
static COLOUR: AtomicU8 = AtomicU8::new(0);
/// Set while `GM_CtrlSub_LaserSite::Draw` runs (main.rs).
pub static DRAWING: AtomicBool = AtomicBool::new(false);
/// The game's texture -> our recoloured copy of it (dropped when the game
/// uploads to or deletes its texture).
static COPIES: Mutex<Option<HashMap<u32, u32>>> = Mutex::new(None);

/// Name and the colour the red part of the beam and dot becomes (0..1).
pub const COLOURS: [(&str, [f32; 3]); 4] = [
    ("red", [1.0, 0.0, 0.0]),
    ("blue", [0.16, 0.47, 1.0]),
    ("green", [0.16, 1.0, 0.31]),
    ("yellow", [1.0, 0.9, 0.16]),
];

/// The colour called `name` (`--laser=NAME`): its index in COLOURS.
pub fn by_name(name: &str) -> Option<i32> {
    let n = name.trim().to_ascii_lowercase();
    COLOURS.iter().position(|(c, _)| *c == n).map(|i| i as i32)
}

/// Uses this colour from now on (index in COLOURS). Between two frames, with
/// the game's GL context current: the copies in the old colour go.
pub fn choose(i: i32) {
    if COLOUR.swap(i as u8, Ordering::Relaxed) != i as u8 {
        for (_, copy) in COPIES.lock().unwrap().take().into_iter().flatten() {
            unsafe { gl21::DeleteTextures(1, &copy) };
        }
        println!("laser sight: {}", name());
    }
}

/// The chosen colour's name.
pub fn name() -> &'static str {
    COLOURS[COLOUR.load(Ordering::Relaxed) as usize].0
}

/// A colour other than the game's red is chosen.
pub fn recolour() -> bool {
    COLOUR.load(Ordering::Relaxed) != 0
}

/// Inside the laser's draw with a colour to apply.
pub fn active() -> bool {
    DRAWING.load(Ordering::Relaxed) && recolour()
}

/// One RGB colour (0..1) with its red part moved to `to`.
pub fn shift(rgb: [f32; 3], to: [f32; 3]) -> [f32; 3] {
    let e = (rgb[0] - rgb[1].max(rgb[2])).max(0.0);
    let base = [rgb[0] - e, rgb[1], rgb[2]];
    std::array::from_fn(|k| (base[k] + e * to[k]).clamp(0.0, 1.0))
}

fn target() -> [f32; 3] {
    COLOURS[COLOUR.load(Ordering::Relaxed) as usize].1
}

/// `glColor4f` inside the laser's draw: the beam's colour.
pub fn colour4f(r: f32, g: f32, b: f32) -> [f32; 3] {
    shift([r, g, b], target())
}

/// RGBA8 pixels with their red part moved to the chosen colour.
pub fn recolour_pixels(px: &mut [u8], to: [f32; 3]) {
    for p in px.chunks_exact_mut(4) {
        let c = shift([p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0], to);
        for k in 0..3 {
            p[k] = (c[k] * 255.0).round() as u8;
        }
    }
}

/// A texture was (re)uploaded or deleted: its copy is made again when needed.
pub fn forget(tex: u32) {
    if let Some(copy) = COPIES.lock().unwrap().as_mut().and_then(|m| m.remove(&tex)) {
        unsafe { gl21::DeleteTextures(1, &copy) };
    }
}

/// The texture bound now (for `forget` after an upload).
pub unsafe fn bound_texture() -> u32 {
    let mut t = 0;
    gl21::GetIntegerv(gl21::TEXTURE_BINDING_2D, &mut t);
    t as u32
}

/// Before a draw inside the laser's draw: if texture unit 0 draws a texture
/// (the dot's sheet), binds the recoloured copy instead (made on first use).
/// Returns the game's texture for `after_draw`.
pub unsafe fn before_draw() -> Option<u32> {
    let mut unit = 0;
    gl21::GetIntegerv(gl21::ACTIVE_TEXTURE, &mut unit);
    gl21::ActiveTexture(gl21::TEXTURE0);
    let mut swapped = None;
    let tex = bound_texture();
    if gl21::IsEnabled(gl21::TEXTURE_2D) != 0 && tex != 0 {
        let mut copies = COPIES.lock().unwrap();
        let copies = copies.get_or_insert_with(HashMap::new);
        let copy = match copies.get(&tex) {
            Some(&c) => Some(c),
            None => make_copy(tex).inspect(|&c| {
                copies.insert(tex, c);
            }),
        };
        if let Some(c) = copy {
            gl21::BindTexture(gl21::TEXTURE_2D, c);
            swapped = Some(tex);
        }
    }
    gl21::ActiveTexture(unit as u32);
    swapped
}

/// After that draw: the game's texture back on unit 0.
pub unsafe fn after_draw(tex: Option<u32>) {
    if let Some(t) = tex {
        let mut unit = 0;
        gl21::GetIntegerv(gl21::ACTIVE_TEXTURE, &mut unit);
        gl21::ActiveTexture(gl21::TEXTURE0);
        gl21::BindTexture(gl21::TEXTURE_2D, t);
        gl21::ActiveTexture(unit as u32);
    }
}

/// A new texture with `tex`'s level 0 recoloured and its filtering and
/// wrapping (mipmaps made by GL). Leaves `tex` bound.
unsafe fn make_copy(tex: u32) -> Option<u32> {
    let (mut w, mut h) = (0, 0);
    gl21::GetTexLevelParameteriv(gl21::TEXTURE_2D, 0, gl21::TEXTURE_WIDTH, &mut w);
    gl21::GetTexLevelParameteriv(gl21::TEXTURE_2D, 0, gl21::TEXTURE_HEIGHT, &mut h);
    if w <= 0 || h <= 0 {
        return None;
    }
    let params = [gl21::TEXTURE_MIN_FILTER, gl21::TEXTURE_MAG_FILTER, gl21::TEXTURE_WRAP_S, gl21::TEXTURE_WRAP_T];
    let mut values = [0; 4];
    for (p, v) in params.iter().zip(values.iter_mut()) {
        gl21::GetTexParameteriv(gl21::TEXTURE_2D, *p, v);
    }
    let mut px = vec![0u8; (w * h * 4) as usize];
    let (mut pack, mut unpack) = (0, 0);
    gl21::GetIntegerv(gl21::PACK_ALIGNMENT, &mut pack);
    gl21::GetIntegerv(gl21::UNPACK_ALIGNMENT, &mut unpack);
    gl21::PixelStorei(gl21::PACK_ALIGNMENT, 1);
    gl21::PixelStorei(gl21::UNPACK_ALIGNMENT, 1);
    gl21::GetTexImage(gl21::TEXTURE_2D, 0, gl21::RGBA, gl21::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
    recolour_pixels(&mut px, target());
    let mut copy = 0;
    gl21::GenTextures(1, &mut copy);
    gl21::BindTexture(gl21::TEXTURE_2D, copy);
    for (p, v) in params.iter().zip(values.iter()) {
        gl21::TexParameteri(gl21::TEXTURE_2D, *p, *v);
    }
    gl21::TexParameteri(gl21::TEXTURE_2D, gl21::GENERATE_MIPMAP, gl21::TRUE as _);
    gl21::TexImage2D(gl21::TEXTURE_2D, 0, gl21::RGBA as _, w, h, 0, gl21::RGBA, gl21::UNSIGNED_BYTE, px.as_ptr() as *const _);
    gl21::PixelStorei(gl21::PACK_ALIGNMENT, pack);
    gl21::PixelStorei(gl21::UNPACK_ALIGNMENT, unpack);
    gl21::BindTexture(gl21::TEXTURE_2D, tex);
    println!("laser: dot sheet {tex} ({w}x{h}) recoloured {} into texture {copy}", name());
    Some(copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_stays_red() {
        for c in [[1.0, 0.125, 0.125], [0.5, 0.5, 1.0], [1.0, 1.0, 1.0], [0.3, 0.1, 0.0]] {
            let s = shift(c, COLOURS[0].1);
            for k in 0..3 {
                assert!((s[k] - c[k]).abs() < 1e-6, "{c:?} -> {s:?}");
            }
        }
    }

    #[test]
    fn beam_colours() {
        // The beam's red (1, 0.125, 0.125): the grey part stays, the red part moves.
        let b = shift([1.0, 0.125, 0.125], COLOURS[1].1);
        assert!((b[0] - (0.125 + 0.875 * 0.16)).abs() < 1e-6 && (b[2] - 1.0).abs() < 1e-6);
        // White and the blue flash (no red part) don't change.
        assert_eq!(shift([1.0, 1.0, 1.0], COLOURS[2].1), [1.0, 1.0, 1.0]);
        assert_eq!(shift([0.5, 0.5, 1.0], COLOURS[3].1), [0.5, 0.5, 1.0]);
    }

    #[test]
    fn names() {
        assert_eq!((by_name("Blue"), by_name("purple"), by_name("red")), (Some(1), None, Some(0)));
        choose(1);
        assert!(name() == "blue" && recolour());
        choose(0);
        assert!(!recolour());
    }
}

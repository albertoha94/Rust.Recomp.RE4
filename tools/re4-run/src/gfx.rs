//! Graphics: the SDL window, one OpenGL ES 1.1 context (touchHLE's
//! GLES1-on-GL2 layer, see gles/) and the game's GL calls.
//!
//! The game's GL arguments come straight from its registers and stack
//! (softfp: a float is passed as its bits in a core register). Guest memory is
//! one block of host memory, so a guest pointer becomes `base + address`; a
//! vertex/index "pointer" is an offset instead while a buffer is bound.

use crate::gles::gles1_on_gl2::GLES1OnGL2Context;
use crate::gles::{gl21compat_raw as gl21, gles11_raw as gles11, GLESContext, GLES};
use crate::no_window::{Cause, Failed};
use crate::window::Window;
use crate::{Cpu, Host};
use std::collections::HashMap;

/// The iPhone screen in points (portrait), and the window scale.
pub const SCREEN_W: u32 = 320;
pub const SCREEN_H: u32 = 480;
pub const SCALE: u32 = 2;

/// Render scale: the game draws into a framebuffer this many times its own
/// 320 x 480 (as touchHLE's --scale-hack), and present() fits that to the
/// window. `--scale=N` (or RE4_RENDER_SCALE=N) sets it; by default it is
/// picked from the desktop size in Gfx::new (see auto_scale).
pub static RENDER_SCALE: std::sync::OnceLock<i32> = std::sync::OnceLock::new();

pub fn render_scale() -> i32 {
    RENDER_SCALE.get().copied().unwrap_or(1)
}

/// The format of a renderbuffer the game asks for: 24 bits for its 16-bit depth
/// buffer. Its planes are 1 and 2000 apart, so far away 16 bits can't tell a
/// wall from what lies just in front of it (the church's windows, a painting):
/// the two showed in stripes. The PowerVR GPUs it was made for work out depth
/// more finely than the buffer it asks for.
pub fn depth_format(asked: u32) -> u32 {
    const DEPTH_COMPONENT16: u32 = 0x81a5;
    const DEPTH_COMPONENT24: u32 = 0x81a6;
    if asked == DEPTH_COMPONENT16 {
        DEPTH_COMPONENT24
    } else {
        asked
    }
}

/// Enough scale for a full-screen picture on a `w` x `h` desktop: its 3:2
/// picture height over the game's 320, rounded up (1080p: 4, 1440p: 5,
/// 4K: 7), at most 8.
pub fn auto_scale(w: u32, h: u32) -> i32 {
    let (_, _, _, ph) = crate::window::fit(w, h);
    ((ph / 320.0).ceil() as i32).clamp(1, 8)
}

pub struct Gfx {
    pub window: Window,
    ctx: GLES1OnGL2Context,
    strings: HashMap<u32, u32>,
    present_fbo: u32,
    present_tex: u32,
    /// Texture for movie frames (movie.rs).
    movie_tex: u32,
    /// A movie covers the screen: the game's own frames aren't shown.
    pub movie_on: bool,
    /// Rotation (degrees, counter-clockwise) from the portrait renderbuffer to
    /// the landscape window.
    pub rotation: f32,
    pub frames: u64,
    /// Set while the run loop draws an in-between frame (RE4_EXTRA_RENDER):
    /// it is shown but not counted, and not captured.
    pub extra: bool,
    /// In-between frames shown so far.
    pub extra_frames: u64,
    /// Menu pointer to draw (landscape game points), from input.rs.
    pub pointer: Option<(f32, f32)>,
    /// Focused button's rectangle (x, y, w, h, landscape points), from input.rs.
    pub focus: Option<[f32; 4]>,
    /// Controller overlay badges, from input.rs.
    pub badges: Vec<Badge>,
    /// The port's own menu parts (colour bar, lobby chips), from colorui.rs.
    pub ui: Vec<Ui>,
    /// Set by uikit.rs when the next presented frame is saved as a screenshot:
    /// `present` then reads the finished picture before the buffer swap.
    pub capture_next: bool,
    /// That picture: width, height, BGR rows bottom-up.
    captured: Option<(u32, u32, Vec<u8>)>,
}

/// One controller overlay badge: a coloured disc with the button's name.
#[derive(Clone, Copy)]
pub struct Badge {
    /// Centre, landscape game points.
    pub at: (f32, f32),
    pub label: &'static str,
    pub colour: [f32; 3],
}

/// One of the port's own menu parts, in landscape game points.
#[derive(Clone, Debug)]
pub enum Ui {
    /// Filled rectangle (x, y, w, h), RGBA.
    Rect([f32; 4], [f32; 4]),
    /// Rectangle outline, RGB, line width in points.
    Frame([f32; 4], [f32; 3], f32),
    /// Disc: centre, radius, RGB, with a rim of this colour.
    Disc((f32, f32), f32, [f32; 3], [f32; 3]),
    /// Filled triangle, RGB.
    Tri([(f32, f32); 3], [f32; 3]),
    /// Text in capitals (5 x 7 font): left end and vertical centre, dot size, RGBA.
    Text((f32, f32), String, f32, [f32; 4]),
    /// Rounded rectangle (x, y, w, h), corner radius, RGBA at the top and at
    /// the bottom (a vertical gradient).
    RoundRect([f32; 4], f32, [f32; 4], [f32; 4]),
    /// Filled circle: centre, radius, RGBA.
    Circle((f32, f32), f32, [f32; 4]),
    /// Text in the game's menu font (font.rs): left end and vertical centre,
    /// cell height in points, RGBA; with a soft dark shadow. Falls back to the
    /// 5 x 7 font until the game's font is known.
    Label((f32, f32), String, f32, [f32; 4]),
    /// Filled polygon (any simple outline, either winding), RGBA at its top
    /// and at its bottom (a vertical gradient).
    Poly(Vec<(f32, f32)>, [f32; 4], [f32; 4]),
    /// A picture from the game's round icon sheet (textures.rs `icon_tex`;
    /// nothing if it isn't uploaded): where (x, y, w, h), the sheet's part
    /// (texels: x, y, w, h), tint RGBA.
    Icon([f32; 4], [f32; 4], [f32; 4]),
    /// The selection box around a rectangle, with an opacity.
    Select([f32; 4], f32),
    /// A line in a system font (systext.rs, Arial; the game's font
    /// elsewhere): x is its left end (align 0) or centre (align 0.5), the
    /// capitals' middle at y, capital height in points, bold, align, RGBA.
    SysText((f32, f32), String, f32, bool, f32, [f32; 4]),
}

impl Ui {
    /// The same shape with its opacity times `a` (for fades). Discs and
    /// triangles (RGB) become their RGBA equivalents; outlines can't fade.
    pub fn faded(self, a: f32) -> Ui {
        let f = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * a];
        let g = |c: [f32; 3]| [c[0], c[1], c[2], a];
        match self {
            Ui::Rect(r, c) => Ui::Rect(r, f(c)),
            // An outline has no opacity: kept as it is.
            Ui::Frame(r, c, w) => Ui::Frame(r, c, w),
            Ui::Disc(c, r, fill, _) => Ui::Circle(c, r, g(fill)),
            Ui::Tri(t, c) => Ui::Poly(t.to_vec(), g(c), g(c)),
            Ui::Text(o, t, d, c) => Ui::Text(o, t, d, f(c)),
            Ui::RoundRect(r, rad, top, bottom) => Ui::RoundRect(r, rad, f(top), f(bottom)),
            Ui::Circle(c, r, col) => Ui::Circle(c, r, f(col)),
            Ui::Label(o, t, h, c) => Ui::Label(o, t, h, f(c)),
            Ui::Poly(v, top, bottom) => Ui::Poly(v, f(top), f(bottom)),
            Ui::Icon(r, src, c) => Ui::Icon(r, src, f(c)),
            Ui::Select(r, o) => Ui::Select(r, o * a),
            Ui::SysText(o, t, s, bold, al, c) => Ui::SysText(o, t, s, bold, al, f(c)),
        }
    }

    /// The same shape `k` times as big, its points measured from (0, 0) and
    /// placed around `at`.
    pub fn scaled(self, k: f32, at: (f32, f32)) -> Ui {
        let p = |(x, y): (f32, f32)| (at.0 + x * k, at.1 + y * k);
        let r = |q: [f32; 4]| [at.0 + q[0] * k, at.1 + q[1] * k, q[2] * k, q[3] * k];
        match self {
            Ui::Rect(q, c) => Ui::Rect(r(q), c),
            Ui::Frame(q, c, w) => Ui::Frame(r(q), c, w * k),
            Ui::Disc(c, rad, f, rim) => Ui::Disc(p(c), rad * k, f, rim),
            Ui::Tri(t, c) => Ui::Tri(t.map(p), c),
            Ui::Text(o, t, d, c) => Ui::Text(p(o), t, d * k, c),
            Ui::RoundRect(q, rad, a, b) => Ui::RoundRect(r(q), rad * k, a, b),
            Ui::Circle(c, rad, col) => Ui::Circle(p(c), rad * k, col),
            Ui::Label(o, t, hgt, c) => Ui::Label(p(o), t, hgt * k, c),
            Ui::Poly(v, a, b) => Ui::Poly(v.into_iter().map(p).collect(), a, b),
            Ui::Icon(q, src, o) => Ui::Icon(r(q), src, o),
            Ui::Select(q, o) => Ui::Select(r(q), o),
            Ui::SysText(o, t, s, bold, al, c) => Ui::SysText(p(o), t, s * k, bold, al, c),
        }
    }
}

/// Triangles covering a simple polygon (ear clipping), as index triples.
pub fn triangulate(p: &[(f32, f32)]) -> Vec<[usize; 3]> {
    let n = p.len();
    let mut out = Vec::new();
    if n < 3 {
        return out;
    }
    let area: f32 = (0..n).map(|i| {
        let (a, b) = (p[i], p[(i + 1) % n]);
        a.0 * b.1 - b.0 * a.1
    }).sum();
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let cross = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let inside = |q: (f32, f32), a, b, c| {
        let (d1, d2, d3) = (cross(a, b, q) * sign, cross(b, c, q) * sign, cross(c, a, q) * sign);
        // On an edge counts as inside: such a point (a reflex corner) must
        // not be cut off.
        d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0
    };
    let mut idx: Vec<usize> = (0..n).collect();
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let m = idx.len();
        let mut cut = None;
        for k in 0..m {
            let (i0, i1, i2) = (idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]);
            let (a, b, c) = (p[i0], p[i1], p[i2]);
            if cross(a, b, c) * sign <= 0.0 {
                continue;
            }
            if idx.iter().any(|&j| p[j] != a && p[j] != b && p[j] != c && inside(p[j], a, b, c)) {
                continue;
            }
            cut = Some(k);
            out.push([i0, i1, i2]);
            break;
        }
        match cut {
            Some(k) => {
                idx.remove(k);
            }
            None => break,
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

/// 5 x 7 glyphs for the port's menu text (rows top down, bit 4 = left);
/// letters are drawn as capitals.
fn glyph5(ch: char) -> [u8; 7] {
    match ch {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [31, 2, 4, 2, 1, 17, 14],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [6, 8, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 2, 12],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        ',' => [0, 0, 0, 0, 12, 4, 8],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        ':' => [0, 12, 12, 0, 12, 12, 0],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        '/' => [1, 1, 2, 4, 8, 16, 16],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        '(' => [2, 4, 8, 8, 8, 4, 2],
        ')' => [8, 4, 2, 2, 2, 4, 8],
        '\'' => [4, 4, 8, 0, 0, 0, 0],
        '\u{b7}' => [0, 0, 0, 4, 0, 0, 0],
        _ => [0; 7],
    }
}


/// Window pixels per landscape point while the port's shapes are drawn
/// (`SysText` draws its text at that exact size).
static UI_PX_PER_PT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

thread_local! {
    /// `SysText` lines already drawn into a texture: (text, em px, bold) ->
    /// (GL texture, width, height, baseline) in pixels.
    static SYS_TEXT: std::cell::RefCell<HashMap<(String, i32, bool), Option<(u32, u32, u32, u32)>>> = std::cell::RefCell::new(HashMap::new());
}

/// The texture of a `SysText` line (made on first use; None if the system
/// can't draw it).
unsafe fn sys_text_tex(text: &str, em: i32, bold: bool) -> Option<(u32, u32, u32, u32)> {
    use gl21 as gl;
    SYS_TEXT.with(|m| {
        *m.borrow_mut().entry((text.to_string(), em, bold)).or_insert_with(|| {
            let line = crate::systext::render(text, em, bold)?;
            let rgba: Vec<u8> = line.coverage.iter().flat_map(|&c| [255, 255, 255, c]).collect();
            let mut tex = 0;
            gl::GenTextures(1, &mut tex);
            gl::BindTexture(gl::TEXTURE_2D, tex);
            gl::PixelStorei(gl::UNPACK_ALIGNMENT, 1);
            gl::TexImage2D(gl::TEXTURE_2D, 0, gl::RGBA as _, line.w as _, line.h as _, 0, gl::RGBA, gl::UNSIGNED_BYTE, rgba.as_ptr() as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE as _);
            Some((tex, line.w, line.h, line.baseline))
        })
    })
}

unsafe fn draw_ui(items: &[Ui]) {
    use gl21 as gl;
    let quad = |x: f32, y: f32, w: f32, h: f32| {
        for (qx, qy) in [(x, y), (x + w, y), (x + w, y + h), (x, y + h)] {
            let (vx, vy) = ndc(qx, qy);
            gl::Vertex2f(vx, vy);
        }
    };
    for it in items {
        match it {
            Ui::Rect([x, y, w, h], c) => {
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::Color4f(c[0], c[1], c[2], c[3]);
                gl::Begin(gl::QUADS);
                quad(*x, *y, *w, *h);
                gl::End();
                gl::Disable(gl::BLEND);
            }
            Ui::Select(r, a) => draw_selection(*r, *a),
            Ui::Frame([x, y, w, h], c, t) => {
                gl::Color3f(c[0], c[1], c[2]);
                gl::Begin(gl::QUADS);
                quad(*x, *y, *w, *t);
                quad(*x, y + h - t, *w, *t);
                quad(*x, *y, *t, *h);
                quad(x + w - t, *y, *t, *h);
                gl::End();
            }
            Ui::Disc((cx, cy), r, c, rim) => {
                for (rr, col) in [(r + 1.2, rim), (*r, c)] {
                    gl::Color3f(col[0], col[1], col[2]);
                    gl::Begin(gl::TRIANGLE_FAN);
                    let (vx, vy) = ndc(*cx, *cy);
                    gl::Vertex2f(vx, vy);
                    for k in 0..=28 {
                        let a = k as f32 / 28.0 * std::f32::consts::TAU;
                        let (vx, vy) = ndc(cx + rr * a.cos(), cy + rr * a.sin());
                        gl::Vertex2f(vx, vy);
                    }
                    gl::End();
                }
            }
            Ui::Tri(p, c) => {
                gl::Color3f(c[0], c[1], c[2]);
                gl::Begin(gl::TRIANGLES);
                for (x, y) in p {
                    let (vx, vy) = ndc(*x, *y);
                    gl::Vertex2f(vx, vy);
                }
                gl::End();
            }
            Ui::RoundRect([x, y, w, h], r, top, bottom) => {
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::ShadeModel(gl::SMOOTH);
                let r = r.min(w / 2.0).min(h / 2.0);
                let shade = |py: f32| {
                    let t = ((py - y) / h).clamp(0.0, 1.0);
                    let m = |i: usize| top[i] + (bottom[i] - top[i]) * t;
                    gl::Color4f(m(0), m(1), m(2), m(3));
                };
                gl::Begin(gl::TRIANGLE_FAN);
                let (cx, cy) = (x + w / 2.0, y + h / 2.0);
                shade(cy);
                let (vx, vy) = ndc(cx, cy);
                gl::Vertex2f(vx, vy);
                // Corners clockwise from the top left, 8 steps each.
                let corners = [(x + r, y + r, 180.0_f32), (x + w - r, y + r, 270.0), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, 90.0)];
                let mut first = None;
                for (ox, oy, start) in corners {
                    for k in 0..=8 {
                        let a = (start + k as f32 * 90.0 / 8.0).to_radians();
                        let (px, py) = (ox + r * a.cos(), oy + r * a.sin());
                        first.get_or_insert((px, py));
                        shade(py);
                        let (vx, vy) = ndc(px, py);
                        gl::Vertex2f(vx, vy);
                    }
                }
                if let Some((px, py)) = first {
                    shade(py);
                    let (vx, vy) = ndc(px, py);
                    gl::Vertex2f(vx, vy);
                }
                gl::End();
                gl::Disable(gl::BLEND);
            }
            Ui::Label((x0, cy), text, size, c) => {
                let (Some(font), Some(tex)) = (crate::font::get(), crate::textures::font_tex()) else {
                    draw_ui(&[Ui::Text((*x0, *cy), text.clone(), fallback_px(*size), *c)]);
                    continue;
                };
                let k = size / font.cell_h;
                let top = cy - size / 2.0;
                gl::Enable(gl::TEXTURE_2D);
                gl::BindTexture(gl::TEXTURE_2D, tex);
                gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::MODULATE as _);
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                // A shadow a little down and right, then the text.
                let shadow = size * 0.06;
                for (dx, col) in [(shadow, [0.0, 0.03, 0.03, c[3] * 0.7]), (0.0, *c)] {
                    gl::Color4f(col[0], col[1], col[2], col[3]);
                    gl::Begin(gl::QUADS);
                    let mut x = *x0 + dx;
                    for ch in text.chars() {
                        let Some(g) = font.glyph(ch) else { continue };
                        let (w, h) = (g.w * k, font.cell_h * k);
                        let (u0, v0, u1, v1) = (g.x / font.tex_w, g.y / font.tex_h, (g.x + g.w) / font.tex_w, (g.y + font.cell_h) / font.tex_h);
                        for (px, py, u, v) in [(x, top + dx, u0, v0), (x + w, top + dx, u1, v0), (x + w, top + dx + h, u1, v1), (x, top + dx + h, u0, v1)] {
                            gl::TexCoord2f(u, v);
                            let (vx, vy) = ndc(px, py);
                            gl::Vertex2f(vx, vy);
                        }
                        x += w;
                    }
                    gl::End();
                }
                gl::Disable(gl::BLEND);
                gl::Disable(gl::TEXTURE_2D);
            }
            Ui::Icon([x, y, w, h], [sx, sy, sw, sh], c) => {
                let Some(tex) = crate::textures::icon_tex() else { continue };
                // The sheet's texels, whatever size it was uploaded at.
                let (tw, th) = crate::textures::ICON_SHEET_SIZE;
                let (u0, v0, u1, v1) = (sx / tw, sy / th, (sx + sw) / tw, (sy + sh) / th);
                gl::Enable(gl::TEXTURE_2D);
                gl::BindTexture(gl::TEXTURE_2D, tex);
                gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::MODULATE as _);
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::Color4f(c[0], c[1], c[2], c[3]);
                gl::Begin(gl::QUADS);
                for (px, py, u, v) in [(*x, *y, u0, v0), (x + w, *y, u1, v0), (x + w, y + h, u1, v1), (*x, y + h, u0, v1)] {
                    gl::TexCoord2f(u, v);
                    let (vx, vy) = ndc(px, py);
                    gl::Vertex2f(vx, vy);
                }
                gl::End();
                gl::Disable(gl::BLEND);
                gl::Disable(gl::TEXTURE_2D);
            }
            Ui::SysText((cx, cy), text, cap, bold, align, c) => {
                let k = f32::from_bits(UI_PX_PER_PT.load(std::sync::atomic::Ordering::Relaxed));
                let em = (cap * k / crate::systext::CAP_PER_EM).round() as i32;
                let Some((tex, w, h, base)) = (k > 0.0 && em > 0).then(|| sys_text_tex(text, em, *bold)).flatten() else {
                    // No system font: the game's font, about as tall.
                    let size = cap * 2.0;
                    let x = cx - label_width(text, size) * align;
                    draw_ui(&[Ui::Label((x, *cy), text.clone(), size, *c)]);
                    continue;
                };
                // Pixels -> points; the capitals' top is a cap height above
                // the baseline.
                let (wp, hp) = (w as f32 / k, h as f32 / k);
                // The bitmap has 2 pixels of margin on each side (systext.rs).
                let left = cx - 2.0 / k - (wp - 4.0 / k) * align;
                let cap_px = em as f32 * crate::systext::CAP_PER_EM;
                let top = cy - cap / 2.0 - (base as f32 - cap_px) / k;
                // Whole pixels, so the text stays sharp.
                let snap = |v: f32| (v * k).round() / k;
                let (x, y) = (snap(left), snap(top));
                gl::Enable(gl::TEXTURE_2D);
                gl::BindTexture(gl::TEXTURE_2D, tex);
                gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::MODULATE as _);
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::Color4f(c[0], c[1], c[2], c[3]);
                gl::Begin(gl::QUADS);
                for (px, py, u, v) in [(x, y, 0.0, 0.0), (x + wp, y, 1.0, 0.0), (x + wp, y + hp, 1.0, 1.0), (x, y + hp, 0.0, 1.0)] {
                    gl::TexCoord2f(u, v);
                    let (vx, vy) = ndc(px, py);
                    gl::Vertex2f(vx, vy);
                }
                gl::End();
                gl::Disable(gl::BLEND);
                gl::Disable(gl::TEXTURE_2D);
            }
            Ui::Poly(pts, top, bottom) => {
                let (y0, y1) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::ShadeModel(gl::SMOOTH);
                gl::Begin(gl::TRIANGLES);
                for t in triangulate(pts) {
                    for i in t {
                        let (px, py) = pts[i];
                        let k = if y1 > y0 { (py - y0) / (y1 - y0) } else { 0.0 };
                        let m = |j: usize| top[j] + (bottom[j] - top[j]) * k;
                        gl::Color4f(m(0), m(1), m(2), m(3));
                        let (vx, vy) = ndc(px, py);
                        gl::Vertex2f(vx, vy);
                    }
                }
                gl::End();
                gl::Disable(gl::BLEND);
            }
            Ui::Circle((cx, cy), r, c) => {
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::Color4f(c[0], c[1], c[2], c[3]);
                gl::Begin(gl::TRIANGLE_FAN);
                let (vx, vy) = ndc(*cx, *cy);
                gl::Vertex2f(vx, vy);
                for k in 0..=24 {
                    let a = k as f32 / 24.0 * std::f32::consts::TAU;
                    let (vx, vy) = ndc(cx + r * a.cos(), cy + r * a.sin());
                    gl::Vertex2f(vx, vy);
                }
                gl::End();
                gl::Disable(gl::BLEND);
            }
            Ui::Text((x0, cy), text, px, c) => {
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::Color4f(c[0], c[1], c[2], c[3]);
                gl::Begin(gl::QUADS);
                let y0 = cy - 3.5 * px;
                for (i, ch) in text.chars().enumerate() {
                    for (row, bits) in glyph5(ch.to_ascii_uppercase()).iter().enumerate() {
                        for col in 0..5 {
                            if bits & (16 >> col) != 0 {
                                quad(x0 + (i as f32 * 6.0 + col as f32) * px, y0 + row as f32 * px, *px, *px);
                            }
                        }
                    }
                }
                gl::End();
                gl::Disable(gl::BLEND);
            }
        }
    }
}

/// Width of a `Ui::Label` of `text` with cells `size` points high.
pub fn label_width(text: &str, size: f32) -> f32 {
    match (crate::font::get(), crate::textures::font_tex()) {
        (Some(f), Some(_)) => f.width(text, size),
        _ => (text.chars().count() as f32 * 6.0 - 1.0).max(0.0) * fallback_px(size),
    }
}

/// The 5 x 7 font's dot size standing in for a label `size` points high.
fn fallback_px(size: f32) -> f32 {
    size / 12.0
}

/// 3 x 5 glyphs for the badge labels (rows top down, bit 2 = left column).
fn glyph(ch: char) -> [u8; 5] {
    match ch {
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2],
        'L' => [4, 4, 4, 4, 7],
        'R' => [6, 5, 6, 5, 5],
        'T' => [7, 2, 2, 2, 2],
        'S' => [3, 4, 2, 1, 6],
        _ => [0; 5],
    }
}

/// Landscape game point -> GL window coordinates (-1..1, y up).
fn ndc(x: f32, y: f32) -> (f32, f32) {
    (x / 480.0 * 2.0 - 1.0, 1.0 - y / 320.0 * 2.0)
}

use crate::palette::{CORNER, PLATE, ACCENT, ACCENT_HI};

/// A rectangle outline `t` thick, as quads (landscape points), RGBA.
unsafe fn frame_quads([x, y, w, h]: [f32; 4], t: f32, c: [f32; 4]) {
    use gl21 as gl;
    gl::Color4f(c[0], c[1], c[2], c[3]);
    gl::Begin(gl::QUADS);
    for [qx, qy, qw, qh] in [[x, y, w, t], [x, y + h - t, w, t], [x, y + t, t, h - 2.0 * t], [x + w - t, y + t, t, h - 2.0 * t]] {
        for (px, py) in [(qx, qy), (qx + qw, qy), (qx + qw, qy + qh), (qx, qy + qh)] {
            let (vx, vy) = ndc(px, py);
            gl::Vertex2f(vx, vy);
        }
    }
    gl::End();
}

/// A button's rectangle with room for its box and glow on the screen: some of
/// the game's buttons (the inventory's Equip) go past its right edge.
fn on_screen([x, y, w, h]: [f32; 4]) -> [f32; 4] {
    const GLOW: f32 = 4.5;
    let (x0, y0) = (x.max(GLOW), y.max(GLOW));
    let (x1, y1) = ((x + w).min(480.0 - GLOW), (y + h).min(320.0 - GLOW));
    [x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)]
}

/// The selection box: the orange of the game's HUD buttons, with a soft
/// glow outside it and brighter corners.
unsafe fn draw_selection(r: [f32; 4], opacity: f32) {
    let [x, y, w, h] = on_screen(r);
    use gl21 as gl;
    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    // A dark line keeps it readable on light pictures, then the glow.
    frame_quads([x - 2.5, y - 2.5, w + 5.0, h + 5.0], 1.0, [PLATE[0], PLATE[1], PLATE[2], 0.55 * opacity]);
    for (grow, a) in [(4.5, 0.10), (3.5, 0.18), (2.5, 0.30)] {
        frame_quads([x - grow, y - grow, w + 2.0 * grow, h + 2.0 * grow], 1.0, [ACCENT[0], ACCENT[1], ACCENT[2], a * opacity]);
    }
    frame_quads([x - 1.5, y - 1.5, w + 3.0, h + 3.0], 1.2, [ACCENT_HI[0], ACCENT_HI[1], ACCENT_HI[2], 0.95 * opacity]);
    // Corners: short brackets, a little thicker.
    let (l, t) = (7.0_f32.min(w / 3.0), 2.0);
    let (x0, y0, x1, y1) = (x - 2.3, y - 2.3, x + w + 2.3, y + h + 2.3);
    gl::Color4f(CORNER[0], CORNER[1], CORNER[2], opacity);
    gl::Begin(gl::QUADS);
    for [qx, qy, qw, qh] in [
        [x0, y0, l, t], [x0, y0, t, l],
        [x1 - l, y0, l, t], [x1 - t, y0, t, l],
        [x0, y1 - t, l, t], [x0, y1 - l, t, l],
        [x1 - l, y1 - t, l, t], [x1 - t, y1 - l, t, l],
    ] {
        for (px, py) in [(qx, qy), (qx + qw, qy), (qx + qw, qy + qh), (qx, qy + qh)] {
            let (vx, vy) = ndc(px, py);
            gl::Vertex2f(vx, vy);
        }
    }
    gl::End();
    gl::Disable(gl::BLEND);
}

/// The menu pointer: a triangle pointing up and left, its tip at `at`
/// (landscape points), in the palette's orange (bright at the tip, deeper at the
/// base) with a dark outline and a bright inner edge. `px` is window pixels
/// per point (for the lines' width).
unsafe fn draw_pointer(at: (f32, f32), px: f32) {
    use gl21 as gl;
    const P: [(f32, f32); 3] = [(0.0, 0.0), (5.0, 18.0), (18.0, 5.0)];
    let v = |p: (f32, f32)| ndc(at.0 + p.0, at.1 + p.1);
    let shade = |p: (f32, f32)| {
        let t = ((p.0 + p.1) / 23.0).min(1.0);
        [ACCENT_HI[0] + (ACCENT[0] * 0.75 - ACCENT_HI[0]) * t, ACCENT_HI[1] + (ACCENT[1] * 0.75 - ACCENT_HI[1]) * t, ACCENT_HI[2] + (ACCENT[2] * 0.75 - ACCENT_HI[2]) * t]
    };
    gl::ShadeModel(gl::SMOOTH);
    gl::Begin(gl::TRIANGLES);
    for p in P {
        let c = shade(p);
        gl::Color3f(c[0], c[1], c[2]);
        let (x, y) = v(p);
        gl::Vertex2f(x, y);
    }
    gl::End();
    // A bright edge just inside, then the dark outline.
    let inner = |p: (f32, f32)| {
        let (gx, gy) = (23.0 / 3.0, 23.0 / 3.0);
        (gx + (p.0 - gx) * 0.78, gy + (p.1 - gy) * 0.78)
    };
    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    gl::LineWidth((px * 0.6).max(1.0));
    gl::Color4f(0.9, 1.0, 0.96, 0.55);
    gl::Begin(gl::LINE_LOOP);
    for p in P {
        let (x, y) = v(inner(p));
        gl::Vertex2f(x, y);
    }
    gl::End();
    gl::Disable(gl::BLEND);
    gl::LineWidth((px * 1.2).max(1.0));
    gl::Color3f(PLATE[0], PLATE[1], PLATE[2]);
    gl::Begin(gl::LINE_LOOP);
    for p in P {
        let (x, y) = v(p);
        gl::Vertex2f(x, y);
    }
    gl::End();
}

/// Draws the focus rectangle and the badges (GL state already set up for
/// untextured 2D in window space by `present`).
unsafe fn draw_overlay(focus: Option<[f32; 4]>, badges: &[Badge]) {
    use gl21 as gl;
    if let Some(r) = focus {
        draw_selection(r, 1.0);
    }
    for bd in badges {
        let (cx, cy) = bd.at;
        // Dark rim, then the coloured disc.
        for (r, col) in [(10.0, [0.05, 0.05, 0.05]), (8.5, bd.colour)] {
            gl::Color3f(col[0], col[1], col[2]);
            gl::Begin(gl::TRIANGLE_FAN);
            let (vx, vy) = ndc(cx, cy);
            gl::Vertex2f(vx, vy);
            for k in 0..=24 {
                let a = k as f32 / 24.0 * std::f32::consts::TAU;
                let (vx, vy) = ndc(cx + r * a.cos(), cy + r * a.sin());
                gl::Vertex2f(vx, vy);
            }
            gl::End();
        }
        // The label in white, centred.
        let n = bd.label.chars().count() as f32;
        let px = if n > 1.0 { 1.5 } else { 2.0 };
        let width = (n * 4.0 - 1.0) * px;
        let (x0, y0) = (cx - width / 2.0, cy - 2.5 * px);
        gl::Color3f(1.0, 1.0, 1.0);
        gl::Begin(gl::QUADS);
        for (i, ch) in bd.label.chars().enumerate() {
            for (row, bits) in glyph(ch).iter().enumerate() {
                for col in 0..3 {
                    if bits & (4 >> col) != 0 {
                        let x = x0 + (i as f32 * 4.0 + col as f32) * px;
                        let y = y0 + row as f32 * px;
                        for (qx, qy) in [(x, y), (x + px, y), (x + px, y + px), (x, y + px)] {
                            let (vx, vy) = ndc(qx, qy);
                            gl::Vertex2f(vx, vy);
                        }
                    }
                }
            }
        }
        gl::End();
    }
}

impl Gfx {
    /// Opens the window (landscape: the game's 480 x 320 screen, scaled).
    pub fn new(rotation: f32) -> Result<Gfx, Failed> {
        // RE4_WINDOW=WxH: another window size (tests of scaled output).
        let (ww, wh) = std::env::var("RE4_WINDOW").ok().and_then(|v| {
            let (a, b) = v.split_once('x')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        }).unwrap_or((SCREEN_H * SCALE, SCREEN_W * SCALE));
        let mut window = Window::new("Resident Evil 4 (native)", ww, wh)?;
        let scale = std::env::var("RE4_RENDER_SCALE").ok().and_then(|v| v.parse().ok());
        let scale = RENDER_SCALE.get().copied().or(scale).unwrap_or_else(|| {
            let (dw, dh) = window.desktop_size();
            auto_scale(dw, dh)
        });
        let _ = RENDER_SCALE.set(scale.clamp(1, 8));
        println!("render scale: {}", render_scale());
        let ctx = GLES1OnGL2Context::new(&mut window).map_err(|e| Failed::new(Cause::Graphics, e))?;
        let mut g = Gfx { window, ctx, strings: HashMap::new(), present_fbo: 0, present_tex: 0, movie_tex: 0, movie_on: false, rotation, frames: 0, extra: false, extra_frames: 0, pointer: None, focus: None, badges: Vec::new(), ui: Vec::new(), capture_next: false, captured: None };
        // Windows without a driver gives its own OpenGL 1.1 instead of an error.
        let version = g.gl_version();
        if !crate::no_window::is_gl21(&version) || !gl21::GenFramebuffersEXT::is_loaded() {
            return Err(Failed::new(Cause::Graphics, format!("the driver has OpenGL {version}")));
        }
        let desc = unsafe { g.gl().driver_description() };
        println!("OpenGL: {}", desc.replace('\n', ", "));
        Ok(g)
    }

    /// The driver's version string ("none" if it gives none).
    fn gl_version(&mut self) -> String {
        if crate::no_window::forced("gl1").is_some() {
            return "1.1.0".into();
        }
        let _g = self.gl(); // makes the context current
        let p = unsafe { gl21::GetString(gl21::VERSION) };
        if p.is_null() {
            return "none".into();
        }
        unsafe { std::ffi::CStr::from_ptr(p as *const _) }.to_string_lossy().into_owned()
    }

    pub fn gl(&mut self) -> Box<dyn GLES + '_> {
        self.ctx.make_current(&mut self.window)
    }

    /// Shows the bound renderbuffer in the window (presentRenderbuffer:).
    /// Draws it as a rotated, scaled quad and puts the game's GL state back.
    pub unsafe fn present(&mut self) {
        if self.movie_on {
            return;
        }
        let (ww, wh) = self.window.drawable_size();
        let rotation = self.rotation;
        let pointer = self.pointer;
        let focus = self.focus;
        let badges = self.badges.clone();
        let scheme = crate::notice::scheme(self.window.pad_count());
        let mut ui = crate::map::overlay(scheme);
        // The port's round button comes and goes with the game's wrench, in the
        // same picture; the port's windows are over it.
        if let Some(a) = crate::lyt::wrench(self.frames - self.extra as u64) {
            ui.extend(crate::achievements_ui::button().into_iter().map(|u| u.faded(a)));
        }
        // The interact prompt's key comes and goes with the game's icon.
        if let Some(c) = crate::lyt::event_key(self.frames - self.extra as u64) {
            ui.extend(crate::actions::prompt(scheme, crate::bindings::Action::Act, c, crate::lyt::ICON_KEY));
        }
        ui.extend(self.ui.iter().cloned());
        let (mut fbo, mut tex) = (self.present_fbo, self.present_tex);
        {
            let _g = self.gl(); // makes the context current; gl21 calls below use it
            crate::textures::late_logo();
            use gl21 as gl;
            fade_flush();
            // presentRenderbuffer: is not a GL call on iOS, so it must leave no
            // GL error. Keep an error the game left for its own glGetError,
            // and clear the ones this code raises (the driver's glPopAttrib
            // gives GL_INVALID_OPERATION every frame). A leftover error made
            // the game's texture creation fail: Chris's body was never drawn.
            let game_err = gl::GetError();
            let geti = |p: u32| {
                let mut v = 0;
                gl::GetIntegerv(p, &mut v);
                v
            };
            let rb = geti(gl::RENDERBUFFER_BINDING_EXT) as u32;
            let (mut w, mut h) = (0, 0);
            gl::GetRenderbufferParameterivEXT(gl::RENDERBUFFER_EXT, gl::RENDERBUFFER_WIDTH_EXT, &mut w);
            gl::GetRenderbufferParameterivEXT(gl::RENDERBUFFER_EXT, gl::RENDERBUFFER_HEIGHT_EXT, &mut h);
            let old_fb = geti(gl::FRAMEBUFFER_BINDING_EXT) as u32;
            let old_active = geti(gl::ACTIVE_TEXTURE) as u32;
            let old_client = geti(gl::CLIENT_ACTIVE_TEXTURE) as u32;
            let old_array = geti(gl::ARRAY_BUFFER_BINDING) as u32;
            gl::PushAttrib(gl::ALL_ATTRIB_BITS);
            gl::PushClientAttrib(gl::CLIENT_ALL_ATTRIB_BITS);
            gl::ActiveTexture(gl::TEXTURE1);
            gl::Disable(gl::TEXTURE_2D);
            gl::ActiveTexture(gl::TEXTURE0);
            gl::ClientActiveTexture(gl::TEXTURE0);
            let old_tex = geti(gl::TEXTURE_BINDING_2D) as u32;
            if fbo == 0 {
                gl::GenFramebuffersEXT(1, &mut fbo);
                gl::GenTextures(1, &mut tex);
            }
            // Renderbuffer -> texture.
            gl::BindFramebufferEXT(gl::FRAMEBUFFER_EXT, fbo);
            gl::FramebufferRenderbufferEXT(gl::FRAMEBUFFER_EXT, gl::COLOR_ATTACHMENT0_EXT, gl::RENDERBUFFER_EXT, rb);
            gl::BindTexture(gl::TEXTURE_2D, tex);
            gl::CopyTexImage2D(gl::TEXTURE_2D, 0, gl::RGB, 0, 0, w, h, 0);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR as _);
            gl::BindFramebufferEXT(gl::FRAMEBUFFER_EXT, 0);
            // Texture -> window.
            // The 3:2 picture, centred; the black bars come from the Clear
            // below (Clear fills the whole window, not just the viewport).
            let (vx, vy, vw, vh) = crate::window::fit(ww, wh);
            gl::Viewport(vx.round() as _, vy.round() as _, vw.round() as _, vh.round() as _);
            for cap in [
                gl::LIGHTING, gl::DEPTH_TEST, gl::BLEND, gl::CULL_FACE, gl::FOG, gl::ALPHA_TEST, gl::SCISSOR_TEST,
                gl::STENCIL_TEST, gl::COLOR_MATERIAL, gl::MATRIX_PALETTE_ARB,
            ] {
                gl::Disable(cap);
            }
            gl::ColorMask(1, 1, 1, 1);
            gl::Enable(gl::TEXTURE_2D);
            gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::REPLACE as _);
            gl::BindBuffer(gl::ARRAY_BUFFER, 0);
            for mode in [gl::TEXTURE, gl::PROJECTION, gl::MODELVIEW] {
                gl::MatrixMode(mode);
                gl::PushMatrix();
                gl::LoadIdentity();
            }
            gl::Rotatef(rotation, 0.0, 0.0, 1.0);
            gl::ClearColor(0.0, 0.0, 0.0, 1.0);
            gl::Clear(gl::COLOR_BUFFER_BIT);
            gl::Begin(gl::QUADS);
            for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                gl::TexCoord2f(u, v);
                gl::Vertex2f(u * 2.0 - 1.0, v * 2.0 - 1.0);
            }
            gl::End();
            if !ui.is_empty() {
                gl::LoadIdentity();
                gl::Disable(gl::TEXTURE_2D);
                UI_PX_PER_PT.store((vw / 480.0).to_bits(), std::sync::atomic::Ordering::Relaxed);
                draw_ui(&ui);
            }
            if focus.is_some() || !badges.is_empty() {
                gl::LoadIdentity();
                gl::Disable(gl::TEXTURE_2D);
                draw_overlay(focus, &badges);
            }
            // The menu pointer, over everything.
            if let Some(at) = pointer {
                gl::LoadIdentity();
                gl::Disable(gl::TEXTURE_2D);
                draw_pointer(at, vw / 480.0);
            }
            for mode in [gl::TEXTURE, gl::PROJECTION, gl::MODELVIEW] {
                gl::MatrixMode(mode);
                gl::PopMatrix();
            }
            gl::BindTexture(gl::TEXTURE_2D, old_tex);
            gl::BindBuffer(gl::ARRAY_BUFFER, old_array);
            gl::PopClientAttrib();
            gl::PopAttrib();
            gl::ActiveTexture(old_active);
            gl::ClientActiveTexture(old_client);
            gl::BindFramebufferEXT(gl::FRAMEBUFFER_EXT, old_fb);
            gl::BindRenderbufferEXT(gl::RENDERBUFFER_EXT, rb);
            for _ in 0..16 {
                if gl::GetError() == 0 {
                    break;
                }
            }
            if game_err != 0 {
                let mut pending = GL_ERR_PENDING.lock().unwrap();
                if *pending == 0 {
                    *pending = game_err;
                }
            }
        }
        self.present_fbo = fbo;
        self.present_tex = tex;
        // A screenshot is read from the back buffer before the swap: what the
        // front buffer holds after a swap is undefined (Mesa on Wayland gives
        // garbage; NVIDIA on Windows happened to keep the frame).
        if self.extra {
            if std::mem::take(&mut self.capture_next) {
                self.captured = Some(self.read_back_buffer(ww, wh));
            }
            self.swap();
            self.extra_frames += 1;
            return;
        }
        if std::mem::take(&mut self.capture_next) {
            self.captured = Some(self.read_back_buffer(ww, wh));
        }
        self.swap();
        self.frames += 1;
    }
}

impl Gfx {
    /// Shows one movie frame (RGB rows top down) in the 3:2 picture area and
    /// counts it as a presented frame. Leaves the game's GL state as it was.
    pub unsafe fn show_movie(&mut self, rgb: &[u8], w: u32, h: u32) {
        let (ww, wh) = self.window.drawable_size();
        let mut tex = self.movie_tex;
        {
            let _g = self.gl();
            use gl21 as gl;
            let game_err = gl::GetError();
            let geti = |p: u32| {
                let mut v = 0;
                gl::GetIntegerv(p, &mut v);
                v
            };
            let old_fb = geti(gl::FRAMEBUFFER_BINDING_EXT) as u32;
            let old_active = geti(gl::ACTIVE_TEXTURE) as u32;
            let old_client = geti(gl::CLIENT_ACTIVE_TEXTURE) as u32;
            let old_array = geti(gl::ARRAY_BUFFER_BINDING) as u32;
            let old_unpack = geti(gl::UNPACK_ALIGNMENT);
            gl::PushAttrib(gl::ALL_ATTRIB_BITS);
            gl::PushClientAttrib(gl::CLIENT_ALL_ATTRIB_BITS);
            gl::ActiveTexture(gl::TEXTURE1);
            gl::Disable(gl::TEXTURE_2D);
            gl::ActiveTexture(gl::TEXTURE0);
            gl::ClientActiveTexture(gl::TEXTURE0);
            let old_tex = geti(gl::TEXTURE_BINDING_2D) as u32;
            if tex == 0 {
                gl::GenTextures(1, &mut tex);
            }
            gl::BindFramebufferEXT(gl::FRAMEBUFFER_EXT, 0);
            gl::BindTexture(gl::TEXTURE_2D, tex);
            gl::PixelStorei(gl::UNPACK_ALIGNMENT, 1);
            gl::TexImage2D(gl::TEXTURE_2D, 0, gl::RGB as _, w as _, h as _, 0, gl::RGB, gl::UNSIGNED_BYTE, rgb.as_ptr() as *const _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE as _);
            gl::Viewport(0, 0, ww as _, wh as _);
            gl::ClearColor(0.0, 0.0, 0.0, 1.0);
            gl::Clear(gl::COLOR_BUFFER_BIT);
            // The movie keeps its own aspect ratio inside the window.
            let k = (ww as f32 / w as f32).min(wh as f32 / h as f32);
            let (vw, vh) = (w as f32 * k, h as f32 * k);
            gl::Viewport(((ww as f32 - vw) / 2.0).round() as _, ((wh as f32 - vh) / 2.0).round() as _, vw.round() as _, vh.round() as _);
            for cap in [
                gl::LIGHTING, gl::DEPTH_TEST, gl::BLEND, gl::CULL_FACE, gl::FOG, gl::ALPHA_TEST, gl::SCISSOR_TEST,
                gl::STENCIL_TEST, gl::COLOR_MATERIAL, gl::MATRIX_PALETTE_ARB,
            ] {
                gl::Disable(cap);
            }
            gl::ColorMask(1, 1, 1, 1);
            gl::Enable(gl::TEXTURE_2D);
            gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::REPLACE as _);
            gl::BindBuffer(gl::ARRAY_BUFFER, 0);
            for mode in [gl::TEXTURE, gl::PROJECTION, gl::MODELVIEW] {
                gl::MatrixMode(mode);
                gl::PushMatrix();
                gl::LoadIdentity();
            }
            gl::Begin(gl::QUADS);
            // Rows are top down: v = 0 is the top of the picture.
            for (u, v) in [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)] {
                gl::TexCoord2f(u, v);
                gl::Vertex2f(u * 2.0 - 1.0, 1.0 - v * 2.0);
            }
            gl::End();
            for mode in [gl::TEXTURE, gl::PROJECTION, gl::MODELVIEW] {
                gl::MatrixMode(mode);
                gl::PopMatrix();
            }
            gl::PixelStorei(gl::UNPACK_ALIGNMENT, old_unpack);
            gl::BindTexture(gl::TEXTURE_2D, old_tex);
            gl::BindBuffer(gl::ARRAY_BUFFER, old_array);
            gl::PopClientAttrib();
            gl::PopAttrib();
            gl::ActiveTexture(old_active);
            gl::ClientActiveTexture(old_client);
            gl::BindFramebufferEXT(gl::FRAMEBUFFER_EXT, old_fb);
            for _ in 0..16 {
                if gl::GetError() == 0 {
                    break;
                }
            }
            if game_err != 0 {
                let mut pending = GL_ERR_PENDING.lock().unwrap();
                if *pending == 0 {
                    *pending = game_err;
                }
            }
        }
        self.movie_tex = tex;
        if std::mem::take(&mut self.capture_next) {
            self.captured = Some(self.read_back_buffer(ww, wh));
        }
        self.swap();
        self.frames += 1;
    }

    /// Shows the drawn frame (SDL_GL_SwapWindow) with framebuffer 0, the
    /// window's, bound: on macOS (Apple's OpenGL on Metal, the view's layer)
    /// a swap made while another framebuffer is bound never reaches the
    /// window: it stayed black for the whole run (the game's own framebuffer
    /// is bound again before the swap). The game's binding is put back.
    /// Windows / Linux: the swap as before.
    fn swap(&mut self) {
        #[cfg(target_os = "macos")]
        unsafe {
            let mut fb = 0;
            {
                let _g = self.gl();
                gl21::GetIntegerv(gl21::FRAMEBUFFER_BINDING_EXT, &mut fb);
                gl21::BindFramebufferEXT(gl21::FRAMEBUFFER_EXT, 0);
            }
            self.window.swap_window();
            let _g = self.gl();
            gl21::BindFramebufferEXT(gl21::FRAMEBUFFER_EXT, fb as u32);
        }
        #[cfg(not(target_os = "macos"))]
        self.window.swap_window();
    }

    /// Saves what the window shows now as a 24-bit BMP (for checking a run).
    /// The picture is the game's own output: keep it in build/, never share it.
    /// The window's back buffer as BGR rows, bottom-up (call before the swap).
    unsafe fn read_back_buffer(&mut self, w: u32, h: u32) -> (u32, u32, Vec<u8>) {
        let mut px = vec![0u8; (w * h * 3) as usize];
        let _g = self.gl();
        let mut old_fb = 0;
        let mut old_align = 0;
        gl21::GetIntegerv(gl21::FRAMEBUFFER_BINDING_EXT, &mut old_fb);
        gl21::GetIntegerv(gl21::PACK_ALIGNMENT, &mut old_align);
        gl21::BindFramebufferEXT(gl21::FRAMEBUFFER_EXT, 0);
        gl21::ReadBuffer(gl21::BACK);
        gl21::PixelStorei(gl21::PACK_ALIGNMENT, 1);
        gl21::ReadPixels(0, 0, w as _, h as _, gl21::BGR, gl21::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
        gl21::PixelStorei(gl21::PACK_ALIGNMENT, old_align);
        gl21::BindFramebufferEXT(gl21::FRAMEBUFFER_EXT, old_fb as u32);
        while gl21::GetError() != 0 {} // leave no error for the game's glGetError
        (w, h, px)
    }

    pub unsafe fn save_window_bmp(&mut self, path: &std::path::Path) -> Result<(), String> {
        let (w, h, px) = self.captured.take().ok_or("no frame was captured for this screenshot")?;
        let row = (w * 3 + 3) & !3;
        let size = 54 + row * h;
        let mut f = Vec::with_capacity(size as usize);
        f.extend_from_slice(b"BM");
        for v in [size, 0, 54, 40, w, h] {
            f.extend_from_slice(&v.to_le_bytes());
        }
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&24u16.to_le_bytes());
        for v in [0u32, row * h, 2835, 2835, 0, 0] {
            f.extend_from_slice(&v.to_le_bytes());
        }
        for y in 0..h {
            let start = (y * w * 3) as usize;
            f.extend_from_slice(&px[start..start + (w * 3) as usize]);
            f.extend(std::iter::repeat(0).take((row - w * 3) as usize));
        }
        std::fs::write(path, f).map_err(|e| e.to_string())
    }
}

/// Client arrays the GL layer implements (vertex, normal, color, texcoord).
const CLIENT_ARRAYS: [u32; 4] = [0x8074, 0x8075, 0x8076, 0x8078];

/// The GL functions the game imports that are handled here.
pub fn is_gl(name: &str) -> bool {
    name.starts_with("gl") && !matches!(name, "glCurrentPaletteMatrixOES" | "glMatrixIndexPointerOES" | "glWeightPointerOES")
}

// Formats glGetIntegerv reports as compressed (as touchHLE: PVRTC + paletted).
const COMPRESSED_FORMATS: &[u32] = &[
    gles11::COMPRESSED_RGBA_PVRTC_2BPPV1_IMG,
    gles11::COMPRESSED_RGBA_PVRTC_4BPPV1_IMG,
    gles11::COMPRESSED_RGB_PVRTC_2BPPV1_IMG,
    gles11::COMPRESSED_RGB_PVRTC_4BPPV1_IMG,
    gles11::PALETTE4_R5_G6_B5_OES,
    gles11::PALETTE4_RGB5_A1_OES,
    gles11::PALETTE4_RGB8_OES,
    gles11::PALETTE4_RGBA4_OES,
    gles11::PALETTE4_RGBA8_OES,
    gles11::PALETTE8_R5_G6_B5_OES,
    gles11::PALETTE8_RGB5_A1_OES,
    gles11::PALETTE8_RGB8_OES,
    gles11::PALETTE8_RGBA4_OES,
    gles11::PALETTE8_RGBA8_OES,
];

/// glGetString answers of the real device (iPod touch 2nd gen, iOS 4.2.1; the
/// same values touchHLE reports).
fn gl_string(name: u32) -> &'static str {
    match name {
        gles11::VENDOR => "Imagination Technologies",
        gles11::RENDERER => "PowerVR MBXLite with VGPLite",
        gles11::VERSION => "OpenGL ES-CM 1.1 (76)",
        _ => "GL_APPLE_framebuffer_multisample GL_APPLE_texture_max_level GL_EXT_discard_framebuffer GL_EXT_texture_filter_anisotropic GL_EXT_texture_lod_bias GL_IMG_read_format GL_IMG_texture_compression_pvrtc GL_IMG_texture_format_BGRA8888 GL_OES_blend_subtract GL_OES_compressed_paletted_texture GL_OES_depth24 GL_OES_draw_texture GL_OES_framebuffer_object GL_OES_mapbuffer GL_OES_matrix_palette GL_OES_point_size_array GL_OES_point_sprite GL_OES_read_format GL_OES_rgb8_rgba8 GL_OES_texture_mirrored_repeat GL_OES_vertex_array_object ",
    }
}

/// touchHLE's workaround: fog with start == end draws nothing on desktop GL.
unsafe fn clamp_fog(g: &mut dyn GLES) -> Option<(f32, f32)> {
    let mut on = 0;
    g.GetBooleanv(gles11::FOG, &mut on);
    if on != 0 {
        let (mut s, mut e) = (0.0, 0.0);
        g.GetFloatv(gles11::FOG_START, &mut s);
        g.GetFloatv(gles11::FOG_END, &mut e);
        if s == e {
            g.Fogf(gles11::FOG_START, e - 0.001);
            return Some((s, e));
        }
    }
    None
}
unsafe fn restore_fog(g: &mut dyn GLES, b: Option<(f32, f32)>) {
    if let Some((s, e)) = b {
        g.Fogf(gles11::FOG_START, s);
        g.Fogf(gles11::FOG_END, e);
    }
}

/// A model faded by the colour's alpha keeps its shape. The game fades a
/// model (the inventory's Leon when a weapon is equipped) by drawing it with
/// `glColor4f(1, 1, 1, a)` and blending on (texture unit 0 MODULATE), and at
/// full opacity with blending off. Drawn that way each part blends on its own:
/// - the hair's alpha test (`GEQUAL 0.4`) sees texture alpha times `a`, so
///   below `a` = 0.4 Leon went bald (the user's first report);
/// - soft texels (alpha under 1) were drawn fainter than the rest;
/// - what is behind a part shows through it: the hair (fringe included, one
///   draw after the body) is blended over the already faded face, so the bright
///   forehead showed through the dark fringe at `a (1 - a)`, most at `a` = 0.5
///   (the user, after the second fix: "mainly in the fadeout", where the old
///   Leon's fringe lies over his eye).
/// So the model is drawn as at full opacity and then faded as one picture:
/// before its first draw the picture behind it is copied (`fade_start`), its
/// draws are made with blending off and colour alpha 1 (`begin_faded_draw`:
/// alpha test, depth and texels exactly as at full opacity), and before the
/// next other draw, clear, framebuffer or viewport change, or the frame's
/// present, the copy is drawn back over it with weight `1 - a`
/// (`fade_flush`): `a` times the model plus `1 - a` times what was behind.
/// Only for such a fade: blending SRC_ALPHA, ONE_MINUS_SRC_ALPHA with depth
/// writes on (a solid model; effects and see-through surfaces don't write
/// depth), lighting and the colour array off, colour alpha between 0 and 1,
/// and the enabled texture units only multiply alpha (`alpha_times_colour`).
/// RE4_FADELOG=1 logs each such draw.
unsafe fn faded_alpha(g: &mut dyn GLES) -> Option<f32> {
    let on = |g: &mut dyn GLES, cap| {
        let mut b = 0;
        g.GetBooleanv(cap, &mut b);
        b != 0
    };
    if !on(g, gles11::BLEND) || !on(g, gles11::DEPTH_WRITEMASK) || on(g, gles11::LIGHTING) || on(g, gles11::COLOR_ARRAY) {
        return None;
    }
    let mut col = [0f32; 4];
    g.GetFloatv(gles11::CURRENT_COLOR, col.as_mut_ptr());
    let a = col[3];
    if !(a > 0.0 && a < 1.0) {
        return None;
    }
    let (mut src, mut dst) = (0, 0);
    g.GetIntegerv(gles11::BLEND_SRC, &mut src);
    g.GetIntegerv(gles11::BLEND_DST, &mut dst);
    if src as u32 != gles11::SRC_ALPHA || dst as u32 != gles11::ONE_MINUS_SRC_ALPHA {
        return None;
    }
    alpha_times_colour(g).then_some(a)
}

/// The model being faded (`faded_alpha`): its alpha, the viewport, and the
/// copy of what was behind it.
struct FadeGroup {
    a: f32,
    vp: [i32; 4],
}
static FADE_GROUP: std::sync::Mutex<Option<FadeGroup>> = std::sync::Mutex::new(None);
/// The texture `fade_start` copies into (made once) and its size.
static FADE_TEX: std::sync::Mutex<(u32, i32, i32)> = std::sync::Mutex::new((0, 0, 0));

/// For a draw of a faded model: starts the model (or, if the alpha or
/// viewport changed, ends the last one first) and draws it as at full
/// opacity. Returns the colour to put back after the draw.
unsafe fn begin_faded_draw(g: &mut dyn GLES) -> Option<[f32; 4]> {
    let Some(a) = faded_alpha(g) else {
        fade_flush();
        return None;
    };
    let mut vp = [0i32; 4];
    g.GetIntegerv(gles11::VIEWPORT, vp.as_mut_ptr());
    let open = FADE_GROUP.lock().unwrap().as_ref().map(|f| f.a == a && f.vp == vp);
    if open == Some(false) {
        fade_flush();
    }
    if open != Some(true) {
        fade_start(vp);
        *FADE_GROUP.lock().unwrap() = Some(FadeGroup { a, vp });
    }
    let mut col = [0f32; 4];
    g.GetFloatv(gles11::CURRENT_COLOR, col.as_mut_ptr());
    g.Disable(gles11::BLEND);
    g.Color4f(col[0], col[1], col[2], 1.0);
    static LOG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *LOG.get_or_init(|| std::env::var_os("RE4_FADELOG").is_some()) {
        println!("faded draw: alpha {a}");
    }
    Some(col)
}
unsafe fn end_faded_draw(g: &mut dyn GLES, col: Option<[f32; 4]>) {
    if let Some(c) = col {
        g.Color4f(c[0], c[1], c[2], c[3]);
        g.Enable(gles11::BLEND);
    }
}

/// Copies the viewport's picture (what is behind the faded model).
unsafe fn fade_start(vp: [i32; 4]) {
    use gl21 as gl;
    let mut t = FADE_TEX.lock().unwrap();
    let mut old_active = 0;
    gl::GetIntegerv(gl::ACTIVE_TEXTURE, &mut old_active);
    gl::ActiveTexture(gl::TEXTURE0);
    let mut old_tex = 0;
    gl::GetIntegerv(gl::TEXTURE_BINDING_2D, &mut old_tex);
    if t.0 == 0 {
        gl::GenTextures(1, &mut t.0);
    }
    gl::BindTexture(gl::TEXTURE_2D, t.0);
    if (t.1, t.2) != (vp[2], vp[3]) {
        gl::TexImage2D(gl::TEXTURE_2D, 0, gl::RGBA as _, vp[2], vp[3], 0, gl::RGBA, gl::UNSIGNED_BYTE, std::ptr::null());
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::NEAREST as _);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::NEAREST as _);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE as _);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE as _);
        (t.1, t.2) = (vp[2], vp[3]);
    }
    gl::CopyTexSubImage2D(gl::TEXTURE_2D, 0, 0, 0, vp[0], vp[1], vp[2], vp[3]);
    gl::BindTexture(gl::TEXTURE_2D, old_tex as u32);
    gl::ActiveTexture(old_active as u32);
}

/// Ends the faded model, if one is open: draws the copy of what was behind it
/// over the viewport with weight `1 - a`, and puts the game's GL state back.
/// Called before anything that isn't one of its draws (`call`) and before
/// the frame is shown (`Gfx::present`).
pub unsafe fn fade_flush() {
    let Some(f) = FADE_GROUP.lock().unwrap().take() else { return };
    use gl21 as gl;
    let tex = FADE_TEX.lock().unwrap().0;
    let game_err = gl::GetError();
    let geti = |p: u32| {
        let mut v = 0;
        gl::GetIntegerv(p, &mut v);
        v
    };
    let old_active = geti(gl::ACTIVE_TEXTURE) as u32;
    let old_array = geti(gl::ARRAY_BUFFER_BINDING) as u32;
    let old_program = geti(gl::CURRENT_PROGRAM) as u32;
    gl::PushAttrib(gl::ALL_ATTRIB_BITS);
    for u in 1..4 {
        gl::ActiveTexture(gl::TEXTURE0 + u);
        gl::Disable(gl::TEXTURE_2D);
    }
    gl::ActiveTexture(gl::TEXTURE0);
    let old_tex = geti(gl::TEXTURE_BINDING_2D) as u32;
    for cap in [
        gl::LIGHTING, gl::DEPTH_TEST, gl::CULL_FACE, gl::FOG, gl::ALPHA_TEST, gl::STENCIL_TEST, gl::COLOR_MATERIAL,
        gl::MATRIX_PALETTE_ARB,
    ] {
        gl::Disable(cap);
    }
    gl::UseProgram(0);
    gl::BindBuffer(gl::ARRAY_BUFFER, 0);
    gl::Viewport(f.vp[0], f.vp[1], f.vp[2], f.vp[3]);
    gl::DepthMask(0);
    gl::ColorMask(1, 1, 1, 0);
    gl::Enable(gl::TEXTURE_2D);
    gl::BindTexture(gl::TEXTURE_2D, tex);
    gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::REPLACE as _);
    gl::Enable(gl::BLEND);
    gl::BlendColor(0.0, 0.0, 0.0, f.a);
    // out = (1 - a) * behind + a * model.
    gl::BlendFunc(gl::ONE_MINUS_CONSTANT_ALPHA, gl::CONSTANT_ALPHA);
    for mode in [gl::TEXTURE, gl::PROJECTION, gl::MODELVIEW] {
        gl::MatrixMode(mode);
        gl::PushMatrix();
        gl::LoadIdentity();
    }
    gl::Begin(gl::QUADS);
    for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
        gl::TexCoord2f(u, v);
        gl::Vertex2f(u * 2.0 - 1.0, v * 2.0 - 1.0);
    }
    gl::End();
    for mode in [gl::TEXTURE, gl::PROJECTION, gl::MODELVIEW] {
        gl::MatrixMode(mode);
        gl::PopMatrix();
    }
    gl::BindTexture(gl::TEXTURE_2D, old_tex);
    gl::PopAttrib();
    gl::ActiveTexture(old_active);
    gl::BindBuffer(gl::ARRAY_BUFFER, old_array);
    gl::UseProgram(old_program);
    // glPopAttrib raises an error on this driver (see `present`): clear what
    // this code raised, keep one the game left for its own glGetError.
    for _ in 0..16 {
        if gl::GetError() == 0 {
            break;
        }
    }
    if game_err != 0 {
        let mut pending = GL_ERR_PENDING.lock().unwrap();
        if *pending == 0 {
            *pending = game_err;
        }
    }
}

/// Whether the texture units leave the fragment's alpha a product that has
/// the primary colour's alpha in it: each enabled unit MODULATE, DECAL, BLEND
/// or ADD (alpha = previous times texture, or previous), or COMBINE with
/// alpha MODULATE / REPLACE of previous or primary colour; any other unit
/// (REPLACE: texture alpha only) says no, and so does no texture at all.
unsafe fn alpha_times_colour(g: &mut dyn GLES) -> bool {
    let mut active = 0;
    g.GetIntegerv(gles11::ACTIVE_TEXTURE, &mut active);
    let mut units = 0;
    g.GetIntegerv(gles11::MAX_TEXTURE_UNITS, &mut units);
    let env = |g: &mut dyn GLES, p| {
        let mut v = 0;
        g.GetTexEnviv(gles11::TEXTURE_ENV, p, &mut v);
        v as u32
    };
    let (mut ok, mut textured) = (true, false);
    for u in 0..units.clamp(1, 4) as u32 {
        g.ActiveTexture(gles11::TEXTURE0 + u);
        let mut en = 0;
        g.GetBooleanv(gles11::TEXTURE_2D, &mut en);
        if en == 0 {
            continue;
        }
        textured = true;
        let colour_src = |s: u32| s == gles11::PREVIOUS || s == gles11::PRIMARY_COLOR;
        ok = match env(g, gles11::TEXTURE_ENV_MODE) {
            gles11::MODULATE | gles11::DECAL | gles11::BLEND | gles11::ADD => true,
            gles11::COMBINE => {
                let (s0, s1) = (env(g, gles11::SRC0_ALPHA), env(g, gles11::SRC1_ALPHA));
                let (o0, o1) = (env(g, gles11::OPERAND0_ALPHA), env(g, gles11::OPERAND1_ALPHA));
                match env(g, gles11::COMBINE_ALPHA) {
                    gles11::MODULATE => o0 == gles11::SRC_ALPHA && o1 == gles11::SRC_ALPHA && (colour_src(s0) || colour_src(s1)),
                    gles11::REPLACE => o0 == gles11::SRC_ALPHA && colour_src(s0),
                    _ => false,
                }
            }
            _ => false,
        };
        if !ok {
            break;
        }
    }
    g.ActiveTexture(active as u32);
    ok && textured
}

/// Runs the game's GL call `name`. Returns false if it isn't one handled here.
pub fn call(h: &mut Host, c: &mut Cpu, name: &str) -> bool {
    if !is_gl(name) {
        return false;
    }
    if h.gfx.is_none() {
        if !h.gl_warned {
            h.gl_warned = true;
            println!("{name} called before an EAGLContext exists (ignored)");
        }
        c.r[0] = 0;
        return true;
    }
    let a: [u32; 9] = std::array::from_fn(|i| crate::os::arg(h, c, i as u32));
    let f = |i: usize| f32::from_bits(a[i]);
    let int = |i: usize| a[i] as i32;
    let base = h.base;
    let p = |i: usize| if a[i] == 0 { std::ptr::null_mut() } else { unsafe { base.add(a[i] as usize) as *mut std::ffi::c_void } };
    if name == "glGetString" {
        if let Some(&s) = h.gfx.as_ref().unwrap().strings.get(&a[0]) {
            c.r[0] = s;
        } else {
            let text = gl_string(a[0]);
            let s = crate::os::alloc_zeroed(h, text.len() as u32 + 1);
            for (k, b) in text.bytes().enumerate() {
                h.wr8(s + k as u32, b);
            }
            h.gfx.as_mut().unwrap().strings.insert(a[0], s);
            c.r[0] = s;
        }
        return true;
    }
    let gfx = h.gfx.as_mut().unwrap();
    let frame = gfx.frames;
    let mut gb = gfx.gl();
    let g: &mut dyn GLES = gb.as_mut();
    // A faded model ends before the picture is cleared or the target changes.
    if name == "glClear" || name == "glBindFramebufferOES" {
        unsafe { fade_flush() };
    }
    // Argument `i` as a pointer, or as an offset into the buffer bound at `binding`.
    macro_rules! array_ptr {
        ($i:expr, $binding:expr) => {{
            let mut bound = 0;
            g.GetIntegerv($binding, &mut bound);
            if bound != 0 {
                a[$i] as usize as *const std::ffi::c_void
            } else {
                p($i) as *const std::ffi::c_void
            }
        }};
    }
    let ab = gles11::ARRAY_BUFFER_BINDING;
    let r0: u32 = unsafe {
        match name {
            "glGetError" => match std::mem::take(&mut *GL_ERR_PENDING.lock().unwrap()) {
                0 => g.GetError(),
                e => e,
            },
            // GL_MATRIX_PALETTE_OES: the same calls RE_VS v7-v9 NOP for touchHLE.
            "glEnable" | "glDisable" | "glIsEnabled" if a[0] == 0x8840 => 0,
            "glEnable" => {
                g.Enable(a[0]);
                0
            }
            "glDisable" => {
                g.Disable(a[0]);
                0
            }
            "glEnableClientState" | "glDisableClientState" if !CLIENT_ARRAYS.contains(&a[0]) => {
                // Matrix-palette arrays (skinning) aren't in touchHLE's layer yet: note and skip.
                if h.ui.log.len() < 200 {
                    h.ui.log.push(format!("{name}({:#x}) skipped: array not supported", a[0]));
                }
                0
            }
            "glEnableClientState" => {
                g.EnableClientState(a[0]);
                0
            }
            "glDisableClientState" => {
                g.DisableClientState(a[0]);
                0
            }
            "glClientActiveTexture" => {
                g.ClientActiveTexture(a[0]);
                0
            }
            "glActiveTexture" => {
                g.ActiveTexture(a[0]);
                0
            }
            "glGetIntegerv" => {
                match a[0] {
                    gles11::NUM_COMPRESSED_TEXTURE_FORMATS => *(p(1) as *mut i32) = COMPRESSED_FORMATS.len() as i32,
                    gles11::COMPRESSED_TEXTURE_FORMATS => {
                        for (k, &fmt) in COMPRESSED_FORMATS.iter().enumerate() {
                            *(p(1) as *mut i32).add(k) = fmt as i32;
                        }
                    }
                    0x8cdf | 0x8d57 => *(p(1) as *mut i32) = 1, // MAX_COLOR_ATTACHMENTS, MAX_SAMPLES
                    pname => g.GetIntegerv(pname, p(1) as *mut i32),
                }
                0
            }
            "glHint" => {
                g.Hint(a[0], a[1]);
                0
            }
            "glFlush" => {
                g.Flush();
                0
            }
            "glAlphaFunc" => {
                g.AlphaFunc(a[0], f(1));
                0
            }
            "glBlendFunc" => {
                g.BlendFunc(a[0], a[1]);
                0
            }
            "glColorMask" => {
                g.ColorMask(a[0] as u8, a[1] as u8, a[2] as u8, a[3] as u8);
                0
            }
            "glCullFace" => {
                g.CullFace(a[0]);
                0
            }
            "glDepthFunc" => {
                g.DepthFunc(a[0]);
                0
            }
            "glDepthMask" => {
                g.DepthMask(a[0] as u8);
                0
            }
            "glFrontFace" => {
                g.FrontFace(a[0]);
                0
            }
            "glPolygonOffset" => {
                g.PolygonOffset(f(0), f(1));
                0
            }
            "glShadeModel" => {
                g.ShadeModel(a[0]);
                0
            }
            "glScissor" => {
                let k = render_scale();
                g.Scissor(int(0) * k, int(1) * k, int(2) * k, int(3) * k);
                0
            }
            "glViewport" => {
                let k = render_scale();
                g.Viewport(int(0) * k, int(1) * k, int(2) * k, int(3) * k);
                0
            }
            "glFogf" => {
                g.Fogf(a[0], f(1));
                0
            }
            "glFogfv" => {
                g.Fogfv(a[0], p(1) as *const f32);
                0
            }
            "glLightf" => {
                g.Lightf(a[0], a[1], f(2));
                0
            }
            "glLightfv" => {
                g.Lightfv(a[0], a[1], p(2) as *const f32);
                0
            }
            "glLightModelf" => {
                g.LightModelf(a[0], f(1));
                0
            }
            "glLightModelfv" => {
                g.LightModelfv(a[0], p(1) as *const f32);
                0
            }
            "glMaterialf" => {
                g.Materialf(a[0], a[1], f(2));
                0
            }
            "glMaterialfv" => {
                g.Materialfv(a[0], a[1], p(2) as *const f32);
                0
            }
            // Buffers
            "glGenBuffers" => {
                g.GenBuffers(int(0), p(1) as *mut u32);
                0
            }
            "glDeleteBuffers" => {
                g.DeleteBuffers(int(0), p(1) as *const u32);
                0
            }
            "glBindBuffer" => {
                g.BindBuffer(a[0], a[1]);
                0
            }
            "glBufferData" => {
                g.BufferData(a[0], a[1] as i32 as _, p(2), a[3]);
                0
            }
            "glBufferSubData" => {
                g.BufferSubData(a[0], a[1] as i32 as _, a[2] as i32 as _, p(3));
                0
            }
            // Vertex data
            "glColor4f" => {
                if crate::laser::active() {
                    let [r, gr, b] = crate::laser::colour4f(f(0), f(1), f(2));
                    g.Color4f(r, gr, b, f(3));
                } else {
                    g.Color4f(f(0), f(1), f(2), f(3));
                }
                0
            }
            "glColorPointer" => {
                let q = array_ptr!(3, ab);
                g.ColorPointer(int(0), a[1], int(2), q);
                0
            }
            "glNormalPointer" => {
                let q = array_ptr!(2, ab);
                g.NormalPointer(a[0], int(1), q);
                0
            }
            "glTexCoordPointer" => {
                let q = array_ptr!(3, ab);
                g.TexCoordPointer(int(0), a[1], int(2), q);
                0
            }
            "glVertexPointer" => {
                let q = array_ptr!(3, ab);
                let mut bound = 0;
                g.GetIntegerv(ab, &mut bound);
                *VP_DEBUG.lock().unwrap() = (a[0], a[1], a[2], a[3], bound != 0);
                g.VertexPointer(int(0), a[1], int(2), q);
                0
            }
            "glDrawArrays" => {
                let fog = clamp_fog(g);
                let laser_tex = if crate::laser::active() { crate::laser::before_draw() } else { None };
                let fade = begin_faded_draw(g);
                g.DrawArrays(a[0], int(1), int(2));
                end_faded_draw(g, fade);
                crate::laser::after_draw(laser_tex);
                restore_fog(g, fog);
                0
            }
            "glDrawElements" => {
                let q = array_ptr!(3, gles11::ELEMENT_ARRAY_BUFFER_BINDING);
                if debug_draws() {
                    let mut eb = 0;
                    g.GetIntegerv(gles11::ELEMENT_ARRAY_BUFFER_BINDING, &mut eb);
                    let (mut mv, mut pr) = ([0f32; 16], [0f32; 16]);
                    g.GetFloatv(gles11::MODELVIEW_MATRIX, mv.as_mut_ptr());
                    g.GetFloatv(gles11::PROJECTION_MATRIX, pr.as_mut_ptr());
                    let mut mode = 0;
                    g.GetIntegerv(gles11::MATRIX_MODE, &mut mode);
                    log_draw(base, a[1], a[2], a[3], eb != 0, &mv, &pr, mode as u32);
                }
                let fog = clamp_fog(g);
                let laser_tex = if crate::laser::active() { crate::laser::before_draw() } else { None };
                let fade = begin_faded_draw(g);
                g.DrawElements(a[0], int(1), a[2], q);
                end_faded_draw(g, fade);
                crate::laser::after_draw(laser_tex);
                restore_fog(g, fog);
                0
            }
            "glClear" => {
                g.Clear(a[0]);
                0
            }
            "glClearColor" => {
                g.ClearColor(f(0), f(1), f(2), f(3));
                0
            }
            // Textures
            "glPixelStorei" => {
                g.PixelStorei(a[0], int(1));
                0
            }
            "glGenTextures" => {
                g.GenTextures(int(0), p(1) as *mut u32);
                0
            }
            "glDeleteTextures" => {
                crate::textures::on_delete(std::slice::from_raw_parts(p(1) as *const u32, int(0).max(0) as usize));
                if crate::laser::recolour() {
                    std::slice::from_raw_parts(p(1) as *const u32, int(0).max(0) as usize).iter().for_each(|&t| crate::laser::forget(t));
                }
                g.DeleteTextures(int(0), p(1) as *const u32);
                0
            }
            "glBindTexture" => {
                g.BindTexture(a[0], a[1]);
                0
            }
            "glTexParameteri" => {
                g.TexParameteri(a[0], a[1], crate::textures::filter(a[1], int(2) as f32) as i32);
                0
            }
            "glTexParameterf" => {
                g.TexParameterf(a[0], a[1], crate::textures::filter(a[1], f(2)));
                0
            }
            "glTexImage2D" => {
                g.TexImage2D(a[0], int(1), int(2), int(3), int(4), int(5), a[6], a[7], p(8));
                crate::textures::on_upload(&mut *g, a[0], int(1), a[6], a[7], a[3], a[4], 0, p(8) as *const u8);
                if crate::laser::recolour() {
                    crate::laser::forget(crate::laser::bound_texture());
                }
                0
            }
            "glTexSubImage2D" => {
                if crate::textures::tex_log() {
                    let mut t = 0;
                    g.GetIntegerv(gles11::TEXTURE_BINDING_2D, &mut t);
                    println!("texlog sub tex={t} level={} at {},{} {}x{} fmt={:#x}", int(1), int(2), int(3), int(4), int(5), a[6]);
                }
                g.TexSubImage2D(a[0], int(1), int(2), int(3), int(4), int(5), a[6], a[7], p(8));
                0
            }
            "glCompressedTexImage2D" => {
                g.CompressedTexImage2D(a[0], int(1), a[2], int(3), int(4), int(5), int(6), p(7));
                crate::textures::on_upload(&mut *g, a[0], int(1), a[2], 0, a[3], a[4], a[6] as usize, p(7) as *const u8);
                if crate::laser::recolour() {
                    crate::laser::forget(crate::laser::bound_texture());
                }
                0
            }
            "glTexEnvf" => {
                g.TexEnvf(a[0], a[1], f(2));
                0
            }
            "glTexEnvfv" => {
                g.TexEnvfv(a[0], a[1], p(2) as *const f32);
                0
            }
            // Matrices
            "glMatrixMode" => {
                g.MatrixMode(a[0]);
                0
            }
            "glLoadIdentity" => {
                g.LoadIdentity();
                0
            }
            "glLoadMatrixf" => {
                g.LoadMatrixf(p(0) as *const f32);
                0
            }
            "glMultMatrixf" => {
                g.MultMatrixf(p(0) as *const f32);
                0
            }
            "glPushMatrix" => {
                g.PushMatrix();
                0
            }
            "glPopMatrix" => {
                g.PopMatrix();
                0
            }
            "glRotatef" => {
                g.Rotatef(f(0), f(1), f(2), f(3));
                0
            }
            "glScalef" => {
                g.Scalef(f(0), f(1), f(2));
                0
            }
            "glTranslatef" => {
                g.Translatef(f(0), f(1), f(2));
                0
            }
            "glOrthof" => {
                g.Orthof(f(0), f(1), f(2), f(3), f(4), f(5));
                0
            }
            "glFrustumf" => {
                g.Frustumf(f(0), f(1), f(2), f(3), f(4), f(5));
                0
            }
            // Framebuffers (OES_framebuffer_object)
            "glGenFramebuffersOES" => {
                g.GenFramebuffersOES(int(0), p(1) as *mut u32);
                0
            }
            "glGenRenderbuffersOES" => {
                g.GenRenderbuffersOES(int(0), p(1) as *mut u32);
                0
            }
            "glDeleteFramebuffersOES" => {
                g.DeleteFramebuffersOES(int(0), p(1) as *const u32);
                0
            }
            "glDeleteRenderbuffersOES" => {
                g.DeleteRenderbuffersOES(int(0), p(1) as *const u32);
                0
            }
            "glBindFramebufferOES" => {
                g.BindFramebufferOES(a[0], a[1]);
                0
            }
            "glBindRenderbufferOES" => {
                g.BindRenderbufferOES(a[0], a[1]);
                0
            }
            "glRenderbufferStorageOES" => {
                g.RenderbufferStorageOES(a[0], depth_format(a[1]), int(2) * render_scale(), int(3) * render_scale());
                0
            }
            "glFramebufferRenderbufferOES" => {
                g.FramebufferRenderbufferOES(a[0], a[1], a[2], a[3]);
                0
            }
            "glFramebufferTexture2DOES" => {
                g.FramebufferTexture2DOES(a[0], a[1], a[2], a[3], int(4));
                0
            }
            "glGetRenderbufferParameterivOES" => {
                g.GetRenderbufferParameterivOES(a[0], a[1], p(2) as *mut i32);
                // The game sees its own size (WIDTH / HEIGHT), not the scaled one.
                if a[1] == 0x8d42 || a[1] == 0x8d43 {
                    *(p(2) as *mut i32) /= render_scale();
                }
                0
            }
            "glCheckFramebufferStatusOES" => g.CheckFramebufferStatusOES(a[0]),
            _ => return false,
        }
    };
    if debug_errors() && name != "glGetError" {
        let e = unsafe { g.GetError() };
        if e != 0 {
            println!("glerr f{} {name}({:#x}, {:#x}, {:#x}, {:#x}) -> {e:#x} lr={:#x}", frame, a[0], a[1], a[2], a[3], c.r[14]);
            let mut pending = GL_ERR_PENDING.lock().unwrap();
            if *pending == 0 {
                *pending = e;
            }
        }
    }
    c.r[0] = r0;
    true
}

// A GL error the game raised and has not read yet, kept here when host GL work
// (present, the RE4_GLERR check) had to read it; glGetError returns it first.
// RE4_GLERR=1 prints each game GL call that raises a GL error (frame, name,
// first arguments, return address); the error stays pending, so the run
// behaves the same.
static GL_ERR_PENDING: std::sync::Mutex<u32> = std::sync::Mutex::new(0);

fn debug_errors() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("RE4_GLERR").is_some())
}

// ---- RE4_GLDEBUG=1: one line per distinct draw (vertex pointer, count) with
// the bounding box of the vertices its indices use, to find broken geometry.
static VP_DEBUG: std::sync::Mutex<(u32, u32, u32, u32, bool)> = std::sync::Mutex::new((0, 0, 0, 0, false));
static DRAWS_SEEN: std::sync::Mutex<Vec<(u32, u32)>> = std::sync::Mutex::new(Vec::new());

fn debug_draws() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("RE4_GLDEBUG").is_some())
}

#[allow(clippy::too_many_arguments)]
fn log_draw(base: *mut u8, count: u32, ty: u32, idx: u32, idx_in_buffer: bool, mv: &[f32; 16], pr: &[f32; 16], mode: u32) {
    let (size, vty, stride, vaddr, v_in_buffer) = *VP_DEBUG.lock().unwrap();
    {
        let mut seen = DRAWS_SEEN.lock().unwrap();
        if seen.len() > 400 || seen.contains(&(vaddr, count)) {
            return;
        }
        seen.push((vaddr, count));
    }
    if idx_in_buffer || v_in_buffer || vty != gles11::FLOAT {
        println!("draw: {count} indices, vertices {size}x{vty:#x} at {vaddr:#x} (buffer {v_in_buffer}, indices in buffer {idx_in_buffer})");
        return;
    }
    let step = if stride == 0 { size * 4 } else { stride };
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    let (mut bad, mut maxi) = (0, 0);
    for k in 0..count {
        let i = unsafe {
            if ty == gles11::UNSIGNED_SHORT { *(base.add((idx + 2 * k) as usize) as *const u16) as u32 } else { *base.add((idx + k) as usize) as u32 }
        };
        maxi = maxi.max(i);
        for d in 0..3.min(size) {
            let v = unsafe { *(base.add((vaddr + i * step + 4 * d) as usize) as *const f32) };
            if !v.is_finite() || v.abs() > 1e6 {
                bad += 1;
            } else {
                lo[d as usize] = lo[d as usize].min(v);
                hi[d as usize] = hi[d as usize].max(v);
            }
        }
    }
    // Box centre through modelview then projection (column-major), to window -1..1.
    let cpos = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0, 1.0];
    let mul = |m: &[f32; 16], v: [f32; 4]| -> [f32; 4] { std::array::from_fn(|r| (0..4).map(|k| m[k * 4 + r] * v[k]).sum()) };
    let eye = mul(mv, cpos);
    let clip = mul(pr, eye);
    println!(
        "draw: {count} indices (max index {maxi}), vertices {size} floats stride {stride} at {vaddr:#x}: box {lo:?}..{hi:?}, {bad} bad values; eye {:?} ndc ({:.2}, {:.2}, {:.2}) mode {mode:#x}",
        &eye[..3], clip[0] / clip[3], clip[1] / clip[3], clip[2] / clip[3]
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn triangulate_concave() {
        // An L shape (area 3): 4 triangles covering it, in either winding.
        let l = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0), (1.0, 2.0), (0.0, 2.0)];
        for pts in [l.to_vec(), l.iter().rev().copied().collect()] {
            let t = super::triangulate(&pts);
            assert_eq!(t.len(), 4);
            let area: f32 = t
                .iter()
                .map(|&[a, b, c]| {
                    let (a, b, c) = (pts[a], pts[b], pts[c]);
                    ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs() / 2.0
                })
                .sum();
            assert!((area - 3.0).abs() < 1e-5);
        }
    }
}

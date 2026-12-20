//! The main menu's small logo, made again from the title's big one.
//!
//! The small logo is tiny in the game's own sheet, so Real-ESRGAN has too
//! little to work with and "Mobile edition" came out unreadable. The title
//! picture holds the same logo about four times as big, over the same art
//! (lighter). This module cuts the big one out, shrinks it and puts it where
//! the small one is:
//!
//!  1. the menu's art is brought to the title's brightness (a curve per colour,
//!     fitted where there is no logo): where the title differs, there is logo;
//!  2. that difference, the dark ink inside it and the place of the old small
//!     logo give the big one's shape;
//!  3. the logo is shrunk onto the menu sheet's own piece of art without a logo.
//!
//! All from the player's own upscaled files (`textures/load`), which are only
//! read. The result is kept in memory: nothing is written, setup isn't asked
//! for anything. It is made once a run, on a thread of its own that starts
//! when the game uploads the first of the two sheets (the title's comes with
//! the menu's, long before the menu shows); `textures.rs` puts it into the
//! menu's sheet when that is uploaded, or a moment later.
//!
//! Here are only numbers (places and limits), no game content. If the sheets
//! don't look as expected, the old logo stays.
//!
//! RE4_LOGO_LATE=N (tests): finished N ms later.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The sheets' size (4x the game's 512 x 512).
const SHEET: u32 = 2048;
/// The title's picture in its sheet, and the menu's in its own: the same art.
const W: usize = 1920;
const H: usize = 1280;
/// The small logo with the art behind it, in the menu's sheet: the game draws
/// it over the menu's picture, at `CLEAN`.
pub const PATCH: (u32, u32) = (0, 1285);
pub const PW: usize = 489;
pub const PH: usize = 332;
const CLEAN: (usize, usize) = (8, 5);
/// Below this row the title has other things ("Tap", the credits).
const LOGO_END: usize = 1150;
/// Left of this: the "4"; right of it: the words.
const WORDS_X: usize = 690;

/// A title sheet, its menu sheet, and where the big logo goes: small pixel =
/// `scale` * big pixel + (`dx`, `dy`).
struct Pair {
    title: u64,
    menu: u64,
    scale: f32,
    dx: f32,
    dy: f32,
    /// A red "Lite" under the words.
    lite: bool,
}

const PAIRS: [Pair; 4] = [
    // Resident Evil 4, biohazard 4, and the Lite edition of both.
    Pair { title: 0x07b3_5d8d_e4bd_7d6d, menu: 0x9db1_ab21_415c_f067, scale: 0.2599, dx: -9.6815, dy: 5.2772, lite: false },
    Pair { title: 0x31e7_c665_b910_0c09, menu: 0x66db_82af_3ea9_195c, scale: 0.2828, dx: -26.2858, dy: -15.0741, lite: false },
    Pair { title: 0x5539_0ccc_2f70_d0e5, menu: 0x75cd_021f_a2ff_eb05, scale: 0.2597, dx: -10.0755, dy: 5.4736, lite: true },
    Pair { title: 0xdf44_0986_031f_14ac, menu: 0xd838_5c88_3d31_bfa5, scale: 0.2817, dx: -24.8266, dy: -13.3552, lite: true },
];

/// How far the fitted curve may be off on average (3.5 to 7.9 in the real
/// sheets), and how alike the shrunk and the old small logo must be (0.89).
const FIT_MAX: f32 = 14.0;
const ALIKE_MIN: f32 = 0.75;

enum Work {
    Running,
    /// The patch, RGB; None: the old logo stays.
    Done(Option<Arc<Vec<u8>>>),
}

/// By the menu sheet's hash.
static WORK: Mutex<Option<HashMap<u64, Work>>> = Mutex::new(None);
/// A patch was finished and not asked for yet.
static FRESH: AtomicBool = AtomicBool::new(false);

/// The game uploaded sheet `key`: if it is one of a pair and both have an
/// upscaled file, the new logo is started (once).
pub fn seen(key: u64, files: &HashMap<u64, PathBuf>) {
    let Some(p) = PAIRS.iter().find(|p| p.title == key || p.menu == key) else { return };
    let (Some(title), Some(menu)) = (files.get(&p.title), files.get(&p.menu)) else { return };
    let mut work = WORK.lock().unwrap();
    let work = work.get_or_insert_with(HashMap::new);
    if work.contains_key(&p.menu) {
        return;
    }
    work.insert(p.menu, Work::Running);
    let (title, menu) = (title.clone(), menu.clone());
    let run = move || {
        let t = std::time::Instant::now();
        let read = |f: &PathBuf| std::fs::read(f).map_err(|e| e.to_string()).and_then(|b| crate::textures::png_read(&b)).map_err(|e| format!("{}: {e}", f.display()));
        // (A panic must not leave "running" behind, nor stop the game.)
        let made = std::panic::catch_unwind(|| read(&title).and_then(|t| make(p, &t, &read(&menu)?))).unwrap_or_else(|_| Err("failed".into()));
        if let Some(ms) = std::env::var("RE4_LOGO_LATE").ok().and_then(|v| v.parse().ok()) {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
        let patch = match made {
            Ok(px) => {
                println!("textures: the menu's logo made from the title's in {} ms", t.elapsed().as_millis());
                Some(Arc::new(px))
            }
            Err(e) => {
                println!("textures: the menu keeps its own logo ({e})");
                None
            }
        };
        if let Some(w) = WORK.lock().unwrap().as_mut() {
            w.insert(p.menu, Work::Done(patch));
        }
        FRESH.store(true, Ordering::Release);
    };
    if std::thread::Builder::new().name("logo".into()).spawn(run).is_err() {
        work.insert(p.menu, Work::Done(None));
    }
}

/// What to do with the menu sheet `key`.
pub enum Logo {
    /// Not a menu sheet, or the old logo stays.
    Keep,
    /// Being made: `fresh` says when.
    Wait,
    New(Arc<Vec<u8>>),
}

pub fn get(key: u64) -> Logo {
    match WORK.lock().unwrap().as_ref().and_then(|w| w.get(&key)) {
        None | Some(Work::Done(None)) => Logo::Keep,
        Some(Work::Running) => Logo::Wait,
        Some(Work::Done(Some(px))) => Logo::New(px.clone()),
    }
}

/// True once after a patch was finished (one flag: asked every frame).
pub fn fresh() -> bool {
    FRESH.load(Ordering::Relaxed) && FRESH.swap(false, Ordering::Acquire)
}

/// Writes the patch into the sheet's pixels (RGBA).
pub fn put(sheet: &mut [u8], w: u32, h: u32, patch: &[u8]) {
    if (w, h) != (SHEET, SHEET) {
        return;
    }
    for y in 0..PH {
        let at = 4 * ((PATCH.1 as usize + y) * w as usize + PATCH.0 as usize);
        for (d, s) in sheet[at..at + 4 * PW].chunks_exact_mut(4).zip(patch[3 * PW * y..].chunks_exact(3)) {
            d[..3].copy_from_slice(s);
        }
    }
}

type Image = (u32, u32, Vec<u8>);

/// One colour of a part of a sheet.
fn plane(img: &Image, c: usize, at: (usize, usize), w: usize, h: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(w * h);
    for y in at.1..at.1 + h {
        let row = 4 * (y * img.0 as usize + at.0);
        out.extend(img.2[row..row + 4 * w].chunks_exact(4).map(|p| p[c] as f32));
    }
    out
}

/// The new small logo on the menu's art: `PW` x `PH`, RGB.
fn make(p: &Pair, title: &Image, menu: &Image) -> Result<Vec<u8>, String> {
    for i in [title, menu] {
        if (i.0, i.1) != (SHEET, SHEET) {
            return Err(format!("a sheet is {} x {}", i.0, i.1));
        }
    }
    // Per colour (a thread each): the title, the menu's art at the title's
    // brightness, and how far the title is from it.
    let per_colour = |c: usize| -> Result<(Vec<f32>, Vec<f32>, Vec<f32>), String> {
        let t = plane(title, c, (0, 0), W, H);
        let mut b = plane(menu, c, (0, 0), W, H);
        let (ts, mut d) = (blur(&t, W, H, 1.2), blur(&b, W, H, 1.2));
        let curve = fit(&d, &ts)?;
        let up = |v: f32| ((curve[2] * v + curve[1]) * v + curve[0]).clamp(0.0, 255.0);
        b.iter_mut().for_each(|v| *v = up(*v));
        d.iter_mut().zip(&ts).for_each(|(v, t)| *v = (t - up(*v)).abs());
        Ok((t, b, d))
    };
    let (r, g, b) = std::thread::scope(|s| {
        let (g, b) = (s.spawn(|| per_colour(1)), s.spawn(|| per_colour(2)));
        (per_colour(0), g.join(), b.join())
    });
    let lost = |_| "failed".to_string();
    let mut colours = [r?, g.map_err(lost)??, b.map_err(lost)??];
    let mut diff = max3(&colours[0].2, &colours[1].2, &colours[2].2);
    diff[LOGO_END * W..].fill(0.0);

    // The old small logo: where its sheet differs from the same art without it.
    let old: [Vec<f32>; 3] = [0, 1, 2].map(|c| plane(menu, c, (PATCH.0 as usize, PATCH.1 as usize), PW, PH));
    let clean: [Vec<f32>; 3] = [0, 1, 2].map(|c| plane(menu, c, CLEAN, PW, PH));
    let apart = [0, 1, 2].map(|c| old[c].iter().zip(&clean[c]).map(|(a, b)| (a - b).abs()).collect::<Vec<f32>>());
    let small = max3(&apart[0], &apart[1], &apart[2]);

    // Is the big logo, shrunk, where the small one is?
    let cut = |v: &[f32]| v.iter().map(|v| v.min(120.0)).collect::<Vec<f32>>();
    let like = alike(&blur(&shrink(&cut(&diff), p), PW, PH, 2.0), &blur(&cut(&small), PW, PH, 2.0));
    if !(like > ALIKE_MIN) {
        return Err(format!("the title's logo doesn't match it: {like:.2}"));
    }

    let mut a = shape(p, &colours, &diff, &small);
    let paint = logo_colours(p, &mut colours, &a);
    let small_a = shrink(&a, p);
    a.clear();
    let small_paint = paint.map(|c| shrink(&c, p));
    // Away from both logos the sheet keeps its own pixels.
    let near: Vec<f32> = small.iter().zip(&small_a).map(|(d, a)| d.max(a * 60.0)).collect();
    let near = widest(&near, PW, PH, 11);
    let mut out = Vec::with_capacity(3 * PW * PH);
    for i in 0..PW * PH {
        let k = step(3.0, 9.0, near[i]);
        for c in 0..3 {
            let new = small_paint[c][i] + (1.0 - small_a[i]) * clean[c][i];
            out.push((new * k + old[c][i] * (1.0 - k) + 0.5).clamp(0.0, 255.0) as u8);
        }
    }
    Ok(out)
}

/// The big logo's shape, 0 to 1.
fn shape(p: &Pair, colours: &[(Vec<f32>, Vec<f32>, Vec<f32>); 3], diff: &[f32], small: &[f32]) -> Vec<f32> {
    // Near the small logo, in the big one's pixels.
    let up = enlarge(&blur(small, PW, PH, 1.5), p);
    let near: Vec<f32> = widest(&up, W, H, 9).iter().map(|&v| step(6.0, 16.0, v)).collect();
    // The outline and its glow: by the difference.
    let mut a: Vec<f32> = blur(diff, W, H, 1.0).iter().zip(&near).map(|(&d, n)| step(14.0, 55.0, d) * n).collect();
    // The black ink inside: by its darkness, within the filled outline.
    let mut solid: Vec<u8> = a.iter().map(|&v| (v > 0.5) as u8).collect();
    grow(&mut solid, 2);
    thin(&mut solid, 2);
    fill_holes(&mut solid);
    let dark = blur(&max3(&colours[0].0, &colours[1].0, &colours[2].0), W, H, 1.0);
    for i in 0..W * H {
        if solid[i] != 0 {
            a[i] = a[i].max(step(62.0, 34.0, dark[i]) * near[i]);
            // The "4" is whole metal: by the small logo's shape.
            if i % W < WORDS_X {
                a[i] = a[i].max(step(10.0, 24.0, up[i]));
            }
        }
    }
    // What is left of the art: threads next to the words (but not the line
    // under them), and small loose pieces (but not the "TM").
    let mut core: Vec<u8> = a.iter().map(|&v| (v > 0.5) as u8).collect();
    thin(&mut core, 3);
    grow(&mut core, 3 + 7);
    for i in 0..W * H {
        let (x, y) = (i % W, i / W);
        if x >= WORDS_X && core[i] == 0 && !(691..735).contains(&y) {
            a[i] = 0.0;
        }
    }
    drop_small(&mut a, 0.3, 350, |x, y| x > 1770 && y < 500);
    let mut a = blur(&a, W, H, 0.8);
    a.iter_mut().for_each(|v| *v = v.clamp(0.0, 1.0));
    a
}

/// The logo's own colours times its shape: the title with the art behind the
/// logo taken away. The words are grey (only "Lite" is red).
fn logo_colours(p: &Pair, colours: &mut [(Vec<f32>, Vec<f32>, Vec<f32>); 3], a: &[f32]) -> [Vec<f32>; 3] {
    let [r, g, b] = &*colours;
    let mut red = vec![0u8; W * H];
    if p.lite {
        for i in 831 * W..W * H {
            red[i] = (r.0[i] - g.0[i].max(b.0[i]) > 50.0) as u8;
        }
        grow(&mut red, 6);
    }
    for (t, art, _) in colours.iter_mut() {
        for i in 0..W * H {
            if a[i] > 0.02 {
                t[i] = ((t[i] - (1.0 - a[i]) * art[i]) / a[i].max(0.15)).clamp(0.0, 255.0);
            }
        }
    }
    let [r, g, b] = colours;
    for i in 0..W * H {
        if i % W >= WORDS_X && red[i] == 0 {
            let grey = (r.0[i] + g.0[i] + b.0[i]) / 3.0;
            (r.0[i], g.0[i], b.0[i]) = (grey, grey, grey);
        }
        r.0[i] *= a[i];
        g.0[i] *= a[i];
        b.0[i] *= a[i];
    }
    [std::mem::take(&mut r.0), std::mem::take(&mut g.0), std::mem::take(&mut b.0)]
}

/// 0 at `a`, 1 at `b`, smooth between (`a` may be the bigger).
fn step(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn max3(a: &[f32], b: &[f32], c: &[f32]) -> Vec<f32> {
    a.iter().zip(b).zip(c).map(|((a, b), c)| a.max(*b).max(*c)).collect()
}

/// The curve `y = k0 + k1 x + k2 x^2` from the menu's art to the title's, by
/// least squares over places without a logo. Both are picture-sized.
fn fit(menu: &[f32], title: &[f32]) -> Result<[f32; 3], String> {
    let boxes = [(900..1880, 60..400), (900..1800, 900..1150)];
    let points = || {
        boxes.iter().flat_map(|(xs, ys)| ys.clone().flat_map(move |y| xs.clone().map(move |x| y * W + x))).step_by(17).map(|i| (menu[i] as f64 / 255.0, title[i] as f64 / 255.0))
    };
    let (mut m, mut n) = ([[0.0f64; 4]; 3], 0.0);
    for (x, y) in points() {
        let pow = [1.0, x, x * x];
        for r in 0..3 {
            for c in 0..3 {
                m[r][c] += pow[r] * pow[c];
            }
            m[r][3] += pow[r] * y;
        }
        n += 1.0;
    }
    for i in 0..3 {
        let best = (i..3).max_by(|&a, &b| m[a][i].abs().total_cmp(&m[b][i].abs())).unwrap();
        m.swap(i, best);
        if m[i][i].abs() < 1e-9 * n {
            return Err("the art is one flat colour".into());
        }
        for r in 0..3 {
            if r != i {
                let k = m[r][i] / m[i][i];
                for c in i..4 {
                    m[r][c] -= k * m[i][c];
                }
            }
        }
    }
    let k = [0, 1, 2].map(|i| m[i][3] / m[i][i]);
    let off = points().map(|(x, y)| (k[0] + k[1] * x + k[2] * x * x - y).abs()).sum::<f64>() / n * 255.0;
    if !(off < FIT_MAX as f64) {
        return Err(format!("the title's art isn't the menu's: {off:.1} apart"));
    }
    Ok([(k[0] * 255.0) as f32, k[1] as f32, (k[2] / 255.0) as f32])
}

/// How alike two pictures are (their correlation, 1: the same).
fn alike(a: &[f32], b: &[f32]) -> f32 {
    let mean = |v: &[f32]| v.iter().map(|&v| v as f64).sum::<f64>() / v.len() as f64;
    let (ma, mb) = (mean(a), mean(b));
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (&x, &y) in a.iter().zip(b) {
        let (x, y) = (x as f64 - ma, y as f64 - mb);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    (ab / (aa * bb).sqrt()) as f32
}

/// Gaussian blur; past the edge the picture is mirrored.
fn blur(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    let r = (4.0 * sigma + 0.5) as usize;
    let mut k: Vec<f32> = (0..=r).map(|i| (-0.5 * (i as f32 / sigma).powi(2)).exp()).collect();
    let sum = k[0] + 2.0 * k[1..].iter().sum::<f32>();
    k.iter_mut().for_each(|v| *v /= sum);
    let mirror = |i: isize, n: usize| (if i < 0 { -1 - i } else if i >= n as isize { 2 * n as isize - 1 - i } else { i }) as usize;
    // Down the columns, whole rows at a time, then along each row.
    let mut out = vec![0.0f32; w * h];
    let mut line = vec![0.0f32; w];
    let mut wide = vec![0.0f32; w + 2 * r];
    for (y, to) in out.chunks_exact_mut(w).enumerate() {
        line.iter_mut().zip(&src[y * w..]).for_each(|(l, v)| *l = k[0] * v);
        for (i, &k) in k.iter().enumerate().skip(1) {
            let (a, b) = (mirror(y as isize - i as isize, h) * w, mirror((y + i) as isize, h) * w);
            for ((l, a), b) in line.iter_mut().zip(&src[a..a + w]).zip(&src[b..b + w]) {
                *l += k * (a + b);
            }
        }
        wide[r..r + w].copy_from_slice(&line);
        for i in 1..=r {
            wide[r - i] = line[mirror(-(i as isize), w)];
            wide[r + w - 1 + i] = line[mirror((w - 1 + i) as isize, w)];
        }
        to.iter_mut().zip(&wide[r..]).for_each(|(t, v)| *t = k[0] * v);
        for (i, &k) in k.iter().enumerate().skip(1) {
            for ((t, a), b) in to.iter_mut().zip(&wide[r - i..]).zip(&wide[r + i..]) {
                *t += k * (a + b);
            }
        }
    }
    out
}

/// The value between pixels, at pixel-index coordinates; 0 outside.
fn sample(src: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    if !(x >= 0.0 && y >= 0.0 && x <= (w - 1) as f32 && y <= (h - 1) as f32) {
        return 0.0;
    }
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let row = |y: usize| src[y * w + x0] * (1.0 - fx) + src[y * w + x1] * fx;
    row(y0) * (1.0 - fy) + row(y1) * fy
}

/// A picture-sized plane at the small logo's place and size.
fn shrink(big: &[f32], p: &Pair) -> Vec<f32> {
    let soft = blur(big, W, H, 0.375 / p.scale);
    let at = |v: usize, d: f32| (v as f32 + 0.5 - d) / p.scale - 0.5;
    (0..PW * PH).map(|i| sample(&soft, W, H, at(i % PW, p.dx), at(i / PW, p.dy))).collect()
}

/// The other way: a small-logo-sized plane over the picture.
fn enlarge(small: &[f32], p: &Pair) -> Vec<f32> {
    let at = |v: usize, d: f32| (v as f32 + 0.5) * p.scale + d - 0.5;
    (0..W * H).map(|i| sample(small, PW, PH, at(i % W, p.dx), at(i / W, p.dy))).collect()
}

/// The biggest value in the `n` x `n` square around each pixel (`n` odd).
fn widest(src: &[f32], w: usize, h: usize, n: usize) -> Vec<f32> {
    let r = n / 2;
    let mut mid = src.to_vec();
    for y in 0..h {
        for o in y.saturating_sub(r)..(y + r + 1).min(h) {
            for (m, v) in mid[y * w..(y + 1) * w].iter_mut().zip(&src[o * w..(o + 1) * w]) {
                *m = m.max(*v);
            }
        }
    }
    let mut out = mid.clone();
    for (to, from) in out.chunks_exact_mut(w).zip(mid.chunks_exact(w)) {
        for d in 1..=r.min(w - 1) {
            for (t, v) in to[d..].iter_mut().zip(from) {
                *t = t.max(*v);
            }
            for (t, v) in to.iter_mut().zip(&from[d..]) {
                *t = t.max(*v);
            }
        }
    }
    out
}

/// Grows a picture-sized shape (0 / 1) by `n` pixels up, down and sideways.
fn grow(m: &mut Vec<u8>, n: usize) {
    for _ in 0..n {
        let old = m.clone();
        for y in 0..H {
            let row = &mut m[y * W..(y + 1) * W];
            let mut add = |from: &[u8]| row.iter_mut().zip(from).for_each(|(r, f)| *r |= f);
            if y > 0 {
                add(&old[(y - 1) * W..y * W]);
            }
            if y + 1 < H {
                add(&old[(y + 1) * W..(y + 2) * W]);
            }
            let same = &old[y * W..(y + 1) * W];
            add(&same[1..]);
            row[1..].iter_mut().zip(same).for_each(|(r, f)| *r |= f);
        }
    }
}

/// Shrinks it the same way (outside the picture is empty).
fn thin(m: &mut Vec<u8>, n: usize) {
    m.iter_mut().for_each(|v| *v ^= 1);
    for _ in 0..n {
        for x in 0..W {
            m[x] = 1;
            m[(H - 1) * W + x] = 1;
        }
        for y in 0..H {
            m[y * W] = 1;
            m[y * W + W - 1] = 1;
        }
        grow(m, 1);
    }
    m.iter_mut().for_each(|v| *v ^= 1);
}

/// The pixels connected to `stack`'s (up, down, sideways) where `open`, each
/// marked by `open` giving false the next time.
fn flood(mut stack: Vec<usize>, mut open: impl FnMut(usize) -> bool) {
    while let Some(i) = stack.pop() {
        let x = i % W;
        let next = [(x > 0).then(|| i - 1), (x + 1 < W).then(|| i + 1), i.checked_sub(W), (i + W < W * H).then(|| i + W)];
        stack.extend(next.into_iter().flatten().filter(|&n| open(n)));
    }
}

/// Fills what the shape closes in.
fn fill_holes(m: &mut [u8]) {
    let mut open = |i: usize| m[i] == 0 && { m[i] = 2; true };
    let edge = (0..W).flat_map(|x| [x, (H - 1) * W + x]).chain((0..H).flat_map(|y| [y * W, y * W + W - 1]));
    let start: Vec<usize> = edge.filter(|&i| open(i)).collect();
    flood(start, open);
    m.iter_mut().for_each(|v| *v = (*v != 2) as u8);
}

/// Clears connected pieces (over `min`) of fewer than `size` pixels, except
/// at places where `keep`.
fn drop_small(a: &mut [f32], min: f32, size: usize, keep: impl Fn(usize, usize) -> bool) {
    let mut seen: Vec<bool> = a.iter().map(|&v| !(v > min)).collect();
    for i in 0..a.len() {
        if seen[i] {
            continue;
        }
        seen[i] = true;
        let mut piece = vec![i];
        flood(vec![i], |n| !seen[n] && { seen[n] = true; piece.push(n); true });
        if piece.len() < size {
            for n in piece {
                if !keep(n % W, n / W) {
                    a[n] = 0.0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made-up art: soft waves.
    fn art(x: f32, y: f32) -> f32 {
        40.0 + 22.0 * (x / 90.0).sin() + 14.0 * (y / 70.0).cos()
    }

    /// A made-up big logo at (x, y): how much of it, and its brightness. A
    /// "4" (a bar), words (bars), a line.
    fn mark(x: f32, y: f32) -> (f32, f32) {
        let soft = |v: f32, a: f32, b: f32| ((v - a).min(b - v) / 3.0 + 0.5).clamp(0.0, 1.0);
        let four = soft(x, 200.0, 420.0) * soft(y, 200.0, 1000.0);
        let word = if (740.0..1700.0).contains(&x) { soft((x - 740.0) % 80.0, 0.0, 40.0) * soft(y, 420.0, 660.0) } else { 0.0 };
        let line = soft(x, 740.0, 1700.0) * soft(y, 700.0, 725.0);
        (four.max(word).max(line), 220.0)
    }

    fn sheet(f: impl Fn(usize, usize) -> f32) -> Image {
        let n = SHEET as usize;
        let mut px = vec![255u8; 4 * n * n];
        for (i, p) in px.chunks_exact_mut(4).enumerate() {
            p[..3].fill(f(i % n, i / n).clamp(0.0, 255.0) as u8);
        }
        (SHEET, SHEET, px)
    }

    /// The title (art twice as bright, the big logo) and the menu's sheet
    /// (the art; below it the small logo's piece, with a smeared logo).
    fn sheets(p: &Pair) -> (Image, Image) {
        let title = sheet(|x, y| {
            let (a, v) = mark(x as f32, y as f32);
            if y < H { 2.0 * art(x as f32, y as f32) * (1.0 - a) + v * a } else { 0.0 }
        });
        let menu = sheet(|x, y| {
            if y < H {
                return art(x as f32, y as f32);
            }
            let Some(py) = y.checked_sub(PATCH.1 as usize).filter(|&v| v < PH && x < PW) else { return 0.0 };
            let (a, _) = mark((x as f32 + 0.5 - p.dx) / p.scale, (py as f32 + 0.5 - p.dy) / p.scale);
            art((x + CLEAN.0) as f32, (py + CLEAN.1) as f32) * (1.0 - a) + 150.0 * a
        });
        (title, menu)
    }

    #[test]
    fn big_logo_replaces_small() {
        let p = &PAIRS[0];
        let (title, mut menu) = sheets(p);
        let out = make(p, &title, &menu).unwrap();
        assert_eq!(out.len(), 3 * PW * PH);
        let at = |bx: f32, by: f32| ((bx * p.scale + p.dx) as usize, (by * p.scale + p.dy) as usize);
        let px = |(x, y): (usize, usize)| out[3 * (y * PW + x)] as f32;
        // The "4" and the line have the big logo's brightness, not the smeared one's.
        assert!((px(at(310.0, 600.0)) - 220.0).abs() < 8.0, "{}", px(at(310.0, 600.0)));
        assert!(px(at(1200.0, 712.0)) > 180.0, "{}", px(at(1200.0, 712.0)));
        // A letter is bright, the gap beside it is the menu's art again.
        let (letter, gap) = (px(at(760.0, 540.0)), at(800.0, 540.0));
        let behind = art((gap.0 + CLEAN.0) as f32, (gap.1 + CLEAN.1) as f32);
        assert!(letter > 180.0 && px(gap) < behind + 40.0, "{letter} {} {behind}", px(gap));
        // Far from the logo: exactly the sheet's own pixels.
        let own = menu.2[4 * ((PATCH.1 as usize + PH - 3) * SHEET as usize + PW - 5)];
        assert_eq!(out[3 * ((PH - 3) * PW + PW - 5)], own);
        // In the sheet only the patch's square changes.
        let before = menu.2.clone();
        put(&mut menu.2, SHEET, SHEET, &out);
        for (i, (a, b)) in before.chunks_exact(4).zip(menu.2.chunks_exact(4)).enumerate() {
            let (x, y) = (i % SHEET as usize, i / SHEET as usize);
            if a != b {
                assert!(x < PW && (PATCH.1 as usize..PATCH.1 as usize + PH).contains(&y), "{x} {y}");
            }
        }
        assert_ne!(before, menu.2);
    }

    #[test]
    fn other_sheets_keep_the_old_logo() {
        let p = &PAIRS[0];
        let (title, menu) = sheets(p);
        // Another size, flat sheets, no logo in the title, other art.
        let small = (8, 8, vec![0u8; 256]);
        assert!(make(p, &small, &menu).is_err());
        assert!(make(p, &title, &sheet(|_, _| 30.0)).is_err());
        assert!(make(p, &sheet(|x, y| 2.0 * art(x as f32, y as f32)), &menu).is_err());
        assert!(make(p, &sheet(|x, y| ((x / 8 + y / 8) % 2) as f32 * 200.0), &menu).is_err());
    }

    #[test]
    fn small_tools() {
        // A flat plane stays flat, and the same at its edges.
        assert!(blur(&vec![7.0; 40 * 30], 40, 30, 1.4).iter().all(|v| (v - 7.0).abs() < 1e-3));
        let mut one = vec![0.0; 20 * 10];
        one[5 * 20 + 6] = 3.0;
        assert_eq!(widest(&one, 20, 10, 5).iter().filter(|&&v| v == 3.0).count(), 25);
        // A ring is filled; growing and thinning undo each other.
        let mut m = vec![0u8; W * H];
        let inside = |x: usize, y: usize| (100..140).contains(&x) && (100..140).contains(&y);
        for i in 0..W * H {
            let (x, y) = (i % W, i / W);
            m[i] = (inside(x, y) && !((105..135).contains(&x) && (105..135).contains(&y))) as u8;
        }
        fill_holes(&mut m);
        assert_eq!(m.iter().filter(|&&v| v == 1).count(), 1600);
        let full = m.clone();
        grow(&mut m, 3);
        thin(&mut m, 3);
        assert!(m == full);
        // Pieces under the limit go, unless their place is kept.
        let mut a: Vec<f32> = m.iter().map(|&v| v as f32).collect();
        a[50 * W + 50] = 1.0;
        a[60 * W + 50] = 1.0;
        drop_small(&mut a, 0.3, 350, |_, y| y == 60);
        assert_eq!((a[50 * W + 50], a[60 * W + 50], a[120 * W + 120]), (0.0, 1.0, 1.0));
    }

    /// The new logo of every pair from the player's own files:
    ///   RE4_PREVIEW_LOAD=build/textures/load RE4_PREVIEW_OUT=<folder>
    ///   cargo test -p re4-run --release -- --ignored logo_preview
    #[test]
    #[ignore]
    fn logo_preview() {
        let var = |k: &str| PathBuf::from(std::env::var(k).unwrap_or_else(|_| panic!("set {k}")));
        let (load, out) = (var("RE4_PREVIEW_LOAD"), var("RE4_PREVIEW_OUT"));
        std::fs::create_dir_all(&out).unwrap();
        let read = |h: u64| {
            let f = load.join(format!("{h:016x}_512x512.png"));
            crate::textures::png_read(&std::fs::read(&f).unwrap()).unwrap()
        };
        for p in &PAIRS {
            let t = std::time::Instant::now();
            let (title, menu) = (read(p.title), read(p.menu));
            let read = t.elapsed().as_millis();
            let px = make(p, &title, &menu).unwrap();
            println!("{:016x}: read {read} ms, in all {} ms", p.menu, t.elapsed().as_millis());
            let rgba: Vec<u8> = px.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
            std::fs::write(out.join(format!("{:016x}.png", p.menu)), crate::textures::png_write(PW as u32, PH as u32, &rgba)).unwrap();
        }
    }
}

//! RE4_INTERP: frames drawn between the game's ~21 Hz steps get a blended
//! camera and blended model positions, so the picture moves at the display's
//! rate while the game itself still runs at its own step rate.
//!
//! Same engine as RE:VS (mce), but RE4 hands the camera to the engine during
//! the step, not while drawing: `GM_CtrlMain_Camera::Main` calls
//! `ERP_Camera::Set_G3D()`, which calls `_mceGraphics3D_setCamera(g3d, camera,
//! transform*)`; the engine copies the matrix, and drawing (`Bio4_FrameWork::
//! _drawState`) uses that copy. So the step's own call gets the blended
//! matrix for the step's frame, and each in-between frame calls setCamera
//! again itself (`extra_camera`) before drawing.
//!
//! Models: every character, weapon and prop goes through
//! `_mceGraphics3D_drawFigure(g3d, figure, transform*, flags)` with a
//! world-space transform built while drawing.
//!
//! Animation: a model's animation frame is set while drawing too
//! (`_mceAnimatable_setFrame` from `GM_Element_Model::Set_DrawAction`,
//! `_mceActionController_setFrameAll` from `Set_DrawActions`, `_mceFigure_setFrame`
//! from `Direct_UpDate` for direct draws), with a float
//! that advances about 1.0 per step; in-between frames get the fraction.
//!
//! In all cases the call's argument is pointed at a blended copy (or a matrix
//! the game built on its stack for that one draw is blended in place); the
//! game's own state is never written, so its logic can't change.
//!
//! - RE4_INTERP=1 (delay): every frame shows the blend between the previous
//!   and the current step. Always right, but the picture is one step (~48 ms)
//!   behind the controls.
//! - RE4_INTERP=2 (predict): frames go on past the current step in the
//!   direction things were moving. No added lag; overshoots a little when
//!   something stops or turns.
//!
//! In-between frames come from --fps / RE4_EXTRA_RENDER (uikit.rs); without
//! them every drawn frame is a step frame and only the delay is seen.

use crate::{Cpu, Host};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

/// `_mceGraphics3D_setCamera(g3d, camera, transform*)`.
pub const SET_CAMERA: u32 = 0x15e2f4;
/// Return address in `ERP_Camera::Set_G3D()` (0x15924) after its setCamera
/// call. (The other caller, `Bio4_FrameWork::_setDummyCamera`, is the menus'
/// fixed camera.)
const SET_G3D_LR: u32 = 0x15940;
/// `_mceGraphics3D_drawFigure(g3d, figure, transform*, flags)`.
pub const DRAW_FIGURE: u32 = 0x15eb20;
/// `GM_Element_Model::Direct_Draw(tagTransform*)` and `::Draw()`: every model
/// draw goes through one of them; their caller says what is drawn.
pub const MODEL_DIRECT_DRAW: u32 = 0x9c9bc;
pub const MODEL_DRAW: u32 = 0x9ca48;
/// Draws attached to a holder: these get their matrix from the holder's bones
/// as the engine posed them, i.e. from the already blended holder, so they are
/// drawn as they come (blending them again made held weapons jitter in RE:VS).
/// `GM_Obj_Eqp_Weapon::Draw_Direct`, `GM_Obj_Eqp_Plaga::Draw_Direct`,
/// `GM_Hdl_EffBase::Draw_Direct` (all `(tagTransform* holder)`), and
/// `GM_CtrlSub_LaserSite::Draw`: start, size.
const ATTACHED: [(u32, u32); 4] = [(0xcacfc, 200), (0xca14c, 180), (0xbe1a8, 80), (0x966ac, 120)];
/// `_mceAnimatable_setFrame(animatable, float frame)`.
pub const SET_FRAME: u32 = 0x172d20;
/// `_mceActionController_setFrameAll(controller, float frame, ...)`.
pub const SET_FRAME_ALL: u32 = 0x14f350;
/// Return addresses of those two in `GM_Element_Model::Set_DrawAction()` and
/// `GM_Element_Model::Set_DrawActions()`: a model's animation frame, set while
/// drawing. (The engine's own calls of setFrame pass bones' derived frames.)
const MODEL_SET_FRAME_LR: u32 = 0x9c6dc;
const MODEL_SET_FRAME_ALL_LR: u32 = 0x9c6a0;
/// `_mceFigure_setFrame(figure, float frame)`, and its return address in
/// `GM_Element_Model::Direct_UpDate()`: models posed for a direct draw (held
/// weapons, the villagers' Plagas, stage and fixture animations).
pub const FIG_SET_FRAME: u32 = 0x1599ac;
const DIRECT_SET_FRAME_LR: u32 = 0x9cd34;
/// `GM_Element_Model::Direct_UpDate()`, and the callers whose models' frames
/// are blended (start, size): the equipment's `Draw_Direct` (AccRegWp, AccSadSyo,
/// AccSalJyo, AccSalKra, AccSalNor, Plaga, Weapon, AccSalEye). Its other callers
/// (effects, stage, fixtures, bullets, event models, the laser) are drawn at
/// the step's frame.
pub const DIRECT_UPDATE: u32 = 0x9cc84;
const EQUIPMENT: [(u32, u32); 8] =
    [(0xc8ac4, 176), (0xc8cb0, 180), (0xc90a8, 288), (0xc984c, 228), (0xc9cf8, 228), (0xca14c, 180), (0xcacfc, 200), (0xd3360, 208)];
/// `GM_Obj_Stage::Draw` (start, size), the stage's caller of Direct_UpDate,
/// and its loops that are slowed: up to STAGE_LOOP_MAX frames long, shown
/// STAGE_LOOP_SLOW times slower (the user's ask, 2026-12-08). The torches'
/// fire, one frame a step: 7 frames (chapters 4 to 6, ~3 loops a second at
/// the game's ~21 steps a second), 59 in chapter 3 (the cliff walkway's
/// torch). In chapters 1 and 3 to 6 the torch was the stage's only animated
/// model (a scan of each chapter's start, 2026-12-08).
const STAGE: (u32, u32) = (0xcc9c0, 420);
const STAGE_LOOP_MAX: u32 = 64;
const STAGE_LOOP_SLOW: u32 = 2;
/// Largest animation advance per step that is blended.
const MAX_FRAME_STEP: f32 = 2.0;
/// Blended model matrices one frame can hold.
const SLOTS: u32 = 4096;

/// The engine's transform (tagTransform): three axis vectors of 4 floats (the
/// 4th is 0; their length is the model's scale), then the position at floats
/// 12-14 and a 4th float. Positions are world space, for models and camera
/// alike.
type Mtx = [f32; 16];

struct State {
    /// 0 off, 1 delay, 2 predict.
    mode: u8,
    /// The view matrix of the step before the current one, and of the current one.
    prev: Option<Mtx>,
    cur: Option<Mtx>,
    /// Model matrices drawn in the previous step's frame and in this one, by figure.
    figs_prev: HashMap<u32, Vec<Mtx>>,
    figs_cur: HashMap<u32, Vec<Mtx>>,
    /// Animation frames set in the previous step's frame and in this one, by
    /// (function, animatable or controller).
    anim_prev: HashMap<(u32, u32), f32>,
    anim_cur: HashMap<(u32, u32), f32>,
    /// The frame being drawn is the step's own (its draws are recorded).
    step_frame: bool,
    /// Where the frame being drawn sits: 0 = prev, 1 = cur, more = predicted.
    alpha: f32,
    /// The same for the last frame drawn before this step.
    seen: f32,
    /// The step's setCamera call: (g3d, camera), if this step made one.
    cam_call: Option<(u32, u32)>,
    /// Guest memory: the camera matrix, then SLOTS model matrices.
    scratch: u32,
    /// Next free model slot in this frame.
    slot: u32,
    /// Steps where the camera jumped (a cut): drawn without blending.
    cuts: u64,
    /// Frames drawn with a blended camera; model draws blended and not.
    blended: u64,
    models: u64,
    models_plain: u64,
    anims: u64,
    /// Return address of the current Direct_Draw / Draw call (who draws it).
    caller: u32,
    /// Return address of the current Direct_UpDate call (who poses it).
    posed_by: u32,
    /// The stage's animation loops, by model.
    loops: HashMap<u32, Loop>,
}

/// A stage model's animation: its figure, the last frame the game set, the
/// loop's length (from its last wrap), steps seen, and the frame shown instead.
#[derive(Default)]
struct Loop {
    fig: u32,
    last: f32,
    len: u32,
    steps: u32,
    shown: Option<f32>,
}

impl Loop {
    /// A step set frame `f` of figure `fig`. A new stage can put another model
    /// (another figure, another loop) at the same address: start over then.
    fn step(&mut self, fig: u32, f: f32) {
        if fig != self.fig {
            *self = Loop { fig, last: f, ..Loop::default() };
        } else if f < self.last {
            self.len = self.last as u32 + 1;
        }
        self.last = f;
        self.steps = self.steps.wrapping_add(1);
        let short = (1..=STAGE_LOOP_MAX).contains(&self.len) && f.fract() == 0.0 && f < self.len as f32;
        self.shown = short.then(|| ((self.steps / STAGE_LOOP_SLOW) % self.len) as f32);
    }
}

#[cfg(test)]
mod loop_tests {
    use super::*;

    /// Steps a loop of `len` frames, one a step, `n` times; the frames shown.
    fn run(l: &mut Loop, fig: u32, len: u32, n: u32) -> Vec<Option<f32>> {
        (0..n).map(|i| {
            l.step(fig, (i % len) as f32);
            l.shown
        }).collect()
    }

    #[test]
    fn torch_slowed_again_on_a_new_stage() {
        let mut l = Loop::default();
        // First game: the torch's 7-frame loop, slowed once it has wrapped.
        let a = run(&mut l, 1, 7, 30);
        assert!(a[..7].iter().all(|v| v.is_none()));
        assert!(a[10..].iter().all(|v| v.is_some()));
        // Another model with a loop longer than STAGE_LOOP_MAX at the same
        // address, then the torch again.
        run(&mut l, 2, 100, 250);
        assert!(l.shown.is_none());
        let b = run(&mut l, 3, 7, 30);
        assert!(b[10..].iter().all(|v| v.is_some()), "{b:?}");
        // Each shown frame holds STAGE_LOOP_SLOW steps.
        let w: Vec<f32> = b[10..].iter().map(|v| v.unwrap()).collect();
        assert!(w.windows(2).filter(|p| p[0] != p[1]).count() <= w.len() / STAGE_LOOP_SLOW as usize + 1);
    }

    #[test]
    fn chapter_3_torch_slowed() {
        // Chapter 3's torch: a 59-frame loop, one frame a step.
        let mut l = Loop::default();
        let a = run(&mut l, 1, 59, 200);
        assert!(a[..59].iter().all(|v| v.is_none()));
        let w: Vec<f32> = a[60..].iter().map(|v| v.unwrap()).collect();
        assert!(w.iter().all(|&v| v < 59.0));
        assert!(w.windows(2).filter(|p| p[0] != p[1]).count() <= w.len() / STAGE_LOOP_SLOW as usize + 1);
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// `State::scratch`, kept when blending goes off: the engine may still point
/// into it.
static SCRATCH: AtomicU32 = AtomicU32::new(0);

/// Turns blending on or off as the frame rate needs it (crate::interp_mode):
/// before the first step, and between two steps when the rate changes. The
/// first step after that has nothing to blend with and is drawn as it is.
pub fn setup(h: &mut Host) {
    let mode = crate::interp_mode().min(2);
    let mut state = STATE.lock().unwrap();
    if state.as_ref().map_or(0, |s| s.mode) == mode {
        return;
    }
    if mode == 0 {
        *state = None;
        h.ui.log.push("interp: blending off".into());
        return;
    }
    let mut scratch = SCRATCH.load(Ordering::Relaxed);
    if scratch == 0 {
        scratch = crate::os::alloc_zeroed(h, 64 * (SLOTS + 1));
        SCRATCH.store(scratch, Ordering::Relaxed);
        for a in [SET_CAMERA, DRAW_FIGURE, SET_FRAME, SET_FRAME_ALL, FIG_SET_FRAME, DIRECT_UPDATE, MODEL_DIRECT_DRAW, MODEL_DRAW] {
            crate::add_hook(a);
        }
    }
    *state = Some(State {
        mode,
        prev: None,
        cur: None,
        figs_prev: HashMap::new(),
        figs_cur: HashMap::new(),
        anim_prev: HashMap::new(),
        anim_cur: HashMap::new(),
        step_frame: false,
        alpha: 1.0,
        seen: 1.0,
        cam_call: None,
        scratch,
        slot: 0,
        cuts: 0,
        blended: 0,
        models: 0,
        models_plain: 0,
        anims: 0,
        caller: 0,
        posed_by: 0,
        loops: HashMap::new(),
    });
    h.ui.log.push(format!("interp: blending on ({})", if mode == 1 { "delay" } else { "predict" }));
}

fn read(h: &Host, p: u32) -> Mtx {
    std::array::from_fn(|i| f32::from_bits(h.rd32(p + 4 * i as u32)))
}

fn write(h: &Host, p: u32, m: &Mtx) {
    for (i, v) in m.iter().enumerate() {
        h.wr32(p + 4 * i as u32, v.to_bits());
    }
}

/// Called by rc_trace at the entry of a hooked function.
pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32) {
    let mut g = STATE.lock().unwrap();
    let Some(s) = g.as_mut() else { return };
    match addr {
        MODEL_DIRECT_DRAW | MODEL_DRAW => s.caller = c.r[14],
        DIRECT_UPDATE => s.posed_by = c.r[14],
        SET_CAMERA if c.r[14] == SET_G3D_LR && c.r[2] != 0 && !crate::IN_EXTRA.load(std::sync::atomic::Ordering::Relaxed) => {
            // Set by the step: the new current camera. The step's own frame
            // is drawn with it blended at `alpha` (delay: the previous one).
            let m = read(h, c.r[2]);
            s.cur = Some(m);
            s.cam_call = Some((c.r[0], c.r[1]));
            let Some(prev) = s.prev else { return };
            if s.alpha == 1.0 || is_cut(&prev, &m) {
                return;
            }
            write(h, s.scratch, &blend(&prev, &m, s.alpha));
            c.r[2] = s.scratch;
            s.blended += 1;
        }
        DRAW_FIGURE if c.r[2] != 0 => {
            let (fig, m) = (c.r[1], read(h, c.r[2]));
            if s.step_frame {
                s.figs_cur.entry(fig).or_default().push(m);
            }
            // The same figure can be drawn several times (enemies share one),
            // and draws come and go with culling: pair with the nearest draw
            // of this figure in the previous step.
            let near = s.figs_prev.get(&fig).and_then(|v| {
                v.iter().map(|p| (change(p, &m).1, p)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| *x.1)
            });
            // RE4_INTERP_DRAWS=F or F-G: every model draw while steps F to G are shown.
            static DRAWS: std::sync::OnceLock<Option<(u64, u64)>> = std::sync::OnceLock::new();
            let range = *DRAWS.get_or_init(|| {
                let v = std::env::var("RE4_INTERP_DRAWS").ok()?;
                let (a, b) = v.split_once('-').unwrap_or((&v, &v));
                Some((a.parse().ok()?, b.parse().ok()?))
            });
            let attached = ATTACHED.iter().any(|&(a, n)| (a..a + n).contains(&s.caller));
            let frame = h.gfx.as_ref().map_or(0, |g| g.frames);
            if range.is_some_and(|(a, b)| (a..=b).contains(&frame)) {
                let o = if attached { None } else { near.map(|p| blend(&p, &m, s.alpha)) };
                println!(
                    "draw f{frame} a={:.2} step={} caller={:#x} fig={fig:#x} m=({:.2},{:.2},{:.2}) prev={:?} out={:?} axis0={:?}",
                    s.alpha, s.step_frame, s.caller, m[12], m[13], m[14],
                    near.map(|p| (p[12], p[13], p[14], change(&p, &m))),
                    o.map(|o| (o[12], o[13], o[14])), o.map(|o| axis(&o, 0))
                );
            }
            match near {
                Some(p) if !is_cut(&p, &m) && !attached => {
                    // The game passes a matrix it has just built on its stack
                    // for this one draw: blend it in place, so the engine (which
                    // keeps the pointer and reads it again, e.g. to place a
                    // held weapon from the hand) sees what the original game
                    // would. Any other matrix may be game state: use a copy.
                    let on_stack = c.r[2] >= c.r[13] && c.r[2] - c.r[13] < 0x10_0000;
                    if on_stack {
                        write(h, c.r[2], &blend(&p, &m, s.alpha));
                    } else {
                        let at = s.scratch + 64 * (1 + s.slot);
                        s.slot = (s.slot + 1) % SLOTS;
                        write(h, at, &blend(&p, &m, s.alpha));
                        c.r[2] = at;
                    }
                    s.models += 1;
                }
                _ => s.models_plain += 1,
            }
        }
        SET_FRAME | SET_FRAME_ALL | FIG_SET_FRAME
            if c.r[14]
                == match addr {
                    SET_FRAME => MODEL_SET_FRAME_LR,
                    SET_FRAME_ALL => MODEL_SET_FRAME_ALL_LR,
                    _ => DIRECT_SET_FRAME_LR,
                } =>
        {
            // Direct_UpDate's figure can be shared (one Plaga figure for every
            // villager that has one): key it by the model (r5 there).
            let key = (addr, if addr == FIG_SET_FRAME { c.r[5] } else { c.r[0] });
            let f = f32::from_bits(c.r[1]);
            if s.step_frame {
                s.anim_cur.insert(key, f);
            }
            // The stage's short loops (the torches' fire) are shown at
            // 1 / STAGE_LOOP_SLOW of the game's pace: which frame is drawn, not
            // the game's state.
            if addr == FIG_SET_FRAME && (STAGE.0..STAGE.0 + STAGE.1).contains(&s.posed_by) {
                let l = s.loops.entry(c.r[5]).or_default();
                if s.step_frame {
                    l.step(c.r[0], f);
                }
                if let Some(v) = l.shown {
                    c.r[1] = v.to_bits();
                }
            }
            // Of the direct draws, only equipment's poses are blended: effects,
            // stage and fixture figures can step texture coordinates frame by
            // frame (the torches' fire is a 7-frame loop through a texture
            // sheet), and a frame between two of them shows half of each.
            let posed = addr != FIG_SET_FRAME || EQUIPMENT.iter().any(|&(a, n)| (a..a + n).contains(&s.posed_by));
            if let Some(&p) = s.anim_prev.get(&key).filter(|_| posed) {
                if f > p && f - p <= MAX_FRAME_STEP {
                    c.r[1] = (p + (f - p) * s.alpha).to_bits();
                    s.anims += 1;
                }
            }
        }
        _ => {}
    }
}

/// Before a game step (onTick): the current camera and models become the
/// previous ones, and the step's own frame is drawn at 0 (delay) or 1 (predict).
pub fn begin_step() {
    let mut g = STATE.lock().unwrap();
    let Some(s) = g.as_mut() else { return };
    s.prev = s.cur;
    // A step that drew nothing (none happened yet) keeps the last models.
    if !s.figs_cur.is_empty() {
        s.figs_prev = std::mem::take(&mut s.figs_cur);
        s.anim_prev = std::mem::take(&mut s.anim_cur);
    }
    s.seen = s.alpha;
    s.alpha = if s.mode == 1 { 0.0 } else { 1.0 };
    s.step_frame = true;
    s.cam_call = None;
}

/// After the step: a camera cut (new scene, camera mode change) is not
/// blended across.
pub fn end_step() {
    let mut g = STATE.lock().unwrap();
    let Some(s) = g.as_mut() else { return };
    s.step_frame = false;
    // RE4_INTERP_LOG=1: how far the camera moves and turns each step.
    if std::env::var_os("RE4_INTERP_LOG").is_some() {
        if let (Some(p), Some(c)) = (s.prev, s.cur) {
            let (turn, moved) = change(&p, &c);
            println!("interp step: moved {moved:.3} cos {turn:.5} m={c:.3?}");
        }
    }
    if let (Some(p), Some(c)) = (s.prev, s.cur) {
        if is_cut(&p, &c) {
            s.prev = s.cur;
            s.cuts += 1;
        }
    }
}

/// For in-between frame `k` of `n`: where it sits between the steps.
pub fn set_between(k: u32, n: u32) {
    let mut g = STATE.lock().unwrap();
    let Some(s) = g.as_mut() else { return };
    let f = k as f32 / (n + 1) as f32;
    s.alpha = if s.mode == 1 { f } else { 1.0 + f };
}

/// How much of a model's turn in the last step (`degrees`) the last frame
/// drawn didn't show: none without blending, or for a turn too big to blend.
pub fn unseen(degrees: f32) -> f32 {
    let g = STATE.lock().unwrap();
    match g.as_ref() {
        Some(s) if degrees.to_radians().cos() >= MIN_COS => (1.0 - s.seen).max(0.0),
        _ => 0.0,
    }
}

/// Before an in-between frame is drawn: the engine gets the camera blended
/// for it (only if this step set one: menus and loading keep theirs).
pub fn extra_camera(h: &Host, c: &mut Cpu) {
    let call = {
        let mut g = STATE.lock().unwrap();
        let Some(s) = g.as_mut() else { return };
        let (Some((g3d, cam)), Some(prev), Some(cur)) = (s.cam_call, s.prev, s.cur) else { return };
        if is_cut(&prev, &cur) {
            return;
        }
        write(h, s.scratch, &blend(&prev, &cur, s.alpha));
        s.blended += 1;
        (g3d, cam, s.scratch)
    };
    crate::guest_call(c, SET_CAMERA, &[call.0, call.1, call.2]);
}

pub fn report() -> Option<String> {
    let g = STATE.lock().unwrap();
    let s = g.as_ref()?;
    Some(format!(
        "interp: {} frames with a blended camera ({} cuts not blended); model draws {} blended, {} not; {} animation frames blended",
        s.blended, s.cuts, s.models, s.models_plain, s.anims
    ))
}

type V3 = [f32; 3];

fn axis(m: &Mtx, r: usize) -> V3 {
    [m[4 * r], m[4 * r + 1], m[4 * r + 2]]
}

fn dot(x: V3, y: V3) -> f32 {
    x[0] * y[0] + x[1] * y[1] + x[2] * y[2]
}

fn len(x: V3) -> f32 {
    dot(x, x).sqrt()
}

fn scaled(x: V3, k: f32) -> V3 {
    [x[0] * k, x[1] * k, x[2] * k]
}

/// Element-wise blend, then the axes made perpendicular again with their
/// blended lengths (a plain blend of two rotations shrinks and skews slightly;
/// the lengths are the model's scale and must stay).
fn blend(a: &Mtx, b: &Mtx, t: f32) -> Mtx {
    let mut m: Mtx = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    let lens: Vec<f32> = (0..3).map(|r| len(axis(a, r)) + (len(axis(b, r)) - len(axis(a, r))) * t).collect();
    let unit = |x: V3| scaled(x, 1.0 / len(x).max(1e-12));
    let r0 = unit(axis(&m, 0));
    let r1 = axis(&m, 1);
    let r1 = unit([r1[0] - dot(r1, r0) * r0[0], r1[1] - dot(r1, r0) * r0[1], r1[2] - dot(r1, r0) * r0[2]]);
    // Third axis: the cross product, on the side of the original (a mirrored
    // model keeps its handedness).
    let mut r2 = [r0[1] * r1[2] - r0[2] * r1[1], r0[2] * r1[0] - r0[0] * r1[2], r0[0] * r1[1] - r0[1] * r1[0]];
    if dot(r2, axis(&m, 2)) < 0.0 {
        r2 = scaled(r2, -1.0);
    }
    for (r, v) in [r0, r1, r2].iter().enumerate() {
        m[4 * r..4 * r + 3].copy_from_slice(&scaled(*v, lens[r]));
    }
    m
}

/// Smallest cosine between matching axes (1 = no turn), and how far the
/// position moved.
fn change(a: &Mtx, b: &Mtx) -> (f32, f32) {
    let turn = (0..3)
        .map(|r| dot(axis(a, r), axis(b, r)) / (len(axis(a, r)) * len(axis(b, r))).max(1e-12))
        .fold(1.0f32, f32::min);
    let moved = len([a[12] - b[12], a[13] - b[13], a[14] - b[14]]);
    (turn, moved)
}

/// A jump nothing makes in one 50 ms step: more than about 25 degrees of turn
/// (cosine under 0.9), or more than MAX_MOVE. Drawn as is, not blended.
fn is_cut(a: &Mtx, b: &Mtx) -> bool {
    let (turn, moved) = change(a, b);
    turn < MIN_COS || moved > MAX_MOVE
}

const MIN_COS: f32 = 0.9;

/// Largest move per step that is still blended (in the game's units).
/// Measured in Training: walking moves the camera about 2.7 per step, a fast
/// swing up to 16; the jump to the start of a match was 465.
const MAX_MOVE: f32 = 50.0;

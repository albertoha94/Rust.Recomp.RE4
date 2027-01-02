//! The game's own on-screen buttons, read live from its layout objects (the
//! LYT_ classes), for keyboard / controller menus (input.rs).
//!
//! Every screen is a tree of layout parts (`LYT_CmpProduct`).
//! `LYT_CmpProduct::Draw` (0x2f184) draws a part: it returns at once if the
//! part is hidden, else draws its children (calling itself) and then the part.
//! The hook runs at its entry, so the first call of a tree is its root: the
//! walk lists every button on screen under it (visible with all its parents)
//! with its landscape rectangle, name and enabled flag, and remembers every
//! part it saw so the children's own Draw calls are skipped.
//!
//! A part (RE4 1.04.10; the same as RE:VS):
//!   +0x08 its layout node; node +0x30 = name (C string)
//!   +0x0c children array, +0x18 child count
//!   +0x3c x, y, w, h on screen (landscape points, i32)
//!   +0x50 enabled, +0x51 visible (`Set_StateEnable` / `Set_StateVisible`)
//! Button classes are told apart by vtable slot 11, `doMsgProc`.
//!
//! A button counts as enabled only if every part above it is enabled too: a
//! list under a popup (the chapter detail) stays visible but is disabled.
//!
//! Before a tree is drawn the port may also move parts (the game's files are
//! never changed): buttons under the actions bar go up (`keep_clear`), and
//! the event button's picture goes under the action message window with the
//! key next to it (`event_prompt`); the title's "Tap" is hidden for the
//! port's "Press any key" (`title_press`); the back button's pictures are
//! hidden (`BACK`: the button still works, B / Esc press it); the main menu's
//! Options has no "Get more" (`title_options`); the gameplay
//! HUD's touch controls and the action button's red ring aren't drawn
//! (`hide_hud`).
//!
//! RE4_LYT=1 prints the buttons on screen every 30 frames (RE4_LYT_EVERY=N:
//! every N); RE4_LYT=2 also the
//! visible trees; RE4_LYT=3 also each root walked, every frame.

use crate::{options, Cpu, Host};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;

/// `LYT_CmpProduct::Draw()`.
pub const DRAW: u32 = 0x2f184;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Button,
    Action,
    Slider,
    Toggle,
    Item,
    /// LYT_Cmp_PageControl: pages side by side, changed by a sideways swipe
    /// (the inventory's categories). Not focusable; input.rs swipes it.
    Page,
    /// A slider that sets a value, and a value between two arrows: rows of the
    /// options pages (options.rs makes them; the walk doesn't list them).
    Level,
    Arrows,
}

/// `doMsgProc` of each button class (vtable slot 11).
const MARKS: [(u32, Kind); 8] = [
    (0x35680, Kind::Button),  // LYT_Cmp_Button
    (0x5df30, Kind::Button),  // LYT_Cmp_PushButton
    (0x394c0, Kind::Action),  // LYT_Cmp_ActionButton
    (0x38954, Kind::Slider),  // LYT_Cmp_SliderButton (slide to confirm)
    (0x38f88, Kind::Toggle),  // LYT_Cmp_ToggleButton
    (0x37368, Kind::Toggle),  // LYT_Cmp_Switch
    (0x3a914, Kind::Item),    // LYT_Cmp_TableViewItem
    (0x58544, Kind::Page),    // LYT_Cmp_PageControl
];
const MSGPROC_SLOT: u32 = 11;

#[derive(Clone, Debug)]
pub struct Btn {
    pub name: String,
    pub root: String,
    pub kind: Kind,
    pub enabled: bool,
    /// x, y, w, h in landscape points.
    pub rect: [f32; 4],
}

impl Btn {
    pub fn centre(&self) -> (f32, f32) {
        (self.rect[0] + self.rect[2] / 2.0, self.rect[1] + self.rect[3] / 2.0)
    }
}

#[derive(Default)]
struct Lists {
    frame: u64,
    current: Vec<Btn>,
    last: Vec<Btn>,
    current_roots: Vec<String>,
    last_roots: Vec<String>,
    /// Parts seen this frame (their own Draw calls are skipped).
    seen: HashSet<u32>,
    kinds: HashMap<u32, Option<Kind>>,
    /// What is drawn where the achievement notice goes (`top_parts`).
    current_top: Vec<[f32; 4]>,
    last_top: Vec<[f32; 4]>,
    /// The options page drawn (options.rs).
    current_page: Option<options::Page>,
    last_page: Option<options::Page>,
}

static LISTS: Mutex<Option<Lists>> = Mutex::new(None);

pub fn name_of(h: &Host, o: u32) -> String {
    let node = h.rd32(o + 8);
    if node == 0 || node < 0x1000 {
        return String::new();
    }
    let p = h.rd32(node + 0x30);
    if p == 0 { String::new() } else { h.cstr(p) }
}

fn kind_of(h: &Host, l: &mut Lists, o: u32) -> Option<Kind> {
    let vt = h.rd32(o);
    *l.kinds.entry(vt).or_insert_with(|| {
        if vt == 0 || vt >= 0x40_0000 {
            return None;
        }
        let f = h.rd32(vt + 4 * MSGPROC_SLOT) & !1;
        MARKS.iter().find(|e| e.0 == f).map(|e| e.1)
    })
}

pub fn rect_of(h: &Host, o: u32) -> [f32; 4] {
    [0, 4, 8, 12].map(|k| h.rd32(o + 0x3c + k) as i32 as f32)
}

pub fn children(h: &Host, o: u32) -> Vec<u32> {
    let (n, kids) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
    if kids == 0 || n >= 256 {
        return Vec::new();
    }
    (0..n).map(|i| h.rd32(kids + 4 * i)).filter(|&k| k != 0).collect()
}

fn dump(h: &Host, o: u32, depth: u32) {
    if o == 0 || depth > 16 {
        return;
    }
    println!(
        "  {:indent$}{:?} {:#x} vt={:#x} vis={} en={} alpha={:#x} rect={:?}",
        "",
        name_of(h, o),
        o,
        h.rd32(o),
        h.rd8(o + 0x51),
        h.rd8(o + 0x50),
        h.rd32(o + 0x4c),
        rect_of(h, o),
        indent = 2 * depth as usize
    );
    for k in children(h, o) {
        dump(h, k, depth + 1);
    }
}

/// The game's back button (an arrow made for touch): kept but not drawn.
pub const BACK: &str = "BtnBack";
/// The chapter lists' Story / Mercenaries button: drawn, out of the focus
/// (Q / E and the bumpers press it, the actions bar shows "Mode").
pub const MODE: &str = "BtnMode";
/// The chapter lists' add-on store button (the phone): the store needs
/// Apple's servers ("Connecting..." for ever), so it is neither drawn nor
/// focusable.
pub const STORE: &str = "BtnDate";
/// The difficulty screen (`Bio4_CTTask_DiffTop`), as a button's root: its
/// layout has no name of its own. Its arrows `Dec` and `Inc` belong to a
/// control (`LYT_Cmp_Counter`) other screens use too (controller settings, the
/// shop's "how many"), so the tree is known by who draws it: the return
/// address of the Draw call in `Bio4_CTTask_DiffTop::Render` (0xdfd8).
pub const DIFFICULTY: &str = "DiffTop";
const DIFFICULTY_LR: u32 = 0xe020;
/// The main menu's Options (`Bio4_CTTask_TitleOption::Render`'s Draw call).
const TITLE_OPTIONS_LR: u32 = 0x55b28;
/// Its "Get more": Capcom's app store page (Cloudia), which needs parts of iOS
/// the port doesn't have and servers that are gone. Pressing it froze the
/// game.
const GET_MORE: &str = "BtnWebTo";
const LANGUAGE: &str = "BtnLanguage";
const CONTROLS: &str = "BtnControl";
/// Buttons the menu focus skips.
pub const OFF_FOCUS: [&str; 2] = [MODE, STORE];

/// The gameplay HUD's touch controls, not drawn (the keys and buttons do
/// their work): the menu icon, gun, knife, lower-gun, scope and Ashley
/// buttons, and the virtual stick. Their pictures get visible = 0 each draw;
/// their touch areas stay (the port moves the stick with a finger, and taps
/// the Ashley button for Q / RB, input.rs).
const HUD_HIDDEN: [&str; 7] = ["cmp_btn_F_status", "ActBtn_Gun", "ActBtn_Knif", "ActBtn_Post", "ActBtn_Scope", "ActBtn_Ash", "Pad"];

/// Parts hidden by `hide_hud`, with their names: some are also drawn by a
/// Draw call of their own, outside their button's tree (the action button's
/// "Effect" ring during "Break Free", with the button itself hidden), so
/// `on_draw` hides them there too. The name is checked again in case the
/// memory went to another part.
static HUD_PARTS: Mutex<Option<HashMap<u32, String>>> = Mutex::new(None);

/// Hides the pictures of a HUD control (see HUD_HIDDEN), and the action
/// button's red ring ("Effect": the touch spot, drawn where the button was).
fn hide_hud(h: &Host, o: u32, name: &str) {
    let hide_all = HUD_HIDDEN.contains(&name);
    if !hide_all && name != "ActBtn_Event" {
        return;
    }
    let mut parts = HUD_PARTS.lock().unwrap();
    let parts = parts.get_or_insert_with(HashMap::new);
    for k in children(h, o) {
        let n = name_of(h, k);
        if (hide_all && !n.starts_with("TouchArea")) || n == "Effect" {
            h.wr8(k + 0x51, 0);
            parts.insert(k, n);
        }
    }
}

/// A hidden HUD part's own Draw call: hidden again (the game may have shown
/// it since), so the call draws nothing.
fn hidden_part(h: &Host, this: u32) -> bool {
    let parts = HUD_PARTS.lock().unwrap();
    let Some(n) = parts.as_ref().and_then(|p| p.get(&this)) else { return false };
    if *n != name_of(h, this) {
        return false;
    }
    h.wr8(this + 0x51, 0);
    true
}

/// A layout drawn again on an in-between frame (60 fps): only the hiding is
/// redone (the buttons list and moved parts keep the step's). The game shows
/// some hidden parts again while it draws (the action button's ring during
/// "Break Free"), so without this they appeared on every in-between frame.
pub fn on_extra_draw(h: &Host, this: u32) {
    if hidden_part(h, this) {
        return;
    }
    rehide(h, this, 0);
}

fn rehide(h: &Host, o: u32, depth: u32) {
    if o == 0 || depth > 16 || h.rd8(o + 0x51) == 0 {
        return;
    }
    let name = name_of(h, o);
    hide_hud(h, o, &name);
    if name == BACK || name == STORE {
        for k in children(h, o) {
            h.wr8(k + 0x51, 0);
        }
        return;
    }
    for k in children(h, o) {
        rehide(h, k, depth + 1);
    }
}

/// `parent_on`: every part above is enabled (a disabled group, like a list
/// under a popup, takes no touches: its buttons count as disabled).
fn walk(h: &Host, l: &mut Lists, o: u32, root: &str, depth: u32, parent_on: bool) {
    if o == 0 || depth > 16 || !l.seen.insert(o) {
        return;
    }
    if h.rd8(o + 0x51) == 0 {
        return;
    }
    let on = parent_on && h.rd8(o + 0x50) != 0;
    hide_hud(h, o, &name_of(h, o));
    if let Some(kind) = kind_of(h, l, o) {
        let name = name_of(h, o);
        if name == BACK || name == STORE {
            // Backtrack: the button stays (B / Esc press it), its pictures
            // are not drawn: the actions bar's Back replaces it.
            for k in children(h, o) {
                h.wr8(k + 0x51, 0);
            }
        } else if matches!(kind, Kind::Button | Kind::Action) {
            clear_bar(h, o);
        }
        let enabled = on;
        l.current.push(Btn { name, root: root.to_string(), kind, enabled, rect: rect_of(h, o) });
        // A table item or a page control may hold buttons of its own; others
        // don't.
        if !matches!(kind, Kind::Item | Kind::Page) {
            return;
        }
    }
    for k in children(h, o) {
        walk(h, l, k, root, depth + 1, on);
    }
}

fn lyt_log() -> u8 {
    static L: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *L.get_or_init(|| std::env::var("RE4_LYT").ok().and_then(|v| v.parse().ok()).unwrap_or(0))
}

/// RE4_LYT_EVERY=N: RE4_LYT's 1 and 2 print every N frames instead of 30.
fn lyt_every() -> u64 {
    static N: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("RE4_LYT_EVERY").ok().and_then(|v| v.parse().ok()).filter(|&n| n > 0).unwrap_or(30))
}

/// Called at the entry of `LYT_CmpProduct::Draw(this)`, called from `lr`.
pub fn on_draw(h: &Host, this: u32, lr: u32) {
    let frame = h.gfx.as_ref().map_or(0, |g| g.frames);
    let mut guard = LISTS.lock().unwrap();
    let l = guard.get_or_insert_with(Lists::default);
    if frame != l.frame {
        l.last = std::mem::take(&mut l.current);
        l.last_roots = std::mem::take(&mut l.current_roots);
        l.last_top = std::mem::take(&mut l.current_top);
        l.last_page = l.current_page.take();
        l.seen.clear();
        l.frame = frame;
        if lyt_log() > 0 && frame % lyt_every() == 0 {
            println!("lyt f{frame}: roots {:?}, {} buttons, at the top {:?}", l.last_roots, l.last.len(), l.last_top);
            for b in &l.last {
                println!("  {:<16} {:<16} {:?} enabled={} {:?}", b.name, b.root, b.kind, b.enabled, b.rect);
            }
        }
    }
    if hidden_part(h, this) || l.seen.contains(&this) || h.rd8(this + 0x51) == 0 {
        return;
    }
    let page = options::page_of(lr);
    let root = match page {
        Some(p) => p.root().into(),
        None if lr == DIFFICULTY_LR => DIFFICULTY.into(),
        None => name_of(h, this),
    };
    if let Some(p) = page {
        l.current_page = Some(options::read(h, this, p));
    }
    event_prompt(h, this, frame);
    title_press(h, this, frame);
    if lr == TITLE_OPTIONS_LR {
        title_options(h, this);
    }
    let options = lr == TITLE_OPTIONS_LR || lr == PAUSE_OPTIONS_LR;
    if options {
        options_entry(h, this, lr);
    }
    if let Some(board) = find(h, this, BAG_BOARD, 0) {
        clear_board(h, board);
    }
    if lyt_log() > 1 && frame % lyt_every() == 0 {
        println!("lyt f{frame} root {this:#x} {root:?}");
        dump(h, this, 0);
    }
    if root == TAKE_WINDOW || root == MESSAGE_WINDOW {
        place_buttons(h, l, &root, this, 0);
    }
    l.current_roots.push(root.clone());
    let before = l.current.len();
    walk(h, l, this, &root, 0, true);
    if let Some((_, r, _)) = (*ENTRY.lock().unwrap()).filter(|_| options) {
        l.current.extend(entry_button(r, &l.current[before..]));
    }
    let has = |n: &str| l.current[before..].iter().any(|b| b.name == n);
    if has("BtnOption") && has("BtnCoinShoot") {
        *WRENCH.lock().unwrap() = Some((frame, 1.0 - crate::player::cover(h)));
    }
    top_parts(h, this, &mut l.current_top, 0);
    if lyt_log() > 2 {
        println!("lyt f{frame} walk {this:#x} {root:?}: +{} buttons, {} now", l.current.len() - before, l.current.len());
    }
}

/// The main menu's wrench as last drawn: the frame, and how much of it the
/// game's fade leaves.
static WRENCH: Mutex<Option<(u64, f32)>> = Mutex::new(None);

/// The main menu's wrench is in this frame's picture: how much of it shows.
pub fn wrench(frame: u64) -> Option<f32> {
    (*WRENCH.lock().unwrap()).filter(|w| w.0 == frame).map(|w| w.1)
}

/// `LYT_Cmp_Panel`'s vtable: a group or a touch area, nothing drawn.
const PANEL_VT: u32 = 0x1c2550;
/// The strip the notice (achievements_ui.rs) can be in: x from, to; y to.
const TOP: (f32, f32, f32) = (150.0, 330.0, 80.0);
/// A picture at least this big is the screen's background.
const BACKGROUND: (f32, f32) = (300.0, 100.0);

/// The texts and pictures drawn in that strip: health, titles, scores. A
/// text counts with its whole box.
fn top_parts(h: &Host, o: u32, out: &mut Vec<[f32; 4]>, depth: u32) {
    if o == 0 || depth > 16 || h.rd8(o + 0x51) == 0 || h.rd32(o + 0x4c) == 0 {
        return;
    }
    let kids = children(h, o);
    if kids.is_empty() && h.rd32(o) != PANEL_VT {
        let r = rect_of(h, o);
        let there = r[0] < TOP.1 && r[0] + r[2] > TOP.0 && r[1] < TOP.2 && r[1] + r[3] > 0.0 && r[2] > 0.0 && r[3] > 0.0;
        if there && !(r[2] >= BACKGROUND.0 && r[3] >= BACKGROUND.1) {
            out.push(r);
        }
    }
    for k in kids {
        top_parts(h, k, out, depth + 1);
    }
}

/// What the last presented frame has where the notice goes.
pub fn taken() -> Vec<[f32; 4]> {
    LISTS.lock().unwrap().as_ref().map_or(Vec::new(), |l| l.last_top.clone())
}

/// The buttons on screen in the last presented frame.
pub fn buttons() -> Vec<Btn> {
    LISTS.lock().unwrap().as_ref().map_or(Vec::new(), |l| l.last.clone())
}

/// The options page on screen in the last presented frame.
pub fn options_page() -> Option<options::Page> {
    LISTS.lock().unwrap().as_ref().and_then(|l| l.last_page.clone())
}

/// A cutscene's or message window's Next / Skip is on screen (in the last
/// presented frame).
pub fn cutscene_up() -> bool {
    LISTS.lock().unwrap().as_ref().is_some_and(|l| l.last.iter().any(|b| b.name == MESSAGE_NEXT || b.name == MESSAGE_SKIP))
}

/// The part called `name` under `o` (depth first).
pub fn find(h: &Host, o: u32, name: &str, depth: u32) -> Option<u32> {
    if o == 0 || depth > 16 {
        return None;
    }
    if name_of(h, o) == name {
        return Some(o);
    }
    children(h, o).into_iter().find_map(|k| find(h, k, name, depth + 1))
}

/// Moves a part and everything in it down by `dy` points (the y fields of
/// its layout, its screen rectangle and its drawn position).
fn shift(h: &Host, o: u32, dy: i32, depth: u32) {
    if o == 0 || depth > 16 {
        return;
    }
    for off in [0x34, 0x40, 0x5c, 0x68] {
        h.wr32(o + off, (h.rd32(o + off) as i32 + dy) as u32);
    }
    for k in children(h, o) {
        shift(h, k, dy, depth + 1);
    }
}

/// Moves a part and everything in it by `dx`, `dy` points (as `shift`, x
/// too).
fn shift_xy(h: &Host, o: u32, dx: i32, dy: i32, depth: u32) {
    if o == 0 || depth > 16 {
        return;
    }
    for (xo, yo) in [(0x30, 0x34), (0x3c, 0x40), (0x58, 0x5c), (0x64, 0x68)] {
        h.wr32(o + xo, (h.rd32(o + xo) as i32 + dx) as u32);
        h.wr32(o + yo, (h.rd32(o + yo) as i32 + dy) as u32);
    }
    for k in children(h, o) {
        shift_xy(h, k, dx, dy, depth + 1);
    }
}

/// The "Take ...?" window (the item's picture and name, a checkmark and a
/// return button).
pub const TAKE_WINDOW: &str = "MesWinItm";
/// Its checkmark (takes the item).
pub const TAKE_GET: &str = "ActBtn_Get";
/// Its return button (the game spells it so).
pub const TAKE_CANCEL: &str = "ActBtn_Cansel";
/// Uses a healing item at once; only there while Leon is hurt.
pub const TAKE_USE: &str = "ActBtn_Use";
/// The one button of an item that is taken already ("Spinel" taken).
pub const TAKE_NEXT: &str = "ActBtn_Next";
/// Where the window's round buttons go (centres, landscape points): the
/// user's design, side by side under the window, Use, the checkmark, return,
/// each with its key under it (input.rs); the focus box isn't shown until the
/// player moves it.
const TAKE_CANCEL_AT: (f32, f32) = (349.0, 232.0);
const TAKE_GET_AT: (f32, f32) = (285.0, 232.0);
const TAKE_USE_AT: (f32, f32) = (221.0, 232.0);

/// The language the game shows (its `Bio4_ResTextSys`): 1 English, 2 French,
/// 3 Spanish, 4 Italian, 5 German. (0, Japanese, is in its texts but never
/// shown: this edition takes a saved 0 as "the device's", which is 1 to 5.)
pub fn language(h: &Host) -> usize {
    h.rd32(0x1db104 + 0x80) as usize
}

/// The words under "Take ...?"'s three buttons: use, take, return. The game's
/// own (its texts 91, 115 and 9), but "Leave" for its "Cancel" (as in
/// the mock, 2027-01-01).
pub fn take_words(language: usize) -> [&'static str; 3] {
    match language {
        2 => ["Utiliser", "Prendre", "Annuler"],
        3 => ["Usar", "Coger", "Cancelar"],
        4 => ["Usa", "Prendere", "Annulla"],
        5 => ["Benutzen", "Nehmen", "Abbrechen"],
        _ => ["Use", "Take", "Leave"],
    }
}

/// The plain message window ("900PTAS taken", "It's locked"...): the same
/// size and place as the take window.
pub const MESSAGE_WINDOW: &str = "MesWinNor";
/// The cutscenes' window (picture, text, Next and Skip).
pub const EVENT: &str = "Sub_GmEvent";
/// Its "next" button (the arrow) and its skip button (the double arrow),
/// laid out like the take window (the user's request): side by side under
/// the window's right half, Next where the checkmark is (E under it), Skip
/// where the return button is (Esc under it).
pub const MESSAGE_NEXT: &str = "BtnNext";
pub const MESSAGE_SKIP: &str = "BtnSkip";
const MESSAGE_NEXT_AT: (f32, f32) = TAKE_GET_AT;
const MESSAGE_SKIP_AT: (f32, f32) = TAKE_CANCEL_AT;

/// A round window button's touch areas from its rect's corner (seen: the
/// inner +5, the outer -8), used when they are found off the button; any
/// further off than TOUCH_SLACK they are taken as left behind.
const TOUCH_INNER: (i32, i32) = (5, 5);
const TOUCH_OUTER: (i32, i32) = (-8, -8);
const TOUCH_SLACK: i32 = 16;

/// Where a button of these windows goes (None: it stays). Each by its name:
/// "every other one" once put Use and return on the same spot.
fn window_spot(root: &str, name: &str) -> Option<(f32, f32)> {
    match root {
        TAKE_WINDOW if name == TAKE_GET => Some(TAKE_GET_AT),
        TAKE_WINDOW if name == TAKE_USE => Some(TAKE_USE_AT),
        TAKE_WINDOW if name == TAKE_CANCEL || name == TAKE_NEXT => Some(TAKE_CANCEL_AT),
        MESSAGE_WINDOW if name == MESSAGE_NEXT => Some(MESSAGE_NEXT_AT),
        MESSAGE_WINDOW if name == MESSAGE_SKIP => Some(MESSAGE_SKIP_AT),
        _ => None,
    }
}

/// Puts the take / message windows' buttons where `window_spot` says,
/// before each draw (the game may move them back: the move is from where
/// they are now).
fn place_buttons(h: &Host, l: &mut Lists, root: &str, o: u32, depth: u32) {
    if o == 0 || depth > 16 {
        return;
    }
    if matches!(kind_of(h, l, o), Some(Kind::Button | Kind::Action)) {
        let Some(to) = window_spot(root, &name_of(h, o)) else {
            static SAID: AtomicBool = AtomicBool::new(false);
            if root == TAKE_WINDOW && !SAID.swap(true, Ordering::Relaxed) {
                println!("lyt: {root} has a button the port doesn't know, {:?}: left where it is", name_of(h, o));
            }
            return;
        };
        let r = rect_of(h, o);
        if r[2] > 0.0 && r[3] > 0.0 {
            let dx = (to.0 - (r[0] + r[2] / 2.0)).round() as i32;
            let dy = (to.1 - (r[1] + r[3] / 2.0)).round() as i32;
            if (dx != 0 || dy != 0) && std::env::var_os("RE4_PLACELOG").is_some() {
                let t = [0xb0, 0xb4, 0xc4, 0xc8].map(|k| h.rd32(o + k) as i32);
                println!("place {} {:#x}: rect {:?} touch {:?} move {dx},{dy}", name_of(h, o), o, r, t);
            }
            if dx != 0 || dy != 0 {
                shift_xy(h, o, dx, dy, 0);
            }
            set_touch(h, o, r, dx, dy);
        }
        return;
    }
    for k in children(h, o) {
        place_buttons(h, l, root, k, depth + 1);
    }
}

/// Puts a moved button's touch areas (+0xb0 / +0xb4 and +0xc4 / +0xc8: x, y)
/// at its new place (`r` its rect before the move by `dx`, `dy`), not moved
/// by the same amount: the game can put the picture back without the touch
/// areas (a window reused in a later mission or game), and each later move
/// then took them further off the button, which no longer took any press
/// (the take window; the cutscenes' Skip from the third game, 2026-12-08).
fn set_touch(h: &Host, o: u32, r: [f32; 4], dx: i32, dy: i32) {
    let (x, y) = (r[0] as i32 + dx, r[1] as i32 + dy);
    for ((xo, yo), def) in [((0xb0, 0xb4), TOUCH_INNER), ((0xc4, 0xc8), TOUCH_OUTER)] {
        let off = (h.rd32(o + xo) as i32 - r[0] as i32, h.rd32(o + yo) as i32 - r[1] as i32);
        let off = if off.0.abs() <= TOUCH_SLACK && off.1.abs() <= TOUCH_SLACK { off } else { def };
        h.wr32(o + xo, (x + off.0) as u32);
        h.wr32(o + yo, (y + off.1) as u32);
    }
}

/// The main menu's Options without "Get more": hidden and switched off, with
/// Language in its place. Before each draw: the page's animation puts the
/// buttons back.
fn title_options(h: &Host, root: u32) {
    let Some(more) = find(h, root, GET_MORE, 0) else { return };
    h.wr8(more + 0x50, 0);
    h.wr8(more + 0x51, 0);
    let Some(language) = find(h, root, LANGUAGE, 0) else { return };
    let (to, r) = (rect_of(h, more), rect_of(h, language));
    let (dx, dy) = ((to[0] - r[0]) as i32, (to[1] - r[1]) as i32);
    if dx != 0 || dy != 0 {
        shift_xy(h, language, dx, dy, 0);
        set_touch(h, language, r, dx, dy);
    }
}

// ---- "Recomp settings" in both Options menus (settings_ui.rs).

/// The port's entry among the game's buttons: it opens the Recomp settings page.
pub const SETTINGS: &str = "PortSettings";
const SETTINGS_TEXT: &str = "Recomp settings";
/// The pause menu's Options (`Bio4_CTTask_StatusOption::Render`'s Draw call).
const PAUSE_OPTIONS_LR: u32 = 0x53e88;
/// Both menus' buttons are this wide.
const ENTRY_W: f32 = 276.0;
/// Main menu: Sound 75, Controls 129, Language 183, and the place Language had.
const TITLE_ENTRY_Y: f32 = 237.0;
/// Pause menu: five buttons, from one to the next (the game's four were 54).
const PAUSE_FIRST_Y: f32 = 58.0;
const PAUSE_STEP: f32 = 45.0;
/// The touch areas of its buttons (their y), from the button's top.
const PAUSE_TOUCH_Y: [(u32, i32); 2] = [(0xb4, 0), (0xc8, -9)];
/// `LYT_Cmp_Button`: its pictures as it is, and while it is pressed.
const BUTTON_UP: u32 = 0x90;
const BUTTON_DOWN: u32 = 0x94;
const TEXT_UP: u32 = 0x9c;
const TEXT_DOWN: u32 = 0xa0;
/// `LYT_Cmp_String::doDraw` (vtable slot 9), and its text (a
/// pointer to 2-byte characters, 0 at the end).
const DRAW_SLOT: u32 = 9;
const STRING_DRAW: u32 = 0x2e988;
const STRING_TEXT: u32 = 0x94;

/// The menu's button the entry is drawn from, and the entry's place, as last
/// drawn (the page's animation moves all of them); how much of it shows.
static ENTRY: Mutex<Option<(u32, [f32; 4], f32)>> = Mutex::new(None);
/// The entry is drawn pressed.
pub static ENTRY_DOWN: AtomicBool = AtomicBool::new(false);
/// How much of the bottom strip's case, count and money is hidden (f32 bits, 0
/// to 1): they give way to the Recomp settings page over the pause menu.
static STRIP_HIDDEN: AtomicU32 = AtomicU32::new(0);
/// `draw` runs the game's Draw itself: its calls are not looked at again.
static INSIDE: AtomicBool = AtomicBool::new(false);

pub fn hide_strip(a: f32) {
    STRIP_HIDDEN.store(a.to_bits(), Ordering::Relaxed);
}

pub fn inside_draw() -> bool {
    INSIDE.load(Ordering::Relaxed)
}

/// Makes room for the entry on an Options menu, before its walk: the pause
/// menu's buttons go closer together. Sets `ENTRY`.
fn options_entry(h: &Host, root: u32, lr: u32) {
    let mut entry = ENTRY.lock().unwrap();
    if lr == TITLE_OPTIONS_LR {
        // "Get more" (hidden, `title_options`) lends its looks. The buttons
        // slide in from the left and the right in turn: this one with Controls,
        // from the right.
        let shown = find(h, root, LANGUAGE, 0).is_some_and(|b| shown(h, b));
        let x = find(h, root, CONTROLS, 0).map(|b| rect_of(h, b)[0]);
        *entry = find(h, root, GET_MORE, 0).filter(|_| shown).map(|b| {
            let r = rect_of(h, b);
            (b, [x.unwrap_or(r[0]), TITLE_ENTRY_Y, r[2], r[3]], 1.0)
        });
    } else if lr == PAUSE_OPTIONS_LR {
        let mut all = Vec::new();
        wide_buttons(h, root, &mut all, 0);
        all.sort_by(|a, b| a.1[1].total_cmp(&b.1[1]));
        for (i, &(b, r)) in all.iter().enumerate() {
            let y = PAUSE_FIRST_Y + PAUSE_STEP * i as f32;
            if y != r[1] {
                shift_xy(h, b, 0, (y - r[1]) as i32, 0);
            }
            // The page slides in from the left, its touch areas don't: they
            // are where it stops. So only their height is set (`set_touch`
            // would leave them where the picture is at the first step).
            for (at, off) in PAUSE_TOUCH_Y {
                h.wr32(b + at, (y as i32 + off) as u32);
            }
        }
        // (The "?" window fades in over the buttons; the entry, drawn after
        // it, fades out as much.)
        let help = HELP_WINDOWS.iter().filter_map(|w| find(h, root, w, 0)).filter(|&o| shown(h, o));
        let left = 1.0 - help.map(|o| h.rd32(o + 0x4c).min(255)).max().unwrap_or(0) as f32 / 255.0;
        *entry = all.first().filter(|&&(b, _)| left > 0.0 && shown(h, b)).map(|&(b, r)| (b, [r[0], PAUSE_FIRST_Y + PAUSE_STEP * all.len() as f32, r[2], r[3]], left));
    }
}

/// The pause menu's "?" window: the game leaves the buttons under it shown and
/// only turns their group off (as it does while the page slides in).
const HELP_WINDOWS: [&str; 2] = ["Sub_WinHelp2", "WinHelp"];

/// The game shows the button. The entry is there only while its neighbour is:
/// the main menu's "?" window hides the menu's buttons and is drawn in the same
/// tree, under anything drawn after it (the Deck tester, 2026-12-20). Shown is
/// enough: while the page slides in its buttons are off, and the entry comes
/// with them (`entry_button` has it off too).
fn shown(h: &Host, b: u32) -> bool {
    h.rd8(b + 0x51) != 0
}

/// The menu's own buttons (not its "?" or back button), with their places.
fn wide_buttons(h: &Host, o: u32, out: &mut Vec<(u32, [f32; 4])>, depth: u32) {
    if o == 0 || depth > 16 {
        return;
    }
    let r = rect_of(h, o);
    if r[2] == ENTRY_W && name_of(h, o).starts_with("Btn") {
        out.push((o, r));
        return;
    }
    for k in children(h, o) {
        wide_buttons(h, k, out, depth + 1);
    }
}

/// The entry in the list of buttons: it can be pressed when the others can.
fn entry_button(entry: [f32; 4], btns: &[Btn]) -> Option<Btn> {
    let other = btns.iter().find(|b| b.rect[2] == ENTRY_W)?;
    Some(Btn { name: SETTINGS.into(), root: other.root.clone(), kind: Kind::Button, enabled: other.enabled, rect: entry })
}

/// At the entry of `LYT_CmpProduct::Draw(this)`, after `on_draw`: the layouts
/// the port adds to. Runs the game's Draw with its changes; true: done, the
/// game's own call is left out.
pub fn draw(h: &mut Host, c: &mut Cpu, this: u32, lr: u32) -> bool {
    if inside_draw() || h.rd8(this + 0x51) == 0 {
        return false;
    }
    let entry = (*ENTRY.lock().unwrap()).filter(|_| lr == TITLE_OPTIONS_LR || lr == PAUSE_OPTIONS_LR);
    let hidden = f32::from_bits(STRIP_HIDDEN.load(Ordering::Relaxed));
    let strip = if hidden > 0.0 { find(h, this, BAG_BOARD, 0) } else { None };
    if entry.is_none() && strip.is_none() {
        return false;
    }
    INSIDE.store(true, Ordering::Relaxed);
    let mut alphas = Vec::new();
    for k in strip.map_or(Vec::new(), |s| children(h, s)) {
        // (The strip's own frame stays.)
        if rect_of(h, k)[2] < STRIP_FRAME_W {
            fade(h, k, 1.0 - hidden, &mut alphas, 0);
        }
    }
    crate::guest_call(c, DRAW, &[this]);
    for (at, v) in alphas {
        h.wr32(at, v);
    }
    if let Some((like, to, left)) = entry.filter(|_| c.halt == 0) {
        let mut alphas = Vec::new();
        if left < 1.0 {
            fade(h, like, left, &mut alphas, 0);
        }
        draw_entry(h, c, like, to);
        for (at, v) in alphas {
            h.wr32(at, v);
        }
    }
    INSIDE.store(false, Ordering::Relaxed);
    true
}

/// A part's and its children's opacity times `k`; what it was goes to `was`.
fn fade(h: &Host, o: u32, k: f32, was: &mut Vec<(u32, u32)>, depth: u32) {
    if depth > 16 {
        return;
    }
    let a = h.rd32(o + 0x4c);
    was.push((o + 0x4c, a));
    h.wr32(o + 0x4c, (a as f32 * k) as u32);
    for kid in children(h, o) {
        fade(h, kid, k, was, depth + 1);
    }
}

/// Draws the button `like` once more at `to`, with the entry's text; then
/// everything in it is as it was.
fn draw_entry(h: &mut Host, c: &mut Cpu, like: u32, to: [f32; 4]) {
    static TEXT: AtomicU32 = AtomicU32::new(0);
    let mut text = TEXT.load(Ordering::Relaxed);
    if text == 0 {
        text = crate::os::alloc_zeroed(h, 2 * (SETTINGS_TEXT.len() as u32 + 1));
        for (i, ch) in SETTINGS_TEXT.chars().enumerate() {
            h.wr16(text + 2 * i as u32, ch as u16);
        }
        TEXT.store(text, Ordering::Relaxed);
    }
    let r = rect_of(h, like);
    let (dx, dy) = ((to[0] - r[0]) as i32, (to[1] - r[1]) as i32);
    let mut strings = Vec::new();
    texts(h, like, &mut strings, 0);
    let was: Vec<u32> = strings.iter().map(|s| h.rd32(s + STRING_TEXT)).collect();
    for s in &strings {
        h.wr32(s + STRING_TEXT, text);
    }
    let down = ENTRY_DOWN.load(Ordering::Relaxed);
    // (As `LYT_Cmp_Button::Set_Press` 0x354a0 and `Clear_Press`: the text may be
    // one part for both.)
    let (text_up, text_down) = (h.rd32(like + TEXT_UP), h.rd32(like + TEXT_DOWN));
    let both = text_down == 0 || text_down == text_up;
    let parts: Vec<(u32, u8, u8)> = [
        (like, true),
        (h.rd32(like + BUTTON_UP), !down),
        (h.rd32(like + BUTTON_DOWN), down),
        (text_up, both || !down),
        (if both { 0 } else { text_down }, down),
    ]
        .into_iter()
        .filter(|p| p.0 != 0)
        .map(|(p, on)| (p + 0x51, h.rd8(p + 0x51), on as u8))
        .collect();
    for &(at, _, v) in &parts {
        h.wr8(at, v);
    }
    shift_xy(h, like, dx, dy, 0);
    crate::guest_call(c, DRAW, &[like]);
    shift_xy(h, like, -dx, -dy, 0);
    for &(at, v, _) in &parts {
        h.wr8(at, v);
    }
    for (s, v) in strings.iter().zip(was) {
        h.wr32(s + STRING_TEXT, v);
    }
}

/// The texts in a part.
fn texts(h: &Host, o: u32, out: &mut Vec<u32>, depth: u32) {
    if o == 0 || depth > 16 {
        return;
    }
    if h.rd32(h.rd32(o) + 4 * DRAW_SLOT) & !1 == STRING_DRAW {
        out.push(o);
    }
    for k in children(h, o) {
        texts(h, k, out, depth + 1);
    }
}

/// The port's actions bar (actions.rs), x, y, w, h: buttons under it move up.
static KEEP_CLEAR: Mutex<Option<[f32; 4]>> = Mutex::new(None);
/// The bar is whole, not a page's on its way in or out (actions.rs `whole`).
static BAR_WHOLE: AtomicBool = AtomicBool::new(false);

/// Sets the area the game's buttons must leave free (None: none), and
/// whether it is the whole bar.
pub fn keep_clear(r: Option<[f32; 4]>, whole: bool) {
    *KEEP_CLEAR.lock().unwrap() = r;
    BAR_WHOLE.store(whole, Ordering::Relaxed);
}

/// A button in the lower half under the actions bar moves up above it (with
/// its pictures and touch areas, +0xb4 / +0xc8). Done before every walk: the
/// game may put it back.
fn clear_bar(h: &Host, o: u32) {
    let Some(bar) = *KEEP_CLEAR.lock().unwrap() else { return };
    let r = rect_of(h, o);
    let over = r[0] < bar[0] + bar[2] && bar[0] < r[0] + r[2] && r[1] < bar[1] + bar[3] && bar[1] < r[1] + r[3];
    if !over || r[2] <= 0.0 || r[3] <= 0.0 || r[1] < 160.0 {
        return;
    }
    let dy = (bar[1] - 2.0 - (r[1] + r[3])).floor() as i32;
    shift(h, o, dy, 0);
    set_touch(h, o, r, 0, dy);
}

/// The menus' bottom strip (the attache case, its "10 / 60" count and the
/// money, e.g. under the chapter lists).
const BAG_BOARD: &str = "BagBoard";
/// Its parts at least this wide are its frame.
const STRIP_FRAME_W: f32 = 400.0;
/// Space kept between the actions bar and the count, and between the count
/// and the money (points).
const BOARD_GAP: f32 = 8.0;

/// The strip's parts as the port left them: part, where it is now (x), how
/// far that is from the game's own place.
static BOARD: Mutex<Vec<(u32, i32, i32)>> = Mutex::new(Vec::new());
const BOARD_PARTS: usize = 64;

/// The bottom strip's case and count (and then the money) move right, past
/// the actions bar's end, when the bar covers them, and back when it is
/// shorter again (once it is whole: a page change doesn't move it back and
/// forth); the strip's frame stays. Measured from the game's own places: a
/// part that isn't where the port left it was placed by the game.
fn clear_board(h: &Host, board: u32) {
    let Some(bar) = *KEEP_CLEAR.lock().unwrap() else { return };
    let mut left_at = BOARD.lock().unwrap();
    let moved = |k: u32, x: f32| left_at.iter().find(|m| (m.0, m.1) == (k, x as i32)).map_or(0, |m| m.2);
    // The game's own places.
    let home = |k: u32| {
        let mut r = rect_of(h, k);
        r[0] -= moved(k, r[0]) as f32;
        (k, r)
    };
    let kids = children(h, board);
    let Some((money, its)) = kids.iter().find_map(|&k| Some((find(h, k, "MyMoney", 0)?, k))) else { return };
    let money_x = rect_of(h, money)[0] - moved(its, rect_of(h, its)[0]) as f32;
    let parts: Vec<(u32, [f32; 4])> = kids.iter().map(|&k| home(k)).filter(|(_, r)| r[2] > 0.0 && r[2] < STRIP_FRAME_W).collect();
    let (case, money): (Vec<_>, Vec<_>) = parts.into_iter().partition(|(_, r)| r[0] < money_x);
    let (Some(left), Some(right)) = (
        case.iter().map(|(_, r)| r[0]).reduce(f32::min),
        case.iter().map(|(_, r)| r[0] + r[2]).reduce(f32::max),
    ) else {
        return;
    };
    let over_y = case.iter().any(|(_, r)| r[1] < bar[1] + bar[3] && bar[1] < r[1] + r[3]);
    let money_right = money.iter().map(|(_, r)| r[0] + r[2]).reduce(f32::max).unwrap_or(money_x);
    let (dx, dm) = if over_y { board_shift(bar[0] + bar[2], left, right, money_x, money_right) } else { (0, 0) };
    let whole = BAR_WHOLE.load(Ordering::Relaxed);
    let mut now = Vec::new();
    for (parts, d) in [(&case, dx), (&money, dm)] {
        for &(k, r) in parts {
            let x = rect_of(h, k)[0] as i32;
            let d = if whole { d } else { d.max(x - r[0] as i32) };
            let to = r[0] as i32 + d;
            if x != to {
                shift_xy(h, k, to - x, 0, 0);
            }
            now.push((k, to, d));
        }
    }
    // (Each screen has a strip of its own.)
    left_at.retain(|m| !now.iter().any(|n| n.0 == m.0));
    left_at.extend(now);
    let old = left_at.len().saturating_sub(BOARD_PARTS);
    left_at.drain(..old);
}

/// How far right the case and count go, and the money, for a bar ending at
/// `bar_end`; the rest: the game's own places. The money keeps its distance
/// from the count, inside the screen.
fn board_shift(bar_end: f32, left: f32, right: f32, money_x: f32, money_right: f32) -> (i32, i32) {
    let dx = (bar_end + BOARD_GAP - left).ceil();
    if dx <= 0.0 {
        return (0, 0);
    }
    let dm = (right + dx + BOARD_GAP - money_x).ceil().clamp(0.0, (476.0 - money_right).max(0.0));
    (dx as i32, dm as i32)
}

/// The action message window (`MesWinAct`: "Open", "Examine", "Take"...): this
/// field of the `GM_CtrlLayout` object (`Get_Inst` 0x74b44).
const MES_WIN: u32 = 0x1dc6d0 + 0x50;
/// The event icon as last drawn under that window: the frame, x, y, w, h.
static EVENT_ICON: Mutex<Option<(u64, [f32; 4])>> = Mutex::new(None);
/// The event picture's fields while it is moved (restored after): the part,
/// the button, and their values.
static SAVED: Mutex<Option<(u32, u32, Vec<u32>, u32)>> = Mutex::new(None);

/// The picture's fields the prompt changes: positions, sizes, alpha, tint.
const IMG_FIELDS: [u32; 14] = [0x30, 0x34, 0x3c, 0x40, 0x44, 0x48, 0x4c, 0x58, 0x5c, 0x64, 0x68, 0x6c, 0x70, 0xac];

/// The event icon's size under the message window, and the space above it.
const ICON: u32 = 40;
const ICON_GAP: u32 = 0;
/// The port's key / button on the icon's right (actions.rs `prompt`) and the
/// space between them.
pub const ICON_KEY: f32 = 30.0;
pub const ICON_KEY_GAP: f32 = 0.0;

/// The interact prompt: whenever the HUD's event button picture
/// (`ActBtn_Event` > `Img`, set by the game for the action: `Set_EveBtn`,
/// main.rs MIS_DRAW) shows, it is centred under the action message window,
/// untinted and opaque, with the key on its right (gfx.rs `present`). The
/// window is drawn after the HUD, so it isn't looked at whether it shows.
/// Hidden, the picture is put back as the game had it.
fn event_prompt(h: &Host, root: u32, frame: u64) {
    let Some(btn) = find(h, root, "ActBtn_Event", 0) else { return };
    let Some(img) = find(h, btn, "Img", 0) else { return };
    let win = h.rd32(MES_WIN);
    let up = win != 0 && h.rd8(btn + 0x51) != 0 && h.rd8(img + 0x51) != 0;
    let mut saved = SAVED.lock().unwrap();
    // Another HUD (a new stage): the old one is gone.
    if saved.as_ref().is_some_and(|e| e.0 != img) {
        *saved = None;
    }
    if !up {
        if let Some((i, b, vals, alpha)) = saved.take() {
            for (k, v) in IMG_FIELDS.iter().zip(vals) {
                h.wr32(i + k, v);
            }
            h.wr32(b + 0x4c, alpha);
        }
        *EVENT_ICON.lock().unwrap() = None;
        return;
    }
    if saved.is_none() {
        *saved = Some((img, btn, IMG_FIELDS.iter().map(|k| h.rd32(img + k)).collect(), h.rd32(btn + 0x4c)));
    }
    let [wx, wy, ww, wh] = [0x3c, 0x40, 0x44, 0x48].map(|k| h.rd32(win + k));
    let total = ICON + (ICON_KEY_GAP + ICON_KEY) as u32;
    let (x, y) = (wx + ww / 2 - total / 2, wy + wh + ICON_GAP);
    for k in [0x30, 0x3c, 0x58, 0x64] {
        h.wr32(img + k, x);
    }
    for k in [0x34, 0x40, 0x5c, 0x68] {
        h.wr32(img + k, y);
    }
    for k in [0x44, 0x6c, 0x48, 0x70] {
        h.wr32(img + k, ICON);
    }
    h.wr32(img + 0xac, 0xffff_ffff);
    h.wr32(btn + 0x4c, 255);
    h.wr32(img + 0x4c, 255);
    *EVENT_ICON.lock().unwrap() = Some((frame, [x as f32, y as f32, ICON as f32, ICON as f32]));
}

/// Where the interact icon is under the message window (None: no prompt).
pub fn event_icon() -> Option<[f32; 4]> {
    (*EVENT_ICON.lock().unwrap()).map(|e| e.1)
}

/// The interact icon is in this frame's picture: where its key goes (centre).
pub fn event_key(frame: u64) -> Option<(f32, f32)> {
    let (_, r) = (*EVENT_ICON.lock().unwrap()).filter(|e| e.0 == frame)?;
    Some((r[0] + r[2] + ICON_KEY_GAP + ICON_KEY / 2.0, r[1] + r[3] / 2.0))
}

/// The title's "Tap" (`ImgTouch`, next to `2d_title_bio4`) as last drawn:
/// the frame, the part, its rectangle before the port hid it, and the
/// game's fade (alpha 0-255).
static TITLE_TAP: Mutex<Option<(u64, u32, [f32; 4], u32)>> = Mutex::new(None);

/// Title screen: the picture "Tap" gets a size of 0 (its tint has no
/// working alpha: +0xac is RGBA, the A byte is ignored for pictures), so the
/// game's own fade (+0x4c) goes on untouched; input.rs draws "Press any key"
/// in its place, in the game's font, with that fade.
fn title_press(h: &Host, root: u32, frame: u64) {
    if find(h, root, "2d_title_bio4", 0).is_none() {
        return;
    }
    let Some(tap) = find(h, root, "ImgTouch", 0) else { return };
    let mut t = TITLE_TAP.lock().unwrap();
    let r = match *t {
        Some((_, o, r, _)) if o == tap => r,
        _ => rect_of(h, tap),
    };
    for k in [0x44, 0x48, 0x6c, 0x70] {
        h.wr32(tap + k, 0);
    }
    let alpha = if h.rd8(tap + 0x51) != 0 { h.rd32(tap + 0x4c).min(255) } else { 0 };
    *t = Some((frame, tap, r, alpha));
}

/// The title's "Tap" drawn at frame `frame` or the one before: where, and
/// the game's fade (0-1).
pub fn title_tap(frame: u64) -> Option<([f32; 4], f32)> {
    let t = (*TITLE_TAP.lock().unwrap())?;
    (t.0 + 1 >= frame).then(|| (t.2, t.3 as f32 / 255.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn take_window_places_by_name() {
        let at = |n| window_spot(TAKE_WINDOW, n);
        let all = [at(TAKE_USE), at(TAKE_GET), at(TAKE_CANCEL)];
        assert_eq!(all, [Some((221.0, 232.0)), Some((285.0, 232.0)), Some((349.0, 232.0))]);
        assert_eq!(at(TAKE_NEXT), at(TAKE_CANCEL));
        assert_eq!(at("ActBtn_Other"), None);
    }

    #[test]
    fn strip_clears_the_bar() {
        // The case from x 120 to the count's end at 230, the money 300 to 380.
        let at = |bar_end| board_shift(bar_end, 120.0, 230.0, 300.0, 380.0);
        // A short bar moves nothing; a longer one the case, then the money.
        assert_eq!(at(90.0), (0, 0));
        assert_eq!(at(150.0), (38, 0));
        assert_eq!(at(200.0), (88, 26));
        // The money stops at the screen's edge.
        assert_eq!(at(330.0), (218, 96));
    }
}

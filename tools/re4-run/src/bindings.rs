//! Which button or key does what ("Customize controls",
//! docs/DESIGN-REMAPPING.md): the actions, their places on the controller and
//! on the keyboard and mouse, the rules for changing them, and how they are
//! saved.
//!
//! One set for all controllers, one for keyboard and mouse (`Set`). Every
//! action has two places, a main one and a second one. Actions in play and in
//! menus (`Group`) never clash; inside a group two actions can't have the same
//! button, except the few that `share`: a button taken from another action
//! gives that one the old button (`Table::put`).
//!
//! In play X and Y mean the left and the top face button, on every controller:
//! on a Switch controller those are printed Y and X (`printed`). A and B, and
//! all four in menus, go by the printed letter.
//!
//! What stays fixed (Start and Esc open the menu, the menus' directions,
//! Select and Back) isn't an action here; `Table::check` refuses those buttons.
//!
//! input.rs reads `now()` and works out what is held. The file is
//! settings.json (settings.rs), under "controls"; only what isn't the default
//! is in it. For tests: `RE4_BIND="controller.reload=b;keyboard.reload=G;
//! controller.aim_mode=toggle"`; two places are `G,MouseMiddle`, none is `-`
//! (one place given: the second is empty). `RE4_BIND_AT="1500:keyboard.aim_mode=
//! toggle"` changes them at that frame, as the page does.

use crate::settings;
use crate::actions;
use crate::window::{Button, Scancode as K};
use serde_json::{Map, Value};
use std::sync::{Arc, RwLock};

/// The two sets of buttons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Set {
    Controller,
    Keyboard,
}

pub const SETS: [Set; 2] = [Set::Controller, Set::Keyboard];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mouse {
    Left,
    Right,
    Middle,
    Side1,
    Side2,
}

/// Something that can be pressed.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Bind {
    Button(Button),
    LeftTrigger,
    RightTrigger,
    /// The stick that doesn't move Leon, pushed that way.
    OtherStick(Dir),
    Key(K),
    Mouse(Mouse),
    WheelUp,
    WheelDown,
}

use Bind::{LeftTrigger, OtherStick, RightTrigger, WheelDown, WheelUp};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// Keyboard only: a controller moves with a stick (`Table::stick`).
    MoveForward,
    MoveBack,
    MoveLeft,
    MoveRight,
    Aim,
    /// Fire, or slash with the knife out.
    Fire,
    /// The action button: doors, ladders, pick up.
    Act,
    Knife,
    Reload,
    Ashley,
    /// The inventory and map. Its second place is Start or Esc, for good.
    Menu,
    /// Keyboard only: held, the move keys dodge, step and turn.
    DodgeHold,
    /// Turn around; step back while aiming.
    TurnAround,
    StepForward,
    DodgeLeft,
    DodgeRight,
    ZoomIn,
    ZoomOut,
    /// The controls picture.
    Picture,
    PrevPage,
    NextPage,
    Help,
    Use,
    Combine,
    MapIn,
    MapOut,
}

/// Every action, in the page's order.
pub const ACTIONS: [Action; 26] = {
    use Action::*;
    [
        MoveForward, MoveBack, MoveLeft, MoveRight, Aim, Fire, Act, Knife, Reload, Ashley, Menu, DodgeHold, TurnAround, StepForward, DodgeLeft,
        DodgeRight, ZoomIn, ZoomOut, Picture, PrevPage, NextPage, Help, Use, Combine, MapIn, MapOut,
    ]
};

/// Where an action's buttons are looked for: they only clash inside one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Play,
    Menus,
}

impl Action {
    pub fn group(self) -> Group {
        use Action::*;
        if matches!(self, PrevPage | NextPage | Help | Use | Combine | MapIn | MapOut) { Group::Menus } else { Group::Play }
    }

    pub fn is_on(self, set: Set) -> bool {
        use Action::*;
        set == Set::Keyboard || !matches!(self, MoveForward | MoveBack | MoveLeft | MoveRight | DodgeHold)
    }

    /// Its name in the file.
    pub fn name(self) -> &'static str {
        use Action::*;
        match self {
            MoveForward => "move_forward",
            MoveBack => "move_back",
            MoveLeft => "move_left",
            MoveRight => "move_right",
            Aim => "aim",
            Fire => "fire",
            Act => "action",
            Knife => "knife",
            Reload => "reload",
            Ashley => "ashley",
            Menu => "menu",
            DodgeHold => "dodge_hold",
            TurnAround => "turn_around",
            StepForward => "step_forward",
            DodgeLeft => "dodge_left",
            DodgeRight => "dodge_right",
            ZoomIn => "zoom_in",
            ZoomOut => "zoom_out",
            Picture => "controls_picture",
            PrevPage => "previous_page",
            NextPage => "next_page",
            Help => "help",
            Use => "use",
            Combine => "combine",
            MapIn => "map_zoom_in",
            MapOut => "map_zoom_out",
        }
    }

    /// Main and second place, as in v1.4.3.
    pub fn default(self, set: Set) -> [Option<Bind>; 2] {
        use Action::*;
        let pad = |b| [Some(Bind::Button(b)), None];
        let key = |k| [Some(Bind::Key(k)), None];
        let keys = |a, b| [Some(Bind::Key(a)), Some(Bind::Key(b))];
        match (set, self) {
            (Set::Controller, MoveForward | MoveBack | MoveLeft | MoveRight | DodgeHold) => [None; 2],
            (Set::Controller, Aim) => [Some(LeftTrigger), None],
            (Set::Controller, Fire | Use | MapIn) => [Some(RightTrigger), None],
            (Set::Controller, MapOut) => [Some(LeftTrigger), None],
            (Set::Controller, Act) => pad(Button::A),
            (Set::Controller, Knife | PrevPage) => pad(Button::LeftShoulder),
            (Set::Controller, Reload | Combine) => pad(Button::X),
            (Set::Controller, Ashley | NextPage) => pad(Button::RightShoulder),
            (Set::Controller, Menu) => [Some(Bind::Button(Button::Y)), Some(Bind::Button(Button::Start))],
            (Set::Controller, TurnAround) => pad(Button::DPadDown),
            (Set::Controller, StepForward) => pad(Button::DPadUp),
            (Set::Controller, DodgeLeft) => pad(Button::DPadLeft),
            (Set::Controller, DodgeRight) => pad(Button::DPadRight),
            (Set::Controller, ZoomIn) => [Some(OtherStick(Dir::Up)), None],
            (Set::Controller, ZoomOut) => [Some(OtherStick(Dir::Down)), None],
            (Set::Controller, Picture | Help) => pad(Button::Back),
            (Set::Keyboard, MoveForward) => keys(K::W, K::Up),
            (Set::Keyboard, MoveBack) => keys(K::S, K::Down),
            (Set::Keyboard, MoveLeft) => keys(K::A, K::Left),
            (Set::Keyboard, MoveRight) => keys(K::D, K::Right),
            (Set::Keyboard, Aim) => [Some(Bind::Mouse(Mouse::Right)), None],
            (Set::Keyboard, Fire) => [Some(Bind::Mouse(Mouse::Left)), Some(Bind::Key(K::Space))],
            (Set::Keyboard, Act) => key(K::E),
            (Set::Keyboard, Knife) => key(K::F),
            (Set::Keyboard, Reload) => key(K::R),
            (Set::Keyboard, Ashley) => key(K::Q),
            (Set::Keyboard, Menu) => keys(K::Tab, K::Escape),
            (Set::Keyboard, DodgeHold) => keys(K::LShift, K::RShift),
            (Set::Keyboard, TurnAround | StepForward | DodgeLeft | DodgeRight) => [None; 2],
            (Set::Keyboard, ZoomIn | MapIn) => [Some(WheelUp), None],
            (Set::Keyboard, ZoomOut | MapOut) => [Some(WheelDown), None],
            (Set::Keyboard, Picture | Help) => key(K::F1),
            (Set::Keyboard, PrevPage) => keys(K::Q, K::PageUp),
            (Set::Keyboard, NextPage) => keys(K::E, K::PageDown),
            (Set::Keyboard, Use) => key(K::_1),
            (Set::Keyboard, Combine) => key(K::_2),
        }
    }

    /// This place never changes (Start and Esc open the menu).
    pub fn locked(self, place: usize) -> bool {
        self == Action::Menu && place == 1
    }

    /// The two may have the same button: the scope's zoom wins over a step, a
    /// dodge and the turn while a scope is looked through; the map's zoom is
    /// never on the screen that has Use and Combine.
    pub fn shares(self, other: Action) -> bool {
        use Action::*;
        let one = |a, b| match a {
            ZoomIn | ZoomOut => matches!(b, TurnAround | StepForward | DodgeLeft | DodgeRight),
            MapIn | MapOut => matches!(b, Use | Combine),
            _ => false,
        };
        one(self, other) || one(other, self)
    }

    fn clashes(self, other: Action) -> bool {
        self != other && self.group() == other.group() && !self.shares(other)
    }

    /// It is held, so a wheel's notch can't do it.
    fn is_held(self) -> bool {
        use Action::*;
        matches!(self, MoveForward | MoveBack | MoveLeft | MoveRight | Aim | Fire | DodgeHold)
    }
}

/// Why a button can't be set.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refused {
    /// Guide, Share, Alt, volume and the like.
    System,
    /// Menus need it.
    Menus,
    /// The wheel can't be held.
    Wheel,
    /// Start and Esc (they cancel instead), or a place that never changes.
    Fixed,
    /// The other tab's.
    WrongDevice,
}

/// On a Steam Deck: why `b` can't be chosen for `a` (the page asks this beside
/// `Table::check`, with the Deck in hand). In menus Steam sends the right
/// trackpad's click as R3; the left trackpad's press only comes when Steam
/// doesn't have the controller.
pub fn refused_on_deck(a: Action, b: Bind) -> Option<Refused> {
    match b {
        Bind::Button(Button::RightStick) if a.group() == Group::Menus => Some(Refused::Menus),
        Bind::Button(Button::Touchpad) => Some(Refused::System),
        _ => None,
    }
}

/// The menus' own controls: directions, Select, Back, OK.
pub fn fixed_in_menus(b: Bind) -> bool {
    match b {
        Bind::Button(b) => matches!(b, Button::A | Button::B | Button::Start | Button::DPadUp | Button::DPadDown | Button::DPadLeft | Button::DPadRight),
        OtherStick(_) => true,
        Bind::Key(k) => matches!(
            k,
            K::Up | K::Down | K::Left | K::Right | K::W | K::A | K::S | K::D | K::Return | K::KpEnter | K::Space | K::Backspace | K::Escape
        ),
        Bind::Mouse(m) => matches!(m, Mouse::Left | Mouse::Right),
        LeftTrigger | RightTrigger | WheelUp | WheelDown => false,
    }
}

/// The system's keys, and keys SDL has no name of their own for (they
/// couldn't be saved).
fn system_key(k: K) -> bool {
    matches!(
        k,
        K::LAlt | K::RAlt | K::LGui | K::RGui | K::Mode | K::CapsLock
            | K::PrintScreen | K::SysReq | K::Power | K::Sleep | K::Wake
            | K::Mute | K::VolumeUp | K::VolumeDown
            | K::MediaPlay | K::MediaPause | K::MediaRecord | K::MediaFastForward | K::MediaRewind | K::MediaNextTrack
            | K::MediaPreviousTrack | K::MediaStop | K::MediaEject | K::MediaPlayPause | K::MediaSelect
    ) || key_named(k.name()) != Some(k)
}

/// The key SDL has this name for. Not `Scancode::from_name`: that one stops
/// the program at a name SDL knows and it doesn't ("Front").
pub fn key_named(name: &str) -> Option<K> {
    let name = std::ffi::CString::new(name).ok()?;
    let code = unsafe { sdl3::sys::keyboard::SDL_GetScancodeFromName(name.as_ptr()) };
    K::from_i32(code.0).filter(|&k| k != K::Unknown)
}

/// A face button by what it is printed as on this controller, or the other way
/// round: in play X and Y are places, and on a Switch controller (`switch`)
/// the left one is printed Y, the top one X.
pub fn printed(b: Button, group: Group, switch: bool) -> Button {
    match b {
        Button::X if switch && group == Group::Play => Button::Y,
        Button::Y if switch && group == Group::Play => Button::X,
        _ => b,
    }
}

/// The stick that moves Leon in play.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Stick {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AimMode {
    #[default]
    Hold,
    Toggle,
}

/// A row of the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Row {
    /// "Move / aim" on the controller: a choice of the stick.
    Stick,
    AimMode,
    Places(Action),
}

/// The page's rows for a set.
pub fn rows(set: Set) -> Vec<Row> {
    let mut v = Vec::new();
    if set == Set::Controller {
        v.push(Row::Stick);
    }
    for a in ACTIONS.into_iter().filter(|a| a.is_on(set)) {
        v.push(Row::Places(a));
        if a == Action::Aim {
            v.push(Row::AimMode);
        }
    }
    v
}

/// What a change did to another action.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Moved {
    pub action: Action,
    /// The button it has now where it lost one.
    pub got: Option<Bind>,
    /// What it has left: its main button, else its second one.
    pub left: Option<Bind>,
    /// It has no button at all any more.
    pub lost: bool,
}

/// One set of buttons.
#[derive(Clone, PartialEq, Debug)]
pub struct Table {
    set: Set,
    places: [[Option<Bind>; 2]; ACTIONS.len()],
    /// The controller's only.
    stick: Stick,
    aim_mode: AimMode,
}

impl Table {
    pub fn new(set: Set) -> Table {
        Table { set, places: ACTIONS.map(|a| a.default(set)), stick: Stick::default(), aim_mode: AimMode::default() }
    }

    pub fn set(&self) -> Set {
        self.set
    }

    pub fn stick(&self) -> Stick {
        self.stick
    }

    pub fn aim_mode(&self) -> AimMode {
        self.aim_mode
    }

    pub fn choose_stick(&mut self, stick: Stick) {
        if self.set == Set::Controller {
            self.stick = stick;
        }
    }

    pub fn choose_aim_mode(&mut self, mode: AimMode) {
        self.aim_mode = mode;
    }

    /// Main and second place.
    pub fn places(&self, a: Action) -> [Option<Bind>; 2] {
        self.places[a as usize]
    }

    /// The one a prompt shows: the main one, else the second. None: it has
    /// none (`working`: the pages' is found by glyphs.rs).
    pub fn shown(&self, a: Action) -> Option<Bind> {
        let [main, second] = self.places(a);
        main.or(second)
    }

    /// What does an action: its places. The pages of the pause menu must always
    /// be reached (this page is behind one of them): without any button of
    /// their own that the controller in use has (`can`) they keep the first of
    /// these that has nothing else to do in menus.
    pub fn working_with(&self, a: Action, can: impl Fn(Bind) -> bool) -> [Option<Bind>; 3] {
        let [main, second] = self.places(a);
        if !matches!(a, Action::PrevPage | Action::NextPage) || [main, second].into_iter().flatten().any(can) {
            return [main, second, None];
        }
        let back = a == Action::PrevPage;
        let all: &[Bind] = match (self.set, back) {
            (Set::Controller, true) => &[Bind::Button(Button::LeftShoulder), LeftTrigger, Bind::Button(Button::X), Bind::Button(Button::LeftStick)],
            (Set::Controller, false) => &[Bind::Button(Button::RightShoulder), RightTrigger, Bind::Button(Button::Y), Bind::Button(Button::Back)],
            (Set::Keyboard, true) => &[Bind::Key(K::Q), Bind::Key(K::PageUp), Bind::Key(K::F2), Bind::Key(K::F4)],
            (Set::Keyboard, false) => &[Bind::Key(K::E), Bind::Key(K::PageDown), Bind::Key(K::F3), Bind::Key(K::F5)],
        };
        let used = |b: Bind| ACTIONS.into_iter().any(|o| o.group() == Group::Menus && self.has(o, b));
        [main, second, all.iter().copied().find(|&b| !used(b))]
    }

    /// The same, with the controller in use.
    pub fn working(&self, a: Action) -> [Option<Bind>; 3] {
        self.working_with(a, |b| actions::reaches(b, a.group()))
    }

    /// The one of them a prompt shows: the first the controller in use has.
    pub fn prompt(&self, a: Action) -> Option<Bind> {
        let all = self.working(a);
        all.into_iter().flatten().find(|&b| actions::reaches(b, a.group())).or(all.into_iter().flatten().next())
    }

    /// The pages' button that isn't one of their own (`working`).
    pub fn stands_in(&self, a: Action) -> Option<Bind> {
        self.working(a)[2]
    }

    pub fn has(&self, a: Action, b: Bind) -> bool {
        self.places(a).contains(&Some(b))
    }

    /// What the action button is in the "Take ...?" and message windows: its
    /// places that aren't one of the menus' own controls (those keep their
    /// job: B is No). None: only A and Enter take.
    pub fn takes(&self) -> impl Iterator<Item = Bind> {
        self.places(Action::Act).into_iter().flatten().filter(|&b| !fixed_in_menus(b))
    }

    /// The same, now: behind Steam's pad R3 is the trackpad's click there.
    pub fn takes_now(&self) -> impl Iterator<Item = Bind> {
        self.takes().filter(|&b| actions::reaches(b, Group::Menus))
    }

    /// What uses the item in the "Take ...?" window: Use's buttons, but not one
    /// that takes there. The same real button counts: on a Switch controller
    /// (`switch`) X and Y are others in play than in menus.
    pub fn uses_now(&self, switch: bool) -> Vec<Bind> {
        let real = |b| match b {
            Bind::Button(b) => Bind::Button(printed(b, Group::Play, switch)),
            b => b,
        };
        let takes: Vec<Bind> = self.takes_now().map(real).collect();
        let all = self.working(Action::Use).into_iter().flatten();
        all.filter(|b| !takes.contains(b) && actions::reaches(*b, Group::Menus)).collect()
    }

    /// Whether `b` can be set for `a`.
    pub fn check(&self, a: Action, b: Bind) -> Result<(), Refused> {
        let keyboard = matches!(b, Bind::Key(_) | Bind::Mouse(_) | WheelUp | WheelDown);
        if keyboard != (self.set == Set::Keyboard) || !a.is_on(self.set) {
            return Err(Refused::WrongDevice);
        }
        match b {
            Bind::Button(Button::Guide | Button::Misc1) => return Err(Refused::System),
            Bind::Button(Button::Start) | Bind::Key(K::Escape) => return Err(Refused::Fixed),
            Bind::Key(k) if system_key(k) => return Err(Refused::System),
            _ => {}
        }
        if a.group() == Group::Menus && fixed_in_menus(b) {
            return Err(Refused::Menus);
        }
        if a.is_held() && matches!(b, WheelUp | WheelDown) {
            return Err(Refused::Wheel);
        }
        Ok(())
    }

    /// Another action has `b`, and can't share it with `a`.
    fn taken(&self, a: Action, b: Bind) -> bool {
        ACTIONS.into_iter().any(|o| a.clashes(o) && self.has(o, b))
    }

    /// `b` is set for `a`, in its main (0) or second (1) place. An action that
    /// had it and can't share it gets the button this place gives up, if it can
    /// take that; else its place is empty. The page's order. `b` in the
    /// action's own other place: the two change places.
    pub fn put(&mut self, a: Action, place: usize, b: Bind) -> Result<Vec<Moved>, Refused> {
        self.check(a, b)?;
        if a.locked(place) {
            return Err(Refused::Fixed);
        }
        let own = &mut self.places[a as usize];
        if own[1 - place] == Some(b) {
            own.swap(0, 1);
            return Ok(Vec::new());
        }
        let old = own[place].replace(b);
        let mut moved = Vec::new();
        for o in ACTIONS.into_iter().filter(|&o| a.clashes(o)) {
            let Some(at) = self.places(o).iter().position(|&p| p == Some(b)) else { continue };
            self.places[o as usize][at] = None;
            let got = old.filter(|&old| self.check(o, old).is_ok() && !self.has(o, old) && !self.taken(o, old));
            self.places[o as usize][at] = got;
            let left = self.shown(o);
            moved.push(Moved { action: o, got, left, lost: left.is_none() });
        }
        Ok(moved)
    }

    /// Empties a place. False: it was empty, or never changes.
    pub fn clear(&mut self, a: Action, place: usize) -> bool {
        !a.locked(place) && self.places[a as usize][place].take().is_some()
    }

    /// The row isn't at its default.
    pub fn changed(&self, row: Row) -> bool {
        match row {
            Row::Stick => self.stick != Stick::default(),
            Row::AimMode => self.aim_mode != AimMode::default(),
            Row::Places(a) => self.places(a) != a.default(self.set),
        }
    }

    /// Puts one row back. Its buttons are taken from the actions that have them
    /// now, as in `put`.
    pub fn reset_row(&mut self, row: Row) -> Vec<Moved> {
        let mut moved: Vec<Moved> = Vec::new();
        match row {
            Row::Stick => self.stick = Stick::default(),
            Row::AimMode => self.aim_mode = AimMode::default(),
            Row::Places(a) => {
                for (place, b) in a.default(self.set).into_iter().enumerate().filter(|p| !a.locked(p.0)) {
                    match b {
                        Some(b) if self.places(a)[place] != Some(b) => moved.extend(self.put(a, place, b).unwrap_or_default()),
                        Some(_) => {}
                        None => {
                            self.clear(a, place);
                        }
                    }
                }
            }
        }
        // (Both places may have taken one from the same action: said once, as it
        // is now.)
        let mut each: Vec<Moved> = Vec::new();
        for m in moved {
            match each.iter_mut().find(|e| e.action == m.action) {
                Some(e) => e.got = m.got.or(e.got),
                None => each.push(m),
            }
        }
        for m in &mut each {
            m.got = m.got.filter(|&b| self.has(m.action, b));
            m.left = self.shown(m.action);
            m.lost = m.left.is_none();
        }
        each
    }

    /// Puts the whole set back, its choices included.
    pub fn reset(&mut self) {
        *self = Table::new(self.set);
    }

    pub fn is_default(&self) -> bool {
        *self == Table::new(self.set)
    }

    // ---- The file.

    fn section(set: Set) -> &'static str {
        match set {
            Set::Controller => "controller",
            Set::Keyboard => "keyboard",
        }
    }

    /// The set as `v` has it. What it says wins over a default, and between two
    /// in it the first one of the page; the other's place is empty.
    fn from_json(set: Set, v: Option<&Value>) -> Table {
        let mut t = Table::new(set);
        let Some(v) = v.and_then(Value::as_object) else { return t };
        if set == Set::Controller && v.get("move").and_then(Value::as_str) == Some("right_stick") {
            t.stick = Stick::Right;
        }
        if v.get("aim_mode").and_then(Value::as_str) == Some("toggle") {
            t.aim_mode = AimMode::Toggle;
        }
        let given = ACTIONS.map(|a| v.get(a.name()).filter(|_| a.is_on(set)).and_then(|v| t.read(a, v)));
        t.places = [[None; 2]; ACTIONS.len()];
        for from_file in [true, false] {
            for a in ACTIONS.into_iter().filter(|&a| given[a as usize].is_some() == from_file) {
                for (place, b) in given[a as usize].unwrap_or(a.default(set)).into_iter().enumerate() {
                    if b.is_some_and(|b| !t.has(a, b) && !t.taken(a, b)) {
                        t.places[a as usize][place] = b;
                    }
                }
            }
        }
        t
    }

    /// An action's places in the file. None: not something this version takes.
    fn read(&self, a: Action, v: &Value) -> Option<[Option<Bind>; 2]> {
        let list = v.as_array().filter(|l| (1..=2).contains(&l.len()))?;
        let mut places = [None; 2];
        for (place, v) in list.iter().enumerate().filter(|p| !a.locked(p.0)) {
            if !v.is_null() {
                let b = Bind::from_name(self.set, v.as_str()?)?;
                self.check(a, b).ok()?;
                places[place] = Some(b);
            }
        }
        if a.locked(1) {
            places[1] = a.default(self.set)[1];
        }
        Some(places)
    }

    /// Writes what isn't the default into `out`, and takes out what is. What
    /// another version wrote stays: names this one doesn't know, and values it
    /// can't read while that row is at its default.
    fn to_json(&self, out: &mut Map<String, Value>) {
        let mut keep = |name: &str, value: Option<Value>, known: &dyn Fn(&Value) -> bool| match value {
            Some(v) => {
                out.insert(name.into(), v);
            }
            None if out.get(name).is_some_and(known) => {
                out.remove(name);
            }
            None => {}
        };
        if self.set == Set::Controller {
            let v = (self.stick == Stick::Right).then(|| "right_stick".into());
            keep("move", v, &|v| matches!(v.as_str(), Some("left_stick" | "right_stick")));
        }
        let v = (self.aim_mode == AimMode::Toggle).then(|| "toggle".into());
        keep("aim_mode", v, &|v| matches!(v.as_str(), Some("hold" | "toggle")));
        for a in ACTIONS.into_iter().filter(|a| a.is_on(self.set)) {
            let v = self.changed(Row::Places(a)).then(|| {
                let own = self.places(a).into_iter().enumerate().filter(|p| !a.locked(p.0));
                Value::Array(own.map(|p| p.1.map_or(Value::Null, |b| b.name().into())).collect())
            });
            keep(a.name(), v, &|v| self.read(a, v).is_some());
        }
    }
}

const BUTTONS: [(Button, &str); 21] = [
    (Button::A, "a"),
    (Button::B, "b"),
    (Button::X, "x"),
    (Button::Y, "y"),
    (Button::Back, "back"),
    (Button::Guide, "guide"),
    (Button::Start, "start"),
    (Button::LeftStick, "left_stick"),
    (Button::RightStick, "right_stick"),
    (Button::LeftShoulder, "left_shoulder"),
    (Button::RightShoulder, "right_shoulder"),
    (Button::DPadUp, "dp_up"),
    (Button::DPadDown, "dp_down"),
    (Button::DPadLeft, "dp_left"),
    (Button::DPadRight, "dp_right"),
    (Button::Misc1, "misc1"),
    (Button::Paddle1, "paddle1"),
    (Button::Paddle2, "paddle2"),
    (Button::Paddle3, "paddle3"),
    (Button::Paddle4, "paddle4"),
    (Button::Touchpad, "touchpad"),
];

const OTHERS: [(Bind, &str); 6] = [
    (LeftTrigger, "left_trigger"),
    (RightTrigger, "right_trigger"),
    (OtherStick(Dir::Up), "other_stick_up"),
    (OtherStick(Dir::Down), "other_stick_down"),
    (OtherStick(Dir::Left), "other_stick_left"),
    (OtherStick(Dir::Right), "other_stick_right"),
];

const MOUSE: [(Bind, &str); 7] = [
    (Bind::Mouse(Mouse::Left), "MouseLeft"),
    (Bind::Mouse(Mouse::Right), "MouseRight"),
    (Bind::Mouse(Mouse::Middle), "MouseMiddle"),
    (Bind::Mouse(Mouse::Side1), "MouseSide1"),
    (Bind::Mouse(Mouse::Side2), "MouseSide2"),
    (WheelUp, "WheelUp"),
    (WheelDown, "WheelDown"),
];

impl Bind {
    /// Its name in the file: a controller's as `--key=..:Pad:` has them, with
    /// "_" between the words; a key's is SDL's name of the place on the
    /// keyboard, not of the letter printed there.
    pub fn name(self) -> &'static str {
        let of = |list: &[(Bind, &'static str)]| list.iter().find(|e| e.0 == self).map(|e| e.1);
        match self {
            Bind::Button(b) => BUTTONS.iter().find(|e| e.0 == b).map_or("", |e| e.1),
            Bind::Key(k) => k.name(),
            _ => of(&OTHERS).or_else(|| of(&MOUSE)).unwrap_or(""),
        }
    }

    pub fn from_name(set: Set, name: &str) -> Option<Bind> {
        let of = |list: &[(Bind, &str)], same: &dyn Fn(&str) -> bool| list.iter().find(|e| same(e.1)).map(|e| e.0);
        match set {
            Set::Controller => {
                // (Also without the "_", as `--key` has them.)
                let plain = |s: &str| s.to_ascii_lowercase().replace('_', "").replace("dpad", "dp");
                let same = |n: &str| plain(n) == plain(name);
                BUTTONS.iter().find(|e| same(e.1)).map(|e| Bind::Button(e.0)).or_else(|| of(&OTHERS, &same))
            }
            Set::Keyboard => of(&MOUSE, &|n| n.eq_ignore_ascii_case(name)).or_else(|| key_named(name).map(Bind::Key)),
        }
    }
}

/// Both sets.
#[derive(Clone, PartialEq, Debug)]
pub struct Bindings {
    pub controller: Table,
    pub keyboard: Table,
}

impl Default for Bindings {
    fn default() -> Bindings {
        Bindings { controller: Table::new(Set::Controller), keyboard: Table::new(Set::Keyboard) }
    }
}

impl Bindings {
    pub fn of(&self, set: Set) -> &Table {
        match set {
            Set::Controller => &self.controller,
            Set::Keyboard => &self.keyboard,
        }
    }

    pub fn of_mut(&mut self, set: Set) -> &mut Table {
        match set {
            Set::Controller => &mut self.controller,
            Set::Keyboard => &mut self.keyboard,
        }
    }

    /// From the file's "controls".
    fn from_json(v: Option<&Value>) -> Bindings {
        let part = |set| Table::from_json(set, v.and_then(|v| v.get(Table::section(set))));
        Bindings { controller: part(Set::Controller), keyboard: part(Set::Keyboard) }
    }

    /// The file's "controls", from what it is now (`old`). None: nothing to
    /// write.
    fn to_json(&self, old: Option<Value>) -> Option<Value> {
        let mut out = match old {
            Some(Value::Object(m)) => m,
            // (Of another kind: another version's, until there is something of ours.)
            Some(v) if *self == Bindings::default() => return Some(v),
            _ => Map::new(),
        };
        for set in SETS {
            let name = Table::section(set);
            let mut part = match out.remove(name) {
                Some(Value::Object(m)) => m,
                Some(v) if self.of(set).is_default() => {
                    out.insert(name.into(), v);
                    continue;
                }
                _ => Map::new(),
            };
            self.of(set).to_json(&mut part);
            if !part.is_empty() {
                out.insert(name.into(), part.into());
            }
        }
        (!out.is_empty()).then(|| out.into())
    }

    /// RE4_BIND over `self`, as if the file had it.
    fn with_test(&self, text: &str) -> Bindings {
        let mut v = self.to_json(None).unwrap_or_else(|| Map::new().into());
        for e in text.split(';').map(str::trim).filter(|e| !e.is_empty()) {
            let parts = e.split_once('=').and_then(|(name, to)| Some((name.trim().split_once('.')?, to.trim())));
            let set = parts.and_then(|p| SETS.into_iter().find(|&s| Table::section(s) == p.0 .0));
            let (Some(((_, name), to)), Some(set)) = (parts, set) else {
                println!("RE4_BIND: {e:?} isn't controller.<action>=<button> or keyboard.<action>=<key>");
                continue;
            };
            let value = if matches!(name, "move" | "aim_mode") {
                Value::from(to)
            } else {
                Value::Array(to.split(',').map(|b| if b.trim() == "-" { Value::Null } else { b.trim().into() }).collect())
            };
            let known = ACTIONS.into_iter().find(|a| a.name() == name && a.is_on(set));
            if !matches!(value, Value::String(_)) && known.is_none_or(|a| self.of(set).read(a, &value).is_none()) {
                println!("RE4_BIND: {e:?} can't be set");
                continue;
            }
            v[Table::section(set)][name] = value;
        }
        Bindings::from_json(Some(&v))
    }
}

// ---- The ones in use.

static NOW: RwLock<Option<Arc<Bindings>>> = RwLock::new(None);

/// The file's name for them.
const FILE_KEY: &str = "controls";

/// At start, after `settings::start`.
pub fn start() {
    let mut b = Bindings::from_json(settings::other(FILE_KEY).as_ref());
    if let Ok(text) = std::env::var("RE4_BIND") {
        b = b.with_test(&text);
    }
    if b != Bindings::default() {
        println!("controls: {}", b.to_json(None).unwrap_or_default());
    }
    *NOW.write().unwrap() = Some(Arc::new(b));
}

pub fn now() -> Arc<Bindings> {
    if let Some(b) = NOW.read().unwrap().as_ref() {
        return b.clone();
    }
    NOW.write().unwrap().get_or_insert_with(Default::default).clone()
}

/// Changes them: counts at once, and the file gets it a second later or when
/// the page closes (`settings::write_now`). `t`: the time.
pub fn change<T>(t: f64, f: impl FnOnce(&mut Bindings) -> T) -> T {
    let was = now();
    let mut b = (*was).clone();
    let out = f(&mut b);
    if b != *was {
        settings::set_other(FILE_KEY, b.to_json(settings::other(FILE_KEY)), t);
        *NOW.write().unwrap() = Some(Arc::new(b));
    }
    out
}

/// RE4_BIND_AT=F:...: RE4_BIND's changes at presented frame F.
pub fn test_change(frame: u64, t: f64) {
    static AT: std::sync::Mutex<Option<Option<(u64, String)>>> = std::sync::Mutex::new(None);
    let mut at = AT.lock().unwrap();
    let due = at.get_or_insert_with(|| {
        let v = std::env::var("RE4_BIND_AT").ok()?;
        let (f, text) = v.split_once(':')?;
        Some((f.parse().ok()?, text.to_string()))
    });
    if let Some((_, text)) = due.take_if(|d| frame >= d.0) {
        change(t, |b| *b = b.with_test(&text));
        println!("test: controls {}, frame {frame}", now().to_json(None).unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use Set::{Controller, Keyboard};

    const LB: Bind = Bind::Button(Button::LeftShoulder);
    const X: Bind = Bind::Button(Button::X);
    const B: Bind = Bind::Button(Button::B);
    const UP: Bind = Bind::Button(Button::DPadUp);

    #[test]
    fn use_in_the_take_window() {
        let (mut k, mut c) = (Table::new(Keyboard), Table::new(Controller));
        assert_eq!((k.uses_now(false), c.uses_now(false)), (vec![Bind::Key(K::_1)], vec![RightTrigger]));
        // The same key for both: it takes; Use has its other one, or none.
        let g = Bind::Key(K::G);
        k.put(Action::Act, 0, g).unwrap();
        k.put(Action::Use, 0, g).unwrap();
        assert!(k.takes_now().any(|b| b == g) && k.uses_now(false).is_empty());
        k.put(Action::Use, 1, WheelUp).unwrap();
        assert_eq!(k.uses_now(false), [WheelUp]);
        // Action on the left face button (X in play) is Y on a Switch's.
        c.put(Action::Act, 0, X).unwrap();
        c.put(Action::Use, 0, Bind::Button(Button::Y)).unwrap();
        assert_eq!(c.uses_now(false), [Bind::Button(Button::Y)]);
        assert!(c.uses_now(true).is_empty());
    }

    /// No two actions have a button they can't share, no refused button is
    /// set, and the fixed ones are there.
    fn sound(t: &Table) {
        for a in ACTIONS.into_iter().filter(|a| a.is_on(t.set)) {
            for (place, b) in t.places(a).into_iter().enumerate() {
                let Some(b) = b else { continue };
                assert!(!t.taken(a, b), "{a:?} {b:?} clashes: {t:?}");
                assert!(a.locked(place) || t.check(a, b).is_ok(), "{a:?} has {b:?}");
            }
            let [x, y] = t.places(a);
            assert!(x.is_none() || x != y, "{a:?} twice {x:?}");
        }
        assert_eq!(t.places(Action::Menu)[1], Action::Menu.default(t.set)[1]);
        assert!(t.set == Keyboard || t.places(Action::DodgeHold) == [None; 2]);
    }

    /// Everything that can be pressed.
    fn all(set: Set) -> Vec<Bind> {
        match set {
            Controller => BUTTONS.iter().map(|e| Bind::Button(e.0)).chain(OTHERS.iter().map(|e| e.0)).collect(),
            Keyboard => (0..400).filter_map(K::from_i32).map(Bind::Key).chain(MOUSE.iter().map(|e| e.0)).collect(),
        }
    }

    #[test]
    fn r3_in_menus_on_a_deck() {
        let r3 = Bind::Button(Button::RightStick);
        assert_eq!((refused_on_deck(Action::Help, r3), refused_on_deck(Action::Knife, r3)), (Some(Refused::Menus), None));
        assert_eq!(refused_on_deck(Action::Help, Bind::Button(Button::LeftStick)), None);
        // The left trackpad's press, in both groups; the file (a PS5's) keeps it.
        let pad = Bind::Button(Button::Touchpad);
        assert_eq!([Action::Help, Action::Knife].map(|a| refused_on_deck(a, pad)), [Some(Refused::System); 2]);
        assert_eq!([Action::Help, Action::Knife].map(|a| Table::new(Controller).check(a, pad)), [Ok(()); 2]);
    }

    #[test]
    fn defaults_are_sound() {
        for (i, a) in ACTIONS.into_iter().enumerate() {
            assert_eq!(a as usize, i);
        }
        for set in SETS {
            sound(&Table::new(set));
            assert!(Table::new(set).is_default());
        }
        assert_eq!((rows(Controller).len(), rows(Keyboard).len()), (23, 27));
        assert_eq!(rows(Controller)[..3], [Row::Stick, Row::Places(Action::Aim), Row::AimMode]);
        assert_eq!(rows(Keyboard)[4..6], [Row::Places(Action::Aim), Row::AimMode]);
    }

    #[test]
    fn a_used_button_swaps() {
        let mut t = Table::new(Controller);
        assert_eq!(t.put(Action::Reload, 0, LB), Ok(vec![Moved { action: Action::Knife, got: Some(X), left: Some(X), lost: false }]));
        assert_eq!((t.shown(Action::Reload), t.shown(Action::Knife)), (Some(LB), Some(X)));
        // LB is still Previous page's in menus, X Combine's.
        assert_eq!((t.shown(Action::PrevPage), t.shown(Action::Combine)), (Some(LB), Some(X)));
        // Into an empty place: the other action's is empty then.
        assert_eq!(t.put(Action::Ashley, 1, X), Ok(vec![Moved { action: Action::Knife, got: None, left: None, lost: true }]));
        assert_eq!(t.shown(Action::Knife), None);
        // The same action's other place.
        let rb = Bind::Button(Button::RightShoulder);
        assert_eq!(t.put(Action::Ashley, 0, X), Ok(vec![]));
        assert_eq!(t.places(Action::Ashley), [Some(X), Some(rb)]);
        // Itself again.
        assert_eq!(t.put(Action::Ashley, 0, X), Ok(vec![]));
        sound(&t);
        // Back: the row takes its button again, in both directions.
        assert_eq!(t.reset_row(Row::Places(Action::Reload)), vec![Moved { action: Action::Ashley, got: Some(LB), left: Some(LB), lost: false }]);
        assert_eq!(t.reset_row(Row::Places(Action::Ashley)), vec![]);
        assert_eq!(t.reset_row(Row::Places(Action::Knife)), vec![]);
        assert!(t.is_default());
    }

    #[test]
    fn the_wheel_and_other_buttons_that_cant_go_back() {
        let mut t = Table::new(Keyboard);
        // Aim can't take the wheel.
        let right = Bind::Mouse(Mouse::Right);
        assert_eq!(t.put(Action::ZoomIn, 0, right), Ok(vec![Moved { action: Action::Aim, got: None, left: None, lost: true }]));
        // It has a second one: not lost.
        assert_eq!(t.put(Action::ZoomOut, 0, Bind::Key(K::Space)), Ok(vec![Moved { action: Action::Fire, got: None, left: Some(Bind::Mouse(Mouse::Left)), lost: false }]));
        sound(&t);
        t.reset();
        assert!(t.is_default());
    }

    #[test]
    fn only_a_zoom_shares() {
        let mut t = Table::new(Controller);
        assert_eq!(t.put(Action::ZoomIn, 0, UP), Ok(vec![]));
        assert!(t.has(Action::ZoomIn, UP) && t.has(Action::StepForward, UP));
        // Both lose it to a third: the first of the page, then the next.
        let moved = t.put(Action::Reload, 0, UP).unwrap();
        assert_eq!(moved, [Action::StepForward, Action::ZoomIn].map(|action| Moved { action, got: Some(X), left: Some(X), lost: false }));
        sound(&t);
        // The button given up is still another's: nobody gets it.
        let mut t = Table::new(Controller);
        t.put(Action::ZoomIn, 0, UP).unwrap();
        assert_eq!(t.put(Action::ZoomIn, 0, X), Ok(vec![Moved { action: Action::Reload, got: None, left: None, lost: true }]));
        sound(&t);
        // The two zooms don't share, nor two dodges.
        assert!(Action::ZoomIn.clashes(Action::ZoomOut) && Action::DodgeLeft.clashes(Action::DodgeRight));
        assert!(!Action::MapIn.clashes(Action::Use) && Action::MapIn.clashes(Action::PrevPage) && !Action::MapIn.clashes(Action::Fire));
    }

    #[test]
    fn refused() {
        let (pad, kbm) = (Table::new(Controller), Table::new(Keyboard));
        let key = |k| Bind::Key(k);
        for (t, a, b, why) in [
            (&pad, Action::Knife, Bind::Button(Button::Guide), Refused::System),
            (&pad, Action::Help, Bind::Button(Button::Misc1), Refused::System),
            (&pad, Action::Knife, Bind::Button(Button::Start), Refused::Fixed),
            (&pad, Action::Knife, key(K::G), Refused::WrongDevice),
            (&pad, Action::MoveLeft, X, Refused::WrongDevice),
            (&pad, Action::Help, UP, Refused::Menus),
            (&pad, Action::Help, OtherStick(Dir::Left), Refused::Menus),
            (&pad, Action::NextPage, B, Refused::Menus),
            (&kbm, Action::Knife, key(K::LAlt), Refused::System),
            (&kbm, Action::Knife, key(K::VolumeUp), Refused::System),
            (&kbm, Action::Knife, key(K::CapsLock), Refused::System),
            (&kbm, Action::Knife, key(K::Escape), Refused::Fixed),
            (&kbm, Action::Use, key(K::W), Refused::Menus),
            (&kbm, Action::Use, Bind::Mouse(Mouse::Left), Refused::Menus),
            (&kbm, Action::Aim, WheelUp, Refused::Wheel),
            (&kbm, Action::Fire, WheelDown, Refused::Wheel),
            (&kbm, Action::DodgeHold, WheelDown, Refused::Wheel),
            (&kbm, Action::MoveBack, WheelDown, Refused::Wheel),
        ] {
            assert_eq!(t.check(a, b), Err(why), "{a:?} {b:?}");
            assert_eq!(t.clone().put(a, 0, b), Err(why));
        }
        for (t, a, b) in [
            (&pad, Action::Knife, B),
            (&pad, Action::Knife, Bind::Button(Button::Touchpad)),
            (&pad, Action::Fire, OtherStick(Dir::Left)),
            (&kbm, Action::Knife, WheelUp),
            (&kbm, Action::Knife, key(K::W)),
            (&kbm, Action::Aim, key(K::LCtrl)),
            (&kbm, Action::Use, Bind::Mouse(Mouse::Side1)),
        ] {
            assert_eq!(t.check(a, b), Ok(()), "{a:?} {b:?}");
        }
        // The menu's Start stays.
        let mut t = Table::new(Controller);
        assert_eq!(t.put(Action::Menu, 1, B), Err(Refused::Fixed));
        assert!(!t.clear(Action::Menu, 1) && t.clear(Action::Menu, 0) && !t.clear(Action::Menu, 0));
        assert_eq!(t.shown(Action::Menu), Some(Bind::Button(Button::Start)));
    }

    #[test]
    fn action_in_message_windows() {
        let mut t = Table::new(Controller);
        assert_eq!(t.takes().count(), 0); // (A takes anyway.)
        // The pages keep one, and not one that is used.
        for p in 0..2 {
            t.clear(Action::PrevPage, p);
        }
        assert_eq!(t.working(Action::PrevPage), [None, None, Some(LB)]);
        t.put(Action::Help, 0, LB).unwrap();
        assert_eq!((t.working(Action::PrevPage), t.shown(Action::PrevPage)), ([None, None, Some(Bind::Button(Button::LeftStick))], None));
        t.put(Action::Act, 0, B).unwrap();
        t.put(Action::Act, 1, LB).unwrap();
        assert_eq!(t.takes().collect::<Vec<_>>(), [LB]);
        assert_eq!(Table::new(Keyboard).takes().collect::<Vec<_>>(), [Bind::Key(K::E)]);
    }

    /// Pages on buttons only some controllers have: on the others the first
    /// free one does it too, on a controller with them it doesn't.
    #[test]
    fn pages_on_buttons_not_every_controller_has() {
        let (paddle, pad) = (Bind::Button(Button::Paddle2), Bind::Button(Button::Touchpad));
        let mut t = Table::new(Controller);
        t.put(Action::PrevPage, 0, paddle).unwrap();
        t.put(Action::PrevPage, 1, pad).unwrap();
        let none = |b| b != paddle && b != pad;
        assert_eq!(t.working_with(Action::PrevPage, none), [Some(paddle), Some(pad), Some(LB)]);
        assert_eq!(t.working_with(Action::PrevPage, |b| b != paddle), [Some(paddle), Some(pad), None]);
        // (No forced controller: an Xbox pad without paddles.)
        assert_eq!((t.prompt(Action::PrevPage), t.stands_in(Action::PrevPage)), (Some(LB), Some(LB)));
        t.put(Action::PrevPage, 1, Bind::Button(Button::LeftStick)).unwrap();
        assert_eq!((t.prompt(Action::PrevPage), t.stands_in(Action::PrevPage)), (Some(Bind::Button(Button::LeftStick)), None));
        // Any other action keeps to its own, and shows them.
        t.put(Action::Reload, 0, paddle).unwrap();
        t.clear(Action::Reload, 1);
        assert_eq!((t.working(Action::Reload), t.prompt(Action::Reload)), ([Some(paddle), None, None], Some(paddle)));
    }

    #[test]
    fn switch_letters() {
        use Button::{A, X, Y};
        assert_eq!([X, Y, A].map(|b| printed(b, Group::Play, true)), [Y, X, A]);
        assert_eq!([X, Y, A].map(|b| printed(b, Group::Menus, true)), [X, Y, A]);
        assert_eq!([X, Y, A].map(|b| printed(b, Group::Play, false)), [X, Y, A]);
    }

    #[test]
    fn names_go_both_ways() {
        for set in SETS {
            for b in all(set) {
                // (A key without a name of its own can't be set.)
                let refused = matches!(b, Bind::Key(k) if system_key(k));
                assert!(refused || Bind::from_name(set, b.name()) == Some(b), "{b:?} {:?}", b.name());
            }
        }
        // The key beside the left Shift on European keyboards, and the usual ones.
        for k in [K::NonUsBackslash, K::Semicolon, K::Comma, K::Kp5, K::KpEnter, K::RCtrl, K::Grave, K::Minus] {
            assert!(!system_key(k), "{k:?} {:?}", k.name());
        }
        for name in ["leftshoulder", "left_shoulder", "LEFT_SHOULDER"] {
            assert_eq!(Bind::from_name(Controller, name), Some(LB));
        }
        for name in ["dpup", "dp_up", "dpad_up"] {
            assert_eq!(Bind::from_name(Controller, name), Some(UP));
        }
    }

    /// A small generator: the same changes at every run.
    fn dice(seed: &mut u64) -> usize {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed >> 16) as usize
    }

    #[test]
    fn random_changes_never_clash() {
        let mut seed = 0x1234_5678_9abc_def1;
        for set in SETS {
            let (binds, rows) = (all(set), rows(set));
            let mut b = Bindings::default();
            for i in 0..60_000 {
                let t = b.of_mut(set);
                let a = ACTIONS[dice(&mut seed) % ACTIONS.len()];
                let place = dice(&mut seed) % 2;
                match dice(&mut seed) % 12 {
                    0 => {
                        t.clear(a, place);
                    }
                    1 => {
                        let row = rows[dice(&mut seed) % rows.len()];
                        let was = t.clone();
                        let moved = t.reset_row(row);
                        assert!(!t.changed(row), "{row:?}");
                        // Every other action that has something else now is told, once.
                        for o in ACTIONS.into_iter().filter(|&o| row != Row::Places(o)) {
                            let told: Vec<_> = moved.iter().filter(|m| m.action == o).collect();
                            assert_eq!(told.len(), (t.places(o) != was.places(o)) as usize, "{row:?} {o:?}");
                            assert!(told.iter().all(|m| m.left == t.shown(o) && m.lost == m.left.is_none() && m.got.is_none_or(|b| t.has(o, b))));
                        }
                    }
                    2 => t.choose_aim_mode([AimMode::Hold, AimMode::Toggle][place]),
                    3 => t.choose_stick([Stick::Left, Stick::Right][place]),
                    4 if i % 500 == 0 => t.reset(),
                    _ => {
                        let new = binds[dice(&mut seed) % binds.len()];
                        let was = t.clone();
                        match t.put(a, place, new) {
                            Ok(moved) => {
                                assert_eq!(t.places(a)[place], Some(new));
                                for m in &moved {
                                    assert!(!t.has(m.action, new) && m.lost == t.shown(m.action).is_none());
                                    assert!(m.got.is_none_or(|g| was.places(a)[place] == Some(g) && t.has(m.action, g)));
                                }
                                // Nobody else changed.
                                for o in ACTIONS.into_iter().filter(|&o| o != a && !moved.iter().any(|m| m.action == o)) {
                                    assert_eq!(t.places(o), was.places(o));
                                }
                            }
                            Err(_) => assert_eq!(*t, was),
                        }
                    }
                }
                sound(t);
                if i % 20 == 0 {
                    // Saved and read again.
                    let v = b.to_json(None);
                    assert_eq!(Bindings::from_json(v.as_ref()), b, "{v:?}");
                    assert_eq!(b.to_json(v.clone()), v);
                }
            }
        }
    }

    fn read(v: Value) -> Bindings {
        let b = Bindings::from_json(Some(&v));
        sound(&b.controller);
        sound(&b.keyboard);
        b
    }

    #[test]
    fn the_file_as_in_the_design() {
        let v = json!({
            "controller": { "move": "right_stick", "aim_mode": "toggle", "reload": ["left_shoulder", null], "knife": ["x", null] },
            "keyboard": { "reload": ["G", "MouseMiddle"] }
        });
        let b = read(v.clone());
        assert_eq!((b.controller.stick(), b.controller.aim_mode(), b.keyboard.aim_mode()), (Stick::Right, AimMode::Toggle, AimMode::Hold));
        assert_eq!((b.controller.shown(Action::Reload), b.controller.shown(Action::Knife)), (Some(LB), Some(X)));
        assert_eq!(b.keyboard.places(Action::Reload), [Some(Bind::Key(K::G)), Some(Bind::Mouse(Mouse::Middle))]);
        assert_eq!(b.to_json(None), Some(v));
        assert_eq!(Bindings::default().to_json(None), None);
    }

    #[test]
    fn damaged_and_newer_files() {
        let d = Bindings::default();
        for v in [json!(7), json!([]), json!({}), json!({ "controller": 3, "keyboard": "x" }), json!({ "controller": { "reload": "x" } })] {
            assert_eq!(read(v), d);
        }
        // A name SDL has and its Rust side doesn't: it stopped the program.
        assert_eq!(read(json!({ "keyboard": { "reload": ["Front", null], "knife": ["", "\0"] } })), d);
        assert_eq!((key_named("Front"), key_named("R")), (None, Some(K::R)));
        // One bad action is its default, the others count.
        let v = json!({
            "controller": { "reload": ["nothing", null], "knife": ["guide", null], "fire": [1], "aim": [], "ashley": ["b"], "aim_mode": "sometimes", "move": 4 },
            "keyboard": { "aim": ["WheelUp", null], "help": ["W"], "use": ["G", null, "H"] }
        });
        let mut want = d.clone();
        want.controller.put(Action::Ashley, 0, B).unwrap();
        assert_eq!(read(v), want);
        // The file's own wins over a default; the first of two in it.
        let b = read(json!({ "controller": { "reload": ["left_shoulder", null], "ashley": ["left_shoulder", "y"] } }));
        let t = &b.controller;
        assert_eq!((t.places(Action::Reload), t.places(Action::Ashley)), ([Some(LB), None], [None, Some(Bind::Button(Button::Y))]));
        assert_eq!((t.shown(Action::Knife), t.places(Action::Menu)), (None, [None, Some(Bind::Button(Button::Start))]));
        // The same button twice for one action.
        assert_eq!(read(json!({ "keyboard": { "reload": ["G", "G"] } })).keyboard.places(Action::Reload), [Some(Bind::Key(K::G)), None]);
    }

    #[test]
    fn what_others_wrote_stays() {
        let old = json!({
            "deck": { "reload": ["l4", null] }, "note": 1,
            "controller": { "crouch": ["b", null], "help": ["gyro", null], "knife": ["x", null], "reload": ["left_shoulder", null], "aim_mode": "hold" }
        });
        let mut b = read(old.clone());
        b.controller.reset_row(Row::Places(Action::Knife));
        b.keyboard.choose_aim_mode(AimMode::Toggle);
        let new = b.to_json(Some(old));
        assert_eq!(new, Some(json!({
            "deck": { "reload": ["l4", null] }, "note": 1,
            "controller": { "crouch": ["b", null], "help": ["gyro", null] },
            "keyboard": { "aim_mode": "toggle" }
        })));
        // Of another kind: kept until there is something to write.
        assert_eq!(Bindings::default().to_json(Some(json!([1]))), Some(json!([1])));
        assert_eq!(Bindings::default().to_json(Some(json!({ "keyboard": 5 }))), Some(json!({ "keyboard": 5 })));
    }

    #[test]
    fn test_switch() {
        let b = Bindings::default().with_test("controller.reload=b; keyboard.reload=G,MouseMiddle;controller.aim_mode=toggle;controller.move=right_stick;junk;controller.x=y;keyboard.knife=-");
        assert_eq!(b.controller.places(Action::Reload), [Some(B), None]);
        assert_eq!(b.keyboard.places(Action::Reload), [Some(Bind::Key(K::G)), Some(Bind::Mouse(Mouse::Middle))]);
        assert_eq!((b.controller.aim_mode(), b.controller.stick(), b.keyboard.shown(Action::Knife)), (AimMode::Toggle, Stick::Right, None));
        assert_eq!(Bindings::default().with_test(""), Bindings::default());
    }
}

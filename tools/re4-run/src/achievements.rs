//! The port's achievements (docs/ACHIEVEMENTS.md), read from the game's own
//! save. RE4 iOS has none of its own.
//!
//! The game writes `Documents/save6.dat` in `Bio4_UserData::Save(mask)`
//! (0x24340): story and Leon-mission results (mask 0x22), Coin Shoot results
//! (0x10) and every mission start (0x20, which is when shop upgrades reach the
//! disk). The runner hooks that function's entry and reads the file at the
//! next presented frame (the write is synchronous, inside Save), and once at
//! start (covers imported saves and progress made before this feature).
//!
//! Unlocks go to `Documents/achievements.json`, next to the save:
//! `{"format": 1, "unlocked": {"id": unix time}, "progress": {...},
//! "notified": ["id"]}`. "notified" (optional) is what the notice on screen
//! (achievements_ui.rs) has shown; without it, as v1.0.0 wrote the file,
//! everything unlocked counts as shown. The file is written atomically (temp file + rename) and unlocks are only ever
//! added: an older save, a sold weapon or the game's "delete data" removes
//! nothing. `--import-save` carries it over (import.rs).
//!
//! save6.dat (1.04.10, plain little-endian, sections at fixed offsets; mapped
//! from `Bio4_UserData::Save` and its `_save*` writers):
//! - 0x00 u32 version (8); 0x7f five u32 Coin Shoot top scores, best first.
//! - 0xf4 + 8*ch (ch 0-29, 1-22 used): cleared, next-play, next-buy, then the
//!   rank on difficulty 0..4 (0xff none, 0-4 = D..S).
//! - 0x1e4 + d: chapters 1-22 with a rank on difficulty d or higher (the game
//!   recomputes it after every story result).
//! - 0x1f0 + 21*m (m 0-49, 1-44 used): cleared, then five u32 high scores,
//!   one per difficulty.
//! - 0x646: the story attache case (`Bio4_AttacheCase::Save` 0x103e4): u8, u8,
//!   u16 item count, then per item a u16 id and 15 i16 attributes if it is a
//!   weapon (ids 0-15 and 1000-1003, item type 0), else one i16. A weapon's
//!   attribute k+1 is the level of upgrade type k (`GetLevel` 0x252e0).
//!
//! Difficulties are 0 Beginner, 1 Normal, 2 Professional, 3 Hell, 4 Extreme.
//! Beginner counts for nothing.
//!
//! RE4_ACHLOG=1 prints every read of the save (start, after each Save).
//! RE4_ACH_TEST=F:id[,id...] (tests): at presented frame F the notices of these
//! ids are asked for as if just unlocked; `start:id,...` as if found at start.
//! The unlock file isn't touched.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// `Bio4_UserData::Save(long mask)`.
pub const SAVE: u32 = 0x24340;

/// The save file and the unlock file, in the home's Documents folder.
pub const SAVE_FILE: &str = "save6.dat";
pub const UNLOCK_FILE: &str = "achievements.json";

/// (id, name, description), as in docs/ACHIEVEMENTS.md.
pub const LIST: [(&str, &str, &str); 15] = [
    ("difficulty_normal", "Normal Cleared", "Clear chapters 1-22 on Normal or higher"),
    ("difficulty_professional", "Professional Cleared", "Clear chapters 1-22 on Professional or higher"),
    ("difficulty_hell", "Hell Cleared", "Clear chapters 1-22 on Hell or higher"),
    ("difficulty_extreme", "Extreme Cleared", "Clear chapters 1-22 on Extreme"),
    ("max_handgun", "Handgun Maxed", "Upgrade every stat of the Handgun to the max"),
    ("max_magnum", "Magnum Maxed", "Upgrade every stat of the Magnum to the max"),
    ("max_shotgun", "Shotgun Maxed", "Upgrade every stat of the Shotgun to the max"),
    ("max_rifle", "Rifle Maxed", "Upgrade every stat of the Rifle to the max"),
    ("max_tmp", "TMP Maxed", "Upgrade every stat of the TMP to the max"),
    ("max_mine_thrower", "Mine Thrower Maxed", "Upgrade every stat of the Mine Thrower to the max"),
    ("max_pm_rifle", "P.M. Rifle Maxed", "Upgrade every stat of the P.M. Rifle to the max"),
    ("attache_case_xl", "Room for Everything", "Buy the XL attache case"),
    ("story_complete", "Story Complete", "Clear chapters 1-22 on one difficulty, Normal or higher"),
    ("mercenary_for_hire", "Mercenary for Hire", "Clear all 44 Mercenaries missions on Normal or higher"),
    ("coin_shoot_complete", "Coin Shoot Champion", "Take first place in Coin Shoot"),
];

/// Upgrade types (`GetLevel(k)`): 0 Firepower, 1 Range, 2 Long Distance,
/// 3 Capacity, 4 Size, 5 Rapid Fire, 6 Reload, 7 Piercing, 8 Firing Speed,
/// 9 Scope, 10 Critical, 11 Infinite Ammo, 12 Explosion Radius.
/// Max level per type = the highest level in the weapon's tuneup rows
/// (`GetMaxLevel` 0x25508, the shop's rule); 0 = the weapon has no such
/// upgrade. (achievement id, item id, max level of types 0..12)
const WEAPONS: [(&str, u16, [i16; 13]); 7] = [
    ("max_handgun", 4, [5, 0, 0, 6, 1, 2, 2, 3, 0, 0, 3, 0, 0]),
    ("max_magnum", 5, [6, 0, 0, 5, 2, 0, 3, 2, 0, 0, 3, 0, 0]),
    ("max_shotgun", 6, [6, 2, 0, 5, 4, 0, 3, 0, 3, 0, 0, 0, 0]),
    ("max_rifle", 7, [5, 0, 0, 6, 4, 0, 2, 0, 0, 2, 3, 0, 0]),
    ("max_tmp", 8, [5, 1, 0, 6, 4, 0, 4, 0, 0, 0, 0, 1, 0]),
    ("max_mine_thrower", 10, [0, 0, 0, 6, 5, 0, 4, 0, 0, 3, 0, 0, 3]),
    ("max_pm_rifle", 1000, [3, 0, 0, 5, 3, 2, 2, 0, 0, 0, 1, 0, 0]),
];

/// Attache Case XL.
const CASE_XL: u16 = 64;
/// Chapters 1-22, Leon missions 1-44.
const CHAPTERS: usize = 22;
const MISSIONS: usize = 44;
/// The Coin Shoot table's starting scores (`_clearCS` 0x230a0), best first.
const COIN_SHOOT_START: [u32; 5] = [30000, 20000, 10000, 5000, 3000];
const COIN_SHOOT_START_TOP: u32 = COIN_SHOOT_START[0];

const OFF_COIN_SHOOT: usize = 0x7f;
const OFF_CHAPTERS: usize = 0xf4;
const OFF_RANK_NUM: usize = 0x1e4;
const OFF_MISSIONS: usize = 0x1f0;
const OFF_CASE: usize = 0x646;

/// Item ids saved with 15 attributes (item type 0, the weapons).
fn is_weapon(id: u16) -> bool {
    id <= 15 || (1000..=1003).contains(&id)
}

/// What the achievements need from save6.dat.
#[derive(Debug, Clone, PartialEq)]
pub struct Save {
    pub coin_shoot_top: u32,
    /// The player's best Coin Shoot score in the table: its highest that isn't
    /// one of the scores it starts with.
    pub coin_shoot_own: Option<u32>,
    /// Chapters 1-22 ranked on difficulty d or higher (the game's counter).
    pub rank_num: [u8; 5],
    /// rank[ch][d] for chapters 0-22 (0xff: none).
    pub ranks: Vec<[u8; 5]>,
    /// Leon missions 0-44: cleared flag, high score per difficulty.
    pub missions: Vec<(bool, [u32; 5])>,
    /// Story attache case: item id, attributes.
    pub case: Vec<(u16, Vec<i16>)>,
}

fn u16_at(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

/// Reads save6.dat.
pub fn parse(b: &[u8]) -> Result<Save, String> {
    let short = || format!("save is too short ({} bytes)", b.len());
    let version = u32_at(b, 0).ok_or_else(short)?;
    if version != 8 {
        return Err(format!("save version {version}, expected 8"));
    }
    let coin_shoot_top = u32_at(b, OFF_COIN_SHOOT).ok_or_else(short)?;
    let mut table = Vec::new();
    for i in 0..COIN_SHOOT_START.len() {
        table.push(u32_at(b, OFF_COIN_SHOOT + 4 * i).ok_or_else(short)?);
    }
    let coin_shoot_own = table.into_iter().filter(|s| *s > 0 && !COIN_SHOOT_START.contains(s)).max();
    let rank_num: [u8; 5] = b.get(OFF_RANK_NUM..OFF_RANK_NUM + 5).ok_or_else(short)?.try_into().unwrap();
    let mut ranks = Vec::new();
    for ch in 0..=CHAPTERS {
        let o = OFF_CHAPTERS + 8 * ch + 3;
        ranks.push(b.get(o..o + 5).ok_or_else(short)?.try_into().unwrap());
    }
    let mut missions = Vec::new();
    for m in 0..=MISSIONS {
        let o = OFF_MISSIONS + 21 * m;
        let cleared = *b.get(o).ok_or_else(short)? != 0;
        let mut hs = [0u32; 5];
        for (d, s) in hs.iter_mut().enumerate() {
            *s = u32_at(b, o + 1 + 4 * d).ok_or_else(short)?;
        }
        missions.push((cleared, hs));
    }
    let n = u16_at(b, OFF_CASE + 2).ok_or_else(short)? as usize;
    let mut p = OFF_CASE + 4;
    let mut case = Vec::with_capacity(n);
    for _ in 0..n {
        let id = u16_at(b, p).ok_or_else(|| format!("attache case runs past the end (item at {p:#x})"))?;
        p += 2;
        let count = if is_weapon(id) { 15 } else { 1 };
        let mut atb = Vec::with_capacity(count);
        for _ in 0..count {
            atb.push(u16_at(b, p).ok_or_else(|| format!("attache case runs past the end (item {id} at {p:#x})"))? as i16);
            p += 2;
        }
        case.push((id, atb));
    }
    Ok(Save { coin_shoot_top, coin_shoot_own, rank_num, ranks, missions, case })
}

impl Save {
    /// The weapon `item` in the story case has every upgrade at the max.
    fn weapon_maxed(&self, item: u16, max: &[i16; 13]) -> bool {
        self.case.iter().any(|(id, atb)| {
            *id == item && max.iter().enumerate().all(|(k, &m)| m == 0 || atb.get(k + 1).is_some_and(|&l| l >= m))
        })
    }

    /// Upgrade levels bought for the weapon `item` (each up to its max): the
    /// best one in the story case, 0 without one.
    fn weapon_levels(&self, item: u16, max: &[i16; 13]) -> u32 {
        let levels = |atb: &Vec<i16>| -> u32 {
            max.iter().enumerate().map(|(k, &m)| atb.get(k + 1).map_or(0, |&l| l.clamp(0, m)) as u32).sum()
        };
        self.case.iter().filter(|(id, _)| *id == item).map(|(_, atb)| levels(atb)).max().unwrap_or(0)
    }

    /// Chapters 1-22 with a rank on difficulty d itself.
    fn story_count(&self, d: usize) -> usize {
        self.ranks[1..=CHAPTERS].iter().filter(|r| r[d] != 0xff).count()
    }

    /// All chapters 1-22 have a rank on difficulty d.
    fn story_on(&self, d: usize) -> bool {
        self.story_count(d) == CHAPTERS
    }

    /// Leon mission m counts: cleared, with a high score on Normal or higher
    /// (the game's own test for lighting that difficulty's jewel).
    fn mission_done(&self, m: usize) -> bool {
        let (cleared, hs) = self.missions[m];
        cleared && hs[1..].iter().any(|&s| s > 0)
    }

    /// The ids of the achievements this save meets.
    pub fn met(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        for (d, id) in [(1, "difficulty_normal"), (2, "difficulty_professional"), (3, "difficulty_hell"), (4, "difficulty_extreme")] {
            if self.rank_num[d] as usize >= CHAPTERS {
                out.push(id);
            }
        }
        for (id, item, max) in &WEAPONS {
            if self.weapon_maxed(*item, max) {
                out.push(*id);
            }
        }
        if self.case.iter().any(|(id, _)| *id == CASE_XL) {
            out.push("attache_case_xl");
        }
        if (1..=4).any(|d| self.story_on(d)) {
            out.push("story_complete");
        }
        if (1..=MISSIONS).all(|m| self.mission_done(m)) {
            out.push("mercenary_for_hire");
        }
        if self.coin_shoot_top > COIN_SHOOT_START_TOP {
            out.push("coin_shoot_complete");
        }
        out
    }

    /// Progress for the launcher to show (current save, display only).
    pub fn progress(&self) -> serde_json::Map<String, serde_json::Value> {
        let mut p = serde_json::Map::new();
        for (d, name) in [(1, "normal"), (2, "professional"), (3, "hell"), (4, "extreme")] {
            p.insert(format!("chapters_{name}"), (self.rank_num[d].min(CHAPTERS as u8)).into());
        }
        p.insert("mercenaries_missions".into(), (1..=MISSIONS).filter(|&m| self.mission_done(m)).count().into());
        p.insert("coin_shoot_top_score".into(), self.coin_shoot_top.into());
        p
    }
}

/// How far an achievement is, for the list on the main menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Progress {
    /// This many of that many.
    Count(u32, u32),
    /// The player's best score.
    Best(u32),
    /// Yes or no only.
    Locked,
}

/// The progress of achievement `id` in this save (None: no readable one).
pub fn progress_of(save: Option<&Save>, id: &str) -> Progress {
    let chapters = |d: usize| Progress::Count(save.map_or(0, |s| (s.rank_num[d] as u32).min(CHAPTERS as u32)), CHAPTERS as u32);
    match id {
        "difficulty_normal" => chapters(1),
        "difficulty_professional" => chapters(2),
        "difficulty_hell" => chapters(3),
        "difficulty_extreme" => chapters(4),
        "story_complete" => Progress::Count(save.map_or(0, |s| (1..=4).map(|d| s.story_count(d)).max().unwrap_or(0) as u32), CHAPTERS as u32),
        "mercenary_for_hire" => Progress::Count(save.map_or(0, |s| (1..=MISSIONS).filter(|&m| s.mission_done(m)).count() as u32), MISSIONS as u32),
        "coin_shoot_complete" => save.and_then(|s| s.coin_shoot_own).map_or(Progress::Locked, Progress::Best),
        _ => match WEAPONS.iter().find(|w| w.0 == id) {
            Some((_, item, max)) => Progress::Count(save.map_or(0, |s| s.weapon_levels(*item, max)), max.iter().map(|&m| m as u32).sum()),
            None => Progress::Locked,
        },
    }
}

/// The unlock file: unlocks (id -> unix time) and progress. Ids this version
/// doesn't know are kept as they are.
#[derive(Debug, Clone, PartialEq)]
pub struct Unlocks {
    /// What the notice has shown (None: the file doesn't say, v1.0.0's;
    /// everything in it counts as shown).
    pub notified: Option<Vec<String>>,
    pub unlocked: serde_json::Map<String, serde_json::Value>,
    pub progress: serde_json::Map<String, serde_json::Value>,
}

impl Unlocks {
    pub fn empty() -> Unlocks {
        Unlocks { notified: None, unlocked: serde_json::Map::new(), progress: serde_json::Map::new() }
    }

    pub fn from_json(text: &str) -> Result<Unlocks, String> {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let o = v.as_object().ok_or("not a JSON object")?;
        let map = |k: &str| o.get(k).and_then(|v| v.as_object()).cloned().unwrap_or_default();
        let notified = o.get("notified").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|i| Some(i.as_str()?.to_string())).collect());
        Ok(Unlocks { notified, unlocked: map("unlocked"), progress: map("progress") })
    }

    pub fn to_json(&self) -> String {
        let mut v = serde_json::json!({ "format": 1, "unlocked": self.unlocked, "progress": self.progress });
        if let Some(n) = &self.notified {
            v["notified"] = n.as_slice().into();
        }
        serde_json::to_string_pretty(&v).unwrap() + "\n"
    }

    /// The ids the notice has shown.
    fn shown(&self) -> Vec<String> {
        self.notified.clone().unwrap_or_else(|| self.unlocked.keys().cloned().collect())
    }

    /// The notice of these ids was shown.
    pub fn notify(&mut self, ids: &[&'static str]) {
        let mut shown = self.shown();
        for id in ids {
            if !shown.iter().any(|s| s == id) {
                shown.push(id.to_string());
            }
        }
        self.notified = Some(shown);
    }

    /// Unlocked and not shown yet, in LIST's order.
    pub fn to_notify(&self) -> Vec<&'static str> {
        let shown = self.shown();
        LIST.iter().map(|a| a.0).filter(|id| self.unlocked.contains_key(*id) && !shown.iter().any(|s| s == id)).collect()
    }

    /// Adds these unlocks (never removes, never changes an unlock's time).
    /// Returns the ones that are new.
    pub fn add(&mut self, ids: &[&'static str], now: u64) -> Vec<&'static str> {
        let mut new = Vec::new();
        // A file that didn't say what was shown: what it has now was.
        if ids.iter().any(|id| !self.unlocked.contains_key(*id)) {
            self.notified = Some(self.shown());
        }
        for &id in ids {
            if !self.unlocked.contains_key(id) {
                self.unlocked.insert(id.into(), now.into());
                new.push(id);
            }
        }
        new
    }

    /// Merges `other` in: every unlock of either, the earlier time when both
    /// have one, and what either has shown. Progress stays this one's.
    pub fn merge(&mut self, other: &Unlocks) {
        if self.notified.is_some() || other.notified.is_some() {
            let mut shown = self.shown();
            for id in other.shown() {
                if !shown.contains(&id) {
                    shown.push(id);
                }
            }
            self.notified = Some(shown);
        }
        for (id, t) in &other.unlocked {
            match (self.unlocked.get(id).and_then(|v| v.as_u64()), t.as_u64()) {
                (Some(mine), Some(theirs)) if theirs < mine => {
                    self.unlocked.insert(id.clone(), t.clone());
                }
                (None, _) => {
                    self.unlocked.insert(id.clone(), t.clone());
                }
                _ => {}
            }
        }
    }
}

/// Reads the unlock file (empty if there is none). A file that can't be
/// read as JSON is moved aside (`achievements.json.broken-<time>`), never
/// overwritten.
pub fn load(docs: &Path) -> Unlocks {
    let path = docs.join(UNLOCK_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Unlocks::empty();
    };
    match Unlocks::from_json(&text) {
        Ok(u) => u,
        Err(e) => {
            let aside = docs.join(format!("{UNLOCK_FILE}.broken-{}", now()));
            let _ = std::fs::rename(&path, &aside);
            println!("achievements: {} couldn't be read ({e}); moved to {}", path.display(), aside.display());
            Unlocks::empty()
        }
    }
}

/// Writes the unlock file atomically: a temp file next to it, then a rename
/// over the old one.
pub fn store(docs: &Path, u: &Unlocks) -> std::io::Result<()> {
    let path = docs.join(UNLOCK_FILE);
    let tmp = docs.join(format!("{UNLOCK_FILE}.tmp"));
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(u.to_json().as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, &path)
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn name_of(id: &str) -> &'static str {
    LIST.iter().find(|a| a.0 == id).map_or("?", |a| a.1)
}

/// Reads the save in `docs` and records what it meets. Returns the new
/// unlocks. No save yet: nothing to do.
pub fn check_dir(docs: &Path, now: u64) -> Result<Vec<&'static str>, String> {
    let save = docs.join(SAVE_FILE);
    let bytes = match std::fs::read(&save) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", save.display())),
    };
    let s = parse(&bytes).map_err(|e| format!("{}: {e}", save.display()))?;
    let mut u = load(docs);
    let new = u.add(&s.met(), now);
    let progress = s.progress();
    if !new.is_empty() || u.progress != progress {
        u.progress = progress;
        store(docs, &u).map_err(|e| format!("{}: {e}", docs.join(UNLOCK_FILE).display()))?;
    }
    Ok(new)
}

/// Copies the unlocks of `old_docs` (a Documents folder set aside by an
/// import) into `new_docs`, merged with any unlock file the import brought.
pub fn carry_over(old_docs: &Path, new_docs: &Path) -> Result<usize, String> {
    let from = old_docs.join(UNLOCK_FILE);
    if !from.is_file() {
        return Ok(0);
    }
    let text = std::fs::read_to_string(&from).map_err(|e| format!("{}: {e}", from.display()))?;
    let old = Unlocks::from_json(&text).map_err(|e| format!("{}: {e}", from.display()))?;
    let mut u = load(new_docs);
    u.merge(&old);
    std::fs::create_dir_all(new_docs).map_err(|e| format!("{}: {e}", new_docs.display()))?;
    store(new_docs, &u).map_err(|e| format!("{}: {e}", new_docs.display()))?;
    Ok(old.unlocked.len())
}

// ---- In the runner.

/// The home's Documents folder.
static DOCS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// Presented frame of the last Save call + 1 (0: none waiting).
static PENDING: AtomicU64 = AtomicU64::new(0);

/// An unlock the screen doesn't know of yet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct New {
    pub id: &'static str,
    /// Found at start (an imported save, progress from before, a notice missed
    /// by closing the game), not just now.
    pub at_start: bool,
    /// From RE4_ACH_TEST: not written down as shown.
    pub test: bool,
}

/// Unlocks for the notice, taken by `take_new`.
static NEW: Mutex<Vec<New>> = Mutex::new(Vec::new());

/// The new unlocks since the last call.
pub fn take_new() -> Vec<New> {
    std::mem::take(&mut *NEW.lock().unwrap())
}

/// One row of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub name: &'static str,
    pub text: &'static str,
    /// The day it was unlocked ("15 Dec 2026", the player's time zone).
    pub date: Option<String>,
    pub progress: Progress,
}

/// The list's rows, in LIST's order: made after each check, not on each frame.
static ROWS: Mutex<Vec<Row>> = Mutex::new(Vec::new());

/// The list's rows.
pub fn rows() -> Vec<Row> {
    ROWS.lock().unwrap().clone()
}

fn make_rows(save: Option<&Save>, u: &Unlocks) -> Vec<Row> {
    LIST.iter()
        .map(|&(id, name, text)| Row {
            name,
            text,
            date: u.unlocked.get(id).map(|t| local_date(t.as_u64().unwrap_or(0))),
            progress: progress_of(save, id),
        })
        .collect()
}

/// A unix time as a day in the player's time zone (SDL knows it everywhere).
fn local_date(unix: u64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    use sdl3::sys::time::{SDL_DateTime, SDL_TimeToDateTime};
    let mut d: SDL_DateTime = unsafe { std::mem::zeroed() };
    let ns = (unix as i64).saturating_mul(1_000_000_000);
    if !unsafe { SDL_TimeToDateTime(ns as _, &mut d, true) } {
        return String::new();
    }
    format!("{} {} {}", d.day, MONTHS[(d.month - 1).clamp(0, 11) as usize], d.year)
}

/// Reads the save and the unlock file for the list.
fn refresh(docs: &Path) {
    let save = std::fs::read(docs.join(SAVE_FILE)).ok().and_then(|b| parse(&b).ok());
    *ROWS.lock().unwrap() = make_rows(save.as_ref(), &load(docs));
}

/// The notice of these unlocks was shown to its end: written down, so it isn't
/// shown again.
pub fn notified(ids: &[&'static str]) {
    let Some(docs) = DOCS.get() else { return };
    let mut u = load(docs);
    u.notify(ids);
    if let Err(e) = store(docs, &u) {
        println!("achievements: {}: {e}", docs.join(UNLOCK_FILE).display());
    }
}

/// RE4_ACH_TEST: when (None: at start) and which.
fn test_unlocks() -> Option<(Option<u64>, Vec<&'static str>)> {
    let v = std::env::var("RE4_ACH_TEST").ok()?;
    let (when, ids) = v.split_once(':')?;
    let ids = ids.split(',').filter_map(|i| LIST.iter().map(|a| a.0).find(|id| *id == i.trim())).collect();
    Some((when.parse().ok(), ids))
}

fn ask_test(at: Option<u64>) {
    if let Some((when, ids)) = test_unlocks().filter(|t| t.0 == at) {
        println!("achievements: test notices {ids:?}");
        NEW.lock().unwrap().extend(ids.into_iter().map(|id| New { id, at_start: when.is_none(), test: true }));
    }
}

/// Checks the save once at start (the home's Documents folder).
pub fn start(home: &Path) {
    let docs = home.join("Documents");
    let _ = DOCS.set(docs.clone());
    check_and_log(&docs, "start", 0);
    // RecompLauncher: the game loads that save now, and what the player
    // already has isn't from this session.
    if docs.join(SAVE_FILE).is_file() {
        crate::launcher::save_loaded();
    }
    let had = load(&docs).unlocked;
    for (id, _, _) in LIST.iter().filter(|a| had.contains_key(a.0)) {
        crate::launcher::event(id, 0, true);
    }
    // What the notice still has to show: found now, or missed last time.
    NEW.lock().unwrap().extend(load(&docs).to_notify().into_iter().map(|id| New { id, at_start: true, test: false }));
    ask_test(None);
}

/// RE4_ACHLOG=1: print every read of the save (when, what it meets).
fn log() -> bool {
    static L: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *L.get_or_init(|| std::env::var_os("RE4_ACHLOG").is_some())
}

fn check_and_log(docs: &Path, why: &str, frame: u64) {
    if log() {
        let met = std::fs::read(docs.join(SAVE_FILE)).ok().and_then(|b| parse(&b).ok()).map(|s| (s.met(), s.progress()));
        match met {
            Some((ids, p)) => println!("achievements: save read ({why}): meets {ids:?}, progress {}", serde_json::Value::Object(p)),
            None => println!("achievements: save read ({why}): no readable save"),
        }
    }
    match check_dir(docs, now()) {
        Ok(new) => {
            for id in new {
                println!("achievement unlocked: {} ({id})", name_of(id));
                if why != "start" {
                    NEW.lock().unwrap().push(New { id, at_start: false, test: false });
                    crate::launcher::event(id, frame, false);
                }
            }
        }
        Err(e) => println!("achievements: {e}"),
    }
    refresh(docs);
}

/// At the entry of `Bio4_UserData::Save`: read the save at the next frame.
pub fn on_save(frame: u64) {
    PENDING.store(frame + 1, Ordering::Relaxed);
}

/// After each presented frame: reads the save if the game saved before it.
pub fn frame(frames: u64) {
    ask_test(Some(frames));
    let p = PENDING.load(Ordering::Relaxed);
    if p != 0 && frames >= p {
        PENDING.store(0, Ordering::Relaxed);
        if let Some(docs) = DOCS.get() {
            check_and_log(docs, &format!("Save before frame {frames}"), frames);
        }
    }
}

/// At the end of the run: a save in the last frame is still read.
pub fn finish() {
    let p = PENDING.swap(0, Ordering::Relaxed);
    if p != 0 {
        if let Some(docs) = DOCS.get() {
            check_and_log(docs, "Save in the last frame", p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty save: version 8, no ranks, default Coin Shoot table, a case
    /// holding the Handgun (levels 0) and the S case.
    fn blank() -> Vec<u8> {
        let mut b = vec![0u8; 10400];
        b[0..4].copy_from_slice(&8u32.to_le_bytes());
        for (i, s) in [30000u32, 20000, 10000, 5000, 3000].iter().enumerate() {
            b[OFF_COIN_SHOOT + 4 * i..][..4].copy_from_slice(&s.to_le_bytes());
        }
        for ch in 0..30 {
            for d in 0..5 {
                b[OFF_CHAPTERS + 8 * ch + 3 + d] = 0xff;
            }
        }
        set_case(&mut b, &[(4, vec![0; 15]), (60, vec![1])]);
        b
    }

    fn set_case(b: &mut [u8], items: &[(u16, Vec<i16>)]) {
        let mut p = OFF_CASE;
        b[p] = 0;
        b[p + 1] = 0;
        b[p + 2..p + 4].copy_from_slice(&(items.len() as u16).to_le_bytes());
        p += 4;
        for (id, atb) in items {
            b[p..p + 2].copy_from_slice(&id.to_le_bytes());
            p += 2;
            for a in atb {
                b[p..p + 2].copy_from_slice(&a.to_le_bytes());
                p += 2;
            }
        }
    }

    /// Ranks every chapter 1-22 on difficulty d (rank S) and sets the game's
    /// counters as `_calcResult_MS` would.
    fn clear_story(b: &mut [u8], d: usize) {
        for ch in 1..=22 {
            b[OFF_CHAPTERS + 8 * ch] = 1;
            b[OFF_CHAPTERS + 8 * ch + 3 + d] = 4;
        }
        recount(b);
    }

    fn recount(b: &mut [u8]) {
        for d in 0..5 {
            let n = (1..=22).filter(|ch| (d..5).any(|e| b[OFF_CHAPTERS + 8 * ch + 3 + e] != 0xff)).count();
            b[OFF_RANK_NUM + d] = n as u8;
        }
    }

    fn mission(b: &mut [u8], m: usize, d: usize, score: u32) {
        let o = OFF_MISSIONS + 21 * m;
        b[o] = 1;
        b[o + 1 + 4 * d..][..4].copy_from_slice(&score.to_le_bytes());
    }

    fn met(b: &[u8]) -> Vec<&'static str> {
        parse(b).unwrap().met()
    }

    fn maxed(max: &[i16; 13]) -> Vec<i16> {
        let mut atb = vec![0i16; 15];
        atb[0] = 10; // loaded ammo
        for (k, &m) in max.iter().enumerate() {
            atb[k + 1] = m;
        }
        atb
    }

    #[test]
    fn blank_save_meets_nothing() {
        assert!(met(&blank()).is_empty());
    }

    #[test]
    fn rejects_other_versions_and_short_files() {
        let mut b = blank();
        b[0] = 7;
        assert!(parse(&b).is_err());
        assert!(parse(&blank()[..0x600]).is_err());
        let mut b = blank();
        b[OFF_CASE + 2..OFF_CASE + 4].copy_from_slice(&2000u16.to_le_bytes());
        b.truncate(0x700);
        assert!(parse(&b).is_err());
    }

    #[test]
    fn beginner_counts_for_nothing() {
        let mut b = blank();
        clear_story(&mut b, 0);
        for m in 1..=44 {
            mission(&mut b, m, 0, 50000);
        }
        assert_eq!(parse(&b).unwrap().rank_num, [22, 0, 0, 0, 0]);
        assert!(met(&b).is_empty(), "{:?}", met(&b));
    }

    #[test]
    fn each_difficulty_unlocks_itself_and_those_below() {
        for (d, want) in [
            (1, vec!["difficulty_normal"]),
            (2, vec!["difficulty_normal", "difficulty_professional"]),
            (3, vec!["difficulty_normal", "difficulty_professional", "difficulty_hell"]),
            (4, vec!["difficulty_normal", "difficulty_professional", "difficulty_hell", "difficulty_extreme"]),
        ] {
            let mut b = blank();
            clear_story(&mut b, d);
            let mut want = want.clone();
            want.push("story_complete");
            assert_eq!(met(&b), want, "difficulty {d}");
        }
    }

    #[test]
    fn mixed_difficulties_count_for_the_lowest_but_not_story_complete() {
        // Chapters 1-11 on Hell, 12-22 on Normal: 22 on Normal or higher, so
        // Normal Cleared; no single difficulty has all 22: no Story Complete.
        let mut b = blank();
        for ch in 1..=22 {
            b[OFF_CHAPTERS + 8 * ch + 3 + if ch <= 11 { 3 } else { 1 }] = 2;
        }
        recount(&mut b);
        assert_eq!(met(&b), vec!["difficulty_normal"]);
    }

    #[test]
    fn story_complete_needs_every_chapter() {
        let mut b = blank();
        clear_story(&mut b, 2);
        b[OFF_CHAPTERS + 8 * 22 + 3 + 2] = 0xff;
        recount(&mut b);
        assert!(met(&b).is_empty(), "{:?}", met(&b));
    }

    #[test]
    fn each_weapon_maxed() {
        for (id, item, max) in &WEAPONS {
            let mut b = blank();
            set_case(&mut b, &[(*item, maxed(max)), (60, vec![1])]);
            assert_eq!(met(&b), vec![*id]);
            // One level short of any one upgrade: not maxed.
            for k in 0..13 {
                if max[k] > 0 {
                    let mut atb = maxed(max);
                    atb[k + 1] -= 1;
                    set_case(&mut b, &[(*item, atb)]);
                    assert!(met(&b).is_empty(), "{id} type {k}");
                }
            }
        }
    }

    #[test]
    fn all_weapons_and_items_in_one_case() {
        let mut b = blank();
        let mut items: Vec<(u16, Vec<i16>)> = vec![(14, vec![0; 15]), (101, vec![3]), (61, vec![1]), (64, vec![1])];
        for (_, item, max) in &WEAPONS {
            items.push((*item, maxed(max)));
            items.push((200, vec![5])); // a non-weapon item between them
        }
        set_case(&mut b, &items);
        let got = met(&b);
        for (id, _, _) in &WEAPONS {
            assert!(got.contains(id), "{id}");
        }
        assert!(got.contains(&"attache_case_xl"));
        assert_eq!(got.len(), 8);
    }

    #[test]
    fn case_xl_only() {
        let mut b = blank();
        set_case(&mut b, &[(60, vec![1]), (61, vec![1]), (62, vec![1]), (63, vec![1])]);
        assert!(met(&b).is_empty());
        set_case(&mut b, &[(60, vec![1]), (64, vec![1])]);
        assert_eq!(met(&b), vec!["attache_case_xl"]);
    }

    #[test]
    fn mercenaries_normal_or_higher_any_mix() {
        let mut b = blank();
        for m in 1..=44 {
            mission(&mut b, m, 1 + m % 4, 1000 + m as u32);
        }
        assert_eq!(met(&b), vec!["mercenary_for_hire"]);
        assert_eq!(parse(&b).unwrap().progress()["mercenaries_missions"], 44);
    }

    #[test]
    fn mercenaries_one_mission_on_beginner_only_is_not_enough() {
        let mut b = blank();
        for m in 1..=44 {
            mission(&mut b, m, if m == 30 { 0 } else { 2 }, 9000);
        }
        assert!(met(&b).is_empty());
        assert_eq!(parse(&b).unwrap().progress()["mercenaries_missions"], 43);
        // A cleared flag with no score on Normal+ (the jewel stays dark) and a
        // score with no cleared flag don't count either.
        let mut b = blank();
        for m in 1..=44 {
            mission(&mut b, m, 1, 9000);
        }
        b[OFF_MISSIONS + 21 * 7] = 0;
        assert!(met(&b).is_empty());
        let mut b = blank();
        for m in 1..=44 {
            mission(&mut b, m, 1, if m == 8 { 0 } else { 9000 });
        }
        assert!(met(&b).is_empty());
    }

    #[test]
    fn coin_shoot_above_the_start_top() {
        let mut b = blank();
        assert!(met(&b).is_empty());
        b[OFF_COIN_SHOOT..OFF_COIN_SHOOT + 4].copy_from_slice(&30001u32.to_le_bytes());
        assert_eq!(met(&b), vec!["coin_shoot_complete"]);
    }

    #[test]
    fn unlocks_are_only_added() {
        let mut u = Unlocks::empty();
        assert_eq!(u.add(&["difficulty_normal"], 100), vec!["difficulty_normal"]);
        assert_eq!(u.add(&["difficulty_normal", "max_tmp"], 200), vec!["max_tmp"]);
        assert_eq!(u.add(&[], 300), Vec::<&str>::new());
        assert_eq!(u.unlocked["difficulty_normal"], 100);
        assert_eq!(u.unlocked["max_tmp"], 200);
        // A round trip keeps them, and ids this version doesn't know.
        let mut v = Unlocks::from_json(&u.to_json()).unwrap();
        assert_eq!(v, u);
        v.unlocked.insert("future_id".into(), 5.into());
        assert_eq!(Unlocks::from_json(&v.to_json()).unwrap().unlocked["future_id"], 5);
    }

    #[test]
    fn merge_keeps_every_unlock_and_the_earlier_time() {
        let mut a = Unlocks::empty();
        a.add(&["difficulty_normal", "max_tmp"], 500);
        let mut b = Unlocks::empty();
        b.add(&["max_tmp"], 100);
        b.add(&["coin_shoot_complete"], 900);
        a.merge(&b);
        assert_eq!(a.unlocked["difficulty_normal"], 500);
        assert_eq!(a.unlocked["max_tmp"], 100);
        assert_eq!(a.unlocked["coin_shoot_complete"], 900);
    }

    /// v1.0.0's file (no "notified"): nothing in it is shown again; what comes
    /// after it is.
    #[test]
    fn a_v1_0_0_file_shows_nothing_old() {
        let old = r#"{"format": 1, "unlocked": {"max_tmp": 100, "difficulty_normal": 200}, "progress": {}}"#;
        let mut u = Unlocks::from_json(old).unwrap();
        assert!(u.to_notify().is_empty());
        assert!(!u.to_json().contains("notified"));
        u.add(&["max_tmp"], 300);
        assert!(u.notified.is_none() && u.to_notify().is_empty());
        u.add(&["max_tmp", "coin_shoot_complete", "max_magnum"], 400);
        assert_eq!(u.to_notify(), vec!["max_magnum", "coin_shoot_complete"]);
        // Closed before they were shown: still waiting after a round trip.
        let mut u = Unlocks::from_json(&u.to_json()).unwrap();
        u.notify(&["max_magnum"]);
        assert_eq!(u.to_notify(), vec!["coin_shoot_complete"]);
        assert_eq!(u.unlocked["max_tmp"], 100);
    }

    #[test]
    fn merge_keeps_what_was_shown() {
        // This PC's file (both shown) into an import without one, and with
        // one that still has something to show.
        let mut old = Unlocks::empty();
        old.add(&["max_tmp", "max_magnum"], 1);
        old.notify(&["max_tmp", "max_magnum"]);
        let mut new = Unlocks::empty();
        new.merge(&old);
        assert!(new.to_notify().is_empty() && new.unlocked.len() == 2);
        let mut new = Unlocks::empty();
        new.add(&["max_rifle"], 1);
        new.merge(&old);
        assert_eq!(new.to_notify(), vec!["max_rifle"]);
        // Two v1.0.0 files: all shown.
        let v1 = |id: &str| Unlocks::from_json(&format!(r#"{{"unlocked": {{"{id}": 1}}}}"#)).unwrap();
        let mut a = v1("max_tmp");
        a.merge(&v1("max_rifle"));
        assert!(a.notified.is_none() && a.to_notify().is_empty() && a.unlocked.len() == 2);
    }

    #[test]
    fn progress_rows() {
        let of = |b: &[u8], id: &str| progress_of(Some(&parse(b).unwrap()), id);
        let mut b = blank();
        for (id, _, _) in &LIST {
            let want = match *id {
                "attache_case_xl" | "coin_shoot_complete" => Progress::Locked,
                "mercenary_for_hire" => Progress::Count(0, 44),
                "max_handgun" => Progress::Count(0, 22),
                "max_pm_rifle" => Progress::Count(0, 16),
                i if i.starts_with("max_") => continue,
                _ => Progress::Count(0, 22),
            };
            assert_eq!(of(&b, id), want, "{id}");
            assert_eq!(progress_of(None, id), want, "{id} without a save");
        }
        // Handgun: firepower past its max counts as its max; reload (type 6) 1.
        let mut atb = vec![0; 15];
        atb[1] = 9;
        atb[7] = 1;
        set_case(&mut b, &[(4, atb)]);
        assert_eq!(of(&b, "max_handgun"), Progress::Count(6, 22));
        // Story Complete: the best single difficulty, not Beginner.
        for ch in 1..=20 {
            b[OFF_CHAPTERS + 8 * ch + 3 + if ch > 18 { 0 } else if ch % 3 == 0 { 2 } else { 1 }] = 2;
        }
        recount(&mut b);
        assert_eq!(of(&b, "story_complete"), Progress::Count(12, 22));
        assert_eq!(of(&b, "difficulty_normal"), Progress::Count(18, 22));
        // Coin Shoot: the player's own score, not the table's first ones.
        b[OFF_COIN_SHOOT + 8..OFF_COIN_SHOOT + 12].copy_from_slice(&12400u32.to_le_bytes());
        assert_eq!(of(&b, "coin_shoot_complete"), Progress::Best(12400));
    }

    #[test]
    fn dates() {
        // Noon UTC: the same day in all but the furthest time zones.
        let d = local_date(1_797_336_000);
        assert!(d.ends_with(" Dec 2026") && d.len() == 11, "{d}");
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("re4-ach-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn older_save_removes_nothing_from_the_file() {
        let d = scratch("older");
        let mut b = blank();
        clear_story(&mut b, 4);
        std::fs::write(d.join(SAVE_FILE), &b).unwrap();
        assert_eq!(check_dir(&d, 1000).unwrap().len(), 5);
        // An older save (nothing done) replaces it.
        std::fs::write(d.join(SAVE_FILE), blank()).unwrap();
        assert!(check_dir(&d, 2000).unwrap().is_empty());
        let u = load(&d);
        assert_eq!(u.unlocked.len(), 5);
        assert_eq!(u.unlocked["difficulty_extreme"], 1000);
        assert_eq!(u.progress["chapters_extreme"], 0);
        // Coin Shoot on top of it: added, the old ones kept.
        b = blank();
        b[OFF_COIN_SHOOT..OFF_COIN_SHOOT + 4].copy_from_slice(&43615u32.to_le_bytes());
        std::fs::write(d.join(SAVE_FILE), &b).unwrap();
        assert_eq!(check_dir(&d, 3000).unwrap(), vec!["coin_shoot_complete"]);
        assert_eq!(load(&d).unlocked.len(), 6);
        assert!(!d.join(format!("{UNLOCK_FILE}.tmp")).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn no_save_no_file() {
        let d = scratch("nosave");
        assert!(check_dir(&d, 1).unwrap().is_empty());
        assert!(!d.join(UNLOCK_FILE).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn broken_file_is_set_aside_not_overwritten() {
        let d = scratch("broken");
        std::fs::write(d.join(UNLOCK_FILE), "{ not json").unwrap();
        let mut b = blank();
        clear_story(&mut b, 1);
        std::fs::write(d.join(SAVE_FILE), &b).unwrap();
        assert_eq!(check_dir(&d, 1).unwrap().len(), 2);
        let aside: Vec<_> = std::fs::read_dir(&d)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("achievements.json.broken-"))
            .collect();
        assert_eq!(aside.len(), 1);
        assert_eq!(std::fs::read_to_string(aside[0].path()).unwrap(), "{ not json");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn carry_over_merges_into_the_imported_folder() {
        let d = scratch("carry");
        let (old, new) = (d.join("Documents.before-import-1"), d.join("Documents"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        let mut a = Unlocks::empty();
        a.add(&["difficulty_normal"], 10);
        store(&old, &a).unwrap();
        assert_eq!(carry_over(&old, &new).unwrap(), 1);
        assert_eq!(load(&new).unlocked["difficulty_normal"], 10);
        // Nothing to carry: fine, nothing written.
        let empty = d.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert_eq!(carry_over(&empty, &d.join("other")).unwrap(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }
}

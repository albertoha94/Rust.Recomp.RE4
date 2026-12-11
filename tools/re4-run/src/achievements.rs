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
//! `{"format": 1, "unlocked": {"id": unix time}, "progress": {...}}`. The file
//! is written atomically (temp file + rename) and unlocks are only ever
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

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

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
/// The Coin Shoot table's starting top score (`_clearCS` 0x230a0).
const COIN_SHOOT_START_TOP: u32 = 30000;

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
    Ok(Save { coin_shoot_top, rank_num, ranks, missions, case })
}

impl Save {
    /// The weapon `item` in the story case has every upgrade at the max.
    fn weapon_maxed(&self, item: u16, max: &[i16; 13]) -> bool {
        self.case.iter().any(|(id, atb)| {
            *id == item && max.iter().enumerate().all(|(k, &m)| m == 0 || atb.get(k + 1).is_some_and(|&l| l >= m))
        })
    }

    /// All chapters 1-22 have a rank on difficulty d.
    fn story_on(&self, d: usize) -> bool {
        self.ranks[1..=CHAPTERS].iter().all(|r| r[d] != 0xff)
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

/// The unlock file: unlocks (id -> unix time) and progress. Ids this version
/// doesn't know are kept as they are.
#[derive(Debug, Clone, PartialEq)]
pub struct Unlocks {
    pub unlocked: serde_json::Map<String, serde_json::Value>,
    pub progress: serde_json::Map<String, serde_json::Value>,
}

impl Unlocks {
    pub fn empty() -> Unlocks {
        Unlocks { unlocked: serde_json::Map::new(), progress: serde_json::Map::new() }
    }

    pub fn from_json(text: &str) -> Result<Unlocks, String> {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let o = v.as_object().ok_or("not a JSON object")?;
        let map = |k: &str| o.get(k).and_then(|v| v.as_object()).cloned().unwrap_or_default();
        Ok(Unlocks { unlocked: map("unlocked"), progress: map("progress") })
    }

    pub fn to_json(&self) -> String {
        let v = serde_json::json!({ "format": 1, "unlocked": self.unlocked, "progress": self.progress });
        serde_json::to_string_pretty(&v).unwrap() + "\n"
    }

    /// Adds these unlocks (never removes, never changes an unlock's time).
    /// Returns the ones that are new.
    pub fn add(&mut self, ids: &[&'static str], now: u64) -> Vec<&'static str> {
        let mut new = Vec::new();
        for &id in ids {
            if !self.unlocked.contains_key(id) {
                self.unlocked.insert(id.into(), now.into());
                new.push(id);
            }
        }
        new
    }

    /// Merges `other` in: every unlock of either, the earlier time when both
    /// have one. Progress stays this one's.
    pub fn merge(&mut self, other: &Unlocks) {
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

fn name_of(id: &str) -> &'static str {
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

/// Checks the save once at start (the home's Documents folder).
pub fn start(home: &Path) {
    let docs = home.join("Documents");
    let _ = DOCS.set(docs.clone());
    check_and_log(&docs, "start");
}

/// RE4_ACHLOG=1: print every read of the save (when, what it meets).
fn log() -> bool {
    static L: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *L.get_or_init(|| std::env::var_os("RE4_ACHLOG").is_some())
}

fn check_and_log(docs: &Path, why: &str) {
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
            }
        }
        Err(e) => println!("achievements: {e}"),
    }
}

/// At the entry of `Bio4_UserData::Save`: read the save at the next frame.
pub fn on_save(frame: u64) {
    PENDING.store(frame + 1, Ordering::Relaxed);
}

/// After each presented frame: reads the save if the game saved before it.
pub fn frame(frames: u64) {
    let p = PENDING.load(Ordering::Relaxed);
    if p != 0 && frames >= p {
        PENDING.store(0, Ordering::Relaxed);
        if let Some(docs) = DOCS.get() {
            check_and_log(docs, &format!("Save before frame {frames}"));
        }
    }
}

/// At the end of the run: a save in the last frame is still read.
pub fn finish() {
    if PENDING.swap(0, Ordering::Relaxed) != 0 {
        if let Some(docs) = DOCS.get() {
            check_and_log(docs, "Save in the last frame");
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

# Achievements

Approved by the user on 2026-12-11 and built the same day (`tools/re4-run/src/achievements.rs`; notes in
DEVELOPMENT.md "2026-12-11: achievements"). It replaces the earlier proposal, which was rejected. Every
achievement rewards finishing or mastering the game's own content. There are no set-piece, counter or port-feature
achievements.

RE4 iOS 1.04.10 has no achievements of its own. The names below are ours. They use only the game's own terms
(difficulty names, weapon names, "attache case").

## The list (15)

Beginner never counts toward any achievement: Normal is the lowest difficulty that does.

### Story on each difficulty (4)

These are cumulative. A chapter cleared on a higher difficulty also counts for every lower one (down to Normal), so
clearing all 22 on Extreme unlocks all four. This is the same rule the game uses for its own per-difficulty counter.

| ID | Name | Shown to the player | Unlocks when | Detected from |
|---|---|---|---|---|
| `difficulty_normal` | Normal Cleared | Clear chapters 1-22 on Normal or higher | the same, Normal or higher | byte 0x1e5 == 22 |
| `difficulty_professional` | Professional Cleared | Clear chapters 1-22 on Professional or higher | the same, Professional or higher | byte 0x1e6 == 22 |
| `difficulty_hell` | Hell Cleared | Clear chapters 1-22 on Hell or higher | the same, Hell or Extreme | byte 0x1e7 == 22 |
| `difficulty_extreme` | Extreme Cleared | Clear chapters 1-22 on Extreme | every chapter 1-22 has a rank on Extreme | byte 0x1e8 == 22 |

### Weapons upgraded to the max (7)

"Max" means every upgrade type the weapon has is at the game's own max level for that weapon. That includes the
skill upgrades (Piercing, Critical, Range, Firing Speed, Infinite Ammo) that only open after a set number of
upgrades. We use the game's own rule (`GetMaxLevel` = the highest level in the weapon's tuneup rows), the same one the
shop uses. Only the story attache case counts, because Leon-mission preset cases are never saved.

| ID | Name | Shown to the player | Max levels (all must be reached) | Detected from |
|---|---|---|---|---|
| `max_handgun` | Handgun Maxed | Upgrade every stat of the Handgun to the max | Firepower 5, Capacity 6, Size 1, Rapid Fire 2, Reload 2, Piercing 3, Critical 3 | case at 0x646, item 4, ATB k+1 >= max |
| `max_magnum` | Magnum Maxed | Upgrade every stat of the Magnum to the max | Firepower 6, Capacity 5, Size 2, Reload 3, Piercing 2, Critical 3 | item 5 |
| `max_shotgun` | Shotgun Maxed | Upgrade every stat of the Shotgun to the max | Firepower 6, Range 2, Capacity 5, Size 4, Reload 3, Firing Speed 3 | item 6 |
| `max_rifle` | Rifle Maxed | Upgrade every stat of the Rifle to the max | Firepower 5, Capacity 6, Size 4, Reload 2, Scope 2, Critical 3 | item 7 |
| `max_tmp` | TMP Maxed | Upgrade every stat of the TMP to the max | Firepower 5, Range 1, Capacity 6, Size 4, Reload 4, Infinite Ammo 1 | item 8 |
| `max_mine_thrower` | Mine Thrower Maxed | Upgrade every stat of the Mine Thrower to the max | Capacity 6, Size 5, Reload 4, Scope 3, Explosion Radius 3 | item 10 |
| `max_pm_rifle` | P.M. Rifle Maxed | Upgrade every stat of the P.M. Rifle to the max | Firepower 3, Capacity 5, Size 3, Rapid Fire 2, Reload 2, Critical 1 | item 1000 |

### Inventory at the max (1)

| ID | Name | Shown to the player | Unlocks when | Detected from |
|---|---|---|---|---|
| `attache_case_xl` | Room for Everything | Buy the XL attache case | the XL attache case (item 64, 240 boxes) is in the story case | case at 0x646 lists item 64 |

### Completing each mode (3)

| ID | Name | Shown to the player | Unlocks when (recommended) | Detected from |
|---|---|---|---|---|
| `story_complete` | Story Complete | Clear chapters 1-22 on one difficulty, Normal or higher | the game's own ending condition, on Normal or higher: for some difficulty d >= 1, all chapters 1-22 have a rank on d (the moment the game says "You have completed the entire story on ... difficulty") | rank bytes 0xf4 + 8*ch + 3 + d != 0xff for ch 1-22, d = 1-4 |
| `mercenary_for_hire` | Mercenary for Hire | Clear all 44 Mercenaries missions on Normal or higher | each mission 1-44 has been cleared on Normal, Professional, Hell or Extreme (any mix) | per mission m = 1-44: clear flag at 0x1f0 + 21*m set and a high score > 0 on some d = 1-4 (u32 at 0x1f0 + 21*m + 1 + 4*d); the same test the game uses to light that mission's difficulty jewel |
| `coin_shoot_complete` | Coin Shoot Champion | Take first place in Coin Shoot | a Coin Shoot score above the starting top score of 30,000 | first u32 of the top-5 table at 0x7f > 30000 |

## Unlock file

`{data}/home/Documents/achievements.json` (the launcher's saves folder), written by `re4-run`:

```json
{ "format": 1, "unlocked": { "difficulty_normal": 1797379200 }, "notified": ["difficulty_normal"], "progress": {} }
```

- Unix time of each unlock. `progress` is kept for the launcher (for example chapters cleared per difficulty, or
  missions cleared). It is optional and only for display.
- `notified` (since 2026-12-15): the unlocks whose notice was shown to the end. One that was cut off, or that came as
  the game closed, shows at the next start. A file without it (v1.0.0) counts everything in it as shown. v1.0.0 reads
  the new file too: it ignores the field.
- The file is written atomically: written to a temp file, then renamed.
- Unlocks are only ever added. Replacing the save with an older one, or selling a maxed weapon, removes nothing.
- `--import-save` sets the whole `Documents` folder aside. It must carry `achievements.json` over into the new folder.

## Detection

- Hook the entry of `Bio4_UserData::Save` 0x24340. On the next frame, parse `Documents/save6.dat` and check every
  achievement. Story and Leon results save with mask 0x22, Coin Shoot with 0x10, and a mission start with 0x20.
- Parse the save once at start-up as well. That covers imported saves and progress made before this feature.
- Instant hooks where it helps:
  - Weapon levels only reach the disk at the next mission start. For an instant unlock, also hook the shop's
    upgrade confirm `Bio4_CTTask_ShopCustSelConf::_Set_CustParam` 0x4dbd0 and read the weapon node.
  - Coin Shoot can use `_calcResult_CS` 0x5cc20.
- The max-level table is hard-coded from `item_tuneup_info.bin`, or read from that file at start. A level counts as
  maxed when it is >= the max (the P.M. Rifle has two Size rows at level 3; the game's rule gives 3).

## On screen (2026-12-15)

Design: `DESIGN-ACHIEVEMENTS-UI.md`; mocks approved by the user 2026-12-15. Code: `achievements_ui.rs` (drawing, list,
notice), `input.rs` (when, and the input), `lyt.rs` `taken` (what is at the top of the screen).

- **Notice**, top centre: 4 seconds, one after the other in the list's order; four or more at once are one notice with
  their number. It waits through cutscenes, movies, messages, loading, the pause menu, the controls picture and the
  results pages (their title is in its place: it shows on the page after), and while aiming or with the knife out. It
  never covers health: in gameplay it moves down, or waits, if something is in its place.
- What the start finds (an imported save) comes at once on the main menu.
- **Round button** above the wrench on the main menu opens the **list**: all 15, with the date, or how far along it is.
  Coin Shoot shows "Best" once there is a score of the player's own (the table starts with the game's five).

## Decisions (2026-12-11)

1. No "all weapons maxed" achievement: the seven per-weapon ones cover it.
2. `difficulty_beginner` removed. Beginner counts for nothing; `story_complete` stays, on Normal or higher.
3. Mercenaries: all 44 missions cleared, each on Normal or higher (`mercenary_for_hire`).
4. Coin Shoot: a score above 30,000.
5. Attache case: XL only.

## Built (2026-12-11)

- As above: the entry of `Bio4_UserData::Save` 0x24340 is hooked, the save is read at the next presented frame, at
  start and at the end of the run. The max-level table is hard-coded (numbers only).
- Not built: the instant shop hook (0x4dbd0) and the Coin Shoot hook (0x5cc20). Weapon levels unlock at the next
  save after the purchase (the next mission start or result); Coin Shoot saves its table at its own result.
- A Leon mission high score of 0 on a cleared run does not count (the game's jewel does not light either).
- The launcher never reads a port's own file, and its manifest (`recomplauncher.json`) has no section for achievements:
  see "RecompLauncher" below.

## RecompLauncher (2026-12-16)

The launcher shows a game's achievements when two things exist: a list on its site, which only the developer's account (or
a list maker) can make, and a game that reports unlocks while it plays. The second is built: `tools/re4-run/src/launcher.rs`,
our own client written from the public documentation of Recomp Achievements (docs/SPEC.md, channel version 1). It runs only
when the launcher starts the game (`RL_SESSION`).

- **Event names** are the 15 ids above. Unlocked just now: an event. Already in `achievements.json` or met by the save at
  start: the same event marked `earlier`, after `save_loaded`. The launcher keeps those as Casual, not Ranked.
- **A run a test switch plays** (`--key`, `--tap`, `--hold`, `RE4_TEST_CLEAR`) is reported as `casual`.
- The launcher may be slow, go away and come back: the game never waits for it, and unlocks wait until they can be sent.
- **Test mode, without the launcher:** `RL_ACH_TEST=tools/release/achievements-list.json` writes every event with its title to
  the console and to `rl_achievements_test.log`; a name that isn't in the list is marked PROBLEM.

### Making the list (the user, with their own account)

`tools/release/achievements-list.json` is the list in the launcher's format; a unit test keeps its names, titles and
descriptions equal to the game's. Points (5, 10, 25 or 50) and the "finishes the game" mark in it are a **proposal**.

1. In the developer hub (recompstore.com/hub), claim the recomp if it isn't yours there yet.
2. Open the List Builder, recomplauncher.com/achievements/make (or the hub: PC recomps, Achievements), and pick the game. Its
   id must be `rust-recomp-re4`, the one on its page.
3. Kind of list: code events ("the port's code fires them").
4. Add the 15, in this order. The event name must be exactly the id.

| # | Event | Title | Description | Points (proposed) | Mark (proposed) |
|---|---|---|---|---|---|
| 1 | `difficulty_normal` | Normal Cleared | Clear chapters 1-22 on Normal or higher | 25 | finishes the game (`win`) |
| 2 | `difficulty_professional` | Professional Cleared | Clear chapters 1-22 on Professional or higher | 25 | |
| 3 | `difficulty_hell` | Hell Cleared | Clear chapters 1-22 on Hell or higher | 50 | |
| 4 | `difficulty_extreme` | Extreme Cleared | Clear chapters 1-22 on Extreme | 50 | |
| 5 | `max_handgun` | Handgun Maxed | Upgrade every stat of the Handgun to the max | 10 | |
| 6 | `max_magnum` | Magnum Maxed | Upgrade every stat of the Magnum to the max | 10 | |
| 7 | `max_shotgun` | Shotgun Maxed | Upgrade every stat of the Shotgun to the max | 10 | |
| 8 | `max_rifle` | Rifle Maxed | Upgrade every stat of the Rifle to the max | 10 | |
| 9 | `max_tmp` | TMP Maxed | Upgrade every stat of the TMP to the max | 10 | |
| 10 | `max_mine_thrower` | Mine Thrower Maxed | Upgrade every stat of the Mine Thrower to the max | 10 | |
| 11 | `max_pm_rifle` | P.M. Rifle Maxed | Upgrade every stat of the P.M. Rifle to the max | 10 | |
| 12 | `attache_case_xl` | Room for Everything | Buy the XL attache case | 5 | |
| 13 | `story_complete` | Story Complete | Clear chapters 1-22 on one difficulty, Normal or higher | 10 | |
| 14 | `mercenary_for_hire` | Mercenary for Hire | Clear all 44 Mercenaries missions on Normal or higher | 50 | |
| 15 | `coin_shoot_complete` | Coin Shoot Champion | Take first place in Coin Shoot | 10 | |

5. If it asks for recomp versions: from the first release that has `launcher.rs` on (not 1.1.0). Leave icons out (a plain
   star) or pick built-in ones.
6. Send it. The launcher's team checks every list before it goes live; the achievements show on the page after that.

**Live since 2026-12-20:** the launcher's team approved the list as above (15, 295 points, Normal Cleared marked as the win):
recomplauncher.com/achievements/rust-recomp-re4. Checked with the real launcher on the PC the same day: an unlock the save
already had came in as Casual at start, a new one during play (TMP Maxed, at the next save) came in as Ranked, and only the
launcher's notice showed. Started afterwards without the launcher, the game's own list showed TMP Maxed too.

Why those marks: a game is "Beaten" when every `progression` one and at least one `win` is unlocked. Normal Cleared is the first
that comes with the end of the story, whatever the mix of difficulties. None marks a step on the way, so there is no
`progression`, and none can be missed (chapters and missions can be replayed).

### Two notices at once: decided (the user, 2026-12-17)

The launcher shows its own notice for each unlock and tells the game so (`quiet`: "the launcher shows the toast; the
runtime hides its own"). Decided: the game's notice hides unlocks while the launcher has said `quiet` on the connection
there is now (`launcher::quiet()`, used in `input.rs` `achievement_notice`).

- Checked when a notice would show, not when the unlock is found. Unlocks found at start wait for the main menu, seconds
  after the launcher's answer (it comes within a millisecond of `hello`), so nothing is held up and a launcher that never
  answers loses none of ours.
- An unlock hidden this way is written down as shown (`notified` in achievements.json), so a later run without the launcher
  doesn't show it as missed.
- Connection lost, no `quiet`, or no launcher (`RL_SESSION` unset): our notice as before. One already on screen when
  `quiet` comes plays to its end.
- Stay: the list on the main menu, and the test notices of `RE4_ACH_TEST`.

### Not stated in the documentation

- What `sdk` and `memory` in `hello` look like (text, number, true / false). We send `"re4-run/<version>"` and `false`.
- What `frame` counts. We send the number of frames presented, 0 at start.
- Whether a list of events expects `list_ok`. We send it with no rules and no leaderboards.

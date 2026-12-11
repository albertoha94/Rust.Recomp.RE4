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
{ "format": 1, "unlocked": { "difficulty_normal": 1797379200 }, "progress": {} }
```

- Unix time of each unlock. `progress` is kept for the launcher (for example chapters cleared per difficulty, or
  missions cleared). It is optional and only for display.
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
- RecompLauncher's manifest (`recomplauncher.json`) has no section for achievements, so the launcher doesn't list
  or read these yet.

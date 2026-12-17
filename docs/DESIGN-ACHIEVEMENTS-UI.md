# Achievements UI

**Status: approved by the user, 2026-12-15, ready to build.** "Use the mocks: a1b. a3 a4. B1 and c1 approved."

On 2026-12-11 the user turned down a popup draft with an "Achievement Popups" setting: RecompLauncher would show
achievements. On 2026-12-15: "I changed my mind, tell the game designer to implement the achievements UI." The old
draft's look wasn't kept, so this is a new design. The 15 achievements and their rules (`ACHIEVEMENTS.md`) don't
change. The launcher side (backlog item 11) is not part of this.

Two pieces: a **notice** when one unlocks, and a **list** of all 15 on the main menu. All sizes are landscape points
(480 x 320). Colors come from `palette.rs`, text uses the game's font, and shapes are drawn by the port.

## 1. The notice

**Look.** A plate at the **top centre**, the same place on every screen: [166, 4, 148, 34]. Medal on the left,
"Achievement unlocked" small in the accent color, the name under it in white. Same style as the actions bar (dark
see-through plate, orange underline).

**What else is at the top.** The notice never covers health, a message or a result.

| At the top of the screen | The notice |
|---|---|
| Leon's health and ammo (from x 320), the "?" icon, the scheme message and icon | clear of it, stays at y 4 |
| Ashley's health, a boss's health | if it overlaps the plate's place: the notice goes 4 points below it, same x |
| The game's messages and "Take ...?" | waits until they close, wherever they are on the screen |
| Action prompt ("Open", "Examine") | doesn't hold it back; if it overlaps, 4 points below it |
| Results (story, Mercenaries, Coin Shoot) | at y 4; if that covers a title, score or rank, it waits for the next screen |
| Main menu (Start and Continue) | at y 4: right of the logo (ends at x 119), above the first button (starts at y 75) |
| Any other menu with a title there | waits until a screen where the place is free |

- The place is chosen when the notice starts and never moves while it is up. If something then appears over it, it
  fades out (0.2 s) and shows again in full later.
- If the lower place would pass y 80 (bottom edge), it waits instead, so it never reaches the middle of the view.
- **To check when building:** no screenshot of Ashley's health, a boss's health or a results screen was at hand. Read
  their rectangles with the layout log (`lyt.rs`) and write them in `DEVELOPMENT.md`.

**Timing.** Fades in 0.3 s, stays 4 s, fades out 0.5 s. It takes no input and never pauses the game.

**When.** The port learns of an unlock when the game saves, so most notices come on a story, Mercenaries or Coin Shoot
result. Weapon and attache case ones come at the next mission start.

| What is on screen | The notice |
|---|---|
| Walking, results, main menu, other menus | shows at once, if its place is free (table above) |
| Aiming, scope, knife out | a new one waits until the weapon is down; one already up stays |
| Cutscene, movie, message, "Take ...?", loading | waits, then shows 0.5 s after it ends |
| Pause menu, inventory, controls picture, quit dialog, the list | waits until it closes |
| Window without focus | waits, and its time stops |

If something from the "waits" rows opens while a notice is up, it fades out (0.2 s) and shows again in full afterwards.
Aiming is the exception, as the table says.

**Several at once.** One at a time, in the list's order, 0.3 s apart. With four or more waiting, a single notice instead:
"5 achievements unlocked".

**Found at start-up** (an imported save, or progress made before this version): never one by one. The first time the
main menu is up, one notice: the normal one for a single unlock, else "5 achievements unlocked". Unlocks already in
`achievements.json` from v1.0.0 count as seen and show nothing.

**Sound.** The game's own item-taken sound, once per notice, through the game's own player (`Bio4_Sound::PlaySE`), so
volume and mute apply. If that sound isn't loaded at that moment, silent.

**No setting** to turn it off in this version.

## 2. The list

### Opening it

- A round button on the main menu above the game's wrench, the same size and style, with a medal: centre
  (428, 196). It shows on both main menus (Start, and Continue with a save), in the same place.
- The port draws it, but it acts like the game's buttons: the selection box reaches it with every device, and the
  mouse or a finger can press it. No name shows over it, like the game's own buttons (the user, 2026-12-16).
- **No new key or button**, so the F1 picture doesn't change. The box still starts on Start / Continue.
- Main menu only. Not from the pause menu in this version.

### What it shows

A 400 x 274 panel, 95 % dark as drawn, over the dimmed main menu.

- Title "Achievements", and "4 / 15" at the right with a thin bar.
- Five rows at a time, all 15 in `ACHIEVEMENTS.md`'s order. The order never changes with progress. A scroll bar at the right
  shows where the list is (the user, 2026-12-16; it replaces the two small arrows). It isn't there if all rows fit.

| Row | Medal | Text | Right side |
|---|---|---|---|
| Unlocked | lit, orange | name in white, what to do under it | date: "15 Dec 2026" |
| Locked, with progress | dark outline | name and text dimmed but easy to read | "4 / 22" and a thin bar |
| Locked, yes or no | dark outline | same | "Locked" |

Nothing is hidden or secret. Dates are in the player's own time zone. For unlocks found at start-up, the date is the
day they were found.

**Progress** comes from the current save:

| Achievement | Progress |
|---|---|
| Normal / Professional / Hell / Extreme Cleared | chapters, of 22 |
| The seven weapons | upgrade levels bought, of that weapon's total (Handgun 22); 0 if it isn't in the case |
| Room for Everything | none: "Locked" |
| Story Complete | best single difficulty, Normal or higher, of 22 |
| Mercenary for Hire | missions, of 44 |
| Coin Shoot Champion | "Best 12,400", no bar |

An unlocked row keeps its date even if the save now shows less.

### Controls

| Action | Keyboard | Mouse | Controllers | Touch (Deck) |
|---|---|---|---|---|
| Open | box + Enter / Space | left click | box + A (Cross on PS5) | tap |
| Move one row | W / S, arrows | hover | D-pad, left stick | - |
| Scroll | past the edge | wheel, drag the scroll bar | past the edge | drag the rows or the scroll bar |
| Jump five rows | Q / E, Page Up / Down | click the bar above or below its thumb | LB / RB (L1 / R1, L / R) | tap the bar there |
| Close | Esc, Backspace | right click, or click outside the panel | B (Circle on PS5) | tap outside the panel |

- A held direction repeats as in every menu: 0.22 s, then every 0.055 s. It stops at the first and last row.
- The selection box is always on a row and starts on the first. Rows do nothing when pressed, so the bar has no Select.
  Bar: **Move**, **Page**, **Back**, for the device used last.
- The pointer follows the usual rules: shown for the mouse, hidden for the controller until the right stick moves.
- **Scroll bar (2026-12-16, user):** the thumb stays under the pointer where it was taken, also outside the bar, and the list
  goes to the nearest row. A press on the track goes one page, once. A press that began on the bar never closes the list.
- **Sound (2026-12-16, user):** the list scrolling, and its box moved by keys or the controller, play the game's list sound, at
  most one a game step, none at the ends. The box following the mouse is silent.
- Touch never changes the prompts (backlog item 8).
- The panel fades in and out in 0.2 s. Opening, moving and closing play the game's own select, move and back sounds.
- The press that opened it must be released before it can do anything else. B / Esc here never opens the quit dialog.
- The main menu gets no input while it is open; closing puts the box back on the round button.
- Losing focus or unplugging the controller leaves it open.

## 3. What `achievements.rs` has to provide

1. **New unlocks as a queue.** `check_and_log` only prints them today. The UI needs each new id, and whether it was
   found at start or in play.
2. **What has been shown.** An optional `"notified": [ids]` in `achievements.json`, written when a notice has finished.
   A notice missed by closing the game then shows at the next start, as a start-up one. If the field is missing (a
   v1.0.0 file), everything already unlocked counts as shown. `carry_over` and `merge` must keep it.
3. **The list's data**, kept in memory and refreshed after each check, never read from disk per frame: id, name, text,
   unlock time, progress (current and maximum).
4. **Two new counts:** weapon levels (each level capped at its max, summed) and Story Complete's best difficulty. The
   others are in `progress()` already.

With no readable save, the list still opens: unlocks from the file, progress at 0.

## 4. Testing without finishing the game

- New switch **`RE4_ACH_TEST=F:id[,id...]`**: at presented frame F, show the notices for these ids as if just unlocked.
  `start:id,...` does the start-up case. It never writes `achievements.json`.
- The list: a scratch `--home` with a written `achievements.json` (none, some, all 15) and a copied save.
- The real path: a scratch save with a Coin Shoot top score above 30,000 and no unlock file gives one start-up notice.

Check:

1. One, three and five at once; start-up with one and with five; a v1.0.0 file shows nothing.
2. Each row of the "When" table, 60 and 20 fps, and the game closed while a notice waits.
3. The list with 0, some and 15 unlocked; first and last row; every device (`RE4_DEVICE`), mouse, wheel, and touch on
   a Deck.
4. Esc / B closes the list and doesn't open the quit dialog; the box returns to the round button.
5. The round button on the Start and Continue menus, with "Control scheme changed." showing.
6. Text fits: "Mine Thrower Maxed" and the longest description at `--scale=1` and on the Deck.
7. Recording: the notice shows in a screen recording.
8. Each row of the "at the top" table, with a screenshot: an Ashley chapter (chapter 7), a boss with a health bar
   (Gigante, chapter 4), a message, a results screen, both main menus, and a scheme change at the same time.

## 5. Mocks

In `build/mock/next-release/` (git-ignored: they contain game pictures).

- **Approved:** `a1b-notice-play-top` (notice), `a3-menu-button` (round button), `a4-list-keyboard` (list).
- **Same designs in other states:** `a2-notice-several`, `a3-menu-button-continue`, `a5-list-xbox`.
- **Not chosen, don't build:** `a1` notice at the bottom right, `a3b` wide "Achievements" button, `a4b` stone rows.
- **Not drawn:** a "Locked" row (Room for Everything) and Coin Shoot's "Best 12,400". Both use the right column's text
  style.

## 6. Measurements from the mocks

Points, [x, y, w, h]. Exact shapes and colors: `build/mock/next-release/assets/mock.js`, written in the port's own
shapes. "cy" is a text's vertical centre.

- **Notice:** [166, 4, 148, 34] on every screen. `INK` 50 %, 1-point `ACCENT_HI` underline. Medal centre (x+19, y+14.2), radius 9.2. Text at x+36: size 13 `ACCENT_HI` at y+9.8, size 17 `WHITE` at y+23; a
  single line is size 17 at y+16.5.
- **Round button:** centre (428, 196), radius 25.2, box [402.8, 170.8, 50.4, 50.4], ring (0.80, 0.51, 0.30). Medal
  centre (428, 193.8), radius 12.6.
- **List:** screen dimmed with `INK` 60 %. Panel [40, 20, 400, 274], `INK` 95 %, `ACCENT_HI` line top and bottom. Title
  size 17 at (56, cy 34); "4 / 15" size 14, right edge 424; its bar [323.6, 32.5, 70, 3]; divider at y 46.
- **Rows:** [56, 57 + 45.5 x i, 368, 42]. Medal centre (77, +18.2), radius 11.5. Name size 15.5 at (99, +13.5), text
  size 12.5 at (99, +29.5). Right column ends at 416: date or "Locked" at +20.5, count at +15.5, bar [356, +26, 60, 3].
  Locked: `WHITE` at 78 % (name) and 66 % (text).
- **Scroll bar** (mock `build/mock/achievements-scroll/`, approved 2026-12-16): track [431, 57, 5, 224], radius 2.5, `ACCENT` x 0.30.
  Thumb 224 x 5 / rows high (74.67; at least 24), `ACCENT_HI` to `ACCENT`, dragged `CORNER` to `ACCENT_HI`. Touch area
  [427, 52, 25, 234].
- **List's actions bar:** [4, 298, 164.3, 18] for the keyboard, [4, 298, 144.7, 18] for Xbox; other controllers fit
  their own labels.

The quit dialog and the zoom hint are measured in `DESIGN-BACKLOG.md`, items 2 and 7.

# Design backlog

Review of 2026-12-15, against the source at 065eda1 (v1.0.0). It compares `DESIGN-CONTROLS.md`, `ACHIEVEMENTS.md`,
the README, the handoffs and `DEVELOPMENT.md` with what the code does now.

**The user approved items 1-10 on 2026-12-15. Items 11-14 wait.** Decided with that:

- Item 1 goes on its own branch and needs the user's playtest before release.
- Item 4: the game pauses on focus loss, and when the last controller disconnects.
- Item 5: right click does nothing on the main menu.
- Item 8: Deck taps work in menus and never change the prompts.
- Item 9: `options.txt` for the Mac and Deck packages.
- Items 2 and 7: mocks `b1` and `c1` approved the same day. Ready to build; measurements are under each item.
- Waiting (user, 2026-12-16: "Release without it"): on the Steam Deck the trackpads aim while L2 is held. Now
  `input.rs` `mouse_aiming` takes the mouse only with its right button held or the knife out. First check with a hand on
  the Deck that the trackpad's moves reach the game in gameplay (captured mouse); not known yet.
- Added: an achievements UI in the game, mocks approved the same day, see `DESIGN-ACHIEVEMENTS-UI.md`.

The rest of this page is the review as it was approved. "Rule" means the user had already decided it for every port.
Items marked **mock** need a `designer-ui-ux` mock approved by the user before any code. This was a source review: the
game was not run. Deck symptoms come from the 2026-12-14 test notes.

## Summary, by value to the player

| # | Item | Platforms | Size | Decided? | Mock | Recommended |
|---|---|---|---|---|---|---|
| 1 | Mouse aim in proportion to the mouse | all | large | Rule | no | next, held back if it isn't good |
| 2 | Quit asks first | all | small-medium | Rule | approved | next |
| 3 | Full screen and sharpness on Deck and Mac | Linux, macOS | small | needs a yes | no | next |
| 4 | Leaving the window pauses the game | all | medium | half: pointer is a rule, pause is new | no | next |
| 5 | Right click goes back in menus | all | small | Rule | no | next |
| 6 | "Press any key" takes any key | all | small | needs a yes | no | next |
| 7 | Scope zoom shown while scoped | all | small | Decided 2026-12-10 | approved | next |
| 8 | Touchscreen taps don't change the prompts | Deck | small | open question | no | next |
| 9 | Options file for the Mac and Deck packages | macOS, Linux | small-medium | needs a yes | no | next |
| 10 | Documentation and release text | - | small | chores | no | next |
| 11 | Achievements shown by RecompLauncher | Windows first | medium | wanted; needs outside steps | no | later |
| 12 | Movies on macOS and Linux | macOS, Linux | large | needs a yes | no | later |
| 13 | Actions bar in the agreed order | all | small | Rule | **yes** | later |
| 14 | Settings screen inside the game | all | large | needs a yes | **yes** | later |
| - | Combine on Switch controllers | - | - | - | - | no change |

## Recommended for the next release

### 1. Mouse aim in proportion to the mouse

- **Player gets:** the aim goes as far as the mouse moved. A fast flick no longer falls short.
- **Now:** the mouse's *speed* tilts the game's virtual stick (`input.rs:422`, `:500-510`). Full tilt is reached at
  120 points a second (`MOUSE_FULL_SPEED`, `input.rs:202`), about 405 pixels a second at 1080p. Anything faster is
  clamped (`input.rs:423`), so that movement is lost; under 5 % tilt nothing moves. `HANDOFF-THIRD-PERSON-SHOOTER.md`
  section 4 explains the choice. It doesn't meet rule 2 of `DESIGN-CONTROLS.md`.
- **Proposed:**
  - While aiming (gun, scope, or knife out), add the mouse's counts straight to the player's aim angles at each game
    step, instead of tilting the stick. Keep the game's own up / down limits.
  - Angle = counts x a base rate x the game's own aim speed (Firearm for the gun and scope, and, since the user's playtest, the knife too,
    five steps each), x the scope's current field of view / the normal one, so a zoomed scope turns finer.
  - Counts not yet used wait for the next step: none dropped, none used twice. Clear them when aiming starts or ends.
  - At 60 and 40 fps the in-between frames blend the new angle as they do the camera today.
  - W A S D and the controller sticks keep driving the virtual stick exactly as now.
  - If the aim angles can't be written safely, stop and report; don't ship a half version.
- **Main risk:** finding the right angles; the laser, the camera and the shot must stay together. The user has played
  the current feel, so this needs their own hands before release.
- **Test:** scripted `MouseMove` with the same total over 5, 20 and 60 frames ends at the same angle (within 2 %), at
  `--fps=20` and `60`. Aim speed Very Slow to Very Fast changes the angle in order. Dot and bullet hole agree. Scope at
  each zoom step. Keys and stick unchanged.

### 2. Quit asks first (mock approved 2026-12-15)

- **Player gets:** one wrong press of B or Esc on the main menu no longer closes the game.
- **Now:** Back on the main menu sets `window.quit` at once (`input.rs:1054-1060`). On a Nintendo controller B is the
  bottom button, where Xbox has A; `DEVELOPMENT.md` (2026-12-10) notes that it looks like a crash.
- **Proposed:**
  - B / Esc / Backspace on the main menu opens "Quit game?" with No and Yes, over the dimmed menu. The box starts on No.
  - Left / right or the mouse moves the box; A / Enter / Space / left click selects; B / Esc / Backspace / right click
    means No. The press that opened it must be released before it can answer it.
  - It fades in and out (0.2 s), uses the game's own move / select / back sounds, and its bar shows Select and Back.
  - While it is open the menu under it takes no input. Focus loss leaves it open.
  - The window's close button, Alt+F4 and Cmd+Q still close at once.
- **Mock:** `build/mock/next-release/b1-quit-keyboard.png` (approved); `b2-quit-switch.png` is the same with a
  controller. Shapes and colors: `quit()` in `assets/mock.js` there. Landscape points, [x, y, w, h]:
  - Screen dimmed with `INK` 60 %. Panel [140, 112, 200, 96], `INK` 95 %, 1-point `ACCENT_HI` line top and bottom.
  - "Quit game?" size 21, `WHITE`, centred on (240, 133). Divider [156, 148, 168, 1], `ACCENT_HI` 50 %.
  - No [156, 161, 78, 30], Yes [246, 161, 78, 30]: corner 3, 1-point `ACCENT_HI` to `ACCENT` edge, dark fill. Text
    size 18, `WHITE`, centred at y 175.5. The usual selection box goes around the chosen one.
  - The new round achievements button shows dimmed behind it, like the wrench. The mock was drawn without it.

  | Device | Bar (from x 4, y 298, 18 high) | Pointer |
  |---|---|---|
  | Keyboard and mouse | Enter Select, Esc Back | shown when the mouse was used last |
  | Xbox, Steam Deck | A Select, B Back | hidden until the right stick moves |
  | PS5 | Cross Select, Circle Back | same |
  | Switch | A Select, B Back, as printed on the controller | same |
  | Deck touchscreen | a tap presses No or Yes; the bar doesn't change | none |

- **Main risk:** low; input leaking to the menu underneath.
- **Test:** every device: open, No, Yes, back out; hold B for two seconds (opens once, doesn't answer); with and
  without a save (Start and Continue menus).

### 3. Full screen and sharpness on Steam Deck and Mac

- **Player gets:** no desktop panel over the picture on the Deck, and a sharper picture on the Deck and Mac.
- **Now, full screen:** Linux uses the Windows method, a borderless window one pixel taller than the screen
  (`window.rs:421-430`). That exists for Windows screen recorders. KDE likely doesn't treat it as full screen, so its
  panel stays on top. macOS already uses the system's full screen (`window.rs:407-414`).
- **Now, sharpness:** the scale comes from the display mode's size (`window.rs:379`, `gfx.rs:33`, `:718-721`).
  - Mac: that is points, not pixels. The M1's log shows scale 3 while the window is 2880 x 1800 pixels, which the rule
    puts at 6.
  - Deck: 2 recorded, while 1280 x 800 gives 3. Likely the panel reports itself as portrait (800 x 1280 gives 2) or
    desktop scaling is on; check the log.
- **Proposed:**
  - Linux: use SDL's own full screen, as on macOS. Alt+Enter toggles it and restores the window's size and place.
    Windows keeps its method (rule 12, recording).
  - Auto scale: use the display's real pixels (size x pixel density), longer side as the width. Deck gives 3, the M1
    gives 6. `--scale=N` still wins.
  - If the M1 can't hold full speed at 6, cap Auto at the highest scale that does, and write down the number.
- **Main risk:** speed on the M1 and the Deck; the first frame after switching on Linux.
- **Test:** Deck Desktop Mode: no panel, Alt+Enter both ways, a screen recording moves. Gaming Mode: starts and fills
  the screen. Both: the `render scale:` line, and "game speed" at 95 % or better in a chapter. Windows: 1080p still
  gives 4, and repeated screen grabs still differ.

### 4. Leaving the window pauses the game

- **Player gets:** Alt+Tab, a notification or a dead controller battery no longer gets Leon killed.
- **Now:** focus loss clears the keys and frees the mouse (`input.rs:1342-1364`), but the game plays on. The same pass
  then asks for the mouse again, because capture only looks at gameplay (`input.rs:513-515`). Controllers also keep
  driving the game in the background (`window.rs:99-102`), left over from RE:VS's Local Match. The right stick isn't
  reset on focus loss or unplugging (`input.rs:1351`, `:1368`), so the menu pointer can drift.
- **Proposed:**
  - On focus loss in gameplay: free and show the pointer, and open the game's own menu (the `MENU` bit, as Tab does),
    which pauses. Ask once; if the game refuses it at that moment, ask again at each step until it opens, focus
    returns or gameplay ends.
  - Unplugging the last controller in gameplay, when it was the device in use, does the same.
  - Capture the mouse only when the window has focus. Coming back leaves the menu open; the player closes it.
  - Without focus, ignore controllers. Reset both sticks and triggers on focus loss and on unplugging.
  - Cutscenes, movies and menus carry on as now.
  - Runs with `RE4_HIDDEN=1` or `--frames` never pause from this.
- **Decision:** the pointer part is rule 1. Pausing is new: recommended yes. The cost is that nobody can play with a
  controller while typing in another window.
- **Main risk:** breaking scripted tests; the menu opening during a forced event.
- **Test:** Alt+Tab while walking, aiming, scoped, reloading, with the knife out and in a cutscene; unplug in the same
  states; the pointer is free each time and nothing is stuck on return.

### 5. Right click goes back in menus

- **Player gets:** menus work with the mouse alone.
- **Now:** Back is only Esc, Backspace and B (`input.rs:1053`); a right click in a menu only sets the aim flag
  (`input.rs:1290-1293`). The back arrow is hidden and can't be clicked, so a mouse player has no way back.
- **Proposed:**
  - A new right press in a menu does what Esc does: back, a dialog's No, or cancel in "Take ...?".
  - It never skips a cutscene or message: players often still hold right when one starts. A right button held from
    gameplay counts for nothing until released.
  - On the main menu it does nothing, following the user's RE:M3D choice ("right click never quits", 2026-12-09).
  - The bar keeps showing Esc.
- **Main risk:** low.
- **Test:** right click on each menu and dialog; hold right through the start of a cutscene and into the inventory.

### 6. "Press any key" takes any key

- **Player gets:** the title does what it says. Start works.
- **Now:** only Enter, Space, A and a left click work (`input.rs:1027-1040`). Start only presses an OK button
  (`input.rs:1071-1078`).
- **Proposed:** while the line is showing (`lyt::title_tap`), any new key or controller button goes on. Except: Shift,
  Ctrl, Alt, the Windows / Cmd key, Print Screen, the volume and media keys, Alt+Enter, and the Guide button. Sticks
  don't count. The press is spent, so it does nothing on the menu that follows (Esc must not open the quit dialog).
- **Main risk:** low; that carried-over press.
- **Test:** E, Esc, F1, Start, B, View and a D-pad press each open the main menu and nothing more.

### 7. Scope zoom shown while scoped (mock approved 2026-12-15)

- **Player gets:** can see that the scope zooms, and how.
- **Now:** zoom works (`input.rs:671-685`, `:1412-1415`) and is on the F1 picture, but gameplay draws no bar
  (`input.rs:1207-1229`) and the bar has no zoom action (`actions.rs:125-148`). `DESIGN-CONTROLS.md` says "Show the
  zoom on the actions bar while scoped" (2026-12-10). It was never built.
- **Proposed:** while `player::scoped()`, the bar shows one action, "Zoom": a mouse wheel, or the right stick up / down
  for the controller in use. It fades in and out (0.2 s) and goes when the scope is lowered.
- **Mock:** `build/mock/next-release/c1-zoom-mouse.png` (approved); `c2-zoom-pad.png` is the same with a controller and
  `c3-zoom-devices.png` shows every device. Shapes: `wheel` and `stick` in `assets/mock.js` there. Landscape points:

  | Device | Bar [x, y, w, h] | Symbol |
  |---|---|---|
  | Keyboard and mouse | [4, 298, 46.6, 18] | mouse 10 x 14 with its wheel lit |
  | Xbox, PS5, Switch, Steam Deck | [4, 298, 50, 18] | right stick, 13.4 across, "R", as on the F1 picture |

  - The bar's usual style: `INK` 50 %, 1-point `ACCENT_HI` underline, symbol from x 10, centred at y 306.5. Then 3 points
    and "Zoom", size 13, `WHITE`.
  - An up and a down arrow, 4.6 x 3.6, right of the symbol: x 11.4 (mouse) or 14.8 (stick) from its left edge, tops at
    5 above and 1.4 below its centre.
- **Main risk:** low; covering the scope's view.
- **Test:** rifle (chapter 8 save): all five devices with `RE4_DEVICE`, zoom in and out, lower, reload, get hit.

### 8. Touchscreen taps don't change the prompts (Deck)

- **Player gets:** tapping the Deck's screen doesn't flash "Control scheme changed." or show keyboard keys.
- **Now:** SDL turns a tap into a mouse click, and `window.rs:242` doesn't look at where it came from. Every click sets
  the keyboard scheme (`input.rs:1307-1308`). Open question since 2026-12-13.
- **Proposed:** recognise taps by SDL's touch mouse id. In menus a tap presses what it touches, but the prompts and the
  scheme stay as they were, and no pointer is drawn for it. In gameplay taps do nothing.
- **Main risk:** low; taps under Steam in Gaming Mode may arrive as a real mouse.
- **Test:** Deck, Desktop and Gaming Mode: tap menu entries, scroll a list by finger, tap in gameplay. A USB or
  Bluetooth mouse still switches the scheme.

### 9. Options file for the Mac and Deck packages

- **Player gets:** volume, laser color, graphics, frame rate and scale without a terminal.
- **Now:** these are only start options. On Windows the launcher's settings pass them; the packages only hand on
  command-line arguments (`tools/release/unix/launcher.sh:254`), and an app opened from Finder gets none.
- **Proposed:** `launcher.sh` creates `options.txt` in the data folder at first start, with every option commented out
  and explained in one line, and passes the lines that are switched on to `re4-run`. Command-line options win. Accept
  only lines starting with `--`, pass each as one argument, and never run the file as shell. An update never
  overwrites it. README and the Mac's "Read me first" say where it is.
- **Main risk:** low; odd line endings and spaces.
- **Test:** volume 0, blue laser, windowed, an unknown line, Windows line endings, no file, an existing file kept.

### 10. Documentation and release text

- `tools/release/notes/header.md:1` and `README.md:91`: setup time per system. Windows several minutes, a Deck about
  30, an M1 Mac about 45.
- `README.md:145-149`: name the packages SDL3 needs to build on Linux. Take the list from the Deck's `claude-build`
  box and try it in a clean one.
- `README.md:44`: say movies are Windows only for now (`movie.rs:62-65`).
- `README.md:46` and the v1.0.0 notes: achievements are recorded in a file; the launcher doesn't show them yet.
- Update the stale docs listed below.
- **Already done:** `.gitattributes` has LF for `*.sh` and `tools/release/unix/**`. Drop this chore.

## Better later

### 11. Achievements shown by RecompLauncher

- **Player gets:** the 15 achievements in the launcher instead of only in a file.
- **Now:** `achievements.rs` writes `Documents/achievements.json`. Nothing in the source talks to the launcher. Its docs
  (checked 2026-12-11) say it never reads a port's own file: the game must link the Recomp Achievements C library and
  send named events, and the list must be made in the launcher site's List Builder.
- **Proposed:** link the library; send one event per unlock, using our ids as names; report unlocks already in the file
  as earlier ones. Keep the file. No popup of our own (user, 2026-12-11).
- **Why later:** the list has to exist on the launcher's site first, which only the user can arrange.
- **Size, risk:** medium; a new dependency on three systems, and an outside service.
- **Test:** the library's test mode and log on a copied save; then one real unlock in the launcher; no effect without it.

### 12. Movies on macOS and Linux

- **Player gets:** the game's four movies; today they are skipped on Mac **and Deck**.
- **Now:** `movie.rs:62-65` always fails outside Windows.
- **Proposed:** macOS first, with the system's own decoder (AVFoundation); then Linux, with the system's FFmpeg or
  GStreamer loaded only if present, else skip as today. Bundle no decoder.
- **Why later:** large, two separate pieces of work, and skipping them doesn't block play.
- **Test:** each movie through `RE4_MOVIE`, sound in step, skip with every device, volume and `--no-movies`.

### 13. Actions bar in the agreed order (mock)

- **Now:** Select, Back, Help, OK, item actions, Page / Mode (`input.rs:1117-1141`). Rule 5 says Move, Change / Adjust,
  Select, Details, Back / Quit last, and there is no Move.
- **Proposed:** Move, Page / Mode, Select / Next, OK, item actions, Help, then Back / Skip / Quit. Check that the
  longest bar (inventory item menu) still fits.
- **Why later:** players are used to the current one, and it's cosmetic.

### 14. Settings screen inside the game (mock)

- One page for volume, laser color, graphics, frame rate, scale and full screen, on every system. It would replace
  item 9's file for most players. Large: new menu code, saved settings, and a rule for when the launcher's settings win.

### No change: Combine on Switch controllers

Combine is printed X in the item menu (`input.rs:215`), and the bar shows X. Only gameplay swaps X and Y. The label and
the button agree, and the user approved the layout on a real Switch Pro (2026-12-10). Recommended: leave it.

## Stale docs

| Doc | Says | Now |
|---|---|---|
| `DESIGN-CONTROLS.md` rule 11 | Ashley's button still shows | hidden (`lyt.rs:167`) |
| `DESIGN-CONTROLS.md` "Scope zoom" | any wheel turn steps the zoom; stick repeats at 0.25 s | wheel up in, down out (`player.rs:164`); 0.35 s (`input.rs:198`) |
| `DESIGN-CONTROLS.md` "Controllers tested" | PS5 not tested on the controller | tested 2026-12-10, as the README says |
| `ACHIEVEMENTS.md`, `DEVELOPMENT.md` 2026-12-11 | waiting for a launcher manifest section | the way in is the Recomp Achievements library (item 11) |
| `HANDOFF-THIRD-PERSON-SHOOTER.md` sections 1, 5, 6 | knife on B; F again slashes; the wheel presses the zoom button | knife on LB; F / LB again puts it away; zoom goes by direction |
| `HANDOFF-MESSAGE-WINDOWS-AND-LISTS.md` section 2 | repeat 0.4 s / 0.15 s; 10-frame drag, 4 held; wheel ignored in gameplay | 0.22 s / 0.055 s; 4 and 3 frames; wheel zooms the scope |
| `HANDOFF.md` | end of session 1: uncommitted changes, Q / R pages, first commit to decide | history only; mark it so at the top |
| README "Options", `--scale` | picked from your screen | wrong on Mac and Deck until item 3 |

## Questions for the user

1. Item 1: change the mouse aim now, with your own playtest before release? Recommended: yes.
2. Item 4: pause when the window loses focus or the last controller disconnects? Recommended: yes.
3. Item 5: right click does nothing on the main menu, or opens the quit dialog? Recommended: nothing.
4. Item 8: taps work but never change the prompts? Recommended: yes.
5. Item 9: an options file now, with a settings screen later? Recommended: yes.
6. Item 11: will you set up the list on RecompLauncher's site?

## Order of work once approved

1. Items 2 and 7 and the achievements UI: mocks approved 2026-12-15, can start.
2. Items 3, 4, 5, 6, 8, 9 and 10 can start straight away. Item 1 goes on its own branch, so it can be held back.
3. Full test on Windows, Mac and Deck; the user playtests the mouse aim; then the release.

No item adds a gameplay key, so the F1 picture doesn't change. Right click in menus goes in the README's controls table.

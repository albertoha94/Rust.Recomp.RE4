# Settings screen

**Approved by the user on 2026-12-19, from the mocks in `build/mock/settings`** (they still say "PC settings": the name is
now "Recomp settings"). Decided: inside the game's Options in both menus; pause menu = mock 2A (five buttons closer together);
start options win and the row says so, with "As set in the game" first in the launcher's lists; the game remembers window or
full screen; Graphics and Sharpness after a restart; the case, count and money are hidden while the page is open.

**Status: built 2026-12-20** (`DEVELOPMENT.md`, "Recomp settings"), tried by the user on Windows 2026-12-20. The "To check" points below are
answered there.

**Added 2026-12-27:** "Customize controls" beside "Reset to defaults" opens a second page on the same panel (`DESIGN-REMAPPING.md`). Reset puts back the settings of this page only, never the buttons.
Left and right go between the two buttons; down from the volume goes to the left one.

One page inside the game for the port's own settings, on every system. No text file or launcher needed.
Read from the source at 2bce017; the game was not run. "To check" marks what the source doesn't prove.
Sizes are landscape points (480 x 320).

## 1. What goes in

Six rows and a button, in this order. The line at the bottom of the panel explains the row with the box.

| Row | Kind | Values (default in bold) | Works | Bottom line |
|---|---|---|---|---|
| Full screen | switch | **On**, Off | at once | Alt+Enter switches too. (Mac: Option+Return. Controller: "Fill the screen, or play in a window.") |
| Graphics | arrows | **Upscaled**, Original | after a restart | Upscaled: sharper images made by the setup. Original: as on the iPhone. |
| Sharpness | arrows | **Auto**, shown as "Auto (4x)"; 1x to 8x | after a restart | Auto fits your screen. Lower it if the game is slow. |
| Frame rate | arrows | 20, 40, **60 fps** | at once | 20 is the original. The game's speed stays the same. |
| Laser color | arrows | **Red**, Blue, Green, Yellow | at once | The beam and the dot when you aim. |
| Overall volume | slider | 0 to **100 %** | at once | Music, effects and movies together. |
| Reset to defaults | button | | section 5 | Puts every setting on this page back. |

**Overall volume and the game's Sound page.** Sound has music and effects, and stays. This one is the level of everything,
movies included, which the game lacks. The user asked for it in the launcher (2026-12-11) and it is in item 14's list.

### What the code allows

| Setting | From the code |
|---|---|
| Full screen | `window.rs` `toggle_fullscreen` does it live today. |
| Overall volume | `audio.rs` `pump` reads `h.audio.volume` at each mix: live. |
| Laser color | The color is read at each draw. The dot's recolored copies (`laser.rs` `COPIES`) must be dropped on a change. |
| Frame rate | Fixed at start now (`FPS`). 40 to 60 only changes a count. From or to 20 also needs blending switched: it isn't set up at all at 20 (`interp.rs` `setup`), and left on at 20 it shows the picture one step late. **To check:** a switch in a mission. |
| Sharpness | Sets the size of the game's picture buffers, made once (`uikit.rs`, `gfx.rs`). Live means making them again, with risk. Restart in this version. |
| Graphics | Images are swapped as the game uploads them (`textures.rs` `on_upload`); those already loaded would stay. Restart. |

### What stays out

| Option | Why |
|---|---|
| `--no-movies` | Any movie can be skipped with a key. Stays in the launcher and on the command line. |
| `--upscale=off`, `--mute` | Original and Overall volume 0 cover them. |
| `--controller=N` | Rare. The game follows the controller in use. |
| `--home`, `--import-save`, `--no-shortcut`, `--player`, test options | Needed before the game starts, or not for players. |
| Aim speeds, inverted aim, icons, music, effects, language | The game's own Options has them. |

## 2. Where it opens

- **A new entry, "Recomp settings", in the game's Options**, beside Sound and Controls, from the main menu **and** the pause menu.
  Players already look there, so there is one Options with one more page, not two places.
- **Main menu > Options:** Language moved into "Get more"'s place (`lyt.rs` `title_options`), so its old place should be
  free. The entry goes there. **To check** on a real screenshot.
- **Pause menu > Options:** it also has Retry. **To check:** where the entry fits; no picture was at hand.
- The entry looks like the game's buttons next to it. The box still starts where it does today (Sound in the pause menu).
- No new round button on the main menu, and **no new key**, so the F1 picture doesn't change.

**Look:** the port's panel, as the achievements list: dark, orange lines, over the dimmed Options menu. It
behaves like the game's options pages (same steps, same sounds), so there is nothing new to learn.
The text is English, as in the achievements list.

## 3. The screen

Starting measurements; the mock may move them.

- Panel [40, 20, 400, 274], title "Recomp settings" and a divider at y 46, as the list.
- Six rows, 28 high, one every 30, from y 52. Name on the left, value on the right.
- "Reset to defaults" under them, then a divider and the bottom line.
- Arrows at least 28 x 28 to touch, dimmed at the first and last value (no wrapping round).
- Laser color shows a short beam and dot in that color beside its name.

| State | What it shows |
|---|---|
| Normal | name and value in white |
| Waiting for a restart | the new value, with "after a restart" small in the accent color under it. Gone if the old value is chosen again. |
| Set from outside (section 5) | row dimmed, the value in use, and where it was set under the name. No arrows. |
| Everything at its default | "Reset to defaults" dimmed |
| Couldn't save | bottom line: "Couldn't save. These settings last until you close the game." |

- Closing with a change that waits asks nothing. The port doesn't restart itself: the Mac app and the launcher start it
  in their own ways.
- It fades in and out in 0.2 s. The Options menu under it gets no input.
- Closing puts the box back on "Recomp settings".

**With other things on screen:** "Control scheme changed." and its icon draw over the panel, as on the list. Achievement
notices wait until it closes. In a mission the game stays paused under it. Focus loss or unplugging a controller leaves it
open, with the pointer free.

## 4. Input

As the Options pages (`DESIGN-CONTROLS.md`, "Options pages") wherever it can be.

| Action | Keyboard | Mouse | Controllers | Touch (Deck) |
|---|---|---|---|---|
| Move a row | W / S, up / down | hover | D-pad, left stick | - |
| Change | A / D, left / right | click an arrow or switch, drag or click the slider, wheel | D-pad, left stick | tap, drag the slider |
| Flip a switch, press Reset | Enter, Space | left click | A (Cross) | tap |
| Back | Esc, Backspace | right click, click outside the panel | B (Circle) | tap outside |

- **The box** is one per row and starts on the first row that can be changed. It skips dimmed rows, with every device, and
  stops at the ends.
- **Held up / down** repeats after 0.22 s, then every 0.055 s. **Held left / right** repeats on the slider only, 5 %
  a step; arrows and switches take one step a press.
- **Moving never changes a value:** up / down win over left / right, and a direction held since before the box moved or
  the page opened does nothing until let go.
- **Pointer:** hidden when opened with a controller, shown once the right stick moves. It takes the box only while it
  moves: a D-pad choice stands even with the pointer over another row.
- A on arrows or the slider does nothing, unless the controller's pointer is on them: then it clicks or holds the knob.
  The Deck's right trackpad press is that click.
- The press that opened the page must be let go before it counts. Esc here never opens the quit dialog.
- Taps never change the prompts.
- **Sound:** the game's own: move, change, back. The slider uses the lists' scroll sound, heard at the new volume.

**Actions bar:** Move, then Adjust (slider), Change (arrows, switch) or Select (Reset), then Back. All exist already in
`actions.rs`, with each device's labels.

## 5. Saving, and who wins

**The rule for players: "The game uses what you chose here. Anything set outside the game wins, and its row says where."**

1. Command line, launcher and `options.txt` (all three reach the game as start options).
2. This screen.
3. The defaults.

Among start options the last one wins, as today, so the command line beats `options.txt`.

- **Why not "the last change wins":** the launcher passes its settings at every start, so a change made here would be undone at the
  next one with no explanation.
- A row set from outside says "Set in RecompLauncher", "Set in options.txt" or "Set at start". The game can't tell the
  three apart today: `RECOMPLAUNCHER=1` gives the first; `launcher.sh` must pass on which options came from the file.
- **Full screen is the exception:** never dimmed, because Alt+Enter always works. It shows the window as it is now. If the
  start is set from outside, the text under the name says so: "Starts in a window: set in RecompLauncher".
- **Alt+Enter, Option+Return and the Mac's green button** update the row and are saved too (question 3).

**The file:** `settings.json` in the save folder (`--home`), beside `Documents`, not in it. The launcher's saves and
`--import-save` only take `Documents`, so Sharpness doesn't follow a save to another screen.

- Only values that aren't the default are written. A missing, broken or unknown value means the default, for that row only.
- Written about a second after the last change, and at once on closing the page or the game. Written to a second file and then
  swapped in, so a crash can't leave half of it.
- Test runs (`--frames`, scripted, `RE4_HIDDEN=1`) don't read or write it, unless a test asks.
- If a setting stops the game from starting: delete the file, or use e.g. `--scale=1`. Goes in the README.

**Reset to defaults** sets all rows that aren't set from outside, at once and without asking. Graphics and Sharpness then
wait for a restart if they changed. The box moves to the first row, because the button dims.

**options.txt** keeps working where it exists, and still wins. New installs no longer get one: this screen replaces it. The
README and the Mac's "Read me first" change with it.

**The launcher** passes nothing for its default choices, so "Red" there can't override "Blue" here. Change each list in
`recomplauncher.json`: first choice "As set in the game" (passes nothing), then every value passed openly, the default
too. That needs `--fullscreen` and `--scale=auto`, which don't exist yet. **To check:** how the launcher keeps a choice
already made when the list changes, and whether a moved Volume slider can go back to passing nothing.

## 6. Platforms

| | Windows | Mac | Steam Deck, Desktop Mode | Steam Deck, Gaming Mode |
|---|---|---|---|---|
| Full screen | the borderless window (recorders need it, rule 12) | the system's own; it takes a moment, and presses wait until it is done | SDL's own | dimmed: "Always on in Gaming Mode" |
| Sharpness, Auto | 4x at 1080p | 6x on the M1 Air | 3x | 3x |
| Other rows | same | same | same | same |

- **To check:** how to tell Gaming Mode (`on_deck` only knows the machine; `XDG_CURRENT_DESKTOP=gamescope` is likely).
- Without a Vulkan graphics card, setup upscales no images, and the port enlarges the 2D ones itself. Upscaled / Original
  still means something, so the row stays.

## 7. Build order

| Step | What | Size | Main risk |
|---|---|---|---|
| 1 | `settings.json`, who wins, where a value came from; `--fullscreen`, `--scale=auto` | medium | old installs must start exactly as before |
| 2 | Frame rate, laser and volume changed while playing (tested by script, no screen yet) | medium | frame rate from or to 20 |
| 3 | Pictures of both Options menus, the entry in them, an empty page that opens and closes | medium | the pause menu's free place; the game moves its buttons as the page slides in |
| 4 | The page: rows, states, input, bar | large | the port's windows close outside the main menu today (`input.rs` `menu`); they must also live over the pause menu |
| 5 | Mac and Deck: full screen row, Gaming Mode, `launcher.sh` | small | Mac full screen animation |
| 6 | Launcher list, README, "Read me first", `DESIGN-CONTROLS.md` | small | choices already made in the launcher |

Steps 1 and 2 need no mock. The entry's look and all of step 4 do.

**Tests** (hidden, muted, on a copy of the save folder)

1. Each row: change, close, start again, same value. Every device (`RE4_DEVICE`), mouse, wheel, touch.
2. Each start option against a different saved value: the option wins, its row is dimmed and names the right source, the
   saved value is untouched and comes back without the option.
3. No file, a broken file, an unknown value, a read-only folder.
4. Frame rate 60 > 20 > 40 > 60 in a mission: "game speed" 95 % or better, no jump in the aim, no added delay at 20.
5. Laser color changed in a mission: beam and dot both change, explosions don't.
6. Full screen from the row, Alt+Enter and the Mac's green button: the row always agrees. Windows: screen grabs still differ.
7. Opened from both menus: Esc, B, right click and a click outside return to "Recomp settings", with nothing leaking to the menu.
8. Left held while moving between rows changes nothing. With the pointer left over a row, the D-pad's choice stands.
9. All rows set from outside: no box, Back works. Focus loss and unplugging while open.
10. The longest texts fit at `--scale=1` and on the Deck.

## 8. To mock

1. `s1` Main menu > Options with the "Recomp settings" entry, box on it, keyboard bar.
2. `s2` Pause menu > Options with the entry.
3. `s3` The page, keyboard and mouse, all defaults, box on Full screen, pointer shown, Reset dimmed.
4. `s4` The page, Xbox, box on Overall volume at 60 %, no pointer, Laser color Blue.
5. `s5` Waiting for a restart: Graphics Original and Sharpness 2x, box on Sharpness.
6. `s6` Set from outside: Laser color and Overall volume "Set in RecompLauncher", Full screen "Starts in a window".
7. `s7` Steam Deck in Gaming Mode: Full screen dimmed, Deck labels, box on Graphics.
8. `s8` Box on "Reset to defaults", with Select on the bar.
9. `s9` Small sheet: "Couldn't save", arrows at both ends, switch on / off, the four laser colors, PS5 and Switch bars.

`s1` and `s2` need real screenshots of both Options menus first (a `tester` run).

## 9. Questions for the user

1. **The name and place:** "Recomp settings" inside the game's Options, from the main menu and the pause menu? Recommended: yes.
2. **Who wins:** start options (launcher, `options.txt`, command line) win, and the row says so? Recommended: yes, with "As
   set in the game" as the launcher's first choice.
3. **Alt+Enter remembered:** the game starts next time the way you left it, window or full screen? Recommended: yes. Today
   it always starts full screen.
4. **Restart for Graphics and Sharpness** in this version? Recommended: yes. Sharpness at once could come later.

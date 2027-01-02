# Using an item from the "Take ...?" window

**Status: built, 2027-01-01, not released.** The user saw the mock (`out/item-window/mock/mock.html`) and raised no change, so the recommended choices were built. What was tested, and what not: section 12 and
`DEVELOPMENT.md`. Section 1 describes 1.5.3, before the change; its line numbers are of e8e45ff.

The request (the user, 2027-01-01): "when i pick up an item that can be consumed, like a green herb or a first aid spray, i cannot consume it. The button, represented with an
arrow pointing to a mouth, is being overlapped by the "skip" button; it also doesnt have a button command so its not possible for me to consume it. Update the design so i can consume it."

Read from the source at e8e45ff (1.5.3) and the game's translated code (`build/recomp`, `build/functions.json`), then checked in hidden runs of the same source plus the two test switches (Windows, chapter 7, Beginner).
Sizes are landscape points (480 x 320). Names used here: **Use** (arrow into a mouth), **Take** (checkmark), **Return** (curved arrow; the user's "skip").

## 1. Why it can't be used today

**Proven from the code**

- `lyt.rs` `window_spot` (`:503`) knows one button of this window by name, Take (`ActBtn_Get`). Every other button goes to Return's place, (349, 232), touch areas included. With three buttons, Use and Return
  end up on the same spot (proven by a run).
- `input.rs` `:2948-2955` gives every button that isn't Take the label Esc / B, so Use gets Return's label. No key presses Use: the "Use" key looks for the inventory's `BtnUse` only (`:510`, `:2714`).
- The game looks at Take first, then Return, then Use (`_Frame_ItemGet`, 0x7fe20). One click reaches both, and Return wins (proven by a run).
- **Hidden danger:** `back_button` (`input.rs:3044`) presses the *first* button of the window that isn't Take, and that **is Use** (proven by a run: the log says `menu: back ActBtn_Use (MesWinItm)` for Esc,
  Backspace and a right click). Today that does no harm only because Return lies on the same spot and wins. Once the two are apart, Esc / B / right click would use the item. Return must be found by its own name, in the same change.

**Proven by a run (2027-01-01)**

The window's four buttons, in the order of the layout. Sizes in landscape points (x, y, w, h):

| Name | | The game's own place | Where the port puts it today | Press starts in | Let go in |
|---|---|---|---|---|---|
| `ActBtn_Next` | hidden and off in "Take ...?" | 409, 249, 64, 64 | 317, 200 | 322, 205, 54, 54 | 309, 192, 81, 81 |
| `ActBtn_Use` | Use | 409, 109, 64, 64 | 317, 200 (centre 349, 232) | 322, 205, 54, 54 | 309, 192, 81, 81 |
| `ActBtn_Get` | Take | 409, 179, 64, 64 | 253, 200 (centre 285, 232) | 258, 205, 54, 54 | 245, 192, 81, 81 |
| `ActBtn_Cansel` | Return | 409, 249, 64, 64 | 317, 200 (centre 349, 232) | 322, 205, 54, 54 | 309, 192, 81, 81 |

- The game itself has the three one under the other at the right edge, 70 apart. Only the port puts two of them together.
- **Both are pressed.** A click or a tap at (349, 232), Esc, Backspace and a right click each light up Use *and* Return. The game then does Return, every time (once for each of the five, and B with the Xbox prompts): health stayed
  at 300, the item stayed on the floor and could be picked up again.
- **On screen the mouth (Use) lies on top of Return's arrow,** with Return's key (Esc / B) under it. The player sees a button that says "use", and it goes back.
- **The selection box too:** Right puts it on that spot, and Enter then presses Use by name (the log: `menu: press ActBtn_Use`). It still returns, for the same reason.
- The box's lower line runs across the key under the button (1.5.3 does this for Take and Return too). The mock with the box (`i3`) should show whether that is all right.
- The sizes of the touch areas are from the code (`LYT_Cmp_Button::doStart`, 0x358a0), their corners from the run. A press has to start in the inner 54 x 54 and be let go in the outer 81 x 81 of the *same* button
  (`_doWait` 0x3562c, `_doPress` 0x355ac). With centres 64 apart the inner areas leave 10 points between them that press nothing. The outer ones overlap, which does no harm: only the button the press began on looks at them.

## 2. What the game does

| Window | Buttons | When |
|---|---|---|
| "... taken" (item) | Next | treasures, files and the like: already taken |
| "Take ...?" | Take, Return | ammo, grenades and so on; a healing item while **Leon's health is full** (proven by a run, herb and spray); herbs that heal nothing alone |
| "Take ...?" | **Use**, Take, Return | a healing item while Leon's health is below full (proven by a run, herb and spray) |
| "...PTAS taken", messages | Next, sometimes Skip | another window, `MesWinNor`; no Use |

- **Use heals Leon at once,** up to his maximum. The item never goes into the case and leaves the floor. The game plays its own sound (1) and the window closes.
- **Full case:** Use works, because it asks for no room. Take leads to the game's "no room" message, and the item stays.
- **Ashley:** Use heals Leon only. Her health isn't looked at either: with Leon at full health and Ashley hurt there is no Use. To heal her, take the item and use it from the inventory.
- **Health** is looked at once, when the window opens.

These rules stay. The port adds no rule of its own.

## 3. Layout

- Three places, 64 apart, on the line the two buttons have today. Left to right: **Use (221, 232), Take (285, 232), Return (349, 232)**. Take and Return don't move.
- Use's button and its touch areas move together, as the others (`place_buttons`, `set_touch`).
- Under each button its key, as today: 13 high, 1 point below. A cap is at most 40 wide, so the longest names fit in 64. (Measured: RT, R2 and ZR 17 x 11, "Num Enter" 30 x 13, Esc 13.6 x 13, the others 13 x 13.)
- **Window shape and sharpness:** the places are in the game's 480 x 320 picture, which is scaled as a whole, so they stay apart at every size. Sharpness changes pictures, not places.
- Two-button and one-button windows: not a pixel different, but for that key in front of the box.
- **Words, only with three buttons:** Use, Take, Leave, under the keys: 13 high, middle at y 280.7, on a plate like the actions bar's (its line at y 287.7). The game's own words in its other languages (`lyt.rs`
  `take_words`), its Cancel for Leave. No actions bar.
  Words in five languages: English, French, Spanish, Italian, German. **No Japanese:** it is in the game's texts, but this edition never shows it (a saved "Japanese" means the device's language).
- **The keys are in front of the selection box's line,** in the two-button window too. The one-button and message windows are as they were.
- **Only named buttons move.** Use, Take and Return each have their own place by name; the one button of a "taken" window keeps its place. A button with another name stays where the game puts it, is written in the log, and gets
  no key. That way a new surprise can't hide another button again.

## 4. Keys and buttons

Use follows the existing action **"Item - Use"**, as in the inventory:

| | Use | Take | Return |
|---|---|---|---|
| Keyboard | **1** | E, Enter, Space | Esc, Backspace |
| Xbox | **RT** | A | B |
| PS5 | **R2** | Cross | Circle |
| Switch 2 Pro | **ZR** | A | B |
| Steam Deck | **R2** | A | B |
| Mouse | left click on it | left click on it | left click on it, right click anywhere |
| Touch | tap it | tap it | tap it |

- The prompt under Use is that action's button on the device used last (`glyphs::action`), and changes at once with the device or the player's choice.
- **Selection box:** hidden when the window opens and sitting on Take, as today. The first direction only shows it there. Left goes to Use, right to Return, and it stops at the ends. Enter, Space or A then press the button with
  the box; E always takes.
- The pointer over Use puts the box on it. It opens at the screen's centre, which is on no button (proven by a run; it does cover part of the item's name, as today).

### No use by accident

1. Enter, E, A and the Action button never use the item, unless the player moved the box to Use first (Enter, Space, A).
2. Only a new press counts. Fire or Aim held when the window opens does nothing until let go, as today.
3. **Quiet start:** the Use key counts only after the window has stood still, with the Use key up, for 0.3 s. A press before that does nothing and starts the 0.3 s again. RT is also Fire: somebody still tapping it
   when the window opens uses nothing. Wheel notches count as presses here. By time, not frames. Clicks and taps on the button need no wait: they are aimed.
4. **One press, one button.** Pressed together in one pass, only one counts: the button with the box, then Take, then Return, then Use.
5. **After Use** its key is spent until let go, in play too. Today a trigger held into play can go on firing (`place_down`, `input.rs:1014`), so RT with LT held must not fire a shot.

## 5. Keys the player changed

- No row of its own: **"Item - Use"** in "In menus" does both. Its bottom line on the page becomes "In the inventory, and for an item you find."
- A, B, Enter, Space, Esc and the D-pad can't be chosen for it already, so it never clashes with Return.
- **Same button as Action** (possible: Action belongs to play, Use to menus; for example both on G): here the button **takes**. Use then shows and obeys its other button, if it has one that is free here.
  The comparison is by the real button: on a Switch controller X and Y change names between play and menus.
- **No button left for Use:** no key under it. Box with A / Enter, click and tap still work, so nobody is stuck.
- **R3 on a Deck** can't be chosen for menus, so nothing new.
- Help picture (F1 / View): no change. The window shows its own keys (the user's rule, 2026-12-15).

## 6. When it can't be used

- **Full health:** the two-button window, as in the original. The Use key does nothing and makes no sound.
- **Full case:** Use works; Take gives the game's message.
- **Window closing or sliding in:** a press does nothing.
- **Focus loss, controller unplugged:** the window stays; held keys are let go; coming back starts the 0.3 s again. Prompts change as everywhere.
- **Achievement notice:** waits while the window is up, as today. "Control scheme changed." is at the top right, far from the buttons.
- **After Use** the health bar fills by the game's own drawing. Nothing is added.

## 7. What stays as it is

"... taken" windows, "...PTAS taken", messages, the tutorial's pages, cutscenes' Next and Skip, the "no room" message, the inventory's item menu, and "Take ...?" with two buttons.

## 8. Decisions for the user

| # | Question | Recommended | Other way |
|---|---|---|---|
| 1 | Which button uses it? | The inventory's: **1** / **RT** ("Item - Use"). One thing to learn, nothing new to set. | Its own row in Customize controls |
| 2 | Press or hold? | **A press,** with the quiet start above. Only offered while Leon is hurt, so a mistake still heals. | Hold for half a second, with a ring filling round the button: safer, slower, needs more mocks |
| 3 | Full health: show Use dimmed? | **No,** as the original: two buttons. | Dimmed, so the player sees that the item could be used |
| 4 | Place | **Left of Take,** the other two unmoved. Seen in the mock. | - |

Ashley is not a question now: healing her from this window would be a new rule of the game. It can be asked for later.

## 9. Mocks for designer-ui-ux

**Real pictures of the three-button window:** `out/item-window/current/` (its `README.md` lists them). The buttons still overlap there, so the three button pictures and the key caps are beside them as separate files.

| Mock | State |
|---|---|
| `i1` | Green Herb, Leon hurt, keyboard: 1, E, Esc; box hidden |
| `i2` | The same, Xbox: RT, A, B |
| `i3` | The same, box on Use |
| `i4` | First Aid Spray with its longest name in the game's languages, PS5: R2, Cross, Circle |
| `i5` | Switch: ZR, A, B; and Steam Deck: R2, A, B (small, side by side) |
| `i6` | Keys changed: Use on "Num Enter", Action on G: the widest cap |
| `i7` | Use without a button: nothing under it |
| `i8` | Leon at full health: two buttons, as today (to compare) |
| `i9` | `i1` in a 4:3 window, a 16:9 window and at the lowest sharpness |
| `i10` | The page's row "Item - Use" with its new bottom line |

## 10. Steps for dev-recomp

| Step | What | Where |
|---|---|---|
| 1 | **Done, 2027-01-01.** Test switches (section 11). Run it as it is today: names, order, rects and touch areas of the three buttons, and what a click does | `player.rs`, `RE4_LYT=2`, `RE4_PLACELOG=1` |
| 2 | **Done.** Return by name in `back_button`; Use, Take and Return by name in `window_spot`. Together, never one alone | `input.rs:3040`, `lyt.rs:503` |
| 3 | **Done.** The Use key with the quiet start, the order of presses, and the spent key | `input.rs:2656-2723` |
| 4 | **Done.** Its prompt, and the page's line | `input.rs:2948`, `customize.rs:891` |
| 5 | **Done.** README table, `DESIGN-CONTROLS.md` (dated), `HANDOFF-MESSAGE-WINDOWS-AND-LISTS.md` section 1, `DEVELOPMENT.md` | |

RE:VS has the same window ("Pick up ...?"), checked by reading its source (2027-01-01): not affected. It is only a prompt there, and the port moves and presses none of its buttons.

## 11. Getting the window in a test run

Built and **proven by a run** (`player.rs`; tests only, nothing happens without the variables). The sets of `_Set_DropItemId` (0x8225c):

| Set | Item | |
|---|---|---|
| 1 | Green Herb (0x28) | the window says "Green Herb" |
| 2 | First Aid Spray (0x31) | the window says "First Aid Spray" |
| 3 | hand grenade (0x0c) | without a set, as before |
| 4 | another grenade (0x0d) | from the code, not run |

- `RE4_TEST_ITEM=F[:SET][,F[:SET]...]`: `1260:1` is a Green Herb at frame 1260.
- `RE4_TEST_HP=F:N[,F:N...]`: at frame F Leon's health is N, kept between 1 and his maximum (9999 is "full"). It prints the health before and the maximum, so a second entry also reads what a button did. It writes both places:
  `GM_CtrlParam` +0x84 (`Set_isPlHp`, 0x90598) and the player's copy (+0x220 of the object `_Frame_ItemGet` writes at 0x80184-0x8019c).
- **By hand:** `RE4_TEST_HP=1:300 RE4_TEST_ITEM=1:1` does both as soon as a mission starts, whatever the frame (proven by a run).
- Leon's maximum in this save is **1920** (the code: 1200 to 2400, in steps of 120). 300 is well below and shows a red bar.
- The game's own table did not stop the healing items in chapter 7 on Beginner. Other chapters and difficulties: not tried.

The run, on a copy of `build/home`:

```
RE4_HIDDEN=1 RE4_TEST_HP=1250:300 RE4_TEST_ITEM=1260:1 re4-run build --mute --no-movies --controller=9 --home=<copy>
  --key=200-202:Return --key=400-402:Return --key=560-562:Return --key=760-762:Return --key=860-862:Return --key=960-962:Return
  --key=1200-1202:Escape --key=1290-1292:E --screenshot=s.bmp --shots=1335 --frames=1340
```

The window is up from frame 1290. On keyboard and mouse the pointer stands at the screen's centre, **on the item's name**; `--key=1345-1347:Click:60,270` (nothing is there) moves it away.

## 12. Tests

Hidden, muted, one at a time, on a copy of the save folder.

1. **Before the fix:** the window with a herb and low health: picture, names, order, what Esc and a click do. **Done, 2027-01-01** (section 1).
2. Three buttons apart, each with its key; no touch area covers another button's centre; a tap between two never uses.
3. 1 / RT / R2 / ZR: health goes up, never over the maximum; the item isn't in the case; it is gone from the floor and stays gone; one sound.
4. Take: in the case, health unchanged. Return by Esc, Backspace, B, right click, click: nothing used, nothing taken, and it can be picked up again. **Each of them 20 times: Use never happens.**
5. Use by click, tap (Deck), box with Enter, Space and A. E with the box on Use takes.
6. Quiet start: RT held from before; RT tapped 5 times a second through the opening; 1 pressed 0.1 s and 0.5 s after it stands still; at 20, 40 and 60 fps.
7. Two at once: 1 + E, RT + A, RT + B, 1 + Esc: never Use, never two things.
8. After Use with RT still held and LT held, in Hold and Toggle: no shot until RT is let go.
9. Full case: Use works; Take gives the message, then the item is still there.
10. Full health: two buttons, pixel-equal to 1.5.3; 1 / RT do nothing. The same for the grenade, "taken", PTAS, messages, a cutscene.
11. Ashley with Leon, she hurt: Use heals him only; prompts and her bar are untouched.
12. Customize controls: Use on G, on the wheel, on the second place only, on nothing; Action and Use both on G (takes); Switch: Action on the left face button and Use on printed Y. Inventory's Use still works each time.
13. Device change while the window is up; unplugging; Alt+Tab and back.
14. First Aid Spray as the herb. A healing item from a box or a chest, by hand.
15. A second and third mission in one run: the buttons still take presses (the fault of 2026-12-08).
16. Window shapes 4:3, 3:2, 16:9, 21:9, full screen, lowest and highest sharpness: same places.
17. Windows, Mac, Deck. Deck in Desktop Mode: R2 must not also click where the pointer is.

### What was tested (2027-01-01, Windows, chapter 7, Beginner, by script)

- **Use:** 1, RT, click, tap, and the box with Enter, A and Space: health 300 -> 900 at once, each time. E with the box on Use takes. Moved to another key or button: only the new one works. No key at all: box and click still work.
- **Never by accident:** Esc, Backspace, B, right click and a click on Return, four times each in one run; 11 cases of two buttons at once or one right after the other; RT held from before, or tapped five times a second through the
  opening; each at 60 frames a second, the trigger cases also at 20 and 40. A press 0.1 s after letting go didn't count, one 0.6 s after did.
- **After Use** with RT and LT held: no shot until RT was let go, with Aim on Hold and on Toggle.
- **Full case** (77 / 77): Take says "Your inventory is full!", the herb stays, Use then works.
- **Looks:** the mock's picture, but for edge smoothing. Two-button window, messages, cutscene, inventory and its item menu: equal to 1.5.3 in every pixel, but for the key in front of the box (and the inventory's pulsing arrow).
- **A second mission** in the same run: the button still takes its key. **Another window in front** while it is open: nothing is used, and the 0.3 s start again.
- **Changing device** with the window open: the keys follow at once, the words stay, nothing is used. Use on the mouse wheel and on a second button works; Action and Use on one key: it takes.
- **A Mac** passed the same checks, Spanish, Italian, 4:3, 16:10, 21:9 and `--scale=1` included (`out/item-window/mac/RESULTS.md`, not in git).
- **A Steam Deck** passed them too, R2 through a virtual controller (`out/item-window/deck/RESULTS.md`, not in git).
- **Pictures** on Windows with Xbox, PS5, Switch and Steam Deck buttons, in English, French and German: as in the mock, nothing overlaps. Customize controls shows the new line.
- **As in 1.5.3, left alone:** an aim button held while the window is up doesn't aim afterwards until it is pressed again, after Take and Return too.
- **By hand** (the user, 2027-01-01): Windows, the Mac, and the Deck in both modes.
- **Not tested:** Ashley hurt (by the code only Leon is healed), a healing item from a box or a chest, "... taken" windows on screen (unit test only), a controller unplugged with the window open (by the code the 0.3 s start again), the inventory's own Use after its key was changed, other chapters. Case 4's 20 times each weren't reached: four or five on Windows, and on the Mac and the Deck five, or ten where the box stood on Use too.

## 13. Rules it follows

Every touch button has a key and a controller button; prompts follow the last device and the player's own buttons; box hidden until moved; nobody stuck without a button; the game's own sounds; keys shown by the window itself
stay off the F1 picture. Nothing here breaks a rule.

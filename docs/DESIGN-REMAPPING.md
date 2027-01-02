# Customize controls

**Status: approved for building, 2026-12-27.** The user saw the mocks and said "Build it all". Built in the source on branch `customize-controls`, not released: steps 1 to 7
and 9. Left: step 8, real devices. What differs from the text below is in section 14.

The request (the user, 2026-12-27): "Design me a screen in the recomp settings where we the user can fully customize the
controllers of the game. It should reflect in the help screen and in all the toggles." Added the same day: "Add Aim: Hold or Toggle option pls."

Read from the source at 601217a (v1.4.3); the game was not run. "To check" marks what the source doesn't prove.
Files are in `tools/re4-run/src` unless a path is given. Sizes are landscape points (480 x 320).

## 1. How the request is read

| Words | Read as |
|---|---|
| "in the recomp settings" | A page opened from the port's own "Recomp settings" page, in both menus. |
| "the controllers" | Controllers first: Xbox, PS5, Switch, Steam Deck. **Keyboard and mouse too**, on a second tab. |
| "the help screen" | The controls picture on F1 / View. |
| "all the toggles" | Every on-screen button or key prompt (section 7), and a Hold / Toggle choice for aiming (section 4, "Aim mode"). |

**The keyboard is included** (the user said yes): a new control ships for both devices (`DESIGN-CONTROLS.md` rule 13), the prompts and the picture
exist for both, and both share the same list, capture and saving.

## 2. The rules in short

1. Every action in play can be moved, on every controller and on the keyboard and mouse. Each has two places: a main button and a second one.
2. Start and Esc always open the menu in play, and the basic menu controls never change. So any set of buttons can be undone from inside the game.
3. A button that is already used swaps: the other action gets the one you gave up.
4. Prompts and the F1 / View picture show the player's own buttons at once.
5. One set for all controllers, one for keyboard and mouse.
6. Aiming is Hold (as today) or Toggle, chosen for each of the two sets.
7. With nothing changed, the game plays and looks as in v1.4.3. The one exception is key names on other keyboard layouts (section 7).

## 3. Where it opens, and the page

### The entry

The settings page has no room for a seventh row: rows end at y 230.5, the Reset button at 260 and the panel at 294, with the actions bar from 298
(`settings_ui.rs:19-32`). So the button line gets two buttons and nothing else moves:

- "Customize controls" on the left, about [56, 236.5, 178, 23.5]; "Reset to defaults" on the right, about [246, 236.5, 178, 23.5].
- Down from Overall volume goes to "Customize controls". Left and right go between the two. The box skips Reset when it is dimmed, as today.
- The bar's Move shows all four directions while the box is on one of these two buttons and both can be chosen. With Reset dimmed, and on the
  value rows (where left and right change the value), it shows up and down only, as today.
- "Reset to defaults" doesn't touch the buttons or the aim mode. Its line becomes "Puts every setting above back. Your buttons stay."
- Line for "Customize controls": "Choose your own buttons and keys."

### The page

It is the port's panel, same size [40, 6, 400, 288], and replaces the settings page with a 0.2 s crossfade (never blank). Back returns to
"Customize controls" on the settings page.

**The pause menu's bottom strip** (briefcase, count, money) stays hidden all the time the page is open, also during the crossfade both ways. Today it is hidden only for the
settings page and by that page's own fade (`input.rs:2385-2390`, `lyt::hide_strip`), so either this page is part of `Over::Settings`, or
its own `Over` value joins that condition and the hiding stays at 1 between the two. The strip's frame stays, as today (`lyt.rs:707-711`). `clear_board` /
`board_shift` need no change: they move the strip out of the way of the *menu's* bar (`keep_clear`, `input.rs:2383`), not of this page's
longer one. The main menu has no strip.

| Part | Starting measurements (the mock may move them) |
|---|---|
| Title "Customize controls" | left, y 20.5, size 17 |
| Two tabs, "Controller" and "Keyboard and mouse", with their page buttons at the ends | right, same line |
| Fixed heading line | from y 35, about 20 high: "In play" or "In menus" at the left, "Main" and "Second" over their columns. It doesn't scroll. |
| List | six rows, one every 28, from about y 58 to 226; it scrolls (23 rows for controllers, 27 for the keyboard, plus the "In menus" heading), with the achievements list's scroll bar at the right |
| A row | name; a small "back to default" arrow when it was changed; main button; second button |
| "Reset controller" or "Reset keyboard" | centred under the list, y 236.5 |
| Divider and bottom line | y 266 and 280, as the settings page |

- It opens on the tab of the device in use. Changing device while it is open doesn't change the tab, only the prompts.
- Row names use the words of the controls picture (Aim alone is shorter, because its mode is the row below). Buttons are drawn as their glyphs, keys as keycaps.
- An empty place shows a dim dash. An action that can't be done any more shows "Not set" in the accent color in its main place.
  The keyboard's four dodge / step rows show dashes instead, since Shift + W A S D does them. If "Dodge / step (hold)" has no key either, that row says "Not set".
- Places that can't be changed are dimmed and the box skips them.
- **"Main" and "Second" stay in sight** in the fixed heading line. In the first mocks they scrolled away with "In play", and from the second page on nothing said which column is which.
  It costs one row (six instead of seven). The line's left word changes to "In menus" when that group's first row is the top one; until then "In menus" is a heading in
  the list, which the box skips.
- The Controller tab shows the labels of the controller used last, or Xbox labels if there was none. It works with no controller plugged in, except for
  setting a button (section 5).

## 4. What can be changed

### In play

Today's buttons, from `input.rs:772-1090` and `DESIGN-CONTROLS.md`. PS5 and Deck use their own labels for the same places.

| Row | Controller: main / second | Keyboard and mouse: main / second |
|---|---|---|
| Move / aim | Left stick (a choice: Left stick, Right stick) | four rows: Move forward W / Up, Move back S / Down, Move left A / Left, Move right D / Right |
| Aim | LT / - | right mouse / - |
| Aim mode | a choice: **Hold**, Toggle | a choice of its own: **Hold**, Toggle |
| Fire / Slash | RT / - | left mouse / Space |
| Action / Pick up | A / - | E / - |
| Knife / Put away | LB / - | F / - |
| Reload | X (Switch: Y) / - | R / - |
| Ashley: follow / wait | RB / - | Q / - |
| Inventory / Map | Y (Switch: X) / **Start, fixed** | Tab / **Esc, fixed** |
| Dodge / step (hold) | not on this tab | Left Shift / Right Shift |
| Turn around / Step back | D-pad down / - | - / - |
| Aiming - Step forward | D-pad up / - | - / - |
| Aiming - Dodge left | D-pad left / - | - / - |
| Aiming - Dodge right | D-pad right / - | - / - |
| Scope - Zoom in | right stick up / - | wheel up / - |
| Scope - Zoom out | right stick down / - | wheel down / - |
| Controls picture | View / - | F1 / - |

- **Fire and Slash are one row,** and so are Turn around and Step back. Each pair is one press today and the game's state decides
  (`input.rs:945-955`, `:989-997`). Two rows would make "swap" unclear: most players would move one half without noticing. A separate Slash could come later.
- **Dodges on the keyboard** stay "hold Shift and press a move key". The hold key can be changed and follows the player's main move keys. The four
  rows below it are empty and can get a key of their own, for a dodge with one press. Their line says so (section 9).
- **Sticks:** "Right stick" for Move / aim swaps them in play. The other stick's four directions are then free buttons. They are
  stored as "other stick up" and so on, so Zoom moves to the left stick by itself.
- **Inverted aim** is not here: the game's own Options has it (`DESIGN-SETTINGS.md`, "What stays out"), and the aim speeds too.
- **Buttons with no job today** can be used: B, L3, R3, the other stick's left and right, back buttons and paddles, the PS5 touchpad's press; on the mouse the
  middle and the two side buttons.

### Aim mode: Hold or Toggle

Asked for by the user, 2026-12-27. **Hold** is the default and plays exactly as v1.4.3. **Toggle:** press Aim once and the gun comes up and stays up; press again and it goes down.

**Place:** its own row right under "Aim", on both tabs, with the two arrows of "Move / aim". Left / right change it and stop at the ends, Select switches it. No Clear; "Default" puts Hold back.

**Each tab has its own value.** A trigger is easy to hold and a mouse button or a key less so, so one player may want both. Each tab's reset then covers all of its tab, and each help
picture says what is true for its device. One shared value would change the controller from the keyboard's tab unseen.

**The rule:** with Toggle, the port acts as if the Aim button were held, from one press to the next. Everything that works with a held aim today works the same way: walking stick
or W A S D turn the aim, fire, automatic weapons, reload, dodge and step, scope and zoom. The second press does what letting go does today.

| What happens | With Toggle |
|---|---|
| Aim pressed, a weapon equipped | the gun comes up (`player::GUN`, as `input.rs:921-927`). Nothing equipped: nothing, and Toggle stays off. |
| Aim pressed again | the gun goes down (`s.lower`). This works at any time, also with no weapon left. |
| Second press during a shot or a reload | remembered; the gun goes down when the game allows it, as letting go today (`:932-944`) |
| Fire, held fire, reload, dodge, step, turning back | the aim stays on |
| Scope | the same: it stays until the second press; zoom works in it. The rifle leaves the scope to reload or between shots as with a held aim. |
| Moving | Leon doesn't walk with the gun up, as today: the move controls turn the aim. To walk, press Aim again. The port has no run key. |
| Knife pressed | Toggle goes off without lowering, and the knife comes out as today. Otherwise fire would shoot instead of slash (`knife_out = knife_up && !aim`, `:946`). |
| Aim pressed with the knife out | what a held aim does today: nothing until the first shot, which changes to the gun; the next one fires. |
| Action or Ashley pressed | the aim stays on, unless the game itself puts the gun away |
| Hit, grabbed, knocked down, an event, death: the game puts the gun away | Toggle goes off. The gun never comes back up by itself, and the next press raises it. |
| Cutscene, results, mission end, checkpoint, quitting | off |
| Pause, inventory, map | goes off. The game itself puts the gun away when the menu opens, also with the aim held. After it, one press raises the gun. (Corrected 2026-12-27 after running it; the user was told and it was accepted.) |
| Focus loss | off, and the gun goes down: today it lets go of everything too (`:2800-2809`) |
| The controller unplugged | off if the controller turned it on. The mouse's stays on. |
| Aim mode or the Aim button changed on the page | off; the gun goes down when play resumes. A button still held does nothing until let go. |

**How to tell that the game put the gun away:** the player is back in state 0 (`player::idle()`) after the gun was seen up, or 0.5 s after the press if it never came up (the knife's rule, `:857`).
Not "any state that isn't aiming": the lock-on (5), reload (7), dodges and steps (0x11 to 0x14) are states of their own and the aim goes on after them.

**Presses**
- A trigger counts as pressed past half, as today, and must fall under 25 % before it can count again. Without that a finger resting near the middle would switch the aim on and off.
- Only a new press during play counts. One held from a menu does nothing, and a right click in a menu is Back, never Aim.
- The main and the second button do the same; while one is held, the other doesn't count.

**Mouse, controller and changing between them**
- Toggled by the mouse or a key: the mouse aims and the left button fires, as with the right button held today. "Is the mouse aiming" must ask for "aim on by keyboard and mouse",
  not for the right button (`input.rs:784-786`, `:865`, `:918`, `:2762`).
- Toggled by the controller: as LT held today. The right trackpad aims on a Deck (`:866`), in Gaming Mode the mouse and Steam's stick too (`:865`, `:878`). Not the mouse elsewhere: in Desktop Mode
  Steam makes mouse moves of the trackpad, and the aim would turn twice.
- **Aim pressed on the other device takes the aim over:** the gun stays up, the first device's toggle goes off, and from there the new device's own mode counts (Hold: letting go lowers it. Toggle: its next press does).
- Any other input of the other device changes the prompts, not the aim.
- The pointer is captured all through play as today, aiming or not.

**Tried 2026-12-27, there is no such fault:** the game puts the gun away when a menu opens, so nothing is left up. What was suspected from the source: `gameplay()` also runs in menus, and there a wish to lower is dropped (`if !active`, `:938`). Holding aim, pausing and letting go in the
menu may leave the gun up after the pause with nothing held. The wish should wait for play to resume and be dropped only at `idle()`. Toggle needs the same.

**Words**

| Where | Hold | Toggle |
|---|---|---|
| The page's rows | "Aim", then "Aim mode: Hold" | "Aim", then "Aim mode: Toggle" |
| Controls pictures, keyboard's list | "Aim (hold)", as today | "Aim (toggle)" |
| Steam Deck, right trackpad | "Aim (hold L2)" | "Aim (after L2)" |

L2 stands for the player's Aim button. Changing only the mode changes only these words: the keyboard keeps its drawing. The interface has no other prompt for aiming.

### In menus

These have their own list of used buttons: nothing here clashes with anything in play.

| Row | Controller: main / second | Keyboard and mouse: main / second |
|---|---|---|
| Previous page | LB / - | Q / Page Up |
| Next page | RB / - | E / Page Down |
| Help | View / - | F1 / - |
| Item - Use | RT / - | 1 / - |
| Item - Combine | X / - | 2 / - |
| Map - Zoom in | RT / - | wheel up / - |
| Map - Zoom out | LT / - | wheel down / - |

- Previous / Next page also change the mode in the chapter lists and the difficulty, as today (`input.rs:2186-2210`).
- On the map a trigger zooms by how far it is pressed; any other button zooms at full speed. "+" and "-" always work as well: they go by what the key prints
  (`input.rs:2235-2246`).
- Combine stays printed X on a Switch controller, as decided (`DESIGN-BACKLOG.md`, "No change").

### What stays fixed, and why

| Fixed | Why |
|---|---|
| Start and Esc open the menu in play | The way out of any set of buttons: menu, Options, Recomp settings. Esc for the pause is also the user's rule for every port (2026-12-19). |
| Menus: directions (D-pad, left stick, arrows, W A S D), Select (A, Enter, Space, left click), Back / Skip (B, Esc, Backspace, right click), OK (Start) | Without them this page can't be used to repair itself. Each is a group that stands on different keys, so a broken key doesn't lock anybody out. |
| B and Esc close the controls picture | Same reason. B can still have a job in play; while the picture is up it only closes it. |
| The pointer in menus: mouse, right stick, right trackpad | It isn't a button. It stays put when the sticks are swapped. |
| Mouse movement aims | The same. |
| Steam Deck: right trackpad aims, a tap on the left one is the D-pad | In Gaming Mode Steam turns the tap into a D-pad press before the game sees it. A tap does whatever that D-pad direction does. |
| Alt+Enter, Option+Return, Guide, Share / Capture, system keys | They belong to the window or the system. |

### Which actions may share a button

- **In play:** no two, except Zoom with Turn around / Step back, Step forward and the dodges. While looking through a scope the zoom wins and the
  other does nothing; otherwise the other one works. This allows, for example, zoom on the D-pad.
- **In menus:** Map zoom may share with Use and Combine (never on the same screen; RT does both today). No others.
- **The action button in "Take ...?" and message windows:** the player's Action button takes / goes on there, as E does today
  (`input.rs:2121-2130`), now on controllers too. A and Enter always do as well. If Action is on B, B stays "No" in those windows.

## 5. Setting a button

1. **Start.** Select on a place (A, Enter, click or tap). It says "Press a button" (or "Press a key"), pulses, and counts down from 5. The list dims.
2. **Wait for release.** Nothing counts until everything held is let go: the button that started it, both triggers under 25 %, the sticks at the centre.
3. **The next press is taken,** when it goes down. Only the tab's device counts.
   - Trigger: from half way, as in play today (`input.rs:790`, `:947`).
   - The other stick: a direction from 60 % tilt, as Zoom today (`input.rs:1074`). The larger direction wins.
   - Wheel: one notch.
4. **Done.** The place shows the new button, the bottom line says what happened, and the press must be let go before it does anything else.

| Way out | Result |
|---|---|
| Start, or Esc | Cancel. They can't be set, so they are free for this. Both work on both tabs. |
| 5 seconds without a press | Cancel. It covers a missing or broken controller. |
| A tap on the touchscreen | Cancel. |
| Focus loss, the controller unplugged, the page closing | Cancel. |

A refused press changes nothing. The bottom line says why, and the 5 seconds start again.

| Refused | Where |
|---|---|
| Guide, Share / Capture / microphone (`Misc1`) | everywhere. On a Deck `Misc1` is also a thumb resting on a stick (`input.rs:709-714`). |
| The stick that moves Leon | in play |
| Windows / Cmd, Alt, Caps Lock, Print Screen, volume, media and power keys | everywhere. Alt would fire on Alt+Tab and Alt+Enter. |
| Wheel | for Move, Aim, Dodge / step (hold) and Fire: a notch can't be held |
| The fixed menu controls: A, B, D-pad and sticks; arrows, W A S D, Enter, Space, Backspace (on a Mac it clears a place on this page), left and right click | in menus |
| Steam Deck: the left trackpad's press; R3 for the "In menus" rows | In Gaming Mode Steam sends the right trackpad's click as R3 (`input.rs:2686-2690`). |

**Clear** empties a place. The other place of the same action stays.
**Back to default** puts one row back. If its button is in use elsewhere, the swap rule below applies.

Modifier combinations (Ctrl+R) and "press twice" are not in this version.

## 6. Clashes and resets

**A used button swaps** (approved, 2026-12-27). A warning would be one more question at each change; just taking it would leave actions without a button unseen.

- Reload from X to LB: Knife gets X. The line says "Knife is now on" and draws the button's picture (or the keycap) after it.
- If this place was empty, or the other action can't take the old button (wheel for Aim), or the old button would clash there, that place becomes
  empty. If it was the action's last button, the line says "Knife has no button now." and its row shows "Not set".
- Several actions can hold the new button (D-pad up with Zoom and Step forward): each gets the same treatment, top of the list first.
- The same button in the action's own other place: the two places swap.

**An action may be left without a button.** It is the player's choice, the row says so, and "Not set" is easy to spot. Inventory / Map always keeps Start and Esc.

**Reset controller / Reset keyboard** puts that tab back, its stick choice and aim mode included, and leaves the other one. It asks first, because a whole set can be lost: "Reset the controller's buttons?" or
"Reset the keyboard and mouse?", No and Yes, box on No, in the look of "Quit game?". Dimmed when nothing was changed.

### One set for all controllers

One set, not one per type (approved, 2026-12-27).

- The controllers have the same places, so what was learned on one works on the next. One per type means setting everything again for a second controller, and explaining which set is in use.
- **Switch:** in play, X and Y are kept by place, as today (`pad_role`, `input.rs:798-812`): "left face button" is X on Xbox and Y on Switch. A and B go by their
  printed letter. In menus all four go by the printed letter, as today. So the defaults stay exactly as approved on 2026-12-10, and the page always
  shows what is printed on the controller in hand.
- Buttons only some controllers have (paddles, L4 to R5, touchpad) are kept but do nothing on the others. Because of that, the page's line for them says "Only on
  controllers with this button."
- The file has room for a set per type later (section 8).

## 7. Prompts follow the buttons

### Rules

- A prompt shows the action's main button; if that is empty, the second.
- An action without a button is left off the actions bar, as actions without a key are today (`actions.rs:338-342`). Beside a game icon only the icon stays.
- **Pairs** (Page, Zoom): if both halves have a button, both are shown; if one, that one. The combined symbols (LB and RB, right stick with two arrows, wheel
  with two arrows) stay for the default pairs.
- **Key names** come from the player's keyboard layout: the key where a US keyboard has W says Z on a French one. Today's labels are fixed US letters, so this also fixes them. A letter the
  game's font lacks is drawn, or the key gets a short name (section 14).
- **Long names are short on a keycap:** L Shift, R Ctrl, PgUp, PgDn, Bksp, Del, Ins, Home, End, Num 5, Num Enter; arrows are drawn. If both Shift keys do the same thing the cap says "Shift". Caps grow
  with the name already (`actions.rs:330-335`); none may be wider than 40 points.
- **New glyphs:** L3 / R3, one lit D-pad arm, a stick with one arrow, paddles (Xbox P1 to P4, Deck L4 / L5 / R4 / R5, others by number), PS5 touchpad, mouse left / right /
  middle / side buttons, wheel with one arrow. **To check:** which paddle is which in SDL, on a Deck and an Elite controller, and the Switch 2's GL / GR.

### Every place that names a button

| Place | Code | Follows |
|---|---|---|
| Actions bar, controllers | `actions.rs:210-224` `Act::pad`; drawn at `:371-385` (LB and RB written out at `:373`) | Page, Mode, Difficulty; Help; Use; Combine; Zoom; Next (Action). Select, Back, Quit, Skip, OK, Move, Adjust, Change stay fixed. |
| Actions bar, keyboard | `actions.rs:228-245` `Act::keys`; drawn at `:386-404` | the same |
| Bar width | `actions.rs:286-294`, `:314-335`, `:351-360` | must measure the new glyphs; the game's buttons move out of the bar's way by it (`lyt::keep_clear`, `input.rs:2383`) |
| Interact prompt in play | `gfx.rs:804` ("E", "A") | Action |
| "Take ...?" and message windows | `input.rs:2393-2397` ("E" / "A", "Esc" / "B") | Action, or A / Enter if it is empty or on Back's button. Esc / B fixed. |
| Difficulty arrows | `input.rs:2399-2403` ("Q" / LB, "E" / RB) | Previous / Next page |
| Map's "+" and "-" | `map.rs:256`, `actions.rs:535-543` `zoom_key` | Map - Zoom |
| "?" at the top left in play | `input.rs:2471-2473` ("F1" / View) | Controls picture. Without a button the icon goes too. |
| Scope's "Zoom" | `input.rs:2475-2478`, through `Act::Zoom` | Scope - Zoom |
| Achievements list's bar | `input.rs:2421` | Page |
| Controls pictures | `controls.rs:81-89`, `controls_art.rs` `XBOX`, `PS5`, `SWITCH`, `DECK`, `KEYBOARD` | below |
| Settings page: "Alt+Enter switches too." | `settings_ui.rs:219-220` | fixed |
| "Press any key" | `input.rs:416` | no name, no change |
| README | `README.md:218-249` | defaults, plus one line about this page |

**To check:** whether the game's own "?" pages and Basic Training name controls. They are the game's texts and pictures; nothing in the source changes them, and this
spec doesn't either.

### The controls picture, controllers

The labels can't be changed as they are: drawing, leader lines, glyphs and words are written into one table per controller, words as fixed text (`controls_art.rs:9-15`; Xbox: lines from `:773`,
labels from `:802`). But the generator already draws them in that order and knows each button's position (`tools/controls-art/grp.py:113-172`,
`d3.py:219-273`). So `conv.py` writes the drawing alone, plus a small table of row places and leader lines, and `controls.rs` writes the words.

**Rows belong to buttons, not to actions.** A row, its glyph and its line stay where they are; the words are what that button does. Moving an action moves its words.

| Case | What the picture shows |
|---|---|
| Nothing changed | exactly today's picture, point for point |
| A button gets another action | its row has the new words |
| A button has nothing | its row and its line go; the other rows of the group close up |
| B gets an action | a fourth row in the face group, order A, B, X, Y (Switch: A, B, Y, X), 15 apart instead of 19 where four don't fit |
| D-pad unchanged | today's three rows: Turn around, Aiming - Dodge, Aiming - Step fwd / back |
| Aim mode is Toggle | "Aim (toggle)" at the Aim button; nothing else changes |
| D-pad changed | one row for each direction in use, one lit arm each, with the action's full name: down says "Turn around / Step back", because one press does either. Left and right still share "Aiming - Dodge" if they are the two dodges. |
| Zoom in and out on the other stick, up and down | "Scope - Zoom in / out" at that stick, as today. Anything else there: one row per direction. |
| Sticks swapped | the words at the two sticks swap |
| Two actions on a button (only a zoom can share) | both on **one line, in short words**: "Step forward / Zoom in", "Turn around / Zoom out", "Dodge left / Zoom in", "Dodge right / Zoom out". The same on every picture. |
| L3, R3, paddles, touchpad | rows without a leader line at the bottom centre, only when used (on the Deck in the middle between the lists beside them, 2027-01-01): the drawings have no such part to point at |
| More than fit there | the last row says "More: Recomp settings" |
| Second buttons | get their own row like any button. Start is not shown, as today. |
| Steam Deck's trackpads | right: "Aim (hold L2)", or "Aim (after L2)" with Toggle, with the player's Aim button; gone if Aim has none. Left: "Aiming - Dodge" as today, else "As D-pad left / right"; gone if they do nothing. |
| Actions without a button | not on the picture; the page is the place for that |

**Why one line:** on the Deck four rows are 15 apart between the drawing and the panel's end (y 257 to 302, the panel ends at 312), and a second line needs about 19. In one line every row
keeps its height, so four rows with two actions each still fit. The longest, "Turn around / Zoom out", is shorter than "Turn around / Step back", which fits there in mock `r11`. "Step back" is left off only in this
case; the page still has the full name.

The "In menus" rows are never on the picture (the user's rule: F1 lists what is used in play).

### The controls picture, keyboard and mouse

The drawing has 13 keys at fixed places with lines routed between them (`tools/controls-art/kbd2.py:7-10`, `:24-60`). Any key can be chosen, so moved labels would cross or
have no key to point at.

- No key changed in play: today's picture. With Toggle its word becomes "Aim (toggle)".
- Any key changed: **a list** in the same panel, each action with its keycaps, both places shown with a "/" between them (approved, 2026-12-27: "I see, makes sense just make it centered.").

**The list, centred both ways**

| Part | Rule |
|---|---|
| Rows | 17 at most, in the page's order: Move / aim (one row: the four main keys, "/", the four second ones), While aiming - Aim (the mouse with two arrows, always there), Aim, Fire, Action, Knife, Reload, Ashley, Inventory / Map, Dodge / step, Turn around, Step forward, Dodge left, Dodge right, Zoom in, Zoom out, Controls |
| Left out | actions without a key; the four one-press dodge rows while they are empty |
| Columns | two, each 184 wide with 8 between, the pair centred in the panel (x 52 to 428, middle at 240) |
| Balance | the same number in both: the first half at the left, the second at the right. An odd last row stands alone under them, in the middle. |
| Height | rows always 27.5 apart. The whole block is centred between the divider (y 54) and the panel's end (y 312), its middle at y 183. Nine lines are the most (about y 59 to 307); a shorter list gets the same space above and below, never a gap at the bottom only. |
| Inside a row | name at the left, keys at the right, as in mock `r13` |
| "Dodge / step" | the hold key, "+", and all four of the player's main move keys: Shift + W A S D |
| Too wide for its row | the second place is left off, never the name |

- Move is left off only if all its keys are empty. An empty one of the four shows as a dash.

A full drawn keyboard was considered: at this size about 60 keys would be 5 points wide, too small to read.

## 8. Saving

In `settings.json`, beside the page's other values, under one name:

```json
{
  "volume": 60,
  "controls": {
    "controller": {
      "move": "right_stick",
      "aim_mode": "toggle",
      "reload": ["left_shoulder", null],
      "knife": ["x", null]
    },
    "keyboard": {
      "reload": ["G", "MouseMiddle"]
    }
  }
}
```

- Only actions that aren't at their default are written. A default set writes nothing.
- `aim_mode` is "hold" or "toggle", in either part; anything else counts as "hold". Whether the aim is on right now is never saved.
- Controllers: SDL's button names as `--key=Pad:` knows them (`window.rs:1044-1070`), plus `left_trigger`, `right_trigger`, `other_stick_up` and so on. Keys: SDL's scancode
  names (`K::from_name`, `input.rs:679`), so they mean a place on the keyboard, not a letter. Mouse: `MouseLeft`, `MouseRight`, `MouseMiddle`, `MouseSide1`, `MouseSide2`, `WheelUp`, `WheelDown`.
- `null` is an empty place. Settings are numbers today (`settings.rs:14-35`), so this needs its own read and write beside `Key`, with the same file, delay and safe replace.
- A change counts at once, and is written about a second later and on closing the page.

| In the file | Result |
|---|---|
| Not JSON | all defaults, as today |
| `controls` or an action of the wrong kind, an unknown button name, a refused button | that action's default |
| An unknown action, a third part beside `controller` and `keyboard` | ignored and kept |
| Two actions on one button (edited by hand) | what the file says wins over a default; between two from the file, the first in the page's order. The loser's place is empty. |
| A later version adds an action whose default is taken | it starts as "Not set" |
| An older version reads the file | it doesn't know `controls`, plays with its fixed buttons and keeps the text (`settings.rs:407-413` tests this) |

- No start option and nothing in the launcher: buttons are set in the game only.
- "Couldn't save" works as on the settings page.
- To start over without the game: delete `controls` from the file, or the file. README.
- Test runs don't read the file unless `RE4_SETTINGS=1`, as now. For tests: `RE4_BIND="controller.reload=b;keyboard.reload=G;controller.aim_mode=toggle"`.

## 9. Input, bar, sounds and texts

### Input on the page

| Action | Keyboard | Mouse | Controllers | Touch |
|---|---|---|---|---|
| Move | W / S, up / down | hover | D-pad, left stick | - |
| Main or second place | A / D, left / right | hover | D-pad, left stick | - |
| Set a button | Enter, Space | click the place | A | tap the place |
| Clear | Delete; on a Mac also Backspace (its "delete" key) | the small "x" in the place with the box | X (printed) | tap the "x" |
| Back to default | R | the row's arrow | Y (printed) | tap the arrow |
| Other tab | Q / E | click the tab | LB / RB | tap the tab |
| Scroll | past the edge | wheel, scroll bar | past the edge | drag |
| Back | Esc, Backspace (on a Mac Esc only) | right click, click outside | B | tap outside |

- **These are fixed on this page,** Q / E and LB / RB too, whatever "In menus" says: the page must always work.
- Held up / down repeats after 0.22 s, then every 0.055 s. Left / right moves once a press and stops at the ends.
- On "Move / aim" (controller) and "Aim mode", left / right and Select change the value.
- The box starts on the first place that can be changed. From "Reset" up goes to the last row. Changing tabs puts it on the first row.
- **Pointer:** hidden until the right stick moves, and it takes the box only while it moves. During "Press a button" it is hidden and stays still, because the right stick is being read.
- Places, "x" and arrow are at least 28 x 26 to touch.
- Taps never change the prompts. Presses that opened or closed the page are spent, as on the settings page.

### Actions bar

| State | Bar |
|---|---|
| Box on a filled place | Move, Page, Change, Clear, Default (only if the row was changed), Back |
| Box on an empty place | Move, Page, Set, Default (as above), Back |
| Box on "Move / aim" (controller) or "Aim mode" | Move, Page, Change, Default (as above), Back |
| Box on Reset | Move, Page, Select, Back |
| Press a button | Cancel only: Start, or Esc on the keyboard |
| The reset question | Select, Back |

- **"Page", not "Tab":** it is the bar's word for Q / E and LB / RB everywhere else, and "Tab" is also a key.
- **Move shows the directions that move the box:** all four on a place (W A S D, or the whole D-pad), up and down only on the choice rows and on Reset. `Act::Move` draws up and down only today, so the four
  need a drawing of their own (`Act::MoveMap` has W A S D, but the left stick on controllers).
- New words: Set, Clear, Default, Cancel. The longest bar (keyboard: W A S D, Q / E, Enter, Del, R, Esc) must fit 472 points. In mock `r5` it does. If it doesn't in the build, Page goes, since the tabs show their own buttons.

### Sounds

The game's own: move for the box and a tab; press for starting, a button set, clear, default and reset; the usual release sound for Back and Cancel. A refused press is silent: no error sound is known in the port's code.

### Texts

| Where | Text |
|---|---|
| Bottom line, normal row | "Choose a place, then press the button you want." / "... the key you want." |
| Aim | "The left stick turns the aim." (Right stick when swapped. Keyboard: "The mouse turns the aim.") |
| Aim mode | Hold: "Hold the button to aim. Let go to lower the gun." Toggle: "Press once to aim, again to lower the gun." (Keyboard, Hold: "Hold the button or key to aim...") |
| Knife | "Tap: it stays out. Hold: it goes away when you let go." |
| Inventory / Map | "Start always opens it too." / "Esc always opens it too." |
| Dodge / step (hold) | "Hold it and press a move key: dodge, step or turn." |
| The four rows after it, keyboard | "Shift + A does this too. A key here does it with one press." (with the player's keys) |
| Zoom | "Only while you look through a scope." |
| Move / aim | "In menus the left stick always moves the box." |
| Map - Zoom | "+ and - always work too." |
| Reset, the button | "Puts this tab back. The other tab stays." |
| Setting | "Press a button... 5" / "Press a key... 5" in the place; the line: "[Start] cancels." / "[Esc] cancels." |
| Swapped | "Knife is now on [X]" |
| Lost its last button | "Knife has no button now." / "Knife has no key now." |
| Refused | Guide and system keys: "That one belongs to the system." Menu controls: "Menus need that one." Wheel: "The wheel can't be held." Moving stick: "That stick moves Leon." |
| No controller on the Controller tab, when setting | "No controller connected." and nothing starts |

**Buttons and keys in the bottom line are drawn,** as glyphs or keycaps of the device in use, wherever the texts above name one ([X], Start, Esc, Shift + A). A line that ends in one has no full stop.

English only, as the settings page.

## 10. In play, edge cases, tests

- **Held through a menu:** a button held when the menu closes does nothing until let go, as today. Aim held into play doesn't raise the gun either, because its press was used up in the menu (`pressed`, `input.rs:921`). A trigger held for fire does
  go on firing if the gun is up (`:947`, `:982`). Keep both.
- **Aim on a key or another mouse button:** the mouse must aim while it is held, or while Toggle is on. Today that looks only at the right button (`input.rs:784-786`).
- **Aim or Fire on a plain button** must behave as the trigger does: hold, release during a shot, during a reload, automatic weapons.
- **Knife** keeps tap and hold (`KNIFE_HOLD`, `input.rs:433`) on any button. On the wheel a notch is a tap.
- **Focus loss and unplugging** let go of everything, as today; a held Aim on a mouse button and a toggled aim too (section 4).
- **Two controllers:** both use the same set. Labels follow the one used last.
- **Movies** are skipped by any controller button, and by a fixed list of keys that has E (`uikit.rs:606-616`). Add the player's Action key.
- **Steam Deck, Desktop Mode:** Steam's copies of buttons as keys are dropped by time, whatever they are bound to (`steam_kbm.rs:202-270`). The middle mouse button must go through the same filter.
- **Steam Deck, Gaming Mode:** a finger on the right trackpad moves the right stick of Steam's pad. Then no "other stick" direction may fire, as Zoom is held back today (`trackpad::on_stick`, `input.rs:1073`), nor
  when the finger can't be read (`stick_aims`). L4 to R5 aren't on Steam's pad: they are read from the controller's own reports, as the finger is (`steam_finger.rs` `Backs`, 2027-01-01). With the sticks swapped the trackpad would walk: **to check**, and if it can't be told apart, the row's line says so on a Deck.
- **Mouse side and middle buttons** aren't passed on at all today (`window.rs:396-408`).
- **Notices:** "Control scheme changed." draws over the page's top corners as on the settings page. During "Press a button" the other device doesn't change the scheme. Achievement notices wait, as they do for every window of the port's.
- **A mission under it** stays paused. 20, 40 and 60 fps: capture and countdown go by time, not frames.
- **No real screenshot exists** of: the settings page over the pause menu in v1.4.3 with a controller, the picture with four face rows, prompts with key names of other layouts. Check them in the build.

### Test list

Hidden (`RE4_HIDDEN=1`), muted, one at a time, Beginner, on a copy of the save folder, `RE4_SETTINGS=1`.

1. **Nothing changed:** every existing scripted run gives the same log. The five pictures and all bars are pixel-equal to v1.4.3, on `RE4_DEVICE=xbox`, `ps5`, `switch`, `deck` and keyboard.
2. Each action in turn on another button, trigger, stick direction, key, mouse button and wheel (where allowed): it works in play, the old one doesn't.
3. Capture: held from before, both triggers, half a trigger, a drifting stick, each refused press, 5 seconds, Start, Esc, tap, focus loss, unplugging.
4. Swap in both directions, into an empty place, with a shared button, the same action's two places, Fire (RT) with Ashley (RB). No clash is ever left: a unit test with random changes.
5. Stuck test: clear everything on both tabs, restart, and get back to defaults with a controller only, a keyboard only, a mouse with Esc, and touch with the Deck's Start.
6. Reset one, reset a tab, No and Yes. The other tab and the settings page are untouched.
7. Prompts: the interact icon, "Take ...?", a cutscene, difficulty, map, item menu, inventory, scope, "?" icon, achievements list; changed, on the second place only, and empty.
8. Picture: B used, all D-pad directions different, sticks swapped, zoom on the D-pad, everything on paddles, two actions on a button; the five pictures; no text outside the panel, no crossing lines.
9. Keyboard picture: one key changed, all changed with the longest names, everything back (the drawing returns).
10. Switch: Reload set on Xbox X shows and works as Y on a Switch controller. Set on Switch and seen on Xbox. Combine stays X.
11. File: every line of the table in section 8, a read-only folder, v1.4.3 reading the new file and back.
12. Layouts: French, German, Russian keyboard: names on caps, and the same places work.
13. Scope: zoom sharing the D-pad; dodge out of the scope still works.
14. Pages: opened from both menus; Back returns to "Customize controls"; nothing leaks to the menu or the mission.
15. Real devices: a Deck in both modes (trackpads, L4 to R5), a Mac (Cmd, Option), Xbox, PS5 and Switch Pro controllers.
16. Windows: repeated screen grabs still differ (recording).
17. **Toggle,** with `RE4_PLAYERLOG=1`, on LT, the right mouse button, a plain button and a key: every line of the table in section 4. Up and down 20 times in a row; second press in mid-shot, mid-reload and in the scope; an automatic
    weapon with fire held; the last grenade thrown; hit and grabbed while aiming, then one press raises the gun again.
18. Toggle, the trigger: held at 45 to 55 % with small moves, it switches once. Held through a menu, it does nothing.
19. Toggle and pause: pause and resume (gun still up, second press lowers it); another weapon from the inventory; Alt+Tab; unplugging; a cutscene; death and checkpoint; the mode changed while the aim is on.
20. Toggle, both devices: on with LT then right mouse, and the other way, in all four mixes of Hold and Toggle. The gun is never left up with nothing on.
21. Toggle on a Deck, both modes: right trackpad aims once L2 was pressed, at the same speed as with L2 held; no double turn in Desktop Mode.
22. Hold: aim, pause, let go in the menu, resume: the gun goes down (the possible fault in section 4).
23. Toggle's words on the five pictures and in the list; the keyboard keeps its drawing; back to Hold gives today's picture.
24. The keyboard's list with 12, 13, 16 and 17 rows: the same space above and below, left and right (measured in the picture).
25. The pause menu's strip never shows while the page opens, is open, or closes, at 20, 40 and 60 fps.

## 11. Building it

### Steps for dev-recomp

| Step | What | Size | Main risk |
|---|---|---|---|
| 1 | `bindings.rs`: actions, inputs (button, trigger, stick direction, key, mouse, wheel), defaults, "is it down", clash and swap rules with unit tests | medium | - |
| 2 | Read them everywhere: `input.rs` `:451-454`, `:767-835`, `:865-1091`, `:1618-1620`, `:2121-2210`, `:2235-2267`, `:2762-2767`, `:2892-2898`; `uikit.rs:606`; mouse buttons in `window.rs:393-408` | large | the core of the controls: aim, fire and knife timing. Test 1 must pass before going on. |
| 2b | Aim mode: one "aim on" for each device, in place of `s.right_mouse` and `s.lt > 0.5` at `input.rs:784-791`, `:865-866`, `:918-946`, `:2762`; the lowering kept through menus | medium | a gun left up or that comes up by itself. After step 2 and test 1, as its own change. |
| 3 | Saving, `RE4_BIND` | small | - |
| 4 | Prompts: `Act` and prompt calls from bindings, new glyphs, layout names | medium | bar width moves the game's buttons |
| 5 | The page and the capture | large | what is held when it opens and closes; scroll bar taken from the achievements list, which has its own row size (`achievements_ui.rs:108-190`) |
| 6 | The controllers' picture: `conv.py` split into drawing and rows, `controls.rs` writes the words | large | the default must stay the same; the generator needs the font measurements kept in `build/kept-controls-font` |
| 7 | The keyboard's list, and "Aim (toggle)" in its drawing | small | - |
| 8 | Steam Deck and Mac | medium | real devices only |
| 9 | README, `DESIGN-CONTROLS.md`, `DESIGN-SETTINGS.md`, `DEVELOPMENT.md`, the generator's README, the header of `input.rs` | small | - |

- Steps 1 to 3 show nothing on screen, so they need no mock. They still wait for the user's word to build. Steps 4 to 7 need approved mocks.
- Release nothing between 2 and 6: buttons that don't match the prompts would be worse than fixed ones.
- The controls screen rule: any action added later goes into `bindings.rs`, this page and the picture in the same change.

### Mocks for designer-ui-ux

Built on real v1.4.3 screenshots and the settings mocks in `build/mock/settings`, 960 x 640, in `build/mock/remapping`.

**On every picture of the page** (`r2` to `r8`): the fixed heading line with Main and Second, six rows, "Page" on the bar, the pause strip's case, count and money not there.

**Made already, to change**

| Mock | Change |
|---|---|
| `r1` | As it is: Reset is dimmed, so Move shows W / S. Add `r1b`, Xbox, box on "Reset to defaults", both buttons lit: Move with the whole D-pad, Select, Back; the line "Puts every setting above back. Your buttons stay." |
| `r2` | Rows Move / aim, Aim, **Aim mode: Hold**, Fire, Action, Knife. Box on Knife's main place. |
| `r2b`, new | The same with **Aim mode: Toggle**, box on that row, its back arrow, line "Press once to aim, again to lower the gun.", bar Move (up / down), Page, Change, Default, Back; "Reset controller" lit |
| `r3` | Scrolled to Knife, Reload, Ashley, Inventory / Map, Turn around / Step back, Aiming - Step forward ("Not set"). Line "Knife is now on" with the X picture, as drawn now. |
| `r4` | Rows as `r2`, "Press a button... 4" in Aim's place, bar with Cancel only |
| `r5` | Rows Dodge / step (hold), Turn around, Step forward, Dodge left, Dodge right, Zoom in. Dashes for the empty ones. The line with Shift + A as keycaps. |
| `r10` | The D-pad's down row on one line: "Turn around / Zoom out". No small second line. |
| `r11` | Aim mode Toggle, main Aim L4, second L2: "Aim (toggle)" at both, "Aim (after L4)" at the right trackpad. D-pad: "Step forward / Zoom in", "Turn around / Zoom out", "Aiming - Dodge left", "Controls"; the right stick's zoom row and line are gone. The rest as now. |
| `r13` | Same 16 rows: eight in each column, centred between divider and panel end. "Aim (hold)". |
| `r13b`, new | An odd, short list: 13 rows (one key changed, no one-press dodges, Aim mode Toggle, so "Aim (toggle)"): six and six, "Controls" alone in the middle under them, the same space above and below |
| `r14` | No change |

**Still to make**

| Mock | Exact contents |
|---|---|
| `r6` | Page, Switch, Controller tab, all defaults, end of the list. Heading line "In menus", Main, Second. Six rows: Next page R, Help Minus, Item - Use ZR, Item - Combine X, Map - Zoom in ZR, Map - Zoom out ZL; second places with dashes. Scroll bar at its end. Box on Item - Combine's main place. Line "Choose a place, then press the button you want." Bar: Move, Page, Change, Clear, Back in the Switch's buttons. "Reset controller" dimmed. |
| `r7` | The page of `r3` dimmed under the question "Reset the controller's buttons?", No and Yes, in the look of "Quit game?", box on No. Bar: Select, Back. A small second picture with the longer text "Reset the keyboard and mouse?". |
| `r8` | A sheet of parts with a caption each: a locked place (Start, dimmed), an empty place, "Not set", the choice row at its first and last value, a refused press ("Menus need that one."), "Knife has no button now.", "No controller connected.", "Couldn't save", Reset dimmed and lit, the "In menus" heading inside the list, the longest bar on keyboard (Move, Page, Change, Clear, Default, Back) and on Xbox |
| `r9` | A glyph sheet, each at bar size and at interact size: L3, R3, the four single D-pad arms and the whole D-pad, the left and right stick with one arrow (up, down, left, right), Xbox paddles P1 to P4, Deck L4, L5, R4, R5, a numbered paddle, PS5 touchpad press, mouse left / right / middle / side 1 / side 2, wheel up and down; keycaps L Shift, R Ctrl, Num Enter, PgDn, Bksp, one French and one Russian letter |
| `r12` | Two controls pictures. **PS5:** Aim mode Toggle ("Aim (toggle)" at L2), Reload on L1 and Knife on Square, touchpad "Controls", everything else default. **Switch:** B used (four face rows, order A, B, Y, X), Reload on Y as default, Zoom on D-pad up and down shared with the steps, sticks not swapped, "Aim (hold)" at ZL. |
| `r15` | Today's drawn keyboard picture with one difference, "Aim (toggle)", to see that it fits by the mouse |

Also needed first: a `tester` run for current screenshots of the settings page and of all five pictures in play.

## 12. What the user decided

Answers of 2026-12-27, after seeing the first mocks:

| Question | The user's words | So |
|---|---|---|
| 1. "All the toggles": prompts only, or hold / toggle for aiming too? | "Add Aim: Hold or Toggle option pls." | prompts, and the Aim mode row (section 4) |
| 2. Keyboard and mouse too, on their own tab? | "ok" | yes |
| 3. One set for all controllers? | "Yeah i think taht is best." | one set |
| 4. A button in use swaps without asking, with a line that says what moved? | "ok" | yes |
| 5. The keyboard's help picture becomes a list once a key was changed? | "I see, makes sense just make it centered." | yes, centred both ways (section 7) |

**Approved, 2026-12-27:** the final mocks and the build. **Chosen in this spec, for the user to see in the mocks:** an aim mode for each tab, the word "Aim (toggle)", the fixed heading line, and what ends a toggled aim.

## 13. The rules it follows

- Kept: Esc is the pause in every port; pages on Q / E and LB / RB; fast held navigation; pointer hidden until the right stick moves, and the box wins over it; dimmed entries skipped;
  no pop, no blank screen; the game's own sounds; every key on the F1 picture; pointer captured in play; recording on Windows.
- **Could break by the player's own choice:** "B does nothing in play" and "knife shoulder never slashes" are today's defaults and stay so, but a player can now change them.
- **Changed by the user's request:** `DESIGN-CONTROLS.md` rules 1 and 2 say that mouse aiming needs the right button held. With Toggle it needs the aim switched on. Hold stays the default. That file describes what is in the game,
  so it gets this in step 9, not before.
- **Changed for everybody:** key names follow the keyboard's layout, and the Action button also takes / goes on in message windows on controllers (with the defaults it is A, so nothing is different).

## 14. As built: where it differs

- **Clashes in the file** (and in `RE4_BIND`): the place that loses is empty. Only a change on the page swaps.
- **R3 for the "In menus" rows, and the left trackpad's press, on a Deck** are refused by the page (`refused_on_deck`), not by the file: a set made elsewhere (a PS5 controller's touchpad) keeps them.
- **Action on R3 on a Deck:** with Steam's pad R3 is the trackpad's click in the "Take ...?" and message windows too, so there only A takes, and A is shown.
- **The larger stick direction wins** in play only if the other one has an action too; otherwise the one with an action works.
- **A trigger held when a menu opens** must be let go before it does anything there (Use, map zoom).
- **Clicking the middle or a side mouse button** changes the prompts to the keyboard's.
- **The controllers' rows** are placed by `controls_rows.rs`; `controls.rs` has the names and the keyboard's list. The generator writes the drawing, the places its lines go to, and the rows' glyphs.
- **View with long words** (more than fit between the shoulder rows) stands 16 points higher; on a Deck its row goes to the middle at the bottom, without a line. So do two or more directions of a stick
  that has no room for them.
- **"More: Recomp settings"** comes after 6 rows on a Deck and a PS5 controller, 8 on the others.
- **Right trackpad on a Deck:** "Aim" alone when Aim is on a D-pad or stick direction and the middle rows reach up to it.
- **Paddles** are on the picture if a controller that has them was connected, and always on a Deck.
- **Four long key names in a row** ("Num Enter" and the like, for Move or Dodge) are drawn smaller in the keyboard's list. The name stays.
- **"Press a button":** the page is dimmed by a dark veil, its own row less. A stick counts as let go under 40 %, so one that rests off its middle can still be used. A stick still tilted
  when it ends moves neither the box nor the pointer until it is let go (in the middle, or under 40 % for 0.3 s). A thumb resting on a Deck's stick (Misc1) doesn't count as a held button.
- **An action that loses one of its two buttons,** to a press or to Default, is named in the line too: "Fire is now only on [Space]".
- **When nothing else moved,** the bottom line says where the action is now: "Aim is now on [LB]".
- **Previous and Next page on back buttons or the touchpad only:** on a controller without them the same stand-in works too, and the prompts show it. The row's line: "Not on this controller: [LB] does it too."
  Any other action's prompt shows the first of its two buttons that the controller in use has.
- **The wheel:** on the Map page it zooms, also when Use or Combine has it. In the message windows a wheel direction that is Action goes on.
- **Toggle:** a gun the game itself lowers stays down. A tap on the Deck's left trackpad switches a toggled aim that is on the D-pad (with Hold it does nothing: a tap can't be held).
- **Previous and Next page never stop working.** This page is behind a page of the pause menu, and with only a keyboard there was no way to it once both had nothing (found by the stuck test). Without a
  button of their own they keep LB / RB or Q / E, or the next free one if that has another job in menus. The prompts show it, and the row's line says so: "While it has none, [LB] does it: the way here must stay."
- **Reset starts with the page at the end of the list,** where the button is reached; after Yes the box is on the first row.
- **A Mac's "delete" key** is Backspace, and a MacBook has no other (Delete is fn+delete). On a Mac, on this page, it clears the place with the box and never goes back; where there is nothing to clear it does
  nothing. In the reset question it is still No, and during "Press a button" it can still be chosen. The bar says "delete". On caps Backspace is "delete" and Delete "fwd delete" there, instead of Bksp and Del.
- **Signs on keys:** the game's font has no `[ ] \ ^ _ { | } ~ < >`, no backtick and no accents alone, so these are drawn (`marks.rs`), and so are ² and letters with other accents (Č, Ş, Ł). A sign nobody can
  show, or one that another key already has, becomes the US keyboard's sign if no key has that, or else a word: "Quote", "L Bracket". The key beside the left Shift is "ISO key" then.
- **Buttons pressed together are one press.** When "Press a button" begins, takes one, refuses one or is cancelled, and when the reset question comes or is answered, whatever else is pressed in that pass, or in the next
  0.5 s while something is still held, does nothing until it is let go. (After 0.5 s a new press counts again: a stuck button must not lock the page.) After a refused press everything must be let go before the
  next one is taken, and Start, Esc or a tap that came with a press doesn't cancel. Several of the page's own buttons in one pass: only one counts, in the order Set, Back, Clear, Default.
- **No two keys have the same name.** On Linux a key that waits for a letter (an accent) shows the US keyboard's sign in that place, because SDL doesn't tell which accent it is.
- **The drawn keyboard's letters** in the controls picture are text: a sign the font lacks stays the US letter there.

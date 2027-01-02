# Handoff: the take / message windows and scrolling lists

What the RE4 port (`tools/re4-run`) changed in the game's "Take ...?" and "900PTAS taken" windows, and how its menus
scroll lists with keys, the controller and the mouse wheel. Written so the same work can be redone or ported (for
example to the RE:VS port, which shares the LYT layout classes). Rounds 6-8 of the user's requests; see
`DEVELOPMENT.md` "User round 6 / 7 / 8" for the history.

## Background: the game's layouts

Every on-screen UI is a tree of `LYT_CmpProduct` parts, drawn by `LYT_CmpProduct::Draw` (0x2f184 in RE4 1.04.10).
The port hooks its entry (`lyt.rs` `on_draw`): the first call of a tree is its root. A part:

| Offset | Field |
|---|---|
| +0x08 | layout node; node +0x30 = the part's name (C string) |
| +0x0c / +0x18 | children array / child count |
| +0x30 / +0x34 | x / y (layout) |
| +0x3c..+0x48 | screen rect x, y, w, h (landscape points 480 x 320, i32) |
| +0x58 / +0x5c, +0x64 / +0x68 | drawn position x / y (two copies) |
| +0x4c | alpha |
| +0x50 / +0x51 | enabled / visible |
| +0xb0 / +0xb4, +0xc4 / +0xc8 | a button's touch areas, x / y |

A part's class is told by vtable slot 11 (`doMsgProc`): Button, PushButton, ActionButton, Slider, Toggle,
TableViewItem (list rows), PageControl (`lyt.rs` `MARKS`). `lyt::buttons()` lists the buttons of the last frame
with name, root name, kind, enabled and rect; `input.rs` `menu()` drives a focus box over them.

## 1. Take window (`MesWinItm`) and message window (`MesWinNor`)

### The user's design

- **Take ("Take "Yellow Herb"?")**: the game draws its two round buttons stacked on the right edge (return above,
  checkmark below). They now sit side by side under the window's right half, the checkmark (`ActBtn_Get`) at centre
  (285, 232) and the return button at (349, 232). The window itself spans about x 98-381, y 104-216.
- **Take with Use (2027-01-01):** a healing item while Leon is hurt has a third button, `ActBtn_Use`, at (221, 232). The three have
  words under their keys (`lyt.rs` `take_words`, in the game's language). Every button is placed and pressed **by its name**
  (`ActBtn_Use`, `ActBtn_Get`, `ActBtn_Cansel`, and `ActBtn_Next` of "... taken"); one with another name stays where it is, without
  a key. See `DESIGN-ITEM-WINDOW.md`.
- **Message ("900PTAS taken", "A letter with scribbles...", the tutorial pages)**: same window, laid out like the take
  window (round 10): the arrow `BtnNext` (game place: rect 409, 249) goes where the checkmark is, (285, 232), with
  **E** under it; the double arrow `BtnSkip` (game place: rect 7, 249, bottom left) goes where the return button is,
  (349, 232), with **Esc** under it. The focus box can go to Skip; a new page starts it (hidden) on Next.
- Under each moved button the port draws its key: **E** (controller **A**) under the checkmark / arrow, **Esc**
  (controller **B**) under the return button. Keycap 13 points tall, its centre 1 point below the button's bottom
  (`input.rs` `TAKE_KEY`, `TAKE_KEY_GAP`; drawn with `actions::prompt`, the same keycap / pad disc as the bar).
- The actions bar (bottom left, "Enter Select / Esc Back") is **not drawn** while either window is up.
- The focus box is **not drawn when the window opens**; it sits on the checkmark / arrow, unseen. The first direction
  press only shows it there (it doesn't move); after that the keys move it. A mouse move over a button shows it on
  that button.
- **E**, **Enter / Space** and **A** take the item / go on (press the checkmark or arrow). **Esc / B** press the return
  button (`back_button`: `BtnBack`, `BtnNo`, `BtnSkip`, then the take window's `ActBtn_Cansel`, or `ActBtn_Next` of "... taken"; never Use).

A first try misread the user's mockup: the white boxes on the right edge marked where the buttons *had been* (painted
out), not where they should go. Moving the buttons "there" changed nothing.

### Cutscene windows and item-taken windows (round 9)

- **Cutscenes** (`Sub_GmEvent`, also any screen with `BtnNext`): the same rules without moving anything: the box
  starts hidden on Next, the bar shows **E** Next (A) and Esc Skip (B), E / Enter / A press Next, and `BtnSkip` is
  out of the focus while Next is there.
- **Item taken** (`MesWinItm` with a single button: "Spinel" taken, "Playing Manual 1" taken): that button counts as
  the window's primary (`input.rs` `is_primary`), so it gets E under it, E / Enter / A, and the hidden box. `place_buttons`
  puts it (`ActBtn_Next`) at the return spot (349, 232).

### How the move works (`lyt.rs`)

- `window_spot(root, name)` gives each button's target centre (`TAKE_USE_AT`, `TAKE_GET_AT`, `TAKE_CANCEL_AT`, `MESSAGE_NEXT_AT`).
- `place_buttons` runs in `on_draw` before the walk, for the roots `MesWinItm` and `MesWinNor`. For each Button /
  ActionButton under the root that has a spot, it computes `dx, dy` from its current screen rect's centre to the
  target and adds them to: the button's touch areas (+0xb0/+0xb4, +0xc4/+0xc8) and, for the button and every part
  under it (`shift_xy`), +0x30/+0x34, +0x3c/+0x40, +0x58/+0x5c, +0x64/+0x68.
- It is a move *from where the button is now*, so it is the same every frame whether or not the game puts the button
  back (it does while the window slides in); nothing accumulates.
- **The touch areas are set, not moved** (round 10): from the button's new rect plus their offset from it (inner +5,
  outer -8; any offset further than 16 points is taken as left behind and replaced by those). They used to be moved
  by the same `dx, dy`; when the game put the picture back without the touch areas (a window reused after a
  mission; the likely cause, not reproduced), the second move took them off the button: the window showed, the box moved, but no press (key,
  controller, mouse) did anything. `RE4_PLACELOG=1` prints each move with the rect and touch areas.
- The button a window acts on is decided in `input.rs` `is_primary`: any `BtnNext`, the take window's checkmark, or
  the only button of a take window.

The game's files are never changed; the move is in memory, each draw.

### Why the box used to start on the return button

The window slides in. When a new screen appears, `menu()` picks a button (a popup's first new button, a list's
first row, else a `preferred` one: OK / Start / Continue / Yes / Select / Next / `ActBtn_Get`) and stored only its
**centre point**. Each frame the focus resolves to the button nearest that point. The point was the checkmark's first
place (mid-slide); once the window settled, the return button was nearest. Fix: `State::focus_name` keeps the chosen
button's name (not for list rows, which are recycled cells) and re-centres the focus on it every frame until the
player moves the box (direction keys, mouse hover). This applies to every screen, not only these windows.

### Input wiring (`input.rs` `menu`)

- `State::box_hidden` is set when the chosen button `is_primary`; `g.focus` is `None` while it is set.
  Cleared by the first direction press (that press only reveals: `reveal`, no step) or a hover over a button.
- E: `pressed(s, "window_action", down(E))` presses the enabled `is_primary` button. E in menus otherwise is the
  next page / Story-Mercenaries switch (`Q / E`), which these windows don't have. E is no longer a general menu
  confirm. Keys held across the gameplay / menu switch are ignored until released (`stale_keys`), so the E that
  opened the window doesn't also take the item.
- The bar is skipped by clearing `acts` when any take window button or `MesWinNor` `BtnNext` is on screen.

### Not checked by script

No scripted path reaches an item or a PTAS pickup (the user's save's title focus and timing drift between runs;
`build/home_base`'s chapter 1 start has none near). The user checked the take window in their game.

## 2. Scrolling lists

### The list and its rows

Lists are `LYT_Cmp_TableView`s whose rows are `LYT_Cmp_TableViewItem` cells (`Item0`..`Item5`), **recycled**: while
the list moves, cells change place and the edge ones shrink to about 1 point tall. The game scrolls only by touch
(a finger drag on the list, with momentum when lifted while moving).

### Screen signature (box jumping while scrolling)

`menu()` notices a new screen by a signature of the focusable buttons' names. Recycled rows changing made it look like
a popup (new buttons: the top one got the box). The signature now counts a list once (`#list` stands for all rows),
and the popup check treats rows the same way.

### Keys and controller: one row past the edge

Up / Down moves the box row by row (`step`: nearest button that way). Past the first / last visible row, `step`
finds nothing: `queue_scroll` drags the list by exactly one row on finger 3 (the menu finger, `PRESS`), slowing to a
stop (down at the tallest visible row's centre, then 0.55, 0.9, 0.98 and 1 row: `SCROLL_DRAG`, then lifted). The game
glides on at the speed of the last move even after a rest: an even drag, held still 3 frames, moved two rows (until
2026-12-16). The box stays on the same spot, which now holds the next row. Holding the direction
repeats (0.22 s, then every 0.055 s: `NAV_DELAY`, `NAV_REPEAT`).

### Mouse wheel: a flick with momentum

- `window.rs` turns `MouseWheel` into `Input::Wheel(n)` (positive: away from the user; "flipped" devices inverted).
- `State::wheel` adds the notches (clamped to +-6). Each pass of `menu()`, if no drag is playing, all pending notches
  become one `queue_flick` on the list **under the mouse** (else the focused row's list, else the screen's first
  list): finger down at that list's tallest row, moved `WHEEL_ROWS` (0.6) rows per notch in `WHEEL_FLICK_FRAMES`
  (3) frames and **lifted while still moving**, so the game's own momentum glides the list on, like a mouse drag.
  Wheel away = rows above come in.
- The first version (one slow `queue_scroll` per notch) felt too slow to the user.
- Measured: one notch moves about one row; two quick notches up glided four rows.
- Tuning: `WHEEL_ROWS` (distance per notch; momentum grows with speed) and `WHEEL_FLICK_FRAMES` (fewer = faster).
- In gameplay the wheel zooms a scope (up in, down out) and does nothing otherwise.

### Pages

Lists split into pages (the inventory's categories, a `LYT_Cmp_PageControl`) change with Q / E or LB / RB:
`queue_swipe`, a sideways swipe across the middle of the screen. Without a page control, the same keys press the
chapter lists' `BtnMode` (Story / Mercenaries).

## Testing aids

- `RE4_LYT=1` prints the buttons every 30 frames; `=2` also the visible trees (names, rects, flags).
- `RE4_INPUTLOG=1` logs "menu: ..." lines (presses, scrolls, wheel flicks, the window action).
- Scripted input: `--key=F1-F2:NAME` (SDL key names), `Pad:a`, `Axis:lefttrigger=1`, `MouseRight` (held),
  `MouseMove:dx,dy` (every frame), `Wheel:n` (at F1).
- Example (chapter list, Normal save): `--home` a copy of `build/home_base`, `--tap=200:240,200 --tap=500:240,93
  --tap=650:240,277 --key=800-801:Wheel:-1 --key=1000-1001:Wheel:2 --shots=...`.

## Files

| File | What |
|---|---|
| `tools/re4-run/src/lyt.rs` | `TAKE_WINDOW`, `TAKE_GET`, `MESSAGE_WINDOW`, `MESSAGE_NEXT`, the `*_AT` spots, `window_spot`, `place_buttons`, `shift_xy` |
| `tools/re4-run/src/input.rs` | `is_primary`, `focus_name`, `box_hidden`, the E action, keys under the buttons, bar hiding, `queue_scroll`, `queue_flick`, wheel handling, `#list` signature |
| `tools/re4-run/src/actions.rs` | `prompt` / `prompt_pad` (a key or pad button at any size and place) |
| `tools/re4-run/src/window.rs` | `Input::Wheel` |

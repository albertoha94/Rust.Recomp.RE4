# Controls design notes

Decisions the user made about how the port plays on PC. dev-recomp and designer-ui-ux follow them in this port and
carry them to the others (RE:M3D, RE:VS, ...) where they apply. The user's newest words win; add each new decision
here with its date. Anything visual needs a designer-ui-ux mock the user approves before it is built.

## Rules for every port

1. **Pointer in gameplay:** hidden and held at the window's centre all through play, aiming or not; mouse aiming
   still needs the right button held. Released and shown at once on focus loss / Alt+Tab, pause, any menu or
   popup, loading / results, the end of a mission and closing; taken again when play resumes.
2. **Mouse aiming:** hold the right button; aim moves in proportion to the mouse, the same at 30 and 60 fps;
   the game's own aim speed and invert options apply. In RE4 since 2026-12-15 (`aim.rs`), for the gun, the scope
   (finer by its zoom) and the knife. The knife turns as far as the gun for the same move (the Firearm speed). On keys
   and controllers it has its own speed, Fast by default (user, 2026-12-15; Very fast was too fast).
3. **Menus fade** in and out, never pop; never a blank screen between pages.
4. **Select / back:** A / Enter / Space / left click select; B / Esc / Backspace / right click go back; on the top
   menu Back becomes Quit through a confirm dialog. Every action plays the game's own sound.
5. **Actions bar** bottom left: only what works on the current screen, for the device used last, in the order
   Move, Page / Mode, Change / Adjust, Select / Next, OK, item actions, Help, then Back / Skip / Quit last; the same on every
   screen and device. Move appears only in the achievements list and on the map (user, 2026-12-19).
   The inventory's item menu has no Equip or Discard key or hint (a weapon's menu: Select, Help, Back): the menu's
   own buttons only. Use and Combine keep 1 / RT and 2 / X (user, 2026-12-20).
6. **Keyboard and mouse:** W A S D move, Shift + W A S D move while aiming (dodges, step), mouse aims and fires.
7. **Controller menus:** held D-pad / left stick repeats after 0.22 s, then every 0.055 s; past a list's edge a
   held direction scrolls a row every 8 frames. The pointer is hidden when a screen opens with the controller and
   shows once the right stick moves it (420 points/s at full tilt, from the focused button). The pointer takes the
   selection box only while it moves: a D-pad choice stands even with the pointer over another button.
8. **Dual-screen ports:** top screen only, full screen 16:9; touch menus pop up by themselves over a dimmed top
   screen.
9. **No pointer arrow on menu rows;** the only drawn pointer is the mouse cursor.
10. **Per-device prompts:** labels, glyphs, the scheme icon (top right, with "Control scheme changed.") and the
    F1 / View controls picture follow the device that sent the last input: keyboard and mouse, Xbox, PS5 or Switch
    (Steam Deck its own, 2026-12-13; picked from USB ids: Sony 054c, Nintendo 057e, else Xbox; `RE4_DEVICE` forces one in tests). Pictures
    crossfade when the device changes. Before any input: the controller if one is connected.
11. **No touch buttons left on PC (2026-12-10):** every original iOS on-screen button that a PC control replaces is
    hidden (picture hidden, touch area kept if the port taps it). None may remain; Ashley's button (`ActBtn_Ash`)
    has been hidden since that day (`lyt.rs` `HUD_HIDDEN`). When adding a PC control for a touch button, hide that
    button in the same change.
12. **Hot-plug (2026-12-10):** connecting a controller at any time, title screen included, works at once, and its
    first input switches prompts, icon and controls picture to it. Unplugging shows "Control disconnected" and
    falls back to keyboard and mouse prompts. Nothing waits for a restart.
13. **Controller parity (2026-12-10):** whatever the keyboard / mouse can do, the controller can too (e.g. scope
    zoom). A new keyboard action ships with its controller button.

## Controller buttons by printed label

Buttons are read by the label printed on them (window.rs `Button::of`), so A confirms on every controller, on
whichever side it sits (Nintendo's A is the right-hand button).

| Action | Xbox | PS5 | Switch (2026-12-10) | Keyboard / mouse |
|---|---|---|---|---|
| Action / confirm | A | Cross | **A** (right) | E (gameplay), Enter |
| Back / cancel / Skip | B | Circle | **B** | Esc |
| Reload | X | Square | **Y** (left) | R |
| Menu (inventory, map) | Y, Start | Triangle, Options | **X** (top), Plus | Tab, Esc |
| Knife | **LB** | **L1** | **L** | F |
| Call / wait for Ashley | **RB** | **R1** | **R** | Q |
| Aim / fire | LT / RT | L2 / R2 | ZL / ZR | right / left mouse |
| Scope zoom | right stick up / down | same | **right stick up / down** | mouse wheel |
| Dodges, turn around, step | D-pad | D-pad | D-pad | Shift + W A S D |
| Controls picture | View | Create | Minus | F1 |
| Close the controls picture | B, View | Circle, Create | **B**, Minus | Esc, F1 |
| Menu pages | LB / RB | L1 / R1 | L / R | Q / E |
| Difficulty screen: easier / harder (2026-12-16) | LB / RB | L1 / R1 | L / R | Q / E |
| Map page: move (2026-12-16) | left stick, D-pad | same | same | W A S D, arrows |
| Map page: zoom out / in (2026-12-16) | LT / RT | L2 / R2 | ZL / ZR | wheel down / up, - / + |

- **Why (2026-12-10):** A confirms (right-hand on Switch, as in Nintendo's games), B goes back, by printed
  label. Reload and inventory, after the user's test on a real Switch 1 Pro: **on Switch only, printed Y reloads
  and printed X opens the inventory**; Xbox / PS5 keep X / Square reload and Y / Triangle inventory. (By place
  this is the same on all pads: reload on the left face button, inventory on the top one.)
  **The user tested the whole layout on a Switch 1 Pro and approved it (2026-12-10).** The knife moved off B to the left shoulder and
  Ashley to the right shoulder, the same on every controller (Xbox LB / RB, PS5 L1 / R1, Switch L / R). In menus
  the shoulders still switch pages (no conflict: gameplay and menus never read them at once).
- **B / Circle in gameplay does nothing** (no knife, no slash; the user, 2026-12-10), except close the controls
  picture (the user, 2026-12-11: Esc / B close it, and only it: the press doesn't open the menu too). It stays Back in menus and
  Skip in cutscenes. With the knife out, RT / R2 / ZR slashes; pressing the knife shoulder (LB / L1 / L)
  again puts the knife away and never slashes (the user, 2026-12-10). Keyboard the same: left click / Space
  slash, F again puts the knife away (2026-12-10).
- **Scope zoom on the controller:** while scoped, right stick up zooms in, down zooms out: one step per push
  past the dead zone, repeating while held (every 0.35 s). The left stick keeps turning the scope. The wheel matches:
  up in, down out (built 2026-12-10, `player::zoom`). While scoped the
  actions bar shows "Zoom" with the wheel or the right stick (mock approved and built 2026-12-15).
- **Help screen rows (2026-12-10), on every device's controls picture:**
  - "Aiming - Step fwd / back" (this exact wording on every picture, pads and keyboard): D-pad up / down,
    Shift + W / S.
  - "Aiming - Dodge": D-pad left / right, Shift + A / D.
  - Controllers: right stick "Scope - Zoom in / out". Keyboard / mouse: mouse wheel "Scope - Zoom".
  - Steam Deck only: right trackpad "Aim (hold L2)" (2026-12-18), left trackpad "Aiming - Dodge" (2026-12-19).
  - Picture changes go through a designer-ui-ux mock.

## Controllers tested

- Xbox: tested.
- **Switch 1 Pro Controller: tested 2026-12-10** (user); the full layout above approved on it.
- **Switch 2 Pro Controller: tested over USB 2026-12-10** (user), all buttons right. Needs SDL3 with libusb
  (`libusb-1.0.dll` next to the exe), **USB only** (SDL has no Bluetooth support for it yet), and **Steam fully
  closed** (Steam holds the controller and SDL's libusb open fails). Say all three in the README.
- PS5: tested on the controller 2026-12-10 (user), all buttons.
- **Steam Deck: its own picture, icon and labels (2026-12-13, user)**, see below.
- **macOS, wired Xbox One / Series pads over USB (e.g. PowerA) (2026-12-14, user):** work like any other Xbox pad,
  sticks included, with the same labels, layout and controls picture.

## Steam Deck (2026-12-13, user)

- **Own controls picture:** a drawing of the Deck, not the Xbox one; **own scheme icon** (top right). The user
  approved the art 2026-12-13.
- **The picture names the right trackpad (2026-12-18, user, mock variant A):** "Aim (hold L2)" under the drawing, with a square "R"
  glyph and the trackpad lit like the other used controls. "Scope - Zoom in / out" moved above the drawing, beside "Controls". Only
  the aim is named: the trackpad's pointer and click in menus are not on the picture.
- **And the left trackpad (2026-12-19, user, mock variant A):** "Aiming - Dodge" under the drawing, with a square "L" glyph and that
  trackpad lit too. "Move / aim" moved above the drawing, "Controls" one row down and to the left. The D-pad's rows stay.
- **Labels:** the shoulders and triggers read **L1 / R1 / L2 / R2** on the Deck (knife L1, Ashley R1, aim / fire
  L2 / R2, menu pages L1 / R1); the face buttons keep the Xbox labels.
- **Desktop Mode:** Steam's desktop layout sends fake keys / mouse alongside the pad. Those are ignored while the
  pad is in use, so prompts stay on the Deck and "Control scheme changed." no longer flips on every press.
- **Touchscreen (2026-12-15, user):** a tap presses what it touches in menus, but never switches the scheme or the
  prompts and draws no pointer. In gameplay taps do nothing.
- **Right trackpad (2026-12-16, user):** while L2 is held or the knife is out it turns the aim (gun, knife, scope) as far
  as the finger moves, like the mouse: no speed, no rolling on, and touching down or lifting moves nothing. The sticks
  work as before and the prompts don't change. Details: `HANDOFF-THIRD-PERSON-SHOOTER.md` 4. The same in Gaming Mode with Steam's
  default layout, nothing to set up (2026-12-19).
- **Left trackpad (2026-12-19, user):** a tap is a press of the D-pad that way, in gameplay: dodge left / right and step forward / back
  while aiming, turn around. In Gaming Mode Steam's default layout does it (a touch is enough); in Desktop Mode the port does, on a short tap
  off the centre. A resting or sliding thumb, a tap in a corner or with the thumb on the left stick is none. Nothing in menus.
- **Right trackpad in menus (2026-12-18, user):** it moves the pointer, and pressing it is a click, held as long as it is pressed:
  buttons, sliders (knob and track), the map, lists, the achievements' scroll bar. One press is one click, and the prompts don't
  change. With the pointer on a slider, holding A holds the knob too (trackpad or right stick); after the D-pad or left stick moved the box, or
  with the pointer hidden, A does nothing on a slider. In Gaming Mode Steam sends the press as R3, so R3 clicks there. In
  gameplay the press does nothing.

## Leaving the game, the title and right click (2026-12-15, user)

- **Focus loss in gameplay** frees and shows the pointer and opens the game's own menu, which pauses it. Coming back
  leaves the menu open. Unplugging the last controller, when it was the device in use, pauses too. Controllers do
  nothing while another window has the focus. Cutscenes, movies and menus carry on.
- **Right click goes back in menus**, as Esc does (back, a dialog's No, cancel in "Take ...?"). It never skips a
  cutscene or message, and does nothing on the main menu. A right button held from gameplay doesn't count.
- **"Press any key"** takes any key or controller button (triggers too), except the modifiers, Print Screen, the volume and
  media keys, anything pressed with Alt or the Windows / Cmd key, and Guide / Share. Sticks don't count. The press is
  spent: held, it does nothing on the main menu.

## Using an item you find (2027-01-01, user)

- **"Take ...?" has Use, Take and Return side by side** when it is a healing item and Leon is hurt, each with its key and a word
  under it. Use is the inventory's "Item - Use": 1, RT (R2, ZR), or what the player chose. At full health: two buttons, no words.
- **A press uses it,** but only after the window has stood still for 0.3 s with that key up, so a trigger still held or tapped
  from a fight does nothing. Esc, Backspace, B and a right click never use it. All rules: `DESIGN-ITEM-WINDOW.md`.

## Difficulty screen (2026-12-16, user)

- **The left shoulder and Q go one difficulty easier, the right shoulder and E one harder** (Page Up / Down too), one step
  a press. The selection box stays where it is; from the Auto-aim switch it goes to OK when the switch goes away.
- **Labels at the arrows** (mock B): the button or key for each arrow beside it, for the device in use, and "Difficulty"
  first on the actions bar. Arrows, D-pad, mouse and touch work as before. The same screen opens from Game Over.

## Map page (2026-12-16, user)

- **"L2 / R2 zoom"** (mock B): the right trigger zooms in, the left one out, faster the deeper it is pressed. Wheel: a tenth of the
  whole zoom a notch; a press on the painted "+" / "-" the same, held it goes on. All of it takes 1.25 s.
- **The left stick, D-pad, W A S D and arrows move the map:** right shows what lies to the right. Full tilt crosses the map window's
  width in 1.25 s at any zoom, less tilt is slower, diagonals are no faster.
- **Zooming ticks with the lists' scroll sound:** once a notch or a new press, held about 7 times a second, silent at the ends. Dragging the knob
  keeps the game's own sound.
- **No selection box** on this page, and no "Select": A and Enter do nothing. Once the right stick has moved the pointer, A clicks
  with it ("?", "+", "-") or drags the map or the knob.
- **Held since before the page came** (or its help closed): does nothing until let go.
- **Labels:** "Move" first on the bar (left stick, or W A S D), and the trigger, or the wheel with an arrow, beside "+" and "-".

## Options pages (2026-12-18, user)

Sound, Controls, Control settings, Other settings, Language and Test, from the main menu and the pause menu.

- **The main menu's Options** has Sound, Controls and Language. "Get more" (Capcom's app store page) is gone, with Language in its place.

- **Back** (Esc, Backspace, B, right click) presses the page's OK: it saves and returns. "Back" is on the bar instead of "OK"; Menu still
  presses OK.
- **One box per row**: a slider, a pair of arrows or a switch is one row. The box starts on the first row, on Other settings on Icon
  Transparency, on Test on OK. Up and down go through the rows in order and don't wrap. The pause menu's Options starts on Sound.
- **Left / right** (arrows, A / D, D-pad, left stick) change the row. A slider: 5 % a press, to the next multiple of 5 %; held, after
  0.22 s, every 0.055 s; it stops at the ends. Arrows: one step a press. A switch: either direction flips it, once a press.
- **Enter / A** flips a switch and presses buttons; on a slider or arrows it does nothing (A holds the knob if the controller's pointer put the box there, "Steam Deck" above).
- **Moving never changes a value:** up / down win when both are held, and a left / right held while the box moves, or since before
  the page came, does nothing until let go.
- **Mouse:** the box follows it; the wheel changes the slider under it (5 % a notch, up is more), else the row with the box; a press
  on a slider's track brings the knob there and goes on as a drag. Let go anywhere, the value stays.
- **Sound:** the lists' scroll sound at each press and notch, held about 7 times a second, silent at the ends. Arrows, switch and the
  dragged knob keep the game's own.
- **Bar:** "Adjust" on a slider, "Change" on arrows and switches (A / D, or the D-pad with left and right lit), "Select" on a button.

## Recomp settings (2026-12-19, user)

The port's own page, in the Options of both menus (`DESIGN-SETTINGS.md`). It works as the options pages above, with these differences:

- **The box skips rows that can't be changed** (set at the start, full screen in Gaming Mode, Reset with nothing to reset), with every device.
- **Back** closes only this page, as does a click or tap outside the panel; the box is then on "Recomp settings". Nothing to confirm: a change counts
  at once, or after a restart where the row says so.
- **Full screen:** a click picks the half it is on; left, right, Enter and A go to the other one. The wheel doesn't change it.
- **No new key:** the F1 picture is as it was.

## Customize controls (2026-12-27, user)

Every table above has the default buttons. The player can change them in Recomp settings, "Customize controls" (`DESIGN-REMAPPING.md`), for all controllers together and for keyboard and mouse.

- **A main and a second place** for each action. A used button swaps without a question, and the bottom line says what moved.
- **Fixed:** Start and Esc open the menu in play; directions, Select and Back in menus; Alt+Enter; the mouse and the right trackpad aim.
- **Aim: Hold or Toggle,** each tab has its own.
- **Everything that names a button follows:** actions bar, interact prompt, "?" icon, message windows, controls pictures. With nothing changed they are as before, to the pixel.
- **A new action** goes into `bindings.rs`; its row on the page, its words on the pictures (`controls.rs` `words`) and its default come with it, in the same change.

## macOS (2026-12-13, user)

- **Green window button:** native full screen, in its own Space. The game keeps running while the green
  button's hover menu or a window resize is open (no freeze).
- **Option + Return** toggles full screen: the Mac's Alt + Enter.

## Testing a controls change

- Every device: keyboard / mouse, and each controller (or `RE4_DEVICE=xbox|ps5|switch`); check the actions bar,
  prompts, scheme icon and F1 / View picture.
- Plug a controller in on the title screen, in a menu and in gameplay; unplug it in each.
- Focus loss / Alt+Tab, pause, menus and the end of a mission: the pointer is released each time.
- 30 and 60 fps for anything that moves the aim or the scope.
- Gameplay HUD: no iOS touch button visible (Ashley's chapters, e.g. chapter 7 "To The Castle Gate").

## Launcher settings (2026-12-11, user)

- **Laser Sight Color**: Red (original, default), Blue, Green, Yellow. Only the color changes (beam and dot); range,
  length and behaviour stay the game's. Runner flag `--laser=blue|green|yellow`.
  The beam is always drawn to what it hits, or far into the distance, dot or no dot (the user, 2026-12-15).
- **Volume**: a 0-100 slider for the whole game (music, effects, movies), replacing Sound On/Off. Runner flag
  `--volume=N`; no flag = 100 = the game's own level.
- **Graphics** (AI-upscaled / Original) already covers using the game's original textures.
- ~~No on-screen achievement popup: RecompLauncher shows achievements.~~ Replaced 2026-12-15: the launcher can't show
  them, so the port does (a notice at the top centre, a round button on the main menu, a list: `ACHIEVEMENTS.md`
  "On screen").

## Quitting (2026-12-15, user)

- B / Circle / Esc on the main menu opens "Quit game?", with the box on No. B / Esc / a right click there is No. The
  window's own close button closes at once, as before. A right click on the main menu itself does nothing.

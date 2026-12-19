# Handoff: third person shooter controls (mouse aim, the hidden cursor, aim / knife handling)

How the RE4 port (`tools/re4-run`) turns a touch-only third person shooter into one played with mouse and keyboard
(and a controller): the mouse is captured during gameplay, aims while aiming, and the aim / fire / knife / lower
inputs are fed to the game so they behave like a PC shooter. Written so it can be redone or ported (for example to
the RE:VS port, which has the same kind of virtual stick and HUD buttons). History: `DEVELOPMENT.md` "User round 7"
(knife, mouse aim) and "User round 8 / 9" (lowering after a reload, the cursor captured all through gameplay).

Addresses and states are RE4 1.04.10. Coordinates are the game's landscape points, 480 x 320.

## 1. What the player gets

| Action | Keyboard / mouse | Controller |
|---|---|---|
| Move | W A S D, arrows | left stick |
| Aim (hold) | right mouse; **the mouse aims** while held | LT; left stick aims |
| Fire | left mouse while aiming, Space | RT |
| Knife | F: **held**, out until released; **tapped**, stays out; F again puts it away | LB (same) |
| Slash (knife out) | left mouse, Space | RT |
| Scope zoom in / out | wheel up / down | right stick up / down |
| Turn around / dodge back | Shift + S | D-pad down |
| Dodge left / right, step forward (aiming) | Shift + A / D, Shift + W | D-pad left / right / up |

- In gameplay the system cursor is **always hidden and kept inside the window** (no cursor drifting onto a second
  monitor, no click landing on the desktop). Mouse moves only do something while aiming (gun or knife).
- Out of gameplay (menus, inventory, cutscenes, the take windows) the cursor is let go at the window's centre and
  the port's menu pointer takes over (see `HANDOFF-MESSAGE-WINDOWS-AND-LISTS.md` and the RE:VS UI handoff).

## 2. How the game takes input (what the port drives)

The game is made for touch. Two inputs matter:

1. **The virtual stick.** Movement and, while aiming, turning the aim are a touch on the HUD's stick, finger 2
   (`STICK`), at its centre (73, 247) pushed up to 45 points (`STICK_RADIUS`; the game clamps there,
   `LYT_Cmp_VirtualPad::_Set_InputPoint`). The finger must go **down at the centre first** (the game takes the first
   point as the press), then move. While aiming, an axis past 44 points is "strong" (a fast turn); under it the
   aim turns slowly.
2. **HUD button bits.** Gun, Knife, Post (lower), Event... are bits the HUD sets in its input block. `player.rs`
   writes them at the player's step (hook on the mission main): `PENDING` bits are pressed once (`press`), `HELD`
   bits are ORed into the held word every step (`hold`). RE4: `GUN 0x80`, `KNIFE 0x100`, `POST 0x10`, `EVENT 0x20`.
   The game also has its own "double flick" (quick stick taps = dodge / turn); the port clears those bits and sends
   its own (Shift + W A S D, D-pad), else quick W A S D taps dodged by accident.

The player's state (hook on `_Change_State`, `player.rs`): `0` move, `1` raising the gun, `2` aiming (gun or knife),
`3` lowering, `6` firing / slashing, `7` reloading, `0x10` / `0x15` raising the knife, `0x11` / `0x14` putting the
knife away, `4` **looking through a scope** (the rifles; `_State_AtkAimScope`, case 4 of `Main_Mission`'s state
switch). `player::aiming()` = 1, 2, 4, 6; `ready_to_lower()` = 2, 4; `can_fire()` = 2, 4, 6; `idle()` = 0.
`RE4_PLAYERLOG=1` prints every press and state change.

## 3. Capturing the mouse during gameplay

- `window.rs` `set_relative(on)`: SDL relative mouse mode (cursor hidden, confined to the window, only moves
  reported). Called every pass from `input.rs` `gameplay()` with `player::in_gameplay(frame)` (the player's step ran
  in the last 5 presented frames: not menus, inventory, cutscenes). Cached, so SDL is only called on a change.
- **Letting go warps the cursor to the window's centre** (`warp_mouse_in_window`). Without it, SDL put the cursor
  back where it was when captured, often off the picture, and the menu pointer (which follows the last mouse
  position) disappeared off-screen. `input.rs` also forgets the last mouse position when gameplay ends, so the
  pointer starts at the centre (`POINTER_START`).
- While captured, `window.rs` reports only `Input::MouseDelta(dx, dy)` (from every `MouseMotion`'s `xrel`, `yrel`),
  no hover / drag positions. Left button down / up still arrive.
- A left click in gameplay that isn't fire or slash does **nothing**: the cursor is hidden, so it must not tap the
  HUD at a position the player can't see (`Input::Mouse` handler: `else if player::in_gameplay(frame) {}`).
- Losing the window focus clears held keys, buttons and sticks and lets the mouse go (`Input::Focus(false)`), and
  opens the game's menu to pause it (`pause_ask`). The mouse is only taken while the window has the focus.
- In menus the system cursor is hidden (`Window::set_cursor(false)`) and the port draws its pointer.

## 4. Mouse aim

The mouse turns the game's **aim angles** directly (`aim.rs`, 2026-12-15): the aim goes as far as the mouse moved, at any
speed. The virtual stick is only for the keys and the controller, which turn the aim exactly as before. Used at the same
time, both turns count (before, the keys won over the mouse and the mouse
over the stick).

- `MouseDelta` events add up in `State::mouse_delta` (the mouse's own counts, not scaled by the window). Each pass,
  `gameplay()` hands them to `aim::add` while the mouse aims (`mouse_aiming`: right mouse held, or the knife out), else
  `aim::clear`, so a move made before aiming doesn't jerk the aim.
- `aim::step`, at the start of each player step (20 a second), uses all of them:
  `degrees = counts x DEGREES_PER_COUNT x aim speed x scope field of view / 45`. The aim speed is the Firearm option's,
  for the knife too (the Knife option, Fast by default, is for keys and controllers), from the game's own table: 1/3,
  1/2, 1, 2, 3. "Reverse" (up / down swapped) counts too.
- **Gun and knife:** the player object's yaw (+0xa4, set with `GM_ObjBase::Set_TurnY`) and the character handler's pitch
  (+0x130, 0 to 65536, 3 units for one angle unit; `_Set_AimActBlend` turns it into the pose). The weapon is in the
  hands of that pose: the laser and the shot leave from it, and the camera is set from the same two numbers.
- **Scope:** the scope camera's pitch and yaw; the game makes the player's from them.
- **The camera** goes a third of the way to its place at each step, 0.3 s behind a turn. For the mouse `aim.rs` turns it
  and its mover (`GM_Hdl_Cam_Behind`) around the player at once, so the laser stays at its place on the screen. The
  game's own wall check runs after that.
- **The shot** leaves along the weapon's line as the last frame drew it: one step late, and at 60 fps a bit more. A flick
  and a click at once would hit where the flick began, so `aim::fire` turns that line too (`_Set_AimAttack` 0x70b60).
- **Lock-on.** When the laser newly touches something that can be locked on, the game takes the aim over (state 5,
  `_State_AtkAimMove`) and ignores all input until it is on the target. With the mouse it doesn't start while the mouse
  moves, nor in the half second after, and moving the mouse ends one under way. Keys and controllers: as before. The
  ordinary enemies have it switched off in their data (part byte +5 is -1), so it is rarely seen.
- While a shot goes off the mouse keeps turning the aim (the game lets the stick only with automatics). Raising the
  weapon, reloading, dodging, hit or grabbed: the aim doesn't turn, and those counts are forgotten.

**Tuning:** `DEGREES_PER_COUNT` in `aim.rs`: 0.04 degrees, 9000 counts for a full turn at the aim speed Normal (28.6 cm at
800 DPI, 14.3 cm at 1600). `RE4_AIMLOG=1` prints the angles at every player step.

**Steam Deck's right trackpad** (`trackpad.rs`, 2026-12-16): the same path, from SDL's touchpad events (trackpad 1, the
finger's place 0 to 1), while L2 is held or the knife is out. `DEGREES_PER_SWIPE` in `aim.rs`: 60 degrees for a swipe
across the whole pad at Normal. Steam's desktop layout also makes that trackpad a mouse, which rolls on after the finger
is lifted: mouse moves don't aim while a finger is on a trackpad, nor after it until the mouse has been still for 0.25 s.
With the controller in Steam's hands (Gaming Mode) SDL sees no trackpads: the finger is read from the controller's own reports
(`steam_finger.rs`, 2026-12-19) and takes the same path. If Steam's layout makes a mouse of the trackpad, mouse moves aim while L2 is held.

**Why not the stick.** Until 2026-12-15 the mouse's speed tilted the virtual stick. The stick turns at a speed with a top
speed (9 degrees a step at best), so a quick flick fell short, and slow moves under 5 % tilt did nothing.

## 5. Aim, fire, lower

- **Aim press** (right mouse or LT past half): `GUN` once if not already aiming (the HUD's gun button raises the
  gun), and `aim_held`.
- **No weapon, no aim** (the guard): the move state (`_State_Move` 0x8f9c0) goes into aiming on the gun bit
  without checking for a weapon; the game relies on its HUD, whose gun button is off when nothing is equipped
  (`_Set_InputBtns` 0x89fe0 reads the player's +0x5c and calls `Set_WepBtn` -> `LYT_CmpProduct::Set_State`). The
  port writes the bit itself, so with nothing equipped (out of grenades) a right click went into an empty aim, and
  the mouse then swung the camera around. `player.rs` reads the gun button's enabled flag at each player step
  (`GM_CtrlLyt_Input` +0x14 is `ActBtn_Gun`, a part's +0x50 its enabled flag) and `has_weapon()` gates the aim press
  in `input.rs`. The button is also off during events, so no aim starts there either. `RE4_PLAYERLOG=1` prints
  "weapon equipped / none" when it changes. Carrying it over: any input the port writes past the HUD must check what
  the HUD's own button would have allowed.
- **Aim release:** `lower` is set; each step, when `ready_to_lower()` (state 2), `POST` is pressed. The game takes
  "Post" only in state 2: a release during a shot's recoil (6) used to be ignored and left the gun up for good, so
  the request waits.
- **Release during a reload:** the reload is state 7. The request used to be dropped when the state wasn't
  "aiming", so the gun stayed up after the reload. It is now kept until the gun is down (`idle()`) and goes through
  when the reload ends in state 2. Checked: released at frame 2130 mid-reload, `POST` at 2134.
- **Fire** (left mouse while aiming, Space, RT): `GUN` pressed once; held, `GUN` is also held every step while
  `can_fire()`, so automatic weapons keep firing.
- **Reload** (R / X): the game reloads when the device is shaken (`crate::shake`).

### The scope (rifles)

The scope is its own state (4), handled by `_State_AtkAimScope` (0x8eecc), which calls the same
`_Main_AimDefProc` as aiming: Post (0x10) lowers, the gun bit (0x80) fires, and the view turns with the virtual
stick (`Get_InputRateX / Y`). The scope's zoom button (0x200, `_HdlInput_ScopeBtn`) steps the zoom. The port first
counted only states 1, 2, 6 as aiming, so in the scope a right-click release never lowered, a left click never
fired and the mouse didn't turn the view (W A S D did: the keys always drive the stick). State 4 is now aiming, ready
to lower and able to fire. Since 2026-12-10 the zoom goes **by direction**: the wheel or right stick up zooms in, down
zooms out (`player::zoom` writes the step before the wanted one, then presses the zoom button).

## 6. The knife

- **F / LB press** (LB since 2026-12-10, B before). Not out yet: `KNIFE` once, the knife comes out (states 0x10,
  0x15, then 2), `knife_up` is set and the time noted. Already out: it is put away (`lower`), never a slash.
- **Held** (0.3 s or more, `KNIFE_HOLD`): on release `lower` is set, the knife is put away like the gun (`POST` in
  state 2: 0x14, 0x11, 0). **Tapped** (shorter): it stays out (the game's own way), until aim is released or the
  game puts it away.
- **Slash:** with the knife out (and no gun aim held: `knife_out`), left mouse / Space / RT press **and hold**
  `KNIFE`. The game slashes only while the bit is down: a press
  alone did nothing (state stayed 2). Each slash is state 6 for about 18 frames.
- Before this, holding F held `KNIFE` the whole time, which slashed over and over instead of keeping the knife
  ready.
- `knife_up` is cleared when the player is idle (state 0) more than 0.5 s after the knife came out (the game put it
  away: a hit, a cutscene), or when `POST` lowers it.
- While the knife is out the mouse aims (section 4) and the left click slashes (`mouse_aiming` covers the knife).

Checked with `RE4_PLAYERLOG=1`: hold 0x10 → 2 → release → 0x14, 0x11, 0; tap → 2 and stays; Space → 6 → 2; F / LB
with it out → `POST`, 0x14, 0x11, 0.

## 7. Testing aids

- Scripted input (`--key=F1-F2:NAME`, by presented frame): SDL key names, `Pad:a`, `Axis:lefttrigger=1`,
  `MouseRight` (held F1-F2), `MouseMove:dx,dy` (a `MouseDelta` of that many counts every step from F1 to before F2), `Wheel:n`,
  `Trackpad:x,y>x2,y2` (a finger on the right trackpad, 0 to 1 from the top left, down from F1 to F2; needs the virtual
  Deck controller, `RE4_PLUG_DECK=100`), `SteamMouse:dx,dy` (as `MouseMove`, but through SDL's event queue).
- A chapter 1 start (Normal, `build/home_base`) for gameplay tests: see the scratch script pattern in
  `DEVELOPMENT.md` (title, 40 Ups to the top of the chapter list, Down, Returns; gameplay from about frame 1950).
  Example mouse aim test: `--key=2000-2390:MouseRight --key=2100-2140:MouseMove:10,0 --key=2200-2230:MouseMove:0,-8
  --key=2280-2320:MouseMove:-3,0 --shots=2095,2140,2195,2230,2275,2320`: 400 counts right (16 degrees at
  Normal), 240 up, 120 left. `RE4_AIMLOG=1` prints the angles.
- Not checked by script: the capture itself (scripts send no real mouse). Check by hand: the cursor must not show
  or leave the window in gameplay, and must come back at the centre in menus.

## 8. Carrying it to another game

1. Find the game's virtual stick (its centre, clamp radius, the strong / weak threshold) and its HUD button bits
   and player states; hook the player's step to write the bits (`press` once, `hold` every step).
2. Capture the mouse for the whole of gameplay (SDL relative mode), not only while aiming; warp it to the centre
   when letting go; drop left clicks that aren't fire.
3. Mouse aim: find the aim angles the game keeps (follow what the stick's input changes) and add the mouse's counts to
   them once per game step, with the game's own limits and setters. Not through the stick: it has a top speed. Look for
   what else uses them: a camera that eases, a lock-on, states in which the game doesn't let the aim turn.
4. Gate every bit written past the HUD on what the HUD's button would allow (enabled = a weapon is equipped).
5. Lowering: request it and keep asking until the game is in the one state that accepts it; drop the request only
   when the weapon is really down.
6. Melee that needs a held bit: press and hold it for the slash, not for keeping the weapon ready.

## Files

| File | What |
|---|---|
| `tools/re4-run/src/input.rs` | `gameplay()` (capture, the mouse's counts, aim / fire / lower / knife), `direction()`, `mouse_aiming()`, `KNIFE_HOLD`, the `Input::Mouse` / `MouseDelta` handling, scripted `MouseRight` / `MouseMove` |
| `tools/re4-run/src/aim.rs` | mouse aim: `add` / `clear`, `step`, `DEGREES_PER_COUNT`, the lock-on |
| `tools/re4-run/src/trackpad.rs` | the Deck's right trackpad: the finger's moves, Steam's mouse; taps on the left one |
| `tools/re4-run/src/steam_finger.rs` | the right trackpad in Gaming Mode, from the controller's reports |
| `tools/re4-run/src/window.rs` | `Input::MouseDelta`, `Input::Swipe`, `set_relative` (with the warp), `set_cursor` |
| `tools/re4-run/src/player.rs` | the bits, `press` / `hold`, the state hook, `aiming` / `ready_to_lower` / `can_fire` / `idle` / `scoped` / `has_weapon` |
| `tools/re4-run/src/controls.rs` | the controls picture rows (Shift + S, "While aiming - Aim") |

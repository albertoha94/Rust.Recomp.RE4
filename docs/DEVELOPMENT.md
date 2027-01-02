# Development log

Game: Resident Evil 4 for iOS 1.04.10 (`CFBundleIdentifier` `jp.co.capcom.res4`, executable `Res4`,
MinimumOSVersion 3.0, built with the iOS 4.2 SDK). Every address here is from the **first Mach-O slice (armv6)**.

## 2026-12-02: project set up from ReVS

Started from the RE: Mercenaries VS. recomp (`Rust.Recomp.ReVS`, 0.3.2), see `HANDOFF-FROM-REVS.md`. Copied the
game-independent tools and renamed them `re4-*` (env vars `RE4_*`). Removed what was RE:VS gameplay or used RE:VS
addresses: `player`, `actions`, `controls`, `colorui`, `records`, `laser`, `split`, `autonav`, `gamekit`, `recolor`,
`tweaks`, `lyt`, `interp`, the title-screen image edits in `textures.rs` and the RE:VS texture hash list. `input.rs`
is a minimal version (mouse = finger 0, scripted taps / keys). `--fps` defaults to 20 (no in-between frames) until
the engine hooks are ported.

### The binary

- Fat Mach-O: armv6 (cpusubtype 6) at file offset 0x1000 and armv7 (9) at 0x3a0000. Both slices are decrypted
  (`cryptid` 0). Same layout: `__TEXT` 0x1000..0x1c1000, `__DATA` 0x1c1000..0x1e3000. The runner's memory map from
  ReVS fits unchanged (game below 0x70_0000, coverage table covers up to 0x40_0000).
- Code fingerprint (first slice `__text`, FNV-1a 64): `86c58ce95984f6b1` (`re4-analyze check`).
- 10,696 functions, 10,420 named, 916 Thumb. 357 imported OS symbols (RE:VS: 1,155). No GameKit, no OpenSSL. Still
  has the Cloudia ads / store code (dropped like in RE:VS) and `MyMovieAdapterViewController30/32/40` (movies).
- The game step: `-[Bio4AppView onTick]` (0x13308) calls `CT_Application::Main()` (0x12304); RE:VS's equivalent was
  `Render()`. `rcx::font::ImageFont::FindGlyph` is at 0x282b4.

### Analyzer fixes (both also apply to ReVS)

1. **Jump-table entry taken as a function start.** A `__DATA` word equal to 0x90008 made the code-pointer rule
   accept the first entry of an ARM `addls pc, pc, r3, lsl #2` table as a leaf function, cutting
   `GM_CtrlMain_Player::Main_Mission` in two (its tail became "call to non-function"). `code::leaf_boundary` now
   rejects targets inside such a table (`in_arm_branch_table`: a run of `b` right after the `add pc`).
2. **`add rX, pc, #imm` rejected as "pc base with register shift".** The check looked at bit 4 without bit 25 (the
   immediate form): an immediate whose rotate field sets bit 4 (`add r3, pc, #0x330` = `e28f3e33`) was refused. Two
   functions (0x129ef8, 0x134808).

Result: 9,740 of 9,740 game functions translated; libgcc 191 / 210, libstdc++ 2,574 / 2,576, SQLite 899 / 899.

3. **No dyld info.** RE4 targets iPhone OS 3.0: no `LC_DYLD_INFO`, so goblin found no binds and every Apple class
   ref / superclass / typeinfo vtable stayed 0 (`+[Bio4AppDelegate alloc]` had no implementation). `macho.rs` now
   falls back to the classic loader's data: the indirect-symbol pointers (lazy and non-lazy) and the 1,943 external
   relocations (`LC_DYSYMTAB extreloff`, addresses relative to the first segment, the word in place is the addend:
   320 have one). Link line went from 0 to 1,090 Apple class binds.

`re4-check` (comparison against dynarmic): 0 differences, see "re4-check on RE4" below.

### Runner changes for RE4

- **Keyed-archive nibs.** `MainWindow.nib` is an NSKeyedArchiver binary plist (iPhone OS 2-3 format), not a
  NIBArchive. `objc.rs` converts both formats into one model (`NibDoc`): `$objects[0]` becomes the root holding
  `$top`, strings become NSString objects, geometry strings (`{{0, 0}, {320, 480}}`) become the NIBArchive inline
  float data, `NS.objects` lists become `UINibEncoderEmptyKey` entries.
- `wcslen`, `wmemcpy` (4-byte `wchar_t`), `glOrthof` / `glFrustumf` (were listed as native but had no dispatch case:
  the call did nothing, so every text draw had an identity projection and landed off screen).
- **Movies are skipped**: `MPMoviePlayerViewController` / `MPMoviePlayerController` exist natively; `play` or
  `presentMoviePlayerViewControllerAnimated:` (the game relies on autoplay) queues the player, and the run loop posts
  `MPMoviePlayerPlaybackDidFinishNotification` on its next pass. The game picks `MyMovieAdapterViewController40`.
- `UIColor` class constructors, `+[NSURL fileURLWithPath:]` (returns the path string), `-[UIApplication windows]`.

### First run results (2026-12-02)

- Step timer: `-[Bio4AppView onTick]` every 0.0476 s (**21 steps a second**, RE:VS: 20).
- 407-443 files read from the .ipa; probes for `3d_*.h2z` and `save.dat` in the bundle fail harmlessly (as in RE:VS).
- 2D images are `GL_PALETTE8_RGBA8_OES` compressed uploads (fonts: four sheets, white with glyphs in alpha).
- RE4 enables `GL_MATRIX_INDEX_ARRAY_OES` / `GL_WEIGHT_ARRAY_OES` client arrays (the GL layer logs them as
  unsupported), yet characters and enemies are skinned correctly: check whether the draw path really needs the
  matrix palette before implementing it.
- Scripted run that reaches gameplay (landscape points; since 2026-12-04 add `--no-movies`, see "movies"):
  `--tap=200:240,200` (title) `--tap=500:240,93` (Start game) `--tap=650:240,277` (difficulty OK)
  `--hold=750-770:135,214>370,214` (slide "Yes") `--tap=1000:240,125` (mission list; opens 2: Luis Sera)
  `--tap=1100:35,160` (start) `--tap=1300:40,280` (skip intro text). Gameplay from ~frame 1350; with no input Leon
  dies by ~1800 (Game Over menu).
- Known issue: the screenshots at frames 2550 and 2800 of that run were empty (54-byte BMP).

## 2026-12-02: keyboard and controller in gameplay

RE4's HUD input is RE:VS's, at new addresses. `GM_CtrlLyt_Input` is a static object at **0x1dc3b4**
(`Get_Inst` 0x6bbb4). Its `_HdlInput_*Btn(this, part, msg, data)` handlers OR a bit into **+0x28** on a press
(msg 0) and into **+0x2c** while held (msg 1). RE:VS used +0x24 / +0x28.

| Bit | Handler | Meaning |
|---|---|---|
| 0x10 | `_HdlInput_PostBtn` 0x6d018 | lower the gun ("Post", shown above the gun button while aiming) |
| 0x20 | `_HdlInput_EveBtn` 0x6d02c | action button (contextual: "Jump Down", doors...) |
| 0x40 | `_HdlInput_AshBtn` 0x6d040 | Ashley |
| 0x80 | `_HdlInput_GunBtn` 0x6d054 | raise the gun; fire while aiming |
| 0x100 | `_HdlInput_KnifBtn` 0x6d074 | knife |
| 0x200 | `_HdlInput_ScopeBtn` 0x6d094 | scope |
| 0x400 | `_HdlInput_MenuBtn` 0x6d0b4 | menu (top-left; opens the inventory) |
| 1/2/4/8, 0x3000, 0x4000-0x20000 | `_HdlInput_Pad` 0x6d794 | stick directions, tap (reload), double flicks (data 1-4: forward, back, left, right) |

Player: `GM_CtrlMain_Player::Main_Mission` 0x8ffb4 (the step), `_Change_State(short)` 0x89a4c. States seen: 0 move,
1 raising the gun, 2 aiming, 3 lowering, 6 firing, 8 reloading, 0x10 / 0x15 knife (then 2 with the knife), 0x21
menu / turn.

HUD positions (landscape points): virtual stick centre (73, 247) (the same as RE:VS), gun (441, 210), knife
(406, 281), menu (40, 28), Post (438, 137) while aiming.

`player.rs` hooks both functions and ORs the port's bits into +0x28 / +0x2c at the start of `Main_Mission`.
`input.rs` drives the stick with finger 2 (pushed up to 45 points) and maps the keys and buttons (table at the top
of `input.rs`): W A S D / left stick, right mouse / LT hold to aim, Space / left click while aiming / RT fire, E / A
action, F / B knife, R / X reload, Tab / Esc / Y / Start menu, Q / LB Ashley, C / D-pad down turn around. All of it
only while `Main_Mission` ran in the last 5 frames. `--key` also takes `Pad:a` and `Axis:lefttrigger=1`.
`RE4_PLAYERLOG=1` prints state changes and bits sent.

Checked by script (`--key`): move, turn, aim, fire (ammo 10 → 9), lower, knife, reload, turn around, menu. The
action button and Ashley: see "controls checked" (2026-12-04), they tap the HUD buttons.

## 2026-12-02: keyboard and controller in menus

`lyt.rs` walks the game's layout trees. `LYT_CmpProduct::Draw()` is **0x2f184**. Unlike RE:VS it recurses into the
children (a hidden part returns at once, otherwise its children are drawn and then `doDraw`, vtable +0x24), so the
hook fires for every part. The first call of a frame for a tree is its root, and the walk skips parts it has
already seen. The part layout is the same as RE:VS: +0x08 node (node +0x30 name), +0x0c children, +0x18 count,
+0x3c x y w h, +0x4c alpha, +0x50 enabled, +0x51 visible (`Set_StateVisible` 0x2f1dc, `Set_StateEnable` 0x2f234).
Button classes come from `doMsgProc`, **vtable slot 11** (vptr = vtable + 8): Button 0x35680, PushButton 0x5df30,
ActionButton 0x394c0, SliderButton 0x38954, ToggleButton 0x38f88, Switch 0x37368, TableViewItem 0x3a914.

A visible list under a popup is not hidden. On the chapter detail screen, `MTblView` (the chapter list) is
`en=0`, but its rows are still visible and enabled. So a button counts as enabled only if every part above it is.

Screens seen (button names): main menu `BtnStart` / `BtnCoinShoot` / `BtnHistory` / `BtnOption` / `BtnBack`;
difficulty `Dec` / `Inc` / `BtnOK`; chapter list table rows `Item1..4` (`Item0` / `Item5` are 1-point spacers) with
`BtnHelp` / `BtnDate` / `BtnMode`; chapter detail `BtnSelect` (start) / `BtnScore`; mission intro `BtnSkip` (root
`Sub_GmEvent`); Game Over `BtnRetry` / `BtnDifficulty` / `BtnRetire` (`Bio4_CTTask_GameRetry`); inventory table
rows + `BtnBack`. The gameplay HUD root holds `cmp_btn_F_status` (menu), `ActBtn_Event/Post/Ash/Gun/Knif/Scope`
(ActionButton) and `Pad` (`LYT_Cmp_VirtualPad`).

`input.rs` menus: focus box (gfx.rs `focus`), the nearest button in the pressed direction, presses on finger 3
(the slider is dragged across), `BtnBack` on B / Esc, a screen tap when there are no buttons (title). Checked by
script: title → Start → difficulty OK → chapter → Select → skip intro → gameplay (keyboard), Game Over D-pad + A →
Retry (controller), inventory Tab → Down → Esc (keyboard).

Saves: `Documents/save6.dat` (+ `cloudiaDatabase.db`). The save moves on with every scripted run, so the same
taps land in other chapters. For repeatable tests, copy a home folder and run with `--home=<copy>` (this session
used `build/home_base` → `build/home_t`).

Not done: no on-screen hints for keys. (Slider, inventory pages and item actions: see "controls checked".)

## 2026-12-04: re4-check on RE4

`re4-check` runs each translated function on dynarmic (touchHLE's ARM CPU) and as the compiled C from the same
random registers and memory, and compares registers, flags, VFP state and every written page.

Setup: touchHLE cloned into `touchHLE-src` next to this repository (the default `TOUCHHLE_DIR`) with only the `vendor/dynarmic` submodule, Boost 1.81 headers in `vendor/boost` (from
archives.boost.io, as touchHLE's `dev-docs/building.md` says), and `cargo build --release -p
touchHLE_dynarmic_wrapper` with the CMake that ships with Visual Studio 2022
(`Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin` on `PATH`). About a minute.

**Local patch to touchHLE needed**: `src/cpu/dynarmic_wrapper/lib.cpp` `ExceptionRaised` treats
`UnpredictableInstruction` like `UndefinedInstruction` (halts the run). Without it, a random input that sends a
function through a garbage member-function pointer to a halfword address in ARM state (first seen with
`LYT_EventHandlerImpl<Bio4_CTTask_HistMain>::Post`, 0x9ddc, landing on 0xfd996) makes the wrapper `abort()` the
whole checker. A code-fetch filter in the checker can't catch it: dynarmic fetches the aligned word.

Checker changes:
- **Sentinel moved.** The fake return address (an `svc #0x5a5a`) was at 0x3000, header padding in RE:VS; in RE4
  `__text` starts lower and 0x3000 is a function (`__static_initialization_and_destruction_0`), so every run returned
  at once. Now 0x3000_0000.
- Inputs are seeded per function (from its address), so any result reproduces with `re4-check <ipa> build N <addr>`.
  A run with one shared random stream hung for over an hour at an unknown function and could not be reproduced.
- A watchdog prints `watchdog: <addr> still running after N s` for a function that takes over a minute.
- `RE4_TRACE=1` also prints the input number, dynarmic's halt (`res`, `pc`, `cpsr`) and when the C side starts.

Results (10,696 functions, game + libs; 27 minutes for 100 inputs):

| Inputs each | Pass | Differ | C halted | Never returned on dynarmic | Always reached untranslated code |
|---|---|---|---|---|---|
| 12 | 10,166 | 0 | 0 | 525 | 5 |
| 100 | 10,191 | **0** | 0 | 494 | 11 |

The 505 unchecked ones barely move with a 40x step budget (`RE4_TICKS=2000000`: 1 more passes), so they aren't
long loops: random pointers send them out of the game's code (168 of them make indirect calls). By area: gm_match
148, menus 99, objc_app 99, bio4 59, engine 29, gm_hud 17, zlib 15. Real inputs would cover them: the ReVS
recording pipeline (`--replay=`, a patched touchHLE that records every translated function's entry state) would
need touchHLE to run RE4 first.

Files: `build/check_all_100.log`, `build/check_passed_100.json`, `build/check_unchecked.json` (the 505).

## 2026-12-04: saves

`Bio4_UserData` (instance 0x1daa58) holds the save. `Load(long)` 0x24804, `Save(long)` 0x24340 (the argument picks
sections: 0xff all, 0x4 options, 0x20 at a mission start; 22 callers), `Clear(long)` 0x24ac0, `_create()` 0x24b68.
`Bio4_UserDataCVT` (`Check_isSaveFlie` 0x11b94, `Read` 0x11a0c) converts an older version's save (the binary also
names `save5.dat` and `save.dat`). The file is `Documents/save6.dat`, 10,400 bytes, plus `cloudiaDatabase.db` (ads).

Boot with a save: `Clear` then `Load`, then `Save(4)`. Boot with an empty home: `Clear`, `_create`, `Save(0xff)`
(writes a new `save6.dat`), the CVT check, `Load`, `Save(4)`.

Checked across restarts (scripted run to gameplay twice on the same `--home`): the only bytes that change are
0xe4 / 0xe7, a counter that went 18 -> 20 in the first run and 20 -> 21 in the second, so the second run started from
what the first one wrote.

`--import-save=DIR` (import.rs) now looks for RE4's names: `Documents/save6.dat`, or `save5.dat` from an older
version (the game converts it). DIR is the game's app folder from a device backup or touchHLE
(`touchHLE_sandbox/jp.co.capcom.res4`), or its `Documents` folder. The port's previous files are moved to
`Documents.before-import-<unix time>`. Tested: import into an empty home, over an existing save (kept aside), and a
folder with no save (error). Not tested: a real save from an iOS device, and a `save5.dat` conversion.

## 2026-12-04: movies

The four movies in the bundle are MP4 files, H.264 **Baseline** (profile 66, level 2.1) 480 x 320 at 30 fps, with
AAC 44.1 kHz sound: `res4.m4v` and `bio4.m4v` 40.6 s, `buki.m4v` 7.3 s, `ending.m4v` 48.3 s. The game picks
`MyMovieAdapterViewController40` and plays through `MPMoviePlayerViewController` (autoplay on
`presentMoviePlayerViewControllerAnimated:`), waits for `MPMoviePlayerPlaybackDidFinishNotification`, then calls
`dismissModalViewControllerAnimated:`.

`movie.rs`: **Windows decodes them** (Media Foundation: the system's own H.264 and AAC decoders, through the
`windows` crate; nothing is bundled). Two source readers read the file from memory (`SHCreateMemStream` ->
`MFCreateMFByteStreamOnStream`, content type `video/mp4`): one with only the audio stream turns the whole sound into
16-bit PCM at once, mixed like an AVAudioPlayer (audio.rs `play_movie_sound`); the other, with only the video stream and
`MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING`, gives RGB32 frames one at a time (read one ahead; only the last frame due
is converted to RGB). On other systems `open` fails and the movie is skipped as before (no decoder there yet).
uikit.rs: `play` / presenting the view controller starts it (the URL from `initWithContentURL:`); the run loop also
wakes for the next movie frame and shows it with gfx.rs `show_movie` (aspect kept, black bars), which counts as a
presented frame; the game's own `presentRenderbuffer:` frames are neither shown nor counted meanwhile. Any key press
among Enter, Space, Esc, E, Backspace, a controller button or a click skips it (the press doesn't reach the game); then
the finish notification is posted. `stop` ends it without one.

(First version, same day: OpenH264 + symphonia's AAC / MP4 reader. Replaced by Media Foundation so no H.264 / AAC
decoder ships with the port; the picture and sound levels came out the same.)

Seen: `res4.m4v` plays at boot (from frame ~101, 1,213 of 1,219 frames shown), then the title; after ~10 s idle on the
title the game plays it again (attract loop). Skip with Enter at frame 200 -> title; a tap then opens the main menu.
`bio4.m4v`, `buki.m4v`, `ending.m4v` were checked by swapping the file (`RE4_MOVIE=ending.m4v` plays that file for
any movie request): all decode with sound (output peaks 6,164 to 20,405 with movies vs 2,458 without). When the game
itself plays those three is not known yet (the names are built at run time; `ending.m4v` presumably after the last
chapter).

Scripted runs: the boot movie's ~1,200 frames move every scripted frame number, so the scripted commands use
`--no-movies` (skip at once, as before). Scripted `--key` presses now go through the same path as window events
(`input::due_script`), so they skip movies too.

macOS and Linux play them since 2026-12-19 ("movies on macOS" and "movies on Linux and the Steam Deck" below).

## 2026-12-04: controls checked

Run with `--controller=9` in tests (no real pad: a connected Xbox controller's input got into scripted runs).

- **Inventory pages** (Weapons / Map / Treasure) switch by a sideways swipe on the header, not by buttons:
  `LYT_Cmp_PageControl` (`doMsgProc` 0x58544, `Kind::Page` in `lyt.rs`). Q / PageUp / LB = previous, R / PageDown /
  RB = next; `input.rs` drags at y = 20 across 200 points. Checked: all three pages.
- **Item submenus** (`BtnEquip` / `BtnThrow` / `BtnCancel`, `BtnUse` / `BtnComb` / `BtnCancel`, `Grp_Use` with
  `BtnUseLeon` / `BtnUseAshley`): when only some buttons of a screen are new (a popup), focus goes to the preferred
  one (`BtnOK` / `BtnStart` / `BtnYes` / `BtnSelect`) or else the top-left new one. Before, it landed on
  `BtnHelp` (item description). Checked: First Aid Spray → Use (the count shown went 10/60 → 8/60).
- **Chapter list scrolling**: Up / Down past the first / last visible row drags the list by one row (the tallest
  visible row's height). Checked: from chapter 20 up to chapters 10-13.
- **Slide-to-confirm** (`SlBtnYes` + `BtnNo`) only appears with an empty save, after the difficulty OK. Enter on
  the slider drags it across: checked with an empty `--home`.
- **Action button (E / A)**: setting bit 0x20 in `Main_Mission` did nothing at a door; the door check runs before
  the player's step. E / A (and Q / LB for Ashley) now tap the on-screen `ActBtn_Event` / `ActBtn_Ash` when it
  is shown and enabled, and fall back to the bit otherwise. Checked at the Basic Training door (empty save):
  "It's locked. It looks like I need a key to open it."

```
target/release/re4-run.exe build --home=build/home_f --no-movies --controller=9 --frames=1450 --tap=200:240,200 --tap=500:240,93 --tap=650:240,277 "--key=760-762:Return" "--key=840-842:Return" "--key=900-902:Return" --tap=1000:40,280 --tap=1060:40,280 --tap=1120:40,280 --tap=1180:40,280 "--key=1250-1290:D" "--key=1300-1302:E"
```

**Ashley (Q / LB)**: checked in chapter 7 "To The Castle Gate": Q tapped `ActBtn_Ash`, her status icon went
from "follow" to "wait", and she stayed behind when Leon walked on.

Reaching chapters from `build/home_base` (opens at chapter 20; no slider with this save): title → main menu →
difficulty, Escape at 1000, then Up every 20 frames from 1040; 15 Ups = chapter 7, 16 = chapter 6, 19 = chapter 5 (the list
scrolls by visible rows, so the count is not one per chapter). Then Return (detail), Return (Select), taps at
(40, 280) to skip the intro.

```
keys="--key=1000-1002:Escape"; for i in $(seq 1 15); do f=$((1020+i*20)); keys="$keys --key=$f-$((f+2)):Up"; done
re4-run build --home=<copy of home_base> --no-movies --controller=9 --tap=200:240,200 --tap=500:240,93 --tap=650:240,277 $keys "--key=1440-1442:Return" "--key=1500-1502:Return" --tap=1620:40,280 --tap=1690:40,280 --tap=1760:40,280
```

(Gameplay from about frame 1900.)

## 2026-12-04: 60 fps and the texture list

**60 fps** (`interp.rs`, from RE:VS; `--fps=60` is now the default, `--fps=20` turns it off). The game still steps
at ~21 Hz; after each step the run loop draws 2 more frames with the camera, models and animation blended between
the last two steps (delay mode: the picture is one step behind).

- In-between frames call **`Bio4_FrameWork::_drawState(this, state, arg)` 0x1a348** (`main.rs` `RENDER`) with the
  arguments the step's own call had. `-[Bio4AppView onTick]` → `CT_Application::Main()` → `Bio4_FrameWork::doMain`
  runs `_execState` (the step) then `_drawState` (draw and `Bio4_Render::Swap`). The old `RENDER` (`CT_Application::
  Main`) would have run a step too.
- **Camera**: unlike RE:VS, RE4 hands the camera to the engine during the step (`GM_CtrlMain_Camera::Main` →
  `ERP_Camera::Set_G3D` 0x15924 → `_mceGraphics3D_setCamera` 0x15e2f4, return address 0x15940), and drawing
  uses the engine's copy. The step's call gets the blended matrix for the step's frame; each in-between frame calls
  setCamera again itself (`interp::extra_camera`) before drawing. `GM_CtrlMain_Camera::Draw` is empty.
- **Models**: `_mceGraphics3D_drawFigure` 0x15eb20, from `GM_Element_Model::Draw` 0x9ca48 / `Direct_Draw`
  0x9c9bc. Attached draws (not blended again): `GM_Obj_Eqp_Weapon::Draw_Direct` 0xcacfc, `GM_Obj_Eqp_Plaga::
  Draw_Direct` 0xca14c, `GM_Hdl_EffBase::Draw_Direct` 0xbe1a8, `GM_CtrlSub_LaserSite::Draw` 0x966ac.
- **Animation**: `_mceAnimatable_setFrame` 0x172d20 from `Set_DrawAction` (return 0x9c6dc),
  `_mceActionController_setFrameAll` 0x14f350 from `Set_DrawActions` (return 0x9c6a0), and
  `_mceFigure_setFrame` 0x1599ac from `GM_Element_Model::Direct_UpDate` (return 0x9cd34, frame = model +0x5c):
  direct draws (held weapons, the villagers' Plagas, stage and fixture animations). The Plaga's figure is shared
  between villagers, so that one is keyed by the model (r5 at the call), not the figure. Without it a villager's
  Plaga only moved on step frames.
- **Step logic in drawing code**: `GM_MisConduct::Draw` 0x9d460 reads the step's event (this +0x4a: Open...),
  passes it to `GM_CtrlLyt_Input::Set_EveBtn` 0x6d728 and `GM_CtrlLayout::Set_WinActMess` 0x6b224, then sets it
  to -1. In-between frames get the step's event back (`EVENT`, as RE:VS) and skip `Set_EveBtn` (`STEP_ONLY`).
  `Set_WinActMess` must run: it draws the prompt's label ("Open" flickered when it was skipped).
- The layout walk (`lyt.rs`) only runs on step frames (in-between frames only redo the HUD hiding,
  `on_extra_draw`); in-between frames are skipped while a movie plays.
- `RE4_RENDER_DIFF=F` (one extra `_drawState` at frame F) in Basic Training: 43 words change, all draw stamps
  (the same counter in many objects) and the render list. Layout animation runs in `LYT_CmpProduct::Frame()`,
  not `Draw()`.

Checked (Basic Training, empty save): turning and walking, frames saved with `RE4_EXTRA_SHOTS`; the
in-between frames sit between the step frames (Leon's turn, his gun, the camera). Menus, slide-to-confirm, the
door's action button ("It's locked") and Options work at 60 fps with the same scripted frame numbers (only step
frames are counted). 99 % of full speed; ~2 % of the in-between frames were dropped to keep up, mostly while
loading. Env: `RE4_INTERP=0/1/2` (off / delay / predict), `RE4_EXTRA_RENDER=N`, `RE4_INTERP_LOG=1` (camera moves
per step: ~1.0-1.4 units walking), `RE4_INTERP_DRAWS=F-G` (every model draw).

With enemies (chapter 3, a Plaga villager on the village path): the villager, his Plaga and Leon move between
step frames. 98 % of full speed.

**Texture list** (`tools/textures.txt`): 24 hashes from `--dump-textures` runs (title, menus, Help, Basic
Training, chapter 3, chapter 7 with the inventory pages): 4 text sheets, 6 UI sheets, 6 pictures, 1 `sharp`,
7 3D atlases (`model`, Real-ESRGAN only). The port enlarges the 17 2D ones itself at load (95-97 % speed in those
runs, the loss while loading); they draw correctly (title, menus, HUD, inventory checked). Not listed yet: the
shop, other chapters. `MENU_FONT` / `ICON_SHEET` (textures.rs) stay 0: nothing in
the RE4 port draws its own text or icons yet (the candidates are `472a77af9c172955` and `dd03c4452c8f1094`).

## 2026-12-04: release cleanup (RE:VS leftovers)

- Release name **`Rust.Recomp.RE4`** (repository `albertoha94/Rust.Recomp.RE4`, confirmed 2026-12-04; no remote
  is set yet): `tools/release/package.py` (zip name, Real-ESRGAN and third-party texts; touchHLE's GameKit
  code is not in RE4), `tools/release/recomplauncher.json` (name, repo, the .ipa label:
  `Resident_Evil__4_Platinum_1.04.10_ios_3.0.ipa`, version 1.04.10). New `tools/release/notes/header.md` (notes.py
  needs it; each release still needs its own `notes/v<version>.md`).
- Issue template: RE4's game, version and screens (chapters, inventory / map, movies, Coin Shoot / History).
- Build scripts, `re4-analyze` description, comments naming the RE:VS .ipa or app.
- Guest bundle path `/User/Applications/00000000-0000-0000-0000-RE4-PORT0000/Res4.app` (was `RE-VS-PORT00`; saves
  are not affected, they live in `<home>/Documents`). PVRTC decoder symbol `rc_decompress_pvrtc`.
- Font: `FIND_GLYPH` is RE4's `rcx::font::ImageFont::FindGlyph` 0x282b4, now hooked, and `MENU_FONT` is
  `472a77af9c172955`: "font: the game's menu font ..., 173 glyphs". The actions bar and prompts use it (see
  "reload, aim, dodge and the UI"; labels fall back to a 5 x 7 font until it is known).
- Removed dead code: `notice.rs` (RE:VS's control-scheme notice; it drew at the top corners, over RE4's menu
  button and life bar), the touch "claimed" finger path (RE:VS's colour menu), unused helpers. `re4-run`,
  `re4-analyze` and `re4-prepare` build without warnings.
- Kept on purpose: `REVSREC1` / `revs_record.rs` in re4-check (the patched touchHLE recorder's format),
  `subsystems.rs`' `BioVS_` rule (harmless), the RE:VS history in docs.

Checked: Basic Training door script (action button, save written, 95 % speed). The 25 "not found" files are the
game's probes for optional files (`save5.dat`, `3d_*.h2z`), the same as before.

## 2026-12-04: reload, aim, dodge and the UI (from RE:VS's UI handoff)

User reports: "reload by shaking" in Basic Training did nothing with R / X; after the first shot the gun stayed up
(LT / right mouse released didn't lower it); RE:VS's dodge was missing.

- **Reload (R / X)**: the game reloads when the device is shaken. `-[Bio4AppView accelerometer:didAccelerate:]`
  0x13cc0 tail-calls the app's vtable slot +0x30, `CT_Application::OnShake` 0x123f0 → `LYT_MessageQueue::OnShake`
  0x35d74 (message 5) → `LYT_Cmp_VirtualPad::doMsgProc` → `_HdlInput_Pad` → `GM_CtrlMain_Player::_Check_Reload`
  0x8ea0c → `Bio4_AttacheCase::Reload` 0x107f4. The port remembers the app object (hook at 0x12304, r0) and calls
  slot +0x30 on R / X (`main.rs` `shake`). Setting the stick tap bits 0x3000 in `Main_Mission` came too late. Checked
  with `--coverage`: `_Check_Reload` and `Reload` run.
- **Aim stuck**: releasing LT / right mouse sent "Post" (0x10) once; during a shot's recoil (state 6) the game ignores
  it. Now the release is remembered and Post is sent at each step until the player is back in state 2 and takes it
  (`input.rs` `lower`, `player::ready_to_lower`). Checked: fire, release during the recoil, Post at the first state-2
  step, gun lowered.
- **Dodge** (as RE:VS): `_State_AtkAimM` 0x8f5a8 tests the stick's double flicks 0x4000 / 0x10000 / 0x20000 / 0x8000
  and plays movements 0x11-0x14. D-pad and Shift + W / A / S / D send them on a press (`player::FLICK_*`); W A S D
  don't walk while Shift is down; C still turns around. Checked in Basic Training, aiming with LT: Shift+A, Shift+D
  and Shift+S each go to state 0x21 (movement) and back to aiming (`RE4_PLAYERLOG=1`). The D-pad is not tested
  (no scripted pad press in that run).
- **UI** (`Rust.Recomp.ReVS/out/handoff/UI-HANDOFF.md`):
  - `palette.rs`: the one colour table (ACCENT, ACCENT_HI, CORNER, PLATE, INK, FACE, WHITE); the selection box and
    pointer in `gfx.rs` use it. First RE:VS's teal; changed the same day at the user's request to the orange of
    RE4's HUD buttons (sampled about 200, 130, 75; ACCENT 0.80, 0.50, 0.26, ACCENT_HI 0.98, 0.72, 0.44) with
    warm dark browns for the plates and keycap faces.
  - `actions.rs`: the actions bar, bottom left in every menu (18 points high at 4, 298), for the device of the last
    input (key / mouse → keycaps, button / stick → discs): Select (A / Enter) when the screen has buttons, Back
    (B / Esc) for `BtnBack` or a dialog's `BtnNo` (B / Esc now press `BtnNo` when there's no back button), Help
    (View / F1, new: presses `BtnHelp`), Page (LB RB / Q R) on the inventory's page control. One-letter keycaps use
    12-point text: RE4's font draws an ornate E that read as B at 10.
  - `lyt.rs` `keep_clear`: a game button in the lower half under the bar moves up above it (its rectangle, picture
    and touch areas +0xb4 / +0xc8). RE4's `BtnBack` (bottom 295) clears the bar already; the event screen's
    `BtnSkip` (7, 249, 64 x 64) moves.
  - Interact prompt (`lyt.rs` `event_prompt`, `input.rs` `gameplay_ui`): RE4 has `MesWinAct` (the "Open" window,
    130, 139, 220 x 34; there is no `MesWinItm` in RE4's layouts) and `ActBtn_Event` > `Img`. While the step has an
    event (`main::event_now`, the byte `GM_MisConduct::Draw` reads) and the window is shown, the picture is moved
    40 x 40 under the window, opaque and untinted, with an E keycap / (A) disc scaled to 30 points on its right.
    Unlike RE:VS, RE4's HUD buttons are visible, so the picture's fields are saved and put back exactly afterwards.
  - Checked by screenshots (Basic Training, empty save): main menu, difficulty, slider, chapter detail with the
    keyboard and the controller scheme; F1 on the chapter list opens its help and the bar shows only Back; the
    door's "Open" with the door icon and E / (A).
- **Title "Press any key"** (user request): the title's gold "Tap" is the picture `ImgTouch` (159, 250, 163 x 35,
  next to `2d_title_bio4`), faded by the game (+0x4c). `lyt.rs` `title_press` gives it a size of 0 each draw (its
  tint +0xac is RGBA but the A byte does nothing for pictures: clearing the R byte only turned "Tap" green), and
  `input.rs` draws "Press any key" in the game's font at its centre, `ACCENT_HI`, with the game's fade. Size 54
  (cell height): its letters are as tall as "Tap" was (about 28 points from the capital's top to the descender's
  bottom, measured in screenshots; at 24 they were 12.5), about 175 points wide.
  The font wasn't known yet on the title (it was taken from the first `FindGlyph`, in a menu): `font.rs` now also
  hooks `ImageFont::ReadBinaryData` 0x2844c and reads the object once its table is filled (`font::poll`). Two
  512-wide fonts load (1470 glyphs, then the 173-glyph menu font); the last one is kept, as before. Checked by
  screenshots at frames 150 / 170 / 190 (the line fades with the game) and Enter still opens the main menu.
- Tests: `esrgan` / `textures` tests still had RE:VS's list sizes; now 24 listed and 17 built in.
- **E stopped working at doors** after the interact prompt moved the icon: an `LYT_Cmp_ActionButton` takes touches
  on its picture, not on its own rectangle (339, 179, 64 x 64), so the tap at the button's centre missed. E / A now
  tap the moved picture (`lyt::event_icon`) while the prompt is up. Checked: Basic Training door, "It's locked".
- **The rest of the UI handoff** (updated the same day):
  - The selection box always shows in menus (it was hidden until a key moved it and after a mouse click); the mouse
    moves it to the button it goes over (`Input::Hover`). `BtnHelp` is skipped unless it is the only button.
  - Backtrack (`lyt.rs` `BACK`): `BtnBack`'s pictures get visible = 0 each draw, the button stays (B / Esc press
    it) and is never moved by `clear_bar`; a mouse press on its spot is dropped (with its moves and release).
  - Main menu (`BtnStart` + `BtnOption` + `BtnCoinShoot`, no `BtnNo`): B / Esc close the game, the bar shows
    **Quit**. **OK** (Menu button, `Pad::Menu`) presses `BtnOK` and shows on the controller's bar.
  - `notice.rs` (from RE:VS, in the palette): "Control scheme changed." top left and the scheme's icon top right,
    "Control disconnected" when a controller is unplugged; the scheme now comes from it (a stick past the dead zone
    or a trigger past half way counts as the controller). Before any input: the controller if one is connected.
  - `controls.rs` (from RE:VS): F1 / View in gameplay shows the controls picture for the scheme in use, with RE4's
    actions (move / aim, turn, dodge, step forward, action, reload, knife, Ashley, aim, fire, inventory). Not ported:
    RE:VS's help icon next to the pause button (6.4): RE4's HUD shows its own "?" button.
  - Checked by screenshots: title, main menu with Quit (Esc closed the game), difficulty with OK (controller),
    chapter list and Esc back to the difficulty with no back arrow drawn, the controls picture in both schemes with
    the notice ("Control scheme changed.", View then F1), F1 again hides it. Not tested: mouse hover and a mouse
    press on the hidden back button (no scripted mouse moves), a real controller unplug.
- **User round 3** (screenshots):
  - Cutscenes and message windows (`Sub_GmEvent`, `MesWinNor`: `BtnSkip` 7, 232 and `BtnNext` 409, 249): the bar
    shows **Next** (A / Enter, the box stays on `BtnNext`; `BtnSkip` leaves the focus list) and **Skip** (B / Esc;
    `back_button` falls back to `BtnSkip`). Checked: Esc on "It's locked" pressed `BtnSkip`.
  - "Take ...?" (`MesWinItm`): the box starts on the checkmark `ActBtn_Get` (new `preferred` list); B / Esc press the
    window's other button. Not tested by script (no item on the Basic Training path); the names come from the
    user's log.
  - HUD (`lyt.rs` `hide_hud`): `cmp_btn_F_status` (menu icon), `ActBtn_Gun`, `ActBtn_Knif`, `ActBtn_Post`,
    `ActBtn_Scope` and the virtual stick `Pad` get their pictures' visible = 0 each draw (the stick's `TouchArea*`
    stay: the port's finger still moves it). The red circle was `ActBtn_Event` > `Effect` (alpha 0xa0, at the
    button's own place): hidden too. `ActBtn_Ash` (Ashley's follow / wait) and the tutorial's `BtnHelp` stay.
    Checked: walking, aiming, the door prompt with no ring.
  - Dodge from quick W A S D taps: a quick tap moves the virtual stick out and back, which the game's
    `_HdlInput_Pad` takes as a double flick. `player.rs` now clears the flick bits 0x4000-0x20000 the game set at
    each player step and keeps only the port's (Shift + W A S D, D-pad, C). Checked while aiming: three quick A taps
    gave no dodge; Shift + A and D-pad right gave movement 0x21.
- **User round 4**:
  - **Screen recording**: recorders got about one frame a second (the user's video: 4 frames in 3.2 s). Full screen
    was SDL's "desktop" full screen, a GL window exactly covering the screen, which the driver shows directly
    (independent flip), past Windows' compositor. Reproduced: 40 screen grabs (`CopyFromScreen`) in 6 s during the
    Capcom logo's fade were all the same picture. Full screen is now a borderless window one pixel taller than the
    screen (`window.rs` `toggle_fullscreen`, Alt+Enter still switches): 39 of 40 grabs differed.
  - **Red circle**: the user's video shows it during "Break Free" at the action button's place: `ActBtn_Event` >
    `Effect`, drawn by a Draw call of its own while the button is hidden, so hiding it in the button's walk missed
    it. `lyt.rs` remembers the hidden HUD parts (`HUD_PARTS`, address and name) and hides them again at their own
    Draw. Not reproduced by script (no "Break Free" on the Basic Training path).
  - **Main menu Esc**: with a save the main menu has `BtnContinue` instead of `BtnStart`, so it wasn't recognised
    and Esc pressed `BtnBack` (back to the title). `main_menu` now takes either, visible (enabled or not). Checked
    with a copy of the user's save: Esc closed the game.
  - **Skip / hover**: `BtnSkip` is back in the focus list (the mouse and arrows can reach it; the bar shows Next
    only while the box is on `BtnNext`). Esc pressed `BtnSkip` on the Basic Training intro and on chapter 1's
    prologue ("1998..."), both skipped; not reproduced as "does nothing" (the user was recording at the time: a
    recorder's window holding the keyboard focus would take the key).
  - **Title credit**: "Recomp by albertoha94" centred one line above the picture's "© CAPCOM 2009" (centre
    x 240, capitals ending at y 295.75), white Arial regular, capitals 8 points (round 5 moved it back above, in
    RE:VS's style). Drawn by Windows GDI at the exact pixel size (`systext.rs`, `Ui::SysText` with an alignment:
    0 left, 0.5 centred; feature `Win32_Graphics_Gdi`); other systems use the game's font.
- **User round 5** (video on the user's Extreme save, chapter 1):
  - **Red circle on "Break Free"**, found: the 60 fps in-between frames don't call `lyt::on_draw` (the walk keeps
    the step's buttons), and while they draw, the game shows `ActBtn_Event` > `Effect` again, so the ring was on 2 of
    every 3 frames; script screenshots are step frames, which is why earlier checks saw none (`RE4_EXTRA_SHOTS`
    showed it). In-between draws now call `lyt::on_extra_draw`: the HUD hiding only (`hide_hud`, `BtnBack`'s
    pictures). Checked: Normal, chapter 1, a "Break Free" with every in-between frame saved: no ring in ~540 frames.
  - **Laser beam missing**: not a port bug. `GM_CtrlSub_LaserSite::Draw` 0x966ac draws the beam (prim at +0xa4)
    only if byte +0x12c is set; `Set_LaserDrawFlg` 0x96adc sets it from the difficulty's parameters, and Extreme
    clears it (Normal draws the beam, the user's save is on Extreme). The port sets +0x12c at each `Draw` (`main.rs`
    `LASER_DRAW`), so the beam always shows. Checked on a copy of the user's save: beam to the villager's chest.
  - **Blood "square"** at 0:13: not found yet. In the video: orange bursts on hits, and after the kill a dark square
    at the corpse (a blood pool?). Bullet hits look the same at 20 and 60 fps and with `--upscale=off`; the effect
    sheets (`eff_all.mcts`: paletted RGBA8 and PVRTC 2bpp) decode with their alpha. A kill wasn't reproduced by
    script (the villagers' timing changes between runs).
- **User round 6** (lists that scroll: chapter lists, the merchant's Buy / Sell):
  - **Box jumping while a list scrolls**: up / down past a list's first or last visible row already scrolled it
    (a slow drag on the list), but the table's rows are recycled cells that grow and shrink during the drag, and
    the focus code took the change for a popup (new buttons: the top one gets the box), so the box jumped and the
    next presses went nowhere. The screen signature (`input.rs` `menu`) now counts a list once (`#list`), and the
    popup check treats rows the same way. Checked: Story list 1 to 9 one row per Down with the box on the new row;
    the Sell list 8 rows down and 6 back up.
  - **Chapter lists' side buttons**: `BtnDate` (the phone: the add-on store, which needs Apple's servers and stays
    on "Connecting...") is hidden like `BtnBack` (pictures visible = 0, a mouse press on it dropped, not
    focusable). `BtnMode` (Story / Mercenaries) stays drawn but is out of the focus: Q / E and LB / RB press it
    when the screen has no page control, and the actions bar shows "Mode" (`Act::Mode`). With both out of the
    focus, Down at the last row scrolls instead of jumping to them. Checked: R switched to Mercenary Mode.
- **User round 7**:
  - **Q / E** for pages and the Story / Mercenaries switch (was Q / R); E no longer confirms in menus (Enter /
    Space / A do). Gameplay keeps E (action), Q (Ashley), R (reload). Checked: E pressed `BtnMode`, the bar shows
    "Q / E".
  - **Mouse wheel** flicks the list under the mouse (else the focused one, else the screen's): a quick drag of
    0.6 row per notch over 3 frames, lifted while still moving, so the list glides on with its own momentum like
    a mouse drag (the first version, one slow row-drag per notch, felt too slow). Notches turned while a flick
    plays are added to the next one (at most 6). Checked: one notch about a row, two notches up glided 4 rows.
  - **"Take ...?" window** (`MesWinItm`), the user's mockup: its two round buttons move from the right edge to
    side by side under the window's right half, checkmark `ActBtn_Get` at (285, 232) and return at (349, 232),
    each with its key drawn under it (Enter / Esc, or A / B, `input.rs` `TAKE_KEY`); the actions bar isn't drawn
    for this window. `lyt.rs` `take_layout` moves each button (positions, screen rect, drawn place, touch areas
    +0xb0 / +0xc4) from where it is before every draw. (A first try misread the mockup's white boxes, which mark
    where the buttons were, as their new place: nothing moved.) The box went to the return button because the
    window slides in: the focus is a point, set on the checkmark's first place, and the nearest button later was
    the other one. A new screen's chosen button is now followed by name (`focus_name`) until the player moves the
    box. **Not checked in game by script**: no scripted path reaches an item.
  - **Knife**: F / B raises it; held, it stays out until released (Post when the game takes it); a tap under
    0.3 s leaves it out (the old way). With it out, left mouse / Space / RT / F again slash: the knife bit pressed
    and held (the game slashes only while it is down; a press alone did nothing). Before, holding F held the bit
    and slashed over and over. Checked (`RE4_PLAYERLOG`): hold 0x10 → 2 → released → 0x14, 0x11, 0; tap → 2 and
    stays; Space and F → 6 → 2 each.
  - **Mouse aim**: while the right mouse holds the aim, or the knife is out, the mouse is captured (SDL relative
    mode) and its speed tilts the virtual stick: averaged over 0.06 s, 120 points a second is full tilt (the game's
    fast turn), slower is its slow turn. Keys and the controller stick still win when used. Checked with the new
    scripted `--key=F1-F2:MouseRight` / `MouseMove:dx,dy`: right, up and a slow left move turn the aim.
  - Scripted input also takes `Wheel:n`.
- **User round 8** (details in `HANDOFF-MESSAGE-WINDOWS-AND-LISTS.md`):
  - Take window: E (controller A) takes the item, the key under the checkmark reads E; the focus box isn't drawn
    when the window opens (the first direction press shows it, a mouse move over a button too).
  - "900PTAS taken" (`MesWinNor`): its arrow `BtnNext` moves to the take window's return spot (349, 232) with E / A
    under it, same hidden box, no bar. Not checked by script (no pickup reached).
  - Aim after a reload: a right-mouse release during the reload (state 7) asked to lower, but the request was
    dropped because the state wasn't "aiming", so the gun stayed up. The request now waits until the gun is up
    again and is dropped only once it is down (`player::idle`). Checked: released at 2130 mid-reload, lowered 2134.
  - Gameplay help icon, top left (centre 20, 20, 28 points): the game's own "?" from its round icon sheet
    `dd03c4452c8f1094` (now wired: `textures::ICON_SHEET`, cell 163, 1, 52 x 52, tinted like the menus' "?"), with
    F1 (controller View) under it. `Ui::Icon` takes a tint and the sheet's real size (512 x 256).
- **User round 9**:
  - Gameplay: the mouse is captured (hidden, kept in the window) the whole time, not only while aiming; it aims only
    while aiming; a left click that isn't fire / slash does nothing (no hidden cursor tapping the HUD). Out of
    gameplay the cursor comes back at the window's centre.
  - Controls picture: C is no longer used (unlit; the binding is gone): Shift + S "Turn around (aiming: dodge
    back)"; the mouse column has "While aiming - Aim" (a mouse with arrows, `Click::Move`).
  - Cutscene and message windows (`Sub_GmEvent`, `MesWinNor`, anything with `BtnNext`): the box starts hidden on
    Next; the bar shows **E** Next (A on a controller); E / Enter / A press Next; `BtnSkip` is out of the focus while
    Next is there (Esc / B press it). The box had started on Skip. Checked: chapter 1 intro ("1998...").
  - Item taken windows (`MesWinItm` with one button, "Spinel" / "Playing Manual 1" taken): that button is the
    window's primary: E under it, E / Enter / A press it, box hidden (`input.rs` `is_primary`). Checked: "Playing
    Manual 1" taken.
  - Window / taskbar icon: the .ipa's `iTunesArtwork` (512 x 512 JPEG at the top of the user's .ipa), read at start
    (`main.rs` `app_icon`, `re4_analyze::ipa::read_root_file`, `jpeg-decoder`). The exe file itself keeps the
    default icon: nothing of the game is built into the exe.
  - **First-run shortcuts** (`shortcut.rs`, the user's pick of the icon options): on the first start with a home
    folder, `<home>/re4.ico` is written from the .ipa's `iTunesArtwork` (resized to 256 x 256, one PNG image in the
    .ico) and PowerShell (`WScript.Shell`, values passed in environment variables, no window) makes "Resident Evil
    4 (Rust.Recomp.RE4).lnk" on the Desktop and in Start menu > Programs: this exe, the same game folder and
    `--home` (absolute), the current folder as working folder, that icon. `<home>/shortcut.txt` marks it done
    (delete it to make them again). Skipped with `--frames` / `--screenshot` (scripted runs) and `--no-shortcut`.
    The release still ships nothing of the game: the icon comes from the player's own .ipa on their PC. Checked:
    both shortcuts made with the right target / arguments / icon, and Windows draws the game's icon on them (.NET's
    `Icon.ToBitmap` can't read PNG .ico entries; the shell can). The test shortcuts were removed.
  - From the RE:VS UI handoff (`Rust.Recomp.ReVS/out/handoff/UI-HANDOFF.md`), what RE4 was missing:
    - The menu pointer (section 1): the port's triangle at the mouse (the screen's centre before the mouse moves),
      the system cursor hidden in menus (`Window::set_cursor`). It was never set before.
    - Inventory item menu shortcuts (section 2): Equip / Use 1 / RT, Combine 2 / X, Discard (`BtnThrow`) 3 / LB on
      the bar while that command is enabled (RE4 has no Give). The box opens on the menu's first command (never
      Discard) and goes back to the item when the menu closes: the game disables the list under its menu, so the
      row is remembered whenever a screen change leaves no rows enabled. Checked: Handgun Ammo, Cancel, box back on
      Handgun Ammo; the bar showed "2 Combine 3 Discard".
    - Not done: the help icon's mouse click (the mouse is captured in gameplay now).
- **User round 10**:
  - Take / message windows that took no press after a mission (box moving, nothing pressed). Likely cause: the touch areas were
    moved by the same amount as the picture each time; a window reused later had its picture put back but not its
    touch areas, and the second move took them off the button. They are now set from the button's new place
    (`lyt.rs` `place_buttons`). Also: leaving the window lifts every touch and clears held input (`Input::Focus`).
    Not reproduced by script (no scripted path finishes a mission).
  - Message windows (`MesWinNor`: "A letter with scribbles...", the tutorial pages) laid out like the take window:
    Next with E under it at the checkmark's place, Skip with Esc beside it. Checked: chapter 1 "Playing Manual 1"
    pages, E / Return go page by page.
  - Sniper scope: state 4 (`_State_AtkAimScope`) counts as aiming, so the mouse turns the scope, the left click fires
    and releasing the right button lowers it; the wheel zooms (`ZOOM` 0x200). Not tested by script (no rifle in
    chapter 1); checked by hand by the user.
  - The title credit "Recomp by albertoha94" has a dark outline.
  - No aim without a weapon (out of grenades: the right click went into an empty aim and the mouse swung the camera):
    the aim press needs the HUD's gun button enabled (`player::has_weapon`). Checked: handgun aim still raises (1, 2)
    and lowers (3, 0); the empty case not reproduced by script.

## 2026-12-05: AI upscale of every image, release 0.1.0

- **All images AI-upscaled by setup** (`esrgan.rs` `prepare`): the 241 images of the .ipa (51 PVRTC 3D, the
  rest 2D and 3D), not only the 44 listed in `tools/textures.txt`. Listed ones keep their model; `skip` (new kind:
  the 7 that came out wrong: chapter thumbnails, aim ring, effect sheets, small 3D bits) stay as they are;
  unlisted ones get `realesrgan-x4plus`, or `sharp` when 64 x 64 or smaller. The marker is now
  `textures/upscaled-all.txt` (the launcher's `done`), so an install made by an earlier build runs setup again
  and only the missing images are done.
- **Batched**: Real-ESRGAN runs once per model over a folder (`upscale_many`), after one image alone to see if it
  runs at all. One run per image spent ~3 s starting up and loading the model even for a 128 x 64 image (GPU at
  8 %); the first run of a session also took ~2.5 min (Vulkan shader compile). Progress comes from the output
  folder's file count.
- **Launcher setting "Graphics"**: AI-upscaled (default, no args) or Original (`--textures=original`: no files from
  `textures/load`, no built-in enlargement).
- **Release 0.1.0**: the crates were still at RE:VS's 0.3.2; now 0.1.0. `tools/release/notes/v0.1.0.md`, header
  text, README rewritten for players (features with test status, playing it, options, controls).

### Next

1. More textures in `tools/textures.txt` (shop, other chapters).
2. First release: create the `Rust.Recomp.RE4` repository, write `tools/release/notes/v0.1.0.md`, try the release workflow
   and `re4-prepare` on a clean PC.
3. Optional: recordings for `re4-check --replay` (needs RE4 running in touchHLE) to check the 505 unchecked functions.

## 2026-12-07: setup's AI upscale did nothing, stuck cutscene buttons

- **Setup upscaled almost nothing** (the user's own launcher install, and a player's log: "textures: 19
  replacements"). `prepare.log`: "upscaled 19, failed 209", every batch image "not upscaled", no error. re4-prepare
  passed re4-run the game folder from `canonicalize`, Windows' verbatim form `\?\D:\...`, where `/` is not a
  separator. Real-ESRGAN adds `/<name>` to a folder it is given, so in folder mode it printed "decode image
  `\?\...\in/<name>.png` failed" for each one and still exited 0 (checked by hand on the install's own
  Real-ESRGAN: verbatim folder 0 of 2 images, plain folder 2 of 2). The single-image run that checks whether
  Real-ESRGAN works at all passes a file, which worked, so the marker didn't say "off" either. The 19 were the
  small `sharp` copies and that first image.
  Fix: re4-prepare and esrgan.rs drop the `\?\` of a drive path (`plain`); a batch that makes none of its
  images now says so. The marker is now `upscaled-all-v2.txt` (`recomplauncher.json` `done`), so 0.1.0
  installs run setup again; only the images missing from `textures/load` are done.
- **Black screen on a player's first start**: not found. Their report log is from a later run that worked
  (Intel HD 4600, OpenGL 4.3, render scale 3, boot movie shown and skipped, 18 minutes of play). Need the log of
  the black run.
- **Skip in cutscenes sometimes took no press.** A game button keeps the touch that pressed it and ignores every
  other one until that touch ends: `LYT_Cmp_Button` +0xa4 (`doMsgProc` 0x35680: CurWait 0x3562c while 0,
  else CurPress 0x355ac; msg 3 ended with the same touch fires and clears it, msg 4 cancelled clears it for any
  touch), `LYT_Cmp_PushButton` +0xa0 (0x5df30: msg 3 / 4 only with the same touch), `LYT_Cmp_ActionButton`
  +0x9c. A hidden part gets no messages, so a release that comes while its screen is hidden leaves the button
  held for good. Now, when a screen with `BtnSkip` / `BtnNext` comes up (cutscenes `Sub_GmEvent`, message
  windows `MesWinNor`), input.rs drops its queued presses and touch.rs `cancel_all` sends
  `touchesCancelled:withEvent:` for every finger's UITouch (the only touches the game ever sees), down or not.
- `RE4_HIDDEN=1`: the window is made hidden (scripted test runs in the background).
- **Controller menus** (the user's rules for every port, also in the ui-ux agent): held D-pad / left stick repeats
  after 0.22 s, then every 0.055 s (was 0.4 / 0.15); a held direction past a list's edge scrolls a row in 8 frames
  (was 17). The pointer is hidden when a screen opens with the controller scheme and shows once the right stick
  moves it (420 points a second at full tilt, from the focused button); like the mouse it takes the box only
  while it moves, so a D-pad choice stands even with the pointer over another button. Keyboard / mouse: as before.
- **Effects (crit box, fire with straight cuts, missing blood; user's videos, taken on Windows)**: the 60 fps
  in-between frames. Scripted `--shots` / `--screenshot` only save step frames, which were right, so the earlier
  "`--fps=20` vs 60" check missed it; `RE4_EXTRA_SHOTS=F-G` (the frames between steps) shows the Gigante arena's
  torch flame cut into vertical strips on every in-between frame. Cause: interp.rs gave `_mceFigure_setFrame`
  (from `GM_Element_Model::Direct_UpDate`) fractional frames, and effect / stage figures step texture coordinates
  through a sheet frame by frame (the torch is a 7-frame loop, one frame a step), so a frame between two shows half
  of each cell. Fix: `Direct_UpDate` 0x9cc84 is hooked for its caller, and only the equipment's `Draw_Direct`
  (Plaga, weapon, accessories) get blended frames; effects (`GM_Hdl_EffBase`), stage, fixtures, bullets, event
  models and the laser are drawn at the step's frame as on the original. Checked: the torch is whole on every
  in-between frame; muzzle flash and smoke on hits on Gigante. The crit and blood could not be hit on purpose in a
  scripted run: they are EffBase effects, so the same fix covers them (to be checked in play). Also ruled out on
  the way: clang's rc_game.dll vs MSVC, the 0.1.0 runner, depth (24-bit buffer, no offset / range), Real-ESRGAN,
  glTexSubImage2D (`RE4_TEXLOG` logs them), VFP vector mode, float-to-int rounding.
- **Torches slowed** (the user's ask once the fire was whole: "moving too fast"): the torch is posed by
  `GM_Obj_Stage::Draw` (0xcc9c0) and loops 7 frames, one a step (~3 loops a second at the game's ~21 Hz, as the
  original). interp.rs shows the stage's loops of up to 8 frames (`STAGE_LOOP_MAX`, length learned from the
  first wrap) at half pace (`STAGE_LOOP_SLOW`): only the frame drawn changes, not the game's state. Checked: each
  torch frame now holds two steps. The user saw them fast again from the second game on: loops were kept by
  model address, a new stage put a model with a longer loop at the same address, and the length learned then
  (the longest seen) stuck above 8. Now a loop starts over when its model's figure changes and takes its length
  from its last wrap (`Loop::step`, test `torch_slowed_again_on_a_new_stage`).
- **Controls pictures and prompts per controller** (the user's approved mock, `build/mock/controls/`, gitignored):
  Xbox, PS5 and Switch 2 Pro each get their scheme icon (top right), their button labels in the
  actions bar and prompts (L1 R1 L2 R2; PS shapes with Create / Options; L R ZL ZR with Minus / Plus) and their
  F1 / View controls picture: the controller in its reference's 3D view, grouped leader lines from each
  action to its button (the user's Xbox reference); the keyboard and mouse picture got leader lines too. The
  drawings are shape tables, `controls_art.rs`, written by `tools/controls-art/conv.py` from the mock's own
  generator (see its README); controls.rs draws them, crossfading when the scheme or the controller changes.
  - The controller in use (actions.rs `Device`) is the kind of the one that sent the last input, from its USB
    ids (window.rs): Sony 054c = PS5 shapes, Nintendo 057e = Switch, names as a fallback, else Xbox (a Steam Deck too, for now:
    its own picture and icon are kept out of this commit). `RE4_DEVICE=xbox|ps5|switch` forces one
    for test runs. The log says `controller connected: <name> (vendor, product: Device)`.
  - Switch keeps SDL's label mapping (SDL_GAMECONTROLLER_USE_BUTTON_LABELS defaults to 1 here: our A = the
    button printed A), so its rows follow the letters.
  - Checked hidden in Basic Training (View / F1 at frame 1340) with each `RE4_DEVICE` and the keyboard.
- **Actions bar over the menus' bottom strip**: the bar covered the attache case and its "10 / 60" count
  (`BagBoard`, under the chapter lists). lyt.rs `clear_board` moves the case and count right past the bar's
  end, and the money after them (the strip's frame stays). Checked with the keyboard and the controller bar.

## 2026-12-08: cutscene Skip ignored

- **Esc / B on a chapter's opening cutscene did nothing** (user's logs, twice, both after picking the chapter
  with the mouse). Two holes:
  - Some cutscenes keep the player's step running, so `player::in_gameplay` said gameplay and Esc set the
    pause bit (`gameplay bits 0x400`) instead of pressing `BtnSkip`. `in_gameplay` is now also false while a
    cutscene's or message window's Next / Skip is on screen (`lyt::cutscene_up`).
  - The second log: nine Esc presses in the first 0.6 s, each logged as `back BtnSkip`, none taken. A menu
    press was down for 3 presented frames, about one game step: around a late step (a cutscene starting) the
    press and release fell between two steps. `play_taps` now keeps finger 3 down until `TAP_STEPS` (2) game
    steps (`onTick`) have run since it went down.
  - Not reproduced as it happened (scripted Esc 2 to 100 frames after the intro, from Enter or a click on
    Start Mission, and after Retry, always skipped). Checked hidden with the fix: chapter 4's intro and its
    intro after Retry, Esc 2 frames after the screen came up, both skipped; menus (chapter list, Retry, the
    slider Yes) still pressed.
- **Skip dead from the third game on (the real cause)**: the user's logs with the new detail showed the game's own
  state ready (`skip allowed 1`, page state 2) and the press arriving, but `skip asked` never set. A trace of
  `LYT_Cmp_Button::_doWait` (0x3562c) showed the touch began on the Skip button and its hit test (0x35b88,
  the touch area at button +0xac: inner +0xb0 / +0xb4, outer +0xc4 / +0xc8) failing: the area was 34 points
  above the drawn button. lyt.rs `clear_bar` moves a button that is under the port's actions bar up, and moved
  the touch areas by the same amount; the game puts the event window's picture back for each game but not the
  touch areas, so each game moved them up again. `clear_bar` now sets them from the button's new place
  (`set_touch`, shared with `place_buttons`, which had the same bug fixed for the take window). Checked hidden:
  chapter 4 five games in a row (Retry and Game Over → Retry, Next then Skip): every intro skipped; before, the
  third stuck. The input log now adds the game's skip state to each Skip press (`player::skip_state`, the
  `_Frame_ScpMess` hook 0x805f4) and logs mouse clicks; it keeps the last 600 lines; `RE4_TRACE_INTS=1` prints
  the words r0 / r1 point to for `RE4_TRACE_FN`.
- **Chapter 3 torch still fast** (user): found and slowed. The torch by the cliff walkway (W from the start,
  ~step 2150) is the stage's 59-frame loop (`GM_Obj_Stage::Draw`, `Direct_UpDate` from `0xccaf4`), one frame a
  step: a flipbook like chapter 4's 7-frame torch, only longer, so `STAGE_LOOP_MAX` (8) left it alone. Not
  particles (`_mceParticle` / the sprite updater 0x156d10 are never called there) and not the fixtures or the
  event model (frozen by the coordinator: the flame kept moving). With the loop slowed the flame holds each
  frame two steps. `STAGE_LOOP_MAX` is now 64. Scope: a scan of each chapter's start (`TEMP` loop log, removed)
  found one animated stage model per chapter and it is the torch (7 frames in chapters 4 to 6, 59 in chapter 3,
  none in 1 and 2), so no other stage animation is slowed there; a stage animation of up to 64 frames elsewhere
  would also be shown at half pace (draw only). Effects (`EffBase`), fixtures, event models: unchanged. Test
  `chapter_3_torch_slowed`. Checked: chapter 3 torch, step and in-between frames; chapter 4 torch still slowed.

### 2026-12-08: laser beam short of the dot, Leon bald while the inventory swaps weapons

- **Laser beam stopped before the red dot** (user's video, a far enemy): `GM_CtrlSub_LaserSite::Set_LaserParam`
  (0x96724) makes the beam `L = min(hit distance +0x124, range +0x128)` long from the gun, and the player's range
  is 20000 (`Entry(20000.0)` at 0x8e690), while the dot is drawn at the hit point (+0x98, from
  `_Check_LaserHit`) at any distance. So past ~20 m the beam ends in the air. Not depth or a far plane (ruled
  out: the vertices logged from `ERP_Prim::Set_Vtx` end at L). RE:VS fixed it by raising the range to 100000,
  but RE4's `_Check_LaserHit` also uses the range to pick lock-on targets (`Check_LockOnNode`,
  `Set_StateStop`), so here the range stays the game's and only the drawn length changes: main.rs
  `laser_full_length`, a hook on `ERP_CalcMtx::Set_MoveVecZ` 0x150f0 called from 0x967c0 (right after `L` is
  computed), sets s17 (`L`) and s18 (the far end's half-width `L * 10240 / range`) from the hit distance when
  the LaserSite has a hit past `L`. `RE4_LASERLOG=1` logs each change. Checked (chapter 4, walk back from
  Gigante, aim, hit distance ~40000): the game's beam stops short of the dot on his leg, the fixed one ends at
  the dot, step and in-between frames; nearer hits (< 20000) unchanged.
- **Leon without hair in the inventory when a weapon is equipped** (user's video): not a late load or the 60 fps
  frames. The portrait fades the old Leon out and the new one in by `glColor4f(1, 1, 1, a)` (unit 0 MODULATE,
  blending on), and his hair is drawn with the alpha test `GEQUAL 0.4`. The test sees texture alpha times `a`:
  below `a` = 0.4 the whole hair fails it (bald), at 0.5 / 0.75 the fringe's softer texels do. The game makes
  the same GL calls on iOS, so this is likely the original's look too (not checked on a device). First fix
  (replaced by the third pass below): gfx.rs `fade_alpha_ref` scaled the alpha reference by `a` for that draw (and puts it back after): test GEQUAL /
  GREATER, blending on, lighting and colour array off, and the enabled texture units only multiply alpha
  (`alpha_times_colour`: MODULATE / DECAL / BLEND / ADD, or COMBINE modulating / replacing with
  previous / primary; REPLACE or no texture: unchanged). The test then cuts the texels it cuts at full
  opacity and blending does the fade. Found with a temporary GL call trace (removed).
  - **Second pass (user: "some of the hair showed up but not all of it")**: constant-alpha blend
    (`glBlendColor`, `CONSTANT_ALPHA`) plus a per-draw depth pre-pass. Better, but not right (next item).
  - **Third pass (user's video: "hair might need more fixing, mainly in the fadeout")**: the fringe of the
    old Leon (handgun pose, the fringe over his right eye) looked gone at `a` = 0.75 and 0.5 of the
    fade-out. Not a different GL path: a per-draw state dump (temporary) showed the fade-out and fade-in
    draws identical (body c33, hair 1c8, weapon). Skipping draws showed the fringe is in the hair draw (1c8),
    and a pixel check of the fade frames against `a * full` matched `a * hair + (1 - a) * a * face` to
    within 0.4 grey levels: every hair texel was drawn, but the hair is blended over the already faded
    face, so the bright forehead shows through the dark fringe at `a (1 - a)` (most at 0.5). Per-draw
    blending can't avoid that. Ruled out: the alpha reference rounding (a margin of 1/255 or 0.1 changed
    nothing), the menu bars (skipping all UI quads changed nothing). Fix (gfx.rs): the faded model is drawn
    as at full opacity and faded as one picture. Before its first draw the viewport's picture is copied
    (`fade_start`, glCopyTexSubImage2D). Each of its draws is made with blending off and colour alpha 1
    (`begin_faded_draw` / `end_faded_draw`: alpha test, depth and texels as at full opacity). Before the
    next other draw, a glClear, glBindFramebufferOES or the frame's present, `fade_flush` draws the copy
    back over the viewport with `ONE_MINUS_CONSTANT_ALPHA / CONSTANT_ALPHA`, which gives `a * model +
    (1 - a) * behind`. The scaled alpha reference, constant blend and depth pre-pass are gone. Checked (Tab,
    TMP, Equip, every frame with `RE4_EXTRA_SHOTS`): the fringe and hair keep the full-opacity shape on
    every fade-out and fade-in frame, and a fade-out frame (a = 0.25) matches `a * full + (1 - a) *
    background` to 0.13 grey levels on average (the second fix: 0.88, all of it in the hair). Gameplay
    (chapter 4 Gigante, aim and shoot, `RE4_FADELOG=1`): no faded draws. Frames while the Equip menu
    closes are drawn by the game at full opacity under its bars and are unchanged.
- **Control defaults: Knife aim speed Very fast, Firearm aim speed Normal** (user's request; the knife is Fast
  since 2026-12-15). The Options >
  Controls > Control settings values are two bytes of `Bio4_UserData` at +0x5d1 + index (index 0 firearm,
  1 knife: `GM_CtrlMain_Player::_Set_AimMainRot` 0x8d790 reads 1 with the knife out;
  `Bio4_CTTask_ControllerSettingA::_HdlNumSel_Gun` / `_Knif` write 0 / 1), five steps 0 to 4 (Very slow, Slow,
  Normal, Fast, Very fast). `Bio4_UserData::_clearOption()` 0x24a10 (new save data: `Clear` with flag 8, from
  `Init` and `_create`) sets both to 2 (Normal); `_loadOption` 0x245ac then reads both from the save. main.rs
  hooks 0x5d738 when called from `_clearOption` (return address 0x24a70, right after those writes) and sets the
  knife byte to 4. A save that has options keeps its own: loading overwrites the cleared values (checked: the
  test save made before, Normal / Normal, still shows Normal / Normal). The user's `build/home` save already has
  Firearm Normal, Knife Very fast (bytes 114 / 115 of `save6.dat` are 2 / 4, against 2 / 2 in an older save), so
  nothing changes there; the check used a copy. Checked on a fresh home (no `Documents`): title, Options,
  Controls, Control settings shows Firearm Aim Speed Normal, Knife Aim Speed Very Fast, and the new save6.dat
  has 2 / 4.

## 2026-12-08: release 0.2.0

- Crates (`tools/*/Cargo.toml`, `Cargo.lock`) 0.1.0 -> 0.2.0. Nothing else carries the version: the zip name and
  `recomplauncher.json` take it from the tag (`package.py --version`, `@VERSION@`), the README has none, and the
  only version text at run time is re4-prepare's log / `rc_game.version` stamp (`CARGO_PKG_VERSION`), so 0.1.0
  installs rebuild `rc_game.dll` once.
- `tools/release/notes/v0.2.0.md`: what 09bc3a6 changed, for players. Steam Deck support is not in it (kept out
  of this release). README unchanged: its table already had the PS5 / Switch 2 Pro row from 09bc3a6.
- Checked: `py tools/release/notes.py v0.2.0` prints header + notes; `cargo build --release -p re4-analyze -p
  re4-prepare` and `cargo build --release -p re4-run --features dll --target-dir target/dll` build. `package.py`
  not run (needs the llvm-mingw, touchHLE dylibs and Real-ESRGAN folders).
- Critical hit and blood at 60 fps (the EffBase fix of 2026-12-07, "to be checked in play"): checked in play by the user, both right.

## 2026-12-10: Switch Pro controller, knife / Ashley on the shoulders, scope zoom by direction

On the SDL3 runner (uncommitted SDL2 -> SDL3 port in the same tree).

- **Switch 1 Pro Controller (USB, 057e:2009) tested.** SDL3 gives its face buttons by place; `window.rs`
  `Button::of` turns them into printed labels. The "controller connected" line now prints them: the user's pad
  reads south B, east A, west Y, north X, so printed X = `Button::X` = reload and printed Y = `Button::Y` = menu,
  as it was. 0.2.0 (SDL2 2.26.4) agreed: its HIDAPI Switch driver uses the labels by default
  (`SDL_GAMECONTROLLER_USE_BUTTON_LABELS`), and the user's 0.2.0 log shows `Y` -> bits 0x400 (menu) and `X` ->
  shake (reload).
- **Knife on LB, Ashley on RB, B unused in gameplay, every controller** (the user, 2026-12-10; LB / RB are L1 / R1
  and L / R). A knife press with the knife out puts it away (`s.lower`, the same "Post" as letting go of aim), on
  F too; RT / left mouse / Space slash. The held-knife slash of F / B is gone (`knife_slash`). Menus unchanged (LB
  / RB pages, LB discard, B back). Checked (`RE4_PLAYERLOG`, chapter 8 start): LB -> 0x10, 0x15, 2; RT -> 6; LB ->
  Post, 0x14, 0x11, 0; F / Space / F the same; RB taps `ActBtn_Ash` (Ashley's icon went to "wait"); B: nothing.
- **Ashley's HUD button not drawn**: `ActBtn_Ash` joins `lyt.rs` `HUD_HIDDEN` (pictures hidden, touch area kept,
  so Q / RB still tap it).
- **Scope zoom by direction.** `_State_AtkAimScope` (0x8eecc): the zoom button adds one to the player's +0xa0
  (s16) and goes back to 0 past +0x9e (the last step); the field of view comes from the table at 0x1a239c (45, 24,
  16, 10 degrees for the rifle). `player::zoom(+1 / -1)` writes the step before the wanted one and presses the zoom
  bit, so the game moves there at its own speed; nothing past either end. Wheel away = in, towards = out; right
  stick up / down while scoped = in / out (a push steps once, held every 0.35 s). Checked with the Rifle (chapter
  8, bought in this save): steps 0 -> 1 -> 2 (stick up twice) -> 1 (stick down) -> 0 (wheel down) -> 1 (wheel up),
  screenshots of steps 0 and 2 differ as expected.
- **Crash when the controller was plugged in at the title (user, 2026-12-10): not reproduced.** The launcher's run
  record shows the user was on the 0.2.0 release (SDL2), not this build. There was no Application Error / WER event
  for `re4-run.exe` that day (the other games' crashes are there), so it was no native crash; the launcher keeps
  only the last run's output, and that later 26-minute run unplugged and replugged the same pad three times (SDL2
  announced it twice each time) without a problem. One thing that looks like a crash: B on the main menu closes
  the game at once, and B is the bottom button on a Nintendo pad. On SDL3, `RE4_PLUG_PAD=N` (new, kept as a test
  switch) plugs a virtual Switch Pro (057e:2009) in at event poll N: at the title, and in gameplay with the
  controls picture up, it was opened as `Switch` with labels B A Y X, and the first controller input crossfaded
  the picture to the Switch one; no crash. A controller id already open is no longer opened twice. To make the
  real pad invisible to SDL in such a run: `SDL_JOYSTICK_HIDAPI=0 SDL_JOYSTICK_RAWINPUT=0
  SDL_JOYSTICK_DIRECTINPUT=0 SDL_XINPUT_ENABLED=0 SDL_JOYSTICK_WGI=0 SDL_JOYSTICK_GAMEINPUT=0`.
- **Switch controllers: Y reloads, X opens the menu** (the user, 2026-12-10, after playing on the Switch 1 Pro;
  Xbox / PS5 keep X reload, Y menu). `window.rs` `Input::Pad` now carries the kind of controller the press came
  from (scripted `Pad:` presses: `actions::device()`, so `RE4_DEVICE`); `input.rs` `pad_role` swaps X and Y for a
  press from a `Device::Switch` pad, used only by gameplay's reload / menu (`RELOAD`, `MENU`). Menus keep the
  printed letters (inventory Combine stays X). No gameplay prompt names these buttons (the interact prompt is A).
  Checked: `RE4_DEVICE=switch` `Pad:y` -> shake (reload), `Pad:x` -> bits 0x400; `RE4_DEVICE=xbox` the other way.
- **Switch 2 Pro over USB works** (057e:2069; tested by the user 2026-12-10, all buttons): SDL3's
  `SDL_JOYSTICK_HIDAPI_SWITCH2` driver opens it through libusb (`libusb-1.0.dll` next to the exe), read as
  `Switch` with labels B A Y X. Only with Steam fully closed: with Steam running, libusb's open of interface 0
  fails (`open_device: (0x00000002)`, driver NONE (DISABLED)) because Steam holds the controller; started from
  Steam, Steam Input passes it on as an Xbox pad. Not over Bluetooth.
- The controls pictures (`tools/controls-art` -> `controls_art.rs`) are redrawn for this layout by the designer
  and regenerated separately (not part of these notes). The user played the shoulder knife / Ashley, stick zoom
  and the Switch 1 Pro on this build (2026-12-10).

## 2026-12-10: release 0.2.1

- Crates (`tools/*/Cargo.toml`, `Cargo.lock`) 0.2.0 -> 0.2.1 (a small release after 0.2.0, as the user asked).
  re4-analyze, re4-check, re4-prepare and `recomplauncher.json` did not change since 0.2.0, so a 0.2.0 install's
  `rc_game.dll` stays valid; if setup runs again, the `rc_game.version` stamp makes it rebuild the DLL once.
- `tools/release/notes/v0.2.1.md`: what c234aff changed, for players (Switch 2 Pro over USB with Steam closed,
  Switch Y / X, knife and Ashley on the shoulders, scope zoom, controls pictures, SDL3).
- The release zip now also carries `libusb-1.0.dll` and `COPYING.libusb` (release.yml downloads libusb 1.0.30;
  package.py checks both SHA-256).

## 2026-12-11: achievements

The 15 achievements of `docs/ACHIEVEMENTS.md` (approved by the user 2026-12-11), in `tools/re4-run/src/achievements.rs`.
RE4 iOS has none of its own, so all of them come from the game's own save.

- **Detection.** `Bio4_UserData::Save(mask)` 0x24340 is hooked at its entry (`rc_trace`); the runner reads
  `Documents/save6.dat` at the next presented frame (`uikit.rs` `after_present`), once at start (imported saves,
  progress made before this feature) and at the end of the run if a Save is still waiting. Seen in a run on a copy of
  `build\home`: Save(4) at boot, Save(0x20) at the mission start (frame 1103), both read right after.
- **Save layout** (offsets in the module's doc comment): Coin Shoot top score @0x7f, ranks per chapter and
  difficulty @0xf4 + 8ch + 3 + d, the game's "chapters ranked on d or higher" counter @0x1e4 + d, Leon missions
  @0x1f0 + 21m (cleared + 5 u32 high scores), the story attache case @0x646 (items: u16 id + 15 i16 attributes for
  weapons, ids 0-15 and 1000-1003 = item type 0, else one i16; attribute k+1 = level of upgrade type k).
- **Rules:** difficulty d (1-4) = counter[d] >= 22 (cumulative, Beginner never counts); weapon maxed = every upgrade
  type at its max (table hard-coded as numbers from `item_tuneup_info.bin`, the max per type like `GetMaxLevel`);
  XL case = item 64 in the story case; story complete = all 22 chapters ranked on one d >= 1; Mercenary for Hire =
  missions 1-44 each cleared with a high score > 0 on some d >= 1; Coin Shoot Champion = top score > 30000.
- **Unlock file** `Documents/achievements.json`: `{"format": 1, "unlocked": {id: unix time}, "progress": {...}}`
  (progress = the current save's chapters per difficulty, missions counted, Coin Shoot top score; display only).
  Written through `achievements.json.tmp` + rename, only when something changed. Unlocks are only added, ids this
  version doesn't know are kept, a file that isn't JSON is moved to `achievements.json.broken-<time>`.
- **`--import-save`** carries the unlock file from the Documents folder it sets aside into the new one (merged with
  any the import brought; the earlier time wins).
- **Log:** `achievement unlocked: Coin Shoot Champion (coin_shoot_complete)`. The game has no popup for it and the
  port shows nothing on screen. `RE4_ACHLOG=1` prints every read of the save (why, what it meets, progress).
- **Tests:** `cargo test --release -p re4-run achievements` (18 tests on synthetic saves: each achievement,
  Beginner-only clears unlock nothing, a Hell / Normal mix gives Normal but not Story Complete, Extreme gives all
  four, Mercenaries with a Normal+ mix / one mission on Beginner only / a clear without a score, case walk with
  non-weapon items between weapons, add-only across an older save, broken file set aside, import carry-over).
- **Checked on a copy of `build\home`** (hidden, muted, the scripted run to gameplay): only Coin Shoot Champion
  unlocked (its top score is 43,615); progress Normal 4, Professional 4, Hell 2, Extreme 2 chapters, 0 missions,
  matching the save. `--import-save` into that copy kept the unlock with its first time. The original save was not
  touched.
- **RecompLauncher:** its manifest format has no achievements section (checked against the launcher 0.95.0-beta.1's
  manifest checks), so `recomplauncher.json` is unchanged and the launcher doesn't show these yet. The
  way in is the launcher's Recomp Achievements library (events sent by the game, the list made on its site), not the
  file: `DESIGN-BACKLOG.md` item 11.

### Next

- Earn one in real play through the Save hook (a story result on Normal, a Coin Shoot round over 30,000, a maxed
  weapon at the next mission start) and check the log line and the file.
- Optional instant unlocks: the shop's `_Set_CustParam` 0x4dbd0 (weapon levels reach the disk only at the next
  mission start) and `_calcResult_CS` 0x5cc20.
- Reporting to the launcher: done 2026-12-16 ("RecompLauncher on every system").

## 2026-12-11: master volume (`--volume=N`)

For the RecompLauncher "Volume" slider (`recomplauncher.json`: `--volume={value}`, 0-100, replaces Sound On/Off;
the launcher passes it only once the slider has moved, so no flag = 100).

- `--volume=N` (main.rs, next to `--mute`): clamped to 0-100, junk ignored (stays 100), the last valid one wins.
- Applied in `audio.rs` `pump` to the final mix (sound effects + music + movie sound) before the i16 clamp, so a
  quieter mix also clips less. 100 skips the multiply: output bit-identical to before.
- Curve: squared (gain = (N/100)^2, 16.16 fixed point): 50 = -12 dB, about half as loud to the ear (loudness halves
  per ~10 dB); 25 = -24 dB; 0 = silence. Linear would put 50 at only -6 dB and bunch the audible range at the bottom.
- The `audio:` line at the end now shows `volume N`; the peak is measured after the gain, before `--mute`, so muted
  test runs still show the volume's effect.
- Checked: `cargo test --release -p re4-run audio::` (gain curve, unity is identity, argument parsing). Hidden, muted
  400-frame runs on a copy of `build\home` (title, music, res4.m4v movie): `--volume=100` peak 8381, `--volume=50`
  peak 2096 (= 8381 / 4), `--volume=0` peak 0.
- `--mute` stays for test runs.

## 2026-12-11: laser sight colour (`--laser=blue|green|yellow`)

For the launcher's "Laser Sight Color" (`recomplauncher.json`: Red passes nothing, the others `--laser=<name>`;
design note in `docs/DESIGN-CONTROLS.md` "Launcher settings"). Code in `tools/re4-run/src/laser.rs`.

- **How the game colours it** (`GM_CtrlSub_LaserSite`): the beam is an `ERP_Prim` (+0xa4) with no texture,
  coloured by `ERP_Prim::Set_PolColor` 0x16f38: `0xff202060` from `_Make_LaserSite` 0x965d4, i.e.
  `glColor4f(1, 0.125, 0.125, 0.376)` at the draw; `Frame` 0x96bcc fades it from (128, 128, 255) back to that red
  over a timer at +0x138. The dot is a `GM_Element_Model` (+0x14), drawn on hits (byte +0) with `GL_REPLACE` and
  additive blending: its colour is its texture's, a red disc in a **shared effects sheet** (256x128 PVRTC,
  1024x512 enlarged; fire, smoke, sparks, a blue disc... in the same picture). So the sheet must not be
  recoloured in place (that would tint explosions too).
- **The change:** with a colour other than red, the `LASER_DRAW` hook runs `Draw` itself (`guest_call`, the inner
  call comes back to the hook and runs normally) inside `laser::DRAWING`, and skips the game's call. While it is
  set, gfx.rs moves `glColor4f` (the beam) and, for a textured draw (the dot), binds a recoloured copy of the bound
  texture on unit 0 (made once per texture with its filters and wrap, dropped when the game uploads to or deletes
  the original) and binds the original back after the draw.
- **Recolour rule:** only the red part moves: `e = r - max(g, b)`, `new = (r - e, g, b) + e * target`. Grey and
  white parts, the alpha and the blue flash keep their values. Targets: blue (0.16, 0.47, 1), green (0.16, 1, 0.31),
  yellow (1, 0.9, 0.16); the beam's red (1, .125, .125) becomes e.g. blue (0.27, 0.54, 1). Red (or no flag) runs
  none of this: the game's own calls, as before. An unknown name prints `--laser=...: unknown colour` and stays red.
- **Checked** (hidden, muted, copy of `build\home`, Beginner, chapter 5 start, aim with the right mouse button and
  turn onto the altar box, frames 1205-1240): beam and dot red / blue / green / yellow; range, length and the dot's
  position as in the red run; log `laser: dot sheet 20 (1024x512) recoloured <name> into texture 21`.
  `cargo test --release -p re4-run laser` (red is the identity, grey / white / blue flash unchanged, names).
- **Not checked:** the blue flash after `Set_StopLaser` with a colour on (it keeps its blue by the rule), and the
  other effects of the sheet on screen in the same run (the sheet is only read, never written).

## 2026-12-11: Esc / B close the controls picture

The user asked for B on a controller to close the controls picture (until now only F1 / View again did), and Esc
on the keyboard as everywhere else ("Esc or B goes back").

- input.rs `gameplay`: while the picture is shown (`controls::shown`), Esc / Backspace / B hide it and are marked
  stale (ignored until released), so the same press doesn't also open the menu (Esc is a menu key in gameplay).
  B is the button printed B (window.rs labels), the same one menus take as Back, also on Switch pads. F1 / View
  still toggle it. With the picture closed nothing changed: Esc opens the menu, B does nothing.
- The picture itself has no "close" hint (adding one would need a mock): only README and DESIGN-CONTROLS say it.
- **Checked** (hidden, muted, `--controller=9`, empty scratch `--home`, Basic Training, frames 1400-1880):
  keyboard: F1 opens, Esc closes with no menu bits (no `gameplay bits 0x400` in the log), Esc with it closed opens
  the Options menu as before. `RE4_DEVICE=xbox` and `switch` with scripted `Pad:back` / `Pad:b`: View opens, B
  closes, B with it closed leaves gameplay as is, View / View and F1 / F1 toggle. Screenshots at each step.
- Not checked: a real Switch pad (scripted input stands for the printed B), Esc / B in menus (code unchanged).

## 2026-12-12: macOS: frozen under the green button's menu, black picture after full screen

Two bugs from the user's Mac playtest (M1, macOS 15.4.1).

- **Frozen while the pointer rests on the green button.** macOS 15 opens its full screen / tiling menu there; the
  `sample` showed the main thread inside `SDL_PumpEvents` -> `__NSFireDelayedPerform` ->
  `-[_NSThemeZoomWidgetCell showMenu:]` -> `NSThemeWidgetZoomMenuRemoteView _showMenu:` -> `nextEventMatchingMask`:
  a loop of AppKit's own, in `NSEventTrackingRunLoopMode`, that returns only when the menu closes. The game made no
  step and drew nothing until then. Window resizes and the menu bar's menus block the same way. No public switch
  turns the hover menu off (only removing the green button's full screen, which the user uses).
- **Fix (new `modal.rs`, `uikit::run_loop` split into `pass`):** on macOS the run loop pumps the window system's
  events itself (`SDL_PumpEvents` plus SDL's poll sentinel, so the window's own poll takes the events without
  pumping again), outside any borrow of the window. A `CFRunLoopTimer` in the common modes (which those AppKit
  loops run) fires every 1/120 s; while one pump has lasted over 40 ms it runs a run-loop `pass` with no input
  (audio, game steps, in-between frames, present), so the game goes on and keeps drawing under the menu. Logged
  once: "window: the system held the event pump ...". Windows / Linux: unchanged (the window's poll pumps).
- **Checked (visible window on the Mac, test hooks since removed):** the pointer put on the green button (cursor
  warp plus a posted mouse-moved event) opened the menu: the pump stayed in `NSEventTrackingRunLoopMode` for 190 s
  and the timer ran passes all along: frames 450-800 were drawn and saved during it (title screen animating, "Press
  any key" blinking). In full screen the same, and leaving full screen from inside the menu worked.
  Normal runs: same speed as before (903 steps in 45.8 s, 94 %).
- **Black picture after leaving full screen: not reproduced.** On the Mac, full screen from a window and from the
  borderless "full screen", out by the green button, by `toggleFullScreen:` sent while the green button's menu was
  open (the playtest's samples: the menu at 22:44:24, the black window at 22:45:20), with and without the fix
  above: SDL's state, the window's size / pixel size, the GL context's view, the `_NSOpenGLViewBackingLayer`'s
  `NSCGLSurface` (same id as the context's CGL surface, attached) and the window server's list (our window on
  screen, nothing of ours over it) were right every time, and the read-back frames were the game. The screen
  itself can't be captured over ssh (no screen-recording permission; asking would prompt), so whether the
  picture was black in those runs is not known.
- What was wrong, found on the way: our full screen on macOS was the borderless screen-sized window made for
  Windows. It stays under the menu bar, the green button / Window menu / Globe+F took it into a system full
  screen of its own, and Option+Return afterwards (or from the start, then the green button) made SDL
  "maximize" the window (1440 x 773 under the menu bar instead of the 960 x 640 window): two full screen states
  that disagreed. **Fix (`window.rs` `toggle_fullscreen`):** on macOS full screen is now SDL's
  (`SDL_SetWindowFullscreen`), the system's own (a Space; menu bar and Dock hidden), the same one as the green
  button: the game starts in it, Option+Return toggles it, the green button and Option+Return undo each other.
  Checked on the Mac: start in full screen (1440 x 900, 2880 x 1800 pixels), Option+Return -> the 960 x 640
  window, Option+Return -> full screen, green button -> window, Option+Return -> full screen; all with
  Enter/LeaveFullscreen events. Windows / Linux: unchanged.
- Each full screen change is now logged ("window: full screen, 1440 x 900 (2880 x 1800 pixels)" / "window:
  windowed, ..."), so a log from the next playtest shows what the window did.
- **Next:** the user checks on the Mac: green button menu (game keeps running), full screen in / out by green
  button, Option+Return, Window menu, Globe+F, and says whether the black picture is gone. If it comes back, the
  log lines above plus a `sample` while black. Also open: a game window that is resized by dragging keeps running
  now on macOS too (same timer), not tried by hand.

## 2026-12-12: "guest heap full" after ~6 h on the title screen

Found in the Mac and Steam Deck playtests (build 8bb85da): left on the title / attract screen, the game aborted
after ~6 h with `os.rs: guest heap full` from `CT_File::Read` 0x25cd4 <- `CMN_NormalAcv::Read_Data` <-
`Bio4_ResourceMgr::Load_Tex2` <- `Load_TitleTex` 0x33ac4 <- `Bio4_CTTask_Title::Init`, after ~2,227
"play / end 1 / end 2 / end 3" loops (the attract movie; skipped on Mac / Deck, so ~10 s a loop there).

- **Cause:** objc.rs never freed any object (`release` did nothing, `autorelease` returned self, pool `drain` did
  nothing). `CT_File::Read` reads with `-[NSFileHandle readDataOfLength:]` (an autoreleased NSData), copies its
  `bytes` and drops it, so every file read left a guest heap block the size of the read. Each title Init reloads
  the title textures: **+1,049,696 B per loop** (2.25 GB heap / 1 MB = ~2,200 loops, as seen). Level loads left
  their reads too (15-50 MB per load).
- **Fix:** NSData and NSDate (value objects whose contents only this runtime reads) are reference counted:
  `objc::track` on creation (count 1), `retain` / `copy` +1, `release` -1, `autorelease` adds to a pool that the
  run loop releases after each pass (where UIKit drains its own); at zero the object and its bytes (if ours; not
  `...BytesNoCopy`) go back to the heap. Convenience constructors (`data...`, `contentsAtPath:`,
  `readDataOfLength:` / `readDataToEndOfFile` / `availableData`, `+[NSDate date]`) return autoreleased objects,
  `init...` ones owned. An object still held by an NSArray / NSDictionary / NSNotification of the runtime (they
  don't count their members) is never freed. `CFRetain` / `CFRelease` act on counted objects only.
  `appendData:` / `appendBytes:` now free the old buffer. Strings, collections, file handles, views and game
  objects keep the old rule (never freed).
- **New switch `RE4_HEAP=N`:** every N presented frames (default 600), heap used / top / live blocks, and the
  eight owners whose live bytes changed most since the last report (guest: the caller's return address; host:
  the source line, through `#[track_caller]`). The end-of-run line now also shows the top and what was freed.
- **Checked** (hidden, muted, copies of `build\home`, `--no-movies` unless said):
  - before, 3,000 frames idle on the title (14 loops): used 47.4 MB at frame 300, then +1,049,696 B per loop,
    all from `nsfile.rs` readDataOfLength; 60.9 MB at the end.
  - after, same run: 32.8 MB at frame 300, +1.3 KB per loop (strings, a view, a file handle); 12,000 frames
    (60 loops, 585 s): 32,782 KB at frame 1,200 -> 32,851 KB at 12,000 (top 39,988 -> 40,057 KB), 28,021
    objects / 75.9 MB freed. At 1.3 KB a loop the heap lasts ~1.7 million loops (~200 days).
  - with movies (Windows decodes `res4.m4v`), 6,000 frames, 5 loops: used 30,066 -> 30,072 KB.
  - Basic Training from an empty home (new game, Beginner, save written; door "It's locked"), and Continue from
    the save copy -> Beginner -> chapter 7 -> merchant -> Start Mission -> walking with Ashley; F1 opens and
    Esc closes the controls picture (`controls picture closed (back)`). Chapter load: used back to 33 MB after.
  - `cargo test --release -p re4-run`: 39 passed.
- **Not checked:** a real 6 h run, Mac / Deck (same code), and the long title idle with movies past 5 loops.
- RE:VS (`revs-run`) and RE:D (`red-run`) have the same never-free objc shim.

## 2026-12-12: Steam Deck desktop: "Control scheme changed." on every press

Playtest of a9132a8 on the Deck in Desktop Mode, built-in controls only: every press showed "Control scheme
changed." (86 lines alternating `control scheme: Controller` / `Keyboard` in the log).

- **Cause (seen with `RE4_KBM_TRACE=1` and real presses, `kbm-check.log`):** with Steam running on the desktop,
  the Deck controller's desktop layout turns its controls into keys and clicks (seen: A -> Return, B -> Esc, D-pad
  and left stick -> arrows, R1 -> LAlt, View -> Tab, left trackpad -> wheel and middle click, clicks with no
  button, likely the triggers), while SDL also opens the controller as a gamepad (`Steam Deck Controller`, 28de:1205). Each press
  reached input.rs as a button (`notice::used(Controller)`) and as a key / click (`notice::used(Keyboard)`) and
  could act twice (B and Esc both go back).
- Steam injects them through the compositor: they come from "Virtual core keyboard (seat0)" / "Virtual core
  pointer (seat0)" (XWayland) or the seat (Wayland), like a real keyboard, and **not** through the controller's
  own keyboard / mouse devices (event4 / event9 sent nothing). So neither the device name nor `which` can tell
  them apart, and a USB keyboard can't be read directly (only Valve devices have the uaccess ACL).
- On the Deck the sticks are touch buttons too: SDL's `Misc3` is a thumb on the left stick (`misc4` the right),
  held as long as the thumb rests there; the trackpads send SDL touchpad events (touch / move / let go), their
  clicks are buttons (`Touchpad`, `Misc2`).
- **Fix (Linux only, new `steam_kbm.rs`; window.rs looks at the controller's events of each pass first):** while
  a Valve controller (vendor 28de) is open as a gamepad, a key press, mouse button press or wheel step is dropped
  (and later the release of a dropped press) while the controller is **in use**: a button held (the stick touch
  included), a finger on a trackpad, a stick a fifth of the way off centre or a trigger a tenth, or any of these
  changed in the last 0.25 s. If a Valve keyboard / mouse device ever does send keys (firmware "lizard" mode,
  other Steam set-ups), those are matched one to one instead. Mouse moves always pass (the right trackpad as
  mouse still moves the pointer, never as a drag while a dropped click is held). No Valve controller open
  (Steam holding it): nothing is dropped, the keys and clicks are then the only way to play. A real keyboard /
  mouse passes when the controller is not in use; while it is (e.g. a thumb resting on a stick), its presses are
  dropped too: the trade-off for not being able to tell them apart. Windows and macOS: unchanged.
- **New switch `RE4_KBM_TRACE=1`:** prints each key / click with the device SDL names, each Valve controller
  button, trackpad touch / let go and stick / trigger off centre / centred, and each Valve keyboard / mouse
  device event, with times. The first dropped event is logged once.
- Touchscreen taps arrive as mouse clicks from "Virtual core touch" (SDL's touch mouse) and still switch to the
  keyboard scheme when the controller is not in use (as before; not part of this fix).
- **Checked:** `cargo test --release -p re4-run` 43 passed on Windows and on the Deck (distrobox); Windows hidden,
  muted Basic Training run (F1 / Esc / View / B on the controls picture, Esc to Options) gives the same log and
  final screenshot as before; first Deck run with the user's presses (time match only): A / B / D-pad dropped,
  left stick arrows and left trackpad wheel / clicks still flipped the scheme (now covered by the in-use state).
- **Not checked yet:** the second Deck run with real presses (`~/claude-tests/re4/kbm-check.sh`), a USB keyboard on
  the Deck, a Steam Controller on a Linux PC, Windows on a Deck (Steam's desktop layout there; left as is).

## 2026-12-13: Steam Deck picture, icon and labels

On a Steam Deck the actions bar, the header icon and the F1 / View picture showed the Xbox. The Deck part of the
2026-12-08 work (kept out of 09bc3a6) was never committed; its drawings were still in `tools/controls-art`
(`lib2.py` `icon_deck`, `d3.py` `deck_picture`), only `conv.py` left them out.

- actions.rs: `Device::Deck` (Xbox letters, View / Menu, L1 R1 L2 R2). `Device::of`: Valve 28de:1205 or a name
  with "steam deck" = Deck; any other 28de pad (Steam's virtual pad, 28de:11ff) = Deck only on a Deck (`on_deck`:
  DMI product_name Jupiter / Galileo, or SteamDeck=1; Linux only). `RE4_DEVICE=deck` forces it.
- controls.rs: a fifth picture (`art::DECK`), crossfaded like the others; notice.rs: `ICON_DECK` in the header.
- `conv.py` writes DECK and ICON_DECK again (controls_art.rs: a pure insertion, the other tables unchanged).
  `d3.py` `deck_picture` had the 2026-12-07 labels; now the shoulders of 2026-12-10 (L1 Knife / Put away, R2 Fire
  (aiming) / Slash, R1 Ashley, mirrored like the left pair) and the right stick's "Scope - Zoom in / out" under it
  (label then glyph); the face rows moved one row down for it. The rest is the approved mock's large Deck layout.
- **Checked:** `cargo test --release -p re4-run` (Windows 43 passed; Deck distrobox 38 passed on a9132a8 + this);
  Windows hidden muted Basic Training runs (empty scratch home, View at 1400) with `RE4_DEVICE=deck`: Deck icon on
  the title, L1 / R1 Mode on the chapter list, the Deck picture; xbox / ps5 / switch pictures unchanged. On the
  Deck (hidden, muted, no `RE4_DEVICE`): `controller connected: Steam Deck Controller (28de, 1205: Deck)`, the
  same icon, bar and picture.
- **Not checked:** Steam's virtual pad path (the Deck run got the controller itself through SDL's HIDAPI), Game
  Mode, and how the new right-hand rows look to the user (the layout change past the mock).

## 2026-12-13: macOS: the window showed only black (found: framebuffer bound at the swap)

The user's Mac playtest of the combined build (M1, macOS 15.4.1, "OpenGL 2.1 Metal - 89.4", render scale 3): black
from the start, in full screen and in a window, after Option+Return, the green button and resizes; sound played and
clicks reached the game. The earlier rounds saw nothing wrong because every check (screenshots included) reads the
GL back buffer, which held the game's picture all along.

- **How it was found without screen recording.** On macOS 15 a GL view's picture reaches the screen through its
  layer: `_NSOpenGLViewBackingLayer`, contents an `NSCGLSurface` whose GL surface sits in a hidden 0 x 0 window of
  ours, and each swap hands an IOSurface to the layer's image queue (`NSCGLSurface._surface`,
  `_surfacesToImageQueueBufferIDs`). A plain SDL GL loop (red clear, swap) in the same visible session: two 1920 x 1280
  IOSurfaces, red. The game: `_surface` nil, the map empty, for the whole run: the layer never got a frame. The same
  plain loop with a framebuffer object bound at the swap: empty too. That is the game's case: `Gfx::present` draws
  the picture into framebuffer 0, then puts the game's own framebuffer binding back, then swaps.
- **Fix (`gfx.rs` `Gfx::swap`):** on macOS the swap binds framebuffer 0 first and puts the game's binding back after
  it; all three swaps (frame, in-between frame, movie frame) go through it. Windows / Linux: the swap as before
  (cfg-gated).
- **Checked on the Mac (visible window, muted, test hooks since removed):** after the fix the layer's IOSurfaces
  hold the game (title screen, mean 73.8 like the back buffer, 3 buffers); one saved as a picture is the title screen
  as drawn. Windows: build, `cargo test --release -p re4-run` (43 passed), a hidden run's title screen unchanged.
- Likely why the 8bb85da playtest showed a picture until it left full screen (not checked): a window covering the
  screen may be shown without the layer path. The 2026-12-12 "not reproduced" black after full screen is this bug.
- **Not checked:** full screen on the Mac after the fix (the Mac's screen was locked: macOS doesn't change full
  screen then). `~/claude-tests/re4/verify-black.command` runs a test build with the probes (`re4-run-probe`; muted, scratch
  home, ends by itself after ~75 s): full
  screen at the start, a window at frame 500, full screen at 900; the log `logs/verify-black.log` lists the layer's
  surfaces every 100 frames.

## 2026-12-13: macOS: wired Xbox-style controller not seen (libusb)

The user's PowerA "Xbox Series X Controller PAC-MAN Wireless" (USB 20d6:4036, on a USB hub of the M1 Mac) gave no
"controller connected" line at all.

- **Cause:** Xbox One / Series controllers over USB speak GIP: one vendor-specific interface (class 255, subclass
  71, protocol 208), not HID. macOS has no driver for third-party ones (`ioreg -p IOUSB`: the pad is there, class
  255, nothing attached), so the GameController framework and IOKit HID never see it. SDL3 drives such pads itself
  with its HIDAPI Xbox One driver over libusb, but the Mac build had no libusb: SDL's CMake found none
  (`HAVE_LIBUSB` off; the Mac has no Homebrew libusb either), so the binary held no `libusb-1.0` name.
- **Fix:**
  - `tools/build-libusb-mac.sh` (new; `build-unix.sh` runs it on macOS): downloads libusb 1.0.30's official source
    release (same version as Windows; SHA-256 pinned, the same from the Mac and the PC), `./configure
    --disable-static`, `make`, installs into `build/libusb-mac` (git-ignored), sets the dylib's install name to
    `@rpath/libusb-1.0.0.dylib`, keeps `COPYING`. Needs only the Command Line Tools; about 10 s.
  - `build-unix.sh` on macOS exports `CMAKE_INCLUDE_PATH` / `CMAKE_LIBRARY_PATH` to it (the environment wins over
    the Windows paths in `.cargo/config.toml`), so SDL's CMake finds it and sets
    `SDL_LIBUSB_DYNAMIC "libusb-1.0.dylib"` (SDL dlopens it at run time, as `libusb-1.0.dll` on Windows). sdl3-sys's
    build script doesn't rerun when those variables change: if the built `re4-run` lacks the string
    `libusb-1.0.dylib`, the script runs `cargo clean --release -p sdl3-sys` and builds again. Then it copies
    `libusb-1.0.dylib` and `COPYING.libusb` next to `re4-run`.
  - `tools/re4-run/build.rs`: macOS only, `-Wl,-rpath,@executable_path`. dyld tries a bare dlopen name against the
    caller's rpaths (checked with a small test program: without the rpath, `dlopen("libusb-1.0.dylib")` fails from
    another folder; with it, it loads the copy next to the exe), so the game finds it wherever it is started from.
  - No SDL hint needed: on macOS SDL already prefers libusb for Xbox interfaces the OS doesn't own
    (`RequiresLibUSB` in `SDL_hidapi.c`; opening one macOS owns fails and the GameController framework keeps it), and
    the Switch 2 controllers are on its libusb-only list, so a Switch 2 Pro over USB on the Mac now goes the same
    way as on Windows (not tested: no such controller on the Mac). Bluetooth controllers don't touch libusb.
  - New switch **`RE4_PAD_TRACE=1`** (`window.rs` `pad_trace`): prints each controller button down / up and each
    stick or trigger crossing half way, as SDL reports them (`=2`: every stick / trigger move). With
    `SDL_LOGGING=input=debug` SDL also logs "Added HIDAPI device ..." with the driver it picked.
- **Checked on the Mac (hidden, muted, scratch copies of `build/home_xbox`, 300-400 frames):** `Added HIDAPI device
  'PowerA Xbox Series X Controller PAC-MAN Wireless' VID 0x20d6, PID 0x4036 ... interface_class 255, interface_subclass
  71, interface_protocol 208, path = 0-1.4:1.0, driver = SDL_JOYSTICK_HIDAPI_XBOX_ONE (ENABLED)` and `controller
  connected: PowerA Xbox Series X Controller PAC-MAN Wireless (vendor 20d6, product 4036: Xbox; face buttons south,
  east, west, north: A B X Y)`, in four runs (one after a `libusb_reset_device` of the pad). Windows: build and
  `cargo test --release -p re4-run` (43 passed); Windows / Linux builds are unchanged (the rpath and the libusb step
  are macOS only).
- **Sticks stuck (the user's checks):** buttons, stick clicks and triggers came through, but the sticks reported
  X -27521, Y -28322 (both sticks) from the first input on and never moved, however they were pushed (the pointer
  went to the top-left corner). The pad's sticks work on other PCs and consoles. The "four runs at rest" above
  proved nothing: the pad sends no packet while untouched.
  - **Raw packets** (`~/claude-tests/gipdbg` on the Mac: SDL 3.4.22 built on its own with
    `-DDEBUG_XBOX_PROTOCOL` and libusb + `gipdbg.c`, which prints packets, joystick events and the mapping; no
    window): in a stuck session every input packet (`20 00 <seq> 20`, 32 bytes) carries the stick bytes
    `7f 94 a1 6e 7f 94 a1 6e`, and moving the sticks sends no packet at all; in a good session they rest near
    `a7 00 a7 00 a7 00 92 00` and follow the sticks. So the pad itself stops reporting its sticks; SDL parses it
    right. On macOS SDL uses `SDL_hidapi_xboxone.c` (the newer `SDL_hidapi_gip.c` turns itself off on macOS).
  - **What it depends on:** how SDL starts the pad. SDL's Xbox One driver sends PDP / PowerA pads (no announce
    packet: `ControllerSendsAnnouncement` false) its startup sequence (power on, LED, "security passed", rumble
    set-up) straight away, without the identification request (`04 20 <seq> 00`) announcing pads get. With
    that start the sticks froze in most sessions (the game: 5 of 5, one right after a replug; gipdbg: 2 of 5, plus
    the one session where SDL skipped the startup). Sending the identification request first (gipdbg patched): sticks fine in 2 of 2 sessions after a
    replug, pressing a button first (the stuck sessions often began with a button, but a stick-first session froze
    too). SDL's GIP driver with a reset and the full handshake (hello, metadata, start): fine in 2 of 2. The
    request is what counts, not its answer: in one good session the pad never answered it. Not ruled out: that the
    ~100 ms the request adds before the startup is what the pad needs.
  - Also ruled out (same in the game and gipdbg, or no effect): the start-up order alone (a first patch made
    sure the startup went out before a waiting status packet could skip it: sticks still froze in the game), the
    SDL build options, the libusb copy, the packets themselves (a debug-SDL game build sent the same packets as
    gipdbg; writes succeeded), the 5 s IN-pipe aborts in the kernel log (hidapi's read timeout while the pad is
    idle), the missing product string (`0x20d6/0x4036` name: string reads stall on endpoint 0 sometimes), a USB
    reset (`libusb_reset_device` keeps the stuck state).
  - **Fix:** `tools/sdl3-patches/xboxone-identify-first.patch`: pads without an announce packet start at
    ANNOUNCED, so they get the identification request, then the startup sequence when the answer comes or after
    the 100 ms timeout (once: a late answer doesn't send it again); a status or input packet no longer marks the
    init complete before the startup went out; the init step runs before the packets are read in
    `UpdateDevice`; debug-level logs "Xbox One: sending the identification request / identification received /
    sending the startup sequence" (`SDL_LOGGING=input=debug`). `tools/sdl3-src-mac.sh` (new; `build-unix.sh`
    runs it on macOS) copies the `sdl3-src` crate at the `Cargo.lock` version from cargo's registry to
    `build/sdl3-src-mac`, applies `tools/sdl3-patches/*.patch` and stamps the copy (version + patch hash; a new
    copy makes `build-unix.sh` run `cargo clean --release -p sdl3-sys`). `build-unix.sh` builds re4-run with
    `--config patch.crates-io.sdl3-src.path="<repo>/build/sdl3-src-mac"` and puts the committed `Cargo.lock`
    back afterwards (cargo writes the path source into it). It also takes re4-analyze from `CARGO_TARGET_DIR`
    when that is set. Windows and Linux builds don't use the patch (wired Xbox pads go through the OS driver or
    SDL's GIP driver there). Microsoft pads on macOS start the same way as before, except that a status packet
    can no longer cut their identification / startup short.
  - Checked: `tools/build-unix.sh game.ipa` on the Mac (`CARGO_TARGET_DIR=target-mw`, 1:44): "Patched SDL
    3.4.22", `Compiling sdl3-src v3.4.22 (.../build/sdl3-src-mac)`, `Cargo.lock` unchanged after; the game
    (hidden, muted, 9 s) logs the identification request, the answer, then one startup sequence.
  - **Verified 2026-12-14** by the user in the game (`usb-pad-check.command`, `RE4_PAD_TRACE=1`): identification
    answered in ~0.2 s, then the startup; both sticks follow and rest at center (LeftX/Y ~170, RightX/Y ~28
    half-way crossings), buttons, D-pad and triggers fine, and replugging during play works.
- **Not checked:** Microsoft's own pads and Switch 2 Pro over USB on the Mac (none at hand). The user's check is
  `open ~/claude-tests/re4/usb-pad-check.command` on the Mac (visible, muted, scratch home; prints `pad:` lines per
  press). No macOS release package exists yet; when one is made it must carry `libusb-1.0.dylib` and
  `COPYING.libusb` next to `re4-run`.

## 2026-12-14: release 1.0.0

- Crates (`tools/*/Cargo.toml`, `Cargo.lock`) 0.2.1 -> 1.0.0 (the user named this release 1.0).
- `tools/release/notes/v1.0.0.md`: what changed since 0.2.1 (3dc08ca..c064652), for players: RecompLauncher
  settings and achievements, `--volume`, `--laser` colours, Steam Deck controls picture and Steam's desktop keys
  ignored, macOS (built from source: full screen, black window fix, wired Xbox-style pads), Esc / B close the
  controls picture, the title-screen memory fix. Pictures: the four laser colours (Windows, chapter 1) and the
  Steam Deck controls picture, uploaded to GitHub by the user.
- README: macOS (Apple Silicon) and Steam Deck listed as running (built from source); feature rows for the Deck's
  controls picture and macOS full screen. The release zip is still Windows only.

## 2026-12-14: macOS .dmg and Linux / Steam Deck .AppImage

- **`tools/release/package-unix.sh <version>`** makes the two packages on the machine they are for, like
  `package.py` does the Windows zip: release builds (`re4-analyze`, `re4-prepare`, `re4-run --features dll` in
  `target/dll`; macOS with libusb and the patched SDL, as `build-unix.sh`), pinned SHA-256-checked downloads into
  `build/release-deps` (touchHLE dylibs + COPYING files, Real-ESRGAN v0.2.5.0 macOS / Ubuntu zip, Zig 0.17.1,
  appimagetool 1.9.1, type2 runtime 20251108), the same files as the zip, a per-platform `THIRD-PARTY.txt`, the
  same "nothing from a game" check (plus `functions.json` / `images.json`) and the 12 MB `re4-run` size check.
  - macOS: `dist/Rust.Recomp.RE4-v<ver>-macos-arm64.dmg` = `RE4 Mobile Edition.app` (launcher script as
    `Contents/MacOS/re4-launcher`, the release files in `Contents/Resources/re4/`, each Mach-O then the app signed
    ad hoc; `codesign --verify --deep --strict` passes), `Read me first.txt` (Gatekeeper, `xcode-select
    --install`) and an Applications link.
  - Linux: `dist/Rust.Recomp.RE4-v<ver>-linux-x86_64.AppImage` (`AppRun` = launcher, `re4/`, `zig/` with a
    `zig-cc` wrapper, a neutral crosshair icon `tools/release/unix/icon.svg`). appimagetool needs `file`, which the
    Ubuntu distrobox lacks: the script stops after laying out `dist/stage-unix` and is run again with
    `--appimage` on the SteamOS host. Deck recipe: `distrobox enter claude-build -- sh tools/release/package-unix.sh
    1.0.0`, then `sh tools/release/package-unix.sh 1.0.0 --appimage` on the host.
- **`tools/release/unix/launcher.sh`** (both packages): data in `~/Library/Application Support/Rust.Recomp.RE4/`
  or `${XDG_DATA_HOME:-~/.local/share}/Rust.Recomp.RE4/` (`game/` = `--out`, `home/` = `--home`; `RE4_DATA`
  overrides). If `setup.version` already matches the package's `re4/VERSION`, it starts the game at once;
  otherwise it checks the compiler (macOS: `xcode-select -p` / CLT clang, never the `cc` shim that pops Apple's
  installer; says `xcode-select --install`), asks for the `.ipa` (macOS `choose file`; Linux zenity, else
  kdialog; `RE4_IPA` skips the picker), runs `re4-prepare` and shows its `progress` lines (zenity / kdialog
  progress; macOS a small Cocoa window, `progress-mac.js` via `osascript -l JavaScript`, reading
  `.setup/progress`). `wrong-input game` shows the reason and asks again; other failures name `game/prepare.log`.
  Then `exec re4-run game --home=home "$@"`. `RE4_HIDDEN=1`: no dialogs at all (and re4-run hidden). Zig's cache
  (`zig-cache/`, ~240 MB) is deleted after setup.
- **dll mode on macOS / Linux** needed no code change: `librc_game.dylib` (system cc) and `librc_game.so`
  (`zig cc`, `-fno-sanitize=undefined`) built, loaded and ran first time.
- **Real-ESRGAN**: the macOS build is universal (x86_64 + arm64, MoltenVK linked in) and runs natively on the M1
  ("[0 Apple M1]"); the Ubuntu build needs `libvulkan.so.1` and `libgomp.so.1` (both on SteamOS). The zips have no
  exec bit on the binary (the script sets it). Their four model files are byte-identical to the Windows zip's.
- **Tested 2026-12-14** from the finished packages (copied out of the mounted dmg / the AppImage itself), scratch
  `RE4_DATA`, `RE4_IPA=<the test copy>`, `RE4_HIDDEN=1`, `--mute`:
  - Mac (M1, macOS 15.4.1): full setup 2743 s (compile ~15 min, 228/228 images upscaled ~30 min), then the title
    screen with "228 replacements"; second start 17 s with no setup; `re4-prepare` alone "Already built"
    instantly; a non-game `.ipa` gives "Not an iOS game .ipa ..." and exit 1; `progress-mac.js` checked in its
    no-window mode (`RE4_PROGRESS_TEST`), the AppleScript dialogs with `osacompile`.
  - Deck (SteamOS 3.9.5, glibc 2.43; built in Ubuntu 24.04, glibc 2.39): AppImage runs with no install (FUSE 3);
    setup 1618 s, Zig compiled the 38 files, 228/228 upscaled, title screen with the Deck icon; second start 26 s;
    wrong `.ipa` handled. zenity 3.44 has every option the launcher uses, and its first dialog did open.
- **Not checked:** a real download (quarantine / Gatekeeper "Open Anyway" flow), the macOS progress window and
  dialogs on screen, the missing-CLT message, kdialog, Gaming Mode, other distros (glibc older than 2.39 won't run
  it; Real-ESRGAN needs libgomp).

## 2026-12-15: leaving the window, right click, any key, touch taps, full screen and options.txt

Items 3, 4, 5, 6, 8, 9 and 10 of `DESIGN-BACKLOG.md` (approved 2026-12-15). Built and run on Windows; what is only
compiled or reviewed is listed at the end.

- **Leaving the window (item 4).** `Input::Focus(false)` in gameplay sets `pause_ask`: `player.rs` (`ask_menu`) then
  adds the `MENU` bit at every player step until gameplay stops (`player::in_gameplay`), so the game's own menu opens.
  The game refuses the menu during a reload (state 7): asked from frame 1700, it opened at 1739, when the rifle's
  reload ended. Getting the focus back first cancels it. Bits are added in the step's hook, not queued, so none is left
  over to open the menu again. Unplugging the last controller does the same when it was the device in use. Focus loss and
  unplugging now reset both sticks (`let_go_pad`); the right stick used to stay.
  - The mouse is captured only with the focus (`Window::focused`); without it the system's cursor shows and the port's
    pointer isn't drawn. `set_relative(false)` no longer moves the pointer to the window's centre once the focus is gone.
  - **Controllers in the background:** `SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS` came with the runner from RE:VS, for two
    windows of its Local Match. RE4 imports no GameKit and has no multiplayer, `gamekit.rs` and `split.rs` were removed in
    the first session, and `--player=N` only picks another save folder, title and controller. The hint is gone: SDL's default drops
    presses without the focus. `--gk-peer=` is gone too (nothing read it).
  - Hidden and `--frames` runs never pause from this, unless the script has `Away` or `RE4_UNPLUG_PAD` (below).
- **Right click (item 5)** presses what Esc presses (`back_button`), except `BtnSkip` (cutscenes, message windows) and
  Quit on the main menu. Only a press that comes in a menu counts (`right_back`), so one held from gameplay does nothing.
- **"Press any key" (item 6):** `title_key` / `title_button` say what doesn't count. `Misc1` is left out with Guide: it
  is Share / Capture / the microphone, and on a Steam Deck SDL sends it for a thumb resting on a stick. Everything held
  while the line shows is marked stale, so it does nothing on the main menu. The title ignores touches while it fades in
  (found here: a key at frame 250 did nothing in some runs), so the tap is repeated until the title goes.
- **Touchscreen (item 8):** SDL's mouse id for fingers (`SDL_TOUCH_MOUSEID`, 0xFFFFFFFF) becomes `Input::Tap`, before
  the Steam filter. It never calls `notice::used` or moves the pointer. In gameplay only a release goes on.
  The same fix for the mouse: a release in gameplay is always passed on; before, a click that closed a menu could leave
  finger 0 down.
- **Full screen (item 3):** Linux uses SDL's full screen, as macOS does. Windows is unchanged.
- **Auto scale (item 3):** `desktop_size` is in real pixels (mode x pixel density), the longer side as the width.
  1920 x 1080 gives 4, the Deck's 1280 x 800 (or 800 x 1280) 3, the M1's 2880 x 1800 6. Its speed there isn't
  measured yet, so there is no cap.
- **options.txt (item 9):** `launcher.sh` writes it in the data folder when there is none, reads the lines starting with
  `--` (spaces trimmed, CR / CRLF / LF, never run as shell) and puts them before the command line's. `re4-run` takes the last
  `--scale`, `--fps`, `--textures` and `--upscale` given, as it did for `--volume` and `--laser`. Switches without a value
  (`--windowed`) can't be undone from the command line.
- **Docs (item 10):** setup times, the Linux packages (SDL's own list), movies on Windows only, achievements in a file,
  and the stale docs of the backlog.

**New test switches** (`--key=F1-F2:NAME`): `Click:x,y` / `Touch:x,y` (left button / touchscreen finger at a landscape
point, `>x2,y2` drags) and `Away` (no focus from F1 to F2). They go through SDL's event queue, so `window.rs` reads
them like real ones. `RE4_UNPLUG_PAD=F` unplugs the `RE4_PLUG_PAD` controller at frame F.

**Checked on Windows** (hidden, muted, Beginner, scratch or copied homes):

- Pause: walking, aiming, after firing, knife out, scoped, during a reload; unplugged while aiming with the stick held;
  not when the keyboard was in use, not in the opening cutscene. Nothing stuck after closing the menu.
- Right click: difficulty, the slider dialog, chapter detail and list, pause menu, inventory, item menu, map. Nothing on
  the main menu, the title, the opening cutscene and the locked door's message; nothing when held from gameplay.
- Title: E, Esc, F1, Start, B, View, D-pad, a trigger, a click and a tap go on, Esc held for 150 frames doesn't quit;
  Shift, volume, Guide, Misc1 and a right click do nothing.
- Taps: main menu, difficulty, list row, a list dragged by finger, a cutscene's Next; prompts stayed on the controller;
  nothing in gameplay.
- Full screen on a second, invisible desktop: 1920 x 1081 at 0,0, scale 4, as before.
- `launcher.sh` with a stub `re4-run` in dash and bash: first start, kept file, CRLF, CR, spaces, unknown line, shell
  text, no file, empty file, every option on.
- Regressions: Esc skips the cutscene, E presses Next and opens the door's message, F1 / Esc, Tab, keyboard and B.

**Not checked:** the real mouse capture and a real Alt+Tab (scripted focus events only); macOS: full screen, focus loss, scale and speed at 6, `options.txt` in the `.dmg`; on the Deck: full
screen, scale and speed at 3, real taps, `options.txt` from the AppImage; the Linux package list on a clean system.

## 2026-12-15: achievements on screen, "Quit game?" and the scope's zoom hint

`DESIGN-ACHIEVEMENTS-UI.md` and items 2 and 7 of `DESIGN-BACKLOG.md`, from the mocks the user approved (a1b, a2, a3, a4,
a5, b1, b2, c1-c3). New files: `achievements_ui.rs` (medal, notice, round button, list) and `quit.rs` (the dialog's drawing).
`gfx.rs` has `Ui::Select`, the selection box with an opacity; `actions.rs` has `Act::Move` and `Act::Zoom`, the D-pad, the
right stick and the mouse wheel as symbols.

- **The port's windows over the main menu** (`input.rs`, `Over`). `menu()` now runs the game's menu input or, while one is
  open, only the window's (`over_input`), then draws (`menu_draw`). They fade in 0.2 s; the menu's own box and bar fade
  the other way. A mouse or touch press on the round button or anywhere under an open window is the port's (`own_press`):
  the game never sees it, its moves or its release. Opening and closing spends what is held (`stale_keys`, `stale_pad`),
  so a held B opens the dialog once and answers nothing.
- **"Quit game?"** starts on No. No: Esc, Backspace, B, a right click. A click or tap counts when it ends on the button it
  began on. The window's close button closes at once, as before. A right click on the main menu does nothing.
- **The round button** is one more `lyt::Btn` of the screen, so the focus box, the arrows and the mouse need nothing
  special. It is there when the game's wrench is (the wrench comes once the planks have slid in), and the box is on it
  when the list closes.
- **The list**: `achievements::rows()`. Progress: chapters, weapon levels, missions; "Locked" where nothing can be counted;
  Coin Shoot "Best" = the best score in its table that isn't one of the game's starting five.
- **The notice** (`Notice::frame`): `notice_screen` says each pass what the screen allows: Away (its time stands still),
  Busy (cutscene, movie, message, loading, pause menu, controls picture, a window of the port's), Aiming (none starts; one
  that is up stays) or Free with what is drawn at the top (`lyt::taken`, from the game's own layout: no list of screens to
  keep). Cut off, it fades in 0.2 s and comes again in full.
  The place is [166, 4, 148, 34]. Leon's health is at [320, 5, 156, 32] and Ashley's at [370, 39, 107, 34], clear of it.
  Bosses have no health bar (El Gigante, chapter 4; the only gauge in the game's code is the player board's). "MISSION
  CLEARED!" is at [128, 20, 224, 16] and Coin Shoot's "RESULT" in the same place, so on a results page it waits for the
  next one ("Continued in", the Coin Shoot menu). Basic Training's tutorial bar [108, 10, 344, 40] makes it wait too.
- **`achievements.json`** has the new optional `notified` (see `ACHIEVEMENTS.md`). A v1.0.0 file: its unlocks stay and no
  notice shows.
- **Sounds**: the game's, `Bio4_Sound::PlaySE` 0x21018: 0x2d and 0x2b (press and release of every button), 0x30 (a list
  moving), 0 (an item taken) for the notice. The game has none of its own for "back" or for moving between buttons.
- **Zoom**: "Zoom" on the actions bar while `player::scoped()`, with a 0.2 s fade.

**New test switches:** `RE4_ACH_TEST=F:id,id` (notices as if unlocked at frame F; nothing is written) and
`RE4_ACH_TEST=start:id,id` (as if found at start); `RE4_TEST_CLEAR=F` clears the running mission from frame F on (results
pages without playing it); `RE4_TEST_ITEM=F[:SET][,...]` lays an item at Leon's feet at frame F (2026-12-28: "Take ...?"; sets and `RE4_TEST_HP`: 2027-01-01); `RE4_LYT_EVERY=N` prints `RE4_LYT` every N frames.

**Checked on Windows** (hidden, muted, copied or made-up saves):

- Notices: one, three in a row, five at once; found at start, one and five; a save with a Coin Shoot score over 30,000 and
  no unlock file (the real path); cut off by the pause menu and shown again; knife out, controls picture, leaving the
  window (the menu opens, the notice goes and comes back);
  mission results and the page after, Coin Shoot's result and menu; game closed during one: it came at the next start, and
  not at the one after; `--fps=20`, `40` and `60`.
- List: none, 3, 4 and all 15 unlocked; first and last row; all the pads' prompts; wheel, hover, click outside, finger drag.
- Dialog: each pad and the keyboard, No, Yes, back, B held 5 s (opens once), right click, press and release on different places, tap,
  focus lost (it stays). `--scale=1`: everything is readable.
- Zoom: rifle with the mouse and the four pads; gone when the gun is lowered.

## 2026-12-15: striped windows, the laser's length, the box on the help icon

Three reports by the user on v1.0.0, fixed the same day.

- **Stripes on far walls** (the church's windows in chapter 5, its painting). The game asks for a 16-bit depth buffer
  (`GL_DEPTH_COMPONENT16`) with its planes 1 and 2000 apart: far away a window and the wall just behind it get the same
  depth, and win by turns. `gfx.rs` `depth_format` now gives 24 bits. One thing changed at a time, from the same spot:
  24 bits alone cures it; the render scale (1, 2, 4), and a polygon offset 4 times larger (the game's is factor -2, units
  0) don't change it. It doesn't come from this port's 60 fps or scale, so every platform that gives a real 16-bit buffer
  has it.
- **The laser was only long with the dot on.** `laser_full_length` (2026-12-08) looked at the first byte of
  `GM_CtrlSub_LaserSite`, taken for "hit"; it means "the dot shows" (the surface's material bit 8). Without the dot the
  beam stayed 20000 long, both on a far surface that shows none (39437 away in the Gigante's arena) and at the sky. Now a
  hit always sets the length, and with nothing hit (distance = the range) it is 100000.
- **The box jumped to the help icon** for two steps when an item's menu opened: the game enables that icon before the
  menu's own options, so it was the only button. `input.rs` `settling`: while the help icon is alone (0.4 s), or the box's
  button has gone and nothing new has come (0.2 s), there is no box and Enter / A presses nothing. The same jump was
  there when the wrench opened the options (one step, on "Start game").

## 2026-12-15: the mouse turns the aim directly

Item 1 of `DESIGN-BACKLOG.md`, on its own branch: the aim goes as far as the mouse moved. New file `aim.rs`; how it works is
in `HANDOFF-THIRD-PERSON-SHOOTER.md` section 4. Before, the mouse's speed tilted the virtual stick, which has a top speed.

**Found in the game:**

- Aim angles: yaw `GM_ObjBase` +0xa4 (65536 a turn, right is less), pitch the character handler's +0x130 (0 to 65536, up
  is more, 3 units for one of the camera's); in the scope, the scope camera's +0x0 and +0x4. `_Set_AimMainRot` 0x8d790 and
  `_State_AtkAimScope` 0x8eecc change them from the stick; the option's speeds are 1/3, 1/2, 1, 2 and 3 times Normal.
- The camera's mover (`GM_Hdl_Cam_Behind`: start +0x4 to +0x18, the way left +0x20 to +0x38, steps +0x3c, +0x40) writes the
  camera every step. Turning only the camera is undone in any step that doesn't aim, for example the one that fires.
- `_Set_AimingCam` takes the weapon's place, which swings with a shot or a slash: calling it while firing moved the camera by
  over 1000 units in a knife slash. So `aim.rs` turns camera and mover by hand instead.
- A shot is worked out in the step that fires (`_Set_AimAttack` 0x70b60), along the weapon's line (+0x264 direction, +0x270
  muzzle, +0x27c start), which `Set_MuzzleParam` reads from the model **as last drawn**: one step late, and a blended
  frame at 40 and 60 fps. A 20 degree flick with the click in the same step missed by 20 degrees, with the click a step
  later by 7. `aim::fire` adds what is missing.
- Lock-on (`_Set_AimMoveTrg` 0x8a164, state 5) needs a part whose data has a lock node (+5, a part's number). On the
  chapter 5 enemies all 20 parts have -1, and the Gigante's check always says no.

**Test switches:** `RE4_AIMLOG=1` prints the angles, laser, camera, scope and mouse counts at each player step, and every
shot's direction.

**Checked on Windows** (hidden, muted, copied saves):

- 3000 counts over 5, 20 and 60 steps: 120.0 degrees each time, the same at `--fps=20`, 40 and 60 (300 up: 12.0).
- 100 counts at the five aim speeds: 1.33, 2, 4, 8, 12 degrees. The knife first had its own option's speed (12 degrees
  at Very fast); with the mouse it now uses the Firearm speed, 4 degrees for both at Normal. 250 counts through the scope at its four
  zooms: 10.0, 5.33, 3.56, 2.22 degrees.
- Keys alone and controller alone against the build before: the same state, aim and camera in every step (554 and 555).
- A flick and a click in one step, and a click after a flick: the shot is within 0.3 degrees of where the aim comes to rest,
  and the puff on the wall is at the beam's end, at 20, 40 and 60 fps.
- Camera: a 45 degree flick puts it within 2 units of its resting place at once; 140 turns of 25.7 degrees in a row leave no drift; never in
  a wall in chapters 5 and 7.
- Lock-on, with a temporary hook that makes the chapter 5 enemies lockable: keys and controller lock as before; a moving mouse
  (also 4 counts every other step) over an enemy never starts it; moving the mouse ends it at once. No flicker.
- Mouse moving all the time through loading, play, a Gigante's hits, death, Retry and the next aim: no jump, no crash. Moves made while raising
  the gun, dodging, reloading, in the pause menu or out of the window are forgotten.

- **Knife aim speed default: Fast** (was Very fast; the user found the knife too fast on a controller). New saves only, a save
  keeps its own. Full tilt turns 2.47, 4.94 and 7.42 degrees a step at Normal, Fast and Very fast (50, 100, 150 a second).

**Found by the full test (2026-12-16): the title with `--textures=original`.** "Press any key" was a plain orange block on
Windows and the Mac, in v1.0.0's code too. The port draws it from the game's font texture before the game has drawn with it,
so its filter was still GL's default, which needs mipmaps. `textures.rs` now sets a plain filter when the font and icon
sheets are uploaded. The enlarged images weren't affected: their upload sets one.

**Also from that test:**

- **Lists moved two rows** for a press past the edge (in v1.0.0 too). `SCROLL_DRAG` now slows to a stop, so the game doesn't
  glide on. Checked on the chapter list: one row down and up, rows stop in place, and held it goes 14 chapters in 3 s.
- **The Equip popup's box ran off the screen:** those buttons end at 481 of 480 points. `gfx.rs` `on_screen` keeps every
  box and its glow inside.

### Release 1.1.0 (2026-12-16)

Crates and `Cargo.lock` 1.0.0 -> 1.1.0, notes in `tools/release/notes/v1.1.0.md`. Full test on Windows, Mac and Deck, then the
user played it on the Mac and the Deck: all good, but the Deck's trackpads don't aim (waits, see `DESIGN-BACKLOG.md`).

- macOS: the aim speed feels right with the system's mouse acceleration, and switching full screen doesn't open the menu.
- Speed at the automatic scale: 97 % on the M1 (6x) and on the Deck (3x).
- **Testing trap:** `--frames` always opens a window and never pauses when the window is left. To check full screen or the
  pause, start the game without it (a wrong "starts in a window" report on the Deck came from this).

## 2026-12-16: the Steam Deck's right trackpad turns the aim

On its own branch. The user held L2 in 1.1.0 and moved a finger on either trackpad: nothing happened. Mouse moves aimed only
with the right mouse button or the knife out, and SDL's trackpad events were only used to see that the controller is in use.

- **`trackpad.rs` (new).** SDL opens the Deck's controller itself (28de:1205) and reports trackpad 0 (left) and 1 (right), one
  finger each, 0 to 1 from the top left (`SDL_hidapi_steamdeck.c`). The right one's moves go to `aim::swipe` while L2 is held
  or the knife is out: 60 degrees for the whole pad at Normal (`DEGREES_PER_SWIPE`).
- **Steam's mouse.** The same finger also moves the mouse on the desktop, and rolls it on after lifting. Those moves don't aim:
  not while a finger is on a trackpad, nor after it until the mouse has been still for 0.25 s.
- **Gaming Mode.** Steam keeps the controller and SDL sees a pad with no trackpads; mouse moves then aim while L2 is held.
  Not in Desktop Mode: whatever else Steam's layout turns into mouse moves there must not aim.
- **Tests:** `RE4_PLUG_DECK=N` plugs in a virtual Deck controller at poll N, `--key=F1-F2:Trackpad:x,y>x2,y2` moves a finger on
  its right trackpad, `SteamMouse:dx,dy` moves the mouse through SDL's queue. Hidden runs need
  `SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS=1`. `RE4_KBM_TRACE=1` also prints how many trackpads a controller has, and the moves of
  finger and mouse.

**Checked by script** (hidden, muted, copied saves, chapter 5):

- Half the pad turns 30.00 degrees with gun and knife, a fifth of it up 12.00, at 20 and 60 fps, with Steam's mouse moving at
  the same time and after. Touching down elsewhere and lifting: 0.00. With L2 released: nothing.
- Scope: a fifth of the pad turns 12.00 degrees at the first zoom step and 6.40 at the second (field of view 45 and 24).
- Gaming Mode's way (`RE4_DEVICE=deck`, no virtual controller): 250 mouse counts with L2 held turn 10.00 degrees; as an Xbox
  controller none.
- Keys, mouse and controller against 1.1.0: state, aim, camera and scope equal in every step (399, 400, 399). The laser
  column differs in some steps, as it does between two runs of 1.1.0: at 60 fps it is the last in-between frame drawn.
- The AppImage on the Deck, with the virtual controller: 30.00 and 12.00 degrees there too.

**By hand (the user, on the Deck in Desktop Mode):** "Feels right" at 60 degrees. The log of that session: 1413 finger moves;
Steam's mouse does arrive while captured (878 moves), and all of them were left out; the scheme never changed.

**Not checked:** Gaming Mode.

## 2026-12-16: the shoulders change the difficulty

The user asked for L1 / R1 on the difficulty screen and chose mock B ("Labels at the arrows"). Q / E, Page Up / Down too.

- **Which screen.** `Dec` and `Inc` are the parts of a control (`LYT_Cmp_Counter`) that the control settings and the shop's "how
  many" window use too, some with a `BtnOK`, so the names don't tell the screens apart, and the layout has no name. `lyt.rs` gives the
  tree drawn by `Bio4_CTTask_DiffTop::Render` (the Draw call that returns to 0xe020) the root `DiffTop`. Game Over's "Change
  Difficulty" runs the same task.
- **Presses** go through `queue_press`. One that comes while another is played waits its turn (`press_in_turn`), A and Menu too:
  before, a quick second press was dropped. The waiting ones are dropped when the screen leaves (its back button goes first).
- **The box** stays when the Auto-aim switch appears (it jumped to it, also with the arrows) and goes to OK as the switch goes.
- **Drawing:** `Act::Difficulty` first on the bar, and the key or button beside each arrow, placed from the arrow's rectangle.

**Checked by script** (Windows, hidden, muted, copied saves): all five difficulties both ways with the shoulders and with Q / E, both
ends stop, a held button is one step; at 60 fps, 100 presses 3 to 9 frames apart, none lost or doubled; A and Menu start with the chosen
one; Game Over on Extreme, down two, up one, OK. Labels for Deck, Xbox, Switch, PS5 and keyboard. Unchanged: inventory pages,
Story / Mercenaries, achievements list, control settings, the new game's "Yes" slider.

**Not checked:** the shop's "how many" window (no stack to sell in the save used), the Mac, the Deck, a real controller.

## 2026-12-16: the Map page with keys and controller

Only dragging worked there. The user asked for the rest and chose mock B ("L2 / R2 zoom"). Rules: `DESIGN-CONTROLS.md`, "Map page".

**Found in the game** (`Bio4_CTTask_StatusMap`):

- The task: +0x8 `GM_CtrlMain`, +0x10 what it does (0 coming, 1 in use, 2 to another page, 3 closing, 4 help, 5 help closing), +0x24 the
  zoom slider, +0x30 to +0x3c the red triangles. The slider: +0x9c / +0xa0 its largest and smallest value (smallest = closest), +0xa8 the
  value, +0xb0 the touch on its knob.
- The map's zoom and place are floats in `GM_CtrlMain` +0x10: +0xc, +0x10 (x), +0x18 (y). `Set_MapScrX` / `Y` add to the place and keep to
  the stage's limits, at any zoom. The window shows 15.2 times the zoom's value from side to side (measured).
- `Bio4_DispCtrl` +0x30 is the opacity of the black over the screen; the help's dark sheet is `Grp_WinHelpMap`, +0x4c.

**Built:** `map.rs` (new). input.rs tells it each pass what is held; at the start of each of the page's steps (`_Frame_GMCtrl`) it calls
`Set_MapScrX` / `Y`, and for the zoom `LYT_Cmp_Slider::SetVal` and `Set_MapZoom`, as the game's own slider handler does. So the
speed doesn't depend on `--fps`, and the in-between frames come from the camera blending. The labels beside "+" and "-" are
placed when the picture is shown: they slide with the page and darken with its help and the black, in the same frame. + and - go by
what the key prints on the keyboard layout (`window::prints`), with the number pad's.

**Sound** (the user, after the first test): the lists' 0x30 at each notch and each new press that zooms, and held, every third step (0.12 of the range at full
speed). Not while the knob is dragged: the game plays 0x32 for that. Checked by the `PlaySE` calls at `--fps=20` and 60, and by the
effects' level before the mute (0x30 is loaded on this page); not listened to.

`RE4_MAPLOG=1` prints place, limits and zoom at each step that is asked to move.

**Checked by script** (Windows, hidden, muted, copied saves, chapter 4's map):

- Every input above, one by one; half and full tilt and trigger; diagonals. All four limits at the closest, the first and the widest zoom,
  the same in every step at `--fps=20`, 40 and 60. At 60 fps a mark on the map moves 6 pixels in each frame shown.
- Triggers, stick, D-pad, D and - held while the page comes: nothing until pressed again. During the help: nothing.
- Closed with both triggers, the stick, D, A and the wheel busy: no aim and no shot; the next press of the trigger aims.
  The same with a right click, D, - and Space held.
- Page changes while moving and zooming, dragging the map with the mouse and with A, dragging the knob, the help from F1 and the pointer.
- Bar and labels on Deck, Xbox, PS5, Switch and keyboard; with "120 / 120" and 9999999PTAS nothing overlaps (a throwaway build
  put those numbers in).
- Unchanged: the difficulty screen's shoulders, the weapons page and Equip, the scope's zoom, the achievements list.

**Not checked:** the Mac, the Deck, a real controller, a keyboard layout other than this PC's, other stages' maps.

## 2026-12-16: the achievements list's scroll bar

The user approved the mock and asked for the lists' sound with it. Rules and sizes: `DESIGN-ACHIEVEMENTS-UI.md`, 2 and 6.

- `achievements_ui.rs`: `Place::hold_bar` (thumb or track), `scroll_bar`. A press on the bar is marked when it begins (`Press::on_bar`,
  input.rs), so it doesn't drag the rows the other way or close the list, wherever it ends; while it is held nothing else moves the list.
- **Sound:** `move_sound`, at most one a game step: at 60 fps a fast drag could have played more.
- The name over the main menu's round button is gone (the user: no other button has one).

**Checked by script** (Windows, hidden, muted, copied saves, `--fps=20` and 60), with the `PlaySE` calls: D-pad, stick and W held, pages, wheel,
the thumb by mouse and by finger, the track, the rows by finger: one sound a change, none at the ends. Closing with Esc, B, right
click, a click and a tap outside, and Esc while dragging. A drag let go outside the panel leaves the list open.

**Not checked:** a real mouse or touchscreen (the script moves 20 times a second, so how smoothly the thumb follows at 60 fps wasn't seen), the
Mac, the Deck. The controller's pointer can't press the bar: A does nothing on this list.

## 2026-12-16: RecompLauncher on every system, and achievements reported to it

The launcher said the release's `recomplauncher.json` was for Windows only (the `.dmg` and `.AppImage` of 1.1.0 have none),
the page has no Easy Setup tag, and it shows no achievements.

**Setup and start**

- **One `recomplauncher.json` for every package** (`package.py` `write_manifest` fills in the version): `start` and `prepare`
  name `re4-run.exe` / `re4-prepare.exe`, `RE4 Mobile Edition.app` and the AppImage; the launcher runs the one for its system.
  It is at the AppImage's root and beside the app in the new `Rust.Recomp.RE4-v<ver>-macos-arm64.zip`, which
  `package-unix.sh` makes with the `.dmg` (upload all three). The launcher unpacks the AppImage and runs its `AppRun`.
- **`launcher.sh`** is what it runs on macOS and Linux. `--out=` in the arguments: the setup step, straight to `re4-prepare` (with
  the bundled Zig on Linux, its cache in the launcher's temp folder). A folder as the first argument: straight to `re4-run`.
  Output and exit code are those programs' own; no dialogs, no `options.txt`. No arguments: as before, and if the launcher
  started it (Easy Setup skipped) in `RECOMPLAUNCHER_DATA` and `{install}/game`. A Mac without Apple's Command Line Tools ends with
  a line that says what to run.
- **`done`** was `rc_game.dll`, a Windows name: now `setup.version`, written last, with `game.ipa` and the images' marker. Every
  install since 1.0.0 has them.
- **`re4-prepare`'s stamps** no longer change with each release. `BUILD` is the release that last changed what the setup makes
  (1.1.0): a 1.1.0 install says "Already built" after an update instead of compiling again. The test
  `build_follows_its_sources` fails when re4-analyze, the runtime's C or `textures.txt` changes: then set `BUILD` to the new
  version. `re4-prepare --build-id` prints it (the packages' `VERSION`).
- **`system`**, measured: glibc 2.39 (`re4-run` and `re4-prepare` need that symbol version; the packages are built on Ubuntu
  24.04), macOS 11 (the programs' minimum; run only on 15.4).

**Achievements:** `launcher.rs`, see `ACHIEVEMENTS.md` "RecompLauncher".

**How it was checked:** a stand-in for the launcher, written from its guide: its environment variables, `prepare`, `start`, and
the other end of the channel. Packages built from this tree, fresh folder, copied save, hidden and muted.

**Results** (2026-12-16 and 17):

- **Windows:** a fresh setup from the zip in 5 minutes, then start; a wrong file refused (`wrong-input`); a 1.1.0 install
  rebuilt in 27 seconds or "Already built"; a run with no launcher, one with a launcher that never reads and one that comes
  late: the game doesn't slow down. Channel: `hello`, `save_loaded`, an `earlier` event for an achievement already unlocked,
  a live event at the save that unlocks one (frame 844), and the same after the launcher dropped the connection and came back.
- **Mac** (15.4, Apple Silicon): a fresh setup from the new zip in 24 minutes, start, a live unlock, and the app updated over it.
- **Steam Deck** (Desktop Mode): a fresh setup from the AppImage, unpacked as the launcher does, in about 45 minutes (the
  images take most of it), start, a live unlock, and a dropped connection found again. The game needs the session's display
  variables: a test over SSH must pass them (the launcher, started from the desktop, has them).
- Unit tests: 81 in re4-run, 1 in re4-prepare.

**Not checked:** the real launcher on any system, and the site's list.

**Two notices (the user, 2026-12-17: "Fix the double pop ups"):** while the launcher has said `quiet` on the current
connection (`launcher::quiet()`, reset when it drops), `achievement_notice` takes the unlocks out of the notice
(`Notice::hand_over`, test notices stay) and writes them down as shown. Checked at each pass, so ones found at start, which
wait for the main menu, go too, and a launcher that never answers hides nothing. Stand-in launcher (`rl.py`, new
`--quiet=no`), Windows, hidden: live unlock with `quiet` -> event sent, no notice, `notified` written, and a run after it
without launcher shows nothing; one missed last time with `quiet` -> hidden and written down; the same with no launcher,
a launcher that never answers, and one without `quiet` -> our notice at the main menu (frame 305); `RE4_ACH_TEST` still shows
under `quiet`. Not checked live: a dropped connection (the reset runs at each connection's end, seen in the log; the unit
test for it is Unix only). Mac and Deck: same code, not run.

## 2026-12-18: the options pages with keys, controller and mouse

They only had an OK button to leave, and sliders that only a finger or the mouse could drag. The user approved the mock and the
rules (`DESIGN-CONTROLS.md`, "Options pages").

**Found in the game**

- **Which page:** the layouts have no names; the Draw call returns to 0x511e0 (Sound), 0xd558 (Controls), 0xc1d8 (Control settings),
  0xc740 (Other settings), 0x45010 (Language), 0x5f430 and 0x5f454 (Test). The difficulty screen's OK isn't one of them.
- **Slider** (`LYT_Cmp_Slider`): +0x90 knob, +0x94 bar, +0x98 its touch area, +0x9c / +0xa0 largest and smallest value, +0xa8 value,
  +0xb0 the touch that holds it. Let go outside the touch area, it puts the old value back. **+0xb0 is never set before the first
  touch**: until then it is whatever was in memory, so "not 0" doesn't mean held (`options.rs` `held` compares it with the fingers).
- **A change** is `SetVal` (0x37728) and the page's own handler with (task, slider, 2). Sound's OK saves the copies its handlers keep.
- A page's `Frame` hands out the touches after the hook at its start, and `SetVal` moves the knob's touch area at once. So a press on
  the track only sets the value first; the same press then lands on the knob and the game drags it on.
- Sound can still be used while it fades out after OK.
- `save6.dat`: 0x54 icon layout, 0x55 BGM, 0x56 SFX, 0x6c transparency and 0x6e shake (16 bits), 0x70 inverted, 0x72 firearm, 0x73 knife.

**Built**

- `options.rs` (new): the pages, their rows, the 5 % steps, the held repeat, and the changes at the start of the page's step.
- `lyt.rs` reads the page as it is drawn and names its root. `input.rs`: `page_input` (box, directions, wheel), `slider_touch`
  (track, release), Back as OK, the pause menu's Options starting on Sound. Presses on these pages wait their turn, as on the
  difficulty screen. OK spends a left / right that is held, or it would go on changing the value after the save.
- `actions.rs`: "Adjust", "Change", and the D-pad with left and right lit.

`RE4_OPTLOG=1` prints each slider change with its sound.

**"Get more" removed** (user: it crashed the game). Main menu > Options > Get more (`BtnWebTo`, `OnWebTo` 0x55c90) goes to task 3,
`Bio4_CTTask_Cloudia`: Capcom's app store page. It stops for good at `CACurrentMediaTime` (called from 0x10b658), an iOS function the
port doesn't have. Nothing else in the game goes to task 3. `lyt.rs` `title_options` hides the button, switches it off and puts
Language, with its touch areas, in its place before each draw (Draw return address 0x55b28; the page's animation moves them back).

**Two more fixes** (for 1.2.1)

- **Map zoom:** `map.rs` tested the slider's +0xb0 with "not 0" too, so leftover memory could block zooming by keys, wheel and
  controller. Both pages now use `touch::held_by` (a finger that is down).
- **"Version" in the "?" window** (main menu's and pause menu's Options) showed three boxes and a 0. `GetVersionStr` (0x5d810) asks for
  the app's `CFBundleVersion` with `cStringUsingEncoding:` as UTF-16 (0x94000100), and the port gave UTF-8: "1.04.10" read two bytes
  at a time. `objc.rs` `c_string` now gives the encoding asked for. The only other function that asks for UTF-16 text this way,
  `NSStringToUTF16` (0x642e4), gets it right too. The font and textures were fine.

- **Trackpad swipes** (found by the Mac test): `window.rs` made a whole notch of every wheel event, however small. SDL sends a tenth
  of a notch for each point of a Mac trackpad's swipe, many times a second and on after the fingers leave; a mouse always sends whole
  ones. `wheel.rs` adds the parts up and sends whole notches; a part is dropped after 0.3 s or when the direction changes. Arrows take
  one step for each notch of a mouse, one for a whole swipe. Scripted `Wheel:n` goes through SDL's queue now and takes parts (`0.3`).

Checked: the window in English, Spanish and French, and in a mission; Options in the same languages; the map's zoom by keys, wheel,
triggers and knob.

**Checked** (Windows, hidden runs on copies of a save): every page with the keyboard and a Steam Deck controller, the bar with PS5,
Switch and Xbox labels, steps, hold, ends, wheel, track press, drag, release outside, right click, touch, 60 fps, the pause menu in a
mission, and the saved bytes; Options without "Get more" (keys, mouse, touch, Deck labels).
Difficulty screen, map, achievements and weapons list still work.

**Tested on all three systems** (Windows, Mac, Steam Deck; 2026-12-18, pictures in `out/full-test/2026-12-18`): the options pages and the
fixes pass; the swipe was the one fault found. Not tested: the Deck's right trackpad as a pointer on these pages.

## 2026-12-18: the Steam Deck's right trackpad clicks in menus

The user's playtest of 1.2.1 on the Deck (Desktop Mode): the right trackpad moved the pointer, but couldn't click a slider's knob.

**Cause:** the press reached nothing, in every menu. SDL reports it as a controller button (`Misc2`, window.rs's `Misc1`: the log has a row
of "controller Misc1 down") that no menu used. Steam's left click for the same press is dropped as a copy of a controller button
(`steam_kbm.rs`). The moves always pass, so the pointer moved. A does nothing on a slider by design.

**Now, in menus only**

- `Input::PadClick` is the press. input.rs `pad_click` holds a click at the pointer, the way the left mouse button does: buttons, a
  slider's knob and track, the map, "+" and "-", lists, the achievements' scroll bar. The prompts stay the controller's. Nothing happens
  while the pointer is hidden (a new screen, until it is moved), and a click never starts in gameplay.
- **A on a slider** takes the knob the same way, if the pointer put the box there (`by_pointer`). After a direction, or with the pointer
  hidden, A still does nothing there. On the Map page A also clicks when the trackpad moved the pointer (before: only the right stick).
- **One press, one click:** Steam's left click is dropped while a finger is on the right trackpad, or was within the last 0.25 s,
  also when the Valve keyboard / mouse devices have sent something before (`on_right_pad`).
- **Gaming Mode** (Steam's pad, 28de:11ff; SDL sees no trackpads). Steam's layout files on the Deck (`controller_base/templates`): all
  four gamepad layouts send the trackpad's press as **R3**, none as a mouse button; the desktop layout sends a left click. So R3 is the click there
  (pressing the right stick itself too: the two can't be told apart). If a layout does send a left click, it is the click too, and the
  prompts stay.
- **Tests:** `RE4_PLUG_STEAM=N` plugs in Steam's pad; `TrackpadPress` (R3 on Steam's pad), `SteamPoint:x,y>x2,y2` (Steam's mouse at a
  landscape point) and `SteamClick` (its left button). With one of the two pads plugged in, the Steam filter also works on Windows.

**Checked by script** (hidden, muted, copied save). Windows: knob drag, track click and OK with Steam's copy early, late and after the
release; A on a slider (pointer by trackpad and right stick, hidden pointer, after the D-pad); Steam's pad with R3, with a left click, with
both; achievements button and scroll bar; "Quit game?"; the map dragged by trackpad and by A, "+" held, "-" once; a weapon's menu; the plain mouse.
Aiming, walking and the knife held, with and without presses: the same aim log, no shot, no slash. On the Deck (AppImage): the sliders,
A, Steam's pad and the map, the same pictures.

**Not checked:** real fingers, and Gaming Mode on the Deck.

## 2026-12-18: the Steam Deck's controls picture names the right trackpad

The F1 / View picture for the Deck has a new row, "Aim (hold L2)", for the right trackpad (the user chose the mock's variant A, aim only).

- **Drawing** (`tools/controls-art`): `d3.py` `pad_lit` draws the right trackpad with the used controls' rim, `deck_picture` has the new row
  under the drawing and the right stick's row above it, its line going through the top strip like View's. The new glyph, the
  stick's rings as rounded squares, is `grp.py` `pad_prompt` (kind `pad`).
- **`controls_art.rs`** is regenerated: only `DECK` changed. The Xbox, PS5, Switch and keyboard pictures, the icons and the other glyphs are
  byte for byte the same.
- **The font** `conv.py` needs is kept in `build/kept-controls-font` (gitignored): see `tools/controls-art/README.md`.

**Checked by script** (hidden, muted, copied save, Windows with `RE4_DEVICE=deck`, in a mission): the picture at 960 x 640 and 1280 x 800
against the mock, the crossfade to the keyboard picture, and the Xbox, PS5 and Switch pictures. **Not checked:** on the Deck itself.

## 2026-12-18: no window, no silent exit

Without a display (the Deck over ssh), the game went on for about 10 seconds drawing nothing and ended with exit code 0: the failed `Gfx::new`
only went into the UI log, and the game carried on without its EAGLContext.

**Now** (`no_window.rs`) the run stops at once when it can't draw, with **exit code 4**:

- **No display:** SDL's video doesn't start.
- **No window:** SDL's error isn't about OpenGL.
- **No OpenGL 2.1:** SDL's window error names OpenGL, GLX, EGL or a pixel format, there is no context, or the driver's version is too old.
  Windows without a driver gives its own OpenGL 1.1 and no error, so the version string is checked too, and that the framebuffer functions are there.

The reason goes to stderr, with SDL's or the driver's own words on a last "Details:" line; `end of run: the game can't draw (...)` goes to
stdout. Lines for RecompLauncher still go out first. The game hasn't written a save by then.

- **Message box** (SDL's, made after SDL has closed the window): only when a person started the game. Not with `RE4_HIDDEN=1`, `--frames`,
  `--screenshot`, `--watchdog`, `--key`, `--tap` or `--hold`, and not under RecompLauncher (`RECOMPLAUNCHER=1`), which shows the manifest's text for code 4.
- **No window needed, so not affected:** `--extract-textures`, `--prepare-textures` (re4-prepare's step), the unit tests.
- **The Mac app and the AppImage** pass the code on: `launcher.sh` runs the game with `exec`.

| re4-run's exit code | Meaning |
|---|---|
| 0 | the game was quit, or the run reached its `--frames` |
| 1 | the game's files are missing or don't fit, `--import-save` or `--prepare-textures` failed |
| 2 | `--watchdog` stopped it |
| 4 | it can't open a window or has no OpenGL 2.1 |

3 is left out: the C runtime's `abort` gives it on Windows. 0, 1 and 4 are in `recomplauncher.json` ("exit_codes"); a unit test checks 4.

**Tests:** `RE4_FAIL_WINDOW=video`, `window`, `gl` (no context) or `gl1` (a driver with OpenGL 1.1) makes each one happen; SDL's own
`SDL_VIDEO_DRIVER=bogus` gives a real "no display" and `dummy` a real "no OpenGL".

**Checked by script** (hidden, muted, copied saves). Windows: every failure gives 4 at once, the save folder stays the same, the launcher stand-in gets its
lines and shows the manifest's text, the textures steps work without a window, a normal run gives 0; the box, for no display and no OpenGL. Mac
(.app) and Deck (AppImage): every failure, also started as RecompLauncher does, and the Deck over ssh without a display.

**Not checked:** the box on the Mac and on Linux, and a computer that really has no OpenGL 2.1.

## 2026-12-19: movies on macOS

The Mac plays the four movies now, with the system's own decoders, from the file in memory. Nothing is bundled, no crate
is new, and nothing is written to disk.

- **`movie.rs`** keeps what every system shares: the timing (`Movie`), NV12 to RGB, and the `Video` trait a decoder fills in
  (`size`, `next_time`, `end`, `take`, `read_next`, `to_rgb`, `failed`). `decode` picks the system's one.
- **`movie_mac.rs`** (plain C functions, macOS 10.10 or later; the app asks for 11): VideoToolbox gives video-range NV12, one
  frame at a time, the callback done before the call returns. AudioToolbox (`AudioFileOpenWithCallbacks`, `ExtAudioFile`)
  gives the whole sound as 16-bit PCM. Each call has its own autorelease pool: the run loop has none.
- **`mp4.rs`**: VideoToolbox reads no files, so this finds the frames in the MP4. Every offset and count is checked.
- **Colors:** the files don't name a matrix. BT.601, video range, nearest chroma is what Windows shows.
- **Start:** the picture starts when the movie's sound is heard (after decoding it, and after the sound already queued);
  on Windows too since the next section.
- **Damaged files:** a file that can't be opened is skipped at once; on macOS a frame that can't be decoded ends the movie
  there ("can't play on" in the log). The game gets its finish notification either way.
- **Tests:** `RE4_MOVIE_SYNC=1` prints, for each movie frame shown, the time, the frame's own time and how far its sound is.
  `RE4_MOVIE=../Documents/x.m4v` plays a file of the home folder. `movie_dump` (an ignored unit test, see `movie.rs`)
  writes a movie's frames and sound, to compare two systems' decoders.

## 2026-12-19: a movie's picture follows its sound

- **Was:** the picture ran on the computer's clock. Windows started that clock before decoding the sound (200 ms behind for
  the whole movie), and on every system a moment in which the game stood still left the sound behind for good: the output
  queue holds 70-140 ms, and what doesn't play in time isn't skipped. Stalls of 1.4 s and 0.6 s: 2.0 s behind on Windows,
  and the movie ended before its sound.
- **Now:** `Clock` in `movie.rs`, the same on every system. While there is a sound, the picture is where the sound that is
  heard is (`audio::movie_heard`): less than 0.1 s off, it gets there little by little (what is heard moves on in steps,
  the picture mustn't); further off, at once, or it waits. It never goes back. Without a sound, after it, or without
  a sound device, the computer's clock counts. A sound that stands still for 0.5 s (a stuck device) isn't waited for: its
  place is moved along, so that it is in step when the device goes on.
- **Measured** (sound behind the picture, opening movie and ending; stalls of 1.4 s at 5 s and 0.6 s at 12 s):

  | | usual | furthest | after a stall |
  |---|---|---|---|
  | Windows before | 204 ms | 210 ms | 1.5 s, then 2.0 s, for good |
  | Windows | -3 to -7 ms | -70 ms (one frame) | in step with the first picture |
  | macOS | -11 to -13 ms | -37 ms | in step with the first picture |
  | Steam Deck | -1 to -3 ms | 69 ms (once, back under 35 ms in 0.2 s) | in step with the first picture |

- **Tests:** `RE4_MOVIE_STALL=5:1.4,12:0.6` makes the game stand still for 1.4 s at 5 s into a movie and 0.6 s at 12 s;
  with `RE4_MOVIE_SYNC=1` the lines after it show how far the sound is. `SDL_AUDIO_DRIVER=none` runs without a sound device.
  Unit tests (`clock_...` in `movie.rs`) play a sound through a queue as the game's: stalls, no sound, a sound shorter than
  the picture, a stuck device.

## 2026-12-19: movies on Linux and the Steam Deck

Linux plays the four movies through the system's `ffmpeg` program (`movie_linux.rs`). Nothing is bundled, linked or loaded
into the game, and the AppImage needs nothing new to start.

- **The program, not its libraries:** the libraries' structs change with each major version, and a crash on a damaged file
  would take the game with it. A crash in the program only ends the movie. SteamOS has it (8.1.2), in `/usr/bin`.
- **FFmpeg versions:** only 8.1.2 was tried. No option is used that older ones lack: not `-fps_mode` (5.1 and later; `-vsync`
  before), as each frame comes out once without it (the same bytes for all four movies). Where the AppImage starts (glibc 2.39:
  Ubuntu 24.04 and later) FFmpeg is 6.1 or later; an older one, such as Ubuntu 22.04's 4.4, only meets a build from source.
- **How:** two `ffmpeg`s at once, one for the pictures (YUV4MPEG2), one for the sound (WAV), each through a pipe. The file
  is their standard input, a memfd (in memory, and it can be seeked), so `-nostdin` matters: without it `ffmpeg` takes the
  file for key presses. Times come from `mp4.rs`, colors are macOS's (`nv12_to_rgb`).
- **The AppImage and Steam** set `LD_LIBRARY_PATH` and `LD_PRELOAD` for the game: `ffmpeg` is started without them.
- **No `ffmpeg` in `PATH`**, or one without H.264: the movie is skipped with one line in the log that says so.
- **Damaged files:** `mp4.rs` refuses most at once; a damaged frame ends the movie there (`-err_detect explode -xerror`);
  an `ffmpeg` that says nothing for 10 s is stopped.
- **Checked on the Deck** against Windows: all four movies, the same number of frames and the same times, every 10th picture
  within 1 level, the sound the same length and within 1 in every sample. `movie_dump` made both. Skipped by Enter, Esc, Space,
  A, Start, a click, a touch, the trackpad's press and Steam's. 300 files with random damage: no hang (0.2 s at most), no
  crash. 15 plays in one game: no more memory or open files. The movie takes 9 % of one core in the game, 4 % in `ffmpeg`.
- **AppImage:** from a finished setup and from a fresh one (27 minutes on the Deck); without `ffmpeg` in `PATH` the game goes on.
- **Trackpad press in a hidden run:** `RE4_PLUG_DECK=1`, `SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS=1`, and no `--controller=9`.

## 2026-12-19: the Deck's trackpads in Gaming Mode

The user's playtest of 1.3.0 in Gaming Mode: the right trackpad didn't aim, and a tap on the left one dodges ("neat").

- **Cause.** Steam's default layout ("Gamepad") makes the right trackpad the **right stick**: no mouse moves arrive, and the port only
  aimed by those. And SDL gives Steam's pad the ids of the real controller (28de:1205, from `SteamVirtualGamepadInfo`), so the check
  for 28de:11ff never matched. `RE4_PLUG_STEAM` used 11ff, which hid it.
- **Steam's pad** (window.rs `is_steams`): Valve's, no trackpads, and Steam's handle (`SDL_GetGamepadSteamHandle`) or product 11ff.
- **The finger** (`steam_finger.rs`): read from the controller's own reports, `/dev/hidrawN`, read only. Steam has it open too and both get
  every report. The moves take the same way as in Desktop Mode (`aim::swipe`, 60 degrees a pad). A stick gives the finger's place, not
  its way, so aiming by Steam's stick can only be a speed: that is left for when the reports can't be read (not in the scope).
- **Nothing twice.** Steam's right stick doesn't zoom the scope while the finger moves it (the reports have the real stick apart).
  If Steam's layout makes a mouse of the trackpad, the mouse aims and the finger doesn't; the first moves wait 0.1 s to tell.
  Menus are as before: Steam's stick moves the pointer, R3 clicks.
- **Steam's menus.** The finger is ignored from the Steam or "..." button until Steam's pad does something again, and when Steam's
  stick doesn't follow the finger.
- **Left trackpad, Desktop Mode** (`trackpad.rs` `Tap`): down and up within 0.25 s, less than 0.12 of the pad moved, off the centre, clear
  of the corners, no thumb on the left stick: one press of the D-pad that way, in gameplay only. In Gaming Mode SDL reports no
  trackpads and Steam's D-pad does it, so never both.
- **Controls picture** (mock variant A, the user): "Aiming - Dodge" at the left trackpad. Only `DECK` in `controls_art.rs` changed.
- **Tests:** `RE4_PLUG_STEAM=N` is now as in Gaming Mode (1205, no trackpads); `Trackpad:` moves a finger behind it (a 64-byte report and Steam's
  stick; `RE4_PLUG_LAYOUT=mouse`: no stick). New: `RightStick:x,y`, `SteamMenu`, `LeftTrackpad:`. `RE4_DECK_HID=0` / `=1`: never read the
  reports / also in a hidden run. To get Steam's real pad in a hidden run over ssh, set what Steam sets:
  `SteamVirtualGamepadInfo=~/.local/share/Steam/config/virtualgamepadinfo.txt SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD=1`, and
  `SDL_JOYSTICK_HIDAPI=0` (else SDL opens the real controller and writes to it).

**Checked by script** (hidden, muted, copied save, Beginner):

- Behind Steam's pad, half the pad turns 30.00 degrees with gun and knife, a fifth of it up 12.00, the same in the AppImage on the Deck.
  Not aiming: nothing. Steam's menu open: 0.00, and after it a swipe near the centre turns again. Mouse layout: only the mouse's 8.00.
- Scope: 12.00 degrees at the first zoom step, 6.40 at the second, with the finger at the top edge and no zoom from it; the real stick zooms.
- Reports not readable: full tilt for a second turns 114 degrees, a finger near the centre nothing.
- Desktop Mode: taps left, right, up give the D-pad's bits and the same aim and camera as the D-pad in 1.3.0; a resting thumb, a slide and
  a tap in the centre nothing.
- As an Xbox controller and with the mouse, against 1.3.0: aim, camera and scope equal in all 575 steps, the same presses, the right stick zooms.
- On the Deck in Gaming Mode, over ssh: Steam's real pad is recognised and the controller's reports open (hidraw4), with Steam running.
- The picture at 960 x 640 and 1280 x 800 as the mock; the Xbox and keyboard pictures as before.

**By hand (the user, in Gaming Mode, started from Steam):** all OK: gun, knife and scope by the right trackpad, the real stick's zoom, Steam's menu, the left trackpad's dodge,
pointer and click in menus, the controls picture. The log: 1256 finger moves, Steam's button seen twice and the aim back after it.

In Desktop Mode (the user, the same day): the left trackpad's taps, a resting and a sliding thumb, and the right trackpad's aim: all OK.

**Not checked:** the "Gamepad with Mouse Trackpad" layout on the Deck, after the Deck slept.

## 2026-12-20: the main menu's logo made from the title's

"Mobile edition" in the menu's small logo was unreadable: the logo is tiny in the game's sheet, and Real-ESRGAN made up its
letters. The user's idea: shrink the title's big one (mock approved 2026-12-19).

- **Where.** Both sheets are 2048 x 2048 upscaled. The small logo with the art behind it is a piece of the menu's sheet at (0,1285), 489 x 332, drawn
  over the same art at (8,5). Title and menu hold the same art in the same place, the menu's darker.
- **How** (`logo.rs`). A curve per colour brings the menu's art to the title's brightness; where the title still differs there is logo. That, the
  dark ink inside it and the place of the old logo give the shape. It is shrunk (0.26; biohazard 0.28) onto the sheet's own logo-free art.
- **Four pairs** by hash: Resident Evil 4, biohazard 4 and the Lite edition of both, each with its own placement numbers.
- **When.** At run time from the player's own `textures/load`, once a run, on its own thread, started when the game uploads the title's sheet. Kept in
  memory, no file written, so nothing changes for setup ("Already built" stays). 0.4 to 0.5 s here; the title's sheet
  comes first and the new logo is ready when the menu's is uploaded. If it isn't, it goes into the texture later (`textures::late_logo`).
- **The old logo stays** when a file is missing or damaged, has another size, the art doesn't fit the curve (more than 14 levels off; real 3.5 to
  7.9) or the shrunk logo isn't like the small one (correlation under 0.75; real 0.89, another edition's title 0.53). The log says which.
- **Not changed:** `--textures=original`, and the port's own enlargement without Real-ESRGAN.
- **Tests:** `RE4_LOGO_LATE=N` finishes it N ms later; `logo_preview` (ignored test) writes all four from a `textures/load` folder.

**Checked** (hidden, muted, Windows): all four against the mock's pictures (average difference 0.06 to 0.4 of 255); the main menu at 20 and 60 fps; made 6 s late;
a cut-short title file, another edition's title in its place, no upscaled files, `--textures=original`; no file in the game folder changed.

**Not checked:** biohazard and Lite in the running game (the game can't be switched to them), macOS and the Steam Deck, sheets upscaled by another
graphics card.

## 2026-12-20: the order of the button hints

Rule 5 of `DESIGN-CONTROLS.md`, variant A of the mock (the user, 2026-12-19): the same hints, sorted.

- **Order** (`actions.rs` `Act::place`): Move, Page / Mode / Difficulty, Adjust / Change, Select / Next, OK, Use, Combine, Help, then Back / Skip /
  Quit. `shown` sorts every bar, so a new action only needs its place. Widths are as before. Move stays on the map and the achievements list only.
- **The strip with the case, count and money** (`lyt.rs` `clear_board`) only ever moved right: after an item menu closed, it stayed where
  the longer bar had pushed it. Now the port remembers how far it moved each part and measures from the game's own places, so it goes back.
- **No jumping:** it goes back only when the bar has something to choose, set or move (`actions::whole`). While an item menu opens or a page
  slides, the bar has just Help, Back or Page for a few frames, and the strip waits.
- **No Equip or Discard shortcuts** (the user, after playing it, 2026-12-20): their keys (1 / 3, RT / LB) and hints are gone (`input.rs`
  `ITEM_ACTS`, `Act::Equip` / `Act::Discard` removed). A weapon's menu shows Select, Help, Back; an herb's Select, Use, Combine, Help, Back.
  The popup's buttons are unchanged and are pressed with Enter / A, the mouse or a tap.

**Checked** (hidden, muted, Beginner): main menu, difficulty, chapter list, chapter, shop, cutscene, inventory, item menu open and closed, map, with keyboard, Xbox, PS5
and Deck prompts (keyboard and Xbox against 1.3.1 too); Options and the achievements list with keyboard and Xbox; the strip's place in every frame.

**Not checked:** a Switch controller's bar (same code as the others), a weapon's item menu.

## 2026-12-20: Recomp settings

The port's own settings page in the game's Options, from the main menu and the pause menu (backlog item 14, design and reasons in
`DESIGN-SETTINGS.md`, mocks approved by the user 2026-12-19).

- **`settings.rs`**: the six values, where each came from, and `settings.json` in the save folder (`--home`), beside `Documents`. A start option wins and is
  never written to the file. Only values that aren't the default are written, a second after the last change, on closing the page and at the end; to a
  second file, then renamed. A damaged file counts as empty, an unknown value as the default, and what another version wrote stays.
- **New start options:** `--fullscreen`, `--scale=auto`, `--fps=60`, `--laser=red`, `--textures=upscaled`: each default can be asked for, so a
  launcher choice can win over the page.
- **At once:** full screen, frame rate, laser color, volume. **After a restart:** graphics (images already loaded would stay) and sharpness (the picture's
  buffers are made once).
  - **Frame rate:** `interp::setup` can run again between steps. At 20 fps the blending is off and its state dropped, or the picture would be a step late.
  - **Laser:** the recolored copies of the dot's sheet are deleted on a change (`laser.rs` `choose`).
  - **Full screen:** `window.rs` `full` is the state for the page, Alt+Enter and the Mac's green button; `note_full_screen` saves each change.
- **The entry** (`lyt.rs` `draw`, `draw_entry`): the game has no fifth button, so one of its own is drawn twice. The port runs the game's Draw
  (0x2f184) itself, then Draw once more on one button, moved, with its strings' text pointer (+0x94, 2-byte characters) swapped for "Recomp settings", and puts
  everything back. Main menu: the hidden "Get more" button lends its looks, the place is y 237. Pause menu (`StatusOption::Render`, return address 0x53e88):
  the buttons are 45 apart instead of 54, with their touch areas. Only the areas' height is set: the page slides in from the left, but its touch areas
  are at the final place from the start. Moved to where the picture was at the first step, they stayed off screen, and no button but the entry took a press.
- **The entry goes with the menu's own buttons** (the Deck tester, 2026-12-20: the main menu's "?" window had it drawn on top, at the bottom). The extra Draw comes
  after the whole tree, so it is over anything the game puts in that tree. It is drawn and pressable only while its neighbour is shown and on: Language in the main
  menu (the "?" window hides the buttons), the first wide button in the pause menu. The pause menu's "?" window (`Sub_WinHelp2`) leaves the buttons shown and only
  turns their group off, as it does while the page slides in, so a shown help window (`Sub_WinHelp2`, `WinHelp`) hides the entry too. Presses were already refused
  there (the button list counts the group); only the picture was wrong.
- **The page** (`settings_ui.rs`, `input.rs` `Over::Settings`): one of the port's windows, as the achievements list. It is the first one that lives over the pause menu, so it
  closes when the entry's screen goes, not the main menu. The bottom strip's case, count and money fade out under it (`hide_strip`).
- **Steam's Gaming Mode** (`actions::gaming_mode`): `XDG_CURRENT_DESKTOP` has `gamescope`. Full screen is dimmed, and a window chosen in Desktop Mode doesn't count.
- **RecompLauncher keeps a choice by its place in the list** (its public source, `picks`: setting id to index). So "As set in the game" took the place of the
  default, which passed nothing too; the others stay where they were, and each default, passed openly, is at the end. **Never insert or reorder choices.** A volume slider
  once moved always passes its value.
- **`launcher.sh`** no longer makes an `options.txt`. An existing one is read as before, its options between `--options-txt` and `--options-txt-end`, so the page can
  say "Set in options.txt".
- **Tests:** scripted and `RE4_HIDDEN=1` runs don't read or write `settings.json`; `RE4_SETTINGS=1` makes them. `RE4_GAMING_MODE=1`: as in Gaming Mode.

**Checked** (hidden, muted, Windows, each run on a fresh copy of a save folder): every row by keyboard, mouse and Xbox from the main menu; the page from the pause menu by
keyboard, mouse and Xbox; touch; the controller's pointer; focus lost and a controller unplugged with the page open; values kept after a restart; Reset; the same values
set by the command line, `options.txt` and the launcher stand-in, with the saved ones untouched; all rows set outside; a damaged file; a file that can't be
written; Gaming Mode by its switch; Deck, PS5 and Switch prompts; every other button of the pause menu's Options; the "?" window in both menus (no entry, clicks / Enter / A / a tap where it was do nothing, back after Back), the
Retry and Retire questions and the Sound and Controls pages (no entry); the achievements list and the quit question. In a mission: 60 > 20 > 40
> 60 fps gives 2, 0, 1 and 2 in-between pictures a step, at full speed; the beam and the dot change color (chapter 5, the dot on an enemy: red, then blue in the same mission). Pictures against the mocks: the same, but for the name and the values shown.
The Mac compiles it and passes the unit tests.

**Not checked:** the page on a real Mac and Steam Deck (Option+Return, the green button, real Gaming Mode, the trackpads), Alt+Enter with real keys (the same code as the
row), the volume by ear, the real RecompLauncher.

## 2026-12-23: playtest of 1.4.0: sound between screens, the wrench, the late entry, the inventory reopening

**Sound stopped between screens.** Everything was mixed by `audio::pump` on the game's thread, 70 to 140 ms ahead, once a pass of the run loop. A screen that loads keeps that thread
busy for longer: decoding upscaled sheets (80 to 545 ms), their upload (15 to 97 ms), an mp3 (64 to 136 ms), and `Acv_Tex.bin` (34 MB), inflated from the .ipa again at every
open (about 100 ms each) because it was over the file cache's 16 MB limit.

- **`audio.rs`**: a `Mixer` that SDL's sound thread asks for samples (`window.rs` `Fill`). Music and movie sound no longer need the game's thread. The effects come from the game's own
  callback, so they stay on it, 70 to 140 ms ahead as before: `pump`, `relief` (any OS call when under 70 ms are left), `keep_fed` (long native work goes to a worker while this
  thread feeds) and `top_up` (before each part of a big texture's upload, now 512 rows at a time).
- **`fs.rs`**: files up to 64 MB stay in the cache (34 MB more memory).
- **Measured** (time without effects, title to gameplay and the inventory twice, without the boot): before 1.0 to 2.1 s, music too; after 0 ms. With the game held to one core that another
  program also uses (85 % of full speed): 1.3 to 1.4 s without `top_up` and the earlier `relief`, 0 to 11 ms with them.
- **`RE4_AUDIOLOG=1`** prints each time the effects ran out; the total is in the end-of-run line. Never measure with many screenshots or beside another run.

**The wrench.** It is the game's: 52 texels in the round icons' sheet (`dd03c4452c8f1094`), upscaled 4x. The upscaler works on the colors; the shape is in the alpha, which was only stretched, so its edges
were 5 to 6 pixels wide. The medal is drawn by the port as shapes. `textures.rs` `crisp_wrench` redraws the edges of that one cell. The sheet's other icons ("?", the trophy) are as before.

**The Recomp settings entry** waited for the main menu's buttons to be enabled, about 10 steps after they are in place. It now needs them shown only, and slides in with them (`lyt.rs`
`options_entry`); it can still be pressed only when they can. Under the pause menu's "?" window it fades as much as the window shows. The medal had the same lag; it is now drawn when the wrench is
(`lyt.rs` `wrench`, `gfx.rs` `present`).

**The inventory opened again during the black.** The player's step runs again about 3 steps before the picture is back, so the press counted as one in gameplay. `player.rs` `menu_ready`: the menu
needs 3 pictures in a row with nothing of the game's fade (`Bio4_DispCtrl` 0x1db0c0: +0x08 what it does, +0x30 how opaque) over them. Earlier presses are dropped. A cover that stays 3 s doesn't count, so the
menu can't be locked. The same for the controls picture. A second press while the menu opens no longer waits for the menu to close. The pause on lost focus isn't held back.

**Not checked:** by ear; Mac, Linux and Steam Deck; a door between areas inside a mission; death.

## 2026-12-24: a moved or renamed install didn't start

After the install folder was moved, `re4-run` panicked (exit code 101), and setup said "Already built". `recomp/images.json` names the .ipa and the libraries. Setup makes those
paths relative to `game/` (`re4-prepare`, `relative_images`), but on Windows it compared `canonicalize`'s `\\?\D:\...` with a plain `D:\...`, so nothing ever matched and the full
paths stayed (since 0.1.0; Linux and macOS have no such form).

- **`re4-prepare`** compares both in the plain form, so new installs get relative paths.
- **`re4-run`** (`images.rs`) looks for a full path inside the build folder first, by its last parts (`dylibs/<library>`, `game.ipa`), then where it says. That starts the installs
  of older versions, moved or not, without setup, and a copied install no longer reads the first one's .ipa. A developer build's .ipa is outside `build/` and still found.
- **A missing or unreadable file** (.ipa, library, `images.json`) is named on stderr with "Run the game's setup again", exit code 1.
- **`re4-prepare` without `--ipa` and without a kept `game.ipa`** said "Already built"; now it asks for the .ipa (exit code 1) and takes nothing of the setup away.
- **`BUILD` stays 1.1.0**: the compiled game and the images are the same, so an update still says "Already built". `image.json` keeps its full path: only re4-analyze reads it, during setup.

**Checked** (Windows, hidden and muted, on copies): 1.4.1 on a moved install gives 101; the new `re4-run` on that same install, and a new setup renamed afterwards, give 0. Setup again
on both says "Already built". A missing .ipa, a missing library and a damaged .ipa give 1 with the text. Unit tests in `images.rs` and `re4-prepare`.

**Not checked:** Mac, Linux and the Steam Deck; the real RecompLauncher. The Desktop and Start menu shortcuts made at the first start still point to the old folder after a move
(delete `<home>/shortcut.txt` to make them again).

## 2026-12-24: setup puts back missing files, and makes no shortcuts

From the full test of the moved-install fix (Windows, Mac, Steam Deck).

**"Run the game's setup again" led nowhere.** The Mac app and the AppImage (`launcher.sh`) looked only at the game library, the images and the version, so with `game.ipa` gone they went
straight to the game, which gave the message again. `re4-prepare` said "Already built" with a library or `images.json` gone, on Windows too.

- **`launcher.sh`** (`files_there`): setup also runs when a file the game reads is missing, and asks for the .ipa if that is the one.
- **`re4-prepare`** puts back `game.ipa` (from `--ipa`, after checking it is the supported game) and the libraries without compiling again. Without `images.json` it builds again; the
  upscaled images stay.
- **A wrong copy** given to a finished setup is refused before anything is deleted. Before, the finished game was gone by then.
- **An unreadable file:** `re4-run` now says to delete it first, since setup only puts back what is missing.

**Setup made the Windows shortcuts**, and wrote over the ones there were: its image step is a run of `re4-run`, which makes them on a first start. Runs with `--prepare-textures` or
`--extract-textures` no longer do. The first real start still makes them.

**The AppImage's setup could fail while compiling** (found by the recheck, older than these changes): "zig (deleted): failed to spawn: FileNotFound", about 12 s in, 9 of 19 fresh setups on the
Deck. Zig starts itself again by `/proc/self/exe`, and in the mounted AppImage that path turned into `.../zig/zig (deleted)` for some of its processes. A second setup usually worked.

- **`launcher.sh`** (`zig_outside`) copies Zig (412 MB) into the cache folder that is deleted after setup, and compiles with that one. Only when there is something to compile. With no room for
  it, the one in the AppImage is used, as before.
- **Measured on the Deck:** 12 of 12 setups with the new package, 11 of 11 with a copied Zig by hand, 6 of 6 from the unpacked AppImage. The copy takes 2 to 5 s.

**Checked** (hidden, muted, on copies): `game.ipa`, a library or `images.json` gone, a wrong copy, a junk `game.ipa` deleted as the message says: Windows by `re4-prepare`, Mac (.dmg) and Deck
(AppImage) by starting the game and RecompLauncher's way. Setup's image step makes no shortcuts. Unit tests on all three.

**Not checked:** the picker by hand, the shortcuts of a first real start (that code is as it was), the real RecompLauncher, the released 1.4.1 AppImage in the Zig loop (it packs Zig the same way).

**Known:** a `game.ipa` overwritten in the middle still gives a black screen that never ends. A relative `--out=` leaves Zig's cache (241 MB) in the game folder. With `RE4_HIDDEN=1` and no .ipa
the launcher ends with 0 and says nothing.

## 2026-12-26: the action icon showed at the game's place for a moment

From the user's video (1.4.2): when "Examine" came up, its icon was first at the game's own place (bottom right, orange, no key), then in the centre.

**Cause:** `GM_MisConduct::Draw` 0x9d460 draws the HUD first, then the label, and calls `Set_EveBtn` last, so the button was a step behind the label. The step that starts a prompt drew no icon; its
in-between frames showed the button just switched on, where the game has it (`event_prompt` only runs on step frames). The step after a prompt drew the icon once more, already put back at
the game's place, at 20 fps too. The key was a frame late as well.

- **`main.rs`** (`MIS_DRAW`): on a step, `Set_EveBtn` is also called before the game's function, with the same event. Icon and label now start, change and end in the same picture. The game's own
  call then changes nothing.
- **`lyt.rs`** (`event_prompt`): whenever the button's picture shows, it is in the centre. The label's window is read from `GM_CtrlLayout` (+0x50), so it no longer has to be drawn first.
- **`gfx.rs`** (`present`): the key is drawn with the icon, in the same picture (as the round button with the wrench).

**Checked** (hidden, muted, Beginner; a temporary log of every picture shown, in-between ones too): Basic Training's door at 20, 40 and 60 fps, pressed and left; all 17 actions forced one after the
other, with and without a gap; in play Open, Climb Down, Raise Up and Break Free. Pictures with the icon at the wrong place: 0 to 3 per door run and up to 114 with the forced actions before, 0 after.
E and A still work the door, E still breaks free.

**Not checked:** a finger's tap on the icon, macOS and the Deck (same code).

## 2026-12-27: Customize controls, first part: the buttons' module, Aim mode, saving

The spec: [DESIGN-REMAPPING.md](DESIGN-REMAPPING.md), steps 1, 2, 2b and 3. The page, the prompts and the pictures are the next section.

- **`bindings.rs`** (new): the 26 actions, their two places on the controller and on the keyboard and mouse, the defaults, what a button may be given to, and swaps. `now()` is the set in use,
  `change()` changes and saves it. `Table::put`, `clear`, `reset_row`, `reset`, `check`, `shown` and `rows()` are for the page and the prompts.
- **`input.rs`** reads every action from it: play, menus, the item menu, the map, the achievements list, the message windows. `uikit.rs`: the action key also skips a movie. `window.rs`: the
  mouse's middle and side buttons arrive (`Input::MouseButton`).
- **Aim mode** (`AimButton`, `aim_buttons`, `toggle_check`): Hold or Toggle, for each of the two sets. The gun put away by the game ends a toggled aim: the player is idle after the gun was up.
  Pressing Aim on the other device takes the aim over.
- **Saving:** `"controls"` in `settings.json`, only what isn't the default.
- **Tests:** `RE4_BIND="controller.reload=b;keyboard.reload=G,MouseMiddle;controller.aim_mode=toggle;controller.move=right_stick"`, `RE4_BIND_AT=F:...` the same at frame F (saved, as the
  page will do), scripted `MouseMiddle`, `MouseSide1`, `MouseSide2`. `RE4_SETTINGS=1` to read and write the file in a test run.

**Found on the way (v1.4.3 has it too):**
- The game puts the gun away when the inventory opens, even with the aim held through it. So a toggled aim is off after a pause, and the fault the spec suspected (aim let go in the menu, gun stays
  up) doesn't happen.
- Aim pressed with the knife out does nothing until the first shot: that one switches to the gun, the next one fires.

**Checked** (hidden, muted, copied saves, Beginner), v1.4.3 and this build with the same scripts, 165 unit tests:
- **Nothing changed:** play (moving, aim by mouse and stick, shots, automatic fire, knife, reload, dodges, turn, Ashley, scope and zoom, inventory, map, controls picture) on the keyboard and as an
  Xbox, PS5, Switch and Deck controller; the Deck's trackpads (`RE4_PLUG_DECK`, `RE4_PLUG_STEAM`); a locked door and its message; the item menu; the achievements list. The same presses, states and
  aim angles in every step (1617 in the long script). The camera's place, the laser and a far enemy's place vary, in v1.4.3 against itself too.
- **Toggle** on LT, right mouse, a key and L3: up and down, second press in mid-shot and mid-reload, pause, knife, focus loss, held through a menu, a trigger resting at half; both devices in all
  four mixes; automatic weapon; scope; unplugging; hit by El Gigante (one press raises the gun again); death and Retry; the mode changed while the aim is on.
- **Changed buttons:** all actions in play on a controller and on the keyboard (side and middle mouse button, wheel), sticks swapped, page, help and map zoom; saved, read again, read by v1.4.3.

**Not checked:** a real controller or mouse, macOS, a real Deck, the item menu's Use, a grab, the last grenade, a cutscene that starts while a toggled aim is on, a movie skipped by a changed key.

## 2026-12-27: Customize controls, second part: prompts, the page, the controls pictures

Steps 4 to 7 and 9 of [DESIGN-REMAPPING.md](DESIGN-REMAPPING.md); what differs from the spec is in its section 14.

- **`glyphs.rs`** (new): the picture of any button, key or part of the mouse (`of`), of a pair (`pair`), of an action (`action`). A key's name is the one of the player's keyboard layout
  (`key_name`; `window::printed_on`), the US one if the game's font lacks the letter.
- **`actions.rs`**: a bar's entry asks `Act::mark` for its picture. An action without a button is left off. The interact prompt, "?" and the message windows use the same.
- **`customize.rs`** (new): the page. `Page::input` gets everything pressed in a pass (`Asks`) and says what came of it (`Did`), so the logic has unit tests. `input.rs` has only the glue: `custom_input`,
  and `custom_event`, which takes every event while "Press a button" is on.
- **`settings_ui.rs`**: two buttons side by side, `plate()` for the panel both pages share; they fade over it from one to the other. `quit.rs` asks the reset question.
- **`controls_rows.rs`** (new): the rows and lines of the four controllers' pictures, from the bindings. The generator now writes the drawing, the places of the lines' ends and the rows' glyphs
  apart (`tools/controls-art/README.md`). Unit tests: the default pictures have the fingerprint of v1.4.3's shapes; 20,000 random sets on the four pictures, no words over each other or outside, no
  crossing lines.
- **`controls.rs`**: the actions' words, and the keyboard's list once a key used in play was changed.
- **Test switches:** `RE4_KEYS="W=Z,A=Q"` stands for another keyboard layout. With `RE4_DEVICE` a controller counts as connected on the page.

- **Checked** (hidden, muted, copies of a save; 176 unit tests):
  - **Nothing changed:** 75 screens on keyboard, Xbox, PS5, Switch and Deck (title, menus, options, play, the controls picture, inventory, map, item menu) against v1.4.3: 74 equal in every pixel, one differs
    only in the pulsing "Press any key". Play, door, items and achievements again as in the first part: same inputs, same steps.
  - **Everything empty and the sticks swapped, then reset with one device only:** controller, keyboard, mouse with Esc, touch; each from a mission, the first two from the main menu too.
    This found that nothing led to the page any more when Previous and Next page had no key (see `Table::working`).
  - v1.4.3 saving over the new settings file keeps the player's buttons.
  - Setting a button: held buttons, half pulled triggers, refused ones, cancel by Start / Esc / focus / 5 s, a resting stick; clear, default, swap; reset with No and Yes; no controller; a file that can't be written.
  - Prompts with changed, only-second and no buttons; zoom on the D-pad; the item menu's Use; a movie skipped with a changed key; Toggle with a Deck's and a Steam Controller's trackpads; French letters; the
    longest key names.
- **After a review by reading** (180 unit tests, 184 on Linux in WSL; hidden runs of each point but the side buttons in Steam's copies; play on keyboard and Xbox controller again as in v1.4.3):
  - A key named "Front" in the settings file stopped every start: SDL has a scancode the `sdl3` crate's `Scancode::from_name` doesn't know, and it unwraps. `bindings::key_named` asks SDL and gives none.
  - "Press a button": a thumb on a Deck's stick kept it from getting ready; a stick still tilted afterwards moved the box and the pointer (`stick_spent`).
  - What the controller in use can press is `actions::reaches` (paddles and touchpad from `SDL_GamepadHasButton`, R3 in menus behind Steam's pad). `Table::working` and `Table::prompt` use it.
  - The wheel as Use / Combine took the map's zoom; as Action it did nothing in a window when Help had it too.
  - `toggle_check` tells the game's lowering from the port's own (`lowering`). In every logged run state 3 came from the port's Post; by itself the game goes there only after a reload started standing (state 8).
  - Fire on two mouse buttons: both are kept (`mouse_fire` is a set). Side buttons in Steam's copies (`steam_kbm.rs`, Linux).
  - **Different from v1.4.3 on purpose:** after one of the port's windows was opened with a key, the first left click in play did nothing. A new press now always counts (`blocked`).
- **Pages of the pause menu by mouse or finger** turn with a swipe on the title, as in v1.4.3; a click on its arrows does nothing.
- **Not tested:** real controllers and back buttons pressed by a person. The Mac and the Deck: see the 2026-12-28 section.

### Next

- Customize controls: the last three fixes passed their recheck on the Mac and the Deck (2026-12-28). Left, by hand: an Elite controller's paddles.
- The "?" and the other round icons have the same soft edges the wrench had.
- The selection box and the button hints stay about 2 steps over the next screen when a menu is left.
- A turn of more than about 25 degrees in one step isn't blended at 40 and 60 fps (`interp.rs` takes it for a camera cut).
- RecompLauncher: the list on its site (the user), then one real unlock there, with one notice only. Its guide recommends building on Ubuntu 22.04 (glibc 2.35) and a `.tar.gz` besides the
  AppImage.
- Movies on Linux: other systems than the Steam Deck and other FFmpeg versions: not tried. Gaming Mode: OK (the user, 2026-12-19).

## 2026-12-28: Customize controls: the Mac's delete key, names of keys

- **Backspace on a Mac** (the key that says "delete") clears a place on the Customize page instead of going back: `customize::backspace_clears`, used by `input.rs` `custom_input`. `glyphs::mac_keys()` is macOS, or
  `RE4_MAC_KEYS=1` to see it on another system.
- **"?" on keycaps:** the menu font lacks `[ ] \ ^ _ { | } ~ < >`, the backtick and the accents, and the US name taken instead of a missing letter was one of these too. `marks.rs` (new) draws them as strokes.
  `glyphs::key_name` now names the 51 keys that write something together (`writing_names`), so that no two are the same; the others have fixed short names (`named`, `long`).
- **What SDL says for a dead key:** Windows and macOS the accent itself, Linux the US keyboard's sign in that place.
- `RE4_KEYS` takes signs too: `RE4_KEYS="[=´,\=},'={"`; the "=" key is `==+`.
- Test `every_key_can_be_read`: every key that can be chosen, on 21 layouts, with the font's own list of characters: a name, readable, at most 40 points wide, no two the same.
- **X or Y pressed with the new button also ran Clear or Default** (Windows tester): `spend_page` marked only what was down when the press was taken, so one that came later in the same pass, or a pass later, was new
  to the page. `input.rs` `quiet_page` now drops everything until all is let go (`QUIET`, 0.5 s at most); `customize.rs` `Asks::one_press` lets one press a pass through, and `Wait::deaf` keeps Start / Esc / a tap that came
  with another press from cancelling. `custom_step` is a pass of the page without the game, so the tests play real presses.
- **The line says it when an action loses one of two buttons** (Windows tester: Aim back to default took Fire's main button, and nothing said so): "Fire is now only on [Space]". `Moved::left` is what it has
  left; `reset_row` names each action once, as it is at the end. Unit tests: 120,000 random changes, every action that changed is named.
- **"Take ...?" by script:** `RE4_TEST_ITEM=1230` calls the game's `GM_CtrlMain_Field::Set_DropItemEntry` (0x83798) with set 3 (a hand grenade) at the player's body. Enemies and broken things leave their items with
  the same function. It does nothing without the switch.
- **Tests on three machines** (scripted input, hidden; `out/customize-controls/<machine>/RESULTS.md`), build abeaed13 / archive 106e1e4c:
  - **Mac** (M1, macOS 15.4.1): setup, page, Aim modes, saving, damaged files, nothing changed as v1.4.3. Two faults: the "delete" key, key names.
  - **Windows:** all the page, play with every action moved, Toggle, damaged files. One fault: two buttons at once.
  - **Steam Deck** (Desktop Mode, Gaming Mode simulated): page, trackpads, back buttons, nothing changed as v1.4.3. The ISO key's and "²" key's names.
- **Seen in the game after the fixes** (Windows, hidden, 189 unit tests, 193 on Linux in WSL; pictures in `out/customize-controls/final/`):
  - Key signs with a Latin American, a US and a Czech layout: the page, the F1 picture; the first two on the door prompt and its message window too.
  - `RE4_MAC_KEYS=1`: "delete" clears a place, does nothing on an empty one, can be chosen as a key; the bar and the picture say "delete" and "fwd delete".
  - Two buttons at once, on a controller and on the keyboard, and in the reset question: only the first counts.
  - "Take ...?" with Action moved: G and a click on Back; X on a controller (A takes too); R3 in Gaming Mode picks up but doesn't take, the window shows A.
  - Nothing changed, against v1.4.3: play on keyboard and Xbox controller (`play-*-new4F`): the same 1617 steps, inputs and player states; the camera's place and the laser vary as between two runs of v1.4.3.
    75 pictures of the five devices (`px-*-new4`, `pm-*-new4`): 57 equal in every pixel, 18 differ only in the pulsing "Press any key" or the inventory's pulsing arrow, which differs in v1.4.3 against itself too.
- **Aim let go in the same instant as Knife or Reload** (runs `low-*`, 2026-12-28): Hold and Toggle do the same, the gun goes down and there is no knife and no reload, so it stays. Reload one step
  earlier reloads in both. Knife one step earlier comes out in both; with Toggle the aim press after it then raises the gun, since the knife had ended the aim.
- **Not tested:** a person's hands on a real controller, the Deck's back buttons through Steam, a MacBook's keyboard; a cutscene or a grab that starts during a toggled aim; "Take ...?" with an item from the level itself.

## 2027-01-01: a healing item can be used from "Take ...?"

Spec: `DESIGN-ITEM-WINDOW.md` (built, all five steps). The window of a healing item has three buttons while Leon is hurt; up to 1.5.3 the port put Use and Return on one spot, so Use couldn't be pressed.

- **By name:** `lyt.rs` `window_spot` places `ActBtn_Use` (221, 232), `ActBtn_Get` (285, 232) and `ActBtn_Cansel` (349, 232), and `ActBtn_Next` of "... taken" where it was. `input.rs` `back_button` finds Return by its name: Esc, B and a
  right click never press Use. A button with another name stays, is logged once and has no key.
- **Its key:** "Item - Use" (1 / RT), `bindings.rs` `uses_now`: without a button that is also the action button, which takes. It counts after the window stood still for 0.3 s with the key up (`UseWait`), gives way to any other press of the
  same pass or a finger that is down, and does nothing else until it is let go (`spend_use`; a held trigger went on firing in play).
- **Drawing:** words on plates under the keys with three buttons (`actions::tag`, `lyt.rs` `take_words`), the keys in front of the box's line (`menu_draw`).
- **Language:** `lyt.rs` `language`; in save6.dat the byte at 0x71 (1 English, 2 French, 3 Spanish, 4 Italian, 5 German). Japanese is in the texts, but this edition never shows it (a saved 0 means the device's language).
- **New test switches:** `RE4_TEST_ITEM=F[:SET][,...]` (1 Green Herb, 2 First Aid Spray, 3 hand grenade and the default, 4 another grenade) and `RE4_TEST_HP=F:N[,...]` (Leon's health, 1 to his maximum; prints the health before).
  A full case (77 / 77): in a copied save6.dat the treasures with ids 200 to 212 (4 bytes each, from 0x64a on) turned into sprays (id 49, value -1).
- **Tested** (hidden runs, Windows, chapter 7, Beginner): see `DESIGN-ITEM-WINDOW.md`, "What was tested". A Mac and a Steam Deck passed the same checks.
- **By hand (the user, 2027-01-01):** Windows "It works on this pc."; the Mac and the Deck in Desktop Mode "Works on both".
- **Next:** a release when the user wants one.

## 2027-01-01: the Deck's back buttons in Gaming Mode, two changes to the help screens

- **Fault:** L4, L5, R4 and R5 did nothing in Gaming Mode: the pad Steam puts in the controller's place has none (found by the user; 1.5.3 has it).
- **Now:** read from the controller's own reports, as the right trackpad's finger is (`steam_finger.rs` `Report::back`, `Backs`; bits from SDL's `SDL_hidapi_steamdeck.c`), and passed on as
  paddle 1 to 4 (`window.rs`). Not while Steam has the controller (its menu, until Steam's pad does something again) or another window the focus: what is held is then let go. One held before the
  first report is no press. Without readable reports the controller counts as one without paddles. A back button with a job in Steam's layout does both.
- **Help screen, Deck:** the rows without a line (L3, R3, L4 to R5) stand in the middle between the lists beside them, not on the panel's lower edge (`controls_rows.rs` `deck`).
- **"Fire / Slash"**, not "Fire (aiming) / Slash": with Fire on L4 and Aim on L2 the user read both as aim. All controllers, and the keyboard's list once keys were changed; the keyboard's standard picture has
  its own words. The fingerprints of the approved pictures changed with it.
- **New test switch:** `--key=F1-F2:Back:L4` (L5, R4, R5), behind `RE4_PLUG_STEAM`'s pad.
- **Tested:** 196 unit tests; scripted on Windows behind Steam's pretend pad: L4 aims, R4 draws the knife, Steam's menu keeps them, L4 given to Aim or Fire during a mission; pictures of the five help screens.
- **By hand, on a Deck in Gaming Mode (the user):** L4, L5, R4 and R5, L4 put on Aim during a mission, Hold and Toggle, the help screen, after Steam's menu, after the Deck slept; "Take ...?" too.
- **By hand, on a MacBook (the user; the build of df906f5):** a key changed on its keyboard and used, "delete" clears a place, two-finger click aims (Hold and Toggle), the trackpad moves the aim, settings kept after a restart.
- **Not tested:** a back button that has a job in Steam's layout.

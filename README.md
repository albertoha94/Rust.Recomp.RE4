# Resident Evil 4 (iOS) Recomp

<a href="https://recomplauncher.com/dev?view=game&game=rust-recomp-re4"><picture><source media="(prefers-color-scheme: dark)" srcset="https://recomplauncher.com/assets/press/launcher/badge-light.svg"><img alt="Get it on RecompLauncher" src="https://recomplauncher.com/assets/press/launcher/badge-dark.svg" height="48"></picture></a>

![Title screen](https://github.com/albertoha94/Rust.Recomp.RE4/releases/download/v1.4.0/readme-1-title.png)

A native PC port of **Resident Evil 4 for iOS** (the Platinum build, version 1.04.10). The build recompiles the game's
own ARM code to C on your computer, from your own copy of the game, and runs it natively: no emulator. Written in
Rust, on the toolchain of the [Resident Evil: Mercenaries VS. recomp](https://github.com/albertoha94/Rust.Recomp.ReVS)
(same Capcom iOS engine).

| System | Status |
|---|---|
| Windows | ✅ Runs |
| macOS (Apple Silicon) | ✅ Runs: release `.dmg`, or built from source (`tools/build-unix.sh`) |
| Steam Deck (SteamOS, Desktop Mode and Gaming Mode) | ✅ Runs: release `.AppImage`, or built from source (`tools/build-unix.sh`) |
| Other Linux | ⚠️ Not tested |

**This repository contains no part of the game.** You need your own `.ipa`: see "Playing it" below.

## Screenshots

With the AI-upscaled graphics (the default), chapter 1.

| | |
|---|---|
| ![Chapter list with the selection box, and the bar with the keys at the bottom](https://github.com/albertoha94/Rust.Recomp.RE4/releases/download/v1.5.3/screenshot-readme-1-chapters.png) | ![Leon in the village of chapter 1](https://github.com/albertoha94/Rust.Recomp.RE4/releases/download/v1.5.3/screenshot-readme-2-gameplay.png) |
| ![Aiming the handgun at a villager with the mouse, the laser dot on his chest](https://github.com/albertoha94/Rust.Recomp.RE4/releases/download/v1.5.3/screenshot-readme-3-aiming.png) | ![Window of an item taken, with E under its button](https://github.com/albertoha94/Rust.Recomp.RE4/releases/download/v1.5.3/screenshot-readme-4-item-taken.png) |
| ![Inventory, Weapons page, with the shotgun selected](https://github.com/albertoha94/Rust.Recomp.RE4/releases/download/v1.5.3/screenshot-readme-5-inventory.png) | ![Achievements list with the progress of each one](https://github.com/albertoha94/Rust.Recomp.RE4/releases/download/v1.5.3/screenshot-readme-6-achievements.png) |
| ![Recomp settings page: full screen, graphics, sharpness, frame rate, laser color, volume, Customize controls and Reset to defaults](https://github.com/albertoha94/Rust.Recomp.RE4/releases/download/v1.5.3/screenshot-readme-7-recomp-settings.png) | ![Controls picture for keyboard and mouse](https://github.com/albertoha94/Rust.Recomp.RE4/releases/download/v1.5.3/screenshot-readme-8-controls-picture.png) |
| ![Customize controls page, Controller tab, after Reload and Knife swapped buttons](https://github.com/albertoha94/Rust.Recomp.RE4/releases/download/v1.5.4/screenshot-readme-10-customize-controller.png) | ![Customize controls page, Keyboard and mouse tab, with mouse side buttons for the dodges](https://github.com/albertoha94/Rust.Recomp.RE4/releases/download/v1.5.3/02_customize-keyboard.png) |

## Features

✅ Tested: checked in real runs, by script or by hand. ⚠️ Not tested yet: the code is there but nobody has checked
it yet, please report what you find.

### Main features

| Feature | Status |
|---|---|
| Native recompiled game: all 9,740 game functions translated, from the title through the chapters | ✅ Tested |
| Sound effects and music | ✅ Tested |
| The game's movies, with sound, skippable: Windows, macOS and Linux (with FFmpeg installed, as on the Steam Deck; skipped without it), decoded by the system itself | ✅ Tested (Linux: on the Steam Deck, FFmpeg 8.1) |
| Saves kept across restarts (`--import-save=<folder>` brings a touchHLE / device save over) | ✅ Tested |
| 15 achievements (each difficulty cleared, each upgradable weapon maxed, the XL attache case, story, Mercenaries and Coin Shoot completed; list in [docs/ACHIEVEMENTS.md](docs/ACHIEVEMENTS.md)), read from the game's own save and kept in `Documents/achievements.json` next to it. A notice shows when one unlocks, and the medal button on the main menu lists them all with your progress. Started from RecompLauncher, the game also reports them to it, and the launcher shows its own notice and [the list on its site](https://recomplauncher.com/achievements/rust-recomp-re4) | ✅ Tested, also with RecompLauncher |
| **Recomp settings** in the game's Options, from the main menu and the pause menu: full screen, graphics, sharpness, frame rate, laser color (red, blue, green, yellow), overall volume, reset to defaults. Works with keyboard, mouse, controller and touch. Kept in `settings.json` in the save folder; a start option wins over it, and the page says so. In the Steam Deck's Gaming Mode the game is always full screen | ✅ Tested (Windows, macOS, Steam Deck in Desktop Mode and Gaming Mode) |
| Full screen by default; **Alt+Enter** switches to a resizable window, and the next start opens as you left it; `--windowed` | ✅ Tested (Steam Deck: no desktop panel over the picture) |
| Leaving the window in gameplay (Alt+Tab, a notification) frees the mouse and opens the game's menu, which pauses it; so does unplugging the last controller while you play with it. Controllers do nothing while another window is in front | ✅ Tested |
| macOS: the system's own full screen (green button, or **Option+Return**); the game keeps running while the green button's menu is open | ✅ Tested |
| 60 fps (camera, models and animation blended between the game's steps); `--fps=60/40/20` | ✅ Tested |
| Sharper picture: renders several times the game's 480 x 320, picked from your screen's real pixels (1080p: 4x, Steam Deck: 3x, M1 MacBook Air: 6x); `--scale=1..8` | ✅ Tested (full speed on an M1 MacBook Air and a Steam Deck) |
| macOS and Steam Deck / Linux packages: an `options.txt` from version 1.1 to 1.3 is still read, and wins over Recomp settings (see "Options") | ✅ Tested |
| **AI-upscaled graphics by default:** setup upscales every image of the game 4x on your own PC (stages, characters, items, menus, HUD) with Real-ESRGAN (bundled). **Graphics** in Recomp settings or in the launcher (or `--textures=original`) shows the game's own images instead | ✅ Tested |
| The main menu's small logo is made from the title screen's big one at each start, so "Mobile edition" can be read | ✅ Tested |
| Without a Vulkan graphics card: setup still finishes, and the port enlarges the menus, fonts and HUD itself | ✅ Tested |
| If the game can't open its window (no display, or a graphics driver without OpenGL 2.1), it says why | ✅ Tested on Windows |
| Desktop and Start menu shortcut with the game's HD icon, from your `.ipa` (first start) | ✅ Tested |

### Playing with mouse and keyboard, or a controller

| Feature | Status |
|---|---|
| Third person shooter controls: the mouse is captured in gameplay; hold the right button to aim, left click fires | ✅ Tested |
| Mouse aim: the aim goes as far as the mouse moved, slow or fast, with the gun, the knife and the scope (finer when zoomed). The game's Firearm aim speed option sets how far, for the knife too; its Knife option is for keys and controllers | ✅ Tested |
| Sniper scope: the mouse turns it, left click fires, the wheel zooms in (up) and out (down), releasing the right button lowers it; on a controller the right stick zooms (up in, down out) | ✅ Tested |
| Knife: **F** / LB held keeps it out until released, tapped leaves it out, pressed again puts it away; left click / Space / RT slash | ✅ Tested |
| Releasing aim lowers the gun, also mid-shot and during a reload; no aim when nothing is equipped | ✅ Tested |
| Dodges and turn around on Shift + W A S D (or the D-pad), not on quick key taps | ✅ Tested |
| Controller (Xbox layout): sticks, triggers, buttons; prompts switch to the device you use | ✅ Tested |
| Controls picture on **F1** / View (the help icon top left shows it); Esc / B also close it | ✅ Tested |
| **Customize controls** (Options > Recomp settings): choose your own buttons and keys, one set for controllers and one for keyboard and mouse, with a second button for each action. A button already in use swaps places. Aim by holding or by toggling. The prompts and the controls picture show your buttons. Mouse side buttons and the Steam Deck's back buttons (L4, L5, R4, R5) can be used too | ✅ Tested by script and by hand on Windows, macOS and a Steam Deck (Desktop Mode and Gaming Mode), the Deck's own back buttons too. ⚠️ The paddles of an Xbox Elite controller: not tested yet |
| Switch Pro Controller (USB): buttons by their printed letters (Y reloads, X opens the menu), its own labels, scheme icon and controls picture | ✅ Tested |
| Switch 2 Pro Controller over USB (not Bluetooth): as the Switch Pro Controller. Needs `libusb-1.0.dll` next to `re4-run.exe` (in the release) and Steam closed: with Steam running, Steam holds the controller and the game can't open it (started from Steam, Steam Input hands it over as an Xbox controller instead) | ✅ Tested over USB |
| PS5 controller: its own button labels, scheme icon and controls picture; L1 knife, R2 slash, R1 Ashley, Square reloads, Triangle opens the menu, scope zoom on the right stick | ✅ Tested |
| macOS: Xbox One / Series controllers over USB, Microsoft's and other makers' (PowerA, PDP, 8BitDo...): macOS has no driver for them, so SDL drives them itself through libusb (`libusb-1.0.dylib` next to `re4-run`, which `tools/build-unix.sh` builds and puts there). Switch 2 Pro over USB goes the same way. Bluetooth controllers go through macOS as before. The build also patches SDL so pads that don't announce themselves (PowerA, PDP) are asked to identify before they are started, as SDL already does for Microsoft's pads (without it a PowerA pad sent its buttons but froze its sticks) | ✅ PowerA Xbox Series X (USB): buttons, triggers and sticks, replugging during play (2026-12-14). Microsoft pads and Switch 2 Pro: not tested |
| Steam Deck: its own controls picture, scheme icon and button labels (L1 R1 L2 R2); in Desktop Mode the keys and clicks Steam makes from the controller are ignored, so the prompts stay on the Deck. The sticks aim, and so does the right trackpad (next row) | ✅ Tested |
| Steam Deck: the right trackpad turns the aim while L2 is held or the knife is out, as far as the finger moves | ✅ Tested (Desktop Mode and Gaming Mode) |
| Steam Deck: in menus the right trackpad moves the pointer and pressing it clicks; hold it to drag a slider, the map or a list | ✅ Tested (Desktop Mode and Gaming Mode) |
| Steam Deck: a tap on the left trackpad is the D-pad's press that way (dodge left / right while aiming, step, turn around) | ✅ Tested (Desktop Mode and Gaming Mode) |

### Menus and windows

| Feature | Status |
|---|---|
| Selection box on every menu (arrows / W A S D / D-pad), Enter or A presses it, Esc, B or a right click goes back (a right click never skips a cutscene or quits) | ✅ Tested |
| Controller pointer: hidden until the right stick moves it, then A presses what it is on | ✅ Tested |
| Quitting from the main menu (Esc / B) asks first, with No selected; the window's own close button closes at once | ✅ Tested |
| Touchscreen (Steam Deck): taps press what they touch in menus, the prompts stay on the device you play with; in gameplay they do nothing | ✅ Tested |
| Actions bar (bottom left): what each key or button does on the screen, in the same order everywhere, Back last | ✅ Tested |
| Lists scroll with the keys past the edge, and with the **mouse wheel** (with momentum, like a drag) | ✅ Tested |
| Inventory: Q / E (LB / RB) change page; item menu: Use on 1 (RT), Combine on 2 (X), Equip and Discard picked in the menu itself | ✅ Tested |
| Difficulty screen: Q / E (LB / RB) change the difficulty, shown beside the arrows | ✅ Tested on Windows |
| Map page: W A S D, arrows, the left stick or the D-pad move the map; the mouse wheel, + / - or RT / LT zoom, shown beside the painted + and - (which take clicks). Dragging works as before | ✅ Tested on Windows |
| Options pages (Sound, Control settings, Other settings): left / right change the sliders, arrows and switches; the mouse wheel and a click on a slider's track too. Back saves, as OK does | ✅ Tested |
| "Take ...?" and message windows: buttons side by side under the window, **E** takes / goes on, **Esc** cancels / skips | ✅ Tested |
| A healing item you find while Leon is hurt has a third button: **1** (RT) uses it at once, without taking it. It follows "Item - Use" in Customize controls | ✅ Tested by hand and by script on Windows, macOS and a Steam Deck (by hand in Gaming Mode too) |
| Cutscene messages: **E** Next, **Esc** Skip | ✅ Tested |
| Title screen: "Press any key" takes any key or controller button | ✅ Tested |

## Playing it

### With RecompLauncher, or from a release

Releases (a Windows zip, a macOS `.dmg` and `.zip`, and a Linux / Steam Deck `.AppImage`) have **no game files in them**. A
setup step recompiles the game on your computer from your own
`Resident_Evil__4_Platinum_1.04.10_ios_3.0.ipa` (unedited, from your own purchase), then upscales all its images
4x with [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN). On a Windows PC it takes several minutes and needs nothing else
installed: the zip brings a small C compiler (clang from llvm-mingw) and Real-ESRGAN. A Steam Deck needs about 30
minutes and an M1 MacBook Air about 45, once. Upscaling uses your graphics
card through Vulkan; without it, setup still finishes and the port enlarges the 2D images itself.

Only version **1.04.10** works for now. Setup checks the game's code first and says so if your copy is another
version or isn't the unedited game.

- **[RecompLauncher](https://recomplauncher.com/dev?view=game&game=rust-recomp-re4):** add the game, pick your `.ipa` when it asks, let setup finish, then Play. Saves go in the
  launcher's data folder. Its settings for the game are Graphics, Render Scale, Frame Rate, Display Mode,
  Movies, Laser Sight Color and Volume (see "Options"), and it shows the game's achievements. The launcher can set the
  game up and start it on Windows, Linux / Steam Deck and macOS (from the `-macos-arm64.zip`, not the `.dmg`). On a
  Mac, setup needs Apple's Command Line Tools (`xcode-select --install` in Terminal).
- **By hand:** unzip the release, then run:

  ```
  re4-prepare.exe --ipa=<your .ipa>
  re4-run.exe game
  ```

  `re4-prepare` makes the `game` folder: a copy of your `.ipa`, maps, `rc_game.dll` (the recompiled game) and
  `textures/load` (the upscaled images; `textures/upscaled-all-v2.txt` says setup finished them). It's yours only:
  never share that folder. Running `re4-prepare` again redoes only what is missing.
- **macOS (Apple Silicon):** open `Rust.Recomp.RE4-v<version>-macos-arm64.dmg`, drag **RE4 Mobile Edition** into
  Applications and open it. It asks for your `.ipa`, sets the game up (a progress window; about 45 minutes on an M1
  MacBook Air, most of it the AI upscale) and starts it; later starts go straight to the game. Setup compiles with Apple's Command Line Tools: if you don't have them,
  run `xcode-select --install` in Terminal first (the app tells you so too). The app is signed ad hoc, not by an
  Apple developer account: the first time macOS blocks it, so open it once, then click **Open Anyway** in System
  Settings > Privacy & Security. Your game and setup log go in `~/Library/Application Support/Rust.Recomp.RE4/game`,
  saves and settings in `.../Rust.Recomp.RE4/home`. Options: Recomp settings in the game (see "Options"), or
  after the app's launcher, e.g. `"/Applications/RE4 Mobile Edition.app/Contents/MacOS/re4-launcher" --windowed`.
- **Steam Deck / Linux (x86_64):** in Desktop Mode, download `Rust.Recomp.RE4-v<version>-linux-x86_64.AppImage`,
  make it executable (Properties > Permissions, or `chmod +x`) and open it. Same steps as on macOS, with nothing to
  install: the AppImage brings its own C compiler (Zig) and Real-ESRGAN. Data goes in
  `~/.local/share/Rust.Recomp.RE4/` (`game/`, `home/`). To play from Gaming Mode, add the AppImage to Steam
  (Add a Non-Steam Game) after the first start. Options: Recomp settings in the game (see
  "Options"), or after it, e.g. `./Rust.Recomp.RE4-...AppImage --windowed`.

### Building it from your own copy

You need:
- **The game:** `Resident_Evil__4_Platinum_1.04.10_ios_3.0.ipa`, unedited, from your own purchase.
- **Tools:** [Rust](https://rustup.rs) (MSVC toolchain), Visual Studio Build Tools (C++) and CMake.

```powershell
powershell -ExecutionPolicy Bypass -File tools\build-windows.ps1 -Ipa <your RE4 1.04.10 .ipa>
```

```powershell
target\release\re4-run.exe build
```

To upscale your build's images with AI as the release does (Real-ESRGAN from its
[releases page](https://github.com/xinntao/Real-ESRGAN/releases), unzipped):

```powershell
target\release\re4-run.exe build --prepare-textures --realesrgan=<Real-ESRGAN folder>
```

On macOS or Linux: `tools/build-unix.sh <your RE4 1.04.10 .ipa>` (Rust, CMake and a C compiler: on macOS the
Xcode Command Line Tools). On macOS it also builds libusb from its official source release (into `build/libusb-mac`,
no Homebrew needed) and copies `libusb-1.0.dylib` next to `target/release/re4-run`: keep the two together. It builds
SDL from a copy of its source with the fixes in `tools/sdl3-patches` applied (`build/sdl3-src-mac`).

On Linux, SDL3 is built from source and needs the development packages of the sound, window and controller systems it
uses. Debian / Ubuntu 22.04 or newer (SDL's own list, `libusb` for Switch 2 controllers included; not tried on a clean
system yet):

```sh
sudo apt-get install build-essential pkg-config cmake libasound2-dev libpulse-dev libpipewire-0.3-dev \
  libx11-dev libxext-dev libxrandr-dev libxcursor-dev libxfixes-dev libxi-dev libxss-dev libxtst-dev \
  libxkbcommon-dev libwayland-dev libdecor-0-dev libdrm-dev libgbm-dev libgl1-mesa-dev libgles2-mesa-dev \
  libegl1-mesa-dev libdbus-1-dev libibus-1.0-dev libudev-dev libusb-1.0-0-dev
```

For Fedora, Arch and openSUSE, see "Build Dependencies" in SDL's
[README-linux.md](https://github.com/libsdl-org/SDL/blob/main/docs/README-linux.md).

**Never share what you build.** `build\` and a built `re4-run` contain the recompiled game: they are yours only.
The same goes for anything made from your `.ipa`: textures, dumps, saves, screenshots.

### Options

**In the game: Options > Recomp settings**, from the main menu or the pause menu. Full screen, frame rate, laser color and
overall volume change at once; graphics and sharpness after a restart. They are kept in `settings.json` in the save folder
(`home`). If the game doesn't start after a change, delete that file, or start the game with `--scale=1`.

**Start options** win over that page, which then says where the setting was made. RecompLauncher's settings are start options
too: "As set in the game" leaves one to the page (its volume, once moved, always wins). By hand they go after
`re4-run.exe game`. The macOS app and the AppImage also read an `options.txt` in `~/Library/Application Support/Rust.Recomp.RE4/`
(macOS) or `~/.local/share/Rust.Recomp.RE4/` (Linux), one option per line. Versions 1.1 to 1.3 made that file; new installs
don't have it. Delete it, or a line in it, to use the page instead. The command line wins over the file.

| Option | |
|---|---|
| `--windowed` / `--fullscreen` | start in a window / full screen (Alt+Enter switches at any time) |
| `--fps=60` / `40` / `20` | frames drawn per second (20 = the original) |
| `--scale=N` / `auto` | render scale 1-8 (default: auto, from your screen's real pixels; 1 = the original look) |
| `--textures=original` / `upscaled` | the game's own images (no AI-upscaled files, no built-in enlargement) / the upscaled ones (default) |
| `--upscale=off` | no built-in enlargement of the 2D images (AI-upscaled files are still used) |
| `--volume=N` | master volume 0-100 (default 100): sound effects, music and movies |
| `--mute` | no sound |
| `--laser=red` / `blue` / `green` / `yellow` | laser sight color, beam and dot (default red, the game's) |
| `--no-movies` | skip the game's movies |
| `--no-shortcut` | don't make the Desktop / Start menu shortcut on the first start |
| `--home=DIR` | save folder (default `build\home`) |
| `--import-save=<folder>` | copy a save (an app folder or its `Documents`) into the port, then start |
| `--controller=N` | only controller N drives the game (0 = all) |

## Controls

These are the defaults. **Options > Recomp settings > Customize controls** changes the buttons and keys of every action in play and of the menus' page, help, item and map keys, and sets Aim to hold or toggle; the prompts and the controls picture follow. Start and Esc always open the menu, and moving, selecting and going back in menus stay as they are. (On a Mac the delete key clears a button on that page; Esc goes back.)

| Action | Keyboard / mouse | Controller |
|---|---|---|
| Move | W A S D, arrows | left stick |
| Aim (hold) | right mouse; the mouse aims | LT; left stick aims (Steam Deck: the right trackpad too) |
| Fire | left mouse while aiming, Space | RT |
| Action (doors, ladders, pick up, take, next) | E | A |
| Use a healing item you find ("Take ...?", while Leon is hurt) | 1 | RT |
| Knife (held: out until released; tapped: stays out) | F | LB |
| Slash (knife out) | left mouse, Space | RT |
| Put the knife away | F again | LB again |
| Reload | R | X (Switch: Y) |
| Scope zoom in / out (shown at the bottom left while scoped) | mouse wheel up / down | right stick up / down |
| Menu (map, inventory) | Tab, Esc | Y (Switch: X), Start |
| Call / wait for Ashley | Q | RB |
| Turn around | Shift + S | D-pad down |
| Dodge left / right while aiming | Shift + A / D | D-pad left / right |
| Step forward / back while aiming | Shift + W / S | D-pad up / down |
| Back in menus | Esc, Backspace, right click | B |
| Skip a cutscene or message | Esc, Backspace | B |
| Change page / mode / difficulty in menus | Q / E, Page Up / Down | LB / RB |
| Pointer in menus | mouse | right stick (Steam Deck: the right trackpad too, pressed to click) |
| Item menu: Use / Combine | 1 / 2 | RT / X |
| Options and Recomp settings: change a slider, arrows or a switch | A / D, left / right, mouse wheel | D-pad, left stick |
| Map page: move the map | W A S D, arrows | left stick, D-pad |
| Map page: zoom in / out | mouse wheel up / down, + / - | RT / LT |
| Controls picture (Esc / B close it too) | F1 | View |
| Full screen / window | Alt + Enter (Mac: Option + Return) | |

Controller buttons go by the letter printed on them. On Switch controllers (Switch Pro, Switch 2 Pro) reload and
menu swap: Y (left) reloads, X (top) opens the menu. LB / RB are L1 / R1 on a PS5 controller and L / R on a Switch one; B does nothing in gameplay (it
is Back in menus) except close the controls picture.

## Layout

| Tool | What it does |
|---|---|
| `tools/re4-analyze` | Reads the `.ipa`: function map, imports, vtables, switches; translates ARM / Thumb to C |
| `tools/re4-check` | Checks translated functions against a real ARM CPU (dynarmic) |
| `tools/re4-run` | Native runner: guest memory, dyld-like linking, iOS / UIKit / GL ES / audio layers, run loop |
| `tools/re4-prepare` | Release setup on the player's PC (recompile their own `.ipa` into `rc_game.dll`, upscale its images) |
| `tools/release` | Release packages (Windows zip, `.dmg`, `.AppImage`), the RecompLauncher file and the release notes |

## Licences and credits

- This project's code: MIT, see `LICENSE`.
- `tools/re4-run/src/gles/`: from [touchHLE](https://github.com/touchHLE/touchHLE), Mozilla Public License 2.0
  (see each file's header). The build downloads touchHLE's open-source ARM libraries (libgcc, libstdc++, SQLite;
  their licences come with them).
- `vendor/PVRTDecompress/`: Imagination Technologies' PVRTC decoder, MIT (`vendor/PVRTDecompress/LICENSE.md`).
- Releases bundle Real-ESRGAN (BSD-3-Clause) with realesrgan-ncnn-vulkan (MIT) and clang from llvm-mingw
  (Apache-2.0 with LLVM exceptions), and libusb (LGPL-2.1, for Switch 2 controllers): see `THIRD-PARTY.txt` in the release.
  The macOS `.dmg` bundles Real-ESRGAN's macOS build and libusb built from source; the `.AppImage` bundles
  Real-ESRGAN's Ubuntu build, Zig (MIT) and the AppImage type2 runtime (MIT). `tools/release/package-unix.sh` makes
  both, from pinned, SHA-256-checked downloads.
  macOS builds download libusb's source, build it unchanged and put `libusb-1.0.dylib` next to `re4-run` (LGPL-2.1,
  `build/libusb-mac/COPYING`).
- Built at compile time, not stored here: SDL3 (zlib licence; on macOS with the small fixes in `tools/sdl3-patches`)
  through the sdl3 crate (MIT), symphonia
  (MPL-2.0) and the other crates in `Cargo.lock` under their own licences.
- Resident Evil 4 and everything in it belong to Capcom. This repository holds none of it, and it is not affiliated
  with or endorsed by Capcom.

## For developers

How the recompiler, checker and native layer work, with every debug switch: `docs/DEVELOPMENT.md`. Design notes:
`docs/DESIGN-CONTROLS.md` (controls and menus), `docs/DESIGN-SETTINGS.md` (Recomp settings), `docs/DESIGN-REMAPPING.md` (Customize controls),
`docs/DESIGN-ACHIEVEMENTS-UI.md` and `docs/ACHIEVEMENTS.md` (achievements). Handoffs:
`docs/HANDOFF-THIRD-PERSON-SHOOTER.md` (mouse aim, the captured cursor), `docs/HANDOFF-MESSAGE-WINDOWS-AND-LISTS.md`
(take / message windows, list scrolling), `docs/HANDOFF-FROM-REVS.md` (what came from the RE:VS port).

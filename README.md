# Resident Evil 4 (iOS) Recomp

![Title screen](https://github.com/user-attachments/assets/1738ccc5-4349-4f33-9f30-97c9d2e30c14)

A native PC port of **Resident Evil 4 for iOS** (the Platinum build, version 1.04.10). The build recompiles the game's
own ARM code to C on your computer, from your own copy of the game, and runs it natively: no emulator. Written in
Rust, on the toolchain of the [Resident Evil: Mercenaries VS. recomp](https://github.com/albertoha94/Rust.Recomp.ReVS)
(same Capcom iOS engine).

| System | Status |
|---|---|
| Windows | ✅ Runs |
| Linux / macOS | ⚠️ Not tested |

**This repository contains no part of the game.** You need your own `.ipa`: see "Playing it" below.

## Screenshots

With the AI-upscaled graphics (the default), chapter 1.

| | |
|---|---|
| ![Chapter list](https://github.com/user-attachments/assets/ff65a81b-eaa4-4132-b4c3-761114b97f78) | ![Gameplay](https://github.com/user-attachments/assets/a61f96ed-610a-4eb4-9024-65cba3f446c5) |
| Chapter list: selection box and actions bar | The village path |
| ![Aiming](https://github.com/user-attachments/assets/2f5ae4a4-02b4-4ddc-b9af-9eaee4f5ba6e) | ![Item taken](https://github.com/user-attachments/assets/99fc0244-f37a-42d0-b8b7-b28e210f2918) |
| Aiming with the mouse | An item taken: E goes on |
| ![Inventory](https://github.com/user-attachments/assets/4c87efd0-bacd-45ab-b913-50220a2c9231) | |
| The inventory: Q / E pages, actions bar | |

## Features

✅ Tested: checked in real runs, by script or by hand. ⚠️ Not tested yet: the code is there but nobody has checked
it yet, please report what you find.

### Main features

| Feature | Status |
|---|---|
| Native recompiled game: all 9,740 game functions translated, from the title through the chapters | ✅ Tested |
| Sound effects, music and the game's movies (with sound, skippable) | ✅ Tested |
| Saves kept across restarts (`--import-save=<folder>` brings a touchHLE / device save over) | ✅ Tested |
| Full screen by default; **Alt+Enter** switches to a resizable window; `--windowed` | ✅ Tested |
| 60 fps (camera, models and animation blended between the game's steps); `--fps=60/40/20` | ✅ Tested |
| Sharper picture: renders several times the game's 480 x 320, picked from your screen (1080p: 4x); `--scale=1..8` | ✅ Tested |
| **AI-upscaled graphics by default:** setup upscales every image of the game 4x on your own PC (stages, characters, items, menus, HUD) with Real-ESRGAN (bundled). The launcher's **Graphics** setting (or `--textures=original`) shows the game's own images instead | ✅ Tested |
| Without a Vulkan graphics card: setup still finishes, and the port enlarges the menus, fonts and HUD itself | ✅ Tested |
| Desktop and Start menu shortcut with the game's HD icon, from your `.ipa` (first start) | ✅ Tested |

### Playing with mouse and keyboard, or a controller

| Feature | Status |
|---|---|
| Third person shooter controls: the mouse is captured in gameplay; hold the right button to aim and the mouse aims, left click fires | ✅ Tested |
| Sniper scope: the mouse turns it, left click fires, the wheel zooms, releasing the right button lowers it | ✅ Tested |
| Knife: **F** held keeps it out until released, tapped leaves it out; left click / Space / F slash | ✅ Tested |
| Releasing aim lowers the gun, also mid-shot and during a reload; no aim when nothing is equipped | ✅ Tested |
| Dodges and turn around on Shift + W A S D (or the D-pad), not on quick key taps | ✅ Tested |
| Controller (Xbox layout): sticks, triggers, buttons; prompts switch to the device you use | ✅ Tested |
| Controls picture on **F1** / View (the help icon top left shows it) | ✅ Tested |
| PS5 and Switch 2 Pro controllers: their own button labels, scheme icon and controls picture (forced with `RE4_DEVICE` in tests) | ⚠️ Not tested on the controllers |

### Menus and windows

| Feature | Status |
|---|---|
| Selection box on every menu (arrows / W A S D / D-pad), Enter or A presses it, Esc or B goes back | ✅ Tested |
| Actions bar (bottom left): what each key or button does on the screen | ✅ Tested |
| Lists scroll with the keys past the edge, and with the **mouse wheel** (with momentum, like a drag) | ✅ Tested |
| Inventory: Q / E (LB / RB) change page; item menu on 1 / 2 / 3 (Equip or Use, Combine, Discard) | ✅ Tested |
| "Take ...?" and message windows: buttons side by side under the window, **E** takes / goes on, **Esc** cancels / skips | ✅ Tested |
| Cutscene messages: **E** Next, **Esc** Skip | ✅ Tested |
| Title screen: "Press any key" | ✅ Tested |

## Playing it

### With RecompLauncher, or from a release

Releases are Windows zips with **no game files in them**. A setup step recompiles the game on your PC from your own
`Resident_Evil__4_Platinum_1.04.10_ios_3.0.ipa` (unedited, from your own purchase), then upscales all its images
4x with [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN). It takes several minutes and needs nothing else
installed: the zip brings a small C compiler (clang from llvm-mingw) and Real-ESRGAN. Upscaling uses your graphics
card through Vulkan; without it, setup still finishes and the port enlarges the 2D images itself.

Only version **1.04.10** works for now. Setup checks the game's code first and says so if your copy is another
version or isn't the unedited game.

- **RecompLauncher:** add the game, pick your `.ipa` when it asks, let setup finish, then Play. Saves go in the
  launcher's data folder. The **Graphics** setting picks AI-upscaled (default) or Original.
- **By hand:** unzip the release, then run:

  ```
  re4-prepare.exe --ipa=<your .ipa>
  re4-run.exe game
  ```

  `re4-prepare` makes the `game` folder: a copy of your `.ipa`, maps, `rc_game.dll` (the recompiled game) and
  `textures/load` (the upscaled images; `textures/upscaled-all-v2.txt` says setup finished them). It's yours only:
  never share that folder. Running `re4-prepare` again redoes only what is missing.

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

**Never share what you build.** `build\` and a built `re4-run` contain the recompiled game: they are yours only.
The same goes for anything made from your `.ipa`: textures, dumps, saves, screenshots.

### Options

| Option | |
|---|---|
| `--windowed` | start in a window (Alt+Enter switches at any time) |
| `--fps=60` / `40` / `20` | frames drawn per second (20 = the original) |
| `--scale=N` | render scale 1-8 (default: from your screen; 1 = the original look) |
| `--textures=original` | the game's own images (no AI-upscaled files, no built-in enlargement) |
| `--upscale=off` | no built-in enlargement of the 2D images (AI-upscaled files are still used) |
| `--mute` | no sound |
| `--no-movies` | skip the game's movies |
| `--no-shortcut` | don't make the Desktop / Start menu shortcut on the first start |
| `--home=DIR` | save folder (default `build\home`) |
| `--import-save=<folder>` | copy a save (an app folder or its `Documents`) into the port, then start |
| `--controller=N` | only controller N drives the game (0 = all) |

## Controls

| Action | Keyboard / mouse | Controller |
|---|---|---|
| Move | W A S D, arrows | left stick |
| Aim (hold) | right mouse; the mouse aims | LT; left stick aims |
| Fire | left mouse while aiming, Space | RT |
| Action (doors, ladders, pick up, take, next) | E | A |
| Knife (held: out until released; tapped: stays out) | F | B |
| Slash (knife out) | left mouse, Space, F again | RT, B again |
| Reload | R | X |
| Scope zoom | mouse wheel | |
| Menu (map, inventory) | Tab, Esc | Y, Start |
| Call / wait for Ashley | Q | LB |
| Turn around (aiming: dodge back) | Shift + S | D-pad down |
| Dodge left / right while aiming | Shift + A / D | D-pad left / right |
| Step forward while aiming | Shift + W | D-pad up |
| Controls picture | F1 | View |
| Full screen / window | Alt + Enter | |

## Layout

| Tool | What it does |
|---|---|
| `tools/re4-analyze` | Reads the `.ipa`: function map, imports, vtables, switches; translates ARM / Thumb to C |
| `tools/re4-check` | Checks translated functions against a real ARM CPU (dynarmic) |
| `tools/re4-run` | Native runner: guest memory, dyld-like linking, iOS / UIKit / GL ES / audio layers, run loop |
| `tools/re4-prepare` | Release setup on the player's PC (recompile their own `.ipa` into `rc_game.dll`, upscale its images) |

## Licences and credits

- This project's code: MIT, see `LICENSE`.
- `tools/re4-run/src/gles/`: from [touchHLE](https://github.com/touchHLE/touchHLE), Mozilla Public License 2.0
  (see each file's header). The build downloads touchHLE's open-source ARM libraries (libgcc, libstdc++, SQLite;
  their licences come with them).
- `vendor/PVRTDecompress/`: Imagination Technologies' PVRTC decoder, MIT (`vendor/PVRTDecompress/LICENSE.md`).
- Releases bundle Real-ESRGAN (BSD-3-Clause) with realesrgan-ncnn-vulkan (MIT) and clang from llvm-mingw
  (Apache-2.0 with LLVM exceptions): see `THIRD-PARTY.txt` in the release.
- Built at compile time, not stored here: SDL2 (zlib licence) through touchHLE's rust-sdl2 fork (MIT), symphonia
  (MPL-2.0) and the other crates in `Cargo.lock` under their own licences.
- Resident Evil 4 and everything in it belong to Capcom. This repository holds none of it, and it is not affiliated
  with or endorsed by Capcom.

## For developers

How the recompiler, checker and native layer work, with every debug switch: `docs/DEVELOPMENT.md`. Handoffs:
`docs/HANDOFF-THIRD-PERSON-SHOOTER.md` (mouse aim, the captured cursor), `docs/HANDOFF-MESSAGE-WINDOWS-AND-LISTS.md`
(take / message windows, list scrolling), `docs/HANDOFF-FROM-REVS.md` (what came from the RE:VS port).

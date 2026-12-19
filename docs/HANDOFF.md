# Handoff: RE4 iOS recomp, end of session 1 (2026-12-02)

> **History only.** This is how the project stood after its first session. The changes it calls uncommitted are long
> committed, and the keys have changed since. For the current state read `README.md`, `docs/DESIGN-CONTROLS.md` and the end of
> `docs/DEVELOPMENT.md`.

Read with `docs/DEVELOPMENT.md` (full log of what was found) and `docs/HANDOFF-FROM-REVS.md` (engine knowledge from
the RE: Mercenaries VS. port, which this repo is built from).

## Where things are

| What | Where |
|---|---|
| Repo | https://github.com/albertoha94/Rust.Recomp.RE4 (branch `main`; first release 0.1.0) |
| Game | `File\Resident_Evil__4_Platinum_1.04.10_ios_3.0.ipa` (git-ignored, `/File/` in `.gitignore`) |
| Generated (git-ignored) | `build\` : `functions.json` etc., `build\recomp\*.c`, `build\lib\*` (libgcc / libstdc++ / sqlite maps), `build\dylibs\` (touchHLE dylibs, copied from the ReVS build) |
| Runner | `target\release\re4-run.exe` (dev build: game C compiled in) |
| Source project | [Rust.Recomp.ReVS](https://github.com/albertoha94/Rust.Recomp.ReVS) (untouched this session) |

## State

- Game: RE4 iOS 1.04.10, **armv6 slice** (fat binary; armv7 slice unused). Fingerprint `86c58ce95984f6b1`.
- 9,740 / 9,740 game functions translated. libgcc 191/210, libstdc++ 2,574/2,576.
- Boots: title, main menu (text OK), difficulty, slide-to-confirm, mission select, mission intro text, **gameplay**
  (mission 2, Leon + enemy + HUD, skinned models correct), Game Over menu. ~99% speed, step timer 21 Hz.
- Sound: AudioUnit SFX + AVAudioPlayer MP3 music run (peak > 0); not listened to.
- Input: mouse = finger 0. Keyboard / controller in gameplay (`player.rs`, `input.rs`; see DEVELOPMENT.md
  "keyboard and controller in gameplay"). Menus by keyboard / controller too (`lyt.rs` layout walk, focus box).
  Reload calls the game's shake handler; dodge is Shift + A / D or the D-pad while aiming. The port's UI
  (`palette.rs`, `actions.rs` bar, interact prompt, hidden back button, `notice.rs` scheme notice, `controls.rs`
  picture on F1 / View) follows RE:VS's UI handoff (DEVELOPMENT.md "reload, aim, dodge and the UI").
- FMVs play on Windows, macOS and Linux (movie.rs: the system's own decoders; Linux: its `ffmpeg` program, skipped
  without it), skippable; `--no-movies` skips them.

## Rebuild / run

```powershell
cargo build --release -p re4-analyze
target\release\re4-analyze.exe functions File\Resident_Evil__4_Platinum_1.04.10_ios_3.0.ipa build
target\release\re4-analyze.exe recompile File\Resident_Evil__4_Platinum_1.04.10_ios_3.0.ipa build all --lib=build\lib\libgcc --lib=build\lib\libstdc++ --lib=build\lib\libsqlite3
cargo build --release -p re4-run    # ~2 min when the C changed, seconds otherwise
target\release\re4-run.exe build
```
(`tools\build-windows.ps1 -Ipa <ipa>` does all of it, including the library maps.) Only re-run `functions` /
`recompile` after analyzer changes; runner-only changes need just the cargo build.

Scripted run to gameplay (writes `build\run.log`, screenshots as BMP):
```
target\release\re4-run.exe build --frames=1800 --mute --watchdog=300 --tap=200:240,200 --tap=500:240,93 --tap=650:240,277 "--hold=750-770:135,214>370,214" --tap=1000:240,125 --tap=1100:35,160 --tap=1300:40,280 --screenshot=build/shot.bmp --shots=1350,1450,1600
```
Taps are landscape game points (480x320). `--no-movies` keeps the frame numbers: a movie's frames count as presented
frames (the boot movie is ~1,200). Gameplay from ~frame 1350; Leon dies ~1800 with no input.
Debug env vars carried over from ReVS with the `RE4_` prefix: `RE4_TRACE_FN=0xA,0xB`, `RE4_GLDEBUG`, `RE4_GLERR`,
`RE4_TEXLOG`, `--coverage=FILE [--coverage-from=F]`, `--dump-textures`. A scratch Python venv with capstone was used
for disassembly (`dis.py`, in the old session's temp scratchpad, may be gone; recreate with `pip install capstone`:
the armv6 slice starts at file offset 0x1000 of `Payload/Res4.app/Res4`, and guest address `a` is slice offset
`a - 0x1000` for both `__TEXT` and `__DATA`).

## Changes made this session (all uncommitted)

Analyzer (`tools/re4-analyze`):
1. `code.rs` `in_arm_branch_table`: a code pointer into an ARM `add pc, pc, rN, lsl #2` table is not a function
   start (fixed `Main_Mission` split at 0x90008). **Also applies to ReVS.**
2. `recomp.rs`: "pc base with register shift" check now requires bit 25 clear (immediate `add rX, pc, #imm` with
   bit 4 set in the rotate field was refused). **Also applies to ReVS.**
3. `macho.rs`: with no `LC_DYLD_INFO`, binds come from indirect-symbol pointers + external relocations (addend = word
   in place). Needed for iOS 3.0-target binaries.
4. `ipa.rs`: version pin 1.04.10 / fingerprint above.

Runner (`tools/re4-run`):
- Removed RE:VS modules: player, actions, controls, colorui, records, laser, split, autonav, gamekit, recolor,
  tweaks, lyt, interp; split-screen code in gfx/window/touch/notice/uikit; RE:VS title/logo texture edits.
- `input.rs` rewritten minimal (mouse → touch, scripted keys tracked but unused).
- `main.rs`: hooks only `RENDER` = `CT_Application::Main()` 0x12304 + `RE4_TRACE_FN`; `STEP_ONLY` empty;
  argv0 `Res4`. (`--fps` default is 60 again since 2026-12-04, with `interp.rs` ported.)
- `objc.rs`: `NibDoc` reads NIBArchive and NSKeyedArchiver (bplist) nibs.
- `os.rs`: `wcslen`, `wmemcpy`. `gfx.rs`: `glOrthof`, `glFrustumf` dispatch (were silently no-ops).
- `uikit.rs`: MPMoviePlayerViewController / MPMoviePlayerController stubs (finish on next run-loop pass),
  `presentMoviePlayerViewControllerAnimated:`, UIColor constructors, `+[NSURL fileURLWithPath:]` (returns the
  string), `-[UIApplication windows]`, `autoresizingMask`, `performSelector:withObject:afterDelay:` (ignored).
- `textures.rs`: `MENU_FONT` / `ICON_SHEET` hashes set to 0 (unused in RE4); `tools/textures.txt` has RE4's hashes
  since 2026-12-04.
- `nsfile.rs`: executable path `Res4`.

RE:VS leftovers cleaned up 2026-12-04 (DEVELOPMENT.md "release cleanup"): font hook at RE4's 0x282b4, bundle
path `RE4-PORT0000`, release / launcher / issue texts name RE4 and `Rust.Recomp.RE4` (the repository name, confirmed).

## Open issues

- Screenshots at frames 2550 and 2800 of a long run were empty 54-byte BMPs (capture failed; cause unknown).
- `GL_MATRIX_INDEX_ARRAY_OES` / `GL_WEIGHT_ARRAY_OES` enable/disable logged as unsupported every frame (spam in the
  log); models look right anyway, so check whether `glMatrixIndexPointerOES` / `glWeightPointerOES` are ever used
  for a draw before implementing the matrix palette.
- Unimplemented ObjC (harmless so far): `+[SKPaymentQueue defaultQueue]`, `-[MPMoviePlayerController
  setScalingMode:/setControlStyle:/stop]`, `-[UIViewController dismissModalViewControllerAnimated:]` (now a no-op).
- AdMob / Cloudia ad code runs (classified `drop:objc` but translated); network calls fail as intended.

## Suggested next steps

1. Decide on / make the first commit (user hadn't answered).
2. ~~Controls~~ checked 2026-12-04: inventory pages (Q / R, LB / RB), item submenus, list scrolling, the slider,
   the action button (taps `ActBtn_Event`), Ashley (taps `ActBtn_Ash`, checked in chapter 7). Tests use
   `--controller=9`.
3. ~~Saves~~ done 2026-12-04: `Documents/save6.dat` survives restarts; `--import-save` takes RE4's `save6.dat` /
   `save5.dat`. A real device save and the `save5.dat` conversion are untested.
4. ~~FMVs~~ done 2026-12-04: all four play with sound; only the boot one (`res4.m4v`) was seen triggered by the game.
5. ~~Run `re4-check`~~ done 2026-12-04: 10,191 pass, 0 differ at 100 inputs; 505 unreachable with random
   inputs. Needs `touchHLE-src` next to the repo with a local wrapper patch (DEVELOPMENT.md "re4-check on RE4").
6. ~~Quality~~ 60 fps and the texture list done 2026-12-04 (DEVELOPMENT.md "60 fps and the texture list"). Left:
   render-scale defaults, more texture hashes.
7. Consider porting analyzer fixes 1-2 back to ReVS.

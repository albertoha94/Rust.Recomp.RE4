# Handoff: Customize controls (own buttons and keys, Aim Hold / Toggle)

How the RE4 port (`tools/re4-run`) lets the player change every button and key, on a page of its own, with every prompt and the
controls picture following. Written so it can be continued here or done again in another port (RE:VS, RE:D, RE:M3D, ...).

Asked for by the user on 2026-12-27; mocks approved the same day. The whole design is in [DESIGN-REMAPPING.md](DESIGN-REMAPPING.md)
(**section 14 is what was really built**; it wins over the sections before it). History and test details: `DEVELOPMENT.md`, the
"Customize controls" sections. Coordinates are the game's landscape points, 480 x 320.

## 1. State, 2026-12-28

- **Committed** as d1138a4 (buttons, Aim mode, saving) and b3bd5c4 (the page, prompts, pictures), on `main` and on GitHub. **Released in 1.5.3** on 2026-12-28 (tag v1.5.3, 842d3c9). The user approves each commit message first.
- **Tried by hand by the user on the Windows PC** (2026-12-28): "All ok on this pc."
- Built: controls, Aim mode, saving, the page, prompts, controls pictures, keyboard list. An independent review by reading found nine
  faults; all are fixed, one of them (a toggled aim coming back by itself) never seen in the game.
- **Mac, Windows and Steam Deck tests are done** (`out/customize-controls/<machine>/RESULTS.md`). They found: a MacBook's "delete" key left the
  page, unreadable names on some keys, and X or Y pressed together with a new button also running Clear or Default. All three are fixed, have
  unit tests and were seen working in the running game on Windows on 2026-12-28 (`out/customize-controls/final/`).
- **With nothing changed** the final source plays as v1.4.3 on Windows (2026-12-28): same inputs and player states in the long script on
  keyboard and Xbox controller; 75 pictures of the five devices differ only in the game's own pulsing text and arrow.
- **Final build:** `target/release/re4-run.exe`, sha256 63a18562... (2026-12-28 11:29; 189 unit tests). Linux (WSL): the same source builds, 193 unit tests.
- **The final source was rechecked on the Mac and the Deck** (2026-12-28, `RESULTS-final.md` in their folders): no faults. The Mac with its own
  Latin American layout, the Deck's build also with real French, Latin American and German layouts on a virtual screen.
- Known limits: the marks of the accent key and the apostrophe are alike; the Japanese keyboard's extra keys can't be chosen.
- Every test on the Mac and the Deck up to then used scripted input. By hand since (the user, 2027-01-01): L4, L5, R4 and R5, Hold and Toggle on a Deck in Gaming Mode; a MacBook's keyboard, delete key and trackpad.

**Still open:**
- What only a person can check (end of section 7): an Elite pad's paddles, real mouse side buttons.

## 2. What the player gets

- **Options > Recomp settings > Customize controls**, from the main menu and the pause menu. Two tabs: Controller, Keyboard and mouse.
- Every action has a **main and a second** button. Select a place, press the new button. A used one **swaps**, and a line says what moved, also when an action only lost one of its two ("Fire is now only on [Space]").
- Clear a place, put one row back, or reset the whole tab (asks first, box on No). An action may be left without a button: "Not set".
- **Aim mode: Hold or Toggle**, one choice for controllers and one for keyboard and mouse. Controllers can also swap the sticks.
- Prompts, "?" icon, scope zoom, message windows and the F1 / View picture show the player's own buttons at once.
- With nothing changed the game plays and looks as v1.4.3, but for the two things in section 8.

## 3. The user's decisions

1. "All the toggles" is every on-screen prompt, **and** an Aim Hold / Toggle option.
2. Keyboard and mouse can be changed too, not only controllers.
3. **One set for all controllers**, not one for each type.
4. A used button **swaps without asking**.
5. The keyboard's help picture becomes a **list** once a key used in play is changed, **centered** in its panel both ways.
6. The Deck's back buttons (L4, L5, R4, R5) are offered. They are in the help picture only when they have an action.

## 4. The rules that must hold

- **Nobody can get stuck.** Start and Esc always open the menu in play. Menu directions, Select, Back and OK never change. The page's own
  controls are fixed. And whatever leads to the page must work too: in RE4 that is Previous / Next page, so these always keep a working
  button (`Table::working`), and the prompts show which. Test it: clear everything, then get back with one device only, **from inside a mission**.
- **Two groups, "in play" and "in menus".** Buttons clash only inside a group. Few actions may share: scope zoom with steps, dodges and turn;
  map zoom with Use and Combine.
- **One place knows the buttons.** No `K::R` or `Button::X` for an action anywhere else, and no prompt with a fixed letter.
- An action added later goes into `bindings.rs`, the page and the pictures in the same change.

## 5. How it is built

All in `tools/re4-run/src`.

| File | Job |
|---|---|
| `bindings.rs` | The 26 actions, defaults, what is refused, clashes and swaps, file format. `now()` reads, `change()` changes and saves. No drawing, no input. |
| `input.rs` | Asks the bindings what is held. Aim mode (`aim_buttons`, `toggle_check`). Glue for the page (`custom_input`, `custom_event`). |
| `customize.rs` | The page. `Page::input` gets everything pressed in a pass (`Asks`) and says what came of it (`Did`), so its logic has unit tests. |
| `glyphs.rs`, `marks.rs` | The picture of any button, key or mouse part; key names from the keyboard's layout; signs the font lacks, drawn as strokes. |
| `actions.rs` | Bars and prompts ask the bindings for their picture. `reaches`: can the controller in hand press this at all? |
| `controls_rows.rs`, `controls.rs` | The controllers' help pictures and the keyboard's list. |
| `settings.rs`, `settings_ui.rs`, `quit.rs` | The file; the entry button; the reset question. |

- **Inputs** (`Bind`): button, left / right trigger, a direction of the stick that doesn't move Leon, key, mouse button, wheel up / down.
- **Switch:** in play, X and Y are kept by place, A and B by letter; in menus all four go by letter (`printed`). So one set fits all
  controllers, and Reload stays Y and the menu X there.
- **Saving:** `"controls"` in `settings.json`, only what isn't the default. A bad value falls back for that action alone, unknown entries are
  kept, and v1.4.3 ignores and keeps the whole part. A clash in the file empties the loser; only the page swaps.

```json
{ "controls": { "controller": { "reload": ["left_shoulder", null], "knife": ["x", null] },
                "keyboard": { "reload": ["G", "MouseMiddle"] } } }
```

- **Help pictures:** a row belongs to a **button** and stays where it is; only its words change. The drawing comes from the generator
  (`tools/controls-art`), the rows from the bindings. Two actions on a button share one line in short words, so row heights never change.

### Setting a button

1. Wait until everything held is let go, then take the next press. Triggers count from half way, the stick from 60 %.
2. Start, Esc, a tap, 5 seconds, focus loss or unplugging cancel. A refused press says why and starts the 5 seconds again.
3. Afterwards the press must be let go before it does anything else. **That includes a stick:** it moves neither box nor pointer until let go.
   **Buttons pressed together are one press:** once one is taken, refused or cancels, every other one that comes in the same pass, or while something
   is still held (at most 0.5 s, so a stuck button can't lock the page), does nothing until it is let go and pressed again. The same holds when the
   wait begins and when the reset question is answered. This counts for buttons, triggers, sticks, keys, mouse and wheel, on both devices.

### Aim: Toggle

It acts as if Aim were held until the next press. It goes off when the knife comes out, on a hit, death, focus loss, unplugging, or a changed
button or mode. **Also after a pause:** the game itself puts the gun away when the inventory opens. A gun the game lowers stays down.
Aim on the other device takes the aim over. `toggle_check` tells the game's own lowering from the port's.

## 6. Traps we fell into

- **Page keys emptied:** no way back to the page with only a keyboard. Found only by the test inside a mission, not from the main menu.
- **Page keys on back buttons only:** they do nothing on a controller without them. Ask what the controller in hand has.
- **A thumb resting on a Deck's stick** arrives as a held button (`Misc1`): "everything let go" never came. Don't count it, nor Guide.
- **Deck, Gaming Mode, back buttons:** Steam's own pad has none, so up to 1.5.3 L4 / L5 / R4 / R5 did nothing there. They are now read from the
  controller's own reports, as the right trackpad is. One that has a job in Steam's layout too does both.
- **Deck, Gaming Mode:** Steam sends the right trackpad's press as R3. R3 is refused for menu rows and doesn't take in "Take ...?" windows.
- **The wheel:** an action that isn't on the screen must not use up the notch another one needs.
- **Two buttons for one held action:** keep both; letting one go must not stop the other.
- **`sdl3` crate:** `Scancode::from_name` panics on "Front", a name SDL knows and the crate doesn't. Use `bindings::key_named`.
- **Game fonts lack signs.** This one has no `[ ] \ ^ _ { | } ~ < >`, backtick or lone accents, so even a US keyboard showed "?". Test every
  key on many layouts: readable, not too wide, no two the same.
- **Dead keys:** Windows and macOS give the accent, Linux only the US sign for that place.
- **MacBooks:** "delete" is Backspace and there is no other. If Backspace is Back, a page with Clear needs an answer for that.
- **A report isn't proof:** one fix was reported and documented but an edit script had failed, so it was never in the code.

## 7. Testing

- `RE4_BIND="controller.reload=b;keyboard.reload=G,MouseMiddle;controller.aim_mode=toggle;controller.move=right_stick"` sets buttons for a run.
  `RE4_BIND_AT=F:...` does it at frame F. `RE4_SETTINGS=1` lets a test run read and write the settings file.
- `RE4_DEVICE=xbox|ps5|switch|deck`, `RE4_PLUG_DECK`, `RE4_PLUG_STEAM`, `RE4_GAMING_MODE=1`; `RE4_KEYS="W=Z,A=Q"` another keyboard layout;
  `RE4_MAC_KEYS=1` the Mac's delete key on a PC. `RE4_TEST_ITEM=F[:SET]` lays an item at Leon's feet at frame F, for the "Take ...?" window
  (set 1 a Green Herb, 2 a First Aid Spray; none: a grenade); `RE4_TEST_HP=F:N` sets his health.
- Every run hidden and muted (`RE4_HIDDEN=1`, `--mute`), Beginner, copied saves, one at a time.
- **Compare with the old build before building on top.** The same script on both: presses, player states and aim angles must be equal. The camera,
  the laser and far enemies vary between two runs of the *same* build too, so measure that first.
- Pictures: with nothing changed, prompts and help pictures must be equal in every pixel, pulsing text aside.

**Only a person can check:** which back button is which on a real Deck and an Elite pad; the feel of Toggle with the trackpad; Gaming Mode with
the real controls; real mouse side buttons; a MacBook's keyboard and two-finger click.

## 8. What changed for everybody

- Key names follow the keyboard's layout: the key where a US keyboard has W says Z on a French one.
- The first left click in play after closing one of the port's windows counts. v1.4.3 lost it.

## 9. Doing it in another port

1. List every action in play and in menus with its default on each device, and every place in the code that names a button.
2. Build the bindings module first, alone, with unit tests for swaps and the file.
3. Move all reading of input to it. **Stop there** until the comparison with the old build is equal.
4. Then Aim mode, prompts, the page, the help pictures. Don't release in between: buttons that don't match the prompts are worse than fixed ones.
5. Have someone who didn't write it review the code, then test on each machine.

`bindings.rs`, `glyphs.rs`, `marks.rs` and `customize.rs` carry over with other actions and measures. The input glue, Aim mode and the
picture's rows depend on the game. Mocks to start from: `build/mock/remapping/` (`overview.png`; the built screens in `built/`).

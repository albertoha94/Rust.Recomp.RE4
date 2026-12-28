# controls-art

Generator of the controls pictures, scheme icons and per-device glyphs (Xbox, PS5, Switch 2 Pro,
keyboard and mouse, Steam Deck) that the runner draws: `tools/re4-run/src/controls_art.rs`. The Steam Deck picture is
the mock's large layout (`d3.py` `deck_drawing`), with the shoulder actions of 2026-12-10, the right stick's zoom and the
right trackpad's aim (2026-12-18) and the left one's dodge (2026-12-19; their glyph is `grp.py` `pad_prompt`).

- `gen3.py <mock dir>` writes the mock the user approved on 2026-12-07 (`build/mock/controls/controls_mock.html`).
- `conv.py <mock dir> tools/re4-run/src/controls_art.rs` records the same drawings and writes them as Rust shape
  tables (rects, rounded rects, circles, polygons, labels; clipped regions are cut into pieces, strokes into quads).

  For each controller it writes the drawing alone and `..._SPOTS` (where the lines of its rows go), and once for all of them `ROW_GLYPHS` (every glyph a row can have) and
  `WIDTHS` (the words' widths in the mock). The rows and their lines are placed by the game, from the player's buttons: `tools/re4-run/src/controls_rows.rs`. Its unit test
  has a fingerprint of the approved pictures: with the default buttons they must come out the same, shape for shape. New words on a row: add them to `WORDS` in `conv.py`.

Both read `<mock dir>/font/font.json`, the game font's measurements cut from screenshots when the mock was made
(gitignored, like everything made from the game; never commit it). It is kept in the main checkout, in
`build/kept-controls-font/controls` and `controls-v2` (both give the same output). The files lie there directly, so copy one
of them to `<some folder>/font` and pass `<some folder>` as the mock dir. Before changing a drawing, run `conv.py` once: `controls_art.rs`
must come out unchanged. The drawings are traced from the user's references
(`~/.claude/ui/controller-refs`); no logos. Change the drawings here and run `conv.py` again; don't edit
`controls_art.rs` by hand.

Files: `lib2.py` (palette, primitives, keyboard / icons), `ps_ns.py` (PS5 and Switch 2 icons), `ps7.py` (PS5
picture), `grp.py` (the drawings' places for leader lines, the rows' glyphs), `d3.py` (Xbox, Steam Deck and Switch 2 pictures in their 3D view, the
large Deck drawing), `kbd2.py` (keyboard and mouse picture).

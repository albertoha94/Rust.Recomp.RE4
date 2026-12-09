import sys, os
sys.path.insert(0, os.path.dirname(__file__))
import lib2 as L
import kbd2
import ps_ns
import ps7
import grp
import d3
OUT = sys.argv[1]; L.init(OUT); ps_ns.install(); ps7.install(); grp.install(); d3.install(); d3.install_big()
BG = '#2b2620'
CROSS = {}

def overlay(fn):
    s = L.Svg(); r = fn(s); return s, r

def shot(base, svg=None, tag='', boxes=()):
    o = svg.svg("0 0 480 320", 960, 640, 'position:absolute;left:0;top:0') if svg else ''
    b = ''.join(f'<div class="box" style="left:{x}px;top:{y}px;width:{w}px;height:{h}px"><span>{n}</span></div>' for n, x, y, w, h in boxes)
    return f'<div class="shot" style="background-image:url({base})">{o}{b}<div class="tag">{tag}</div></div>'

def zoom(fn, base, vb, scale):
    """A crop of the proposed picture at the Steam Deck's scale (2.67 px per point)."""
    s = L.Svg(); fn(s); x, y, w, h = vb
    st = f'background:url({base}) {-x*scale}px {-y*scale}px/{480*scale}px {320*scale}px'
    return s.svg(f'{x} {y} {w} {h}', round(w*scale), round(h*scale), st)

def small(fn, vb, scale, bg=BG):
    s = L.Svg(); x, y, w, h = vb
    s.parts.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{bg}"/>'); fn(s)
    return s.svg(f'{x} {y} {w} {h}', round(w*scale), round(h*scale), 'vertical-align:middle')

frames = []
def frame(title, left, right, notes, side=''):
    frames.append(f'<div class="frame"><h1>{title}</h1><div class="pair">{left}{right}</div>'
                  f'<div class="bottom"><div class="notes">{notes}</div><div class="side">{side}</div></div></div>')

COMMON = ('<p><b>Grouped leader lines, same for every pad (the user&#39;s Xbox reference):</b> one line per cluster, not one per row. Top left: Aim (hold) over Ashley, label then glyph, one line from under the pair with a stub and a dot to each shoulder (trigger behind, bumper in front). Top centre: [View] Controls, one vertical line down to View. Top right: [RT] While aiming - Fire, one line down to the right trigger. Move / aim: its own line (horizontal from the left when the left stick is high, from below on the PS5, from above on the Deck). Bottom left: the three D-pad actions as one column (each glyph with its direction lit), a bracket on the glyphs&#39; right and one line to the D-pad. Right: the four face buttons as one column (A Action / Pick up, B Knife, X Reload, Y Inventory / Map, in the reference&#39;s A B X Y order), glyph then label, a bracket on their left and one line into the cluster. Lines: right-angled, 0.7 pt <code>ACCENT</code> 95 %, 1.3 pt <code>ACCENT_HI</code> dot on the button; the generator checks that no lines cross (none do). Same panel (400&times;282 pt at 40,30), title, game font, palette; drawing centred at x 240; all text between x 47 and 425. Menu and the right stick are unused by the game, so they get no row (the reference&#39;s Menu / R rows are dropped).</p>')

def pad_frame(dev, title, tag, notes, boxes=()):
    def pic(s):
        b = L.controller_picture(s, dev); L.notice_icon(s, dev); CROSS[dev] = b
    s, _ = overlay(pic)
    left = shot('src_1195.png', None, 'AS IS (today every controller gets this Xbox picture)')
    right = shot('base_1165_view.png', s, tag, boxes)
    z = zoom(pic, 'base_1165_view.png', [44, 168, 190, 104], 2.67)
    side = f'{z}<p class="cap">Left half at the Steam Deck\'s scale (2.67 px per point, 1280&times;800): legibility of the 12 pt labels and the lines.</p>'
    frame(title, left, right, notes + COMMON, side)

pad_frame('xbox', '1 &middot; Controls picture, Xbox controller', 'PROPOSED (Xbox, grouped lines)',
          '<p><b>Xbox (from the user&#39;s Xbox One reference, front and slightly above):</b> drawn in its 3D view at the PS5 drawing&#39;s level: stacked shoulder layers, a lighter top band (the top surface), the darker lower half, raised sticks (well, side, ring, cap), D-pad and face buttons with a visible side; lines end on the visible trigger / bumper surfaces. LT / RT drawn as tall upright fins behind and above '
          'the LB / RB bumper ledges (checked against xbox_help_grouped.webp), left stick high left, D-pad low left, right stick low right, View / Menu small in the middle, coloured Y X B A top '
          'right as today. The guide button is a plain dim circle (no logo). Move / aim comes straight in from the left; the D-pad line comes up '
          'from its column into the bottom of the D-pad.</p>')
pad_frame('deck', '2 &middot; Controls picture, Steam Deck', 'PROPOSED (Steam Deck)',
          '<p><b>Steam Deck (from the user&#39;s front-and-above photo):</b> <b>More life (asked):</b> a thickness strip under the whole body, grips with a lit upper edge and darker underside, L2 / R2 with a lit top face over the L1 / R1 bars (lit upper edge), a clear vent grille, volume rocker, jack, slot, LED and power on the top strip, the screen with a bevel, a dark gradient and a faint diagonal sheen (no content), trackpads as inset squares with a soft rim, View / Menu / STEAM / &middot;&middot;&middot; as small raised pills (no words), sticks with a lit ring and a shaded cap with a highlight (as the PS5), D-pad and face buttons with their side visible. <b>Larger (the user&#39;s choice):</b> 0.2 pt per photo pixel, 349 pt wide (x 65 to 415 of the 400 pt panel), centred; the labels moved above and below the drawing so they no longer limit its width. Above, left: [L2] Aim (hold) over [L1] Ashley, glyph then label, one line down the left with a stub to each shoulder. Top centre: [View] Controls, its line down through the top strip between the jack and the vents, then along under L1 to View. Above, right: While aiming - Fire [R2], straight down onto R2. Below, left: (L) Move / aim straight up to the left stick (it crosses the dim trackpad, which sits right under the stick), then the three D-pad rows as a column right under the D-pad with one line up. Below, right: the four face rows (label then glyph) as a column under the face cluster with one line up to A. Text spans x 44 to 416 and y 70 to 302; the title (y 44) and the HUD above the panel are clear. drawn in its 3D view at the PS5 drawing&#39;s level: stacked shoulder layers, a lighter top band (the top surface), the darker lower half, raised sticks (well, side, ring, cap), D-pad and face buttons with a visible side; lines end on the visible trigger / bumper surfaces. traced outline, <b>L2 / R2</b> as the raised parts on the top '
          'corners and <b>L1 / R1</b> as the bars in front of them, the vent strip and top buttons (dim), the screen as a plain dark panel (no '
          'content), D-pad far left, View above-right of it, sticks, trackpads below the sticks, STEAM / &middot;&middot;&middot; as plain dim pills '
          '(no words), Menu above the monochrome Y X B A. Aim (hold) = L2, Ashley = L1, Fire = R2. The left stick sits right beside the D-pad, so '
          'its row is under Controls at the top and its line comes down onto the stick&#39;s upper-right rim; the D-pad column sits right under the D-pad (glyph then label) and its line goes straight up '
          '(nothing under the D-pad but the grip). drawn larger, see below. Title kept "Controller".</p>')
pad_frame('ps5', '3 &middot; Controls picture, PS5 DualSense', 'PROPOSED (PS5 DualSense)',
          '<p><b>PS5 (from the user&#39;s DualSense front view with the shoulders on top):</b> its outline (straight top, grips flaring '
          'down and out), <b>L2 / R2</b> behind and higher, <b>L1 / R1</b> in front of them, the trapezoid touchpad (dim) between the Create / '
          'Options pills, the dark lower half, a D-pad of four pointed petals, round face buttons with their shapes in the accent '
          '(monochrome &#9651; &#9675; &#10005; &#9633;), both sticks low and side by side, the speaker dots, the PS button as a plain dim pill '
          '(no logo) and the mute slot (dim). Aim (hold) points at L2, Ashley at L1, While aiming - Fire at R2 (R1 is unused). Map by position: '
          'A = Cross, B = Circle, X = Square, Y = Triangle, View = Create. Lines stay right-angled (the reference&#39;s diagonal bends are its own '
          'style), each ending in a dot on its button. Move / aim comes up from below to the left stick (as the reference&#39;s L / L3); the D-pad line rises from its column and enters the left petal.</p>')
pad_frame('switch', '4 &middot; Controls picture, Nintendo Switch 2 Pro Controller', 'PROPOSED (Switch 2 Pro Controller)',
          '<p><b>Switch 2 Pro (from the user\'s front-and-above photo):</b> drawn in its 3D view at the PS5 drawing&#39;s level (stacked shoulder layers, a lighter top band, the darker lower half, raised sticks, D-pad and face buttons with a visible side; the light grey shoulder piece drawn dim with the connector strip on it). The shoulders seen from above: <b>ZL / ZR</b> behind and higher, '
          '<b>L / R</b> in front, the connector strip with its LED dots between them (dim); then the body: left stick high, D-pad low left, '
          'right stick low, X A B Y top right, Minus / Plus, Capture, Home and C (dim, unused). No logo is drawn. Aim (hold) points at ZL, '
          'While aiming - Fire at ZR, Ashley at L. Face buttons show their <b>printed letters at their real places</b> (X top, A right, '
          'B bottom, Y left) and the rows follow the <b>letter</b>: Action = A (right), Knife = B (bottom), Reload = X (top), Inventory / Map = Y '
          '(left); the face line enters at A. That is this SDL\'s default: <code>SDL_GAMECONTROLLER_USE_BUTTON_LABELS</code> = 1, so SDL\'s A is the '
          'button printed A. If the hint is set to 0 (positional) the rows must follow the Xbox positions instead.</p>')

# keyboard
def kb_asis(s): L.keyboard_asis(s); L.notice_icon(s, 'kbd')
def kb_new(s): CROSS['kbd'] = kbd2.keyboard_picture(s); L.notice_icon(s, 'kbd')
sa, _ = overlay(kb_asis); sn, _ = overlay(kb_new)
zk = zoom(kb_new, 'src_1165.png', [100, 96, 190, 104], 2.67)
frame('5 &middot; Controls picture, keyboard and mouse',
      shot('src_1165.png', sa, 'AS IS (redrawn from controls.rs; no screenshot of it)'),
      shot('src_1165.png', sn, 'PROPOSED (keyboard and mouse)'),
      '<p><b>Keyboard:</b> the keys carry their own names, so the action labels sit at the end of the lines without a badge. Lines are '
      '<b>vertical</b> from the keys up or down to staggered tiers (the left-most line is the tallest on top, the right-most the shortest '
      'below, so a label never runs over another line), and <b>horizontal</b> for the edge keys and the mouse. Esc and Tab join one line '
      '(Inventory / Map); W A S D share one line: a bus under A S D, with W joining it through the gaps between the keys; Shift\'s line drops into a bracket holding its three '
      'combinations, each with the second key as a keycap. Each mouse button and the mouse body get their own line to their row; the rows keep the small mouse glyph (its buttons have no name). Z X C '
      '(unused, dim today) are left out so the lines from A S D F can pass. The keys are drawn a little bigger (pitch 20 pt).</p>'
      '<p>Label text changes: "Turn around (aiming: dodge back)" &rarr; "Turn around" under "With Shift:"; "Inventory / Map (Esc too)" '
      '&rarr; "Inventory / Map" (the Esc branch shows it). Everything else as today.</p>',
      f'{zk}<p class="cap">Part at the Steam Deck\'s scale (2.67).</p>')

# scheme icons
kinds = [('kbd', 'Keyboard'), ('xbox', 'Xbox'), ('deck', 'Steam Deck'), ('ps5', 'PS5'), ('switch', 'Switch 2')]
def plate(k): return lambda s: L.notice_icon(s, k)
real = ''.join(f'<div class="ic">{small(plate(k), [428, 0, 52, 38], 2.67)}<p>{t}</p></div>' for k, t in kinds)
big = ''.join(f'<div class="ic">{small(plate(k), [428, 0, 52, 38], 6.5)}<p>{t} &times;6.5</p></div>' for k, t in kinds)
def menu_icon(k):
    s = L.Svg(); L.notice_icon(s, k); return s
mrow = ''.join(f'<div class="mi" style="background-image:url(base_menu_clean.png)">{menu_icon(k).svg("380 0 100 60", 350, 210, "")}</div>' for k, _ in kinds)
frames.append(f'''<div class="frame"><h1>6 &middot; Control-scheme icons (top right): keyboard, Xbox, Steam Deck, PS5, Switch 2</h1>
<div class="icons"><p class="cap">At the Steam Deck's scale (2.67 px per point), plate 44&times;30 pt as today:</p><div class="row">{real}</div>
<p class="cap">Enlarged:</p><div class="row">{big}</div><p class="cap">On the main menu's top right (&times;4):</p><div class="row">{mrow}</div></div>
<div class="notes" style="padding:0 24px"><p>All five are one accent shape (gradient <code>ACCENT_HI</code> &rarr; <code>ACCENT&times;0.7</code>) with the
details cut out in <code>ACCENT&times;0.18</code>, as notice.rs does. PS5: traced from the user's DualSense line art: the long flared grips, the trapezoid touchpad, the petal D-pad, four dots and the two
sticks side by side; no shoulder bumps. Switch 2: traced from the user's front photo of the Switch 2 Pro Controller: rounded body
with short wide grips, left stick high, D-pad cross low left, right stick low, four dots top right, minus and plus; no shoulder bumps, no logo. Units: the outlines
traced from those references (PS5_HALF from the line art; the PS5 help drawing uses the other, shoulders-on-top view / S2_HALF) at 0.205 pt per unit, about 34&times;24 pt.</p></div></div>''')

# glyph sheet
acts = [('Select / Action / Next', 'face', 'A'), ('Back / Quit / Skip / Knife', 'face', 'B'), ('Combine / Reload', 'face', 'X'),
        ('Inventory / Map', 'face', 'Y'), ('Help / Controls', 'sys', 'view'), ('OK / Pause', 'sys', 'menu'),
        ('Page / Mode (bar)', 'bump', None), ('Equip / Use (bar), Fire (rows)', 'pill', 'RT'), ('Aim (rows)', 'pill', 'LT'),
        ('Discard (bar), Ashley (rows)', 'pill', 'LB')]
devs = [('xbox', 'Xbox'), ('deck', 'Steam Deck'), ('ps5', 'PS5'), ('switch', 'Switch 2')]
def glyph(dev, kind, a):
    def f(s):
        if kind == 'face': L.face_prompt(s, dev, a, (7.5, 7.5))
        elif kind == 'sys': L.sys_prompt(s, dev, a, (7.5, 7.5))
        elif kind == 'bump':
            for i, p in enumerate(('LB', 'RB')): L.keycap(s, L.PILLS[dev][p], [1 + i * 19, 2, 17, 11], 10.0)
        else: L.keycap(s, L.PILLS[dev][a], [1, 2, 17, 11], 10.0)
    return f
tr = ''
for name, kind, a in acts:
    vb = [0, 0, 38, 15] if kind == 'bump' else ([0, 0, 19, 15] if kind == 'pill' else [0, 0, 15, 15])
    tr += f'<tr><td>{name}</td>' + ''.join(f'<td>{small(glyph(d, kind, a), vb, 4)}</td>' for d, _ in devs) + '</tr>'
frames.append(f'''<div class="frame"><h1>7 &middot; Button glyphs per controller (actions bar, prompts, rows) &times;4</h1>
<div class="sheet"><table><tr><th>Action (SDL button)</th>{''.join(f'<th>{t}</th>' for _, t in devs)}</tr>{tr}</table>
<div class="notes" style="width:640px"><p>Same shapes and sizes as today (disc 13 pt, bar pills 17&times;11, row pills 20&times;12); only the symbol
or the label changes per device:</p><ul>
<li><b>Xbox:</b> as today.</li><li><b>Steam Deck:</b> pills L1 R1 L2 R2; discs as Xbox (the Deck's A B X Y and View / Menu are the same).</li>
<li><b>PS5:</b> discs hold the shapes, drawn in <code>ACCENT_HI</code>: Cross (two 0.55 pt-wide bars at &plusmn;45&deg;, 5.2 pt long),
Circle (ring r 2.6 / 1.75), Square (4.6 pt frame, 0.9 pt), Triangle (outline, inner triangle in INK); Create = three short rays, Options = three lines;
pills L1 R1 L2 R2.</li>
<li><b>Switch 2 Pro:</b> letters as Xbox (SDL reports the printed letter, see frame 4), Minus / Plus discs, pills L R ZL ZR.</li></ul>
<p>Keyboard keycaps do not change.</p><p class="cap">In the mock the letters are the game's own glyphs cut from screenshots; "Z" is not in any
screenshot, so it is drawn with bars (the port's Label has it).</p></div></div></div>''')

css = '''body{margin:0;background:#0d0d0d;font-family:"Segoe UI",Arial,sans-serif;color:#e8e2d6}
.frame{width:1920px;height:1080px;position:relative;overflow:hidden;background:#1b1916;border-bottom:4px solid #000;box-sizing:border-box}
h1{margin:0;height:56px;line-height:56px;padding-left:20px;font-size:26px;font-weight:600;color:#fab870;background:#110f0d}
.pair{display:flex;height:640px}.shot{position:relative;width:960px;height:640px;background-size:960px 640px}
.tag{position:absolute;right:8px;bottom:8px;background:rgba(0,0,0,.75);color:#39e5ff;font:600 16px "Segoe UI",Arial;padding:3px 8px}
.box{position:absolute;border:2px dashed #39e5ff;box-sizing:border-box}.box span{position:absolute;left:-2px;top:-22px;background:#39e5ff;color:#000;font:700 14px Arial;padding:1px 6px}
.bottom{display:flex;height:380px;padding:12px 20px;box-sizing:border-box;gap:24px}
.notes{flex:1;font-size:15.5px;line-height:1.36}.notes p{margin:0 0 8px}.notes ul{margin:0 0 8px;padding-left:20px}
.side{width:560px}.side svg{display:block}
.icons{display:flex;flex-direction:column;gap:6px;padding:10px 24px}.row{display:flex;gap:26px;align-items:flex-end}
.ic{text-align:center}.ic p{margin:4px 0 0;font-size:14px;color:#bfb6a6}.mi{width:350px;height:210px;background-size:1680px 1120px;background-position:-1330px 0}
.cap{font-size:14px;color:#bfb6a6;margin:6px 0}code{color:#fab870}
.sheet{display:flex;gap:40px;padding:14px 20px}table{border-collapse:collapse;font-size:15px}
td,th{border-bottom:1px solid #3a342c;padding:4px 14px;text-align:left;vertical-align:middle}th{color:#fab870;font-weight:600}'''
html = f'<!doctype html><html><head><meta charset="utf-8"><title>RE4 port - controls picture with leader lines (mock)</title><style>{css}</style></head><body>{"".join(frames)}</body></html>'
open(os.path.join(OUT, 'controls_mock.html'), 'w', encoding='utf-8').write(html)
print('frames', len(frames), 'crossings', CROSS)

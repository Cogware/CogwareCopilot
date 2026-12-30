# The widget set

What exists, what is planned, and why the list stops where it does.

Most of LVGL's interactive widgets — slider, switch, checkbox, dropdown,
roller, textarea, keyboard — are out of scope: they assume a pointer and a
keyboard, and a dashboard has a finger. What a finger needs is any widget
being pressable and a way to swipe between screens, which is `touch` and
`pager` below rather than a catalogue of controls.

## Shipped

The three angular widgets share one sweep convention -- degrees clockwise from
twelve o'clock -- so an `arc`, a `scale` and a `needle` stacked in one node
agree about where a value sits without the scene file restating it.

| Widget | |
| --- | --- |
| `panel` | Solid rectangle. Also the grouping element: a transparent one draws nothing but still positions its children. Like a `label`, a `line` and a `polygon` it can carry a second, unlit colour and be switched between the two. |
| `pager` | A stack of pages, one showing. Each child is a page; swiping or a `touch` action turns it. |
| `menu` | A view onto one of the rig's menus: its rows, the selected one and the one being edited. The rig owns the values; the widget only says where they are drawn. |
| `frame` | An outline drawn just inside the node: a hairline by default, as thick as `width` says, with corners rounded by `radius`. |
| `label` | Text in the host's font or one it names, with integer magnification and alignment on both axes. |
| `image` | A still from the scene's image table, scaled nearest-neighbour. |
| `anim` | A GIF from the animation table, with play, pause, seek and speed. |
| `bar` | Horizontal or vertical fill against a track, in as many colour bands as the scale has. |
| `segbar` | The same reading as discrete cells, the way a vacuum-fluorescent panel shows it: colour bands fixed to the scale, colour optionally ramping across the cells, a brighter cell marking the reading, a say in which cells the reading lights at all, an optional profile cutting each cell to a curve, optional edges cutting both long sides of the bank to curves of their own, a say in how much of its cell an unlit one paints, a second axis setting how tall the lit cells stand, optional divisions breaking each cell into dashes on a grid shared right along the bank or into uneven dashes of each cell's own, a floor under how tall a lit cell stands, and an accent colour on every Nth cell. |
| `arc` | A ring filled between two angles, banded by the scale and optionally cut into countable segments with one of them marked. Every round gauge starts here. |
| `needle` | A pointer swinging over a sweep: a stroke, a tapering blade, an outline of your own or a picture, with a tail, a hub and a cap over the pivot. |
| `scale` | Tick marks around a dial's rim, with major divisions longer and thicker and, if asked, a number inside each. |
| `ruler` | The same marks along a straight edge, for graduating a bar. The first mark starts on the near end of the box and the last ends on the far one, each at its full width. It can number its marks, carry marks at values of its own with text beside them, draw a spine, and follow a named bar so that its places are the bar's. |
| `bezel` | A ring shaded like turned metal, for the rim of a mechanical dial. |
| `dial` | A round face shading from its centre to its edge, with the shadow its rim casts on it. |
| `odometer` | A number on counter wheels that roll and carry, darkening where each wheel curves away. |
| `metal` | A brushed metal surface, filling the box or an outline listed in `points`, with corners rounded by `radius`. |
| `sweep` | A `segbar` laid along a path: cells that climb a diagonal or turn a corner, lighting in order. |
| `roundrect` | A panel with rounded corners, or an outline listed in `points` with them. A `panel` given a `radius` or `points` is one. |
| `led` | A telltale lamp: on, off, or dim, with a lit colour and an unlit one, as a plain rectangle, a shape of its own, or carrying one of the built-in symbols, words, and a printed border. |
| `line` | A polyline through listed points, given as fractions of the box so a curve survives a change of screen, optionally ramping colour along its length. |
| `chart` | A series across the box, as a trace or a filled area, optionally tracking a reading as it arrives and colouring by value and by age. |
| `sevenseg` | Digits drawn from the seven bars a real display has, unlit segments included, with a decimal point, an optional fixed number of cells, an optional block behind each digit with square or rounded corners, and a say in how thick, how far apart, how wide and how slanted the digits are. |
| `gradient` | A fill ramping between two colours, down or across. |
| `grid` | Lines ruled across the box, for the etched grid a real panel's glass carries: every `pitch_x` and `pitch_y` pixels, or into a number of equal `columns` and `rows`. `columns` or `rows` above 0 takes the place of that axis's pitch and places every line from the box's size, so a ruling of sixteen rows is sixteen rows at any size, where a pitch is whole pixels and drifts when the scene is rescaled. The first line is on the box's own edge and none is drawn on the far one. |
| `reflection` | A shiny surface that throws back whatever is beside it, live: a glossy shelf that mirrors it, or thick glass that shows it a second time. See *A shiny surface*. |
| `polygon` | A filled shape through listed points, even-odd so a notch stays a notch, with corners rounded by `radius`. |
| `fps` | The rate the toolkit is drawing at, as text, placed by the scene rather than painted over it. See below. |

## Planned

Nothing outstanding. The display half of LVGL's catalogue is covered; what
remains in the list below is out of scope rather than merely unwritten.

There is no icon widget. A lamp carries one of a short list of symbols -- see
*Symbols on a lamp* -- and a symbol the list does not have is the lamp's own
outline: a chevron is seven points, and a scene that can say so needs no
symbol set that tries to hold everything.

`segbar`'s bands run from the top of the scale down, which is what a
tachometer, a temperature gauge and a boost gauge all want. A tank is the
exception -- low is the bad end -- and reads better as a telltale beside the
gauge than as an inverted band inside it.

## Antialiasing

Off by default, so a scene written before the setting existed renders exactly
as it did. Switched on for the whole scene with a top-level key, and for any
one widget -- either way -- with the same key on the widget, which its
children inherit:

```json
{ "width": 800, "height": 480, "antialias": true,
  "root": { "type": "panel", "rect": [0, 0, 800, 480], "children": [
    { "type": "needle", "rect": [40, 40, 200, 200], "value": 0.6 },
    { "type": "sevenseg", "rect": [300, 40, 120, 60], "text": "88", "antialias": false }
  ] } }
```

What it changes: the edges of a `needle`, a `scale`'s ticks, an `arc`, a
`line`, a `chart`'s stroke and the top of its fill, a `polygon`, a
`roundrect`'s corners, the leading edge of a `bar`, and the cell boundaries of
a `segbar`. Those last two are the reason a slow sweep moves smoothly and a
row of twenty cells in a box that does not divide by twenty looks even: the
cell edges land where the arithmetic put them, to a fraction of a pixel, and
the pixel each edge falls in is blended by how much of it the cell covers.
A `segbar` with no gap between its cells keeps whole-pixel edges even when
antialiased, because two blended edges meeting in one pixel leave a faint
seam, which is worse than the pixel of unevenness it would replace.

It also changes text and the `sevenseg`. A glyph is blended by how much of
each pixel it covers, which the compiled-in Hack faces and anything `fontconv`
writes by default record. A glyph magnified by `scale` is no longer a grid of
squares: its diagonals are drawn as diagonals and its corners rounded, while
an upright or level stroke keeps the hard edge it had. That holds for a
one-bit font as well, so the 5x7 host face at `"scale": 4` is the case that
gains most; at scale 1 a one-bit font has nothing to blend and is unchanged.
Text is never moved or widened by any of this: each glyph stays inside the
cell it was drawn in. The bars of a `sevenseg` get pointed ends that meet at
a mitre with a hairline between them, in the same cells and at the same
thickness, and the decimal point stays square.

Everything else with a straight, pixel-aligned edge -- `panel`, `frame`,
`image`, `anim`, `led`, `gradient`, `grid`, `ruler`, and the digits of an
`odometer` -- is drawn as before.

Blending needs the pixel underneath. A surface that can be read back
(`row_mut`, which every memory-mapped framebuffer has) blends; one that cannot
gets the pixels that are at least half covered written solid and the rest
left alone -- the aliased picture rather than a wrong one. The cost is a few
samples per edge pixel, paid only along the edges of the shapes listed above.

## Leaning

Any widget but a `needle` takes `"lean"`: whole degrees, up to 60 either
way, positive tipping its top to the right.

```json
{ "type": "segbar", "rect": [450, 60, 300, 60], "lean": 20, "segments": 16 }
{ "type": "sevenseg", "rect": [450, 280, 300, 110], "lean": 10, "text": "128" }
```

The widget is drawn upright and each row of it is slid sideways, so a bank's
cells become parallelograms, digits and text become italic, and nothing has
to be taught how. The room for the slide is taken out of the width: the
widget stays inside its `rect`, which is still the box it damages, is
snapped by and is picked with. With antialiasing on, the part pixel at each
end of a row is blended, so a leaning edge is smooth. A widget's children
stand as they are unless it says otherwise.

### Leaning a group

`"lean_contents": true` beside a `lean` leans everything inside the widget
with it, as one picture:

```jsonc
{ "type": "panel", "rect": [690, 30, 280, 360], "lean": 12, "lean_contents": true,
  "children": [
    { "type": "frame",  "rect": [0, 0, 190, 360], "color": "#35f08a", "width": 3 },
    { "type": "segbar", "rect": [24, 24, 60, 312], "name": "fuel", "vertical": true },
    { "type": "ruler",  "rect": [84, 14, 100, 336], "follows": "fuel",
      "marks": [ { "at": 0, "text": "E" }, { "at": 1, "text": "F" } ] } ] }
```

The contents are laid out upright, as if the group did not lean, in the
left of its box: the lean takes its room out of the width exactly as it does
for one widget, the height times the tangent of the angle, and nothing
inside is drawn past the group's box. So the box is that much wider than
the gauge in it; here 360 tall at 12 degrees takes 77 pixels, leaving 203
for a frame 190 wide. A child with a `lean` of its own leans further inside
the leaning group.

A change to anything inside a leaning group repaints the whole group. Keep
one to the size of the instrument it tilts, not the size of the screen.

## Rotating

Any widget takes `"rotate"`: whole degrees clockwise, up to 360 either way,
about the middle of its `rect`.

```jsonc
{ "type": "label", "rect": [465, 210, 160, 30], "text": "BOOST PSI", "rotate": -90 }
{ "type": "panel", "rect": [40, 120, 420, 170], "rotate": -20, "rotate_contents": true,
  "children": [
    { "type": "segbar", "rect": [20, 50, 380, 60], "name": "idle", "segments": 10 },
    { "type": "ruler", "rect": [0, 10, 420, 100], "follows": "idle", "flip": true } ] }
```

The widget is drawn level into a picture of its own, haze, shadow and all,
and the picture is turned onto the screen; so every kind turns, and a new
kind will without being taught to. `rect` is the box before it is turned,
and is what the editor outlines and drags and what a touch is matched
against. What is turned may well land outside it: a long bank turned a
quarter stands above and below its box. Quarter turns move whole pixels and
are exactly as sharp as the widget was. At any other angle each pixel is
taken from between four, which softens print a little; with antialiasing off
it is the nearest one, and edges stay hard.

`rotate_contents` turns everything inside the widget with it, as one picture
that ends at the widget's box and its haze. Use it for a bank and the ruler
that follows it: turned one by one they would each turn about their own
middle and come apart. A widget may both lean and rotate; it leans first.

The picture takes four bytes a pixel, held from when the scene loads. One of
more than 524288 pixels, 1024 by 512 say, is not made, and the widget is
drawn as it stands. A change to a turned widget redraws only the part that
changed and repaints the box round where that part lands.

In the editor it is **Rotate** in the Layout section, with **Rotate
contents** beside it on a widget that has something inside. A shadow turns
with the widget, so it falls the way the light would have thrown it before
the turn. `examples/turned.scene` draws all of this.

## Cutting contents to an outline

`"clip": true` on any widget draws its children only inside its own shape:
the `points` of a `polygon`, a `roundrect`, a `metal` or a `led`, the
rounded corners of a `roundrect` or a `frame`, and otherwise its box.

```jsonc
{ "type": "polygon", "rect": [30, 30, 440, 360], "color": "#06120c", "radius": 14, "clip": true,
  "points": [[0.14, 0], [0.86, 0], [1, 0.32], [1, 1], [0, 1], [0, 0.32]],
  "children": [
    { "type": "grid", "rect": [0, 0, 440, 360], "pitch_x": 22, "pitch_y": 22, "color": "#1c5a36" },
    { "type": "sevenseg", "rect": [80, 110, 280, 130], "text": "128", "haze": 8 } ] }
```

The ruling is one `grid` covering the plate's box and stops at the plate's
sloping shoulders, whatever is behind the plate. Everything a child draws is
cut, its haze and its shadow included, and so is everything inside the
child. The cut is by whole pixels: a pixel is inside when its centre is,
which is where the shape's own fill ends with antialiasing off, so an
antialiased shape keeps its own soft edge outside what it holds. A widget
that both leans its contents and clips them cuts them to its leaning shape.

In the editor both are in a widget's Layout section once it has something
inside it: **Lean contents** and **Clip contents**. Add > Ready-made has a
ruled plate that clips and a leaning bar gauge. `examples/held.scene` draws
all of this.

## Haze, soft shadows and a sunk edge

Three things any widget can carry, which between them are most of what makes
a flat panel read as layers behind glass:

```json
{ "type": "sevenseg", "text": "88", "color": "#d8ffe6", "ghost": "#124a2c",
  "haze": 9, "haze_strength": 0.9 }
{ "type": "label", "text": "TWIN TRIP", "shadow": 3, "shadow_blur": 3 }
{ "type": "roundrect", "background": "#0b3320", "radius": 3, "sunk": 8 }
```

- `haze` is how far, in pixels, a soft glow spreads round whatever the
  widget has lit; `haze_strength`, 0 to 1 and 0.6 unless given, is how strong
  it is against the widget. Each part glows in its own colour and by how
  bright it is, so a lit cell hazes and an unlit one beside it does not, and
  a lamp gains its haze as it comes on. It is drawn under the widget and over
  what was drawn before it, so something printed in front of a display hides
  the haze behind it as the real thing does.
- `shadow_blur` softens the edge of a `shadow` over that many pixels. On
  lettering or a frame drawn over a display, a short soft shadow is what
  lifts it off the display.
- `sunk` shades the inside edge of the widget that many pixels deep, darkest
  on the sides nearest the scene's `light_from`, with a thin bright line on
  the sides away from it: a window cut in a thicker face. `sunk_color` is the
  shade, black at three quarters unless given. It is drawn over the widget
  and everything in it. Against a black window only the bright line shows;
  give the window a little colour for the shade to show against.

- `haze_only` draws the haze and not the widget: light lying on a surface
  with nothing there to have cast it, such as a lamp's on the shelf below.
- `haze_color` casts the haze in that colour instead of the colours of what
  casts it. It is still only as strong as each part is bright, so a dark
  cell still gives off none. Pale green digits with `"haze_color": "#00ff44"`
  have the purer green fringe a fluorescent display has behind its glass.
- `haze_core`, 0 to 1, gathers the haze in against what casts it: the light
  against the shape is kept and the rest is held down to what is left, so
  at 0.8 the outer haze is a fifth as strong. A wide `haze` with a high
  core is a bright edge with a long faint tail, which with `haze_color` is
  one widget doing what would otherwise take the widget and two copies of
  it drawn haze-only. It costs nothing a frame: it is worked into the kept picture.
- `spill` is a second, wide wash of light round the widget's box, that many
  pixels out, `spill_strength` strong (0.3 unless given) and in
  `spill_color` or else the widget's own lit colour. The strength runs from
  0 to 2. Up to 1 it scales the whole wash. Past 1 nothing can be brighter
  than the light itself, so the wash is not multiplied, which would clip it
  flat near the box and leave a visible edge where the flat part ends: its
  faint outer part is lifted towards the brightest part instead, and at 2
  the wash is half again as bright at the box's edge and twice as bright in
  its tail. It is worked out
  exactly, as a plain rectangle's haze is, so it needs no memory at any
  spread. A lamp's follows its `level`, and so its binding: the wash on the
  plate round a tell-tale comes and goes with the tell-tale, with no second
  widget bound to the same thing. On anything else it is always there, which
  with a `spill_color` is how a dark window glows with what is in it.

```json
{ "type": "label", "text": "TWIN TRIP", "color": "#e6fff0",
  "haze": 14, "haze_strength": 0.9, "haze_core": 0.7, "haze_color": "#00ff44" }
{ "type": "led", "symbol": "turn_left", "color": "#35f08a", "off": "#0b1f13",
  "haze": 8, "spill": 90, "spill_strength": 0.35, "bind": { "indicator": "TURN_LEFT" } }
```

In the editor these are **Haze colour**, **Haze core** and **Light spill**
in a widget's Light and depth section. `examples/light.scene` draws them.

The haze of a plain rectangle, a `panel` or a `led` with no symbol, is
worked out exactly and needs no memory: that is the one to use for a pool of
light. Everything else's haze, and a soft edge, is a true blur. The widget is
drawn once into a small picture of what it lights, the picture is blurred,
and it is blended back under the widget, so the glow of a hairline, a row of
digits or a bank of cells is as smooth as a rectangle's at any spread up to
200 pixels, strongest at the shape and gone at the spread.

The picture is kept until the widget changes, so a haze on something still
costs one blend a frame and nothing more. A widget that can say which part
of itself a change touched -- a bank its cells, a readout its digits, a dial
its wedge -- has only that part of the picture drawn and blurred again, with
the blur's reach round it; one that cannot is drawn and blurred whole each
time it changes. Past a spread of 7 the
picture is made smaller than the widget, by a quarter of the spread, so a
wide haze is no dearer than a narrow one. The picture reaches the spread
past the widget's box and no further, so a pointer whose pivot puts it
outside its box hazes only as far as that.

The pictures are the tree's own memory, taken when a widget is given its
haze or changes size and never while a frame draws: four bytes a cell kept,
and eight a cell of working store as large as the largest picture.
`Tree::glow_memory` says how much a scene holds. One picture is at most
`MAX_GLOW_CELLS` cells, a widget too large for that being drawn coarser, and
all of them together at most `GLOW_CACHE_CELLS`; a widget past that shares
one picture with the others past it, and is blurred again whenever it is
painted after one of them. A haze needs a surface that can blend, which is
one that declares `Caps::READ_BACK`. One that cannot shows only where the
haze is more than half strength, so a haze or a soft shadow under half
strength is not drawn for it at all, and costs it nothing.

## Binding to a gauge

A widget can say what it *shows*, not only what it looks like at one authored
value. The gauge is one from the bus spec's table -- `RPM`, `CLNT`, `MAP`,
`BAT_VOL`, `FUEL_LEVEL`, and so on, spelled the way the table spells them --
and the range says how a reading maps onto the widget:

```json
{ "type": "segbar", "rect": [212, 350, 1400, 500], "value": 0.0,
  "bind": { "gauge": "RPM", "min": 0, "max": 8000 } }
{ "type": "sevenseg", "rect": [600, 80, 400, 200], "text": "0",
  "bind": { "gauge": "CLNT", "unit": "°F", "decimals": 0 } }
{ "type": "needle", "rect": [40, 40, 400, 400], "value": 0.0,
  "bind": { "gauge": "MAP", "unit": "psi", "min": -15, "max": 30 } }
```

`bar`, `segbar`, `arc`, `needle` and `led` take the reading as their 0..1
fraction: `min` maps to empty and `max` to full, and `max` is required, because
a tachometer with no range is pinned full from one rev per minute. `label` and
`sevenseg` take it as text, formatted to `decimals` places and space-padded on
the left to `pad` characters, so a three-cell speedo reads `  7` rather than
`7  `; there `min` and `max` are optional and only describe the span the
editor's preview values sweep.

`unit` is optional. Without it the reading is in the gauge's own unit (kPa,
°C, km/h, V ...); with it the reading is converted first, and it has to be a
unit of the same dimension -- `"unit": "psi"` on `RPM` fails to build. Plain
keyboard spellings work: `F`, `C`, `lambda`, `kph`, `us`.

`divide` and `offset` are the arithmetic between the unit and the widget:
the reading becomes `reading / divide + offset`. They are what stops a
display needing code for the two things every dashboard does anyway:

```json
{ "type": "sevenseg", "text": " 0",
  "bind": { "gauge": "RPM", "divide": 100, "pad": 2 } }
{ "type": "needle",
  "bind": { "gauge": "MAP", "unit": "psi", "offset": -14.7, "min": -15, "max": 30 } }
```

The first is a tachometer whose face is printed `x100 r/min`: the bus carries
3500 and the cells show 35. The second is a boost gauge, which reads zero at
atmospheric rather than 14.7. The division happens before the offset, so an
offset is in the units the reader actually sees, and both happen before
`min`/`max` -- a range is written in what the widget shows. `divide` defaults
to 1, `offset` to 0, and a `divide` of 0 stops the scene from building.

### On or off at a reading

A lamp is lit or it is not, and whether a widget shows at all is the same
kind of question. `on_from` and `on_to` say which shown values count as on,
both ends included, in place of a range to dim along:

```json
{ "type": "led", "symbol": "warning",
  "bind": { "gauge": "RPM", "on_from": 6500 } }
{ "type": "led", "symbol": "oil",
  "bind": { "gauge": "OIL_PRES", "unit": "psi", "on_to": 8 } }
{ "type": "label", "text": "ECO",
  "bind": { "gauge": "RPM", "property": "visible", "on_from": 1200, "on_to": 2400 } }
```

The first is a shift light, the second lights when the pressure falls to 8
psi or under, and the third shows only inside a band. `unit`, `divide` and
`offset` apply first, so a threshold is written in what the driver would
read. A switch needs no `min` or `max`, and an `on_to` below its `on_from`
stops the scene from building.

### A scale that bends

`min` and `max` are one straight run. A tachometer that gives its first
thousand revs a quarter of its cells, so idle can be read to a hundred, is two
runs, and `stops` says where they meet:

```json
{ "type": "segbar", "rect": [212, 350, 1400, 500], "segments": 40,
  "bind": { "gauge": "RPM", "stops": [[0, 0], [1000, 0.25], [7000, 1]] } }
```

Each stop is a shown value and the fraction of the scale it sits at, with a
straight run between one and the next: here ten of the forty cells cover the
first thousand and the other thirty take two hundred revs each. The values
must climb and the fractions must not fall, there must be at least two, and
the first and last are the ends of the scale, so `min` and `max` are not
written beside them. Like `min` and `max` they are in what the widget shows,
after `unit`, `divide` and `offset`.

A gauge the table does not have, or a bind on a widget that shows nothing
(`panel`, `frame`, `grid`...), stops the scene from building. That is the
point of resolving at build time: a typo fails on the desk, not in the car.

`bind` and `animate` can sit on the same widget. A display applies bindings
after ticking the animations, so live data wins wherever the gauge has a
reading and the animation carries on wherever it does not -- which is what
lets one file demonstrate itself in the simulator and read the engine in the
car. The authored `value` or `text` is what shows before the first frame
arrives.

Two scene-level keys go with this. `"node"` is the CAN address of the display
the scene is for -- `1` or `"0x01"`, never `0x00` (the gateway) or `0xFF`
(everyone) -- and `"shape": "round"` marks a panel whose corners are behind a
bezel, so a preview can mask them.

## A bank has two axes

`value` says how far along its scale a `segbar` has got, and so how many cells
light. `height` says how far up their envelope the lit ones stand, and defaults
to 1.0 -- every lit cell at full height, which is a plain segmented bar and
what every scene written before the field existed draws.

Two axes because the instrument this replicates has two. Its columns light
left to right with the revs, and their height is boost: the top row is full
boost, which is the detail that makes it odd and worth copying properly. Both
can be bound at once, and a `bind` may be an array to say so:

```json
{ "type": "segbar", "rect": [212, 350, 1400, 500], "segments": 40,
  "profile": [0.3, 0.45, 0.6, 0.75, 0.9, 1.0, 0.95, 0.8],
  "bind": [
    { "gauge": "RPM", "min": 0, "max": 7000 },
    { "gauge": "MAP", "unit": "psi", "min": 0, "max": 20, "property": "height" }
  ] }
```

`property` names the axis a block drives -- `value`, `height`, `text`,
`visible` or `lit` -- and is only needed when it is not the widget's own: a
bar has one axis and never needs it. Asking for an axis a widget does not have (`height` on a `bar`)
stops the scene from building rather than doing nothing quietly.

The envelope and the axis multiply: a cell reaches `profile[i] × height` across
its box. A `profile` alone is the shape printed on the lens, and `height` is
how far up it the reading stands.

### A floor under the height, and dashes of a cell's own

```jsonc
{ "type": "segbar", "rect": [212, 350, 1400, 500], "segments": 40, "gap": 6,
  "height_min": 28, "div_gap": 3,
  "dashes": [[14, 9, 12, 20, 8], [10, 16, 9, 9, 14, 12], [18, 8, 11, 15]] }
```

- `height_min` is the least a lit cell stands, in pixels, however low
  `height` goes: a tachometer whose columns show at least their first dashes
  with no boost at all. A cell whose envelope is shorter than the floor
  stands all of its envelope and no more. On a bank cut to `edge_near` and
  `edge_far` the floor is measured between the two edges down the middle of
  each cell.
- `dashes` cuts a cell into uneven pieces, from the base outwards, where
  `divisions` cuts every cell on one even grid. The numbers are lengths in
  any one unit: only their proportions matter, and the dashes always fill
  the cell with `div_gap` pixels of dark between them, so the same list
  serves a rescaled scene. One list (`"dashes": [3, 1, 2]`) is every cell's.
  A list of lists gives the first cell the first list, the second the
  second, and starts again when the lists run out, which is how columns
  that do not line up with their neighbours are drawn from three or four
  patterns. Up to 64 dashes in a list and 256 lists. A bank with `dashes`
  ignores `divisions`.
- A dash is lit or it is not, as a division is: it lights when the height
  reaches its middle. Dashes that would be thinner than a pixel leave the
  cell solid.

In the editor these are **Least cell height** and **Dash lengths** under
Shape; the lists are typed on one line with a `/` between them, as
`14 9 12 20 8 / 10 16 9 9 14 12`. `examples/dashed-bank.scene` draws both,
with a scale on its cells and marks that are round or measured down their
middles.

### Cells in groups

`"group": 5` stands a bank's cells in fives, with `group_gap` pixels between
one five and the next in place of the ordinary `gap`: three times the `gap`
unless given. The last group is whatever is left over. Every cell keeps the
same width, a little less than it would have without the wider gaps, and
lights in its turn, so a group is a way of spacing cells and never uses one
up as a blank.

```json
{ "type": "segbar", "rect": [40, 60, 620, 220], "name": "revs",
  "segments": 30, "gap": 4, "group": 5, "group_gap": 16 }
```

A ruler that `follows` the bank knows where the groups are: a mark for a
value stands beside the cell that value has reached, and one that falls
exactly between two groups stands in the middle of the gap between them. In
the editor they are **Cells in a group** and **Gap between groups**, in the
bank's Shape section. `examples/grouped-bank.scene` draws it.

## Touch

Any widget can be something a finger presses. A `touch` block says what
pressing it asks for, and sits beside the geometry:

```json
{ "type": "roundrect", "rect": [248, 366, 64, 48], "radius": 8,
  "touch": { "action": "menu", "menu": "display", "button": "centre" } }
```

| `action` | | |
| --- | --- | --- |
| `page` | `pager`, `to` | Turn a pager. `pager` names one; left out, it is the nearest one around this widget. `to` is `"next"`, `"prev"`, a page's name, or an index. |
| `menu` | `menu`, `button` | Press `up`/`down`/`left`/`right`/`centre` on one of the rig's menus. |
| `mode` | `mode` | Ask the bus to put every display into a drive mode, by the name the rig lists it under. |
| `emit` | `name` | Hand a name to the host, which decides what it means. |

Only `page` happens inside the toolkit. The rest name something it does not
own — the menus live on the rig, the mode lives on the bus — so `Scene::touch`
returns them as a `scene::Event` and the host acts. A hit walks up from the
topmost widget under the finger, so a label inside a button still presses the
button.

The host turns its panel into gestures with `input::Recognizer`, which takes
`Touch` samples and gives back a `Tap`, a `Swipe`, a `Press`, a `Hold` or a
`Release`. The simulator feeds it the mouse: click to tap, drag to swipe.

A widget with a `touch` block is drawn lighter while a finger is on it, and
one that turns a pager to a named page stays a little lighter while that page
is up, so a row of them reads as tabs. Both need a `background` to lighten.

A `menu` widget answers a finger itself. `"row": 64` makes its rows that tall
and `"steppers": true` puts a minus and a plus beside every value: a tap on
one steps it, a finger held there keeps stepping, and a tap on an action's row
fires it. The scene reports `Event::MenuTap` and the host passes it to
`scene::tap_menu` with the menu it names.

Two action names mean the same to every host: `mode <name>` asks for that
drive mode (`Menu::take_mode`) and `settings reset` puts every setting back
(`menu::RESET`). The odometer has five, drained by `Menu::take_odometer`:
`trip a reset`, `trip b reset`, `odometer clear`, `odometer save`, and
`odometer set`, which sends the sum in kilometres of every number row whose
name starts with `odometer`. A number takes a `"unit"` to draw after it. A host that wants
a rig's own rows to outlast the power writes them with `menu::values::write`
and reads them back at the next start.

## Pages

A `pager`'s children are pages and only one is visible, so a page turn costs
the damage a change of visibility costs and the compositor, the hit test and
the transitions all learn nothing:

```json
{ "type": "pager", "rect": [0, 0, 480, 480], "name": "pages",
  "axis": "horizontal", "page": 0, "wrap": false, "swipe": true,
  "children": [
    { "type": "panel", "rect": [0, 0, 480, 480], "name": "drive", "children": [] },
    { "type": "panel", "rect": [0, 0, 480, 480], "name": "trip",  "children": [] }
  ] }
```

`axis` says which swipes turn it; dragging the page away brings the next one
on, so left and up advance. `wrap` is off by default, because a driver who has
reached the end of four screens is better told so by nothing happening than by
landing back at the start without knowing it. `swipe` off leaves the pager to
its buttons. A `page` past the last one opens on the first, since a blank
screen is the one thing a cluster must never do by accident.

`"slide": 180` has the page arriving slide in over that many milliseconds
instead of cutting to it.

This is not a mode change. The bus is not told, no scene file is swapped, and
the other displays carry on with what they were showing — it is one screen
choosing which of its own faces to put up. A mode change is the rig's job and
is still `"transition"` in the `.rig` file. Pagers nest, and the innermost one
under the finger answers first. `examples/touch.scene` is four pages -- the
engine, the trip, the GPS and the display's own settings -- with a menu driven
by buttons and a row of tell-tales over all of them. Open it with
`examples/touch.rig`, which owns the menus and the pins; both are in the
editor under File > Examples.

## Tell-tales

The bus spec packs sixty-four dashboard lamps into two bitfield gauges. A
widget binds to one by name and never has to know which bank or which bit:

```json
{ "type": "led", "rect": [186, 44, 24, 24], "color": "#f85149",
  "level": 0.0, "glow": 0.12,
  "bind": { "indicator": "OIL_PRESSURE" } }
{ "type": "image", "rect": [186, 44, 24, 24], "image": 0, "visible": false,
  "bind": { "indicator": "LOW_FUEL", "property": "visible" } }
```

`level` lights the lamp from `off` towards `color`. `off` defaults to `color`
scaled by `glow`, which is what a scene naming only a `glow` has always drawn;
naming it outright is how a lamp gets an unlit colour that is not simply a
darker version of its lit one -- a grey lens over an amber bulb is *paler* when
it is out, which no multiplier can reach.

Lit is 1 and out is 0, so no range is needed. The binding subscribes to the
bank as an ordinary gauge — `Scene::wanted` needs to know nothing about lamps
— and an unset bank leaves the widget as authored, because "the server has not
said" is not "every lamp is out". A reading that stops arriving does the
same: `Scene::apply_gauges` puts the widget back as authored on the frame its
reading goes. A name the spec does not have, or naming
both an `indicator` and a `gauge`, stops the scene from building. The names
are `cogware_can::indicators::ALL_INDICATORS`.

`"property": "visible"` is the second form and the one a real cluster uses: a
printed symbol appears rather than a rectangle brightening. It works on any
widget, bound to a lamp or to a plain gauge, and anything at or past halfway
shows. On a panel it hides everything inside, which is how a warning banner
with its own icon and text is authored. Do not put it on a pager's page — the
pager owns that flag and wins the moment the page turns.

## Lit and unlit

A lamp has two colours and they are picked separately. `color` is the lamp
lit; `off` is the lamp out, and `"off": "#00000000"` is a lamp that is not
there at all until it comes on. A scene that names only `glow` gets `color`
scaled by it, which is the quick way to a dim version of the same hue. The
editor shows both as **Lit colour** and **Unlit colour**, and offers
**Unlit brightness** only while the unlit colour is still the derived one.

### Print that lights

A `label`, a `line`, a `polygon` and a `panel` or `roundrect` take the same
pair. `off` gives the widget a second colour for when it is not lit, and
`"property": "lit"` on a binding switches between the two:

```jsonc
{ "type": "label", "rect": [40, 40, 200, 40], "text": "CRUISE", "font": "hack-bold-32",
  "color": "#35f08a", "off": "#0b2a18",
  "bind": { "indicator": "CRUISE_ON", "property": "lit" } },
{ "type": "polygon", "rect": [40, 110, 70, 50], "color": "#35f08a", "off": "#0b2a18",
  "points": [[0, 0.5], [0.45, 0], [0.45, 0.28], [1, 0.28], [1, 0.72], [0.45, 0.72], [0.45, 1]],
  "bind": { "indicator": "TURN_LEFT", "property": "lit" } },
{ "type": "line", "rect": [40, 190, 300, 30], "width": 3, "color": "#e6fff0", "off": "#12301a",
  "points": [[0, 0.5], [1, 0.5]],
  "bind": { "gauge": "RPM", "property": "lit", "on_from": 6500 } }
```

- `color`, or a panel's `background`, is the widget lit, and `off` is it
  out. A binding to `lit` with no `off` goes to the same hue a quarter as
  bright, which is the quick way to a dim version as a lamp's `glow` is.
- `lit`, true unless given, is which of the two the widget shows when no
  data is arriving. It means nothing on a widget with neither an `off` nor
  a `lit` binding, which has one colour as it always had.
- The binding is a switch: a fraction at or past halfway is lit, and
  `on_from` and `on_to` say where that is on a gauge. An indicator needs
  neither. A label can be bound twice, once for its text and once for `lit`.
- An unlit `line` is `off` from end to end; lit, it keeps its `color_to`.
- A haze follows the colour shown, so print that is out gives off as little
  light as its unlit colour has, and print that is `haze_only` is a glow
  that comes and goes.

The widget holds whichever colour it is showing, so drawing it costs what a
one-colour widget costs; the two are exchanged, and the widget repainted,
only when the binding crosses from one side to the other. This is not a
`led` with a `legend`: a lamp is a box that lights with print on it, and
this is the print itself, in any font, on whatever is behind it.

In the editor a label, line, polygon or panel has **Add unlit colour** in its
Appearance section. With one, its colour is headed **Lit colour**, and it
gains **Unlit colour**, **Lit** and **Remove unlit colour** there and **Lit
or unlit** under Data to pick the reading that switches it.
`examples/lit-print.scene` draws each kind lit and out.

## Symbols on a lamp

`symbol` puts a dashboard symbol on a `led`, drawn as large as fits and
centred:

```json
{ "type": "led", "rect": [40, 20, 64, 64], "symbol": "high_beam",
  "color": "#3a8bffff", "off": "#101820ff",
  "bind": { "indicator": "HIGH_BEAM" } }
{ "type": "led", "rect": [120, 20, 96, 64], "symbol": "parking_brake",
  "color": "#ff3020ff", "off": "#2a0806ff", "mask": "#0a0a0aff",
  "bind": { "indicator": "PARK_BRAKE" } }
```

The first is a symbol that is itself the lamp: nothing of the rectangle is
drawn, and the symbol goes from `off` to `color`. The second has a `mask`,
which is a different instrument -- the whole rectangle lights, and the symbol
is printed over it in the mask's colour and never changes, the way a legend
sits in front of a bulb.

| `symbol` | |
| --- | --- |
| `turn_left`, `turn_right` | A solid arrow. |
| `hazard`, `warning` | A double triangle; a triangle with an exclamation mark. |
| `high_beam`, `low_beam` | A headlamp with level rays, and with rays slanting down. |
| `brake`, `parking_brake` | A circle between two arcs, holding `!` or `P`. |
| `battery`, `oil`, `engine`, `coolant`, `fuel` | The charging, oil pressure, engine management, coolant temperature and fuel symbols. |
| `seatbelt`, `door`, `washer`, `bulb` | A belted figure, a car with its doors open, a windscreen with a jet on it, and a bulb with an exclamation mark for a failed lamp. |
| `fog`, `rear_fog` | A headlamp whose rays cross a wavy line, facing left with slanting rays and facing right with level ones. |
| `cruise`, `abs` | A speedometer with an arrow at its rim; the letters in a circle between two arcs. |

They are outlines rather than pictures, so one symbol is sharp at any size
and follows the widget's `antialias`. `"symbol": "none"` is the plain
rectangle.

### Outline symbols, borders, words and shapes

```jsonc
{ "type": "led", "symbol": "oil", "symbol_style": "outline", "stroke": 3 }
{ "type": "led", "symbol": "turn_left", "border": "#c8c8c8", "stroke": 3,
  "color": "#35f08a", "off": "#2a2e2c", "bind": { "indicator": "TURN_LEFT" } }
{ "type": "led", "legend": "SENSOR", "font": "hack-bold-24", "mask": "#120a02",
  "color": "#ffb000", "off": "#3a2507", "radius": 4 }
{ "type": "led", "legend": "BRAKE", "font": "hack-bold-24", "color": "#ff4030" }
{ "type": "led", "radius": 30, "color": "#ff4030" }
{ "type": "led", "color": "#ffb000", "off": "#33270c", "border": "#e8e6dc",
  "points": [[0.5, 0], [1, 0.55], [0.72, 0.55], [0.72, 1], [0.28, 1], [0.28, 0.55], [0, 0.55]] }
```

- `"symbol_style": "outline"` draws a symbol's solid parts as outlines
  `stroke` pixels thick, the thin-lined way a printed plate has them. Lines
  stay the lines they were. A lamp drawn from `points` of its own, with no
  symbol or legend on it, is outlined the same way: a line `stroke` thick
  round the shape, inside the lamp's box, that lights from `off` to `color`.
- `symbol_scale`, 0 to 1, draws a built-in symbol smaller than the largest
  that fits, in the middle of its place: `"symbol": "brake", "mask":
  "#140404", "symbol_scale": 0.5` is a lamp that lights whole with a symbol
  half its size on it. Left out it is 1.
- `border` is an outline printed in a colour of its own, `stroke` thick, that
  stays as it is whether the lamp is lit or not: round a symbol, where the
  lamp then fills the printed shape exactly, or round the lamp's body.
- `border_gap` leaves that many pixels dark between the border and the lit
  body inside it, which is a ring round a lit centre in one widget:
  `{ "type": "led", "radius": 20, "border": "#c8c8c8", "stroke": 2,
  "border_gap": 3 }`. Round a box the gap is even, corners included. Round
  `points` of the lamp's own the body is the same shape drawn that much
  smaller in the middle of the box, so the gap is even only where the shape
  is about as wide as it is tall.
- `legend` is words on the lamp, in a `font` and at a `scale` as a `label`
  has them. With a `mask` the body lights and the words are printed over it
  in the mask's colour; without one the words are the lamp, as a symbol
  is. A lamp with both a symbol and a legend has the words under the symbol.
- `radius` rounds the body's corners, half the box's size making a round
  lamp, and `points` gives it an outline of its own in place of its box,
  with corners cut as a `polygon`'s are. This is how a symbol the list does
  not have is drawn: the lamp is the shape, it lights from `off` to `color`,
  and a `border` follows the outline. The body is drawn wherever it is the
  body that lights: a lamp with no print on it, or one with a `mask`.

A symbol made of separate pieces is `points` holding several outlines, each
a list of points of its own:

```jsonc
{ "type": "led", "color": "#ffb000", "off": "#33270c",
  "points": [ [[0.1, 0.3], [0.9, 0.3], [0.9, 1], [0.1, 1]],        // a tank
              [[0.2, 0.55], [0.8, 0.55], [0.8, 0.9], [0.2, 0.9]],  // cut out of it
              [[0.4, 0], [0.6, 0], [0.6, 0.2], [0.4, 0.2]] ] }     // its cap
```

- Each outline is closed, has at least three points, and is filled by the
  even-odd rule with the rest: one inside another is a hole in it, and one
  inside that is filled again.
- An entry may instead be an open line: `{ "line": [[0.6, 0.5], [0.8, 0.5],
  [0.8, 0.9]], "width": 4 }`, at least two points and a `width` in pixels,
  the lamp's `stroke` unless given. It has round ends, lights with the rest,
  and is drawn over the outlines, so crossing one cuts nothing out of it. A
  lamp may be lines alone, and its box is then not filled. A `border` goes
  round the outlines and not the lines, and what overhangs the lamp's box is
  cut off, so keep a line half its width inside.
- `"symbol_style": "outline"` traces each outline with a line `stroke` thick
  in place of filling it, and a `border` follows each.
- `radius`, a corner cut on a point and `border_gap` apply to a lamp of one
  outline only.
- In the editor, **Edit outline…** lists the pieces of any lamp. Click one in
  the list or on the canvas to shape it; **Add outline**, **Add line** and
  **Remove piece** are under the list, and a line has a **Line width**. The
  rest of the mode works on whichever piece is picked. Adding a piece to a
  lamp whose corners are cut leaves them sharp.

In the editor these are **Symbol style**, **Symbol size**, **Border colour**, **Border gap**, **Legend** and
**Corner radius** on a lamp, and **Edit outline…** in its Shape section. Add
> Ready-made has a lamp with a legend and a lamp in its own shape.
`examples/lamps.scene` draws all of them, and `examples/lamp-lines.scene`
draws lines among outlines and symbols at a size of their own.

## Every Nth cell

`segbar` and `sweep` take an `accent`: a second colour on every Nth cell,
the way a printed scale picks out its fives.

```json
{ "type": "segbar", "rect": [60, 100, 1240, 60], "segments": 40,
  "fill": "#ffc000ff", "track": "#1a1a1aff",
  "accent": "#00c839ff", "accent_every": 5, "accent_from": 0,
  "accent_track": "#06300fff" }
```

`accent_every` defaults to 5 and `accent_from` to 0, the first cell.
`accent_track` is what an accent cell looks like unlit and defaults to
`track`; give it the accent colour itself for marks that never go out.

An accent is a place on the scale, as a band is, and it shows through a band:
a graduation in the redline is still a graduation. Only the `cursor` is drawn
over it, because that is the reading. With `stops` bending the scale the
cells are still counted evenly, so every fifth cell of the tachometer above
is five hundred revs below a thousand and a thousand above it.

## Fonts

A `label` is drawn in the host's font unless it names one:

```json
{ "width": 800, "height": 480, "fonts": ["din-28.cpfn"],
  "root": { "type": "panel", "rect": [0, 0, 800, 480], "children": [
    { "type": "label", "rect": [20, 20, 300, 40], "text": "TEMP", "font": "hack-bold-32" },
    { "type": "label", "rect": [20, 70, 300, 40], "text": "OIL", "font": "din-28" }
  ] } }
```

Compiled in are `hack-16`, `hack-24`, `hack-32` and `hack-48`, and the same
four as `hack-bold-`: Hack at those pixel sizes, two hundred kilobytes of
flash between the eight. `default` is the host's own, the 5x7 face unless the
host supplies another.

Any other name is a file in the scene's `fonts` list, called by its name
without directory or extension. Such a file is an atlas: the glyphs of one
typeface as pixels at one size. The display cannot draw a TrueType outline,
so the atlas is what goes on the card.

The editor makes one from a label's properties. **Content > Typeface…**
asks for a `.ttf` or `.otf` file, and three rows appear under it:

| Row | Range | What it does |
| --- | --- | --- |
| Size | 4 to 128 px | The pixel size the glyphs are drawn at. |
| Width | 0.25 to 4 | How wide the glyphs are for their height. 1 is the face's own. |
| Weight | 0 to 8 px | How many pixels every stroke is thickened by. |

Each change, once the box is let go, does four things:

- cuts a proportional atlas of characters 32 to 255 into a `fonts` folder
  beside the scene, named for the face and the settings, a setting left
  alone being left out: `fonts/michroma-38-w70-b1.cpfn` is Michroma at 38
  pixels, 0.7 wide and one pixel bolder. An atlas of that name already
  there is used as it is;
- copies the typeface file into `fonts` if it is not there, so the folder
  can cut another size on another machine;
- adds the atlas to the scene's `fonts` if no file of that name is listed;
- sets `font` on every selected label.

The rows come back with their settings whenever a label's font is an atlas
of that naming in `fonts` with its typeface beside it. A scene that has not
been saved has no folder, and the pane says so. A cell holds at most 64 by
64 pixels: a size at which a glyph is larger is refused in a sentence under
the rows and nothing is written, and **Text size** magnifies a smaller cut
instead. A typeface that shares its name with a compiled-in face is given
`-ttf` in its atlases' names, since a scene asks for a compiled-in face
first.

Scaling a label, alone, in a group or with the whole scene, cuts its atlas
again at the scaled size and leaves **Text size** alone; a scene made wider
and not taller gets the same size at a greater width. A label whose new
size is refused keeps its atlas and is magnified in whole steps as any
other font is.

Atlases are never deleted. One that no scene in the folder lists any more is
noted by **Cluster > Check**. A card takes every atlas in `fonts`, under its
own name, and none of the typefaces.

`fontconv` is the same converter on the command line, for an atlas the
editor's rows do not offer:

```text
fontconv --size 28 DIN-Bold.ttf din-28.cpfn
```

`--width` draws the glyphs narrower or wider for their height, `0.7` for a
condensed face and `1.3` for an extended one, in the outline rather than by
squeezing pixels. It is how lettering is matched to a face that was itself
stretched to fit a panel. `--bold` thickens every stroke by a number of
pixels, for a typeface that has no bold cut.

`--range` is the characters cut, 32 to 126 unless given, which is plain
ASCII. `--range 32-189` adds the middle dot `·`, the degree sign `°`, the
raised `²` and `³` and the fractions `¼` and `½`; the editor's own rows cut
to 255, which has these and the accented letters. A range is one unbroken
run, and a longer one makes the file larger and usually the cell taller,
which moves the text a little in its box, so change it before a scene is
laid out. A fraction the typeface has no character for is three widgets: a
`label`, a `line` and a `label`.

That keeps four bits of coverage for every pixel, which is what antialiased
text blends with. `--mono` keeps one bit instead, for a quarter of the size:
such a font is hard-edged at scale 1 and smoothed only when magnified.
`--threshold` sets how much of a pixel must be covered for it to count as ink
wherever text is drawn without antialiasing, and the two forms of one font
agree on that pixel for pixel, so a scene lays out and reads the same with
either.

Either way every glyph advances by the same amount, which is right for a
monospaced face and sets any other as if each letter were its widest.
`--proportional` gives each glyph the advance the font gives it instead:

```text
fontconv --size 28 --proportional --range 32-255 Michroma-Regular.ttf michroma-28.cpfn
```

A run in such a font is as wide as its advances add up to, side bearings
included, and it is that width which is centred or set against the right of
a label's box. Its text is also kept inside the box from side to side, so a
first or last letter that overhangs its own advance loses the overhang.

An atlas is an eighteen-byte header and then the glyphs, each a fixed cell,
row by row. The header is `CPFN`, a version, the cell's width and height, the
advance, the line height, the first character and the glyph count, the
multi-byte ones little-endian. Version 1 packs a row eight pixels to the byte
and version 2 two, leftmost in the high bits either way, and every row starts
on a fresh byte.

Version 3 is the proportional one. It is version 2 with two things between
the header and the glyphs: one byte saying how far into the cell the pen
sits, and then one byte of advance for each glyph, in glyph order. The glyphs
are still fixed cells, so finding one is still a multiplication, and each is
placed in its cell by its own left bearing from that pen position. The
header's advance is what a character outside the atlas moves the pen by. A
proportional cell holds the widest glyph in the range and so may be 64 pixels
wide where the others stop at 32.

An atlas is a bitmap at one size, so a face wanted at two sizes is two files;
`scale` still magnifies by whole numbers, and a larger atlas at scale 1 is
smoother than a small one magnified. A font the host cannot load draws in the
host's own rather than leaving the label blank, and a name that is neither
compiled in nor listed stops the scene from building. The other widgets that
print text -- `menu`, `scale`, `odometer` and `fps` -- use the host's font.

The licence of a font you convert is yours to check. Hack's is permissive and
its text is in `copilot/src/font/LICENSE-HACK.md`.

## What an unlit cell paints

A lit cell is cut twice: `profile` gives it the envelope printed on the lens,
and `height` says how far up that envelope the reading stands. That leaves two
parts of the bank undrawn -- the cells past the reading, and the part of a lit
cell *above* where its reading stands -- and `track_shape` fills both.

| `track_shape` | A cell is painted unlit up to |
|---|---|
| `lit` | Exactly what it would be if it were lit: envelope and height both. The default, and what every scene drew before this existed. |
| `envelope` | The whole envelope `profile` cuts, whatever `height` says -- the shape the bank fills *into*. |
| `box` | The whole cell, ignoring both. The row of empty boxes that fills up. |

Both edges land on a dash boundary when `divisions` cuts the cells into one.
A dash is lit or it is not: half of one is a segment nothing on the instrument
can show, and a row of them reads as a mask laid over a smooth bar rather than
as a bank of segments lighting up. A dash more than half covered lights, so the
bank reads where the reading is rather than a dash short of it.

The second part is the one that catches people. A bank with no `height` has no
remainder -- a cell is lit or it is not, which is why a plain bargraph never
needed this -- but give it a second axis and every lit column stops part way
up. Under `lit` nothing is drawn above it and the column reads as a short
column rather than a full one part lit, so the bank looks like it is drawing
cells as the reading reaches them. `envelope` draws the curve the reading is
filling into; `box` draws the whole cell.

## Colouring a scale in bands

`bar`, `arc` and `segbar` take a `zones` list. Each band says where it starts,
and it runs until the next one begins:

```jsonc
"zones": [
  { "at": 0.00, "color": "#8a2a26", "cursor": "#ffb4ae" },  // danger, low
  { "at": 0.20, "color": "#7a5a12", "cursor": "#ffd97a" },  // caution, low
  { "at": 0.35, "color": "#1f6f34", "cursor": "#a8f5c0" },  // normal
  { "at": 0.82, "color": "#7a5a12", "cursor": "#ffd97a" },  // caution, high
  { "at": 0.93, "color": "#8a2a26", "cursor": "#ffb4ae" },  // danger, high
]
```

Two thresholds could not say that. An oil pressure gauge is dangerous when it
is *low* and dangerous again when it is high, with a caution band either side
of normal, and that is five bands and not two.

A band colours the **reading**, not the track: where a gauge has got to is what
the colour is about, and an unlit segment sitting in the redline is still
unlit. Bands are held in ascending order whatever order they are written in, so
a list that reads out of order still draws what it says.

On a bank of cells a band may also say what its cells look like while they
are not lit:

```jsonc
{ "type": "segbar", "segments": 30, "fill": "#35f08a", "track": "#0c2412",
  "zones": [ { "at": 0.6, "color": "#ffc83c", "track": "#30240a" },
             { "at": 0.8, "color": "#ff3b30", "track": "#3a0c0a" } ] }
```

A band's `track` is the unlit colour of the cells inside it, in place of the
widget's own `track`, so the redline is printed on the instrument before the
reading reaches it: dark red cells that light bright red. A band without one
leaves its cells the widget's `track`. It applies to a `segbar`, a `sweep`
and an `arc` cut into `segments`; a smooth `bar` or ring has one track right
along it and ignores it. An `accent_track` still shows through, as an accent
does through a band's lit colour. In the editor it is the **Unlit** tick and
colour under each band in **Colour bands**. `examples/band-tracks.scene`
draws all three.

A band's `cursor` is what the marker looks like inside it. Without one the
marker takes the band's own colour, which is a marker nobody can see -- and the
redline is exactly where knowing the reading matters most. With one, both
survive: the band still says the reading is in the redline and the marker still
says where in it. Usually the same hue a shade or two brighter, which is what
the editor's **Marker colour > Use a separate colour** control supplies when enabled.

`warn`, `warn_fill`, `danger` and `danger_fill` are the two-band shorthand and
still mean exactly what they did, so no scene written before this needs an
edit. A threshold above 1.0 switches its band off, which is the default -- a
gauge that never asked for a redline does not get one.

Zones are a list, so like a line's `points` they are edited in the text pane
rather than the properties pane.

## A line that moves across the bank

`segbar` takes a `cursor`: the colour of the cell the reading is standing on.
Without one the bar is lit evenly, which is what every scene drew before it
existed.

```json
{ "type": "segbar", "rect": [60, 100, 1240, 320], "segments": 40,
  "fill": "#1f6f34", "cursor": "#a8f5c0", "lights": "all",
  "track": "#1d2b22", "track_shape": "envelope",
  "bind": { "gauge": "RPM" } }
```

`cursor_size` widens it, counting cells back from the reading so the mark's
leading edge stays put however wide it is made. 0 and 1 both mean the single
cell the reading stands on, and a mark wider than the reading stops at the
first cell rather than running off the end.

It takes the cell from `fill` and from the ramp, but not from `warn` and
`danger`: a redline a marker could cover would be a redline that disappears at
exactly the revs it is there for.

## A chart that follows a reading

`history` turns a chart from a picture into a window. Past zero a reading
pushes a sample onto the end and the oldest falls off, so a bound gauge draws
its own recent past:

```json
{ "type": "chart", "rect": [20, 20, 640, 110], "history": 120,
  "width": 3, "stroke": "#3fb950", "fill": "#12301c",
  "warn": 0.6, "warn_stroke": "#d29922", "warn_fill": "#3a2f10",
  "danger": 0.85, "danger_stroke": "#f85149", "danger_fill": "#3d1512",
  "fade_to": "#05070a", "newest": "right",
  "bind": { "gauge": "BOOST" } }
```

`history: 0` is the listed series every scene drew before this existed, and a
chart with one takes no binding at all -- a picture somebody typed is not a
window on a gauge, and a binding must not quietly start rewriting it. Past zero
it binds like any other reading, from the moment it is built and before a
single sample has reached it.

The same reading twice is two samples, not nothing happening: a gauge sitting
still is exactly when a trace has to keep drawing a flat line. The window is
reserved when the scene builds, so pushing never allocates once it has settled.

`period_ms` puts the trace on a clock of its own. A bus sending twenty readings
a second fills a hundred-sample window in five, which whips past rather than
being a history anyone can read; past zero the newest point follows the gauge
live and the trace only *steps* this often, so the window covers
`history * period_ms` of driving however fast the readings arrive. A host
advances it by calling `anim::tick_charts` with its frame time, beside the
`tick_playback` it already calls. `period_ms: 0` samples on the readings
themselves and needs no tick at all.

### Two gradients

`warn` and `danger` colour by what a reading **means**, and the line and the
area band separately: `warn_fill` and `danger_fill` default to `fill`, so a
band changes the trace and leaves the area alone. Giving both the same colour
turns a dim area bright at the threshold, which reads as the chart changing
rather than the reading crossing.

`fade_to` colours by **how old** a sample is, ramping the oldest end towards
whatever is named -- the panel behind the chart, usually. A colour rather than
an alpha, for the reason in *A trap worth knowing*: these surfaces write
colours instead of blending them, so a trace at low alpha lands at full alpha
and a fade has to say what it is fading into.

`newest` says which end new samples arrive at, `right` or `left`, and the
history runs away from it.

### A dial cut into segments

`arc` takes the same three ideas. `segments` cuts the ring into that many
pieces with `gap` degrees of dark between them -- degrees, not pixels, because
the axis is an angle and a gap measured along the rim would be wider at the
outside of a thick ring than the inside. `cursor` and `lights` then mean
exactly what they do on a bank.

```json
{ "type": "arc", "rect": [8, 8, 200, 200], "value": 0.62, "thickness": 26,
  "segments": 28, "gap": 3, "lights": "all",
  "fill": "#1f6f34", "cursor": "#a8f5c0", "track": "#1d2b22" }
```

`segments: 0` is the smooth ring every scene drew before this existed, and is
the default. A sweep whose gaps would eat all of it draws nothing rather than
wrapping round.

A cursor works on a smooth ring as well as a cut one: with nothing to light it
becomes a band sitting at the reading, at the leading edge of the fill, which
is where a bank's marked cell is too. `cursor_size` is in degrees here, for the
reason `gap` is, and 0 sizes the mark for the dial -- one segment on a cut
ring, and on a smooth one a band as wide as the ring is thick, which is the
mark that looks square at whatever radius the scene gives it. A mark that would
reach back past the start of the sweep is clipped to it rather than wrapping
round to the far end.

### Which cells the reading lights

A bargraph fills to its reading, and that is `lights: "bar"`, the default. A
bank showing two readings at once does not. Think of it as a block of cells
with revs across and boost up: boost lights every column, and the revs only say
which one of them you are at.

| `lights` | The reading lights |
|---|---|
| `bar` | The cells up to it, none past it. The default, and the fuel gauge every scene already has. |
| `all` | Every cell, with the reading only saying which one is marked. |
| `one` | Only the cell at the reading: the bare moving line, nothing lit behind it. |

With `all`, `height` is the height of the whole bank and `value` is a position
along it, which is what makes the two readings independent. Set the body dim
and the cursor bright and the block reads the way the instrument does: a glance
finds the line, a longer look reads the shape behind it.

## Ramping a colour

`line` takes a `color_to` and `segbar` a `fill_to`. Each defaults to the colour
beside it, which is a flat stroke or a flat bar and what every scene written
before these existed draws, so neither costs an existing file an edit.

```json
{ "type": "line", "rect": [60, 100, 1240, 320], "width": 4,
  "color": "#3fb950", "color_to": "#f85149", "points": [] }
{ "type": "segbar", "rect": [60, 100, 1240, 320], "segments": 40,
  "fill": "#3fb950", "fill_to": "#d29922", "danger": 0.9 }
```

A stroke's ramp is measured along the path's length, so an uneven curve changes
colour at an even rate rather than racing through its short segments. It steps
once per segment rather than per pixel: a curve with enough points to look like
a curve has enough to look like a smooth ramp, and a four-point line shows three
bands.

A bank's ramp is measured across the whole bank rather than across the lit part
of it, so a cell keeps its colour as the reading passes it. `warn` and `danger`
still win where they apply, which is how a gauge ramps green to amber and keeps
a hard redline.

## Shaping a curve

`profile`, a `chart`'s `values`, and the `points` of a `line`, `polygon`,
`metal`, `panel` or `roundrect` are all rows of numbers, and a power curve typed as twenty-eight decimals is a curve
nobody adjusts twice. The editor shapes them on the preview instead: select
the widget and press **Edit profile…** (or **Edit points…**) in the Shape
section of its properties. While shaping, the bar above the canvas has the
corner radius for a piece that can be rounded.

The widget is zoomed to fill the canvas and everything else goes behind a
veil, because a handle sits on the very pixels a selection drag would use and
one gesture cannot mean both. Drag a handle to move it, click the curve to add
a point, press Delete to remove the one last touched, and press **Done** to
give the editor back. Each change is spliced into the text as it happens, so
the widget reshapes under the handles, and the whole drag is one Ctrl+Z.

A handle's place *along* an envelope is not draggable: its handles are cells,
and cell three is cell three. A polyline's points move freely, because a
polyline is a shape.

The wheel zooms and a middle-button drag pans while shaping, as on the
layout. A filled piece with no outline starts from the four corners of its
box, and keeps at least three points.

## A pointer's shape

A `needle` is a stroke from the pivot to the rim until it says otherwise.
`examples/dials.scene` draws all four shapes.

```jsonc
{ "type": "needle", "rect": [10, 10, 280, 280], "start": 225, "end": 495,
  "shape": "taper", "width": 12, "tip": 2,   // 12 wide at the pivot, 2 at the tip
  "tail": 34,                                // runs back past the pivot
  "length": 124,                             // 0 reaches the rim
  "color": "#f85149",
  "hub": 18, "hub_color": "#21262d",         // the disc over the pivot
  "cap": 6,  "cap_color": "#c9d1d9" }        // a second disc on top of it
```

| `shape` | Draws |
| --- | --- |
| `bar` | One width with round ends. The default. |
| `taper` | A blade from `width` at the pivot end to `tip` at the far one. |
| `points` | The outline in `points`: each is how far along the pointer and how far to its right, in fractions of its length. Negative along is behind the pivot. |
| `image` | The picture at `image` in the scene's list, its top edge at the tip and its bottom edge at the end of the tail, stretched to `width` across. |

A picture drawn with its own tail says where it turns with `pivot`, as
fractions of its width and of its height from the top: `"pivot": [0.5, 0.78]`
turns it about a point on its centre line, 78% of the way down, and what is
below that is its tail. Without one it turns `tail` up from its bottom edge.

Giving `points` or `image` selects that shape without naming it. `inset`
starts the pointer out from the pivot instead, for one that floats round the
rim with a readout in the middle; such a pointer has no tail.

## Light and shadow

A scene has one light, and `"light_from"` on the scene says where it is in
degrees clockwise from twelve o'clock; the default, 315, is the top-left. Any
widget casts a shadow away from it once it has a distance:

```jsonc
{ "width": 800, "height": 480, "light_from": 315, "root": { ... } }

{ "type": "needle", "rect": [34, 34, 372, 372], "shape": "taper", "width": 10,
  "shadow": 7, "shadow_color": "#00000090" }       // pixels, and how dark
```

The shadow is the widget itself drawn again in `shadow_color`, moved and put
underneath, so a pointer, a row of digits and a ring each cast their own
shape and it follows a reading as the widget does. Children cast their own or
none: a panel's shadow is the panel's.

## A mechanical dial

`bezel` and `dial` are lit from the scene's light, so stacking them under a
`scale` makes an instrument that looks set into a panel.
`examples/mechanical.scene` builds two.

```jsonc
{ "type": "bezel", "rect": [0, 0, 440, 440], "thickness": 22,
  "light": "#f4f6f8", "dark": "#2a2f36" },         // the metal, lit and shaded
{ "type": "dial", "rect": [20, 20, 400, 400],
  "color": "#23272e", "edge": "#0c0e11",           // centre and rim of the face
  "recess": 16, "recess_color": "#000000b0" }      // how far the rim's shadow reaches
```

Both are inscribed in their box.

A backend that keeps textures draws a bezel or a dial as one picture once the
host has called `render::upload_faces`; see [`backends.md`](backends.md).

## A bar along a path

A `sweep` is a bank of cells that follows `points` rather than an edge, for
the tachometer that climbs a diagonal and runs level through its red.

```jsonc
{ "type": "sweep", "rect": [1137, 132, 659, 356],
  "points": [[0, 1], [0.657, 0], [1, 0]],          // fractions of the box
  "segments": 40, "gap": 3, "thickness": 26,
  "upright": true,                                 // cut straight up and down
  "fill": "#ffc83c", "track": "#3a2a23",
  "zones": [{ "at": 0, "color": "#ffc83c" }, { "at": 0.76, "color": "#ff3b30" }],
  "bind": { "gauge": "RPM", "max": 8000 } }
```

Cells are spaced evenly along the path's length, so the reading is how far
along it, not how far across the box. The path is drawn half a `thickness` in
from the box's edges, which keeps a band along an edge inside it. Without
`upright` each cell is cut square across the path.

## A shiny surface

A `reflection` is a box laid over the shiny area. It shows what is beside it
and follows it: a lamp that goes out goes out in the shelf as well.

```json
{ "type": "reflection", "rect": [0, 640, 2400, 60], "strength": 0.35, "fade": 1.0 },
{ "type": "reflection", "rect": [1120, 372, 220, 176], "style": "double",
  "offset_x": -12, "offset_y": -30, "of": "tach idle", "strength": 0.7, "blur": 2 }
```

| Field | |
| --- | --- |
| `style` | `mirror`, the default, turns the image over at the edge it meets, as a glossy shelf does. `double` keeps it the right way up and moves it, as the second image in thick glass is. |
| `side` | Which side of the box the reflected widgets are on: `above`, the default, `below`, `left` or `right`. It is also the edge a `fade` starts from, which is all it does for `double`. |
| `offset_x`, `offset_y` | How far the image is moved, in pixels. A mirror whose box stands clear of what it reflects needs one to bring the image to its edge; a `double` needs one to be seen at all. |
| `strength` | How much of the light comes back, 0 to 1. 0.35 by default. |
| `fade` | How much of that is gone by the far edge, 0 to 1. 1 by default for `mirror`, 0 for `double`. |
| `blur` | How far the image is softened, in pixels, up to 32. 0 is polished. |
| `tint` | The colour of the surface. White, the default, adds none. |
| `of` | The name of the one widget reflected, with what is inside it. Without it, everything on that side is. |

A reflection is light laid over the surface, so black throws nothing back and
what is printed on the surface still shows. It goes after the surface it lies
on. Put it inside a `panel` or `polygon` with `clip` to keep it to a shape.

- A `mirror` sees as much as its box is deep: one 60 pixels deep under a gauge
  reflects the gauge's bottom 60 pixels.
- Reflections do not reflect one another, and none is drawn inside a group
  that rotates its contents.
- A finger goes through a reflection to what is under it.
- `lean` and `rotate` do nothing to one: it lies as the surface does.
- A display that cannot be read back, such as one driven straight over SPI,
  draws none.
- Each keeps a picture of what it sees, four bytes a pixel of its box, and
  draws again only the part that changed. One over a million pixels, blur
  included, is not drawn; the editor's checks say so.
- What it costs is mostly the area repainted. A box no larger than the shiny
  part, and `of` where one widget is meant, keep that down.

## Metal

`metal` is one colour with brush marks and a band of light across it: `grain`
is how strongly the marks show, `sheen` how bright the band, and `vertical`
turns the brushing to run up and down. With three or more `points` it fills
that outline instead of its box, for a trapezoid or a surround. `radius`
rounds the corners, of the box or of the outline, in pixels.

```jsonc
{ "type": "metal", "rect": [34, 614, 2332, 231],
  "color": "#c2c5c7", "grain": 0.6, "sheen": 0.5, "radius": 24 }
```

A `panel`, a `roundrect` and a `polygon` take the same two fields. A point
can also carry a cut of its own, in place of the radius:

```jsonc
"radius": 10,
"points": [
  [0, 0.3], [0.15, 0.3],
  { "at": [0.2, 0], "fillet": 40 },
  { "at": [0.8, 0], "fillet": 40 },
  [0.85, 0.3], [1, 0.3],
  { "at": [1, 1], "chamfer": 30 },
  { "at": [0, 1], "fillet": 0 }
]
```

`fillet` is a radius and `chamfer` the distance cut back along each edge,
both in pixels; `"fillet": 0` keeps a corner sharp under a radius. The
outline stretches with its box and the cuts do not. Each cut stops at half
of the shorter edge beside it, so one too large for the shape goes as far as
it can and no further. An outline of more than thirty-two points is filled
with its corners sharp.

### Lines, edges and curves

A `line` takes `dash`, the length of each dash in pixels, and `dash_gap`, the
clear space after it, as long as the dash unless given. Dashes have square
ends, so they are exactly as long as they say, and are measured along the
line round every corner of it. The first starts where the line does; the last
is cut off where it ends.

`"smooth": true` curves a `line`, or the outline of a `polygon`, a `metal`, a
`roundrect` or a lamp of one outline, through its points instead of turning
at each. The curve goes through every point and never leaves the widget's
box, so points on the very edge of it can flatten a bow. A
smooth outline has no corners, so `radius` and the cuts on its points are
set aside, and `clip` cuts to the curve.

A `polygon` takes `stroke`, the colour of a line round it, and `width`, how
thick that is: 2 unless given, centred on the shape's edge and following its
rounded corners or its curve. A plate and its edge are then one widget. The
line lies over the plate and whatever the plate holds.

```jsonc
{ "type": "line", "dash": 24, "dash_gap": 6, "width": 8, "points": [[0, 0.5], [1, 0.5]] }
{ "type": "polygon", "color": "#06120c", "radius": 14, "stroke": "#27c581", "width": 4,
  "points": [[0.12, 0], [0.88, 0], [1, 0.3], [1, 1], [0, 1], [0, 0.3]] }
```

A line of 256 points or more is drawn plain, neither dashed nor curved, and a
smooth outline of more than 32 keeps its straight sides. The sides of a bank
are not curved; give them more points. In the editor these are **Dash
length**, **Gap between dashes** and **Smooth curve** in the Shape section,
and **Outline colour** in Appearance.

### A grid with heavier lines

`"major_every": 5` on a `grid` draws every fifth line, counting the first,
`major_width` thick and in `major_color`: twice as thick and the same colour
unless given. A heavy line is centred where the thin one would have been.
Its editor names are **Heavy line every**, **Heavy line width** and **Heavy
line colour**. `examples/drawn-lines.scene` draws all of these.

### Shaping an outline

**Edit outline…** in the Shape section opens the outline on the canvas, with
its own pane in place of Properties.

- Drag a point to move it. It snaps to the box's edges and centre lines and
  level with any other point, and a line shows what it snapped to. Shift
  holds the drag level or upright; Ctrl ignores snapping. The arrow keys move
  the selected point a pixel, ten with Shift.
- Drag or click the hollow handle in the middle of an edge to add a point
  there. Delete removes the selected ones.
- Shift-click adds a point to the selection. Selected points move together,
  by hand or by the arrow keys, and **Level** and **In line** bring them to
  the height or the column of the one last clicked. Dragging an edge takes
  both its ends.
- **From previous** is the edge arriving at the selected point, as a length
  in pixels and an angle; typing either moves the point. 0° points right
  and 90° up.
- **Notch** cuts into the middle of the edge after the selected point: W is
  the opening, D the depth (negative raises a tab), T how far each side
  leans in. A taper of half the width makes a V.
- The pane gives the selected point's position in pixels and its corner:
  Sharp, Fillet or Chamfer, with a size. **Apply to all corners** gives the
  rest the same.
- **Mirror** copies the left half onto the right, or the top onto the bottom,
  cuts included, which is how a shape is made even.
- **Start from** replaces the outline with a rectangle, trapezoid, triangle,
  diamond, hexagon, chevron, a raised centre or a notched top.
- **Remove redundant points** takes out any point lying on the straight run
  between its neighbours.

## A bank cut to curves

`profile` gives each cell a flat end at a height of its own. `edge_near` and
`edge_far` are the two long sides of the whole bank as lines, and each cell
is cut along them on the slant, so a bank follows an outline printed round
it: level bars with both ends on a curve, or a row of columns whose tops and
bottoms follow two different ones.

```jsonc
{ "type": "segbar", "name": "speed", "rect": [150, 40, 330, 520],
  "vertical": true, "segments": 33, "gap": 3,
  "edge_near": [[0.72, 0], [0.45, 0.33], [0.2, 0.66], [0.02, 1]],   // the left side
  "edge_far":  [[1, 0], [0.74, 0.33], [0.52, 0.66], [0.38, 1]] }    // the right side
```

Each is a list of points in the box, as a `line`'s are: `[x, y]` fractions
from its top-left corner. The near edge is the side the cells stand on, the
bottom of a bank running rightwards and the left of one stacking upwards;
the far edge is the side they reach towards. An edge left out is the box's
own. Between two points the edge is straight, past its last point it holds
that point's value, and where the two cross the bank has no height. A
corner of an edge that falls inside a cell is a corner of that cell, and a
step in one (two points with the same place along the bank) is a step in
the cell: up to six corners a cell, which is more than a cell wide enough
to show them holds.

A change to `height` repaints only the cells it changed, and in each only
the band between the old height and the new one, as on a bank with a
`profile`.

`height`, `profile` and `track_shape` then measure between the two edges
instead of across the box, and with `divisions` a dash is drawn whole, lit
or unlit by where its middle falls. The cells still share the box evenly
along the bank, so the reading is where it would be on a plain one.

In the editor a bank's Shape section has **Edit near edge…** and **Edit far
edge…**, which shape the line on the canvas as any line is shaped.
`examples/curved-bars.scene` draws both kinds.

## A ruler's numbers and marks

A `ruler` prints a number at each major tick once `label_scale` gives them a
size, or at every tick when none is major, counting from `label_from` at the
start of the scale to `label_to` at its end:

```jsonc
{ "type": "ruler", "rect": [40, 200, 600, 60],
  "ticks": 9, "major_every": 2, "length": 10, "width": 2, "spine": true,
  "label_scale": 1, "font": "hack-24", "label_from": 0, "label_to": 80,
  "label_decimals": 0, "label_gap": 6, "label_color": "#e8e6dc" }
```

`font` is one of the scene's fonts, as on a `label`. `spine` draws a line
along the edge the marks stand on. `flip` stands the marks on the opposite
edge of the box, reaching up or left where they otherwise reach down or
right; the numbers are always past the marks' ends. An upright ruler counts
from the bottom.

`marks` are marks at values of their own, which is how an uneven scale or a
bracket with three figures on it is printed:

```jsonc
"label_from": 0, "label_to": 7000,
"marks": [ { "at": 500, "text": "0.5" }, { "at": 1000, "text": "1" },
           { "at": 6000, "text": "6", "color": "#e0302a" },
           { "at": 6500, "length": 6 } ]
```

`at` is a value on the ruler's scale. `text` is printed past the mark's end
and may be left out; `color` colours the mark and its text; `length` is the
mark's own length in pixels, a major tick's otherwise. A mark is `width`
thick, as the spine and the minor ticks are. `"ticks": 0` leaves
only these. A mark with `"length": 0` draws nothing and still places its
text, for a figure with no mark of its own.

`major_color` given without `color` colours every tick: the minor ticks are
white only on a ruler that names neither.

`mark_shape` says what every tick and mark is drawn as:

| `mark_shape` | Draws |
| --- | --- |
| `"cut"` | The mark's inner end lies along the edge it stands on. On a level edge that is a plain rectangle; beside a bar cut to a slope it is cut on the slant. The default. |
| `"square"` | A rectangle `width` by `length` whatever the edge does, standing on the edge where the mark's middle is. |
| `"round"` | The same with round ends: a dot when `length` equals `width`, a pill when they differ. A mark with no `length` of its own is a major tick's, half as long again as the ruler's `length`, so a dot wants its `length` said. |

A mark's text can be given a colour and a place of its own:

```jsonc
"text_side": "end", "text_shift": [0, 0],          // the ruler's, for every mark
"marks": [ { "at": 2000, "text": "20", "text_side": "before" },
           { "at": 6000, "text": "60", "color": "#e0302a", "text_color": "#ffb000" },
           { "at": 7000, "text": "70", "text_shift": [-6, 3] } ]
```

| Field | On | Meaning |
| --- | --- | --- |
| `text_color` | a mark | The text's colour. Without it the text takes the mark's `color` if it has one, and the ruler's `label_color` if not. |
| `text_side` | the ruler, a mark | `"end"` prints the text past the mark's outer end, centred on it. `"before"` and `"after"` print it beside the mark, level with the middle of its length, on the side towards the start or the end of the scale. |
| `text_shift` | the ruler, a mark | `[along, out]` in whole pixels, moving the text from where its side puts it: `along` towards the far end of the scale, `out` away from the scale past the mark's end. Either may be negative. The directions turn with the scale, so the same shift works on a flipped or upright ruler and round a path. |

A mark's own `text_side` or `text_shift` replaces the ruler's for that mark.
`label_gap` is the clear space between a mark and its text on any side. A scale that bends takes `stops`, written as a binding's are, in
place of `label_from` and `label_to`.

### A ruler that follows a bar

`"follows": "<name>"` names a `segbar`, a `bar` or a `sweep`, and the ruler
becomes that bar's scale:

```jsonc
{ "type": "segbar", "name": "revs", "rect": [620, 120, 520, 400], "segments": 25,
  "edge_far": [[0, 0.98], [0.25, 0.42], [0.55, 0.07], [1, 0.18]],
  "bind": { "gauge": "RPM", "stops": [[0, 0], [1000, 0.25], [7000, 1]] } },
{ "type": "ruler", "rect": [600, 20, 560, 510], "follows": "revs", "flip": true,
  "offset": 6, "ticks": 0, "font": "hack-bold-24",
  "marks": [ { "at": 0, "text": "0" }, { "at": 1000, "text": "1" },
             { "at": 4000, "text": "4" }, { "at": 7000, "text": "7" } ] }
```

- Its places along the scale are the bar's: a mark `at` 4000 stands where
  the bar's own reading of 4000 does, through the bar's `stops` or its `min`
  and `max`, so the numbers cannot be typed out of step with the bar.
- A mark `at` a value past either end of the bar's scale stands past that
  end of the bar, as far as the scale's last run would carry it: a scale
  printed a little longer than its bar is marked where it is printed. (Not
  along a `sweep`, which has nowhere past its ends, nor on a ruler of its
  own: there a value off the scale stops at its end.)
- Each mark is centred on its place, however thick it is: a mark `at` the
  bar's first value straddles the bar's start, half of it before the bar
  and half over it. A `spine` runs out to the far sides of the two end
  marks, so a bracket's corners are square. (On a ruler of its own the
  marks stay whole inside the box instead: the first starts on its near
  end and the last ends on its far one.)
- Its marks stand on the bar's edge, `offset` pixels clear of it: below or
  to the right of the bar, or above or to the left with `flip`. Beside a bar
  cut to curves they stand on the curve, each with its inner end cut to it,
  and `offset` is measured square to the curve: the gap is as wide beside a
  steep run as beside a level one, and rounds a corner.
- A mark cut to a sloping edge is longer on one side than the other, and
  `length` is its shorter side. `"length_at": "middle"` measures it down
  the mark's middle instead, which is how a printed scale whose marks grow
  up a curve is given: the length read off the drawing is the length typed.
- `"marks_on": "cells"` stands each tick and mark on the middle of the cell
  that lights when the reading reaches its value, where the default,
  `"readings"`, stands it at the value's own place, which on a bank is the
  line between two cells. A mark `at` 5 beside a bank of 2.5 a cell from 2.5
  to 85 then sits on the first cell, the one that lights at 5, with no
  scale written half a cell along. A value below the first cell's stands
  on the first cell and one past the last on the last. A `bar` has no cells
  and takes no notice; a `sweep` has, and does.
- The ruler's own `rect` is only the window the marks are drawn in, so it
  has to reach the side of the bar they stand on. **Cluster > Check** says
  when it does not.

Following a `sweep`, the scale runs along the path rather than across the
box, so a mark `at` 4000 stands where the cell for 4000 is, round however
many bends:

```jsonc
{ "type": "sweep", "name": "revs", "rect": [80, 110, 620, 340],
  "points": [[0, 1], [0.62, 0], [1, 0]], "segments": 40, "thickness": 30,
  "bind": { "gauge": "RPM", "max": 8000 } },
{ "type": "ruler", "rect": [20, 30, 740, 500], "follows": "revs", "flip": true,
  "offset": 6, "ticks": 0, "font": "hack-bold-24",
  "marks": [ { "at": 0, "text": "0" }, { "at": 4000, "text": "4" }, { "at": 8000, "text": "8" } ] }
```

- Each mark stands on the edge of the band and square to the path there,
  or straight up and down beside a sweep that is `upright`. Its text is
  printed past its end, centred on the line the mark makes.
- Unflipped, the marks are on the side that is below a path running
  rightwards and to the right of one running upwards; `flip` puts them on
  the other. A `spine` follows the band's edge and is mitred at each bend.
- On the inside of a bend there is less edge than there is path, so marks
  close to one crowd together. The outside is where numbers belong.
- The ruler's `rect` has to cover the sweep's box and the room the marks
  and numbers take past it.

`examples/path-ruler.scene` draws two.

A ruler that states `label_from`, `label_to` or `stops` keeps its own scale
and takes only the bar's place and shape: a second ruler in kilometres an
hour beside a bar bound in miles an hour is `"label_from": 4, "label_to":
137` on a bar from 2.5 to 85. The tie is made when the scene is built. A
name that is not a bar in the scene stops it building.

In the editor a ruler's Content section has **Graduates**, listing the
scene's named bars, path bars included, a **Marks** table of value, text, length and colour, and
**Fit box to the bar**. A mark with text has two more lines under it: **Text
colour**, where the text goes (the ruler's choice, **Past the end**, **Before
the mark** or **After the mark**) and **Move** with its two distances. Under
the table **Mark text goes** and **Move mark text** set the same for every
mark that has none of its own. **Mark shape** is under Shape, with
**Measure length at** beside a bar cut to curves and **Marks stand on**
beside a bar of cells. Add > Ready-made has a bar with a numbered scale and
a curved bar with marks, each already tied.

## Counter wheels

An `odometer` shows its `text` on `digits` wheels of whole units and
`decimals` wheels after the point, noughts included. Digits past the last
wheel turn it part of the way to its next figure, and a wheel passing nine
takes the one above with it.

```jsonc
{ "type": "odometer", "rect": [150, 290, 140, 32], "digits": 6,
  "color": "#f0f6fc", "drum": "#16191e", "gap": 2, "shade": 0.7,
  "bind": { "gauge": "ODOMETER", "unit": "mi" } }
{ "type": "odometer", "rect": [176, 340, 88, 26], "digits": 3, "decimals": 1,
  "decimal_color": "#16191e", "decimal_drum": "#e6e2d3",
  "bind": { "gauge": "TRIP_DIST" } }
```

A bound counter rolls without being asked to. Its binding always gives it two
digits more than it has wheels, so `decimals` in the `bind` block is not read,
and the reading is worked in double precision, a six-figure total in
hundredths of its last wheel being more than an `f32` holds. Only a `text`
written by hand needs the extra digits writing out: `"012345.65"` on six
wheels and a tenths wheel stands the last wheel half way from six to seven.

How finely it rolls is how finely the distance is known. `ODOMETER`,
`TRIP_DIST`, `TRIP_B` and `ECU_TRIP` cross the bus in counts of 0.1 km, in
whatever unit the binding shows them. The display that keeps the odometer
itself (`cogware_can::odo::Odometer::publish`) knows the distance to under a
metre and the wheels follow that. Any other display is carried on from each
count at the speed on the bus (`VSS`, or `GPS_SPEED` with a fix) each time
the scene's animator is ticked, which a host does before it applies the
bindings whether or not the scene animates anything, and stops just short of the next count until the bus sends it: the wheels never
run ahead of the true distance by as much as a count, and never turn back
when one arrives. With no speed on the bus they step a count at a time.

Only the wheels that moved a pixel are repainted: one wheel for most of a
drive, and the ones a carry is turning.

The wheels after the point swap the two colours unless they name their own.
`bulb` is the colour of the lamp behind the counter: white, the default,
shows the paint as it is, and anything else is what it looks like lit by it,
so white figures under a green bulb are green and black stays black.
`scale` is the figures' font magnification and 0 fits them to the wheel;
`shade` is how dark a wheel gets at its top and bottom.

An `odometer` takes `"font"` as a `label` does, for figures in one of the
scene's own fonts rather than the host's.

## Numbers round a dial

A `scale` prints a number inside each major tick once `label_scale` gives them
a size, counting evenly from `label_from` at the first tick to `label_to` at
the last. `label_decimals`, `label_inset` and `label_color` do what they say.

```jsonc
{ "type": "scale", "rect": [10, 10, 280, 280], "start": 225, "end": 495,
  "ticks": 41, "major_every": 5,
  "label_scale": 2, "label_from": 0, "label_to": 8 }   // 0 1 2 ... 8
```

## A readout's digits and its point

`sevenseg` shows a decimal point, and it does not cost a cell: like the eighth
segment on real hardware it hangs off the bottom-right of the digit before it,
so `14.7` is three cells and the digits either side of the point do not shift.
A readout showing a point anywhere shows its unlit points too, on every cell,
because a display with points has them whether or not they are on; one that
never shows a fraction draws none, so a speedometer does not grow dark dots it
will never use.

Antialiased, the bars are pointed at both ends, as the segments of a real
display are, and where two or three meet their points are a hairline apart.
Nothing else about the readout moves: a bar is as thick as it was and its
point reaches only into the corner the square-ended bars left empty.

Besides the digits a cell shows the letters seven bars can form: `A b C c d E
F G H h I J L n O o P r S t U u y`, with `-` and `_`. A letter with only one
such shape takes it in either case, so `e` draws as `E` and `B` as `b`; `O`,
`I` and `S` are the shapes of `0`, `1` and `5`. Anything else, `K` or `M` or
`W` say, is a cell with nothing lit.

`digits` fixes how many cells the readout has, whatever the text is:

```json
{ "type": "sevenseg", "rect": [96, 18, 620, 176], "text": "0", "digits": 3,
  "bind": { "gauge": "VSS", "unit": "mph" } }
{ "type": "sevenseg", "rect": [0, 0, 200, 80], "text": "14.7", "digits": 3,
  "bind": { "gauge": "AFR_PRI", "decimals": 1 } }
```

Without it the cells are sized from the text, so `9` and `188` draw at two
different widths in the same box and a speedometer visibly rearranges itself
every time it crosses a hundred. With it the text is right-aligned into the
field and the spare cells on the left are blank — a four-digit panel showing
`42` still looks like a four-digit panel. A value too big for its field keeps
its last digits, which are the ones still moving. `digits: 0`, the default,
sizes the field to the text.

For a bound readout, `decimals` on the binding is what makes it a decimal one:
`decimals: 1` on an AFR gauge gives `14.7`, and the widget draws the point.

### Unlit segments, blocks and the cut of a digit

```jsonc
{ "type": "sevenseg", "rect": [30, 180, 440, 110], "text": "42", "digits": 4,
  "color": "#ffb44a", "ghost": "#3a2408", "backing": "#1c1206", "backing_gap": 6, "pad": 12 },
{ "type": "sevenseg", "rect": [530, 330, 440, 110], "text": "12.8", "digits": 4,
  "thickness": 12, "segment_gap": 2, "slant": 10, "ghosts": false }
```

- `ghost` is the colour of a segment that is not lit, and `ghosts`, true
  unless given, is whether those are drawn at all. With them a blank cell
  shows its faint 8, which is what makes a four-cell field showing `42` read
  as a four-digit display; `"ghosts": false` keeps the colour in the file and
  draws only what is lit.
- `backing` is a block behind each digit, one a cell and the full height of
  the readout, with `backing_gap` pixels (2 unless given) of nothing between
  one block and the next. No `backing` draws none, and then `backing_gap`
  means nothing and the digits are as wide as they are without it.
  `backing_radius` rounds the blocks' corners by that many pixels, never
  past half a block's shorter side.
- A digit on a block stands in the middle of it, with as much block to its
  left as to its right, slanted or not. With no block it stands at the left
  of its cell and the air after it is where the point goes.
- `pad` sets each digit that many pixels inside its cell at the top and
  bottom and at least that many at the sides, so a digit on a block stands
  clear of the block's edges. It works without a block too.
- `digit_width` is how wide a digit is before it slants, in pixels. Without
  it, or at 0, a digit is fitted to its cell: the cell less `pad`, one bar's
  thickness of air, and the run of the slant. Given, the digit keeps that
  width when it slants and the air is whatever is left, which is how a
  slanted figure nearly fills its block. On a block the point is drawn in
  the air to the digit's right and never off the block, so a readout that
  shows a point wants a bar's thickness left there.
- `thickness` is how thick a bar is, 4 unless given.
- `segment_gap` draws the ends of two bars that meet that many pixels
  apart. At 0 antialiased bars keep the hairline they always had and square
  ones touch at their corners.
- `slant`, whole degrees up to 60 either way, tips the digits inside their
  cells, positive to the right. The room comes out of each digit's width
  unless `digit_width` says how wide it is, so a digit stays in its own cell
  and on its own block. This is not `lean`:
  a lean slides the whole widget row by row, blocks and all, and a slant
  redraws only the bars, as parallelograms, in blocks that stay upright.

A readout always draws. A digit that does not fit its cell as asked is cut
down until it does, in this order: bars thinner than `thickness`, then less
`pad`, then less `slant`, and a `digit_width` no wider than the room. The
least a digit can be is three bars and a pixel between each pair, 5 pixels
either way at a thickness of 1; a cell smaller than that shows its block and
no digit. **Cluster > Check** says when a readout's digits are being cut
down or have no room at all, since the scene still builds.

None of it changes what a changed digit repaints: the bars that differ, where
they are now drawn, and the block behind them.

In the editor these are **Show unlit segments**, **Unlit colour** and
**Digit block colour** under Appearance, and **Gap between blocks**, **Block
corner radius**, **Digit inset**, **Digit width**, **Segment thickness**,
**Segment gap** and **Digit slant** under Shape. **Remove digit blocks** takes the blocks off again.
`examples/readout.scene` draws all of them.

## A trap worth knowing

Colours are written, not blended: the surfaces this targets have no alpha to
blend against. A "dim" version of a colour has to be an opaque dark colour, not
the bright one at low alpha -- that lands as the bright one. It is why
`sevenseg`'s unlit segments and `led`'s `off` colour are both specified the
long way round. Antialiasing is the one exception, and it blends by reading the
surface back rather than by asking it to.

## The frame rate as a widget

A host used to count its own frames and paint the figure over whatever the
scene had drawn, in a corner it chose. `fps` makes it a widget instead, so it
sits in the layout like anything else and moves without a rebuild of the
firmware:

```jsonc
{ "type": "fps", "rect": [8, 8, 120, 16], "color": "#7d8590",
  "scale": 2, "align": "right", "suffix": " fps" }
```

`text` is not required and any value given is a placeholder: the first
measurement replaces it. `suffix` is written after the number and defaults to
` fps`; set it to `""` for the bare figure.

It is not a gauge binding, and could not be. A frame rate is the toolkit's own
business rather than the car's -- nothing broadcasts it, and a display with no
bus at all still has one.

The host's only part is the clock, because this crate has none:

```rust
let mut meter = copilot::render::fps::Meter::default();
// once a frame
if let Some(rate) = meter.frame(millis_since_boot()) {
    copilot::render::fps::show(&mut scene.tree, rate);
}
```

### Measuring something from inside it

Drawing a rate costs frames, so a rate widget changes the number it reports.
That cannot be abolished, only kept small, and the window is what keeps it
small: the text is rewritten when the *displayed* figure changes -- about
twice a second -- not once a frame. Between changes the widget is untouched,
marks no damage, and costs the compositor nothing.

The figure is therefore an average over the window rather than an instant
rate, which is also the more readable number: an instant rate taken between
two frames swings through every value.

## Deliberately absent

`table`, `list`, `tabview`, `msgbox`, `calendar`, `spinbox` — all of them are
either interactive or assume a scrolling viewport, and a fixed instrument panel
has neither. A dashboard that needs a table has outgrown this toolkit.

`canvas` — an escape hatch for drawing arbitrary pixels from a scene file. The
scene format cannot express a program, and adding one would make a scene
something you have to audit rather than read.

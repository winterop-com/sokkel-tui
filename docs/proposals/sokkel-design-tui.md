# sokkel-design: the terminal side

What a terminal renderer needs from the contract, from building the spike in this repository, in the
shape the egui side's proposal took. Nothing here changes sokkel-design. The owner decides.

The spike's pictures are in `docs/assets/`: tidevann dark at 120 and 80 columns, tidevann light at
120, and the terminal theme at 120, drawn from the contract's resolved paints with the stand-ins
below.

## (a) What the terminal needs first

The same order as egui's, since the shell is the frame every page sits in: Button and TextField,
then focus and keys, then page state, page header and section, the table, the shell, the overlays.
A terminal has no pointer to fall back on, so every part's `keyboard` list must be complete; gaps
show up here first.

## (b) What does not map to cells

| Contract | In a terminal |
|---|---|
| Lengths in px, density | A control is one row whatever its px height. Density changes blank rows and side padding, never a row's height |
| `breakpoint-md` 768, `breakpoint-lg` 1024 | About 90 and 120 columns (at about 8.4 px a column). An 80x24 terminal draws the drawer form; from 120 the panel is a column. A phone is SSH from a phone or a tmux split |
| Alpha in paints | 86 of tidevann light's 470 paints carry partial alpha in a ground, edge or ink (`button.default.hover` is `#006aa0cc`). A terminal cannot blend, and principle 20 forbids mixing in the renderer |
| `disabled-opacity` | A terminal's faint attribute varies by terminal; a disabled ink needs to be a color |
| The radius ladder | One bit: rounded or square box corners. It survives (the terminal theme's surface radius is 0, ocean's 8, indigo's 10) |
| Text roles | One size. A role keeps its weight as bold; size, line height and tracking are not drawn. `statistic` and the hero roles could take big digits |
| Focus outline with an offset | No room outside a cell. The spike marks a focused row with a lead bar in `ring` |
| Elevations, the scrim | No shadows; a popup is its edge. The scrim covers cells of any color, so it cannot be resolved ahead of time |
| Tooltip | No floating box under a pointer that may not exist; see point 7 |
| Lucide icons | A terminal cannot choose its font. `typeface-terminal` names a Nerd Font, but an icon needs a Unicode and an ASCII fallback |
| Mod | Cmd almost never reaches a terminal program. Mod is Ctrl |
| Finger targets | Do not apply |

## (c) What the contract could hold

1. **Opaque paints.** Each piece says the surface it stands on (`standsOn`: `background`,
   `popover`, `sidebar`, `card`), and the resolver writes each paint flattened over it, with the
   disabled ink flattened at `disabled-opacity`, for every theme and scheme, checked like the rest.
   This replaces `flat` in `look.rs`.
2. **Cells per part.** Per size and density: rows, side padding in columns, and how its width is
   found. The breakpoints and check sizes in columns in `index.json`.
3. **Text roles in cells.** One table, role to bold, italic and ink, so every terminal renderer sets
   them alike. Today `text.rs` uses "bold from 500 up".
4. **Color depth.** Truecolor as resolved; for 16 colors, the ANSI map sokkel-ui's terminal package
   holds (`TERMINAL_COLORS` in `packages/terminal/src/look.ts`) made a contract value, so a sokkel
   terminal program in 16 colors looks native in a sokkel app's `TerminalView`; for no color
   (`NO_COLOR`), states said by words and glyphs, as principle 11 already asks. The nearest-of-256
   in `look.rs` is a stand-in until a 256 rule exists.
5. **Character sets.** The glyphs a part draws (sort arrows, chevrons, the spinner's frames, box
   corners, the status dot, the missing dash), each with a Unicode and an ASCII form, and a Nerd
   Font form for icons.
6. **Status per renderer.** A renderer field per part (`renderers: { egui: ..., tui: ... }`), so a
   third renderer neither blocks a stable part nor is left out of it.
7. **Tips in the status line.** A renderer without floating tips says a tooltip's words, and a
   disabled control's reason, in the status line while the control has focus.
8. **Keys.** Principle 17 gains: Mod is Ctrl in a terminal; no Alt chords; no `[` or `]` as a part's
   primary key, since with Option as Meta a Norwegian keyboard cannot type them.
9. **The scrim.** One rule for what is under a layer in cells: drawn faint, or each cell's colors
   flattened under the scrim at run time as the one allowed blend.

## (c2) What landed, and what is still asked

sokkel-design 0cd3072 (sokkel-design #31, tokens from sokkel-ui #659) holds points 1 to 9: opaque
`flat` and `faded` paints over each piece's `standsOn`, `cells` in the index and per part, the text
roles in cells, `colorDepth` with the `ansi-*` tokens and the OKLab rule for 256, glyphs.json,
`renderers` per part, principle 23 (tips in the status line) and principle 17's terminal note.
sokkel-tui reads all of it at that pin; its two stand-ins are gone. T1 to T5 were open there then;
the owner decided all five on 2026-11-17: T1 a (a role map, `colorDepth.ansi16.paints`: the
terminal's default, reverse video or an `ansi-*` index per color token), T2 as recommended (each
cell under a layer flattened under the scrim at run time in truecolor and 256 colors, two fixed
colors in sixteen and none, `colorDepth.underLayer`), T3 and T4 as below (in glyphs.json as
`edge-start`, `edge-end`, `focus-ring-start` and `focus-ring-end`), and T5 (`sokkel-egui` the egui
renderer's one name).

From building Button, TextField, PageState, PageHeader and Section on it:

1. **T3, decided by the owner (2026-11-17): b.** The end bars (`▏Filter▕`, brackets in ASCII) in
   the edge's flat color, inside the padding. glyphs.json could hold them as `edge-start` and
   `edge-end`.
2. **T4, decided by the owner (2026-11-17).** A focused one-row control (a button, a field's mark)
   draws a bar (`┃`, `>` and `<` in ASCII) in `ring` in the cell beside each end, outside its
   width, in the column the parts' cells keep between controls: half a cell off the box, as
   `focus-ring-offset` keeps it off, and visible where the ring and the ground are one color
   (tidevann dark's default button). Without color, reverse video. A row of a table or a list takes
   `focus-mark` in `ring` at its start (recommendation a). glyphs.json could hold the bar as
   `focus-ring-start` and `focus-ring-end`.
3. **A part on another surface.** `flat` is resolved over a piece's `standsOn` default. A ghost
   button in a section's head, an outline one in a popover, stands elsewhere: its hover ground's
   flat form is then off by the difference. sokkel-tui draws a fully transparent ground as no ground
   (the cell keeps its own), which is exact, but has no answer for a translucent hover there. The
   resolver could write `flat` per surface a part names (`standsOn` listing `card`, `popover`,
   `section-head-ground`), or the specs could name the surface a part's actions stand on.
4. **A missing paint.** `page-state`'s warning tone (`warning/8` ground, `warning/35` edge) has no
   resolved frame: `page-state.base.failed.frame` is the only failed frame. sokkel-tui draws a
   warning in the failed frame, its triangle and heading saying the tone.
5. **A critical section's rule.** The web's 2 px `critical` rule across the box's top has no cell
   form; sokkel-tui draws the top line heavy (`━`, `=` in ASCII). glyphs.json could hold a heavy
   rule beside `rule`.
6. **A graph's dot.** The section's dot grid has no glyph in glyphs.json; sokkel-tui draws `·`.

## (c3) The overlays in cells

dialog, dropdown-menu, select, command-palette and settings-dialog carry no `cells` note at
0cd3072. How sokkel-tui reads them, for
the notes they could take:

- **A popup** (a menu, a select's list) is a box whose border is its edge; its 4 px padding is no
  cell and its rows' 6 px a column. Every row is one row. While it holds a check row, a gutter of
  two columns holds the check. A separator is a row of the rule glyph; a group's label a row in the
  help role. It opens under its trigger, over it when there is no room under; a submenu at its
  row's end, its first row level with the row.
- **A dialog** is centered: `sm` 46 columns, `md` 61, `lg` 80, `xl` 107, `full` the window less 4,
  at most the window less 4 across and 2 down. Its 16 px padding is two columns across and a row
  down at regular; its pieces a blank row apart at regular. The footer is a rule row and a row of
  verbs on the footer's ground. Below md it is a sheet filling the window, no edge.
- **The command palette** is the dialog's box, 46 columns (384 px) a third of the way down; below
  md the window's width less 4, a row from the top. The search is a row on its tint; a group's title
  a row; each command one row, its keys as caps (a sequence as `G then R`); the list at most 60
  percent of the window.
- **The settings dialog** is 107 by 39 cells (896 by 704 px), at most the window less 4 across and
  2 down: a head row over a rule, a 27-column column (224 px) under a rule at its end, the pane
  padded two columns, settings ruled apart, a control at the row's end from 61 columns of pane
  (512 px) and under its words below that, the dialog's footer. Below md a list, then a section
  with Back, each filling the window.
- **What lies under them** is flattened under the scrim, as T2 decided (2026-11-17).
- **A select's focus.** The field variant shows focus by its focus edge, as a text field does; the
  quiet one, which draws no edge, by the bars beside it (T4).

## (c4) The dashboard in cells

The chart family (dashboard-panel, stat-panel, time-series-panel, chart, at 9095168) has no `cells`
notes yet. sokkel-tui draws this reading of it, and asks for it, or a better one, as their notes:

1. **The grid.** Twelve columns of the grid's own width, panels a column apart and rows a row apart
   (none at compact). Wide from 1024 px (122 columns), tablet-wide from 640 px (76 columns),
   phone-wide below, as the spans already say.
2. **The panel.** A box in `panel` ground and edge; the head one row (title, subtitle a column after
   it, the stale mark, the tools at its end, 3 columns each) over the head's rule; the body padded
   two columns across and a row down at regular (one and none at compact), none when flush; the
   foot a rule and a row. Loading draws the spinner and `Loading` in the content's place: a cell has
   no half strength, so the content cannot stay under the bar.
3. **The stat tile.** A box; the head a row (the title, the change at its end, which drops what it
   is against before the title is cut); the value in `text.statistic` (text is one size, so large is
   its weight) with the unit a column after; a note or the stale mark; the meter two rows (a track
   of `rule-heavy`, the reading's color as far as it goes, `muted` past it, the tick at the target,
   then `Target` and its figure); the sparkline the foot row. The tile's height in rows follows
   what it holds, not 112 px.
4. **Glyphs asked for.** A sparkline's eight levels (`▁▂▃▄▅▆▇█`, ASCII `_.-=+*#@`) and the stale mark
   (`◷`, ASCII `!`), drawn as sokkel-tui's own until glyphs.json holds them.
5. **The time series.** Lines in braille, two by four dots a cell (`*` a cell in ASCII), each
   value's dot joined to the next; a dashed reference every other pair of dots. One series with an
   area draws it as block columns in eighths of a cell; several series draw their lines alone,
   since overlapping areas cannot share a cell. The value labels at the plot's start (the middle
   one only with a row of its own), grid lines across in `grid-dot`, the axis line under the plot
   and the category labels under it, as many as fit. The legend a row of swatches (`■`) and names,
   or a table of min, max, avg and current. Stacked series draw a column of bands a category, a boundary inside a cell drawn by the block's
   ink (the lower series) over its ground (the upper one); a stepped line holds its value, then jumps.
6. **The trend's faintness.** The web draws the spark area at low alpha; a cell draws the levels in
   the reading's color (or `muted-foreground` with no reading), opaque.

## (c5) A banner part

The shell pattern names a `banner` slot (between the top bar and the content, not scrolling, for a
state that holds) and sokkel-ui has a `Banner` in four tones, but the contract has no banner part
and no banner paints. sokkel-tui draws one row there, as its reading:

1. **Grounds.** The web's tone at 12 percent is a mix a renderer may not make. sokkel-tui stands a
   critical banner on page-state's `failed` frame ground and a warning one on its `failed+warning`
   frame, the nearest resolved tints; info and good stand on `card`. Banner paints in the contract
   (ground, edge and ink per tone, flat) would settle it.
2. **The row.** The tone's mark (`circle-alert`, `triangle-alert`, `info`, `check`), then the words
   in the label role and the tone's ink, cut short; when cut, the whole of them is the status
   line's tip. It takes no row while there is none, so the page moves down a row when it shows.
3. **Asked for:** a `banner` part with its words, tones, paints and a `cells` note; whether a banner
   carries actions (Retry) or a dismiss in a terminal.

## (c6) A masked field, and a prompt

parts/text-field has no masked input. sokkel-tui draws one as its reading: `masked`, each character
the `bullet` glyph, a column each, the value never on screen, one line; a paste lands in it (control
characters and newlines left out). A spec could say whether a masked field offers a reveal, and its
words. sokkel-tui also puts parts/dialog and parts/text-field together as a `Prompt` (one field,
Submit and Cancel, Enter submits, Escape cancels): a pattern rather than a part, which the contract
could name.

## (c7) Health states

The status vocabulary (`status-<state>`) holds a run's states. A health check's own (ok, warn, fail,
error) has none, and an app that maps them onto run words prints "succeeded" where an operator
expects OK. sokkel-tui lets an app name its state and give a tone (`Cell::toned`, `StatusTone`:
good, warning, critical, info, quiet), its dot and word in the tone's tokens, and a rail entry carry
such a dot (`RailEntry::status`), its word in the status line on focus. Asked for: health states in
the vocabulary (`status-ok`, `-warn`, `-fail`, `-error`), or a tone a status may name.

## (c8) The terminal handed over, a pane in a dialog

Asked by an app on sokkel-tui 0.2.0; read against contract 0.32.2 and sokkel-ui.

1. **The terminal handed over.** A terminal app runs a child process (a game, an editor, a pager)
   that needs the terminal while it runs. No other renderer has this: a web page and an egui window
   never give up their screen. sokkel-tui takes it as runtime, not look: a command answers
   `Ran::Suspend`, the runtime leaves raw mode and the alternate screen, the app runs the child in
   `ShellApp::suspended`, and the runtime takes the terminal back with the frame as it was (the
   rail, the route and its history, focus, the open layer). Nothing is drawn meanwhile, so the
   contract need not say anything; it could note, under patterns/shell's renderer-specific notes,
   that a terminal renderer hands the terminal over this way and keeps the frame's state.
2. **A command the app asks for.** sokkel-ui's `useShell().openPalette` and an app's own handlers
   run anything from a press. sokkel-tui's app asks with `ShellApp::take_command` (a dialog's button
   pressed), and the runtime runs it as a shortcut runs it; `OPEN_PALETTE` is the palette's own id
   for that and for a key of the app's (the palette part keeps Mod+K and turns the list's Ctrl+P
   off, as written). Nothing for the contract.
3. **A detail pane in a dialog.** parts/detail-pane says the pane stands on the side panel's
   `sidebar` ground; sokkel-ui's `DetailPane` paints no ground at all, so in a dialog it stands on
   `popover`. sokkel-tui follows sokkel-ui: the pane has no ground of its own, and it scrolls in its
   room as the side panel's content and the dialog's body do. Below `breakpoint-lg` patterns/shell
   makes the panel a sheet rather than a dialog, which is the contract's own answer to a narrow
   window. Asked for: whether a detail pane may stand in a dialog's body, and if so whether its
   sections keep their 16 of padding inside the body's own 16, or drop it.

## (c9) Meter, rating, tags field, notification inbox

Answered in sokkel-design fda381b (#154): each part now has `cells` from this reading, glyphs.json
holds the star, star-empty, bell and bell-off, the tags field paints its refused frame, disabled
frame and marked option, the chip stands on a field (`alsoStandsOn`), the notice stands on
`popover`, and `full` is a plural. The chip remove's 0.7 opacity and its hover as solid colors are
answered in 4309a15 (#155): the remove is keyed by tone (`chip.<tone>.rest.remove`,
`chip.<tone>.hover.remove`) with a `solid` and `solidOn` form that folds the opacity in; 5910b99
(#156) adds the remove over a selected chip (`chip.<tone>.selected.remove`, `selected+hover`),
which sokkel-tui does not draw yet: its chips are never selected.

Four preview parts of contract 0.37.2 with no `cells` note yet. sokkel-tui drew this reading of
them, and asked for it, or a better one, as their notes:

1. **Meter.** Two rows: the label (action role, contract 0.37.5) at the start and the value at the end, a column at
   least between them, the label cut first; then the track across the whole width in
   `rule-heavy`, as the stat tile's meter is drawn (c4): the indicator's ground from the start
   over the share, rounded to whole columns, the track's ground past it. Without color the track
   past the value is the light `rule`, so the share still reads. The critical value's medium (450) is not bold in a cell.
2. **Rating.** One row of stars a column apart (2 px rounds up to one column), `sm` and `md` alike.
   A star not given is the empty star in `muted-foreground`, opaque: 40 percent cannot be drawn, and
   the glyph's shape carries the difference. Shown, a fraction rounds to the nearest whole star (a
   cell holds no part of a star); the words keep the figure (`Rated 3.6 of 5`). As a choice, a star
   is a one-row control: keyboard focus is `focus-ring-start` and `focus-ring-end` in the gaps
   beside it (T4), reverse video without color; the pointer's preview (70 percent in the web) is
   the given glyph in `muted-foreground`, as is a disabled star given, since the star paint has no
   `faded` form. The focused star's name (`2 of 5 stars`, after the label) is the status line's tip.
3. **Tags field.** The field frame every field shares; the control one row while the chips and the
   input fit, wrapping to more rows when they do not (the 4 px between rows is no blank row), each
   row with the frame's edge at its ends as a text area's rows. Chips a column apart (4 px rounds
   up to one); a chip is its label and the remove `x` a column after it, padded a column each
   side. The input takes the rest of the last row, never narrower than 96 px (11 columns), else a
   row of its own; the placeholder only while there are no tags. The remove button is a pointer
   target, not a stop: Backspace takes tags off from the keyboard, and the button's name is the
   status line's tip under the pointer. The issue mark takes its columns from the input, so an issue
   never changes the rows. The suggestions are a box under the control at its width (the 4 px above
   it is no row), the marked row taking `focus-mark` in ring. Asked for: a `field` surface in the
   chip's `flatOn` (the chip stands on the field's ground, which is neither the page nor the card;
   sokkel-tui uses `flat`); the remove's rest opacity 0.7 as a color, and its hover ground flattened
   over the chip; `tags-field` paints for invalid, warning, disabled and a marked suggestion (it
   borrows `text-field.base.*.control` and the focus mark today); and `full` as a plural (`Up to 1
   tags` reads wrong).
4. **Notification inbox.** The bell a ghost icon button; while any is unread, the count stands in
   its end pad (badge role, `critical-foreground` on `critical`, `99+` past 99), since a cell cannot
   hang a badge over a glyph's corner. The panel a box 320 px (38 columns, at most the window less 4)
   on `popover`, its end level with the bell's, under it or over it where there is more room. The
   head one row, padded a column, Mark all as read at its end, over a rule teed into the box. A
   notice padded a column: the tone dot, a gap, then title, line and when, a row each (a title and a
   time side by side in about 28 columns cut the title); unread on its wash, the title in the body
   role (450 is not bold in a cell), a `status-dot` in `primary` at the title row's end. 384 px is read as 21 rows, then the list
   scrolls. Keyboard focus `focus-mark` in ring down the notice's rows. Empty: the bell over the
   words, centered, a blank row above and below at regular. Asked for: the notice paints over
   `popover` (they carry only `flat` over `background`); a paint for the count (it uses the
   `critical` tokens); a struck-through bell; whether opening a notice keeps the inbox open (it
   does here, as sokkel-ui's popover does).
5. **Glyphs asked for.** A star given and not given (`★` `☆`, ASCII `*` `.`) and a bell (`⍾`, ASCII
   `!`), drawn as sokkel-tui's own until glyphs.json holds them, with a Nerd Font form where one
   exists (`nf-cod-bell`).

## (c10) The video parts in cells

**Decided by the owner (2026-12-05), reading a as it stands**, written into sokkel-design bff250b
(#236): principle 21, `cells.pxPerRow` and `cells.rules` (a picture is the app's; a held control
stops 500 ms after the last press), each of the six parts' `cells` note, the new paints
(detection-overlay `steppedBack`, camera-wall's chips on `terminal`, detection-gallery
`confidence`) and the glyphs asked for below. sokkel-tui draws all six as those notes say (on the
`video` sheet). A track color's own forms in cells (its stepped-back form, its selected wash and a
lost follow's crosshair) are `primary`'s, as the owner decided on C10's second point (2026-12-05,
sokkel-design open questions, C10): a mark of any affiliation steps back to `primary`'s
`faded.steppedBack` form and is washed in `primary`'s selected flat ground, as sokkel-tui draws it.
The timeline's span is drawn at its full-strength form, its hover form, as the owner decided C10's
last point (sokkel-design e5af65b, #245): the 85 percent over the lane is not drawn in cells,
since the lane under it is translucent and cannot be resolved. C10 is done. The same commit stands
camera-wall's tile on `terminal` (`standsOn.tile`), so its hover wash (`base.hover.tile`) and focus
ring flatten over the tile, not over `background` (a near-white wash in light before); sokkel-tui
draws the hover wash on the tile's cells where no picture is drawn, as the tile's `cells` note
says, and detection-gallery's (its `hover` over the page, which stood right) under the rows beneath
the crop. Not read for cells yet in the contract, and not drawn: the camera wall's asleep wake and
facts.

Six parts stable in contract 0.37.6 that sokkel-tui does not draw yet, none with a `cells` note:
detection-timeline, camera-control, detection-overlay, video-follow, camera-wall and
detection-gallery. sokkel-ui has built them; sokkel-egui is porting them. This is sokkel-tui's
reading, asked for as their notes, before it draws them.

0. **The picture is the app's.** A cell holds no picture. A terminal can show one only through a
   graphics protocol (kitty, sixel, iTerm2) that many terminals, tmux and SSH sessions lack, or as
   half blocks (`▀` with a ground and an ink, two pixels a cell) that an app draws itself. sokkel-tui
   reads every picture in these specs (a feed, a poster, a crop, a preview clip, the followed view)
   as the app's: the part leaves the picture's cells to the app (`Picture` hands back the area, in
   cells and in the picture's shares) and draws everything else around and over them. With no
   picture the area is the `terminal` ground, as a camera offline is. Asked for: a line in each
   spec that a renderer that cannot draw the picture leaves it to the app, and draws the rest.
1. **Cell shape.** A picture of a shape (16:9, a square) needs the cell's own shape: a cell is
   about 1 wide to 2 tall (8.4 by about 17 px at a 14 px glyph). A 16:9 tile `w` columns wide is
   `round(w * 9 / 32)` rows; a square crop `w` columns wide is `round(w / 2)` rows. Asked for:
   `cells.pxPerRow` (or the ratio) beside `pxPerColumn`, so every renderer in cells rounds the same.
2. **Detection timeline.** A grid: the lanes' names (cut with an ellipsis, at most 16 columns,
   12 px apart reads as one column) then their tracks; each lane one row (20 px tall is a bar), no
   blank row between lanes (4 px). The track is the lane's `flat` ground across its columns; a span
   covers the columns from its start to its end, rounded outward so a span never vanishes (no
   narrower than 1 column, as 4 px is), in its color: the alerts lane's in `critical`, else
   `track-<affiliation>`, or `primary`. The 4 px inset top and bottom is no cell: a span fills its
   row. The playhead is the column at the moment, a vertical box line (`│`) in `foreground` over the
   lane's and the span's ground; the 2 px past the track is no cell. The axis is one row under the
   tracks, the ticks' times in `muted-foreground`, each at its column, the last held inside the end;
   fewer ticks where the times would touch (a tick's words and one column apart). Seeking: Tab to
   each span, Enter seeks to its start; a press on a lane seeks to that column's moment. Focus is
   `focus-ring-start` and `focus-ring-end` beside the span where the lane has the room, else reverse
   video. Asked for: the span's 85 percent as a `flat` over the lane's ground (the span paint has
   only `ground` today), and its hover (full strength) as the resolved color. **Decided (C10,
   e5af65b):** in cells every span is its full-strength form, its hover form.
3. **Camera control.** The pad is three rows of three icon buttons, each 3 columns (the glyph padded
   a column each side), a column apart (4 px), on the pad's `flat` ground padded a column across
   and no row down (6 px); home `ghost`. The zoom is a column of two icon buttons a column right of
   the pad (12 px), zoom in over zoom out, in its first two rows. The presets a row of small outline
   buttons under the pad, the one it stands at `secondary`, wrapping. **Held** is the hard one: a
   terminal reports a key down, and its own repeats, but no key up, except under the kitty keyboard
   protocol with release events. sokkel-tui reads held as: a direction or zoom from the keyboard
   moves while presses keep coming (the terminal's repeat), and stops `hold` ms after the last one
   (about 500, past a terminal's first repeat delay); a pointer press holds until its release, which
   mouse reporting does carry. Where the kitty protocol reports release, release stops it at once.
   Arrows on the pad move; diagonals only by the pad's buttons, since two arrows held at once never
   arrive. Asked for: a renderer note for a held control without a key-up event, and the glyphs below.
4. **Detection overlay.** Each box in shares of the picture's cells, snapped outward to whole cells
   (a box narrower than 2 columns or shorter than 2 rows is drawn as the marker). `box` is the box
   drawing outline (rounded corners at `radius-mini`, as the radius ladder's one bit says) in the
   detection's color, over the picture's cells, keeping their grounds; `brackets` only the four
   corner glyphs and one cell of each arm; `marker` the `status-dot` at the box's center. The tag is
   one row on the row above the box (inside its top row when the box touches the picture's top):
   the `status-dot` in its color, then its label, its id with `ids`, and its confidence, a column
   apart, in `terminal-foreground` on the tag's ground flattened over `terminal`, padded a column.
   450 is not bold in a cell. A tag wider than the room left is cut with an ellipsis; tags that
   would overlap keep the one drawn last (the selected, then the later in `detections`). A trail is
   not drawn: a 2 px line through centers has no cell form short of braille dots, which few fonts
   draw evenly. Selected: its outline in the heavy box glyphs, its box's inner cells on its color's
   wash flattened over the picture where the picture is the app's ground; the rest step back to
   their color's `faded` form (45 percent cannot be drawn). Focus: reverse video on the tag. Asked
   for: the tag's ground and the selected wash as `flatOn.terminal`; a stepped-back form of each
   track color (`track-<affiliation>` at 45 percent over `terminal`) as a color; whether a renderer
   that cannot draw a trail may leave it out.
5. **Video follow.** The banner one row in the picture's top start corner, padded a column at its
   start and none at its end: the crosshair glyph in the detection's color (its stepped-back form
   while lost), Following and its name, then the release button (`x`), on the container's ground
   flattened over `terminal` (the blur has no cell form). The view is the app's (0): sokkel-tui
   works out the region the spec says (room times the larger side, at least a fifth, kept inside)
   and hands it to the app in the picture's shares, and draws the overlay's marks scaled to it; the
   easing is a step a frame on `motion-base`.
6. **Camera wall.** A grid of tiles as many as fit at `min` (xs, sm, md, lg read as 24, 32, 40 and
   48 columns), a column apart (8 px) and no row (8 px). A tile is its picture (0) at 16:9 (1); the
   state chip on its top row, a column in: the `status-dot` (live `good`, recording `critical`,
   offline `terminal-faint`, connecting the spinner) and the state's word, on the chip's ground
   flattened over `terminal`; the detections chip at the same row's end (the eye-scan glyph and
   the count's phrase); the name on the foot row, a column in, cut with an ellipsis, on the name's
   ground as one solid row (the fade from 85 percent to nothing has no cell form: the foot row is
   the fade's start). Recording's breathing is a steady dot (motion is frames, and a breath of
   ground is a blend). Offline: the camera-off glyph in the middle, in `terminal-faint`. Alert: the
   tile drawn inside a box of `critical` (its first and last row and column given to the ring), the
   picture inside it. Focused: first and two by two, from 42 rem (about 80 columns). Keyboard focus
   is the ring's box in `ring`, reverse video on the name row without color. Asked for: the camera-off,
   eye-scan, enlarge and shrink glyphs, and the chip's and name's grounds over `terminal`.
7. **Detection gallery.** The same grid at `min` (xs, sm, md as 16, 24, 32 columns); a tile a column
   of the square crop (1), then the name row (the `status-dot` in its track color, then the label at
   the badge role, cut), then the place row (place and time apart by `·`, `muted-foreground`), with
   no blank row between (6 px). The confidence on the crop's top row, a column in from its end, on
   its ground flattened over `terminal`. Selected: the tile on `primary` at 10 percent flattened over
   the page, its name row's first column `focus-mark` in `primary`. Alert: the crop's top row and
   bottom row in `critical` box rules. The preview is the app's (0). Asked for: the confidence's and
   the selected tile's grounds as `flat` forms.
8. **Glyphs asked for.** Arrows left and right and the four diagonals (`←` `→` `↖` `↗` `↙` `↘`,
   ASCII `<` `>` and none for the diagonals, where `\` and `/` stand), home (`⌂`, ASCII `H`), zoom
   in and out (`+` `−`), a crosshair (`⌖`, ASCII `+`), camera-off, eye-scan, enlarge and shrink
   (Nerd Font forms where they exist).

## (c11) Simple parts in cells

Ten stable parts of contract 0.37.6 that sokkel-tui now draws: badge, chip, stat, group-label,
unfoldable, choice-list, description-list, issue-count, api-link and problem. Problem has a `cells`
note and is drawn as it says. The other nine have none; this is the reading sokkel-tui drew, asked
for as their notes, with what each lacks.

0. **What they share.** A chip-shaped part (badge, chip, the issue count's face, the API link) is
   one row with a pad column at each end; where it draws an edge, the edge is `edge-start` and
   `edge-end` in those pad cells, as a button's is (T3), and keyboard focus on it is the ring in the
   cell beside each end (T4). Without color the ends are typed brackets, so a chip still reads as
   one, and focus is reverse video. Grounds are the paints' `flat` form, `flatOn` for the surface a
   part is told it stands on. Text at 450 or 500 is not bold in a cell. The code face and tabular
   figures change nothing in a cell. In sixteen colors a tone's wash and its ink both map to the
   tone's index (`colorDepth.ansi16` by source token), so the words would vanish into their ground:
   there the wash is dropped where it lands on its ink's color, and the words stand on the
   terminal's own ground (a chip, a badge, the issue count's face, the problem's box). Asked for: a
   line in `colorDepth.ansi16` saying what a wash under its own ink becomes.
1. **Badge.** One row: a pad column at each end (6 px), the words in the badge role, an icon a
   column before or after them (4 px rounds up to one). The edge only where the paint shows one
   (outline and the kinds; default's transparent edge is none). Drawn as a link it is a stop:
   focus is the ring, the pointer underlines a link badge and washes a ghost one. `kindOf` is drawn
   as a 32-bit FNV-1a hash of the name's bytes, modulo six, in the order blue, green, jade, pink,
   teal, violet. Asked for: the hash `kindOf` uses, written into the spec, so every renderer gives a
   name the same color.
2. **Chip.** One row at both sizes (`control` is the body role, `text.xs`, and its 10 px pad still
   one column). Icon, a column, the words; a menu's trigger ends in a column and `chevron-down`, an
   external link in a column and an arrow up and right. The remove button is `x` a column after the
   words, the end's pad column after it, as the tags field's chip. Focus on the face is the ring
   beside the chip; on the remove button, the ring in the cells beside the `x`, inside the chip. The
   pointer over a pressable face underlines its words; over the remove, the remove's hover paint
   (`selected+hover` over a selected chip). The menu is the app's dropdown under the chip; the
   title is the status line's tip. Absent's dashed edge has no cell form: it is drawn whole in
   `border-strong`, its muted words telling it from outline. The tags field's own chips are left as
   they are (body role, on `field`): the public chip uses the badge role the spec names. Asked for:
   an `arrow-up-right` glyph (sokkel-tui draws its own `↗`, ASCII `^`); whether a dashed edge may be
   drawn whole where it cannot dash.
3. **Stat.** Plain: a column of rows with no blank row (4 px): the label after the dot and a
   column; the number, then the unit and the change a column apart (8 px), the change's arrow a
   column before its words; the note; the trend as a sparkline across the column (8 px above it is
   no row). Tile: a box in `radius-surface`'s corners, its edge `border-strong` on `card`, padded 2
   columns across (16 px) and a blank row down at regular, none at compact; the label in the label
   role. The plain number is `text.page` at 500, not bold; a tile's number and `lg` are the
   statistic role, bold (one size, so `lg` is the tile's number; `statistic-hero` would be bold
   too). Emphasis edges the tile in the dot's own color, opaque. Focus draws the tile's edge in
   `ring`, reverse video on the label without color. A number is never cut. Asked for:
   `arrow-up-right` and `arrow-down-right` (the change uses `arrow-up` and `arrow-down`); a word on
   emphasis for a renderer that cannot blend (the dot's color at 55 percent has no paint: an opaque
   edge is drawn).
4. **Group label.** One row, the words in capitals in its paint's ink, cut with an ellipsis; the
   tracking is not drawn. The rail keeps its own group titles.
5. **Unfoldable.** The row is one row padded a column at each end (4 px): the web's row reaches past
   the column, so in cells the pad columns are the row's own and the focus ring, drawn inset in the
   web, stands in them. `chevron-right`, a column, the heading (body role), the aside at the end in
   `muted-foreground` a column at least from the heading. `layout.indent` 22 px is three columns,
   under the heading's start: the summary and the content start there, with no blank row (8 px and
   the summary's 6 px up). The pointer washes the row. The content is the app's: the part says the
   rows and the area. Nothing asked.
6. **Choice list.** A choice is its label's row and, with a description, a second row under it,
   padded a column across (10 px) and no row down (8 px), no blank row between choices (2 px); the
   radio one cell, a column after the pad and a column before the words (12 px). glyphs.json has no
   radio: a chosen one is `status-dot` in `primary`, one not chosen `grid-dot` in `input`, which
   keeps them apart without color. Focus is the ring in the cells beside the radio. Asked for:
   `radio-on` and `radio-off` glyphs (`●` `○`, ASCII `(*)` `( )`, or one cell `*` `o`).
7. **Description list.** Every line one row; the 8 px (sm 4 px) between rows of pairs is no blank
   row. Side by side the term column is `termWidth` in columns (96 px is 11; `auto` the longest
   term up to 40 percent), a column before the values; a term too long for its column wraps in it,
   a value in the rest; a wide fact's value under its term. Stacked: term over value (2 px is no
   row). In a row: a column between term and value (6 px), two between pairs (20 px, sm 16 px),
   wrapping by pairs. `columns` 2 sets two to a row from 90 columns of the list's own width, 3
   columns apart (24 px; sm 2). Asked for: whether `columns` reads the breakpoint against the
   window or the list's own width (a list in a side panel is narrower than the window).
8. **Issue count.** The face one row: the edge in its end cells, each figure its mark, a column and
   the count grouped by thousands; between the two figures a column, the box's upright line in the
   face's own edge color, and a column (8 px pads). The list a box on `popover` above the face at
   its start, under it where there is no room above, 42 columns at most (352 px) and the window less
   4; each issue two rows, padded a column: mark, a column, the label in `muted-foreground`, under
   it the issue cut to the row; the marked entry on the entry's hover ground. Asked for: the
   warnings' rule as a paint (warning ink at 25 percent, flattened over the face); a `popover`
   surface for `issue-count.base.focus.entry` (it has `flatOn.card` only).
9. **API link.** One row on `muted/50` flattened, its `border` edge in its end cells (8 px at the
   start is one column): the method in capitals, a column (6 px), the path cut with an ellipsis (its
   whole text the tip), then a column and the copy button's one cell. With `href`, a column and the
   arrow up and right after the path; with `open`, the arrow ends the chip and there is no copy
   button. The copy button is quiet until hovered and shows `check` once pressed, saying
   words.copied. Focus on the path or the copy button is the ring in the cells beside it, inside
   the chip; on an open chip, beside its ends. Copying and opening are the app's (OSC 52, a
   browser). Asked for: a `copy` icon (sokkel-tui draws its own `⧉`, ASCII `c`) and
   `arrow-up-right`.
10. **Problem.** Drawn as its `cells` note says. Asked for: a hover ground for the technical row
    over the problem's box (`unfoldable.base.hover.row` flattens over the page, not over the box's
    tint), so it is not drawn yet; the problem's focus ring paint (it borrows the unfoldable row's).

## (c12) More fields in cells

The second batch of fields, built at contract e2ecabf: yes-no, time, date, computed, secret and
color fields, the repeated group, the period picker, the tree select and the code editor. Where a
spec has a `cells` note sokkel-tui drew it as written; these are the readings it made where the note
is missing or leaves a question, and what it asks the contract for.

1. **No Alt chord to open a popup.** The time, date and color fields open their popup with
   Alt+ArrowDown on the web. A terminal part answers no Alt chord (Option as Meta fights keyboards
   that type brackets with it), so Down in the input opens it. Asked for: Down (alone, in a
   one-line input) as the cells key beside Alt+ArrowDown in the three specs' `keyboard`.
2. **Date field.** No `cells` note. Drawn as the time field's: the label and the control one row
   each, Clear (`x`) and the pick a column each with a column before it. glyphs.json has no
   calendar icon, so the pick is `chevron-down`. The calendar is a box under the control (popup
   edge, `radius-surface`): the month's name centered between `chevron-left` and `chevron-right`
   (which page it), the weekdays' short names in `muted-foreground`, then a row a week, each day two
   columns right aligned and a column between them (a 28 px cell rounds to three columns), the
   column either side of the focused day holding `focus-ring-start` and `focus-ring-end`. The chosen
   day on its fill and bold, today on its ground. A shut day's paint is `muted-foreground` at
   `disabled-opacity` with no faded form, so it is drawn in `faint`. The spinner while the calendar
   loads is not drawn: nothing loads. Asked for: this as the `cells` note; a `calendar` icon; a
   `faded.shut` form for `date-field.base.shut.day`; the month and weekday names as words (the spec
   has none; sokkel-tui carries English defaults of its own, `DateWords::months` and `weekdays`).
3. **Color field.** No `cells` note. The control is the text field's with Clear and the swatch at
   its end, the swatch the `swatch` glyph in the value's own color (an app's color is data, drawn as
   given in the terminal's depth, never a paint), the empty `checkbox-off` box while there is none.
   The picker's area and hue strip are gradients a renderer may not mix (principle 20), so in cells
   each is a row of words the arrows change: the area's `areaValue` after a swatch of the color, the
   hue's word and its degrees after a swatch of the hue; the focused row takes `focus-mark` in
   `ring`. The swatches are eight to a row, each a glyph with a column either side that holds its
   ring (the value's in `foreground`, keyboard focus's in `ring`). A key press carries no Shift, so a
   tenth is PageUp and PageDown. The field has no paints of its own for its control, Clear or the
   picker's box: the control is `text-field.base.*.control`, Clear `date-field.base.*.clear`, the box
   `popover` and `border`. Asked for: the `cells` note; `color-field.base.*.control`, `.clear`,
   `.swatch` and `.picker` paints; PageUp and PageDown beside Shift in `keyboard`.
4. **Code editor.** No `cells` note. Every line is a row; the field variant draws the input edge at
   each row's ends as a text area does, the pane none, the line variant one row with no gutter. The
   gutter is the numbers right aligned with a column each side (12 and 8 px), at least five columns
   (40 px), on the gutter's flat ground; the lint gutter two columns (16 px) with `status-dot` in the
   mark's tone. The text is padded a column each side and scrolls both ways to keep the caret in
   view. A range mark is underlined in its tone (the underline's color, where the terminal draws
   one), a line mark washes the line, the active line its flat ground. Bold for a heading and the
   matched letters at 500 do not apply. The mark's message, which the web shows on hover, is said in
   the status line while the caret is on its line. sokkel-tui colors JSON, YAML, SQL and shell with a
   small scanner of its own; markdown, jq and jinja draw in the text's ink. Not drawn yet: the
   selection (a key press carries no Shift), bracket matching and colors, indent guides, completion,
   hover tooltips, the schema checks, find and replace, folding, wiki links. Asked for: the `cells`
   note, with how the completion list and the find bar stand in cells.
5. **Time field.** Its note leaves the zone's place open: drawn a column before the frame buttons, at
   the control's end, as the web's flex puts it. The list is 16 columns inside its edge (128 px).
6. **Secret field.** Replace stands a column before the control's end so its focus ring has its
   cell, rather than over the control's `edge-end`. The reveal's tip says its word and its keys
   (`Show`, `Enter Space`), as the note asks. `setAt` relative to now is the app's words
   (`set_when("3 days ago")`): sokkel-tui has no relative-time formatter.
7. **Yes-no field.** As the note says. `disabled` fades the choice's ground and edge by their
   faded form and the options' ink by the text field's disabled control's; the chosen option has
   no faded form, so a disabled answer is told by its bold alone. Asked for: a `faded` form for
   `yes-no-field.base.chosen.option`.
8. **Repeated group.** As the note says; the box's 12 px padding and the 12 px between a row's head
   and its fields are each a blank row at regular, none at compact. `shut.moveUp` carries
   `faded.shut` but `shut.moveDown` does not, so Move down shut is drawn in Move up's faded ink.
   The drag scope (`RepeatedDrag`, the grip) is not drawn yet. Asked for: `faded.shut` on
   `repeated-group.base.shut.moveDown`.
9. **Tree select.** Without the app's `search`, a typed query filters the loaded nodes, and
   sokkel-tui lists the matches flat with their path after them, as the app's search results stand,
   rather than the tree pruned to them. Down in the search moves to the tree (the web reaches it
   with Tab). The trigger has no disabled paint; it is the text field's disabled control's. Asked
   for: whether a local search should list matches flat or keep the tree; a
   `tree-select.base.disabled.trigger`.
10. **Period picker.** As the note says. The typed input's issue is said once the text is not
    empty (the spec's `empty` sentence is kept in the words but not shown while the input is empty,
    as `onIssueChange` hears none then).

## (c13) Content parts in cells

Seven stable parts sokkel-tui now draws: markdown-view, json-tree, letter, item-card, task-card,
sortable-grid and board-item-panel. Only json-tree has a `cells` note; it is drawn as written.
For the others this is sokkel-tui's reading, asked for as their notes, or a better one:

1. **Markdown view.** Blocks a blank row apart at both densities: the 8 px block gap is under a
   row, but paragraphs with no row between them read as one in a cell. The headings take their
   level's role and differ by nothing else (a cell has one size): asked, whether h1 and h2 want
   more in a cell (a rule under h1, the theme's `page-title-ink`). A list two columns in, its
   marker in the inset (`bullet`, `1.`, a task's `checkbox-off`/`checkbox-on`). A quote
   `rule-start` in `border-strong`, its words two columns in. A table in its columns' widths,
   shrunk to the view and its cells wrapped (it cannot scroll sideways); a column apart is the
   box glyphs' down, the head row on `muted` in the column-head role, with no rules across:
   asked, glyphs.json's box crossing and top and bottom tees (`┼ ┬ ┴`, ASCII `+`) to draw a full
   grid. A fence a box in `border` with its language at the top's start and Copy at its end, its
   lines cut at the edge with an ellipsis, highlighted by a small reader of keywords, strings,
   numbers and comments in the `code-*` colors: asked, whether the contract wants a cells
   highlighter at all, and a paint for the fence's box and ground (it has none here). A diagram
   and display math are drawn as their source in that box. An image is its alt text and address in
   `muted-foreground`, nothing fetched, as with images off. A link to a note that does not exist
   is `muted-foreground`: asked, a solid paint for the 60 percent. A focused link is in reverse
   video (a ring beside a word in a sentence would cover the words beside it); a copy and a
   folding title take the ring: asked, as T4 for controls inside prose. A callout a box in its
   kind's edge on its ground, its icon a column before its title, its body under the title, a
   folding one's chevron at the title row's end. glyphs.json has no callout icons: note `info`,
   tip `circle-check`, important and caution `circle-alert`, warning `triangle-alert`; asked, the
   five icons by name. In sixteen colors a wash whose ink takes the same index (the warning
   callout, a tag) is left off so the words show: asked, the wash grounds' `ansi16` entries. The
   streaming caret is `focus-mark` in `foreground`, still: asked, a caret glyph. The reader of the
   text is pulldown-cmark with the vault's nodes read after it; narrower than `parseMarkdown`: a
   highlight inside one run of text, `%%` comments outside fences only, frontmatter by the look of
   its lines. A tree is read from the contract's mdast with `MarkdownTree::from_mdast`.
2. **Letter.** Padded two columns, three from md; a blank row above and below at regular. The head
   two rows: the picture four columns (32 px) on the first row, the initials on `muted` in
   `foreground` (asked, a PersonAvatar paint), a column, the name (450 is not bold); the address a
   column after it from 76 columns (640 px); the time at the row's end. The body indented five
   columns (44 px) from 76 columns. glyphs.json has no paperclip: the attachment mark is `plus`
   until it does (asked, `paperclip`); its name is the status line's tip on the focused head.
3. **Item card.** A box in its edge (`radius-surface`), the body padded two columns and a blank row
   at regular. The icon's tile four columns on `muted`; the check `check` on `primary` three
   columns; the menu the `ellipsis` icon three columns. The facts behind a rule teed into the edge,
   as many ten-column columns as fit a column apart (12 px), label over value. The 1 px ring of
   selected is the edge itself in `primary`; keyboard focus draws the edge in `ring` (the outline
   with its offset folded in): asked, whether a focused box should rather take `focus-mark` at its
   start, as the stat tile does.
4. **Task card.** A box in `border`, padded a column and a blank row at regular. The head one row:
   title (cut first), id, the state as a status chip, the elapsed clock at the end. The line's
   arrow is `chevron-right`: asked, an `arrow-right` icon. The facts one wrapping line, term then
   value, two columns between facts. The actions small buttons a column apart, wrapping; the
   confirm is the dialog with Keep for Cancel. The status chip is the chip (c11) with `status-dot`
   a column before its word, in the state's color, drawn still for executing (principle 21), on
   the chip paints' `flatOn.card`: paused `warning`, done `good`, failed `critical`, executing
   `info` (`status-running` and its ink equal `info`'s in every theme). Pending has no resolved
   paint: sokkel-ui washes `status-pending` at 15 percent with `status-pending-ink`, and the
   terminal mixes nothing, so it wears the `neutral` chip (`faint/15`, `muted-foreground`), which
   differs in the dark schemes. Asked: chip paints for the run colors (`chip.<run color>.rest`,
   or a status-chip part's), so a status chip in any run state is resolved.
5. **Sortable grid.** A column at each side for the ring; columns of at least 23 (192 px) a column
   apart; rows of cards a blank row apart at regular, each row as tall as its tallest card. Focus
   is the ring down each side of the cell. Nothing can be drawn at 40 percent and no copy can follow
   the pointer: a picked-up card moves through the grid itself, the others moving aside, its ring
   drawn in `grip-vertical`, and the cell says it is held so the app may draw it as it likes. Asked:
   a `faded.dragging` with colors (the item's is empty), and whether that reading suits the
   contract. The screen reader's words are the status line's tip. The repeated group's grip
   (`RepeatedDrag`, drawn as its `cells` note places it) moves a row the same way: the held row
   moves through the group, the others moving aside, its box's edge drawn in `ring` while it is
   held (the box is already an edge, so it needs no grip glyphs down its sides), and its words
   (`Move Item 2`, `Item 2 moved to 1 of 3`, the sortable words over the row's name) are the
   status line's tip. A drag moves the row over whichever row's box the pointer is level with.
   Asked with the grid's: whether a held row's edge in `ring` suits the contract.
6. **Board item panel.** The head and sections as parts/detail-pane draws them; chips on
   `secondary` padded a column (labels drawn as the same chip until the public chip lands). The bar
   one row of `rule-heavy`, as the meter. A step a row reaching a column into the padding (the
   -4 px inset rounds out to one), the box where the heading starts, its words a column after it.
   The empty box is drawn in `muted-foreground`: its edge's `input` all but vanishes as a glyph's
   strokes; asked, a paint for the box as a glyph. Read only, the box `faint` and the words
   `muted-foreground`: the step's `faded.readOnly` is empty; asked, its colors. The activity a row
   an event (dot, title, time at the end) with its detail under it.

Item 4's pending chip answered in sokkel-design 310d0b0 (#476), decision 14: drift kept, the paint
to add. The platform does not force the neutral chip (the resolver can lay a status's wash flat over
`card`, as it does the five tones'), and a reader sees another color than the web's in the dark
schemes, so task-card's drift entry stands. The contract is to resolve a status chip's paint for
every status in `index.json`'s `statuses`, as sokkel-ui's `StatusChip` washes each at 15 percent in
its ink; whether those are chip variants per status or a status chip's own pieces is left open for
the next round. Until then sokkel-tui's pending chip stays the neutral one.

Item 4's pending chip settled in sokkel-design 43d785d (#478), decision 14's follow-up: the paints
are chip variants, one per run color (`chip.status-succeeded` to `chip.status-completed-with-errors`,
skipped a dashed edge), the tones' own for good, critical, warning, info and neutral, and
`index.json`'s `statuses` names each color's variant in `chip`. sokkel-tui draws them:
`Chip::status` reads the variant from `statuses` and wears its `flatOn.card`, so pending is
`status-pending/15` with `status-pending-ink` and executing `status-running`'s, mixed nowhere here,
and the task card's drift entry goes.

## (c14) The partly drawn parts finished

Nine parts the contract lists as partial in sokkel-tui, compared with their specs at the pinned
commit (e2ecabf) and brought up to them where a cell grid can hold it. What each now draws, what it
leaves out and why, and what it asks the contract for.

1. **Banner.** Added: the app's actions at the row's end as one-row outline buttons (`sm`), a
   column apart and a column after the words; with a dismiss (`onDismiss`), the `x` last as a
   three-column icon button in the strip's ink, its name (`banner.dismiss`) in the status line
   while it has focus; the app's own icon in the mark's place; the good tone's mark is
   `circle-check` (it was the check); the words in the body role. The runtime makes the actions and
   the dismiss stops after the top bar's, Enter or Space or a press calling
   `ShellApp::banner_action` and `ShellApp::banner_dismiss`. Words keyed by message id
   (`BannerWords::by_id`). Left out: wrapping under the words below 256 px (`messageBasis`); the
   cells note keeps one row and cuts the words. Fixed in passing: in sixteen colors a tone's wash
   and its ink fall to one index (both by the tone's token), so the words vanished; they take
   `foreground` there now. Asked: an ansi16 role for `banner.{tone}.rest.container`'s ground that
   is not its ink's (or a `colorDepth.ansi16` note that a tone's wash draws its ink in the
   terminal's own).
2. **Detail pane.** Added: a section's actions at its heading row's end (one-row ghost buttons, a
   column apart; `layout().section_actions`, `press_section`), a wide fact (`wide`: the value under
   its term across the section), `termWidth` in columns (`DetailPane::term_width`), and the
   contract's own `detail-pane` paints (heading, term, the section's rule) in place of tokens.
   Left out: the code face and tabular figures (`code`, `numeric`): a terminal has one face and
   its figures are one width already. Asked: nothing.
3. **Side panel.** Added (`side_panel` module, `SidePanel`): the head, one row and a rule of the
   box's across meeting the start edge in a tee; tabs padded a column, a column apart, the shown one
   on `secondary`, keyboard focus the ring's bars beside it; labels that do not fit stand as their
   icons when every tab has one (the label said in the status line), else the row scrolls to the
   shown tab; one tab with `soleTab` title, or the sheet, names the shown tab. Keys as the spec's:
   Left and Right wrap, Home and End, without showing; Enter or Space shows. The resize edge is the
   start edge, a stop after the page's: Left 16 px wider, Right narrower, Home and End, Enter back
   to the app's width, and a drag (`ShellState::panel_size`); it lights in `primary` while it has
   focus, is dragged or hovered. Changed to the spec's breakpoint: a column from lg (120), a sheet
   over the page below it (it was below md, 90), the window less 6 columns, the page drawn and
   flattened under the scrim and out of Tab's reach; Escape or a press outside calls
   `ShellApp::close_panel`. The edge is the box's down glyph in `border-strong` (it was the scroll
   track). `SidePanelWords` (`sidePanel.resize`). The runtime asks `ShellApp::panel_tabs`,
   `panel_tab`, `panel_sole_tab` and tells `show_panel_tab`. Left out: the head's end room for the
   shell's panel toggle (48 px, 6 columns): sokkel-tui's shell draws no toggle, so a column is kept
   as in the sheet; the head level with the top bar: the panel stands in the content under it.
   Asked: below lg without `panelStrip` the sheet's head names the shown tab only, so the other tabs
   cannot be reached; should a sheet keep its tabs when the shell has no strip? And the rail's
   entries stay reachable while the sheet covers the page: does the sheet hold focus as a dialog
   does?
4. **Dropdown menu.** Added: a radio row's mark is `status-dot` (it was the check); a group's label
   and an `inset` row step in by the gutter; `align` start, center or end (`MenuAlign`); the menu at
   most the window less 2 columns (32 px; it was 4); a menu taller than the window scrolls, its
   highlight kept in view, presses read through the scroll; a submenu with no room after its row
   stands over the menu (it went before it); the pointer on a submenu row opens it (`subOpen`);
   `min_width` for a menu wider than 128 px (the panel menu's 176). Left out: `side` (left, right,
   top as asked): a terminal menu opens under, else over its trigger, as the cells note says; a
   second level of submenu: the spec's anatomy has one. Asked: nothing.
5. **Command palette.** Added: a chooser's `description` over the search
   (`command-palette.base.rest.description`); `tone` on a command, its hint or second line in a
   status ink; groups by `rank`; a group's `kind` left off its rows and its `verb` (or a command's)
   beside Enter in the foot; `filter` terms (`PaletteFilter::Terms`, every word typed); See all (a
   row at the results' foot, `paletteSearch.seeAll`, when `ShellApp::palette_search_options` says
   `see_all`; chosen, the palette closes and `ShellApp::palette_see_all` gets the query);
   `minQuery` and `debounce` as the app's options (`PaletteSearch`); `defaultQuery`
   (`ShellApp::palette_query`); `PaletteWords::by_id`. Left out: artwork on a two-line row (a cell
   holds no picture), `wrap` (the cells note keeps every row one row), the touch screen's Close (a
   terminal has Escape). Asked: nothing.
6. **Dashboard panel.** Added: the app's actions in the head after the stale mark (one-row ghost
   buttons; `action_areas`, `PanelTool::Action`), the panel menu's own items behind its tool
   (`menu_items`, `dropdown`: a `DropdownMenu` lined up at the tool's end, 176 px wide at least),
   the expanded dialog (`render_expanded`: the page under the scrim, the panel at its expanded area
   without its expand tool), the tool keys (`key`: Enter or Space expands, Enter, Space or Down
   opens the menu, `PanelEvent`), Tab order (`stops`), the status line's words (`tip`: a tool's
   name, the failure's raw message on Retry via `technical`, the stale words), the head's and the
   foot's rules as rows of tees, the expand tool as `maximize` (it was `panel-left-open`), and
   `PanelWords::by_id`. Changed to the spec: a failure says the error's own words, else
   `words.failed` (it said `words.failed` over the error). Left out: an arranged grid's grip, size
   and remove (`PanelToolsProvider`): the grid in cells is laid out by spans, not dragged. Asked:
   nothing.
7. **Chart.** Added to the time series panel: the legend hides and shows (`hidden` by name, a hidden
   entry in a faded ink, `legend_areas` for presses, `legend_focus` drawing the ring's bars), the
   tooltip said in the status line (`say(category)`, `category_at`), `marks` dashed down at
   categories and `targets` dashed across with their label and value, the value axis reaching each;
   the contract's `chart` paints for the axis line, its labels and the grid (the grid a step
   lighter than the axis, as the spec says); the legend table's heads as the spec's words
   (`ChartWords`, Series, Min, Max, Avg, Current; they were lower case). Left out: the other kinds
   (bar, donut, heatmap and the rest): the spec's cells note says they have no cells reading yet;
   the candlestick. Asked: `chart.base.hidden.legendItem` carries an opacity and no `faded` form,
   so sokkel-tui draws it in `faint`; a resolved `faded` would do; and a cells reading for bars
   (blocks in eighths, as stacked series already draw) before the other kinds.
8. **Rail.** Added: the body (`Rail::body` with `RailBody`, `RailView`, `BodyPlaces`): behind a
   back row saying `words.places` (the default), the places shown in its place by the back row; or
   above it, both at once. The app draws it in `RailLayout::body` (`ShellApp::rail_body`), the back
   row a stop whose Enter or press calls `ShellApp::rail_view`. Collapsed or a strip, the places
   show. `RailWords::by_id`. Left out: reordering (`onReorder`): its keys are Alt with the arrows,
   which no part answers here (principle 17), and a drag alone leaves it to the pointer. Asked: a
   key for moving an entry that is not an Alt chord (Mod with the arrows reads as Ctrl and is often
   the terminal's or the system's).
9. **Table.** Added: a select editor (`Column::choices`): open, the cell holds the choice with
   `chevron-down` at its end, Up and Down or Home and End step, a typed letter goes to the next
   choice starting with it, Enter saves (`TableEvent::Edited`), Escape drops; and
   `TableWords::by_id`. Left out: the date editor (sokkel-tui has no date field yet), row reordering
   (Alt with the arrows, as the rail's), column reordering from the columns menu (there is no
   columns menu yet), the grid view (cards in columns; the stacked cards stand for it below 69
   columns), F2 (`Key` has no function keys). Asked: the same reordering key as the rail's.

## (c15) Ops parts in cells

Six parts of the contract at e2ecabf with no `cells` note: alert ticker, status wall, server menu,
run timeline, freshness and tour. sokkel-tui drew this reading of each and asks for it, or a
better one, as their notes. Three things run through all of them:

- **A hollow dot.** A quiet alert, an unknown source, a stale reading and a run still to come are
  each a hollow dot edged in a color. glyphs.json has no hollow dot: sokkel-tui draws its own
  (`○`, ASCII `o`) and asks for `status-dot-hollow`.
- **The live pulse.** Critical alerts, a down tile, a live reading and a server being asked
  breathe with the live pulse. A cell cannot breathe without a blend, so the dot is drawn still,
  as where motion is reduced. Asked: whether a terminal steps the pulse between two opaque inks
  (the dot and `faint`) on a motion token, or keeps it still.
- **Sixteen colors.** A wash in a status color (the wall's glow, the timeline's accent wash and
  handle ground) lands on that status's own slot or on reverse video, under inks it must carry. The
  parts leave those washes out at sixteen colors; asked: an `ansi16` note for these grounds.

1. **Freshness.** One row: the dot in one column (6 px), a column, the words in the help role.
   Live's dot `status-dot` in `good`, lost's in `warning`, stale's hollow in `faint`; recent has
   none, so its words start where the dot stands. The tooltip (`Updated 12:44:11`) is the status
   line's; the app writes the time. The shared clock is the app's: `period()` says how often to
   draw again (`clockLive`).
2. **Alert ticker.** One row (40 px is a bar) on `card`, its `border-strong` edge as `edge-start`
   and `edge-end` (T3), padded a column. The dot, a column, the icon, the words in the sm role cut
   with the ellipsis; when and the place (`2 of 5`) at the end a column apart, never cut, the words
   giving way first. The slide cannot rise 8 px: for `motion-base` after the alert takes its place
   its words step in from the start a column at a time on the app's clock (`now` in ms), never
   blended; the first frame is at rest. Focus with `onSelect` is the ring inside the strip, in the
   pad before the dot and the cell after the words. Asked: this reading of the slide; whether when
   or the place gives way first in a narrow strip.
3. **Status wall.** Tiles of 160, 224 or 288 px (19, 27, 34 columns), a column between, a blank
   row between rows at regular. A tile is a box in its status edge (the paint's opaque mix), its
   top side `rule-heavy` in the rule color; unknown a plain box in `border-strong` (no dashed side
   in glyphs.json). Rows: caption with the flag at its end, the name, the status, the figure, the
   detail; the freshness and the series pushed to the foot; the 8 px between pieces is no row. The
   glow (64 px, fading) is its flat ground under the caption and the name rows. The series (32 px)
   is one row of `spark-levels` across the tile's inside, padding and all, in the series mark at
   full strength (70 and 12 percent cannot be drawn). Focus is the box in `ring` (the 2 px outside
   offset has no cell); selected the box in `primary`. The flag is the least of an outline chip
   until sokkel-tui's public chip lands. Asked: a dashed box glyph set, or a reading for unknown;
   whether the glow belongs under the head or nowhere in a cell; a paint for the series in its
   opaque form.
4. **Server menu.** The face a ghost button at sm, one row, a column of padding and a column
   between the dot, the name, the version (on the version paint, a column each side, as a badge)
   and the chevron; below md the name gives way. The menu is the dropdown menu's popup, 288 px (34
   columns), its end level with the face's end. Rows: the state's label, the info (name, the
   environment, the version while quiet), each fact, the checks behind a separator (dot, name, the
   state's words and the detail), then Check again and the app's items behind a separator. Check
   again keeps the menu open, so the answer shows. The tooltip is the status line's while the face
   has focus. Asked: glyphs for `plug` and `server-crash` (well is drawn with `circle-check`, down
   with `circle-alert`, checking with `rotate-cw`, an own state with `triangle-alert`); whether
   Check again closes the menu; where `recheck` falls when there is no tooltip to open (the app
   asks as the face takes focus).
5. **Run timeline.** A box in `border` on `card`. The legend a row (16 px two columns, 6 px one),
   ruled under; the ruler a row, ruled under; lanes ruled apart by rule rows (a total lane's in
   `border-strong`), each its name's row and its detail's. Names 192 px (23 columns) from 640 px,
   112 px (13) below. A run is at the column its start falls in, on the name's row: a mark
   `status-dot`, a bar `rule-heavy` over its columns; upcoming hollow in `muted-foreground` (its
   bar the light `rule`). Grid and now lines are the box's `down` glyph; Now on the ruler on
   `primary`, a column each side. The chosen lane washed `accent` with `focus-mark` in `primary` as
   its start edge; focus on a name is `focus-mark` in `ring`. The handle is its flat ground on the
   run row from two columns after now (the ring before it never hides the now line) to a column
   past the last upcoming run, the grip at its start. A drag moves by whole columns, snapped; a
   ghost is `grid-dot` in the ghost edge; the card is one row at the pointer. The time zone is a
   fixed offset from UTC: the core reads no zone database. Left out: the legend's wrap (entries
   that do not fit are dropped, the hint first) and Shift with the arrows (the keys carry no
   Shift on an arrow). Asked: whether the ruler's and the lanes' rules are rows in a cell or
   left out to save height; which row of a two-row track the runs stand on; a `cells` reading of
   the 4 px mark width (one column holds hours on a long axis).
6. **Tour.** The dim is the layers' scrim (T2) over the window but the target; the spotlight a
   box by `radius-control` in `primary` in the cells round the target (4 px is a column and a
   row). The card a box 320 px (38 columns) in `border` on `popover`, a row under the outline (or
   over it, or a column beside it, flipped where there is no room), in the middle without a target;
   head, body and actions a blank row apart at regular. Skip tour (ghost, sm) at the start, Back
   (outline, sm) and Next or Done (sm) at the end, each a column in from the box so a focus ring
   never touches it. Tab moves between the buttons, as a dialog's do. Asked: paints for the card
   (none are resolved; sokkel-tui uses `popover`, `popover-foreground` and `border`) and the dim
   (it uses the dialog's backdrop); whether Tab belongs in the spec's keyboard.

## (c16) Chat and call parts in cells

Six stable parts with no `cells` note: emoji-picker, reaction-bar, composer, message-composer,
call-bar and call-tile. sokkel-tui draws this reading of them and asks for it, or a better one, as
their notes.

0. **Emoji are the app's data, measured.** A terminal library carries no emoji data set, and only
   the app knows what its readers' terminals draw: the picker takes the app's groups (each emoji,
   its English name, its keywords, whether it takes a tone). An emoji is drawn grapheme by
   grapheme at the width it measures (two columns for most, a toned or joined one too), never
   counted in characters. A skin tone is the modifier after the emoji's first character. Asked
   for: a renderer note that a renderer without the data set takes the app's.
1. **Emoji picker.** The box 320 px (38 columns) by 384 px (21 rows), framed as the popover. The
   head one row: the search (the field's control, the search glyph, the clear `x`), a column, the
   tone button four columns; the tone choice in its place, the six hands spread, the chosen on
   `muted`. The grid padded a column: headings a row in the badge role, cells four columns (a pad,
   the emoji, a pad) eight to a row, the rows touching; the heading of the section under the top
   row stays drawn there. The tabs a `border` rule row over a row of tabs spread across: the clock
   for Recent, a group's first emoji for its tab, since the group icons have no cell form. The
   current tab's bar stands on the rule over it, `rule-heavy` in `primary`, so the tabs keep two
   rows. Focus: the ring in a cell's or a hand's own pads, beside a tab. Asked for: the group
   icons as glyphs (clock, smile, hand, paw, apple, ball, car, bulb, heart, flag), or a line that a
   renderer without them draws each group's first emoji.
2. **Reaction bar and chips.** A reaction four columns, a column apart (2 px), `md` and `sm` alike;
   more four columns outside the row that scrolls sideways. Framed, a box on the popup's look, its
   4 px pad a column. Pressed is the wash with its 60 percent ring as the edge glyphs in the pads;
   focus, inset on the web, the ring glyphs in the same pads over the wash. A chip a row (a pad, the
   emoji, a column, the count with thousands, a pad), a column apart, wrapping with no blank row;
   mine on the wash with its edge in the pads; focus beside it. ReactionPopover a box over the add
   button holding the unframed bar.
3. **Composer.** The box in box glyphs rounded by `radius-composer`, its ring and shadow not
   drawn. Stacked: the files' rows, the text (one row to 240 px read as 13), the controls' row,
   padded a column across, the pads down no rows. Inline: a pill of one row inside the box (attach,
   text, tools, Send a column apart), opening as the spec says, closing with a column to spare;
   the corners' easing is not drawn. A button three columns: attach the plus (the paper clip has no
   cell form), Send the arrow up, Stop a square. A file one row: its name at most 224 px with its
   detail beside it (the web's two lines in one), the spinner while it uploads, the remove `x`
   always shown, as on a touch screen, since hover is rare in a terminal. **Shift+Enter** reaches a
   terminal program only under the kitty keyboard protocol: the line feed (Ctrl+J, what a terminal
   sends for it) breaks the line, and a pasted newline is kept. Asked for: a renderer note naming
   that key where Shift with Enter is not reported. Dictation, the drop and the video dialog are
   c37. The mention list is 9.
4. **Message composer.** The same box. The toolbar a row: actions three columns a column apart, a
   group rule the box's `down` glyph with a column either side, the groups that do not fit behind
   More; from 448 px (53 columns) Write and Preview as two extra-small buttons, the chosen one
   secondary, narrower the one Preview action (`eye`). The formats are letters and marks of
   sokkel-tui's own (B, I, U, S, a link, 1, a bullet, a backtick, a block). With no selection, a
   format puts its marks in at the caret with the caret between them, a list's mark at the line's
   start, the code block's fence on lines of its own; focus goes back to the text. The preview is
   the markdown view (c13) at the message scale in the text's place, a column in, the people the
   composer can mention drawn as mentions (sokkel-ui's preview passes none; a sent message would
   draw them), at least the text's rows and 21 (384 px) at most, scrolling past that by its keys
   and the wheel; its links and copies are stops after the text's place. While previewing nothing
   is typed or put in: the emoji picker and the composer's own mention shut with the formats, as on
   the web. Send with its schedule: the
   chevron touching it, its 25 percent edge the edge glyph in its first cell.
5. **Call bar.** A control three columns on `muted`; the devices chevron (24 px) three columns,
   joined to its toggle with no gap; a column between controls (8 px). Leave the critical pill of
   its glyph and its words, its glyph alone below 416 px. Floating, a box on the popup's look
   centered in its room, its 6 px pad a column, the tray a row over the controls inside it; docked,
   a `border` rule row over the controls, the paints' `flatOn.background`. The rooms measured on the
   bar's own width in columns (576 px is 69, 416 px is 50). Pressed is the wash with its ring as the
   edge glyphs; off the critical wash, the glyph struck. Focus beside a control, a joined half in
   its own pads. The menus are dropdown menus over the bar. Mod+D and Mod+E are Ctrl+D and Ctrl+E,
   matched by the character typed.
6. **Call tile.** The video is the app's (c10, 0): with video the tile leaves every cell to the
   app's picture and draws only its name chip over it. A tile `w` columns wide is
   `round(w * 9 / 32)` rows (c10, 1). Without video, the container's ground over `terminal`, and the
   person's initials (page title role) in a rounded box in a chart color picked by the name: the
   avatar's picture is the app's too, and sokkel-tui draws no avatar part yet, so this one is
   private. The name chip on the foot row a column in, the struck microphone and the hand before
   the name. Asked for: PersonAvatar's colors as tokens a renderer can read.
7. **Sixteen colors.** A wash whose index is its ink's own (primary at 12 percent under
   `primary-ink`, critical at 15 percent under `critical-ink`, both mapped to one index) would hide
   the glyph: sokkel-tui leaves such a ground out, the ink and the edge glyphs carrying the state.
   Asked for: `colorDepth.ansi16` to say so, or to map the washes to `reverse` or `default`.
   One exception: markdown-view's mention, whose `primary/12` faintWash makes `default` and whose
   `primary-ink` the legibility pass turns to the terminal's ink in a light theme, leaving the chip
   no mark at all. sokkel-tui draws its ground in its ink's index (ansi-blue), the words in
   whichever of the terminal's two colors reads on it (`legibility`, an ink on a wash of its own
   color), so it is a chip in both schemes. Asked for: `faintWash` to name mention among the marks
   on a run of text with a ground of their own index, or to say what a chip with nothing but its
   ink should draw.
8. **Glyphs asked for.** A smile with a plus (sokkel-tui's own: `⍨`, ASCII `+`), a microphone and a
   struck one (`⌽` `⌀`, `m` `x`), a camera and a struck one (`⊡` `⊠`, `c` `x`), share screen (`⇪`,
   `^`), a raised hand (`Ψ`, `Y`), leave (`⇥`, `>`), stop (`■`, `#`), send (`➤`, `>`), the
   message formats (link `⊸`, code block `⊞`), each one cell wide and never one an emoji font
   draws, with a Nerd Font form where one exists.
9. **The mention list.** Both composers' suggestions, one piece. The popup's box in the dropdown
   menu's paints (the chosen row on `accent` in `accent-foreground`, as every list of choices),
   256 px wide (30 columns, the composer's width less two at most) and at most 256 px tall (15
   rows, its box included), scrolling to keep the chosen row in view. It stands over the caret's
   line, its last row touching the line (the 4 px offset is no row), or under the line where the
   window has no room above; its words start under the `@`, the box kept inside the composer's
   width. A person is a row: the name, their detail beside it in the quiet ink (the web's second
   line in one row, as a file's), `@handle` at the row's end in the help role (the web's small
   monospace). The avatar is left out: its picture is the app's and sokkel-tui draws no avatar
   part. With no one to show, one row of `mentions.empty`, or the spinner and
   `mentions.searching`. Keys as the composer's `keyboard` list says, and Home and End reaching the
   ends as the decided highlight rule says of every list of choices (sokkel-ui leaves them to the
   caret). The status line says the list's label and the person chosen (`mentions.label`, which
   the web gives a screen reader). Asked for: a `cells` note on the composer's `mentionList`, and
   whether Home and End belong to the list or the caret while it is open. **Decided (sokkel-design
   e5af65b, #245):** the composer's `cells.pieces.mentionList` note says the list as read here (the
   message composer's points to it), and Home and End belong to the open list, reaching its first
   and last person with the caret left where it is, in both composers' `keyboard`. sokkel-tui
   draws and keys it so.

## (c17) Map and track parts in cells

Thirteen stable parts at contract e2ecabf that sokkel-tui now draws, none with a `cells` note:
map-compass, map-coordinates, map-follow, map-go-to, map-ruler, track-layer, coverage-layer,
link-layer, zone-layer, track-glyph, track-card, track-roster and playback-timeline. This is
sokkel-tui's reading, asked for as their notes.

0. **The map is the app's**, as a picture is (c10, 0). sokkel-tui draws no map. The app draws its
   map into an area of cells and gives `MapView` that area with a box (south west, north east) or a
   center and a zoom; positions turn into cells by web Mercator, north up, a column standing for
   8.4 px and a row for 16.8 (c10, 1: a cell is about 1 wide to 2 tall). The layers draw over what
   the app put in those cells, a glyph or a box line in their paint as the cell's ink, keeping the
   cell's ground. A map the app turns is the app's to draw; the compass shows the bearing it is
   given. Asked for: a line in each layer's spec that a renderer without a map engine draws over the
   app's cells.
1. **Lines** (links, ring and area edges, the ruler, a sweep's beam) are stepped through cells:
   each cell a straight segment passes, a light box line by the way the segment runs on screen, a
   row counted twice as tall as a column (`─` `│` `╱` `╲`, ASCII `-` `|` `/` `\`). Under the pointer
   or selected the heavier `━` `┃` (the diagonals have no heavy form). Dashed draws two cells of
   three. Braille was tried and left: its dots draw unevenly from font to font and fight the app's
   own glyphs. Casings, glows, halos, blurs, a trail's fade and an edge's px widths are blends or
   below a cell and are not drawn. A great circle is 48 steps, as the ruler's. The layers are
   separate parts drawn one after another, so a later layer's line would cut an earlier layer's
   label; a line, a trail and a track's edges keep off cells that already hold words (a letter or
   a digit, the cells beside one, a gap of up to three between two), as the web map draws its
   labels over its lines. A track's symbol and the ruler's ends stand at their positions all the
   same. Asked for: a line in the layers' specs on whether labels are over every layer's lines.
2. **Areas** (zones, cones): the outline is a line (1). The inside is a ground only where the
   spec's fill has a flat color: the plain tone's (`zone-layer` `fill` per state, `coverage-layer`
   `cone`, resolved over `card`), and only in 24-bit and 256 colors (in sixteen a ground would take
   an ink's index). A toned fill (`track-hostile` at 18 percent) has no resolved color and is not
   drawn; hatched is drawn in any tone, `╱` in the tone's ink in every third diagonal of the
   inside's blank cells. A cone's fade over its bands is not drawn (one flat color cannot fade).
   Asked for: the fills, cone bands and sweep glows keyed by tone (`zone-layer.<tone>.rest.fill`
   and the rest) with their `flat` forms, so a renderer that cannot blend draws a toned area.
3. **Tracks** are one cell: the kind's glyph in `track-<affiliation>` (vessel `◆`, aircraft a
   triangle turned to its heading in eight ways `▲ ◥ ► ◢ ▼ ◣ ◄ ◤`, vehicle `■`, sensor `⊙`, satellite
   `⊞`, any other `○`, since the triangle is the aircraft's). A cell cannot turn a glyph: a moving
   track whose glyph does not turn has a leader, one line glyph in the cell its heading points to.
   The trail is a `grid-dot` a cell along the past positions in the track's color. Hover puts the
   edge glyphs beside the symbol (`▏◆▕`) in the hover ring's color; selected, in `map-selection`, the
   symbol on the selected ring's flat ground. The label is a chip two columns after the symbol (0.75
   of 24 px plus 4 is about two), on the label's flat ground, padded a column, or two columns
   before it where that crowds; one that would crowd a label, a symbol or words already drawn on
   both sides is left out, the selected placed first. A cluster is a chip of its count on
   the cluster's ground, its ring in `card` or `track-hostile` as the chip's edge glyphs. Glow,
   ripple, pulse, halo and motion between reports (coasting, gliding) are frames and blends the app
   may run; the layer draws each track where it is given. The kind's glyph does not change with
   the affiliation (the contract gives no affiliation shapes), so the affiliation rests on color.
   In sixteen colors the track tokens take `default` and all five would draw alike; until the
   contract maps them sokkel-tui draws each in the role token whose index reads as it: friend
   `info` (`ansi-blue`), hostile `critical` (`ansi-red`), neutral `good` (`ansi-green`), unknown
   `warning` (`ansi-yellow`), pending `muted-foreground` (`ansi-bright-black`). Asked for: the
   track tokens in `colorDepth.ansi16.paints` with those indices, and `map-selection`; and whether
   an affiliation should also have a shape (a frame round the glyph, as the web's symbology
   does), so it does not rest on color alone, without color at all least.
4. **Chips on the map** (a label, a measure, a ring's distance, the coordinates, the follow banner)
   are one row on their flat ground, padded a column each side (4 to 8 px round to one); a 1 px ring
   is the edge of a one-row control in the pad cells, in the ring's flat color. The 8 px lift of a
   measure puts it on the row above the line's middle.
5. **Map controls.** A map button (compass, ruler) is a one-row control three columns wide, `▏↑▕`,
   on its paint's ground, keyboard focus the ring beside each end. The needle is one of eight arrows
   in `critical`, turned against the bearing. The coordinates: the scale bar `└──┘` in the scale's
   rule, its round length (1, 2 or 5 times a power of ten) at most 96 px (11 columns), its words
   after it (a bar under its words would take a second row), then the position at least 176 px (21
   columns). The follow banner: the crosshair in `map-selection`, the words, the release `×`, the
   ring in `map-selection`. The go-to card is one row (the field's control with its edge, a column,
   the Go ghost icon button), its 1 px ring left out beside the field's own edge; the issue is a
   second row in `critical-ink`. The ruler's line is dashed in the line's ink, its ends `status-dot`.
   Controls stand a column in from the map's side and no row from its top or bottom (10 px).
6. **Track glyph and card.** The glyph is one cell at every size (14 to 20 px). The card is two
   rows (the head, then the chips and the detail), framed in a box of `border` on `card` (10 px of
   padding is a column across and the box's own lines down); selected the box in `primary`, focus in
   `ring`. The name at 450 is not bold. The id gives way first, then the name is cut. The chips do
   not wrap: the detail is cut. A thumbnail is the app's picture (c10, 0), 5 columns over both rows.
   The affiliation menu is a dropdown menu of the five, radio rows.
7. **Track roster.** The table's rows are one row and a card is two, so the roster draws its own
   list in the table's look: the frame, a bar (search, the count, a sort button that opens a menu of
   the four orders), a rule teed into the box, group heads on `groupHead`'s ground (chevron, the
   affiliation's dot, its name and count; a press folds), each track an unframed card a column in on
   the row's ground, the picked on the chosen row's, the active row `focus-mark` in `ring` down both
   its rows. The filter bar (no `parts/filter-bar` exists) is drawn under the bar's first row as
   c31 reads it, the filters held in the roster's state. Asked for: a `cells` note on whether a table's row may be two rows tall.
8. **Playback timeline.** Seven rows in a box: the bar (ghost icon buttons a column apart, the
   readout, the Live button), its rule (the playhead's knob, a `status-dot`, stands on it), the strip
   in two rows (32 px is too tall for one bar; sixteen levels of `spark-levels`), the ticks' row.
   The activity is one column per share of the axis in the played and ahead bars' flat grounds; tick
   lines `│` in `border` where no bar stands; the live edge `│` in `primary`; past it a hatch in
   `border`; the playhead `┃`. The live chip is `LIVE` on `primary` at the live edge; ticks that
   would touch it or each other are left out. Shift with an arrow (a tick) cannot be read: a
   terminal reports Shift only with a typed character. Asked for: a key for a tick that a terminal
   can send, and the day and month names as words.
9. **Words and borrowed parts.** The spec's keys with their English defaults. A track card's
   freshness is the app's words in the freshness's rest ink (the freshness part counts from a clock
   the card is not handed); its chips take the chip part's ground and ends, and in sixteen colors
   keep the ground they stand on where the wash would take their word's index (a neutral chip's
   wash and its word both take `ansi-bright-black`). The playback's axis follows the run
   timeline's, drawn by the playback since the run timeline's ruler is laid out with its lanes. Asked for: whether a chip's wash in sixteen colors
   is left out, as here.
10. **Glyphs asked for.** Drawn as sokkel-tui's own until glyphs.json holds them: the line steps
    `╱` `╲` and heavy `┃` (ASCII `/` `\` `|`); the arrows `↗ → ↘ ↙ ← ↖` (ASCII `/ > \ / < \`); the
    turned triangles above (ASCII as the arrows, `^` and `v`); vessel `◆` `@`, vehicle `■` `#`,
    sensor `⊙` `o`, satellite `⊞` `%`, other `○` `*`; crosshair `⌖` `+`; ruler `⟷` `=`; go
    (corner-down-left) `↵` `>`; play `►` `>`, pause `‖` `=`, step back `◂` `-`, step forward `▸`
    `+`, with Nerd Font forms where they exist. The diagonal arrows have emoji forms with a
    variation selector; drawn without one they are one cell. The marks a measure and a position
    are written with have no ASCII form in glyphs.json: sokkel-tui writes the middle dot `·` as `-`,
    leaves the degree sign out (`60.39 N`, a bearing `047`; a space before minutes), and the prime
    and double prime as `'` and `"`. Asked for: a separator and a degree sign in glyphs.json.

## (c18) An ink on a sixteen-color ground

`colorDepth.ansi16.paints` gives a wash its token's index whole (`destructive/20` is ansi-red, a
tone's `/8` to `/15` wash its tone), and the ink on it often names the same token (a destructive
button's label in `destructive`, a banner's words in its tone's ink, a tree select's match in
`primary-ink` on `primary/15`), so the words vanish; or the ink is `default`, the terminal's own
foreground, which on a bright index in a dark terminal reads at under 2:1 (`foreground` on
ansi-yellow is 1.5:1 in tidevann dark). Parts had answered it each their own way (the chip leaves
the wash out, the banner swaps in `foreground`).

sokkel-tui now answers it once, after the frame is drawn (`Look::finish`): an ink the theme's
`ansi-*` tokens show at under 3:1 on its ground is drawn in whichever of the terminal's two own
colors reads farther from the index, its foreground or its ground by reverse video (the index as
the ground). In a dark scheme that is the terminal's ground on every chromatic index, which is how
the solid fills read in truecolor (`primary-foreground` is near black there); in a light one mostly
the foreground. A block glyph keeps its ink, which is its fill. Asked for: a rule in
`colorDepth.ansi16` for an ink on an index ground (this one, or `paints` naming an ink per ground),
and whether the 3:1 floor is the contract's.

Settled in 0.38.5 (4db4c56, sokkel-design #190), as read here: `colorDepth.ansi16.legibility` is the
contract's rule, its floor 3:1, a block glyph keeping its ink and an ink on ansi-black its index
(`onBlack`), and a part needs no answer of its own for an ink on a wash of its own color. So the
parts' own answers are gone: the chip, badge, track chip, issue count, problem box, markdown
washes and the chat and call controls keep their wash's index, and the banner its tone's ink; the
frame's pass makes the words read on it. `colorDepth.ansi16.appColor` adds the app's own colors (a
line's): no index, a ground in one reverse video, an ink in one the terminal's default
(`Look::app_ground`, `Look::app_ink`; the line badge and the color field's swatches).

## (c19) Transit parts in cells

Three parts new in preview in contract 0.38.0 (7fd955e): line badge, departure board and service
notice. None has a `cells` note; this is the reading sokkel-tui drew, asked for as their notes.

1. **Line badge.** One row at every size (16, 20 and 32 px are each a row), a pad column at each
   end (4, 6 and 8 px round to one), the code centered in the badge role (semibold; `text.2xs` and
   `text.base` change nothing in a cell), so `sm`, `md` and `lg` differ only in their least width:
   sokkel-ui's `min-w` of 28, 36 and 56 px, 3, 4 and 7 columns. The spec's sizes give no least
   width, and without one a column of badges does not line up; the board and the notice set every
   badge in a column as wide as the widest. `radius-mini` has no corner in a one-row block. The
   paints are opaque and drawn as they are. A line's own color is the app's and drawn as given; in
   sixteen colors it has no index, and neither has `foreground` (the `none` badge), so a ground
   the terminal cannot show is reverse video on its own colors. Without color the ends are typed
   brackets. The name is the status line's tip while the pointer is over it. Asked for: `minWidth`
   in the sizes; whether `sm` and `lg` keep their roles' weight or the anatomy's semibold; a word
   in `colorDepth.ansi16` on an app's own color.
2. **Departure board.** A box in `radius-surface`'s corners, its edge `border` (the container has
   a ground and no edge; a cell grid needs the edge to show the card without color), on the
   container's ground. The head one row on `primary` inside it: the title in the section-title
   role (`lg` page-title), the subtitle a column after it in the body role (80 percent is a blend,
   so it is lighter by weight only), the track column's head centered over it in the help role,
   the clock at the end. Each departure one row (40 and 56 px), padded a column across and its
   columns a column apart (12 px), lined up down the board: time, badge, destination, the status
   word and its mark, the track (bold, centered), the stops or note, the operator. The destination
   and the stops share what is left 1 to 1.2, or the destination takes it all when no row has
   either. Departures are a rule apart: a row of the box's tees and `rule` in the row's rule color.
   A late departure takes a second row, its planned time struck through in `muted-foreground` over
   its new time in `warning-ink`, as the anatomy says "over". The mark is one cell on `warning` in
   the `background` ink: `triangle-alert` cancelled, the info icon a changed track, and for a
   replacement bus sokkel-tui's own `B` (glyphs.json has no bus). Narrow below 80 columns of the
   board's own width (42rem, 672 px): the stops or note on a second row under the destination, the
   mark and the track at the row's end, the status word left out as the web leaves it to a screen
   reader; a terminal has none, so the mark, the strike and the note carry it. Empty: the words
   centered between two blank rows (24 px). The stops' middle dot is sokkel-tui's own separator
   (`·`, ASCII `-`, as the map's). Asked for: a `bus` icon and a separator glyph in glyphs.json;
   whether the rules between departures are rows in a cell or left out on a short screen; whether
   the board's edge is `border` or none; whether a late time's two rows, or the new time beside the
   struck one, is the cell reading.
3. **Service notice.** An unfoldable (proposal c11, 5) whose row is the kind's mark, `status-dot`
   in the mark paint (10 px is a cell), a column, then the stretch; `Unfoldable::mark` draws it.
   While folded the times stand under it at the indent: each its word in `muted-foreground`, a
   column, its value in the foreground, a column between times (12 px), wrapping whole. Unfolded,
   what it holds starts at the indent: the times in the help role, what happens wrapped at 65
   columns (65ch), then the lines, the stations and the links, each under its head in the help role
   and `muted-foreground` (6 px under a head is no row), sections a blank row apart at regular and
   none at compact (12 px). A line is its `md` badge (as wide as the widest) a column before where
   it runs; the stations joined by commas and wrapped; the links in a row two columns apart (16
   px), wrapping, each its label in `primary-ink`, a column, the external mark (sokkel-tui's own
   `↗`, ASCII `^`), underlined under the pointer. Tab reaches the row, then each link while open;
   focus on a link is the ring in the cells beside it. The kind's name, said to a screen reader
   before the stretch, is the row's tip; a link's tip says its address and that it opens another
   site. Asked for: a focus paint for the links (sokkel-tui borrows the unfoldable row's ring);
   `arrow-up-right` (asked in c11 too); whether the times' 12 px gap may be two columns where one
   reads as a plain space between word and value.

Settled in 0.38.5 (4db4c56, sokkel-design #190): each part has a `cells` note saying this reading,
with the answers to what was asked. The line badge's sizes carry `minWidth` (28, 36 and 56) and it
is semibold at every size; its own color draws as `colorDepth.ansi16.appColor` says. The board's
edge is `border`, its rules between departures stay on a short screen, a late departure takes two
rows, and glyphs.json holds `replacement-bus` (`B`) and `middle-dot` (`·`, ASCII `-`). The notice's
times are two columns apart, a focused link takes `focus-ring-start` and `focus-ring-end` in
`ring`, and glyphs.json holds `arrow-up-right`. sokkel-tui draws them so: the times now two columns
apart, the link's ring in `ring` (it borrowed the unfoldable row's), the three glyphs from
glyphs.json.

## (c20) The call stage in cells

The call stage is new in preview in contract 0.38.1 (ee697f2), with no `cells` note; this is the
reading sokkel-tui drew, asked for as its note. The status line's facts in the same version (each
whole, dropping whole from the end, the one left alone cut in its own box) need nothing more in
cells: its `cells.width` already says the 70 percent.

1. **Layout.** The 12 px pad is a column across and a blank row down at regular, none at compact;
   the tiles a column apart (8 px) and no row (8 px), as the camera wall's (c10, 6). A tile is
   16:9 in cells (c10, 1). The small column the stage keeps (`Columns` `min="sm"` on the web,
   10rem) is 160 px, 19 columns; the spec names it only in words. The columns are equal, and the
   columns that do not divide are left at the end. Asked for: the small column's width in
   `sizes.stage` (a `minColumn`), so every renderer drops a column at the same width.
2. **Room for the bar.** 80 px under the last row is a vertical length, never divided in cells:
   sokkel-tui keeps the bar's own rows at rest (three, floating) and its 12 px foot inset (a blank
   row at regular, none at compact), which is what the 80 px is for (the bar never covers a name).
   The bar stands a column in from the sides. Its tray, opening a row over the controls, rises
   over the last row as the web's does. Asked for: the room said as the bar's height and its inset
   rather than a length, or a `cells` note saying so.
3. **The dark scheme inside.** The anatomy says everything in the stage wears the dark scheme in
   either scheme. The resolved paints of the stage and the tiles stand on `terminal`, which is dark
   in both schemes, so in a light page they resolve over the light scheme's `terminal`; the call
   bar's paints follow the page's scheme. sokkel-tui draws the stage and its tiles with the page's
   paints and the bar with the dark scheme's (`CallStage::dark`). On the web the stage's `dark`
   class makes its own ground the dark scheme's `terminal` too, which the resolved light paint
   does not say. Asked for: the call stage's and the tiles' light paints resolved as the dark
   scheme's, or a line saying a renderer takes the page's `terminal` for the ground.
4. **Corners.** `radius-surface` rounds a ground with no edge: in cells a corner is a box glyph,
   and the stage has no edge to draw it with, so it is square. Asked for: whether the stage takes
   an edge in cells (as c19's departure board does) or stays square.
5. **The app's parts.** The pictures are the app's (c10, 0): a tile with video leaves its cells,
   clipped to the stage, to the app, drawn before the stage. The overlay is the app's too, drawn in
   the whole stage after the tiles and before the bar.
6. **Scrolling with fill.** The stage takes no focus and has no keys, so a keyboard cannot reach
   its scroll; sokkel-tui leaves the scroll (in rows) to the app. A terminal user often has no
   wheel. Asked for: whether the stage takes Page Up and Page Down while the call has focus, or
   the app's own keys scroll it.

Answered in 0.38.2 (b6e8a0c): 1, the column's least width is `sizes.column.width` (160); 2, the
bar keeps its own height and 12 under the last row, and the `cells` note puts a blank row under the
tiles and the bar on the stage's last row; 3, the stage wears the dark scheme (`scheme dark`), its
paints resolved in dark under both schemes and every part inside it drawn with dark's; 4, its
corners are square in cells; 6, a filled stage takes focus and Up, Down, Page Up, Page Down, Space,
Home and End scroll it. sokkel-tui draws all of these now; 5 stands as it was.

## (c21) Contract 0.38.2 in cells

Contract 0.38.2 (b6e8a0c) settles most of c20 (see there) and brings three calendar parts in
preview with no `cells` note: this is the reading sokkel-tui drew, and what it asks.

1. **The call stage in sixteen colors.** `terminal` and `terminal-foreground` have no role in
   `colorDepth.ansi16`, so the dark stage draws in the terminal's own colors there: dark only where
   the terminal is. Asked for: an index for `terminal` (ansi-black) and `terminal-foreground`
   (ansi-white), so the stage stays dark in a light terminal.
2. **The stage's focus ring.** "The focus ring inside its edge" is drawn as a box in the ring's
   color round the stage's outermost cells, over its side padding and its top pad (none at
   compact, where it covers the tiles' first row), the bar over its last row. Asked for: whether a
   region's inset ring in cells is such a box, the rule saying so for every scrolling region that
   takes focus.
3. **The call tile's color.** The ground "kind-<color>/25" is a note, not a resolved paint, and a
   renderer mixes no color (principle 20); sokkel-tui keeps the call's ground and draws the color
   on the initials alone. Asked for: `call-tile.<color>.rest.container` resolved per kind (as the
   clip timeline's are), standing on `terminal`. Without color the initials take the kind their
   name picks (`Kind::of`, c11's hash).
4. **The speaking ring.** 3 px inside the edge is a box in `good` round the tile's outermost cells,
   the picture and name chip inside it (the chip a row up while it shows). Asked for: a `cells`
   note on the call tile saying so.
5. **The reader's own mention.** `warning/20` in `foreground` is a note, not a paint; sokkel-tui
   takes `markdown-view.base.rest.mark`'s ground (`warning/25`), the nearest resolved one. Asked
   for: a `mention` state for the reader (`me`) resolved. The chip's 2 px pad is a column each
   side; 500 is not bold in a cell.
6. **The composer's files.** A terminal has no platform file picker: add asks the app
   (`PickFiles`), which may offer a path prompt or a file tree. Files dragged onto a terminal
   arrive as a paste of their paths (shell-escaped, quoted, or `file://`); a paste of nothing but
   paths to files that exist is held as files. No drag over is reported, so the `over` state (the
   ring and the `primary/5` wash) is not drawn. The attachment list has no part here: a file is a
   row of its name, its type and size in `muted-foreground` at the help role, and its remove;
   glyphs.json has no file mark and a cell no thumbnail. Asked for: a `cells` note on the
   attachment list, and whether a pasted path list is the terminal's drop.
7. **The agenda.** A head is a row and its rule the row under it; days a blank row apart at
   regular. An event is a row: the focus mark's column, the times (24-hour, the day's list's `All
   day`), `rule-start` in the calendar's color as the bar, the title, two columns, the detail. The
   line at now is a row: the time in `critical-ink`, then `rule` in `critical`. The heads stay at
   the top as two rows drawn over the list. The date's words (no catalog message) and `All day`
   (`calendar.allDay`, not one of the agenda's words) are sokkel-tui's. Scroll keys (Up, Down, Page
   Up, Page Down, Home, End) are the container's. Asked for: a `cells` note, `allDay` among the
   agenda's words, and whether a day's list is to be a part of its own.
8. **The repeat field.** Its select, number and date fields are the existing parts'. The number
   field's stepper has no cell form: Up and Down step. A weekday toggle is a one-row control 4
   columns wide (32 px) between edge glyphs, a column apart (6 px), round having no cell form. Two
   columns from the small width (640 px, 76 columns). The rule's line names an end by a count as
   "10 times" (one: "once") and a last day as "until 3 March 2027": the spec's `describe` has no
   catalog message for either. Asked for: a `cells` note, and the describe's forms for its ends.
9. **The series scope dialog.** The dialog at `sm`, a box at every width; the choices a choice
   list without descriptions, a row each, on the popover's ground. Enter on the choices presses the
   verb, as Enter in a prompt's field submits. Asked for: whether Enter on the choices confirms.
   Answered in 0.38.3: Enter confirms a change only; in a delete it does nothing, and only a press
   on Delete deletes.
10. **The rail's unfolding.** sokkel-tui's rail is drawn from what the app gives each frame;
    `RailFolds` keeps the unfolded parents and follows the active entry when the app tells it
    (`RailFolds::follow`). Nothing asked.

Answered in 0.38.3 (333429e), each as asked, and sokkel-tui draws them so: 1, `terminal` is
ansi-black and `terminal-foreground` ansi-white in `colorDepth.ansi16`, so the stage stays dark in
a light terminal; 2, the cells rules say an inset focus ring is a box in the ring's color round the
piece's outermost cells, a scrolling region's content scrolling inside it (the call stage is the
only such region drawn here); 3, the tile's grounds are variants resolved per color
(`call-tile.plain.rest.container`, no longer `base`, and `call-tile.<color>.rest.container`); 4,
the call tile's `cells` note says the speaking ring as read here; 5, the reader's own mention is a
piece of its own, `mentionMe` (`warning/20` in `foreground`), and the markdown view's `cells` note
gives the chip a column each side and no bold for 500; 6, the message composer's `cells` note
makes a pasted path list the terminal's drop and a held file a row; 7, the agenda's `cells` note is
this reading, and its events are the calendar's day list with its words (`calendar.allDay`), not a
part of their own; 8, the repeat field's `cells` note is this reading, and the end has catalog
words of its own (`endsCount`, `endsUntil` over `lastDay`, `withEnd`), `describe` saying the rule
without it; 9, as above. 10 asked nothing.

Two readings stand that the contract has not settled:

- **The call in sixteen colors.** The call's two colors share their resolved value with a page
  role in some themes (phosphor's and phosphor-bright's dark page is their call ground, darkroom's
  dark sidebar too). Colors map to an index by their resolved value, so sokkel-tui maps the call's
  two last, never over a page role, and the call's parts ask for them by name. A call tile's
  variant ground is a wash (`kind-<color>/25`, `terminal-foreground/10`) that would take its index
  whole, a solid colored or white tile; sokkel-tui stands the tile on the stage's `terminal`
  there, its color on the initials alone, as the note says. Asked for: whether that is the
  reading, or the variants' grounds want an index of their own in sixteen colors.
- **Legibility on ansi-black.** The theme's `ansi-black` is a mid gray (`#6d7580`), under 3:1 with
  most kinds, `good` and `ring` as the theme's `ansi-*` draw them. sokkel-tui's legibility pass
  (c18) would turn those inks to reverse video, which in a dark terminal (its ansi-black a black)
  draws its own dark ground on black, the initials and rings gone. So the pass leaves an ink on
  ansi-black as it is: the initials in their kind, the speaking ring in `good`, the stage's ring in
  `ring`. Asked for: whether that is the reading, or the call's inks want indices of their own on
  ansi-black.

Both settled in 0.38.4 (c0a9c93, sokkel-design #187), each as read here, and one more asked by
none: the call tile's `cells` note says a variant's ground (a wash) takes no index in sixteen
colors, the tile standing on the stage's `terminal` and the initials alone carrying the color; and
`colorDepth.ansi16.onBlack` says an ink on ansi-black keeps its index, the theme's ansi-black
standing for the terminal's own black, so no legibility pass swaps it. `colorDepth.ansi16.darkScheme`
adds that inside a part wearing the dark scheme, and every part drawn in it, a token the map leaves
to `default` takes terminal's index for a ground and terminal-foreground's for an ink (`reverse`
staying reverse), so the call bar's `popover` stays dark in a light terminal too. sokkel-tui draws
all three (`Look::wearing_dark`, worn by `CallStage::look`).

## (c22) The rail's pressed entry in cells

Contract 0.38.6 (e5b95a8) gives the rail a `pressed` state: a press entry while active, its icon
alone in the accent. sokkel-tui draws it so, expanded, collapsed and in a strip, with no bar at the
entry's start (the bar is the place shown's).

1. **The expanded entry's icon.** `entry.pressed` says the icon is `sidebar-primary` in a note,
   and no resolved paint carries it: `rail.base.pressed.entry` has the label's ink alone.
   sokkel-tui takes `rail.base.pressed.iconEntry`'s ink for it, which is the same color. Asked
   for: the icon's ink as a field of `entry.pressed` (an `icon` ink), so a renderer reads it from
   the entry's own paint. Settled by contract 0.38.7 (#197): a piece of its own, `entryIcon`, the
   row's ink at rest and `sidebar-primary` while pressed; sokkel-tui reads
   `rail.base.pressed.entryIcon` for the expanded entry's icon.
2. **The strip's label at 450.** `stripEntry.active` and `stripEntry.pressed` are at 450; in cells
   that is the label role (bold). sokkel-tui drew the strip's active label in the help role before
   0.38.6 and draws both in the label role now. Nothing asked: noted so the `cells` note could say
   a strip label is the label role while active or pressed.

## (c23) Sixteen colors after the legibility rule

With `colorDepth.ansi16.legibility` (0.38.5) a part needs no answer of its own for an ink on a wash
of its own color, so sokkel-tui went through the sixteen-color branches parts still had. The
status wall's glow, the run timeline's handle, the playback strip's ground and the repeat field's
pressed edge now keep their tokens' indices; the frame's pass reads the words on them. Two stay the
parts' own, because the rule reads an ink's contrast and these lose a hue:

1. **A reverse wash over marks in color.** `accent` is `reverse`, and a run timeline's chosen lane
   washed so draws its runs in the terminal's own two colors: a failed run and a succeeded one look
   alike. sokkel-tui leaves the lane's wash out in sixteen colors (its start edge carries the
   choice), as it did before. Asked for: whether a `reverse` wash under marks that carry a state
   should be left out (or drawn on the marks' row only), said once in `colorDepth.ansi16`, or in
   run-timeline's cells note.
2. **A wash over the app's map.** A zone's fill, a coverage cone's and a selected track's ring
   ground are washes of `muted-foreground` and `map-selection`; whole, the zone is a block of
   ansi-bright-black that hides the map under it, and the legibility pass turns the selected
   zone's `map-selection` edge to the terminal's ink on it. sokkel-tui lays no ground over the map
   in sixteen colors, the edges and the hatching carrying the zone. Asked for: the zone, coverage
   and track layers' cells notes saying so, or `paints` naming the map washes `default`.

Settled in 0.38.10 (e2cb5c9, sokkel-design #212), as read here: `colorDepth.ansi16.stateWash` leaves
a reverse wash out under marks that carry a state, an edge carrying the choice, and
`colorDepth.ansi16.mapWash` lays no ground over the map; run-timeline, zone-layer, coverage-layer
and track-layer cite them in their cells notes. sokkel-tui drew both already and now cites them.

## (c24) Sixteen colors by a paint's source, not its color

`colorDepth.ansi16.paints` gives a paint field the role of the token its source names. sokkel-tui
looked colors up by their resolved value, and tokens share values: every dark theme's `secondary`
is its `muted`, so a selected table row (`secondary`, reverse) took `muted`'s `default` and showed
no selection. sokkel-tui now draws that row by its source, in reverse video like a hovered row.
Going by the source everywhere would right about 3,100 paint fields across the themes. sokkel-tui
has not done that, because the letter of the map changes parts the eye has accepted:

1. **A faint mix takes its token's index whole.** "A mix or an alpha takes the map's entry for the
   first token it names", so a critical row (`mix-oklab(critical 8%, card)`) and a warning row
   become solid ansi-red and ansi-yellow bars across the table, where they are now plain. Asked
   for: whether a wash this faint keeps its index, or takes `default` below some strength, the row
   carrying its tone in its words and marks.
2. **`reverse` sources turn quiet controls into blocks.** A secondary button, a server menu's
   version chip and a segmented control's secondary group are `secondary` or `accent` grounds and
   would draw in reverse video at rest. Asked for: whether `reverse` is meant for a resting control,
   or for hover and selection only.
3. **Tokens the map leaves out.** `chart-1` to `chart-5`, `code-*`, `invalid-ring`,
   `map-selection`, `track-*`, `sidebar-primary`, `table-head-*`, `page-foot-*` and others take
   `default` by the map, so an invalid field's focus ring and the charts would lose their hue. Many
   reach an index today only because their color matches a mapped token's. Asked for: `paints`
   naming them.

Until the contract answers, sokkel-tui goes by the color everywhere but the table's selected row
(`Look::ansi16_by_source`).

Settled in 0.38.12 (825e75c; sokkel-design #218, #219, #220), as read here: `colorDepth.ansi16.faintWash` gives a
ground under half of its token `default` where it is the piece's rest ground and reverse video where
it tells a state, and draws markdown-view's mark, searchMark, mentionMe and reached, code-editor's
selection and rangeMark, and tree-select's match in reverse video; `colorDepth.ansi16.reverse` draws
a `reverse` ground in reverse video only where it differs from the rest ground; and `paints` names
every token. sokkel-tui now draws every paint field by its source. Two readings of its own: a tone
in a key's state (`toneCritical`, `warning`, `down`) is the piece at rest in its tone, so only the
states a reader acts in (hover, selected, open, chosen, pressed, on, off, shown, active, focus)
tell a state; and an ink or an edge named for a `reverse` token (`secondary-foreground`) is the
terminal's own, its piece in reverse video where its ground is. The owner confirmed both (#219),
and answered the follow-ups: code-editor's `lineMark` draws in reverse video with the text marks; a
block fill under half of its token takes ansi-bright-black; and (#220) legibility also reads words
on the terminal's own ground against the theme's background, a mark there keeping its index; and
(#222, be1a3e1, after 0.38.12) quiet words in ansi-bright-black keep their index there too.
sokkel-tui v0.15.0 builds be1a3e1.

## (c25) The shell's panel toggle in cells

c14 (3) left the side panel's head without the room for the shell's panel toggle, since sokkel-tui
drew none. It draws one now, where `patterns/shell` puts it, and the head follows side-panel's
`cells` note.

1. **The toggle.** `density.control` square (32 / 28 px) is three columns: its glyph a column in
   from each end, as the top bar's menu button and the banner's dismiss. It stands on the top bar's
   row, a column (8 px) from the window's end, so its focus ring's bars (`focus-ring-start`,
   `focus-ring-end` in `ring`) take the column before it and that last column: the toggle and its
   ring fill five of the six columns (48 px) the bar or the head keeps for it. Its inks are
   `shell.base.{rest,hover,panelOpen}.panelToggle`, the hover's flat ground behind it; at rest it
   has no ground of its own, so it keeps the bar's, the head's or, over a sheet, the scrim's.
   Asked: nothing, unless the `cells` note should say the three columns and the ring's place.
2. **Its glyph.** sokkel-ui draws lucide's `PanelRight`; glyphs.json has `panel-left-close` and
   `panel-left-open` for the rail but no right panel. sokkel-tui draws its own, `◨` (U+25E8, a
   square with its right half filled; ASCII `]`), the same in both states, the ink saying open.
   Asked: a `panel-right` icon in glyphs.json (Nerd Font `nf-cod-layout_sidebar_right`).
3. **Where it stands.** Closed or a sheet, over the top bar's end, the bar keeping 6 columns
   (top-bar's `panelToggle`); open as a column from lg, in the panel head's corner, the panel
   running from the window's top beside the top bar and the content, its head on the bar's row and
   its rule on the bar's rule row (at compact, where the bar has no rule row, on the content's
   first). The head keeps 6 columns at its end, 1 in the sheet. Below lg the sheet stays under the
   top bar, as sokkel-tui drew it, and the toggle stays over the bar's end, drawn over the scrim
   and in reach. Asked: nothing.
4. **Its reach.** A focus stop after the top bar's (the palette's button), before the page; Enter
   or Space shows or hides the panel; its name (`shell.showPanel` or `shell.hidePanel`) is said in
   the status line while it has focus. No key of its own: the shell's `keyboard` list gives it none,
   and the usual chords for it elsewhere are Alt chords or brackets, which a Norwegian keyboard
   cannot type. The runtime asks the app (`ShellApp::panel_toggle`) and tells it
   (`ShellApp::open_panel`, `close_panel`); the shell's words are `ShellWords`, by message id.
   Asked: nothing.

Answered in sokkel-design 59897d5 (#256), as asked: glyphs.json has the icon `panel-right` (Nerd
Font U+EBF4 `nf-cod-layout_sidebar_right`, Unicode `◨`, ASCII `]`), and the shell's `cells` note
has `pieces.panelToggle` (three columns, the glyph a column in from each end, its inks and grounds,
its place a column from the window's end, the ring in five of the six columns kept for it, not
drawn while the panel's strip stands) and lists `panel-right` and the ring's glyphs. sokkel-tui
draws the toggle from glyphs.json's `panel-right` now, in its Unicode or ASCII form as every icon
(it has no Nerd Font set yet), and the toggle as drawn matches `panelToggle`.

Item 3's sheet answered in sokkel-design 310d0b0 (#476), decision 14: accepted. Below lg the sheet
the toggle raises stands in the content's rows, under the top bar and the banner and down to the
status line, the window's width less 6 columns from its end, the top bar's row under the scrim with
the toggle over its end, so the sheet's head keeps 1 column; written in patterns/shell's `cells`
note, and the shell's drift entry "the sheet" is removed (it has none left).

## (c26) The panel's strip and the narrowed rail in cells

`patterns/shell` puts a side panel's tabs in a strip at the foot below md (`panelStrip`) and
narrows the rail to its icons from lg up to xl while the panel is open (`anatomy.panel`). Its
`cells` note says neither. sokkel-tui draws both as sokkel-ui does (`PanelTabStrip`, `Shell`'s
`crowded`):

1. **xl in columns.** The index's `cells.breakpoints` has md (90) and lg (120), and the tokens have
   no `breakpoint-xl`; the shell's 1280 px is sokkel-ui's `xl` (80rem). At 8.4 px a column it is
   about 152, read as md (91) and lg (122) are: 150 columns (`cells::XL_COLS`). Asked: an `xl`
   entry in `cells.breakpoints` (`breakpoint-xl` 1280, 150 columns), so a renderer reads it.
2. **The narrowed rail.** From 120 up to 150 columns, while the panel is open as a column, the rail
   is drawn collapsed (its 7 columns, each entry its icon), whatever the app holds; its mark (the
   collapse control) widens it for the reader, and collapse narrows it again, until the narrowing
   ends (the panel closed, the window wider or narrower), when the reader's choice goes. A strip
   rail stays a strip. A collapsed rail's parent opens its flyout, as it does collapsed. Asked:
   nothing, unless the shell's `cells` note should say 150 columns.
3. **The strip.** Below md, with the panel's tabs given, the strip stands under the status line
   at the window's foot, across it, in place of the panel toggle (which is not drawn): its top
   border a rule row of the box glyphs' across in `border-strong` on `sidebar`; then the tabs,
   sharing the row's width less a column at each end (`px-2`), a column apart (`gap-1`). A tab
   with an icon is two rows, its icon over its label (the help role, as the rail's strip label),
   as a rail strip entry stands; with none they are one row of labels. `spacing-shell-tabs`
   (56 px) is the rows the tabs need, as a bar's height is. A tab at rest in `muted-foreground`,
   hovered on `hover` in `foreground`, the open tab on `secondary` in `foreground` in the label
   role; with the sheet down none is chosen. Keyboard focus is the focus ring's bars in `ring` in
   the column beside each end, on both rows. sokkel-tui reads side-panel's `tab` and `panel`
   paints for them, since `shell` has no `panelStrip` piece. Asked: the strip's cells in the
   shell's `cells` note (`pieces.panelStrip`) and its paints as a piece of the shell.
4. **The sheet it raises.** It rises from the strip across the window, from under the top bar (and
   the banner) to the strip's rule, over the status line, as sokkel-ui's sheet runs from
   `spacing-shell-top` to the strip: no start edge (it spans the window) and no rounded top (a
   ground with no edge has no corners in cells); its head names the shown tab, keeping a column at
   its end. What lies above it is under the scrim; the strip is drawn over the scrim and stays in
   reach. Asked: nothing.
5. **Its reach.** One stop after the panel's content: the tab focus is on, or else the shown one.
   Left, Right, Home and End move focus along the tabs (wrapping) without pressing them; Enter or
   Space presses: it raises the sheet on that tab, switches the sheet to it, or, on the open tab,
   lowers it; Escape and a press above the sheet lower it too. No key of its own and no Alt chord.
   Asked: nothing.

Answered in sokkel-design 59897d5 (#256): 1, `cells.breakpoints.xl` is 150 columns (1280 px;
`breakpoints.xl` in the index, no `breakpoint-xl` token yet), which sokkel-tui reads as it reads md
and lg (`cells::XL_COLS`, checked against the index); 2, the shell's `cells.width` says the rail is
drawn collapsed from lg up to xl while the panel is open as a column; 3, the shell's `cells` has
`pieces.panelStrip` (`padX` 1, `gap` 1) and the strip wears side-panel's paints: its ground and its
rule `side-panel.base.rest.panel` (the rule its `edge`), each tab `side-panel.base.<state>.tab`, the
open tab selected whether hovered or not. Two readings changed to follow it: the rule is now drawn
in the panel's `edge` (it was the head's `rule`, the same color), and a tab's label is the help
role under an icon and the label role in a one-row strip, the open tab no longer bold on its own; 4
and 5 stand as drawn.

## (c27) The clip timeline in cells

parts/clip-timeline is stable and built in sokkel-ui and sokkel-egui, with no `cells` note.
sokkel-tui draws it (`ClipTimeline`, on the `video` sheet) by the reading below and asks for it as
the part's note. Like the detection timeline (c10, 2) it reads a lane as rows, not px.

1. **The box and its column.** The box glyphs in `border` on `card`, corners by `radius-surface`.
   The headers' column is 21 columns (176 px) and 13 (112 px) while the timeline's own width is
   under 640 px (76 columns), as `page_inset` reads 640 against its own box: a part does not know
   the window. The column is ruled at its end by the box's down glyph, teed into the box at the
   top and foot (`┬`, `┴`) and crossed (`┼`) by each rule row. Asked: the note, and whether 640 is
   the window's or the timeline's own width in cells.
2. **The ruler and the corner.** One row (a bar is one row whatever its 32 px), ruled under by a
   row of the box's across glyph in `border`. The corner is the playhead's timecode a column in, in
   `corner.ink`. A labeled tick is the down glyph in `tick.rule` on the ruler's row with its
   timecode from the next column in `tick.ink`, and `┴` on the rule row; a minor tick is `┴` in
   `minorTick.ground` on the rule row, drawn while a fifth of a step is a column or more (8 px is
   one). At the lanes' first column the headers' rule stands for the tick at 0. A label whose tick
   is scrolled out of sight, or that does not fit whole, is left out. **Tick room**: 88 px is ten
   columns, too few for `00:00:04:00` (eleven) and the tick's own column, so a step is the first
   that leaves a tick its timecode and two columns (thirteen at 30 fps) and at least `tickRoom`.
   Asked: `tickRoom` in cells as the timecode's width and two.
3. **A track is two rows.** The header's name line and its toggles' row (56 px is no third row:
   its 2 px gap and the clip's 4 px inset are no cells), each track but the last ruled under by a
   rule row, the last one's rule the box's foot. The header: the kind's icon in `kindIcon.ink` a
   column in, the name a column after it in the badge role in `foreground`, cut with an ellipsis;
   under them, with track toggles, Mute (audio) or Hide (video, title) and Lock, parts/button's
   ghost icon buttons at xs, three columns each and a column apart for the ring, pressed while on.
   A locked track's lane is on `lane.locked`'s flat ground. The tracks scroll down under the ruler
   by whole tracks (the wheel, and focus moving to a hidden track); the lanes sideways by columns,
   following the playhead moved by a key and the clip focused, as sokkel-ui's scroller does.
4. **A clip.** The columns from `round(start)` to `round(end)` at the zoom, at least one (2 px is
   one column), so clips that meet share no column; both rows on its color's flat ground
   (`clip-timeline.<color>.rest.container`), `edge-start` and `edge-end` in its flat edge at its
   two ends (two columns or more), its label a column in on the first row in its ink and the badge
   role, cut with an ellipsis. **A title's dashed edge** is `┆` at both ends and its label has
   `T` and a space before it. **The waveform** is the second row, a `spark-levels` glyph a column
   (the loudest sample of the column's part of the source), in the flat edge: one row cannot
   mirror about a middle, and the ink at 60 percent has no opaque form. Asked: whether
   spark-levels stand for the mirrored waveform in one row, and a `flat` for the waveform (ink at
   60 percent over the wash) so a renderer need not borrow the edge.
5. **Faded** (carried, or on a muted or hidden track): a half strength cannot be drawn. sokkel-tui
   drops the wash, keeping the lane's ground, and draws the edges, label and waveform in the flat
   edge. Asked: a `faded` form of each color's wash, edge and ink, or this reading as the note's.
6. **Chosen** is the heavy box glyphs in `chosen.clip`'s ring color round the clip, its top and foot
   on the rule rows over and under it (the ruler's rule over the first track, the box's foot under
   the last), its sides in the clip's end columns: the ring over the clips beside it, as the spec
   says. **Keyboard focus** on a clip is `focus-ring-start` and `focus-ring-end` in `ring` in the
   columns beside it on both rows, else (at the lanes' start or end) its label row in reverse video,
   and reverse video without color; on the knob the two glyphs beside it on the rule row.
7. **The playhead** is its column in `playhead.ground`: the down glyph on the ruler's row and over
   each lane row, `┼` on the rule rows, and the knob `▼` on the ruler's rule row (12 by 16 px is one
   cell). It is drawn over the clips, as the detection timeline's is. Asked: a `knob` glyph.
8. **A drag.** A grip is a clip's end column (8 px is one) while the clip is three columns or
   more, so a two-column clip only moves. Under the pointer the grip is on the clip's flat edge (the
   ink at 25 percent has no opaque form; asked: a `flat` for `grip.hover`). dragFrom is any move to
   another cell (4 px is under a column). **The landing** is a dashed box over the target lane's
   two rows, its corners by `radius-control` and its across `┄`, in `landing.edge` (`primary`,
   `destructive` blocked), the arriving one on `arriving.landing`'s flat ground; a thing of unknown
   length is `┆` at its time on both rows. **The snap line** is the down glyph in `snapLine.ground`
   down every lane row (`┼` on the rule rows), under the landing. **The card** is a box (no
   elevation in cells) at a column right of and a row under the pointer (cardOffset 12 px), on
   `card.ground` edged in `border`, the words in the help role. snapReach is one column.
9. **A thing from outside.** sokkel-tui has no drag area shared by parts: the app carries the thing
   and tells the timeline where it is (`ClipTimelineState::arrival`, at a cell for a pointer, or a
   track for the keyboard, landing at the playhead); the timeline draws the landing and, let go
   (`ClipTimeline::let_go`), says where it lands (`onDrop`) or `blocked`.
10. **Keys.** Alt+Left and Alt+Right are Alt chords, which no part answers: `,` and `.` move the
    chosen clips a frame earlier and later (typed directly on a Norwegian and a US keyboard, the
    keys editors commonly nudge with). Shift with an arrow (a second) and with Delete (ripple) do
    not reach a part: a terminal reports Shift with a typed character, as the playback timeline
    reads it (c17). Ctrl with Enter or Space adds or takes away (Cmd never reaches a terminal).
    Cmd or Ctrl with the wheel never arrives either, so the zoom is the app's: it gives `zoom`, its
    buttons step by a quarter (`zoom_step`, `zoomIn`, `zoomOut`) and Fit takes `ClipTimeline::fit`;
    the wheel scrolls the tracks. What the spec says to a screen reader is said in the status line
    (`said`, and the focused stop's words). Asked: `,` and `.` as the cells keys for the nudge, and
    a typed key for ripple delete and for a second's step, or the note saying they are not reached.
11. **Glyphs asked for.** `film`, `audio-lines`, `type`, `volume-2`, `volume-x`, `lock` and
    `lock-open` icons, the knob, the rule crossings (`┼`, `┬`, `┴`) and a dashed box's across and
    down (`┄`, `┆`). sokkel-tui draws its own until then: `▤` `∿` `T` `♪` `⊘` `▣` `□`, `▼`, the
    crossings, `┄` and `┆` (ASCII `V` `~` `T` `s` `x` `L` `l`, `v`, `+`, `-` and `:`). Hide uses
    glyphs.json's `eye` and `eye-off`.

Answered in sokkel-design 68629be (#261), point by point, in clip-timeline's `cells`, its paints
and glyphs.json: the note is this reading; 640 is the timeline's own width in cells; tickRoom is
the larger of 10 columns and the timecode's width and two; spark-levels stand for the waveform, a
silent column blank, in a new opaque form, `clip-timeline.<color>.rest.waveform`'s `solid` ink;
the grip's 25 percent has no form and the hovered grip stays on the flat edge. Faded is resolved,
not dropped: `clip-timeline.<color>.rest.container` holds `faded.faded` (wash, edge and ink at
half strength over card), a faded clip's waveform in the faded edge. The keys: `,` and `.` nudge;
PageDown and PageUp step a second, and Shift with an arrow where the terminal reports it; Shift
with Delete or Backspace ripples where the Shift arrives, with no typed key for it (the app offers
the ripple among its commands where it does not). glyphs.json has `film`, `audio-lines`, `type`,
`volume-2`, `volume-x`, `lock` and `lock-open` (with Nerd Font forms), `playhead-knob`,
`dashed-across`, `dashed-down`, and the box's `teeTop`, `teeBottom` and `cross` in every form. The
playhead over a label's letter or a waveform's level keeps the glyph in primary on the clip's
ground. sokkel-tui draws all of it now: the faded forms, the waveform's ink and blank silence,
the keys (`KeyPress` carries Shift on a key that types no character, and
`ClipTimelineEvent::Delete` says whether to ripple), the kept letter, and every glyph read from
glyphs.json, the icons in their Unicode or ASCII form as every icon (it has no Nerd Font set yet).

## (c28) Picture zones in cells

parts/picture-zones is stable and built in sokkel-ui and sokkel-egui, with no `cells` note.
sokkel-tui draws it (`PictureZones`, on the `video` sheet) by the reading below and asks for it as
the part's note. It reads the picture as c10 (0) does and its lines as the map layers' (c17).

0. **The picture is the app's.** The zones draw over the picture's cells and keep their grounds;
   without a picture the area is the `terminal` ground. A point in shares of the picture is placed
   in its cells as columns and rows, a corner in the cell it falls in; inside a followed view the
   points move with it (`view`, as the detection overlay's marks do).
1. **A region** is its outline stepped through cells as the map's lines are (c17: `─` `│` `╱` `╲`
   by the way a segment runs, a row counted twice as tall as a column) in its tone: `region`'s edge
   for `primary`, else `warning` or `critical`. Picked (3 px) is the heavier `━` and `┃`. **The
   fill** (the tone at 12 percent, 25 picked) is laid only where it has a flat form, only where no
   picture is drawn (as the detection overlay's selected wash, c10 4) and not in sixteen colors
   (`mapWash`'s reading: the edge carries it): today only `primary`'s rest fill has one
   (`region.rest`, flat over `terminal`), so a warning or critical region has no fill, and a picked
   one keeps the rest fill, its heavier edge carrying the choice. Asked: a `flat` for each tone's
   fill at rest and picked, or this reading as the note's.
2. **A line** (2 px, dashed 6 on and 4 off) is stepped the same way, dashed two cells of three;
   picked, solid in the heavier glyphs.
3. **The name** is a one-row chip on the row above its first point's cell (4 px above is the row
   above), from the point's column, padded a column each side (4 px), on `name`'s flat ground in its
   ink and the help role (450 is not bold in a cell), cut with an ellipsis and kept inside the
   picture. At the picture's top row it goes under the point. **Words over lines**: names are
   placed before the lines, and every line, the drawing path and the drawing layer's ring keep off
   the cells that hold words (the map's rule: letters, the cells beside them, the gaps between),
   so no line crosses a name. A name keeps off the handles (with the ring's column each side), the
   drawn points and other names (the picked one placed first, then the later given); one with no
   room on either side of its point is left out.
4. **A handle** (12 px) is one cell: `status-dot` in `handle.ground` on `handle.edge` as the
   cell's ground (the 2 px ring). Keyboard focus is `focus-ring-start` and `focus-ring-end` in the
   focus ring's flat color in the cells beside it.
5. **Drawing.** Each point added is `status-dot` in `primary` (8 px is one cell too); the path so
   far stepped in `primary`, dashed two cells of three (4 on and 3 off reads the same as the
   line's 6 and 4 in cells). The hint is the name's chip on the row above the picture's foot, a
   column in (8 px is a column; the row under the top where points stand there). Keyboard focus on
   the layer is a square box in the focus ring's flat color round the picture's outer cells (the
   inset ring). The crosshair pointer has no cell form. A press adds the point at its cell's middle;
   a press on the last point's cell finishes, as the web's double press does (two presses at one
   point); points in one cell are one.
6. **Keys.** Tab reaches each handle of the picked zone, or the drawing layer. An arrow moves a
   corner a hundredth of the picture, but a hundredth is under a column below 100 columns and a
   tenth of a row in a 10-row picture, so an arrow would often move nothing a reader sees: in cells
   an arrow moves the corner to the next cell's middle, or a hundredth where that is farther.
   Shift with an arrow never reaches a part (c27, 10), so the five-hundredths step is not reached.
   The status line says a focused handle's `point` words and the layer's `drawing` words.
   Asked: the cell as the arrow's least step, and the note saying Shift is not reached.
7. **The pointer.** With `onSelect` a press on a zone picks it, or lets the picked one go: a line
   by the cells it passes, a region by its inside or its edge, the last given on top; while drawing
   presses add points. A press on a handle holds it, a drag moves its corner to the cell's middle,
   the release lets go.

Answered in sokkel-design a13fe9c (#264), point by point, in picture-zones' `cells`, its paints,
glyphs.json and `index.json`'s cell rules: the note is this reading. Each tone is a variant whose
paints resolve its fill, `picture-zones.<tone>.rest.container` at rest and
`picture-zones.<tone>.selected.container` picked (the tone at 12 and 25 percent over `terminal`,
with the tone as edge), in place of `picture-zones.base.rest.region`; the fill stays off the
picture's cells and out of sixteen colors. The arrow's least step is a cell, as asked. Shift's
larger step is not "never reached": it is five hundredths or the fifth cell's middle where that is
farther, on Shift with an arrow where the terminal reports it and on PageUp, PageDown, Home and End
(up, down, left, right), a cell rule and principle 17 for every part: one axis takes PageUp and
PageDown, two take Home and End across too, and a part whose spec binds those keys keeps Shift with
the arrow alone. glyphs.json has `line-rising` (`╱`, `/`) and `line-falling` (`╲`, `\`), with no
heavier form; the across and down are the box's. The crosshair pointer has no cell form a renderer
must draw. sokkel-tui draws all of it now: each tone's fill and edge at rest and picked, the larger
step on all five keys, and the lines' glyphs read from glyphs.json through the map's shared stroke
(the heavy box's across and down when picked). By the same rule the playback timeline takes a tick
on Shift with an arrow (its PageUp, PageDown, Home and End are its own), and the run timeline a
tick's step on Shift with an arrow and on PageDown and PageUp.

## (c29) The strip without labels and the account's compact face in cells

parts/rail's strip takes `labels` (false: the collapsed rail's size, each entry an `iconEntry`,
the groups divided by the `groupRule`, its tile still the link to `markHref`, its foot's items
stacked at its bottom) and draws the account in its foot in a compact face (`stripAccount`, from
sokkel-ui #885). The `cells` note says the collapsed rail is 7 columns, each entry its icon alone,
centered, and nothing of a strip, its foot or a link home. sokkel-tui draws them by this reading:

1. **The strip without labels** is the collapsed rail at its 7 columns (`layout.collapsedWidth`,
   as the note reads it): the head's tile the collapsed mark's three columns (32 and 36 px are one
   tile in cells), each entry one row with its icon centered, a count or a dot at the row's end, a
   rule (`rule` in `border-strong`) before each group after the first and in a titled group's
   place, a blank row before it at regular; a focused entry's label (then its count, dot or status
   word) in the status line, a parent's children in the collapsed rail's flyout. It neither
   collapses nor resizes: no edge to drag. Asked: the `cells.width` note to say a strip without
   labels is the collapsed width, and what the labeled strip's 72 px is (sokkel-tui reads 9
   columns, each entry its icon over its label).
2. **The account's compact face** (`stripAccount` and `iconStripAccount`, `density.control-lg` and
   `density.control`, both one row): in either strip, the account's tile alone (its letter on its
   color, three columns) centered on the foot row, level with the status line, under the foot
   cell's rule at regular; never its name. While it has keyboard focus the status line says the
   name (its tooltip, principle 23) and `focus-mark` in `ring` stands at the row's start, as on an
   entry. A press, Enter or Space opens the same account menu beside the strip, past its edge as
   the flyout opens (the 8 px `sideOffset` is no column here), its last row level with the foot row
   (`align` end). Asked: this as the note's reading.
3. **The foot's items.** sokkel-tui's foot holds the account alone (`RailFoot`), so the items
   stacked at the bottom are the account on the foot row. Asked: whether other foot items (an add
   button) need a cells reading: one row each, stacked up from the foot row, the 4 px between them
   being no row.
4. **The link home** (`markHref`, `Rail::home` with a route the app gave): a strip's tile, with or
   without its labels, and the expanded head's mark and name; a collapsed rail's mark stays the
   control that expands it. It is the rail's first stop (the keyboard list's "the home link"),
   `focus-mark` in `ring` at the head row's start while it has keyboard focus; Enter, Space or a
   press goes to the route (`ShellApp::go`), the history keeping the place left. In a strip, where
   the name is not written, the status line says it while the tile has focus (its title).
   Asked: nothing, unless the note should name the stop.

Answered in sokkel-design 2d7584f (#270), point by point, in rail's `cells` note (`width`,
`density`, the pieces `head`, `home`, `stripEntry`, `iconEntry`, `edge`, `footCell` and
`stripAccount`, and its `note` on keys), `index.json`'s cell rules and principle 17 (open
questions, C29): 1, the strip without labels is the collapsed width, 7 columns, and the labeled
strip's 72 px are 9 columns, each entry two rows, its icon over its short label cut to the columns
between the padding, no blank row between; the last column of either is the edge, drawn and taking
no focus; the tile is the mark's three columns. 2, the account's compact face is this reading. 3,
the foot's other items are one row each, stacked up from the foot row in the order given, the last
on it, no blank row between, the foot cell's rule over the topmost at regular; an icon alone
centered, named in the status line, focused as an icon entry. 4, the note names the link home
(`home`) as the rail's first Tab stop. And reordering, asked nowhere here but answered with it:
`,` moves the focused entry a place up and `.` a place down in a group with `onReorder`, focus
staying on it, now one cell rule for every move a spec gives Alt with an arrow (the clip
timeline's nudge, the table's row reordering). sokkel-tui draws all of it now: the strip, its
account and the link home were already as the note holds them; `RailGroup::reorder` takes `,` and
`.` (a parent moving with its children, a child among its parent's; the app applies the
`RailMove`, the status line says sortable-grid's `moved` until the next key; `,` stays the
settings' key elsewhere), and `Rail::foot_items` stacks the foot's items over the account. The
table's row reordering is built too (c30 asks what the note should say of its grip).

## (c30) The table's row grip and columns menu in cells

parts/table's `cells` note names `grip-vertical` among its glyphs but says nothing of where a grip
stands, and nothing of the bar's columns menu. sokkel-tui draws them by this reading:

1. **The grip.** While the rows reorder (`onReorder`, drawn as given) each row's grip is two
   columns (the glyph and a gap) just before its first cell, after the select box and a detail's
   chevron, the head's first label moving with it (the web's 24 px and 4 px margin, read as the
   select column is read: the glyph and a gap). In a card it leads the title line, after the box.
   Quiet in `muted-foreground`, in `ring` while a press holds it. `,` and `.` are its keys (the C29
   rule), the grip itself no stop. Asked: this as the note's reading.
2. **The Columns button.** The web's icon (`columns-3`) has no glyph in glyphs.json, so in cells
   the button is a ghost `sm` button with its words (`columns`) at the bar's end, the count a
   column before it. Asked: a glyph, or the words as the reading.
3. **Reaching it.** The table is one stop and the bar's controls are the web's own stops; in
   sokkel-tui Up from the head row (or from the first row where no head sorts) chooses the button,
   its ring beside it, and Enter or Space opens the menu; Down goes back. Asked: whether the
   keyboard list should name this, or the bar's controls be stops of their own.
4. **The menu.** The dropdown menu's popup lined up with the button's end, its title a label row,
   each column a check row (an inset row where it does not hide) with its `moveUp` and `moveDown`
   chevrons at its end, an end's missing one blank. Up, Down, Home and End move the highlight;
   Space or Enter shows or hides; `,` and `.` move the highlighted column, where the web's are two
   buttons a row, by the C29 rule's reading of a move earlier and later; Escape closes it onto the
   button. The status line names the moves with their keys. Asked: this as the note's reading.

Answered in sokkel-design 88a286d (#275), point by point, in table's `cells` (the pieces `grip`,
`columnsButton` and `columnsMenu`, and its `note` on keys), `glyphs.json`, `index.json`'s cell rules
and principle 17 (open questions, C30): 1, the grip is the two columns read here, but its place is
the web's: it leads the row's first cell after the select column and before a detail's chevron,
and a card's title line before its box; `muted-foreground` at rest, `foreground` on the hover
ground under the pointer and while a press holds it, not `ring` (keyboard focus's ink in cells);
no stop, a drag moving the held row live so no drop line is drawn. 2, a glyph: `columns-3`
(`nf-cod-split_horizontal`, `▥`, ASCII `|`), the button that icon alone, a ghost icon button three
columns wide, its glyph a column in from each end, its name (`columns`) in the status line on focus.
3, a Tab stop of its own before the table's one stop, as on the web; Up from the head row (or the
first row) does not reach it, and Escape from the menu closes it onto the button. 4, this reading
with one change: a column that does not hide is a check row whose tick stays, in
`muted-foreground` (the web's disabled box), Space or Enter leaving it shown, rather than an inset
row; the chevrons at the row's end, an end's missing one blank; `,` and `.` move the highlighted
column, the C29 rule now naming a menu row's move buttons too. And stacked cards, asked nowhere
here: no columns menu over them, as the web's grid view. sokkel-tui draws all of it now:
`Table::grip_hovered` lights a grip under the pointer, `Table::enter` puts focus arriving by Tab on
the button and by Shift+Tab on the table, the button is `Glyphs::columns` alone with its name as
`Table::tip`, and `popup::Item::fixed` draws a check that cannot change. The date editor and the
grid view (with the bar over stacked cards and its sort menu) remain.

## (c31) The filter bar in cells

parts/track-roster's bar holds "the filter bar", and its summary filters on the affiliation, the
kind and the states, but sokkel-design has no `filter-bar` or filter chip part: only their words
(`filterBar.*`, `filterChip.*` in the catalog) and sokkel-ui's `FilterBar` and `FilterChip`.
sokkel-tui draws the roster's filter bar from those sources by this reading (`filter_bar`, set
fields only, which is all the roster asks):

1. **The bar.** One row under the roster's search, count and sort, a column in, its pieces a column
   apart (the web's 8 px gap), wrapping onto more rows as the web's `flex-wrap` does, the rule
   under the last. Pieces: each filter's chip, then the add button and, with any filter, Clear all.
   Asked for: a `filter-bar` part with a `cells` note, or this as its reading.
2. **A filter's chip.** One row as a chip is laid out (proposal c11): a pad column at each end,
   its edge in them. With nothing ticked (its editor just opened) it is the field's control: the
   text field's `rest` control paint (`field` ground, `input` edge, `foreground` ink), the facet
   and `chevron-down` a column after it. Set: the facet and the operator in `muted-foreground`, the
   value in `foreground` at the label role (the web's medium weight), cut at 192 px, then the
   remove `x` a column after it, in `muted-foreground`. Its ground is `accent`; its edge, the
   web's `primary/40`, is drawn `primary`, since a renderer here does not mix (principle 20). Asked
   for: filter chip paints in the resolved file (rest and set, with the set edge's opaque form),
   so no renderer reads Tailwind classes for them.
3. **Add and Clear all.** Ghost `sm` buttons. With no filter, Add is `Filter`: the web's
   `list-filter` icon beside its own word is left out (glyphs.json's rule; it has no such glyph).
   With filters it is `plus` alone, three columns, its name (`addMore`, Add filter) said in the
   status line. The web draws both in `muted-foreground`; the ghost button's own ink is kept here.
   Asked for: `list-filter` in glyphs.json, and whether the quiet ink is the button's paint.
4. **The menus.** Dropdown menus drawn over what the bar stands in (the roster's list). Add opens
   the fields, one row each; the web's search over them (`fields`, `noField`) is left out, Up,
   Down and a typed letter reaching a field. Choosing one adds its filter and opens its editor
   under its chip, or opens the chip already there. The editor is one menu where the web has a
   popover: the operators as two radio rows (`is any of`, `is none of`, the web's segmented
   Compare), a separator, then the values as check rows with their icons (an affiliation's dot in
   its color, a kind's shape). Space or Enter ticks a value or picks an operator with the menu
   open; Escape or Tab closes it, and a filter closed with nothing ticked goes away, as on the web.
   Asked for: whether the editor of a set field may be one menu, and how a long one is searched.
5. **Focus.** Each chip and each remove is a Tab stop, then Add, then Clear all (the web's DOM
   order); the roster's Tab goes the search, the sort, these, the list. Focus on a chip or a button
   is the ring beside its ends (in the gap between pieces); on a remove, the ring beside the `x`,
   inside the chip, as a chip's remove. The status line says a chip's filter (`Kind is not
   Sensor`), a remove's `remove` (`Remove Kind`).
6. **The words.** A chip says its values as sokkel-ui's `saidFilter`: one value with `is` or `is
   not`, more with `is any of` or `is none of`; one or two labels, or the first and `more`
   (`Friend +2`). The roster's fields are sokkel-ui's `trackFilterFields`: the affiliation (the
   five), the kinds there are, and the states when a track has one, labeled `affiliation`, `kind`
   and `state` from the roster's words.

Answered in sokkel-design 03578cd (#279), point by point, in two new parts, `filter-chip` and
`filter-bar` (each with its `cells`), their resolved paints and `glyphs.json` (open questions,
C31): 1, the bar is this reading with one change: Add and Clear all are one piece for the flow, so
Clear all never starts a row alone. 2, the chip's paints are resolved as variants,
`filter-chip.unset.rest.container` (the field's ground and edge) and
`filter-chip.set.rest.container` (accent, with primary at 40 percent laid over it as its flat edge), the face's hover and open wash
keyed by look (`filter-chip.<v>.<hover|open>.face`); no renderer draws the edge as `primary`. 3,
Add and Clear all keep the bar's quiet ink as a paint (`filter-bar.base.<state>.add` and `.clear`,
`muted-foreground` at rest, the hover ground in `foreground` on hover and while Add's menu is
open), and `glyphs.json` names `list-filter` (`nf-cod-list_filter`, `▽`, ASCII `Y`): with no filter
Add is it, a column and Filter (the icon left out in ASCII), with filters `plus` alone. 4, the
menus as read here, 30 and 38 columns, the editor's operators radio rows where a field offers more
than one, a text, number or date field's value one row of a text field's control; a list of more
than eight rows leads with a search row (Space types into it, Enter picks), eight or fewer have
none. 5 and 6, as read here. sokkel-tui draws all of it now, the pin at 03578cd: the chip's
colors from the variants' paints, its face washed while its editor is open and under the pointer
(`FilterBarState::hover`), Add and Clear all in the bar's paints and wrapping together,
`Glyphs::list_filter`, the search row over the fields and a long set's values
(`FilterBarState::query`, the cursor in `FilterBarState::cursor_position`), and text, number and
date fields (`FilterField::text`, `number`, `date`, `FilterKind`, the operators of each). A chip of
its own (`FilterChip` with options, Any and its menu, or onOpen) remains.

## (c32) The table's grid view, the bar over cards and the date editor in cells

parts/table's `cells` note reads the stacked card, the Columns button and its menu, and says that
stacked cards are the web's grid view; it says nothing of the grid view itself, of the bar over
cards, of its sort menu and view switch, or of a date cell's editor. sokkel-tui draws them by this
reading:

1. **Cards stand in the frame, under the bar.** Stacked or in the grid, the table keeps its frame
   and its bar as the web's does (the frame is the table's own box; `gridView` is `chosenGrid ||
   stacked` in sokkel-ui), the foot's range and pager on the frame's bottom line. The web's
   `px-4 pt-4` around the cards reads as a blank row under the bar at regular (none at compact,
   as a card's blank row goes) and a column in from the frame (the table's own `padX`, not the 2
   columns 16 px would round to: the cards' own edges already set them apart). Unframed and
   without a bar the cards start at the box's top, as before. Asked: this as the note's reading of
   the stacked and the grid cards' surround.
2. **The grid view.** A table that offers it (`card`, `Table::grid`) draws, in its grid view, the
   row as the stacked card draws it (the title line, then a line of each column's name and value):
   a terminal app hands the table no node to draw, so the card is the table's own. Cards are as
   many a line as are at least `cardWidth` wide (12rem, 23 columns), sharing what is left, 2
   columns apart across (16 px) and a blank row apart down at regular (none at compact); every card
   one height, as `cardHeight` makes them one. A narrow card gives its names at most half its
   width. Up and Down move a line of cards, Left and Right a card (the spec's keyboard list); no
   head row, no detail, no cell editing. The states (loading, empty, failed) draw as the table's.
   Asked: a `cells` reading for the grid's card, its least width and its gaps.
3. **The sort menu.** Over cards (stacked or the grid), with a column that sorts, the bar holds the
   sort menu's button where the table has its heads: a ghost `sm` button, the order's arrow
   (`arrow-up-down` while nothing sorts, `arrow-up`, `arrow-down`) and the sorted column's name or
   `sort`. Its menu is a dropdown menu's popup under it lined up with its end, at least 192 px (23
   columns): the title (`sort`) a label row, `unsorted` and each column that sorts as radio rows,
   then while one sorts a separator and `ascending` and `descending` as radio rows. Space or Enter
   chooses with the menu open (the web's radio items keep it open), a new column keeping the
   order; Escape closes it onto the button, Tab moves on. Asked: this as the note's reading.
4. **The view switch.** In the table view, where the grid is offered and the rows are not stacked
   by width, Table and Grid stand before the Columns button: two extra-small buttons a column
   apart, as the message composer's Write and Preview are, the view shown on `secondary` and the
   other ghost (the web's pressed button on `background` in a `muted` group: a group ground one
   row tall reads as neither). glyphs.json has no `table` or `layout-grid` glyph, so each says its
   word (`tableView`, `gridView`) where the web draws an icon alone. In sixteen colors and without
   color `secondary` is no ground of its own, so the view shown is reverse video, as a selected
   row is. Asked: the two glyphs, or the words as the reading, and the switch's look in sixteen
   colors.
5. **The bar's stops.** Each control is a Tab stop of its own before the table's one stop, in its
   order along the bar: the sort menu's button, Table, Grid, the Columns button (the C30 reading
   extended); Shift+Tab from the table goes to the last. Enter or Space presses one; Down also
   opens the sort menu, as a dropdown's trigger opens on Down.
6. **The date editor.** A date column's cell opens as the date field's input drawn bare in the
   cell (its `field` ground, the cursor), the ring's edges beside it as for any open cell, in
   `critical` while what is typed does not read; the pick (`chevron-down`, the date field's
   reading in proposal c12) at the cell's end, so a content-sized date column that edits keeps two
   columns more. Enter, F2 or a press on the active cell opens it on its value; Backspace or
   Delete opens it empty; a typed character does not (as on the web). Down opens the date field's
   calendar under the cell, inside the frame, where its arrows move the day and Enter or a press
   picks and saves it; Escape goes back to the input. In the input Enter saves and moves down, Tab
   saves and moves on, Escape drops it; a date that does not read keeps the editor open and the
   status line says the field's issue. Asked: this as the note's reading of a date cell's editor.

Answered in sokkel-design 47b3025 (#280), point by point, in table's `cells` (its `note` and the
pieces `card`, `gridCard`, `sortButton`, `sortMenu`, `viewSwitch` and `dateEditor`) and
`glyphs.json` (open questions, C32): 1, 2, 3 and 5 as read here, with three things said of the
grid beyond the proposal: where groups are given a group head is a row across the grid before its
cards, groups a blank row apart at regular; while loading, placeholder cards (a card's box, a
placeholder bar a line) fill a line, or the view where nothing is drawn yet; the active card takes
`focus-mark` in `ring` at its title line's start, as a row does. 3 also stands in the table view
where the rows are drawn without heads (`columnHeads` false), as the web's sort menu does. 4, the
two glyphs: `table` (`nf-cod-table`, `▤`, ASCII `=`) and `layout-grid` (`nf-cod-extensions`, `⊞`,
ASCII `#`), each an icon alone, three columns, a column apart, `tableView` and `gridView` in the
status line on focus; the view shown on `secondary`, the other in `muted-foreground` (the hover
ground in `foreground` under the pointer); reverse video for the view shown in sixteen colors and
without color, no new rule. 6 as read here with one change: the calendar is the date field's popup,
under the cell lined up with its start, over the rows and past the frame where it must, above the
cell where the window has no room below. sokkel-tui draws all of it now, the pin at a2f7425:
`Glyphs::table` and `Glyphs::layout_grid` on the switch, the view not shown in `muted-foreground`
and in `foreground` under the pointer (`Table::view_hovered`), its name as `Table::tip`; the
calendar placed in the window the table was drawn in rather than its box, `Table::hit` answering
a press on it past the table's box (an app routes a press outside the table to the table while a
date cell is open); a grouped grid's heads and lines of cards by group, Up and Down moving to the
same column of the line before or after; placeholder cards while loading; the active card's
`focus-mark`, its edge in `ring` as before; and rows without their heads (`Table::column_heads`),
the sort menu's button then in the bar with its rule under it, Up from the first row reaching no
head row. Noted, not asked: in sixteen colors the placeholder's ground (`table.base.rest.placeholder`)
takes the plain ground under `faintWash`, so placeholder cards show as empty boxes there, as the
table's placeholder rows already show as blank rows.

## (c33) The code editor's selection, bracket matching and find bar in cells

parts/code-editor has no `cells` note (c12 point 4 asked for one). sokkel-tui now draws the
selection, the matching bracket and the find and replace bar by this reading, and asks for it as
the note:

1. **The selection.** Its cells on `selection`'s flat ground (`primary/28`), each character keeping
   its syntax ink; a selected line break is the one cell after its line's last character, as a
   terminal editor shows it (the web washes to the line's end). In sixteen colors reverse video
   (`colorDepth.ansi16.faintWash` already lists it); without color, reverse video. The focused
   active line (`foreground/5` in the acted state `focus`) and a line mark are reverse video in
   sixteen colors too, so a selected cell on such a line is drawn plain, the reversal turned back,
   or the selection would not show there. Asked for: this as the note's reading, and the toggle on
   a reversed line in `colorDepth.ansi16`.
2. **The matching bracket.** The web's `primary/22` ground with a 1px `primary/50` outline cannot
   be an outline in a cell. Both brackets, the one beside the caret (the one before it first, as
   CodeMirror looks) and its partner, take `focus.selection`'s flat ground and are underlined in
   its ring's flat color, while the text has focus; in sixteen colors reverse video and underlined,
   so a bracket pair is told from a one-character selection by its underline. A bracket inside a
   string or a comment is no bracket; one with no partner is not marked (no `nonmatchingBracket`
   paint exists). Asked for: the underline as the outline's reading.
3. **Keys.** The selection is Shift with an arrow, Home, End, PageUp, PageDown, Ctrl+Home or
   Ctrl+End, where the terminal reports Shift with the key. Where it does not (Shift+Home and
   Shift+End are the ones most often lost), CodeMirror's own keys reach it: Ctrl+A selects
   everything and Ctrl+L the caret's line, again the next (`selectLine`, Ctrl-l on a Mac, Alt-l
   elsewhere; Ctrl here as Alt is never a key). Ctrl+C, Ctrl+X and Ctrl+V copy, cut and paste
   within the editor (and the runtime lets Ctrl+C copy rather than quit while a selection is held);
   the terminal's own paste arrives as bracketed paste. Asked for: Ctrl+L beside the spec's
   selection keys in `keyboard`, and the clipboard keys named there.
4. **The find bar.** Its stops, in Tab order: the query field, next, previous, match case, by
   word, then where the text is editable the replace field, replace and replace all, and the close.
   It takes the top rows inside the box, across the gutters (the web's top panel spans the
   editor), on `searchPanel`'s flat ground in its ink, its pieces a column in and a column apart
   and wrapping as the web's flex does (sokkel-ui hides the panel's line break). A field is a
   one-row control: `field` ground, its `input` edge as `edge-start` and `edge-end`, in `ring` with
   focus, 24 columns (the browser's 20 characters and the padding) down to a third of the bar and
   at least 12; its placeholder the phrase (`Find`, `Replace`) in `muted-foreground`. The buttons
   are outline `sm` buttons; the switches `checkbox-off` or `checkbox-on` and their words; the
   close the `close` glyph in `muted-foreground` at the first row's end, inside the web's 32 px end
   padding, its name said in the status line on focus. Under the last row a rule of `rule` in
   `searchPanel`'s rule, which also tells the bar from the text in sixteen colors, where `muted`
   and `field` both take the terminal's ground. Not drawn: the regexp switch (sokkel-tui has no
   pattern engine) and `all` (a selection here is one range, so selecting every match, and
   Mod+Shift+L, have nothing to make). Asked for: this as the note's reading, and whether a
   renderer without multiple selections leaves `all` out.
5. **Matches.** `searchMatch` (`warning/24`) and `searchMatch-selected` (`warning/48`) are only in
   the anatomy's note, with no paint in the resolved file, and a renderer may not mix them
   (principle 20). A match is underlined in `warning` (an opaque token; its index in sixteen
   colors); the current match is the selection, which it is (CodeMirror's find selects it), so it
   draws on `selection`'s ground. Asked for: `code-editor.base.*.searchMatch` paints with their
   flat forms, and whether the current match should differ from a selection.
6. **The phrases.** The find bar's words are CodeMirror's English phrases (`phrases`), carried as
   `CodeEditorWords` fields with those defaults, the close's name and `replaced $ matches` (said
   in the status line after replace all) among them. Asked for: the phrases the find bar uses as
   the spec's `words`, so every renderer names them alike.
7. **Focus.** With focus in the bar the box keeps its focus edge (`focus-within`), while the
   active line, its number in `foreground` and the matching bracket wait for the text's focus, as
   CodeMirror's `cm-focused` does. Escape closes the bar into the text, keeping its words for the
   next Ctrl+F. Tab goes round the bar's stops. The line variant has no bar.

Answered in sokkel-design 47b3025 (#280), point by point, in code-editor's `cells` (the pieces
`selection`, `matchingBracket`, `searchPanel`, `searchField`, `searchButton` and `searchMatch`),
its `keyboard`, its paints and `index.json`'s `colorDepth.ansi16.faintWash` (open questions, C33):
1, this reading, the toggle on a reversed line now a sixteen-color rule. 2, this reading on a piece
of its own: `matchingBracket` has a `focus` paint (`primary/22`, a 1px `primary/50` ring), and the
selection's `focus` paint is gone. 3, this reading, the selection, Ctrl+L and the clipboard keys in
`keyboard`. 4, this reading with three changes: the bar's fields and buttons have their own paints
(`searchField`, `searchButton`, as sokkel-ui's `.cm-textfield` and `.cm-button`) rather than the
field's and the outline button's; the close is the `x` icon; `regexp` stays in the bar's order, a
renderer without a pattern engine leaving it out as drift. `all` is left out where one selection
range is held, as sokkel-ui's editor also holds one. 5, resolved: `searchMatch` is a piece, its
`rest` and `selected` flat grounds the match's and the current match's, the underline in warning's
index for sixteen colors only. 6, the phrases are `appText.phrases`, keyed by their English, not
words with ids. 7, this reading with one change: Tab goes through the bar's controls and from the
close into the text, Shift+Tab from the query field leaving the editor backward. sokkel-tui draws
all of it now, the pin at a2f7425: the pair on `code-editor.base.focus.matchingBracket`'s flat
ground, underlined in its flat ring (in sixteen colors reverse video and underlined), the matches
on `searchMatch`'s grounds and the current one on its `selected` ground over the selection, the
warning underline in sixteen colors and without color only, the fields in `searchField`'s rest and
focus paints and the buttons in `searchButton`'s, the close `Glyphs::close` in
`muted-foreground`, Enter and Shift+Enter in the query moving on and back, and Tab leaving the bar
for the text (`EditorEvent::Ignored` with the bar left open on Shift+Tab from the query). Not
drawn, as before: the regexp switch (no pattern engine), and a find bar button's hover (`accent`
under the pointer): the editor tracks no pointer yet, so its buttons are always at rest.

## (c35) An arranged grid's tools in cells

parts/dashboard-panel names an arranged grid's grip, size and remove among the head's tools, and
its `cells` note lists `grip-vertical` among its glyphs, but the note says nothing of where they
stand, what they draw, which keys they take or how a narrow head holds them, and sokkel-design has
no part for the arranged grid itself (sokkel-ui's `DashboardArrange` and `PanelToolsProvider`;
its words are the catalog's `dashboardArrange.*`). sokkel-tui draws them by this reading
(`DashboardPanel::arranged`):

1. **The tools.** After expand and the menu's button, in sokkel-ui's order: the grip
   (`grip-vertical`), the size menu's button and remove (`x`), each a tool as the note reads one,
   three columns with a column between, at rest in the tool's `muted-foreground`. Remove keeps the
   tool's paint at rest, as the web's destructive icon button tints only under the pointer. None
   is drawn in the expanded dialog. Asked for: this as the note's reading.
2. **The size glyph.** The web's `stretch-horizontal` has no glyph in glyphs.json; sokkel-tui
   draws its own, `⇔` (U+21D4, not an emoji, one cell), ASCII `-`, until glyphs.json holds one.
   Asked for: `stretch-horizontal` in glyphs.json, with its Nerd Font form.
3. **The grip's keys.** On the web, with the grip focused, the arrows move the panel a place (Left
   and Up earlier, Right and Down later) and Space or Enter pick it up for a keyboard drag. A
   terminal has no drag preview, so every keyboard move is a place: `,` and `.` move the panel
   earlier and later, as every other move a place in cells does (the C29 rule's keys, though the
   web gives this move no Alt), and the arrows do the same, as on the web. Enter and Space do
   nothing on the grip. There is no larger step, as the web has none. The status line says the
   move (`moved`, `Hosts moved to 2 of 7`) until the next key, focus staying on the grip. Asked
   for: the arranged grid's `keyboard` list, and whether `,` and `.` belong to a move the web gives
   as plain arrows.
4. **The pointer.** A press on the grip holds it, on the tool's `hover` paint (`foreground` on the
   hover ground), and a drag carries the panel live: passing over another panel, it takes that
   panel's place, the others moving aside, so no drop line is drawn (as the table's held row in
   C30's answer). A cell has no 40 percent copy and no dashed outline outside a box a column from
   its neighbours, so neither is drawn. Asked for: this as the note's reading.
5. **The size menu.** A dropdown menu (parts/dropdown-menu) of the six widths as radio rows, the
   panel's own chosen, lined up at its button's end; Enter, Space or Down on the button open it.
   Asked for: this as the note's reading.
6. **A narrow head.** The note reads the head as one row whatever its px height, but the web's head
   wraps when it holds an arranged grid's tools: the title group keeps 128 px, and the stale mark,
   the actions and the tools take a line of their own. sokkel-tui draws the same in rows: when the
   head's room, less its pads, is under 128 px (15 columns) plus a column, the stale mark, the
   actions and the tools, the title and the subtitle keep the first row and the rest take a second
   (the stale mark at its start, the tools at its end), the rule under both. A panel too narrow for
   every tool even then drops them from the start, so the panel's own (expand, then the menu's
   button) give way before the grip, the size and remove. Asked for: the head's rows with an
   arranged grid's tools in the note.

Answered in sokkel-design 47b3025 (#280), point by point, in dashboard-panel's `cells` (the pieces
`tool`, `grip`, `sizeMenu` and `head`) and `keyboard`, `glyphs.json`, `index.json`'s cell rules and
principle 17 (open questions, C35): 1, this reading with one addition, the configure tool
(`settings`, `dashboardArrange.configure`) after the grip where the app gives `onConfigure`, and
remove on button's `destructive-hover` paint under the pointer (`critical-ink` on the critical
wash's flat form), the tool's own at rest. 2, `glyphs.json` names `stretch-horizontal`
(`nf-cod-arrow_both`, `⇔`, ASCII `=` rather than `-`). 3, this reading: the arrows stay the grip's
keys, `,` and `.` move it too, now a cell rule; Enter and Space do nothing on the grip. 4 and 6, as
read here. 5, the widths the grid offers (`dashboardArrange.spans.*`) rather than six. sokkel-tui
draws all of it now, the pin at a2f7425: `Arranged::configurable` with `PanelTool::Configure`,
`PanelEvent::Configure` and `PanelLayout::configure` (`Glyphs::settings`, `ArrangeWords::configure`),
`DashboardPanel::hover` putting remove on `button.destructive-hover.hover.container` (its ground on
the card) and any other tool on the tool's hover paint, `Arranged::spans` with
`DashboardPanel::size_at` and `size_row` for the size menu's rows, and `Glyphs::stretch` from
`glyphs.json`. The spec's `keyboard` list still gives Enter or Space on the grip as a pick-up while
its cells note says they do nothing in cells; sokkel-tui follows the cells note. The arranged grid's
widget palette, its end drop zone and the arranging outline remain, as the contract leaves them to a
renderer that draws them.

## (c36) The chart's other kinds in cells

parts/chart lists 28 kinds, and its `cells.pieces.plot` note reads only lines and areas ("the
kinds other than lines and areas have no cells reading yet"). sokkel-tui draws six more and
sokkel-ui's `BarGauge` by this reading (`ChartPanel` with `ChartKind`, `BarGauge`, in the
dashboard panel's frame), and asks for it, or a better one, as the chart's cells notes. Every kind
keeps the time series' pieces (c4, c14): the value labels at the plot's start, `grid-dot` across,
the axis line in `rule` and the categories under it as many as fit, steps and targets dashed
across, the legend a row of swatches and names that hide what they name, the tooltip said in the
status line.

1. **Bars up.** A category a band of the plot's columns; its bars centered in it, a fifth of the
   band left between categories, at most 28 px (`barMaxWidth`) each. Grouped series stand side by
   side, a column apart where the band has the room (so they stay apart without color). A bar
   stands in `spark-levels` up from the zero line (or the axis' foot when it starts above zero),
   eighths of a cell. Stacked series share the bar, positives up and negatives down, a boundary
   inside a cell drawn by the lower series' block over the next one's ground, as stacked time
   series do (c4).
2. **Bars along.** The categories at the start in `muted-foreground`, right-aligned, at most a
   third of the width; the category axis' line down after them (the box's `down`); a row a bar,
   grouped series a row each and a blank row between categories where there is room; stacked ones
   share a row. The bars in left blocks in eighths (`▏▎▍▌▋▊▉█`); the value figures under the plot
   at its start, middle and end, `grid-dot` down at the middle and the end, targets dashed down.
   Asked for: the eight left blocks in glyphs.json (sokkel-tui's own meanwhile, ASCII `@` whole
   cells).
3. **A bar that starts inside a cell** (below zero, a waterfall's step, a stacked segment) draws
   the cell's lower part in the panel's ground as the block's ink over the bar's color as the
   cell's ground. In sixteen colors the panel's ground is the terminal's default and has no ink of
   its own, and without color or in ASCII a cell holds one color: there such ends round to whole
   cells. Asked for: whether the contract wants this rounding said, or a renderer's own.
4. **Without color.** Stacked bars and a donut's slices would be one block: without color every
   bar's cells are whole and each series takes a shade by its order, darkest first (`█▓▒░`, ASCII
   `#+:.`), its legend swatch the same shade, so the legend stays the key. Grouped bars keep their
   column apart. Asked for: a `cells` rule that a series' fill without color is its shade.
5. **A waterfall** is bars up from where the last one ended to its running total, the total last
   under the word Total; rises in `good`, falls in `critical`, the total in the first series color
   (`colors` names others for the words Rise, Fall and Total), joined by `dashed-across` in
   `muted-foreground` at each step's end. The legend is Rise, Fall and Total. Said: `10  Change
   -18, Total 18`.
6. **A gauge.** A dial does not read in cells: in braille its arc is a few dots wide at a panel's
   size and no figure fits inside it, and the `half` dial's shape is the stat tile's meter anyway.
   So the gauge is its figure in the statistic role in its step's color (unit a column after, as
   the stat tile's), the series' name under it in `muted-foreground`, a blank row, then the stat
   tile's meter (c4): a track of `rule-heavy` filled to the figure in its tone, the meter's track
   paint past it, the steps' colors as a band of `rule` under it (the web's thin band outside the
   arc), the scale's ends under that. Rows drop in that order where the body is short: the blank,
   the name, the band, the ends. No figure is the missing glyph over an empty track.
7. **A bar gauge** (sokkel-ui `BarGauge`, no spec yet) is a row a reading: its name in
   `muted-foreground` cut at 96 px, its track in blocks of the meter's track paint (its rule in
   sixteen colors, without color and in ASCII, as the meter's), the bar in left eighths in the
   reading's step color, its figure at the end in that color. The web's `gradient` mode fades the
   bar into the track; a cell does not mix (principle 20), so both modes draw flat. Asked for: a
   `bar-gauge` part, or this as its reading.
8. **A heatmap.** A row a series (its name before it), a band of columns a category, a column
   apart where the band is three or wider (the web's 1 px card edge); the category axis under it.
   The web ramps from the card to one token, or through several: a cell cannot mix, so one token
   draws in four shades of itself (`░▒▓█`, the glyph's coverage standing for the mix), and several
   tokens one level each, a whole block in each flat color. Without color the levels are the four
   shades. `showScale` is a row under the axis: the low figure, each level twice, the high figure.
   A missing cell is the missing glyph. Said per cell: `08, Mon  12`. Asked for: the four shades
   in glyphs.json (ASCII `.:+#`), and whether a one-token scale may shade this way.
9. **A donut** is a bar of its slices, two rows where the body has the room, each slice its share
   of the width in left eighths and in its color, a boundary cell the earlier slice's block over
   the next one's color; the total over it in the statistic role with the `total` word after it;
   the legend under it with each slice's figure, wrapping. A ring in braille holds one color a
   cell, so its slices blur where they meet, and its hole cannot hold the total at a panel's size:
   the bar reads the shares at a glance and in ASCII too. A hidden slice leaves the whole. Said:
   `failed  96 (7.1%)`. A pie would draw the same bar, so it is left to the donut.
10. **A funnel** is a row a stage: its name at the start, a bar of whole blocks centered in the
   room, as wide as its share of the widest (at least 8 percent, the web's `minSize`), and its
   figure and share of the first at the end (`4,118 · 98%`). The web fades each stage from the
   first series color into the card; a cell does not mix, so every stage takes the series' color
   (or its own from `colors`). Said: `matched  2,210, 53% of first` (`chart.ofFirst`).
11. **Heights.** A kind whose pieces are rows takes the rows they need (`height`): bars along a row
   a bar, a gauge its six, a heatmap a row a series, a donut its total, bar and legend, a funnel a
   row a stage; bars up and a waterfall a plot of eight rows.
12. **Left out, and why.** Scatter, histogram, boxplot, bullet, range, fan, stream, dual, linked
   and the candlestick could read in braille or blocks, but each adds pieces of its own (a box's
   quartiles, a band's edges, a second value axis, a zoom) that want a reading of their own; they
   are for a later round, as the spec's stages say. Radar, rose, rings and sunburst are polar: at
   two by four dots a cell their spokes and rings blur and their labels have no room. Treemap and
   sankey need text inside shapes and curved flows a cell grid cannot hold at a panel's size.
   Calendar is a heatmap of days and would follow 8 once a month's layout in cells is read.
   Parallel is lines across many axes, each needing its own labels; it does not fit a panel.

Answered in sokkel-design 47b3025 (#280), point by point, in chart's `cells` (its `plot`,
`series`, `tooltip` and legend notes and `cells.note`), its `hidden` state, `glyphs.json` and
`index.json`'s `colorDepth.none` (open questions, C36): 1, 2, 6, 10 and 11 as read here, `bar-levels`
now glyphs.json's (ASCII rounding to a whole cell, a blank under half and `#` from half, not `@`);
3, said by the contract and kept in eighths further: in sixteen colors the cell a bar starts
inside is reverse video with the bar's index as its ink, so its block shows in the terminal's own
ground, and only ASCII (and without color where a cell would hold two shades) rounds; 4, the rule
asked for, in `colorDepth.none`, with one change: the first series (`█`) keeps its eighths at a
free end; 5, with sokkel-ui's numbers: a waterfall's bar at most 5 columns (the web's `min(40,
62%)`), the total in `chart-2`; 7, the bar gauge's reading in chart's `cells.note` (the name cut
at 11 columns, the figure 5 at least), no `bar-gauge` part until the chart family's stage 2; 8, a
scale of several tokens draws the first token's two mixes as `░` and `▒` and then each token a
whole block, `shades` now glyphs.json's; 9, the pie read too, as the donut's bar without the
total; 12, the reasons kept, the pie taken in. And the hidden legend entry:
`chart.base.hidden.legendItem` now has a `faded.hidden` form, and the swatch is `swatch-hollow`. sokkel-tui draws all
of it now, the pin at a2f7425: `Glyphs::bar_levels`, `shades` and `swatch_hollow` from
glyphs.json; a hidden entry's swatch hollow and its name struck (where the terminal draws struck
text), both in the faded form; the sixteen-color part-cell in reverse video (`bar_run`'s `put`
takes a reversed flag); without color the first series' eighths at a free end, by reverse video
where it starts inside a cell; `ChartKind::Pie`; the waterfall's bar and total; the heatmap's
several-token levels. Still left out: the kinds point 12 names for a later round, and the funnel's
and the gradient bar gauge's fades, which have no resolved paint.

## (c37) The composer's drop, dictation and video dialog in cells

parts/composer's record for sokkel-tui says "Not yet: dictation, the drop overlay and the video
dialog", and its `cells` note holds the mention list alone. A terminal has no drag over it, no
microphone and no video of its own, so each is read here for what a terminal can give. sokkel-tui
draws this reading (`composer`) and asks for it, or a better one, in the note:

1. **The drop is a paste of paths.** Files dragged onto a terminal arrive as a bracketed paste of
   their paths (shell-escaped, quoted, `file://` or `~/`), as message-composer's `cells` note
   already says (c21). With `onAttach`, a paste of nothing but paths to files that exist is the
   drop, wherever focus is in the composer, and is never typed; any word that is not such a path
   leaves the paste text. `accept` is read by the file's name, since a terminal hands over a path
   and no type: `.csv` by the name's end, `image/*` and `text/csv` by the type the name's end
   says (the common types). The files it takes go to `onAttach` and the rest to `onRefuse`, heard
   together; the app makes the taken ones chips. Asked for: the composer's `cells` note to say so,
   as message-composer's does.
2. **No drag over, so no overlay.** A terminal reports no drag over it, only the paste once the
   files are let go, so the `over` state (the `primary` edge and its ring) and the drop overlay
   are not drawn. The overlay's words are said in the status line instead, after attach's name
   while attach has focus (`Attach files  Drop files to attach them`), which is where a reader
   learns that a drop works at all. Asked for: whether `drop` belongs in attach's tip in a
   renderer with no drag over, or nowhere.
3. **Dictation is the app's.** The renderer has no microphone and no recognizer: the app hears,
   turns speech into text, and says where it stands (`Dictation`: idle, recording with its seconds
   and either the voice's level as the app samples it or the words heard so far, transcribing, or
   failed with its problem), and puts what was heard in at the caret, a space kept from the words
   on either side (sokkel-ui's `insertTranscript`). The composer draws it and takes its keys:
   - The microphone is a three-column button a column before Send, the ghost of attach with
     sokkel-tui's own microphone glyph (c16, 8); while it hears, the secondary button with
     `check`, Finish dictating; while it transcribes, the ghost in its `faded` paint, still a
     stop, its tip Transcribing. Attach gives way to the dictation's cancel, the ghost `x`,
     while it hears, with attach offered or not.
   - The strip stands in the tools' place, one row (its 32 px), from after attach to two columns
     before the microphone: `status-dot` in `critical` (the 8 px mark is a cell), a column, then
     the voice's level in `spark-levels`, a cell a sample, the latest at the strip's end, in
     `foreground`; or the words heard, pinned to the end and cut at their start with the ellipsis
     so the latest stay in view; or `dictation.recording` while there is neither. The time
     (`m:ss`) ends the strip in `muted-foreground`; the code face is the terminal's one face.
     Transcribing: the spinner, a column, `dictation.transcribing` in `muted-foreground`. The mark
     does not pulse: an opacity has no cell form, and a blink is not asked of the terminal.
   - A failure is rows of its own between the text and the controls: `circle-alert` (its 14 px is
     a cell), a column (6 px), the words wrapped at the box's inner width less those two columns,
     all in `failure`'s `critical-ink` at the help role. Hearing or a failure opens an inline pill,
     as the spec says.
   - Escape cancels a dictation that hears or transcribes, or clears its failure, after the
     mention list has had its Escape; Send waits while one runs. Tab reaches the microphone after
     the tools, before Send.
   Asked for: `dictation.refused` names "this site", which a terminal app has none of; a sentence
   a renderer outside a browser can say (The microphone is not allowed.), or a renderer note that
   the app words it.
4. **The video dialog: the dialog the composer's, the video the app's.** A video's picture is the
   app's (c10, principle 21), so its chip is a file's with `play` (sokkel-tui's own `►`, ASCII
   `>`, the playback buttons' glyph) before its name in the spinner's place; one still uploading
   is a file to wait for, as on the web. The web's chip and its corner remove are two buttons; here
   the chip is one stop as every file is: Enter and Space play it, Delete and Backspace remove it,
   a press on the chip plays and one on its `x` removes. Its tip is `play` with the name and the
   detail. Played, it opens parts/dialog at `lg` (80 columns; a sheet below md) titled by the
   file, its corner close named `close`, Escape closing it and Tab reaching the close; its body is
   16:9 in cells (`round(w * 9 / 32)` rows, c10, 1) on `terminal`, handed back for the app to draw
   its video in, with the player's controls, which are the app's with its picture. Asked for: a
   `play` word, which the spec gives to the media players and sokkel-design has no part for, and
   `play` in glyphs.json.
5. **Audio.** A recording's chip stays a file's: its waveform and player are the app's picture
   and sound, as the video's are. Asked for: whether an audio chip with no player of its own is the
   reading, or a `spark-levels` waveform in the chip as clip-timeline draws one.

Answered in sokkel-design 47b3025 (#280), point by point, in composer's `cells` (its note and the
pieces `attach`, `dictate`, `dictationStrip`, `failure`, `fileChip`, `videoChip` and `audioChip`),
its words and `glyphs.json` (open questions, C37): 1 and 2, as read here, `drop` said in attach's
tip. 3, as read here with one change: the level is in `primary`, the web's bars while listening,
not `foreground`, and the words heard in `muted-foreground`; `dictation.refused` stays the
catalog's, which sokkel-ui then worded for any renderer in a2f7425 (#281): "The microphone is not
allowed. Allow it to dictate.", or the app's own word, with no phrase of a renderer's. 4, as read
here: composer's words gain `player.play` (Play, keyed by the video player's `videoPlayer.play`),
and `glyphs.json` names `play` (`nf-cod-play`, `►`, ASCII `>`) and `mic` (`nf-cod-mic`,
sokkel-tui's `⌽`, ASCII `m`). 5, a recording's row is a file's, its duration (m:ss) its detail
where it has none, and no waveform: the web's is the player's scrubber, which a renderer in cells
has nothing to fill or seek with. sokkel-tui draws all of it now, the pin at a2f7425: the level in
`primary`, `Glyphs::microphone` and `Glyphs::play` read from `glyphs.json`, `DictationWords`'s
`refused` the catalog's sentence, and `Attachment::duration` said as m:ss in a recording's
detail's place. The struck microphone and the other call glyphs of c16 item 8 remain open, as the
answer leaves them.

## (c38) The camera wall's asleep wake and facts in cells

parts/camera-wall's `cells` note ends "the asleep state, its wake and the facts are not yet read
for cells", though the resolved file holds their paints (`wake` at rest, hover and focus and
`fact`, each with a flat form over `terminal`) and sokkel-ui and sokkel-egui draw both. sokkel-tui
draws them (`CameraWall::wakes`, `CameraFact`, on the `video` sheet) by the reading below, which
it asks for as the note's pieces `wake` and `fact`. The picture is the app's, as c10 (0) reads it.

1. **The asleep picture.** An asleep tile's picture (its poster, its last frame) is the app's like
   any other, handed back with the rest, and so is its dimming to 60 percent: a renderer in cells
   cannot lay an opacity over cells another draws, and mixes nothing (principle 20). The state
   chip's dot is `terminal-faint`, as offline's. Asked: that the dimming be the app's in cells, said
   in the note as the picture is.
2. **The wake.** With `onWake`, one row in the middle of the tile's picture cells (row
   `top + height / 2`, never the chips' top row or the name's foot row), centered across: a pad
   column (12 px), the moon, a column (8 px), `words.wake` cut with an ellipsis, a pad column, at
   most nine tenths of the tile across (the web's 90 percent); 6 px down is no row. On `wake`'s
   flat ground in its ink at the body role (text.sm); radius-control has no form in one row and no
   edge. Its hover (terminal/90) and rest (terminal/75) both flatten to `terminal` over `terminal`,
   so the pointer over it changes nothing drawn. Asked: whether the wake's hover wants a form a
   cell can tell from rest, or is left as it resolves.
3. **Without onWake**, the moon alone in the middle in `terminal-faint`: terminal-foreground at 60
   percent has no resolved form, and offline's video-off at 50 is already read as `terminal-faint`.
   Asked: this, or a resolved form for the lone moon.
4. **The wake's keys.** An asleep tile with `onWake` is a Tab stop whether or not the wall has
   `onFocusChange` (the web's wake is a button of its own); it is the tile's one stop, in place of
   the tile's own, which the web leaves out under a wake. Enter wakes it, the status line says its
   words (`View Fuel pier live`), and its keyboard focus is the ring beside each end in `wake`'s
   focus ring (T4), reverse video without color, the tile itself unringed. A press on the wake wakes
   it; elsewhere on an asleep tile with a wake only the enlarge button (a tile with the app's
   picture and `onFocusChange`) takes a press, and the tile takes no hover wash. Asked: whether
   that enlarge button is a stop of its own after the wake, as the web's is (sokkel-tui keeps one
   stop a tile).
5. **The moon.** glyphs.json has no moon. sokkel-tui draws its own, `☾` (U+263E, one cell, no
   emoji form), ASCII `z`. Asked: a `moon` icon with a Nerd Font form.
6. **The facts.** On the foot row after the name, a column after it (6 px): each a chip of a pad
   column (6 px), the app's icon and a column (4 px reads as one) where it gives one, the value, a
   pad column, the chips a column apart (4 px), on `fact`'s flat ground in the tile's ink at the
   help role (text.2xs; a cell's figures are tabular already). `fact` flattens to `terminal`, the
   name row's own ground, so the chips are read by their spacing. The name keeps its whole width
   (the web's `shrink-0`) and is cut only where it is wider than the row; the facts take the room
   it leaves, right-aligned at the row's end a column in (the web's `justify-end`), whole chips only,
   the last going first (the web wraps them onto a line out of sight). Asked: this as the note's
   `fact` piece.
7. **A fact's icon and label.** The icon is the app's (the web's is a node), given as a glyph in
   the reader's character set and measured, one cell wide; left out where it gives none. The label
   is no screen reader's here: the pointer over a fact says it in the status line, as the web's
   title shows it on hover. Asked: whether a fact's icon should be named from glyphs.json
   (battery, signal, clock) so a renderer in cells need not take a glyph from the app.

Answered in sokkel-design 47b3025 (#280), point by point, in camera-wall's `cells` (its pieces
`wake`, `fact`, `enlarge` and `picture`), its `keyboard` list and `glyphs.json` (open questions,
C38), with no paint changes: 1, 3, 6 and 7, this reading; the fact's icon stays the app's, since
the facts are open-ended. 2, the place and look as read, but not left as it resolves: under the
pointer the wake takes the tile's own hover flat ground (`camera-wall.base.hover.tile`), reverse
video in sixteen colors and without color, the one lift toward the ink a cell can show. 4, yes:
on a tile drawing the app's picture (in a wall with `onFocusChange`) enlarge is a Tab stop of its
own after the wake, its focus the ring beside its three columns in the button's flat ring, reverse
video without color, its words in the status line; a tile without the app's picture keeps the
wake as its one stop. 5, `moon` is in glyphs.json among the glyphs (`☾`, ASCII `z`), with no Nerd
Font form, as no codicon draws a moon. sokkel-tui draws all of it now, the pin at a2f7425:
`CameraWallState::hovered_wake` lays the tile's hover ground on the wake under the pointer,
`CameraWallState::on_enlarge` (and `focused_enlarge`) is the stop after the wake, Enter there
taking the tile large, and `Glyphs::moon` reads glyphs.json. Nothing of c38 remains.

## (c39) The kiosk in cells

patterns/kiosk (preview, sokkel-design 03578cd) has no `cells` note. sokkel-tui draws the frame
(`kiosk`, `Kiosk`) by this reading and asks for it, or a better one, as the pattern's note. The
shell's full screen (`ShellState::kiosk`) is where it stands on a wall: the whole window less the
status line, the page flush to the content's edges (`ShellApp::page_flush`), since the frame pads
itself.

**Decided (open question C39, 2026-12-07)**, written into kiosk's `cells` and `keyboard`: every
point as read here, with three details. The head wraps in the web's flex-wrap order, the clock
alone first, then the actions with it. The clock stays one row, the statistic role from md and
the page role (plain) below it, never drawn larger. PageUp, PageDown, Home and End, where the
focused stop does not take them, scroll the aside while the focus is in it beside the stage,
otherwise the frame, and the aside beside the stage while the frame fits; never sideways. sokkel-tui
follows: `Kiosk::handle` is told the piece the focus is in, and the clock's stacked role is
`TextRole::Page`.

1. **The breakpoint.** The room's 768 px is md's 90 columns, as `cells.breakpoints` reads md down
   from 91, measured on the frame's own width, not the window's: from 90 columns the aside stands
   beside the stage and the frame is padded 2 columns across (16 px); below, everything stacks
   and the padding is 1 column (12 px). Down, the padding and the room between pieces are a blank
   row at regular and none at compact, wide or not: 12 and 16 px are both one row by `cells.rules`.
   Asked for: whether the frame's breakpoint is md's columns.
2. **The head.** One row: the mark at the width the app gives it in columns (the app draws it, as
   it draws a picture), a column (12 px), the title in the page-title role cut with the ellipsis
   and taking the room left, then the actions and the clock, each a column after what stands
   before it. The actions' 4 px rounds up to a column, the gap a focus ring stands in. Where the
   mark, the actions and the clock do not fit beside each other with the title given no room (the
   web's `flex-1` title wraps nothing but the ends), they go onto a second row in the web's
   flex-wrap order, the clock alone first, then the actions with it, from the row's start a column
   apart, with no blank row before it (4 px is under 12).
3. **The clock's size.** One row, its width its text's, never cut; tabular figures are every
   cell's. A cell has one size (`cells.rules`), so text.statistic is drawn as the statistic role
   (bold) and the stacked text.page at 500 as the page role (plain), as proposal c11 reads a plain
   stat's number. Asked for: whether a wall's clock may be drawn large in a terminal (several rows of
   block figures, a glyph set of its own in glyphs.json) or stays one row, as here.
4. **Counters per row.** The figures are `Stat` tiles in as many equal columns as fit at 17
   columns (144 px) with a column (12 px) between, at most as many as there are, one column where
   the room is narrower; rows of counters a blank row apart at regular. Each row is filled to its
   ends (a short last row's tiles are wider) and its tiles are as tall as the tallest of the row
   (`Stat::rows`, the web's grid stretching them). Four stand in a row in an 80-column window,
   six from 111 columns, ten at 200.
5. **The aside's width.** 256, 320 and 384 px are 30, 38 and 46 columns, the aside 2 columns
   (16 px) after the stage and as tall as it. Beside the stage, an aside taller than the stage
   scrolls by itself as a scroll view does (the scroller in its last column); stacked, it stands
   under the stage at the rows it asks for at the room's width. A status wall of small tiles is
   one column of tiles at `md` (38 columns) and two at `lg`, as on the web.
6. **The stage's least rows.** 288 px is 17 rows by `pxPerRow`, more than an 80 by 24 terminal can
   give with a head, counters and a strip. sokkel-tui keeps 8 rows (a third of 24), the stage
   otherwise taking all the rows the rest leaves; under them the frame scrolls down. Full screen at
   120 by 30, the `10_wall` example's five counters and ticker leave the stage 14 rows; at 80 by
   24 it stacks and scrolls. Asked for: a least height in rows for the stage in the note, 8 or
   another.
7. **Scrolling.** Taller than its room the frame scrolls down as a scroll view does, the scroller
   in the room's last column, the content a column narrower; never sideways. Nobody points at a
   wall, so PageUp, PageDown, Home and End move it where the focused stop does not take them (the
   aside while the focus is in it beside the stage, and the aside beside the stage while the frame
   fits), besides the wheel. Asked for: these keys in the pattern's `keyboard`, which says only
   Tab.
8. **The rest as the pattern says.** The frame on `background` in `foreground`; the actions are
   the app's buttons, icon buttons as a rule (quiet in `muted-foreground` until hovered), their
   names said in the status line while they have focus; Tab goes through them, then whatever the
   stage, the aside and the foot hold, in the order the app names its stops. The foot is the rows
   the app asks for (an alert ticker is one), never shrinking. The label names the region; a
   terminal has no reader to say it to.

## (c40) The board in cells, and the toast as drawn

parts/board (stable, sokkel-design 18c8903 and on) has no `cells` note. sokkel-tui draws it
(`board`, `Board`) by this reading and asks for it, or a better one, as the part's note.

1. **Columns.** `columnWidth` 288 px is 34 columns, `columnGap` 12 px one; each column on its
   paint's flat ground the board's whole height. Only whole columns are drawn; the board scrolls
   across to the focused one (the first is cut where the room is narrower than a column).
2. **The head.** One row: the icon, the title in the body role (450 is not bold in a cell) cut
   first, the count a column after it as a chip on its paint's ground, `count/limit` with a limit,
   on the over wash in `warning-ink` past it; with column moves the grip at the row's end. The
   heads stay; the cards under them scroll as one, the focus kept in view. Asked for: whether each
   column should scroll on its own, as on the web.
3. **The card.** A box in its paint's edge, `radius-surface`, on `card`, a column in from the
   column's sides (the zone's 8 px), no row between cards (8 px), padded a column and, at regular,
   a blank row inside the edge (12 px). Rows: the code in `muted-foreground` with the menu's
   ellipsis at the row's end; the title in the section-title role on up to `titleLines` rows; the
   labels as chips a column apart on one row (those that do not fit are left out and said); the
   foot two columns apart: `clock` and the due date (`critical-ink` once passed, `warning-ink` on
   the day), sokkel-tui's `comment` glyph and the count, `check` and done/total (`good-ink` once
   all done), the assignee's name at the end. Selected draws the edge in `primary`, keyboard focus
   in the focus outline's color; with no color, focus reverses the top edge and selection puts the
   focus mark down the start edge. Asked for: icons for the foot in glyphs.json
   (`message-square`, `list-checks`, `calendar`), and whether the assignee is a name or initials.
4. **Empty.** The words in a dashed box (`dashed-across`, `dashed-down`) in its paint's edge and
   ink, the 24 px above and below a blank row at regular.
5. **Carrying.** No drag in a cell: Space on a card picks it up (its control and its grip are one
   stop), the arrows carry it (Up and Down in the zone, Left and Right to the next column that
   takes it), a row of `rule-heavy` in the drop line's paint where it would land, the card where
   it was drawn faded (`dragFade`); Space or Enter lets it go, Escape puts it back. A card stays in
   its lane. Not carried, the arrows move focus between cards. Asked for: whether the arrows
   moving focus belong in the part's keyboard list.
6. **Lanes.** The heads row on the background with a rule row under it, staying; each lane a head
   row (its fold button, a column, its title bold, its count in `muted-foreground`), then while
   open its cells, as tall as the tallest, on the columns' grounds; a lane's 4 px is no row.

parts/toast's `cells` note is drawn as written, with two readings asked for: the toasts' focus
(the toast's edge in the focus outline's color, as a focused card's), and the region taking no
stop of its own (F6 lands on the newest toast).

## (c41) Contract 0.41.4 and 0.41.5 in cells

sokkel-design 3a36cb9 (contract 0.41.5) marks seven parts partial for sokkel-tui. Each is drawn
here as follows; three points the cells notes do not settle are asked for.

1. **A change's direction** (stat, stat-panel, dashboard-panel's figure). `arrow-up`,
   `arrow-down`, and `arrow-right` for `flat`, as stat-panel's cells note says; without a
   direction, down for a leading `-` or U+2212, else up. stat has no cells note; it takes the same
   glyphs.
2. **A stat tile's narrow head.** stat-panel's anatomy (0.41.4) puts the change, with what it is
   against, under the title when the two do not fit one row whole; its cells note's head still
   reads one row that drops what the change is against before the title is cut. sokkel-tui draws
   the anatomy: the head takes a second row, the change at its start with what it is against cut,
   the tile a row taller (`StatPanel::height_at`). Asked for: the head's cells note to say one or
   two rows, as the anatomy now does.
3. **A panel's headline figure** (dashboard-panel `figure`; no cells words yet). After the title
   and the subtitle, a column apart: the value in the label role in the card's ink (500 is not
   bold in a cell), the unit a column after it in `muted-foreground` (2 px), the change with its
   arrow a column after that in `good-ink`, `critical-ink` or `muted-foreground`, then what it is
   against in `muted-foreground`, cut with the ellipsis (6 px between pieces rounds to a column).
   Where the title, the subtitle and the whole figure do not fit before the actions and the tools,
   the figure takes a row of its own under the title, from the head's start, the stale mark after
   it; the tools stay on the title's row. With an arranged grid's tools in a narrow head, the rows
   are the title's, the figure's, then the tools' (the web's flex-wrap order); the rule under all.
   Asked for: these words in the head's cells note.
4. **The departure board's tone, statusWord, fit and more.** A tone draws the time, the status
   word, the mark's ground and the note in `warning-ink` or `critical-ink` (the board's `critical`
   paints); the mark is `info` for warning and `triangle-alert` for critical (a replacement bus
   keeps `replacement-bus`); an on-time departure with a tone has the mark and its note. The
   critical mark's pulse is held still, as principle 21 has a terminal's motion. With `fit` the
   board's box fills the rows it is given, draws only the departures that fit whole, then a rule
   and one row in `muted-foreground`, padded a column, in the stops' role: `and N more`, counting
   those left out and `more`. A `more` above 0 says that row without `fit` too, as sokkel-ui's
   board does. Asked for: the more row in the board's cells note.
5. **The alert ticker where motion is reduced.** A terminal has no `prefers-reduced-motion`; the
   app says it (`AlertTicker::reduced_motion`, its setting or the reader's). It still moves on
   every interval, the next alert drawn whole at once, with no column-by-column step.
6. **The status wall's fill and columns.** Without `fill` a short row keeps its empty places, as
   the web's `auto-fill` does (sokkel-tui shared the row before, which was drift of its own);
   with `fill` the tiles given share it. `columns` caps a row at that many, each then at least its
   share of the row less the column gaps, fewer where the tile's size does not fit.
7. **The kiosk's scale.** `room` sizes the page's root type to the screen. A cell's size is the
   terminal's own: kiosk's clock note already says the reader's terminal sets the text's size and a
   wall's terminal takes a larger font for its distance. sokkel-tui takes `scale` (`KioskScale`)
   and draws `Room` as `Page`, every piece in the same cells. Asked for: the pattern's cells note
   to say so, that `scale` is the terminal's font in cells.

Item 7 answered in sokkel-design 310d0b0 (#476), decision 14: accepted. The kiosk's `cells` note had
said since this proposal that `scale` is the terminal's font; `options.scale` now says it too, and
the stale drift entry "scale" is removed. `KioskScale::Room` is drawn as `Page`, as here.

## (c42) Button's href in cells

sokkel-design 751dd45 gives the button `href`: a link drawn as a button, a real anchor that Enter
follows and Space does not, that a middle click opens in a new tab and a screen reader names a
link; with `reason` or `busy` the shut button. sokkel-tui draws it as follows.

1. **Drawn as the button.** Cell for cell what the button without `href` draws, in every variant
   and state; with `reason` or `busy` the shut button, kept in the tab order and never followed.
2. **Followed, not opened.** A terminal has no anchor. Enter alone presses it (`Button::presses`)
   and `Button::follows` gives the app the address to go to, as the chip's link (`Follow`), the API
   link (`Open`) and the markdown view's links (`Link`) report theirs; the app decides where it
   goes, so sokkel-ui's `target` and `rel` have no counterpart. OSC 8 (a terminal's own hyperlink)
   is not drawn: ratatui's cells do not carry it, and the terminal would then open the address
   itself, past the app.
3. **Named in the status line.** No screen reader names a link in a terminal. While the link has
   focus and can be followed, its tip (`Button::tip`, for the status line, principle 23) says the
   address, after an icon button's label; a reason says the reason, as on any shut button; busy
   says nothing. Asked for: whether the cells note should say what the status line says for a
   link, as the chip's says `opens in a new tab`.
4. **No middle click.** The parts read the main button alone (a terminal's other buttons are
   often the terminal's own: paste, its menu), and a terminal app has no tab to open. Asked for: a
   cells note on `href` saying the middle click and the new tab are not a terminal's.

## (c43) Segmented and the number field in cells

parts/segmented and parts/number-field (preview, sokkel-design 38132e8) have no `cells` note.
sokkel-tui draws them (`segmented`, `Segmented`; `number_field`, `NumberField`) by this reading and
asks for it, or a better one, as each part's note.

1. **Segmented, the row.** One row a line at `sm` and `md` alike. A cell at each end of the frame
   and one between two options: `track` draws `edge-start` and `edge-end` in the frame's edge on
   its ground, the cells between blank on it; `outline` the ends and the box's `down` between
   options in `border-strong` on no ground; `solid` the ends in `border`, the cells between blank;
   `tint` no ends, a blank column between options (its 2 px). An option is its face with a column
   each side (10 and 12 px, and an icon alone's 6 px): the dot (`status-dot` in the option's own
   color, data drawn as given), the icon, the label and the count a column apart (6 px). Labelled
   options are as wide as the widest labelled face; an icon alone as wide as its icon.
2. **Segmented, the states.** The chosen option on its variant's chosen ground and ink, in
   reverse video without color; 450 is not bold in a cell, so the ground alone marks it. Hover on
   its ground; an off option in its `faint` ink; disabled draws the frame in its faded paint and
   every option in the text field's disabled ink, the chosen one keeping its chosen ground (the
   option paints have no faded form). Asked for: a `faded.disabled` form for each variant's
   `chosen` container.
3. **Segmented, focus.** `focus-ring-start` and `focus-ring-end` in `ring` in the cells either side
   of the focused option, over the frame's end or the cell it shares with a neighbor, as a button
   group's divider takes it; without color the option in reverse video.
4. **Segmented, the hint.** No floating tooltip: the status line says the group's label, the
   focused option's label and its hint (principle 23), which also names an icon-only option.
5. **Segmented, wrapping and md's phone grid.** Where the width given is narrower than the
   options they wrap onto the fewest rows that hold them, each row an even share of them and
   stretched to the width (each row its own frame). `fill` stretches one row the same way, an icon
   alone keeping its width. md's two-wide grid below breakpoint-md is not drawn: a part in a
   terminal does not know the window's width. Asked for: whether the wrap alone is the cells form.
6. **Number field, the control.** The text field's frame and one-row control at `xs`, `sm` and
   `md` alike. The prefix and a column, the number, then the suffix a column before the stepper,
   both in `muted-foreground`. The stepper is the minus and the plus at the control's end, a column
   each with a column before it, as the time field's frame buttons stand; shut at the bound it
   reaches (drawn in the stepper's faded ink, no press). Never a stop; its words are the status
   line's while the pointer is on a button. glyphs.json has no minus: sokkel-tui's own (`−`, ASCII
   `-`). Asked for: a `minus` icon.
7. **Number field, scrub.** The label is the handle, underlined while it scrubs (the cell's
   underline; the web's cursor has no cell form). A press on it and a drag sideways moves the
   number a step a column (a pixel is less than a column); the drag starts once the pointer leaves
   the column it pressed, so a press and a release in place focuses the input. A terminal's pointer
   carries no Shift, so the tenth of a step is not reached by a drag. Asked for: a step a column as
   the cells reading of a step a pixel, and the underline for the handle.
8. **Number field, the issue's action.** The mark's popover is the text field's; its action
   (`Use {bound}`) is Enter on the mark while the popover is open, Space opening and closing it.
   Asked for: a cells word on how an issue's action is pressed from the keyboard (the time and date
   fields' `Use {bound}` have none yet in sokkel-tui).
9. **Number field, mono.** A terminal has one face: `mono` draws as the rest do.

## (c44) The slider and vector fields in cells

parts/slider-field and parts/vector-field (preview, sokkel-design 38132e8) have no `cells` note.
sokkel-tui draws them (`slider_field`, `SliderField`; `vector_field`, `VectorField`) by this reading
and asks for it, or a better one, as each part's note.

1. **Slider, stacked and inline.** Stacked: the name in the label role with the value at the row's
   end, the slider's row under it (its 8 px is no row), the help under that. Inline, one row: the
   slider, a column, and the value right aligned in 8 columns (64 px), or with `editable` the box,
   11 columns at md (96 px) and 8 at sm and xs (64 px); the slider at least 10 columns (80 px).
2. **Slider, the track and the thumb.** A column at each end for the thumb's focus ring; between
   them `rule-heavy` in `primary` up to the thumb and `rule` after it in the slider's ground drawn
   as an ink, the thumb a `status-dot` in `ring` at the value's column, the first column `min` and
   the last `max`. Focus is `focus-ring-start` and `focus-ring-end` in `ring` either side of the
   thumb, reverse video without color. Disabled draws all three in `faint`. Asked for: a `thumb`
   glyph, or the status dot named as the thumb, and whether the filled track is `rule-heavy`.
3. **Slider, the box.** A bare number field with the unit as its suffix; Tab goes from the thumb
   to the box, a number past a bound taken as the bound.
4. **Vector, the row.** The axes share the width, a column apart (4 px), each a tag of three
   columns (16 px rounds to two, and one letter centers only in an odd width) on its axis's ground,
   then a bare number field with no start edge (the web squares it against the tag). Asked for:
   three columns as the tag's cells width.
5. **Vector, wrapping.** Below 10 columns an axis (the tag and a six-figure number), the axes wrap
   as the phone's do: two side by side, three stacked, four two by two. Asked for: 10 columns as the
   wrap point, since a terminal part does not know the breakpoint.
6. **Vector, scrub.** The tag is the axis's handle, a step a column as the number field's scrub
   (c43, 7); read only and disabled it does not scrub. An emptied axis keeps its number and is
   written again once left.

## (c45) The reference field, the property row and the component section in cells

parts/reference-field, parts/property-row and parts/component-section (preview, sokkel-design
38132e8) have no `cells` note. sokkel-tui draws them (`ReferenceField`, `PropertyGroup` and
`PropertyRow`, `ComponentSection`) by this reading and asks for it, or a better one, as each part's
note.

1. **Reference, the field.** The text field's one-row control: the thing's icon and a column, its
   name cut with the ellipsis (`None` in `muted-foreground`), then Clear (`x`) while set and the
   pick (`crosshair`) at the end, a column each with a column before it, as the time field's frame
   buttons stand. The field is no stop; Clear and the pick are, their words in the status line.
2. **Reference, the list.** A box under the field, in the select's list paints: the search on its
   first row (`search` and what is typed), a rule row, then up to 8 things a row with `check` at the
   chosen one's end and `focus-mark` in `ring` at the highlighted one's start. Typing narrows by
   every word typed; Up, Down, Enter, Escape. Asked for: whether the list is the select's or the
   command palette's, and its rows.
3. **Reference, a drop.** A terminal has no drag between parts; the app says what is carried over
   the field, which draws the drop-over paint with `dashed-down` at both ends and `Drop to set
   {item}` in place of the name. Asked for: `dashed-down` as the cells form of the dashed edge.
   `loadOptions` (things found as typed) is not drawn yet.
4. **Property row.** No row between rows (4 px). The label column is `labelWidth` steps in columns
   (24 is 11), a column (8 px) before the control; the label in the help role and
   `muted-foreground`, cut with the ellipsis. The finger-tall phone row is not drawn. Scrub
   underlines the label and inks it `foreground` under the pointer; a dotted underline at 60
   percent has no cell form. The hint is the status line's. Asked for: the label column's rounding
   (11 columns, not 12) and the plain underline.
5. **Component section, the header.** One row on its ground, a column in at each side: the
   chevron (`chevron-right` folded, `chevron-down` open), the box (`checkbox-on` in `primary`,
   `checkbox-off` in `muted-foreground`), the icon, the title in the body role (500 is not bold in a
   cell), and the more menu as an xs ghost icon button (`ellipsis`) at the end. Focus on the chevron
   or the box is the ring glyphs either side. A press anywhere else on the header folds it.
6. **Component section, the body and off.** The rows under the header a column in at each side,
   no row over, under or between them; a `rule` row in the section's rule under the body, or under
   the header while folded. Off: the title in its off ink and the body's inks in `faint`, a cell
   having no opacity. Asked for: `faint` as the off body's cells form.

## (c46) A switch, and bare fields, in cells

The schema form (parts/schema-form, preview) draws a boolean as a switch: sokkel-ui's `Switch`
(`ui/switch`) and `SwitchField`. The contract has no part for either yet, only the lengths
`spacing-switch-width` and `spacing-switch-height` (and `-sm`), and no paints. sokkel-tui draws
them (`switch`, `Switch`, `SwitchField`) by this reading and asks for a part, or two, with a
`cells` note saying it, or a better one.

1. **The track.** `spacing-switch-width` in columns: 4 (32 px), 3 at `sm` (24 px). One row, every
   cell on `primary` while on and `input` while off. The dark scheme's `input` at 80 percent is a
   mix a cell cannot draw: the token is drawn whole. Asked for: switch paints (track on and off,
   thumb on and off, each with a `faded.disabled` form), so the renderer does not pick tokens.
2. **The thumb.** `status-dot` in the thumb's ink (`background` in light; `primary-foreground` on,
   `foreground` off in dark) on the track's ground, in its first column while off and its last
   while on. The web's thumb is half the track, but a thumb drawn as a ground of its own loses its
   edge where it meets the page in its own color (light's white thumb at the track's end): the dot
   keeps the whole track drawn. Asked for: the status dot named as the switch's thumb, or a
   `thumb` glyph (as c44 asks for the slider).
3. **Without color.** The dot at its place and `rule` in the other cells, the track in reverse
   video while on. Focus is `focus-ring-start` and `focus-ring-end` in `ring` beside it, without
   color too, since reverse video is the on track's. Asked for: whether the ring glyphs stand in
   for reverse video here.
4. **Shut.** The track on `muted` and the dot in `faint`, its place still saying on or off.
   Where `muted` falls to the page's ground (sixteen colors) the track is drawn as without color,
   the dot and `rule`, in `faint`. Asked for: that form, or a sixteen-color role for `muted`.
5. **Keys.** Enter or Space turns it, as a button is pressed; a press on it too.
6. **The switch field.** One row: the label in the body role, a note after it a column on in
   `faint` (`default`), the switch at the row's end; a press anywhere on the row turns it. What it
   does (`explain`) is said in the status line while it has focus, in place of the help mark's
   tooltip; a `reason` shuts it and is said on a row under the label in `muted-foreground`. A
   schema form's issue on it is the issue mark two columns from the end, the switch a column
   before it.
7. **Bare fields.** A property row draws its own label, so the schema form's inline rows need a
   text field and a color field without their frame, as the number field's `bare` is
   (`TextField::bare`, `ColorField::bare`): the control's one row alone, its issue mark at its
   end, its label naming it in the status line. Asked for: `bare` on parts/text-field and
   parts/color-field.

## (c47) The schema form in cells

parts/schema-form (preview, sokkel-design 38132e8) has no `cells` note. sokkel-tui draws it
(`schema_form`, `SchemaForm`) by this reading and asks for it, or a better one, as the part's note.

1. **The grid.** Fields a blank row apart at regular (16 px), none at compact. From 64 columns
   (512 px) two columns 3 apart (20 px): short fields (numbers, choices, switches, dates, short
   text, the widgets) take one each, row by row in the schema's order, the rest span both and
   start a row. Each field is its part's frame: the label row (a star or `required`, the key
   beside a title that does not say it in the hint's ink), the control, the description as help
   under it, then with `fallbacks` `Default is {value}`. A boolean is a switch field (c46).
2. **A nested object in the grid.** A box in the section's `border` edge, the surface's corners,
   its title as the legend in its top edge two columns in with a blank either side, the
   description under the edge, the fields two columns in (12 px), a blank row inside the top and
   the bottom at regular. Asked for: the legend's place in cells.
3. **Inline.** Property rows (parts/property-row, c45) with no row between (8 px), each control at
   `sm` and drawn bare: a text field's control, a number field scrubbed by its row's label, a
   select's trigger, a bare switch at `md`, the widgets. A nested object is a component section
   (c45), open at the start. Long text and JSON keep their block (label row and text area) across
   the row.
4. **Issues and marks.** Said once a field is left with a value, or every one once the form is
   submitted (a missing required field then too). The control's edge in its tone, and the mark at
   its end as its part draws it; a control with no mark of its own (a select, a bare number, a
   switch, the vector, slider and reference widgets) keeps two columns at its end for it, its
   words in the status line while it has focus (the mark is not a stop there yet). A bound passed
   carries `Use {fix}`, pressed by Enter on a number field's open mark. Asked for: whether the
   mark of a control without one should be a stop of its own in cells.
5. **The marks' strip.** The form's last column, a column before it kept clear: each issue shown
   is its tone's mark at the strip's row that stands for its field's place in the whole form, as a
   scroller's marks do; a press on one goes to its field. Asked for: the strip's place in cells.
6. **Fold.** One ghost `sm` button, `{count} more fields` with `chevron-down` at its end, then
   `Fewer fields` with `chevron-up`, after the fields shown, the folded fields after it.
7. **Scrolling.** Taller than its room, the form scrolls by the wheel and keeps the focused field
   in view; a field the top edge cuts is left out until scrolled in (a cell cannot be half drawn).
8. **What a terminal leaves to the app.** The checker is the renderer's own: `pattern` needs a
   regular expression engine sokkel-tui does not carry yet. Asked for: whether the cells note
   should name the keywords a renderer must check, and the formats.

## (c48) The tree in cells

parts/tree (preview, sokkel-design 38132e8) has no `cells` note. sokkel-tui draws it (`tree`,
`Tree`) by this reading and asks for it, or a better one, as the part's note. It is the tree
select's popup rows (that part's `cells` note) as a part of their own, with what the tree adds.

1. **The row.** One row whatever its 32 px, as every row is. The first column is indentStart's
   4 px and holds `focus-mark` in `ring` on the row with keyboard focus (the cell rule for a row of
   a list; the inset ring needs two rows). A column at the end (8 px). Two columns of indent a
   level (16 px); the toggle two columns (`chevron-right` closed, `chevron-down` open, blank on a
   leaf); the icon and a column (the 6 px gap); the checkbox and a column in multiple choice with
   toggle; the label; the shut row's reason (at most half the room left) and the meta at the end,
   a column apart. Hover and the chosen wash ground the whole row; the chosen row in reverse
   video without color, 450 not being bold in a cell. Asked for: the row's pieces in columns, and
   whether the focus mark is the tree's form of the rowFocus ring.
2. **The cut.** At the end with the ellipsis, or with `cut` middle before the tail as
   `labelTail` finds it, keeping at least four characters of the head (else the end cut). The whole
   label, the trail, the reason and the meta are the status line's while the row has focus
   (principle 23): no floating tooltip. Asked for: the four characters as the cells head minimum.
3. **The match.** On the match's flat wash; in sixteen colors and without color underlined too,
   since the wash can fall to the row's own ground there. Asked for: the underline as the match's
   form wherever its wash does not show.
4. **Row toggles and actions.** Each an xs quiet square button, three columns (a column, the
   glyph, a column), the focus ring in its two side columns. Every toggle keeps its room so the
   meta lines up; a set one always shows, an unset one on hover or focus. The actions button
   (`ellipsis`) stands in the last three columns while the row has hover, focus or its menu open,
   over the row's words (the web's fade), the toggles stepping four columns left (24 px). Tab from
   the focused row reaches the toggles, then the actions button, then leaves: a terminal has no
   context-menu key, and the right button is the terminal's own (c42, 4), so the menu has no
   other keyboard way. Asked for: the actions button as a tab stop in cells, and the right-click's
   menu marked as not a terminal's.
5. **Rename.** The label's room (up to the meta) becomes the text field's one-row control on the
   renameField ground, `edge-start` and `edge-end` in its edge (`primary`, `critical` once
   refused). The refusal is a box (radius-sm corners) under the row in the refusal's paints, from
   the row's indent to the tree's end, over the rows below, or above the row where there is no
   room under. A terminal's pointer reports no time, so a double-click is not read: F2 and the
   menu's Rename open it. Asked for: the field and the refusal's box in cells, and F2 alone where
   no double-click is reported.
6. **Moves from the keyboard.** `,` and `.` move the row a place in its level, the cell rule for
   Alt with an arrow. Alt with Right and Left (into the branch above, out beside the parent) has
   no cell form yet: sokkel-tui takes `>` and `<`, the shifted `.` and `,` on an American keyboard
   and the key beside Z on a Norwegian one, typed without Alt and without brackets. `moved` is said
   once in the status line (the live region's place). Asked for: `>` and `<` (or another pair) as
   the cells keys for into and out, added to the rule.
7. **Status rows and the note.** The loading row (the spinner in the toggle's place, then
   `loading`), the failed row (`failed` in the failed ink, `rotate-cw` and `retry` at the end, a row
   the arrows reach and Enter retries, as the retry button is focusable on the web), the empty row
   at the first child's label. The note in place of the rows: `searching` after the spinner, the
   failed search with the retry, or `empty` centered with a blank row above and under at regular,
   as the tree select's note. Asked for: the failed row as a stop of its own.
8. **The pointer.** A press on the toggle opens or closes, on the checkbox adds or takes away (as
   Cmd does), on the row chooses. A terminal's pointer carries no Shift or Cmd, so a run and one
   more are Shift with the arrows and Space. Drag moves (the drop line and the drop ring) are not
   drawn yet: a row is one cell tall, so the line along its top or bottom edge and the quarters
   that tell before from inside need a cell form first. Asked for: the drop line as a row's
   underline (or overline) in `primary`, and the drop ring as the box round the branch's row.
9. **Windowing.** Only the rows in view are drawn, as a terminal always does; `virtualFrom` and
   `overscan` have no cells meaning.

## (c49) Pane tabs in cells

parts/pane-tabs (preview, sokkel-design 38132e8) has no `cells` note. sokkel-tui draws it
(`pane_tabs`, `PaneTabs`) by this reading and asks for it, or a better one, as the part's note.

1. **The strip.** Two rows at `xs`, `sm` and `md` alike (28 to 36 px is one row): the tabs' row,
   then a row of `rule` in the strip's rule color. No ground of its own. A column in at each end
   (4 px). The panel is the rows under the rule.
2. **A tab.** A column of padding at each end (6 to 10 px), the label in upper case in the help
   role (450 is not bold in a cell; the wide tracking has no cell form), then a column and the
   count, tabs a column apart (2 px). Rest `muted-foreground`, hover and shown `foreground`,
   disabled `faint`. The count is drawn in the tab's own ink: 70 percent of it has no cell form.
   Asked for: a count paint per state (as segmented's `count`), or the tab's ink as its cells form.
3. **The line.** In the rule's row under the shown tab, `rule-heavy` in the line's primary, a
   column in from each side (6 px), so it spans the tab's words; in ASCII `=` beside the rule's
   `-`, so it reads without color. Asked for: `rule-heavy` as the line's glyph.
4. **Close.** A closable tab keeps three columns at its end (24 px): a column, `x` in the close
   ink, its end column; the hover ground under the `x`. Out of the tab order; Delete or Backspace
   on the tab closes it. The middle click is not read: the parts read the main button alone (as
   c42, 4 says). Asked for: a cells word that a terminal closes by the button and the keys only.
5. **Focus.** The ring is inset (`inset all`), so `focus-ring-start` and `focus-ring-end` stand in
   the tab's own end columns, its padding; without color the tab in reverse video.
6. **As icons.** Where the labels do not fit and every tab has an icon, each tab is its icon (and
   its count), its label said in the status line on focus or under the pointer, with a disabled
   tab's hint after it; otherwise the labels scroll sideways to the focused tab, else the shown
   one, with no scroll bar.
7. **The end.** A column apart: the shown tab's actions, add (`plus`) and more (`ellipsis`) as
   ghost icon buttons (`xs` at `xs` and `sm`, `sm` at `md`, three columns either way), then the
   columns the app keeps for its own controls. The menus are parts/dropdown-menu, at least 23
   columns (192 px), down from a side pane and up from a bottom one, at the strip's start on a
   left pane and its end otherwise. Asked for: the menu's least width, which the spec does not
   give.
8. **Tooltips.** No floating box: a disabled tab's hint, an icon tab's label and the close
   button's words (`Close {label}`, with Delete) are the status line's (principle 23).

## (c50) The swatch picker in cells

parts/swatch-picker (preview, sokkel-design 38132e8) has no `cells` note. sokkel-tui draws it
(`swatch_picker`, `SwatchPicker`) by this reading and asks for it, or a better one, as the part's
note.

1. **The grid.** As many tiles to a row as fit at the size's least width (`sm` 64, `md` 88, `lg`
   128 px: 8, 10 and 15 columns), a column apart (6 px), the row's rest shared evenly with the
   first tiles a column wider where it does not divide; a row with fewer pictures keeps its empty
   places (`auto-fill`). Rows of tiles with no blank row between them (6 px).
2. **A tile.** A column of padding at each side and no padding row (4 px); the picture's ring, the
   picture inside it, then the name on the next row (4 px is no row), cut with the ellipsis, in
   the help role, `muted-foreground`, chosen `foreground` (500 is not bold in a cell).
3. **The ring.** A box round the picture in the box glyphs (`radius-mini` is above 0: rounded
   corners) in the image's rest ring (`foreground/15`, its flat form); chosen, the heavy box in
   `primary`, for its 2 px. In ASCII the heavy box is the plain one, so without color the chosen
   name is bold: nothing else marks it there. Asked for: the heavy box as the chosen ring, and the
   bold name as its no-color form.
4. **The picture.** A picture has no cell form (the cells rule on pictures): the picker leaves the
   inside of the ring to the app, handing it the cells, 4 by 3 by the cell's shape (`round(w * 3 /
   8)` rows at `w` columns), `terminal`'s ground until the app draws it. An image's address is not
   drawn: a renderer without a graphics protocol has nothing to draw it with. Asked for: the
   picture's cells handed to the app as the video parts' are.
5. **States.** Hover lays the tile's hover paint's flat ground under its cells, the picture's
   aside. Keyboard focus is `focus-ring-start` and `focus-ring-end` in `ring` in the column beside
   each side of the tile, on each of its rows (the gap holds them, as the panel strip's two-row
   tabs take it); without color the name in reverse video. Disabled: a cell has no opacity, so
   the names and the rings are `faint`, and no key or press acts.
6. **The keys and the words.** Right and Down choose the next picture, Left and Up the one before,
   wrapping; Space chooses the focused one while none is chosen. The status line says the group's
   label and the focused picture's (`Sky: Larkspur dusk`), as a screen reader would.

## (c51) The transform tools and the transform space in cells

parts/transform-tools and parts/transform-space (preview, sokkel-design 38132e8) have no `cells`
note. sokkel-tui draws them in an add-on crate of their own, `sokkel-tui-scene` (`TransformTools`,
`TransformSpace`), as sokkel-ui's scene package and sokkel-egui's `sokkel-egui-scene` hold them,
by this reading, and asks for it, or a better one, as each part's note.

1. **A tool.** Three columns on one row at `sm` and `md` alike: a column of padding each side
   (10 px) and the icon, at least square. Rest has no ground of its own (it stands on the bar's
   `popover`); hover on its flat hover ground; pressed on its flat `primary/15` with
   `primary-ink`, and bold without color, the icon being all a cell can mark. Asked for: the bold
   as the pressed tool's no-color form.
2. **The bar.** Down by default, a tool a row with no row between them (2 px); across, a column
   between tools (2 px). The viewport overlay it stands in is the app's (its popover box).
3. **Focus.** The ring has an offset, so `focus-ring-start` and `focus-ring-end` in `ring` stand in
   the cell beside each end of the tool, outside it (the overlay's padding holds them down the
   bar, the gap across it); without color the tool in reverse video. Tab enters at the pressed
   tool; the arrows move focus with wrapping; Enter and Space pick.
4. **The icons.** glyphs.json has none of the five tools' icons (Lucide's `mouse-pointer-2`,
   `move`, `rotate-3d`, `scaling`, `square-dashed`) nor the space's (`globe`, `box`). sokkel-tui
   draws its own, each one column: `↖` `^`, `✥` `+`, `⟳` `@`, `⤡` `/`, `⬚` `#`, and `⊕` `o`, `⬡`
   `#` (Unicode, ASCII). Asked for: the seven icons in glyphs.json, with their Nerd Font, Unicode
   and ASCII forms.
5. **The tooltips.** No floating box: the status line says a tool's word and its key (`Scale`,
   `R`; rect has none) and the space's label and word (`Space: World`), as a tooltip with a key
   cap would (principle 23).
6. **The keys of a viewport.** A terminal app draws no scene canvas, so the bar holds no canvas's
   tool: the app keeps it and gives it as the value. Q, W, E and R are matched by the character
   typed, in either case (`SceneTool::of_key`), for an app whose viewport takes them. Asked for: a
   cells word that a renderer without a scene canvas holds the tool in the app.
7. **The space's button.** One row at `sm` and `md`: a column of padding each side, the icon, a
   column (4 px), the word in the help role at `sm` and the body role at `md` (500 is not bold in a
   cell); pressed (local) on its flat `muted`, bold without color; focus as a tool's.

## (c52) The asset grid in cells

parts/asset-grid (preview, sokkel-design 1c4d96d) has no `cells` note. sokkel-tui draws it
(`asset_grid`, `AssetGrid`, `AssetTile`) by this reading and asks for it, or a better one, as the
part's note.

1. **The bar.** One row over the assets while it has something: the app's toolbar at its start (the
   columns are handed to the app), the view switch at its end, a column in, as parts/segmented's
   two icons alone (`layout-grid` and `list`), their words in the status line on focus. 6 px over
   the assets is no row. Asked for: `list` in glyphs.json (sokkel-tui draws `☰`, ASCII `=`).
2. **The grid.** A column in from each side, which holds the ring of the tiles at the ends. As many
   tiles to a row as fit at `tileSize` (88 px: 10 columns), a column apart (6 px), the row's rest
   shared evenly, the first tiles a column wider where it does not divide. Rows of tiles with no
   blank row between them (6 px). Taller than its room it scrolls, the scroller in its last
   column; never sideways.
3. **A tile.** A column of padding at each side and no padding row (4 px): the thumb, then the name
   on the next row (4 px is no row), cut with the ellipsis, in the help role. Its paint's flat
   ground (none at rest, hover, the selected wash) and ink (`foreground`, selected `primary-ink`).
   Every tile in a row is as tall as the widest's, so the names stand level.
4. **The edge while chosen.** `edge-start` and `edge-end` in the selected edge's flat color
   (`primary/50`) in the tile's padding columns, on every row: in ASCII `[` and `]` down both
   sides, so a chosen tile reads without color. Asked for: the one-row edge's glyphs, repeated
   down a tile, as the chosen edge.
5. **The thumb.** Square by the cell's shape (`round(w / 2)` rows at `w` columns), on `muted`; its
   1 px `border` edge has no cell of its own (the muted ground marks the thumb). A picture has no
   cell form (the cells rule on pictures): the grid hands the thumb's cells to the app for an
   asset with a thumbnail, as the swatch picker does (c50, 4). Without one the kind's icon stands
   in the thumb's middle in its kind's ink (sokkel-ui's FileTypeIcon tones). Asked for: the
   kinds' icons in glyphs.json (`folder`, `file-image`, `file-spreadsheet`, `file-braces`,
   `file-text`, `file-code`, `file-archive`, `blend`, `file-music`, `file-terminal`, `boxes`,
   `package`, `cloud-sun`, `file`); sokkel-tui draws its own, one column each: `▭` `D`, `◩` `I`,
   `▦` `T`, `{` `{`, `≣` `=`, `‹` `<`, `¶` `P`, `▥` `Z`, `◐` `M`, `♪` `~`, `›` `>`, `◈` `S`, `◇`
   `#`, `☼` `*`, `▯` `-` (Unicode, ASCII).
6. **Focus.** `focus-ring-start` and `focus-ring-end` in `ring` in the column beside each side of
   the current tile, on each of its rows (the gap holds them); without color its name in reverse
   video. The status line says the label, the name and the kind (`Harbor: beam.lua, Script`).
7. **The list.** parts/table's list variant: a head row (Name, Kind) in the column head role, then
   a row an asset, a pad in (2 columns, 1 at compact): its box (`checkbox-on`, `checkbox-off`, on
   in `primary`), a column, the kind's icon, a column, the name in the body role, and the kind's
   word in `muted-foreground` in a column as wide as the widest. A chosen row on the selected
   wash, its name in `primary-ink` (bold without color); the current row's ring in its end
   columns.
8. **The keys and the pointer.** The spec's list, Mod as Ctrl (Ctrl+A chooses every tile). A
   terminal's pointer reports neither a double click nor a modifier with a press (c48 says the
   same of the tree): a press chooses a tile alone; in the list a press on a row opens it and a
   press on its box adds it or takes it away; Enter opens, Space adds or takes away, Shift with
   the arrows, Home or End chooses the run. The grid is one stop after the switch's.
9. **Not drawn yet.** `draggable`: the grip and an asset carried out to a target. A terminal could
   carry it from the keyboard as the tree's moves and the board's cards are; asked for: whether
   the grip's keys (sokkel-egui's Space or Enter, the arrows between targets) join the spec's
   list.

## (c53) The dock layout in cells

parts/dock-layout (preview, sokkel-design 1c4d96d) has no `cells` note. sokkel-tui draws it
(`dock_layout`, `DockLayout`, the layout as data in `DockValue` with `DockValue::reduce`) by this
reading and asks for it, or a better one, as the part's note.

1. **The panes.** A side pane is its size in columns (280 and 300 px: 33 and 36), the bottom pane its
   size in rows (200 px: 12), on `sidebar`. Its last column (the bottom's first row) is the 1 px
   rule toward the documents in the pane's `rule` (`│`, `─`), and that cell line is also its
   resize edge: a cell cannot hold a rule and a handle beside it. Inside, parts/pane-tabs at `sm`
   (two rows, c49), its end three columns for the fold button, then the shown panel's rows, the
   app's. A side pane is held to half the workspace less 10 columns (80 px), the bottom pane to
   its height less 10 rows (160 px); a pane too short for its strip draws its ground alone.
2. **The edge.** Focused, hovered or dragged: `scroll-thumb` in `primary` down a side's edge,
   `rule-heavy` across the bottom's, as the rail's edge is drawn; without color the focus ring's
   glyph. The arrows step 16 px (2 columns; a row, 17 px, at the bottom, since 16 px is less than a
   row), Home and End go to the least and the most, Enter back to the side's default; a drag on it
   resizes by whole cells. Asked for: the bottom's step as a row in cells.
3. **The fold, open and restore buttons.** parts/button's ghost `xs` icon buttons, three columns.
   glyphs.json has `panel-left-close` and `panel-left-open` (`«`, `»`) but none of
   `panel-right-*` or `panel-bottom-*`: sokkel-tui folds a left pane by `«`, a right one by `»`
   and the bottom by `chevron-down`, and opens their strips by the other way's glyph and
   `chevron-up`; restore is `minimize-2`, pressed. Asked for: the four panel icons, or the
   direction glyphs as their cells form.
4. **A folded pane.** A strip at its edge on `sidebar` with the pane's rule: at a side three columns
   and the rule (4 px of inset is no cell), the open button at its top, then a button a row for
   each panel (2 px apart is no row): its icon, or its title in upper case down the column (a
   letter a row; a cell has no rotated text); at the bottom a row under the rule, the buttons
   across a column apart, a title in upper case across. The small capitals' size and tracking have
   no cell form.
5. **Carrying a tab.** Space or Enter on the shown tab picks it up; the arrows go to the nearest
   place that way (a tab, a pane's end, a strip or a drop edge, by the cells' centers), Space or
   Enter lets it go, Escape puts it back. The carried tab is drawn in `faint` (half opacity has no
   cell form); the insert line is `focus-mark` in the insert's `primary` in the cell before the
   tab it lands in front of (2 px is a column at most); a pane, a strip or a drop edge it would
   join takes the dropOver paint's flat ground with `focus-ring-start` and `focus-ring-end` in
   `ring` in its first and last columns (the 2 px inset ring). A pane's end is the strip's room
   after its last tab, for the arrows; its ring goes round the whole pane. The copy that follows
   the pointer is the status line's words (`Move Runs to the bottom`, `Console: Drop here`).
6. **The drop edge.** While a tab is carried an empty pane shows its edge: 4 columns at a side
   (32 px), 2 rows at the bottom, on `sidebar` with its rule, the drop word in upper case in
   `muted-foreground`, a letter a row down a side.
7. **The phone.** Below 90 columns (breakpoint-md) the side panes stand as their strips; a strip's
   button opens its pane over the documents from its edge at its size, at most the workspace less
   6 columns (48 px), the strip beside it; Escape, its fold button or a press beside it folds it.
   No edge is drawn. The pop shadow has no cell form: the pane's own ground and rule mark it.
8. **The pointer and the rest.** A terminal's pointer reports no double click, so maximize is the
   pane menu's alone; tabs are not dragged by the pointer yet (the keyboard carries them). `id`
   (remembering the layout) is the app's: a terminal app keeps its own state where it keeps the
   look. Asked for: a cells word that a renderer without browser storage leaves remembering to
   the app.

## (c54) The viewport overlay in cells

parts/viewport-overlay (preview, sokkel-design 27b8c41) has no `cells` note. sokkel-tui draws it
(`sokkel_tui_scene::viewport_overlay`, `ViewportOverlay`, which places pieces of given sizes and
draws the bar under them) by this reading and asks for it, or a better one, as the part's note.

1. **The inset.** A column from the box's start and end edges (8 px) and no row from its top and
   foot (8 px is under half a row): a corner's overlay stands in the box's first or last row,
   never wider than the box less those columns.
2. **The bar.** A box in the box glyphs (`radius-control` above 0: rounded corners) in the bar's
   `edge` (`border`), its inside on the bar's flat ground (`popover`; the 95 percent has no cell
   form), a column of padding at each side inside the edge, which holds a piece's focus ring (2 px
   is less than a column, but the ring has an offset), and no padding row. The surface shadow has
   no cell form.
3. **The gaps.** In a bar, pieces with no row between them down it and a column apart across it
   (2 px); bare, a column apart across (6 px), no row apart down.
4. **The way they run and line up.** Down in a corner and on a side edge, across on the top and
   the foot, as the spec's. Across, pieces wrap onto further rows where the room is narrower. They
   line up with the edge they stand at: at the start on the left, at the end on the right,
   centered on the top and the foot.
5. **The label.** It names the toolbar for a screen reader; a terminal has none, so it is kept as
   a field and a piece's tip says what is needed. Asked for: a cells word that the label is not
   drawn.

## (c55) The axis gizmo in cells

parts/axis-gizmo (preview, sokkel-design 27b8c41) has no `cells` note. sokkel-tui draws it
(`sokkel_tui_scene::axis_gizmo`, `AxisGizmo`, with the spec's projection: the ends turned by the
camera's inverse turn, farthest first, and `look_orientation` for a view's turn) by this reading.

1. **The face.** A disc square by the cell's shape: `md` (72 px) 9 columns by 5 rows, `sm` (56 px)
   7 by 4, its cells on the face's flat ground (`popover`; 70 percent has no cell form), each row's
   ends cut as a disc's are. Its 1 px `border` has no cell of its own.
2. **An end.** One cell, `reach` (26 of 35) out from the middle as the camera sees it, rounded to
   the cell. A positive end is its letter in `on-fill` on its axis color (bold without color); a
   negative end the hollow dot (`dot-hollow`) in its axis color, since 40 percent has no cell form;
   under the pointer the filled `status-dot` (70 percent). Ends drawn farthest first, so the
   nearest wins a shared cell; a press finds the nearest.
3. **An axis.** The cells from the middle toward each positive end in its axis color: `rule`
   across, the square box's `down` (ASCII `|`) down, `line-rising` and `line-falling` on a slant.
   Its 2 px width has no cell form.
4. **The label.** The row under the face (4 px is no row): the view's word in the help role in
   `muted-foreground`, a column of padding each side on the label's flat ground with `edge-start`
   and `edge-end` in its `border` (the one-row edge, T3). It keeps its size: `Perspective` is wider
   than the face, so the gizmo widens to it and the face is centered over it. Hidden with
   `hideLabel`.
5. **Focus.** Tab moves through the six ends farthest first, Shift+Tab back; past the last it is
   the app's. `focus-ring-start` and `focus-ring-end` in `ring` in the cells beside the focused end,
   over the face (its ring has an offset); without color the end in reverse video. Enter or Space
   looks down its axis (`onViewChange`). The status line says the view's word, for the title.
6. **The turn.** A terminal draws no camera, so the app gives the turn (`orientation`) or the view
   alone, whose turn is the spec's direction for it. Asked for: those directions (top and bottom's
   lean included) in the spec, so a renderer with no camera draws the same faces.

## (c56) The scene canvas in cells

parts/scene-canvas (preview, sokkel-design 27b8c41) has no `cells` note, and a terminal cannot
draw its three.js scene. Rasterizing a scene into block glyphs in the part would not be the
contract's scene (its lights, fog, grid and handles), so sokkel-tui draws the part's frame, its
states and its keys, and hands the scene's cells to the app, as the picture parts leave a picture
to the app (principle 21). It is drawn (`sokkel_tui_scene::scene_canvas`, `SceneCanvas`) by this
reading, and the part's cells note could say:

1. **The viewport.** It fills its box on the viewport's `canvas` ground, corners square. Ready, the
   whole box is the app's scene (`scene_area`): a terminal app draws what it has (a still from a
   graphics protocol, a plan, a list), and the overlays (c54) stand over it. One stop; keyboard
   focus draws `focus-ring-start` and `focus-ring-end` in `ring` in its first and last columns on
   every row (the ring is inset), over the scene and the overlays; without color those columns in
   reverse video. Focus by a press draws no ring.
2. **Loading.** The spinner and the loading word centered, in `muted-foreground`, the help role.
3. **Unavailable.** The unavailable words wrapped and centered in the message's
   `muted-foreground`, the help role. The default names a browser and WebGL, which is not what a
   terminal lacks. Asked for: a default that names no technology (`This view cannot draw the
   scene.`), or a cells word that the app sets it.
4. **Failed.** The failed words centered, a blank row, then Try again (parts/button, outline, with
   `rotate-cw`), which takes the canvas's stop while it shows; Enter, Space or a press retries.
5. **No overlays** while it is not ready.
6. **The keys,** as the spec's list, on the focused viewport: Q, W, E and R pick a tool (by the
   character typed, either case), F frames the selection, Escape clears it, the arrows pick the
   next or the one before through the app's objects (wrapping; the first or the last with none),
   the picked object's name said once in the status line (the polite announcer), Enter hands the
   selected object to the inspector. The pointer's presses, drags and wheel in the scene are the
   app's, which knows where its objects stand; so are the transform handles, the grid, the
   outline and the camera.
7. **Not drawn:** the grid, the selection outline, the handles, the shadows, `fog`, `background`
   and `antialias`: they are the scene's, the app's. Asked for: the note saying which props a cells
   renderer passes to the app and which it draws.

## (c57) The table's row actions in cells

parts/table's `rowActions` (`actionButton`, `inline`, `inline label`, `inlineActions`, a
`reason`) has no piece in its `cells` note. sokkel-tui draws them (`Row::actions`, `RowAction`,
`Table::inline_actions`, `Table::action_button`, `Table::actions_menu`) by this reading:

1. **The end column.** A row's inline actions, then its menu button (`ellipsis`, three columns: the
   square `xs` button read as the Columns button is), a column after the last cell and inside the
   row's padding. An icon action is three columns, its icon alone; a labeled one is an `xs` ghost
   button, a column of padding at each end, its icon and a column before the label. The buttons
   touch: their own padding sets them apart (the web's 2 px is no cell). The column is as wide as
   the widest row's actions.
2. **When they show.** `inlineActions` hover: on the row under the pointer, and on the active row
   while the table has keyboard focus (the web's focus-within); their columns kept on every row,
   and a press on one where it is not drawn still takes it, as an unseen web button does.
   Always: on every row, and on a card's title line before its menu button, the title giving way.
   `actionButton` hover and none do the same for the menu button; a card draws its menu button.
3. **A shut action.** Faded (the button's `faded` paints) and never taken. Its tooltip has no box:
   a press on it, or the pointer on it, says its reason in the status line (principle 23). In the
   menu its row is disabled with the reason on the row under its label, stepped in to the label,
   in the help role in `muted-foreground` (a dropdown menu row of quiet words, not a stop). Asked
   for: that row as a piece of parts/dropdown-menu, since a menu item has no second line in cells.
4. **Destructive.** The button's ink in `critical-ink`, the web's `text-destructive`.
5. **The keyboard.** The row buttons are no stops, as on the web. Shift+F10 opens the active row's
   menu, the web's right click (a terminal does not report the menu key); the menu holds every
   action, the inline ones too. Asked for: Shift+F10 (and the menu key) in the table's `keyboard`
   list.

## (c58) The status line's server in cells

parts/status-line's `server` (sokkel-ui's `StatusServer`) has no piece in its `cells` note.
sokkel-tui draws it (`Fact::server`) by this reading: a fact whose lead is `status-dot` in the
state's color and a column (in place of a label), then the name, in the code item's ink with
`code`; while the server is neither well nor being asked, the state's words follow a column after
the name in the state's ink (the server menu's words and colors, its own states with their tones,
read as parts/server-menu's are, c15). The pulse while asked is not drawn, as the server menu's is
not. As any fact it keeps its whole width or drops from the end; alone and too wide, its name is
cut short while the dot and the state's words stay. The web's `font-medium` on the words has no
role of its own in the help line: they stay in the help role. Asked for: whether the words take a
weight, and this as the note's `server` piece.

## (c59) The top bar's middle in cells

parts/top-bar's `center` has no piece in its `cells` note. sokkel-tui draws it
(`TopBar::center`) by this reading: from md the controls stand on the bar's row a column apart (6
px), centered on the bar whatever its start and end hold, and the trail gives way before them, two
columns kept; below md they take a row of their own under the start and the end, centered, the bar
a row taller (`TopBar::rows`) and its rule under both. The 4 px between and around the two rows is
no row. Each control is a stop in the bar's order, after the trail and before the palette's
button. Asked for: the piece in the note, and what gives way first when the middle and the end
meet at md (sokkel-tui keeps the middle centered and lets the start give way).

## (c60) The side panel's closable tabs, add, more and side in cells

parts/side-panel's `cells` note has its tabs but no piece for `closable`, `onAdd`, `menu` or
`side`. sokkel-tui draws them by pane tabs' reading (c49): a closable tab keeps the `x` a column
after its label, inside the tab's end pad, in `pane-tabs.base.rest.close`'s ink and on its hover
ground under the pointer; a press on it, or Delete or Backspace on the tab, is `onRemove`. The add
(`plus`) and more (`ellipsis`) buttons are ghost icon buttons three columns wide at the head's end
before the toggle's 6 columns, a column apart, in `pane-tabs.base.rest.<add|more>`'s ink; the app
opens the panel's menu under the more button. In the sheet below lg neither is drawn. With `side`
left the edge stands in the panel's end column and the rule meets it in `tee-end`; the toggle's
room shrinks to the one column, the toggle standing at the window's other end. One tab with
`soleTab` title still heads the panel with tabs when it has add or a menu. Asked for: the pieces in
the note, and whether the more button and add should stay drawn in the sheet.

## (c61) A chip's menu, and the filter chip on its own, in cells

parts/chip's `menu` and parts/filter-chip's `options`, `editor` and `onOpen` have no piece in
their `cells` notes. sokkel-tui draws them so: a chip's menu is parts/dropdown-menu's popup under
the chip, lined up with its start, at least the chip's width and 128 px (16 columns). A filter
chip's menu is the same popup, as wide as the chip at least (288 px, 36 columns, when it has a
search) and 320 px (38 columns) at most: one value to pick leads with words.any and a separator
before radio rows, and a pick closes it; `multiple` has check rows and stays open. Past eight
values, or with `search`, a search row leads it as the filter bar's does (c31): the magnifier, then
what is typed or words.search; what is typed narrows the values and Space types, so Enter alone
picks there; words.empty stands alone when nothing matches. The app's editor stands in 320 px (38
columns) under the chip, over it where there is no room below. On the chip one or two labels are
joined with a comma, and past two the first and words.more. The value's whole is said in the status
line under the pointer or on focus. Asked for: the pieces in the notes, and whether the comma (or
the first and the count from two values) is the contract's reading.

## (c62) The color field's alpha and size in cells

parts/color-field's `alpha` and `size` have no piece in its `cells` note. sokkel-tui draws them
so: with `alpha` the input writes the hex alone and the alpha's percent (`50%`) stands after it in
`muted-foreground`, a column before Clear or the swatch; the swatch is the color whole, since a
checkerboard under a color that lets it through is a mix a cell cannot draw without mixing
(principle 20), and the percent says what the checkerboard shows. The picker gains the alpha's row
after the hue's, as the area's and the hue's are rows of words (c12): a swatch of the color,
words.alpha and the percent; Left and Down a percent less, Right and Up more, PageUp and PageDown
ten. A swatch picked keeps the alpha the value had, and the value's swatch is ringed whatever its
alpha. `size` is the number field's: one row at xs, sm and md. Asked for: the pieces in the note.

## (c63) The composer's note in cells

parts/composer's `note` has no piece in its `cells` note. sokkel-tui draws it under the controls'
row, inside the box, a column in as the text is: the help role in `muted-foreground`, wrapping at
the box's inner width, the box as many rows taller. Inline it opens the pill into the box, as the
spec says. The pad between the controls and the note is no row. Asked for: the piece in the note,
and the context chips' (`context`, `onRemoveContext`), which sokkel-tui has not drawn yet; it would
read them as the files' one-row chips in a row over the text, each a Tab stop with its remove
where `onRemoveContext` is given.

## (c64) Money in cells

parts/money has no `cells` note. sokkel-tui draws it on one row, never wrapped: with `was` the
former, a column (6 px), then the sum. The former is struck through (the terminal's crossed-out
attribute, which the ASCII set and no color keep) in `muted-foreground`, the sum after it in
`foreground`; at rest the sum takes the ink of what holds it, the paint's flat `foreground` when
nothing is given. Where the room is narrower than both the former is left out, the sum being what
holds now; narrower than the sum, the sum is cut at its end with the ellipsis. Tabular figures change
nothing in a cell. In the ASCII set the minus sign (U+2212) is a hyphen, a no-break space a space, and
a mark that is not ASCII (`€`, `£`, `¥`) is written as the currency's code (`EUR 72.50`). A terminal
has no `Intl`, so sokkel-tui writes sums from a table of its own: the decimal and group marks and
where the mark stands for en-US (the default), en-GB, nb-NO, sv-SE, da-DK, de-DE and fr-FR, another
tag read as en-US; the currencies' exponents, symbols, narrow symbols and English names for the
common codes, another code written as itself with two decimals unless `exponent` says. A name is
said in English only; another locale names the currency by its code. Asked for: the row, the
strike and the cut in a `cells` note, the ASCII forms in glyphs.json or the note, and whether the
contract should carry the locale data a renderer without `Intl` needs (marks, mark placement, the
currencies' symbols and names), so every renderer writes a sum alike.

## (c65) The money field in cells

parts/money-field has no `cells` note. sokkel-tui draws it as the number field (c43): the label row,
the control one row at every size, the stepper a column each at its end, `Use {bound}` on Enter at
the issue mark. The currency's mark is the number field's prefix or suffix where the locale puts it,
a column from the number, in the part's `mark` paint; a negative sum takes the minus sign (a hyphen
in ASCII). What is typed reads in the locale's marks (c64): its decimal mark, its group mark between
groups of three, any space for a spaced group, a minus or a hyphen. A sum finer than one minor unit is
said with `numberField.places` (`numberField.whole` for a currency without decimals), and a bound with
the bound written as money writes it (`Enter $500.00 or less`, `Use $500.00`). Asked for: the note,
saying the control is number-field's and naming the mark's place.

## (c66) The money choice field in cells

parts/money-choice-field has no `cells` note. sokkel-tui draws the text field's frame (the label
row, the description), then the segmented choice at md with `fill` (c43), one row a line and
wrapping onto even rows where the field is narrower, each sum written with `trim`, then
`words.other`; the help under the choices while Other is not chosen. With Other chosen the money
field (c65) stands under the choices 12 px apart: one blank row at regular, none at compact,
labeled `words.amount`, the help under it. Enter or Space on Other moves the focus into the typed
field, as the press does on the web; Tab runs through the options and on into the typed field,
Shift+Tab from it back to Other. Asked for: the note, and the blank row's rule.

## (c67) Line items in cells

parts/line-items has no `cells` note. sokkel-tui draws two columns: the sums' column as wide as the
widest sum written (the total's too) at the list's end, each sum against its end so the sums line
up at their last digit, the labels in the rest 2 columns before it (16 px). A label wraps in its
column and a line's detail goes under it, wrapping too, in the help role and `muted-foreground`. A
sum never wraps: where the sums' column would leave the labels under a third of the width, it is
cut to leave them a third, and a longer sum is cut at its end. The 6 px between lines is no row.
The total: a rule row across the whole width in the total's `rule` (`border`), with no blank row
above or under it (4 px more and 10 px), then the total's name and the total in the head role,
bold as 600 draws. The note under it wraps across the whole width in the help role and
`muted-foreground`, no row above it. A credit's sum is in `good-ink` with the minus sign. Asked for:
the note, and which text role the total's 600 is (sokkel-tui reads it as `head`).

## (c68) The one-time code field in cells

parts/one-time-code-field has no `cells` note. sokkel-tui draws it so: a place is a one-row control
`density.control` square, 32 px read as 4 columns of which one is the edge it shares with the next,
so a place is its character centered in 3 columns and a group of n places is 4n + 1 columns:
`edge-start`, the places with the box's `down` between them (the shared edge), `edge-end` (`[ 4 | 8
| 1 ]` in ASCII). Groups stand a column apart (8 px) with the separator, the `minus` icon in the
field's ink, between them; the row wraps between groups and separators, each group kept whole. The
active place draws its two edges in its paint's edge (`ring`, `critical` while invalid) over the
edges it shares; its 3 px ring at half strength is a blend no cell draws, and without color the
active place is in reverse video. The caret is the terminal's cursor in the empty active place, and
stays at the code's end: a character typed fills the next place, Backspace takes the last one away,
a character the places do not take is not typed, and a paste is taken whole when the places take
every character in it (its separators left out: any space, the hyphen, the dashes U+2010 to
U+2015 and the minus sign, as the contract's input row now says), filling from the caret, else
refused. The issues below
are lines under the places, each its tone's mark and a column before its words in the tone's ink,
its detail and actions in `muted-foreground` under it, the help after them; with `mark` the issue
mark stands a column after the places' last row and is a stop after the input. `reason` shuts the
field and draws its words under the label in `muted-foreground`, as the switch field's reason is,
the field staying a stop that says them in the status line. Asked for: the cells note as read
here, and whether a terminal's caret may stay at the code's end.

## (c69) The phone number in cells

parts/phone-number has no `cells` note, and glyphs.json has no phone glyph. sokkel-tui draws one
row: the glyph in `muted-foreground` (its own `☎`, ASCII `T`), a column (6 px), the number in
`foreground`, never cut. The dotted rule 2 under the baseline is the cell's one underline, in the
ink's color, since a terminal draws neither a dotted underline nor one in its own color everywhere;
under the pointer the number is in `primary-ink`, still underlined; `plain` draws neither and is
no stop. Keyboard focus is `focus-ring-start` and `focus-ring-end` beside the link's ends, as on a
one-row control (reverse video without color). Enter follows it: the app is handed the `tel:`
address, which a terminal cannot dial itself, and the status line says words.call with the number
while it has focus. Asked for: a `phone` glyph in glyphs.json, and the cells note as read here.

## (c70) The code readout in cells

parts/code-readout has no `cells` note. sokkel-tui draws a column with no blank rows (4 px): the
label row, the code's rows, the note. The label row holds the label (plain, the body role in
`muted-foreground`; in a tile, the label role in `foreground`), words.expired a column after it (8
px) in `muted-foreground`, and the copy button at the row's end, a ghost icon button with the copy
glyph (sokkel-tui's own, as proposal c11 asks for the API link's), `check` while the app says it is
copied; the label is cut with the ellipsis before the button rather than wrapped, so the button
stays on its row. The code is the statistic role (bold; `lg`'s statistic-hero is the same in a
cell, which has one size), `faint` once expired; the widest tracking (0.1 em) is under a column,
so the characters stand side by side, and groups half a character apart (7 px) are a column apart,
each kept whole, wrapping between groups. The note is the body role plain and the help role in a
tile, wrapping. A tile is the stat's tile (c11): `radius-surface` corners, `border-strong` on
`card`, two columns across and a blank row down at regular, none at compact. The copy button is the
one stop; Enter or Space hands the app the code, and the status line says words.copy, then
words.copied. Asked for: the cells note as read here, and a `copy` glyph in glyphs.json.

## (c71) The countdown in cells

parts/countdown has no `cells` note. sokkel-tui draws `bar` as two rows with no blank row between
(6 px): the label in the body role in `muted-foreground` at the start, cut, and the time at the end
a column at least after it (12 px); then the bar as the meter's track (c9): `rule-heavy` in the
fill's ground as far as the share left, in the track's `muted` past it, the light `rule` past it
without color; ended, all track. `ring` is one row: the ring in one cell, a column (8 px), the label
cut, a column, the time. A 16 px ring is two columns of one row; a cell draws it as one glyph by the
share left (empty, a quarter, a half, three quarters, full: `○ ◔ ◑ ◕ ●`, ASCII `o . : + @`,
sokkel-tui's own) in the fill's ground as its ink, the track's while empty, a share above none a
quarter at least and one below all three quarters at most; in sixteen colors the partial rings are
marks and keep their index. The time is the body role (500 is not bold in a cell). A terminal has
no progressbar role: the value text (words.left with the time, or words.ended) is the app's to say
in the status line. The part keeps no clock: the app gives `now` each frame from its tick, and
`onExpire` is a call that answers true once for each end. Asked for: the ring's glyphs in
glyphs.json, and the cells note as read here.

## (c72) The shell panel in a terminal

parts/shell-panel is a component that claims the shell's panel box through a portal while it is
mounted. A terminal app has no mounting: sokkel-tui reads it as a hook the runtime asks each frame,
`ShellApp::shell_panel`, the screen shown answering with its panel (an id, `open` or none, its
width, its words). While one is handed the frame draws the panel toggle, named words.hide while the
panel is open and words.show while it is closed; given `open` the screen holds it and the toggle,
Escape on the sheet, a press beside it and a strip tab are heard as `onOpenChange`; without it the
shell holds it, open from lg (120 columns) and closed below, kept for as long as a panel of the same
id is handed; none handed, the app's own panel is back. `defaultOpen` is the app's own flag here.
The panel is 40 columns as a column (320 px). Asked for: whether the contract reads "while the
screen is mounted" as "while the screen answers", and the id that tells one screen's panel from
the next.

## (c73) The map note in cells

parts/map-note has no `cells` note. sokkel-tui draws it in its corner (the top left by default), a
column in from the side and no row from the edge, as the map's controls stand (c17, 5): one row a
line of its words, wrapping at the map's width less two columns, as wide as its words on one line
otherwise. Padded a column across (8 px) and no row down (4 px is under a row); the app's icon in
`muted-foreground` and a column (6 px) before the words, which are in `card-foreground` on the
note's flat `card` ground. Its 1 px ring is the one-row edge in its pad cells, down every row, in
the ring's flat color, as a chip's on the map is (c17, 4); the surface's shadow is not drawn. The
words are said as a status by the app's own means: a terminal has no live region. Asked for: the
pieces in a `cells` note.

## (c74) The map layer toggle in cells

parts/map-layer-toggle has no `cells` note. sokkel-tui draws it as the map's buttons are (c17, 5):
one row three columns wide, the layer's icon between the edge's glyphs, in its corner (the top right
under the map's own by default), on `map-layer-toggle.<rest|hover|on>.button`. Pressed (the layer
shown) is the `on` paint, which sixteen colors draw in reverse video (`accent` is `reverse`).
Without color a pressed toggle draws its face in reverse video, as a segmented's chosen option, and
keyboard focus is then the ring's typed glyphs beside it (`>` and `<`) rather than reverse video,
so pressed and focused stay apart. Enter or Space turns it; its name (the tooltip) is said in the
status line under focus or the pointer. The app's icon is one cell. Asked for: the pieces in a
`cells` note, and the no-color reading of pressed for every map button that stays pressed (the
ruler's and the area tool's too).

## (c75) The map search in cells

parts/map-search has no `cells` note, and the page search it is built on has no part of its own.
sokkel-tui draws it in the go-to card's shape (c17, 5): 224 px (27 columns) at most, in its corner
(the top left by default), on the container's flat ground; a column of padding (4 px is under a
column, so the least, one), the field's one-row control with the `search` icon at its start and the
clear (`x`, `search.clear`) at its end, inside the edge, once there is text, then a column of
padding. The card's 1 px ring is left out beside the field's own edge. While it is open the places
stand under the field inside the card: `words.places` in the badge role and `muted-foreground`,
then a row each place, its icon (or two blank columns), its title in `card-foreground` with the
words typed underlined (a highlight wash does not read in every depth, and an underline does), its
fact (`meta`) at the row's end in `muted-foreground`, at most a third of the row; its line
(`detail`) a second row in the help role. The highlighted place is on `accent` with
`accent-foreground`, from inside the pad; the pad column holds `focus-mark` in `ring`, so it reads
without color and is never taken by reverse video. Searching (the spinner's first frame, still, as a
pulse is drawn), nothing matches (`search.empty`), too short (`search.tooShort`) and the failed
search (`search.failed`, then Retry at the row's end, underlined in `primary-ink`, which Enter or a
press asks again) are one row each. The list shows as many places as the map has rows under the
field, the highlighted kept in view. The app runs the search: the part hands it the query once
typing has paused (`debounce`, 150 ms as the palette's) and holds `minQuery` characters, and takes
its places, an older query's answer dropped as an aborted one is. A chosen place flies the map:
bounds framed with 48 px round them (6 columns and 3 rows) no deeper than `zoom`, a position at
`zoom` unless the map is in closer; the field keeps the place's title. Asked for: the pieces in a
`cells` note, and whether the page search's result row (title, line, fact, the typed words marked)
is the one the command palette and other searches share in cells.

## (c76) The map area tool in cells

parts/map-area has no `cells` note. sokkel-tui draws it so. Its button is a map button (c17, 5),
`square-dashed` for a box and a dashed circle for a circle, which glyphs.json does not hold yet
(sokkel-tui draws `◌`, ASCII `o`), pressed while drawing on `map-area.drawing.button`, read without
color as c74 reads a pressed toggle. The area's edge is 2 px, a heavy line (c17, 1) in the area's
`edge` (`map-selection`): a box with the heavy box's corners and sides (`┏━┓`, ASCII `+-+`), a
circle its 64 steps stepped through cells; the 4 px casing in `card` at 80 percent is a blend under
the line and is not drawn. The inside takes the area's flat ground in 24-bit and 256 colors, a box's
the cells between its drawn edges and a circle's the cells whose middles are inside, as a plain
zone's fill does (c17, 2), and none in sixteen colors or without color
(`colorDepth.ansi16.mapWash`). A handle (14 px) is one cell on the handle's flat `card` ground in
its edge's ink: a box's corners `swatch` (square, as radius-mini), its middle, a circle's center and
the point due east on its edge `status-dot` (round); they are hidden while drawing. A handle with
keyboard focus takes the ring's glyphs in the cells beside it, as a one-row control does, and
without color its cell in reverse video; the surface's shadow is not drawn. The keys: Tab through
the button and the handles, Enter or Space on the button, Escape stops drawing, Enter while drawing
and the map has focus draws an area in the middle (a box half the view's shorter side across, a
circle reaching a quarter of it). A handle moves a cell a press of an arrow (4 px is under a cell,
so the least step is a whole cell, to the next cell's middle), and the larger step (24 px with
Shift) three columns across and two rows down, which PageUp and PageDown (up and down) and Home and
End (left and right) reach too, as `cells.rules` reads a point in two axes; Delete or Backspace
clears the area, focus going back to the button. A press while drawing and a drag draw the area
once the pointer leaves the cell it pressed (a drag shorter than 4 px is under a cell); a press on
a handle and a drag adjust it, handed out when it is let go of. The pointer's shape over a handle is
the terminal's. In sixteen colors the button's `drawing` ground (`accent`) takes `default`, since
`drawing` is not among the states `colorDepth.ansi16.reverse` lists, so drawing is carried by the
edge in `primary` alone. Asked for: the pieces in a `cells` note, `circle-dashed` in glyphs.json,
and `drawing` in `colorDepth.ansi16.reverse`, so the pressed button reads as the ruler's `on` does.

## (c77) Segmented md's grid below breakpoint-md in cells

parts/segmented's `cells` note reads md's two-wide grid below breakpoint-md as not drawn, since a
part in a terminal does not know the window's width; the wrap alone stands in for it. sokkel-tui
draws it as a dialog's and the prompt's phone fit are drawn: the app says the window's width class
(`Segmented::window`, `Width::of(window)`), and `md` in a narrow window is a grid two options wide
across the width it is given, a row each two, an odd last option spanning both, each row its own
frame as a wrapped row is. The options share a row evenly, an icon alone too, as the web's grid
cells do; at a finger tall each is still one row. Without the window the part reads it as wide, so
an app that says nothing keeps today's wrap. Asked for: the grid in the note in place of "not
drawn", with the window's width as what the app gives a part that changes with it.

## (c78) The reference field's loadOptions in cells

parts/reference-field's `cells` note has no reading of `loadOptions` (things found as typed). A
terminal app answers a search itself, between frames, so sokkel-tui reads it as the mention list's
search (c16, 9): the field asks (`Load`, with what is typed, and whether it is the next page) as the
list opens and as the search changes, the async select's 250 ms wait being the app's, and draws
what the app last answered: the things it takes, not narrowed again by the words. Highlighting the
last thing while a next page is there asks for it, once. A note row ends the list, as the async
select's note line, a row: the spinner and `asyncSelect.loading` while the first page loads, the
spinner and `loadingMore` while the next does, `empty` with nothing to show (with `options` too), in
`muted-foreground`; failed, `failed` in `critical-ink` with `rotate-cw` and `retry` at the row's
end in the list's ink, the glyph alone where the words would cut the failure short (its words then
said in the status line). A press on that row, Enter with nothing listed, or Down on the last thing
asks again. The web's rule over the failure and loading-more lines is not drawn: a row of rule for
a 1 px border is a row the list does not have. Asked for: the note row and the asking in the note,
and whether the async select's words are the reference field's (`asyncSelect.*`), as sokkel-tui
reads them.

## (c79) The middle click in a terminal

parts/pane-tabs' `cells` note reads the middle click as not read, as parts/button's cells say of a
link (no middle click and no new tab). A terminal that captures the mouse reports every button
(xterm's mouse modes send the middle button as button 2, the SGR form included), so a middle
press is there to read; what a terminal lacks is a new tab, not the click. sokkel-tui reads it as
a pointer kind of its own (`MiddlePress`), and pane tabs alone answer it: on a closable tab, its
words or its `x`, it closes the tab as Delete does, taking no focus; on any other tab it does
nothing. A link still has no new tab, so a button with `href` keeps reading the main button alone.
Where the mouse is not captured the terminal keeps the middle button (a paste on many), and the
keys close the tab as before. Asked for: pane-tabs' close in the note read with the middle click
where the terminal reports one, and parts/button's line kept to the new tab.

## (c80) Pane tabs' renderTab in cells

parts/pane-tabs' `renderTab` has no reading in its `cells` note. On the web it wraps each tab's
drawn element (the tab and its close button), so the app can make it drag, as dock-layout's tabs
do. A cell has no element to wrap; what the wrapper gives is the tab's place and its pointer, and
sokkel-tui hands out both. Drawn through `render_with`, the strip draws itself and then gives each
tab drawn, with its cells, to the app, which may draw over them (a carried tab's mark). A press on
a tab shows it as before; a drag that starts there is handed out as `Carry` (the tab and the
pointer's cell) while it moves and `Drop` where it is let go, the strip keeping the drag until the
main button comes up wherever the pointer goes, so the app makes what it will of it; a press let go
without a drag is no drop. Asked for: the reading in the note, and whether the drag belongs to
pane tabs (as here) or to what wraps them (dock-layout's tab dragged by the pointer, which
sokkel-tui has not drawn yet).

## (c81) The schema form's blocks in cells

parts/schema-form has no lists, records, sets of choices, maps or choices of scalar types in its
`cells` note, which edits them as JSON. sokkel-tui draws each as its own block, as sokkel-ui's
kindOf reads them, across the grid's two columns. A block's head is parts/repeated-group's head
row: the label in the group label's role, the description under it, and Add (`words.add`, a ghost
button at sm with `plus`) at the row's end. A list of scalars is a row an item: its control bare
(a text field, a number field, the switch for a boolean), named in the status line (`Tags 2`),
then up, down and remove as ghost icon buttons three columns each (`arrow-up`, `arrow-down`, `x`),
each a Tab stop; up on the first and down on the last are shut and say why (`Already first`). A
list of objects is a repeated group: each record its box, `Item {n}` at its head with up, down and
Remove, its fields laid out inside as the form's own. A set of choices (an array whose items are an
enum) is one stop: the checkbox glyphs (`checkbox-on`, `checkbox-off`, ASCII `[x]` and `[ ]`) and
each choice's words in a row that wraps, Tab and Shift+Tab walking the choices before leaving it,
Enter or Space turning the one with focus, which takes the ring's glyphs; a choice turned on goes
at the end of the array, as sokkel-ui's does. A map of scalars is a row a key: a captions row (Key,
Value) under the head, the key's field two fifths of the width, the value's control after it, and
remove; the rows are held between frames, so a row with no key yet stays drawn and is left out of
the value, and a key given twice says `Each key only once` on the map, its boxes on the critical
edge, the value keeping the first. A choice of scalar types (`type: [integer, string]`) is one text
field that writes the narrowest type the words read as (integer, then number, boolean and null,
else the string), checked as `Enter a value of type {types}` where none fits. Moving an item moves
its focus with it, and its fields' state. Asked for: the blocks in the note in place of "edited as
JSON", with `Item {n}`, `Already first`, `Already last`, Key, Value and `Each key only once` among
the form's words.

## (c82) The schema form's pattern and its banner in cells

parts/schema-form's note says `pattern` is not checked, a regular expression engine being needed.
sokkel-tui checks it with the `regex` crate, whose matching takes time linear in the text, so no
pattern can stall a form, where sokkel-ui bounds its backtracking engine by the text's length. A
string not in its pattern's form says `Not in the expected form`, its detail the field's
description where it has one, else `It must match {pattern}.`; a failed format says it first, and
the pattern is then not checked. That engine reads no look-around and no back-references, which
ECMAScript patterns may hold: a schema with a pattern it cannot read cannot be checked, and the
form fails closed, as sokkel-ui's does with a schema that does not compile. It says so in the
banner for the value as a whole (an issue at the root), drawn at once over the fields as
parts/banner's one row in the issue's tone, as that part draws its cells, the pattern and why it
cannot be read wrapped under it in the help role in `muted-foreground`, a blank row before the
first field; the form is not sent (`submit` answers false), and the status line says the
banner whole while nothing has focus. Asked for: pattern among the checks the note lists, the
engine's limit (what a renderer does with a pattern it cannot read) in the contract, and the
banner's row in the note.

## (c83) The schema form's own control and loadReferences in cells

parts/schema-form's `field` and `loadReferences` have no piece in its `cells` note. A terminal
app draws its own control into the form's cells between frames, so sokkel-tui reads `field` as
the form asking (`SchemaForm::field`, the field's pointer, path, schema, value and label) and the
app answering with the rows it wants and a note, or nothing for the form's own control: the form
draws the frame (the label row, the note after the label, the description under it; inline the
property row) and leaves the control's rows to the app, saying where they are
(`SchemaFormState::own_area`) after each frame. The field is one stop; while it has focus every key
but Tab and Shift+Tab, a press and a paste go to the app (`Own`), which writes the value back
(`set_field`) so the form checks it; the mark at its end and its issues are the form's.
`loadReferences` is the reference field's `loadOptions` (c78) for a reference widget: the widget
asks (`LoadReferences`, the field's pointer, what is typed and whether it is the next page) and
draws what the app last answered for it, one answer serving the form since one list is open at a
time. Asked for: the pieces in the note.

## (c84) The pointer in a terminal: double click, modifiers, the right button and a drag

Several cells notes read the terminal's pointer as reporting no time and no modifier:
parts/dock-layout's `menu` (maximize is the pane menu's alone, "whose pointer reports no double
click"), parts/tree's `renameField` and `row`, parts/asset-grid's note. Mouse capture asks for SGR
reporting (xterm's modes 1000, 1002 and 1006, which every current terminal speaks, kitty, iTerm2,
WezTerm, Alacritty, foot and the Windows terminal among them), and that reports more than the notes
grant:

1. **A double click.** The terminal sends each press alone, with no time; the program has a clock.
   sokkel-tui counts a press on the same cell as the last within 500 ms (the usual system default;
   the web leaves it to the system) as the next in a row, so a double click is read as the web's
   `dblclick`, and every press still acts as one first, as on the web. A drag or the pointer
   leaving the cell between them starts the count again.
2. **Modifiers with a press.** SGR reporting carries Shift, Alt and Ctrl on a press, a drag and a
   release. Cmd never reaches a terminal, so Mod is Ctrl, as for keys. Many terminals keep Shift
   with a press for their own selection while the mouse is captured (xterm, kitty, iTerm2,
   WezTerm), and macOS's Terminal sends Ctrl with a press as the right button, so a part reads a
   modifier where it comes and keeps a key for the same act (Shift with the arrows for a run,
   Space for one more), as every note already does.
3. **The right button.** Captured, the right button is the program's (c79 read the middle one):
   a part with a context menu opens it on a right press, as the web's `contextmenu`. Not
   captured, it stays the terminal's own.
4. **A drag.** A terminal reports a drag a cell at a time, so the drag threshold is a cell: a
   press becomes a drag once the pointer leaves the pressed cell, and a press let go on it is a
   click. The web's few pixels are less than a cell.

sokkel-tui keeps this in one place (`PointerReader`, `Pointer::clicks`, `ctrl`, `shift`,
`PointerKind::RightPress`, `Held`), and its parts read it: parts/dock-layout drags a tab between
panes by the pointer (from parts/pane-tabs' carry, c80), back where it was when let go over no place
or on Escape, the status line its copy as its note says; a double click on a tab maximizes its
pane or gives it back, and on an edge gives the pane its side's default size. Remembering the
layout under `id` is kept where the app keeps its look: `dock-layout.<id>` in its `layout.json`,
the web's key and shape, beside the rail's width.

Asked for: a cells rule that a terminal's pointer reports a double click by the program's clock,
Mod (Ctrl) and Shift with a press where the terminal sends them, the right button while captured,
and a drag past a cell; dock-layout's `menu` note to keep maximize in the menu and add the double
click on a tab and on an edge; and its `id` read as the layout kept beside the app's look.

## (c85) The tree's drags in cells

parts/tree's `cells` note draws a drop line and a drop ring but reads no drag: its `renameField`
reads no double click and its `row` no modifier with a press, as c84 asks to change. sokkel-tui
reads the rest as the web does:

1. **Where a drag lands.** The web splits a row by the pointer's height (a quarter before, a
   quarter after, inside a branch between). A row is one cell high, so the pointer is always at
   its middle: a branch takes the drag inside (at its children's end), a leaf after it. Over the
   row's indent and toggle (the columns left of its icon) the drag goes before the row, so every
   place is reached: before any row, after a leaf, inside a branch, and below the rows the top
   level's end. A place the row is already in, inside itself or below itself is no place.
2. **What is drawn.** The dragged row in `faint` (its 40 percent has no cell form); the drop line
   as the note says, the row's underline in the drop line's color from its indent, and before a
   row the row above's underline, as ratatui draws no overline; inside a branch the ring's box
   round its row over the rows above and under it; the top level the ring's glyphs down the
   tree's sides. The status line says what is carried, the web's drag copy.
3. **Holding a branch open.** A pointer event carries no time, so the part's clock does: a closed
   branch the drag is held inside opens after 600 ms of the app's ticks (`Tree::tick`).
4. **order.** `band` and `sorted` count a drag's place and a key's move alike, as the web's
   `treeTarget` and `treeKeyTarget` do: among the node's band, and in a sorted tree only into a
   branch.
5. **onDrop, accepts and nodeOf.** A terminal has no drag area: what another part carries is
   handed to the tree by the app (`drag_over` while it moves, `drop_on` where it is let go,
   `drag_leave` when it leaves), as the web's `DragDrop` does around them. `accepts` decides what
   it takes; `nodeOf` turns a thing into the node it stands for and moves it.
6. **The pointer's other acts.** A double click renames (the menu's Rename and F2 still do); the
   right button opens the row's menu where the mouse is captured; Ctrl with a press adds or takes
   one away and Shift the run, where the terminal sends them, Space and Shift with the arrows
   still doing the same.

Asked for: the note's drop reading in cells (the indent before a row, the row's middle after or
inside), the underline of the row above for a drop before a row, the hold timed by the app's
clock, and `renameField`, `actions` and `row` read with c84's double click, right button and
modifiers.

## (c86) The asset grid's drag in cells

parts/asset-grid's note reads no drag and no double click. sokkel-tui reads them by c84: a double
click opens a tile (in the list a press already opens a row), Ctrl with a press adds or takes one
away and Shift chooses the run from the last pressed, where the terminal sends them. With
`draggable`, a tile or a list row dragged off its cell is carried: faint in its place (40 percent
has no cell form), the status line its name (the web's copy), and the drag handed out, while it
moves and where it is let go, with what it carries as kind `asset` (its name and id), for the app
to give the part under the pointer, as the web's drag area does: a tree takes it through c85's
`drag_over` and `drop_on`. The grip that picks an asset up from the keyboard needs a keyboard
carry from one part to another, which no part in a terminal has yet. Asked for: the note's drag,
double click and modifier reading, and whether a keyboard carry across parts belongs to the
contract (the web's `DragDrop`) or to the app.

## (c87) The board's foot, lanes and drag in cells

parts/board's `cells` note (c40) carries a card by the keyboard alone, within its lane, and has
no foot. sokkel-tui now reads the rest:

1. **The foot.** A column's `foot` (Add item) is the column's last row, under the zone that
   scrolls: a ghost button at `sm` with `plus` and its words at the cards' start, one stop after
   the column's cards (and their menus); its press, Enter or Space is the app's. A board with lanes
   has no foot, as the web's lanes have none.
2. **Another lane by the keyboard.** While a card is carried, Up past its zone's first place goes
   to the same column in the open lane above, at its end; Down past the last, to the lane below, at
   its start. A folded lane is passed over.
3. **The pointer.** By c84: a card pressed and let go on its cell opens its item (the web's click);
   dragged off its cell it is picked up, and the drop line follows the pointer: the column under
   it (one that does not take the card keeps the line where it was), the lane under it, and the
   place by the cards' middle rows (the web's middle of a card's height, which a cell row cannot
   split). The carried card stays faded where it was (`dragFade`), the status line says the move.
   At the board's start or end column, the target steps to the column out of view and the board
   scrolls to it (the web's edge scrolling). Let go, it moves, or where it started is put back;
   Escape puts it back. A column's grip dragged carries the column, never across a locked one. The
   right button on a card with a menu opens it (the web's context menu, which the part does not
   name).

Asked for: the note's foot row, the lane moves by the keyboard, and the press-and-let-go reading
of a card's click in cells.

## (c88) Turning the axis gizmo by a drag in cells

parts/axis-gizmo has no drag: inside a scene canvas the canvas's orbit turns the camera and the
gizmo follows. A terminal draws no scene, so there is nothing to drag but the gizmo, and sokkel-tui
reads a drag on its face as the canvas's orbit: across, the camera turns round its target about
the world's up, 15 degrees a column (a whole turn in 24 columns); up and down, over its target,
30 degrees a row (a row is two columns tall), short of the poles, the world's up kept up, as
three.js's `OrbitControls` keeps it. The turn is counted from the one the press found, so the app
that does not give the turn back still sees the whole drag. It is handed out as the camera's new
turn, for the app to give back as `orientation` with the view `persp`. An end now looks down its
axis on a press let go on it, so a drag that starts on an end turns rather than looks. Asked for:
whether the gizmo turns the view by a drag where it holds the view itself (no canvas), and the
steps a cell turns.

## (c89) The code editor's folding, wiki links and regexp in cells

parts/code-editor's `cells` note reads the selection, the bracket and the find bar (c33). sokkel-tui
now draws folding, markdown's `[[links]]`, the regexp switch and a find bar button's hover by this
reading, and asks for it in the note:

1. **The fold gutter.** Two columns (CodeMirror's marker with 4 px each side, 16 px) after the line
   numbers, on the gutter's ground: `chevron-down` on a line a block opens on, `chevron-right` on a
   folded one, in `foldGutter`'s ink, `foreground` under the pointer (`hover`). A press on the mark
   folds or unfolds. Asked for: the gutter's two columns and these glyphs as the note's reading.
2. **The placeholder.** A folded row is the line up to where its block opens, the `ellipsis` on
   `foldPlaceholder`'s flat ground in its ink, and the line the block ends on from its end onward,
   as CodeMirror's folded line reads (`"steps": […],`). In sixteen colors `muted` takes the
   terminal's ground, so the placeholder is the ellipsis in `muted-foreground` (plain on a reversed
   line, as a selected cell is); without color reverse video. Asked for: this reading.
3. **The blocks.** JSON folds an object or a list, the outermost that opens on the line (CodeMirror's
   syntax folding); YAML a key's or an item's block by its indent; markdown a heading's section, to
   the next heading as high or higher. SQL, shell and plain text have none. Asked for: whether the
   spec names the blocks each language folds, so renderers without CodeMirror fold alike.
4. **Moving.** A folded block is stepped over whole by Left and Right (CodeMirror's atomic ranges);
   Up and Down go by drawn rows; Home and End go to the drawn row's ends. Where the caret lands
   inside a folded block by other means (a match found, the caret set), the block opens, as
   `codeFolding` clears the folds that cover the selection. An edit above a fold moves it with its
   lines.
5. **The keys.** Mod+. and Mod+Shift+. reach a terminal only where it reports Ctrl with a period
   (kitty's keyboard protocol, xterm's `modifyOtherKeys`); most send nothing for them, and none
   sends a bracket key with Ctrl and Shift apart from Escape. sokkel-tui binds Ctrl+. and
   Ctrl+Shift+. (matched as Ctrl and what Shift+. types on a US layout, `>`), and the fold mark's
   press reaches folding where the keys do not. Mod+Alt+. and Mod+Alt+Shift+. (every block) and
   CodeMirror's Ctrl+Alt bracket keys are Alt chords, which a cell grid never binds (principle 17),
   so every block has no key in cells. Asked for: a second key for folding and unfolding at the
   caret that a legacy terminal reports, and one for every block, or that cells leave every block
   out.
6. **Links held.** A terminal reports no key held alone, so Mod held over the editor is read from
   the pointer: SGR reporting carries Ctrl with a move, a press and a drag (c84). While the last
   such event over the editor had Ctrl, each `[[link]]` is underlined in its ink (`wikiLink`'s
   `held`); Ctrl with a press on one follows it (`onFollowLink`, the link's target, heading and
   words handed to the app). The web follows a link by the pointer alone, and so does this.
   Asked for: the held state read from the pointer's Ctrl in the note, and whether a key should
   follow the link at the caret where no pointer is.
7. **Markdown.** Without a stream parser, a small scanner colors markdown as sokkel-ui's does:
   headings, quote and list markers, fenced blocks and code between backticks, links and
   addresses, `[[links]]` and `![[embeds]]` in `code-link`, `==highlights==`, HTML comments, `#tags`
   (`code-attribute`) and escapes. Strong and emphasized words keep the text's ink: a cell's weight
   is its text role's, and a part sets no bold of its own.
8. **Regexp.** The switch stands after match case, as the bar's order has it. The query is read by
   Rust's `regex` crate, a line at a time: a pattern that crate cannot read (a lookaround, a
   backreference) finds nothing, as a pattern JavaScript cannot read finds nothing on the web, and
   a pattern does not span a line break. A replacement fills `$&` and `$1` to `$99` and keeps `$$`
   as one dollar sign, as CodeMirror's `RegExpQuery` does. Asked for: whether the pattern dialect
   is the spec's to name, and the line-at-a-time reading in the drift.
9. **Hover.** A find bar button under the pointer is on `searchButton`'s `hover` ground (accent),
   as the note says; the pointer is now tracked over the editor.

## (c90) The code editor's completion and hover in cells

parts/code-editor's `cells` note says nothing of completion or hover. sokkel-tui now draws both by
this reading, and asks for it in the note:

1. **The list.** Ctrl+Space opens it at the caret, as CodeMirror's `startCompletion` does; typing a
   word opens it too, and `[[` in markdown with `links`. It is a box in `tooltip`'s ground and edge
   under the word it completes, its edge starting two columns before the word (the box's edge and
   pad), over the word where there is no room below. A row an offer: the label in `completion`'s
   ink, its `detail` a column after it in `muted-foreground`, the chosen row on `completion`'s
   `selected` ground and ink; at most eight rows, scrolled to keep the chosen one in view. In
   sixteen colors the chosen row is `accent` as a selected cell is; without color reverse video.
   Asked for: the box's place and the eight rows as the note's reading.
2. **What a cell leaves out.** The web's kind icons before a label and its 500-weight matched
   letters have no cell: an icon would take two columns of a narrow box and say little a detail
   does not, and a cell's weight is its text role's. A deprecated offer is struck through, as on
   the web, and sorted last. Asked for: that cells leave the icons and the matched weight out.
3. **The order.** An offer whose label starts with what is typed comes before one whose letters
   only come in order; then by its boost (the schema's deprecated ones lower), then by label, as
   CodeMirror's fuzzy matcher reads in a monospace grid. Asked for: whether the spec names the
   order, so renderers offer alike.
4. **The keys.** Up and Down choose (wrapping), PageUp and PageDown by eight, Enter puts the chosen
   one in, Escape closes; any other key goes to the editor and closes the list, a character typed
   or Backspace asking again. Tab is not an accept key, since Tab indents here (contract 0.38.9).
   A key whose object requires keys goes in with them as a snippet (`"retry": { "attempts": 0,
   "backoff": "linear" }`); Tab and Shift+Tab go through its fields while it lasts, past the last
   ending it, as CodeMirror's snippet fields do. Asked for: these keys in the note.
5. **The docs.** The web shows the chosen offer's `docs` in a box beside the list. A terminal has
   no room beside a list at 80 columns that does not cover the text being typed, so the status
   line says the chosen offer's docs (else its detail), as it says a mark's message. Asked for:
   the status line as where cells say an offer's docs.
6. **Hover.** The pointer resting on a word shows a tooltip over it: a problem's message with its
   start edge in its tone (the web's 3 px rule), else a schema key's type over its description,
   else what the app's `hover` says of the word. A terminal has no timer of its own, so the rest
   is told by the app's clock: `tick` shows it once the pointer has rested `HOVER_MS` (300, the
   web's `hoverTime`), and a move off what it is about hides it. At most 56 columns (28rem).
   Asked for: the rest time read from the app's clock in the note.
7. **The keyboard's reach.** The web's hover is the pointer's alone. In cells the words a tooltip
   would show for the word at the caret are said in the status line while no mark is on its line,
   the detail before the words (`string: The job's name.`), so a keyboard reaches them without a
   key of its own. Asked for: the status line as the keyboard's way to a hover, or a key that
   shows the tooltip at the caret.

## (c91) The code editor's schema checks in cells

sokkel-ui checks a JSON or YAML document against a JSON Schema as it is typed and says what it
finds in `CodeSchemaWords`. sokkel-tui now does, without a YAML library or a schema validator, and
asks for this reading:

1. **The reader.** JSON is read whole, each value's bytes and its key's kept by JSON Pointer. YAML is
   read as a document of settings is written: block maps and lists, flow collections, plain,
   quoted and block scalars, anchors, aliases and the `<<` merge, plain scalars by YAML 1.2's core
   schema. Tags, multiple documents and complex keys are where the text stops being YAML here.
   Asked for: whether the spec names the YAML a renderer must read, or leaves a subset to each.
2. **The check.** The keywords the schema form reads (type, enum, const, the bounds, lengths and
   counts, uniqueItems, pattern, the formats, required, additionalProperties, deprecated), with
   `$ref`, `allOf`, and `anyOf` or `oneOf` passed where one branch passes. Where none passes and
   every branch names a type, the problem is the type (`Expected a string or an integer`); else
   `schema.other` with the choice named. `oneOf` is not checked for more than one branch passing.
   Asked for: whether `oneOf` should say so, and its words.
3. **The place.** A problem is a mark over the value where it fits on one line, else its key; a
   missing property marks the key of the object that lacks it (the first `{` for the document
   itself); a property not allowed marks its key. A document that is not the language is one
   mark where it stops being it, in `schema.syntax`. A mark is cut at its first line's end, as
   c33 reads a range in cells. Asked for: these places in the note, so the marks fall alike.
4. **The tones.** A problem is an error; a deprecated key is a warning in `schema.deprecatedKey`.
   The lint gutter's dot and the status line say them as they say the app's marks; the problems
   are given to the app as marks too (`problems`, the web's `onProblems`).
5. **Completion from the schema.** At a key the schema's properties not yet written, required ones
   first and deprecated ones last; at a value its enum, const, booleans or default. JSON keys go
   in quoted with their colon and a value; YAML keys with `: ` and, for an object or a list, a new
   line indented under them. Asked for: the inserted shapes in the note.

## (c92) The schema form's own mark as a stop in cells

parts/schema-form's note draws the form's issue mark beside a control that has none of its own (a
select, a number, a switch, a widget: a vector, a slider, a reference) but reads it as a glyph, not
a control. sokkel-ui's mark is a button that opens a popover with the issues and their fixes, a Tab
stop after its control. sokkel-tui reads it the same way: the mark is a stop of its own right after
its field's control while the field shows an issue, its ring beside it (reverse video without
color), the status line its issues' words; Enter, Space or a press opens the issue popover under
it, Enter there puts the first fix in and focus goes back to the control (the mark gone with the
issue), Escape closes it. A text field keeps its mark inside its box and no stop, as the web's.
Asked for: the note's mark read as a button in cells, a stop after its control, and the popover it
opens.

## (c93) The sortable grid's grip and kind in cells

parts/sortable-grid's note carries a card by the keyboard and the pointer within the grid, by the
whole card. sokkel-tui now reads `handle` and `kind`:

1. **handle grip.** Each card's grip (`grip-vertical` in `muted-foreground`) a column in from its
   first row's end, as the web's `SortableGrip` stands in a card's corner; a press on the card is
   the app's, one on the grip picks it up, and the keyboard's ring stands beside the grip, not
   round the card. The cell has no room for the web's grip button and its hover.
2. **kind.** Dragged out of the grid, a card of a grid with a `kind` goes back to its place, faint
   there (40 percent has no cell form), and is carried out with what it carries (`DragData`: the
   kind, its label, its key) for the app to hand to the part under the pointer, as a tree takes an
   asset (c85); let go there, it is the app's drop, the grid's order kept. Back over the grid, it
   is sorted again. Escape puts it back.

Asked for: the grip's place in a card's first row in cells, and the drag out of the grid by kind.

## (c94) Carrying a thing to another part by the keyboard in cells

c86 asked whether a keyboard carry across parts belongs to the contract or to the app. sokkel-ui
answers it in its `DragDrop`: a source's grip picks the thing up by Space or Enter, the arrows
carry it from one place that takes its kind to the next by where the places stand on the page
(`carriedTo`: the nearest place ahead that way, a step across counting twice a step along; up and
down only to places in line with it, left and right in line first and the nearest anywhere that way
after), Space or Enter lets it go, Escape puts it back; a sortable item never leaves its group by
the keyboard. sokkel-tui reads it the same way, a cell row counted as two columns tall: the places
are the app's to gather from the parts that take the drag (a tree's rows, `carry_targets`), as a
terminal has no drag area; the carry hands where it stands to the part there as a pointer's drag
would (`drag_over`, `drop_on`, `drag_leave`). The asset grid's grip stands in the current tile's
top corner, a column in from its end, on the `card` ground, shown on focus and under the pointer;
Tab from the tile reaches it, the status line says `Drag {name}`, and while carried the tile is
faint and the status line its name. Asked for: parts/asset-grid's grip and the keyboard carry in
cells, read from the web's `DragDrop`, with the cell row counted as two columns in `carriedTo`.

## (c95) The code editor's reading aids, jq and Jinja, every block and the app's keys in cells

parts/code-editor's `cells` note reads the selection, the find bar, folding, completion and the
schema's marks, and its drift lists `bracketColors`, `indentGuides`, `wrap`, `keys`, jq and Jinja
as not drawn. sokkel-tui now draws them by this reading, and asks for it in the note:

1. **Bracket colors.** Each bracket that is structure, counted from the document's start, takes
   its depth's color: `code-bracket-1` (the `bracket` piece's ink), `-2` and `-3`, then round
   again, a closing bracket the depth of its opener; it is drawn over the syntax's ink, as the web
   draws it innermost. A bracket in a string, an escape or a comment is text and keeps its ink, as
   `bracketMarks` leaves out a token whose name says string, comment or literal (a JSON key's
   bracket counts there, and here). In sixteen colors the tokens' indexes (yellow, magenta, blue);
   without color nothing tells depth, as no ink does. Asked for: this reading in the note, the
   depth counted over the whole document rather than from the view's top.
2. **Indent guides.** The web's 1 px rule at each indent step (`indentUnit`, two columns) over a
   line's leading whitespace, from its first column, on a line with at least one step and text
   after it. In cells the box's `down` (`|` in ASCII) in `indentGuide`'s rule (`border`) in the
   step's first cell, over the space and on whatever ground the cell has (a selection, the active
   line). A blank line has none, as on the web. Asked for: the box's down as the guide's glyph,
   and the step's first column as its place.
3. **Wrap.** A line longer than the text's room goes on in the rows under it, broken after the
   last space that fits, else at the room's edge (CodeMirror's `lineWrapping`, CSS's
   `break-spaces` with `overflow-wrap: anywhere`); a folded block's placeholder is never cut. Its
   number, fold mark and lint dot stand on its first row; the active line and a line mark wash
   every row of it; the ellipsis that marks a cut line is not drawn, as nothing is cut. Up and
   Down go by drawn rows, Home and End to the drawn row's ends (End before the space the row
   breaks after, so the caret stays on the row), as CodeMirror's moves do on a wrapped line; a
   caret at a break stands at the next row's start. Asked for: the break and these moves in the
   note.
4. **jq and Jinja.** Colored as sokkel-ui's stream parsers read them, their state carried from
   line to line: jq's keywords, `and`, `or` and `not` (operators), strings with `\(...)` holding
   code again, `@formats` (string), escapes, numbers, `.fields`, `true`, `false` and `null`, calls
   (function); a `$variable` and a name `def` defines keep the text's ink, as the web's highlight
   style gives `variableName` no color. Jinja by CodeMirror's jinja2 mode, step by step: `{{`,
   `{%` and their closes (tag), `{# #}` and `##` comments, a tag's keywords, `true` and `false`,
   numbers, strings and operators, and a `#` line statement to the line's end; the text outside
   the tags keeps its ink. Asked for: nothing new, only the drift closed.
5. **Every block.** `foldAll` folds, from the document's start, each line's block not inside one
   folded already, and `unfoldAll` opens them all; the caret inside a block folded stands where
   it opens. Mod+Alt+. and Mod+Alt+Shift+. are Alt chords, which a cell grid never binds
   (principle 17), so cells take Ctrl+, and Ctrl+Shift+, (Ctrl with `<`, the shifted comma on a US
   layout): the comma beside the period that folds at the caret, reported by the same terminals
   that report Ctrl+. (kitty's protocol, `modifyOtherKeys`). An app may bind the two commands to
   keys of its own (`keys`). Asked for: Ctrl+, and Ctrl+Shift+, as every block's keys in cells,
   answering c89's fifth question.
6. **The app's keys.** `keys` by CodeMirror's names (`Mod-s`, `Ctrl-Shift-k`, `F5`,
   `Mod-Enter`) stand over the editor's own, its completion's included, while the text has focus,
   as a `Prec.highest` keymap does; the find bar's fields keep their own keys. Mod is Ctrl; a
   letter with Shift is matched as the capital a terminal reports; a name with Alt or Cmd is never
   matched, as neither reaches a cell grid's part (principle 17). A press is handed to the app
   with the binding's place, the document read from the editor. Asked for: that a binding with
   Alt or Cmd is left unmatched in cells, and says so in the note.
7. **A megabyte.** Past `LARGE_DOCUMENT` (1,000,000 characters) bracket colors, indent guides,
   folding and link following are dropped, as on the web.
8. **Every match.** Left out, as c33 reads it: a selection here is one range, so Ctrl+D and the
   find bar's `all` have nothing to make.

## (c96) The code editor's documents in cells

parts/code-editor's drift lists `yamlVersion`, YAML's tags, streams and complex keys,
`resolveSchema`, `onDocument`, the shared document and the checker's narrowed choices as not built.
sokkel-tui now builds them by this reading, and asks:

1. **Choices.** A failed `anyOf` or `oneOf` says only the branch that fits the value: the one
   whose `const` (or one-value `enum`) properties match it; else, where every branch fixes one
   property the value sets to none of their values, that property's values; else the branch with
   the fewest issues, a branch of another type last. A `oneOf` more than one branch passes is one
   issue, `must match exactly one schema in oneOf`, said through `other` as the web says ajv's
   message; a choice's own issue is dropped where another is said of the same value, a "must be
   null" from a nullable branch is never said, and a pattern is not said where a format failed.
   `if` decides `then` or `else`, adding nothing of its own. Asked for: a `CodeSchemaWords` key
   for the `oneOf` that more than one branch passes, so it is translated as the other issues are.
2. **YAML.** `yaml_version` reads plain scalars by 1.2's core schema or 1.1's types (`yes`, `on`,
   `0b101`, `010`, `1_000`, `1:30`), and completion quotes a string either version reads as
   something else; tags are read past, the value under one read as it is; a `? key` is named by
   its words with their spaces made one; a stream's documents, `%` directives and `...` are read,
   the first document is the value and each is checked on its own, its issues where they are
   written. `.inf` and `.nan` stay words, as JSON has no such numbers. Asked for: nothing new,
   only the drift closed.
3. **The app's clock.** `onDocument` and `resolveSchema` wait on the web's timers (300 ms after an
   edit, 500 ms after the address last changed); a cell grid part has no timers, so
   `CodeEditor::tick` says `Document` and `Resolve` on the app's clock, at the start at once, and
   the app answers a resolve with the schema it found (or none). The editor fetches nothing.
   Asked for: the two pauses as values the contract names, as `HOVER_MS` is the tooltip's.
4. **The 2020-12 dialect.** The web checks a document that names the 2020-12 meta-schema against
   the copy ajv carries. sokkel-tui asks the app for that address like any other, and where the
   app answers none checks it against sokkel-ui's `JSON_SCHEMA_2020_12` (the meta-schema with its
   vocabularies merged into one object), carried as `json-schema-2020-12.json` under the BSD
   3-Clause License, its checker following `$dynamicRef: "#meta"` back to the root and reading
   `propertyNames` and the `uri`, `uri-reference` and `regex` formats as ajv-formats does. Asked
   for: whether the contract will ship `JSON_SCHEMA_2020_12` as a file the tokens fetch can pin, so
   every renderer reads the same copy; until it does sokkel-tui keeps sokkel-ui's.
5. **The shared document.** `SharedDocument` holds the text and one history; each editor's state
   keeps its caret, selection, folds and scroll, and takes another's edit the next time it answers
   a key or the pointer or is drawn, a caret below the edit moving with its line. A new editor
   opens at the caret the last one left. `replace` is a step to undo, `set_text` a new text the
   history does not reach (it is cleared, as a snapshot history cannot map through it). Asked for:
   nothing new, only the drift closed.

Item 4 answered in sokkel-design dc8852e (#454): the contract ships the meta-schema as
`vendor/json-schema-2020-12.json`, sokkel-ui's `JSON_SCHEMA_2020_12` written out by its `resolve.ts`
from the pinned sokkel-ui commit and held by `--check`, the same copy sokkel-tui carries; a renderer
reads it at its pinned sokkel-design commit. `resolveSchema` now says a 2020-12 document is checked
against it where the app answers none. Items 1 and 3 stay open.

## (c98) A scatter, a histogram and a box plot in cells

parts/chart's `cells` note leaves scatter, histogram and boxplot for a later round. sokkel-tui now
draws them in `ChartPanel` by this reading, keeping the pieces every kind shares (the value labels
at the plot's start, `grid-dot` across, the category axis' rule and labels, the legend that hides
what it names, the tooltip said in the status line), and asks for it in the note:

1. **Scatter.** Each point a square of two by two braille dots (the web's 7 px point in a cell of
   two by four dots), in its group's color; a cell holds one color, so where two groups meet in a
   cell the later one shows, as the web's later series lies over the earlier at 70 percent. Both
   axes are values: the y figures at the start, the x figures under the plot at its start, middle
   and end; `grid-dot` across at the top, middle and foot and down at the x axis' middle and end
   (the web's split lines on both). An axis named by `fieldNames` has its name over the plot (y)
   or under the x figures (x), in `muted-foreground`. Both start at zero unless `fit`. `value`
   sizing the points has no cell form (a dot is the least a cell draws, and a bigger point would
   cover its neighbours), so the size is said, not drawn. In ASCII a point is `status-dot`'s `*`
   a cell. Said: the group, then x and y by their axes' names (`harbor  rows 40, minutes 11`).
   Asked for: the two by two point, both axes' figures and grid, and size said rather than drawn.
2. **Histogram.** The figures counted into bins on round edges as sokkel-ui's `binsFor` cuts them
   (one more than the base-2 log of the count, from 5 to 30, or `bins`), then drawn as bars up, a
   bin a band. The web leaves 6 percent between bins, under a cell, so a bin's bars fill its band
   whole. Several groups stand side by side in the band, as grouped bars do, since a cell cannot
   lay a group at 45 percent over another; `stack` stacks them. The bins' labels are the edges
   (`10–15`, ASCII `10-15`), as many as fit. Said: `20–25  runs 24`. Asked for: the whole band
   and the groups side by side in place of overlaid.
3. **Box plot.** Up, a box a category's band, at most 5 columns (`boxWidth`'s 40 px); its cells
   between the quartiles' rows in the lightest of `shades` in the box's color (the glyph's
   coverage standing for the web's fill at 22 percent into the card, which has no resolved paint;
   in ASCII the second shade, `:`, as the lightest is the grid's dot), the median `rule-heavy`
   across it, the whisker the box's `down` from its middle to a cap at each end (the box's
   `across` over its width with `teeTop` at the high end and `teeBottom` at the low), the values
   beyond `status-dot-hollow` in its column (the web's hollow point). Along, a row a category: the
   whisker `across` with `teeStart` and `teeEnd` as its caps, the box in the shade, the median the
   heavy box's `down`, outliers hollow dots; the value figures under it as bars along. Its value
   axis fits the figures, outliers too. Where a quartile, the median and a cap fall on one row the
   later one shows: the median over the box over the caps over the whisker. Said: its spread from
   the top, as the web's tooltip lists it (`rebuild-index  High 35 min, Upper quartile 27 min,
   Median 22 min, Lower quartile 19 min, Low 12 min, Count 32`). Asked for: this reading, and the
   order in which the pieces cover one another on a short plot.

## (c99) A bullet in cells

parts/chart's `cells` note leaves bullet for a later round. sokkel-tui draws it by this reading
and asks for it in the note:

1. **Along** (the default, `horizontal` unless false): a row a category, its name at the start and
   the axis' line down after it, a blank row between categories where there is room, as bars along
   are drawn. Its bands each run from the scale's start to their end, the last drawn first, so a
   hidden band leaves the others in place as on the web. A band is a shade, darkest first (`▓`,
   `▒`, `░` from the third band back; two bands `▒` and `░`, one `░`), in the step's color or
   `muted-foreground`: the web's bands are that color at 30 down to 10 percent into the card, which
   have no resolved paint, and a shade's coverage stands for the mix as a heatmap's level does
   (C36). The figure is a bar of `bar-levels`' left eighths in its color over the bands from the
   scale's start, and the target the heavy box's `down` in `foreground` at its value (the web's
   2.5 px tick). The value figures under it at the start, middle and end. The scale runs from
   `min` (0) to `max` or the round figure sokkel-ui's `niceCeil` gives over every figure, target
   and step.
2. **Up** (`horizontal: false`): a strip of bands a category, at most 5 columns (the web's 44 px),
   the bar in its middle a column of band in from each side (the web's 16 px in 44), in
   `spark-levels`, and the target `rule-heavy` across the strip.
3. **The legend** names the figure, the target where there is one (`Target`, its swatch in
   `foreground`) and each band with a label, a band's swatch being its own shade in its ink, so
   the legend stays the key at every depth.
4. **Said:** the category, the figure and the target (`juniper  imported 91.5, Target 90.0`).

Asked for: the bands as shades by their order, the bar and the tick over them, and a band's
swatch as its shade.

## (c100) A range, a fan and a stream in cells

parts/chart's `cells` note leaves range, fan and stream for a later round. sokkel-tui draws them in
`ChartPanel` by this reading and asks for it in the note:

1. **Range.** Per series its band from the low to the high, a column a step of the categories
   joined straight (the web's area between two lines), each covered cell the lightest of `shades`
   in the series' color: the glyph's coverage standing for the web's fill at 18 percent, which has
   no resolved paint. The middle is the series' braille line through it, its cells on the panel's
   ground so the line reads as a gap in the shade. The value axis fits the figures (`scale`).
   Said: `10  harbor 29 min (19 to 42 min)`, the low without its unit as the web writes it.
2. **Fan.** Its bands from the outermost in, each a shade deepening inward (`░`, `▒`, then `▓`), as
   the web's opacity deepens from 12 to 22 percent; the median its braille line, drawn from the
   last figure of `history` where the forecast starts (`bridge`); the history a braille line and
   the points (`points`) squares of two by two dots, both in `foreground`; `marks` dashed down
   with their labels. One fan's legend names its median, each band (its swatch its own shade) and
   Observed; several fans' name each fan and Observed once, as sokkel-ui's `fanLegend` does, and
   hiding one hides its part. Said: `10  Median 50, 5-95 40 to 60, 25-75 46 to 54, Observed 55`.
3. **ASCII.** The lightest shade (`.`) is the grid's dot there, so bands start at `:`, as a box
   plot's box does (c98).
4. **Stream.** Each column a step of the categories joined straight, the shown series' figures
   stacked as segments of `spark-levels` eighths about the plot's middle, the widest column
   filling the plot (the web's theme river), each boundary inside a cell drawn as stacked bars draw
   it (C36); without color each series its shade. The category axis under it; the web's value axis
   has no figures, so none are drawn. Said: each series' figure at the category.

Asked for: the bands as shades by their depth, the line through them on the panel's ground, the
truth in `foreground`, and the stream as stacked eighths about the middle.

## (c101) A two-axis chart, linked panels and a candlestick in cells

parts/chart's `cells` note leaves dual, linked and the candlestick for a later round. sokkel-tui
draws them by this reading and asks for it in the note:

1. **Two axes** (`dual`). Each series a layer (`layers`; by default the first bars on the start's
   axis and the rest lines on the end's): bars up in their band as grouped bars are, lines in
   braille through the bands' middles (a dashed series dashed), each on its side's axis from zero.
   The start's figures and grid as every kind's; the end's figures after the plot at its top,
   middle and foot, without a grid (the web keeps the start's). Said: each series with its side's
   unit (`Wed  runs 130, failure rate 17 %`).
2. **Linked panels.** A panel a shown series, stacked on one category axis: its name in a row over
   it in `muted-foreground` (the web's axis name over each panel), its own value axis from zero
   with its figures at its top and foot and the grid across its top, its rows its share of the
   plot by `weight` (at least two). A line in braille, an area as eighths up from zero, bars in
   their band; a hanging panel (`hang`) runs from zero at its top, its bars starting at the top
   and ending inside a cell by the ground's block over the bar's color, as a bar below zero ends.
   The categories under the last panel; a hidden series drops its panel. Said: each panel's figure.
3. **Candlestick.** A category's band, its candle one column in the middle (the web's 14 px is
   under two): the wick the box's `down` from the high's row to the low's, the body from the open
   to the close in `spark-levels` eighths over it (at least an eighth), in the rise's tone or the
   fall's (`colors` for the words, else `good` and `critical`, `candleRise` and `candleFall`). Without
   color the fall takes the second of `shades` (`+` in ASCII), in the bodies, the volume and the
   legend, so the two still part.
   OHLC bars (`ohlc.style` bars) are the wick with the open's tick (`across`) a column before at
   its row and the close's a column after. The moving averages braille lines in the palette's
   order. The volume a panel a quarter of the rows (at least two) under the candles, its name in
   the row over it, its top figure and zero at the start, each bar in its candle's tone: the web's
   45 percent into the card has no resolved paint, and its own panel keeps it apart. The value
   axis fits the figures shown. The legend is Rise, Fall and each average. Said: `4  Open 46,
   High 49, Low 38, Close 41, Average 3 45, runs 131`.
4. **Zoom.** The linked and candlestick zoom (a slider under the last panel, a drag across a
   panel, Ctrl and the wheel) is not drawn: a slider of two handles under a plot reads in cells as
   a range on a ruler, but the keys that move a window over the categories have no reading yet.
   Asked for: whether the zoom in cells is the window's two ends as a slider's thumbs (the arrows
   moving the one with focus, PageUp and PageDown the window whole), or left to the app. Either
   way the chart draws the window it is given: `ChartPanel::zoom` (`ChartZoom`, in percent or by
   the first and last category, as `zoom` sets it) draws and says the categories in view alone,
   each value axis fitting the figures in view and the moving averages read from the closes
   before the window too, the app moving it; the slider waits for this answer.

Asked for: the end's figures without a grid, a panel's name row and its own axis, the candle in one
column with its wick and body, the volume in its candle's flat tone, and a reading of the zoom.

Answered in sokkel-design dc8852e (#454): the zoom in cells is the window's two ends as a
slider's thumbs in a row under the last panel (the axis in `rule`, the window `rule-heavy` in
`primary`, each end `status-dot` in `ring`), each end a Tab stop after the legend; the arrows move
the end with focus a category, PageUp and PageDown the window whole by its own width, Home and End
the end to the axis's first or last category; where the terminal reports the pointer, a drag on an
end, on the window or across a panel, and Ctrl and the wheel. The status line says the window
(`Mon to Fri`, `words.to`); the app holds the window the chart hands it. The same round settled the
calendar in cells (chart's cells note): a heatmap of days in `shades` in `colors.value`'s token, one
month a wall calendar (a day four columns, its date then two of its shade), more months their weeks
across (a day two columns, one where they do not all fit).

## (c104) A track's motion between reports in cells

parts/track-layer's note (c17) draws a track where the app reports it. sokkel-ui's track layer moves
it between reports, frame by frame: a track with a speed and a heading goes on along its heading at
its speed for at most `coast` (a minute) and settles onto each new report over `blend` (a second),
easing out and never moving back (one drawn ahead of its report waits for its course to reach it,
unless it is further ahead than it could have run in a coast); any other track glides from where it
was drawn to its new report over `transition` (600 ms); with motion reduced nothing moves but to
where it was reported. sokkel-tui now reads it the same way (`TrackMotion`), the course reckoned on
the sphere as sokkel-ui's `plotCourse` and `follow` reckon it:

1. **The clock.** A terminal has no frame clock: the app hands each report with the time on its
   clock (`report`) and asks where the tracks are drawn at its now (`tracks`), drawing what that
   gives with the layer, as the code editor's hover is told by the app's clock (c90). While a track
   has not come to rest (`resting`), the app draws a frame each `motion-fast`, as a spinner turns.
2. **A cell a step.** The symbol stands in the cell its drawn position falls in, so it moves a cell
   at a time when it crosses into the next: at a panel's zoom a vessel takes seconds to minutes a
   cell, an aircraft less. The web's quarter pixel before the map is told has no reading in cells.
   The leader turns with the heading as it settles, in its eight ways.
3. **The trail.** Once a track has gone on past where its report put it, its trail runs on through
   that point to where it is drawn, as the web's head line does, a `grid-dot` a cell.
4. **Reduced motion.** A terminal reports no `prefers-reduced-motion`; the app says it
   (`reduced_motion`), as the alert ticker's is.

Asked for: the note's reading of motion (the app's clock, a cell a step, the trail through the
report), and whether the contract names how a terminal app learns that motion is reduced (a
setting, or an environment variable every renderer reads alike).

## (c105) The problem's technical row under the pointer in cells

c11 left the technical row's hover undrawn: the web washes the row in `hover` (its Unfoldable's
`hover:bg-hover`), and `unfoldable.base.hover.row` is resolved flat over the page, the card, the
popover and the sidebar, not over the problem box's tint (`critical/6`, `warning/6`), which a cell
cannot mix (principle 20). sokkel-tui now draws the row under the pointer by its ink: the chevron
and words.technical in `foreground` where they rest in `muted-foreground`, the box's ground kept, as
the code editor's fold mark takes `foreground` under the pointer. It reads at every depth with
color; without color nothing changes, as no hover is relied on (e, 1). Asked for: a `flatOn` for
`problem.base.<rest|warning>.box` on `unfoldable.base.hover.row`, so the web's wash can be drawn
over the box, or this ink as the cells note's hover.

## (c107) The video parts' keys in cells

The keyboard of parts/camera-control, parts/detection-timeline and parts/picture-zones, as their
specs and cells notes have had it since sokkel-design 6941523, now drawn in sokkel-tui as sokkel-ui
reads it:

1. **Home on the pad.** Home on the focused pad sends the camera home (`CameraEvent::Home`), as the
   home button does. `CameraControl::home(false)` stands for an app with no `onHome`: the home
   button is off and no stop, and Home does nothing, as the web disables the button. Enter or Space
   on a zoom button zooms while its presses keep coming and stops 500 ms after the last or at a
   reported release, as the note reads every hold; while the pointer holds a control the keys wait
   for its release, as the web's do.
2. **The playhead as a slider.** Tab reaches the playhead before the spans (with seeking, where a
   lane is drawn); the arrows step (`step`, a second by default), Shift with an arrow a tick of the
   axis where the terminal reports the Shift, PageUp and PageDown ten steps, Home and End the ends,
   held inside the video. Its column is in reverse video in each lane's row while it has focus, at
   the start where no time is given (the web's slider stands there). A press on a lane seeks and
   puts focus on the playhead, so the keys go on from there. The status line says
   `words.position` and the time shown (`Time shown: 0:40`).
3. **The zones' names as one stop.** With `selects`, while not drawing, Tab reaches the names as
   one stop, on the zone the arrows last reached, else the picked one, else the first; the arrows
   move along the zones in the order given, stopping at the ends, Home and End to the first and the
   last, Enter or Space picks or lets go; the handles follow it in Tab order. Keyboard focus on a
   name is `focus-ring-start` and `focus-ring-end` in the focus ring's flat color in the columns
   beside its chip (the columns the names keep apart), the chip in reverse video without color;
   the status line says `words.zones` and the zone's name. A name left out for want of room shows
   no focus; the status line still says it.
4. **The drawing cursor.** As the draw piece says: a cell in reverse video, in the middle cell at
   the start, moved a cell by an arrow (five with Shift, or PageUp, PageDown, Home and End), kept
   inside the picture, standing on each point a press adds; Enter places a point at its cell's
   middle, and on the last point's cell finishes. Before the picture is drawn a step is a
   hundredth. The status line says `words.cursor` as it moves and `words.placed` as Enter places a
   point, where the web's live region says them, and the hint's words until then.

Asked for: in parts/picture-zones' cells note, the focused name's look (the ring beside its chip,
reverse video without color), and whether the focused name is placed first so it is never left
out; in parts/detection-timeline's, the focused playhead's column at the start where no time is
given.

## (c108) The code editor's reveal, its language's words, a pattern across lines and Ctrl+D in cells

parts/code-editor's drift lists `reveal`, `languageWords`, Ctrl+D and a pattern across lines as not
yet built. sokkel-tui now builds them by this reading, and asks:

1. **Reveal.** A cell grid part is drawn each frame, so `reveal` is a call, not a prop:
   `CodeEditor::reveal` takes a `Reveal` (a whole line; columns on it from 1, the end past the
   last, a problem's line and columns as they are; bytes of the document from 0; a JSON or YAML
   value's path, selected with its key, as sokkel-ui's `pathRange` selects it; a path that reads
   nothing falls back to a line given with it), selects it, opens a fold the caret lands in, gives
   the text the focus (the find bar keeps its words) and brings the range's start to the middle of
   the view at the next frame, no further than the document's last row stands at the foot, as
   CodeMirror's `scrollIntoView` with `y: 'center'` stops. Calling it again goes there again, as
   the web's new object does. Offsets are bytes, as a Rust app counts a string; the web's are UTF-16
   units. Asked for: the call as the cell grid's reading of the option, and whether `offsets`
   should name the unit each renderer counts.
2. **The language's words.** With `language_words` (on, as `languageWords` defaults), jq's
   built-in filters, their arguments beside them and what each does in the status line while it
   is chosen, then its keywords, are offered at a name outside strings and comments and not after
   `.`, `$` or `@`, after the app's completions and without a word whose label the app gives, as
   sokkel-ui's `completeJq` and `offer` merge them. The line variant offers them too, as the web's
   does. Asked for: nothing new, only the drift closed.
3. **A pattern across lines.** The query is matched as CodeMirror's `RegExpCursor` matches it: a
   pattern that can match a line break (`\s`, `\W`, `\D`, `\n`, `\r` or `[^`) across the whole
   document, `^` and `$` at each line's ends, any other a line at a time; a match across lines is
   drawn on `searchMatch` in each line's part of it, the line break between not drawn. Patterns
   are read by fancy-regex, so lookarounds and backreferences match as ECMAScript's do; a pattern
   without them runs on the regex crate, in time linear in the text, and one with them gives up
   past a million steps back, finding nothing more. `\d`, `\w` and `\b` (and `\D`, `\W`, `\B`)
   read ASCII, as ECMAScript's do without the `u` flag CodeMirror leaves off (fancy-regex has no
   `(?-u)`, so the classes are written out). The query's and the replacement's `\n`, `\r`, `\t` and `\\` are the characters
   they name, as CodeMirror's query unquotes them, so plain words and a replacement can hold a
   line break; `$1` and on take the longest run of digits that names a group, the rest kept as
   written. By word follows CodeMirror's test: at each end of a match a word stops or starts.
   Asked for: nothing new; the drift's pattern across lines is closed.
4. **Ctrl+D.** As the cells note reads it (c95): with nothing selected the word at the caret is
   selected; with a selection its next occurrence after it, round the document's end and a whole
   word where the selection is one, is brought into view, the selection kept, and the next key
   brings the caret back, as the wheel's view is kept. Asked for: nothing new.

What stays out: selecting every match, which one selection range has nothing to make. The 2020-12
meta-schema where the app answers none, left out here at first, is now checked against
sokkel-ui's copy (c96, item 4).

## (c109) A slide's stage, its large type and its figure in cells

The presentation parts (parts/slide, title-slide, statement-slide, quote-slide, kicker) have no
`cells` note. sokkel-tui builds them in preview by this reading, and asks:

1. **The stage.** A slide is drawn on the largest 16:9 the room holds, a column 8.4 px and a row
   twice as tall (so `cells::picture_rows`), centered in what is left. Its lengths are read on a
   1024 by 576 px canvas laid over the stage's cells, so the 48 px padding, the gaps and the
   overlays' insets grow and shrink with the stage as the web's `cqw` units do: across, a length
   is `round(px * columns / 1024)` and at least one; down, under 12 px it is no row and from 12 px
   at least one. A slide wears the dark scheme in either, as the web's stage does, on
   `deck.base.rest.stage`.
2. **Large type.** A cell has one size. The headline is the page title's role (bold) in
   `slide.base.rest.headline`, balanced over its rows as `text-wrap: balance` balances it (the
   narrowest width that keeps the row count), and a title or statement is held to three quarters
   or four fifths of the frame as the web's `max-inline-size` holds it. The subtitle and detail
   are the page role in `terminal-muted`. The kicker is the eyebrow role in capitals in
   `kicker.<tone>.rest.container`'s ink, cut with an ellipsis.
3. **The figure.** StatementSlide's figure is drawn in a block-figure font of sokkel-tui's own:
   each digit and `.`, `,`, `%`, `+`, `-`, `:`, `/` and space a 3 by 5 dot glyph drawn in half
   blocks (`▀`, `▄`, `█`), three rows tall and three columns a glyph with a column apart, in the
   statistic role and `statement-slide.base.rest.figure`'s ink. A figure holding any other
   character, one wider than the frame, or any figure in ASCII is drawn as its words, one row.
   Proposed for glyphs.json: the font as `figure-glyphs`, a glyph's five rows of three dots, so
   every cell renderer draws the same digits.
4. **The quote mark.** Two rows of half blocks (`▄▀ ▄▀` over `██ ██`) in the figure's ink, `"` in
   ASCII; the words in the label role, the name bold and the role muted on one row after it, the
   role wrapped to the next row where the row is too narrow.

Asked for: a `cells` note for each slide saying the stage and canvas reading above, and the figure
font in glyphs.json.

## (c110) Step tiles and the comparison's panels in cells

parts/steps-slide and parts/comparison-slide, as sokkel-tui reads them:

1. **Step tiles.** A tile is a row of reverse-video number cells: the number with a column each
   side, at least 56 px (44 px a size down from five steps) of the canvas wide, its text after it
   24 px (20) on in the label role. Done steps stand on `steps-slide.base.rest.tile` (the raised
   tile), the current on `steps-slide.base.current.tile` (the accent), steps to come in the tile's
   and text's `faded.later` forms, or with `later` hidden not drawn, their rows kept so the list
   does not move. Without color the current tile is reverse video and steps to come dim. The rows
   between steps go first when the stage is short.
2. **The comparison.** Two equal panels on `comparison-slide.base.rest.panel`'s flat ground, 24 px
   apart with the arrow's 48 px between: a light rule ending in `arrow-right` in the arrow's ink,
   on the panels' middle row. The after panel's bar is a column of `bar-levels`' half block down
   its start edge in the bar's mark; the before label is the eyebrow in `terminal-muted`, the after
   label a primary kicker. In a deck the after panel and the arrow come in at the second step; the
   before panel holds its place.

Asked for: the tile's width in columns and the bar's glyph in a `cells` note.

## (c111) The picture slide and the lower third in cells

1. **The picture.** A terminal draws no picture of its own: with `drawn` the app draws it in the
   stage's cells and the slide leaves them; without, the stage shows the alt text centered in
   `terminal-muted` in a rounded frame of `terminal-faint` on the canvas's padded frame, so the
   slide still says what it shows. `fit` (cover, contain) is handed to the app.
2. **The lower third.** A card at the picture's lower start corner, 8, 12 or 24 px in by size,
   on `lower-third.<tone>.rest.container`'s flat ground: a column of half blocks in its mark down
   the start edge, the kicker as a capital eyebrow in the tone's ink, the headline in the label role
   in `lower-third.base.rest.headline`, balanced; at most three quarters of the picture wide from
   lg. Over a deck it stands above the rows the deck holds at its foot (progress, captions). Its
   span shows it while the media's position is in `[start, end)`; `open_change` tells the app once
   as it comes and goes. There is no slide-in: motion between layouts is not drawn (e, 3).

Asked for: a `cells` note on both, the alt text's frame as the picture slide's reading without a
picture.

## (c112) The chapter badge's segments in eighth blocks

parts/chapter-badge at the picture's upper end corner, 12 px in, on its container's flat ground:
the count (the number bold in `chapter-badge.base.rest.count`, ` / n` muted), the chapter's title
as a capital eyebrow in the tone's ink from lg, then a row of segments. Each chapter takes its
segment and gap as the size and width give them in px (16 and 4 at md from lg) as whole cells,
the segment drawn in left eighth blocks of the cells' share,
so a gap narrower than a cell still shows: played chapters in `terminal-foreground`, the playing one
in the tone's mark, those to come on `chapter-badge.base.rest.segments`. Without color the
playing segment is a whole block (`@` in ASCII) and those to come the light shade. Before the
first chapter starts no badge is drawn. The status line reads `chapterOf` with the title.

Asked for: the segment widths in cells and the eighth blocks in the `cells` note.

## (c113) The deck in cells

parts/deck, as sokkel-tui reads it:

1. **Stage and foot.** The stage at the top of the deck's room (letterboxed in the middle when the
   app gives it the whole screen); the progress line on the stage's last row, `heavy-rule` in
   `deck.base.rest.progress`'s mark up to the stop and its ground after (without color the way to
   go a light rule); the controls under the stage on the page: ghost icon buttons for previous
   (`chevron-left`) and next, the count `3 / 8`, captions, presenter and fullscreen
   (`maximize-2`, `minimize-2`). The captions and presenter glyphs (`▭`, `◫`; `C` and `P` in ASCII)
   are sokkel-tui's own: proposed for glyphs.json as `captions` and `presenter`.
2. **Fullscreen.** A terminal app owns its screen; `f` asks the app (`Fullscreen(bool)`) to give
   the deck its whole room, the controls dropped and presses on the stage's start third going
   back, the rest on.
3. **Keys.** The arrows, PageUp and PageDown, Space (Shift+Space back, where the terminal reports
   the Shift: most do not), Home and End; `f`, `p` and `c`; nothing with Ctrl or Alt. The focus
   ring is not drawn round the stage (it is the whole screen); the status line says the stop.
4. **Timed.** With cues and the app's position the stop is the cue in force; a key asks the app
   to seek to the cue it lands on (`Seek`), and `follow` tells the app once as a cue moves the deck.
5. **Captions.** The caption in force, in `caption-white` on the stage, centered, at most 85% of
   its width and two rows, a row above the progress line; `c` turns them off.
6. **Presenter.** From 91 columns (768 px) the stage at two thirds with the aside beside it, under
   it stacked: Next slide (a small stage of the next stop, or a dashed box saying the deck ends),
   Notes (or No notes), and the facts (slide and step of, Elapsed and the time the app's clock
   says has passed), wrapped as pieces at the aside's foot.

Asked for: a `cells` note with the reading above, and the two glyphs.

## (c114) The deck player without its audio element

parts/deck-player plays its narration in an audio element. A terminal plays no sound: the app
plays the narration, and the deck player follows it. sokkel-tui builds the cue-following part:

1. The player is a timed deck at the app's position with seeks on, and keeps the narration's
   clock itself while `playing`: `advance` moves the position by the frame's milliseconds, stops at
   the duration and returns the deck's `follow`, so a cue that moves the deck is told once.
2. `k` (as video players have it) and a press on the play button play and pause, told to the app as
   `Playing(bool)` to start or stop its audio; a key that seeks moves the clock with it.
3. Under the controls a narration row: the play or pause ghost button, `Narration` muted, the time
   `0:42 / 3:10`, and the app's waveform as `spark-levels` (a heavy rule without one), the
   primary ink up to the position.

Asked for: the spec to say the audio element is the renderer's, so a cell renderer that hands
the sound to its app follows the same cues; and `k` as the play key in the `cells` note.

## (c115) The map layers' washes, glows and flow in cells

zone-layer, coverage-layer and link-layer have no `cells` note beyond sixteen colors' `mapWash`,
and sokkel-tui draws them by c17's reading. What keeps the three partial is what c17 asked for and
the contract has not answered, and what the specs gained since (the primary tone in ddc42fe,
`group` in ef82694, the flow and the glow in d8efe36). Each is either a blend a cell cannot draw or
a paint with no resolved color, so sokkel-tui asks for a reading rather than drawing a guess:

1. **A toned area's wash.** A zone's solid fill (the tone at 18, 24 under the pointer, 30
   selected) and a cone's (the tone at 28) are painted as `muted-foreground/18` and the rest with
   a note "in the tone token", so only the plain tone's flat form is resolved. sokkel-tui lays the
   plain one in 24-bit and 256 colors and lays none for a toned area, its edge and hatching
   carrying it. Three readings:
   - **a.** Each tone a variant, as C28 settled for picture-zones: `zone-layer.<tone>.<state>.fill`
     and `coverage-layer.<tone>.rest.cone` for friend, hostile, neutral, unknown, pending and
     primary, their `flat` forms over `card`. A color the app gives in `colors` has no flat form
     and its area lays no wash, as `appColor` reads an app's color.
   - **b.** The plain tone's flat wash for every tone, the edge in the tone, as C10 settled a
     track color's washes in `primary`'s forms.
   - **c.** No wash for a toned area at any depth, `mapWash`'s sixteen-color reading made the rule.
   Recommended: **a**, so a hostile zone reads as one at a glance on a 24-bit terminal, and the
   tones are six tokens with no blend left to the renderer.
2. **A cone's fade over its bands.** `bands` (6) fade the wash out with distance, each band less;
   the count is the app's, so no band but the nearest has a resolved color. sokkel-tui draws the
   whole cone in the nearest band's flat wash. Asked for: that reading in coverage-layer's cells,
   one wash whatever `bands` says, since a cell cannot fade.
3. **Glows, halos and casings.** A zone's glow, the selected zone's 5 wide halo in `card`, a
   link's casing 2.5 wider in `card/80` and the sweep's phosphor glow behind its beam are blurs or
   lines under a line, below a cell. Asked for: the three notes to say they are not drawn in
   cells, and that a layer drawn without them is built, as principle 21 says of a pulse drawn
   still. The sweep's beam stays a light line in the sweep's tone, turning on the app's clock.
4. **Widths.** An edge's 1.5, 2 and 2.5 and a link's `width` are a cell's line: light at rest, the
   heavy box under the pointer and selected (c17, 1). Asked for: that reading in the notes, and
   `width` not read in cells.
5. **The flow.** Light running along each link by its `rate`, brighter the busier, the other lines
   stepping back to 30 percent. The brightness and the step back are blends; the running is not.
   sokkel-tui's reading: each link one to three comets by its rate (as sokkel-egui counts them),
   each a run of two cells of the heavy box in the tone's ink moving a cell at a time along the
   link's stepped cells on the app's clock, faster the busier, each link starting at its own
   point drawn from its id; the other lines drawn as they are; held 1.2 seconds in while motion
   is reduced, as the web holds it. Asked for: that reading, or the flow left out in cells as the
   live pulse is drawn still (C15). sokkel-tui has not drawn it: a link's `rate` is a field
   `Link` lacks, and adding one breaks code that builds a link field by field, which moves the
   release train; it waits for this answer to change `Link` once.
6. **Opacity.** The whole layer's `opacity` is a blend. Asked for: in cells a layer is drawn whole
   at any opacity above 0, and not at 0.

Not asked here, since they need no reading: the primary tone (`primary` for an edge, a line, a
ring and hatching), `colors` (an app's color as each ink, `appColor`'s reading in sixteen colors)
and `group` (a press on any feature of a thing selecting all of them). sokkel-tui draws them with
the flow's change to `Link`, `Zone` and `Cone`, so the three structs change once.

Answered in sokkel-design dc8852e (#454), as recommended: 1, reading a, a variant per tone
(friend, hostile, neutral, unknown, pending, primary) with its flat forms over `card`,
`zone-layer.<tone>.<state>.container` (fill as ground, edge) and `coverage-layer.<tone>.rest.container`
(the nearest band and the edge), the plain tone staying in `pieces`; a color the app gives lays no
wash. 2, one wash whatever `bands`. 3, glows, the halo, the casing and the sweep's glow not drawn
in cells, and a layer drawn without them built (principle 21). 4, widths as light and heavy box
lines, `width` not read. 5, the comets as read here, the other lines drawn as they are. 6, the
layer whole above 0 and not drawn at 0. Each in the layers' `cells` notes. Changing `Link`, `Zone`
and `Cone` for the primary tone, `colors`, `group` and the rate is a breaking change: the release
that carries it moves the train to the next minor.

## (c116) The rail's sentence title column and the fold button's state in cells

sokkel-tui draws the rail's four options for an app's own list (sokkel-design 299cb89 and
e0418b3) as `cells.pieces` reads them, with two readings the note leaves open:

1. **The sentence title's column.** `sentenceTitle` says "from the entries' icon column (one
   column further in than a caps title)". In sokkel-tui the caps title and the entries' icons
   both stand at the rail's second column (the first holds the bar and `focus-mark`), so the two
   halves of the sentence point at different columns. sokkel-tui follows the first half and the
   anatomy ("level with the entries' marks"): the sentence title starts in the icon column, the
   same column as a caps title. Asked for: the parenthetical dropped, or the caps title's column
   named in `groupTitle` if it is meant to stand a column before the icons.
2. **The fold button's state in words.** `foldButton` says the status line names the parent and
   whether it is open (principle 23), but `words` has no word for open or folded. sokkel-tui
   writes the label and the chevron of its state (`chevron-down` open, `chevron-right` folded),
   as the chevron would stand at the row's end. Asked for: that reading in the note, or two words
   (`rail.open` "Open", `rail.folded` "Folded", say) to say instead.

Answered in sokkel-design dc8852e (#454): 1, the parenthetical is dropped; the sentence title
stands in the entries' icon column, the column a caps title starts in too. 2, not the chevron: a
glyph gives a reader a symbol, not a state, so the status line says the parent's label and what
Enter does to it in the catalog's words, `foldingRail.unfold` (Unfold) while folded and
`foldingRail.fold` (Fold) while open. The rail is recorded partial until it says them.

## (c117) A tip in a frame with no foot

sokkel-design 75068b4 (#453) made the foot optional: a frame with no foot draws no strip and no
foot row, the content reaching the window's bottom edge. sokkel-tui draws it so. A terminal says a
focused control's tip, a disabled control's reason and a field's issues in the status line's note
(principle 23), so a frame with no status line still needs a place for them. sokkel-tui draws a
status line over the content's foot rows (`spacing-shell-foot`, its rule row at regular) while
there is something to say, as a layer over the page, under the panel's sheet, the drawer and
the dialogs: the page keeps its rows and its place, and a tip that ends gives the rows back. A
waiting key sequence's note is said the same way.

Asked for: that reading in principle 23 (or in patterns/shell's `cells` note), or another place
for the tip in a frame with no foot.

Answered in sokkel-design ac60d13 (#466), decision 13: accepted, in principle 23 and patterns/shell's
`cells` note. With no foot, what the status line would say (a focused control's tip, a disabled
control's reason, a field's issues, a key sequence's note while it waits, what a move said) is said
in a status line over the content's foot rows (the rule row at regular, then its row) while there
is something to say, over the page and under the panel's sheet, the drawer and the dialogs; the page
keeps its rows and its place. The shell stays recorded built. The same round recorded the markdown
view partial for sokkel-tui as of 614ade1: a part whose marker stands in a sentence is not drawn
(where a part cannot stand among a line's words it goes under its block), and allowed HTML drops
every tag and keeps every word, a script's and a style's included, where the spec drops a script
and a style with their content and draws what the sanitizer keeps in markdown's own looks.

## (c118) The progress cell's quiet pieces

progress-cell's `cells` note draws a quiet cell's pieces each in its faded form. The resolved
paints give `faded.quiet` for rest's track, indicator and count only; good, done, zero and failed
have none, and a cell has no opacity to fade them by. sokkel-tui draws a piece with no faded form
in its state's own color with the terminal's dim attribute, which keeps its hue as the web's
opacity does. Asked for: `faded.quiet` resolved for every state's piece, or that reading in the
note.

## (c119) The refresh control in cells

refresh-control has no `cells` note. sokkel-tui reads it as its button group: one row, the
updated words in the help role and `muted-foreground` (left out below `updatedFrom`, 76 columns,
as the app gives the window's width), a column, then the group: ghost buttons touching, their
dividers in the group's `border`, `edge-start` and `edge-end` in the group's edge at its ends.
Refresh is `rotate-cw` (glyphs.json holds no `refresh-cw`; nf-cod-refresh is its Nerd Font form);
a glyph cannot turn in a cell, so while refreshing the spinner's frames stand in its place, as a
busy button's do. The pause is sokkel-tui's own pause glyph (`‖`, ASCII `=`, glyphs.json has no
`pause` icon) and `play` while paused, pressed while paused. The interval is its words and
`chevron-down` in `muted-foreground`, its words in `muted-foreground` while paused. The menu is
the dropdown menu at the interval's end, at least 17 columns (144 px), its intervals radio rows
closing on a choice. Each button's name is said in the status line while it has focus (the
interval's as `Refresh every: 30s`), the cells form of its title. Asked for: a `cells` note
reading so, and `pause` and `refresh-cw` in glyphs.json's icons.

## (c122) The dashboard row in cells

`parts/dashboard-row` has no `cells` note. sokkel-tui draws it so:

- The head is one row (28 px). The toggle is padded a column at each end, as an unfoldable's row
  is, its pad columns holding `focus-ring-start` and `focus-ring-end` in `ring` while it has
  keyboard focus (the web's outline round the toggle); then `chevron-down` while open and
  `chevron-right` while collapsed in `muted-foreground` (the quarter turn), a column, the title in
  the body role (`text.sm` at 450 is not bold in a cell), and while collapsed the count a column
  after it (`dashboardRow.panels`) in `muted-foreground`. The toggle narrows before the rule: the
  title is cut with the ellipsis first, the count kept.
- A column after the toggle, `rule` in `border` (the rule's ground drawn as the glyph's ink) to a
  column before the actions, which are the app's in the columns it asks for.
- The grid starts on the row under the head: 6 px is no blank row by `cells.rules`. A dense grid
  draws as any grid (dashboard-grid's `cells` note already says so).
- Hover puts the toggle's words in `foreground`; with no color the ring's glyphs still show focus.
- The status line says the title, and the count while collapsed, while the toggle has focus.

Asked for: that reading as the part's `cells` note.

## (c123) The variables bar in cells

`parts/variables-bar` has no `cells` note. sokkel-tui draws it so:

- A chip is one row: `density.control-sm` is a row, and below md a finger's height is still a row.
  The label stands on `secondary` padded a column each side, in `muted-foreground` in the body role,
  with `edge-start` in the chip's `border` edge in its first pad column. The label's 1px rule is the
  meeting of `secondary` and the control's `field` ground: a cell has no hairline down, and a
  glyph there would take a column of the label's.
- A select is the bare trigger on `field`: a column, the chosen label, a column, `chevron-down` in
  `muted-foreground`, then the chip's end pad column with `edge-end`. Its least width, 96 px, is 12
  columns from its first column to the chip's end. Its focus ring is inset
  (`variables-bar.base.focus.select`): `focus-ring-start` and `focus-ring-end` in `ring` in the
  select's first column and the chip's end column. The choices are the select's popup under the
  select, its rows lined up with the chosen label (`alignItemWithTrigger` off).
- A toggle is a column, the small switch (`spacing-switch-width-sm`, 3 columns) and the chip's end
  column; its focus the switch's own ring in those two columns. A press anywhere on the chip turns
  it, the label being the switch's.
- Chips stand a column apart (6 px) and wrap onto the next row. The end's controls are the app's in
  the columns it asks for, a column apart, at the end of the last line, or on a line of their own
  where they do not fit after the last chip.
- Tab goes through the variables in order, then on to the end's controls; the status line says a
  focused select's label and its choice (`Project: harbor`), a toggle's label.

Asked for: that reading as the part's `cells` note.

## (c124) An arranged dashboard's outline, palette, end and aim in cells

`parts/dashboard-arrange` has no `cells` note; C35 read the head's tools into dashboard-panel's.
sokkel-tui draws the rest so:

- **The outline.** A dashed outline 2 px outside a panel is no cell, and panels stand a column and
  a row apart at regular only (none at compact). The place's outline is the panel's own box drawn
  dashed while arranging: `dashed-across` and `dashed-down` with the box's corners by
  `radius-surface`, in the outline's color (`border-strong`). A panel carried by the keyboard is
  faded whole, every cell in `faint` and dim (as asset-grid's dragged tile is), the cells form of
  its place at 40 percent.
- **The palette.** Over the grid, a blank row under it at regular (12 px) and none at compact. A
  widget is one row (32 px) on `card`, `edge-start` and `edge-end` in `border-strong` in its pad
  columns (10 px), its icon in `muted-foreground`, a column, its label in the body role; a column
  apart (8 px), wrapping. Hover is `hover`'s flat ground; keyboard focus `focus-ring-start` and
  `focus-ring-end` in `ring` beside it. Its title (`Add {widget}`) is said in the status line on
  focus.
- **The end.** Three rows across the grid (56 px): a dashed box in `border-strong` with `plus`, a
  column and `words.end` centered in `muted-foreground`; aimed, the edge in `primary`, the ground
  `primary/5`'s flat form, the words in `foreground`.
- **The aim.** `box.heavy`'s `down` in `primary` the panel's rows tall, in the column before the
  panel or after it (the column between panels; 6 px outside reads a column), by which half the
  pointer is over. glyphs.json has no glyph named for a landing line down; a `drop-line-down`
  (`┃`, ASCII `|`) is asked for.
- **The keyboard.** Enter or Space on a grip picks its panel up; the arrows move the aim a place,
  Space or Enter put it down and `moved` is said; Escape puts it back. A widget's Space picks it up
  at the end; Enter adds it at the end. A drag on a grip still carries the panel over the others
  live (C35), so no preview card follows the pointer: the grid moving is where it lands.

Asked for: that reading as the part's `cells` note, and the glyph.

## (c125) Dashboard edit mode in cells

The edit buttons are parts/button at sm in the page header's actions: Edit (outline), and while
editing Reset (ghost; shut with `isDefault` as its reason, said in the status line on focus),
Cancel (outline) and Done (default, `check` before its words). glyphs.json has no pencil (Edit's
icon) and no turning-back arrow (Reset's, `rotate-ccw`): sokkel-tui draws Edit and Reset as their
words alone. The draft is plain data (`DashboardEdit`): Done hands the edits back to save where
they differ from the kept layout, Cancel throws them away, Reset puts the default in the draft.
The web's held layout while a save settles is the app's: it keeps what Done gives back.

Asked for: `pencil` and `rotate-ccw` in glyphs.json's icons, with their Nerd Font forms.

## (c126) The sub navigation column in cells

sokkel-design's sub-nav has no `cells` note. sokkel-tui draws it (`SubNav`) as the rail's cells and
`cells.rules` read the rest of the frame:

1. **Widths.** px to columns (`cells.pxPerColumn`): 240 is 29, 192 is 23, 400 is 48; an arrow's
   16 px step is two columns, `foldBelow`'s 96 px is 11. The column's last column is its edge.
2. **The edge.** As the rail's: `scroll-track` in the column's `border-strong` edge at rest, and
   `scroll-thumb` in `primary` (the edge's ground) while hovered, focused or dragged, down the
   column's full height. The edge's 8 px hit area is that one column.
3. **Padding and the top row.** A column of padding each side (padX 8); padY and the gap (12) a
   blank row at regular and none at compact. The top row's title is the group label two columns
   in (8, 4 and 4 px); a search and a title share what the actions leave, the actions' columns at
   the row's end. The search and the actions are the app's, drawn in the rooms the layout gives.
4. **Folded.** The web's closed edge is a handle on a zero-wide column. A cell needs a place to
   take focus and show it, so sokkel-tui keeps one column for it while folded: the track glyph in
   `border-strong`, `scroll-thumb` in `primary` while focused, a stop whose Enter, Space or Right
   opens the column. The pointer passes it by. With no fold (no `onOpenChange`) a closed column
   takes no column.
5. **Folding.** The column's 0.4 opacity while a drag would fold it is drawn as the column's
   `faded.folding` ink over every cell of it, the app's content included (`SubNav::finish`), its
   rule in the faded edge.
6. **A held key.** A terminal reports a held key's repeats as presses. So that a held Left stops at
   the narrowest, a Left within 400 ms of the one before it does not fold; a new press does.
7. **What is said.** `words.resize` (or `words.show` folded) is the status line's tip while the
   edge has focus; `words.folded` and `words.unfolded` are said once there as the edge folds or
   opens the column, the cells form of the live region.

Asked for: a `cells` note for sub-nav saying these, or other readings where they differ.

## (c130) The time range picker's trigger and popover in cells

parts/time-range-picker has no `cells` note. sokkel-tui draws it as its date field, select and
buttons are drawn:

1. **The trigger.** parts/button outline at sm: the range's name, then `chevron-down` in
   `muted-foreground`. glyphs.json has no `calendar-range` icon, so the trigger leads with none.
   Asked for: `calendar-range` in glyphs.json, or the note saying the trigger leads with no icon.
2. **The popover.** A box on `popover` in its `border-strong` edge at `radius-surface`, its end
   level with the trigger's end, under the trigger, over it where the window has no room under.
   No padding of its own: the presets column and the custom column fill it.
3. **The presets.** A column of 19 (160 px), the `rule` in `border` down its last column, the rules
   across the custom column meeting it in a tee. A preset a row (32 px is one row), its name a
   column in, cut with the ellipsis; the chosen one on `secondary` in the label role (reverse
   video without color); hover on `hover`'s flat ground; focus the focus ring in the row's own end
   columns (the outline has no offset); a preset turned off in `faint` (its paint is an opacity),
   still a stop, the status line saying `longest` while it has focus where it is too long.
4. **The custom column**, from sm (76 columns of window); below it the popover holds the presets
   alone. Its rows: the heading (`custom` in the label role at its start, `longest` at its end, both
   in the heading's `muted-foreground`), the months, with times a `rule` row and the two time
   fields side by side a column apart, then the foot: a `rule` row and Apply (parts/button default
   at sm) at its end, a column in. 10 px over the heading and the foot's 8 px are no blank row.

Asked for: that reading as the part's `cells` note.

## (c131) A span in the calendar in cells

The custom column's calendar is the date field's (c12): each month 22 columns (the month's name
in the label role between its chevrons, the weekdays' short names in `muted-foreground`, a row a
week, a day two columns right-aligned with a column between that holds the focused day's ring).
Two months side by side two columns apart (16 px) from md (90 columns of window), else one over
the other a row apart; `‹` at the first month's top start and `›` at the last top end (one over
the other: the first month's), as react-day-picker sets its nav across the months.

The span: its first and last day on `picked`'s `primary` in `primary-foreground` and the label
role, the days between on `muted` in `foreground`, the column between two days of the span on
`muted` too so a week of it reads as one band; without color the ends in reverse video and the
days between underlined, as they are in sixteen colors, where `muted` and `popover` share a color. Today on the date field's today ground, a shut day in `faint` (dim
without color), hover on the date field's hover ground. A day turned off by `maxDays` once a first
day is picked is drawn shut as a day past `max` is.

Picking follows react-day-picker's range (sokkel-ui's calendar): the first pick is a one-day span;
a day before its first starts it there, after it ends it there; the same day again clears it; a
span past `maxDays` starts afresh from the day picked. A one-day span applies (with times, while
its end is after its start).

Asked for: that reading in the note, and whether a one-day span is meant to apply, or Apply waits
for a second pick.

## (c132) The time range picker's keys in cells

The spec's keys as written: Enter or Space on the trigger opening the popover with focus on the
chosen preset (the first for a custom span); Tab through the presets, the two chevrons, the day,
the time fields' own stops (input, then the clock) and Apply; Enter or Space applying a preset, a
chevron paging both months a month, Enter or Space on Apply applying; the calendar's keys on the
day (the arrows a day or a week, PageUp and PageDown a month, Home and End the week's ends, past
`min` and `max` the focus stopping at the bound), the months following the focused day; Escape
closing without applying, focus back on the trigger (a time field's open list closing first).

Two readings:

1. **Tab at the ends.** A terminal popover is a layer: Tab past Apply goes round to the first
   preset and Shift+Tab past the first preset to Apply, as the palette and dialogs do; the web's
   popover lets focus leave. Asked for: the note saying so.
2. **The chevrons' words.** An icon alone says its name in the status line (principle 23); the
   spec has no word for them, react-day-picker says its own (Go to the Previous Month).
   sokkel-tui says `Previous month` and `Next month` as its own words. Asked for: `previousMonth`
   and `nextMonth` in the words (or the calendar's).

## (c133) The time range picker's span written, and the spinner

1. **The span written.** `words.range` is the app's (appText): a custom span written in its
   locale. sokkel-tui writes it in English by default as sokkel-ui's `rangeLabel` does (`Oct 3 to
   Oct 17, 2026`; `Oct 3, 09:00 to Oct 17, 2026, 17:30`; `Oct 3, 2026, 09:00 to 17:30` within one
   day; on a 12-hour clock `09:00 AM`), its short month names its own words, and takes the app's
   (`TimeRangePicker::range_label`). Asked for: the short month names in the words, or a note that
   a renderer without a locale library writes them so.
2. **The spinner.** A terminal never fetches the calendar, so the popover is never loading by
   itself. `loading` is kept for an app that reads its limits late: the spinner in the spinner's
   `muted-foreground` in the middle of the months' place, which keeps its size, and the chevrons
   and the day are no stops while it shows. Asked for: nothing, unless the spec wants loading
   left to the web.

## (d) Where it lives

The proposals land in sokkel-design, as egui's did. sokkel-tui embeds the resolved file at a pinned
sokkel-design commit, fetched from GitHub. A Rust crate of the contract's types without egui in it
(egui's `tokens.rs` holds `egui::Color32` and `egui::Shadow` today) would serve both Rust renderers;
until then this crate reads the resolved JSON directly.

## (e) What does not fit a cell grid as written

1. **Hover.** Mouse motion is reported only when asked for, and many readers never move a mouse in a
   terminal. Hover paints are kept but nothing may rely on them.
   sokkel-tui asks for it (mouse capture) in its apps, with a way to turn it off: while it is on,
   the terminal's own selection needs a modifier held. A spec could say whether a terminal app
   captures the mouse by default.
2. **Keyboard-only focus.** Kept as the spec has it: the ring shows on keyboard focus, and a press
   of the pointer (where the terminal reports one) focuses without it. The keyboard is the main
   input, so the ring shows almost always.
3. **Motion.** Spinners and durations work (frames on `motion-fast` and `motion-base`); transitions
   between layouts do not.
4. **Scheme detection.** The terminal's background is asked for (OSC 11), never assumed; a terminal
   that does not answer takes the setting.
5. **Wide glyphs.** A glyph two cells wide (most emoji, CJK) moves every cell after it; widths must
   be measured, never counted in characters.

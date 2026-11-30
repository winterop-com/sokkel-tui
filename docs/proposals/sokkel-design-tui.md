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
sokkel-tui reads all of it at that pin; its two stand-ins are gone. Still open there: T1 (sixteen
colors), T2 (the scrim), T5 (the egui renderer's name); T3 and T4 the owner has decided (below).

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
- **What lies under them** is drawn as it is, waiting on T2.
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
   only `ground` today), and its hover (full strength) as the resolved color.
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

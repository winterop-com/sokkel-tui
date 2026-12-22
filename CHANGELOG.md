# Changelog

sokkel-tui follows semantic versioning before 1.0 as Cargo reads it, on one release train with
sokkel-design: its minor is the contract's (from 0.43.0), and a breaking change moves the whole
train to the next minor; anything else raises the patch. Each release names the sokkel-design
commit it draws (`sokkel-design.json`). Consumers take a release by its tag:

```toml
sokkel-tui = { git = "https://github.com/winterop-com/sokkel-tui", tag = "v0.2.0" }
```

## Unreleased

### Added

- `GaugePanel` (sokkel-design `parts/gauge-panel`): a panel type of its own, its label, `decimals`
  left out as `formatValue` writes them, `format`, one band in the dial's color without
  thresholds, no figure in the first step's color.
- `HeatmapPanel` (`parts/heatmap-panel`): the first row at the bottom by default (`FirstRow`), the
  scale shown in `warning` from 0, `decimals` and `format`.
- `BarGauge::format` and `ChartPanel::format` (`FigureFormat`); `format_figure`.
- `TimeRangePicker` (parts/time-range-picker), the range a dashboard covers: presets beside a
  calendar picking a custom span over two months, the limits `min`, `max` and `max_days`, times on
  either clock, Apply; as proposals c130 to c133 read it, on the gallery's `range` sheet.
- The contract pinned at sokkel-design 24bd62f, contract 0.46.1 (from b7774dd): progress-cell's
  paints and markdown-view's `links.label`.
- `ProgressCell` (sokkel-design `parts/progress-cell`): a bar and its count for a table's
  progress column, `progress_share` for its sort, quiet in each piece's faded form.
- `CheckboxField`, `CheckboxList` and `Checkbox` (`parts/checkbox-field`): the label and the
  description wrapping, the dot, quiet, the critical tone, shut with a reason and disabled.
- `RefreshControl` (`parts/refresh-control`): the updated words, refresh, the pause and the
  interval menu (proposal c119).
- The gallery's `checks` sheet.
- `DashboardRow` (sokkel-design `parts/dashboard-row`, proposal c122): a collapsible group of a
  dashboard's panels under a heading, its toggle, count, rule and actions, its grid laid under it.
- `VariablesBar` (sokkel-design `parts/variables-bar`, proposal c123): the dashboard's variables as
  labeled chips, a bare select or a small switch each, wrapping, with the app's end controls at the
  last line's end. Both on the gallery's new `variables` sheet.
- `sub_nav`: `SubNav`, the second column beside the rail (parts/sub-nav), as proposal c126
  reads it in cells: its width in columns from 240 px (192 to 400), the title or the search and
  the actions in its top row, the app's content under them, the edge in `primary` while hovered,
  focused or dragged, its keys (two columns a step, Home, End, Enter, a double click), a drag, and
  with `folds` a fold by a drag past `foldBelow` or Left at the narrowest, the closed edge opening
  it again, each said in the status line; not drawn below `from`. On the `rail` sheet.
- dashboard-arrange's edit mode and what an arranged grid draws besides the head's tools
  (proposals c124, c125): `DashboardEdit` (a draft behind Edit; Reset, Cancel and Done as the
  page header's buttons), `WidgetPalette`, `EndZone`, `place_outline`, `aim_line`, `arranged_aim`,
  `ArrangeCarry` and `PanelEvent::Lift` (Enter or Space on a grip picking its panel up to carry by
  the arrows). 09_dashboard edits its panels so.
- `MarkdownView::link_label` (parts/markdown-view `links.label`): the words a `[[link]]` with no
  label of its own shows, and a note embed drawn as its framed link; its target still opened and
  said.
- `Rail::ribbon` (parts/rail `ribbon`): a press while active wears the active paints of its form,
  and no place, nor a parent holding it, is marked as shown.
- `SwitchField::rows`: the rows a switch field takes at a width.

### Changed

- `BarGauge`'s figures take `formatValue`'s places where `decimals` is left out (was 0), its
  figure column is 5 wide at least, and a missing reading is the dash in the first step's color.
- The dashboard grid's spans: wide from 107 columns (896 px) and tablet-wide from 80 (672 px), as
  dashboard-grid's `cells` note says (were 122 and 76).
- `SwitchField`: a long label and a reason wrap onto the rows under them instead of being cut to
  one row, the note after the label's last line (or under it), the switch centered down the rows
  and a press anywhere on them turning it; given one row it cuts as before. A shut field's label
  keeps its ink: the track alone says it cannot be turned.

## 0.46.0 (2026-12-19)

### Added

- The contract pinned at sokkel-design b7774dd, contract 0.46.0 (from bb0c8d6): every preview
  part stable; the paints of sub-nav, checkbox-field, switch-field and the dashboard parts
  (gauge-panel, bar-gauge, heatmap-panel, dashboard-row, dashboard-arrange, variables-bar,
  time-range-picker, refresh-control), with a few more for reference-field, swatch-picker,
  scene-canvas and axis-gizmo; the agenda's head, the line items', the asset grid's tiles'
  and the transform tools' and transform space's inks `inherit`, their flat forms the inks they
  held (no change drawn here); the resolved tokens naming sokkel-ui 3a3557a. What sokkel-tui does
  not build yet stays recorded as its drift in the contract.

## 0.45.0 (2026-12-19)

### Breaking

- `StatusTile` has a new public field, `detail_lines` (0 reads as 1, the default); code that builds
  a `StatusTile` field by field breaks, `StatusTile::new` and its builders do not.
- `TaskState::chip` returns the state's color in the contract's `statuses` (`"pending"`,
  `"running"`, `"warning"`, `"good"`, `"critical"`) and its dot's token, where it returned a
  `ChipTone`: code reading the tone breaks.

### Added

- parts/chart's `minStep`: `ChartPanel::min_step` sets the least step between the value axis'
  figures and grid lines, and `ChartPanel::right_min_step` a two-axis chart's end axis' own (the
  chart's where it sets none). Unset, it is one step of the last place `decimals` writes. The axis'
  ends are held to whole steps (an end `range` fixes stays) and its middle figure is the whole step
  nearest the middle, left out where that is an end, so counts from 0 to 1 are written at 0 and 1,
  never at a half: bars up and along, waterfalls, box plots, bullets, scatters' value axis, ranges,
  fans, both axes of a two-axis chart, every linked panel and a candlestick with its volume.
- time-series-panel: `decimals` also sets the value axis' least step, one step of the last place
  written (1 for 0 places, 0.1 for 1), so a panel of counts is written at whole figures.

- parts/segmented's `optionWidth`: `Segmented::option_width(SegmentedOptionWidth::Content)` sizes
  each labelled option to its own label with a column either side; with `fill`, or where the
  options wrap, every option grows by the same amount. `Equal`, the widest label's share, stays
  the default.
- parts/status-wall's `detailLines`: `StatusTile::detail_lines(2)` lets a long detail wrap onto a
  second row before it is cut with the ellipsis; `StatusTile::height_at` gives the rows a tile
  asks for at a width, which the wall's layout now uses.
- parts/text-field's `issuePlacement` below: `TextField::issue_placement(IssuePlacement::Below)`
  says each issue as a line under the control (its tone's mark and words in the tone's ink, its
  detail and actions under it) in place of the mark, the help after them. And `reason`:
  `TextField::reason` shuts the field, draws its words under the label, and keeps the control a
  stop that says them in the status line, the focus ring beside it.
- parts/section's head wraps as the web's pane header does: the meta drops under the title where
  the title would keep less than 12 columns beside it, and the actions go under the title (and
  the description), lined up at the head's end and onto more rows where they are wider than the
  head, where the title would keep less than 20 columns or its own width; `Section::action_areas`
  follows them.
- parts/chip's status variants (sokkel-design 43d785d): `Chip::status("pending")` wears the chip
  variant the contract's `statuses` names for a status's color (`chip.status-pending`, a tone's
  for good, critical, warning, info and neutral, neutral's for a color no map knows), from its
  resolved opaque forms; a status chip has no selected paint and no remove button. The task
  card's chip wears it: pending in `status-pending`'s own wash and ink (the neutral chip before,
  which differed in the dark schemes) and executing in `status-running`'s, as the web's
  `StatusChip`. The pin moves to sokkel-design 43d785d.
- parts/table's bar over an empty table: `Table::plain_bar` is the bar without a search (the web's
  bar on a table given no search: the count, the Columns button, the view switch and the sort
  menu's button), and an empty table, its rows neither loading nor failed, whose bar would hold
  only the Columns button (no search, sort menu or view switch) draws no bar, its heads at the
  top; `Table::keep_bar(true)` keeps it there, as the web's `bar` true.
- The contract pinned at sokkel-design bb0c8d6, contract 0.45.0 (from 43d785d): the resolved
  tokens naming sokkel-ui 1409dc3 (no value changes).

## 0.44.0 (2026-12-18)

### Breaking

- `Column` has a new public field, `stack` (a `StackPlace`, `Line` by default); code that builds a
  `Column` field by field breaks, `Column::new` and its builders do not.
- The map layers' tones, groups and rates (proposal c115, answered in sokkel-design dc8852e):
  `Zone`, `Link` and `Cone` have new public fields, and their `tone` is now a `MapTone` (plain by
  default) in place of `Option<Affiliation>`. `Zone` gains `group`, `Link` gains `rate` and
  `group`. Code that builds them field by field, or reads `tone` as an `Option`, breaks; the
  builders (`.tone(Affiliation::Friend)`) still compile, since `tone` takes anything that becomes
  a `MapTone`. `RailWords` has two new fields, `fold` and `unfold`; `ChartWords` two, `weekdays`
  and `months`; and `ChartKind` a new kind, `Calendar`, which a match on it without a wildcard
  must name. The release that carries this moves the train to the next minor, the contract first
  (decision 3).
- The foot is optional (patterns/shell at sokkel-design 75068b4): `Chrome::foot` is now an
  `Option<StatusLine>`, so an app that builds `Chrome` writes `foot: Some(StatusLine::new(look))`
  (or `StatusLine::new(look).into()`) where it wrote `foot: StatusLine::new(look)`, and `None` for
  a frame with no foot. `Shell::new` takes anything that becomes an `Option<StatusLine>`, so a call
  that gives it a `StatusLine` still compiles.

### Added

- A table's cards by where each column stands (parts/table at sokkel-design 9cecb2b):
  `Column::stack` takes a `StackPlace`: `Line` (the default) a line of its own, `Lead` before the
  title as wide as it is, `End` at the end of the title's line before the card's inline actions
  and its menu, a column apart, as wide as it is up to half the line together with the others,
  the widest giving way first and the title cut short, and `None` not on a card. The title is the
  first column shown that is neither a lead nor an end value, where it was always the row's first
  cell, so a row's name is the title and never a lead. A card is as tall as its title's line and
  its lines; its names stand in a column as wide as the widest line's, the values two columns
  after it (`cardLabelGap`, 12 px, read as the table's own gap between cells). Placeholder cards
  keep a short bar at the title line's end where there are end values. Stacked or in the grid
  alike. The gallery's new `cards` sheet draws them: stacked at the sheet's width, a narrow card,
  a lead, the grid and the placeholders.
- The kiosk's foot stays in sight (patterns/kiosk at sokkel-design e1cad0b): where the frame is
  taller than its room the foot is held at the room's bottom, the blank row before it and the
  padding under it on the frame's ground, while the rest scrolls behind it; where the frame fits
  nothing moves. `KioskState::foot` says where it stands on screen, `KioskState::at` hands a
  press on it to the foot's cells and one on the blank rows around it to nothing,
  `KioskState::shown` cuts what scrolls to the rows over it, and `KioskState::reveal` (new) and
  `reveal_in_aside` bring a stop into view clear of it. The `kiosk` sheet draws a short frame at
  its top with the ticker held.
- A frame with no foot (patterns/shell and parts/status-line at sokkel-design 75068b4): an app with
  no live state to report gives `Chrome::foot` `None` (or `Shell::new` `None`), and the shell
  draws no strip and no foot row; the content, the page and a full screen's page reach the
  window's bottom edge, and the rail's foot cell stays at the rail's own foot. Showing or hiding
  the foot keeps the page where it is, a row of the page more or less at its foot.
  `ShellLayout::without_foot` lays such a frame out, its `foot` none tall at the window's bottom
  edge. A focused control's tip, the waiting key's note and what a move said, which a terminal says
  in the status line (principle 23), are then drawn as a status line over the content's foot rows
  while they last, after the page (`Shell::render_tip`, which the runtime calls; proposal c117).
  `ShellApp::tip` and `Shell::tip` give the shell the page's own tip, said in the foot or over
  the content alike.
- Examples: 05_palette has a foot only while its rebuild runs ("Rebuilding every index", live), and
  says what a command did in a toast; 06_shell's `f` pauses the live feed and starts it again,
  the frame losing and regaining its foot, and its `nofoot` writes such a frame (`make specimens`
  draws it at 80 and 120 columns, both schemes, sixteen colors, ASCII and the drawer); the status
  lines of 06_shell and 07_runs no longer list key hints, which never change (parts/status-line,
  When to use).
- The chart's zoom slider (proposal c101, as sokkel-design dc8852e answered it in parts/chart's
  cells note): linked panels and the candlestick with a `zoom` draw a slider of two thumbs in a
  row under the last panel's categories, the axis in `rule`, the window `rule-heavy` in `primary`,
  each end a `status-dot` in `ring`. `ChartPanel::zoom_focus` (`ZoomEnd`) rings the thumb with
  focus (reverse video without color), a Tab stop after the legend's entries that the app moves
  to. `ChartPanel::zoom_key` answers the arrows (an end a category, never past the other),
  PageUp and PageDown (the window its own width) and Home and End (the end to the axis's first or
  last category); `ChartPanel::zoom_pointer` (`ZoomGrab`, kept by the app from press to release)
  a drag on an end, on the window or across a panel, and Ctrl with the wheel narrowing or
  widening the window about the pointer. Each answers with a `ChartZoom::Window(first, last)`
  (new) the app holds and gives back. `ChartPanel::say_window` says the window for the status
  line (`Apr to Aug`, `words.to`). `ChartPanel::zoom_slider` gives the slider's row and thumbs.
- `ChartKind::Calendar` (parts/chart's cells note, 2026-12-18): a heatmap of days in `shades`'
  four glyphs in `colors.value`'s token (`chart-2`), lightest lowest, a day with no figure
  `missing`, over the whole months the days fall in, the week from Monday. One month is a wall
  calendar of 34 columns (a day its date in two, then two of its shade, weeks down); more months,
  or `horizontal(true)`, run their weeks across in seven rows under the months' short names, a day
  two columns, or one where the weeks do not all fit. The day under the pointer is said
  (`2026-03-04  runs 12`). The weekdays' and months' names are new `ChartWords::weekdays` and
  `ChartWords::months`, English unless the app gives its locale's.
- The gallery's `plots` sheet: the candlestick's slider with a thumb focused and the window said,
  and a calendar of one month and of a quarter.

- The map layers' washes, tones and flow as their cells notes read them (proposal c115):
  - `MapTone` (`tone`): friend, hostile, neutral, unknown and pending in their affiliation's token,
    `MapTone::Primary` in `primary`, or plain. A solid zone lays its tone's wash in its flat form
    over `card` (`zone-layer.<tone>.<state>.container`, at rest, under the pointer and selected),
    and a cone its tone's (`coverage-layer.<tone>.rest.container`, its edge too), one wash whatever
    its bands; a plain one's as before. Not in sixteen colors (`mapWash`).
  - `ZoneLayer::colors`, `LinkLayer::colors` and `CoverageLayer::colors` (`colors`): a color the
    app gives a tone, its edges, lines and hatching drawn in it (the terminal's default in sixteen
    colors, `appColor`) and no wash laid, as it has no resolved flat form.
  - `Zone::group` and `Link::group` (`group`): the selection naming the thing draws every feature
    of it selected, and a press on one selects the thing (`MapPick::Selected` with the group).
  - `opacity` on the three layers: drawn whole above 0, not at all at 0.
  - `LinkLayer::flow` with `Flow` (`flow`) and `Link::rate` (`rate`, 0.5 unless given): one to
    three comets a link by its rate, two cells of the heavy box in its tone, moving from its start
    to its end on the app's clock (`Flow::At`), faster the busier, each link from its own point;
    `Flow::Still` holds them 1.2 seconds in while motion is reduced. `LinkLayer::comets` says
    where they stand.
  - Glows, the selected zone's halo, a link's casing and the sweep's glow are not drawn in cells,
    and a layer drawn without them is built (principle 21); widths are light and heavy box lines.
  - The gallery's `map` sheet: tones, a group and the flow on a map of their own.

- The rail as an app's own list (parts/rail at sokkel-design 299cb89 and e0418b3, the contract
  pinned at 1b8d8e7), as its cells note reads the four options:
  - `RailGroup::title_style(RailTitleStyle::Sentence)` (`titleStyle`): the title as written, in
    the label role and `muted-foreground`, from the entries' icon column; collapsed, the rule in
    its place.
  - `RailEntry::open_icon` (`openIcon`): an unfolded parent draws it in its icon's column and no
    chevron. With `RailEntry::own_page` (a page of its own) the icon column is the fold button, a
    stop of its own after the row: Enter or Space (or a press) folds it through the new
    `ShellApp::fold`, `focus-mark` in `ring` at the row's start, the status line saying the label
    and what Enter does in words (`RailWords::fold` and `RailWords::unfold`, the catalog's
    `foldingRail.fold` "Fold" and `foldingRail.unfold` "Unfold"), as sokkel-design dc8852e answered
    proposal c116: a chevron gives a reader a symbol, not a state.
  - `RailEntry::actions` (`actions`, `PopupRow`s as the tree's row actions take them): the more
    button, the ellipsis over the row's last three columns (three before a chevron), shown while
    the row has hover, focus or its menu open, the label cut before it and the count or dot
    hidden; always a stop after the entry, named by `RailWords::actions` ("Actions for {item}",
    `rail.actions`). Enter, Space, Down or a press opens `Rail::entry_menu` under the row, focus on
    the first item; a row chosen goes to the new `ShellApp::rail_action`; Escape closes it, focus
    back on the button. No right-click: the terminal's right button is its own. `RailLayout::folds`
    and `RailLayout::more`, `ShellState::rail_folds` and `rail_more`.
  - `Rail::active_style(RailActiveStyle::Wash)` (`activeStyle`): the place shown on its wash
    alone (`washEntry`), no bar glyph, in the hover, focus, active, holding and pressed states.
- The expanded rail's rows take the hover ground under the pointer (`Rail::hover`), and a parent
  unfolded over the place shown is drawn holding (its label in `foreground` at 450).
- In the expanded rail ArrowRight unfolds the focused parent and ArrowLeft folds it, and from one
  of its entries folds it and moves focus to its row (the keyboard list's `RailParent` keys),
  through `ShellApp::fold`; on a parent or a child the arrows no longer go along the routes.
- The gallery's `rail` sheet: a chat app's sidebar (its places, Pinned, Projects with folders and
  conversations, Recent) in its states. 06_shell's projects carry a menu.
- `CodeEditor`: a document naming the JSON Schema 2020-12 dialect that the app answers none for
  (`EditorState::resolve` with `None`, or no answer yet) is checked against the dialect's
  meta-schema, as sokkel-ui's checker carries it. `json_schema_2020_12` is sokkel-ui's flattened
  `JSON_SCHEMA_2020_12`, which an app may give as `schema` to check and complete a JSON Schema
  being written; `JSON_SCHEMA_2020_12_ID` its address. It is read from the contract's
  `vendor/json-schema-2020-12.json`, which `make tokens` now fetches at the pin with the tokens
  (proposal c96, item 4, accepted in sokkel-design dc8852e), in place of the crate's own copy;
  the same file. THIRD_PARTY_NOTICES.md carries its license.
- The code editor's and the schema form's checkers follow `$dynamicRef` and `$ref` to `#` or to
  the root's anchor, and read the `uri`, `uri-reference` and `regex` formats as ajv-formats does;
  the code editor's reads `propertyNames`.
- `ChartPanel::zoom` with `ChartZoom` (parts/chart's `zoom`, for linked panels and the
  candlestick): the window of the shared axis in view, in percent or by its first and last
  category; the panels, the candles and the volume drawn and said for those categories alone,
  each value axis fitting the figures in view, the moving averages read from the closes before it
  too. `ChartPanel::window` gives the categories in view. The app moves the window; the slider
  under the last panel waits for proposal c101's answer. The gallery's candlestick opens on its
  last ten days.
- `StepsSlide::tip`: a steps slide given its own step outside a deck (`StepsSlide::step`) offers
  its current step in words for the status line, `Step 2 of 4` (`deck.stepOf`, set by
  `StepsSlide::step_of`), which the app says while what shows the slide has focus; in a deck the
  deck's tip says it (parts/steps-slide's cells note at sokkel-design dc8852e). The gallery's
  `slides` sheet shows one with its own step and its words.
- The contract pinned at sokkel-design dc8852e: the tone variants of zone-layer and
  coverage-layer, the scene canvas's rotate rings' paints.
- The contract pinned at sokkel-design d733041, contract 0.44.0 (from e1cad0b): the presentation
  parts stable, the resolved tokens naming sokkel-ui 060a176 (no value changes).

### Fixed

- `OneTimeCodeField`: a paste leaves out its separators as the contract's input row and sokkel-ui's
  `codeFromPaste` do (any space, the hyphen, the dashes U+2010 to U+2015 and the minus sign), so a
  code pasted as 123-456 fills the places where it was refused. `code_from_paste` is public.
- `SceneCanvas`: the unavailable word's default is the spec's, "This view cannot draw the scene."
  (`sceneCanvas.unavailable`, as proposal c56 asked), where it named a browser and WebGL.
- `MarkdownView`: a part whose marker stands in a sentence is drawn under that sentence's block
  (a paragraph, a list item, a table), a blank row below it at the block's full width, where it
  was not drawn (sokkel-design decision 13, f92).
- `MarkdownView::allow_html`: allowed HTML is drawn in markdown's own looks, where every tag was
  dropped and every word kept. A script and a style are dropped with their content; `br` is a line
  break, `blockquote` a quote, `pre` a code block, `table` a table, an `input` checkbox a task's
  box, `mark` highlighted, and `b`, `i`, `del`, `code`, `a`, `img`, the headings, `hr` and the
  lists their looks; any other element is its words, a block element's a block of their own
  (decision 13, f93).

## 0.43.0 (2026-12-17)

### Added

- `Segmented` (parts/segmented, in preview): the track, tint, outline and solid looks, dots,
  icons, counts, an icon alone, off options, fill and wrapping, read in cells as proposal c43 asks.
- `NumberField` (parts/number-field, in preview): prefix and suffix, the stepper, the keys' steps,
  bounds with `Use {bound}`, `integer`, `NumberFormat`, scrub by the label, bare; `FieldSize`,
  `read_number`, `write_number` and `step_number`. `Glyphs::minus`, glyphs.json's `minus`.
- `IssuePopover::new`: any field's issue popover, from its issues and its mark.
- The gallery's `inspector` sheet.
- `SliderField` (parts/slider-field, in preview): stacked and inline, the value or an editable
  box, the track and thumb, its keys and the pointer (proposal c44).
- `VectorField` (parts/vector-field, in preview): two to four axes behind their tags, wrapping,
  scrub by the tag (proposal c44). `NumberField::joined` and `NumberField::keep_on_empty`.
- `ReferenceField` (parts/reference-field, in preview): the icon and name, Clear, the pick and its
  search list, the kinds it takes, a drop said by the app (proposal c45).
- `PropertyGroup` and `PropertyRow` (parts/property-row, in preview): the shared label column and
  the label as a number field's scrub handle (proposal c45).
- `ComponentSection` (parts/component-section, in preview): the header's chevron, enabled box,
  icon, title and more menu, the body, off (proposal c45).
- `PaneTabs` (parts/pane-tabs, in preview): a pane's own tab strip, the tabs in small capitals over
  the shown tab's line, counts, close, disabled tabs with their hints, tabs standing as their icons,
  the shown tab's actions, add (or its menu), the more menu opening toward the workspace's middle,
  room for the app's end controls (proposal c49).
- `SwatchPicker` (parts/swatch-picker, in preview): one of a few pictures, a tile each, the chosen
  one's ring heavy in primary, its pictures' cells left to the app (proposal c50).
- The gallery's `panes` sheet.
- `Tree` (parts/tree, in preview): one choice, several (checkboxes with the dash, or replacing)
  or none, Shift runs, a query marked under its ancestors, the app's search with trails, lazy
  levels with their loading, failed and empty rows, trails, shut rows, `open_on_choose`, the cut
  at the end or before the tail, row toggles, the row menu, rename in place with its refusal, and
  moves from the keyboard (`,` `.` `<` `>`) said in the status line, read in cells as proposal c48
  asks. `TreeViewState`, `TreeViewEvent`, `TreeViewWords`, `RowToggle`, `TreeSearch`,
  `move_tree_node`, `cut_label` and `label_tail`. The gallery's `tree` sheet.
- `TreeNode::icon`, `open_icon` and `renamable`.
- `sokkel-tui-scene` (`crates/scene`), the scene add-on, a crate of its own on the core:
  `TransformTools` (parts/transform-tools, in preview), select, move, rotate, scale and rect, one
  pressed, down or across, fewer tools, `SceneTool::of_key` for the viewport's Q, W, E and R; and
  `TransformSpace` (parts/transform-space, in preview), world or local (proposal c51). Its
  `01_sheet` example draws the `scene` sheet for `make specimens`.
- `Switch` and `SwitchField`, sokkel-ui's switch and switch field: the track and its dot, the
  sizes, focus, shut; a setting's row with its note, what it does in the status line, a reason
  (proposal c46). `TextField::bare` and `ColorField::bare`, the control alone for a row that names
  it.
- `SchemaForm` (parts/schema-form, in preview): a JSON Schema's fields in the grid or as inline
  rows, nested objects as a box or a component section, the built-in widgets, the schema's checks
  said once a field is left or the form submitted, the marks' strip, the fold, scrolling
  (proposal c47). `schema_form` reads and checks a schema (`kind_of`, `widget_of`,
  `schema_issues`). The gallery's `form` sheet and `examples/11_form.rs`.
- `AssetGrid` and `AssetTile` (parts/asset-grid, in preview): tiles or a list, the view switch and
  the app's toolbar in the bar, the kinds' icons (`AssetKind`) and the pictures' cells handed to
  the app, one or several chosen by the keys and a press, Enter opening, scrolling (proposal c52).
  The gallery's `assets` sheet.
- `DockLayout` (parts/dock-layout, in preview): panes around the documents with tab strips,
  resize edges, folded strips, the add and pane menus, maximize, a tab carried from the keyboard,
  drop edges and the phone's form; the layout as data (`DockValue`, `DockAction`,
  `DockValue::reduce`) (proposal c53). The gallery's `dock` sheet.
- The scene add-on's `ViewportOverlay` (parts/viewport-overlay, proposal c54), `AxisGizmo`
  (parts/axis-gizmo, proposal c55) and `SceneCanvas` (parts/scene-canvas: the frame, its states
  and keys, the scene the app's; proposal c56), in preview, on the `scene` sheet.

- `Button::href`, a link drawn as a button: Enter alone presses it, `Button::follows` gives the app
  the address, its tip says the address, and with a reason or busy it is the shut button
  (proposal c42). The gallery's `controls` sheet shows it.
- `Direction` (up, down, flat) for a change's arrow: `Stat::direction`, `StatPanel::direction`,
  `PanelFigure::direction`; flat draws `arrow-right`.
- `StatPanel::change`, the change as the app writes it (`+12%`, `−12 %`) with `good` as an
  option; `StatPanel::height_at` and `head_wraps` for a change that drops under a narrow title.
- `PanelFigure` and `DashboardPanel::figure`: a headline figure in the panel's head, dropping
  under the title where the two do not fit; `DashboardPanel::figure_drops` and `head_rows`.
- `DepartureTone`, `Departure::tone` and `Departure::status_word`; `DepartureBoard::fit`, `more`,
  `shown`, `hidden` and the word `more` (`departureBoard.more`).
- `AlertTicker::reduced_motion`: it still moves on every interval, swapped in place.
- `StatusWall::fill` and `StatusWall::max_columns` (`columns`); `StatusWall::places`.
- `KioskScale` and `Kiosk::scale`: `Room` is the terminal's own font in a cell, drawn as `Page`.
- The gallery's `dashboard` sheet.

### Changed

- The contract pinned at sokkel-design 27b8c41, the editor parts' cells (from 1c4d96d): the
  transform tools' and the transform space's icons are glyphs.json's now.
- The contract pinned at sokkel-design 38132e8, button's `href` in cells (from 59fa30c, by way of
  3a36cb9, contract 0.41.5, and a6ab7bd, contract 0.41.6).
- The contract pinned at sokkel-design 00d366f, contract 0.43.0, the release train's first (from
  56d25c1).
- A status wall keeps the empty places at the end of a short row, as the spec's wall does without
  `fill` (it shared the row before).
- A stat tile's change with what it is against goes under the title where both do not fit one
  row, in place of dropping what it is against.
- `rating.star` plurals on the total: `1 of 5 stars`, `1 of 1 star`.

## 0.19.0 (2026-12-13)

### Added

- `Toaster` and `ToastStack` (parts/toast): short notes over the page's bottom end corner with
  their timers, F6 and the keys; in the runtime through `ShellApp::toaster` and
  `ShellApp::toast_event`.
- `Board` (parts/board, proposal c40): columns with their counts and limits, cards, lanes, and
  cards and columns carried by the keyboard; `BoardState::focused`.
- `KeyPress::named` reads `f1` to `f12`.
- The gallery's `work` sheet.

### Changed

- The contract pinned at sokkel-design 59fa30c, contract 0.41.3 (from d6ee394). A ring or outline
  field's color is read where it is an object (`Look::paint`); the rating's focus is the contract's
  outline in `ring`. Every text pair holds 4.5:1 (sokkel-design #359): the departure board's mark
  stands on `warning-ink`, the link button's ink and the composer's empty send are darker.
- A plural's count is written with its thousands apart (`1,200 errors`), as ICU's `#` writes it.

## 0.18.0 (2026-12-08)

### Breaking

- One callback naming (sokkel-design e03a3da, #286): event variants take the contract's callback
  names. `onValueChange` is `ValueChange`: `EditorEvent::Edited`, `ComposerEvent::Edited`,
  `MessageEvent::Edited`, `SecretEvent::Edited`, `SelectEvent::Chose`, `ColorEvent::Changed`,
  `DateEvent::Changed`, `PeriodEvent::Changed`, `RepeatEvent::Changed`, `TimeEvent::Changed`,
  `TreeEvent::Changed`, `YesNoEvent::Answered` and `PlaybackEvent::Seek`. `onSelect` is `Select`:
  `PickerEvent::Picked`, `SeriesScopeEvent::Choose` and `PaletteEvent::Run`. `onOpenChange` is
  `OpenChange(bool)`, sent with false: `PickerEvent::Close`, `SeriesScopeEvent::Cancel` and
  `TourEvent::Ended`. `PictureZonesEvent::Change` is `ZonesChange`, and `ShellApp::banner_dismiss`
  is `ShellApp::banner_open_change(open)`, called with false. Payloads are unchanged.
- The one size scale (sokkel-design e03a3da, #286): `ButtonSize::Default` is now `ButtonSize::Md`,
  `ChipSize::Default` and `ChipSize::Control` are now `ChipSize::Sm` and `ChipSize::Md`, and
  `ListSize::Default` is now `ListSize::Md`. The defaults are unchanged and draw as before.
- The agenda's day and the repeat field's dates follow the catalog's en-US messages (sokkel-design
  0ee7942, #287): `AgendaWords::day` says `Thursday, December 3` (was `Thursday 3 December`),
  `RepeatField::last_day` `March 3, 2027` (was `3 March 2027`), and the yearly rule `Every year on
  December 3`; three weekdays or more in `describe` are listed with a comma before `and` (`Monday,
  Wednesday, and Friday`).
- A busy text field's Enter and Escape return `FieldEvent::Ignored` until it is done, as the spec's
  `busy` (sokkel-design 287e8ca, #285) asks, where they returned `Enter` and `Escape`.

### Added

- `Button::square`: a button with an icon drawn square at its size, the icon alone (the spec's
  `square`, `square-xs` to `square-lg`). An icon button (`Button::icon`) always is.

### Changed

- The contract pin moves to sokkel-design a18d269, contract 0.39.0 (the one naming and the locale
  round); no paint changes.
- serde_json 1.0.157 clears RUSTSEC-2026-0649, -0650 and -0659; CI checks the tokens against the
  pin and audits the dependencies.
- A busy text field's spinner is drawn in its own paint, `text-field.base.rest.spinner`.
- The parts' doc comments name the callbacks as sokkel-design #286 renames them (`onSelect`,
  `onOpenChange`, `onValueChange`, `onZonesChange`, `onMentionedChange`) and the catalog messages
  #287 adds (`agenda.day`, `repeatField.weekly`, `yearly`, `weekday`, `weekdayName`, `describe`,
  `lastDay`, `secretField.setWhen`).

## 0.17.0 (2026-12-07)

### Breaking

- `Glyphs` has four new fields, `swatch_hollow`, `table`, `layout_grid` and `settings`, and
  `bar_levels`, `shades`, `stretch`, `microphone`, `play` and `moon` are now read from glyphs.json
  (sokkel-design a2f7425: `bar-levels`, `shades`, `stretch-horizontal`, `mic`, `play`, `moon`):
  code that builds `Glyphs` field by field breaks, and the ASCII forms of a bar's cell (`#`, was
  `@`) and the size tool (`=`, was `-`) change.

- An arranged dashboard panel follows sokkel-design's C35 answer: `Arranged`'s `sizes: bool` is now
  `spans: Vec<Span>`, the widths the grid offers (`Arranged::spans`; `Arranged::sizes(false)` still
  offers none), and the size menu lists those rather than every `Span`, so its row `k` chooses
  `DashboardPanel::size_at(k)`, no longer `Span::ALL[k]`. `Arranged` has a new field,
  `configurable`, `ArrangeWords` one, `configure`, `PanelLayout` one, `configure`, and `Glyphs` one,
  `settings`: code that builds them field by field breaks. `PanelTool` and `PanelEvent` have a new
  variant each, `Configure`, which a match without a catch-all must take.

- The code editor's find bar no longer goes round on Tab (sokkel-design 47b3025, C33): Tab from
  the close goes into the text, the bar staying open, and Shift+Tab from the query field returns
  `EditorEvent::Ignored` so the app moves focus out of the editor backward, where both wrapped to
  the bar's other end.

- The chart follows sokkel-design 47b3025's answer to proposal c36 (chart's `cells`, C36):
  `ChartKind` has a new variant, `Pie` (the donut's bar without the total), which a match without
  a catch-all must take. A waterfall's total is `chart-2` by default, where it was the first
  series' color, and its bars are 62 percent of their band and at most 5 columns, where they were
  at most 3. In ASCII a bar's end rounds to a whole
  cell, `#` from half and nothing under it, where every bar cell was `@`.

- The composer follows sokkel-design 47b3025 and a2f7425 (C37): `Attachment` has a new field,
  `duration` (a recording's length in seconds, said as m:ss in its detail's place where it has
  none; `Attachment::duration`), so code that builds it field by field breaks.
  `DictationWords::default().refused` is now the catalog's `composerDictation.refused`, "The
  microphone is not allowed. Allow it to dictate.", without "for this site".

- The camera wall follows sokkel-design a2f7425's cells reading of the asleep wake (C38):
  `CameraWallState` has two new fields, `hovered_wake` and `on_enlarge`, so code that builds it
  field by field breaks. On an asleep tile drawing the app's picture in a wall with both `wakes`
  and `focus_change`, Tab from the wake now reaches the tile's enlarge button before leaving the
  wall, where the wake was the tile's one stop.

- `TextRole` has a new variant, `TextRole::Page` (`text.page`, plain in a cell; the kiosk's clock
  below md): a match on `TextRole` without a catch-all no longer compiles.

- The camera wall draws an asleep camera's wake and its facts (proposal c38): `Camera` has a new
  field, `facts`, `CameraWallState` one, `hovered_fact`, and `Glyphs` one, `moon`, so code that
  builds them field by field breaks; `CameraWallEvent` has a new variant, `Wake`, which a match
  without a catch-all must take.

- The composer reads the drop, dictation and the video dialog (proposal c37): `ComposerEvent`
  has six new variants (`Files`, `Dictate`, `FinishDictating`, `CancelDictation`, `Play`,
  `ClosePlayer`), `ComposerFocus` and `ComposerHit` one each (`Dictate`): code that matches them
  without a catch-all breaks. `ComposerWords` has two new fields (`play`, `dictation`, a
  `DictationWords`): code that builds it field by field breaks. With attach offered, a paste of
  nothing but paths to files that exist is now the drop (`ComposerEvent::Files`), never typed,
  wherever focus is in the composer. Attach's tip says the drop's words after its name. Enter and
  Space on a video's chip play it, where they removed it; Delete and Backspace still remove it.

- `ChartWords` has three new fields, `rise`, `fall` and `of_first` (message ids `chart.rise`,
  `chart.fall`, `chart.ofFirst`), and `Glyphs` two, `bar_levels` and `shades`: code that builds
  them field by field breaks.

- The filter bar follows sokkel-design 03578cd's `filter-bar` and `filter-chip` (proposal c31):
  `FilterField` has four new fields (`kind`, `operators`, `unit`, `icon`), `FilterBarWords`
  seventeen (`no_field`, `contains`, `between`, `at_least`, `at_most`, `after`, `before`,
  `operator`, `value`, `from`, `to`, `since`, `until`, `search`, `empty`, `range`, `months`) and
  `Glyphs` one (`list_filter`): code that builds them field by field breaks. `FilterOperator` has
  eight new variants (`Is`, `IsNot`, `Contains`, `Between`, `AtLeast`, `AtMost`, `After`,
  `Before`): a match without a catch-all no longer compiles. `Filter::keeps` compares without
  case, and `Filter::complete` reads the operator (a range with one end is complete). A whole
  range is said with an empty operator (`FilterBar::said`). Add with no filter is `list-filter`,
  a column and Filter, two columns wider; Add and Clear all wrap together, so a bar may take a row
  more.

- The code editor: `EditorEvent` has a new variant, `Copied`, and `CodeEditorWords` ten new
  fields (`find`, `replace`, `next`, `previous`, `match_case`, `by_word`, `replace_one`,
  `replace_all`, `close`, `replaced`): code that matches the event without a catch-all, or builds
  the words field by field, breaks. A movement key without Shift now ends a selection (Left and
  Right at its start and its end), and a key that moves nothing answers `Ignored` where PageUp,
  PageDown and Home at the document's edge answered `Moved`.

- The dashboard panel draws an arranged grid's tools: `PanelTool` has three new variants (`Grip`,
  `Size`, `Remove`) and `PanelEvent` three (`Move { later }`, `Size`, `Remove`), so a match on
  either without a catch-all no longer compiles. `PanelLayout` has three new fields (`grip`,
  `size`, `remove`) and `Glyphs` one (`stretch`): code that builds them field by field breaks.

- `TableState::on_columns` is gone, replaced by `TableState::bar_stop` (`Option<BarStop>`: `Sort`,
  `TableView`, `GridView`, `Columns`), as the bar now has more than one Tab stop. `TableState` has
  four new public fields (`bar_stop`, `sort_menu`, `view`, `date`), `Column` one (`date`),
  `TableWords` three (`sort`, `table_view`, `grid_view`) and `Glyphs` one (`arrow_up_down`): code
  that builds them field by field breaks. `TableEvent` has a new variant, `View`, and `TableHit`
  four, `Sort`, `SortMenu`, `View` and `Calendar`: a match without a catch-all breaks.
- Stacked cards stand in the table's frame under its bar, a blank row (regular) under the bar and
  a column in from the frame, the range on the frame's bottom line, where they filled the box
  unframed and without the bar; a stacked table is taller for the same rows, and `Table::hit`
  finds its cards where they are now drawn. Over cards Left and Right move to the card before and
  after (the spec's grid keys), where they opened and closed a detail or a branch.
- A content-sized date column (`Column::date`) in a table that edits is two columns wider, room for
  its editor's pick.

- The track roster's filters are a filter bar's: `RosterState::affiliations` and
  `RosterState::kinds` are gone, replaced by `RosterState::filter` (a `FilterBarState`, its
  `filters` keyed `affiliation`, `kind` and `state` by the affiliations' and kinds' keys and the
  states' words). `RosterFocus` has a new variant, `Filters`, and `RosterEvent` two,
  `FilterMenu` and `Filtered`: code that matches them without a catch-all breaks. The roster's
  bar is a row taller (more where the filters wrap), so its list starts lower.
- The table follows sokkel-design 88a286d's answer to proposal c30: Up from the head row (or from
  the first row where no head sorts) no longer reaches the bar's Columns button, which is a Tab
  stop of its own before the table's (Shift+Tab from the table, or `Table::enter` as focus arrives
  by Tab); Down and Escape no longer leave the button. An app that moved focus to the table by
  Tab calls `Table::enter` and passes on a Tab or Shift+Tab the table answers `Ignored`.
- `popup::Item` has a new field, `fixed`, and `Glyphs` one, `columns`: code that builds them field
  by field breaks.
- `Key` has a new variant, `Key::F(u8)` (a function key: F2 opens a table's cell), so a match on
  `Key` without a catch-all no longer compiles.
- `TableEvent` has two new variants, `Reordered { from, to }` and `Columns`, and `TableHit` five,
  `Grip`, `Columns`, `Menu`, `ColumnUp` and `ColumnDown`: a breaking change for code that matches
  them without a catch-all.
- `TableWords` has five new fields (`columns`, `move_up`, `move_down`, `move_row`, `row_moved`),
  `Column` one (`hideable`) and `TableState` six (`columns`, `hidden`, `menu`, `on_columns`,
  `lifted`, `said`): code that builds them field by field breaks.
- A table with a bar now draws the Columns button at the bar's end, the count before it, as the
  spec's `reorderable` and `hideable` default to true; `Table::reorderable(false)` and
  `Column::hideable(false)` leave a column out of it.

### Added

- `Table::column_heads(false)` draws the rows without their column heads (`columnHeads`): no head
  row, the rule kept under the bar, and with a bar and a column that sorts the bar holds the sort
  menu's button and its menu in their place, as over cards; Up from the first row reaches no head
  row (sokkel-design 47b3025 answers c32).
- `Table::view_hovered`: the view switch's button under the pointer, the view not shown then in
  `foreground` on the hover ground.
- The grid view draws a group's head as a row across the grid before its cards where the rows are
  grouped (`TableState::grouped_by`), each group starting a line of its own, groups a blank row
  apart at regular; Up and Down move to the same column of the line of cards before or after. While
  the first rows load, placeholder cards (a card's box, a placeholder bar a line) fill the view in
  place of the table's placeholder rows. The active card takes `focus-mark` in `ring` at its title
  line's start, as a row does. On the `table` sheet: the grid grouped, the grid loading and rows
  without heads.
- An arranged panel's configure tool (`Arranged::configurable`, the app's `onConfigure`): `settings`
  after the grip, `dashboardArrange.configure` in the status line on focus, Enter or Space giving
  `PanelEvent::Configure`. `DashboardPanel::hover` draws the tool under the pointer on the tool's
  hover paint, and remove on button's `destructive-hover` paint (its flat ground on the card).
  `DashboardPanel::size_row` gives the size menu's row of the panel's own width.
- `kiosk`: `Kiosk`, patterns/kiosk's frame for a wall, as patterns/kiosk's `cells` note says (proposal c39): a head with the
  app's mark, the title, quiet actions and the clock; counters as `Stat` tiles in equal columns;
  the stage taking the rows left (at least 8); the aside beside it from 90 columns of the frame's
  own room (`AsideWidth`: 30, 38 or 46 columns, scrolling by itself) or under it; the foot. Below
  90 columns it stacks and scrolls down, never sideways. PageUp, PageDown, Home and End, where the
  focused stop does not take them, scroll the aside while the focus is in it beside the stage,
  otherwise the frame, and the aside beside the stage while the frame fits: the app names the
  piece the focus is in (`Kiosk::handle(state, key, focus)`), and names a stop it drew in the
  aside where `KioskState::shown_in_aside` puts it, bringing it into view with
  `KioskState::reveal_in_aside`. The head wraps the clock to a second row first, then the actions;
  the clock is the statistic role wide and the page role stacked (patterns/kiosk's `cells`, open
  question C39). The app draws the mark, the stage, the aside and the foot in the cells
  `Kiosk::render` hands it. On the `kiosk` sheet and in the new `10_wall` example, where Tab
  reaches the sources in the aside.
- `ShellApp::page_flush` and `Shell::page_flush`: the page takes the content to its edges, without
  the page's inset, for a frame with padding of its own such as the kiosk.
- `Stat::rows`: a tile drawn at least that many rows tall, so a row of tiles is even.

- The camera wall's asleep state and facts, as proposal c38 reads the spec. With
  `CameraWall::wakes` an asleep tile shows the wake in the middle of its picture (the moon and
  `View {name} live` on the wake's flat ground), the tile's one Tab stop, Enter or a press waking
  it (`CameraWallEvent::Wake`); without it, the moon alone in `terminal-faint`. The asleep picture
  is handed back as any other, its dimming the app's. `CameraFact` (a label, a value, the app's
  icon) draws as chips after the name on the foot row, whole ones only, the last going first; the
  pointer over one says its label in the status line (`CameraWall::tip`). The video sheet shows
  Fuel pier asleep with its battery and signal, and Juniper yard behind live.

- The composer's drop, dictation and video dialog (proposal c37): `Composer::accept` and
  `composer::accepts`, `Attachment::from_file`; `Composer::dictation` with `Dictation`,
  `DictationPhase`, `DictationProblem` and `DictationWords` (the microphone, its strip, the
  failure's rows, Escape), `ComposerState::insert_transcript`; `Composer::render_player`, a
  video's dialog with the room for the app's picture. The example `10_composer`.

- The chart's kinds beyond the time series, as proposal c36 reads them in cells: `ChartPanel`
  with `ChartKind` (`Bar` up or along, grouped or stacked, in eighth blocks; `Gauge`, the figure
  over the meter's track and the steps' band; `Heatmap`, cells in the scale's flat colors, one
  color in four shades; `Donut`, a bar of its slices with the total and a legend of figures;
  `Funnel`; `Waterfall`, rises in `good`, falls in `critical`, the total, joined by dashed rules),
  and `BarGauge` with `GaugeBar`, a row a reading. Each says its tooltip for the status line
  (`say`, a heatmap's `say_cell`), finds the category under the pointer (`category_at`,
  `cell_at`), hides what its legend names (`hidden`, `legend_areas`, `legend_focus`) and gives the
  rows its panel takes (`height`). Without color a bar's cells are whole and each series takes a
  shade by its order, its legend swatch too. The time series panel now draws its axes, grid,
  steps, marks, targets and legend through the same pieces. The gallery's `charts` sheet shows
  them all.

- The filter bar's text, number and date fields (`FilterField::text`, `FilterField::number`
  with `unit`, `FilterField::date`, `FilterKind`): an editor's operators as radio rows, then the
  value's field as one row of a text field's control (a range's From and To with an en dash
  between, Left and Right at an end crossing to the other; a number's unit after it; a date
  typed as `YYYY-MM-DD`), Enter closing it. `Filter::keeps_number`, `Filter::keeps_date`,
  `Filter::with` and `Filter::with_operator`; the chip says a number grouped with its unit and a
  date as `Nov 2`, a range with `range`, an open end with `at least`, `at most`, `from` or
  `until`.
- A search row leads the fields menu and a set's editor where they hold more than eight rows
  (`SEARCH_PAST`): `search` in faint, what is typed or the placeholder (`fields`, `search`);
  Space types into it, Enter picks or ticks, `no_field` or `empty` when nothing matches
  (`FilterBarState::query`, the cursor at `FilterBarState::cursor_position`, which the track
  roster takes while its bar's menu is open).
- The `filters` sheet: the bar with nothing filtered, set, wrapped, and each menu open.

- The code editor's selection, bracket matching and find bar, as proposal c33 reads them. Shift
  with an arrow, Home, End, PageUp, PageDown, Ctrl+Home or Ctrl+End selects; Ctrl+A selects
  everything and Ctrl+L the caret's line, again the next; Ctrl+Left and Ctrl+Right step by words;
  Ctrl+C, Ctrl+X and Ctrl+V copy, cut and paste within the editor (`EditorState::clipboard`,
  `set_clipboard`); typing, Enter, Backspace, Delete and a paste replace the selection; Tab and
  Shift+Tab indent and outdent every selected line (`EditorState::selection`, `select`,
  `selected`). The selection on its flat ground, a selected line break the cell after its line,
  reverse video in sixteen colors and without color. The bracket beside the caret and its partner
  on the focused selection's ground, underlined in its ring, while the text has focus.
  `CodeEditor::search` adds the find and replace bar (`FindFocus`, `EditorState::open_find`,
  `find_open`, `find_focus`): Ctrl+F, F3 or Ctrl+G and Shift+F3 or Ctrl+Shift+G, the query and
  replace fields, next, previous, match case, by word, replace, replace all and close, wrapping in
  the box's top rows over a rule; matches underlined in `warning`, the current one selected.
- `app::Program::copies`: while it is true Ctrl+C goes to the program instead of quitting.
- `10_editor`: a job's definition edited in a real terminal with the selection, the clipboard and
  the find bar.

- The dashboard panel's arranged grid tools, as proposal c35 reads sokkel-ui's `DashboardArrange`
  (`DashboardPanel::arranged`, `Arranged`, `ArrangeWords` by message id `dashboardArrange.*`): the
  grip (`grip-vertical`), the size menu's button and remove (`x`) after expand and the menu's
  button, three columns each. `,` and `.` on the grip move the panel a place earlier and later,
  as the arrows do (`PanelEvent::Move`, `dashboard::arranged_step`, applied with `move_item` and
  said in the status line, `ArrangeWords::moved`); a press and a drag carry it over the others,
  live (`dashboard::arranged_drag`), the held grip on the tool's hover paint. The size button
  opens a dropdown of the six widths, the panel's own chosen (`DashboardPanel::size_menu`,
  `Span::ALL`); remove takes the panel out. In a narrow panel the stale mark, the actions and the
  tools take a second head row (`DashboardPanel::head_wraps`), and a tool with no room is not
  drawn, the panel's own giving way first. 09_dashboard arranges its panels on `a` (or `arrange`
  with `--frame`), and `make specimens` draws them moved, with the size menu open and a sixth, at
  80 and 120 columns, light and dark, in color and in sixteen colors.

- The table's grid view (`Table::grid`, `Table::card_width`, `TableState::view`, `TableView`): the
  bar's Table and Grid buttons, each a Tab stop; cards as many a line as are at least 23 columns
  wide (12rem), Up and Down moving a line of them, Left and Right a card, the wheel a line.
- The bar over cards, stacked or in the grid: the search, the count and the sort menu's button
  (the order's arrow and the sorted column's name, else Sort), its menu (As given and the columns
  that sort as radio rows, then Ascending and Descending) choosing with the menu open; Escape back
  to the button, Tab on. The bar's controls are Tab stops in their order along it, Shift+Tab from
  the table reaching the last (`Table::enter`).
- A date editor (`Column::date`, `Table::today`): the date field's input in the cell with its pick,
  Enter, F2, a press, Backspace or Delete opening it, Down its calendar under the cell (the arrows
  move the day, Enter or a press picks and saves); Enter saves and moves down, Tab saves and moves
  on, Escape drops it; a date that does not read stays open, its issue in `Table::tip`.
  `TableState::is_editing` says whether a cell is open. 03_table has a Ran on date column (`e`
  turns editing on) and offers the grid; the table sheet shows the view switch, the grid with its
  sort menu open, a date cell on its calendar and stacked cards under their bar (proposal c32).

- `filter_bar`: `FilterBar`, sokkel-ui's filter bar on set fields as proposal c31 reads it. A chip
  a filter (the field's control while nothing is ticked; set, the facet and operator quiet and the
  value on `accent` with a remove), Filter (or `plus`, Add filter) and Clear all; the fields menu
  and each filter's editor (the operators `is any of` and `is none of`, then the values ticked,
  each with its icon) are dropdown menus drawn over what the bar stands in
  (`FilterBar::render_menu`). `Filter::keeps` filters a listing's rows.
- The track roster draws its filter bar under the search, count and sort
  (`TrackRoster::filter_fields`, `TrackRoster::filter_bar`, `TrackRoster::filter_words`): the
  affiliation (each with its dot), the kinds there are (each with its shape) and, when a track has
  one, the states. Tab goes the search, the sort, the bar's stops, the list; its menus take the
  keys and the pointer while open. `Affiliation::token` names the color token an affiliation is
  drawn in. The map sheet shows a kind filtered away and a new filter's editor open.
- The table as sokkel-design 88a286d answers proposal c30. The row grip leads the first cell
  after the select column and before a detail's chevron, and a card's title line before its box;
  `muted-foreground` at rest, `foreground` on the hover ground under the pointer
  (`Table::grip_hovered`) and while a press holds it, where it was `ring`. The Columns button is
  the `columns-3` icon alone (`Glyphs::columns`), a ghost icon button three columns wide, its name
  in the status line while it has focus (`Table::tip`). In its menu a column that does not hide is
  a check row whose tick stays, in `muted-foreground` (`popup::Item::fixed`), where Space and
  Enter do nothing, rather than an inset row; Tab from the menu goes on to the table. Stacked
  cards draw no Columns button. 03_table goes round its stops by Tab (the search, the Columns
  button, the table) and lights a grip under the pointer; the table sheet shows the button with
  focus, a column that does not hide and a grip under the pointer.
- sokkel-design pinned at 88a286d: `columns-3` in glyphs.json and the cell rule for a menu row's
  move buttons.

- The table's row reordering, as sokkel-design 2d7584f's cell rule says (`onReorder`,
  `Table::reorder`): while the rows are drawn as given (not sorted, grouped or a tree), `,` moves
  the active row a place up and `.` a place down, where the web takes Alt with ArrowUp and
  ArrowDown; a grip (`grip-vertical`) stands two columns before each row's first cell and in a
  card's title line, and a press on it and a drag move the row over the others. Each move is a
  `TableEvent::Reordered` the app applies to its rows (`move_item`); the active row, the
  selection and the open rows follow it, and `Table::tip` says `rowMoved`
  (`nightly-export moved to 2 of 6`) until the next key. In a table that edits, `,` and `.` stay
  the move's keys and any other character, Enter or F2 opens the cell.
- F2 opens a table's active cell holding its value, as Enter does (`Key::F`).
- The table's columns menu (`reorderable`, `Column::hideable`): the bar's Columns button, reached
  from the head row by Up (from the first row where no head sorts) and opened by Enter, Space or
  a press, lists every column but the first as a check row with its up and down chevrons; Space
  or Enter shows or hides one, `,` and `.` move it a place (its `moveUp` and `moveDown`, also by a
  press on a chevron), Escape goes back to the button. The order and the hidden columns are
  `TableState::columns` and `TableState::hidden`; every part of the table (heads, rows, cards,
  widths, the editing cell, hits) draws the columns so arranged. `Table::tip` names the
  highlighted column's moves with their keys.
- `move_span`, `move_item` and `moved_index` (from `sortable_grid`), the arithmetic every reordering
  part shares: `RailMove::apply` and the table use them. `KeyPress::place_move` reads `,` and `.`
  as the cell rule's earlier and later, for the rail and the table.
- 03_table reorders its rows and opens its columns menu; the table sheet shows rows that reorder
  and the columns menu open.

- The rail's reordering, as sokkel-design 2d7584f answers proposal c29 (`onReorder`): in a group
  with `RailGroup::reorder`, `,` moves the focused entry a place up and `.` a place down, a parent
  with its children and a child among its parent's, focus staying on it. The app hears a
  `RailMove` (`ShellApp::reorder`) and applies it (`RailMove::apply`, `RailGroup::apply`); the
  status line says the move (`Rail::moved`, sortable-grid's `moved`) until the next key. `,` stays
  the settings' key everywhere else. `Rail::reorder` finds the move.
- The rail's foot items besides the account (`Rail::foot_items`, `RailFootItem`), as rail's
  `cells.pieces.footCell` says: one row each, stacked up from the foot row in the order given, the
  account (or else the last item) on the foot row, no blank row between, the foot cell's rule over
  the topmost at regular. Collapsed and in a strip an item is its icon alone, centered, named in
  the status line while it has focus (`Rail::foot_tip`); expanded, its icon and label. Each is a
  stop before the account; Enter, Space or a press goes to `ShellApp::foot_item`
  (`ShellEvent::FootItem`, a new variant). 06_shell's rail holds Run log over the account, and
  its projects reorder.

- The run timeline's legend wraps, as parts/run-timeline says (`sizes.legend`): its entries go
  onto further rows instead of being dropped, the hint stands at the end of the last row where it
  fits and on a row of its own where it does not (its words wrapped when wider than the row), and
  the ruler and the lanes stand under however many rows it takes.
- A time zone by name: `TimeZone` (`Europe/Oslo`, the system's own, or a fixed offset), read from
  the IANA database through `jiff`, a new dependency. `RunTimeline::time_zone` and
  `RunTimeline::zone` write the ticks on the zone's clock, a step of a day landing on its midnight
  across a change of its clock, as sokkel-ui places them.
- `cells::flow`: pieces laid out in rows that wrap, the one layout the problem's actions, the item
  card's status, the detail pane's verbs and the task card's actions and facts already shared.

- The clip timeline (`ClipTimeline`), from parts/clip-timeline and its `cells` note: tracks of
  two rows under a ruler of timecode, headers with the kind's icon and the Mute or Hide and Lock
  toggles, clips in their colors with labels and waveforms, titles dashed, the chosen boxed, the
  playhead and its knob; keys to walk, seek, choose, nudge (`,` and `.`), split and delete; a
  pointer to scrub, choose, move and trim with snapping, the landing and the card; drops of a
  thing the app carries from another part. On the `video` sheet, now taller. Its glyphs are
  glyphs.json's (`film`, `audio-lines`, `type`, `volume-2`, `volume-x`, `lock`, `lock-open`,
  `eye`, `eye-off`, `playhead-knob`, `dashed-across`, `dashed-down`), and `BoxGlyphs` has the
  box's `tee_top`, `tee_bottom` and `cross`.
- `KeyPress::shift`: Shift held with a key that types no character (an arrow, Delete,
  Backspace), where the terminal reports it; `KeyPress::named` reads `delete` and `shift-` with
  such a key. `KeyPress` has a new field, so a struct literal of it needs `shift`.
- The repeated group's drag grip, as parts/repeated-group and its `cells` note say
  (`RepeatedGroup::drags`, a `RepeatedDrag` around the form): inside one, each row of a group
  that moves its rows has `grip-vertical` a column before a gap of one before its box, level with
  its head, a stop before Move up (`RepeatedFocus::Grip`). With the grip focused Up and Down move
  the row a place with the focus following it, Space or Enter picks it up and puts it down
  (`RepeatedEvent::Picked`, `RepeatedEvent::Dropped`), and Escape puts a picked-up row back. A
  press on the grip picks the row up, a drag over another row's box moves it there, and letting
  go puts it down. The held row's box is edged in `ring` (`RepeatedState::lifted`). The grip's
  name and each move are said in the status line as the sortable grid says them (`Move Item 2`,
  `Item 2 moved to 1 of 3`; `RepeatedGroup::drag_words`). On the `fields` sheet, now taller.
  `RepeatedFocus` and `RepeatedEvent` have new variants, so an exhaustive match on either needs
  arms for them.
- The task card draws its state as a status chip, as parts/task-card says: the chip in the
  state's tone (paused `warning`, done `good`, failed `critical`, executing `info`, pending
  `neutral`) on the card's `flatOn` ground, with the state's dot before its word; executing's dot
  is drawn still (principle 21). `Chip::dot` gives any chip a status dot; `TaskCard::state_chip`
  is the card's. Pending wears the neutral chip until the contract resolves a `status-pending`
  wash (asked in proposal c13). On the `content` sheet, now with a pending and a failed card.

### Changed

- Builds sokkel-design a2f7425 (#280 and #281), which answers proposals c32, c33, c35, c36, c37
  and c38: the table's grid view, bar and date editor, the code editor's selection, bracket and find
  bar, an arranged grid's tools, the chart's other kinds, the composer's drop, dictation and video,
  and the camera wall's wake and facts, each now drawn as its part's `cells` note reads it
  (below). `code-editor.base.focus.selection` is gone from the resolved file; the bracket pair
  reads `matchingBracket`.
- The README lists the examples `10_composer` and `10_wall` beside `10_editor`.
- The table's view switch is the `table` and `layout-grid` icons alone (`Glyphs::table`,
  `Glyphs::layout_grid`), three columns each and a column apart, where it said Table and Grid; each
  says its name (`tableView`, `gridView`) as `Table::tip` while it has focus. The view not shown
  draws its glyph in `muted-foreground`; in sixteen colors and without color the view shown is
  reverse video across the whole button.
- A date cell's calendar is the date field's popup: under the cell lined up with its start, drawn
  over the rows and past the table's frame into the window the table is drawn in where it must, and
  above the cell where the window has no room below, where it was held inside the frame.
  `Table::hit` answers a press on it past the table's box, so an app routes a press outside the
  table to it while a date cell is open.
- The arranged panel's size tool draws `stretch-horizontal` from glyphs.json (ASCII `=`, was `-`).
- The code editor follows code-editor's `cells` note (C33): the bracket pair on
  `code-editor.base.focus.matchingBracket`'s flat ground, underlined in its flat ring (the
  selection's focus paint is gone), reverse video and underlined in sixteen colors; a match on
  `searchMatch`'s rest ground and the current one on its `selected` ground over the selection,
  the warning underline only in sixteen colors and without color; the find bar's fields in
  `searchField`'s rest and focus paints and its buttons in `searchButton`'s, where they were the
  field's and the outline button's; Shift+Enter in the query goes to the previous match.
- A hidden legend entry (bars, slices, stages and the time series' legend) is drawn in
  `chart.base.hidden.legendItem`'s `faded.hidden` ink, its swatch `swatch-hollow` (`□`, ASCII `o`)
  at every depth and its name struck where the terminal draws struck text, where `faint` stood in
  with the series' swatch.
- In sixteen colors a bar that starts inside a cell (below zero, a waterfall's step) keeps its
  eighths: that cell is reverse video with the bar's index as its ink, where it rounded to a whole
  cell.
- Without color the first series (`█`) keeps its eighths at a free end (by reverse video where it
  starts inside a cell); the other series still end on whole cells in their shades.
- A heatmap on several tokens draws the first token's `░` and `▒` as its two lowest levels and then
  each token a whole block, as the web's scale steps, where every level was a whole block.
- `Glyphs::bar_levels` and `Glyphs::shades` are glyphs.json's (`bar-levels`, `shades`), no longer
  sokkel-tui's own.
- The composer's dictation strip draws the voice's level in `primary` (the web's bars while
  listening), where it was `foreground`; the words heard stay in `muted-foreground`. The
  microphone and a video chip's play are `glyphs.json`'s `mic` and `play` (C37). A recording's
  row is a file's with its duration and no waveform. The `chat` sheet shows the words heard and a
  recording's row.
- The camera wall's wake under the pointer takes the tile's hover flat ground
  (`camera-wall.base.hover.tile`), reverse video in sixteen colors and without color, where it was
  drawn as at rest (C38). `CameraWallState::hovered_wake` holds it; the pointer's moves set it.
- On an asleep tile drawing the app's picture, enlarge is a Tab stop of its own after the wake
  (C38): its focus is the ring beside its three columns in the button's flat ring, reverse video
  without color, its words in the status line, and Enter takes the tile large.
  `CameraWallState::focused_enlarge` puts focus there. The `video` sheet shows both.
- `Glyphs::moon` reads glyphs.json's `moon` (`☾`, ASCII `z`), no longer sokkel-tui's own.
- Builds sokkel-design 03578cd (#279), which answers proposal c31 with the parts `filter-chip`
  and `filter-bar`. A filter chip's colors are `filter-chip.<unset|set>.rest.container`'s flat
  paints, the set edge primary at 40 percent laid over accent rather than `primary`; its face
  is washed in `filter-chip.<v>.open.face` while its editor is open and `hover.face` under the
  pointer (`FilterBarState::hover`, motion over the roster's bar), the remove in
  `filter-chip.base.hover.remove`. Add and Clear all are drawn in `filter-bar.base.<state>.add`
  and `.clear` (`muted-foreground` at rest) rather than the ghost button's ink. The fields menu is
  30 columns wide and an editor 38.
- Builds sokkel-design 2d7584f (#270), which answers proposal c29: rail's `cells` note now holds
  the strip, its compact account, the link home and the edge as sokkel-tui draws them, the foot's
  items stacked up from the foot row, and `,` and `.` as the cell rule for a move a spec gives Alt
  with an arrow. The pin move alone changes no specimen. The rail's layout keeps its entries' stops
  above its foot's rows, as it draws them.
- `RunTimeline::height` takes the box's width, as the legend's rows depend on it. A run timeline
  with no zone given writes its ticks on the system's own zone (the spec's default), no longer UTC;
  `RunTimeline::utc_offset` still sets a fixed one.
- The `ops` sheet is a row taller at each width, so the tour under the run timeline is drawn whole.

- Builds sokkel-design a13fe9c (#264), which answers proposal c28, picture zones in cells: a
  region's fill and edge are its tone's (`picture-zones.<tone>.rest.container`, and
  `.selected.container` picked) for primary, warning and critical, still only where no picture is
  drawn and not in sixteen colors, in place of `picture-zones.base.rest.region`, so a warning or
  critical region is filled and a picked one takes the picked fill; a focused handle's corner
  moves the larger step (five hundredths, or the fifth cell's middle where that is farther) on
  Shift with an arrow where the terminal reports it and on PageUp, PageDown, Home and End; and a
  stepped line's diagonals are glyphs.json's `line-rising` and `line-falling`, its picked across
  and down the heavy box's (the map's shared stroke, so the map layers read them too, unchanged).
  `ZoneTone::name` gives a tone's name. By the same cell rule the playback timeline's playhead
  moves a tick on Shift with an arrow, and the run timeline's handle shifts the runs a tick's step
  on Shift with an arrow and on PageDown and PageUp. On the `video` sheet Gate is picked over no
  picture.
- Builds sokkel-design 68629be (#261), which answers proposal c27, the clip timeline in cells:
  a faded clip (carried, or on a muted or hidden track) takes its color's `faded.faded` ground,
  edge and ink in place of a dropped wash; the waveform is in its color's waveform ink
  (`clip-timeline.<color>.rest.waveform`, `solid`), the faded edge in a faded clip, and a silent
  column is blank, not the lowest level; PageDown and PageUp move the playhead a second, and so
  does Shift with an arrow where the terminal reports it; Shift with Delete or Backspace ripples
  there (`ClipTimelineEvent::Delete` now carries whether to ripple, so a match on it needs the
  second field); Shift with Enter adds a clip as Ctrl does; the playhead over a label's letter or
  a waveform's level keeps the glyph, in primary on the clip's ground, in place of its down
  glyph; and every glyph it draws is read from glyphs.json. On the `video` sheet a pause in
  voice-grace shows the blank silence.
- Builds sokkel-design 59897d5 (#256), which answers proposals c25 and c26: the shell's panel
  toggle draws glyphs.json's `panel-right` (the same `◨`, ASCII `]`) in place of sokkel-tui's own;
  `cells::XL_COLS` is `cells.breakpoints.xl` (150 columns), checked against the index as md and
  lg are; the panel's strip follows the shell's `cells.pieces.panelStrip`: its rule in
  `side-panel.base.rest.panel`'s edge, and a tab's label in the help role under an icon and the
  label role in a one-row strip, so the open tab under an icon is no longer bold.

### Fixed

- `08_gallery` no longer panics stepping onto the `chat` sheet at 120 columns: its own list gave
  chat 167 rows where `make specimens` gave 201, and the call stage's caption was written past the
  buffer's end. The list is now the one place a sheet's rows are kept (`08_gallery sheets` says it
  and `make specimens` reads it), a sheet between the two widths gets the rows it measures, and
  the caption clips. A test draws every sheet at 120 and 80 columns, in each theme, scheme and
  charset, at its listed rows and asserts nothing is drawn past them; it found the `table` sheet
  cut off mid-card (now 206 rows) and the `palette` sheet's settings dialog filling whatever rows
  were left (now its own 26, or 28 below md, as the specimens drew it).

## 0.16.0 (2026-12-05)

Draws sokkel-design e5af65b (sokkel-design #245: camera-wall's tile stands on `terminal`, C10's
span decided, the mention list's `cells` note and Home and End; #241, C10's second point: a track
color's stepped-back form and selected wash in cells are primary's; the video parts in cells since
#236).

### Fixed

- In sixteen colors a focused `mentionMe` chip (the reader's own mention) looked as it does at
  rest: both reverse video. Focused, it now takes the ring (`focus-ring-start` and
  `focus-ring-end` in `ring`) in its padding columns on the terminal's own ground, its words still
  reversed, as a chip's focus is the ring at its ends. On the `content` sheet.
- In sixteen colors a mention chip in the markdown view (and so in the message composer's preview)
  has a ground: its faint `primary/12` wash took the terminal's ground and, in a light theme, its
  `primary-ink` the terminal's ink, so the chip read as body text. The chip now takes its ink's
  index (ansi-blue) as its ground, padding and all, and `Look::finish` draws its words in whichever
  of the terminal's two colors reads on it, in both schemes; a focused one is reverse video on the
  terminal's own colors. The reader's own (`mentionMe`) is unchanged.
- Below md the account in the drawer's foot is a Tab stop after the drawer's entries, as it is in
  the rail's foot: Enter or Space opens the account menu, and closing it gives focus back to the
  account. It opened only with a press before.
- Below md the top bar's menu button is a Tab stop, the first, with the frame's focus look; Enter
  or Space opens the drawer. While the drawer is open focus stays inside it (Tab and Shift+Tab go
  round its entries and the account, the keys of the page under it are quiet, Ctrl+K still opens
  the palette), and Escape closes it and gives focus back to the menu button.

### Added

- The mention list both composers share (`mention_list`): `Mentions` (the app's people, a
  `MentionPerson` list matched by name and handle as typed, or `Mentions::search`, the app reading
  each query from `MentionState::asked` and answering with `MentionState::answer`), drawn over
  everything by `Composer::render_layer` and `MessageComposer::render_layer` as a popup over the
  caret's line (30 columns, at most 15 rows, the dropdown menu's paints, the chosen row on
  `accent`), each person a row of name, detail and `@handle`, `No one by that name` or
  `Searching` with the spinner when there is no one to show. Down and Up stop at the ends, Home and
  End reach them, Enter or Tab puts `@handle` and a space in with the caret after it (Enter never
  sends; both wait while the search answers), Escape closes it until the next `@`; the pointer
  chooses and a press picks. The message composer's mention puts an `@` in and opens it
  (`MessageComposer::mentions`). Words by message id (`MentionWords::by_id`: `mention.label`,
  `mention.empty`, `mention.searching`); `Mentions::ids` (`onChange`), `Mentions::tip` for the
  status line, and `mention_query`, `insert_mention`, `match_people`, `mentions_in` as
  lib/mentions reads them. `MentionPerson` moves to `mention_list` (still re-exported from
  `markdown_view`) and gains `detail`; a popup `Item` gains `aside`, quiet words after its label.
  On the `chat` sheet.
- The video parts, as sokkel-design's `cells` notes read them since proposal c10 was decided
  (principle 21): `DetectionTimeline`, `CameraControl`, `DetectionOverlay`, `VideoFollow`,
  `CameraWall` and `DetectionGallery`, with `detections` (`Detection`, `Sample`, `DetectionSpan`,
  `Share`, and `Picture`, the area in cells and the part of the picture a part hands back to the
  app, which draws every picture). `cells::picture_rows` and `cells::PX_PER_ROW`
  (`cells.pxPerRow`): a 16:9 picture `w` columns wide is `round(w * 9 / 32)` rows. A held
  direction or zoom stops 500 ms after the last press, at once on a reported release
  (`CameraControl::release`). A track color's stepped-back form, selected wash and lost crosshair
  are `primary`'s, as the owner decided on C10's second point: a mark of any affiliation steps
  back to `primary`'s `faded.steppedBack` form and a selected one is washed in `primary`'s selected
  flat ground, its outline and a mark at rest keeping the track color. A timeline span is drawn at
  its full-strength form, its hover form, as C10 decides for cells (sokkel-design e5af65b).
  On the new `video` sheet.
- Hover on the camera wall and the detection gallery. The wall's tiles stand on `terminal` since
  sokkel-design e5af65b, so `base.hover.tile`'s flat form is a step on the dark tile (in light
  `#252a2f`, no longer near-white): with `focus_change`, the pointer over a tile lays it on the
  tile's cells where no picture is drawn (all of a tile without a picture), the chips and the name
  row keeping theirs. With `selects`, the pointer over a sighting lays the gallery's `hover` wash
  under its rows beneath the crop (selected keeps its own). Both are reverse video in sixteen
  colors (`colorDepth.ansi16`, T1). `CameraWallState::hovered` and `GalleryState::hovered` (a
  field and a builder); `pointer` answers a move with `Moved` when the tile under it changes. On
  the `video` sheet.
- Glyphs from glyphs.json: `arrow_left`, `arrow_right`, `diagonals`, `house`, `zoom_in`,
  `zoom_out`, `scan_eye`, `maximize_2`, `minimize_2`, `video_off`, `box_heavy`; the compass's
  arrows and the map's crosshair are glyphs.json's now (the same characters).
- `ShellState::menu_area` (the menu button as drawn) and `ShellState::drawer_shown`.
- The message composer's markdown preview: Preview draws the draft through `MarkdownView` at the
  message scale, as a sent message is (headings, lists, code blocks with their languages, links),
  the people the composer's `Mentions` knows drawn as mentions, in the text's place inside the
  box, at least as tall as the text was and 21 rows (384 px) at most, scrolling past that (Up,
  Down, PageUp, PageDown, Home, End, Space and the wheel; `MessageState::preview` keeps the scroll
  and the focus in it). Tab steps through the preview's links and copies before going on, Enter
  follows or copies (`MessageEvent::Preview`, the markdown view's event) and never sends. An
  empty draft says `Nothing to preview` in `muted-foreground`. `MessageWords::markdown` (the
  preview's markdown words), `MessageWords::by_id` (`messageComposer.*`), `MessageComposer::math`.
  On the `chat` sheet.

### Changed

- While previewing, nothing is typed, pasted or put in: the emoji picker and the composer's own
  mention are shut with the formats, as sokkel-ui has them, and hiding the toolbar goes back to
  Write. The preview was the draft as plain text, its marks as typed. `MessageWords` gains
  `markdown` and `MessageEvent` gains `Preview`: a breaking change for code that builds the words
  field by field or matches the events with no wildcard.
- The account menu has no scheme of its own (principle 9, contract 0.31.0, sokkel-ui #685): its
  Light and Dark radio rows are gone. Light and dark are chosen in Settings at Appearance and in
  the palette (Switch light and dark); the menu's Appearance opens the settings at Appearance.
- `settings::look_section` is titled Appearance (id `appearance`, was Look and `look`), as the
  section the contract and the account menu name.

### Removed

- `AccountWords::scheme`, `AccountWords::light` and `AccountWords::dark`: the words of the account
  menu's scheme rows, which are gone. A breaking change for code that names them.

## 0.15.0 (2026-12-04)

Draws sokkel-design contract 0.38.12 and the legibility wording after it (be1a3e1, sokkel-design
#222).

### Changed

- Sixteen colors (colorDepth.ansi16, 0.38.12, c24): every paint field draws as the token its
  source names, whatever other token resolves to the same color. A ground under half of its token
  is the terminal's own at rest (a toned row, a banner, a callout, a badge or a chip at rest is
  plain, its tone in its words and edge) and reverse video where it tells a state; a `reverse`
  ground is reverse video only where it differs from the rest ground (a secondary button at rest
  is plain); markdown-view's marks, code-editor's selection and range marks and tree-select's
  matches are reverse video; and the tokens the map once left out (charts, code, the map, tracks)
  take their own indices. Most parts look different in sixteen colors.
- `Look::ansi16_by_source` answers by the same rules.
- Sixteen colors (legibility, 0.38.12 and be1a3e1): words in a hue on the terminal's own ground
  that read under 3:1 against the theme's background take the terminal's foreground; quiet words
  (ansi-bright-black) and a mark there (a state's glyph, an edge, a block fill) keep their index.
  In a light terminal red, yellow and blue words lose their hue; their glyphs keep it, and quiet
  text stays quiet.
- code-editor: a marked line draws in reverse video in sixteen colors.
- playback-timeline: the bars not yet played stay dim (ansi-bright-black) in sixteen colors.

### Added

- `Look::fill_ink(key)`: a paint's ground drawn as block glyphs, as an ink.

## 0.14.2 (2026-12-04)

### Fixed

- Table: in sixteen colors a selected row in a dark theme shows its selection in reverse video, as
  a hovered row does. Its ground (`secondary`) has the same color as `muted` there, and the look's
  color lookup gave it `muted`'s terminal default. The row now goes by the token its paint names;
  the rest of the parts still go by color until the contract answers proposal c24.

### Added

- `Look::ansi16_by_source(key, field)`: in sixteen colors, a paint field as the token its source
  names draws, whatever other token shares its color.

## 0.14.1 (2026-12-03)

Draws sokkel-design contract 0.38.11 (69eacee).

### Changed

- The shell (patterns/shell, 0.38.11): a route change leaves the focus where a part of the new
  page put it while it drew, on a stop of its own (as a markdown view opened at a line does),
  rather than moving it to the page's first stop.

### Added

- `Focus::named_after(mark, id)`: whether a stop was named this frame after a mark.

## 0.14.0 (2026-12-03)

Draws sokkel-design contract 0.38.10 (e2cb5c9).

### Added

- `MarkdownView::line(line, now_ms)` (markdown-view `line`): opens the text at a line of its
  source. Once drawn, the innermost block written across the line, or the first written after it,
  is scrolled into view and marked on `warning/10` (the new `reached` piece) for 2 seconds; it
  opens again when the line or the text changes. In cells the block is no stop of its own: the
  focus leaves the stops, and the next Tab moves to the first stop at the block.
- `MarkdownTree::positions` (`BlockLines`: a block's path in the tree and its 1-based lines) and
  `MarkdownTree::block_at`. A text read here carries its blocks' lines, `%%` comments and the
  frontmatter counted; a tree read with `from_mdast` takes its nodes' `position`.

### Changed

- `MarkdownTree` has a new public field, `positions`: a tree built as a struct literal needs it
  (`..Default::default()`). The tree's types derive `Hash`.
- MarkdownState has two new fields, `opened` and `reached`.
- The run timeline's chosen lane and the map layers cite the contract for what they drew in
  sixteen colors (`colorDepth.ansi16.stateWash`, `colorDepth.ansi16.mapWash`): proposal c23 is
  settled.

## 0.13.2 (2026-12-03)

### Added

- `make specimens` draws each sheet in sixteen colors at 120 columns too
  (`<sheet>-ansi16-light-120`, `<sheet>-ansi16-dark-120`), and the shell below md with the drawer
  over the open side panel, Details pressed (`tidevann-light-80-drawer-panel`,
  `tidevann-dark-80-drawer-panel`).

### Changed

- Sixteen colors: parts leave an ink on a wash of their own color to the legibility rule
  (`colorDepth.ansi16.legibility`, `Look::finish`). The status wall's glow takes its status's
  index under the head's rows; the run timeline's handle keeps its ground, `primary`'s index; the
  playback strip keeps its ground and the Live button's dot its `faint`; a pressed repeat toggle
  keeps its edge. Two stay the parts' own, asked of the contract (proposals, c23): the run
  timeline's chosen lane leaves its `reverse` accent wash out, which would take the runs' state
  colors, and nothing lays a ground over the app's map.

### Fixed

- Map: with ASCII glyphs a measure's middle dot is glyphs.json's `middle-dot` (its ASCII form),
  where it was a `-` of sokkel-tui's own.

## 0.13.1 (2026-12-02)

### Changed

- Draws sokkel-design contract 0.38.9 (52a551f), from 0.38.8 (8166018). The contract takes
  sokkel-tui's reading of the code editor's line variant: Tab and Shift+Tab move focus and no leave
  hint is said, as drawn since 0.13.0.

## 0.13.0 (2026-12-02)

### Added

- `CodeEditorWords` and `CodeEditor::words`: the editor's own word `leave` (`codeEditor.leave`,
  contract 0.38.8), "Tab indents. Press Escape, then Tab, to move on." The status line says it
  (`CodeEditor::tip`) while an editable editor whose Tab indents has focus and no mark speaks on
  the caret's line; sokkel-ui reads it to a screen reader.

### Changed

- Draws sokkel-design contract 0.38.8 (8166018), from 0.38.6 (e5b95a8).
- Rail: a pressed expanded entry's icon takes `entryIcon`'s ink (c22, settled), where it took the
  collapsed rail's `iconEntry`; the color is the same, `sidebar-primary`.

## 0.12.0 (2026-12-02)

### Added

- `RailEntry::press`: a press entry (`onSelect`, no `href`), which acts and changes no place.
  While active it is pressed (contract 0.38.6): no wash and no bar, the accent on its icon alone
  (`sidebar-primary`), its label `foreground` at 450, expanded, collapsed and in a strip.
  `RailEntry::is_pressed` and `RailEntry::is_place_shown` tell the two apart. `RailEntry` gains the
  public field `press`, so a struct literal of it needs one.

### Changed

- Draws sokkel-design contract 0.38.6 (e5b95a8), from 0.38.5 (4db4c56).
- Rail: `active` is the place shown alone; `RailFolds::follow` passes over a pressed entry, which
  is no place. The strip's active label is in the label role (450), as `stripEntry.active` asks,
  where it was in the help role.

## 0.11.0 (2026-12-02)

### Added

- `Look::app_ground` and `Look::app_ink`: a color the app gives as a value (a line's own color) in
  the terminal's depth; in sixteen colors it has no index, a ground in it reverse video and an ink
  in it the terminal's default (`colorDepth.ansi16.appColor`).

### Changed

- Draws sokkel-design contract 0.38.5 (4db4c56), from 0.38.4 (c0a9c93).
- Sixteen colors: the legibility pass in `Look::finish` is now the contract's rule
  (`colorDepth.ansi16.legibility`, 3:1, block glyphs and inks on ansi-black kept), so the parts'
  own answers for an ink on a wash of its own color are gone. A chip, badge, track chip, issue
  count, problem box, markdown callout, tag and mention, and the chat and call controls (a pressed
  reaction, a muted microphone) keep their wash's index, their words drawn by the pass in the
  terminal's farther color, where before the wash was left out; a banner's words keep its tone's
  ink for the pass to answer, where it swapped in `foreground` (proposal c18 settled).
- Line badge: a line's own color has no index in sixteen colors, even one equal to a theme color:
  its ground is reverse video and an ink the app gives the default. The color field's swatches
  (the app's values) take the default ink there too.
- Departure board, service notice: their `cells` notes now say what they drew (proposal c19
  settled). The replacement bus's mark, the stops' separator and a link's external mark are
  glyphs.json's `replacement-bus`, `middle-dot` and `arrow-up-right`; a notice's times stand two
  columns apart, where one stood before; a focused link's ring is in `ring`.

## 0.10.0 (2026-12-02)

### Added

- `Look::wearing_dark` and `Look::is_dark_part`: the look of a part that wears the dark scheme
  and of every part drawn inside it. `CallStage::dark` and `CallStage::look` wear it.

### Changed

- Draws sokkel-design contract 0.38.4 (c0a9c93), from 0.38.3 (333429e).
- Sixteen colors: inside a dark-scheme part a paint whose token the map leaves to the terminal's
  `default` takes terminal's index (ansi-black) for a ground and terminal-foreground's (ansi-white)
  for an ink, resolved by field in `Look::finish`; `reverse` stays reverse video
  (`colorDepth.ansi16.darkScheme`). The call bar stays dark inside the stage in a light terminal,
  where it showed the terminal's light ground before. An ink on ansi-black keeps its index
  (`colorDepth.ansi16.onBlack`) and a call tile stands on the stage's ground with its color on the
  initials, as 0.38.3 drew them; the contract now says both (proposal c21 settled).
- Command palette: under a query the groups go by their best command, ties by rank and then in
  the order given, under fuzzy and terms alike; each group lists its best first, and the app's
  search results stay under the commands. Before, the groups kept their rank whatever matched.

## 0.9.0 (2026-12-02)

### Breaking

- `RepeatField::describe` says the rule without its end (`Every 2 weeks on Monday and Thursday`),
  as the contract's `describe` now does; `RepeatField::summary` says it with its end.
  `RepeatWords` has three new fields, `ends_count`, `ends_until` and `with_end`.

### Added

- The repeat field's end words from the catalog: `RepeatWords::ends_count` ("once", "{count}
  times"), `ends_until` ("until {day}") and `with_end` ("{line}, {end}"), with
  `RepeatField::summary` (the line under the field), `RepeatField::end_words` and
  `RepeatField::last_day`.
- `make specimens` draws each sheet in sixteen colors in the light scheme too
  (`<sheet>-ansi16-light-80`).

### Changed

- Draws sokkel-design contract 0.38.3 (333429e), from 0.38.2 (b6e8a0c).
- Sixteen colors: `terminal` is ansi-black and `terminal-foreground` ansi-white, so the call stage
  stays dark in a light terminal. A token the contract gives an index takes it by name
  (`Look::token`), and the call's two never take over a page role sharing their color (phosphor's
  and darkroom's dark pages). The legibility pass leaves an ink on ansi-black as it is, so a call
  tile's initials keep their kind and its rings their color there (proposal c21).
- Call tile: its ground is its variant's, resolved per color (`call-tile.plain.rest.container`
  without one, `call-tile.<color>.rest.container` with one), where it kept the call's ground
  before; in sixteen colors it stands on the stage's ground, its color on the initials.
- Markdown view: the mention naming the reader takes its own paint, `mentionMe` (`warning/20` in
  `foreground`), in place of the highlight's.
- The call stage's inset ring, the agenda, the message composer's files, the repeat field and the
  series scope dialog draw what their new `cells` notes say, as they did; their docs name the
  notes.

### Fixed

- Series scope dialog: Enter on the choices confirms a change only, as Save does. In a delete it
  does nothing, and only a press on Delete deletes, so Enter can never remove a whole series
  (contract 0.38.3, the answer to proposal c21).

## 0.8.0 (2026-12-01)

### Breaking

- `MessageEvent::Send` carries the files held with the text: `Send(String, Vec<MessageFile>)`.
  `MessageStop` has a new variant, `File(usize)`, for a held file's remove.
- `CallStage::new` takes the page's look by reference for any lifetime and keeps the dark scheme's
  own; the stage draws its tiles and its bar in the dark scheme whatever look they were built with.

### Added

- Three calendar parts in preview from contract 0.38.2, drawn as sokkel-tui's reading while their
  specs have no `cells` note (proposal c21): `Agenda` (several days under heads that stay at the
  top while their events scroll, Today and Tomorrow, all-day events first, the calendar's color
  bar, the line at now, empty days hidden or shown, Tab through the events, Enter opening or
  pressing one), `RepeatField` (the ready rules named from the first day, Custom with every so many
  periods and the weekday toggles, the end as never, a last day or a count, the rule said under it;
  `RepeatRule`, `RepeatField::describe`) and `SeriesScopeDialog` (this event, this and the following
  ones, or all of them, as a choice list in a small dialog, Save or a destructive Delete). On a new
  `calendar` gallery sheet.
- The message composer's `attach` (`MessageComposer::attach_files`): add asks the app for its file
  picker (`MessageEvent::PickFiles`), the files held (`MessageFile`, `MessageState::files`,
  `add_files`, `set_files`) stand between the text and the row with their type, size and remove,
  Send is open with files alone and hands them on, a change to them is `MessageEvent::Files`. A
  paste of nothing but paths of files that exist (what a terminal types for files dropped on it)
  holds them.
- The call tile's `color` (`CallTile::color`, a `Kind`) and `speaking` (`CallTile::speaking`, the
  ring in `good` inside its edge, said as "Speaking").
- The call stage takes focus with fill: `CallStage::focused` (the inset ring), `handle` (Up, Down,
  Page Up, Page Down, Space, Home and End scroll it), `focusable`, `tip` and `CallStageWords`
  ("People on the call"); `CallStage::look`, the dark look its overlay and videos are drawn in.
- Mentions in the markdown view (`MarkdownView::mentions`, `MentionPerson`): each `@handle` of the
  people given drawn as a chip, the reader's own on the warning wash, a stop following the person
  (`MarkdownEvent::Mention`) with `open`.
- `RailFolds`: which parents of the rail are unfolded, a parent that is or holds the active entry
  unfolding at the start and when the active entry moves to or into it; `Rail::folds` draws them.

### Changed

- Draws sokkel-design contract 0.38.2 (b6e8a0c), from 0.38.1 (ee697f2).
- The call stage wears the dark scheme in either scheme (`scheme dark`): its ground, its tiles and
  its bar are drawn with the dark scheme's paints on a light page too. A column's least width is
  `sizes.column.width`; with a bar the tiles keep one blank row and the bar's rows under their last
  row, and the bar stands on the stage's last row (its `cells` note); before, a row off the foot.
- A call tile's initials take the person's kind color (`kind-*`, picked by their name without a
  color) in place of a chart color.

## 0.7.2 (2026-12-01)

### Added

- `CallStage`, the call stage in preview from contract 0.38.1, drawn as sokkel-tui's reading while
  its spec has no `cells` note (proposal c20): the call tiles in two columns for up to four people,
  three for up to nine and four past that, fewer while a column would be narrower than the small
  column (160 px, 19 columns), on the call's ground; the call bar over its foot, a column in and a
  row off it at regular, with its rows at rest kept under the last tile so it never covers a name;
  the app's video and overlay in `tile_areas` and `overlay_area`; `fill` with the tiles scrolled
  under the bar and clipped to the stage. `CallStage::dark` gives the dark-scheme look the bar is
  built with. On the `chat` gallery sheet.
- `CallTile::has_video`.

### Changed

- Draws sokkel-design contract 0.38.1 (ee697f2), from 0.38.0 (7fd955e). The new paints are the call
  stage's.
- The status line's facts: each keeps its whole width, and one with no room left drops out of sight
  whole, from the end, so only whole facts show; only the first fact, left alone in a strip too
  narrow for it, has its value cut short in its own box. Before, the last fact shown had its value
  cut and the first facts went.

## 0.7.1 (2026-11-30)

### Added

- Three transit parts in preview, from contract 0.38.0, drawn as sokkel-tui's reading while their
  specs have no `cells` note (proposal c19), on a new `transit` gallery sheet: `LineBadge` (a
  line's code in a chart or kind hue as a chip's `ChipHue`, in the foreground without one, or in
  the line's own color and ink; `sm`, `md` and `lg`; a least width so badges line up; its name as
  the tip), `DepartureBoard` (`Departure`, `DepartureStatus`, `BoardSize`, `DepartureBoardWords`:
  the head with title, subtitle, track head and clock; each departure's time, a late one struck
  over its new time, badge, destination, status word and mark, track, stops or note, operator;
  narrow under 80 columns of its own width; empty; `lg`) and `ServiceNotice` (`NoticeKind`,
  `NoticeLink`, `NoticePart`, `NoticeEvent`, `NoticeLayout`, `ServiceNoticeWords`: an unfoldable
  with the kind's mark and the times, unfolding into what happens, the lines, the stations and the
  links out, its row and links as stops). `TransitLine` names a line for both.
- `Unfoldable::mark`: a glyph in a color before the heading.
- `Glyphs::separator` and `Glyphs::bus`, sokkel-tui's own until glyphs.json holds them.

### Changed

- Draws sokkel-design contract 0.38.0 (7fd955e), from 0.37.6 (e2ecabf). No paint, cell or glyph of
  a part sokkel-tui already draws moved: the new paints are the three transit parts' and the camera
  wall's. The camera wall's facts and asleep state (0.38.0's breaking change) are left out, as the
  video parts are out of scope here (proposal c10).

## 0.7.0 (2026-11-30)

### Added

- Ten simple parts from their specs, read in cells as proposal c11 says: `Badge` (variants, the six
  kinds, `Kind::of`, an icon, drawn as a link), `Chip` (tones, chart and kind hues, selected, a
  button, a link, a menu's trigger, the remove button, both sizes), `Stat` (plain and tile, the
  dot, unit, change inked by `good`, note, a trend, emphasis, a tile that is a control),
  `GroupLabel`, `Unfoldable` (summary, aside, forced, static rows, content laid out for the app),
  `ChoiceList` (one stop, arrows that move and choose), `DescriptionList` (side by side, stacked,
  in a row, two columns from md, a quiet dash for a missing value), `IssueCount` (the face, its
  words in plurals, the list above it), `ApiLink` (method inks, href, open, the copy button) and
  `Problem` (from its `cells` note: the rule, mark, title, detail with code, technical details,
  actions).
- `Glyphs::rule_start` from glyphs.json, and sokkel-tui's own `external` and `copy` glyphs until
  glyphs.json holds them.
- The gallery's `simple` sheet, drawn by `make specimens`.
- Ten parts from their specs at contract e2ecabf, on a new `fields` gallery sheet: `YesNoField`
  (Yes and No, Clear, unanswered words, `yes_only`), `TimeField` (24 and 12-hour clocks, typed
  times read and written again on leaving, bounds, zone, a list of times), `DateField` (a format,
  ISO always read, bounds, a calendar with day, week and month keys), `ComputedField` (the value or
  its pending words, the why and the formula), `SecretField` (masked input, the reveal, sealed with
  its set note, Replace and Cancel), `ColorField` (hex or `rgb()`, a swatch, a picker of saturation,
  brightness, hue and swatches), `RepeatedGroup` (rows in boxes with Add, Move up, Move down and
  Remove, room for each row's fields), `PeriodPicker` (recent periods of a type, Other period with a
  typed id read by its shape), `TreeSelect` (a tree under a search, single and multiple choice,
  levels loaded on first open, shut rows) and `CodeEditor` (field, pane and line variants, line
  numbers, JSON, YAML, SQL and shell colors, marks, undo, Tab indenting, run). Their readings where
  a spec has no `cells` note are proposal c12.
- Seven content parts from their specs, read in cells as proposal c13 says: `MarkdownView` over a
  `MarkdownTree` (read from text with pulldown-cmark, or from the contract's mdast JSON; headings,
  lists and tasks, quotes, tables, fences with copy, callouts that fold, links between notes, tags,
  highlights, search marks, footnotes, frontmatter, embeds and the app's parts, scrolling itself),
  `JsonTree` (folding to a depth, steps past the limit, its `cells` note as written), `Letter`,
  `ItemCard`, `TaskCard` (its confirm dialog saying Keep), `SortableGrid` (moving cards by the
  arrows, picking up, Escape, the pointer's drag) and `BoardItemPanel` (its checklist ticked by
  keys and presses). Each says its words in the status line by `tip`. On the new `content` sheet.
- Banner: the app's actions and the dismiss at the row's end (`Banner::actions`, `dismiss`,
  `layout`, `hit`, `BannerWords`), the app's icon; in the runtime `ShellApp::banner_actions`,
  `banner_dismissible`, `banner_action`, `banner_dismiss`, the controls as stops.
- Detail pane: a section's actions (`PaneSection::actions`, `DetailLayout::section_actions`,
  `press_section`), wide facts (`wide_fact`), `DetailPane::term_width`.
- Side panel: its head (`SidePanel`, `PanelTab`, `SoleTab`, `SidePanelWords`; `Shell::panel_head`),
  the tabs' keys, the resize edge (keys and a drag, `ShellState::panel_size`); in the runtime
  `ShellApp::panel_tabs`, `panel_tab`, `panel_sole_tab`, `show_panel_tab`, `close_panel`.
- Dropdown menu: `MenuAlign` (`DropdownMenu::align`), `min_width`, `Item::inset`, scrolling when
  taller than the window, the pointer opening a submenu.
- Command palette: `description`, `PaletteFilter` (`filter`), `Command::tone` and `verb`,
  `CommandGroup::rank`, `kind` and `verb`; See all, `minQuery` and `debounce`
  (`app::PaletteSearch`, `ShellApp::palette_search_options`, `palette_see_all`), `defaultQuery`
  (`ShellApp::palette_query`).
- Dashboard panel: the app's actions in the head, the panel menu's items (`menu_items`,
  `dropdown`), the expanded dialog (`render_expanded`), `key`, `stops`, `tip`, `technical`,
  `PanelEvent`.
- Chart (time series): the legend hides series (`hidden`, `legend_areas`, `legend_focus`), the
  tooltip's figures for the status line (`say`, `category_at`), `marks` and `targets`
  (`ChartLine`), `ChartWords`.
- Rail: a body (`Rail::body`, `RailBody`, `RailView`, `BodyPlaces`) behind its back row or under
  the places; `ShellApp::rail_body`, `rail_view`.
- Table: a select editor (`Column::choices`).
- Words by message id: `by_id` on the banner's, side panel's, palette's, panel's, chart's, rail's and
  table's words.
- The gallery's page sheet shows the banner and a side panel over a detail pane; the overlays sheet
  radio rows, an inset row and an end-aligned menu; the palette sheet a chooser and See all.
  `06_shell` takes `p` (the side panel) and `b` (the rail's body), and `body` and `panel` flags.
- Ops parts from their specs at sokkel-design e2ecabf, as proposal c15 reads them in cells:
  `Freshness` (Live, then the largest whole unit with ago, quieter once stale, warning once lost),
  `AlertTicker` (one alert at a time on the app's clock, its words stepping in a column at a time,
  held under the pointer, with focus, paused or with one alert), `StatusWall` (tiles that fill
  their rows and wrap, each with its status rule, dot and word, figure, detail, freshness and
  series), `ServerMenu` (the face's dot, name, version and chevron, quiet, the menu with the state,
  facts, checks, Check again and the app's items), `RunTimeline` (legend, ruler, lanes with runs
  in their states, the now line, a chosen lane whose upcoming runs shift by the arrows or a drag)
  and `Tour` (the page dimmed but the target, outlined, a card beside it with Skip tour, Back and
  Next). On the new `ops` gallery sheet.
- `Glyphs::dot_hollow` (sokkel-tui's own until glyphs.json holds one) and `Glyphs::grip`.
- The chat and call parts, as proposal c16 reads them in cells: `EmojiPicker` (the app's emoji
  searched by name and keyword, a grid of eight with headings that stay, Recent, tabs, skin tones,
  loading, failed and empty, `EmojiPicker::place` as a popover); `ReactionBar` (quick reactions,
  pressed when given, more opening the picker) and `ReactionChips` (counts, yours, the add button
  opening the bar); `Composer` (a wrapping draft measured by grapheme, files and their uploads,
  attach, the app's tools, Send and Stop, stacked or an inline pill); `MessageComposer` (the
  formatting toolbar with More, the code block's languages, Write and Preview, also send, Send and
  its schedule, an emoji picker at the caret); `CallBar` (microphone and camera with their device
  menus, share, the reactions tray, raise hand, more, Leave, the narrow rooms, Ctrl+D and Ctrl+E,
  floating or docked); `CallTile` (16:9 in cells, the initials or the app's video, the name chip
  with its marks). On the gallery's `chat` sheet.
- `Glyphs` gains `chevron_up`, `plus`, `clock` and `eye` from glyphs.json, and sokkel-tui's own
  chat and call glyphs until glyphs.json holds them; `Look::faded_as` reads a faded form other
  than disabled (a composer's Send while not ready).
- The map's parts, over the app's own map (sokkel-tui draws no map; proposal c17): `MapView`, the
  projection the layers share (a box or a center and a zoom in an area of cells, a cell 1 wide to 2
  tall); the controls `MapCompass`, `MapCoordinates`, `MapFollow`, `MapGoTo` and `MapRuler`; the
  layers `TrackLayer`, `CoverageLayer`, `LinkLayer` and `ZoneLayer`, drawn in glyphs and light box
  lines over the app's cells, keeping their grounds; `TrackGlyph`, `TrackCard` and `TrackRoster`;
  and `PlaybackTimeline`. On the new `map` sheet of `08_gallery`. Glyphs glyphs.json does not hold
  yet are sokkel-tui's own, asked for: the map's line steps, eight arrows and turned triangles, the
  track kinds, crosshair, ruler, go, play, pause and the steps.

### Changed

- The side panel is a column from lg (120 columns) and a sheet over the page below it, the window
  less 6 columns, the page under the scrim (it was a column from md and covered the page below).
  Its start edge is the box's down glyph.
- A radio row's mark is the status dot; a menu's label steps in with the gutter; a menu is at most
  the window less 2 columns; a submenu with no room after its row stands over the menu.
- A dashboard panel's failure says the error's own words, else "This panel could not load."; its
  head and foot rules are rows of tees; its expand tool is `maximize`.
- The banner's good tone's mark is `circle-check`, its words in the body role; in sixteen colors its
  words take the terminal's ink where the tone's wash and ink meet in one index.
- The time series legend table's heads are the spec's words (Series, Min, Max, Avg, Current).
- Breaking for struct literals: `CommandGroup`, `Column`, `PaneSection` and `RailLayout` have new
  public fields, and `PanelTool` a new variant.
- Breaking: `markdown_tree::wiki_words` takes the glyph set's chevron, so a link between notes says
  `>` in ASCII; `plain_in` beside `plain` does the same for drawn text.

### Fixed

- In sixteen colors a letter on a colored ground that reads below 3:1 against it takes the
  terminal's own ink or ground, whichever reads (`Look::finish`, proposal c18). A tint took its
  token's full color, so a destructive button's label, the palette's search row, tree select's
  matches and words on a warning ground were drawn in their ground's own color.

## 0.6.0 (2026-11-30)

### Changed

- The top bar's search hands keys on (#10). Enter ends it with `ShellEvent::Submit` and the
  runtime calls `ShellApp::submit_search` with the query, focus gone on to the page; Down ends it
  with `ShellEvent::ToPage`, focus on the page's first stop; Escape clears a query first and leaves
  on the next press. Once the search has ended its stop no longer quiets the app's single-key
  shortcuts. `ShellEvent` has two new variants, a breaking change for a match without a wildcard.
- Key labels write a typed letter as it is typed (`g then r`, `n`): a capital reads as Shift in a
  terminal. After Mod it stays a capital (`Ctrl K`).

### Fixed

- A dialog's corner close stands on the title's row with a column between its focus ring and the
  border, never against the edge (#10).

## 0.5.2 (2026-11-30)

### Changed

- Needs Rust 1.100 or later (`rust-version`).

## 0.5.1 (2026-11-30)

### Changed

- Draws sokkel-design contract 0.37.6 (e2ecabf), the release of what 0.5.0 drew from 5910b99. No
  paint, cell or glyph sokkel-tui draws changed.

## 0.5.0 (2026-11-30)

### Changed

- Draws sokkel-design 5910b99, which answers proposal c9: the meter, rating, tags field and
  notification inbox have `cells` notes from sokkel-tui's reading. The star, the empty star, the
  bell and the bell struck through (the empty inbox) come from glyphs.json in place of sokkel-tui's
  own. The tags field edges a refused tag in its own `refused` paint (a warning paints nothing on
  the frame), puts a marked suggestion on the option's `marked` ground in place of the focus mark,
  and draws its chips flattened over the field (`Look::paint_on`, a paint's `flatOn` surface). The
  inbox's notices are flattened over the popover. A chip's remove button is the chip tone's own
  remove paint, its 70 percent folded over the chip (`Look::solid_on`, a paint's `solid` and
  `solidOn` forms), and its hover ink is the hover remove's.
- `TagsWords::full` is a `Plural`: "Up to 1 tag", "Up to 3 tags".

## 0.4.1 (2026-11-29)

### Changed

- Draws sokkel-design contract 0.37.5 (b5ac679), from 0.37.3. Its preview parts are now stable,
  among them the four sokkel-tui draws. The meter's label is in the action role. The meter's
  critical value and the notification inbox's unread title are medium (450), which a cell does
  not draw bold: the unread title is said by its wash and its dot. The rating's and the inbox's
  focus is ring at 50 percent, drawn in its flat form. Nothing else the terminal draws moved; the
  0.37.4 markdown view and the other parts made stable are not built yet.

## 0.4.0 (2026-11-29)

### Added

- Four parts in preview, from contract 0.37.2, drawn as sokkel-tui's reading while their specs have
  no `cells` note (proposal c9): `Meter` (a value on a scale, its bar in a tone against its
  bounds), `Rating` (stars, shown or chosen), `TagsField` (several values as chips in one field,
  with suggestions and refusals) and `NotificationInbox` (a bell counting the unread and a panel of
  notices). On the gallery's new `values` sheet.

### Fixed

- Without color, a focused icon-only button (a dialog's close, the settings' back) is reversed; its
  glyph was drawn plain, so its focus did not show.

## 0.3.3 (2026-11-28)

### Added

- `PaletteWidth` (`Sm` 384 px, the default, `Md` 512 or `Lg` 672) and `CommandPalette::width`;
  `CommandPalette::width_px` still works but is deprecated in its favor. And `ShellApp::palette_width`, which the runtime passes to its
  palette (patterns/shell's `paletteWidth`, contract 0.37.2).

### Changed

- Draws sokkel-design contract 0.37.3 (7b33c19), from 0.35.0. No paint or cell the terminal draws
  moved. A rail entry may be a press in place of a place (`onSelect`, 0.37.2), with the same face,
  pressed while active. Here every entry is already a press the app answers in `ShellApp::entry`,
  and the runtime's palette lists no places, so nothing changes. The rail's `trafficLights` (0.36.0)
  have no window buttons to stand beside; the chip and markdown-view changes (0.37.0) are for parts
  not built yet. The parts new in 0.37.2, all in preview, are not built yet.

## 0.3.2 (2026-11-26)

### Changed

- Draws sokkel-design contract 0.35.0 (627e6bc), from 0.32.2. The settings and the palette offer
  its new theme, `darkroom`. Its lighter type weights change no cell: a cell is bold or not by
  `cells.textRoles`, which did not move. Its text sizes (0.34.0) have nothing to draw in a terminal,
  which has one type size. The parts new since 0.32.2 (chip, markdown-view, call-tile, the map and
  tracking parts, status-wall, alert-ticker and the kiosk pattern) are not built yet.

### Fixed

- The status line keeps each fact whole but the last, whose value alone gives way, cut short with
  an ellipsis (parts/status-line, contract 0.33.6). It dropped whole facts from the start when they
  did not fit, so a long last fact took every fact with it.

## 0.3.1 (2026-11-21)

### Fixed

- The top bar's trail takes the room left before the palette's button and the actions: it was laid
  out without them, so the button was drawn over its current crumb. Crumbs that do not fit give way
  together and are cut with an ellipsis, as sokkel-ui's do.
- The palette's button follows parts/top-bar: beside the search field it shows its keys alone
  (`Ctrl K`), and with no field it is 224 px wide with the magnifier, Search and the keys. It
  showed "Open the command palette" with the keys in both cases, which took the trail's room.

## 0.3.0 (2026-11-20)

### Breaking

- `Ran` has two more answers, `Suspend` and `Quit`: a `match` on it needs arms for them.
- `DetailPane` paints no ground of its own (sokkel-ui's paints none): it stands on what it is drawn
  on, the side panel's ground or a dialog's. An app that drew it on a bare buffer gives it a ground.

### Added

- `ShellApp::kept_path`: where the app's look is kept, in place of `kept_path(id)` (sokkel-ui's
  `setAppearanceStorage`).
- `Ran::Suspend` and `ShellApp::suspended`: a command hands the terminal over (a child process) and
  the runtime takes it back with the frame as it was. `Program::wants_outside` and
  `Program::outside` do the same for a bare `run`.
- `Ran::Quit`: a command ends `run_shell`.
- `ShellApp::take_command`: the app asks the runtime to run a command from its own keys or presses
  (a dialog's button), answered as a shortcut's is.
- `app::OPEN_PALETTE`: the palette's command id, to bind to a key of the app's or to ask for.
- `ShellApp::panel_rows`: a side panel taller than the window scrolls (the wheel, focus kept in
  view, a scroller), as the side panel's content does.
- `Scroll`: a scroll view an app keeps, for content taller than its room (a detail pane in a
  dialog's body), with the wheel, PageUp, PageDown, Home, End and presses moved to match.
- `Table::stack_below`, `Table::min_width` and `Table::least_width`: a table stacks below the
  smaller of its `stackBelow` (69) and its columns' width, as sokkel-ui's `stacksAt`; a table whose
  columns fit a narrow box stays a table with a small `min_width`.

### Changed

- A shortcut's or an account row's command now honors its `Ran` answer (`Suspend`, `Quit`).

## 0.2.0 (2026-11-19)

The first release. It draws sokkel-design contract 0.32.2 (8f0cc81).

### The contract

- Tokens, glyphs and the cells layout read at a pinned sokkel-design commit (`make tokens`,
  `make tokens-check`); every color a resolved paint in its opaque form.
- Truecolor, 256 and 16 colors (a role map: critical red, warning yellow, good green, info blue,
  reverse video for hover and selection) and no color; Unicode and ASCII glyphs.
- The scrim under a layer; text roles; the density.

### The runtime

- `ShellApp` and `run_shell`: the terminal taken and given back, a frame each `motion-fast`, the
  mouse, bracketed paste, the look kept between runs under the web's keys.
- The frame: the rail (groups, parents and flyouts, descriptions, status dots, a strip, an edge
  that resizes it, fitting its labels, giving way to a page that needs the room, labels cut in the
  middle), the top bar with its search, the status line, a banner, full screen, the drawer below
  md, a side panel.
- One focus through the frame and the page; Tab, Escape back, Left and Right back and forward
  along the routes where nothing on the page claims them; shortcuts and the `?` list.
- The command palette (the app's commands and its own search, refusals, commands that keep
  running, Stop waiting) and the settings dialog, adjusted from inside.

### The parts

- Button and button groups; text fields (masked, multiline, in a row, busy, paste); select; dialog;
  dropdown menu; prompt (`patterns/prompt`: empty, refused, busy, failed); page state, page header,
  section; detail pane; status (`Status`, the contract's health and run states).
- The table: sorting, selection, the bar, the list variant, cards below its stack width, groups,
  row actions, details, trees, paging and Load more, cell editing, resizable columns, heads that
  wrap, a middle cut.
- The dashboard: the panel frame, the stat panel, the time series panel (stacked, stepped).

### Examples

- `01_basic` to `09_dashboard`, a progression up to whole apps on the runtime; `08_gallery` browses
  every sheet and writes them out for `make specimens`.

### Breaking, for those who took a commit before this release

- `PointerKind` is `#[non_exhaustive]`, with `Drag` and `Release`: a match over it needs a wildcard.
- `SelectState` has `by_pointer`: one built by its fields needs `..Default::default()`.
- A prompt's Submit is shut while its field is empty (`Prompt::allow_empty` for the old behavior),
  and it is a box at every width, never a sheet.

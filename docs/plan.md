# Plan

sokkel-tui draws the sokkel-design contract in a terminal with ratatui. The question this repository
answers: does the contract hold when a renderer has cells, one type size and no alpha, and what must
the contract say so that it does?

## Why ratatui

- **Immediate mode, like egui.** The contract was rewritten for egui: styling from context became
  explicit options, parts in flowing rows got fixed sizes, focus says how it was reached. ratatui
  reads those specs as they are.
- **Nothing to fight.** A part built from its spec reads its sizes, words and paints from the
  contract, so most drift cannot be written. A retained toolkit would bring its own keys, focus,
  palette and blending to undo first.
- **One Rust layer under two faces.** The contract's types, and later an app's model, can be shared
  with sokkel-egui: the same Tidevann app as a window and as a terminal.
- **Cheap to check.** Tests draw into a buffer: no GPU, no browser. A buffer is text, so a snapshot
  can be read in a diff.

## What is built

- `tokens`: sokkel-design's resolved tokens, index and glyphs, embedded, fetched at a pinned commit.
- `look`: a theme, scheme, density, color depth and character set; paints read by key in their
  opaque `flat` form and a disabled one in its `faded` form, a missing state drawn as `rest`; 256
  colors as `colorDepth.ansi256` (nearest of 16 to 255 by OKLab); corners from the radius ladder as
  rounded or square, in glyphs.json's box glyphs.
- `text`: text roles as `cells.textRoles` says (bold, italic).
- `cells`: px in columns, the breakpoints and check sizes from `cells`, blank rows by
  `cells.rules` (one for 12 px or more at regular, none at compact); `flow`, pieces in rows that
  wrap as a CSS `flex-wrap` row does.
- `time_zone`: `TimeZone`, a zone by its IANA name (`Europe/Oslo`), the system's own or a fixed
  offset, read through `jiff` from the system's zone database (bundled only where a platform has
  none); a part asks it the clock's offset at a moment.
- `snapshot`: a buffer as SVG (for the eye and the side-by-side board) and as text (for tests).
- `glyphs`: glyphs.json's glyphs, icons and boxes in Unicode or ASCII, the one-row edge
  (`edge-start`, `edge-end`; T3) and the focus ring (`focus-ring-start`, `focus-ring-end`; T4)
  among them, as the owner decided them; sokkel-tui's own only where glyphs.json holds none yet,
  each asked for in a proposal.
- `keys`: keys as the parts read them, matched by the typed character; Mod is Ctrl, no Alt.
- `app`: the runtime. `run` drives a screen (the terminal taken and given back, a frame each
  `motion-fast`, the mouse captured while wanted); `run_shell` runs an app in the frame with the
  palette, the settings (choices it draws itself), the account menu (no scheme of its own,
  principle 9: its Appearance opens the settings there), the shortcuts dialog, the
  search, one focus through the frame and the page, the app's own layers, and the look kept under
  the web's keys; `shot` draws a frame after scripted keys. A back stack (an app's routes, Escape back
  with nothing open, the settings closing first), focus to the new page's first stop on a route change and back
  to what opened a layer when it closes. The rail's edge is a stop after its entries.
- `table`'s cells take a state the app names in a tone (`Cell::toned`, `StatusTone`: good,
  warning, critical, info, quiet), for health states the run vocabulary lacks (proposal c7).
- `dashboard`: the grid (spans of twelve by its own width, wide from 107 columns and tablet-wide from 80), `DashboardPanel` (head with subtitle,
  stale mark and tools, the body padded or flush, the foot; loading, empty, failed with Retry and
  stale kept apart) and `StatPanel` (value and unit, thresholds inking or filling, the change, a
  sparkline, a meter toward a target, no data) and `TimeSeriesPanel` (lines in braille, one
  series' area in blocks, dashed references, the scale's steps, value and category labels, a legend
  row or table), as proposal c4 reads them. Stacked series (a column of bands a category, a boundary
  inside a cell by the block's ink over its ground) and stepped lines. The panel's actions in its
  head, its menu's own items (`menu_items`, `dropdown`), the expanded dialog (`render_expanded`),
  its tool keys, stops and tips; the chart's legend hiding series, the tooltip's figures for the
  status line (`say`), marks and targets (proposal c14). An arranged grid's tools in the head
  (`DashboardPanel::arranged`, C35): the grip, configure where the app gives it, the size menu and
  remove after the panel's own tools, `,` and `.` (and the arrows) on the grip moving the panel a
  place, a drag carrying it over the others live, remove on destructive-hover under the pointer,
  the size menu's widths as the grid offers them, the head's second row in a narrow panel. The
  chart's other kinds as proposal c36 reads them (`ChartPanel`, `ChartKind`): bars up and along,
  grouped and stacked, in eighth blocks; a gauge on the meter's track; a heatmap in the scale's
  flat colors (one in four shades, several from the first's two); a donut and a pie as a bar of
  their slices; a funnel; a waterfall (at most 5 columns, its total in `chart-2`); and
  `BarGauge`, a row a reading. The later round's kinds as proposal c98 reads them, on the `plots`
  sheet: a scatter (`Points`, each a square of two by two braille dots, both axes valued, named by
  `axis_names`), a histogram (`Bins`: round edges, the bins' bands whole), a box plot
  (`samples`: the box in the lightest shade, the median a heavy rule, whiskers to their caps,
  outliers hollow dots, up or along) and a bullet (its bands in shades darkest first, the figure a
  bar of eighths, the target a heavy tick; along, or up). As proposal c100 reads them: a range
  (`ChartBand`: its band in the lightest shade, its middle a braille line), a fan (its bands in
  shades deepening inward, the median bridged from the `history`, the `observed` truth as dots in
  `foreground`, `marks` down) and a stream (stacked eighths about the middle). As proposal c101
  reads them: a two-axis chart (`ChartLayer`: bars on the start's axis, lines on the end's, its
  figures without a grid), linked panels (`LinkedPanel`: a panel a series, each named with its own
  axis, line, area or bars, hanging or standing, by weight) and a candlestick (`Candle`: the wick
  and a body of eighths in the rise's or the fall's tone, OHLC bars, the volume panel, moving
  `averages`), its window in view by `zoom` (`ChartZoom`), which the app holds, with the zoom's
  slider under the last panel (c101 as sokkel-design dc8852e answered it): two thumbs, each a Tab
  stop (`zoom_focus`, `ZoomEnd`), the arrows, PageUp, PageDown, Home and End (`zoom_key`), a drag
  on an end, the window or a panel and Ctrl with the wheel (`zoom_pointer`, `ZoomGrab`), the
  window said (`say_window`, `Mon to Fri`). The calendar (`ChartKind::Calendar`): a heatmap of
  days in `shades` in `colors.value`'s token, one month a wall calendar, more running their weeks
  across, the day under the pointer said. Not yet: radar, rose, rings, treemap, sunburst, sankey
  and parallel (not read in cells at a panel's size) and the stat tile's arranged tools.
- `dashboard_row`: `DashboardRow` (proposal c122), a collapsible group of panels: the head a row,
  the toggle padded a column each end (the ring's glyphs there on focus), `chevron-down` open or
  `chevron-right` collapsed in `muted-foreground`, the title in the body role cut first, the count
  (`dashboardRow.panels`) after it while collapsed, a `rule` in `border` to the app's actions
  (`DashboardRow::actions`, `actions_area`); the grid under the head (`DashboardRowLayout::grid`)
  gone while collapsed; Enter, Space or a press on the toggle opening or collapsing it.
  `variables_bar`: `VariablesBar` (proposal c123), the dashboard's variables as one-row chips (the
  label on `secondary` with `edge-start`, then a bare select on `field` with `chevron-down` and
  `edge-end`, at least 12 columns, or a small switch), a column apart and wrapping, the end's
  controls (the app's, in the columns it asks for) at the last line's end; focus the ring inset
  in the select's first and the chip's end column, or the switch's own; the select's choices under
  its start; Tab through the variables then out (`VariablesEvent::Leave`), Enter, Space or Down
  opening, Space or Enter turning a toggle, a press on a chip. On the `variables` sheet.
- `time_range_picker`: `TimeRangePicker`, the range a dashboard covers, as proposals c130 to c133
  read it: the trigger (button outline at sm, the range's name and `chevron-down`), the popover at
  its end with the presets column (the default presets named by `lastHours` and `lastDays`, an
  app's relative, absolute and named ones; the chosen on `secondary`, one reaching outside `min`,
  `max` or `max_days` turned off in `faint`, still a stop saying `longest`), the custom column from
  sm (the heading with `longest`, two months side by side from md and one over the other below it,
  a span picked as react-day-picker's range does: its ends on `primary`, the days between on
  `muted`, the days past `min`, `max` and a first day's `max_days` reach shut), the start and end
  time fields with `times` on either clock (Apply waiting for an end after the start), Apply; Tab
  round the popover's stops, the calendar's keys on the day, Escape closing; the pointer on the
  trigger, the presets, the chevrons, the days, the times and Apply, a press outside closing it. A
  custom span written as `rangeLabel` writes it, or in the app's words (`range_label`). On the
  `range` sheet.
- `dashboard_arrange` (proposals c124, c125): while arranging, each place's dashed outline over
  the panel's own box (`place_outline`, the place faded whole in `faint` and dim while carried); the palette of widgets over the
  grid (`WidgetPalette`: one-row chips on `card` with their edges, icon and label, a column apart
  and wrapping, Enter adding at the end, Space picking one up, `Add {widget}` in the status line);
  the end after the last panel (`EndZone`, three rows dashed with `plus` and its words, primary
  while aimed); the aim of a carried panel or widget (`aim_line`, `box.heavy`'s line down in
  `primary` beside the panel, by which half the pointer is over, `arranged_aim`); Enter or Space on
  a grip picking its panel up (`PanelEvent::Lift`) to carry by the arrows (`ArrangeCarry`), Space
  or Enter putting it down, Escape putting it back. Edit mode (`DashboardEdit`): the edits in a
  draft, Edit, and while editing Reset (shut with `isDefault`), Cancel and Done as the page
  header's buttons (`DashboardEdit::actions`). 09_dashboard draws them all: Edit in its header, the
  palette's widgets adding panels.
- Full screen (`ShellState::kiosk`, `ShellApp::kiosk` to start in it): no rail and no top bar, the
  page over the status line (or to the window's bottom edge with no foot), for a wall display; the palette's Full screen and the settings' Frame
  turn it on, Escape leaves it.
- `banner`: `Banner` in four tones, in the shell's slot under the top bar (`Shell::banner`,
  `ShellApp::banner`), the page a row lower while it shows, its words in the status line when cut;
  grounds as proposal c5 reads them. The app's actions and the dismiss at its row's end, stops in
  the runtime (`ShellApp::banner_actions`, `banner_open_change`; proposal c14).
- `toast`: `Toaster` and `ToastStack` (parts/toast, its `cells` note): up to `limit` (3) boxes
  over the page's bottom end corner, 46 columns, newest at the bottom a row apart, each with its
  type's mark, its title cut, its description wrapping to 3 lines, an action and the close; the
  timers (5000 ms, 0 keeps one) held while focus is in them and for the ones waiting out of view; a
  high priority toast said in the status line. F6 into them, Tab through each toast, its action
  and its close newest first and out past the last, Escape closes, Enter or Space presses. In the
  runtime through `ShellApp::toaster` and `ShellApp::toast_event` (drawn under any layer, its tip in
  the status line). No hover, so no swipe; a press on the action or the close.
- `board`: `Board` (parts/board, sokkel-tui's cells reading in proposal c40): columns of 34
  (288 px) a column apart on their wash, each head with its count (count/limit, the warning wash
  past it) and with column moves its grip; cards with their code, menu, title on `titleLines`,
  labels as chips, and the foot (due date tinted overdue and on the day, comments, checklist,
  assignee); selection and focus in the edge, with no color a mark and reverse video; an empty
  zone's words in a dashed box; lanes under a heads row with a rule, each folded by its button.
  Cards are carried by the keyboard (Space, the arrows, Space or Enter, Escape) past locked
  columns and those `can_drop` refuses, a drop line where it lands and the card faded where it
  was; columns by their grip. The arrows move focus between cards when nothing is carried. The
  board scrolls across to the focused column and down to the focused card. A column's foot (Add
  item) is a ghost button at its last row, a stop after its cards. A card is carried into another
  lane by Up and Down past its zone's ends. The pointer drags cards and column grips (the drop line
  following the column, lane and place under it, the board scrolling at its edges), opens a card
  on a press let go on it, and a card's menu by the right button (proposal c87).
- The inspector's parts, in preview (proposals c43, c44 and c45 read them in cells):
  - `segmented`: `Segmented`, the four looks (track, tint, outline, solid) on one row a line, the
    options as wide as the widest labelled face (or each its own, `optionWidth` content), dots, icons, counts, an icon alone, an off option
    still a stop, the chosen one on its ground (reverse video without color), the focus ring in
    the cells either side, `fill`, wrapping onto even rows where the room is narrower, disabled out
    of the tab order, the hint in the status line, md's two-wide grid below breakpoint-md as the
    app gives the window's width (`Segmented::window`, proposal c77).
  - `number_field`: `NumberField`, the labeled field or bare, the prefix and suffix, the stepper
    shut at its bound, Up and Down (ten steps with Shift), PageUp and PageDown, what is typed read
    at once and said once left (`unreadable`, `whole`), the bounds said with `Use {bound}` (Enter
    on the open mark), `integer`, `format` and parse (`NumberFormat`), `scrub` by the label (a step
    a column) or by a property row's (`NumberState::handle`), the sizes, read only and disabled;
    `own_issue` for a bare field; `joined` and `keep_on_empty` for a vector's axis.
  - `slider_field`: `SliderField`, stacked (name, value, slider, help) and inline (the value or
    an editable box beside it), the track to the thumb in `primary`, the focus ring either side of
    the thumb, Left and Right, PageUp and PageDown, Home and End, a press and drag on the track,
    Tab to the box, the unit and `format`, the sizes, disabled.
  - `vector_field`: `VectorField`, two to four axes behind their colored tags, wrapping as the
    phone's below 10 columns an axis, Tab between the axes, each axis's number field keys, the tag
    a scrub handle, an emptied axis keeping its number, `precision`, read only and disabled.
  - `reference_field`: `ReferenceField`, the thing's icon and name or None, Clear and the pick, the
    search list under the field narrowed to the kinds it takes and by every word typed, the chosen
    thing checked, a drop said by the app (`drop_over`, `takes`, `dropped`), invalid and disabled,
    `loadOptions` as the app's search between frames (`ReferenceField::load`, `ReferenceEvent::Load`
    on opening, typing and reaching the last thing with a next page; the note row searching,
    loading more, nothing matches, or failed with its retry; proposal c78).
  - `property_row`: `PropertyGroup` and `PropertyRow`, the shared label column (`labelWidth` in
    steps), the label cut with the ellipsis, required, the scrub handle underlined and lit under
    the pointer, a press on the label focusing the control, the hint in the status line.
  - `component_section`: `ComponentSection`, the header (chevron, enabled box, icon, title, more
    menu), folding by the chevron or a press on the header, the body a column in, the rule, off
    with its title muted and its body in `faint`, Tab across the header's stops.
  - `switch`: `Switch` and `SwitchField`, sokkel-ui's switch, which the contract has no part for
    yet (proposal c46): the track (`spacing-switch-width`) on `primary` or `input`, the thumb a
    `status-dot` at its end, focus, shut, Enter or Space; the field's label, note, reason, issues,
    and what it does in the status line; the label and the reason wrapping onto the rows under
    them (`SwitchField::rows`), the switch centered down them, a shut label keeping its ink.
    `TextField::bare` and `ColorField::bare` for a row that names the control.
  - `schema_form`: `SchemaForm` (proposal c47), the grid (two columns from 64, short fields one
    each, a nested object's box with its legend) and the inline rows (property rows, a component
    section per object), strings, long text, numbers (scrubbed inline), choices, switches, the
    vector, color, slider and reference widgets, the rest edited as JSON; the schema's checks
    (required, type, enum, const, bounds with `Use {fix}`, lengths, counts, unique, formats,
    closed objects, deprecated) said once a field is left or the form submitted; the marks' strip,
    `fold`, `fallbacks`, `requiredMark`, Tab through every field's stops, the pointer, scrolling.
    Lists, records, sets of choices, maps and choices of scalar types as their own blocks (proposal
    c81), `pattern` by the `regex` crate and the banner for a value that cannot be checked (c82),
    a color's alpha, the app's own control (`field`) and `loadReferences` (c83). The form's own mark
    beside a select, a number, a switch or a widget a stop of its own after its control (proposal
    c92): its ring, its issues in the status line, Enter, Space or a press opening the issue
    popover, Enter there putting the fix in.
- A workspace's parts, in preview (proposals c49 and c50 read them in cells):
  - `pane_tabs`: `PaneTabs`, a pane's own tab strip on two rows (the tabs, then the rule with
    `rule-heavy` in primary under the shown tab's words), the labels in upper case, counts,
    closable tabs (their `x`, Delete and Backspace), disabled tabs that take focus and say their
    hint, the tabs as their icons where the labels do not fit and every tab has one (else
    scrolled to the shown or focused tab), the inset focus ring in the tab's own end columns, the
    shown tab's actions, add (or its add menu) and more as ghost icon buttons, the menus down from
    a side pane and up from a bottom one, columns kept for the app's end controls
    (`PaneTabs::end`), the panel under the strip (`PaneTabsLayout::content`), a middle click on a
    closable tab closing it (`PointerKind::MiddlePress`, proposal c79), `renderTab` as each tab's
    cells handed to the app (`PaneTabs::render_with`) and a drag from a tab handed out
    (`PaneEvent::Carry`, `PaneEvent::Drop`, `PaneTabsState::carrying`; proposal c80). The dock
    layout does not carry a tab by the pointer yet.
  - `swatch_picker`: `SwatchPicker`, tiles at the size's least width sharing the row's rest, the
    picture's ring a box round it (heavy and in primary once chosen), the name cut with the
    ellipsis, the picture's cells the app's (`SwatchPicker::pictures`), hover, the focus ring
    beside the tile's rows, the arrows choosing with wrapping, a press, disabled.
- `tree`: `Tree`, in preview (proposal c48 reads it in cells, the tree select's rows as a part of
  their own): a row a visible node, two columns of indent a level, the toggle, the icon (its
  `open_icon` while open), the checkbox, the label cut at its end or before its tail, the shut
  row's reason and the meta at the end; one choice (washed, reverse video without color), several
  with checkboxes and the dash on a branch holding choices (or `trail`s), several replacing (Space
  adds, Shift with the arrows chooses a run), or none; a single choice made outside opening the
  tree down to it; a query keeping the matches under their ancestors, marked; the app's search
  (`TreeSearch`: searching, failed with Try again, each answer with its trail); lazy levels
  (`Load`, the loading, failed and empty rows, `Retry`); `open_on_choose`; row toggles and the
  actions button, Tab from the focused row reaching them, the row menu; rename in place by F2 or
  `start_rename`, Enter keeping, Escape dropping, the refusal in a box under the row
  (`TreeViewState::refuse`); moves from the keyboard, `,` and `.` a place, `>` into the branch
  above, `<` out beside the parent, said once in the status line (`move_tree_node` applies them);
  the wheel scrolls, only the rows in view drawn. By the pointer (proposals c84, c85): a row
  dragged off its cell carried inside a branch, after a leaf or before a row (over its indent and
  toggle), or to the top level's end below the rows, never into itself, the dragged row faint, the
  drop line as the underline in the drop line's color, the ring's box round a branch's row or its
  glyphs down the tree's sides, a closed branch held open after 600 ms (`Tree::tick`);
  `TreeOrder`'s bands and `sorted` for drags and keys alike; things from another part handed over
  by the app (`Tree::drag_over`, `drop_on`, `drag_leave`, `DragData`) with `drops` (`onDrop`,
  `TreeViewEvent::Drop`), `accepts` and `node_of`; a double click renaming, the right button
  opening the row menu, Ctrl and Shift with a press adding one or a run.
- `asset_grid`: `AssetGrid` and `AssetTile`, in preview (proposal c52 reads them in cells): tiles
  as many to a row as fit at `tileSize`, a column apart, the row's rest shared, each its square
  thumb (the picture's cells handed to the app, `AssetGrid::pictures`, else the kind's icon in its
  kind's ink, sokkel-tui's own) over its name; hover, the selected wash with the edge glyphs down
  both sides, the focus ring beside the current tile; the bar with the app's toolbar columns and
  the view switch (a `Segmented` of two icons); the list view (box, icon, name, kind); one chosen
  alone by a press, Space adding or taking away, Shift with the arrows, Home or End a run, Ctrl+A
  all, Enter opening (in the list a press on a row, its box toggling); scrolling to the current
  tile; the empty words. On the `assets` sheet. By the pointer (proposals c84, c86): a double
  click opening, Ctrl and Shift with a press adding one or the run, and `draggable`: a tile or a
  list row dragged off its cell, faint in its place, handed out (`AssetEvent::Carry`, `Drop`)
  with what it carries (`AssetGrid::drag_data`, kind `asset`) for the app to give the part under
  the pointer (a tree's `drag_over` and `drop_on`). The grip (proposal c94): in the current tile's
  corner on focus and under the pointer, Tab from the tile to it (`AssetFocus::Grip`, `Drag
  {name}`), Space or Enter picking the asset up (`AssetEvent::Lift`), `AssetGrid::carry` taking the
  arrows to the next place that takes it (`KeyCarry`, `carried_to`, the web's `carriedTo`; a tree's
  rows by `Tree::carry_targets`), Space or Enter letting it go, Escape putting it back.
- `dock_layout`: `DockLayout`, in preview (proposal c53 reads it in cells): the left, right and
  bottom panes around the documents (`bottom_span` under the documents or across the whole
  workspace), each a `PaneTabs` strip over its shown panel (the app's, `DockLayout::areas`) on
  `sidebar` with its rule as its resize edge (the arrows, Home, End, Enter, a drag); the fold
  button, folded strips (icons, or a title in upper case down the column), the add menu of closed
  panels (or `noneClosed`), the pane menu (fold, maximize or restore, move to each other side,
  close), maximize with Escape restoring; a tab carried from the keyboard to a tab, a pane's end,
  a strip or an empty pane's drop edge, the insert mark and the drop ring, Escape putting it back;
  the phone's strips and a pane open over the documents. The layout is plain data (`DockValue`,
  `whole`, `reduce`, `place`) the app holds. A tab dragged by the pointer from its strip (pane
  tabs' `Carry` and `Drop`) to a tab, a pane, a strip or a drop edge, back where it was over none
  or on Escape, the status line its copy; a double click on a tab maximizing its pane or giving
  it back, and on an edge resetting its size; the layout kept under an id
  (`app::read_dock_layout`, `app::write_dock_layout`: `dock-layout.<id>` in `layout.json` beside
  the kept look, `DockValue::to_json` and `from_json` in the web's shape). On the `dock` sheet
  (proposal c84).
- The scene add-on, `crates/scene` (`sokkel-tui-scene`), in preview (proposals c51 and c54 to
  c56 read it in cells): the bars over a 3D viewport the app draws, as sokkel-ui's scene package and
  sokkel-egui's `sokkel-egui-scene` hold them. The core never depends on it.
  - `transform_tools`: `TransformTools`, the five tools (or fewer, `tools`) as three-column
    toggles, down or across, the pressed one on its `primary/15` flat ground (bold without color),
    hover, the focus ring beside the tool, Tab entering at the pressed tool (`entry`), the arrows
    moving focus with wrapping, Enter and Space picking, a press; the status line saying each
    tool's word and key; `SceneTool::of_key` for an app whose viewport takes Q, W, E and R. Its
    icons are glyphs.json's, as its cells note (from c51) says.
  - `transform_space`: `TransformSpace`, the globe and World or the box and Local, pressed (on
    `muted`) while local, switched by Enter, Space or a press, its tip `Space: World`.
  - `viewport_overlay`: `ViewportOverlay`, pieces placed at a corner or an edge's middle, down
    or across, wrapping, lined up with their edge, bare or in a floating bar on `popover` with its
    rounded edge (proposal c54). It takes no focus.
  - `axis_gizmo`: `AxisGizmo`, the spec's projection of the six ends (`gizmo_ends`,
    `look_orientation`) on a disc of cells, positive ends lettered on their axis colors, negative
    ends hollow, the axes' lines, the view's word under it; Tab through the ends farthest first,
    Enter, Space or a press let go on an end looking down its axis (proposal c55); the face dragged
    turns the camera as an orbit does (`orbit`, `GizmoEvent::Turn`, proposal c88).
  - `scene_canvas`: `SceneCanvas`, the viewport's frame on `canvas`, its scene's cells handed to
    the app, loading, unavailable, failed with Try again, the inset focus ring, the spec's keys
    (tools, frame, clear, the arrows through the app's objects with the name said, Enter to
    inspect), the pointer passed to the app (proposal c56). Not yet, and the app's: the scene
    itself, its grid, outline and handles.
  - `crates/scene/examples/01_sheet.rs`: the `scene` sheet, the canvas focused with the bars in
    overlays over a stand-in scene, its states, the gizmo in several views, and the bars in their
    states, for `make specimens`.
- `prompt`: `Prompt`, a dialog asking for one value (a masked field for a token), Enter submits,
  Escape cancels, Tab between the field and the verbs, paste, the pointer; `secret`, the secret
  field with its Show and Hide reveal as a stop of its own, read only while busy.
- `app` passes a paste (bracketed) to what types: the palette, the settings' search, the top bar's
  search, the app (`ShellApp::paste`).
- `app` scrolls a page taller than its view (`ShellApp::page_rows`): the wheel, PageUp and PageDown,
  keyboard focus kept in view, a scroller at its end.
- `look` draws in sixteen colors by role (T1, decided): each color by the token its paint names
  (`paintSources`), an index over the terminal's default over reverse where tokens share a color,
  hover and selection grounds in reverse video (`Look::finish`); `SOKKEL_COLORS` says the depth
  outright, and 256 stays the guess where the terminal is not known to have sixteen. Under a layer
  (the palette, the settings, the shortcuts, the drawer, an app's dialog via
  `ShellApp::layer_scrim`) the cells are flattened under the dialog's backdrop (T2, decided):
  `Look::scrim`; in sixteen colors and none, two fixed colors. `snapshot::svg_in` draws sixteen as
  the theme's `ansi-*`.
- `button` (step 1): every variant in rest, hover, focus, busy, reason, disabled, invalid and open;
  icon buttons with `pressed`, `destructiveHover`, an icon at either end. One row at every size; the
  edge in the pad cells; the focus ring in the cell beside each end; the tip for the status line.
  Disabled in its `faded` paint; a transparent ground draws none, keeping the cell's own.
  `ButtonGroup` (`inGroup`): the buttons touch, one divider in the cell two neighbors share (the
  squared inner corners), the focus ring on the focused button's own dividers. `href`
  (`Button::href`): a link drawn cell for cell as the button; Enter alone presses it and
  `Button::follows` gives the app the address, the status line says it while the link has focus,
  and a reason or busy keeps it the shut button (proposal c42).
- `text_field` (step 1): the frame (label, required star or word, hint or key hint, description,
  control, help, fallback), the issue mark in the control's end with critical and warning tones,
  its popover drawn last, editing with a cursor that scrolls the value, wide glyphs measured, read
  only and disabled; a text area (`multiline(rows, max_rows)`: wrapped at its room, growing with its
  text, Enter a new line, Up and Down by lines); `inRow` (fields in a row share their description rows through
  `TextField::level`, so their controls stand level). `masked` (each character the bullet, proposal c6); `FieldState::paste`. `busy` (the text held as
  read only holds it, a spinner at the control's end, focus kept, Enter and Escape calling nothing).
  `issuePlacement` below (each issue a line under the control in its tone's ink, its detail and
  actions under it, no mark) and `reason` (shut, its words under the label, still a stop that says
  them, the ring beside the control).
- `focus` (step 2): stops named each frame in tab order, Tab and Shift+Tab round the top layer, a
  layer that keeps Tab inside and gives focus back on close, a press of the pointer focusing the
  stop under it, the ring on keyboard focus only, and whether the reader is typing.
- `shortcuts` (step 2): a registry of typed characters, Mod (Ctrl) chords and two-key sequences
  (the second within a second), quiet in a field and under a layer unless the binding asks; never
  an Alt chord; labels in words that are fields (`Ctrl K`, `G then R`).
- `page_state` (step 3): loading, failed (headed by what the server answered, the diagnostic with
  its code parts on a chip, the problems, Try again), empty; framed or not; critical or warning.
- `page_header` (step 3): title or code, count, code, description, meta, a back button, the trail
  outside a shell, actions beside the title's foot or wrapped under it, items folding into More
  from the last with the primary kept, laid out by its own width; the aside (a tile before the
  block), the lead (a state at the actions' start, never folding), `wordsOnly`, `singleLine`.
- `section` (step 3): boxed with its head over a joined rule, or flat; meta, description, actions
  (the meta dropping under a title left less than 12 columns, the actions going under it, at the
  head's end and wrapping, where it would keep less than 20);
  the critical and graph tones; `flush`; `fill` (the box takes the height given, its body scrolls with a scroller in its own
  column; `scrolled` keeps the offset in range).
- `table` (step 4): the table variant: frame, head and its rule of tees, rows drawn only while in
  view, sorting by keys from the head row (ascending, descending, as given; a missing value last),
  selection with the box column and the head's box, row tones, zebra, the quiet dash, status cells
  by dot and word, the range in the foot; loading placeholders, the empty line, a failed read
  cards below 69 columns of its own box; the bar (a search and the count, the selection bar with
  Clear); the list variant (wider padding, cards as soon as its heads no longer fit); unframed. Groups
  (`TableState::grouped_by`: a head naming each group with its count, in the column heads' role,
  the groups as they first come, sorted within). Row actions (`Row::actions`, `RowAction`:
  the end column of inline actions, an icon alone or the label beside its icon, then the menu
  button, `inline_actions` and `action_button` hover or always; a shut action faded, its press and
  the pointer saying its reason in the status line, its menu row disabled with the reason under
  it, `actions_menu` and `menu_action`; Shift+F10 opens the active row's menu;
  `TableEvent::Actions` and `TableEvent::Action`, `actions_area` for the menu; proposal c57). Paging (`paging(page, pages)`: a pager on the foot's start,
  `TableEvent::Page`; `starting_at` counts the range from the page; `load_more` a button). Details (`Row::detail`: labeled lines
  opened under the row by Enter, Right or a press, closed by Left, `TableEvent::Detail`; a quiet
  disclosure chevron before such rows). Trees (`Row::child`/`depth`: a
  parent's children under it while open, set in under its first cell, kept with it when sorted;
  the keys pass closed ones, Left from a child goes to its parent). Editing (`Table::editing`, `Column::editable`:
  the active cell in the ring's edges, Left and Right across the columns, Enter, F2 or a typed
  character opening it in place, Enter saving and moving down, Tab on, Escape dropping it;
  `TableEvent::Edited` with the value in `TableState::saved`; text and a select). Heads wrap (`headLines` 2, contract 0.32: a content column
  starts at its whole head and gives way no further than its longest word, its head then wrapping
  between words onto a second row, cut past that). Column resize (`Column::resizable`: the gap after its head
  is its edge, a drag through `Table::drag`, `<` `>` `=` on a chosen head; `TableState::sizes`).
  A select editor (`Column::choices`, proposal c14). F2 opens a cell as Enter does (`Key::F`).
  Row reordering (`Table::reorder`, `onReorder`, the C29 cell rule): `,` and `.` move the active
  row while the rows are drawn as given, a grip leading each first cell (before a detail's
  chevron; in a card before its box) takes a press and a drag, `foreground` on the hover ground
  under the pointer (`Table::grip_hovered`) or held,
  `TableEvent::Reordered` for the app (`move_item`), the selection and open rows following, the
  status line saying `rowMoved` (`Table::tip`); in a table that edits `,` and `.` stay the move's.
  The columns menu (`reorderable`, `Column::hideable`): the bar's Columns button (`columns-3`
  alone, three columns, its name in the status line on focus), a Tab stop of its own before the
  table's (`Table::enter`), a check row a column with its move chevrons (a column that does not
  hide ticked in `muted-foreground`), Space to show or hide, `,` and `.` to move, Escape back to
  the button, the arrangement in `TableState::columns` and `hidden`; none over stacked cards
  (sokkel-design 88a286d answers c30). A date editor (`Column::date`): the date field's input in
  the cell, its pick at the end, Enter, F2, a press, Backspace or Delete opening it, Down its
  calendar as the date field's popup under the cell, past the frame where it must and above the
  cell where the window has no room below, a date that does not read kept open with its issue in
  the status line (`Table::tip`). The grid view (`Table::grid`, `TableState::view`): the bar's
  view switch, `table` and `layout-grid` alone with their names in the status line, the other
  view in `muted-foreground` (`Table::view_hovered` under the pointer); cards as many a line as
  are `card_width` wide, Up and Down a line, Left and Right a card, the active one's `focus-mark`,
  a group's head across the grid before its cards, placeholder cards while loading. Cards,
  stacked or in the grid, and rows without heads (`Table::column_heads`) stand under the bar,
  which holds the sort menu's button (the order's arrow and the sorted column) and its menu (the
  columns that sort, then the order); the bar's controls are Tab stops of their own
  (`TableState::bar_stop`), as sokkel-design 47b3025 answers c32. A card's columns by where each
  stands (`Column::stack`, `StackPlace`): leads before the title, the title the first column that
  is neither a lead nor an end value, end values at the end of the title's line before its
  actions and menu (at most half the line, the title giving way), and a line each for the rest,
  their values two columns after the column of names (sokkel-design 9cecb2b).
- `sub_nav`: `SubNav`, the second column beside the rail (parts/sub-nav), as proposal c126 reads
  it in cells: 29 columns by default (23 to 48), on `sidebar` with the edge at its end (the track
  glyph in `border-strong`, `scroll-thumb` in `primary` while hovered, focused or dragged); the top
  row's title (a group label), a search's room and the actions' columns, the app's content under
  it (`SubNavLayout`); the edge's keys (two columns a step, Home, End, Enter) and a double click
  putting the default back; a drag, and with `folds` a fold by a drag under `foldBelow` (faded
  while it would fold, `SubNav::finish`) or by Left at the narrowest (not a held key's repeat), the
  closed edge a one-column stop opening it with Enter, Space or Right; `words.folded` and
  `words.unfolded` said once (`SubNavEvent::said`), the edge's name its tip; not drawn below
  `from` (`SubNav::window`). On the `rail` sheet.
- `rail`, `top_bar`, `status_line`, `shell` (step 5): the rail's head, groups, entries (icon,
  label, count, unread dot, the active bar, a description under it, parents folding their
  children under their labels, a status dot in a tone; collapsed, a parent's children in a flyout beside the rail, which
  the runtime opens), collapsed form, foot cell and edge; the top bar's
  search field, trail, palette button with its keys and actions, the controls in its middle
  (`TopBar::center`, centered; below md a row of their own, proposal c59), and below md the menu
  button, the last crumb and the search icon; the status line's note with its live dot and tones, its facts
  (each whole, dropping whole from the end, the one left alone cut in its own box), a server among
  them (`Fact::server`: the dot in its state's color and the name, the state's words after it
  while not well, the server menu's words; proposal c58),
  and a focused control's tip in the note's place (principle 23); `ShellLayout` placing them, the
  drawer below md. The foot is optional (`Shell::new` takes `None`, `Chrome::foot`): an app with no
  live state to report has no foot row, the content reaching the window's bottom edge and the
  account at the rail's own foot (`ShellLayout::without_foot`); a tip is then said in a status line
  over the content's foot rows while it lasts (`Shell::render_tip`, `ShellApp::tip`, proposal
  c117), the page not moved. The rail fits its longest label (`Rail::fit`, up to `maxSize`) or takes the app's
  `Rail::size`; a focused entry cut short says its whole label in the status line; a width the
  edge left is kept across runs (`layout.json` beside the kept look). The rail's edge resizes it (a drag, or Tab to it and Left, Right, Home, End,
  Enter; `ShellState::rail_size`, between `minSize` and `maxSize`). The strip (`Rail::strip`: 9
  columns, each entry its icon over its short label, a parent's children in a flyout; it neither
  collapses nor resizes); without its labels (`Rail::labels(false)`) the collapsed rail's form at
  its 7 columns, a rule before each group after the first; in either the account's compact face
  (`stripAccount`: its tile alone, its name in the status line on focus, its menu beside the strip
  level with the foot) and the tile as the link home (proposal c29). The link home (`Rail::home`,
  `markHref`: the expanded head's mark and name, or a strip's tile; the rail's first stop, going to
  the route by `ShellApp::go`). The app's own list (sokkel-design 299cb89): sentence titles
  (`RailTitleStyle`), a parent's open icon and its fold button (`RailEntry::open_icon`,
  `own_page`, `ShellApp::fold`), an entry's menu from its more button (`RailEntry::actions`,
  `ShellApp::rail_action`, `rail.actions`) and the wash alone (`RailActiveStyle::Wash`); the
  sentence title in the entries' icon column and the fold button's state said in words
  (`foldingRail.unfold` and `foldingRail.fold`, c116 as sokkel-design dc8852e answered it). An editor's
  ribbon (`Rail::ribbon`): a press while active wears the active paints of its form, and no place
  or parent holding it is marked. A side panel (`ShellApp::panel_width`/`panel`, `Shell::panel`: from lg a
  column at the window's end on the `sidebar` ground behind an edge, level with the top bar, a
  sheet over the page under the scrim below it), its head (`SidePanel`: tabs or a title,
  `ShellApp::panel_tabs`; its end keeping 6 columns for the toggle, 1 in the sheet; tabs as pane
  tabs' in upper case, the shown one underlined in primary; closable tabs with their `x`, Delete
  or Backspace, `ShellApp::remove_panel_tab`; the add and more buttons and a left side on the part,
  proposal c60, the runtime wiring add and more as stops after the tabs, `ShellApp::panel_add`,
  `add_panel_tab`, `panel_menu` and `panel_menu_row`, the menu a dropdown under more; the sheet
  below lg keeping the tabs, add and more, the panel strip's sheet the title alone), the panel
  toggle (`Shell::panel_toggle`, `ShellApp::panel_toggle`/`open_panel`: three columns in the
  window's top-right corner, over the top bar's end or in the head's corner, glyphs.json's
  `panel-right`, a stop after the top bar's, its name by message id in `ShellWords`; proposal c25,
  answered), its resize edge (keys and a drag), the
  panel's strip below md (`ShellApp::panel_strip`, `Shell::panel_strip`, `PanelStrip`: the tabs at
  the window's foot under the status line in the toggle's place, each its icon over its label, a
  press raising the panel as a sheet across the window from the strip, the open tab lowering it;
  one stop, the arrows along the tabs), the rail narrowed to its icons from lg up to xl (150
  columns, `cells.breakpoints.xl` as `cells::XL_COLS`) while the panel is open as a column, its
  mark widening it again (`ShellState::narrowed`, `widened`; proposal c26, answered; the strip's
  cells and paints are `cells.pieces.panelStrip`), `railMode` (`ShellApp::rail_mode`,
  `RailMode`: narrowed to its icons, hidden behind the menu button as the drawer at every width,
  or none, no rail, no drawer and no menu button), and the
  detail pane for it (`DetailPane`, `PaneSection`, with section actions and wide facts; no ground
  of its own, so it stands on the panel's or a dialog's). The rail's body (`Rail::body`: behind a
  back row or under the places; `ShellApp::rail_body`).
  A panel taller than the window scrolls (`ShellApp::panel_rows`), and `Scroll` scrolls any part
  taller than its room, a dialog's body say. The runtime hands the terminal over to a child
  process (`Ran::Suspend`, `ShellApp::suspended`) and takes it back with the frame as it was; the
  app asks for commands from its own presses (`ShellApp::take_command`, `OPEN_PALETTE`) and says
  where its look is kept (`ShellApp::kept_path`). The rail's reordering (`RailGroup::reorder`,
  `onReorder`): `,` and `.` move the focused entry a place up and down in its group, a parent with
  its children, focus staying on it, the app applying the `RailMove` (`ShellApp::reorder`) and the
  status line saying it until the next key (sortable-grid's `moved`); the foot's items besides the
  account (`Rail::foot_items`, `RailFootItem`), one row each stacked up from the foot row under
  the foot cell's rule, an icon alone collapsed and in a strip, named in the status line, each a
  stop before the account (`ShellApp::foot_item`) (proposal c29, answered). Under the drawer the
  cells are flattened under the scrim, as under any layer (T2, decided).
- `dialog`, `menu`, `select`, `popup` (step 6, first half): the dialog (header, body, the footer's
  verbs with the confirm last, a shut confirm's reason as its tip, `busy-release` and Stop
  waiting, the corner close, Escape held while busy, a sheet below md); the dropdown menu (items
  with icon and keys, labels, separators, check rows in a gutter, destructive and disabled rows,
  one level of submenu, typeahead; radio rows by the status dot, inset rows, `align`, scrolling
  when taller than the window, the pointer opening a submenu); the select (field and quiet triggers, its list with details
  and the chosen row's check, typeahead while closed, read only, disabled, swatches in their
  color tokens; a list opened by a press laid over the trigger, the chosen row on the
  value's row, where there is room: `alignItemWithTrigger`).
- `palette`, `settings` (step 6, second half): the command palette (groups of commands with icon,
  hint or code, meta in its tone, kind and key caps, a disabled command's reason; a fuzzy filter
  over labels and keywords; a command that answers later holding it open until `busy-release`, then
  Stop waiting; the refusal; Ctrl+K and Escape closing it, not while a command runs) and the
  settings dialog (the column with its search and groups, the pane with each setting's control
  where the layout puts it, Reset to defaults asking first, below md a list then a section with
  Back); radio rows (`Item::radio`, a track's affiliation, a sort order). A dialog's header bar (`header(rows)`,
  its title on the footer's ground), its status row (a status line or a refusal) and the nested
  shade (`Dialog::shade`); what lies under a layer under the scrim (T2). The palette's two-line rows
  (`Command::detail`) and its foot (`foot(name, keys)`: the app's name, Enter's verb, the keys that
  open it, as many as fit). The app's search (`ShellApp::palette_search`/`palette_answer`/
  `palette_open`, `CommandGroup::results`/`held`, `CommandPalette::search_status`: asked after a
  150 ms pause, results under the commands, an earlier query's held out of reach and dimmed after
  `wait-shown`, Searching in the empty line's place, a failure over Retry), See all and
  `minQuery`/`debounce` as the app's options (`app::PaletteSearch`); a chooser's description,
  ranks, a group's kind and verb, toned hints, the terms filter (proposal c14).
- The pointer, where the terminal reports it (`keys::Pointer`): the table says what a position
  hits (a row, its box, the head's box, a head, a card) and acts on a press; the menu, the select's
  list and the palette say which row is under it; every part already reports where its controls
  landed. The wheel moves the active row; hover highlights. A press focuses without the ring.
  The pointer's plumbing is one place (proposal c84): `PointerReader` counts a double click by
  its own clock (`Pointer::clicks`, `DOUBLE_CLICK_MS`, a press on the same cell within 500 ms),
  `Pointer::ctrl` and `Pointer::shift` carry what SGR reporting holds with a press, the right
  button is `PointerKind::RightPress`, and `Held` is the one drag threshold (a drag once the
  pointer leaves the pressed cell). `run` reads every event through the reader.
- The dashboard's panels of their own (contract 0.46.1, on the `charts` sheet): `GaugePanel`
  (parts/gauge-panel's `cells`: the figure, the label, a blank row, the meter, the band, one in the
  dial's color without thresholds, and the ends; no figure the dash in the first step's color)
  and `HeatmapPanel` (the heatmap kind with the panel's defaults: `FirstRow::Bottom`, the scale
  shown in `warning` from 0, `[x, y, figure]` cells summed). `BarGauge`'s figure column five
  wide at least and its missing reading in the first step's color. `decimals` left out writes
  `formatValue`'s places (`format_figure`), and `FigureFormat` is an app's `format`. The grid's
  spans wide from 107 columns and tablet-wide from 80, as dashboard-grid's `cells` note says.
- `progress_cell`, `checkbox_field`, `refresh_control` (contract 0.46.1, on the `checks` sheet):
  `ProgressCell` as its `cells` note reads it (the track in `rule-heavy` over what the count
  leaves, the share in the state's ground, `done/total` right-aligned in `countChars` columns,
  `progress_share` for a column's sort, `say` for the status line; quiet in each piece's
  `faded.quiet`, dimmed where the contract resolves none, proposal c118). `CheckboxField`,
  `CheckboxList` and the bare `Checkbox` as theirs read them (the box, a column, the wrapping
  label and description, the dot, quiet and struck through, the critical tone's box, hover, the
  ring either side of the box, shut still a stop saying its reason, disabled passed over).
  `RefreshControl` as proposal c119 reads it: the updated words from sm, a ghost button group
  (refresh, the pause, the interval with its chevron) closed by the group's edge glyphs, the
  spinner in the refresh mark's place while refreshing, the interval menu's radio rows closing
  on a choice, each button's name in the status line.
- `meter`, `rating`, `tags_field`, `notification_inbox`: four parts in preview (contract 0.37.2),
  drawn by their specs' `cells` notes (from proposal c9, in sokkel-design fda381b and 4309a15). The
  meter's label, value and `rule-heavy` track in its tone; the rating's stars, shown (a fraction
  rounded, its figure kept in words) or a choice (arrows, presses, the ring in the gaps); the tags
  field's chips, wrapping control, suggestions and refusals in the field frame; the inbox's bell with
  its count, and its panel of notices (unread on a wash, Mark all as read, scrolling past 21 rows,
  the empty words). On the `values` sheet. Not yet: the other preview parts of 0.37.2.
- `badge`, `chip`, `stat`, `group_label`, `unfoldable`, `choice_list`, `description_list`,
  `issue_count`, `api_link`, `problem`: ten stable parts of contract 0.37.6, problem by its `cells`
  note and the other nine by sokkel-tui's reading (proposal c11, asked of the contract). Chip-shaped
  parts share one row with the edge in their pad cells and the ring beside their ends; the chip's
  remove button, the choice list's one stop and arrows, the unfoldable's content laid out for the
  app, the issue count's list above its face, the API link's copy and links as events for the app.
  On the `simple` sheet. The chip's menu (`Chip::menu`): a dropdown menu under the chip, at least
  its width and 16 columns, opened by a press, Enter, Space or Down (proposal c61). The problem's
  technical row under the pointer, its chevron and words in `foreground` (proposal c105).
- The second batch of fields (contract e2ecabf), each in the text field's frame, on the `fields`
  sheet: `yes_no_field`, `time_field`, `date_field`, `computed_field`, `secret_field` (the masked
  input finished to its spec: the reveal, sealed, Replace and Cancel), `color_field`,
  `repeated_group`, `period_picker`, `tree_select` and `code_editor`, drawn by their `cells` notes
  and, where a spec has none (date, color, code editor), by proposal c12's readings. Down opens a
  field's popup where the web uses Alt+Down. The repeated group's drag grip (`RepeatedGroup::drags`,
  `RepeatedDrag`): Up and Down on the grip, Space or Enter to pick up and put down, Escape back, a
  press and a drag on the grip, the moves said in the status line as the sortable grid says them
  (proposal c13). The color field's `alpha` (`#rrggbbaa`, the percent after the hex, the picker's
  alpha row; the swatch the color whole) and `size` (one row at each; proposal c62). The code
  editor's selection (Shift with the moving keys, Ctrl+A, Ctrl+L, the
  clipboard keys within the editor), the bracket matching the one at the caret and the find and
  replace bar (`search`), as its `cells` note reads them since sokkel-design 47b3025 (C33: the
  pair on `matchingBracket`, the matches on `searchMatch`, the bar's fields and buttons in
  `searchField` and `searchButton`, Tab from the close into the text); `10_editor` drives them. The
  find bar's regexp switch (`$&` and `$1` in a replacement) and its buttons'
  hover under the pointer; the pointer in the editor (a press puts the caret, a drag selects, a
  double click takes a word, the wheel scrolls); folding (`folding`: the fold gutter, Ctrl+. and
  Ctrl+Shift+., JSON's brackets, YAML's indent and markdown's headings) and markdown with its
  `[[links]]` followed by Ctrl with a press (`follows`), on the `editor` sheet (proposal c89). The
  schema checks (`schema`: JSON and YAML read with their places and checked by the schema form's
  checker, the problems marks in `CodeSchemaWords`, proposal c91), completion (Ctrl+Space and
  typing, the schema's keys and values with required keys as a snippet, the app's `completions`,
  `[[` from `links`) and hover (a tooltip after `HOVER_MS` at rest through `tick`, the status line
  for the word at the caret), drawn by `render_popups` (proposal c90). The reading aids and the
  rest of the languages (proposal c95): bracket colors by depth in `code-bracket-1` to `-3`
  (`bracket_colors`), indent guides in the box's down at each two-column step of the leading
  spaces (`indent_guides`), long lines wrapped onto the rows under them at a space that fits
  (`wrap`, the arrows, Home and End going by drawn rows), jq and Jinja colored as sokkel-ui's
  stream parsers read them, every block folded and unfolded (`fold_all`, `unfold_all`, Ctrl+, and
  Ctrl+Shift+,), the app's own `keys` by CodeMirror's names ([`EditorEvent::Bound`]), and the
  aids, folding and link following dropped past a megabyte (`LARGE_DOCUMENT`). Documents
  (proposal c96): a failed `anyOf` or `oneOf` narrowed to the branch that fits, a `oneOf` that
  more than one branch passes reported, `if` with `then` and `else`; YAML 1.1's scalars
  (`yaml_version`), tags, `?` keys and streams, each document checked on its own; the schema a
  document names asked of the app (`EditorEvent::Resolve`, `RESOLVE_MS`), the document read for
  it (`EditorEvent::Document`, `READ_MS`, `document`), and `SharedDocument`, one text and one
  history for several editors, each with its own caret. The app's way in (proposal c108):
  `CodeEditor::reveal` selects a line, columns, bytes or a JSON or YAML value's path (`Reveal`)
  and brings it to the middle of the view, the text taking the focus (`10_editor`'s Ctrl+E);
  jq's built-in filters and keywords offered beside the completions (`language_words`); the find
  bar's pattern across lines where it can match a line break, read by fancy-regex with its
  lookarounds and backreferences (`\d`, `\w` and `\b` in ASCII, as the web's `RegExp` without the
  `u` flag reads them), and the query's `\n` a line break; Ctrl+D selecting the word at
  the caret and bringing the selection's next occurrence into view. A document naming the 2020-12
  dialect that the app answers none for is checked against its meta-schema
  (`json_schema_2020_12`, the contract's `vendor/json-schema-2020-12.json` fetched with the tokens, c96),
  the checker following `$dynamicRef` and reading `propertyNames` and the `uri`,
  `uri-reference` and `regex` formats. Left out: selecting every match (one selection range, as
  the cells note allows).
- `markdown_tree`, `markdown_view`, `json_tree`, `letter`, `item_card`, `task_card`,
  `sortable_grid`, `board_item_panel`: seven content parts, the JSON tree by its `cells` note and the
  rest by sokkel-tui's reading (proposal c13). The markdown tree read from text or from the
  contract's mdast, and drawn with its stops (links, copies, folds) and its own scroll; the JSON
  tree folding, stepping and wrapping strings; the letter folding; the item card as a control with
  its menu; the task card with its state as a status chip (`Chip::dot`; pending in the neutral chip until the
  contract resolves a `status-pending` wash), its actions and confirm; the sortable grid moving cards by keys and
  drag, by the whole card or by its grip (`SortHandle::Grip`), and a card of a grid with a `kind`
  carried out to a target elsewhere (`SortEvent::Carry`, `Drop`, `SortableGrid::drag_data`;
  proposal c93); the board item panel with its checklist. The words a `[[link]]` with no label of
  its own shows, and a note embed drawn as its framed link (`links.label`,
  `MarkdownView::link_label`). On the `content` sheet. Not yet: syntax
  highlighting beyond a small reader, diagrams and math drawn (their source shows), images.
- `freshness`, `alert_ticker`, `status_wall`, `server_menu`, `run_timeline`, `tour`: the ops parts
  of contract e2ecabf, drawn as proposal c15 reads them (none has a `cells` note yet). Freshness by
  age with its dot; the alert ticker stepping on the app's clock, its slide by columns; the status
  wall's tiles wrapping, their status rule, glow, figure, detail (on up to `detail_lines` rows),
  freshness and series; the server menu's
  face (quiet, narrow) and its menu of state, facts, checks and actions; the run timeline's legend,
  ruler, lanes, now line and the chosen lane's handle shifting by keys and drag (a tick's step on
  Shift with an arrow where the terminal reports it, and on PageDown and PageUp, by `index.json`'s
  cell rule since sokkel-design a13fe9c), its legend wrapping onto further rows with the hint at
  their end and the ruler and lanes under them, and its ticks on a time zone by name
  (`RunTimeline::time_zone`, the system's own by default); the tour's dim, spotlight and card. On
  the `ops` sheet. Not yet: the pulse.
- `kiosk`: `Kiosk`, patterns/kiosk's frame for a wall, as its `cells` note says (proposal c39,
  decided as open question C39): the head (the app's mark, the title, quiet actions, the clock;
  the clock wrapping first, then the actions), the counters as
  `Stat` tiles in equal columns of at least 17, the stage taking the rows left (at least 8), the
  aside beside it from 90 columns of its own room (30, 38 or 46 columns, scrolling by itself) or
  under it, and the foot, held at the room's bottom while the frame scrolls behind it
  (`KioskState::foot`); stacked and scrolling down below 90. PageUp, PageDown, Home and End
  scroll the aside while the focus is in it beside the stage, otherwise the frame. The app draws the mark, the stage,
  the aside and the foot in the cells it is handed. `ShellApp::page_flush` gives it the content
  to its edges. On the `kiosk` sheet and in `10_wall`, full screen from the start.
- `emoji_picker`, `reaction_bar`, `composer`, `message_composer`, `call_bar`, `call_tile`: the chat
  and call parts, as proposal c16 reads them (their specs have no `cells` note yet). The emoji picker
  over the app's own emoji (search by name and keyword, the grid of eight with headings that stay,
  Recent, the tabs, skin tones, loading, failed and empty) and as a popover; the reaction bar
  (pressed, scrolling sideways, more opening the picker) and the chips (counts with thousands, yours,
  the add button opening the bar); the composer (a wrapping draft measured by grapheme, files with
  their uploads, attach, the app's tools, Send and Stop, stacked or an inline pill that opens) and
  the message composer (the toolbar fitting its groups with More, the code block's languages, Write
  and Preview, the preview drawn by `markdown_view` with the composer's mentions and scrolling past
  21 rows, also send, the row, Send with its schedule, an emoji picker at the caret); the
  mention list both composers share (`mention_list`: `Mentions` from the app's list or its search,
  `MentionState`), a popup over the caret's line in the dropdown menu's paints, filtering as the
  query is typed, Down, Up, Home, End, Enter and Tab to pick, Escape until the next `@`, the
  pointer, `@handle` and a space put in with the caret after it, the message composer's mention
  putting an `@` in and opening it; the call
  bar (toggles with their device menus, the tray of reactions, more, Leave, the narrow and mid
  rooms, Ctrl+D and Ctrl+E, floating or docked) and the call tile (16:9 in cells, the initials or
  the app's video, the name chip with its marks). On the `chat` sheet. The composer's drop,
  dictation and video dialog, as proposal c37 reads them: a paste of nothing but paths to files
  that exist is the drop (`ComposerEvent::Files`, taken or refused by `accept` read by name;
  `Attachment::from_file`), no over state or overlay since no drag over is reported, the overlay's
  words in attach's tip; the app's dictation (`Composer::dictation`, `Dictation`: the microphone
  before Send, a check while it hears, shut while it transcribes; attach its cancel; the strip in
  the tools' place with the critical mark, the level in `spark-levels` in `primary` or the words
  heard in `muted-foreground`, and the time; a failure's rows over the controls in the catalog's
  words; Escape cancelling; `ComposerState::insert_transcript`); a video's chip with `play` opening its `lg` dialog, its 16:9 body handed back for the app's
  video (`Composer::render_player`), named `player.play` and the file; a recording a file's row
  with its duration (`Attachment::duration`) and no waveform, as sokkel-design 47b3025 (C37)
  reads it. `10_composer` runs it in a terminal. The mention list's
  avatar is left out, as its `cells` note reads (the picture is the app's). The composer's note
  (`Composer::note`, under the controls in the help role, opening the pill; proposal c63). The
  context chips (`Composer::context`, `ComposerContext`): sm info chips over the files and the
  text, wrapping, each a Tab stop with its `x` under `Composer::remove_context`
  (`ComposerEvent::RemoveContext`), opening the pill, as the cells note reads them.
- The code and time parts, in preview, from their specs at contract 5cddba1, none with a `cells`
  note yet (proposals c68 to c71 are sokkel-tui's reading): `one_time_code_field`
  (`OneTimeCodeField`, the places in groups with the minus between, the active place's edges and
  the terminal's cursor, digits or letters and digits, a paste taken whole, `onComplete` as
  `OneTimeCodeEvent::Complete`, the issues below or behind the mark, `reason` and disabled),
  `phone_number` (`PhoneNumber`, the glyph and the number underlined, `tel:` by `tel_href`, Enter
  and a press follow it, `plain`), `code_readout` (`CodeReadout`, the label row with expired and
  the copy button, the code in groups wrapping between them, the note, the tile) and `countdown`
  (`Countdown`, the bar as the meter's track and the ring in one cell, critical, ended,
  `expired` once for `onExpire`, the clock the app's). The shell panel (`ShellPanel`,
  `ShellApp::shell_panel`; proposal c72): a screen's own side panel in place of the app's, the
  toggle named by its words, held open by the screen or by the shell (open from lg).
- The map's parts, from their specs at contract e2ecabf, none with a `cells` note yet (proposal
  c17 is sokkel-tui's reading): `map` (`MapView`, the projection over the app's own map, the
  corners, affiliations, kinds and the measures), `map_controls` (compass, coordinates with the
  scale bar, follow banner, go-to field, ruler), `map_layers` (tracks with trails, leaders,
  selection, labels and clusters; coverage cones, range rings and a sweep; links with measures and
  arcs; zones solid, hatched or none; as c115 was answered in sokkel-design dc8852e, each tone's
  wash in its flat form (`zone-layer.<tone>.<state>.container`, `coverage-layer.<tone>.rest.container`),
  `MapTone` with the primary tone, `colors` for an app's own, `group`, `opacity`, and the links'
  flow as comets on the app's clock, `Flow`), `track` (glyph, card, roster) and `playback_timeline` (a
  tick on Shift with an arrow where the terminal reports it, its PageUp, PageDown, Home and End
  being its own; `index.json`'s cell rule since sokkel-design a13fe9c), and `TrackMotion` (proposal
  c104): a track with a speed and a heading coasting on for a minute and settling onto each new
  report over a second without going back, any other gliding to it over 600 ms, as sokkel-ui's
  track layer reckons them on the sphere, by the app's clock, a cell a step, nothing moving with
  motion reduced. On the `map` sheet. Not drawn in cells (principle 21): the ripple, pulse, halo,
  glow, casing and the sweep's glow (blends).
- More of the map's parts, in preview from contract 0.41.7 (`map_tools`, proposals c73 to c76):
  `MapNote` (a box of words in its corner, wrapping, the icon before them), `MapLayerToggle` (a map
  button pressed while its layer shows, its name in the status line), `MapSearch` (the go-to
  card's shape: the field with its search icon and clear, the places under it with the typed words
  underlined, their line and fact, the highlighted on `accent` with the focus mark; searching,
  nothing matches, too short, failed with Retry; the app's search asked once typing pauses, an
  older answer dropped; a chosen place framed or flown to) and `MapArea` (its button, its drawing
  ground reverse video in sixteen colors, drawing by a drag or Enter in the middle, a box in the heavy box's glyphs or a circle stepped through cells
  in `map-selection`, the flat wash in 24-bit and 256 colors only, handles as stops moved a cell
  an arrow and three columns or two rows further, Delete clearing it, the area handed out as its
  outline and bounds). On the `map` sheet.
- `filter_bar`: sokkel-design's `filter-bar` and `filter-chip` (03578cd, its answer to proposal
  c31): text, set, number and date fields, each filter a chip in
  `filter-chip.<unset|set>.rest.container`'s flat paint (the facet and operator quiet, the value
  cut at 192 px, a remove), its face washed in `<hover|open>.face`; Add (`list-filter` and Filter,
  or `plus` alone) and Clear all ghost buttons in `filter-bar.base.<state>.<add|clear>`, one piece
  for the flow. The fields menu and each filter's editor are dropdown menus drawn over what the bar
  stands in: the operators as radio rows, then a set's values ticked, or the value's field (a
  range's From and To, a number's unit after it, a date typed as YYYY-MM-DD); a list past eight
  rows leads with a search row. The track roster holds one under its bar, on the affiliation, the
  kinds there are and the states. On the `filters` sheet, the roster's on `map`. A chip of its own
  (`filter_chip`, `FilterChip`), drawn as the bar's: its options in its own menu, Any and radio
  rows or `multiple` check rows, a search row past eight, the app's editor under it
  (`FilterChip::editor_area`) or `onOpen` (`FilterChipEvent::Open`), the remove clearing it, the
  chosen in the options' order or as ticked, one or two labels or the first and `+{count}`
  (proposal c61). Not yet: a date picked from a calendar.
- `line_badge`, `departure_board`, `service_notice`: the transit parts in preview from contract
  0.38.0 (7fd955e), as proposal c19 reads them, which 0.38.5's `cells` notes now say. The line badge in a hue, the
  foreground or the line's own color, a least width by size so a column lines up; the departure
  board's head, its departures lined up in columns a rule apart (a late one two rows, struck over
  its new time), the status said with its mark, narrow under 80 columns of its own width, empty,
  `lg`; the service notice as an unfoldable with the kind's mark and its times, unfolding into what
  happens, the lines as badges, the stations and the links out as stops. On the `transit` sheet.
  The camera wall of the same contract is drawn since c10 (below), its facts and asleep wake since
  c38.
- The video parts, from sokkel-design bff250b, where proposal c10 was decided and each part got
  its `cells` note (principle 21: a picture is the app's): `detections` (detections and samples,
  spans, the crop and the followed view, and `Picture`, what a part hands back for the app to draw
  in), `detection_timeline` (lanes with the alerts first, spans, the playhead, the axis, seeking by
  Tab, Enter and press; the playhead a slider, its column reversed on focus: the arrows, Shift a
  tick, PageUp and PageDown ten steps, Home and End, proposal c107), `camera_control` (the pad, the
  zoom and the presets; held from the keyboard until 500 ms after the last press, or a reported
  release; held by the pointer until its release; Home on the pad, Enter or Space held on a zoom,
  `home(false)` for no `onHome`, proposal c107), `detection_overlay` (box, brackets or marker, the tags, selected in the heavy box, the
  rest stepped back), `video_follow` (the banner, the region handed back and eased),
  `camera_wall` (16:9 tiles, the focused two by two from 80 columns, chips, the name row, alert and
  focus rings) and `detection_gallery` (square crops, the confidence, name and place rows,
  selected, alert). On the `video` sheet. Not yet: the overlay's trail (the note leaves it out).
  The wall's asleep wake and facts as its `cells` note reads them (C38, sokkel-design 47b3025): the
  wake one row in the middle of the picture (moon, words, on `wake`'s flat ground, on the tile's
  hover flat ground under the pointer, reverse video in sixteen colors), its stop in place of the
  tile's, enlarge a stop of its own after it on a tile drawing the app's picture, the moon alone
  in `terminal-faint` without `onWake`, the asleep picture's dimming the app's; the facts as chips
  after the name on the foot row, whole ones only, their labels said in the status line under the
  pointer. A track color's stepped-back form,
  selected wash and lost crosshair are `primary`'s, and every timeline span its full-strength form,
  its hover form, as C10 decides (done in sokkel-design e5af65b).
- `clip_timeline`: parts/clip-timeline, as its `cells` note says (proposal c27, answered in
  sokkel-design 68629be). The box with the headers' column (13 columns under 640 px of its own
  width), the ruler of timecode with labeled and minor ticks and the corner, two rows a track with
  rule rows between; the header's kind icon, name and toggles (ghost icon buttons, pressed while
  on), a locked lane shaded; clips in their color's flat wash, edge and ink, a title dashed with
  `type`, an audio clip's waveform in `spark-levels` in the color's waveform ink with a silent
  column blank, faded in the color's `faded.faded` forms, chosen in the heavy box, focus in the
  ring's glyphs; the playhead's column and knob, a label's letter or a waveform's level under it
  kept in `primary`. Every glyph from glyphs.json. Tab through the toggles, the knob and the
  clips; Enter or Space (Ctrl adds), Left, Right, Home and End, PageUp and PageDown (a second),
  Shift with an arrow (a second) and with Delete or Backspace (ripple) where the terminal reports
  the Shift, `,` and `.` in place of Alt with an arrow, S, Delete and Backspace; a press or a drag
  on the ruler, a press choosing, a drag moving or trimming with snapping, the landing, the snap
  line and the card, Escape putting it back; a thing the app carries from another part landing
  (`arrival`, `let_go`); the fit, `zoom` and `zoom_step`. On the `video` sheet, now taller. Not
  reached in a terminal: the zoom by Ctrl with the wheel (the app's buttons zoom), and the icons'
  Nerd Font forms (sokkel-tui has no Nerd Font set yet).
- `picture_zones`: parts/picture-zones, as its `cells` note says (proposal c28, answered in
  sokkel-design a13fe9c). Regions and lines over the app's picture, stepped through cells as the
  map's lines (the shared `map::stroke`, `map::cells_inside`) in the box's across and down and
  glyphs.json's `line-rising` and `line-falling`, in their tone's edge, picked in the heavy box's
  across and down, a line dashed at rest; a region's fill its tone's flat ground
  (`picture-zones.<tone>.rest.container`, `.selected.container` picked) only where no picture is
  drawn and not in sixteen colors; each name a chip above its first point that no line crosses
  and that keeps off the handles; the picked zone's handles (Tab, an arrow to the next cell, the
  larger step on Shift with an arrow and on PageUp, PageDown, Home and End, a press and a drag);
  drawing (presses add points, Enter or a press on the last point finishes, Escape gives up, the
  hint, the ring round the layer); presses picking a zone. On the `video` sheet, Gate picked over
  no picture. As proposal c107 reads the keys: with `selects` the names a list of one tab stop (the
  arrows, Home and End, Enter or Space picking; the ring beside the focused name's chip), and the
  drawing cursor a cell in reverse video (in the middle again, the points set aside, when `draw`
  changes, as sokkel-ui's) that the arrows move a cell (five with Shift and the page
  keys), Enter placing a point at it and finishing on the last, its place and each point said in
  the status line. Not drawn: the crosshair pointer, which has no cell form (OSC 22 is not asked for).
- sokkel-design e5af65b (#245): camera-wall's tile stands on `terminal`, so its hover wash
  (`base.hover.tile`, a dark step on the tile in light, no longer near-white) and focus ring
  flatten over the tile. The wall draws the hover wash under the pointer on a tile's cells where
  no picture is drawn, and the gallery its `hover` wash under the rows beneath a crop (selected
  keeps its own); both reverse video in sixteen colors (T1). The mention list is the composer's
  `cells.pieces.mentionList` note, Home and End the open list's. In sixteen colors a focused
  `mentionMe` chip takes the ring in its padding columns, apart from its reverse-video rest.
- `call_stage`: the call stage in preview from contract 0.38.1 (ee697f2), as proposal c20 reads it
  (no `cells` note yet). The call tiles in two, three or four columns by the people on the call,
  fewer while a column would be narrower than the small column (19 columns), on the call's ground;
  the call bar over its foot in the dark scheme with its rows at rest kept under the last tile; the
  app's video and overlay drawn in their areas; with fill the tiles scrolled under the bar and
  clipped to the stage. On the `chat` sheet. Not yet: the stage's rounded corners (a ground with
  no edge has none in cells).
- Contract 0.38.2 (b6e8a0c): the call stage wears the dark scheme (its ground, tiles and bar in
  dark's paints on a light page too), its `cells` note (a column of side padding and gap, the bar
  on the last row a blank row under the tiles, square corners), focus and scroll keys with fill;
  the call tile's color (its initials' kind color; its ground resolved per color in 0.38.3) and
  speaking ring; the message composer's attach, its files held as rows and pasted paths taken as
  files; mentions in the markdown view; `RailFolds` for the rail's unfolding parents.
- Contract 0.38.3 (333429e): sixteen colors give the call's ground and ink an index (ansi-black,
  ansi-white), so the stage stays dark in a light terminal; the call tile's grounds by color; the
  reader's own mention as `mentionMe`; the repeat field's end words (`endsCount`, `endsUntil`,
  `withEnd`); Enter on the series scope choices confirming a change only.
- Contract 0.38.4 (c0a9c93): the call's readings in sixteen colors settled as c21 drew them (a
  tile's color on its initials alone, an ink on ansi-black kept); inside the dark stage a paint the
  terminal's default would take draws on ansi-black in ansi-white (`Look::wearing_dark`), so the
  call bar stays dark in a light terminal; the palette's groups go by their best command under
  every filter, each listing its best first.
- Contract 0.38.5 (4db4c56): the sixteen-color legibility rule is the contract's (c18), so the
  parts' own answers for an ink on its own wash are gone and their washes keep their index; an
  app's own color has no index (`Look::app_ground`, `Look::app_ink`: the line badge, the color
  field's swatches); the transit parts' `cells` notes say c19's reading (the line badge's least
  widths and semibold, the board's rules kept on a short screen, the notice's times two columns
  apart and its focused link's ring in `ring`), with `replacement-bus`, `middle-dot` and
  `arrow-up-right` from glyphs.json.
- Contract 0.38.6 (e5b95a8): the rail's `pressed` state. A press entry (`RailEntry::press`, the
  spec's `onSelect` with no `href`) while active is pressed, marked more quietly than the place
  shown: no wash and no bar, its icon alone in `sidebar-primary` (`pressed.iconEntry`,
  `pressed.stripTile`), its label `foreground` in the label role (450), expanded, collapsed and in
  a strip; `active` is the place alone, the one `RailFolds::follow` follows. The strip's active
  label takes the label role too, as `stripEntry.active` asks. 06_shell's Details entry opens the
  side panel and is pressed while it is open.
- Contract 0.38.7 (652fdce): the rail's `entryIcon`, an expanded entry's mark, a piece of its own
  (c22). The expanded pressed icon reads `pressed.entryIcon` (`sidebar-primary`), where it read
  `pressed.iconEntry`; the collapsed rail keeps `iconEntry` and the strip `stripTile`.
- Contract 0.38.8 (8166018): code-editor's `leave` word, how to leave an editor whose Tab indents.
  The terminal has no screen reader, so the status line says it (`CodeEditor::tip`) while an
  editable field or pane editor has focus and no mark's message speaks for the caret's line.
- Contract 0.38.9 (52a551f): the code editor's line variant moves focus on Tab and says no leave
  hint, sokkel-tui's reading made the contract's. Nothing to draw.
- sokkel-design 2d7584f (#270): proposal c29 answered in rail's `cells` note, `index.json`'s cell
  rules and principle 17. The strip, its compact account, the link home and the edge were already
  drawn as the note now holds them (the labeled strip 9 columns, two rows an entry; without labels
  7; the last column the edge, taking no focus; the tile three columns). New: reordering on `,` and
  `.` (the cell rule for every move a spec gives Alt with an arrow), and the foot's items stacked
  up from the foot row (`footCell`). The pin move alone changed no specimen. 06_shell's projects
  reorder and its rail's foot holds Run log over the account.
- sokkel-design 88a286d (#275): proposal c30 answered in table's `cells` (`grip`, `columnsButton`,
  `columnsMenu`), `glyphs.json` (`columns-3`), `index.json`'s cell rules and principle 17. The
  grip now leads the first cell before a detail's chevron (a card's title line before its box),
  `foreground` on the hover ground under the pointer or held; the Columns button is `columns-3`
  alone, a Tab stop of its own before the table's, no longer reached by Up; a column that does
  not hide is a ticked check row in `muted-foreground`; no columns menu over stacked cards. The pin
  move alone changed no specimen; the table sheet shows the button with focus, a column that does
  not hide and a grip under the pointer.
- `agenda`, `repeat_field`, `series_scope_dialog`: the calendar parts in preview from contract
  0.38.2, as proposal c21 reads them, which 0.38.3's `cells` notes now say. On the `calendar`
  sheet. Not yet: the agenda's details popover (the app's, anchored by `Agenda::event_area`), the
  repeat field's stepper buttons (Up and Down step instead).
- sokkel-design e03a3da (#286) and 0ee7942 (#287): the one size scale (`ButtonSize::Md`,
  `ChipSize::Sm` and `Md`, `ListSize::Md`; `Button::square` for an icon alone, as an icon button
  always is), and the catalog's en-US phrases for the agenda's day (`Thursday, December 3`) and the
  repeat field's dates and lists (`Every year on December 3`, `March 3, 2027`, `Monday, Wednesday,
  and Friday`). The text field's `busy` as 287e8ca specifies it: its spinner in
  `text-field.base.rest.spinner`, Enter and Escape calling nothing while busy.
- sokkel-design 3a36cb9 (contract 0.41.5): the 0.41.4 and 0.41.5 rounds. A change's `direction`
  (`Direction`: up, down, flat as `arrow-right`), else down for a leading `-` or U+2212, on `Stat`,
  `StatPanel` (and its written change, `StatPanel::change`) and the panel's figure; a stat tile's
  change under its title where the two do not fit one row whole (`StatPanel::height_at`); a
  dashboard panel's headline figure in the head (`PanelFigure`, `DashboardPanel::figure`), dropping
  to a row of its own under the title; a departure's `tone` and `statusWord` and the board's `fit`
  and `more` (`DepartureTone`, `DepartureBoard::fit`, `more`, `shown`, `hidden`); the alert ticker
  moving on where motion is reduced (`AlertTicker::reduced_motion`); the status wall's `fill` and
  `columns` (`StatusWall::fill`, `max_columns`), a short row keeping its empty places otherwise;
  the kiosk's `scale` taken and drawn as `page` (`KioskScale`, proposal c41); `rating.star`'s
  plural on the total. On the `simple`, `ops`, `transit` and new `dashboard` sheets.
- sokkel-design a6ab7bd (contract 0.41.6): button's `href`, a link drawn as a button
  (`Button::href`, `Button::follows`; proposal c42). On the `controls` sheet.
- The money parts in preview, from sokkel-design 5cddba1 (contract 0.41.7), none with a `cells`
  note yet (proposals c64 to c67 are sokkel-tui's reading), on the `money` sheet: `money`
  (`Money`, a sum in minor units on one row, its former struck through before it; `MoneyStyle`,
  the sums every money part writes, with the currency's exponent, its symbol, narrow symbol, code
  or English name, the sign and `trim`, in a `MoneyLocale` of sokkel-tui's own for en-US, en-GB,
  nb-NO, sv-SE, da-DK, de-DE and fr-FR until the contract has a locale; in ASCII the minus a hyphen
  and a mark that is not ASCII its code), `money_field` (`MoneyField`, the number field in minor
  units with the currency's decimals and its mark as prefix or suffix, a finer sum said with the
  number field's new `places`, a bound said in its currency), `money_choice_field`
  (`MoneyChoiceField`, the sums offered as a segmented choice with Other, which opens the typed
  field under it with the focus in it) and `line_items` (`LineItems`, the sums lined up at their
  end, a credit in `good-ink`, the rule and the total in the head role, the note). The number
  field gains `places` and `numberField.places`, and keeps what an app types into a fresh state.
  The money parts' paints are the pin's since 5cddba1.
- The presentation parts in preview, from sokkel-design 56d25c1 (the pin moves there for their
  paints), none with a `cells` note yet (proposals c109 to c114 are sokkel-tui's reading), on the
  `slides` and `deck` sheets. `slide`: the stage, the largest 16:9 a room holds (a column 8.4 px,
  a row twice as tall), wearing the dark scheme in either, as the web's slides do, and its canvas,
  1024 by 576 px laid over the stage's cells so a slide's padding and gaps scale with it (`Canvas`);
  `Slide`, a free slide whose body the app draws, and `SlideContent`, what a deck draws. `kicker`
  (`Kicker`, capitals in its tone's ink), `title_slide` (`TitleSlide`, kicker, a bold balanced
  title and the muted subtitle), `statement_slide` (`StatementSlide`, the figure in a block-figure
  font of half blocks three rows tall where it fits and its words in ASCII, over the statement and
  the detail), `steps_slide` (`StepsSlide`, the step tiles as number cells, done raised, current in
  the accent, to come dimmed or hidden in their places, reverse video and dim without color; given
  its own step outside a deck, `StepsSlide::tip` offers `Step 2 of 4` for the status line),
  `comparison_slide` (`ComparisonSlide`, two equal panels with the after panel's bar, the arrow
  between, the after panel and the arrow from the second step), `quote_slide` (`QuoteSlide`, the
  mark in half blocks, the words, the name bold and the role muted on one row), `picture_slide`
  (`PictureSlide`, the app's picture, or its alt text in a frame, the lower third over it from the
  second step), `lower_third` (`LowerThird`, the card at the picture's lower start corner, bar,
  kicker and headline, in its span of the media's time) and `chapter_badge` (`ChapterBadge`, the
  count, the title from lg and a segment per chapter in left eighth blocks at the upper end
  corner). `deck` (`Deck`): the stage with the progress line on its last row and the controls
  under it (previous, next, the count, captions, presenter, fullscreen), the arrows, PageUp,
  PageDown, Space, Home, End, `f`, `p` and `c`; timed from the app's clock (the cue in force, a key
  asking for a seek), captions at the stage's foot, the presenter's view (the stage at two thirds
  from 91 columns, the next stop, the notes, the facts with the time the app says has passed).
  `deck_player` (`DeckPlayer`): no audio in a terminal; the narration's clock kept by the part
  while the app says it plays, `k` playing and pausing, the narration row with the time and the
  waveform under the controls.
- `crates/core/examples/07_runs.rs` (step 7, `cargo run --example 07_runs`): Tidevann's runs in a real
  terminal: the shell, the runs and jobs pages, the table sorting and selecting by keys, a filter
  menu, a New run dialog whose confirm stays busy a moment, the palette (Ctrl+K), the shortcuts
  (`?`), the settings dialog with a select, the search (`/`), G then R and G then J, Tab through
  the stops with their tips in the status line, Ctrl+Q to quit. With `--frame` it draws one frame
  after scripted keys, for `make specimens`.
- `crates/core/examples/06_shell.rs`: the shell and the runs page, every part from the core, in every theme and
  scheme, below and above the md line, collapsed and as a drawer, with the side panel and its
  toggle, the panel's strip below md (`tabs`), the rail narrowed by the panel below xl, and the
  rail as a strip with its labels (`strip`) or without (`icons`, the Navigation setting's Icons),
  its projects put in order by `,` and `.`, and Run log in its foot over the account.
- `crates/core/examples/10_composer.rs`: the composer in a real terminal, files dropped onto it
  (pasted paths) uploading as chips or refused, the app's dictation faked (a level, the time, a
  transcript at the caret, every second one refused), a video's dialog.
- `crates/core/examples/11_form.rs` (`cargo run --example 11_form`): one Tidevann job's settings
  drawn from a JSON Schema, in the grid or the inline rows (Ctrl+L), submitted by Ctrl+S.
- `crates/core/examples/10_wall.rs` (`cargo run --example 10_wall`): Tidevann's operations wall in
  the kiosk frame, full screen from the start; `--frame` draws one frame.
- `crates/core/examples/08_gallery/`: browsed in the terminal with no arguments; the parts sheets (`controls`, `page`, `table`, `overlays`, `palette`, `values`, `simple`, `fields`, `content`, `ops`, `chat`, `map`, `filters`, `transit`, `calendar`, `video`, `charts`, `plots`, `dashboard`, `variables`, `kiosk`, `work`, `inspector`, `form`, `panes`, `tree`, `assets`, `dock`, `money`, `slides`, `deck`, `checks`), every part in its variants and states, in
  color, in ASCII and without color.

## What comes next, in order

Each part is built from its spec in sokkel-design's `parts/`, with its words, states and keyboard,
then drawn by the spike in place of its hand-drawn copy.

| Step | Parts | Notes |
|---|---|---|
| 1 | Button, TextField (built) | Every other part uses them. Busy keeps its label with a spinner in the icon's place; a disabled button with a reason stays focusable and says the reason in the status line; a field's issue mark sits at its control's end |
| 2 | Focus and keys (built) | Tab order, the last input kind, a shortcuts registry matching typed characters, quiet in a field and under an overlay; Mod as Ctrl |
| 3 | PageState, PageHeader, Section (built) | Loading, failed (headed by what the server answered), empty, the content |
| 4 | Table (built, the table variant) | The one table: head, sort by keys, selection, tones, the quiet dash, the foot's range, drawing only the visible rows, cards below its own stack width |
| 5 | Shell: Rail, TopBar, StatusLine (built) | The drawer below about 90 columns, the trail in the top bar only, the account level with the foot |
| 6 | Overlays: Dialog, CommandPalette, Select, DropdownMenu, SettingsDialog (built) | A back stack for settings; focus returned on close; the palette on Ctrl+K, busy release after `busy-release` |
| 7 | An interactive example (built) | Tidevann's runs on the shell, run in a real terminal |

Tooltip has no floating box here: its words are said in the status line (proposal, point 7).

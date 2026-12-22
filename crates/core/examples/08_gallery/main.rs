//! The parts sheets: every part the core holds, in its variants and states, drawn from the library
//! alone.
//!
//! `cargo run --example 08_gallery` shows them in the terminal: ← and → (or Tab) move between the
//! sheets, `t` the theme, `s` the scheme, `a` ASCII, `c` no color; ↑ ↓, PgUp PgDn, Home End and the
//! wheel scroll; `m` turns mouse capture off and on (off: the terminal selects text as usual);
//! `q` or Esc quits.
//!
//! `cargo run --example 08_gallery -- sheets` says each sheet with the rows it takes at 120 and at
//! 80 columns, for `make specimens`.
//!
//! With arguments it writes one sheet out as SVG and text, cell for cell, for `make specimens`:
//! cargo run --example 08_gallery -- <controls|page|table|cards|overlays|palette|values|simple|fields|content|ops|chat|map|filters|transit|calendar|video|charts|plots|dashboard|variables|kiosk|work|inspector|form|panes|tree|assets|dock|money|codes|schema|editor|slides|deck|rail|range> <theme> <light|dark> <cols> <rows> <out-without-extension> [ascii] [nocolor]
//!
//! `controls` is Button and TextField; `page` is PageState, PageHeader and Section; `table` is the
//! table; `cards` its rows stacked as cards by where each column stands (`stack`); `overlays`
//! the dialog, the dropdown menu and the select; `palette` the command palette
//! and the settings dialog; `values` the meter, the rating, the tags field and the notification
//! inbox, in preview; `simple` the badge, the chip, the group label, the stat, the unfoldable, the
//! choice list, the description list, the issue count, the API link and the problem; `fields` the
//! yes-no, time, date, computed, secret and color fields, the repeated group, the period picker,
//! the tree select and the code editor; `content` the markdown view, the JSON tree, the letter, the
//! item card in a sortable grid, the task card and the board item panel; `ops` the freshness, the
//! alert ticker, the server menu, the status wall, the run timeline and the tour; `chat` the emoji
//! picker, the reaction bar and chips, the composers, the call bar, the call tile and the call
//! stage, in preview; `map` the map's layers over a stand-in for the app's map, its controls, the
//! note, the layer toggles, the place search and the area tool (in preview), the track glyph, card
//! and roster, and the playback timeline; `filters` the filter bar and its chips, nothing
//! filtered, set, wrapped and with each menu open; `transit` the line badge, the
//! departure board and the service notice, in preview; `calendar` the agenda, the repeat field and the series
//! scope dialog, in preview; `video` the detection timeline, the camera control, the detection
//! overlay, the video follow and the picture zones over a stand-in for the app's picture, the
//! camera wall, the detection gallery and the clip timeline; `charts` the chart's kinds beyond the
//! time series (bars, a waterfall, gauges, a bar gauge, heatmaps, a donut, a funnel); `plots` the
//! chart's kinds of the later round (a scatter, histograms, box plots, bullets, a range, a fan, a
//! stream, a two-axis chart, linked panels, a candlestick); `dashboard`
//! the stat tile's change and a panel's headline figure; `variables` the variables bar and
//! dashboard rows; `kiosk` the wall's frame; `work` the board
//! and the toasts; `inspector` the scene editor's form parts, in preview; `form` the switch, the
//! bare text field and the schema form in both layouts, in preview; `panes` a workspace
//! pane's tab strip and the swatch picker, in preview; `tree` the tree, in preview; `assets` the asset
//! grid, in preview; `dock` the dock layout, in preview; `money` money, the money field, the money
//! choice field and line items, in preview; `codes` the one-time code
//! field, the phone number, the code readout and the countdown, in preview; `schema` the schema
//! form's blocks (lists, sets of choices, maps, record groups, a choice of scalar types), a pattern,
//! a color's alpha, the app's own control and the banner, in preview; `editor` the code editor's
//! find bar with regexp and a button under the pointer, folding and markdown's `[[links]]`, in
//! preview; `slides` the slide layouts on their stage, the lower third and the chapter badge over
//! a stand-in for the app's picture, in preview; `deck` the deck in the audience's view, timed with
//! captions, in the presenter's view and the deck player's narration row, in preview; `rail` the rail
//! as an app's own list (a chat app's sidebar: sentence titles, open icons and their fold buttons,
//! entry menus, the wash alone) in its states, and the sub navigation column beside a page; `range` the time range picker,
//! its trigger and its popover open.

use ratatui::{
    Frame, Terminal,
    backend::TestBackend,
    buffer::{Buffer, Cell},
    layout::Rect,
    style::Style,
    text::{Line, Span},
};
use sokkel_tui::{
    Button, ButtonGroup, ButtonSize, ButtonVariant, Charset, Depth, FieldFocus, FieldState, IconPlace, Issue,
    IssuePlacement, Look, RequiredMark, Scheme, TextField, TextRole, snapshot,
};

mod assets;
mod calendar;
mod cards;
mod charts;
mod chat;
mod checks;
mod codes;
mod content;
mod dashboard;
mod deck;
mod dock;
mod editor;
mod fields;
mod filters;
mod form;
mod inspector;
mod kiosk;
mod map;
mod money;
mod ops;
mod overlays;
mod page;
mod palette;
mod panes;
mod plots;
mod rail;
mod range;
mod schema;
mod simple;
mod slides;
mod table;
mod transit;
mod tree;
mod values;
mod variables;
mod video;
mod work;

const STATES: [&str; 7] = ["rest", "focus", "hover", "busy", "reason", "invalid", "open"];

fn state_button<'a>(look: &'a Look, variant: ButtonVariant, state: &str) -> Button<'a> {
    let b = Button::new(look, "Export").variant(variant);
    match state {
        "focus" => b.focused(true),
        "hover" => b.hovered(true),
        "busy" => b.busy(true, 300),
        "reason" => b.reason(Some("Nothing to export yet")),
        "invalid" => b.invalid(true),
        "open" => b.opens_menu(true),
        _ => b,
    }
}

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

fn quiet(look: &Look) -> Style {
    TextRole::Help.style(look).fg(look.token("muted-foreground"))
}

fn draw_controls(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let mut y = area.y + 1;

    // Buttons: each variant in each state, the states split over rows as the width allows.
    heading(f, look, x0, y, "Button");
    y += 2;
    let lead = 13u16;
    let cell = state_button(look, ButtonVariant::Destructive, "busy").width() + 1;
    let per_row = ((area.width.saturating_sub(lead + 4)) / cell).max(1) as usize;
    let variants = [
        ButtonVariant::Default,
        ButtonVariant::Outline,
        ButtonVariant::Secondary,
        ButtonVariant::Ghost,
        ButtonVariant::Destructive,
        ButtonVariant::Link,
    ];
    for states in STATES.chunks(per_row) {
        for (i, s) in states.iter().enumerate() {
            let x = x0 + lead + i as u16 * cell + 1;
            f.buffer_mut().set_string(x, y, *s, quiet(look));
        }
        y += 1;
        for v in variants {
            f.buffer_mut().set_string(x0, y, v.key(), quiet(look));
            for (i, s) in states.iter().enumerate() {
                let b = state_button(look, v, s);
                let x = x0 + lead + i as u16 * cell;
                f.render_widget(&b, Rect::new(x, y, b.width(), 1));
            }
            y += 1;
        }
        y += 1;
    }

    // Sizes, icons, icon buttons, destructive hover.
    let row: Vec<(&str, Button)> = vec![
        (
            "xs",
            Button::new(look, "Retry")
                .size(ButtonSize::Xs)
                .variant(ButtonVariant::Outline),
        ),
        (
            "sm",
            Button::new(look, "Retry")
                .size(ButtonSize::Sm)
                .variant(ButtonVariant::Outline),
        ),
        ("lg", Button::new(look, "Retry").size(ButtonSize::Lg)),
        (
            "icon",
            Button::new(look, "New run")
                .with_icon("+", IconPlace::Start)
                .variant(ButtonVariant::Secondary),
        ),
        (
            "end",
            Button::new(look, "Open")
                .with_icon(look.glyphs().chevron, IconPlace::End)
                .variant(ButtonVariant::Ghost),
        ),
    ];
    let mut x = x0;
    for (name, b) in &row {
        let w = b.width().max(name.len() as u16 + 2);
        if x + w > area.right() {
            x = x0;
            y += 3;
        }
        f.buffer_mut().set_string(x + 1, y, *name, quiet(look));
        f.render_widget(b, Rect::new(x, y + 1, b.width(), 1));
        x += w + 1;
    }
    y += 3;
    let row: Vec<(&str, Button)> = vec![
        ("icon button", Button::icon(look, look.glyphs().more, "More actions")),
        (
            "focus",
            Button::icon(look, look.glyphs().more, "More actions").focused(true),
        ),
        ("pressed", Button::icon(look, look.glyphs().star, "Pin").pressed(true)),
        (
            "busy",
            Button::icon(look, look.glyphs().retry, "Refresh").busy(true, 600),
        ),
        (
            "square",
            Button::new(look, "Refresh")
                .with_icon(look.glyphs().retry, IconPlace::Start)
                .variant(ButtonVariant::Outline)
                .square(true),
        ),
        (
            "destructive hover",
            Button::new(look, "Cancel run")
                .variant(ButtonVariant::Outline)
                .destructive_hover(true)
                .hovered(true),
        ),
    ];
    let mut x = x0;
    for (name, b) in &row {
        let w = b.width().max(name.len() as u16 + 2);
        if x + w > area.right() {
            x = x0;
            y += 3;
        }
        f.buffer_mut().set_string(x + 1, y, *name, quiet(look));
        f.render_widget(b, Rect::new(x, y + 1, b.width(), 1));
        x += w + 1;
    }
    y += 3;

    // A link drawn as a button (href): the button's own face; shut with a reason or busy.
    let to = "https://example.org/jobs/nightly-export";
    let row: Vec<(&str, Button)> = vec![
        (
            "href",
            Button::new(look, "Open the job")
                .variant(ButtonVariant::Outline)
                .href(to),
        ),
        (
            "focus",
            Button::new(look, "Open the job")
                .variant(ButtonVariant::Outline)
                .href(to)
                .focused(true),
        ),
        ("link", Button::new(look, "Logs").variant(ButtonVariant::Link).href(to)),
        (
            "reason",
            Button::new(look, "Open the job")
                .variant(ButtonVariant::Outline)
                .href(to)
                .reason(Some("The job has not run yet")),
        ),
        (
            "busy",
            Button::new(look, "Open the job")
                .variant(ButtonVariant::Outline)
                .href(to)
                .busy(true, 300),
        ),
    ];
    let mut x = x0;
    for (name, b) in &row {
        let w = b.width().max(name.len() as u16 + 2);
        if x + w > area.right() {
            x = x0;
            y += 3;
        }
        f.buffer_mut().set_string(x + 1, y, *name, quiet(look));
        f.render_widget(b, Rect::new(x, y + 1, b.width(), 1));
        // Two columns apart: room for a focus ring between two links.
        x += w + 2;
    }
    y += 4;

    // Buttons in a group: touching, one divider between neighbors.
    let mut x = x0;
    for (name, variant, focus) in [
        ("group", ButtonVariant::Outline, None),
        ("focus", ButtonVariant::Outline, Some(1)),
        ("secondary", ButtonVariant::Secondary, None),
    ] {
        let group = ButtonGroup::new(
            look,
            ["Today", "Week", "Ever"]
                .iter()
                .enumerate()
                .map(|(k, w)| Button::new(look, *w).variant(variant).focused(focus == Some(k))),
        );
        let w = group.width();
        if x + w + 1 > area.right() {
            x = x0;
            y += 3;
        }
        f.buffer_mut().set_string(x + 1, y, name, quiet(look));
        f.render_widget(&group, Rect::new(x + 1, y + 1, w, 1));
        x += w + 3;
    }
    y += 4;

    // Text fields, in two columns where there is room.
    heading(f, look, x0, y, "TextField");
    y += 2;
    let two = area.width >= 100;
    let col_w = if two { (area.width - 4 - 4) / 2 } else { area.width - 4 };
    let schedule_issue = Issue::critical("Not a schedule: the hour is 0 to 23.")
        .detail("cron reads five fields: minute, hour, day, month, weekday.")
        .action("Use 0 2 * * *");
    let fields: Vec<(TextField, FieldState)> = vec![
        (
            TextField::new(look, "Job name").placeholder("nightly-export"),
            FieldState::default(),
        ),
        (
            TextField::new(look, "Host")
                .hint("host name")
                .help("Where the job's runs report to."),
            FieldState::new("api.example.org").focused(FieldFocus::Control),
        ),
        (
            TextField::new(look, "Schedule")
                .required(RequiredMark::Star)
                .description("When the job runs, in cron's five fields.")
                .issues([schedule_issue]),
            FieldState::new("0 25 * * *").issue_open(true),
        ),
        (
            TextField::new(look, "Timeout")
                .key_hint("run.timeout")
                .issues([Issue::warning("Longer than the host allows; runs stop at 60m.")])
                .fallback("Default is 30 minutes."),
            FieldState::new("90m").focused(FieldFocus::Mark),
        ),
        (
            TextField::new(look, "Owner")
                .required(RequiredMark::Word)
                .disabled(true),
            FieldState::new("ada"),
        ),
        (
            TextField::new(look, "Project")
                .read_only(true)
                .help("Set when the job is made."),
            FieldState::new("harbor"),
        ),
        (
            TextField::new(look, "Note")
                .multiline(3, 5)
                .help("Enter starts a line; it grows to five."),
            FieldState::new("sync-inventory failed twice at 11:58.\nAsk grace before the next run."),
        ),
        (
            TextField::new(look, "Callback")
                .busy(true, 400)
                .help("Checking that the host answers."),
            FieldState::new("api.example.org/hooks").focused(FieldFocus::Control),
        ),
        (
            TextField::new(look, "Invite code")
                .issue_placement(IssuePlacement::Below)
                .issues([Issue::critical("This code has expired.")
                    .detail("Ask ada for a new one.")
                    .action("Request a code")]),
            FieldState::new("harbor-4812"),
        ),
        (
            TextField::new(look, "Retries")
                .reason(Some("Set by the project's owner."))
                .help("Each step tries this many times."),
            FieldState::new("3").focused(FieldFocus::Control),
        ),
    ];
    let mut states = Vec::new();
    let top = y;
    let mut col_y = [top, top];
    for (i, (field, mut state)) in fields.into_iter().enumerate() {
        let c = if two { i % 2 } else { 0 };
        let x = x0 + c as u16 * (col_w + 4);
        let h = field.height_with(col_w, &state);
        let r = Rect::new(x, col_y[c], col_w, h).intersection(area);
        f.render_stateful_widget(&field, r, &mut state);
        col_y[c] += h + 1;
        states.push((field, state));
    }
    // In a row (`inRow`): the fields share their description rows, so the controls stand level.
    let mut y = col_y[0].max(col_y[1]);
    f.buffer_mut().set_string(x0, y, "in a row", quiet(look));
    y += 1;
    let row_w = (area.width.saturating_sub(4 + 2 * 2)) / 3;
    let row = [
        TextField::new(look, "Minute"),
        TextField::new(look, "Hour").description("0 to 23, the host's time."),
        TextField::new(look, "Day"),
    ];
    let shared = TextField::level(row.iter().map(|f| (f, row_w)));
    for (k, (field, value)) in row.into_iter().zip(["0", "2", "*"]).enumerate() {
        let field = field.in_row(shared);
        let mut state = FieldState::new(value);
        let h = field.height(row_w);
        let r = Rect::new(x0 + k as u16 * (row_w + 2), y, row_w, h).intersection(area);
        f.render_stateful_widget(&field, r, &mut state);
    }
    // Overlays last, over what lies below.
    for (field, state) in &states {
        if let Some(p) = field.popover(state) {
            f.render_widget(p, area);
        }
        if let Some(pos) = state.cursor_position() {
            f.set_cursor_position(pos);
        }
    }
    // The tips the status line would say, for the stops that have focus.
    let tips: Vec<String> = states.iter().filter_map(|(field, s)| field.tip(s)).collect();
    if let Some(tip) = tips.first() {
        let y = area.bottom() - 1;
        f.render_widget(
            Line::from(vec![Span::styled(format!("  {tip}"), quiet(look))]),
            Rect::new(area.x, y, area.width, 1),
        );
    }
}

/// The sheets, and the rows each takes at 120 and at 80 columns: the one list of them, which
/// `make specimens` reads from `08_gallery sheets`.
const SHEETS: [(&str, u16, u16); 38] = [
    ("controls", 57, 84),
    ("page", 158, 218),
    ("table", 340, 340),
    ("cards", 102, 102),
    ("overlays", 86, 140),
    ("palette", 98, 168),
    ("values", 58, 102),
    ("simple", 148, 206),
    ("fields", 191, 309),
    ("content", 117, 199),
    ("ops", 140, 176),
    ("chat", 239, 302),
    ("map", 148, 192),
    ("filters", 93, 94),
    ("transit", 115, 127),
    ("calendar", 74, 126),
    ("video", 197, 180),
    ("charts", 161, 278),
    ("plots", 173, 289),
    ("dashboard", 46, 46),
    ("variables", 47, 50),
    ("kiosk", 103, 103),
    ("work", 145, 145),
    ("inspector", 85, 158),
    ("form", 74, 102),
    ("panes", 52, 96),
    ("tree", 70, 137),
    ("assets", 72, 87),
    ("dock", 197, 197),
    ("money", 38, 68),
    ("codes", 62, 91),
    ("schema", 63, 93),
    ("editor", 64, 101),
    ("slides", 144, 248),
    ("deck", 96, 136),
    ("rail", 94, 140),
    ("checks", 45, 82),
    ("range", 46, 65),
];

/// The sheet drawn off screen, `cols` by `rows`.
fn render(sheet: &str, look: &Look, cols: u16, rows: u16) -> Buffer {
    let mut off = Terminal::new(TestBackend::new(cols, rows)).expect("a buffer");
    off.draw(|g| draw_sheet(g, sheet, look)).expect("a sheet");
    off.backend().buffer().clone()
}

/// The rows a sheet draws on at `cols` columns, measured in a buffer with room to spare. Its
/// last row is left out: a sheet may say there what the status line would (`controls` does).
fn measure(sheet: &str, look: &Look, cols: u16, room: u16) -> u16 {
    let buf = render(sheet, look, cols, room);
    let mut ground = Cell::default();
    ground.set_style(Style::new().bg(look.token("background")).fg(look.token("foreground")));
    let blank = |y: u16| (0..cols).all(|x| buf[(x, y)] == ground);
    (0..room - 1).rev().find(|&y| !blank(y)).map_or(0, |y| y + 1)
}

fn draw_sheet(f: &mut Frame, sheet: &str, look: &Look) {
    match sheet {
        "page" => page::draw(f, look),
        "table" => table::draw(f, look),
        "cards" => cards::draw(f, look),
        "overlays" => overlays::draw(f, look),
        "palette" => palette::draw(f, look),
        "values" => values::draw(f, look),
        "simple" => simple::draw(f, look),
        "fields" => fields::draw(f, look),
        "content" => content::draw(f, look),
        "ops" => ops::draw(f, look),
        "chat" => chat::draw(f, look),
        "map" => map::draw(f, look),
        "filters" => filters::draw(f, look),
        "transit" => transit::draw(f, look),
        "calendar" => calendar::draw(f, look),
        "work" => work::draw(f, look),
        "video" => video::draw(f, look),
        "charts" => charts::draw(f, look),
        "plots" => plots::draw(f, look),
        "dashboard" => dashboard::draw(f, look),
        "variables" => variables::draw(f, look),
        "kiosk" => kiosk::draw(f, look),
        "inspector" => inspector::draw(f, look),
        "form" => form::draw(f, look),
        "panes" => panes::draw(f, look),
        "tree" => tree::draw(f, look),
        "assets" => assets::draw(f, look),
        "dock" => dock::draw(f, look),
        "money" => money::draw(f, look),
        "codes" => codes::draw(f, look),
        "schema" => schema::draw(f, look),
        "editor" => editor::draw(f, look),
        "slides" => slides::draw(f, look),
        "deck" => deck::draw(f, look),
        "rail" => rail::draw(f, look),
        "checks" => checks::draw(f, look),
        "range" => range::draw(f, look),
        _ => draw_controls(f, look),
    }
}

/// The sheets in the terminal, scrolled when taller than it, on the library's runtime.
struct Gallery {
    look: Look,
    sheet: usize,
    theme: usize,
    scheme: Scheme,
    ascii: bool,
    depth: Depth,
    mouse: bool,
    scroll: u16,
    /// The scroll's end and a page's rows, from the last frame.
    max_scroll: u16,
    page: u16,
}

impl Gallery {
    fn relook(&mut self) {
        let mut look =
            Look::new(sokkel_tui::tokens::themes()[self.theme], self.scheme).expect("a theme the contract has");
        if self.ascii {
            look = look.with_charset(Charset::Ascii);
        }
        look = look.with_depth(self.depth);
        self.look = look;
    }
}

impl sokkel_tui::app::Program for Gallery {
    fn look(&self) -> &Look {
        &self.look
    }

    fn mouse(&self) -> bool {
        self.mouse
    }

    fn draw(&mut self, f: &mut Frame) {
        use sokkel_tui::{Fact, NoteTone, StatusLine};
        let area = f.area();
        let (name, tall, narrow) = SHEETS[self.sheet];
        // The sheet, drawn whole off screen at the terminal's width: as tall as the list says, or
        // as it measures at a width between the two the list knows.
        let rows = if area.width >= 100 { tall } else { narrow };
        let rows = rows.max(measure(name, &self.look, area.width, 2 * tall.max(narrow)));
        let src = &render(name, &self.look, area.width, rows);
        let view = area.height.saturating_sub(1);
        self.max_scroll = rows.saturating_sub(view);
        self.page = area.height.saturating_sub(2).max(1);
        self.scroll = self.scroll.min(self.max_scroll);
        for y in 0..view.min(rows) {
            for x in 0..area.width {
                f.buffer_mut()[(x, y)] = src[(x, y + self.scroll)].clone();
            }
        }
        let foot = StatusLine::new(&self.look)
            .note(
                "← → sheets  t theme  s scheme  a ascii  c colors  m mouse  q quit",
                NoteTone::Plain,
            )
            .facts([
                Fact::labeled("mouse", if self.mouse { "on" } else { "off" }),
                Fact::labeled("sheet", name).code(),
                Fact::labeled("theme", self.look.theme()).code(),
                Fact::new(if self.scheme == Scheme::Dark { "dark" } else { "light" }),
            ]);
        f.render_widget(&foot, Rect::new(0, area.height.saturating_sub(1), area.width, 1));
    }

    fn key(&mut self, key: sokkel_tui::KeyPress) -> bool {
        use sokkel_tui::Key;
        let themes = sokkel_tui::tokens::themes().len();
        match key.key {
            Key::Char('q') | Key::Escape => return true,
            Key::Right | Key::Tab => {
                self.sheet = (self.sheet + 1) % SHEETS.len();
                self.scroll = 0;
            }
            Key::Left | Key::BackTab => {
                self.sheet = (self.sheet + SHEETS.len() - 1) % SHEETS.len();
                self.scroll = 0;
            }
            Key::Char('t') => self.theme = (self.theme + 1) % themes,
            Key::Char('T') => self.theme = (self.theme + themes - 1) % themes,
            Key::Char('s') => {
                self.scheme = if self.scheme == Scheme::Dark {
                    Scheme::Light
                } else {
                    Scheme::Dark
                }
            }
            Key::Char('a') => self.ascii = !self.ascii,
            Key::Char('c') => {
                self.depth = match self.depth {
                    Depth::TrueColor => Depth::Ansi256,
                    Depth::Ansi256 => Depth::Ansi16,
                    Depth::Ansi16 => Depth::None,
                    Depth::None => Depth::TrueColor,
                }
            }
            Key::Char('m') => self.mouse = !self.mouse,
            Key::Down => self.scroll = (self.scroll + 1).min(self.max_scroll),
            Key::Up => self.scroll = self.scroll.saturating_sub(1),
            Key::PageDown | Key::Char(' ') => self.scroll = (self.scroll + self.page).min(self.max_scroll),
            Key::PageUp => self.scroll = self.scroll.saturating_sub(self.page),
            Key::Home => self.scroll = 0,
            Key::End => self.scroll = self.max_scroll,
            _ => {}
        }
        self.relook();
        false
    }

    fn pointer(&mut self, p: sokkel_tui::Pointer) {
        use sokkel_tui::PointerKind;
        match p.kind {
            PointerKind::ScrollDown => self.scroll = (self.scroll + 3).min(self.max_scroll),
            PointerKind::ScrollUp => self.scroll = self.scroll.saturating_sub(3),
            _ => {}
        }
    }
}

fn view() -> std::io::Result<()> {
    let mut gallery = Gallery {
        look: Look::new("tidevann", Scheme::Dark).expect("tidevann"),
        sheet: 0,
        theme: 0,
        scheme: Scheme::Dark,
        ascii: false,
        depth: Depth::detect(),
        mouse: true,
        scroll: 0,
        max_scroll: 0,
        page: 1,
    };
    gallery.relook();
    sokkel_tui::app::run(&mut gallery)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 2 && args[1] == "sheets" {
        for (name, tall, narrow) in SHEETS {
            println!("{name} {tall} {narrow}");
        }
        return;
    }
    if args.len() == 1 {
        if let Err(e) = view() {
            eprintln!("parts: {e}");
            std::process::exit(1);
        }
        return;
    }
    if args.len() < 7 {
        eprintln!(
            "usage: cargo run --example 08_gallery -- <controls|page|table|cards|overlays|palette|values|simple|fields|content|ops|chat|map|filters|transit|calendar|video|charts|plots|dashboard|variables|kiosk|work|inspector|form|panes|tree|assets|dock|money> <theme> <light|dark> <cols> <rows> <out-without-extension> [ascii] [nocolor]"
        );
        std::process::exit(2);
    }
    let sheet = args[1].as_str();
    let scheme = if args[3] == "light" {
        Scheme::Light
    } else {
        Scheme::Dark
    };
    let mut look = Look::new(&args[2], scheme).unwrap_or_else(|| panic!("the contract has no theme {}", args[2]));
    if args[7..].iter().any(|a| a == "ascii") {
        look = look.with_charset(Charset::Ascii);
    }
    if args[7..].iter().any(|a| a == "nocolor") {
        look = look.with_depth(Depth::None);
    }
    if args[7..].iter().any(|a| a == "ansi16") {
        look = look.with_depth(Depth::Ansi16);
    }
    let (cols, rows): (u16, u16) = (args[4].parse().unwrap(), args[5].parse().unwrap());
    let mut term = Terminal::new(TestBackend::new(cols, rows)).unwrap();
    term.draw(|f| {
        draw_sheet(f, sheet, &look);
        look.finish(f.buffer_mut());
    })
    .unwrap();
    let buffer = term.backend().buffer();
    let plain = Look::new(&args[2], scheme).unwrap();
    std::fs::write(format!("{}.svg", args[6]), snapshot::svg_in(buffer, &plain)).unwrap();
    std::fs::write(format!("{}.txt", args[6]), snapshot::text(buffer)).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every sheet, in every theme, scheme and charset, draws at 120 and at 80 columns without
    /// panicking at the rows the list gives it, and draws nothing past them given more. A thread
    /// a sheet: a debug build draws slowly.
    #[test]
    fn every_sheet_fits_its_rows() {
        let short: Vec<String> = std::thread::scope(|s| {
            let sheets: Vec<_> = SHEETS
                .iter()
                .map(|&(name, tall, narrow)| {
                    s.spawn(move || {
                        let mut short = Vec::new();
                        for (cols, rows) in [(120, tall), (80, narrow)] {
                            let mut most = 0;
                            for theme in sokkel_tui::tokens::themes() {
                                for scheme in [Scheme::Dark, Scheme::Light] {
                                    for charset in [Charset::Unicode, Charset::Ascii] {
                                        let look = Look::new(theme, scheme).unwrap().with_charset(charset);
                                        render(name, &look, cols, rows);
                                        most = most.max(measure(name, &look, cols, 2 * rows));
                                    }
                                }
                            }
                            if most > rows {
                                short.push(format!(
                                    "{name} at {cols} columns draws {most} rows, the list gives it {rows}"
                                ));
                            }
                        }
                        short
                    })
                })
                .collect();
            sheets
                .into_iter()
                .flat_map(|t| t.join().expect("a sheet draws"))
                .collect()
        });
        assert!(short.is_empty(), "{}", short.join("\n"));
    }
}

//! 06: sokkel's frame around the runs table, run by the library's runtime: the rail, the top bar,
//! the status line, the drawer below md, the command palette (Ctrl+K) and the settings (`,`) with
//! the look and the frame in them, and the mouse. The example only gives its parts and its page;
//! everything the frame does is the library's (`app::run_shell`).
//!
//! Usage: cargo run --example 06_shell [-- light]
//! Keys: Ctrl+K the palette, `?` the shortcuts, `/` the search (it narrows the runs by job), `,`
//! the settings, `p` the side panel (its tabs and its edge are stops; a sheet below 120 columns;
//! the panel toggle in the window's top-right corner, a stop after the top bar's, and Details in
//! the rail are presses that do the same, Details pressed while the panel is open; from 120 up to
//! 150 columns the open panel narrows the rail to its icons, its mark widening it again; below 90
//! its tabs stand in a strip at the foot in the toggle's place, a tab raising the panel as a sheet),
//! `b` the rail's body (saved views, behind its back row), `,` and `.` on a project in the rail move
//! it a place up and down (elsewhere `,` is the settings), Run log at the rail's foot opens the
//! panel on its log, the panel head's add opens a note tab (closable) and its more button the
//! panel's menu, `m` steps the rail's mode (as the app holds it, narrowed to its icons, hidden
//! behind the menu button at every width, none), `f` pauses the live feed and starts it again (paused,
//! there is nothing live to report, so the frame has no foot: the content reaches the window's
//! bottom edge, the account stays at the rail's foot, and the page keeps its place and its focus),
//! Escape closes what is open; the mouse
//! on the rail's
//! collapse, its entries, the menu button below md (90 columns: resize the terminal), the palette
//! button. Ctrl+Q quits.
//!
//! With arguments it writes one frame out as SVG and text, cell for cell, for `make specimens`:
//! cargo run --example 06_shell -- <theme> <light|dark> <cols> <rows> <out-without-extension> [collapsed] [drawer] [compact] [strip] [icons] [body] [panel] [tabs] [hidden] [norail] [nofoot] [ansi16] [ascii] [nocolor]
//! (`tabs`: the panel's strip at the foot below md, panelStrip; the interactive run has it.
//! `icons`: the strip without its labels. `hidden` and `norail`: railMode hidden and none.
//! `nofoot`: the live feed paused, a frame with no foot.)

use ratatui::{Frame, layout::Rect};
use sokkel_tui::app::{self, Chrome, Cx, Flow, ShellApp};
use sokkel_tui::cells::Width;
use sokkel_tui::{
    Align, Button, ButtonVariant, Cell, Charset, Column, ColumnWidth, Density, Depth, DetailPane, Fact,
    Item as PopupItem, Key, KeyPress, Look, NoteTone, PageHeader, PaneSection, PanelTab, PopupRow, Rail, RailBody,
    RailEntry, RailFoot, RailFootItem, RailGroup, RailMode, RailMove, RailView, Row, RowTone, Scheme, Setting,
    SettingsSection, SortDir, StatusLine, Table, TableState, TextRole, TopBar, snapshot,
};

struct RunRow {
    job: &'static str,
    state: &'static str,
    by: Option<&'static str>,
    project: &'static str,
    started: &'static str,
    took: Option<&'static str>,
}

#[rustfmt::skip]
const RUNS: &[RunRow] = &[
    RunRow { job: "nightly-export", state: "running", by: Some("ada"), project: "harbor", started: "12:04", took: None },
    RunRow { job: "sync-inventory", state: "failed", by: Some("grace"), project: "juniper", started: "11:58", took: Some("2m 41s") },
    RunRow { job: "rebuild-index", state: "succeeded", by: Some("linus"), project: "larkspur", started: "11:40", took: Some("14m 02s") },
    RunRow { job: "send-digest", state: "queued", by: None, project: "harbor", started: "11:39", took: None },
    RunRow { job: "import-orders", state: "succeeded", by: Some("margaret"), project: "juniper", started: "11:12", took: Some("48s") },
    RunRow { job: "nightly-export", state: "succeeded", by: Some("ada"), project: "harbor", started: "10:04", took: Some("6m 19s") },
    RunRow { job: "sync-inventory", state: "cancelled", by: Some("grace"), project: "juniper", started: "09:58", took: Some("1m 03s") },
    RunRow { job: "rebuild-index", state: "succeeded", by: Some("linus"), project: "larkspur", started: "09:40", took: Some("13m 55s") },
    RunRow { job: "send-digest", state: "waiting", by: Some("margaret"), project: "harbor", started: "09:39", took: None },
    RunRow { job: "import-orders", state: "succeeded", by: Some("ada"), project: "juniper", started: "09:12", took: Some("51s") },
    RunRow { job: "nightly-export", state: "succeeded", by: Some("ada"), project: "harbor", started: "08:04", took: Some("6m 02s") },
    RunRow { job: "sync-inventory", state: "succeeded", by: Some("grace"), project: "juniper", started: "07:58", took: Some("2m 12s") },
];

const SELECTED: usize = 1;

/// The rail's forms, a setting: the full rail, the strip of icons over short labels, or the strip
/// of icons alone.
const NAVIGATION: [&str; 3] = ["Full", "Strip", "Icons"];

/// The Details entry: a press that opens the side panel beside the runs, pressed while it is open.
const DETAILS: (usize, usize) = (0, 7);

/// Each project's menu, from its more button at the row's end (`actions`).
fn project_menu() -> Vec<sokkel_tui::popup::PopupRow> {
    use sokkel_tui::popup::{Item, PopupRow};
    vec![
        PopupRow::Item(Item::new("Run all jobs")),
        PopupRow::Item(Item::new("Rename")),
        PopupRow::Separator,
        PopupRow::Item(Item::new("Archive").destructive()),
    ]
}

fn rail<'a>(
    look: &'a Look,
    collapsed: bool,
    hosts_open: bool,
    strip: Option<bool>,
    panel: bool,
    moves: &[RailMove],
) -> Rail<'a> {
    let details = RailEntry::new("Details").icon("◫").press();
    // The mark and the name, or a strip's tile, link to the runs, the app's home.
    let rail = Rail::new(look, "T", "Tidevann").home("runs");
    let rail = match strip {
        Some(labels) => rail.strip().labels(labels),
        None => rail,
    };
    rail.groups([
        RailGroup::new(
            Some("Workspace"),
            [
                RailEntry::new("Runs").icon("▶").count("1,200").active(),
                RailEntry::new("Jobs").icon("◆").count("5"),
                RailEntry::new("Schedules")
                    .icon("◷")
                    .description("Every job's next run"),
                RailEntry::new("Hosts").icon("▣").parent(hosts_open),
                RailEntry::new("api.example.org").child(),
                RailEntry::new("harbor.example.org").child(),
                RailEntry::new("juniper.example.org, read replica").child(),
                if panel { details.active() } else { details },
            ],
        ),
        // The projects are put in order by the reader: `,` and `.` move one a place.
        moves.iter().fold(
            RailGroup::new(
                Some("Projects"),
                [
                    RailEntry::new("harbor").icon("●").actions(project_menu()),
                    RailEntry::new("juniper").icon("●").actions(project_menu()),
                    RailEntry::new("larkspur").icon("●").actions(project_menu()),
                ],
            )
            .reorder(),
            |mut group, m| {
                group.apply(m);
                group
            },
        ),
    ])
    // As wide as its longest label needs, up to maxSize.
    .fit()
    .collapsed(collapsed, true)
    // The foot's items stack up from the account's row.
    .foot_items([RailFootItem::new("≡", "Run log")])
    .foot(RailFoot {
        letter: "a".into(),
        color: "kind-violet".into(),
        name: "ada".into(),
    })
}

/// The runs page in sokkel's frame, narrowed by the top bar's search.
#[derive(Default)]
struct Runs {
    query: String,
    /// Hosts folded open in the rail.
    hosts_open: bool,
    /// The rail drawn as a strip (the Navigation setting), and without its labels.
    strip: bool,
    icons: bool,
    /// The rail holds its body (saved views), shown as `view` says.
    body: bool,
    view: RailView,
    /// The side panel open, and its shown tab.
    panel: bool,
    tab: usize,
    /// Below md the panel's tabs stand in a strip at the foot (panelStrip).
    tabs: bool,
    /// The moves the reader made among the projects, in order.
    moves: Vec<RailMove>,
    /// The note tabs the panel's add opened, by their number.
    notes: Vec<usize>,
    /// How the frame draws the rail (`m` steps it).
    rail_mode: RailMode,
    /// The live feed paused (`f`): nothing live to report, so no status line.
    paused: bool,
}

impl ShellApp for Runs {
    fn id(&self) -> Option<&str> {
        Some("tidevann")
    }

    fn chrome<'a>(&'a self, look: &'a Look) -> Chrome<'a> {
        Chrome {
            rail: rail(
                look,
                false,
                self.hosts_open,
                self.strip.then_some(!self.icons),
                self.panel,
                &self.moves,
            )
            .body(self.body.then(|| RailBody::new().title("Saved views")), self.view),
            top: TopBar::new(look).trail(["Tidevann", "Runs"]).search(""),
            foot: (!self.paused).then(|| {
                StatusLine::new(look).note("Live", NoteTone::Live).live(true).facts([
                    Fact::labeled("host", "api.example.org").code(),
                    Fact::new("Updated 12s ago"),
                ])
            }),
        }
    }

    fn rail_mode(&self) -> RailMode {
        self.rail_mode
    }

    fn page(&mut self, f: &mut Frame, page: Rect, cx: &mut Cx) {
        let look = cx.look;
        let narrow = Width::of(f.area()) == Width::Narrow;
        let header = PageHeader::new(look, "Runs").count("1,200 runs").actions([
            Button::new(look, "Filter").variant(ButtonVariant::Secondary),
            Button::new(look, "New"),
        ]);
        let hh = header.height(page.width);
        f.render_widget(&header, Rect { height: hh, ..page });
        let gap = 1 + u16::from(look.density() == Density::Regular);
        let table = Rect {
            y: page.y + hh + gap - 1,
            height: page.height.saturating_sub(hh + gap - 1),
            ..page
        };
        draw_table(f, look, table, narrow, &self.query);
    }

    /// A press on Hosts folds its hosts open or shut, one on Details opens or closes the side
    /// panel; a place chosen brings the body back.
    fn entry(&mut self, group: usize, entry: usize) {
        if (group, entry) == (0, 3) {
            self.hosts_open = !self.hosts_open;
        }
        if (group, entry) == DETAILS {
            self.panel = !self.panel;
            return;
        }
        self.view = RailView::Body;
    }

    /// `p` opens and closes the side panel, `b` gives the rail its body.
    fn key(&mut self, key: KeyPress, _cx: &mut Cx) -> Flow {
        if key.is(Key::Char('p')) {
            self.panel = !self.panel;
            return Flow::Handled;
        }
        if key.is(Key::Char('f')) {
            self.paused = !self.paused;
            return Flow::Handled;
        }
        if key.is(Key::Char('b')) {
            self.body = !self.body;
            self.view = RailView::Body;
            return Flow::Handled;
        }
        if key.is(Key::Char('m')) {
            self.rail_mode = match self.rail_mode {
                RailMode::App => RailMode::Collapsed,
                RailMode::Collapsed => RailMode::Hidden,
                RailMode::Hidden => RailMode::None,
                _ => RailMode::App,
            };
            return Flow::Handled;
        }
        Flow::Ignored
    }

    /// The rail's body: the saved views, one to a row.
    fn rail_body(&mut self, f: &mut Frame, area: Rect, cx: &mut Cx) {
        let style = TextRole::Body.style(cx.look).fg(cx.look.token("sidebar-foreground"));
        for (k, view) in ["Failed this week", "harbor, by ada", "Slow runs"].iter().enumerate() {
            if (k as u16) < area.height {
                f.buffer_mut().set_stringn(
                    area.x,
                    area.y + k as u16,
                    format!("▸ {view}"),
                    area.width as usize,
                    style,
                );
            }
        }
    }

    /// Hosts folded or unfolded from the keyboard (ArrowRight, ArrowLeft).
    fn fold(&mut self, group: usize, entry: usize) {
        if (group, entry) == (0, 3) {
            self.hosts_open = !self.hosts_open;
        }
    }

    /// A project's menu row chosen: the side panel opens on its details.
    fn rail_action(&mut self, _group: usize, _entry: usize, _row: usize, _sub: Option<usize>) {
        self.tab = 0;
        self.panel = true;
    }

    /// A project moved a place in the rail.
    fn reorder(&mut self, m: RailMove) {
        self.moves.push(m);
    }

    /// Run log at the rail's foot opens the side panel on its log.
    fn foot_item(&mut self, _item: usize) {
        self.tab = 1;
        self.panel = true;
    }

    fn rail_view(&mut self, view: RailView) {
        self.view = view;
    }

    fn panel_width(&self) -> Option<u16> {
        self.panel.then_some(42)
    }

    fn panel_tabs(&self) -> Vec<PanelTab> {
        let mut tabs = vec![
            PanelTab::new("run", "Run").icon("▶"),
            PanelTab::new("log", "Log").icon("≡"),
        ];
        tabs.extend(self.notes.iter().map(|n| {
            PanelTab::new(format!("note-{n}"), format!("Note {n}"))
                .icon("✎")
                .closable(true)
        }));
        tabs
    }

    /// The head's add opens a note tab, and shows it.
    fn panel_add(&self) -> bool {
        true
    }

    fn add_panel_tab(&mut self) {
        let n = self.notes.iter().max().map_or(1, |n| n + 1);
        self.notes.push(n);
        self.tab = 1 + self.notes.len();
    }

    fn remove_panel_tab(&mut self, tab: usize) {
        if tab >= 2 && tab - 2 < self.notes.len() {
            self.notes.remove(tab - 2);
            self.tab = self.tab.min(1 + self.notes.len());
        }
    }

    /// The panel's menu, behind the more button.
    fn panel_menu(&self) -> Vec<PopupRow> {
        vec![
            PopupItem::new("Show the log").into(),
            PopupItem::new("Close the notes").disabled(self.notes.is_empty()).into(),
        ]
    }

    fn panel_menu_row(&mut self, row: usize, _sub: Option<usize>) {
        match row {
            0 => self.tab = 1,
            _ => {
                self.notes.clear();
                self.tab = self.tab.min(1);
            }
        }
    }

    fn panel_tab(&self) -> usize {
        self.tab
    }

    fn show_panel_tab(&mut self, tab: usize) {
        self.tab = tab;
    }

    fn close_panel(&mut self) {
        self.panel = false;
    }

    /// The panel toggle in the window's top-right corner shows and hides the side panel too.
    fn panel_toggle(&self) -> bool {
        true
    }

    fn open_panel(&mut self) {
        self.panel = true;
    }

    fn panel_strip(&self) -> bool {
        self.tabs
    }

    fn panel(&mut self, f: &mut Frame, area: Rect, cx: &mut Cx) {
        let pane = if self.tab == 0 {
            DetailPane::new(cx.look).sections([
                PaneSection::new("Run").summary("grace started it by hand.").facts([
                    ("Job", Some("sync-inventory")),
                    ("Took", Some("2m 41s")),
                    ("Retried", None),
                ]),
                PaneSection::new("Host").facts([("Host", Some("juniper.example.org"))]),
            ])
        } else {
            DetailPane::new(cx.look).sections([PaneSection::new("Log")
                .actions(["Clear"])
                .wide_fact("Last line", Some("juniper.example.org answered 502 after 30s"))])
        };
        f.render_widget(&pane, area);
    }

    fn search(&mut self, query: &str) {
        self.query = query.to_lowercase();
    }

    /// The runs table needs 69 columns before its rows turn into cards: the rail gives way.
    fn page_width(&self) -> Option<u16> {
        Some(69)
    }

    fn settings(&self, _look: &Look) -> Vec<SettingsSection> {
        vec![
            SettingsSection::new(
                "navigation",
                "Navigation",
                [Setting::new("navigation", "Navigation", 0)
                    .description("The rail in full, a strip of icons over short labels, or of icons alone.")
                    .choice(NAVIGATION, usize::from(self.strip) + usize::from(self.icons))],
            )
            .icon("▤")
            .no_reset(),
        ]
    }

    fn chose(&mut self, id: &str, option: usize) {
        if id == "navigation" {
            self.strip = option >= 1;
            self.icons = option == 2;
        }
    }
}

fn draw_table(f: &mut Frame, look: &Look, area: Rect, narrow: bool, query: &str) {
    // The table, from the core: the runs, sorted by when they started, the failed run's row in the
    // critical tone and the selected one active, as keyboard focus left it.
    let mut columns = vec![
        Column::new("Job").width(ColumnWidth::Fill(3)).sortable(),
        Column::new("State").sortable(),
        Column::new(if narrow { "By" } else { "Started by" }).sortable(),
    ];
    if !narrow {
        columns.push(Column::new("Project").width(ColumnWidth::Fill(2)).sortable());
    }
    columns.push(Column::new("Started").sortable());
    columns.push(Column::new("Took").align(Align::End));
    let rows: Vec<Row> = RUNS
        .iter()
        .filter(|r| r.job.contains(query))
        .map(|r| {
            let mut cells = vec![Cell::text(r.job), Cell::status(r.state), Cell::maybe(r.by)];
            if !narrow {
                cells.push(Cell::text(r.project));
            }
            cells.push(Cell::text(r.started));
            cells.push(Cell::maybe(r.took));
            let tone = if r.state == "failed" {
                RowTone::Critical
            } else {
                RowTone::Plain
            };
            Row::new(cells).tone(tone)
        })
        .collect();
    let started = columns.len() - 2;
    let table = Table::new(look, &columns, &rows).focused(true).total(1200);
    let mut state = TableState::default().sorted_by(started, SortDir::Descending);
    state.active = SELECTED;
    f.render_stateful_widget(&table, area, &mut state);
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        let runs = Runs {
            tabs: true,
            ..Runs::default()
        };
        return app::run_shell(runs, app::look_from_args("tidevann"));
    }
    let scheme = if args[2] == "light" {
        Scheme::Light
    } else {
        Scheme::Dark
    };
    let flag = |f: &str| args[6..].iter().any(|a| a == f);
    let mut look = Look::new(&args[1], scheme).unwrap_or_else(|| panic!("the contract has no theme {}", args[1]));
    if flag("compact") {
        look = look.with_density(Density::Compact);
    }
    if flag("ansi16") {
        look = look.with_depth(Depth::Ansi16);
    }
    if flag("ascii") {
        look = look.with_charset(Charset::Ascii);
    }
    if flag("nocolor") {
        look = look.with_depth(Depth::None);
    }
    let (cols, rows): (u16, u16) = (args[3].parse().unwrap(), args[4].parse().unwrap());
    let (collapsed, drawer) = (flag("collapsed"), flag("drawer"));
    let runs = Runs {
        strip: flag("strip") || flag("icons"),
        icons: flag("icons"),
        body: flag("body"),
        panel: flag("panel"),
        tabs: flag("tabs"),
        paused: flag("nofoot"),
        rail_mode: if flag("norail") {
            RailMode::None
        } else if flag("hidden") {
            RailMode::Hidden
        } else {
            RailMode::App
        },
        ..Runs::default()
    };
    let buffer = &app::shot(
        runs,
        look.clone(),
        (cols, rows),
        |shell| {
            shell.collapsed = collapsed;
            shell.drawer = drawer;
        },
        &[],
    );
    std::fs::write(
        format!("{}.svg", args[5]),
        snapshot::svg_in(buffer, &Look::new(&args[1], scheme).unwrap()),
    )?;
    std::fs::write(format!("{}.txt", args[5]), snapshot::text(buffer))?;
    Ok(())
}

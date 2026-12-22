//! 09: a dashboard in sokkel's frame. Tidevann's overview: stat tiles (a reading inked or filled
//! by its threshold, a change against yesterday, a sparkline, a meter toward a target), and panels
//! in their states: hosts as a table, a panel still loading, one that failed with Retry, one with
//! nothing for its range, and one not up to date. The readings move while it runs. Narrow the
//! terminal to see the spans give way.
//!
//! Usage: cargo run --example 09_dashboard [-- light] [-- [arrange] [hover] --frame <cols> <rows> <out> [keys...]]
//! Keys: the runtime's (Ctrl+K, `,`, `?`, Tab); `r` retries the failed panel; `d` drops the connection
//! and brings it back (a banner, the panels marked stale); `t` opens the token prompt (a secret
//! field; an empty token is turned down); `x`, or a press on its expand tool, expands Runs per hour
//! over the page; the header's Edit (or `a`) arranges the panels under the tiles in a draft, Reset,
//! Cancel and Done in its place: each panel in its dashed outline, a grip, a size menu and remove
//! in each head, configure on Hosts too, Tab reaching them: `,` and `.` or the arrows on a grip move
//! its panel a place, Enter or Space on it pick the panel up to carry by the arrows (Enter or Space
//! put it down, Escape back), a press and a drag on it carry the panel over the others, Enter on
//! the size button opens the widths the grid offers, Enter on remove takes the panel away. The
//! palette of widgets over the panels adds one at the end on Enter or a press, or where it is
//! carried by Space and the arrows, or dragged onto the panels or the end; Done keeps the edits,
//! Cancel throws them away, Reset (and the command palette's Reset the layout) puts the panels as
//! they come. The wheel, PageUp and PageDown scroll the page. Ctrl+Q quits.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;
use sokkel_tui::app::{self, Chrome, Cx, Flow, Ran, ShellApp};
use sokkel_tui::dashboard::{arranged_drag, arranged_step, grid};
use sokkel_tui::dashboard_arrange::{aim_line, arranged_aim, place_outline};
use sokkel_tui::{
    Aim, ArrangeCarry, ArrangeCarryEvent, ArrangeEditWords, ArrangeWords, Arranged, BannerTone, ButtonSize, Carried,
    Cell, ChartLine, ColorMode, Column, ColumnWidth, Command, CommandGroup, DashboardEdit, DashboardPanel, EditAction,
    EndZone, Fact, FocusId, Item, Key, KeyPress, Legend, Look, MenuEvent, MenuState, NoteTone, PageHeader,
    PaletteWidget, PanelEvent, PanelRead, PanelTool, Pointer, PointerKind, Prompt, PromptEvent, PromptState, Rail,
    RailEntry, RailFoot, RailGroup, Row, RowTone, Scheme, Series, Span, StatPanel, StatusLine, StatusTone, Table,
    TableState, Threshold, TimeSeriesPanel, Tip, TopBar, WidgetPalette, WidgetPaletteEvent, snapshot,
};

/// The success rate's scale: critical below 95, warning below 99, good from 99.
fn success_scale() -> Vec<Threshold> {
    vec![
        Threshold::new(None, "critical"),
        Threshold::new(Some(95.0), "warning"),
        Threshold::new(Some(99.0), "good"),
    ]
}

/// The panels under the tiles, by their ids, in the order and widths they start in.
const PANELS: [(&str, Span); 7] = [
    ("hosts", Span::TwoThirds),
    ("latency", Span::Third),
    ("runs", Span::Full),
    ("queue", Span::Third),
    ("projects", Span::Third),
    ("cancelled", Span::Third),
    ("schedules", Span::Third),
];

/// An arranged panel's tools, in Tab order.
const TOOLS: [PanelTool; 4] = [
    PanelTool::Grip,
    PanelTool::Configure,
    PanelTool::Size,
    PanelTool::Remove,
];

/// The widths the grid offers its panels, the size menu's rows.
const OFFERED: [Span; 4] = [Span::Third, Span::Half, Span::TwoThirds, Span::Full];

/// The kinds of panel the palette offers: its id, label, icon and the width a new one starts at.
fn widgets(look: &Look) -> Vec<PaletteWidget> {
    let g = look.glyphs();
    vec![
        PaletteWidget::new("log", "Run log", g.menu, Span::Third),
        PaletteWidget::new("table", "Table", g.table, Span::Half),
        PaletteWidget::new("schedule", "Schedule", g.clock, Span::Third),
    ]
}

/// The panels a new dashboard starts with, as the edit mode keeps them.
fn panels() -> Vec<(String, Span)> {
    PANELS.iter().map(|(id, span)| (id.to_string(), *span)).collect()
}

/// A panel's title, by its id; a panel added from the palette by its widget's label.
fn title(id: &str) -> &'static str {
    match id.split('-').next().unwrap_or(id) {
        "log" => return "Run log",
        "table" => return "Table",
        "schedule" => return "Schedule",
        _ => {}
    }
    match id {
        "hosts" => "Hosts",
        "latency" => "p95 latency",
        "runs" => "Runs per hour",
        "queue" => "Queue by job",
        "projects" => "Runs by project",
        "cancelled" => "Cancelled runs",
        _ => "Schedules",
    }
}

/// A panel's rows, by its id.
fn rows(id: &str) -> u16 {
    match id {
        "hosts" | "latency" => 12,
        "runs" => 16,
        _ => 8,
    }
}

/// The focus of one of the header's edit buttons.
fn edit_id(action: EditAction) -> FocusId {
    FocusId::new("edit").child(action as u64)
}

/// The focus of one of the palette's widgets.
fn widget_id(k: usize) -> FocusId {
    FocusId::new("palette").child(k as u64)
}

/// The focus of one of a panel's arranged tools.
fn tool_id(panel: &str, tool: PanelTool) -> FocusId {
    FocusId::new(panel).child(TOOLS.iter().position(|t| *t == tool).unwrap_or(0) as u64)
}

struct Overview {
    now: u64,
    /// When the failed panel's retry started, while it reads again.
    retrying: Option<u64>,
    hosts: TableState,
    /// Where the failed panel stands, for a press on its Retry.
    failed_at: Rect,
    /// The connection to the daemon dropped: a banner says so, the panels keep what they last read.
    disconnected: bool,
    /// The token prompt while it is open, where it stands, and a token it turned down.
    prompt: Option<PromptState>,
    prompt_at: Rect,
    rejected: bool,
    /// A token being checked, since this time: the prompt's field busy meanwhile.
    checking: Option<(u64, String)>,
    /// The last check refused the token: the prompt says so.
    failed: bool,
    /// Runs per hour expanded over the page, and where it stands on the page.
    expanded: bool,
    runs_at: Rect,
    /// The panels under the tiles in the reader's order and widths.
    /// The layout in edit mode: the panels under the tiles in the reader's order and widths, kept,
    /// and while editing (the panels arranged: each head holds its grip, size and remove) a draft.
    edit: DashboardEdit<(String, Span)>,
    /// A panel or a widget carried by the keyboard, and where it lands.
    carry: Option<ArrangeCarry>,
    /// A widget carried by the pointer, and where it would land.
    dragged: Option<(usize, Option<Aim>)>,
    /// The palette's widget under the pointer.
    widget_hover: Option<usize>,
    /// Where the palette and the end were last drawn.
    palette_at: Rect,
    end_at: Option<Rect>,
    /// Where the header's edit buttons were last drawn.
    edit_at: Vec<(EditAction, Rect)>,
    /// Panels added from the palette, for their ids.
    added: usize,
    /// The header's edit button with keyboard focus, as last drawn.
    edit_focus: Option<EditAction>,
    /// Focus goes to the first grip on the first frame (`arrange`).
    start_on_grip: bool,
    /// The arranged tool with keyboard focus, as last drawn.
    focused: Option<(String, PanelTool)>,
    /// A grip held by a press, by its panel.
    held: Option<String>,
    /// The arranged tool under the pointer.
    hovered: Option<(String, PanelTool)>,
    /// A panel's size menu while it is open, and where its button stands.
    sizing: Option<(String, MenuState, Rect)>,
    /// Where each panel was last drawn, in the layout's order.
    panel_at: Vec<Rect>,
    /// What the last move said, until the next key; else the focused tool's name.
    said: Option<String>,
    tip: Option<String>,
}

impl Overview {
    /// A reading that moves with time: `base` plus a slow wave.
    fn wave(&self, base: f64, swing: f64, phase: f64) -> f64 {
        base + swing * ((self.now as f64 / 1500.0) + phase).sin()
    }

    /// The page's head, its edit buttons its actions: Edit, or Reset, Cancel and Done.
    fn header<'a>(&self, look: &'a Look) -> PageHeader<'a> {
        let words = ArrangeEditWords::default();
        let buttons = self
            .edit
            .actions(look, ButtonSize::Sm, &words)
            .into_iter()
            .map(|(action, b)| b.focused(self.edit_focus == Some(action)));
        PageHeader::new(look, "Overview")
            .description("Every job's runs today, and the hosts they run on.")
            .actions(buttons)
    }

    /// Whether the panels are being arranged: while editing.
    fn arranging(&self) -> bool {
        self.edit.editing()
    }

    /// The palette over the panels while arranging.
    fn palette<'a>(&self, look: &'a Look, focus: Option<usize>) -> WidgetPalette<'a> {
        WidgetPalette::new(look, widgets(look))
            .focus(focus)
            .hover(self.widget_hover)
    }

    /// The layout drawn: the draft while editing.
    fn layout(&self) -> &[(String, Span)] {
        self.edit.layout()
    }

    /// The place of a panel in the layout, by its id.
    fn place(&self, id: &str) -> Option<usize> {
        self.layout().iter().position(|(k, _)| k == id)
    }

    /// Add a panel of the palette's widget `k` at `at`, focus on its grip.
    fn add(&mut self, look: &Look, k: usize, at: usize, cx: &mut Cx) {
        let Some(w) = widgets(look).into_iter().nth(k) else {
            return;
        };
        self.added += 1;
        let id = format!("{}-{}", w.id, self.added);
        let layout = self.edit.layout_mut();
        let at = at.min(layout.len());
        layout.insert(at, (id.clone(), w.span));
        cx.focus.set(tool_id(&id, PanelTool::Grip));
    }

    /// Where a carried panel or widget lands, by the keyboard or the pointer.
    fn aim(&self) -> Option<Aim> {
        let len = self.layout().len();
        self.carry
            .and_then(|c| c.aim(len))
            .or_else(|| self.dragged.and_then(|(_, aim)| aim))
    }

    /// One of the header's edit buttons pressed: Edit starts a draft; Done keeps it (an app would
    /// save what it gives back here); Cancel throws it away; Reset puts the panels as they come.
    fn press_edit(&mut self, action: EditAction, cx: &mut Cx) {
        let _saved = self.edit.press(action);
        if matches!(action, EditAction::Done | EditAction::Cancel) {
            self.carry = None;
            self.dragged = None;
            cx.focus.set(edit_id(EditAction::Edit));
        } else if action == EditAction::Edit {
            cx.focus.set(edit_id(EditAction::Done));
        }
    }

    fn tiles<'a>(&self, look: &'a Look) -> Vec<StatPanel<'a>> {
        let success = self.wave(98.7, 1.2, 0.0);
        let latency = self.wave(412.0, 60.0, 1.0);
        vec![
            StatPanel::new(look, "Runs today", Some(self.wave(1284.0, 20.0, 2.0).round()))
                .delta(6.2, "vs yesterday", true)
                .sparkline(self.trend(1200.0, 80.0)),
            StatPanel::new(look, "Success rate", Some(success))
                .unit("%")
                .decimals(1)
                .thresholds(success_scale())
                .target(99.5, Some((90.0, 100.0))),
            StatPanel::new(look, "Failed", Some(3.0))
                .color("critical")
                .color_mode(ColorMode::Background)
                .note("sync-inventory twice"),
            StatPanel::new(look, "p95 latency", Some(latency.round()))
                .unit("ms")
                .delta(-4.0, "vs yesterday", false)
                .sparkline(self.trend(410.0, 50.0)),
            StatPanel::new(look, "Queued", Some(12.0)).note("send-digest waits on harbor"),
            StatPanel::new(look, "Disk on harbor", None).stale("since 11:58"),
        ]
    }

    /// The tiles, then the panels under them, by their spans and rows, in a grid `width` wide: a
    /// row of tiles as tall as its tallest, a change that drops under its title counted.
    fn spans(&self, look: &Look, width: u16) -> Vec<(Span, u16)> {
        let tiles = self.tiles(look);
        let tile_w = ((width + 1) * Span::Sixth.columns(width) / 12).saturating_sub(1);
        let th = tiles.iter().map(|t| t.height_at(tile_w)).max().unwrap_or(6);
        let mut spans: Vec<(Span, u16)> = tiles.iter().map(|_| (Span::Sixth, th)).collect();
        spans.extend(self.layout().iter().map(|(id, span)| (*span, rows(id))));
        spans
    }

    /// A panel's frame as the reader arranges it: while arranging, its grip, size and remove in
    /// its head (and configure on hosts, the one panel here the app configures), the focused one
    /// ringed, a held grip lit, the one under the pointer on its hover paint.
    fn dressed<'a>(&self, id: &str, p: DashboardPanel<'a>) -> DashboardPanel<'a> {
        let Some(span) = self.layout().iter().find(|(k, _)| k == id).map(|(_, s)| *s) else {
            return p;
        };
        if !self.arranging() {
            return p;
        }
        let focus = self.focused.as_ref().filter(|(k, _)| k == id).map(|(_, t)| *t);
        let hover = self.hovered.as_ref().filter(|(k, _)| k == id).map(|(_, t)| *t);
        let carried =
            matches!(self.carry, Some(ArrangeCarry { what: Carried::Panel(f), .. }) if self.place(id) == Some(f));
        let tools = Arranged::new(span)
            .spans(OFFERED)
            .configurable(id == "hosts")
            .held(self.held.as_deref() == Some(id) || carried);
        p.arranged(tools).focus(focus).hover(hover)
    }

    /// The bare frame of a panel by its id, for its tools' keys and presses.
    fn frame_of<'a>(&self, look: &'a Look, id: &str) -> DashboardPanel<'a> {
        self.dressed(id, DashboardPanel::new(look, title(id)))
    }

    /// Answer a key on one of the arranged tools.
    fn arranged_key(&mut self, id: &str, tool: PanelTool, key: KeyPress, cx: &mut Cx) -> Flow {
        let panel = self.frame_of(cx.look, id);
        let Some(from) = self.place(id) else {
            return Flow::Ignored;
        };
        let len = self.layout().len();
        match panel.key(tool, key) {
            PanelEvent::Move { later } => {
                if let Some(to) = arranged_step(from, later, len) {
                    sokkel_tui::move_item(self.edit.layout_mut(), from, to);
                    self.said = Some(ArrangeWords::default().moved(title(id), to + 1, len));
                }
                Flow::Handled
            }
            PanelEvent::Lift => {
                self.carry = Some(ArrangeCarry::panel(from));
                Flow::Handled
            }
            PanelEvent::Size => {
                let highlight = panel.size_row();
                let at = self
                    .panel_at
                    .get(from)
                    .and_then(|r| panel.layout(*r).size)
                    .unwrap_or_default();
                let state = MenuState {
                    open: true,
                    highlight,
                    sub: None,
                };
                self.sizing = Some((id.to_string(), state, at));
                Flow::Handled
            }
            // The app's configure (its onConfigure): nothing here to configure.
            PanelEvent::Configure => Flow::Handled,
            PanelEvent::Remove => {
                self.edit.layout_mut().remove(from);
                // Focus goes on to the grip of the panel now in its place, else the one before.
                if let Some((next, _)) = self.layout().get(from).or_else(|| self.layout().last()) {
                    cx.focus.set(tool_id(next, PanelTool::Grip));
                }
                Flow::Handled
            }
            _ => Flow::Ignored,
        }
    }

    /// Runs per hour: succeeded and failed stacked, yesterday's total a dashed reference over
    /// them, with a legend table.
    fn runs_panel<'a>(&self, look: &'a Look) -> TimeSeriesPanel<'a> {
        let hours: Vec<String> = (0..24).map(|h| format!("{h:02}")).collect();
        let ok: Vec<f64> = (0..24)
            .map(|h| self.wave(50.0 + 2.0 * h as f64, 12.0, h as f64 / 3.0).round())
            .collect();
        let bad: Vec<f64> = (0..24)
            .map(|h| (self.wave(4.0, 3.0, h as f64).max(0.0)).round())
            .collect();
        TimeSeriesPanel::new(
            self.dressed(
                "runs",
                stale_if(
                    DashboardPanel::new(look, "Runs per hour")
                        .subtitle("today")
                        .expandable(true),
                    self.disconnected,
                ),
            ),
            hours,
        )
        .series([
            Series::new("succeeded", ok).color("good"),
            Series::new("failed", bad).color("critical"),
            Series::new("yesterday", (0..24).map(|h| 48.0 + 2.0 * h as f64)).dashed(),
        ])
        .stacked(true)
        .legend(Legend::Table)
    }

    /// Hosts, as a table in a flush panel.
    fn hosts(&mut self, f: &mut Frame, r: Rect, area: Rect, look: &Look) {
        let mut p = self.dressed(
            "hosts",
            DashboardPanel::new(look, "Hosts")
                .subtitle("last hour")
                .flush(true)
                .expandable(true)
                .menu(true),
        );
        if self.disconnected {
            p = p.stale("since 12:04");
        }
        (&p).render(r.intersection(area), f.buffer_mut());
        let body = p.layout(r).body;
        let columns = vec![
            Column::new("Host").width(ColumnWidth::Fill(2)),
            Column::new("State"),
            Column::new("Runs"),
            Column::new("p95"),
        ];
        // The hosts' health, in the words an operator expects, toned.
        let host = |name: &str, state: &str, runs: &str, p95: &str| {
            let tone = match state {
                "ok" => StatusTone::Good,
                "warn" => StatusTone::Warning,
                _ => StatusTone::Critical,
            };
            Row::new([
                Cell::text(name),
                Cell::toned(state, tone),
                Cell::text(runs),
                Cell::text(p95),
            ])
        };
        let rows = vec![
            host("api.example.org", "ok", "642", "388 ms"),
            host("harbor.example.org", "warn", "401", "430 ms"),
            host("juniper.example.org", "fail", "212", "—").tone(RowTone::Critical),
            host("larkspur.example.org", "ok", "29", "301 ms"),
        ];
        let table = Table::new(look, &columns, &rows).framed(false);
        f.render_stateful_widget(&table, body.intersection(area), &mut self.hosts);
    }

    /// Latency over the day, its area under the scale's steps.
    fn latency<'a>(&self, look: &'a Look) -> TimeSeriesPanel<'a> {
        let hours: Vec<String> = (0..24).map(|h| format!("{h:02}")).collect();
        let latency: Vec<f64> = (0..24)
            .map(|h| self.wave(380.0 + 8.0 * h as f64, 40.0, h as f64 / 2.0))
            .collect();
        let frame = DashboardPanel::new(look, "p95 latency").subtitle("today").menu_items([
            Item::new("Download CSV").into(),
            Item::new("Remove").destructive().into(),
        ]);
        TimeSeriesPanel::new(self.dressed("latency", stale_if(frame, self.disconnected)), hours)
            .series([Series::new("p95", latency)])
            .marks([ChartLine::new(9.0).label("release")])
            .thresholds([
                Threshold::new(None, "good"),
                Threshold::new(Some(450.0), "warning"),
                Threshold::new(Some(550.0), "critical"),
            ])
            .unit("ms")
            .legend(Legend::None)
    }

    /// The panels in their states: one loading, one failed (empty once retried), one with nothing
    /// for its range, one not up to date.
    fn state_panel<'a>(&self, look: &'a Look, id: &str, now: u64) -> DashboardPanel<'a> {
        let p = DashboardPanel::new(look, title(id));
        let p = match id {
            "queue" => p.subtitle("now").read(PanelRead::Loading(now + 300)),
            "projects" => p.subtitle("today").read(match self.retrying {
                Some(t) if now.saturating_sub(t) < 2500 => PanelRead::Loading(now.saturating_sub(t)),
                Some(_) => PanelRead::Empty,
                None => PanelRead::Failed(Some("harbor.example.org answered 502".into())),
            }),
            "cancelled" => p.subtitle("this week").read(PanelRead::Empty),
            // A panel added from the palette: nothing read for it yet.
            id if id.contains('-') => p.subtitle("today").read(PanelRead::Empty),
            _ => p.subtitle("next 24 hours").stale("since 11:58").foot("5 schedules"),
        };
        self.dressed(id, p)
    }

    /// How long the token has been checked, while it is.
    fn busy(&self) -> Option<u64> {
        self.checking.as_ref().map(|(t, _)| self.now.saturating_sub(*t))
    }

    /// What the token prompt's answer does: a token is checked, the prompt busy meanwhile (an
    /// empty one cannot be submitted: the prompt shuts Submit); Cancel closes it. It never
    /// reopens by itself.
    fn prompted(&mut self, event: PromptEvent, state: PromptState) {
        match event {
            PromptEvent::Submit(token) => {
                self.checking = Some((self.now, token));
                self.failed = false;
                self.prompt = Some(state);
            }
            PromptEvent::Cancel => self.checking = None,
            _ => self.prompt = Some(state),
        }
    }

    fn trend(&self, base: f64, swing: f64) -> Vec<f64> {
        (0..24)
            .map(|k| {
                base + swing * ((k as f64 / 3.0) + self.now as f64 / 4000.0).sin()
                    + (k as f64 * 0.7).cos() * swing / 3.0
            })
            .collect()
    }
}

impl ShellApp for Overview {
    fn id(&self) -> Option<&str> {
        Some("tidevann")
    }

    fn route(&self) -> String {
        "overview".into()
    }

    fn banner(&self) -> Option<(BannerTone, String)> {
        if self.rejected {
            return Some((
                BannerTone::Critical,
                "auth rejected by https://api.example.org: check the token value".into(),
            ));
        }
        self.disconnected.then(|| {
            (
                BannerTone::Critical,
                "disconnected from https://api.example.org: connection refused (os error 61)".into(),
            )
        })
    }

    /// Retry at the banner's end, as `r` does.
    fn banner_actions(&self) -> Vec<String> {
        vec!["Retry".into()]
    }

    fn banner_action(&mut self, _action: usize) {
        self.command("retry");
    }

    fn layer_open(&self) -> bool {
        self.prompt.is_some() || self.expanded || self.sizing.is_some()
    }

    fn layer_scrim(&self) -> bool {
        self.prompt.is_some() || self.expanded
    }

    fn layer(&mut self, f: &mut Frame, cx: &mut Cx) {
        if let Some((id, state, at)) = &self.sizing {
            self.frame_of(cx.look, id)
                .size_menu()
                .render(cx.window, *at, f.buffer_mut(), state);
        }
        if self.expanded {
            let r = DashboardPanel::expanded_area(cx.window);
            (&self.runs_panel(cx.look)).render(r, f.buffer_mut());
        }
        let (busy, failed) = (self.busy(), self.failed);
        let Some(state) = self.prompt.as_mut() else { return };
        let p = token_prompt(cx.look, cx.window, busy, failed);
        let r = p.area(cx.window, state);
        p.render(r, f.buffer_mut(), state);
        if let Some(at) = p.cursor_position(state) {
            f.set_cursor_position(at);
        }
        self.prompt_at = r;
    }

    fn paste(&mut self, text: &str, cx: &mut Cx) {
        let (busy, failed) = (self.busy(), self.failed);
        if let Some(state) = self.prompt.as_mut() {
            token_prompt(cx.look, cx.window, busy, failed).paste(state, text);
        }
    }

    fn chrome<'a>(&'a self, look: &'a Look) -> Chrome<'a> {
        Chrome {
            rail: Rail::new(look, "T", "Tidevann")
                .groups([
                    RailGroup::new(
                        Some("Workspace"),
                        [
                            RailEntry::new("Overview").icon("◫").active(),
                            RailEntry::new("Runs").icon("▶").count("1,284"),
                            RailEntry::new("Hosts").icon("▣").unread(),
                        ],
                    ),
                    RailGroup::new(
                        Some("Projects"),
                        [
                            RailEntry::new("harbor").icon("●").status(StatusTone::Good, "ok"),
                            RailEntry::new("juniper").icon("●").status(StatusTone::Critical, "fail"),
                            RailEntry::new("larkspur").icon("●").status(StatusTone::Warning, "warn"),
                        ],
                    ),
                ])
                .foot(RailFoot {
                    letter: "a".into(),
                    color: "kind-violet".into(),
                    name: "ada".into(),
                }),
            top: TopBar::new(look).trail(["Tidevann", "Overview"]),
            foot: if self.disconnected {
                StatusLine::new(look).note("Disconnected", NoteTone::Error)
            } else {
                StatusLine::new(look).note("Live", NoteTone::Live).live(true)
            }
            .tip(
                self.said
                    .clone()
                    .or_else(|| self.tip.clone())
                    .map(|words| Tip { words, shortcut: None }),
            )
            .facts([
                Fact::labeled("host", "api.example.org").code(),
                Fact::new("Updated just now"),
            ])
            .into(),
        }
    }

    fn page(&mut self, f: &mut Frame, page: Rect, cx: &mut Cx) {
        let look = cx.look;
        // The header's edit buttons with keyboard focus, and the palette's widget.
        self.edit_focus = self
            .edit
            .actions(look, ButtonSize::Sm, &ArrangeEditWords::default())
            .into_iter()
            .map(|(a, _)| a)
            .find(|a| cx.focus.ring(edit_id(*a)));
        let widget_focus = (0..widgets(look).len()).find(|k| cx.focus.ring(widget_id(*k)));
        let header = self.header(look);
        let hh = header.height(page.width);
        let head = Rect { height: hh, ..page };
        f.render_widget(&header, head);
        let hl = header.layout(head);
        let actions = self.edit.actions(look, ButtonSize::Sm, &ArrangeEditWords::default());
        self.edit_at = hl
            .actions
            .iter()
            .filter_map(|(k, r)| actions.get(*k).map(|(a, _)| (*a, *r)))
            .collect();
        for (a, r) in &self.edit_at {
            cx.focus.stop(edit_id(*a), *r);
        }
        let mut area = Rect {
            y: page.y + hh + 1,
            height: page.height.saturating_sub(hh + 1),
            ..page
        };

        // While arranging, the palette over the panels: its widgets are stops before them.
        if self.arranging() {
            let palette = self.palette(look, widget_focus);
            let ph = palette.height(area.width);
            self.palette_at = Rect { height: ph, ..area };
            palette.render(self.palette_at, f.buffer_mut());
            for (k, r) in palette.layout(self.palette_at).into_iter().enumerate() {
                cx.focus.stop(widget_id(k), r);
            }
            area.y += ph;
            area.height = area.height.saturating_sub(ph);
        }

        let tiles = self.tiles(look);
        let rects = grid(look, area, &self.spans(look, area.width));
        for (tile, r) in tiles.iter().zip(&rects) {
            tile.render(r.intersection(area), f.buffer_mut());
        }

        // The tool with keyboard focus, and what the status line says of it.
        let mut focused = None;
        if self.arranging() {
            for (id, _) in self.layout() {
                for tool in TOOLS {
                    if cx.focus.ring(tool_id(id, tool)) {
                        focused = Some((id.clone(), tool));
                    }
                }
            }
        }
        self.focused = focused;
        self.tip = self
            .focused
            .as_ref()
            .and_then(|(id, tool)| self.frame_of(look, id).tip(Some(*tool)))
            .or_else(|| widget_focus.and_then(|k| self.palette(look, None).tip(k)))
            .or_else(|| {
                let focus = self.edit_focus?;
                let (_, b) = actions.iter().find(|(a, _)| *a == focus)?;
                b.tip().map(|t| t.words)
            });

        // The panels under the tiles, in the reader's order.
        let panels = &rects[tiles.len()..];
        self.panel_at = panels.to_vec();
        let layout = self.layout().to_vec();
        for ((id, _), r) in layout.iter().zip(panels) {
            let r = *r;
            match id.as_str() {
                "hosts" => self.hosts(f, r, area, look),
                "latency" => (&self.latency(look)).render(r.intersection(area), f.buffer_mut()),
                "runs" => {
                    (&self.runs_panel(look)).render(r.intersection(area), f.buffer_mut());
                    self.runs_at = r;
                }
                id => {
                    let p = self.state_panel(look, id, cx.now);
                    (&p).render(r.intersection(area), f.buffer_mut());
                    if id == "projects" {
                        self.failed_at = r;
                    }
                }
            }
            // An arranged panel stands in its dashed outline, its tools stops in the layout's order.
            if self.arranging() {
                let carried = matches!(self.carry, Some(ArrangeCarry { what: Carried::Panel(f), .. }) if self.place(id) == Some(f));
                place_outline(look, f.buffer_mut(), r.intersection(area), carried);
                let l = self.frame_of(look, id).layout(r);
                for (tool, at) in TOOLS.into_iter().zip([l.grip, l.configure, l.size, l.remove]) {
                    if let Some(at) = at.filter(|at| area.contains(at.as_position())) {
                        cx.focus.stop(tool_id(id, tool), at);
                    }
                }
            }
        }

        // While arranging, the end after the last panel, and where a carried thing lands.
        self.end_at = None;
        if self.arranging() {
            let bottom = rects.iter().map(|r| r.bottom()).max().unwrap_or(area.y);
            let y = bottom + sokkel_tui::cells::by_density(look, 1, 0);
            let end = Rect::new(area.x, y, area.width, EndZone::ROWS);
            let aim = self.aim();
            EndZone::new(look)
                .aimed(aim == Some(Aim::End))
                .render(end.intersection(area), f.buffer_mut());
            self.end_at = Some(end);
            if let Some(aim) = aim {
                let panels = self.panel_at.clone();
                aim_line(look, f.buffer_mut(), &panels, aim);
            }
        }
        if self.start_on_grip {
            self.start_on_grip = false;
            if let Some((id, _)) = self.layout().first() {
                cx.focus.set(tool_id(id, PanelTool::Grip));
            }
        }
    }

    fn page_rows(&self, look: &Look, width: u16) -> Option<u16> {
        let hh = self.header(look).height(width);
        let palette = if self.arranging() {
            self.palette(look, None).height(width)
        } else {
            0
        };
        let area = Rect::new(0, hh + 1 + palette, width, 0);
        let end = if self.arranging() {
            sokkel_tui::cells::by_density(look, 1, 0) + EndZone::ROWS
        } else {
            0
        };
        grid(look, area, &self.spans(look, area.width))
            .iter()
            .map(|r| r.bottom() + end)
            .max()
    }

    fn commands(&self) -> Vec<CommandGroup> {
        vec![CommandGroup::new(
            "Overview",
            [
                Command::new("retry", "Retry the failed panel").icon("↻"),
                Command::new("arrange", "Arrange the panels"),
                Command::new("reset", "Reset the layout"),
            ],
        )]
    }

    fn command(&mut self, id: &str) -> Ran {
        match id {
            "retry" => self.retrying = Some(self.now),
            // Arrange edits the panels; again keeps the edits, as Done does.
            "arrange" if self.arranging() => {
                self.edit.done();
                self.carry = None;
            }
            "arrange" => self.edit.edit(),
            "reset" if self.arranging() => self.edit.reset(),
            "reset" => self.edit.change(panels()),
            _ => {}
        }
        Ran::Done
    }

    fn key(&mut self, key: KeyPress, cx: &mut Cx) -> Flow {
        // What the last move said stands until the next key.
        self.said = None;
        if let Some((id, mut state, at)) = self.sizing.take() {
            let panel = self.frame_of(cx.look, &id);
            match panel.size_menu().handle(&mut state, key) {
                MenuEvent::Action(row, None) => {
                    if let (Some(span), Some(entry)) = (
                        panel.size_at(row),
                        self.edit.layout_mut().iter_mut().find(|(k, _)| *k == id),
                    ) {
                        entry.1 = span;
                    }
                }
                MenuEvent::Closed => return Flow::Handled,
                _ => {}
            }
            if state.open {
                self.sizing = Some((id, state, at));
            }
            return Flow::Handled;
        }
        if self.expanded {
            if key.is(Key::Escape) {
                self.expanded = false;
            }
            return Flow::Handled;
        }
        if let Some(mut state) = self.prompt.take() {
            let event = token_prompt(cx.look, cx.window, self.busy(), self.failed).handle(&mut state, key);
            self.prompted(event, state);
            return Flow::Handled;
        }
        // A carried panel or widget takes the arrows, Space, Enter and Escape.
        if let Some(mut carry) = self.carry {
            let len = self.layout().len();
            match carry.key(key, len) {
                ArrangeCarryEvent::Moved => self.carry = Some(carry),
                ArrangeCarryEvent::Drop(to) => {
                    self.carry = None;
                    match carry.what {
                        Carried::Panel(from) => {
                            if let Some((id, _)) = self.layout().get(from).cloned() {
                                sokkel_tui::move_item(self.edit.layout_mut(), from, to);
                                self.said = Some(ArrangeWords::default().moved(title(&id), to + 1, len));
                            }
                        }
                        Carried::Widget(k) => self.add(cx.look, k, to, cx),
                    }
                }
                ArrangeCarryEvent::Back => self.carry = None,
                ArrangeCarryEvent::Ignored => self.carry = Some(carry),
            }
            return Flow::Handled;
        }
        // The header's edit buttons.
        if let Some(action) = [
            EditAction::Edit,
            EditAction::Reset,
            EditAction::Cancel,
            EditAction::Done,
        ]
        .into_iter()
        .find(|a| cx.focus.is(edit_id(*a)))
            && key.is_press()
        {
            self.press_edit(action, cx);
            return Flow::Handled;
        }
        // The palette's widgets: Enter adds at the end, Space picks one up.
        if self.arranging()
            && let Some(k) = (0..widgets(cx.look).len()).find(|k| cx.focus.is(widget_id(*k)))
        {
            match self.palette(cx.look, None).key(k, key) {
                WidgetPaletteEvent::Add(k) => {
                    let end = self.layout().len();
                    self.add(cx.look, k, end, cx);
                    return Flow::Handled;
                }
                WidgetPaletteEvent::Lift(k) => {
                    self.carry = Some(ArrangeCarry::widget(k, self.layout().len()));
                    return Flow::Handled;
                }
                WidgetPaletteEvent::Ignored => {}
            }
        }
        if let Some((id, tool)) = self.layout().iter().find_map(|(id, _)| {
            TOOLS
                .into_iter()
                .find(|t| self.arranging() && cx.focus.is(tool_id(id, *t)))
                .map(|t| (id.clone(), t))
        }) && self.arranged_key(&id, tool, key, cx) == Flow::Handled
        {
            return Flow::Handled;
        }
        if key.key == Key::Char('a') {
            self.command("arrange");
            return Flow::Handled;
        }
        if key.key == Key::Char('x') {
            self.expanded = true;
            return Flow::Handled;
        }
        if key.key == Key::Char('t') {
            self.prompt = Some(PromptState::default());
            return Flow::Handled;
        }
        if key.key == Key::Char('r') {
            self.command("retry");
            return Flow::Handled;
        }
        if key.key == Key::Char('d') {
            self.disconnected = !self.disconnected;
            return Flow::Handled;
        }
        Flow::Ignored
    }

    fn pointer(&mut self, p: Pointer, cx: &mut Cx) {
        // The size menu takes presses while it is open.
        if let Some((id, mut state, at)) = self.sizing.take() {
            let panel = self.frame_of(cx.look, &id);
            if let MenuEvent::Action(row, None) = panel.size_menu().pointer(&mut state, cx.window, at, p)
                && let Some(span) = panel.size_at(row)
                && let Some(entry) = self.edit.layout_mut().iter_mut().find(|(k, _)| *k == id)
            {
                entry.1 = span;
            }
            if state.open {
                self.sizing = Some((id, state, at));
            }
            return;
        }
        // The header's edit buttons.
        if p.kind == PointerKind::Press
            && self.prompt.is_none()
            && !self.expanded
            && let Some((action, _)) = self.edit_at.iter().find(|(_, r)| r.contains(p.at)).copied()
        {
            self.press_edit(action, cx);
            return;
        }
        // A press on a grip holds it; a drag carries its panel over the others, live. A press on
        // a widget holds it: let go on it adds it at the end, dragged it lands where it is let go.
        if self.arranging() && self.prompt.is_none() && !self.expanded {
            let palette = self.palette(cx.look, None);
            match p.kind {
                PointerKind::Press => {
                    if let Some(k) = palette.hit(self.palette_at, p.at) {
                        self.dragged = Some((k, None));
                        return;
                    }
                    let hit = self
                        .layout()
                        .iter()
                        .zip(&self.panel_at)
                        .find_map(|((id, _), r)| self.frame_of(cx.look, id).hit(*r, p.at).map(|t| (id.clone(), t)));
                    match hit {
                        Some((id, PanelTool::Grip)) => {
                            self.held = Some(id);
                            return;
                        }
                        Some((id, tool @ (PanelTool::Configure | PanelTool::Size | PanelTool::Remove))) => {
                            self.arranged_key(&id, tool, KeyPress::new(Key::Enter), cx);
                            return;
                        }
                        _ => {}
                    }
                }
                PointerKind::Drag => {
                    if let Some((k, _)) = self.dragged {
                        self.dragged = Some((k, arranged_aim(&self.panel_at, self.end_at, p.at)));
                        return;
                    }
                    if let Some(id) = self.held.clone() {
                        let len = self.layout().len();
                        if let Some((from, to)) = self
                            .place(&id)
                            .and_then(|f| arranged_drag(&self.panel_at, f, p.at).map(|t| (f, t)))
                        {
                            sokkel_tui::move_item(self.edit.layout_mut(), from, to);
                            self.said = Some(ArrangeWords::default().moved(title(&id), to + 1, len));
                        }
                        return;
                    }
                }
                PointerKind::Release if self.dragged.is_some() => {
                    let (k, aim) = self.dragged.take().expect("a widget held");
                    let len = self.layout().len();
                    match aim {
                        Some(aim) => self.add(cx.look, k, aim.index(len), cx),
                        // Let go where it was pressed: a press adds it at the end.
                        None if palette.hit(self.palette_at, p.at) == Some(k) => self.add(cx.look, k, len, cx),
                        None => {}
                    }
                    return;
                }
                PointerKind::Release if self.held.is_some() => {
                    self.held = None;
                    return;
                }
                // The tool under the pointer takes its hover paint, remove its destructive one; a
                // widget its hover ground.
                PointerKind::Move => {
                    self.widget_hover = palette.hit(self.palette_at, p.at);
                    self.hovered = self
                        .layout()
                        .iter()
                        .zip(&self.panel_at)
                        .find_map(|((id, _), r)| self.frame_of(cx.look, id).hit(*r, p.at).map(|t| (id.clone(), t)));
                }
                _ => {}
            }
        }
        // Expanded, a press outside it or on its expand tool closes it; on the page, the expand
        // tool opens it.
        if p.kind == PointerKind::Press {
            if self.expanded {
                let r = DashboardPanel::expanded_area(cx.window);
                let tool = self.runs_panel(cx.look).frame().hit(r, p.at);
                if !r.contains(p.at) || tool == Some(PanelTool::Expand) {
                    self.expanded = false;
                }
                return;
            }
            if self.prompt.is_none()
                && self.runs_panel(cx.look).frame().hit(self.runs_at, p.at) == Some(PanelTool::Expand)
            {
                self.expanded = true;
                return;
            }
        }
        if let Some(mut state) = self.prompt.take() {
            let event = if p.kind == PointerKind::Press {
                token_prompt(cx.look, cx.window, self.busy(), self.failed).press(&mut state, self.prompt_at, p.at)
            } else {
                PromptEvent::Ignored
            };
            self.prompted(event, state);
            return;
        }
        let panel = DashboardPanel::new(cx.look, "").read(PanelRead::Failed(None));
        if p.kind == PointerKind::Press && panel.hit(self.failed_at, p.at) == Some(PanelTool::Retry) {
            self.command("retry");
        }
    }

    fn tick(&mut self, now: u64) {
        self.now = now;
        // The check answers after a moment: a token of eight characters or more signs in and the
        // prompt closes; a shorter one fails, the prompt saying so, the token kept.
        if let Some((t, token)) = self.checking.clone()
            && now.saturating_sub(t) >= 1500
        {
            self.checking = None;
            if token.chars().count() >= 8 {
                self.prompt = None;
                self.rejected = false;
                self.disconnected = false;
            } else {
                self.failed = true;
            }
        }
    }
}

/// The token prompt: a secret field for a bearer token.
fn token_prompt(look: &Look, window: Rect, busy: Option<u64>, failed: bool) -> Prompt<'_> {
    Prompt::new(look, "Sign in to https://api.example.org", "Bearer token")
        .description("The daemon asks for a token.")
        .secret(true)
        .field(|f| f.help("Paste works; Enter signs in, Escape cancels."))
        .submit("Sign in")
        .busy(busy)
        .failed(failed.then(|| Some("api.example.org refused the token.".to_string())))
        .window(sokkel_tui::cells::Width::of(window))
}

/// A panel marked stale while the connection is down: it keeps what it last read.
fn stale_if(p: DashboardPanel<'_>, disconnected: bool) -> DashboardPanel<'_> {
    if disconnected { p.stale("since 12:04") } else { p }
}

fn overview() -> Overview {
    Overview {
        now: 0,
        retrying: None,
        hosts: TableState::default(),
        failed_at: Rect::default(),
        disconnected: false,
        prompt: None,
        prompt_at: Rect::default(),
        rejected: false,
        checking: None,
        failed: false,
        expanded: false,
        runs_at: Rect::default(),
        edit: DashboardEdit::new(panels()).default_layout(panels()),
        carry: None,
        dragged: None,
        widget_hover: None,
        palette_at: Rect::default(),
        end_at: None,
        edit_at: Vec::new(),
        edit_focus: None,
        added: 0,
        start_on_grip: false,
        focused: None,
        held: None,
        hovered: None,
        sizing: None,
        panel_at: Vec::new(),
        said: None,
        tip: None,
    }
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(at) = args.iter().position(|a| a == "--frame") {
        let scheme = if args.iter().any(|a| a == "light") {
            Scheme::Light
        } else {
            Scheme::Dark
        };
        let mut look = Look::new("tidevann", scheme).expect("tidevann");
        if args.iter().any(|a| a == "ansi16") {
            look = look.with_depth(sokkel_tui::Depth::Ansi16);
        }
        let size = (
            args[at + 1].parse().expect("columns"),
            args[at + 2].parse().expect("rows"),
        );
        let keys: Vec<KeyPress> = args[at + 4..].iter().filter_map(|k| KeyPress::named(k)).collect();
        // `arrange` starts with the panels arranged, focus on the first grip; `hover` puts the
        // pointer over the first panel's remove.
        let arrange = args.iter().any(|a| a == "arrange");
        let mut app = Overview {
            start_on_grip: arrange,
            hovered: args
                .iter()
                .any(|a| a == "hover")
                .then_some(("hosts".to_string(), PanelTool::Remove)),
            ..overview()
        };
        if arrange {
            app.edit.edit();
        }
        let buf = app::shot(app, look.clone(), size, |_| {}, &keys);
        let out = &args[at + 3];
        std::fs::write(format!("{out}.svg"), snapshot::svg_in(&buf, &look))?;
        std::fs::write(format!("{out}.txt"), snapshot::text(&buf))?;
        return Ok(());
    }
    app::run_shell(overview(), app::look_from_args("tidevann"))
}

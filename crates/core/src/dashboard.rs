//! The dashboard, from sokkel-design `parts/dashboard-panel` and `parts/stat-panel`: a grid of
//! panels by their spans, the panel frame every panel shares, and the stat tile.
//!
//! The parts carry no `cells` note yet; this is sokkel-tui's reading (its proposal, c4):
//! - The grid is twelve columns of its own width, panels a column apart and rows a row apart (none
//!   at compact). A span reads the grid's width, never the window's, as dashboard-grid's `cells`
//!   note says: wide from 896 px (107 columns), tablet-wide from 672 px (80 columns), phone-wide
//!   below.
//! - A panel is a box on its ground in its edge, its head a row (the title, the subtitle a column
//!   after it, the stale mark, the tools at its end) over a rule, its body padded two columns across
//!   and a row down at regular (one and none at compact), its foot a rule and a row.
//! - A stat tile is a box: its head (the title, the change at its end), the value in the statistic
//!   role with its unit a column after it, a note, a sparkline across its foot rows in the eight
//!   levels, and a meter toward a target (a track of rules, the tick at the target, Target and its
//!   figure under it). Text is one size, so "large" is the statistic role's weight. The change's
//!   arrow is `arrow-up`, `arrow-down`, or `arrow-right` when flat ([`Direction`]); where the title
//!   and the change with what it is against do not fit one row whole, the change takes a row of
//!   its own under the title (contract 0.41.4, proposal c41).
//! - A panel's headline figure ([`PanelFigure`]) stands after the title and the subtitle a column
//!   apart: the value, its unit, the change with its arrow in good or critical ink, what it is
//!   against; where it does not fit whole before the tools it takes a row under the title
//!   (proposal c41).
//! - Loading draws the spinner and the word where the content goes: a cell has no half strength.
//! - An arranged grid's tools (the grip, configure where the app gives it, the size menu's button,
//!   remove) follow the panel's own at the head's end, three columns each; the grip moves its panel
//!   a place on `,` and `.` and the arrows, and a drag carries it over the others live; remove
//!   takes button's destructive-hover paint under the pointer; the size menu lists the spans the
//!   grid offers; a narrow head gives the stale mark, the actions and the tools a second row. As
//!   dashboard-panel's `cells` read them since sokkel-design 47b3025 (open questions, C35).

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::cells::{by_density, cols};
use crate::look::{Look, Rgba};
use crate::stat::Direction;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Block, Borders, Widget};

/// The share of the grid's twelve columns a panel takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Span {
    Sixth,
    Quarter,
    #[default]
    Third,
    Half,
    TwoThirds,
    Full,
}

impl Span {
    /// Every width an arranged panel's size menu offers, narrowest first.
    pub const ALL: [Span; 6] = [
        Span::Sixth,
        Span::Quarter,
        Span::Third,
        Span::Half,
        Span::TwoThirds,
        Span::Full,
    ];

    /// Its name in the contract and in message ids (`dashboardArrange.spans.two-thirds`).
    pub fn key(self) -> &'static str {
        match self {
            Span::Sixth => "sixth",
            Span::Quarter => "quarter",
            Span::Third => "third",
            Span::Half => "half",
            Span::TwoThirds => "two-thirds",
            Span::Full => "full",
        }
    }

    /// Its columns of twelve in a grid `width` columns wide.
    pub fn columns(self, width: u16) -> u16 {
        let named = match self {
            Span::Sixth => 2,
            Span::Quarter => 3,
            Span::Third => 4,
            Span::Half => 6,
            Span::TwoThirds => 8,
            Span::Full => 12,
        };
        if width >= cols(896.0) {
            named
        } else if width >= cols(672.0) {
            // Tablet-wide: a sixth takes a third, a quarter half, the rest the row.
            match self {
                Span::Sixth => 4,
                Span::Quarter => 6,
                _ => 12,
            }
        } else {
            // Phone-wide: every span the row but a sixth and a quarter, which take half.
            match self {
                Span::Sixth | Span::Quarter => 6,
                _ => 12,
            }
        }
    }
}

/// Lay panels down a grid `area.width` columns wide: each `(span, rows)` in order, a row of the
/// grid as tall as its tallest panel, panels a column apart and rows a row apart (none at compact).
pub fn grid(look: &Look, area: Rect, panels: &[(Span, u16)]) -> Vec<Rect> {
    let gap_x = 1u16;
    let gap_y = by_density(look, 1, 0);
    let w = area.width;
    // A twelfth's edge, so the columns share the room left by the gaps evenly.
    let edge = |k: u16| ((w + gap_x) as u32 * k as u32 / 12) as u16;
    let mut out = Vec::with_capacity(panels.len());
    let (mut col, mut y, mut row_h) = (0u16, area.y, 0u16);
    for &(span, rows) in panels {
        let n = span.columns(w);
        if col + n > 12 {
            y += row_h + gap_y;
            (col, row_h) = (0, 0);
        }
        let x = area.x + edge(col);
        let width = edge(col + n).saturating_sub(edge(col) + gap_x);
        out.push(Rect::new(x, y, width, rows));
        row_h = row_h.max(rows);
        col += n;
    }
    out
}

/// Where a panel at `from` lands when its grip moves it a place, earlier or `later`, among
/// `len` panels: `None` at an end. Apply it with [`crate::move_item`] and say
/// [`ArrangeWords::moved`] in the status line.
pub fn arranged_step(from: usize, later: bool, len: usize) -> Option<usize> {
    let to = if later {
        from.checked_add(1)?
    } else {
        from.checked_sub(1)?
    };
    (from < len && to < len).then_some(to)
}

/// Where a panel held by its grip at `held` lands as the pointer drags it to `at`, the panels
/// drawn at `areas` in their order: the place of the other panel under the pointer, which the held
/// one takes as it passes over it (the grid moving live, so no drop line is drawn). `None` over
/// the held panel itself or between panels.
pub fn arranged_drag(areas: &[Rect], held: usize, at: ratatui::layout::Position) -> Option<usize> {
    let over = areas.iter().position(|r| r.contains(at))?;
    (over != held && held < areas.len()).then_some(over)
}

/// The words an arranged dashboard says, with sokkel-ui's English defaults (message ids
/// `dashboardArrange.*`; [`ArrangeWords::by_id`]). `{panel}`, `{place}` and `{count}` are written
/// in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangeWords {
    /// A panel's grip.
    pub r#move: String,
    /// A panel's configure tool.
    pub configure: String,
    /// A panel's size menu.
    pub size: String,
    pub remove: String,
    /// Each width the size menu offers, in [`Span::ALL`]'s order.
    pub spans: [String; 6],
    /// Said once a panel is moved, its new place counted from 1.
    pub moved: String,
}

impl Default for ArrangeWords {
    fn default() -> Self {
        ArrangeWords {
            r#move: "Move {panel}".into(),
            configure: "Configure {panel}".into(),
            size: "Size of {panel}".into(),
            remove: "Remove {panel}".into(),
            spans: ["Sixth", "Quarter", "Third", "Half", "Two thirds", "Full width"].map(String::from),
            moved: "{panel} moved to {place} of {count}".into(),
        }
    }
}

impl ArrangeWords {
    /// A word by its message id (`dashboardArrange.move`, `dashboardArrange.spans.half`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        let key = id.strip_prefix("dashboardArrange.")?;
        if let Some(span) = key.strip_prefix("spans.") {
            let k = Span::ALL.iter().position(|s| s.key() == span)?;
            return Some(&self.spans[k]);
        }
        Some(match key {
            "move" => &self.r#move,
            "configure" => &self.configure,
            "size" => &self.size,
            "remove" => &self.remove,
            "moved" => &self.moved,
            _ => return None,
        })
    }

    /// The grip's name: `Move Hosts`.
    pub fn move_panel(&self, panel: &str) -> String {
        self.r#move.replace("{panel}", panel)
    }

    /// The configure tool's name: `Configure Hosts`.
    pub fn configure_panel(&self, panel: &str) -> String {
        self.configure.replace("{panel}", panel)
    }

    /// The size menu's name: `Size of Hosts`.
    pub fn size_of(&self, panel: &str) -> String {
        self.size.replace("{panel}", panel)
    }

    /// Remove's name: `Remove Hosts`.
    pub fn remove_panel(&self, panel: &str) -> String {
        self.remove.replace("{panel}", panel)
    }

    /// A width as the size menu says it.
    pub fn span(&self, span: Span) -> &str {
        let k = Span::ALL.iter().position(|s| *s == span).unwrap_or(2);
        &self.spans[k]
    }

    /// After a move: `Hosts moved to 2 of 7`.
    pub fn moved(&self, panel: &str, place: usize, of: usize) -> String {
        self.moved
            .replace("{panel}", panel)
            .replace("{place}", &crate::table::count(place))
            .replace("{count}", &crate::table::count(of))
    }
}

/// An arranged grid's tools in a panel's head ([`DashboardPanel::arranged`]), as sokkel-ui's
/// `DashboardArrange` hands them to each panel while arranging: the grip, configure where the app
/// gives it, the size menu's button and remove, after the panel's own tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arranged {
    /// The panel's width now: the size menu's chosen row.
    pub span: Span,
    /// The widths the size menu offers, in its order (the web's `spans`); none, no size tool.
    pub spans: Vec<Span>,
    /// Whether the configure tool is drawn (the app gives `onConfigure`).
    pub configurable: bool,
    /// Whether remove is offered (`removable`).
    pub removable: bool,
    /// A press holds the grip: drawn on the hover ground in `foreground` while the drag lasts.
    pub held: bool,
    /// What the tools are called, for the status line.
    pub label: Option<String>,
    pub words: ArrangeWords,
}

impl Arranged {
    pub fn new(span: Span) -> Arranged {
        Arranged {
            span,
            spans: Span::ALL.to_vec(),
            configurable: false,
            removable: true,
            held: false,
            label: None,
            words: ArrangeWords::default(),
        }
    }

    /// The widths the grid offers its panels, in the size menu's order; none leaves the size tool
    /// out. Every [`Span`] by default.
    pub fn spans(mut self, spans: impl IntoIterator<Item = Span>) -> Self {
        self.spans = spans.into_iter().collect();
        self
    }

    /// Whether the size menu is offered at all: `false` offers no widths ([`Arranged::spans`]).
    pub fn sizes(mut self, on: bool) -> Self {
        if !on {
            self.spans.clear();
        } else if self.spans.is_empty() {
            self.spans = Span::ALL.to_vec();
        }
        self
    }

    /// The app gives `onConfigure`: the configure tool after the grip
    /// ([`PanelEvent::Configure`]).
    pub fn configurable(mut self, on: bool) -> Self {
        self.configurable = on;
        self
    }

    /// Whether the size tool is drawn: the grid offers widths.
    pub fn sizes_offered(&self) -> bool {
        !self.spans.is_empty()
    }

    pub fn removable(mut self, on: bool) -> Self {
        self.removable = on;
        self
    }

    pub fn held(mut self, on: bool) -> Self {
        self.held = on;
        self
    }

    /// What the grip and the tools call the panel (sokkel-ui's `label`), in place of its title.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn words(mut self, words: ArrangeWords) -> Self {
        self.words = words;
        self
    }
}

/// One step of a threshold scale: from `value` up, a reading takes `color` (a color token); the
/// first step covers everything below the second. A bullet chart's band is a step, named in its
/// legend by `label` where it has one.
#[derive(Debug, Clone, PartialEq)]
pub struct Threshold {
    pub value: Option<f64>,
    pub color: String,
    pub label: Option<String>,
}

impl Threshold {
    pub fn new(value: Option<f64>, color: impl Into<String>) -> Threshold {
        Threshold {
            value,
            color: color.into(),
            label: None,
        }
    }

    /// The step's name (a bullet band's, in its legend).
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }
}

/// The color token a reading takes on a threshold scale.
pub fn threshold_color(scale: &[Threshold], value: f64) -> Option<&str> {
    let mut color = scale.first().map(|t| t.color.as_str());
    for t in scale.iter().skip(1) {
        if t.value.is_some_and(|v| value >= v) {
            color = Some(&t.color);
        }
    }
    color
}

/// A figure as `formatValue` writes it (en-US): to `decimals` places, else none for a whole
/// figure or one of 100 or more and one for any other.
pub fn format_figure(value: f64, decimals: Option<usize>) -> String {
    let places = decimals.unwrap_or(if value.abs() >= 100.0 || value.fract() == 0.0 {
        0
    } else {
        1
    });
    format_value(value, places)
}

/// An app's own writing of a figure, unit and all (a part's `format`), in place of its decimals
/// and unit.
#[derive(Clone)]
pub struct FigureFormat(std::rc::Rc<dyn Fn(f64) -> String>);

impl FigureFormat {
    pub fn new(write: impl Fn(f64) -> String + 'static) -> FigureFormat {
        FigureFormat(std::rc::Rc::new(write))
    }

    /// The figure written.
    pub fn write(&self, value: f64) -> String {
        (self.0)(value)
    }
}

impl std::fmt::Debug for FigureFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FigureFormat")
    }
}

/// A value written as en-US writes it: thousands apart by commas, `decimals` after the point.
pub fn format_value(value: f64, decimals: usize) -> String {
    let s = format!("{:.*}", decimals, value.abs());
    let (int, frac) = s.split_once('.').map_or((s.as_str(), None), |(i, f)| (i, Some(f)));
    let mut grouped = String::new();
    for (k, c) in int.chars().enumerate() {
        if k > 0 && (int.len() - k) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let sign = if value < 0.0 && s.chars().any(|c| c != '0' && c != '.') {
        "-"
    } else {
        ""
    };
    match frac {
        Some(f) => format!("{sign}{grouped}.{f}"),
        None => format!("{sign}{grouped}"),
    }
}

/// A sparkline of `values` in `width` cells: each cell the level of the values it covers, lowest
/// to highest of all of them, in the eight levels.
pub fn sparkline(look: &Look, values: &[f64], width: usize) -> String {
    let levels = look.glyphs().spark;
    if values.is_empty() || width == 0 {
        return String::new();
    }
    let (lo, hi) = values
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    let span = (hi - lo).max(f64::EPSILON);
    (0..width)
        .map(|k| {
            // The values this cell covers, by their places, and their mean.
            let a = k * values.len() / width;
            let b = ((k + 1) * values.len() / width).max(a + 1).min(values.len());
            let mean = values[a..b].iter().sum::<f64>() / (b - a) as f64;
            let level = (((mean - lo) / span) * 7.0).round() as usize;
            levels[level.min(7)]
        })
        .collect()
}

/// The words a panel says, with the spec's English defaults (their message ids:
/// `dashboardPanel.*`, `panelState.*`; [`PanelWords::by_id`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelWords {
    pub expand: String,
    pub menu: String,
    pub empty: String,
    pub failed: String,
    pub retry: String,
    pub stale: String,
    pub loading: String,
    pub no_data: String,
    pub target: String,
}

impl Default for PanelWords {
    fn default() -> Self {
        PanelWords {
            expand: "Expand".into(),
            menu: "Panel actions".into(),
            empty: "No data for this range.".into(),
            failed: "This panel could not load.".into(),
            retry: "Retry".into(),
            stale: "Not up to date".into(),
            loading: "Loading".into(),
            no_data: "No data".into(),
            target: "Target".into(),
        }
    }
}

impl PanelWords {
    /// A word by its message id (`dashboardPanel.expand`, `panelState.failed`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "dashboardPanel.expand" => &self.expand,
            "dashboardPanel.menu" => &self.menu,
            "dashboardPanel.empty" => &self.empty,
            "panelState.failed" => &self.failed,
            "panelState.retry" => &self.retry,
            "panelState.stale" => &self.stale,
            _ => return None,
        })
    }
}

/// What a key on one of a panel's tools did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelEvent {
    Ignored,
    /// Open the content in its full-screen dialog ([`DashboardPanel::render_expanded`]).
    Expand,
    /// Open the panel menu ([`DashboardPanel::dropdown`]) at its button.
    Menu,
    Retry,
    /// One of the app's actions in the head, by its place.
    Action(usize),
    /// The grip moved the panel a place, earlier or `later`: the app moves it in its layout
    /// ([`arranged_step`]).
    Move {
        later: bool,
    },
    /// Enter or Space on the grip picked the panel up, to carry it by the arrows
    /// ([`crate::ArrangeCarry::panel`]).
    Lift,
    /// The configure tool: the app opens what configures the panel (its `onConfigure`).
    Configure,
    /// Open the size menu ([`DashboardPanel::size_menu`]) at its button.
    Size,
    /// Take the panel out of the layout.
    Remove,
}

/// What a panel shows in its content's place: the content, or one of the states that keep apart
/// so no reader takes a failure for no data (principle 11).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PanelRead {
    #[default]
    Content,
    /// Under way since `elapsed` ms: the spinner shows after 300.
    Loading(u64),
    Empty,
    /// What failed; Retry beside it.
    Failed(Option<String>),
}

/// Where a panel put what a press can hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PanelLayout {
    pub body: Rect,
    pub expand: Option<Rect>,
    pub menu: Option<Rect>,
    pub retry: Option<Rect>,
    /// An arranged grid's tools ([`DashboardPanel::arranged`]).
    pub grip: Option<Rect>,
    pub configure: Option<Rect>,
    pub size: Option<Rect>,
    pub remove: Option<Rect>,
}

/// The frame every dashboard panel shares. Build it each frame; draw it, then the content into
/// [`DashboardPanel::layout`]'s body while it reads [`PanelRead::Content`].
#[derive(Debug, Clone)]
pub struct DashboardPanel<'a> {
    look: &'a Look,
    title: String,
    subtitle: Option<String>,
    stale: Option<String>,
    expandable: bool,
    menu: bool,
    read: PanelRead,
    flush: bool,
    foot: Option<String>,
    focus: Option<PanelTool>,
    hover: Option<PanelTool>,
    words: PanelWords,
    actions: Vec<String>,
    menu_rows: Vec<crate::popup::PopupRow>,
    technical: Option<String>,
    expanded: bool,
    arranged: Option<Arranged>,
    figure: Option<PanelFigure>,
}

/// A headline figure in a panel's head beside the title (`figure`, sokkel-ui's `PanelFigure`):
/// the value, its unit, the change with its arrow in good or critical ink, then what the change is
/// against, quiet and cut short, such as `81 runs ↑ +40% vs. yesterday at this time`.
#[derive(Debug, Clone, Default)]
pub struct PanelFigure {
    value: String,
    unit: Option<String>,
    change: Option<String>,
    direction: Option<Direction>,
    good: Option<bool>,
    compared: Option<String>,
}

impl PanelFigure {
    pub fn new(value: impl Into<String>) -> PanelFigure {
        PanelFigure {
            value: value.into(),
            ..PanelFigure::default()
        }
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// The change written for a reader: `+40%`, `-3`, or as a locale writes it (`−3`); its arrow
    /// by [`PanelFigure::direction`], else down for a leading minus.
    pub fn change(mut self, change: impl Into<String>) -> Self {
        self.change = Some(change.into());
        self
    }

    /// Which way the change goes, for its arrow: up, down, or flat (`arrow-right`).
    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Whether the change is good news (good-ink) or bad (critical-ink); muted when not given.
    pub fn good(mut self, good: bool) -> Self {
        self.good = Some(good);
        self
    }

    /// What the change is against, such as `vs. yesterday at this time`.
    pub fn compared(mut self, words: impl Into<String>) -> Self {
        self.compared = Some(words.into());
        self
    }

    /// Its change with the arrow: `↑ +40%`.
    fn change_words(&self, look: &Look) -> Option<String> {
        let c = self.change.as_ref()?;
        let arrow = self.direction.unwrap_or_else(|| Direction::of(c)).arrow(look.glyphs());
        Some(format!("{arrow} {c}"))
    }

    /// Its whole width: the value, the unit a column after it, the change and what it is against,
    /// each a column apart.
    fn width(&self, look: &Look) -> u16 {
        let mut w = text::width(&self.value);
        for piece in [self.unit.clone(), self.change_words(look), self.compared.clone()]
            .into_iter()
            .flatten()
        {
            w += 1 + text::width(&piece);
        }
        w as u16
    }
}

/// A panel's own tools, for keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelTool {
    Expand,
    Menu,
    Retry,
    /// One of the app's actions in the head, by its place.
    Action(usize),
    /// An arranged grid's grip, configure tool, size menu's button and remove.
    Grip,
    Configure,
    Size,
    Remove,
}

impl<'a> DashboardPanel<'a> {
    pub fn new(look: &'a Look, title: impl Into<String>) -> DashboardPanel<'a> {
        DashboardPanel {
            look,
            title: title.into(),
            subtitle: None,
            stale: None,
            expandable: false,
            menu: false,
            read: PanelRead::Content,
            flush: false,
            foot: None,
            focus: None,
            hover: None,
            words: PanelWords::default(),
            actions: Vec::new(),
            menu_rows: Vec::new(),
            technical: None,
            expanded: false,
            arranged: None,
            figure: None,
        }
    }

    /// A headline figure in the head after the title and the subtitle; it drops to a row of its
    /// own under the title where the two do not fit one row whole.
    pub fn figure(mut self, figure: PanelFigure) -> Self {
        self.figure = Some(figure);
        self
    }

    /// Where the tools stand on their row, from the end: remove, size, configure, the grip, the
    /// menu's button, expand. A tool with no room left in the head is not drawn, so in a panel too
    /// narrow for them all the panel's own tools give way before the arranged grid's.
    fn tool_spots(&self, area: Rect) -> [Option<u16>; 6] {
        let inner_x = area.x + 1;
        let pad = by_density(self.look, 1, 1);
        let mut x = area.right().saturating_sub(1 + pad);
        let mut tool = |on: bool| {
            if !on || x < inner_x + pad + 3 {
                return None;
            }
            x -= 3;
            let at = x;
            x = x.saturating_sub(1);
            Some(at)
        };
        let a = self.arranging();
        [
            tool(a.is_some_and(|a| a.removable)),
            tool(a.is_some_and(|a| a.sizes_offered())),
            tool(a.is_some_and(|a| a.configurable)),
            tool(a.is_some()),
            tool(self.menu),
            tool(self.expandable && !self.expanded),
        ]
    }

    /// Where the app's actions start on the tools' row: before the tools, a column apart.
    fn actions_x(&self, area: Rect) -> Vec<u16> {
        let inner_right = area.right().saturating_sub(1);
        let mut end = self
            .tool_spots(area)
            .iter()
            .flatten()
            .map(|x| x.saturating_sub(1))
            .min()
            .unwrap_or(inner_right.saturating_sub(by_density(self.look, 1, 1)));
        let mut out = Vec::new();
        for k in (0..self.actions.len()).rev() {
            end = end.saturating_sub(self.action_button(k).width());
            out.push(end);
            end = end.saturating_sub(1);
        }
        out.reverse();
        out
    }

    /// Whether the figure takes a row of its own under the title: where the title, the subtitle
    /// and the figure do not fit whole before the actions and the tools (or the head's end, when
    /// these take a row of their own).
    pub fn figure_drops(&self, area: Rect) -> bool {
        let Some(f) = &self.figure else {
            return false;
        };
        let pad = by_density(self.look, 1, 1);
        let inner = area.x + 1;
        let end = if self.head_wraps(area) {
            area.right().saturating_sub(1 + pad.saturating_sub(1))
        } else {
            self.tool_spots(area)
                .iter()
                .flatten()
                .chain(self.actions_x(area).iter())
                .copied()
                .min()
                .unwrap_or(area.right().saturating_sub(1))
        };
        let mut need = text::width(&self.title) as u16 + 1;
        if let Some(sub) = &self.subtitle {
            need += text::width(sub) as u16 + 1;
        }
        need += f.width(self.look) + 1;
        inner + pad + need > end
    }

    /// The rows of the head before its rule in a panel drawn at `area`: the title's, the
    /// figure's where it drops, the tools' where the head wraps.
    pub fn head_rows(&self, area: Rect) -> u16 {
        1 + u16::from(self.figure_drops(area)) + u16::from(self.head_wraps(area))
    }

    /// The row the tools, the actions (and, wrapped, the stale mark) stand on, from the head's top.
    fn tools_row(&self, area: Rect) -> u16 {
        if self.head_wraps(area) {
            self.head_rows(area) - 1
        } else {
            0
        }
    }

    /// In an arranged grid while it is arranged: the grip, configure, the size menu's button and
    /// remove at the head's end, after expand and the menu's button. Not drawn in the expanded dialog.
    pub fn arranged(mut self, tools: Arranged) -> Self {
        self.arranged = Some(tools);
        self
    }

    /// The arranged grid's tools as drawn: none in the expanded dialog.
    fn arranging(&self) -> Option<&Arranged> {
        self.arranged.as_ref().filter(|_| !self.expanded)
    }

    /// What an arranged grid's tools call the panel: its label, else its title.
    fn arranged_label(&self) -> &str {
        self.arranged
            .as_ref()
            .and_then(|a| a.label.as_deref())
            .unwrap_or(&self.title)
    }

    /// The size menu: each width the grid offers ([`Arranged::spans`]) as a radio row, the panel's
    /// own chosen, lined up at its button's end; draw and drive it at [`PanelLayout::size`]. Its
    /// row `k` chooses [`DashboardPanel::size_at`]`(k)`.
    pub fn size_menu(&self) -> crate::menu::DropdownMenu<'a> {
        let rows: Vec<crate::popup::PopupRow> = self
            .arranged
            .as_ref()
            .map(|a| {
                a.spans
                    .iter()
                    .map(|&s| crate::popup::Item::new(a.words.span(s)).radio(s == a.span).into())
                    .collect()
            })
            .unwrap_or_default();
        crate::menu::DropdownMenu::new(self.look, rows).align(crate::popup::MenuAlign::End)
    }

    /// The width the size menu's row `k` chooses.
    pub fn size_at(&self, k: usize) -> Option<Span> {
        self.arranged.as_ref()?.spans.get(k).copied()
    }

    /// The size menu's row of the panel's own width, to open it highlighted.
    pub fn size_row(&self) -> usize {
        self.arranged
            .as_ref()
            .and_then(|a| a.spans.iter().position(|s| *s == a.span))
            .unwrap_or(0)
    }

    /// Whether the head takes two rows: with an arranged grid's tools, when the title would keep
    /// less than 128 px beside the stale mark, the actions and the tools, these take a row of
    /// their own under it, as the web's head wraps.
    pub fn head_wraps(&self, area: Rect) -> bool {
        if self.arranging().is_none() {
            return false;
        }
        let pad = by_density(self.look, 1, 1);
        let tools = self.tool_count() * 4;
        let actions: u16 = (0..self.actions.len()).map(|k| self.action_button(k).width() + 1).sum();
        let stale = match (&self.stale, matches!(self.read, PanelRead::Failed(_))) {
            (Some(since), false) => text::width(since) as u16 + 3,
            _ => 0,
        };
        let room = area.width.saturating_sub(2 + 2 * pad);
        room < cols(128.0) + 1 + stale + actions + tools
    }

    /// How many tools stand at the head's end.
    fn tool_count(&self) -> u16 {
        let a = self.arranging();
        [
            self.expandable && !self.expanded,
            self.menu,
            a.is_some(),
            a.is_some_and(|a| a.configurable),
            a.is_some_and(|a| a.sizes_offered()),
            a.is_some_and(|a| a.removable),
        ]
        .iter()
        .filter(|on| **on)
        .count() as u16
    }

    /// The app's own controls in the head after the stale mark, by their labels: one-row ghost
    /// buttons a column apart.
    pub fn actions(mut self, labels: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.actions = labels.into_iter().map(Into::into).collect();
        self
    }

    /// The panel menu's items: its button at the head's end opens them
    /// ([`DashboardPanel::dropdown`]).
    pub fn menu_items(mut self, rows: impl IntoIterator<Item = crate::popup::PopupRow>) -> Self {
        self.menu_rows = rows.into_iter().collect();
        self.menu = true;
        self
    }

    /// The raw message under a failure (`technical`): said in the status line while Retry has
    /// focus.
    pub fn technical(mut self, message: impl Into<String>) -> Self {
        self.technical = Some(message.into());
        self
    }

    /// Drawn in its full-screen dialog ([`DashboardPanel::render_expanded`]): no expand tool.
    pub fn expanded(mut self, on: bool) -> Self {
        self.expanded = on;
        self
    }

    /// The panel menu, lined up at its button's end and 176 px wide at least; draw and drive it at
    /// [`PanelLayout::menu`].
    pub fn dropdown(&self) -> crate::menu::DropdownMenu<'a> {
        crate::menu::DropdownMenu::new(self.look, self.menu_rows.clone())
            .align(crate::popup::MenuAlign::End)
            .min_width(cols(176.0))
    }

    fn action_button(&self, k: usize) -> Button<'a> {
        Button::new(self.look, self.actions[k].clone())
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Sm)
            .focused(self.focus == Some(PanelTool::Action(k)))
    }

    /// Where the app's actions stand in the head of a panel drawn at `area`, by their place: after
    /// the title, the subtitle and the stale mark, before the tools.
    pub fn action_areas(&self, area: Rect) -> Vec<(usize, Rect)> {
        let y = area.y + 1 + self.tools_row(area);
        self.actions_x(area)
            .into_iter()
            .enumerate()
            .map(|(k, x)| (k, Rect::new(x, y, self.action_button(k).width(), 1)))
            .collect()
    }

    /// A key on the tool with focus: Enter or Space on expand opens the expanded dialog; Enter,
    /// Space or Down on the menu's button opens the menu; Enter or Space on Retry retries. On an
    /// arranged grid's grip `,` and `.` move the panel a place earlier and later, as the arrows do
    /// (Left and Up earlier, Right and Down later; C35), and Enter or Space pick it up to carry
    /// ([`PanelEvent::Lift`]); Enter or Space on configure configures;
    /// Enter, Space or Down on the size button opens its menu; Enter or Space on remove removes the
    /// panel.
    pub fn key(&self, tool: PanelTool, key: crate::keys::KeyPress) -> PanelEvent {
        use crate::keys::Key;
        let down = key.is(Key::Down);
        match tool {
            PanelTool::Expand if key.is_press() => PanelEvent::Expand,
            PanelTool::Menu if key.is_press() || down => PanelEvent::Menu,
            PanelTool::Retry if key.is_press() => PanelEvent::Retry,
            PanelTool::Action(k) if key.is_press() => PanelEvent::Action(k),
            PanelTool::Grip if self.arranging().is_some() && key.is_press() => PanelEvent::Lift,
            PanelTool::Grip if self.arranging().is_some() && !key.shift => {
                let later = key.place_move().or(match key.key {
                    Key::Left | Key::Up if !key.ctrl && !key.alt => Some(false),
                    Key::Right | Key::Down if !key.ctrl && !key.alt => Some(true),
                    _ => None,
                });
                later.map_or(PanelEvent::Ignored, |later| PanelEvent::Move { later })
            }
            PanelTool::Configure if self.arranging().is_some_and(|a| a.configurable) && key.is_press() => {
                PanelEvent::Configure
            }
            PanelTool::Size if self.arranging().is_some_and(|a| a.sizes_offered()) && (key.is_press() || down) => {
                PanelEvent::Size
            }
            PanelTool::Remove if self.arranging().is_some_and(|a| a.removable) && key.is_press() => PanelEvent::Remove,
            _ => PanelEvent::Ignored,
        }
    }

    /// The panel's stops in Tab order: its actions, its tools (an arranged grid's last), then
    /// Retry.
    pub fn stops(&self) -> Vec<PanelTool> {
        let mut out: Vec<PanelTool> = (0..self.actions.len()).map(PanelTool::Action).collect();
        if self.expandable && !self.expanded {
            out.push(PanelTool::Expand);
        }
        if self.menu {
            out.push(PanelTool::Menu);
        }
        if let Some(a) = self.arranging() {
            out.push(PanelTool::Grip);
            if a.configurable {
                out.push(PanelTool::Configure);
            }
            if a.sizes_offered() {
                out.push(PanelTool::Size);
            }
            if a.removable {
                out.push(PanelTool::Remove);
            }
        }
        if matches!(self.read, PanelRead::Failed(_)) {
            out.push(PanelTool::Retry);
        }
        out
    }

    /// What the status line says while `tool` has focus: a tool's name, the failure's raw message
    /// on Retry; the stale mark's whole words with nothing focused.
    pub fn tip(&self, tool: Option<PanelTool>) -> Option<String> {
        match tool {
            Some(PanelTool::Expand) => Some(self.words.expand.clone()),
            Some(PanelTool::Menu) => Some(self.words.menu.clone()),
            Some(PanelTool::Retry) => self.technical.clone(),
            Some(PanelTool::Action(_)) => None,
            Some(PanelTool::Grip) => self
                .arranged
                .as_ref()
                .map(|a| a.words.move_panel(self.arranged_label())),
            Some(PanelTool::Configure) => self
                .arranged
                .as_ref()
                .map(|a| a.words.configure_panel(self.arranged_label())),
            Some(PanelTool::Size) => self.arranged.as_ref().map(|a| a.words.size_of(self.arranged_label())),
            Some(PanelTool::Remove) => self
                .arranged
                .as_ref()
                .map(|a| a.words.remove_panel(self.arranged_label())),
            None => self
                .stale
                .clone()
                .filter(|_| !matches!(self.read, PanelRead::Failed(_))),
        }
    }

    /// Draw it in its full-screen dialog over `window` (the `expanded` state): what is under it
    /// flattened under the scrim, the panel at [`DashboardPanel::expanded_area`] without its
    /// expand tool. Escape, or a press outside it, closes it (the app's). Gives back where it
    /// stands, for the content's body ([`DashboardPanel::layout`]).
    pub fn render_expanded(&self, window: Rect, buf: &mut Buffer) -> Rect {
        self.look.scrim(buf, window);
        let r = Self::expanded_area(window);
        (&self.clone().expanded(true)).render(r, buf);
        r
    }

    /// A quiet line after the title: the range the panel covers.
    pub fn subtitle(mut self, words: impl Into<String>) -> Self {
        self.subtitle = Some(words.into());
        self
    }

    /// The content is kept but not up to date: the stale mark and since when, in the head.
    pub fn stale(mut self, since: impl Into<String>) -> Self {
        self.stale = Some(since.into());
        self
    }

    /// Expand opens the content in a full-screen dialog (the app draws it).
    pub fn expandable(mut self, on: bool) -> Self {
        self.expandable = on;
        self
    }

    /// The panel menu's button at the head's end (the app opens a DropdownMenu at it).
    pub fn menu(mut self, on: bool) -> Self {
        self.menu = on;
        self
    }

    pub fn read(mut self, read: PanelRead) -> Self {
        self.read = read;
        self
    }

    /// The content edge to edge, unpadded.
    pub fn flush(mut self, on: bool) -> Self {
        self.flush = on;
        self
    }

    pub fn foot(mut self, words: impl Into<String>) -> Self {
        self.foot = Some(words.into());
        self
    }

    pub fn focus(mut self, tool: Option<PanelTool>) -> Self {
        self.focus = tool;
        self
    }

    /// The tool under the pointer ([`DashboardPanel::hit`]): drawn on the tool's hover paint,
    /// remove on button's destructive-hover paint.
    pub fn hover(mut self, tool: Option<PanelTool>) -> Self {
        self.hover = tool;
        self
    }

    pub fn words(mut self, words: PanelWords) -> Self {
        self.words = words;
        self
    }

    fn paint(&self, key: &str, field: &str) -> Option<Rgba> {
        self.look.paint(&format!("dashboard-panel.base.{key}"), field)
    }

    /// Where its pieces land in `area`.
    pub fn layout(&self, area: Rect) -> PanelLayout {
        let inner = Rect::new(
            area.x + 1,
            area.y + 1,
            area.width.saturating_sub(2),
            area.height.saturating_sub(2),
        );
        let foot = if self.foot.is_some() { 2 } else { 0 };
        let head = self.head_rows(area);
        let (px, py) = if self.flush {
            (0, 0)
        } else {
            (by_density(self.look, 2, 1), by_density(self.look, 1, 0))
        };
        let body_y = inner.y + 1 + head + py;
        let body = Rect::new(
            inner.x + px,
            body_y,
            inner.width.saturating_sub(2 * px),
            inner.bottom().saturating_sub(body_y + py + foot),
        );
        let ty = inner.y + self.tools_row(area);
        let [remove, size, configure, grip, menu, expand] =
            self.tool_spots(area).map(|x| x.map(|x| Rect::new(x, ty, 3, 1)));
        let retry = matches!(self.read, PanelRead::Failed(_)).then(|| {
            let w = Button::new(self.look, self.words.retry.clone())
                .size(ButtonSize::Sm)
                .width();
            Rect::new(body.x, body.y + 2, w, 1)
        });
        PanelLayout {
            body,
            expand,
            menu,
            retry,
            grip,
            configure,
            size,
            remove,
        }
    }

    /// Where an expanded panel stands in `window` (its `expanded` state: the content in a
    /// full-screen dialog): the window less two columns and a row on each side, the whole window
    /// below md, as a dialog's sheet is.
    pub fn expanded_area(window: Rect) -> Rect {
        if crate::cells::Width::of(window) == crate::cells::Width::Narrow {
            return window;
        }
        Rect::new(
            window.x + 2,
            window.y + 1,
            window.width.saturating_sub(4),
            window.height.saturating_sub(2),
        )
    }

    /// The tool a press at `at` lands on, in a panel drawn at `area`.
    pub fn hit(&self, area: Rect, at: ratatui::layout::Position) -> Option<PanelTool> {
        let l = self.layout(area);
        let on = |r: Option<Rect>| r.is_some_and(|r| r.contains(at));
        if on(l.expand) {
            Some(PanelTool::Expand)
        } else if on(l.menu) {
            Some(PanelTool::Menu)
        } else if on(l.retry) {
            Some(PanelTool::Retry)
        } else if on(l.grip) {
            Some(PanelTool::Grip)
        } else if on(l.configure) {
            Some(PanelTool::Configure)
        } else if on(l.size) {
            Some(PanelTool::Size)
        } else if on(l.remove) {
            Some(PanelTool::Remove)
        } else {
            self.action_areas(area)
                .into_iter()
                .find(|(_, r)| r.contains(at))
                .map(|(k, _)| PanelTool::Action(k))
        }
    }
}

impl Widget for &DashboardPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 8 || area.height < 4 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let page = look.color("background");
        // The panel owns its box: what stood there is gone, as when it opens over the page.
        ratatui::widgets::Clear.render(area, buf);
        let ground = self.paint("rest.panel", "ground").unwrap_or_else(|| look.color("card"));
        let edge = self
            .paint("rest.panel", "edge")
            .unwrap_or_else(|| look.color("border-strong"));
        let ink = look.color("card-foreground");
        let quiet = look.color("muted-foreground");
        Block::new()
            .borders(Borders::ALL)
            .border_set(look.border_set("radius-surface"))
            .border_style(Style::new().fg(t(edge)).bg(t(page)))
            .render(area, buf);
        let inner = Rect::new(area.x + 1, area.y + 1, area.width - 2, area.height - 2);
        buf.set_style(inner, Style::new().bg(t(ground)).fg(t(ink)));
        let l = self.layout(area);

        // The head: the title, the subtitle a column after it, the stale mark; the tools at its
        // end. Wrapped, the stale mark, the actions and the tools take the second row.
        let pad = by_density(look, 1, 1);
        let wraps = self.head_wraps(area);
        let actions = self.action_areas(area);
        let tools_x = [l.expand, l.menu, l.grip, l.configure, l.size, l.remove]
            .iter()
            .flatten()
            .map(|r| r.x)
            .chain(actions.iter().map(|(_, r)| r.x))
            .min()
            .unwrap_or(inner.right());
        // Words from `x` on row `y`, cut before `end`; the next a column after them.
        let put = |buf: &mut Buffer, x: &mut u16, y: u16, end: u16, words: &str, style: Style| {
            if *x + 1 > end {
                return;
            }
            let s = text::truncate(words, (end - 1 - *x) as usize, glyphs.ellipsis);
            if s.is_empty() {
                return;
            }
            buf.set_string(*x, y, &s, style);
            *x += text::width(&s) as u16 + 1;
        };
        let drops = self.figure_drops(area);
        let row_end = inner.right().saturating_sub(pad.saturating_sub(1));
        let title_end = if wraps { row_end } else { tools_x };
        let mut x = inner.x + pad;
        put(
            buf,
            &mut x,
            inner.y,
            title_end,
            &self.title,
            TextRole::Label.style(look).fg(t(ink)),
        );
        if let Some(sub) = &self.subtitle {
            let ink = self.paint("rest.subtitle", "ink").unwrap_or(quiet);
            put(
                buf,
                &mut x,
                inner.y,
                title_end,
                sub,
                TextRole::Help.style(look).fg(t(ink)),
            );
        }
        // The figure after them, or on a row of its own under the title; the stale mark follows
        // it there unless the tools' row takes it.
        let (mut row, mut end) = (inner.y, title_end);
        if let Some(f) = &self.figure {
            if drops {
                (x, row, end) = (inner.x + pad, inner.y + 1, row_end);
            }
            let value_ink = self.paint("rest.figureValue", "ink").unwrap_or(ink);
            put(
                buf,
                &mut x,
                row,
                end,
                &f.value,
                TextRole::Label.style(look).fg(t(value_ink)),
            );
            if let Some(unit) = &f.unit {
                let ink = self.paint("rest.figureUnit", "ink").unwrap_or(quiet);
                put(buf, &mut x, row, end, unit, TextRole::Help.style(look).fg(t(ink)));
            }
            if let Some(change) = f.change_words(look) {
                let ink = match f.good {
                    Some(true) => self
                        .paint("rest.figureChange", "ink")
                        .unwrap_or_else(|| look.color("good-ink")),
                    Some(false) => look.color("critical-ink"),
                    None => quiet,
                };
                put(buf, &mut x, row, end, &change, TextRole::Help.style(look).fg(t(ink)));
            }
            if let Some(compared) = &f.compared {
                let ink = self.paint("rest.figureCompared", "ink").unwrap_or(quiet);
                put(buf, &mut x, row, end, compared, TextRole::Help.style(look).fg(t(ink)));
            }
        }
        if let (Some(since), false) = (&self.stale, matches!(self.read, PanelRead::Failed(_))) {
            let ink = self
                .paint("rest.stale", "ink")
                .unwrap_or_else(|| look.color("warning-ink"));
            if wraps {
                (x, row, end) = (inner.x + pad, inner.y + self.tools_row(area), tools_x);
            } else if !drops {
                end = tools_x;
            }
            put(
                buf,
                &mut x,
                row,
                end,
                &format!("{} {since}", glyphs.stale),
                TextRole::Help.style(look).fg(t(ink)),
            );
        }
        let tool_ink = self.paint("rest.tool", "ink").unwrap_or(quiet);
        let ring = look.color("ring");
        for (k, r) in &actions {
            self.action_button(*k).render(*r, buf);
        }
        let held = self.arranging().is_some_and(|a| a.held);
        for (r, glyph, tool) in [
            (l.expand, glyphs.maximize, PanelTool::Expand),
            (l.menu, glyphs.more, PanelTool::Menu),
            (l.grip, glyphs.grip, PanelTool::Grip),
            (l.configure, glyphs.settings, PanelTool::Configure),
            (l.size, glyphs.stretch, PanelTool::Size),
            (l.remove, glyphs.close, PanelTool::Remove),
        ] {
            let Some(r) = r else { continue };
            if tool == PanelTool::Remove && self.hover == Some(tool) {
                // Remove under the pointer: button's destructive-hover paint (critical-ink on the
                // critical wash's flat form over the panel's card), as sokkel-ui's destructive
                // IconButton; its own tool paint at rest.
                let key = "button.destructive-hover.hover.container";
                let ground = look.paint_on(key, "ground", "card").unwrap_or(ground);
                let ink = look.paint(key, "ink").unwrap_or_else(|| look.color("critical-ink"));
                buf.set_style(r, Style::new().bg(t(ground)));
                buf.set_string(r.x + 1, r.y, glyph, Style::new().fg(t(ink)));
            } else if (tool == PanelTool::Grip && held) || self.hover == Some(tool) {
                // A press holds the grip, or the pointer is over a tool: the tool's hover paint.
                let ground = self.paint("hover.tool", "ground").unwrap_or(ground);
                let ink = self
                    .paint("hover.tool", "ink")
                    .unwrap_or_else(|| look.color("foreground"));
                buf.set_style(r, Style::new().bg(t(ground)));
                buf.set_string(r.x + 1, r.y, glyph, Style::new().fg(t(ink)));
            } else {
                buf.set_string(r.x + 1, r.y, glyph, Style::new().fg(t(tool_ink)));
            }
            if self.focus == Some(tool) {
                buf.set_string(r.x, r.y, glyphs.ring_start, Style::new().fg(t(ring)));
                buf.set_string(r.x + 2, r.y, glyphs.ring_end, Style::new().fg(t(ring)));
            }
        }
        // The head's rule, a row of tees across the box in border.
        let rule = self.paint("rest.head", "rule").unwrap_or_else(|| look.color("border"));
        let bx = look.box_glyphs("radius-surface");
        let tees = |buf: &mut Buffer, y: u16, rule: Rgba| {
            buf[(area.x, y)]
                .set_symbol(bx.tee_start)
                .set_style(Style::new().fg(t(edge)).bg(t(page)));
            for x in inner.x..inner.right() {
                buf[(x, y)].set_symbol(bx.across).set_fg(t(rule));
            }
            buf[(area.right() - 1, y)]
                .set_symbol(bx.tee_end)
                .set_style(Style::new().fg(t(edge)).bg(t(page)));
        };
        tees(buf, inner.y + self.head_rows(area), rule);

        // The content's place, in its state.
        let body = l.body;
        match &self.read {
            PanelRead::Content => {}
            _ if body.height == 0 || body.bottom() > inner.bottom() => {}
            PanelRead::Loading(ms) if *ms >= 300 => {
                let words = format!("{} {}", look.spinner_frame(*ms), self.words.loading);
                let w = text::width(&words) as u16;
                let y = body.y + body.height / 2;
                buf.set_string(
                    body.x + body.width.saturating_sub(w) / 2,
                    y,
                    words,
                    TextRole::Help.style(look).fg(t(quiet)),
                );
            }
            PanelRead::Loading(_) => {}
            PanelRead::Empty => {
                let ink = self.paint("empty.empty", "ink").unwrap_or(quiet);
                let s = text::truncate(&self.words.empty, body.width as usize, glyphs.ellipsis);
                let w = text::width(&s) as u16;
                buf.set_string(
                    body.x + body.width.saturating_sub(w) / 2,
                    body.y + body.height / 2,
                    s,
                    TextRole::Body.style(look).fg(t(ink)),
                );
            }
            PanelRead::Failed(why) => {
                // What failed: the error's own words, else the panel's; the raw message
                // (`technical`) is the status line's while Retry has focus.
                let critical = look.color("critical-ink");
                let what = why.as_deref().unwrap_or(&self.words.failed);
                let head = format!("{} {what}", glyphs.issue_critical);
                buf.set_stringn(
                    body.x,
                    body.y,
                    head,
                    body.width as usize,
                    TextRole::Label.style(look).fg(t(critical)),
                );
                if let Some(r) = l.retry.filter(|r| r.bottom() <= inner.bottom()) {
                    Button::new(look, self.words.retry.clone())
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Sm)
                        .focused(self.focus == Some(PanelTool::Retry))
                        .render(r, buf);
                }
            }
        }

        // The foot: a rule and a quiet line.
        if let Some(foot) = &self.foot {
            let fy = inner.bottom() - 2;
            let rule = self.paint("rest.foot", "rule").unwrap_or(rule);
            let ink = self.paint("rest.foot", "ink").unwrap_or(quiet);
            tees(buf, fy, rule);
            let s = text::truncate(foot, inner.width.saturating_sub(2 * pad) as usize, glyphs.ellipsis);
            buf.set_string(inner.x + pad, fy + 1, s, TextRole::Help.style(look).fg(t(ink)));
        }
    }
}

/// How a stat tile shows its reading's color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorMode {
    /// The value, its unit and its trend in the color.
    #[default]
    Value,
    /// The whole tile in the color, its words in `on-fill`.
    Background,
    None,
}

/// A stat tile's change: a figure written by its sign, or as the app writes it.
#[derive(Debug, Clone)]
enum Delta {
    Figure(f64, String, bool),
    Written(String, String, Option<bool>),
}

/// One reading as a dashboard tile.
#[derive(Debug, Clone)]
pub struct StatPanel<'a> {
    look: &'a Look,
    title: String,
    value: Option<f64>,
    unit: Option<String>,
    decimals: usize,
    thresholds: Vec<Threshold>,
    color: Option<String>,
    mode: ColorMode,
    spark: Vec<f64>,
    delta: Option<Delta>,
    direction: Option<Direction>,
    target: Option<(f64, Option<(f64, f64)>)>,
    note: Option<String>,
    stale: Option<String>,
    read: PanelRead,
    focused: bool,
    words: PanelWords,
}

impl<'a> StatPanel<'a> {
    pub fn new(look: &'a Look, title: impl Into<String>, value: Option<f64>) -> StatPanel<'a> {
        StatPanel {
            look,
            title: title.into(),
            value,
            unit: None,
            decimals: 0,
            thresholds: Vec::new(),
            color: None,
            mode: ColorMode::Value,
            spark: Vec::new(),
            delta: None,
            direction: None,
            target: None,
            note: None,
            stale: None,
            read: PanelRead::Content,
            focused: false,
            words: PanelWords::default(),
        }
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    /// The scale that picks the reading's color.
    pub fn thresholds(mut self, scale: impl IntoIterator<Item = Threshold>) -> Self {
        self.thresholds = scale.into_iter().collect();
        self
    }

    /// A fixed color token, in place of a scale.
    pub fn color(mut self, token: impl Into<String>) -> Self {
        self.color = Some(token.into());
        self
    }

    pub fn color_mode(mut self, mode: ColorMode) -> Self {
        self.mode = mode;
        self
    }

    /// The trend behind the value: a sparkline across the tile's foot.
    pub fn sparkline(mut self, values: impl IntoIterator<Item = f64>) -> Self {
        self.spark = values.into_iter().collect();
        self
    }

    /// The change against an earlier period, what it is against, and whether up is good: written
    /// as its size after the arrow, the arrow by its sign (or [`StatPanel::direction`]).
    pub fn delta(mut self, change: f64, compared: impl Into<String>, up_is_good: bool) -> Self {
        self.delta = Some(Delta::Figure(change, compared.into(), up_is_good));
        self
    }

    /// The change written for a reader (`+12%`, `-0.4s`, or as a locale writes it, `−12 %`), what
    /// it is against (empty for nothing), and whether it is good (`None` neutral): sokkel-ui's
    /// `delta`, `compared` and `good`. Its arrow by [`StatPanel::direction`], else down for a
    /// leading `-` or U+2212, else up.
    pub fn change(mut self, written: impl Into<String>, compared: impl Into<String>, good: Option<bool>) -> Self {
        self.delta = Some(Delta::Written(written.into(), compared.into(), good));
        self
    }

    /// Which way the change goes, for its arrow: up, down, or flat (`arrow-right`); given where
    /// the change does not say, such as `(3)`, or for a change that held.
    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = Some(direction);
        self
    }

    /// A meter toward `target`, between `range` (else 0 and the larger of the reading and it).
    pub fn target(mut self, target: f64, range: Option<(f64, f64)>) -> Self {
        self.target = Some((target, range));
        self
    }

    pub fn note(mut self, words: impl Into<String>) -> Self {
        self.note = Some(words.into());
        self
    }

    pub fn stale(mut self, since: impl Into<String>) -> Self {
        self.stale = Some(since.into());
        self
    }

    pub fn read(mut self, read: PanelRead) -> Self {
        self.read = read;
        self
    }

    /// Keyboard focus on the tile (a tile that is a link or a button).
    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    pub fn words(mut self, words: PanelWords) -> Self {
        self.words = words;
        self
    }

    /// The rows it takes with its head on one row: its edge, the head, the value, a note, the
    /// sparkline, a meter. [`StatPanel::height_at`] counts the change dropped under the title.
    pub fn height(&self) -> u16 {
        let note = u16::from(self.note.is_some() || self.stale.is_some());
        let spark = if self.spark.is_empty() { 0 } else { 1 };
        let meter = if self.target.is_some() { 2 } else { 0 };
        2 + 1 + 1 + 1 + note + spark + meter
    }

    /// The rows it takes `width` columns wide: a row more where the change drops under the title.
    pub fn height_at(&self, width: u16) -> u16 {
        self.height() + u16::from(self.head_wraps(width))
    }

    /// The change as drawn: its arrow and words, what it is against, and its paint state (`good`,
    /// `bad` or `rest`). None without a change or a value.
    fn change_words(&self) -> Option<(String, &str, &'static str)> {
        self.value?;
        let glyphs = self.look.glyphs();
        let (words, compared, key, way) = match self.delta.as_ref()? {
            Delta::Figure(change, compared, up_good) => {
                let up = *change >= 0.0;
                let key = if *change == 0.0 {
                    "rest"
                } else if up == *up_good {
                    "good"
                } else {
                    "bad"
                };
                let way = if up { Direction::Up } else { Direction::Down };
                (format_value(change.abs(), self.decimals.max(1)), compared, key, way)
            }
            Delta::Written(written, compared, good) => {
                let key = match good {
                    Some(true) => "good",
                    Some(false) => "bad",
                    None => "rest",
                };
                (written.clone(), compared, key, Direction::of(written))
            }
        };
        let arrow = self.direction.unwrap_or(way).arrow(glyphs);
        Some((format!("{arrow} {words}"), compared.as_str(), key))
    }

    /// Whether the change drops under the title, `width` columns wide: the title and the change
    /// with what it is against share the head's row only while both fit whole.
    pub fn head_wraps(&self, width: u16) -> bool {
        let Some((figure, compared, _)) = self.change_words() else {
            return false;
        };
        let pad = by_density(self.look, 1, 1);
        let room = width.saturating_sub(2 + 2 * pad);
        let mut w = text::width(&self.title) + 1 + text::width(&figure);
        if !compared.is_empty() {
            w += 1 + text::width(compared);
        }
        w > room as usize
    }

    fn paint(&self, key: &str, field: &str) -> Option<Rgba> {
        self.look.paint(&format!("stat-panel.base.{key}"), field)
    }

    /// The reading's color token: the fixed color, else the scale's step.
    fn reading_color(&self) -> Option<&str> {
        if self.mode == ColorMode::None {
            return None;
        }
        self.color
            .as_deref()
            .or_else(|| self.value.and_then(|v| threshold_color(&self.thresholds, v)))
    }
}

impl Widget for &StatPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 8 || area.height < 4 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let page = look.color("background");
        let reading = self
            .reading_color()
            .filter(|c| look.has_color(c))
            .map(|c| look.color(c));
        let filled = self.mode == ColorMode::Background && reading.is_some() && self.value.is_some();
        let state = if filled { "filled" } else { "rest" };
        let piece = |name: &str, field: &str| {
            self.paint(&format!("{state}.{name}"), field)
                .or_else(|| self.paint(&format!("rest.{name}"), field))
        };
        let ground = if filled {
            reading.unwrap_or(page)
        } else {
            piece("tile", "ground").unwrap_or_else(|| look.color("card"))
        };
        let edge = if filled {
            ground
        } else {
            piece("tile", "edge").unwrap_or_else(|| look.color("border"))
        };
        let ink = if filled {
            look.color("on-fill")
        } else {
            piece("tile", "ink").unwrap_or_else(|| look.color("card-foreground"))
        };
        let quiet = if filled {
            look.color("on-fill")
        } else {
            look.color("muted-foreground")
        };
        Block::new()
            .borders(Borders::ALL)
            .border_set(look.border_set("radius-surface"))
            .border_style(Style::new().fg(t(edge)).bg(t(page)))
            .render(area, buf);
        let inner = Rect::new(area.x + 1, area.y + 1, area.width - 2, area.height - 2);
        buf.set_style(inner, Style::new().bg(t(ground)).fg(t(ink)));
        let pad = by_density(look, 1, 1);
        let room = inner.width.saturating_sub(2 * pad);
        let x = inner.x + pad;
        let mut y = inner.y;

        // The head: the title, the change with what it is against at its end while both fit
        // whole; else the change under the title, what it is against cut.
        let wraps = self.head_wraps(area.width);
        let title_ink = piece("title", "ink").unwrap_or(quiet);
        let mut title_room = room as usize;
        if let Some((figure, compared, key)) = self.change_words() {
            let d_ink = if filled {
                piece("delta", "ink").unwrap_or(ink)
            } else {
                self.paint(&format!("{key}.delta"), "ink").unwrap_or(quiet)
            };
            let style = TextRole::Help.style(look).fg(t(d_ink));
            let fw = text::width(&figure) as u16;
            let (cx, cy) = if wraps {
                (x, y + 1)
            } else {
                let cw = if compared.is_empty() {
                    0
                } else {
                    text::width(compared) as u16 + 1
                };
                title_room = room.saturating_sub(fw + cw + 1) as usize;
                (x + room - fw - cw, y)
            };
            let figure = text::truncate(&figure, room as usize, glyphs.ellipsis);
            buf.set_string(cx, cy, &figure, style);
            let left = room.saturating_sub(cx - x + fw + 1) as usize;
            if !compared.is_empty() && left > 0 {
                let c = text::truncate(compared, left, glyphs.ellipsis);
                buf.set_string(cx + fw + 1, cy, c, style);
            }
        }
        let title = text::truncate(&self.title, title_room, glyphs.ellipsis);
        buf.set_string(x, y, title, TextRole::Label.style(look).fg(t(title_ink)));
        y += u16::from(wraps);
        y += 1;
        if self.focused {
            let ring = look.color("ring");
            buf.set_string(inner.x, inner.y, glyphs.focus_mark, Style::new().fg(t(ring)));
        }

        // The value with its unit, or what stands in its place.
        let value_ink = if filled { ink } else { reading.unwrap_or(ink) };
        match (&self.read, self.value) {
            (PanelRead::Failed(_), _) => {
                let f_ink = piece("failure", "ink").unwrap_or_else(|| look.color("critical-ink"));
                let s = text::truncate(&self.words.failed, room as usize, glyphs.ellipsis);
                buf.set_string(x, y, s, TextRole::Help.style(look).fg(t(f_ink)));
            }
            (PanelRead::Loading(ms), _) => {
                let words = format!("{} {}", look.spinner_frame(*ms), self.words.loading);
                buf.set_string(x, y, words, TextRole::Help.style(look).fg(t(quiet)));
            }
            (_, None) => {
                let n_ink = self.paint("noData.value", "ink").unwrap_or(quiet);
                buf.set_string(
                    x,
                    y,
                    &self.words.no_data,
                    TextRole::DetailTitle.style(look).fg(t(n_ink)),
                );
            }
            (_, Some(v)) => {
                let figure = format_value(v, self.decimals);
                buf.set_string(x, y, &figure, TextRole::Statistic.style(look).fg(t(value_ink)));
                if let Some(unit) = &self.unit {
                    let ux = x + text::width(&figure) as u16 + 1;
                    let u_ink = if reading.is_some() || filled {
                        value_ink
                    } else {
                        piece("unit", "ink").unwrap_or(quiet)
                    };
                    buf.set_string(ux, y, unit, TextRole::Label.style(look).fg(t(u_ink)));
                }
            }
        }
        y += 1;
        let has_value = self.value.is_some() && matches!(self.read, PanelRead::Content);

        // The note, or the stale mark under the value.
        if let Some(since) = &self.stale {
            let s_ink = look
                .paint("dashboard-panel.base.rest.stale", "ink")
                .unwrap_or_else(|| look.color("warning-ink"));
            let s_ink = if filled { ink } else { s_ink };
            buf.set_string(
                x,
                y,
                format!("{} {since}", glyphs.stale),
                TextRole::Help.style(look).fg(t(s_ink)),
            );
            y += 1;
        } else if let Some(note) = &self.note {
            let n_ink = piece("note", "ink").unwrap_or(quiet);
            let s = text::truncate(note, room as usize, glyphs.ellipsis);
            buf.set_string(x, y, s, TextRole::Help.style(look).fg(t(n_ink)));
            y += 1;
        }

        // The meter toward the target: the track, the tick, Target and its figure.
        if let (Some((target, range)), Some(v), true) = (self.target, self.value, has_value) {
            let (lo, hi) = range.unwrap_or((0.0, v.max(target)));
            let w = room.min(cols(192.0)).max(4);
            let at =
                |n: f64| (((n - lo) / (hi - lo).max(f64::EPSILON)).clamp(0.0, 1.0) * (w - 1) as f64).round() as u16;
            let (fill, tick) = (at(v), at(target));
            let track = look.color("muted");
            let tick_ink = piece("tick", "ground").unwrap_or(ink);
            for k in 0..w {
                let (g, c) = if k == tick {
                    (glyphs.ring_start, tick_ink)
                } else if k <= fill {
                    (glyphs.heavy_rule, value_ink)
                } else {
                    (glyphs.heavy_rule, track)
                };
                buf[(x + k, y)].set_symbol(g).set_fg(t(c));
            }
            y += 1;
            let l_ink = piece("targetLabel", "ink").unwrap_or(quiet);
            let label = format!("{} {}", self.words.target, format_value(target, self.decimals));
            buf.set_string(x, y, label, TextRole::Help.style(look).fg(t(l_ink)));
            y += 1;
        }

        // The trend: a sparkline across the foot row, in the value's ink.
        if !self.spark.is_empty() && has_value && y < inner.bottom() {
            let line = sparkline(look, &self.spark, room as usize);
            let s_ink = if reading.is_some() || filled { value_ink } else { quiet };
            buf.set_string(x, inner.bottom() - 1, line, Style::new().fg(t(s_ink)));
        }
    }
}

/// A series of a time series panel: its name, its values (`None` where one is missing), a color
/// token (else the theme's order), and whether it is a dashed reference.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    pub name: String,
    pub values: Vec<Option<f64>>,
    pub color: Option<String>,
    pub dashed: bool,
}

impl Series {
    pub fn new(name: impl Into<String>, values: impl IntoIterator<Item = f64>) -> Series {
        Series {
            name: name.into(),
            values: values.into_iter().map(Some).collect(),
            color: None,
            dashed: false,
        }
    }

    pub fn color(mut self, token: impl Into<String>) -> Self {
        self.color = Some(token.into());
        self
    }

    /// A reference: a dashed line, no area.
    pub fn dashed(mut self) -> Self {
        self.dashed = true;
        self
    }
}

/// The area under a time series' lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fill {
    None,
    #[default]
    Gradient,
    Solid,
}

/// The legend under a time series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Legend {
    #[default]
    List,
    /// Each series' min, max, mean and current value.
    Table,
    None,
}

/// The words a chart says, with the spec's English defaults (`parts/chart`, their message ids
/// `chart.*` and `chartLegend.*`; [`ChartWords::by_id`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartWords {
    pub count: String,
    pub total: String,
    pub change: String,
    /// A waterfall's rises and falls, a candle's.
    pub rise: String,
    pub fall: String,
    /// A funnel stage's share of the first (`82% of first`).
    pub of_first: String,
    pub low: String,
    /// A box plot's quartiles and median, and a point beyond its whiskers.
    pub lower: String,
    pub median: String,
    pub upper: String,
    pub high: String,
    pub outlier: String,
    /// A scatter's one group where no field splits the points.
    pub all: String,
    /// Between a range's ends (`12 to 30`).
    pub to: String,
    /// A candle's open and close.
    pub open: String,
    pub close: String,
    pub target: String,
    pub observed: String,
    pub average: String,
    /// The legend table's heads.
    pub series: String,
    pub min: String,
    pub max: String,
    pub avg: String,
    pub current: String,
    /// The weekdays' names, Monday first: a calendar draws their first letters. sokkel-tui's
    /// words, English unless the app gives its locale's (the web's are its locale library's).
    pub weekdays: [String; 7],
    /// The months' short names, January first: a calendar running its weeks across names each
    /// month over its first week.
    pub months: [String; 12],
}

impl Default for ChartWords {
    fn default() -> Self {
        ChartWords {
            count: "Count".into(),
            total: "Total".into(),
            change: "Change".into(),
            rise: "Rise".into(),
            fall: "Fall".into(),
            of_first: "of first".into(),
            low: "Low".into(),
            lower: "Lower quartile".into(),
            median: "Median".into(),
            upper: "Upper quartile".into(),
            high: "High".into(),
            outlier: "Outlier".into(),
            all: "All".into(),
            to: "to".into(),
            open: "Open".into(),
            close: "Close".into(),
            target: "Target".into(),
            observed: "Observed".into(),
            average: "Average".into(),
            series: "Series".into(),
            min: "Min".into(),
            max: "Max".into(),
            avg: "Avg".into(),
            current: "Current".into(),
            weekdays: [
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
            ]
            .map(String::from),
            months: [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ]
            .map(String::from),
        }
    }
}

impl ChartWords {
    /// A word by its message id (`chart.target`, `chartLegend.min`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "chart.count" => &self.count,
            "chart.total" => &self.total,
            "chart.change" => &self.change,
            "chart.rise" => &self.rise,
            "chart.fall" => &self.fall,
            "chart.ofFirst" => &self.of_first,
            "chart.low" => &self.low,
            "chart.lower" => &self.lower,
            "chart.median" => &self.median,
            "chart.upper" => &self.upper,
            "chart.high" => &self.high,
            "chart.outlier" => &self.outlier,
            "chart.all" => &self.all,
            "chart.to" => &self.to,
            "chart.open" => &self.open,
            "chart.close" => &self.close,
            "chart.target" => &self.target,
            "chart.observed" => &self.observed,
            "chart.average" => &self.average,
            "chartLegend.series" => &self.series,
            "chartLegend.min" => &self.min,
            "chartLegend.max" => &self.max,
            "chartLegend.avg" => &self.avg,
            "chartLegend.current" => &self.current,
            _ => return None,
        })
    }
}

/// A line down the plot at a category (`marks`: where a forecast starts, a release), or across it
/// at a value (`targets`), dashed in its color token, its label written beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartLine {
    /// The category's place (a mark) or the value (a target).
    pub at: f64,
    pub label: Option<String>,
    /// A color token; `muted-foreground` by default.
    pub color: Option<String>,
}

impl ChartLine {
    pub fn new(at: f64) -> ChartLine {
        ChartLine {
            at,
            label: None,
            color: None,
        }
    }

    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    pub fn color(mut self, token: impl Into<String>) -> Self {
        self.color = Some(token.into());
        self
    }
}

/// A scatter's group of points (`x` against `y`), its name and a color token (else the theme's
/// order).
#[derive(Debug, Clone, PartialEq)]
pub struct Points {
    pub name: String,
    pub at: Vec<(f64, f64)>,
    pub color: Option<String>,
}

impl Points {
    pub fn new(name: impl Into<String>, at: impl IntoIterator<Item = (f64, f64)>) -> Points {
        Points {
            name: name.into(),
            at: at.into_iter().collect(),
            color: None,
        }
    }

    pub fn color(mut self, token: impl Into<String>) -> Self {
        self.color = Some(token.into());
        self
    }
}

/// A band of a range or a fan chart along the categories: the series (the fan) it belongs to, its
/// name (a fan's `10-90`), and its low and high at each category (`None` where it has none).
#[derive(Debug, Clone, PartialEq)]
pub struct ChartBand {
    pub of: String,
    pub label: String,
    pub low: Vec<Option<f64>>,
    pub high: Vec<Option<f64>>,
}

impl ChartBand {
    pub fn new(
        of: impl Into<String>,
        label: impl Into<String>,
        low: impl IntoIterator<Item = Option<f64>>,
        high: impl IntoIterator<Item = Option<f64>>,
    ) -> ChartBand {
        ChartBand {
            of: of.into(),
            label: label.into(),
            low: low.into_iter().collect(),
            high: high.into_iter().collect(),
        }
    }
}

/// A category's open, high, low and close for a candlestick chart, and its volume where there is
/// one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candle {
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: Option<f64>,
}

impl Candle {
    pub fn new(open: f64, high: f64, low: f64, close: f64) -> Candle {
        Candle {
            open,
            high: high.max(open).max(close),
            low: low.min(open).min(close),
            close,
            volume: None,
        }
    }

    pub fn volume(mut self, volume: f64) -> Self {
        self.volume = Some(volume);
        self
    }

    /// Whether it rose: it closed at or above its open.
    pub fn rose(&self) -> bool {
        self.close >= self.open
    }
}

/// How a series is drawn in a two-axis or a linked chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChartMark {
    Bar,
    #[default]
    Line,
    /// A line with the area under it filled.
    Area,
}

/// How a two-axis chart draws a series (`layers`): its mark, and whether it reads the right axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartLayer {
    pub mark: ChartMark,
    pub right: bool,
}

/// How a linked chart draws a panel (`panels`): its mark, whether it hangs from its top (its axis
/// running down from zero), and its share of the height against the others'.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkedPanel {
    pub mark: ChartMark,
    pub hang: bool,
    pub weight: f64,
}

impl Default for LinkedPanel {
    fn default() -> Self {
        LinkedPanel {
            mark: ChartMark::Line,
            hang: false,
            weight: 1.0,
        }
    }
}

mod chart;
pub use chart::{
    BarGauge, Bins, ChartKind, ChartPanel, ChartZoom, FirstRow, GaugeBar, GaugePanel, HeatmapPanel, ZoomEnd, ZoomGrab,
};

/// The theme's order for series without a color of their own (parts/chart).
pub const SERIES_ORDER: [&str; 8] = [
    "chart-2",
    "chart-3",
    "chart-4",
    "kind-teal",
    "kind-pink",
    "kind-green",
    "kind-blue",
    "chart-5",
];

/// Values over time in the dashboard panel's frame, from `parts/time-series-panel`, as proposal c4
/// reads it in cells: lines in braille (two by four dots a cell; `*` points in ASCII), a single
/// series' area as block columns (overlapping areas cannot share a cell, so several series draw
/// their lines), the value labels at the plot's start, the category labels under its axis line,
/// grid lines at the value steps and a scale's steps dashed across in their colors, then the legend.
#[derive(Debug, Clone)]
pub struct TimeSeriesPanel<'a> {
    frame: DashboardPanel<'a>,
    x: Vec<String>,
    series: Vec<Series>,
    fill: Fill,
    thresholds: Vec<Threshold>,
    unit: Option<String>,
    decimals: usize,
    min: Option<f64>,
    max: Option<f64>,
    legend: Legend,
    stacked: bool,
    step: bool,
    hidden: Vec<String>,
    legend_focus: Option<usize>,
    marks: Vec<ChartLine>,
    targets: Vec<ChartLine>,
    words: ChartWords,
}

/// Where a time series put its plot, for the pointer and the status line.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Plot {
    body: Rect,
    plot: Rect,
    lo: f64,
    hi: f64,
    label_w: u16,
}

impl<'a> TimeSeriesPanel<'a> {
    /// A time series in `frame`, over the categories `x`.
    pub fn new(frame: DashboardPanel<'a>, x: impl IntoIterator<Item = impl Into<String>>) -> TimeSeriesPanel<'a> {
        TimeSeriesPanel {
            frame,
            x: x.into_iter().map(Into::into).collect(),
            series: Vec::new(),
            fill: Fill::Gradient,
            thresholds: Vec::new(),
            unit: None,
            decimals: 0,
            min: None,
            max: None,
            legend: Legend::List,
            stacked: false,
            step: false,
            hidden: Vec::new(),
            legend_focus: None,
            marks: Vec::new(),
            targets: Vec::new(),
            words: ChartWords::default(),
        }
    }

    /// The series hidden by the legend, by name (`hidden`): not drawn, their entries faded.
    pub fn hidden(mut self, names: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.hidden = names.into_iter().map(Into::into).collect();
        self
    }

    /// Keyboard focus on a legend entry, by its series' place: its ring is drawn.
    pub fn legend_focus(mut self, entry: Option<usize>) -> Self {
        self.legend_focus = entry;
        self
    }

    /// Lines down the plot at categories (`marks`), by the category's place.
    pub fn marks(mut self, marks: impl IntoIterator<Item = ChartLine>) -> Self {
        self.marks = marks.into_iter().collect();
        self
    }

    /// Lines across the plot at values (`targets`), the value axis reaching each.
    pub fn targets(mut self, targets: impl IntoIterator<Item = ChartLine>) -> Self {
        self.targets = targets.into_iter().collect();
        self
    }

    pub fn chart_words(mut self, words: ChartWords) -> Self {
        self.words = words;
        self
    }

    fn shown(&self, k: usize) -> bool {
        !self.hidden.contains(&self.series[k].name)
    }

    /// The legend's entries in a list legend drawn in `area`, by their series' place: a press, or
    /// Enter or Space on one, hides or shows its series (the app keeps [`TimeSeriesPanel::hidden`]).
    pub fn legend_areas(&self, area: Rect) -> Vec<(usize, Rect)> {
        let Some(g) = self.plot(area) else {
            return Vec::new();
        };
        if self.legend != Legend::List {
            return Vec::new();
        }
        let entries = self.entries(self.frame.look);
        // One row, the entries that fit before the first that does not.
        let places = chart::legend_places(&entries, g.body.x, g.plot.bottom() + 2, g.body.right(), 1);
        places
            .iter()
            .enumerate()
            .take_while(|(n, (k, _))| n == k)
            .map(|(_, p)| *p)
            .collect()
    }

    /// The legend's entries: each series, its color, whether it is shown.
    fn entries(&self, look: &Look) -> Vec<chart::Entry> {
        (0..self.series.len())
            .map(|k| chart::Entry {
                name: self.series[k].name.clone(),
                color: self.color_of(look, k),
                shown: self.shown(k),
                figure: None,
                shade: None,
                glyph: None,
            })
            .collect()
    }

    /// The category under a pointer at `at`, in a panel drawn at `area`.
    pub fn category_at(&self, area: Rect, at: ratatui::layout::Position) -> Option<usize> {
        let g = self.plot(area)?;
        let n = self.x.len();
        let band = Rect {
            height: g.plot.height + 1,
            ..g.plot
        };
        if n == 0 || !band.contains(at) {
            return None;
        }
        let f = (at.x - g.plot.x) as f64 / (g.plot.width.max(2) - 1) as f64;
        Some(((f * (n.max(2) - 1) as f64).round() as usize).min(n - 1))
    }

    /// What the status line says for a hovered or focused category (the tooltip, principle 23):
    /// the category, then each shown series' name and figure; a missing figure is left out.
    pub fn say(&self, category: usize) -> Option<String> {
        let x = self.x.get(category)?;
        let unit = self.unit.as_deref().map(|u| format!(" {u}")).unwrap_or_default();
        let figures: Vec<String> = self
            .series
            .iter()
            .enumerate()
            .filter(|(k, _)| self.shown(*k))
            .filter_map(|(_, s)| {
                let v = s.values.get(category).copied().flatten()?;
                Some(format!("{} {}{unit}", s.name, self.figure(v)))
            })
            .collect();
        Some(format!("{x}  {}", figures.join(", ")))
    }

    /// The plot's room in a panel drawn at `area`, and the value axis' ends.
    fn plot(&self, area: Rect) -> Option<Plot> {
        let body = self.frame.layout(area).body;
        let legend = self.legend_rows();
        if body.width < 12 || body.height < legend + 3 {
            return None;
        }
        let (lo, hi) = self.bounds();
        let mid = chart::middle((lo, hi), self.least()).unwrap_or(lo);
        let labels = [hi, mid, lo].map(|v| self.figure(v));
        let label_w = labels.iter().map(|l| text::width(l)).max().unwrap_or(0) as u16;
        let plot = Rect::new(
            body.x + label_w + 1,
            body.y,
            body.width.saturating_sub(label_w + 1),
            body.height.saturating_sub(legend + 2),
        );
        (plot.width >= 4 && plot.height >= 1).then_some(Plot {
            body,
            plot,
            lo,
            hi,
            label_w,
        })
    }

    pub fn series(mut self, series: impl IntoIterator<Item = Series>) -> Self {
        self.series = series.into_iter().collect();
        self
    }

    pub fn fill(mut self, fill: Fill) -> Self {
        self.fill = fill;
        self
    }

    /// A scale whose steps after the first are drawn dashed across.
    pub fn thresholds(mut self, scale: impl IntoIterator<Item = Threshold>) -> Self {
        self.thresholds = scale.into_iter().collect();
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// Places each figure is written with. The value axis never writes a figure closer than one
    /// step of the last place (parts/chart's `minStep`: 1 for 0, 0.1 for 1), so a panel of counts
    /// is written at whole figures.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    /// The value axis' ends, else from the values (and the scale's steps), from zero.
    pub fn range(mut self, min: Option<f64>, max: Option<f64>) -> Self {
        (self.min, self.max) = (min, max);
        self
    }

    /// The series stacked, each over the one before: in cells a column of blocks a category, each
    /// series' share in its color, a boundary inside a cell drawn by the block's ink (the lower
    /// series) over its ground (the upper one). A dashed reference stays a line.
    pub fn stacked(mut self, on: bool) -> Self {
        self.stacked = on;
        self
    }

    /// Lines in steps: a value held across to the next, then a jump.
    pub fn step(mut self, on: bool) -> Self {
        self.step = on;
        self
    }

    pub fn legend(mut self, legend: Legend) -> Self {
        self.legend = legend;
        self
    }

    /// The frame, for its layout and its tools.
    pub fn frame(&self) -> &DashboardPanel<'a> {
        &self.frame
    }

    fn color_of(&self, look: &Look, k: usize) -> Rgba {
        chart::series_color(look, self.series[k].color.as_deref(), k)
    }

    /// Each category's stacked total of the series that are not references.
    fn totals(&self) -> Vec<f64> {
        let m = self.series.iter().map(|s| s.values.len()).max().unwrap_or(0);
        (0..m)
            .map(|i| {
                self.series
                    .iter()
                    .filter(|s| !s.dashed && !self.hidden.contains(&s.name))
                    .filter_map(|s| s.values.get(i).copied().flatten())
                    .sum()
            })
            .collect()
    }

    fn bounds(&self) -> (f64, f64) {
        let totals = if self.stacked { self.totals() } else { Vec::new() };
        let values = self
            .series
            .iter()
            .enumerate()
            .filter(|(k, _)| self.shown(*k))
            .flat_map(|(_, s)| s.values.iter().flatten().copied())
            .chain(totals);
        // The value axis reaches each target and each step.
        let steps = self
            .thresholds
            .iter()
            .filter_map(|t| t.value)
            .chain(self.targets.iter().map(|t| t.at));
        let (lo, hi) = values
            .chain(steps)
            .fold((0.0f64, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let lo = self.min.unwrap_or(lo);
        let hi = self.max.unwrap_or(if hi <= lo { lo + 1.0 } else { hi });
        chart::held((lo, hi), self.least(), (self.min.is_some(), self.max.is_some()))
    }

    /// The value axis' least step: one step of the last place `decimals` writes.
    fn least(&self) -> f64 {
        chart::min_step_of(self.decimals)
    }

    fn figure(&self, v: f64) -> String {
        format_value(v, self.decimals)
    }

    /// The legend's rows: one for a list, a head and one per series for a table.
    fn legend_rows(&self) -> u16 {
        match self.legend {
            Legend::None => 0,
            Legend::List => 1,
            Legend::Table => 1 + self.series.len() as u16,
        }
    }
}

impl Widget for &TimeSeriesPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self.frame).render(area, buf);
        if self.frame.read != PanelRead::Content {
            return;
        }
        let look = self.frame.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let Some(Plot {
            body,
            plot,
            lo,
            hi,
            label_w,
        }) = self.plot(area)
        else {
            return;
        };
        if body.bottom() > buf.area.bottom() || body.right() > buf.area.right() {
            return;
        }
        let inks = chart::Inks::of(&self.frame);
        let (quiet, ground) = (inks.quiet, inks.ground);
        let figure = |v: f64| self.figure(v);
        // The value labels and the grid lines across at them, the scale's steps dashed across.
        chart::value_axis(buf, look, &inks, body.x, label_w, plot, (lo, hi), self.least(), &figure);
        chart::steps_across(buf, look, &inks, plot, (lo, hi), &self.thresholds, &figure);
        // The axis line under the plot, and the category labels under it at their points.
        let n = self.x.len().max(1);
        let x_of = |i: f64| plot.x + ((i / (n.max(2) - 1) as f64) * (plot.width - 1) as f64).round() as u16;
        chart::category_axis(buf, look, &inks, plot, &self.x, &|i| x_of(i as f64));
        let axis_y = plot.bottom();

        // The series: one with an area as block columns; lines in braille (points in ASCII).
        let unicode = glyphs.spark[7] == "█";
        let area_series = self.fill != Fill::None
            && self
                .series
                .iter()
                .enumerate()
                .filter(|(k, s)| !s.dashed && self.shown(*k))
                .count()
                == 1;
        let (pw, ph) = if unicode {
            (2 * plot.width as usize, 4 * plot.height as usize)
        } else {
            (plot.width as usize, plot.height as usize)
        };
        let mut dots: Vec<Vec<(u8, Option<Rgba>)>> = vec![vec![(0, None); plot.width as usize]; plot.height as usize];
        let px_y = |v: f64| -> usize {
            let f = ((hi - v) / (hi - lo).max(f64::EPSILON)).clamp(0.0, 1.0);
            (f * (ph - 1) as f64).round() as usize
        };
        if self.stacked {
            // Each cell column: the series' shares of its categories' means, stacked from the base.
            let solid: Vec<usize> = (0..self.series.len())
                .filter(|&k| !self.series[k].dashed && self.shown(k))
                .collect();
            let m = self.series.iter().map(|s| s.values.len()).max().unwrap_or(0);
            let scale = |v: f64| ((v - lo.min(0.0)) / (hi - lo).max(f64::EPSILON)).max(0.0) * plot.height as f64 * 8.0;
            for cx in 0..plot.width as usize {
                if m == 0 {
                    break;
                }
                let a = cx * m / plot.width as usize;
                let b = ((cx + 1) * m / plot.width as usize).max(a + 1).min(m);
                // The tops of each series' band, in eighths of a cell from the base.
                let mut tops: Vec<(u16, Rgba)> = Vec::new();
                let mut sum = 0.0;
                for &k in &solid {
                    let vals: Vec<f64> = (a..b)
                        .filter_map(|i| self.series[k].values.get(i).copied().flatten())
                        .collect();
                    if vals.is_empty() {
                        continue;
                    }
                    sum += vals.iter().sum::<f64>() / vals.len() as f64;
                    tops.push((scale(sum).round() as u16, self.color_of(look, k)));
                }
                for r in 0..plot.height {
                    let (lo8, hi8) = (r * 8, r * 8 + 8);
                    // The band at the cell's foot, and the next band up if one ends inside it.
                    let Some(at) = tops.iter().position(|(top, _)| *top > lo8) else {
                        break;
                    };
                    let (top, color) = tops[at];
                    let y = plot.bottom() - 1 - r;
                    let cell = &mut buf[(plot.x + cx as u16, y)];
                    if top >= hi8 {
                        cell.set_symbol(glyphs.spark[7]).set_fg(t(color)).set_bg(t(ground));
                    } else {
                        let above = tops.get(at + 1).map_or(ground, |(_, c)| *c);
                        cell.set_symbol(glyphs.spark[(top - lo8).max(1) as usize - 1])
                            .set_fg(t(color))
                            .set_bg(t(above));
                    }
                }
            }
        }
        for (k, s) in self.series.iter().enumerate() {
            let color = self.color_of(look, k);
            let m = s.values.len();
            if m == 0 || (self.stacked && !s.dashed) || !self.shown(k) {
                continue;
            }
            let px_x = |i: usize| if m < 2 { 0 } else { i * (pw - 1) / (m - 1) };
            if area_series && !s.dashed {
                // Block columns: each cell column the mean of its values, in eighths of a cell.
                for cx in 0..plot.width as usize {
                    let a = cx * m / plot.width as usize;
                    let b = ((cx + 1) * m / plot.width as usize).max(a + 1).min(m);
                    let vals: Vec<f64> = s.values[a..b].iter().flatten().copied().collect();
                    if vals.is_empty() {
                        continue;
                    }
                    let v = vals.iter().sum::<f64>() / vals.len() as f64;
                    let eighths = (((v - lo) / (hi - lo).max(f64::EPSILON)).clamp(0.0, 1.0) * plot.height as f64 * 8.0)
                        .round() as u16;
                    for r in 0..plot.height {
                        let filled = eighths.saturating_sub(r * 8).min(8);
                        if filled == 0 {
                            break;
                        }
                        let y = plot.bottom() - 1 - r;
                        let g = glyphs.spark[(filled - 1) as usize];
                        buf[(plot.x + cx as u16, y)]
                            .set_symbol(g)
                            .set_fg(t(color))
                            .set_bg(t(ground));
                    }
                }
                continue;
            }
            // A line: each value's dot, joined down or up to the next.
            let mut last: Option<(usize, usize)> = None;
            for (i, v) in s.values.iter().enumerate() {
                let Some(v) = v else {
                    last = None;
                    continue;
                };
                let (x, y) = (px_x(i), px_y(*v));
                let (x0, y0) = last.unwrap_or((x, y));
                for xx in x0..=x {
                    if s.dashed && (xx / 2) % 2 == 1 {
                        continue;
                    }
                    let f = if x == x0 {
                        1.0
                    } else {
                        (xx - x0) as f64 / (x - x0) as f64
                    };
                    let yy = if self.step && xx < x {
                        y0
                    } else {
                        (y0 as f64 + (y as f64 - y0 as f64) * f).round() as usize
                    };
                    let prev = if xx == x0 || self.step {
                        if self.step && xx == x { y0 } else { yy }
                    } else {
                        (y0 as f64 + (y as f64 - y0 as f64) * ((xx - 1 - x0) as f64 / (x - x0).max(1) as f64)).round()
                            as usize
                    };
                    for py in prev.min(yy)..=prev.max(yy) {
                        let (cx, cy) = if unicode { (xx / 2, py / 4) } else { (xx, py) };
                        if cy >= dots.len() || cx >= dots[0].len() {
                            continue;
                        }
                        let bit = if unicode {
                            match (xx % 2, py % 4) {
                                (0, 3) => 0x40,
                                (1, 3) => 0x80,
                                (0, r) => 1 << r,
                                (_, r) => 8 << r,
                            }
                        } else {
                            1
                        };
                        dots[cy][cx].0 |= bit;
                        dots[cy][cx].1 = Some(color);
                    }
                }
                last = Some((x, y));
            }
        }
        for (cy, row) in dots.iter().enumerate() {
            for (cx, (bits, color)) in row.iter().enumerate() {
                if *bits == 0 {
                    continue;
                }
                let g = if unicode {
                    char::from_u32(0x2800 + *bits as u32).unwrap_or(' ').to_string()
                } else {
                    "*".to_string()
                };
                let cell = &mut buf[(plot.x + cx as u16, plot.y + cy as u16)];
                // Over a stacked block the dots take the block's own color as their ground, so
                // the line reads across the bars without cutting them.
                if cell.symbol().trim().is_empty() || cell.symbol() == glyphs.dot {
                    cell.set_bg(t(ground));
                } else if let ratatui::style::Color::Reset = cell.bg {
                    cell.set_bg(t(ground));
                } else {
                    let under = cell.fg;
                    cell.set_bg(under);
                }
                cell.set_symbol(&g);
                if let Some(c) = color {
                    cell.set_fg(t(*c));
                }
            }
        }

        // Marks and targets over the series: the marks first, so a target's label stays whole.
        chart::marks_down(buf, look, &inks, plot, &self.marks, &x_of);
        chart::targets_across(buf, look, &inks, plot, (lo, hi), &self.targets, &figure);
        // The legend: a row of swatches and names, or a table of each series' figures.
        let help = inks.help(look);
        let ly = axis_y + 2;
        let swatch = glyphs.swatch;
        match self.legend {
            Legend::None => {}
            Legend::List => {
                let entries = self.entries(look);
                let places = self.legend_areas(area);
                chart::draw_legend(buf, look, &inks, &entries, &places, self.legend_focus, body.x);
            }
            Legend::Table => {
                let unit = self.unit.as_deref().map(|u| format!(" {u}")).unwrap_or_default();
                let w = &self.words;
                let heads = [w.min.as_str(), w.max.as_str(), w.avg.as_str(), w.current.as_str()];
                let cw = 10u16;
                let name_w = body.width.saturating_sub(cw * 4);
                buf.set_string(body.x + 2, ly, &w.series, help.fg(t(quiet)));
                for (i, h) in heads.iter().enumerate() {
                    let hx = body.x + name_w + cw * i as u16 + cw - text::width(h) as u16;
                    buf.set_string(hx, ly, h, help.fg(t(quiet)));
                }
                for (k, s) in self.series.iter().enumerate() {
                    let y = ly + 1 + k as u16;
                    if y >= body.bottom() {
                        break;
                    }
                    buf.set_string(
                        body.x,
                        y,
                        swatch,
                        Style::new().fg(t(self.color_of(look, k))).bg(t(ground)),
                    );
                    let name = text::truncate(&s.name, name_w.saturating_sub(3) as usize, glyphs.ellipsis);
                    buf.set_string(body.x + 2, y, name, help.fg(t(look.color("foreground"))));
                    let vals: Vec<f64> = s.values.iter().flatten().copied().collect();
                    let stat = |f: &dyn Fn(&[f64]) -> f64| {
                        if vals.is_empty() {
                            glyphs.missing.to_string()
                        } else {
                            format!("{}{unit}", self.figure(f(&vals)))
                        }
                    };
                    let figures = [
                        stat(&|v| v.iter().copied().fold(f64::MAX, f64::min)),
                        stat(&|v| v.iter().copied().fold(f64::MIN, f64::max)),
                        stat(&|v| v.iter().sum::<f64>() / v.len() as f64),
                        stat(&|v| *v.last().unwrap_or(&0.0)),
                    ];
                    for (i, f) in figures.iter().enumerate() {
                        let fx = body.x + name_w + cw * i as u16 + cw - text::width(f) as u16;
                        buf.set_string(fx, y, f, help.fg(t(look.color("foreground"))));
                    }
                }
            }
        }
    }
}

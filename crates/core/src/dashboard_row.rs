//! Dashboard row, from sokkel-design `parts/dashboard-row`.
//!
//! A collapsible group of a dashboard's panels under a heading (Overview, Latency). The head is
//! the toggle (the chevron, the title and, while collapsed, how many panels the row holds), a rule
//! running to the end and the app's actions; under it the panels stand in a grid of their own
//! ([`crate::dashboard::grid`]), gone while collapsed.
//!
//! The spec carries no `cells` note yet; this is sokkel-tui's reading (proposal c122):
//! - The head is one row (28 px). The toggle is padded a column at each end, the pad columns
//!   holding `focus-ring-start` and `focus-ring-end` in `ring` while it has keyboard focus, as an
//!   unfoldable's row holds them: then `chevron-down` while open and `chevron-right` while
//!   collapsed (turned a quarter to point at the title) in `muted-foreground`, a column, the title
//!   in the body role (`text.sm` at 450 is not bold in a cell) cut with the ellipsis, and while
//!   collapsed the count a column after it (`dashboardRow.panels`) in `muted-foreground`. The
//!   toggle narrows before the rule does: the title is cut first.
//! - A column, then `rule` in `border` across the room to the actions, a column before them; the
//!   actions are the app's, in the columns it asks for ([`DashboardRow::actions`],
//!   [`DashboardRow::actions_area`]).
//! - The grid starts on the row under the head: 6 px between them is no blank row. A dense grid
//!   draws as any grid in cells (dashboard-grid's `cells` note).
//! - Hover puts the toggle's words in `foreground`, as they stand on the page; without color,
//!   keyboard focus is the ring's glyphs too.

use crate::chip::put;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// The words a dashboard row says, with sokkel-ui's English defaults (`dashboardRow.*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DashboardRowWords {
    /// How many panels a collapsed row holds, one.
    pub panel: String,
    /// How many panels a collapsed row holds, other counts.
    pub panels: String,
}

impl Default for DashboardRowWords {
    fn default() -> Self {
        DashboardRowWords {
            panel: "{count} panel".into(),
            panels: "{count} panels".into(),
        }
    }
}

impl DashboardRowWords {
    /// The count as a collapsed row says it: `3 panels`, `1 panel`, `1,200 panels`.
    pub fn panels(&self, count: usize) -> String {
        let words = if count == 1 { &self.panel } else { &self.panels };
        words.replace("{count}", &crate::table::count(count))
    }
}

/// A dashboard row's pieces in its area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DashboardRowLayout {
    /// The head row.
    pub head: Rect,
    /// The toggle, its pad columns included.
    pub toggle: Rect,
    /// The app's actions at the head's end; empty without.
    pub actions: Rect,
    /// Where the row's grid goes while it is open.
    pub grid: Option<Rect>,
}

/// A dashboard row. Build it each frame with whether it is open; draw its head and lay its panels
/// with [`crate::dashboard::grid`] in [`DashboardRowLayout::grid`].
#[derive(Debug, Clone)]
pub struct DashboardRow<'a> {
    look: &'a Look,
    title: String,
    count: Option<usize>,
    open: bool,
    dense: bool,
    actions: u16,
    focused: bool,
    hovered: bool,
    words: DashboardRowWords,
}

impl<'a> DashboardRow<'a> {
    /// An open row headed `title`.
    pub fn new(look: &'a Look, title: impl Into<String>) -> DashboardRow<'a> {
        DashboardRow {
            look,
            title: title.into(),
            count: None,
            open: true,
            dense: true,
            actions: 0,
            focused: false,
            hovered: false,
            words: DashboardRowWords::default(),
        }
    }

    /// How many panels the row holds, said after the title while it is collapsed.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// Whether the row is open (the app holds it; `defaultOpen` is the app's first value, true).
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Whether its grid packs the panels (`dense`, true by default). In cells a dense grid draws
    /// as any grid: 6 px and 16 px both read a column across and a row down.
    pub fn dense(mut self, dense: bool) -> Self {
        self.dense = dense;
        self
    }

    pub fn is_dense(&self) -> bool {
        self.dense
    }

    /// The columns the app's actions take at the head's end.
    pub fn actions(mut self, columns: u16) -> Self {
        self.actions = columns;
        self
    }

    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    pub fn hovered(mut self, on: bool) -> Self {
        self.hovered = on;
        self
    }

    pub fn words(mut self, words: DashboardRowWords) -> Self {
        self.words = words;
        self
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The rows it takes with its grid `grid_rows` tall: the head, and the grid while open.
    pub fn height(&self, grid_rows: u16) -> u16 {
        1 + if self.open { grid_rows } else { 0 }
    }

    /// The count's words while collapsed.
    fn count_words(&self) -> Option<String> {
        (!self.open).then_some(self.count?).map(|n| self.words.panels(n))
    }

    /// The toggle's own width: its pad columns, the chevron, the title and the count.
    fn toggle_width(&self) -> u16 {
        let count = self.count_words().map_or(0, |c| text::width(&c) + 1);
        (4 + text::width(&self.title) + count) as u16
    }

    /// Its pieces in `area`.
    pub fn layout(&self, area: Rect) -> DashboardRowLayout {
        let head = Rect::new(area.x, area.y, area.width, area.height.min(1));
        let actions_w = self.actions.min(head.width.saturating_sub(6));
        let actions = Rect::new(head.right() - actions_w, head.y, actions_w, head.height);
        // The toggle narrows before the rule: it keeps what the actions and a column leave.
        let room = head
            .width
            .saturating_sub(if actions_w > 0 { actions_w + 1 } else { 0 });
        let toggle = Rect::new(head.x, head.y, self.toggle_width().min(room), head.height);
        let grid = (self.open && area.height > 1)
            .then(|| Rect::new(area.x, area.y + 1, area.width, area.height - 1));
        DashboardRowLayout {
            head,
            toggle,
            actions,
            grid,
        }
    }

    /// Where the app draws its actions in `area`.
    pub fn actions_area(&self, area: Rect) -> Rect {
        self.layout(area).actions
    }

    /// A key while the toggle has focus: Enter or Space gives the open state asked for.
    pub fn handle(&self, key: KeyPress) -> Option<bool> {
        (key.is(Key::Enter) || key.is(Key::Char(' '))).then_some(!self.open)
    }

    /// A press on the toggle in `area` gives the open state asked for.
    pub fn pointer(&self, area: Rect, p: Pointer) -> Option<bool> {
        (p.kind == PointerKind::Press && self.layout(area).toggle.contains(p.at)).then_some(!self.open)
    }

    /// Whether the pointer at `p` is over the toggle: its hover.
    pub fn over(&self, area: Rect, p: Pointer) -> bool {
        self.layout(area).toggle.contains(p.at)
    }

    /// What the status line says while the toggle has focus: the title, and the count while
    /// collapsed.
    pub fn tip(&self) -> Option<String> {
        self.focused.then(|| match self.count_words() {
            Some(c) => format!("{}, {c}", self.title),
            None => self.title.clone(),
        })
    }
}

impl Widget for DashboardRow<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &DashboardRow<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 4 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let l = self.layout(area);
        let y = l.head.y;
        let quiet = look
            .paint("dashboard-row.base.rest.chevron", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let ink = if self.hovered {
            look.paint("dashboard-row.base.hover.toggle", "ink")
        } else {
            look.paint("dashboard-row.base.rest.toggle", "ink")
        }
        .unwrap_or_else(|| look.color("foreground"));
        let end = l.toggle.right().saturating_sub(1);
        let chevron = if self.open {
            glyphs.chevron_down
        } else {
            glyphs.chevron
        };
        put(buf, l.toggle.x + 1, y, end, chevron, Style::new().fg(t(quiet)));
        let x = l.toggle.x + 3;
        let count = self.count_words();
        let count_w = count.as_ref().map_or(0, |c| text::width(c) as u16 + 1);
        // The title is cut first; the count goes only where a column of title is left.
        let (title_room, count) = match count {
            Some(c) if end.saturating_sub(x) > count_w => (end - x - count_w, Some(c)),
            _ => (end.saturating_sub(x), None),
        };
        let title = text::truncate(&self.title, title_room as usize, glyphs.ellipsis);
        let after = put(buf, x, y, end, &title, TextRole::Body.style(look).fg(t(ink)));
        if let Some(c) = count {
            let ci = look
                .paint("dashboard-row.base.collapsed.count", "ink")
                .unwrap_or_else(|| look.color("muted-foreground"));
            put(buf, after + 1, y, end, &c, TextRole::Body.style(look).fg(t(ci)));
        }
        if self.focused {
            let ring = look
                .ring("dashboard-row.base.focus.toggle", "ring")
                .unwrap_or_else(|| look.color("ring"));
            buf[(l.toggle.x, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
            buf[(end, y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
        }
        // The rule from a column after the toggle to a column before the actions.
        let rule_end = if l.actions.width > 0 {
            l.actions.x.saturating_sub(1)
        } else {
            l.head.right()
        };
        let rule = look
            .paint("dashboard-row.base.rest.rule", "ground")
            .unwrap_or_else(|| look.color("border"));
        for rx in (l.toggle.right() + 1)..rule_end {
            buf[(rx, y)].set_symbol(glyphs.rule).set_fg(t(rule));
        }
    }
}

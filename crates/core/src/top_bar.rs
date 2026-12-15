//! TopBar, from sokkel-design `parts/top-bar`.
//!
//! The thin bar over the content: the menu button below md, the search field, the trail of places
//! above the page, the command palette's button with its keys, and the app's actions. The trail
//! lives here, never in the page header (principle 8).
//!
//! In cells (the part's `cells` note) the bar is one row, a column of padding at each end, its
//! groups two columns apart. The menu button is three columns, below md only (at every width or
//! none, as the shell's `railMode` asks: [`TopBar::menu_button`]). The search field is
//! 27 columns, 30 from lg. Crumbs have the chevron between them with a column each side; below md
//! the last crumb stands alone, after `chevron-left` when there is a way back. The palette's button
//! carries its keys; below md it is the search icon alone. The rule under the bar is a row at
//! regular and none at compact, as the status line's over the foot. With `panelToggle` the bar's
//! end keeps 6 columns (48 px) for the shell's panel toggle, where it keeps 1 without.
//!
//! With `center` ([`TopBar::center`]) the app's controls stand in the bar's middle, a column apart
//! (6 px), centered on the bar whatever its start and end hold; the trail gives way before them,
//! two columns kept. Below md they take a row of their own under the start and the end, centered,
//! and the bar grows by that row ([`TopBar::rows`]); the 4 px between and around the two rows is
//! no row. Each is a focus stop after the trail's crumbs and before the palette's button, in the
//! bar's order ([`TopBarFocus::Center`]).

use crate::button::Button;
use crate::cells::{by_density, cols};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// The words a top bar says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopBarWords {
    pub search: String,
    pub palette: String,
    pub trail: String,
}

impl Default for TopBarWords {
    fn default() -> Self {
        TopBarWords {
            search: "Search".into(),
            palette: "Open the command palette".into(),
            trail: "Where you are".into(),
        }
    }
}

/// Which of the bar's controls has keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TopBarFocus {
    #[default]
    None,
    Menu,
    Search,
    /// A crumb that is a link, by its place in the trail.
    Crumb(usize),
    Palette,
    /// An action, by its place.
    Action(usize),
    /// A control in the bar's middle (`center`), by its place.
    Center(usize),
}

/// Where the bar put its controls, for focus stops and presses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TopBarLayout {
    pub menu: Option<Rect>,
    pub search: Option<Rect>,
    pub crumbs: Vec<Rect>,
    pub palette: Option<Rect>,
    pub actions: Vec<Rect>,
    /// The controls in the bar's middle (`center`); below md on the bar's second row.
    pub center: Vec<Rect>,
}

/// The bar over the content.
#[derive(Debug, Clone)]
pub struct TopBar<'a> {
    look: &'a Look,
    trail: Vec<String>,
    narrow: bool,
    wide: bool,
    search: Option<String>,
    palette: bool,
    shortcut: String,
    actions: Vec<Button<'a>>,
    center: Vec<Button<'a>>,
    focus: TopBarFocus,
    words: TopBarWords,
    panel_toggle: bool,
    menu: Option<bool>,
}

impl<'a> TopBar<'a> {
    pub fn new(look: &'a Look) -> TopBar<'a> {
        TopBar {
            look,
            trail: Vec::new(),
            narrow: false,
            wide: false,
            search: None,
            palette: true,
            shortcut: "Ctrl K".into(),
            actions: Vec::new(),
            center: Vec::new(),
            focus: TopBarFocus::None,
            words: TopBarWords::default(),
            panel_toggle: false,
            menu: None,
        }
    }

    /// Whether the bar draws the menu button that opens the rail as the drawer, whatever the
    /// window's width: the shell's `railMode` hidden draws it at every width, none at none. Left
    /// alone, it is drawn below md.
    pub fn menu_button(mut self, on: bool) -> Self {
        self.menu = Some(on);
        self
    }

    fn has_menu(&self) -> bool {
        self.menu.unwrap_or(self.narrow)
    }

    /// The places above the page, the page itself last.
    pub fn trail(mut self, crumbs: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.trail = crumbs.into_iter().map(Into::into).collect();
        self
    }

    /// The window's width decides the bar's form: below md (`narrow`), from lg (`wide`).
    pub fn window(mut self, width: crate::cells::Width) -> Self {
        self.narrow = width == crate::cells::Width::Narrow;
        self.wide = width == crate::cells::Width::Wide;
        self
    }

    /// The search field, holding `query` (empty: its placeholder).
    pub fn search(mut self, query: impl Into<String>) -> Self {
        self.search = Some(query.into());
        self
    }

    /// The palette's button, and its keys as the app writes them (`Ctrl K`).
    pub fn palette(mut self, on: bool, shortcut: impl Into<String>) -> Self {
        self.palette = on;
        self.shortcut = shortcut.into();
        self
    }

    pub fn actions(mut self, actions: impl IntoIterator<Item = Button<'a>>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    /// Controls in the bar's middle (`center`: play controls, a mode switch), a column apart,
    /// centered on the bar; below md a row of their own under the start and the end.
    pub fn center(mut self, controls: impl IntoIterator<Item = Button<'a>>) -> Self {
        self.center = controls.into_iter().collect();
        self
    }

    /// The rows this bar takes: its row, below md a second for its `center`, and the rule at
    /// regular.
    pub fn rows(&self) -> u16 {
        TopBar::height(self.look) + u16::from(self.narrow && !self.center.is_empty())
    }

    /// The shell's panel toggle stands over the bar's end (`panelToggle`): the bar keeps 6 columns
    /// (48 px) there for it. The shell sets it while its panel is closed or a sheet.
    pub fn panel_toggle(mut self, on: bool) -> Self {
        self.panel_toggle = on;
        self
    }

    /// Whether it has a search field.
    pub fn has_search(&self) -> bool {
        self.search.is_some()
    }

    pub fn focus(mut self, focus: TopBarFocus) -> Self {
        self.focus = focus;
        self
    }

    pub fn words(mut self, words: TopBarWords) -> Self {
        self.words = words;
        self
    }

    /// The rows it takes: the bar, and its rule at regular.
    pub fn height(look: &Look) -> u16 {
        1 + by_density(look, 1, 0)
    }

    fn search_w(&self) -> u16 {
        if self.wide { cols(256.0) } else { cols(224.0) }
    }

    /// The palette's button: below md an icon; beside the search field its keys alone (or the
    /// magnifier where it has none); with no field, field-like and 224 px wide, the magnifier, the
    /// word Search and the keys.
    fn palette_w(&self) -> u16 {
        if self.narrow {
            3
        } else if self.search.is_some() {
            if self.shortcut.is_empty() {
                3
            } else {
                text::width(&self.shortcut) as u16 + 2
            }
        } else {
            let own = text::width(&self.words.search) + text::width(&self.shortcut) + 7;
            crate::cells::cols(224.0).max(own as u16)
        }
    }

    /// Where the controls land in `area`.
    pub fn layout(&self, area: Rect) -> TopBarLayout {
        let mut out = TopBarLayout::default();
        let y = area.y;
        let mut x = area.x + 1;
        if self.has_menu() {
            out.menu = Some(Rect::new(x, y, 3, 1));
            x += 3 + 2;
        }
        if !self.narrow && self.search.is_some() {
            let w = self.search_w().min(area.width / 3);
            out.search = Some(Rect::new(x, y, w, 1));
            x += w + 2;
        }
        // At the end: the palette's button, then the actions a column apart.
        let mut end = area.right().saturating_sub(if self.panel_toggle { 6 } else { 1 });
        let mut acts: Vec<Rect> = Vec::new();
        for b in self.actions.iter().rev() {
            end = end.saturating_sub(b.width());
            acts.push(Rect::new(end, y, b.width(), 1));
            end = end.saturating_sub(1);
        }
        acts.reverse();
        out.actions = acts;
        // The middle: centered on the bar, a column apart; below md on the row under it.
        let center_w: u16 =
            self.center.iter().map(Button::width).sum::<u16>() + self.center.len().saturating_sub(1) as u16;
        if !self.center.is_empty() {
            let cy = if self.narrow { y + 1 } else { y };
            let mut cx = area.x + area.width.saturating_sub(center_w) / 2;
            for b in &self.center {
                out.center.push(Rect::new(cx, cy, b.width(), 1));
                cx += b.width() + 1;
            }
        }
        if self.palette {
            let w = self.palette_w();
            out.palette = Some(Rect::new(end.saturating_sub(w), y, w, 1));
        }
        // The trail, or below md its last crumb alone, in the room left before the palette's button
        // or the actions (two columns kept, 12 px): where its crumbs do not fit, each gives way by
        // its share and is cut with an ellipsis, as sokkel-ui's crumbs shrink and truncate.
        let shown: Vec<(usize, &String)> = if self.narrow {
            self.trail
                .iter()
                .enumerate()
                .skip(self.trail.len().saturating_sub(1))
                .collect()
        } else {
            self.trail.iter().enumerate().collect()
        };
        if self.narrow && self.trail.len() > 1 {
            x += 2;
        }
        let mut limit = out.palette.or(out.actions.first().copied()).map_or(
            area.right().saturating_sub(if self.panel_toggle { 6 } else { 0 }),
            |r| r.x.saturating_sub(2),
        );
        if !self.narrow
            && let Some(c) = out.center.first()
        {
            limit = limit.min(c.x.saturating_sub(2));
        }
        let gaps = 3 * shown.len().saturating_sub(1) as u16;
        let room = limit.saturating_sub(x).saturating_sub(gaps);
        let mut widths: Vec<u16> = shown.iter().map(|(_, c)| text::width(c) as u16).collect();
        let total: u16 = widths.iter().sum();
        if total > room {
            let over = total - room;
            let mut given = 0u16;
            for w in widths.iter_mut() {
                let cut = ((over as u32 * *w as u32).div_ceil(total.max(1) as u32) as u16).min(over - given);
                let keep = (*w).saturating_sub(cut).max(2.min(*w));
                given += *w - keep;
                *w = keep;
            }
        }
        for (k, w) in widths.iter().enumerate() {
            if x >= limit {
                break;
            }
            let w = (*w).min(limit - x);
            out.crumbs.push(Rect::new(x, y, w, 1));
            x += w;
            if k + 1 < shown.len() {
                x += 3;
            }
        }
        out
    }
}

impl Widget for TopBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &TopBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 8 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bar = "top-bar.base.rest.bar";
        let ground = look.paint(bar, "ground").unwrap_or_else(|| look.color("sidebar"));
        buf.set_style(area, Style::new().bg(t(ground)));
        // Below md the middle's row stands under the bar's, the rule under both.
        let second = u16::from(self.narrow && !self.center.is_empty());
        if area.height >= 2 + second && by_density(look, 1, 0) == 1 {
            let rule = look.paint(bar, "rule").unwrap_or(ground);
            for x in area.x..area.right() {
                buf[(x, area.y + 1 + second)].set_symbol(glyphs.rule).set_fg(t(rule));
            }
        }
        let row = Rect { height: 1, ..area };
        let layout = self.layout(row);
        let ink = |key: &str| look.paint(&format!("top-bar.base.{key}"), "ink");
        let ring = look.color("ring");
        let ring_at = |buf: &mut Buffer, r: Rect| {
            if r.x > area.x {
                buf[(r.x - 1, r.y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
            }
            if r.right() < area.right() {
                buf[(r.right(), r.y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
            }
        };

        if let Some(r) = layout.menu {
            let st = Style::new().fg(t(ink("rest.menu").unwrap_or(ground)));
            buf.set_string(r.x + 1, r.y, glyphs.menu, st);
            if self.focus == TopBarFocus::Menu {
                ring_at(buf, r);
            }
        }
        if let (Some(r), Some(query)) = (layout.search, &self.search) {
            // The search field: a control on the field's ground, its edge in the pad cells.
            let state = if self.focus == TopBarFocus::Search {
                "focus"
            } else {
                "rest"
            };
            let key = format!("text-field.base.{state}.control");
            let fg = look.paint(&key, "ground").unwrap_or(ground);
            let edge = look.paint(&key, "edge").unwrap_or(fg);
            buf.set_style(r, Style::new().bg(t(fg)));
            buf[(r.x, r.y)].set_symbol(glyphs.edge_start).set_fg(t(edge));
            buf[(r.right() - 1, r.y)].set_symbol(glyphs.edge_end).set_fg(t(edge));
            let quiet = look.paint(&key, "placeholder").unwrap_or(edge);
            buf.set_string(r.x + 1, r.y, glyphs.search, Style::new().fg(t(quiet)));
            let (words, wink) = if query.is_empty() {
                (self.words.search.clone(), quiet)
            } else {
                (query.clone(), look.paint(&key, "ink").unwrap_or(quiet))
            };
            let room = r.width.saturating_sub(4) as usize;
            buf.set_string(
                r.x + 3,
                r.y,
                text::truncate(&words, room, glyphs.ellipsis),
                TextRole::Body.style(look).fg(t(wink)),
            );
        }
        // The trail: crumbs, the chevron between; below md the last after chevron-left.
        if self.narrow
            && self.trail.len() > 1
            && let Some(first) = layout.crumbs.first()
        {
            let st = Style::new().fg(t(ink("rest.backChevron").unwrap_or(ground)));
            buf.set_string(first.x - 2, first.y, glyphs.back, st);
        }
        let first = if self.narrow {
            self.trail.len().saturating_sub(1)
        } else {
            0
        };
        let chevron = Style::new().fg(t(ink("rest.chevron").unwrap_or(ground)));
        for (k, r) in layout.crumbs.iter().enumerate() {
            let i = first + k;
            let current = i + 1 == self.trail.len();
            let key = if current { "current.crumb" } else { "rest.crumb" };
            let st = TextRole::Body.style(look).fg(t(ink(key).unwrap_or(ground)));
            let words = text::truncate(&self.trail[i], r.width as usize, glyphs.ellipsis);
            buf.set_string(r.x, r.y, words, st);
            if k + 1 < layout.crumbs.len() {
                buf.set_string(r.right() + 1, r.y, glyphs.chevron, chevron);
            }
            if self.focus == TopBarFocus::Crumb(i) {
                ring_at(buf, *r);
            }
        }
        if let Some(r) = layout.palette {
            let state = if self.narrow { "phone" } else { "rest" };
            let key = format!("top-bar.base.{state}.palette");
            let pg = look.paint(&key, "ground").unwrap_or(ground);
            let pink = look.paint(&key, "ink").unwrap_or(ground);
            if self.narrow || (self.search.is_some() && self.shortcut.is_empty()) {
                buf.set_string(r.x + 1, r.y, glyphs.search, Style::new().fg(t(pink)));
            } else if self.search.is_some() {
                // Beside the field: the keys alone, small code text, on the button's ground.
                let edge = look.paint(&key, "edge").unwrap_or(pg);
                buf.set_style(r, Style::new().bg(t(pg)));
                buf[(r.x, r.y)].set_symbol(glyphs.edge_start).set_fg(t(edge));
                buf[(r.right() - 1, r.y)].set_symbol(glyphs.edge_end).set_fg(t(edge));
                buf.set_string(r.x + 1, r.y, &self.shortcut, TextRole::Help.style(look).fg(t(pink)));
            } else {
                let edge = look.paint(&key, "edge").unwrap_or(pg);
                buf.set_style(r, Style::new().bg(t(pg)));
                buf[(r.x, r.y)].set_symbol(glyphs.edge_start).set_fg(t(edge));
                buf[(r.right() - 1, r.y)].set_symbol(glyphs.edge_end).set_fg(t(edge));
                buf.set_string(r.x + 1, r.y, glyphs.search, Style::new().fg(t(pink)));
                buf.set_string(r.x + 3, r.y, &self.words.search, TextRole::Help.style(look).fg(t(pink)));
                let kx = r.right() - 2 - text::width(&self.shortcut) as u16;
                let kg = look.paint("top-bar.base.rest.keys", "ground").unwrap_or(pg);
                let ki = look.paint("top-bar.base.rest.keys", "ink").unwrap_or(pink);
                buf.set_string(kx, r.y, &self.shortcut, Style::new().fg(t(ki)).bg(t(kg)));
            }
            if self.focus == TopBarFocus::Palette {
                ring_at(buf, r);
            }
        }
        for (i, (b, r)) in self.actions.iter().zip(layout.actions.iter()).enumerate() {
            b.clone().focused(self.focus == TopBarFocus::Action(i)).render(*r, buf);
        }
        for (i, (b, r)) in self.center.iter().zip(layout.center.iter()).enumerate() {
            if r.y < area.bottom() {
                b.clone().focused(self.focus == TopBarFocus::Center(i)).render(*r, buf);
            }
        }
    }
}

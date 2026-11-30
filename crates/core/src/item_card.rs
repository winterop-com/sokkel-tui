//! Item card, from sokkel-design `parts/item-card`.
//!
//! The card for one thing: a project, a job, a plan. Its title is the thing's name, or its code
//! when it has none, the code drawn once. An icon on a tile may lead the title; a status, a
//! description and facts at the foot follow, and media may sit on top. As a control
//! ([`ItemCard::control`], the web's href or onSelect) the whole card is one stop; `selected` marks
//! the chosen card of a set, and a menu sits at the head's end as its own stop.
//!
//! In cells (no `cells` note yet; sokkel-tui's reading, proposal c13): the card is a box in its
//! paint's edge (`border-strong`), rounded by `radius-surface`, on `card`. The body pads two
//! columns inside the edge (16 px) and a blank row above and below at regular (16 px), none at
//! compact; its pieces (8 px apart) stand with no row between. The head is one row or more: the
//! icon's tile four columns (32 px) on `muted` with the glyph in its middle, a column; the heading
//! (the name in the head role, wrapped to `title_lines`, the code under it in `muted-foreground`,
//! or the code alone as the title); the selected check (`check` in `primary-foreground` on
//! `primary`, three columns) and the menu (the `ellipsis` icon in `muted-foreground`, three
//! columns) at the end, a column apart. The status is a row of words a column apart in
//! `muted-foreground`, a state as its dot and word, wrapping; the description up to three lines in
//! `muted-foreground`. The facts stand behind a rule in `border` teed into the edge (the 10 px
//! above and below is no row): as many columns as fit, each at least ten (80 px) and a column
//! apart, each a label row in `muted-foreground` over a value row.
//!
//! Hover takes the hover paint's ground and edge; selected the `primary` edge (the 1 px ring is the
//! edge itself in a cell) and the check. Keyboard focus on the card draws its edge in `ring`: the
//! outline is the edge in a cell, its offset folded in. Keyboard focus on the menu is
//! `focus-ring-start` and `focus-ring-end` in `ring` beside it.

use crate::cells::gap_rows;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::status::Status;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Borders, Widget};

/// An item card's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemCardWords {
    /// The menu button's name.
    pub menu: String,
}

impl Default for ItemCardWords {
    fn default() -> ItemCardWords {
        ItemCardWords {
            menu: "More actions".into(),
        }
    }
}

/// One piece of a card's status row: words, or a state as its dot and word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardStatus {
    Words(String),
    State(Status),
}

/// Which of the card's stops has keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CardFocus {
    #[default]
    None,
    Card,
    Menu,
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardEvent {
    Ignored,
    /// Focus moved from the card to its menu, or back.
    Moved(CardFocus),
    /// The card was chosen: follow its link, or call its select.
    Select,
    /// The menu opens (parts/dropdown-menu), at [`CardLayout::menu`].
    OpenMenu,
}

/// Where a card's pieces landed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CardLayout {
    /// The media's room at the top, inside the edge, where it has any.
    pub media: Option<Rect>,
    /// The menu button, where it has one.
    pub menu: Option<Rect>,
}

/// An item card. Build it each frame and draw it.
#[derive(Debug, Clone)]
pub struct ItemCard<'a> {
    look: &'a Look,
    title: Option<String>,
    code: Option<String>,
    description: Option<String>,
    icon: Option<&'a str>,
    media_rows: u16,
    status: Vec<CardStatus>,
    facts: Vec<(String, String)>,
    menu: bool,
    control: bool,
    selected: bool,
    title_lines: usize,
    focus: CardFocus,
    keyboard: bool,
    hovered: bool,
    menu_hovered: bool,
    words: ItemCardWords,
}

impl<'a> ItemCard<'a> {
    /// A card titled by the thing's name.
    pub fn new(look: &'a Look, title: impl Into<String>) -> ItemCard<'a> {
        let mut c = ItemCard::coded(look, "");
        c.title = Some(title.into());
        c.code = None;
        c
    }

    /// A card for a thing with a code and no name: the code is its title.
    pub fn coded(look: &'a Look, code: impl Into<String>) -> ItemCard<'a> {
        ItemCard {
            look,
            title: None,
            code: Some(code.into()),
            description: None,
            icon: None,
            media_rows: 0,
            status: Vec::new(),
            facts: Vec::new(),
            menu: false,
            control: false,
            selected: false,
            title_lines: 2,
            focus: CardFocus::None,
            keyboard: true,
            hovered: false,
            menu_hovered: false,
            words: ItemCardWords::default(),
        }
    }

    /// The thing's addressable code, drawn once: under the name, or as the title.
    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// A glyph on a tile before the title, saying what kind of thing it is.
    pub fn icon(mut self, glyph: &'a str) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Rows at the top for media the app draws: see [`CardLayout::media`].
    pub fn media(mut self, rows: u16) -> Self {
        self.media_rows = rows;
        self
    }

    /// The status row: words, and states as their dot and word.
    pub fn status(mut self, status: impl IntoIterator<Item = CardStatus>) -> Self {
        self.status = status.into_iter().collect();
        self
    }

    /// The facts at the foot: each a label and its value.
    pub fn facts<L: Into<String>, V: Into<String>>(mut self, facts: impl IntoIterator<Item = (L, V)>) -> Self {
        self.facts = facts.into_iter().map(|(l, v)| (l.into(), v.into())).collect();
        self
    }

    /// A menu behind the head's more button.
    pub fn menu(mut self, on: bool) -> Self {
        self.menu = on;
        self
    }

    /// The whole card is one control (a link or a button).
    pub fn control(mut self, on: bool) -> Self {
        self.control = on;
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    /// How many lines the title may take before it is cut: 1, 2 (the default) or 3.
    pub fn title_lines(mut self, n: usize) -> Self {
        self.title_lines = n.clamp(1, 3);
        self
    }

    /// The stop with focus, and whether the keyboard put it there (the ring shows only then).
    pub fn focus(mut self, focus: CardFocus, keyboard: bool) -> Self {
        self.focus = focus;
        self.keyboard = keyboard;
        self
    }

    /// The pointer over the card (a control) and over its menu.
    pub fn hovered(mut self, card: bool, menu: bool) -> Self {
        self.hovered = card;
        self.menu_hovered = menu;
        self
    }

    pub fn words(mut self, words: ItemCardWords) -> Self {
        self.words = words;
        self
    }

    /// The stops in Tab's order: the card when it is a control, then the menu.
    pub fn stops(&self) -> Vec<CardFocus> {
        let mut s = Vec::new();
        if self.control {
            s.push(CardFocus::Card);
        }
        if self.menu {
            s.push(CardFocus::Menu);
        }
        s
    }

    /// The body's room across, inside the edge and the padding.
    fn room(width: u16) -> u16 {
        width.saturating_sub(6)
    }

    /// The head's ends: the check and the menu, with the columns before them.
    fn head_end(&self) -> u16 {
        u16::from(self.selected) * 4 + u16::from(self.menu) * 4
    }

    fn lead(&self) -> u16 {
        if self.icon.is_some() { 5 } else { 0 }
    }

    /// The heading's lines at `width`: the name wrapped and cut to `title_lines`, then the code;
    /// or the code alone. Each with whether it is the code.
    fn heading(&self, width: u16) -> Vec<(String, bool)> {
        let room = ItemCard::room(width)
            .saturating_sub(self.lead() + self.head_end())
            .max(1) as usize;
        let ellipsis = self.look.glyphs().ellipsis;
        let mut out = Vec::new();
        match (&self.title, &self.code) {
            (Some(t), code) if !t.is_empty() => {
                let mut lines = text::wrap(t, room);
                if lines.len() > self.title_lines {
                    let rest = lines[self.title_lines - 1..].join(" ");
                    lines.truncate(self.title_lines - 1);
                    lines.push(text::truncate(&rest, room, ellipsis));
                }
                out.extend(lines.into_iter().map(|l| (l, false)));
                if let Some(c) = code.as_ref().filter(|c| !c.is_empty()) {
                    out.push((text::truncate(c, room, ellipsis), true));
                }
            }
            (_, Some(c)) => out.push((text::truncate(c, room, ellipsis), false)),
            _ => out.push((String::new(), false)),
        }
        out
    }

    /// The status row's pieces laid out at `width`: each one's (column, line).
    fn status_places(&self, width: u16) -> Vec<(u16, u16)> {
        let room = ItemCard::room(width);
        let (mut x, mut line) = (0u16, 0u16);
        let mut out = Vec::new();
        for s in &self.status {
            let w = match s {
                CardStatus::Words(w) => text::width(w) as u16,
                CardStatus::State(st) => text::width(st.words()) as u16 + 2,
            };
            if x > 0 && x + w > room {
                x = 0;
                line += 1;
            }
            out.push((x, line));
            x += w + 1;
        }
        out
    }

    fn description_lines(&self, width: u16) -> Vec<String> {
        let room = ItemCard::room(width).max(1) as usize;
        let Some(d) = &self.description else {
            return Vec::new();
        };
        let mut lines = text::wrap(d, room);
        if lines.len() > 3 {
            let rest = lines[2..].join(" ");
            lines.truncate(2);
            lines.push(text::truncate(&rest, room, self.look.glyphs().ellipsis));
        }
        lines
    }

    /// The facts' columns at `width`: how many fit, each at least ten columns, a column apart.
    fn fact_columns(&self, width: u16) -> usize {
        let room = ItemCard::room(width) as usize;
        ((room + 1) / 11).clamp(1, self.facts.len().max(1))
    }

    fn fact_rows(&self, width: u16) -> u16 {
        if self.facts.is_empty() {
            return 0;
        }
        let per = self.fact_columns(width);
        1 + 2 * self.facts.len().div_ceil(per) as u16
    }

    fn body_rows(&self, width: u16) -> u16 {
        let head = self.heading(width).len() as u16;
        let status = self.status_places(width).last().map_or(0, |p| p.1 + 1);
        head + status + self.description_lines(width).len() as u16
    }

    /// The rows it takes at `width` columns, its edge included.
    pub fn height(&self, width: u16) -> u16 {
        let pad = gap_rows(self.look, 16.0);
        2 + self.media_rows + 2 * pad + self.body_rows(width) + self.fact_rows(width)
    }

    /// Where its pieces land when drawn at `area`.
    pub fn layout(&self, area: Rect) -> CardLayout {
        let inner_x = area.x + 1;
        let media = (self.media_rows > 0)
            .then(|| Rect::new(inner_x, area.y + 1, area.width.saturating_sub(2), self.media_rows).intersection(area));
        let y = area.y + 1 + self.media_rows + gap_rows(self.look, 16.0);
        let menu = self.menu.then(|| {
            let right = area.right().saturating_sub(3);
            Rect::new(right.saturating_sub(3), y, 3, 1).intersection(area)
        });
        CardLayout { media, menu }
    }

    /// What the status line says while a stop has focus: the menu's name on the menu.
    pub fn tip(&self) -> Option<String> {
        (self.focus == CardFocus::Menu).then(|| self.words.menu.clone())
    }

    /// A key while the card or its menu has focus. Tab and Shift+Tab move between the card and
    /// its menu and pass on at the ends (Ignored); Enter on the card selects it; Enter, Space or
    /// Down on the menu opens it.
    pub fn handle(&self, key: KeyPress) -> CardEvent {
        if key.ctrl || key.alt {
            return CardEvent::Ignored;
        }
        let stops = self.stops();
        let at = stops.iter().position(|&s| s == self.focus);
        match (key.key, self.focus) {
            (Key::Tab, _) => match at {
                Some(a) if a + 1 < stops.len() => CardEvent::Moved(stops[a + 1]),
                None if !stops.is_empty() => CardEvent::Moved(stops[0]),
                _ => CardEvent::Ignored,
            },
            (Key::BackTab, _) => match at {
                Some(a) if a > 0 => CardEvent::Moved(stops[a - 1]),
                None if !stops.is_empty() => CardEvent::Moved(stops[stops.len() - 1]),
                _ => CardEvent::Ignored,
            },
            (Key::Enter, CardFocus::Card) if self.control => CardEvent::Select,
            (Key::Enter | Key::Char(' ') | Key::Down, CardFocus::Menu) if self.menu => CardEvent::OpenMenu,
            _ => CardEvent::Ignored,
        }
    }

    /// A press on the card drawn at `area`: on the menu it opens it, elsewhere on a control card it
    /// selects it.
    pub fn pointer(&self, area: Rect, p: Pointer) -> CardEvent {
        if p.kind != PointerKind::Press || !area.contains(p.at) {
            return CardEvent::Ignored;
        }
        if self.layout(area).menu.is_some_and(|m| m.contains(p.at)) {
            return CardEvent::OpenMenu;
        }
        if self.control {
            CardEvent::Select
        } else {
            CardEvent::Ignored
        }
    }

    /// Whether `at` is on the menu button drawn at `area`.
    pub fn on_menu(&self, area: Rect, at: Position) -> bool {
        self.layout(area).menu.is_some_and(|m| m.contains(at))
    }

    fn paint(&self, key: &str, field: &str, or: &str) -> Rgba {
        self.look
            .paint(&format!("item-card.base.{key}"), field)
            .unwrap_or_else(|| self.look.color(or))
    }
}

/// A box in `edge` around `area`, rounded or square by `radius`, its inside on `ground` in `ink`;
/// the edge cells keep the ground they stand on.
pub(crate) fn frame(look: &Look, buf: &mut Buffer, area: Rect, radius: &str, edge: Rgba, ground: Rgba, ink: Rgba) {
    let t = |c| look.terminal(c);
    Block::new()
        .borders(Borders::ALL)
        .border_set(look.border_set(radius))
        .border_style(Style::new().fg(t(edge)))
        .render(area, buf);
    if area.width > 2 && area.height > 2 {
        let inner = Rect::new(area.x + 1, area.y + 1, area.width - 2, area.height - 2);
        buf.set_style(inner, Style::new().bg(t(ground)).fg(t(ink)));
    }
}

/// A rule across a box at row `y`, teed into its edge: the tees in `edge`, the rule in `rule`.
pub(crate) fn teed_rule(look: &Look, buf: &mut Buffer, area: Rect, y: u16, edge: Rgba, rule: Rgba) {
    if y >= area.bottom() || area.width < 2 {
        return;
    }
    let t = |c| look.terminal(c);
    let b = look.box_glyphs("radius-surface");
    buf[(area.x, y)].set_symbol(b.tee_start).set_fg(t(edge));
    buf[(area.right() - 1, y)].set_symbol(b.tee_end).set_fg(t(edge));
    for x in area.x + 1..area.right() - 1 {
        buf[(x, y)].set_symbol(look.glyphs().rule).set_fg(t(rule));
    }
}

impl Widget for &ItemCard<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 10 || area.height < 3 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let card_focus = self.focus == CardFocus::Card && self.control && self.keyboard;
        let state = if self.selected {
            "selected"
        } else if self.hovered && self.control {
            "hover"
        } else {
            "rest"
        };
        let ground = self.paint(&format!("{state}.card"), "ground", "card");
        let ink = self.paint(&format!("{state}.card"), "ink", "card-foreground");
        let mut edge = self.paint(&format!("{state}.card"), "edge", "border-strong");
        if card_focus {
            edge = look
                .ring("item-card.base.focus.card", "outline")
                .unwrap_or_else(|| look.color("ring"));
        }
        frame(look, buf, area, "radius-surface", edge, ground, ink);
        if card_focus && bare {
            buf.set_style(
                Rect::new(area.x, area.y, area.width, 1),
                Style::new().add_modifier(Modifier::REVERSED),
            );
        }
        let lay = self.layout(area);
        if let Some(m) = lay.media {
            buf.set_style(m, Style::new().bg(t(look.color("muted"))));
        }

        let x = area.x + 3;
        let right = area.right().saturating_sub(3);
        let bottom = area.bottom().saturating_sub(1);
        let put = |buf: &mut Buffer, x: u16, y: u16, s: &str, st: Style| -> u16 {
            if y < bottom && x < right {
                buf.set_stringn(x, y, s, (right - x) as usize, st).0
            } else {
                x
            }
        };
        let mut y = area.y + 1 + self.media_rows + gap_rows(look, 16.0);

        // The head: the icon's tile, the heading, the check and the menu.
        if let Some(icon) = self.icon {
            let tile = Style::new()
                .bg(t(self.paint("rest.icon", "ground", "muted")))
                .fg(t(self.paint("rest.icon", "ink", "foreground")));
            if y < bottom {
                buf.set_stringn(x, y, "    ", 4, tile);
                let w = text::width(icon) as u16;
                buf.set_stringn(x + (4 - w.min(4)) / 2, y, icon, 4, tile);
            }
        }
        let hx = x + self.lead();
        let heading = self.heading(area.width);
        let quiet = self.paint("rest.description", "ink", "muted-foreground");
        for (i, (line, is_code)) in heading.iter().enumerate() {
            let st = if *is_code {
                TextRole::Help.style(look).fg(t(quiet))
            } else {
                TextRole::Head.style(look).fg(t(ink))
            };
            put(buf, hx, y + i as u16, line, st);
        }
        let mut ex = right;
        if self.menu {
            ex = ex.saturating_sub(3);
            let menu_state = if self.menu_hovered { "hover" } else { "rest" };
            let mut st = Style::new().fg(t(self.paint(&format!("{menu_state}.menu"), "ink", "muted-foreground")));
            if self.menu_hovered {
                st = st.bg(t(self.paint("hover.menu", "ground", "muted")));
            }
            if y < bottom {
                buf.set_stringn(ex, y, "   ", 3, st);
                buf.set_stringn(ex + 1, y, glyphs.more, 1, st);
            }
            if self.focus == CardFocus::Menu && self.keyboard {
                if bare {
                    buf.set_style(Rect::new(ex, y, 3, 1), Style::new().add_modifier(Modifier::REVERSED));
                } else {
                    let ring = look
                        .ring("item-card.base.focus.menu", "outline")
                        .unwrap_or_else(|| look.color("ring"));
                    buf[(ex - 1, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                    buf[(ex + 3, y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
                }
            }
            ex = ex.saturating_sub(1);
        }
        if self.selected {
            ex = ex.saturating_sub(3);
            let st = Style::new()
                .bg(t(self.paint("rest.check", "ground", "primary")))
                .fg(t(self.paint("rest.check", "ink", "primary-foreground")));
            if y < bottom {
                buf.set_stringn(ex, y, "   ", 3, st);
                buf.set_stringn(ex + 1, y, glyphs.check, 1, st);
            }
        }
        y += heading.len() as u16;

        // The status row, wrapping.
        let status_ink = self.paint("rest.status", "ink", "muted-foreground");
        let places = self.status_places(area.width);
        for (s, (dx, line)) in self.status.iter().zip(&places) {
            let sy = y + line;
            match s {
                CardStatus::Words(w) => {
                    put(buf, x + dx, sy, w, TextRole::Help.style(look).fg(t(status_ink)));
                }
                CardStatus::State(st) => {
                    let (dot, word) = st.colors(look);
                    put(buf, x + dx, sy, glyphs.status_dot, Style::new().fg(t(dot)));
                    put(buf, x + dx + 2, sy, st.words(), TextRole::Help.style(look).fg(t(word)));
                }
            }
        }
        y += places.last().map_or(0, |p| p.1 + 1);

        // The description, up to three lines.
        for line in self.description_lines(area.width) {
            put(buf, x, y, &line, TextRole::Body.style(look).fg(t(quiet)));
            y += 1;
        }
        y += gap_rows(look, 16.0);

        // The facts behind a rule teed into the edge.
        if !self.facts.is_empty() {
            let rule = self.paint("rest.facts", "rule", "border");
            teed_rule(look, buf, area, y, edge, rule);
            y += 1;
            let per = self.fact_columns(area.width);
            let room = ItemCard::room(area.width);
            let col_w = (room + 1) / per as u16 - 1;
            for (i, (label, value)) in self.facts.iter().enumerate() {
                let (c, r) = ((i % per) as u16, (i / per) as u16);
                let fx = x + c * (col_w + 1);
                let fy = y + 2 * r;
                let w = col_w as usize;
                if fy < bottom {
                    buf.set_stringn(
                        fx,
                        fy,
                        text::truncate(label, w, glyphs.ellipsis),
                        w,
                        TextRole::Help.style(look).fg(t(quiet)),
                    );
                }
                if fy + 1 < bottom {
                    buf.set_stringn(
                        fx,
                        fy + 1,
                        text::truncate(value, w, glyphs.ellipsis),
                        w,
                        TextRole::Body.style(look).fg(t(ink)),
                    );
                }
            }
        }
    }
}

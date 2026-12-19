//! Chip, from sokkel-design `parts/chip`.
//!
//! A short value as a chip: a tag on a job, a state that has no run color, a value that is absent.
//! Its tone says how it reads; a hue gives it a category's color instead. It may be a button (a
//! toggle with `selected`), a link, a menu's trigger, and may end in a remove button.
//!
//! In cells (sokkel-tui's reading, proposal c11) a chip is one row at both sizes: a pad column at
//! each end (6 px and 10 px both round to one), the icon and a column before the words (4 px rounds
//! up to one), the words in the badge role (`text.badge`; `md` in the body role, `text.xs`).
//! A status chip wears its status's own paint ([`Chip::status`]): the chip variant the contract's
//! `statuses` names for the status's color (a tone's, or a run color's own, `status-pending`), at
//! rest only, as sokkel-ui's `StatusChip` draws it; it has no remove button. Its dot
//! ([`Chip::dot`]) is `status-dot` in the state's color a column before the icon or the words,
//! still where the state is live (principle 21).
//! A menu's trigger ends its words in a column and `chevron-down`, an external link in a column and
//! the arrow up and right. The remove button is `x` a column after the words, the end's pad column
//! after it, as the tags field draws its chips. A tone or a hue that draws an edge draws it as
//! `edge-start` and `edge-end` in the pad cells; absent's dashed edge has no cell form and is drawn
//! whole in `border-strong`. Grounds are the paint's `flat` form, or its `flatOn` for the surface it
//! stands on ([`Chip::on`]). Keyboard focus on the face is the ring beside the chip's ends; on the
//! remove button, the ring in the cells beside the `x`, inside the chip. The pointer over a
//! pressable face underlines its words; over the remove button, the remove's hover paint. Without
//! color the ends are typed brackets and focus is reverse video. A tooltip (`title`) is the status
//! line's tip ([`Chip::tip`]).
//!
//! The menu ([`Chip::menu`]): the face is its trigger, the chevron after the words. Enter, Space,
//! Down or a press opens parts/dropdown-menu's popup under the chip, lined up with its start,
//! center or end (`menuAlign`), at least as wide as the chip; the chip keeps it
//! ([`Chip::menu_key`], [`Chip::menu_pointer`], [`Chip::render_menu`], its open state a
//! [`MenuState`]), and a row chosen is [`MenuEvent::Action`] for the app to act on. Escape closes it
//! onto the face.

use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::menu::{DropdownMenu, MenuEvent, MenuState};
use crate::popup::{MenuAlign, PopupRow};
use crate::text::{self, TextRole};
use crate::tokens;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// Draw a one-row chip's ground and ends into `rect`: the ground where there is one, the edge in
/// the end cells where there is one, typed brackets without color. Shared by the chip-shaped parts.
pub(crate) fn ends(look: &Look, buf: &mut Buffer, rect: Rect, ground: Option<Rgba>, edge: Option<Rgba>) {
    let rect = rect.intersection(buf.area);
    if rect.width == 0 || rect.height == 0 {
        return;
    }
    let glyphs = look.glyphs();
    let mut base = Style::new();
    if let Some(g) = ground {
        base = base.bg(look.terminal(g));
    }
    for x in rect.x..rect.right() {
        buf[(x, rect.y)].set_symbol(" ").set_style(base);
    }
    let (start, stop) = if look.depth() == Depth::None {
        (glyphs.bare_start, glyphs.bare_end)
    } else if edge.is_some() {
        (glyphs.edge_start, glyphs.edge_end)
    } else {
        return;
    };
    let st = base.fg(look.terminal(edge.or(ground).unwrap_or_else(|| look.color("foreground"))));
    buf[(rect.x, rect.y)].set_symbol(start).set_style(st);
    if rect.width > 1 {
        buf[(rect.right() - 1, rect.y)].set_symbol(stop).set_style(st);
    }
}

/// Keyboard focus on a one-row control in `rect`: the ring in the cell beside each end, outside
/// it; without color, the control in reverse video.
pub(crate) fn ring(look: &Look, buf: &mut Buffer, rect: Rect, ring: Rgba) {
    let glyphs = look.glyphs();
    let whole = buf.area;
    if look.depth() == Depth::None {
        let r = rect.intersection(whole);
        for x in r.x..r.right() {
            buf[(x, r.y)].modifier.insert(Modifier::REVERSED);
        }
        return;
    }
    let fg = look.terminal(ring);
    if rect.x > whole.x && rect.y < whole.bottom() {
        buf[(rect.x - 1, rect.y)].set_symbol(glyphs.ring_start).set_fg(fg);
    }
    if rect.right() < whole.right() && rect.y < whole.bottom() {
        buf[(rect.right(), rect.y)].set_symbol(glyphs.ring_end).set_fg(fg);
    }
}

/// Write `s` at `x` on row `y`, never at or past `end`: the column after it.
pub(crate) fn put(buf: &mut Buffer, x: u16, y: u16, end: u16, s: &str, style: Style) -> u16 {
    if x >= end || y >= buf.area.bottom() {
        return x;
    }
    let end = end.min(buf.area.right());
    buf.set_stringn(x, y, s, end.saturating_sub(x) as usize, style).0
}

/// How a chip reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChipTone {
    #[default]
    Neutral,
    Good,
    Critical,
    Warning,
    Info,
    Outline,
    /// A value that is not there: muted words in a `border-strong` edge.
    Absent,
}

impl ChipTone {
    pub fn key(self) -> &'static str {
        match self {
            ChipTone::Neutral => "neutral",
            ChipTone::Good => "good",
            ChipTone::Critical => "critical",
            ChipTone::Warning => "warning",
            ChipTone::Info => "info",
            ChipTone::Outline => "outline",
            ChipTone::Absent => "absent",
        }
    }
}

/// One of the six kind colors, shared by the badge's `kind` and the chip's kind hues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Blue,
    Green,
    Jade,
    Pink,
    Teal,
    Violet,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Blue,
        Kind::Green,
        Kind::Jade,
        Kind::Pink,
        Kind::Teal,
        Kind::Violet,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Kind::Blue => "blue",
            Kind::Green => "green",
            Kind::Jade => "jade",
            Kind::Pink => "pink",
            Kind::Teal => "teal",
            Kind::Violet => "violet",
        }
    }

    /// A kind picked steadily from a name (`kindOf`), so the same value always wears the same
    /// color: a 32-bit FNV-1a hash of its bytes, modulo six (proposal c11 asks the contract to name
    /// the hash, so every renderer picks alike).
    pub fn of(name: &str) -> Kind {
        let mut h: u32 = 0x811c_9dc5;
        for b in name.bytes() {
            h ^= b as u32;
            h = h.wrapping_mul(0x0100_0193);
        }
        Kind::ALL[(h % 6) as usize]
    }
}

/// A category's color worn in place of the tone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipHue {
    /// One of the chart palette's five, from 1.
    Chart(u8),
    Kind(Kind),
}

impl ChipHue {
    pub fn key(self) -> String {
        match self {
            ChipHue::Chart(n) => format!("hue-{}", n.clamp(1, 5)),
            ChipHue::Kind(k) => format!("hue-{}", k.key()),
        }
    }
}

/// The sizes, on the one size scale: `sm` (the default) in a line of text or a table cell, `md`
/// standing alone as a control does. Both one row; `md` sets the words at `text.xs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChipSize {
    #[default]
    Sm,
    Md,
}

/// What a press on the chip's face does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChipFace {
    /// A value only: no stop.
    #[default]
    Plain,
    /// `onSelect`: a button, a toggle with `selected`.
    Button,
    /// `href`: a link; `external` opens it in a new tab, with the arrow after the words.
    Link { external: bool },
    /// `menu`: a menu's trigger, the chevron after the words.
    Menu,
}

/// A chip's two stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipPart {
    Face,
    Remove,
}

/// What a key or a press did to a chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipEvent {
    /// The button's face pressed: select, or toggle `selected`.
    Select,
    /// The link followed.
    Follow,
    /// The menu asked open.
    OpenMenu,
    /// The remove button pressed.
    Remove,
}

/// A chip's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChipWords {
    pub remove: String,
    pub new_tab: String,
}

impl Default for ChipWords {
    fn default() -> ChipWords {
        ChipWords {
            remove: "Remove".into(),
            new_tab: "opens in a new tab".into(),
        }
    }
}

/// A chip. Build it each frame, draw it, and hand it keys and presses when it has a stop.
#[derive(Debug, Clone)]
pub struct Chip<'a> {
    look: &'a Look,
    words: String,
    tone: ChipTone,
    hue: Option<ChipHue>,
    status: Option<String>,
    size: ChipSize,
    mono: bool,
    icon: Option<&'a str>,
    dot: Option<Rgba>,
    title: Option<String>,
    face: ChipFace,
    select_label: Option<String>,
    selected: bool,
    removable: bool,
    surface: Option<&'a str>,
    focused: Option<ChipPart>,
    hovered: Option<ChipPart>,
    chip_words: ChipWords,
    menu: Vec<PopupRow>,
    menu_align: MenuAlign,
}

impl<'a> Chip<'a> {
    pub fn new(look: &'a Look, words: impl Into<String>) -> Chip<'a> {
        Chip {
            look,
            words: words.into(),
            tone: ChipTone::Neutral,
            hue: None,
            status: None,
            size: ChipSize::Sm,
            mono: false,
            icon: None,
            dot: None,
            title: None,
            face: ChipFace::Plain,
            select_label: None,
            selected: false,
            removable: false,
            surface: None,
            focused: None,
            hovered: None,
            chip_words: ChipWords::default(),
            menu: Vec::new(),
            menu_align: MenuAlign::Start,
        }
    }

    /// The face opens these rows (`menu`): parts/dropdown-menu's popup under the chip, the chevron
    /// after the words. It takes the place of a button's or a link's face.
    pub fn menu(mut self, rows: impl IntoIterator<Item = PopupRow>) -> Self {
        self.menu = rows.into_iter().collect();
        self.face = ChipFace::Menu;
        self
    }

    /// Where the menu lines up under the chip (`menuAlign`): its start (the default), center or end.
    pub fn menu_align(mut self, align: MenuAlign) -> Self {
        self.menu_align = align;
        self
    }

    /// The chip's menu, as parts/dropdown-menu draws it, at least as wide as the chip.
    pub fn dropdown(&self) -> DropdownMenu<'a> {
        DropdownMenu::new(self.look, self.menu.clone())
            .align(self.menu_align)
            .min_width(self.width().max(crate::cells::cols(128.0)))
    }

    /// A key while the face has focus or its menu is open: Enter, Space or Down opens it (Up opens
    /// it on its last row); open, the keys move through it, Enter or Space chooses a row
    /// ([`MenuEvent::Action`]) and Escape closes it onto the face.
    pub fn menu_key(&self, state: &mut MenuState, key: KeyPress) -> MenuEvent {
        if self.face != ChipFace::Menu {
            return MenuEvent::Ignored;
        }
        self.dropdown().handle(state, key)
    }

    /// A pointer event on the chip drawn in `area` and its menu, in `window`: a press on the face
    /// opens the menu; open, a press on a row chooses it and one elsewhere closes it.
    pub fn menu_pointer(&self, state: &mut MenuState, window: Rect, area: Rect, p: Pointer) -> MenuEvent {
        if self.face != ChipFace::Menu {
            return MenuEvent::Ignored;
        }
        self.dropdown().pointer(state, window, self.face_area(area), p)
    }

    /// Draw the open menu under the chip drawn in `area`, in `window`; draw it last, over the page.
    pub fn render_menu(&self, window: Rect, area: Rect, buf: &mut Buffer, state: &MenuState) {
        if self.face == ChipFace::Menu {
            self.dropdown().render(window, self.face_area(area), buf, state);
        }
    }

    /// The chip's own row in `area`: as wide as its words.
    fn face_area(&self, area: Rect) -> Rect {
        Rect::new(area.x, area.y, self.width().min(area.width), 1)
    }

    pub fn tone(mut self, tone: ChipTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn hue(mut self, hue: ChipHue) -> Self {
        self.hue = Some(hue);
        self
    }

    /// A status chip's paint, by the status's color in the contract's `statuses` (`pending`,
    /// `running`, `completed_with_errors`, or a tone: `good`, `neutral`): the chip variant its `chip`
    /// names, worn in place of the tone. A color the map lacks wears `neutral`'s.
    pub fn status(mut self, color: &str) -> Self {
        let colors = &tokens::index()["statuses"]["colors"];
        let variant = colors[color]["chip"]
            .as_str()
            .or_else(|| colors["neutral"]["chip"].as_str())
            .unwrap_or("neutral");
        self.status = Some(variant.to_string());
        self
    }

    pub fn size(mut self, size: ChipSize) -> Self {
        self.size = size;
        self
    }

    /// The words in the code face: a cell has one face, so it changes nothing drawn.
    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }

    pub fn icon(mut self, glyph: &'a str) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// A status dot before the words, in a state's color, as a status chip draws it (sokkel-ui's
    /// `StatusChip`). It is drawn still: a live state's pulse is the dot held at rest (principle 21).
    pub fn dot(mut self, color: Rgba) -> Self {
        self.dot = Some(color);
        self
    }

    /// Said on hover: for the status line.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn face(mut self, face: ChipFace) -> Self {
        self.face = face;
        self
    }

    /// The face's name when a press does more than the words say (`Filter by harbor`).
    pub fn select_label(mut self, label: impl Into<String>) -> Self {
        self.select_label = Some(label.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// `onRemove`: the chip ends in a remove button.
    pub fn removable(mut self, on: bool) -> Self {
        self.removable = on;
        self
    }

    /// The surface it stands on, other than the page (`card`, `popover`, `sidebar`, `muted`,
    /// `field`): its grounds' `flatOn` for it.
    pub fn on(mut self, surface: &'a str) -> Self {
        self.surface = Some(surface);
        self
    }

    pub fn focused(mut self, part: Option<ChipPart>) -> Self {
        self.focused = part;
        self
    }

    pub fn hovered(mut self, part: Option<ChipPart>) -> Self {
        self.hovered = part;
        self
    }

    pub fn words(mut self, words: ChipWords) -> Self {
        self.chip_words = words;
        self
    }

    pub fn text(&self) -> &str {
        &self.words
    }

    pub fn is_mono(&self) -> bool {
        self.mono
    }

    /// Its stops in tab order: the face when it is pressable, then the remove button.
    pub fn stops(&self) -> Vec<ChipPart> {
        let mut s = Vec::new();
        if self.face != ChipFace::Plain {
            s.push(ChipPart::Face);
        }
        if self.removes() {
            s.push(ChipPart::Remove);
        }
        s
    }

    fn trail(&self) -> Option<&'static str> {
        let g = self.look.glyphs();
        match self.face {
            ChipFace::Menu => Some(g.chevron_down),
            ChipFace::Link { external: true } => Some(g.external),
            _ => None,
        }
    }

    /// Its width as wide as its words.
    pub fn width(&self) -> u16 {
        let icon = self.icon.map_or(0, |g| text::width(g) + 1);
        let dot = self.dot.map_or(0, |_| text::width(self.look.glyphs().status_dot) + 1);
        let trail = self.trail().map_or(0, |g| text::width(g) + 1);
        let remove = if self.removes() { 2 } else { 0 };
        (1 + dot + icon + text::width(&self.words) + trail + remove + 1) as u16
    }

    /// The paint key of its container in its state.
    pub fn key(&self) -> String {
        format!("chip.{}.{}.container", self.variant(), self.state())
    }

    /// Its variant: the hue's, else the status's, else the tone's.
    fn variant(&self) -> String {
        match (self.hue, &self.status) {
            (Some(h), _) => h.key(),
            (None, Some(v)) => v.clone(),
            (None, None) => self.tone.key().to_string(),
        }
    }

    /// `selected` where the variant paints one (absent and a status chip do not), else `rest`.
    fn state(&self) -> &'static str {
        if self.selected && self.tone != ChipTone::Absent && (self.hue.is_some() || self.status.is_none()) {
            "selected"
        } else {
            "rest"
        }
    }

    fn surface_paint(&self, key: &str, field: &str) -> Option<Rgba> {
        match self.surface {
            Some(s) => self.look.paint_on(key, field, s),
            None => self.look.paint(key, field),
        }
    }

    /// Ground, edge and ink, opaque.
    pub fn colors(&self) -> (Option<Rgba>, Option<Rgba>, Rgba) {
        let look = self.look;
        let key = self.key();
        let ground = look
            .shows(&key, "ground")
            .then(|| self.surface_paint(&key, "ground"))
            .flatten();
        let edge = look
            .shows(&key, "edge")
            .then(|| self.surface_paint(&key, "edge"))
            .flatten();
        let ink = look.paint(&key, "ink").unwrap_or_else(|| look.color("foreground"));
        (ground, edge, ink)
    }

    /// Whether it ends in a remove button: a status chip never does (`variantsWithout`).
    fn removes(&self) -> bool {
        self.removable && (self.hue.is_some() || self.status.is_none())
    }

    /// The remove button's area in the chip's `area`.
    pub fn remove_area(&self, area: Rect) -> Option<Rect> {
        let w = self.width().min(area.width);
        (self.removes() && w >= 3).then(|| Rect::new(area.x + w - 2, area.y, 1, 1))
    }

    /// What the status line says while a stop has focus or the pointer is over the chip.
    pub fn tip(&self) -> Option<String> {
        match self.focused.or(self.hovered) {
            Some(ChipPart::Remove) => Some(format!("{} {}", self.chip_words.remove, self.words)),
            Some(ChipPart::Face) => {
                let mut s = self
                    .select_label
                    .clone()
                    .or_else(|| self.title.clone())
                    .unwrap_or_else(|| self.words.clone());
                if self.face == (ChipFace::Link { external: true }) {
                    s = format!("{s}, {}", self.chip_words.new_tab);
                }
                Some(s)
            }
            None => self.title.clone(),
        }
    }

    /// A key while `part` has focus.
    pub fn handle(&self, part: ChipPart, key: KeyPress) -> Option<ChipEvent> {
        if key.ctrl || key.alt {
            return None;
        }
        let press = matches!(key.key, Key::Enter | Key::Char(' '));
        match part {
            ChipPart::Remove if self.removes() && press => Some(ChipEvent::Remove),
            ChipPart::Face if press => self.face_event(),
            ChipPart::Face if key.key == Key::Down && self.face == ChipFace::Menu => Some(ChipEvent::OpenMenu),
            _ => None,
        }
    }

    fn face_event(&self) -> Option<ChipEvent> {
        match self.face {
            ChipFace::Plain => None,
            ChipFace::Button => Some(ChipEvent::Select),
            ChipFace::Link { .. } => Some(ChipEvent::Follow),
            ChipFace::Menu => Some(ChipEvent::OpenMenu),
        }
    }

    /// The part of the chip at `at` in `area`.
    pub fn part_at(&self, area: Rect, at: Position) -> Option<ChipPart> {
        let w = self.width().min(area.width);
        if at.y != area.y || at.x < area.x || at.x >= area.x + w {
            return None;
        }
        if let Some(r) = self.remove_area(area)
            && (at.x == r.x || at.x == r.x - 1)
        {
            return Some(ChipPart::Remove);
        }
        (self.face != ChipFace::Plain).then_some(ChipPart::Face)
    }

    /// A pointer event in `area`: a press on the face or the remove button.
    pub fn pointer(&self, area: Rect, p: Pointer) -> Option<ChipEvent> {
        if p.kind != PointerKind::Press {
            return None;
        }
        match self.part_at(area, p.at)? {
            ChipPart::Remove => Some(ChipEvent::Remove),
            ChipPart::Face => self.face_event(),
        }
    }
}

impl Widget for Chip<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &Chip<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 3 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let w = self.width().min(area.width);
        let rect = Rect::new(area.x, area.y, w, 1);
        let (ground, edge, ink) = self.colors();
        ends(look, buf, rect, ground, edge);
        let mut base = Style::new();
        if let Some(g) = ground {
            base = base.bg(t(g));
        }
        let role = match self.size {
            ChipSize::Sm => TextRole::Badge,
            ChipSize::Md => TextRole::Body,
        };
        let mut words_style = role.style(look).patch(base).fg(t(ink));
        if self.hovered == Some(ChipPart::Face) && self.face != ChipFace::Plain {
            words_style = words_style.add_modifier(Modifier::UNDERLINED);
        }
        let icon_style = base.fg(t(ink));
        let y = rect.y;
        let end = rect.right() - 1 - if self.removes() { 2 } else { 0 };
        let mut x = rect.x + 1;
        if let Some(c) = self.dot {
            x = put(buf, x, y, end, glyphs.status_dot, base.fg(t(c)));
            x += 1;
        }
        if let Some(g) = self.icon {
            x = put(buf, x, y, end, g, icon_style);
            x += 1;
        }
        let trail_w = self.trail().map_or(0, |g| text::width(g) as u16 + 1);
        let room = end.saturating_sub(x + trail_w) as usize;
        x = put(
            buf,
            x,
            y,
            end.saturating_sub(trail_w),
            &text::truncate(&self.words, room, glyphs.ellipsis),
            words_style,
        );
        if let Some(g) = self.trail() {
            put(buf, x + 1, y, end, g, icon_style);
        }

        // The remove button: its ink at 70 percent folded over the chip until hovered.
        if let Some(r) = self.remove_area(rect) {
            let variant = self.variant();
            let state = self.state();
            let surface = self.surface.unwrap_or("background");
            let mut st = base;
            if self.hovered == Some(ChipPart::Remove) {
                let hkey = if state == "selected" {
                    format!("chip.{variant}.selected+hover.remove")
                } else {
                    format!("chip.{variant}.hover.remove")
                };
                if let Some(g) = self.surface_paint(&hkey, "ground") {
                    st = st.bg(t(g));
                }
                st = st.fg(t(look.solid_on(&hkey, "ink", surface).unwrap_or(ink)));
            } else {
                let rkey = format!("chip.{variant}.{state}.remove");
                st = st.fg(t(look.solid_on(&rkey, "ink", surface).unwrap_or(ink)));
            }
            buf[(r.x, y)].set_symbol(glyphs.close).set_style(st);
            if self.focused == Some(ChipPart::Remove) {
                let ring_c = look
                    .ring("chip.base.focus.face", "ring")
                    .unwrap_or_else(|| look.color("ring"));
                if look.depth() == Depth::None {
                    buf[(r.x, y)].modifier.insert(Modifier::REVERSED);
                } else {
                    buf[(r.x - 1, y)].set_symbol(glyphs.ring_start).set_fg(t(ring_c));
                    if r.x + 1 < area.right() {
                        buf[(r.x + 1, y)].set_symbol(glyphs.ring_end).set_fg(t(ring_c));
                    }
                }
            }
        }
        if self.focused == Some(ChipPart::Face) && self.face != ChipFace::Plain {
            let ring_c = look
                .ring("chip.base.focus.face", "ring")
                .unwrap_or_else(|| look.color("ring"));
            ring(look, buf, rect, ring_c);
        }
    }
}

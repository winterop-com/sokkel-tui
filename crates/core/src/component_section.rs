//! ComponentSection, from sokkel-design `parts/component-section`.
//!
//! One component of the thing an inspector shows (a light, an audio source, a job's retry
//! policy): a header with a chevron that folds the body, a box that turns the component on and
//! off, its icon and title, and its more menu, over the component's rows. A press anywhere on the
//! header folds it, save on the box and the menu. While the component is off its title is muted and
//! its body dimmed, still there to edit. The app draws the rows in [`ComponentSection::body_area`].
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c45):
//!
//! - **The header.** One row on `panel-ground`, a column in at each side (4 px), its pieces a
//!   column apart (6 px): the chevron (`chevron-right` folded, `chevron-down` open; no turn in a
//!   cell), the box (`checkbox-on` in `primary` while on, `checkbox-off` in `muted-foreground`
//!   while off), the icon in `muted-foreground`, the title in the body role (500 is not bold in a
//!   cell) cut with the ellipsis, and at the row's end the more menu as a ghost icon button
//!   (`ellipsis`). Keyboard focus on the chevron or the box puts `focus-ring-start` and
//!   `focus-ring-end` in `ring` in the cells either side; without color the piece in reverse video.
//! - **The body.** The rows under the header, a column in at each side (8 px), no row over or
//!   under them (6 and 8 px) nor between them (4 px). Hidden while folded.
//! - **The rule.** A row of `rule` in the section's rule color under the body, or under the header
//!   while folded.
//! - **Off.** The title in its off ink; the body's inks, once the app has drawn it, in `faint`
//!   ([`ComponentSection::dim_body`]): a cell cannot be drawn at an opacity, and `faint` is the
//!   token the parts draw a shut piece's words in.
//! - **The menu.** parts/dropdown-menu under the button, lined up with its end, at least 23
//!   columns (192 px).

use crate::button::{Button, ButtonSize, ButtonVariant, Tip};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::menu::{DropdownMenu, MenuEvent, MenuState};
use crate::popup::{MenuAlign, PopupRow};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// The words a component section says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentWords {
    pub menu: String,
    pub enabled: String,
}

impl Default for ComponentWords {
    fn default() -> ComponentWords {
        ComponentWords {
            menu: "More actions".into(),
            enabled: "Enabled".into(),
        }
    }
}

impl ComponentWords {
    /// A word by its message id's key (`componentSection.menu` is `menu`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id.strip_prefix("componentSection.").unwrap_or(id) {
            "menu" => &self.menu,
            "enabled" => &self.enabled,
            _ => return None,
        })
    }
}

/// Which of the header's stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectionFocus {
    #[default]
    None,
    Chevron,
    /// The enabled box.
    Box,
    Menu,
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionEvent {
    /// Not the header's; Tab past the last stop is one.
    Ignored,
    Moved,
    Hovered,
    /// The body folded or shown (`onOpenChange`).
    OpenChange(bool),
    /// The component turned on or off (`onEnabledChange`).
    EnabledChange(bool),
    MenuOpened,
    MenuClosed,
    /// A menu row chosen, by its place among the rows.
    MenuAction(usize),
}

/// The header's focus and the open menu: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct SectionState {
    pub focus: SectionFocus,
    pub hover: Option<SectionFocus>,
    pub menu: MenuState,
    header_at: Option<Rect>,
    areas: Vec<(SectionFocus, Rect)>,
}

impl SectionState {
    pub fn new() -> SectionState {
        SectionState::default()
    }

    pub fn focused(mut self, focus: SectionFocus) -> SectionState {
        self.focus = focus;
        self
    }

    pub fn areas(&self) -> &[(SectionFocus, Rect)] {
        &self.areas
    }

    /// Where the menu's button was drawn: the menu's anchor.
    pub fn menu_anchor(&self) -> Option<Rect> {
        self.areas
            .iter()
            .find(|(f, _)| *f == SectionFocus::Menu)
            .map(|&(_, r)| r)
    }
}

/// A component section. Build it each frame with the app's open and enabled; draw it with its
/// [`SectionState`], the app's rows in its body, and its menu last.
#[derive(Debug, Clone)]
pub struct ComponentSection<'a> {
    look: &'a Look,
    title: String,
    icon: Option<String>,
    open: bool,
    enabled: Option<bool>,
    menu: Vec<PopupRow>,
    words: ComponentWords,
}

impl<'a> ComponentSection<'a> {
    pub fn new(look: &'a Look, title: impl Into<String>) -> ComponentSection<'a> {
        ComponentSection {
            look,
            title: title.into(),
            icon: None,
            open: true,
            enabled: None,
            menu: Vec::new(),
            words: ComponentWords::default(),
        }
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    /// Whether the body shows; open by default.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Whether the component is on; given, the header draws the box.
    pub fn enabled(mut self, enabled: Option<bool>) -> Self {
        self.enabled = enabled;
        self
    }

    /// What the more button offers: items and separators.
    pub fn menu(mut self, rows: impl IntoIterator<Item = PopupRow>) -> Self {
        self.menu = rows.into_iter().collect();
        self
    }

    pub fn words(mut self, words: ComponentWords) -> Self {
        self.words = words;
        self
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether the component is off: its title muted, its body dimmed.
    pub fn is_off(&self) -> bool {
        self.enabled == Some(false)
    }

    /// The rows it takes with `body` rows of the app's: the header, the body while open, the rule.
    pub fn height(&self, body: u16) -> u16 {
        1 + if self.open { body } else { 0 } + 1
    }

    /// Where the app draws the rows, in a section drawn at `area`: under the header, a column in
    /// at each side, above the rule. Empty while folded.
    pub fn body_area(&self, area: Rect) -> Rect {
        if !self.open || area.height < 3 {
            return Rect::new(area.x, area.y + 1.min(area.height), 0, 0);
        }
        Rect::new(area.x + 1, area.y + 1, area.width.saturating_sub(2), area.height - 2)
    }

    /// The menu, open under its button.
    pub fn dropdown(&self) -> DropdownMenu<'a> {
        DropdownMenu::new(self.look, self.menu.clone())
            .align(MenuAlign::End)
            .min_width(crate::cells::cols(192.0))
    }

    /// The stops Tab makes: the chevron, the box, the menu's button.
    pub fn stops(&self) -> Vec<SectionFocus> {
        let mut out = vec![SectionFocus::Chevron];
        if self.enabled.is_some() {
            out.push(SectionFocus::Box);
        }
        if !self.menu.is_empty() {
            out.push(SectionFocus::Menu);
        }
        out
    }

    /// What the status line says on a stop: the chevron's title and whether the body shows, the
    /// box's word and its state, the menu's word.
    pub fn tip(&self, state: &SectionState) -> Option<Tip> {
        let keys = Some("Enter Space".to_string());
        match state.focus {
            SectionFocus::Chevron => Some(Tip {
                words: self.title.clone(),
                shortcut: keys,
            }),
            SectionFocus::Box => Some(Tip {
                words: format!("{}, {}", self.words.enabled, self.title),
                shortcut: Some("Space".into()),
            }),
            SectionFocus::Menu => Some(Tip {
                words: self.words.menu.clone(),
                shortcut: keys,
            }),
            SectionFocus::None => None,
        }
    }

    fn press(&self, state: &mut SectionState, on: SectionFocus) -> SectionEvent {
        match on {
            SectionFocus::Chevron => SectionEvent::OpenChange(!self.open),
            SectionFocus::Box => match self.enabled {
                Some(e) => SectionEvent::EnabledChange(!e),
                None => SectionEvent::Ignored,
            },
            SectionFocus::Menu if !self.menu.is_empty() => {
                let ev = self.dropdown().handle(&mut state.menu, KeyPress::new(Key::Enter));
                self.said_by_menu(ev)
            }
            _ => SectionEvent::Ignored,
        }
    }

    fn said_by_menu(&self, ev: MenuEvent) -> SectionEvent {
        match ev {
            MenuEvent::Opened => SectionEvent::MenuOpened,
            MenuEvent::Closed => SectionEvent::MenuClosed,
            MenuEvent::Action(k, _) => SectionEvent::MenuAction(k),
            MenuEvent::Moved => SectionEvent::Moved,
            MenuEvent::Ignored => SectionEvent::Ignored,
        }
    }

    /// Answer a key: the open menu's first, else the focused stop's. Enter or Space on the chevron
    /// folds or shows the body; Space on the box turns the component on or off.
    pub fn handle(&self, state: &mut SectionState, key: KeyPress) -> SectionEvent {
        if key.alt || key.ctrl {
            return SectionEvent::Ignored;
        }
        if state.menu.open {
            let ev = self.dropdown().handle(&mut state.menu, key);
            return self.said_by_menu(ev);
        }
        let stops = self.stops();
        let at = stops.iter().position(|&s| s == state.focus);
        match key.key {
            Key::Tab => match at {
                Some(k) if k + 1 < stops.len() => {
                    state.focus = stops[k + 1];
                    SectionEvent::Moved
                }
                _ => SectionEvent::Ignored,
            },
            Key::BackTab => match at {
                Some(k) if k > 0 => {
                    state.focus = stops[k - 1];
                    SectionEvent::Moved
                }
                _ => SectionEvent::Ignored,
            },
            Key::Enter if state.focus == SectionFocus::Box => SectionEvent::Ignored,
            _ if key.is_press() => self.press(state, state.focus),
            _ => SectionEvent::Ignored,
        }
    }

    /// A pointer event, the section drawn last frame in a window of `window`: the open menu's
    /// first; a press on the box or the menu's button is theirs, anywhere else on the header
    /// folds or shows the body.
    pub fn pointer(&self, state: &mut SectionState, window: Rect, p: Pointer) -> SectionEvent {
        if state.menu.open
            && let Some(anchor) = state.menu_anchor()
        {
            let ev = self.dropdown().pointer(&mut state.menu, window, anchor, p);
            return self.said_by_menu(ev);
        }
        let under = state.areas.iter().find(|(_, r)| r.contains(p.at)).map(|&(s, _)| s);
        match p.kind {
            PointerKind::Move if under != state.hover => {
                state.hover = under;
                SectionEvent::Hovered
            }
            PointerKind::Press => match under {
                Some(s) => {
                    state.focus = s;
                    self.press(state, s)
                }
                None if state.header_at.is_some_and(|h| h.contains(p.at)) => SectionEvent::OpenChange(!self.open),
                None => SectionEvent::Ignored,
            },
            _ => SectionEvent::Ignored,
        }
    }

    /// While the component is off: the body's inks, once the app has drawn its rows, in `faint`.
    pub fn dim_body(&self, buf: &mut Buffer, area: Rect) {
        if !self.is_off() {
            return;
        }
        let body = self.body_area(area).intersection(buf.area);
        let faint = self.look.token("faint");
        for y in body.top()..body.bottom() {
            for x in body.left()..body.right() {
                buf[(x, y)].set_fg(faint);
            }
        }
    }

    /// The menu, while it is open: draw it after everything else.
    pub fn render_menu(&self, window: Rect, buf: &mut Buffer, state: &SectionState) {
        if let (true, Some(anchor)) = (state.menu.open, state.menu_anchor()) {
            self.dropdown().render(window, anchor, buf, &state.menu);
        }
    }
}

impl StatefulWidget for &ComponentSection<'_> {
    type State = SectionState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut SectionState) {
        let area = area.intersection(buf.area);
        state.areas.clear();
        state.header_at = None;
        if area.width < 8 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let ground = look
            .paint("component-section.base.rest.header", "ground")
            .unwrap_or_else(|| look.color("muted"));
        let header = Rect::new(area.x, area.y, area.width, 1);
        state.header_at = Some(header);
        let base = Style::new().bg(t(ground));
        buf.set_style(header, base);
        let y = header.y;
        let quiet = look
            .paint("component-section.base.rest.icon", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let ring = look
            .ring("component-section.base.focus.chevron", "outline")
            .unwrap_or_else(|| look.color("ring"));
        // The focus ring either side of a piece `w` columns wide.
        let mark = |buf: &mut Buffer, x: u16, w: u16, focused: bool| {
            if !focused {
                return;
            }
            if bare {
                for c in x..x + w {
                    buf[(c, y)].modifier.insert(Modifier::REVERSED);
                }
            } else {
                buf[(x - 1, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                buf[(x + w, y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
            }
        };

        // From the end: the menu's button.
        let mut end = header.right() - 1;
        if !self.menu.is_empty() {
            let b = Button::icon(look, glyphs.more, self.words.menu.clone())
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Xs)
                .opens_menu(state.menu.open)
                .focused(state.focus == SectionFocus::Menu)
                .hovered(state.hover == Some(SectionFocus::Menu));
            let w = b.width();
            if end > header.x + w + 6 {
                let r = Rect::new(end - w, y, w, 1);
                b.render(r, buf);
                state.areas.push((SectionFocus::Menu, r));
                end = r.x.saturating_sub(1);
            }
        }

        let mut x = header.x + 1;
        let chevron_ink = look
            .paint("component-section.base.rest.chevron", "ink")
            .unwrap_or(quiet);
        let chevron = if self.open { glyphs.chevron_down } else { glyphs.chevron };
        buf.set_string(x, y, chevron, base.fg(t(chevron_ink)));
        state.areas.push((SectionFocus::Chevron, Rect::new(x, y, 1, 1)));
        let cw = text::width(chevron) as u16;
        mark(buf, x, cw, state.focus == SectionFocus::Chevron);
        x += cw + 1;
        if let Some(on) = self.enabled {
            let (g, ink) = if on {
                (glyphs.checkbox_on, look.color("primary"))
            } else {
                (glyphs.checkbox_off, look.color("muted-foreground"))
            };
            buf.set_string(x, y, g, base.fg(t(ink)));
            let gw = text::width(g) as u16;
            state.areas.push((SectionFocus::Box, Rect::new(x, y, gw, 1)));
            mark(buf, x, gw, state.focus == SectionFocus::Box);
            x += gw + 1;
        }
        if let Some(icon) = &self.icon {
            buf.set_string(x, y, icon, base.fg(t(quiet)));
            x += text::width(icon) as u16 + 1;
        }
        if x < end {
            let room = (end - x) as usize;
            let st = if self.is_off() { "off" } else { "rest" };
            let ink = look
                .paint(&format!("component-section.base.{st}.title"), "ink")
                .unwrap_or_else(|| look.color("foreground"));
            let title = text::truncate(&self.title, room, glyphs.ellipsis);
            buf.set_stringn(x, y, title, room, TextRole::Body.style(look).patch(base).fg(t(ink)));
        }

        // The rule under the body, or under the header while folded.
        let rule_y = if self.open { area.bottom() - 1 } else { area.y + 1 };
        if rule_y > y && rule_y < area.bottom() {
            let ink = look
                .paint("component-section.base.rest.section", "rule")
                .unwrap_or_else(|| look.color("border"));
            for rx in area.left()..area.right() {
                buf[(rx, rule_y)]
                    .set_symbol(glyphs.rule)
                    .set_style(Style::new().fg(t(ink)));
            }
        }
    }
}

//! ServerMenu, from sokkel-design `parts/server-menu`.
//!
//! The server an app talks to, for the top bar's actions: a dot in the state's color, the server's
//! name and its version, opening a menu that says the state in words with the server's facts under
//! it, the checks behind the state, Check again, and the app's own items. The app may name states
//! of its own (degraded), and draw a quiet face that is a dot alone until something is wrong.
//!
//! In cells (the spec has no `cells` note; sokkel-tui's reading, proposal c15):
//! - The face is a ghost button at sm, one row: a column of padding (8 px) at each end, then the
//!   dot (`status-dot`, one column), the name, the version and the chevron (`chevron-down` in
//!   `muted-foreground`), a column apart (8 px). The version is on the version paint's ground
//!   (`secondary`) in the badge role, a column of padding each side, as a badge is drawn. With
//!   [`ServerMenu::narrow`] (below md) the name gives way; the dot and the version stay. Quiet,
//!   the face is the dot alone while well or being asked, and the dot and the state's words when
//!   not. The ghost's hover and open grounds are its paints' flat forms; keyboard focus is the ring
//!   beside its ends (T4), the face reversed without color.
//! - The dot: up in `status-succeeded`, down in `status-failed`, checking in `status-skipped`
//!   (index.json `statuses`), an app's own state in its tone. The pulse while checking is not
//!   drawn: a cell does not breathe without a blend.
//! - The menu is the dropdown menu's popup ([`crate::popup`]), 288 px wide (34 columns), its end
//!   level with the face's end, under it. Its rows: the state's label (its icon in the dot's color,
//!   then the words); the info, the name in the body role in `popover-foreground`, the
//!   environment and (quiet) the version after it in `muted-foreground`, then each fact a row in
//!   the help role; the checks behind a separator, each its dot, its name, its state's words and
//!   its detail in `muted-foreground`; then behind a separator Check again (`rotate-cw`; a spinner
//!   frame and Checking, disabled, while checking) and the app's items. The 8 px and 6 px of the
//!   info's padding are the popup's column; its 4 px between lines no row.
//! - The state's icons: glyphs.json has no plug and no crashed server. Well is `circle-check`,
//!   down `circle-alert`, checking `rotate-cw`, an app's own state `triangle-alert`.
//! - The tooltip has no floating box: its words (the name, the environment, the version, Checked
//!   and the checks) are the status line's while the face has focus ([`ServerMenu::tip`]).

use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::popup::{Item, Popup, PopupEvent, PopupKind, PopupRow, handle, stops};
use crate::status::Status;
use crate::table::StatusTone;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// The menu's width, in px (`sizes.menu.width`).
const MENU_PX: f64 = 288.0;

/// Whether the server answers, does not, is being asked, or a state the app names.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ServerState {
    #[default]
    Up,
    Down,
    Checking,
    /// A state the app names in [`ServerMenu::states`] (`degraded`).
    Own(String),
}

impl ServerState {
    pub fn name(&self) -> &str {
        match self {
            ServerState::Up => "up",
            ServerState::Down => "down",
            ServerState::Checking => "checking",
            ServerState::Own(n) => n,
        }
    }
}

/// A state of the app's own, or its change to up, down or checking: its words and its tone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnState {
    pub name: String,
    pub words: String,
    pub tone: StatusTone,
}

impl OwnState {
    pub fn new(name: impl Into<String>, words: impl Into<String>, tone: StatusTone) -> OwnState {
        OwnState {
            name: name.into(),
            words: words.into(),
            tone,
        }
    }
}

/// One check behind the state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerCheck {
    pub name: String,
    pub state: ServerState,
    pub detail: Option<String>,
}

impl ServerCheck {
    pub fn new(name: impl Into<String>, state: ServerState) -> ServerCheck {
        ServerCheck {
            name: name.into(),
            state,
            detail: None,
        }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// The server menu's words, with sokkel-ui's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerWords {
    pub up: String,
    pub down: String,
    pub checking: String,
    pub check: String,
    pub label: String,
    /// `{ago}` written in.
    pub checked_at: String,
}

impl Default for ServerWords {
    fn default() -> ServerWords {
        ServerWords {
            up: "Connected".into(),
            down: "Not answering".into(),
            checking: "Checking".into(),
            check: "Check again".into(),
            label: "Server".into(),
            checked_at: "Checked {ago}".into(),
        }
    }
}

/// What lives between frames: the menu open or not, its highlight, where the face and the menu
/// were drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ServerMenuState {
    pub open: bool,
    /// The highlighted row, by its index among the menu's rows.
    pub highlight: usize,
    face: Rect,
    menu: Rect,
}

impl ServerMenuState {
    /// Where the face was last drawn: the menu's anchor.
    pub fn face(&self) -> Rect {
        self.face
    }

    /// Where the menu was last drawn.
    pub fn menu(&self) -> Rect {
        self.menu
    }
}

/// What a key or the pointer did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerEvent {
    Ignored,
    Opened,
    /// Closed without an action: focus back on the face.
    Closed,
    Moved,
    /// The face pressed with [`ServerMenu::on_press`]: the app opens its own pane.
    Press,
    /// Check again (`onCheck`); the menu stays open to show the answer.
    Check,
    /// One of the app's items, by its index; the menu closes.
    Item(usize),
}

/// A server menu. Build it each frame; draw the face with [`StatefulWidget`] and the open menu
/// with [`ServerMenu::render_menu`], last.
#[derive(Debug, Clone)]
pub struct ServerMenu<'a> {
    look: &'a Look,
    name: String,
    version: Option<String>,
    environment: Option<String>,
    state: ServerState,
    states: Vec<OwnState>,
    quiet: bool,
    checks: Vec<ServerCheck>,
    checked_ago: Option<String>,
    on_press: bool,
    facts: Vec<String>,
    on_check: bool,
    items: Vec<Item>,
    narrow: bool,
    focused: bool,
    hovered: bool,
    elapsed_ms: u64,
    words: ServerWords,
}

impl<'a> ServerMenu<'a> {
    pub fn new(look: &'a Look, name: impl Into<String>, state: ServerState) -> ServerMenu<'a> {
        ServerMenu {
            look,
            name: name.into(),
            version: None,
            environment: None,
            state,
            states: Vec::new(),
            quiet: false,
            checks: Vec::new(),
            checked_ago: None,
            on_press: false,
            facts: Vec::new(),
            on_check: false,
            items: Vec::new(),
            narrow: false,
            focused: false,
            hovered: false,
            elapsed_ms: 0,
            words: ServerWords::default(),
        }
    }

    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    pub fn environment(mut self, environment: impl Into<String>) -> Self {
        self.environment = Some(environment.into());
        self
    }

    /// The app's own states; one named up, down or checking changes that state's words or tone.
    pub fn states(mut self, states: impl IntoIterator<Item = OwnState>) -> Self {
        self.states = states.into_iter().collect();
        self
    }

    /// A face that is the dot alone while the server is well or being asked.
    pub fn quiet(mut self, quiet: bool) -> Self {
        self.quiet = quiet;
        self
    }

    pub fn checks(mut self, checks: impl IntoIterator<Item = ServerCheck>) -> Self {
        self.checks = checks.into_iter().collect();
        self
    }

    /// When the server was last asked, as the app writes it relative to now (`2 minutes ago`).
    pub fn checked_ago(mut self, ago: impl Into<String>) -> Self {
        self.checked_ago = Some(ago.into());
        self
    }

    /// Pressing the face is the app's (`onPress`): no menu and no chevron.
    pub fn on_press(mut self, on: bool) -> Self {
        self.on_press = on;
        self
    }

    /// Lines under the name in the menu.
    pub fn facts(mut self, facts: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.facts = facts.into_iter().map(Into::into).collect();
        self
    }

    /// The app asks again (`onCheck`): Check again in the menu.
    pub fn on_check(mut self, on: bool) -> Self {
        self.on_check = on;
        self
    }

    /// The app's own items after Check again.
    pub fn items(mut self, items: impl IntoIterator<Item = Item>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    /// Below md: the name gives way on the face.
    pub fn narrow(mut self, narrow: bool) -> Self {
        self.narrow = narrow;
        self
    }

    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// How long the server has been asked, for Check again's spinner.
    pub fn elapsed(mut self, ms: u64) -> Self {
        self.elapsed_ms = ms;
        self
    }

    pub fn words(mut self, words: ServerWords) -> Self {
        self.words = words;
        self
    }

    fn own(&self, state: &ServerState) -> Option<&OwnState> {
        self.states.iter().find(|s| s.name == state.name())
    }

    /// A state's words.
    pub fn state_words(&self, state: &ServerState) -> String {
        if let Some(o) = self.own(state) {
            return o.words.clone();
        }
        match state {
            ServerState::Up => self.words.up.clone(),
            ServerState::Down => self.words.down.clone(),
            ServerState::Checking => self.words.checking.clone(),
            ServerState::Own(n) => Status::of(n.clone()).words().to_string(),
        }
    }

    /// A state's dot color and its words' ink.
    pub fn state_colors(&self, state: &ServerState) -> (Rgba, Rgba) {
        let status = match (self.own(state), state) {
            (Some(o), _) => Status::toned(o.words.clone(), o.tone),
            (None, ServerState::Up) => Status::of("succeeded"),
            (None, ServerState::Down) => Status::of("failed"),
            (None, ServerState::Checking) => Status::of("skipped"),
            (None, ServerState::Own(n)) => Status::of(n.clone()),
        };
        status.colors(self.look)
    }

    /// Whether the state is well or being asked: quiet draws the dot alone then.
    pub fn well(&self) -> bool {
        match (self.own(&self.state), &self.state) {
            (Some(o), _) => o.tone == StatusTone::Good,
            (None, ServerState::Up | ServerState::Checking) => true,
            (None, ServerState::Own(n)) => matches!(n.as_str(), "succeeded" | "good" | "ok"),
            (None, ServerState::Down) => false,
        }
    }

    fn opens(&self) -> bool {
        !self.on_press
    }

    /// The face's pieces after its dot: the state's words (quiet and wrong), or the name, the
    /// version and the chevron.
    fn face_pieces(&self) -> (Option<String>, Option<String>, Option<String>, bool) {
        if self.quiet {
            let words = (!self.well()).then(|| self.state_words(&self.state));
            return (words, None, None, false);
        }
        let name = (!self.narrow && !self.name.is_empty()).then(|| self.name.clone());
        (None, name, self.version.clone(), self.opens())
    }

    /// The face's columns.
    pub fn face_width(&self) -> u16 {
        let (words, name, version, chevron) = self.face_pieces();
        let mut w = 1 + 1 + 1;
        for s in [&words, &name].into_iter().flatten() {
            w += 1 + text::width(s) as u16;
        }
        if let Some(v) = &version {
            w += 1 + text::width(v) as u16 + 2;
        }
        if chevron {
            w += 2;
        }
        w
    }

    /// The face's name, as a screen reader would say it: the label, the name, the version and the
    /// state.
    pub fn face_words(&self) -> String {
        let mut parts = vec![self.words.label.clone(), self.name.clone()];
        if let Some(v) = &self.version {
            parts.push(v.clone());
        }
        parts.push(self.state_words(&self.state));
        parts.retain(|p| !p.is_empty());
        parts.join(", ")
    }

    /// What the status line says while the face has focus (the tooltip's words): the name, the
    /// environment and the version, Checked, then the checks.
    pub fn tip(&self, state: &ServerMenuState) -> Option<String> {
        if !self.focused || state.open {
            return None;
        }
        let mut head = vec![self.name.clone()];
        head.extend(self.environment.clone());
        head.extend(self.version.clone());
        let mut words = format!("{}: {}", head.join(" "), self.state_words(&self.state));
        if let Some(ago) = &self.checked_ago {
            words += &format!(". {}", self.words.checked_at.replace("{ago}", ago));
        }
        for c in &self.checks {
            words += &format!(". {}: {}", c.name, self.state_words(&c.state));
            if let Some(d) = &c.detail {
                words += &format!(", {d}");
            }
        }
        Some(words)
    }

    /// The menu's rows, as the popup draws them: labels for the state, the info and the checks
    /// (drawn over with their own colors), then Check again and the app's items.
    fn rows(&self) -> Vec<PopupRow> {
        let mut rows = vec![PopupRow::Label(String::new()), PopupRow::Label(String::new())];
        rows.extend(self.facts.iter().cloned().map(PopupRow::Label));
        if !self.checks.is_empty() {
            rows.push(PopupRow::Separator);
            rows.extend(self.checks.iter().map(|_| PopupRow::Label(String::new())));
        }
        if self.on_check || !self.items.is_empty() {
            rows.push(PopupRow::Separator);
        }
        if self.on_check {
            let checking = self.state == ServerState::Checking;
            let (label, icon) = if checking {
                (self.words.checking.clone(), self.look.spinner_frame(self.elapsed_ms))
            } else {
                (self.words.check.clone(), self.look.glyphs().retry)
            };
            rows.push(Item::new(label).icon(icon).disabled(checking).into());
        }
        rows.extend(self.items.iter().cloned().map(PopupRow::Item));
        rows
    }

    /// The row Check again stands on, and the first of the app's items.
    fn action_rows(&self) -> (Option<usize>, usize) {
        let rows = self.rows();
        let n = rows.len();
        let first_item = n - self.items.len();
        let check = self.on_check.then(|| first_item - 1);
        (check, first_item)
    }

    /// Where the open menu stands for a face at `anchor` in `window`: 34 columns (at most the
    /// window less 2), its end level with the face's end, under it, or over it where there is no
    /// room under.
    pub fn menu_area(&self, window: Rect, anchor: Rect) -> Rect {
        let w = crate::cells::cols(MENU_PX).min(window.width.saturating_sub(2)).max(8);
        let h = (self.rows().len() as u16 + 2).min(window.height);
        let x = anchor
            .right()
            .saturating_sub(w)
            .min(window.right().saturating_sub(w))
            .max(window.x);
        let y = if anchor.bottom() + h <= window.bottom() {
            anchor.bottom()
        } else if anchor.y >= window.y + h {
            anchor.y - h
        } else {
            window.bottom().saturating_sub(h)
        };
        Rect::new(x, y, w, h)
    }

    fn act(&self, state: &mut ServerMenuState, row: usize) -> ServerEvent {
        let (check, first) = self.action_rows();
        if Some(row) == check {
            return ServerEvent::Check;
        }
        if row >= first {
            state.open = false;
            return ServerEvent::Item(row - first);
        }
        ServerEvent::Ignored
    }

    fn open(&self, state: &mut ServerMenuState) -> ServerEvent {
        state.open = true;
        state.highlight = stops(&self.rows()).first().copied().unwrap_or(0);
        ServerEvent::Opened
    }

    /// Answer a key: on the face while the menu is shut (Enter, Space or Down opens it, or presses
    /// the face with `on_press`), in the menu while it is open (the dropdown menu's keys, Escape
    /// shuts it).
    pub fn handle(&self, state: &mut ServerMenuState, key: KeyPress) -> ServerEvent {
        if key.alt || key.ctrl {
            return ServerEvent::Ignored;
        }
        if !state.open {
            return match key.key {
                Key::Enter | Key::Char(' ') | Key::Down if self.on_press => ServerEvent::Press,
                Key::Enter | Key::Char(' ') | Key::Down => self.open(state),
                _ => ServerEvent::Ignored,
            };
        }
        let rows = self.rows();
        match handle(&rows, &mut state.highlight, key, false) {
            PopupEvent::Moved => ServerEvent::Moved,
            PopupEvent::Closed => {
                state.open = false;
                ServerEvent::Closed
            }
            PopupEvent::Chosen(row) => self.act(state, row),
            _ => ServerEvent::Ignored,
        }
    }

    /// A pointer event on the face and the open menu, where they were last drawn. Shut, a press
    /// on the face opens it; open, the highlight follows the pointer, a press on an action acts, a
    /// press on the face or outside shuts it.
    pub fn pointer(&self, state: &mut ServerMenuState, p: Pointer) -> ServerEvent {
        if !state.open {
            if p.kind == PointerKind::Press && state.face.contains(p.at) {
                return if self.on_press {
                    ServerEvent::Press
                } else {
                    self.open(state)
                };
            }
            return ServerEvent::Ignored;
        }
        let row = self.row_at(state, p.at);
        match p.kind {
            PointerKind::Move => match row {
                Some(r) if r != state.highlight => {
                    state.highlight = r;
                    ServerEvent::Moved
                }
                _ => ServerEvent::Ignored,
            },
            PointerKind::Press => match row {
                Some(r) => {
                    state.highlight = r;
                    self.act(state, r)
                }
                None if state.menu.contains(p.at) => ServerEvent::Ignored,
                None => {
                    state.open = false;
                    ServerEvent::Closed
                }
            },
            _ => ServerEvent::Ignored,
        }
    }

    /// The action row at `at` in the open menu.
    fn row_at(&self, state: &ServerMenuState, at: Position) -> Option<usize> {
        let m = state.menu;
        let inner = Rect::new(m.x + 1, m.y + 1, m.width.saturating_sub(2), m.height.saturating_sub(2));
        if !inner.contains(at) {
            return None;
        }
        let k = (at.y - inner.y) as usize;
        stops(&self.rows()).contains(&k).then_some(k)
    }

    /// Draw the open menu for a face at `anchor` in `window`: last, over what is under it.
    pub fn render_menu(&self, window: Rect, anchor: Rect, buf: &mut Buffer, state: &mut ServerMenuState) {
        if !state.open || self.on_press {
            return;
        }
        state.face = anchor;
        let area = self.menu_area(window, anchor).intersection(buf.area);
        state.menu = area;
        let rows = self.rows();
        let popup = Popup::new(self.look, PopupKind::Menu, &rows).highlight(Some(state.highlight));
        (&popup).render(area, buf);
        if area.width < 8 || area.height < 3 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let frame = "dropdown-menu.base.rest.popup";
        let ground = look.paint(frame, "ground").unwrap_or_else(|| look.color("popover"));
        let ink = look
            .paint(frame, "ink")
            .unwrap_or_else(|| look.color("popover-foreground"));
        let quiet = look
            .paint("server-menu.base.rest.info", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let label_ink = look.paint("dropdown-menu.base.rest.label", "ink").unwrap_or(quiet);
        let inner = Rect::new(area.x + 1, area.y + 1, area.width - 2, area.height - 2);
        let x0 = inner.x + 1;
        let line = |buf: &mut Buffer, y: u16, pieces: &[(String, Style)]| {
            if y >= inner.bottom() {
                return;
            }
            buf.set_style(Rect::new(inner.x, y, inner.width, 1), Style::new().bg(t(ground)));
            let mut x = x0;
            for (s, st) in pieces {
                let left = (inner.right().saturating_sub(1)).saturating_sub(x) as usize;
                if left == 0 {
                    break;
                }
                let s = text::truncate(s, left, glyphs.ellipsis);
                buf.set_string(x, y, &s, st.bg(t(ground)));
                x += text::width(&s) as u16;
            }
        };

        // The state's label: its icon in the dot's color, then the words.
        let (dot, _) = self.state_colors(&self.state);
        let icon = match (&self.state, self.well()) {
            (ServerState::Checking, _) => glyphs.retry,
            (_, true) => glyphs.check,
            (ServerState::Down, _) => glyphs.issue_critical,
            _ => glyphs.issue_warning,
        };
        line(
            buf,
            inner.y,
            &[
                (format!("{icon} "), Style::new().fg(t(dot))),
                (
                    self.state_words(&self.state),
                    TextRole::Label.style(look).fg(t(label_ink)),
                ),
            ],
        );
        // The info: the name, the environment and, quiet, the version.
        let mut info = vec![(self.name.clone(), TextRole::Body.style(look).fg(t(ink)))];
        let help = TextRole::Help.style(look).fg(t(quiet));
        if let Some(e) = &self.environment {
            info.push((format!(" {e}"), help));
        }
        if let (true, Some(v)) = (self.quiet, &self.version) {
            info.push((format!(" {v}"), help));
        }
        line(buf, inner.y + 1, &info);
        // The checks.
        if !self.checks.is_empty() {
            let y0 = inner.y + 2 + self.facts.len() as u16 + 1;
            for (k, c) in self.checks.iter().enumerate() {
                let (cdot, _) = self.state_colors(&c.state);
                let mut pieces = vec![
                    (format!("{} ", glyphs.status_dot), Style::new().fg(t(cdot))),
                    (c.name.clone(), TextRole::Body.style(look).fg(t(ink))),
                    (format!(" {}", self.state_words(&c.state)), help),
                ];
                if let Some(d) = &c.detail {
                    pieces.push((format!(", {d}"), help));
                }
                line(buf, y0 + k as u16, &pieces);
            }
        }
    }
}

/// The face: a ghost button at sm with the dot, the name, the version and the chevron.
impl StatefulWidget for &ServerMenu<'_> {
    type State = ServerMenuState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut ServerMenuState) {
        let area = area.intersection(buf.area);
        let w = self.face_width().min(area.width);
        state.face = Rect::new(area.x, area.y, w, area.height.min(1));
        if w < 3 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let ground_state = if state.open {
            "open"
        } else if self.hovered {
            "hover"
        } else {
            "rest"
        };
        let gkey = format!("button.ghost.{ground_state}.container");
        let ink = look
            .paint(&gkey, "ink")
            .or_else(|| look.paint("button.ghost.rest.container", "ink"))
            .unwrap_or_else(|| look.color("foreground"));
        let face = Rect::new(area.x, area.y, w, 1);
        let mut base = Style::new().fg(t(ink));
        if look.shows(&gkey, "ground")
            && let Some(g) = look.paint(&gkey, "ground")
        {
            base = base.bg(t(g));
            buf.set_style(face, base);
        }
        if bare && self.focused && !state.open {
            base = base.add_modifier(Modifier::REVERSED);
            buf.set_style(face, Style::new().add_modifier(Modifier::REVERSED));
        }
        let end = face.right().saturating_sub(1);
        let (dot, sink) = self.state_colors(&self.state);
        let y = area.y;
        let mut x = area.x + 1;
        buf[(x, y)].set_symbol(glyphs.status_dot).set_style(base.fg(t(dot)));
        x += 1;
        let (words, name, version, chevron) = self.face_pieces();
        let put = |buf: &mut Buffer, x: &mut u16, s: &str, st: Style| {
            let room = end.saturating_sub(*x + 1) as usize;
            if room == 0 {
                return;
            }
            let s = text::truncate(s, room, glyphs.ellipsis);
            buf.set_string(*x + 1, y, &s, st);
            *x += 1 + text::width(&s) as u16;
        };
        if let Some(wd) = &words {
            put(buf, &mut x, wd, TextRole::Badge.style(look).patch(base).fg(t(sink)));
        }
        if let Some(n) = &name {
            put(buf, &mut x, n, TextRole::Badge.style(look).patch(base));
        }
        if let Some(v) = &version {
            let vk = "server-menu.base.rest.version";
            let vg = look.paint(vk, "ground").unwrap_or_else(|| look.color("secondary"));
            let vi = look
                .paint(vk, "ink")
                .unwrap_or_else(|| look.color("secondary-foreground"));
            let st = TextRole::Badge.style(look).patch(base).fg(t(vi)).bg(t(vg));
            put(buf, &mut x, &format!(" {v} "), st);
        }
        if chevron {
            let ci = look
                .paint("server-menu.base.rest.chevron", "ink")
                .unwrap_or_else(|| look.color("muted-foreground"));
            put(buf, &mut x, glyphs.chevron_down, base.fg(t(ci)));
        }
        if self.focused && !state.open && !bare {
            let ring = look
                .ring("button.ghost.focus.container", "outline")
                .unwrap_or_else(|| look.color("ring"));
            if face.x > buf.area.x {
                buf[(face.x - 1, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
            }
            if face.right() < buf.area.right() {
                buf[(face.right(), y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
            }
        }
    }
}

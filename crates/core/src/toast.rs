//! Toast: a short note that something happened (a run started, a token copied), over the page in
//! its bottom end corner, closing itself after a while, from sokkel-design `parts/toast`.
//!
//! In cells (the part's `cells` note): each toast is a box in its paint's edge (`border-strong`),
//! corners by `radius-surface`, on `popover`, no shadow; at most 46 columns wide (384 px), the room
//! less 2 where it is narrower, padded a column inside the edge. The head row: the type's mark (a
//! column, `circle-check`, `info`, `triangle-alert`, `circle-alert` for error, the spinner for
//! loading) in the type's ink, a column, the title in the card's ink, bold, cut with the ellipsis
//! (the whole said in the status line while the toast has focus, principle 23); then the action as
//! parts/button at sm and the close as a three-column icon button in its paint's ink, a column
//! apart, at the row's end. The description is under the title, aligned with it, in its paint's
//! ink (`muted-foreground`), wrapping to at most 3 lines. The toasts stand a row apart, newest at
//! the bottom, a column in from the room's end and a row up from its bottom (the status line); no
//! peek and no scaling. Keyboard focus on a toast draws its edge in the focus outline's color, on
//! its action or close the focus ring beside it (T4).
//!
//! [`Toaster`] holds the toasts and their timers: `limit` (3) show, a newer one pushing the oldest
//! out of view where it waits, its timer held; each closes itself after its timeout (5000 ms, 0
//! keeps it) unless focus is in the toasts. F6 moves focus into them ([`Toaster::enter`]), Tab
//! reaches each toast, its action and its close, newest first, and leaves past the last; Escape
//! closes the toast with focus; Enter or Space presses the action or the close. A terminal reports
//! no hover, so only focus holds the timers, and no swipe closes a toast.

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::item_card::frame;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// What a toast is about, picking its mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastType {
    Success,
    Info,
    Warning,
    Error,
    /// An action still running: the spinner, until the app updates or closes the toast.
    Loading,
}

impl ToastType {
    fn key(self) -> &'static str {
        match self {
            ToastType::Success => "success",
            ToastType::Info => "info",
            ToastType::Warning => "warning",
            ToastType::Error => "error",
            ToastType::Loading => "loading",
        }
    }
}

/// How a toast is announced: low after what is being said, high at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToastPriority {
    #[default]
    Low,
    High,
}

/// The words a toast says, with the spec's English defaults, each under its message id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastWords {
    /// `toast.close`: the close button's name.
    pub close: String,
    /// `toast.region`: the toasts' region's name.
    pub region: String,
}

impl Default for ToastWords {
    fn default() -> Self {
        ToastWords {
            close: "Close toast".into(),
            region: "Notifications".into(),
        }
    }
}

impl ToastWords {
    /// A word by its message id (`toast.close`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        match id {
            "toast.close" => Some(&self.close),
            "toast.region" => Some(&self.region),
            _ => None,
        }
    }
}

/// One toast, as the app adds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub kind: Option<ToastType>,
    pub title: String,
    pub description: Option<String>,
    /// The action's label (View run, Undo): a press comes back as [`ToastEvent::Action`].
    pub action: Option<String>,
    /// ms it stays; None takes the toaster's (5000), 0 keeps it until it is closed.
    pub timeout_ms: Option<u64>,
    pub priority: ToastPriority,
}

impl Toast {
    pub fn new(title: impl Into<String>) -> Toast {
        Toast {
            kind: None,
            title: title.into(),
            description: None,
            action: None,
            timeout_ms: None,
            priority: ToastPriority::Low,
        }
    }

    pub fn kind(mut self, kind: ToastType) -> Self {
        self.kind = Some(kind);
        self
    }

    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    pub fn action(mut self, label: impl Into<String>) -> Self {
        self.action = Some(label.into());
        self
    }

    pub fn timeout(mut self, ms: u64) -> Self {
        self.timeout_ms = Some(ms);
        self
    }

    pub fn priority(mut self, priority: ToastPriority) -> Self {
        self.priority = priority;
        self
    }
}

/// Where keyboard focus is in the toasts, by toast id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastFocus {
    Toast(u64),
    Action(u64),
    Close(u64),
}

impl ToastFocus {
    pub fn id(self) -> u64 {
        match self {
            ToastFocus::Toast(id) | ToastFocus::Action(id) | ToastFocus::Close(id) => id,
        }
    }
}

/// What a key or a press did in the toasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastEvent {
    Ignored,
    /// Focus moved within the toasts.
    Moved,
    /// A toast's action was pressed, by its id.
    Action(u64),
    /// A toast closed by the reader (its close, Escape), by its id.
    Closed(u64),
    /// Focus left the toasts (Tab past the last, Shift Tab before the first): the app's focus is
    /// where it was.
    Left,
}

#[derive(Debug, Clone)]
struct Shown {
    id: u64,
    toast: Toast,
    /// ms left on its timer; None keeps it.
    left: Option<u64>,
}

/// The toasts an app has added, their timers and the keyboard focus in them.
#[derive(Debug, Clone)]
pub struct Toaster {
    shown: Vec<Shown>,
    limit: usize,
    timeout_ms: u64,
    next: u64,
    focus: Option<ToastFocus>,
    last: Option<u64>,
    now: u64,
    closed: Vec<u64>,
    said: Option<String>,
}

impl Default for Toaster {
    fn default() -> Self {
        Toaster {
            shown: Vec::new(),
            limit: 3,
            timeout_ms: 5000,
            next: 1,
            focus: None,
            last: None,
            now: 0,
            closed: Vec::new(),
            said: None,
        }
    }
}

impl Toaster {
    pub fn new() -> Toaster {
        Toaster::default()
    }

    /// How many show at once (3).
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit.max(1);
        self
    }

    /// The timeout of a toast that names none (5000 ms).
    pub fn timeout(mut self, ms: u64) -> Self {
        self.timeout_ms = ms;
        self
    }

    /// Adds a toast; its id updates or closes it later. A high priority one is said in the status
    /// line's note at once ([`Toaster::take_said`]).
    pub fn add(&mut self, toast: Toast) -> u64 {
        let id = self.next;
        self.next += 1;
        if toast.priority == ToastPriority::High {
            self.said = Some(match &toast.description {
                Some(d) => format!("{}: {d}", toast.title),
                None => toast.title.clone(),
            });
        }
        let left = self.timer(&toast);
        self.shown.push(Shown { id, toast, left });
        id
    }

    fn timer(&self, toast: &Toast) -> Option<u64> {
        match toast.timeout_ms.unwrap_or(self.timeout_ms) {
            0 => None,
            ms => Some(ms),
        }
    }

    /// Changes a toast in place (a loading one done): its timer starts again.
    pub fn update(&mut self, id: u64, toast: Toast) {
        let left = self.timer(&toast);
        if let Some(s) = self.shown.iter_mut().find(|s| s.id == id) {
            s.toast = toast;
            s.left = left;
        }
    }

    /// Closes a toast, whoever closes it; [`Toaster::take_closed`] hears it.
    pub fn close(&mut self, id: u64) {
        let Some(at) = self.shown.iter().position(|s| s.id == id) else {
            return;
        };
        // Focus on it moves to the next toast's own stop, or leaves.
        if self.focus.is_some_and(|f| f.id() == id) {
            let order = self.visible_ids();
            let k = order.iter().position(|&i| i == id).unwrap_or(0);
            let next = order.get(k + 1).or_else(|| k.checked_sub(1).and_then(|p| order.get(p)));
            self.focus = next.map(|&i| ToastFocus::Toast(i));
        }
        self.shown.remove(at);
        self.closed.push(id);
    }

    /// The toasts closed since the last call (`onOpenChange(false)`), by id.
    pub fn take_closed(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.closed)
    }

    /// What arrived to be said at once (a high priority toast), since the last call.
    pub fn take_said(&mut self) -> Option<String> {
        self.said.take()
    }

    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    pub fn get(&self, id: u64) -> Option<&Toast> {
        self.shown.iter().find(|s| s.id == id).map(|s| &s.toast)
    }

    /// The toasts in view, newest first, each with its id.
    pub fn visible(&self) -> Vec<(u64, &Toast)> {
        self.shown
            .iter()
            .rev()
            .take(self.limit)
            .map(|s| (s.id, &s.toast))
            .collect()
    }

    fn visible_ids(&self) -> Vec<u64> {
        self.visible().into_iter().map(|(id, _)| id).collect()
    }

    /// How many wait out of view.
    pub fn waiting(&self) -> usize {
        self.shown.len().saturating_sub(self.limit)
    }

    pub fn focus(&self) -> Option<ToastFocus> {
        self.focus
    }

    /// Whether keyboard focus is in the toasts: keys come here first, and every timer holds.
    pub fn focused(&self) -> bool {
        self.focus.is_some()
    }

    /// F6: focus to the newest toast, holding every timer. False with no toast shown.
    pub fn enter(&mut self) -> bool {
        self.focus = self.visible_ids().first().map(|&id| ToastFocus::Toast(id));
        self.focus.is_some()
    }

    /// The clock moved on: the toasts in view count down, unless focus holds them; one at 0 closes.
    pub fn tick(&mut self, now_ms: u64) {
        let dt = self.last.map_or(0, |l| now_ms.saturating_sub(l));
        self.last = Some(now_ms);
        self.now = now_ms;
        if self.focused() {
            return;
        }
        let ids = self.visible_ids();
        let mut done = Vec::new();
        for s in self.shown.iter_mut().filter(|s| ids.contains(&s.id)) {
            if let Some(left) = &mut s.left {
                *left = left.saturating_sub(dt);
                if *left == 0 {
                    done.push(s.id);
                }
            }
        }
        for id in done {
            self.close(id);
        }
    }

    /// The stops in Tab order: each toast, its action, its close, newest first.
    pub fn stops(&self) -> Vec<ToastFocus> {
        let mut out = Vec::new();
        for (id, t) in self.visible() {
            out.push(ToastFocus::Toast(id));
            if t.action.is_some() {
                out.push(ToastFocus::Action(id));
            }
            out.push(ToastFocus::Close(id));
        }
        out
    }

    /// A key while focus is in the toasts.
    pub fn handle(&mut self, key: KeyPress) -> ToastEvent {
        let Some(at) = self.focus else {
            return ToastEvent::Ignored;
        };
        let stops = self.stops();
        let k = stops.iter().position(|&s| s == at).unwrap_or(0);
        match key.key {
            Key::Tab if key.shift => self.step(&stops, k, false),
            Key::Tab => self.step(&stops, k, true),
            Key::BackTab => self.step(&stops, k, false),
            Key::Escape => {
                let id = at.id();
                self.close(id);
                if self.shown.is_empty() {
                    self.focus = None;
                }
                ToastEvent::Closed(id)
            }
            Key::Enter | Key::Char(' ') => match at {
                ToastFocus::Action(id) => ToastEvent::Action(id),
                ToastFocus::Close(id) => {
                    self.close(id);
                    ToastEvent::Closed(id)
                }
                ToastFocus::Toast(_) => ToastEvent::Ignored,
            },
            _ => ToastEvent::Ignored,
        }
    }

    fn step(&mut self, stops: &[ToastFocus], k: usize, on: bool) -> ToastEvent {
        let next = if on {
            stops.get(k + 1)
        } else {
            k.checked_sub(1).and_then(|p| stops.get(p))
        };
        match next {
            Some(&s) => {
                self.focus = Some(s);
                ToastEvent::Moved
            }
            None => {
                self.focus = None;
                ToastEvent::Left
            }
        }
    }

    /// What the status line says while focus is in the toasts: the toast's whole title (and its
    /// description), or the close's name.
    pub fn tip(&self, words: &ToastWords) -> Option<String> {
        let at = self.focus?;
        let t = self.get(at.id())?;
        Some(match at {
            ToastFocus::Close(_) => words.close.clone(),
            ToastFocus::Action(_) => t.action.clone().unwrap_or_default(),
            ToastFocus::Toast(_) => match &t.description {
                Some(d) => format!("{}: {d}", t.title),
                None => t.title.clone(),
            },
        })
    }
}

/// Where one toast's pieces land.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToastPlace {
    pub id: u64,
    /// The whole box.
    pub area: Rect,
    pub title: Rect,
    pub action: Option<Rect>,
    pub close: Rect,
}

/// The toasts drawn over the page: give it the page's room, it stands in its bottom end corner.
#[derive(Debug, Clone)]
pub struct ToastStack<'a> {
    look: &'a Look,
    toaster: &'a Toaster,
    words: ToastWords,
    keyboard: bool,
}

impl<'a> ToastStack<'a> {
    pub fn new(look: &'a Look, toaster: &'a Toaster) -> ToastStack<'a> {
        ToastStack {
            look,
            toaster,
            words: ToastWords::default(),
            keyboard: true,
        }
    }

    pub fn words(mut self, words: ToastWords) -> Self {
        self.words = words;
        self
    }

    /// Whether focus came by the keyboard (the ring is drawn only then).
    pub fn keyboard(mut self, on: bool) -> Self {
        self.keyboard = on;
        self
    }

    /// The width of a toast in a room `width` columns wide: 46, or the room less 2.
    pub fn width(room: u16) -> u16 {
        46.min(room.saturating_sub(2))
    }

    fn button(&self, label: &str, focused: bool) -> Button<'a> {
        Button::new(self.look, label.to_string())
            .variant(ButtonVariant::Outline)
            .size(ButtonSize::Sm)
            .focused(focused)
    }

    /// The description's lines at `width` columns of words: at most 3, the last cut.
    fn lines(&self, toast: &Toast, width: u16) -> Vec<String> {
        let Some(d) = &toast.description else {
            return Vec::new();
        };
        let mut lines = text::wrap(d, width.max(1) as usize);
        if lines.len() > 3 {
            let rest = lines[2..].join(" ");
            lines.truncate(2);
            lines.push(text::truncate(&rest, width as usize, self.look.glyphs().ellipsis));
        }
        lines
    }

    /// The columns of words inside a toast `w` wide: the edge and the pad at each side, the mark.
    fn words_w(toast: &Toast, w: u16) -> u16 {
        let mark = if toast.kind.is_some() { 2 } else { 0 };
        w.saturating_sub(4 + mark)
    }

    /// The rows one toast takes at width `w`: the edges, the head and its description.
    pub fn height_of(&self, toast: &Toast, w: u16) -> u16 {
        2 + 1 + self.lines(toast, Self::words_w(toast, w)).len() as u16
    }

    /// Where each toast in view lands in the room `area`, newest at the bottom.
    pub fn places(&self, area: Rect) -> Vec<ToastPlace> {
        let w = Self::width(area.width);
        if w < 12 || area.height < 3 {
            return Vec::new();
        }
        let x = area.right().saturating_sub(1 + w);
        let mut bottom = area.bottom().saturating_sub(1);
        let mut out = Vec::new();
        for (id, toast) in self.toaster.visible() {
            let h = self.height_of(toast, w);
            if bottom < area.y + h {
                break;
            }
            let y = bottom - h;
            let r = Rect::new(x, y, w, h);
            let row = y + 1;
            let end = r.right().saturating_sub(2);
            let close = Rect::new(end.saturating_sub(3), row, 3, 1);
            let mut words_end = close.x.saturating_sub(1);
            let action = toast.action.as_ref().map(|a| {
                let bw = self.button(a, false).width();
                let ax = words_end.saturating_sub(bw);
                words_end = ax.saturating_sub(1);
                Rect::new(ax, row, bw, 1)
            });
            let tx = r.x + 2 + if toast.kind.is_some() { 2 } else { 0 };
            out.push(ToastPlace {
                id,
                area: r,
                title: Rect::new(tx, row, words_end.saturating_sub(tx), 1),
                action,
                close,
            });
            // A row between toasts.
            bottom = y.saturating_sub(1);
        }
        out
    }

    /// What a press at `at` lands on.
    pub fn hit(&self, area: Rect, at: Position) -> Option<ToastFocus> {
        self.places(area).into_iter().find_map(|p| {
            if p.close.contains(at) {
                Some(ToastFocus::Close(p.id))
            } else if p.action.is_some_and(|r| r.contains(at)) {
                Some(ToastFocus::Action(p.id))
            } else {
                p.area.contains(at).then_some(ToastFocus::Toast(p.id))
            }
        })
    }

    /// A press in the room `area`: on the action or the close it presses it, on a toast it lands
    /// in the toasts (holding its timers no more than a key does).
    pub fn pointer(&self, area: Rect, p: Pointer) -> ToastEvent {
        if p.kind != PointerKind::Press {
            return ToastEvent::Ignored;
        }
        match self.hit(area, p.at) {
            Some(ToastFocus::Action(id)) => ToastEvent::Action(id),
            Some(ToastFocus::Close(id)) => ToastEvent::Closed(id),
            _ => ToastEvent::Ignored,
        }
    }

    fn mark_ink(&self, kind: ToastType) -> Rgba {
        let look = self.look;
        look.paint(&format!("toast.{}.rest.container", kind.key()), "mark")
            .unwrap_or_else(|| look.color("foreground"))
    }
}

impl Widget for &ToastStack<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let focus = self.toaster.focus();
        for p in self.places(area) {
            let Some(toast) = self.toaster.get(p.id) else { continue };
            let paint = |key: &str, field: &str, or: &str| look.paint(key, field).unwrap_or_else(|| look.color(or));
            let ground = paint("toast.base.rest.toast", "ground", "popover");
            let ink = paint("toast.base.rest.toast", "ink", "popover-foreground");
            let mut edge = paint("toast.base.rest.toast", "edge", "border-strong");
            if self.keyboard && focus == Some(ToastFocus::Toast(p.id)) {
                edge = look
                    .ring("toast.base.focus.toast", "outline")
                    .unwrap_or_else(|| look.color("ring"));
            }
            frame(look, buf, p.area, "radius-surface", edge, ground, ink);
            if self.keyboard && focus == Some(ToastFocus::Toast(p.id)) && look.depth() == crate::look::Depth::None {
                buf.set_style(
                    Rect::new(p.area.x, p.area.y, p.area.width, 1),
                    Style::new().add_modifier(ratatui::style::Modifier::REVERSED),
                );
            }
            let row = p.title.y;
            let on = Style::new().bg(t(ground));
            if let Some(kind) = toast.kind {
                let mark = match kind {
                    ToastType::Success => glyphs.circle_check,
                    ToastType::Info => glyphs.info,
                    ToastType::Warning => glyphs.issue_warning,
                    ToastType::Error => glyphs.issue_critical,
                    ToastType::Loading => look.spinner_frame(self.toaster.now),
                };
                buf.set_string(p.area.x + 2, row, mark, on.fg(t(self.mark_ink(kind))));
            }
            let title = text::truncate(&toast.title, p.title.width as usize, glyphs.ellipsis);
            buf.set_string(
                p.title.x,
                row,
                title,
                TextRole::Head.style(look).fg(t(ink)).bg(t(ground)),
            );
            let quiet = paint("toast.base.rest.description", "ink", "muted-foreground");
            let words_w = ToastStack::words_w(toast, p.area.width);
            for (k, line) in self.lines(toast, words_w).iter().enumerate() {
                buf.set_string(
                    p.title.x,
                    row + 1 + k as u16,
                    line,
                    TextRole::Body.style(look).fg(t(quiet)).bg(t(ground)),
                );
            }
            if let (Some(r), Some(label)) = (p.action, &toast.action) {
                let focused = self.keyboard && focus == Some(ToastFocus::Action(p.id));
                self.button(label, focused).render(r, buf);
            }
            // The close: parts/button's ghost icon button in its paint's ink, the ring beside it.
            let close_ink = paint("toast.base.rest.close", "ink", "muted-foreground");
            buf.set_string(p.close.x + 1, row, glyphs.close, on.fg(t(close_ink)));
            if self.keyboard && focus == Some(ToastFocus::Close(p.id)) {
                let ring = Style::new().fg(t(look.color("ring"))).bg(t(ground));
                buf.set_string(p.close.x, row, glyphs.ring_start, ring);
                buf.set_string(p.close.x + 2, row, glyphs.ring_end, ring);
            }
        }
    }
}

//! Switch and SwitchField: an on/off control, and a setting's row with its label and a switch at
//! its end.
//!
//! sokkel-ui's `Switch` (its `ui/switch`) and `SwitchField`; sokkel-design has no part of its own
//! for either yet, only the lengths `spacing-switch-width` and `spacing-switch-height` (and their
//! `-sm`). The schema form draws a boolean with them: a bare switch in an inline row, a switch
//! field in the grid. This is sokkel-tui's reading (proposal c46):
//!
//! - **The track.** `spacing-switch-width` in columns (32 px, 4 columns; 24 px, 3 at `sm`), one
//!   row, on `primary` while on and `input` while off. The web's `input` at 80 percent in the dark
//!   scheme is a mix, which a cell cannot draw: the token is drawn whole.
//! - **The thumb.** `status-dot` in the thumb's ink on the track's ground, in the track's first
//!   column while off and its last while on: `background` in the light scheme,
//!   `primary-foreground` on and `foreground` off in the dark one. The web's thumb is half the
//!   track, but a thumb drawn as a ground of its own at the track's end loses its edge where it
//!   meets a ground of its own color (the light scheme's white thumb on the page): the dot keeps
//!   the whole track drawn and says where the thumb is.
//! - **Without color.** The dot at its place and a `rule` in the track's other cells, the track in
//!   reverse video while on.
//! - **Focus.** `focus-ring-start` and `focus-ring-end` in `ring` in the cells either side. Without
//!   color the ring's glyphs too, since reverse video is the thumb's.
//! - **Disabled.** The track on `muted` and the thumb on `faint`, its place still saying the state:
//!   neither token has a faded form, and a cell has no opacity. Where `muted` falls to the page's
//!   ground (sixteen colors) the track is drawn as without color, the dot and `rule`, in `faint`.
//! - **Keys.** Enter or Space turns it, as a button is pressed; a press of the pointer on it too.
//!
//! The switch field is a row: the label in the body role (`text.sm`), wrapping onto the rows under
//! it where it does not fit before the switch, a note after it a column on in `faint` (`default`
//! for a setting left at its default; under the label's last line where it does not fit after
//! it), and the switch at the row's end, centered down the rows as the web centers it. A press
//! anywhere on the rows turns it, as the web's label does. What it does (`explain`) is said in the
//! status line while it has focus, in place of the web's help mark and tooltip; a `reason` shuts
//! it and is said on the rows under the label, wrapping, in `muted-foreground`. Shut, the label
//! keeps its ink: the track alone says the switch cannot be turned. Given fewer rows than it
//! takes ([`SwitchField::rows`]), the last row drawn is cut with the ellipsis.

use crate::keys::{KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look};
use crate::text::{self, TextRole};
use crate::text_field::{Issue, Tone};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Widget;

/// A switch's size: the track's width, `spacing-switch-width` or its `-sm`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SwitchSize {
    Sm,
    #[default]
    Md,
}

/// An on/off control. Build it each frame with the app's value and draw it; ask it whether a key
/// or a press turned it ([`Switch::turns`], [`Switch::pointer`]).
#[derive(Debug, Clone)]
pub struct Switch<'a> {
    look: &'a Look,
    on: bool,
    label: String,
    size: SwitchSize,
    focused: bool,
    disabled: bool,
}

impl<'a> Switch<'a> {
    /// A switch named `label` (said in the status line; draw the words beside it yourself, or use
    /// a [`SwitchField`]).
    pub fn new(look: &'a Look, on: bool, label: impl Into<String>) -> Switch<'a> {
        Switch {
            look,
            on,
            label: label.into(),
            size: SwitchSize::Md,
            focused: false,
            disabled: false,
        }
    }

    pub fn size(mut self, size: SwitchSize) -> Self {
        self.size = size;
        self
    }

    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// The track's columns.
    pub fn width(&self) -> u16 {
        let sm = if self.size == SwitchSize::Sm { "-sm" } else { "" };
        crate::cells::cols(self.look.length(&format!("spacing-switch-width{sm}")))
    }

    /// Whether `key` turns it: Enter or Space, while it is not disabled. The value it turns to is
    /// `!is_on()`.
    pub fn turns(&self, key: KeyPress) -> bool {
        key.is_press() && !self.disabled
    }

    /// Whether a press at the pointer turns a switch drawn at `area`.
    pub fn pointer(&self, area: Rect, p: Pointer) -> bool {
        p.kind == PointerKind::Press && !self.disabled && self.area_in(area).contains(p.at)
    }

    /// The track's cells in `area`: at its start, one row.
    pub fn area_in(&self, area: Rect) -> Rect {
        Rect::new(area.x, area.y, self.width().min(area.width), area.height.min(1))
    }

    fn colors(&self) -> (Color, Color) {
        let look = self.look;
        if self.disabled {
            return (look.token("muted"), look.token("faint"));
        }
        let track = if self.on { "primary" } else { "input" };
        let thumb = match (look.scheme(), self.on) {
            (crate::tokens::Scheme::Light, _) => "background",
            (crate::tokens::Scheme::Dark, true) => "primary-foreground",
            (crate::tokens::Scheme::Dark, false) => "foreground",
        };
        (look.token(track), look.token(thumb))
    }
}

impl Widget for &Switch<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = self.area_in(area).intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let (track, thumb) = self.colors();
        // In sixteen colors `muted` is the terminal's own ground (`colorDepth.ansi16`), so the shut
        // track is drawn as the colorless track is, in the thumb's ink.
        let lost = self.disabled && look.depth() == Depth::Ansi16;
        let bare = look.depth() == Depth::None || lost;
        let at = if self.on { area.right() - 1 } else { area.x };
        let y = area.y;
        for x in area.left()..area.right() {
            let cell = &mut buf[(x, y)];
            if bare {
                cell.set_symbol(if x == at { glyphs.status_dot } else { glyphs.rule });
                cell.set_style(if lost { Style::reset().fg(thumb) } else { Style::reset() });
                if self.on && !lost {
                    cell.modifier.insert(Modifier::REVERSED);
                }
            } else if x == at {
                cell.set_symbol(glyphs.status_dot)
                    .set_style(Style::new().bg(track).fg(thumb));
            } else {
                cell.set_symbol(" ").set_style(Style::new().bg(track));
            }
        }
        if self.focused && !self.disabled {
            let ring = look.token("ring");
            if area.x > buf.area.x {
                buf[(area.x - 1, y)].set_symbol(glyphs.ring_start).set_fg(ring);
            }
            if area.right() < buf.area.right() {
                buf[(area.right(), y)].set_symbol(glyphs.ring_end).set_fg(ring);
            }
        }
    }
}

/// The words a switch field says, with sokkel-ui's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchWords {
    pub issue_critical: String,
    pub issue_warning: String,
}

impl Default for SwitchWords {
    fn default() -> SwitchWords {
        SwitchWords {
            issue_critical: "Error: ".into(),
            issue_warning: "Warning: ".into(),
        }
    }
}

/// An on/off setting's row: its label, a note, and the switch at the row's end.
#[derive(Debug, Clone)]
pub struct SwitchField<'a> {
    switch: Switch<'a>,
    explain: Option<String>,
    note: Option<String>,
    reason: Option<String>,
    issues: Vec<Issue>,
    words: SwitchWords,
}

impl<'a> SwitchField<'a> {
    pub fn new(look: &'a Look, on: bool, label: impl Into<String>) -> SwitchField<'a> {
        SwitchField {
            switch: Switch::new(look, on, label),
            explain: None,
            note: None,
            reason: None,
            issues: Vec::new(),
            words: SwitchWords::default(),
        }
    }

    /// What turning it on does: said in the status line while it has focus.
    pub fn explain(mut self, words: impl Into<String>) -> Self {
        self.explain = Some(words.into());
        self
    }

    /// A short word after the label in `faint`, such as `default`.
    pub fn note(mut self, words: impl Into<String>) -> Self {
        self.note = Some(words.into());
        self
    }

    /// Why it cannot be changed now: shut, the reason on a row under the label.
    pub fn reason(mut self, words: Option<impl Into<String>>) -> Self {
        self.reason = words.map(Into::into);
        self
    }

    /// Issues, said by a mark after the switch (a schema form's boolean).
    pub fn issues(mut self, issues: impl IntoIterator<Item = Issue>) -> Self {
        self.issues = issues.into_iter().collect();
        self
    }

    pub fn focused(mut self, on: bool) -> Self {
        self.switch = self.switch.focused(on);
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.switch = self.switch.disabled(on);
        self
    }

    pub fn words(mut self, words: SwitchWords) -> Self {
        self.words = words;
        self
    }

    pub fn is_on(&self) -> bool {
        self.switch.on
    }

    fn shut(&self) -> bool {
        self.switch.disabled || self.reason.is_some()
    }

    /// Its rows where nothing wraps: one, and one more for a reason. [`SwitchField::rows`] says
    /// them at a width.
    pub fn height(&self) -> u16 {
        1 + u16::from(self.reason.is_some())
    }

    /// Its rows at `width` columns: the label's lines (and the note's, where it does not fit after
    /// the label), then the reason's.
    pub fn rows(&self, width: u16) -> u16 {
        let (label, note, reason) = self.lines(width);
        (label.len() + usize::from(note.is_some_and(|(row, _)| row >= label.len())) + reason.len()).max(1) as u16
    }

    /// The columns the words take before the switch (and its mark), a column apart from it.
    fn room(&self, width: u16) -> u16 {
        let mark_w: u16 = if self.issues.is_empty() { 0 } else { 2 };
        width.saturating_sub(self.switch.width() + mark_w + 1)
    }

    /// The label's lines, the note's row and column, and the reason's lines, at `width`.
    #[allow(clippy::type_complexity)]
    fn lines(&self, width: u16) -> (Vec<String>, Option<(usize, u16)>, Vec<String>) {
        let room = self.room(width).max(1) as usize;
        let label = text::wrap(&self.switch.label, room);
        let label = if label.is_empty() { vec![String::new()] } else { label };
        let note = self.note.as_ref().map(|note| {
            let last = label.len() - 1;
            let used = text::width(&label[last]) + 1;
            if used + text::width(note) <= room {
                (last, used as u16)
            } else {
                (label.len(), 0)
            }
        });
        let reason = self.reason.as_ref().map(|r| text::wrap(r, room)).unwrap_or_default();
        (label, note, reason)
    }

    /// Whether `key` turns it.
    pub fn turns(&self, key: KeyPress) -> bool {
        key.is_press() && !self.shut()
    }

    /// Whether a press on its rows (drawn at `area`) turns it: the whole field is its label.
    pub fn pointer(&self, area: Rect, p: Pointer) -> bool {
        let rows = self.rows(area.width).min(area.height);
        p.kind == PointerKind::Press && !self.shut() && Rect { height: rows, ..area }.contains(p.at)
    }

    /// What the status line says while it has focus: its issues, else what it does, else its
    /// reason.
    pub fn tip(&self) -> Option<String> {
        if !self.issues.is_empty() {
            let said: Vec<String> = self
                .issues
                .iter()
                .map(|i| {
                    let lead = match i.tone {
                        Tone::Critical => &self.words.issue_critical,
                        Tone::Warning => &self.words.issue_warning,
                    };
                    format!("{lead}{}", i.text)
                })
                .collect();
            return Some(said.join(" "));
        }
        self.reason.clone().or_else(|| self.explain.clone())
    }
}

impl Widget for &SwitchField<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 8 || area.height == 0 {
            return;
        }
        let look = self.switch.look;
        let glyphs = look.glyphs();
        let (label, note, reason) = self.lines(area.width);
        let rows = self.rows(area.width).min(area.height);
        let sw = self.switch.width();
        let worst = self.issues.iter().map(|i| i.tone).max();
        let mark_w: u16 = if worst.is_some() { 2 } else { 0 };
        // The switch at the row's end, a column before the mark while one shows, centered down
        // the rows.
        let sy = area.y + (rows - 1) / 2;
        let sx = area.right().saturating_sub(sw + mark_w + 1);
        let switch = self.switch.clone().disabled(self.shut());
        switch.render(Rect::new(sx, sy, sw, 1), buf);
        if let Some(worst) = worst {
            let (g, ink) = match worst {
                Tone::Critical => (glyphs.issue_critical, "critical-ink"),
                Tone::Warning => (glyphs.issue_warning, "warning-ink"),
            };
            buf.set_string(
                area.right() - 2,
                sy,
                g,
                Style::new().fg(look.token(ink)).add_modifier(Modifier::BOLD),
            );
        }
        let room = self.room(area.width) as usize;
        // Each line in its style; the last row given cut with the ellipsis where more follow.
        let label_style = TextRole::Body.style(look).fg(look.token("foreground"));
        let note_style = TextRole::Help.style(look).fg(look.token("faint"));
        let reason_style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        let mut lines: Vec<(String, Style)> = label.into_iter().map(|l| (l, label_style)).collect();
        let note_row = note.map(|(row, x)| {
            if row >= lines.len() {
                lines.push((String::new(), label_style));
            }
            (row, x)
        });
        lines.extend(reason.into_iter().map(|l| (l, reason_style)));
        let more = lines.len() > rows as usize;
        for (k, (line, style)) in lines.iter().take(rows as usize).enumerate() {
            let y = area.y + k as u16;
            // A label or a reason going on past the last row: what is left of it cut short.
            let cut = more && k + 1 == rows as usize && lines[k + 1].1 == *style;
            let mut words = line.clone();
            if cut {
                let rest: Vec<&str> = lines[k..]
                    .iter()
                    .take_while(|(_, st)| st == style)
                    .map(|(l, _)| l.as_str())
                    .collect();
                words = text::truncate(&rest.join(" "), room, glyphs.ellipsis);
            }
            buf.set_stringn(area.x, y, &words, room, *style);
            if let (false, Some((row, x)), Some(n)) = (cut, note_row, &self.note)
                && row == k
            {
                buf.set_stringn(area.x + x, y, n, room.saturating_sub(x as usize), note_style);
            }
        }
    }
}

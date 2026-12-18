//! OneTimeCodeField, from sokkel-design `parts/one-time-code-field` (preview).
//!
//! A short code typed into its places, such as the one-time code a sign-in sends: the text field's
//! frame (label, hint, description, help and issues) holding a row of places, one character each,
//! read from one input. Digits only by default; a code pasted whole fills every place; the app's
//! refusal (`error`) edges every place and is said under them.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c68):
//!
//! - A place is a one-row control `density.control` square: 32 px is 4 columns, one of them the
//!   edge it shares with the next, so a place is its character centered in 3 columns and a group of
//!   n places is 4n + 1 columns: `edge-start`, each place's 3 columns with the box's `down` between
//!   places (the shared edge), `edge-end`; `[ 4 | 8 | 1 ]` in ASCII. The rounded outer corners are
//!   the one-row edge, which has no corners.
//! - Groups stand a column apart (8 px) with the separator, the `minus` icon in the field's ink, a
//!   column between it and each group; the row wraps between groups and separators where the field
//!   is narrower, as the web's row does, each group kept whole.
//! - The active place (where the next character goes, while the input has focus; the last one
//!   when every place is filled) draws its two edges in its paint's edge (`ring`, `critical` while
//!   invalid), over the edges it shares; its 3 px ring at half strength is a blend no cell draws.
//!   The caret is the terminal's own cursor in the empty active place. Without color the active
//!   place is in reverse video.
//! - The caret stays at the code's end: a character typed goes into the next place, Backspace takes
//!   the last one away. A terminal's one input has no caret to move between the places, as a phone
//!   does not offer one either. A character the places do not take (a letter in a digits code) is
//!   not typed; a paste is taken whole when every character in it is taken, its separators left
//!   out (any space, the hyphen, the dashes U+2010 to U+2015 and the minus sign, as sokkel-ui's
//!   `codeFromPaste`), filling the places from the caret, and refused otherwise.
//! - The issues below (`issuePlacement` below, the default) are lines under the places, each its
//!   tone's mark and a column before its words in the tone's ink, its detail and actions in
//!   `muted-foreground` under it; the help after them. With `mark`, the issue mark stands a column
//!   after the places' last row and is a stop after the input, as the text field's is.
//! - `reason` shuts the field and draws its words on the rows under the label in `muted-foreground`,
//!   as the switch field's reason is, and the field stays a stop that says them in the status line.
//!   `disabled` fades the places and takes the field out of the tab order.
//! - `autoFocus` is the app's: focus the field's stop as it is drawn.

use crate::button::Tip;
use crate::cells;
use crate::field_frame::{self, Frame};
use crate::keys::{Key, KeyPress};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use crate::text_field::{FieldWords, Issue, IssuePopover, RequiredMark, Tone};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;

/// What a place takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CodeCharacters {
    /// Digits alone.
    #[default]
    Digits,
    /// Letters and digits (ASCII).
    Alphanumeric,
}

impl CodeCharacters {
    pub fn takes(self, c: char) -> bool {
        match self {
            CodeCharacters::Digits => c.is_ascii_digit(),
            CodeCharacters::Alphanumeric => c.is_ascii_alphanumeric(),
        }
    }
}

/// Where the issues are said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CodeIssuePlacement {
    /// Lines under the places, in their ink.
    #[default]
    Below,
    /// Behind the issue mark after the places.
    Mark,
}

/// Where the field takes focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OneTimeCodeFocus {
    #[default]
    None,
    /// The code's one input.
    Input,
    /// The issue mark, with `mark` placement.
    Mark,
}

/// A pasted code without the separators it is written with ("123 456", "123-456"), so its
/// characters fill the places: any space, the hyphen, the dashes U+2010 to U+2015 and the minus
/// sign U+2212 are left out, as sokkel-ui's `codeFromPaste` leaves them out. A paste with any other
/// character the places do not take is still refused whole.
pub fn code_from_paste(pasted: &str) -> String {
    pasted.chars().filter(|&c| !is_code_separator(c)).collect()
}

/// A character a code is written with between its groups (ECMAScript's `\s` with the dashes).
fn is_code_separator(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}' || c == '-' || ('\u{2010}'..='\u{2015}').contains(&c) || c == '\u{2212}'
}

/// What a key or a paste did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OneTimeCodeEvent {
    /// Not the field's (Tab past its last stop, a key it does not take).
    Ignored,
    Moved,
    /// The code changed (`onValueChange`): a character typed, pasted or taken away.
    ValueChange(String),
    /// The code changed and fills every place (`onValueChange`, then `onComplete`).
    Complete(String),
    IssuesOpened,
    IssuesClosed,
}

/// The places split into the groups given (each a list of place indices); one group when the
/// groups do not add up to `length`, or none are given.
pub fn code_groups(length: usize, groups: &[usize]) -> Vec<Vec<usize>> {
    let sizes: Vec<usize> = if !groups.is_empty() && groups.iter().sum::<usize>() == length {
        groups.to_vec()
    } else {
        vec![length]
    };
    let mut next = 0;
    sizes
        .into_iter()
        .map(|n| {
            let g: Vec<usize> = (next..next + n).collect();
            next += n;
            g
        })
        .collect()
}

/// What lives between frames: the focus, the issue popover, and where the last frame drew.
#[derive(Debug, Clone, Default)]
pub struct OneTimeCodeState {
    pub focus: OneTimeCodeFocus,
    pub issue_open: bool,
    cursor_at: Option<Position>,
    places_at: Vec<Rect>,
    mark_at: Option<Rect>,
}

impl OneTimeCodeState {
    pub fn new() -> OneTimeCodeState {
        OneTimeCodeState::default()
    }

    pub fn focused(mut self, focus: OneTimeCodeFocus) -> OneTimeCodeState {
        self.focus = focus;
        self
    }

    /// Where the terminal's cursor stands: in the empty active place while the input has focus.
    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    /// Each place's cells as last drawn, by its index.
    pub fn places(&self) -> &[Rect] {
        &self.places_at
    }

    pub fn mark_area(&self) -> Option<Rect> {
        self.mark_at
    }
}

/// A one-time code field. Build it each frame with the app's code; draw it with its
/// [`OneTimeCodeState`].
#[derive(Debug, Clone)]
pub struct OneTimeCodeField<'a> {
    frame: Frame<'a>,
    value: String,
    length: usize,
    groups: Vec<usize>,
    characters: CodeCharacters,
    placement: CodeIssuePlacement,
    reason: Option<String>,
}

impl<'a> OneTimeCodeField<'a> {
    /// The field named `label`, holding the code typed so far.
    pub fn new(look: &'a Look, label: impl Into<String>, value: impl Into<String>) -> OneTimeCodeField<'a> {
        OneTimeCodeField {
            frame: Frame::new(look, label),
            value: value.into(),
            length: 6,
            groups: Vec::new(),
            characters: CodeCharacters::Digits,
            placement: CodeIssuePlacement::Below,
            reason: None,
        }
    }

    /// How many characters the code has (6 by default): one place each.
    pub fn length(mut self, length: usize) -> Self {
        self.length = length.max(1);
        self
    }

    /// How the places are grouped (`[3, 3]`); groups that do not add up are one group.
    pub fn groups(mut self, groups: impl IntoIterator<Item = usize>) -> Self {
        self.groups = groups.into_iter().collect();
        self
    }

    pub fn characters(mut self, characters: CodeCharacters) -> Self {
        self.characters = characters;
        self
    }

    pub fn hint(mut self, words: impl Into<String>) -> Self {
        self.frame.hint = Some(words.into());
        self
    }

    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.frame.description = Some(words.into());
        self
    }

    pub fn help(mut self, words: impl Into<String>) -> Self {
        self.frame.help = Some(words.into());
        self
    }

    pub fn required(mut self, mark: RequiredMark) -> Self {
        self.frame.required = Some(mark);
        self
    }

    /// Why the code is refused, as one critical issue.
    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        if let Some(e) = error {
            self.frame.issues.insert(0, Issue::critical(e));
        }
        self
    }

    pub fn issues(mut self, issues: impl IntoIterator<Item = Issue>) -> Self {
        self.frame.issues.extend(issues);
        self
    }

    pub fn issue_placement(mut self, placement: CodeIssuePlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Why the code cannot be typed now: shut, the reason under the label.
    pub fn reason(mut self, words: Option<impl Into<String>>) -> Self {
        self.reason = words.map(Into::into);
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.frame.disabled = on;
        self
    }

    pub fn field_words(mut self, words: FieldWords) -> Self {
        self.frame.words = words;
        self
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn label(&self) -> &str {
        &self.frame.label
    }

    fn shut(&self) -> bool {
        self.frame.disabled || self.reason.is_some()
    }

    fn worst(&self) -> Option<Tone> {
        Frame::worst_of(&self.frame.issues)
    }

    fn marked(&self) -> bool {
        self.placement == CodeIssuePlacement::Mark && !self.frame.issues.is_empty()
    }

    /// The stops Tab makes: the input (shut by a reason, still a stop that says it), then the mark
    /// while the issues are behind one. None while disabled.
    pub fn stops(&self) -> Vec<OneTimeCodeFocus> {
        if self.frame.disabled {
            return Vec::new();
        }
        let mut out = vec![OneTimeCodeFocus::Input];
        if self.marked() {
            out.push(OneTimeCodeFocus::Mark);
        }
        out
    }

    /// The place the next character goes into: the code's length, the last once it is full.
    pub fn active(&self) -> usize {
        self.value.chars().count().min(self.length - 1)
    }

    fn piece_widths(&self) -> Vec<u16> {
        let groups = code_groups(self.length, &self.groups);
        let mut out = Vec::new();
        for (k, g) in groups.iter().enumerate() {
            if k > 0 {
                out.push(1);
            }
            out.push(4 * g.len() as u16 + 1);
        }
        out
    }

    fn places_rows(&self, width: u16) -> u16 {
        let mut widths = self.piece_widths();
        if self.marked()
            && let Some(last) = widths.last_mut()
        {
            *last += 4;
        }
        cells::flow(widths, width.max(1), 1)
            .last()
            .map_or(1, |&(_, row)| row + 1)
    }

    fn reason_lines(&self, width: u16) -> Vec<String> {
        self.reason
            .as_ref()
            .map_or_else(Vec::new, |r| text::wrap(r, width.max(1) as usize))
    }

    /// The issues' lines under the places: whether a line starts an issue (its mark before it),
    /// the tone whose ink it takes (none for a detail or an action), and its words.
    fn below_lines(&self, width: u16) -> Vec<(bool, Option<Tone>, String)> {
        if self.placement != CodeIssuePlacement::Below {
            return Vec::new();
        }
        let w = width.saturating_sub(2).max(1) as usize;
        let mut out = Vec::new();
        for issue in &self.frame.issues {
            for (k, line) in text::wrap(&issue.text, w).into_iter().enumerate() {
                out.push((k == 0, Some(issue.tone), line));
            }
            for more in issue.detail.iter().chain(issue.actions.iter()) {
                for line in text::wrap(more, w) {
                    out.push((false, None, line));
                }
            }
        }
        out
    }

    /// The rows it takes at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        self.frame.head_rows(width)
            + self.reason_lines(width).len() as u16
            + self.places_rows(width)
            + self.below_lines(width).len() as u16
            + self.frame.foot_rows(width)
    }

    /// What the status line says while a stop has focus: the reason, or the issues.
    pub fn tip(&self, state: &OneTimeCodeState) -> Option<Tip> {
        if state.focus == OneTimeCodeFocus::None {
            return None;
        }
        if let Some(r) = &self.reason {
            return Some(Tip {
                words: r.clone(),
                shortcut: None,
            });
        }
        self.frame
            .said(&self.frame.issues)
            .map(|words| Tip { words, shortcut: None })
    }

    fn change(&self, next: String) -> OneTimeCodeEvent {
        if next == self.value {
            return OneTimeCodeEvent::Ignored;
        }
        if next.chars().count() == self.length {
            OneTimeCodeEvent::Complete(next)
        } else {
            OneTimeCodeEvent::ValueChange(next)
        }
    }

    /// Answer a key on the focused stop.
    pub fn handle(&self, state: &mut OneTimeCodeState, key: KeyPress) -> OneTimeCodeEvent {
        if self.frame.disabled || key.alt {
            return OneTimeCodeEvent::Ignored;
        }
        if state.issue_open && key.is(Key::Escape) {
            state.issue_open = false;
            return OneTimeCodeEvent::IssuesClosed;
        }
        let stops = self.stops();
        let at = stops.iter().position(|&s| s == state.focus);
        match key.key {
            Key::Tab if !key.ctrl => {
                return match at {
                    Some(k) if k + 1 < stops.len() => {
                        state.focus = stops[k + 1];
                        OneTimeCodeEvent::Moved
                    }
                    _ => OneTimeCodeEvent::Ignored,
                };
            }
            Key::BackTab => {
                return match at {
                    Some(k) if k > 0 => {
                        state.focus = stops[k - 1];
                        OneTimeCodeEvent::Moved
                    }
                    _ => OneTimeCodeEvent::Ignored,
                };
            }
            _ if key.ctrl => return OneTimeCodeEvent::Ignored,
            _ => {}
        }
        match state.focus {
            OneTimeCodeFocus::Input if !self.shut() => match key.key {
                Key::Char(c) if self.characters.takes(c) && self.value.chars().count() < self.length => {
                    let mut next = self.value.clone();
                    next.push(c);
                    self.change(next)
                }
                Key::Backspace if !self.value.is_empty() => {
                    let mut next = self.value.clone();
                    next.pop();
                    self.change(next)
                }
                _ => OneTimeCodeEvent::Ignored,
            },
            OneTimeCodeFocus::Mark if key.is_press() => {
                state.issue_open = !state.issue_open;
                if state.issue_open {
                    OneTimeCodeEvent::IssuesOpened
                } else {
                    OneTimeCodeEvent::IssuesClosed
                }
            }
            _ => OneTimeCodeEvent::Ignored,
        }
    }

    /// Text pasted into the input: taken whole when the places take every character in it
    /// (its separators left out: see [`code_from_paste`]), from the caret, as far as the places
    /// go; refused otherwise.
    pub fn paste(&self, state: &OneTimeCodeState, text: &str) -> OneTimeCodeEvent {
        if self.shut() || state.focus != OneTimeCodeFocus::Input {
            return OneTimeCodeEvent::Ignored;
        }
        let pasted: Vec<char> = code_from_paste(text).chars().collect();
        if pasted.is_empty() || !pasted.iter().all(|&c| self.characters.takes(c)) {
            return OneTimeCodeEvent::Ignored;
        }
        let room = self.length - self.value.chars().count();
        let mut next = self.value.clone();
        next.extend(pasted.into_iter().take(room));
        self.change(next)
    }

    /// The issue popover, while it is open: draw it after everything else.
    pub fn popover(&self, state: &OneTimeCodeState) -> Option<IssuePopover<'static, 'a>> {
        let anchor = state.mark_at?;
        (state.issue_open && self.marked())
            .then(|| IssuePopover::new(self.frame.look, self.frame.issues.clone(), anchor))
    }
}

impl StatefulWidget for &OneTimeCodeField<'_> {
    type State = OneTimeCodeState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut OneTimeCodeState) {
        let area = area.intersection(buf.area);
        state.cursor_at = None;
        state.places_at.clear();
        state.mark_at = None;
        if area.width < 6 || area.height == 0 {
            return;
        }
        let frame = &self.frame;
        let look = frame.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let disabled = self.shut();
        let mut y = frame.draw_head(buf, area);
        let quiet = frame.piece("help", "ink");
        for line in self.reason_lines(area.width) {
            if y >= area.bottom() {
                return;
            }
            buf.set_stringn(
                area.x,
                y,
                line,
                area.width as usize,
                TextRole::Help.style(look).fg(t(quiet)),
            );
            y += 1;
        }
        if y >= area.bottom() {
            return;
        }

        // The places' paints by state.
        let invalid = self.worst() == Some(Tone::Critical);
        let focus = state.focus == OneTimeCodeFocus::Input && !disabled;
        let paint = |st: &str, field: &str| -> Option<Rgba> {
            let key = format!("one-time-code-field.base.{st}.places");
            if disabled {
                look.faded(&key, field)
                    .or_else(|| look.faded("one-time-code-field.base.disabled.places", field))
                    .or_else(|| look.paint(&key, field))
            } else {
                look.paint(&key, field)
            }
        };
        let rest = if disabled {
            "disabled"
        } else if invalid {
            "invalid"
        } else {
            "rest"
        };
        let ground = paint(rest, "ground").unwrap_or_else(|| look.color("background"));
        let edge = paint(rest, "edge").unwrap_or_else(|| look.color("input"));
        let ink = paint(rest, "ink").unwrap_or_else(|| look.color("foreground"));
        let active_state = if invalid { "invalid+active" } else { "active" };
        let active_edge = paint(active_state, "edge").unwrap_or_else(|| look.color("ring"));
        let sep_ink = look
            .paint("one-time-code-field.base.rest.separator", "ink")
            .unwrap_or(ink);
        let base = Style::new().bg(t(ground));
        let char_style = TextRole::Body.style(look).patch(base).fg(t(ink));
        let active = focus.then(|| self.active());
        let bare = look.depth() == Depth::None;
        let shared = look.box_glyphs("radius-control").down;

        let groups = code_groups(self.length, &self.groups);
        let widths = self.piece_widths();
        let mut flow_widths = widths.clone();
        if self.marked()
            && let Some(last) = flow_widths.last_mut()
        {
            *last += 4;
        }
        let at = cells::flow(flow_widths, area.width, 1);
        let chars: Vec<char> = self.value.chars().collect();
        let mut last_end = (area.x, y);
        let mut rows = 0;
        for (k, &(cx, row)) in at.iter().enumerate() {
            rows = rows.max(row + 1);
            let py = y + row;
            if py >= area.bottom() {
                break;
            }
            let x0 = area.x + cx;
            if k % 2 == 1 {
                // A separator between groups.
                if x0 < area.right() {
                    buf[(x0, py)]
                        .set_symbol(glyphs.minus)
                        .set_style(Style::new().fg(t(sep_ink)));
                }
                continue;
            }
            let group = &groups[k / 2];
            let w = widths[k];
            last_end = (x0 + w, py);
            for (j, &place) in group.iter().enumerate() {
                let px = x0 + 4 * j as u16;
                if px + 4 > area.right() {
                    break;
                }
                let cell = Rect::new(px + 1, py, 3, 1);
                buf.set_style(cell, base);
                state.places_at.push(cell);
                let is_active = active == Some(place);
                let mut st = char_style;
                if is_active && bare {
                    st = st.add_modifier(Modifier::REVERSED);
                    buf.set_style(cell, Style::new().add_modifier(Modifier::REVERSED));
                }
                if let Some(c) = chars.get(place) {
                    buf[(px + 2, py)].set_symbol(&c.to_string()).set_style(st);
                } else if is_active {
                    state.cursor_at = Some(Position::new(px + 2, py));
                }
                // The edge before this place: the group's start, or the one it shares.
                let before = if j == 0 { glyphs.edge_start } else { shared };
                let lit = active == Some(place) || (j > 0 && active == Some(group[j - 1]));
                let ec = if lit { active_edge } else { edge };
                buf[(px, py)].set_symbol(before).set_style(base.fg(t(ec)));
            }
            // The group's end edge.
            let ex = x0 + w - 1;
            if ex < area.right() {
                let lit = active == group.last().copied();
                let ec = if lit { active_edge } else { edge };
                buf[(ex, py)].set_symbol(glyphs.edge_end).set_style(base.fg(t(ec)));
            }
        }
        if self.marked()
            && let Some(w) = self.worst()
        {
            let (x, py) = last_end;
            if x + 4 <= area.right() {
                let r = field_frame::draw_mark(
                    look,
                    buf,
                    Rect::new(x + 1, py, 3, 1),
                    w,
                    look.color("background"),
                    state.focus == OneTimeCodeFocus::Mark,
                );
                state.mark_at = Some(r);
            }
        }
        y += rows.max(1);

        // The issues below, then the help.
        for (first, tone, line) in self.below_lines(area.width) {
            if y >= area.bottom() {
                return;
            }
            match tone {
                Some(tone) => {
                    let (glyph, token) = match tone {
                        Tone::Critical => (glyphs.issue_critical, "critical-ink"),
                        Tone::Warning => (glyphs.issue_warning, "warning-ink"),
                    };
                    let ink = t(look.color(token));
                    if first {
                        buf.set_string(area.x, y, glyph, Style::new().fg(ink));
                    }
                    buf.set_stringn(
                        area.x + 2,
                        y,
                        line,
                        area.width.saturating_sub(2) as usize,
                        TextRole::Help.style(look).fg(ink),
                    );
                }
                None => {
                    buf.set_stringn(
                        area.x + 2,
                        y,
                        line,
                        area.width.saturating_sub(2) as usize,
                        TextRole::Help.style(look).fg(t(quiet)),
                    );
                }
            }
            y += 1;
        }
        frame.draw_foot(buf, area, y);
    }
}

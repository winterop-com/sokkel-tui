//! YesNoField, from sokkel-design `parts/yes-no-field`.
//!
//! A question answered yes or no that may be left unanswered: Yes and No side by side, neither
//! chosen until one is, and Clear beside them once answered, which takes the answer back. A
//! required question has no Clear; `yes_only` offers Yes alone. The label, help and issue mark are
//! the text field's: a form never changes height.
//!
//! In cells (the spec's `cells` note) the label and the choice are one row each. The choice is
//! `edge-start`, a pad column, the options a column apart, a pad column and `edge-end`, on the
//! choice's flat ground; the column before and after each option holds its focus ring. An option
//! is its word with a column each side; the answer on its chosen paint's flat ground and bold, in
//! reverse video without color. After the choice and a column: the unanswered words in
//! `muted-foreground`, or Clear, the button's ghost with its eraser (its icon left out in ASCII).
//! Each option and Clear is a stop of its own; the issue mark stands at the row's end.

use crate::button::{Button, ButtonSize, ButtonVariant, IconPlace};
use crate::field_frame::{self, Frame};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use crate::text_field::{FieldWords, Issue, RequiredMark, Tone};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// The words a yes-no field says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YesNoWords {
    pub yes: String,
    pub no: String,
    pub clear: String,
    pub unanswered: String,
}

impl Default for YesNoWords {
    fn default() -> YesNoWords {
        YesNoWords {
            yes: "Yes".into(),
            no: "No".into(),
            clear: "Clear".into(),
            unanswered: "Not answered".into(),
        }
    }
}

/// Which of the field's stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum YesNoFocus {
    #[default]
    None,
    Yes,
    No,
    Clear,
    /// The issue mark, the last stop while an issue shows.
    Mark,
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YesNoEvent {
    /// Not the field's; the app may answer it. Tab past the last stop is one.
    Ignored,
    /// Focus moved between the field's stops.
    Moved,
    /// The pointer came onto or left a stop.
    Hovered,
    /// The answer to keep (`onValueChange`): yes, no, or none once cleared.
    ValueChange(Option<bool>),
    IssuesOpened,
    IssuesClosed,
}

/// The focus, the pointer and where the stops landed: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct YesNoState {
    pub focus: YesNoFocus,
    pub hover: Option<YesNoFocus>,
    pub issue_open: bool,
    areas: Vec<(YesNoFocus, Rect)>,
}

impl YesNoState {
    pub fn new() -> YesNoState {
        YesNoState::default()
    }

    pub fn focused(mut self, focus: YesNoFocus) -> YesNoState {
        self.focus = focus;
        self
    }

    /// Where each stop was drawn last frame.
    pub fn areas(&self) -> &[(YesNoFocus, Rect)] {
        &self.areas
    }
}

/// A yes-no field. Build it each frame with the app's answer; draw it with its [`YesNoState`].
#[derive(Debug, Clone)]
pub struct YesNoField<'a> {
    frame: Frame<'a>,
    value: Option<bool>,
    yes_only: bool,
    words: YesNoWords,
}

impl<'a> YesNoField<'a> {
    /// `label` is the question; `value` the answer, none while unanswered.
    pub fn new(look: &'a Look, label: impl Into<String>, value: Option<bool>) -> YesNoField<'a> {
        YesNoField {
            frame: Frame::new(look, label),
            value,
            yes_only: false,
            words: YesNoWords::default(),
        }
    }

    /// Marks the label and takes Clear away.
    pub fn required(mut self, mark: RequiredMark) -> Self {
        self.frame.required = Some(mark);
        self
    }

    /// Yes alone, for a question whose No is never kept.
    pub fn yes_only(mut self, on: bool) -> Self {
        self.yes_only = on;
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

    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        if let Some(e) = error {
            self.frame.issues.push(Issue::critical(e));
        }
        self
    }

    pub fn issues(mut self, issues: impl IntoIterator<Item = Issue>) -> Self {
        self.frame.issues.extend(issues);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.frame.disabled = disabled;
        self
    }

    pub fn words(mut self, words: YesNoWords) -> Self {
        self.words = words;
        self
    }

    pub fn field_words(mut self, words: FieldWords) -> Self {
        self.frame.words = words;
        self
    }

    pub fn value(&self) -> Option<bool> {
        self.value
    }

    fn has_clear(&self) -> bool {
        self.value.is_some() && self.frame.required.is_none()
    }

    /// The stops Tab makes, in order: Yes, No, Clear when there is one, the mark with an issue.
    pub fn stops(&self) -> Vec<YesNoFocus> {
        if self.frame.disabled {
            return Vec::new();
        }
        let mut out = vec![YesNoFocus::Yes];
        if !self.yes_only {
            out.push(YesNoFocus::No);
        }
        if self.has_clear() {
            out.push(YesNoFocus::Clear);
        }
        if !self.frame.issues.is_empty() {
            out.push(YesNoFocus::Mark);
        }
        out
    }

    /// The rows it takes at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        self.frame.head_rows(width) + 1 + self.frame.foot_rows(width)
    }

    /// What the status line says while a stop has focus: the issues.
    pub fn tip(&self, state: &YesNoState) -> Option<String> {
        (state.focus != YesNoFocus::None)
            .then(|| self.frame.said(&self.frame.issues))
            .flatten()
    }

    /// Answer a key on the focused stop: Enter or Space answers or clears, Tab and Shift+Tab move
    /// between the stops (past the ends it is the app's).
    pub fn handle(&self, state: &mut YesNoState, key: KeyPress) -> YesNoEvent {
        if self.frame.disabled || key.alt || key.ctrl {
            return YesNoEvent::Ignored;
        }
        if state.issue_open && key.is(Key::Escape) {
            state.issue_open = false;
            return YesNoEvent::IssuesClosed;
        }
        let stops = self.stops();
        let at = stops.iter().position(|&s| s == state.focus);
        match key.key {
            Key::Tab => match at {
                Some(k) if k + 1 < stops.len() => {
                    state.focus = stops[k + 1];
                    YesNoEvent::Moved
                }
                _ => YesNoEvent::Ignored,
            },
            Key::BackTab => match at {
                Some(k) if k > 0 => {
                    state.focus = stops[k - 1];
                    YesNoEvent::Moved
                }
                _ => YesNoEvent::Ignored,
            },
            _ if key.is_press() => self.press(state, state.focus),
            _ => YesNoEvent::Ignored,
        }
    }

    fn press(&self, state: &mut YesNoState, on: YesNoFocus) -> YesNoEvent {
        match on {
            YesNoFocus::Yes => YesNoEvent::ValueChange(Some(true)),
            YesNoFocus::No if !self.yes_only => YesNoEvent::ValueChange(Some(false)),
            YesNoFocus::Clear if self.has_clear() => {
                // Clear goes once the answer is taken back: focus to the first option.
                if state.focus == YesNoFocus::Clear {
                    state.focus = YesNoFocus::Yes;
                }
                YesNoEvent::ValueChange(None)
            }
            YesNoFocus::Mark if !self.frame.issues.is_empty() => {
                state.issue_open = !state.issue_open;
                if state.issue_open {
                    YesNoEvent::IssuesOpened
                } else {
                    YesNoEvent::IssuesClosed
                }
            }
            _ => YesNoEvent::Ignored,
        }
    }

    /// A pointer event: a press on an option answers, on Clear takes the answer back; a move
    /// marks the stop under it.
    pub fn pointer(&self, state: &mut YesNoState, p: Pointer) -> YesNoEvent {
        if self.frame.disabled {
            return YesNoEvent::Ignored;
        }
        let under = state.areas.iter().find(|(_, r)| r.contains(p.at)).map(|&(s, _)| s);
        match p.kind {
            PointerKind::Move if under != state.hover => {
                state.hover = under;
                YesNoEvent::Hovered
            }
            PointerKind::Press => match under {
                Some(s) => {
                    let ev = self.press(state, s);
                    if s != YesNoFocus::Clear {
                        state.focus = s;
                    }
                    ev
                }
                None => YesNoEvent::Ignored,
            },
            _ => YesNoEvent::Ignored,
        }
    }

    fn options(&self) -> Vec<(YesNoFocus, &str, bool)> {
        let mut out = vec![(YesNoFocus::Yes, self.words.yes.as_str(), self.value == Some(true))];
        if !self.yes_only {
            out.push((YesNoFocus::No, self.words.no.as_str(), self.value == Some(false)));
        }
        out
    }

    /// The choice's columns: its edges, its pad columns, the options and the gaps between them.
    pub fn choice_width(&self) -> u16 {
        let opts = self.options();
        let words: usize = opts.iter().map(|(_, w, _)| text::width(w) + 2).sum();
        (words + opts.len() - 1 + 4) as u16
    }

    fn clear_button(&self, state: &YesNoState) -> Button<'a> {
        let look = self.frame.look;
        let b = Button::new(look, self.words.clear.clone())
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Sm)
            .with_icon(field_frame::icon(look, "eraser"), IconPlace::Start)
            .focused(state.focus == YesNoFocus::Clear)
            .hovered(state.hover == Some(YesNoFocus::Clear));
        if look.charset() == crate::glyphs::Charset::Ascii {
            b.words_only()
        } else {
            b
        }
    }
}

impl StatefulWidget for &YesNoField<'_> {
    type State = YesNoState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut YesNoState) {
        let area = area.intersection(buf.area);
        state.areas.clear();
        if area.width < 8 || area.height == 0 {
            return;
        }
        let frame = &self.frame;
        let look = frame.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let y = frame.draw_head(buf, area);
        if y >= area.bottom() {
            return;
        }
        let worst = Frame::worst_of(&frame.issues);
        let choice_state = if frame.disabled {
            "disabled"
        } else {
            match worst {
                Some(Tone::Critical) => "invalid",
                Some(Tone::Warning) => "warning",
                None => "rest",
            }
        };
        let key = format!("yes-no-field.base.{choice_state}.choice");
        let pick = |f: &str| {
            if frame.disabled {
                look.faded(&key, f).or_else(|| look.paint(&key, f))
            } else {
                look.paint(&key, f)
            }
        };
        let page = look.color("background");
        let ground = pick("ground").unwrap_or(page);
        let edge = pick("edge").unwrap_or(ground);
        let mark_room: u16 = if worst.is_some() { 3 } else { 0 };
        let cw = self.choice_width().min(area.width.saturating_sub(mark_room));
        let row = Rect::new(area.x, y, cw, 1);
        let base = Style::new().bg(t(ground));
        buf.set_style(row, base);
        buf[(row.x, y)]
            .set_symbol(glyphs.edge_start)
            .set_style(base.fg(t(edge)));
        buf[(row.right() - 1, y)]
            .set_symbol(glyphs.edge_end)
            .set_style(base.fg(t(edge)));

        let mut x = row.x + 2;
        let disabled_ink = look
            .faded("text-field.base.disabled.control", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        for (stop, word, chosen) in self.options() {
            let w = text::width(word) as u16 + 2;
            if x + w > row.right().saturating_sub(2) + 1 {
                break;
            }
            let hovered = state.hover == Some(stop) && !chosen && !frame.disabled;
            let st = if chosen {
                "chosen"
            } else if hovered {
                "hover"
            } else {
                "rest"
            };
            let okey = format!("yes-no-field.base.{st}.option");
            let og = if chosen || hovered {
                look.paint(&okey, "ground").unwrap_or(ground)
            } else {
                ground
            };
            let og = if frame.disabled { ground } else { og };
            let oi = if frame.disabled {
                disabled_ink
            } else {
                look.paint(&okey, "ink")
                    .unwrap_or_else(|| look.color("muted-foreground"))
            };
            let role = if chosen { TextRole::Label } else { TextRole::Body };
            let mut style = role.style(look).bg(t(og)).fg(t(oi));
            if chosen && bare {
                style = style.add_modifier(Modifier::REVERSED);
            }
            let cell = Rect::new(x, y, w, 1);
            buf.set_style(cell, style);
            buf.set_stringn(x + 1, y, word, (w - 2) as usize, style);
            if state.focus == stop && !frame.disabled {
                let ring = look
                    .ring("yes-no-field.base.keyFocus.option", "outline")
                    .unwrap_or_else(|| look.color("ring"));
                if bare {
                    for cx in cell.x..cell.right() {
                        buf[(cx, y)].modifier.toggle(Modifier::REVERSED);
                    }
                } else {
                    buf[(x - 1, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                    buf[(cell.right(), y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
                }
            }
            state.areas.push((stop, cell));
            x += w + 1;
        }

        // After the choice and a column: Clear once answered, else the unanswered words.
        let after = row.right() + 1;
        let end = area.right().saturating_sub(mark_room);
        if self.has_clear() {
            let b = self.clear_button(state).disabled(frame.disabled);
            let bw = b.width();
            if after + bw <= end {
                let r = Rect::new(after, y, bw, 1);
                b.render(r, buf);
                state.areas.push((YesNoFocus::Clear, r));
            }
        } else if self.value.is_none() && after < end {
            let ink = if frame.disabled {
                disabled_ink
            } else {
                look.paint("yes-no-field.base.rest.unanswered", "ink")
                    .unwrap_or_else(|| look.color("muted-foreground"))
            };
            let room = (end - after) as usize;
            let words = text::truncate(&self.words.unanswered, room, glyphs.ellipsis);
            buf.set_stringn(after, y, words, room, TextRole::Help.style(look).fg(t(ink)));
        }

        if let Some(worst) = worst {
            let line = Rect::new(area.x, y, area.width, 1);
            let r = field_frame::draw_mark(look, buf, line, worst, page, state.focus == YesNoFocus::Mark);
            state.areas.push((YesNoFocus::Mark, r));
        }
        frame.draw_foot(buf, area, y + 1);
    }
}

impl YesNoState {
    /// Where the issue mark was drawn, for its popover.
    pub fn mark_area(&self) -> Option<Rect> {
        self.areas.iter().find(|(s, _)| *s == YesNoFocus::Mark).map(|&(_, r)| r)
    }

    /// The stop at `at`, from the last frame.
    pub fn stop_at(&self, at: Position) -> Option<YesNoFocus> {
        self.areas.iter().find(|(_, r)| r.contains(at)).map(|&(s, _)| s)
    }
}

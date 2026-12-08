//! SeriesScopeDialog, from sokkel-design `parts/series-scope-dialog` (preview).
//!
//! The question a change to a repeating event asks before it is made: does it reach this event,
//! this and the following ones, or all of them. A small dialog ([`Dialog`] at `sm`) names the
//! event in its title, asks under it, lists the scopes offered as a choice list ([`ChoiceList`])
//! with the first chosen, and confirms with Save, or with Delete in the destructive variant for a
//! delete; Cancel makes no change.
//!
//! In cells (the spec's `cells` note, which says what sokkel-tui drew as proposal c21): the
//! dialog's own (c3): a box `sm` wide (46 columns), a box sized to its content below md too, as a confirm
//! dialog's (the anatomy's "a box sized to its content on a phone"). The question is the dialog's
//! line under the title; the choices are the choice list's rows on the popover's ground, one row
//! each (no descriptions), standing in the body.
//!
//! Keys (the spec's `keyboard`): the choices are one stop, Up and Down choosing the previous or
//! next scope (Left and Right too, as the choice list does); Escape closes it, making no change.
//! Tab and Shift+Tab move round the choices, Cancel and the verb. Enter on the choices confirms a
//! change, as Save does; in a delete it does nothing, and only a press on Delete deletes, so Enter
//! can never remove a whole series.

use crate::cells::Width;
use crate::choice_list::{ChoiceList, ChoiceOption};
use crate::dialog::{Confirm, Dialog, DialogEvent, DialogFocus, DialogWidth, DialogWords};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::Look;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// How far a change to a repeating event reaches (`scopes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SeriesScope {
    This,
    Following,
    All,
}

impl SeriesScope {
    /// Every scope, in the spec's order.
    pub const ALL: [SeriesScope; 3] = [SeriesScope::This, SeriesScope::Following, SeriesScope::All];

    fn key(self) -> &'static str {
        match self {
            SeriesScope::This => "this",
            SeriesScope::Following => "following",
            SeriesScope::All => "all",
        }
    }
}

/// What is being done to the event (`action`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SeriesAction {
    #[default]
    Change,
    Delete,
}

/// The dialog's words, with the spec's English defaults; `{event}` is written in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesScopeWords {
    pub title: String,
    pub title_delete: String,
    pub question: String,
    pub this: String,
    pub following: String,
    pub all: String,
    pub change: String,
    pub delete: String,
    /// The dialog's Cancel (parts/dialog's word).
    pub cancel: String,
}

impl Default for SeriesScopeWords {
    fn default() -> SeriesScopeWords {
        SeriesScopeWords {
            title: "Change {event}?".into(),
            title_delete: "Delete {event}?".into(),
            question: "It repeats. Which of its events?".into(),
            this: "This event".into(),
            following: "This and the following events".into(),
            all: "All events".into(),
            change: "Save".into(),
            delete: "Delete".into(),
            cancel: DialogWords::default().cancel,
        }
    }
}

/// Which of its stops has the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SeriesScopeFocus {
    #[default]
    Choices,
    Cancel,
    Confirm,
}

/// What lives between frames: the scope chosen and the stop with the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SeriesScopeState {
    /// The scope chosen; none until the reader chooses, the default scope standing for it.
    pub scope: Option<SeriesScope>,
    pub focus: SeriesScopeFocus,
    /// Focus was reached by the keyboard.
    pub keyboard: bool,
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesScopeEvent {
    Ignored,
    /// Focus moved, or another scope was chosen.
    Changed,
    /// The verb was pressed with this scope (`onSelect`): the app makes the change and closes it.
    Select(SeriesScope),
    /// Closed with no change (`onOpenChange(false)`).
    OpenChange(bool),
}

/// The series scope dialog. Build it each frame while open; draw it at [`SeriesScopeDialog::area`].
#[derive(Debug, Clone)]
pub struct SeriesScopeDialog<'a> {
    look: &'a Look,
    action: SeriesAction,
    event: String,
    scopes: Vec<SeriesScope>,
    default_scope: Option<SeriesScope>,
    window: Width,
    words: SeriesScopeWords,
}

impl<'a> SeriesScopeDialog<'a> {
    /// The dialog for a change to the event titled `event`.
    pub fn new(look: &'a Look, event: impl Into<String>) -> SeriesScopeDialog<'a> {
        SeriesScopeDialog {
            look,
            action: SeriesAction::Change,
            event: event.into(),
            scopes: SeriesScope::ALL.to_vec(),
            default_scope: None,
            window: Width::Wide,
            words: SeriesScopeWords::default(),
        }
    }

    /// A change or a delete (`action`).
    pub fn action(mut self, action: SeriesAction) -> Self {
        self.action = action;
        self
    }

    /// The scopes offered, in order (`scopes`); all three by default.
    pub fn scopes(mut self, scopes: impl IntoIterator<Item = SeriesScope>) -> Self {
        let v: Vec<SeriesScope> = scopes.into_iter().collect();
        if !v.is_empty() {
            self.scopes = v;
        }
        self
    }

    /// The scope chosen when it opens (`defaultScope`); the first offered by default.
    pub fn default_scope(mut self, scope: SeriesScope) -> Self {
        self.default_scope = Some(scope);
        self
    }

    /// The window's width: kept so the app can say it; the dialog is a box at every width.
    pub fn window(mut self, width: Width) -> Self {
        self.window = width;
        self
    }

    pub fn words(mut self, words: SeriesScopeWords) -> Self {
        self.words = words;
        self
    }

    /// The scope chosen in `state`: the reader's, else the default, else the first offered.
    pub fn chosen(&self, state: &SeriesScopeState) -> SeriesScope {
        state
            .scope
            .filter(|s| self.scopes.contains(s))
            .or(self.default_scope.filter(|s| self.scopes.contains(s)))
            .unwrap_or(self.scopes[0])
    }

    /// The title: the event named in the action's words.
    pub fn title(&self) -> String {
        let w = match self.action {
            SeriesAction::Change => &self.words.title,
            SeriesAction::Delete => &self.words.title_delete,
        };
        w.replace("{event}", &self.event)
    }

    fn scope_words(&self, s: SeriesScope) -> &str {
        match s {
            SeriesScope::This => &self.words.this,
            SeriesScope::Following => &self.words.following,
            SeriesScope::All => &self.words.all,
        }
    }

    fn dialog(&self, state: &SeriesScopeState) -> Dialog<'a> {
        let focus = match state.focus {
            SeriesScopeFocus::Choices => DialogFocus::None,
            SeriesScopeFocus::Cancel => DialogFocus::Cancel,
            SeriesScopeFocus::Confirm => DialogFocus::Confirm,
        };
        let confirm = match self.action {
            SeriesAction::Change => Confirm::new(self.words.change.clone()),
            SeriesAction::Delete => Confirm::new(self.words.delete.clone()).destructive(),
        };
        let words = DialogWords {
            cancel: self.words.cancel.clone(),
            ..DialogWords::default()
        };
        // A box sized to its content at every width, never a sheet.
        let _ = self.window;
        Dialog::new(self.look, self.title())
            .description(self.words.question.clone())
            .width(DialogWidth::Sm)
            .confirm(confirm)
            .words(words)
            .focus(if state.keyboard { focus } else { DialogFocus::None })
    }

    fn choices(&self, state: &SeriesScopeState) -> ChoiceList<'a> {
        let chosen = self.chosen(state);
        ChoiceList::new(
            self.look,
            self.scopes
                .iter()
                .map(|&s| ChoiceOption::new(s.key(), self.scope_words(s).to_string())),
        )
        .value(Some(chosen.key()))
        .focused(state.focus == SeriesScopeFocus::Choices && state.keyboard)
        .on("popover")
    }

    /// Where it stands in `window`.
    pub fn area(&self, window: Rect, state: &SeriesScopeState) -> Rect {
        self.dialog(state).area(window, self.scopes.len() as u16)
    }

    /// Where the choices stand in the dialog drawn at `area`.
    fn choices_area(&self, area: Rect, state: &SeriesScopeState) -> Rect {
        let body = self.dialog(state).layout(area).body;
        Rect {
            height: body.height.min(self.scopes.len() as u16),
            ..body
        }
    }

    /// Draw it at `area`.
    pub fn render(&self, area: Rect, buf: &mut Buffer, state: &SeriesScopeState) {
        (&self.dialog(state)).render(area, buf);
        let r = self.choices_area(area, state);
        (&self.choices(state)).render(r, buf);
    }

    /// What the status line says: the focused choice, or the dialog's own tip.
    pub fn tip(&self, state: &SeriesScopeState) -> Option<String> {
        match state.focus {
            SeriesScopeFocus::Choices => self.choices(state).tip(),
            _ => self.dialog(state).tip(),
        }
    }

    /// Answer a key while it is open.
    pub fn handle(&self, state: &mut SeriesScopeState, key: KeyPress) -> SeriesScopeEvent {
        if key.alt || key.ctrl {
            return SeriesScopeEvent::Ignored;
        }
        state.keyboard = true;
        match key.key {
            Key::Escape => return SeriesScopeEvent::OpenChange(false),
            Key::Tab | Key::BackTab => {
                let order = [
                    SeriesScopeFocus::Choices,
                    SeriesScopeFocus::Cancel,
                    SeriesScopeFocus::Confirm,
                ];
                let at = order.iter().position(|f| *f == state.focus).unwrap_or(0);
                state.focus = order[if key.key == Key::Tab {
                    (at + 1) % 3
                } else {
                    (at + 2) % 3
                }];
                return SeriesScopeEvent::Changed;
            }
            _ => {}
        }
        match state.focus {
            SeriesScopeFocus::Choices if key.is(Key::Enter) => match self.action {
                SeriesAction::Change => SeriesScopeEvent::Select(self.chosen(state)),
                SeriesAction::Delete => SeriesScopeEvent::Ignored,
            },
            SeriesScopeFocus::Choices => match self.choices(state).handle(key) {
                Some(k) => {
                    state.scope = self.scopes.get(k).copied();
                    SeriesScopeEvent::Changed
                }
                None => SeriesScopeEvent::Ignored,
            },
            _ => match self.dialog(state).handle(key) {
                DialogEvent::Confirm => SeriesScopeEvent::Select(self.chosen(state)),
                DialogEvent::Close => SeriesScopeEvent::OpenChange(false),
                _ => SeriesScopeEvent::Ignored,
            },
        }
    }

    /// A pointer event on the dialog drawn at `area`: a press on a choice chooses it, on a verb
    /// presses it, outside closes it.
    pub fn pointer(&self, state: &mut SeriesScopeState, area: Rect, p: Pointer) -> SeriesScopeEvent {
        if p.kind != PointerKind::Press {
            return SeriesScopeEvent::Ignored;
        }
        state.keyboard = false;
        let r = self.choices_area(area, state);
        if r.contains(p.at) {
            state.focus = SeriesScopeFocus::Choices;
            if let Some(k) = self.choices(state).choice_at(r, p.at) {
                state.scope = self.scopes.get(k).copied();
            }
            return SeriesScopeEvent::Changed;
        }
        match self.dialog(state).press(area, p.at) {
            DialogEvent::Confirm => SeriesScopeEvent::Select(self.chosen(state)),
            DialogEvent::Close => SeriesScopeEvent::OpenChange(false),
            _ => SeriesScopeEvent::Ignored,
        }
    }
}

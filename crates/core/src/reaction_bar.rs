//! ReactionBar and ReactionChips, from sokkel-design `parts/reaction-bar`.
//!
//! [`ReactionBar`] is a row of quick reactions with a more button at its end that opens the full
//! emoji picker ([`crate::EmojiPicker`]) in a popover over it; the ones the person already gave
//! are drawn pressed. [`ReactionChips`] are the reactions under a message: each emoji with how
//! many gave it, yours marked, a press adding or taking back yours, and an add button at the end
//! that opens the bar in a popover (ReactionPopover) or that the app answers.
//!
//! In cells (sokkel-tui's reading, proposal c16; the spec has no `cells` note yet):
//! - A reaction is four columns: a pad, the emoji measured (two columns for most), a pad; `md` and
//!   `sm` alike. The bar's 2 px between them is a column. More is four columns too, the smile with
//!   a plus in `muted-foreground`, a column after the last reaction and outside the row that
//!   scrolls: in a narrow room the reactions scroll sideways, the one with focus kept in view.
//! - Framed, the bar is a box on the popup's look (`popover` in `border-strong`, rounded by
//!   `radius-surface`), its 4 px pad a column across and no row; unframed it is the row alone.
//! - Pressed (given) is the pressed wash with its 60 percent ring as the edge glyphs in the pad
//!   cells; keyboard focus, drawn inside the circle on the web, is the ring glyphs in those same
//!   pad cells, over the pressed wash, so a reaction given and focused reads both. Without color,
//!   pressed is the bare brackets and focus reverse video.
//! - A chip is a row: a pad, its emoji, a column, the count (badge role, thousands set apart), a
//!   pad, on `muted`; mine on the primary wash in `primary-ink` with its edge in the pad cells.
//!   Chips stand a column apart (4 px) and wrap with no blank row between rows. The add button is
//!   three columns, the smile with a plus. Focus on a chip or the add button is the ring in the
//!   cells beside it (ring at half strength, no offset).
//! - In sixteen colors a wash whose index is its ink's (the pressed and mine primary washes) is
//!   left out, the edge and the ink carrying it.
//!
//! Keys (the spec's `keyboard`): Left and Right move along the bar, the more button included,
//! stopping at the ends; Enter or Space gives the reaction or opens the full list; Escape closes
//! the full list (its search cleared first) with focus back on more. On the chips, Left and Right
//! move, Enter or Space adds or takes back yours, or opens the bar from the add button. A focused
//! button's name is said in the status line ([`ReactionBar::tip`], [`ReactionChips::tip`]).

use crate::chat::{self, Face, Ring, legible};
use crate::emoji_picker::{EmojiPicker, PickerEvent, PickerState};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Block, Borders, Clear, StatefulWidget, Widget};

/// The columns a reaction and the more button take.
const BUTTON_COLS: u16 = 4;

/// One quick reaction: the emoji and its English name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reaction {
    pub emoji: String,
    pub name: String,
}

impl Reaction {
    pub fn new(emoji: impl Into<String>, name: impl Into<String>) -> Reaction {
        Reaction {
            emoji: emoji.into(),
            name: name.into(),
        }
    }
}

/// The quick reactions a bar offers by default (`QUICK_REACTIONS`): red heart, thumbs up, party
/// popper, clapping hands, face with tears of joy, face with open mouth, crying face, thinking face,
/// thumbs down.
pub fn quick_reactions() -> Vec<Reaction> {
    [
        ("\u{2764}\u{FE0F}", "red heart"),
        ("\u{1F44D}", "thumbs up"),
        ("\u{1F389}", "party popper"),
        ("\u{1F44F}", "clapping hands"),
        ("\u{1F602}", "face with tears of joy"),
        ("\u{1F62E}", "face with open mouth"),
        ("\u{1F622}", "crying face"),
        ("\u{1F914}", "thinking face"),
        ("\u{1F44E}", "thumbs down"),
    ]
    .into_iter()
    .map(|(e, n)| Reaction::new(e, n))
    .collect()
}

/// The bar's and the chips' words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReactionWords {
    pub label: String,
    pub more: String,
    pub react: String,
    /// A chip's name: `{label}` and `{count}` written in.
    pub count: String,
}

impl Default for ReactionWords {
    fn default() -> ReactionWords {
        ReactionWords {
            label: "Reactions".into(),
            more: "More reactions".into(),
            react: "Add a reaction".into(),
            count: "{label}, {count}".into(),
        }
    }
}

impl ReactionWords {
    /// A chip's name: `thumbs up, 1,200`.
    pub fn count(&self, label: &str, count: u64) -> String {
        self.count
            .replace("{label}", label)
            .replace("{count}", &chat::thousands(count))
    }
}

/// The bar's size (`size`): md or sm. A cell draws both alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReactionSize {
    Sm,
    #[default]
    Md,
}

/// What a key or the pointer did to a reaction bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReactionEvent {
    Ignored,
    Moved,
    /// A reaction given (`onReact`), from the row or the full list.
    React {
        emoji: String,
        name: String,
    },
    /// The full list opened over the more button.
    MoreOpened,
    /// The full list closed: focus back on more.
    MoreClosed,
}

/// A reaction bar's state, kept by the app between frames.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReactionState {
    /// The button with focus: a reaction by its index, the more button after them.
    pub focus: usize,
    /// The full list is open (`moreOpen`).
    pub more_open: bool,
    /// The full list's state.
    pub picker: PickerState,
    /// The button under the pointer.
    pub hover: Option<usize>,
    /// Focus was reached by the keyboard: the ring shows.
    pub keyboard: bool,
    /// The first reaction drawn, in a narrow room.
    offset: usize,
    buttons: Vec<(usize, Rect)>,
    area: Rect,
}

impl ReactionState {
    /// Where the bar was last drawn.
    pub fn area(&self) -> Rect {
        self.area
    }

    /// Where each button was last drawn: a reaction by its index, the more button after them.
    pub fn buttons(&self) -> &[(usize, Rect)] {
        &self.buttons
    }
}

/// A row of quick reactions, and the more button. Build it each frame; draw it with its
/// [`ReactionState`], and the full list over everything with [`ReactionBar::render_picker`].
#[derive(Debug, Clone)]
pub struct ReactionBar<'a> {
    look: &'a Look,
    reactions: Vec<Reaction>,
    selected: Vec<String>,
    picker: Option<EmojiPicker<'a>>,
    framed: bool,
    size: ReactionSize,
    focused: bool,
    words: ReactionWords,
}

impl<'a> ReactionBar<'a> {
    /// The same bar drawn in `look`: a part that wears a scheme draws what is inside it so.
    pub(crate) fn wearing<'b>(&self, look: &'b Look) -> ReactionBar<'b> {
        ReactionBar {
            look,
            reactions: self.reactions.clone(),
            selected: self.selected.clone(),
            picker: self.picker.as_ref().map(|p| p.wearing(look)),
            framed: self.framed,
            size: self.size,
            focused: self.focused,
            words: self.words.clone(),
        }
    }

    /// A bar of the quick reactions ([`quick_reactions`]).
    pub fn new(look: &'a Look) -> ReactionBar<'a> {
        ReactionBar {
            look,
            reactions: quick_reactions(),
            selected: Vec::new(),
            picker: None,
            framed: true,
            size: ReactionSize::Md,
            focused: false,
            words: ReactionWords::default(),
        }
    }

    /// The app's own quick reactions (`reactions`).
    pub fn reactions(mut self, reactions: impl IntoIterator<Item = Reaction>) -> Self {
        self.reactions = reactions.into_iter().collect();
        self
    }

    /// The emoji the person has already given, drawn pressed (`selected`).
    pub fn selected(mut self, selected: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.selected = selected.into_iter().map(Into::into).collect();
        self
    }

    /// The full list behind the more button (`more`, `picker`); without one, no more button.
    pub fn picker(mut self, picker: EmojiPicker<'a>) -> Self {
        self.picker = Some(picker);
        self
    }

    /// Drawn on the popup's look, to float over a video or a message (`framed`, on by default).
    pub fn framed(mut self, on: bool) -> Self {
        self.framed = on;
        self
    }

    pub fn size(mut self, size: ReactionSize) -> Self {
        self.size = size;
        self
    }

    /// Keyboard focus is in the bar.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn words(mut self, words: ReactionWords) -> Self {
        self.words = words;
        self
    }

    fn has_more(&self) -> bool {
        self.picker.is_some()
    }

    /// The buttons in all: the reactions, and more.
    fn count(&self) -> usize {
        self.reactions.len() + usize::from(self.has_more())
    }

    /// Its width, as wide as its buttons: each four columns a column apart, the frame and its pad.
    pub fn width(&self) -> u16 {
        let n = self.count() as u16;
        let row = (n * BUTTON_COLS + n.saturating_sub(1)).max(1);
        if self.framed { row + 4 } else { row }
    }

    /// Its height: the row, and the frame's two.
    pub fn height(&self) -> u16 {
        if self.framed { 3 } else { 1 }
    }

    fn is_given(&self, emoji: &str) -> bool {
        self.selected.iter().any(|s| s == emoji)
    }

    /// A button's name: a reaction's, or More reactions.
    pub fn name(&self, k: usize) -> Option<String> {
        if let Some(r) = self.reactions.get(k) {
            return Some(r.name.clone());
        }
        (k == self.reactions.len() && self.has_more()).then(|| self.words.more.clone())
    }

    /// What the status line says while a button has focus.
    pub fn tip(&self, state: &ReactionState) -> Option<String> {
        if state.more_open {
            return self.picker.as_ref().and_then(|p| p.tip(&state.picker));
        }
        if !self.focused {
            return None;
        }
        self.name(state.focus)
    }

    fn open_more(&self, state: &mut ReactionState) -> ReactionEvent {
        state.more_open = true;
        state.picker = PickerState::new("");
        state.picker.keyboard = state.keyboard;
        ReactionEvent::MoreOpened
    }

    fn close_more(&self, state: &mut ReactionState) -> ReactionEvent {
        state.more_open = false;
        state.focus = self.reactions.len();
        ReactionEvent::MoreClosed
    }

    fn press(&self, state: &mut ReactionState, k: usize) -> ReactionEvent {
        if let Some(r) = self.reactions.get(k) {
            return ReactionEvent::React {
                emoji: r.emoji.clone(),
                name: r.name.clone(),
            };
        }
        if k == self.reactions.len() && self.has_more() {
            return if state.more_open {
                self.close_more(state)
            } else {
                self.open_more(state)
            };
        }
        ReactionEvent::Ignored
    }

    /// Answer a key while focus is in the bar, or in its open full list.
    pub fn handle(&self, state: &mut ReactionState, key: KeyPress) -> ReactionEvent {
        if key.alt {
            return ReactionEvent::Ignored;
        }
        if state.more_open
            && let Some(p) = &self.picker
        {
            return match p.handle(&mut state.picker, key) {
                PickerEvent::Picked { emoji, name } => {
                    self.close_more(state);
                    ReactionEvent::React { emoji, name }
                }
                PickerEvent::Close => self.close_more(state),
                PickerEvent::Ignored => ReactionEvent::Ignored,
                _ => ReactionEvent::Moved,
            };
        }
        if key.ctrl {
            return ReactionEvent::Ignored;
        }
        state.keyboard = true;
        let n = self.count();
        if n == 0 {
            return ReactionEvent::Ignored;
        }
        state.focus = state.focus.min(n - 1);
        match key.key {
            Key::Left if state.focus > 0 => {
                state.focus -= 1;
                ReactionEvent::Moved
            }
            Key::Right if state.focus + 1 < n => {
                state.focus += 1;
                ReactionEvent::Moved
            }
            Key::Home if state.focus > 0 => {
                state.focus = 0;
                ReactionEvent::Moved
            }
            Key::End if state.focus + 1 < n => {
                state.focus = n - 1;
                ReactionEvent::Moved
            }
            Key::Enter | Key::Char(' ') => self.press(state, state.focus),
            _ => ReactionEvent::Ignored,
        }
    }

    /// Where the full list opens for the more button: over it, lined up at its end.
    pub fn picker_area(&self, window: Rect, state: &ReactionState) -> Option<Rect> {
        let more = state
            .buttons
            .iter()
            .find(|(k, _)| *k == self.reactions.len())
            .map(|(_, r)| *r)?;
        let mut r = EmojiPicker::place(window, more);
        r.x = more
            .right()
            .saturating_sub(r.width)
            .max(window.x + 1.min(window.width))
            .min(window.right().saturating_sub(r.width));
        Some(r)
    }

    /// A pointer event, where the bar and its full list were last drawn.
    pub fn pointer(&self, state: &mut ReactionState, window: Rect, p: Pointer) -> ReactionEvent {
        if state.more_open
            && let Some(picker) = &self.picker
        {
            let inside = self.picker_area(window, state).is_some_and(|r| r.contains(p.at));
            if inside {
                return match picker.pointer(&mut state.picker, p) {
                    PickerEvent::Picked { emoji, name } => {
                        self.close_more(state);
                        ReactionEvent::React { emoji, name }
                    }
                    PickerEvent::Ignored => ReactionEvent::Ignored,
                    _ => ReactionEvent::Moved,
                };
            }
            // A press outside the list closes it, a press on more too.
            if p.kind == PointerKind::Press {
                return self.close_more(state);
            }
        }
        let hit = state.buttons.iter().find(|(_, r)| r.contains(p.at)).map(|(k, _)| *k);
        match p.kind {
            PointerKind::Move => {
                if state.hover == hit {
                    return ReactionEvent::Ignored;
                }
                state.hover = hit;
                ReactionEvent::Moved
            }
            PointerKind::Press => match hit {
                Some(k) => {
                    state.focus = k;
                    state.keyboard = false;
                    self.press(state, k)
                }
                None => ReactionEvent::Ignored,
            },
            _ => ReactionEvent::Ignored,
        }
    }

    /// Draw the open full list over everything, last.
    pub fn render_picker(&self, window: Rect, buf: &mut Buffer, state: &mut ReactionState) {
        if !state.more_open {
            return;
        }
        if let (Some(p), Some(r)) = (&self.picker, self.picker_area(window, state)) {
            p.render(r, buf, &mut state.picker);
        }
    }

    /// The paints of button `k`.
    fn face(&self, state: &ReactionState, k: usize) -> (Face, Option<Ring>) {
        let look = self.look;
        let ink = look
            .paint("reaction-bar.base.rest.bar", "ink")
            .unwrap_or_else(|| look.color("popover-foreground"));
        let focused = self.focused && state.keyboard && state.focus == k && !state.more_open;
        let hovered = state.hover == Some(k);
        let ring = focused.then(|| {
            let piece = if k < self.reactions.len() { "reaction" } else { "more" };
            Ring::Inside(
                look.ring(&format!("reaction-bar.base.focus.{piece}"), "outline")
                    .unwrap_or_else(|| look.color("ring")),
            )
        });
        if let Some(r) = self.reactions.get(k) {
            if self.is_given(&r.emoji) {
                let key = "reaction-bar.base.pressed.reaction";
                let face = Face {
                    ground: look.paint(key, "ground"),
                    ink,
                    edge: look.ring(key, "ring"),
                };
                return (face, ring);
            }
            let ground = hovered
                .then(|| look.paint("reaction-bar.base.hover.reaction", "ground"))
                .flatten();
            return (
                Face {
                    ground,
                    ink,
                    edge: None,
                },
                ring,
            );
        }
        let state_key = if state.more_open {
            "open"
        } else if hovered {
            "hover"
        } else {
            "rest"
        };
        let key = format!("reaction-bar.base.{state_key}.more");
        let face = Face {
            ground: (state_key != "rest").then(|| look.paint(&key, "ground")).flatten(),
            ink: look
                .paint(&key, "ink")
                .unwrap_or_else(|| look.color("muted-foreground")),
            edge: None,
        };
        (face, ring)
    }
}

impl StatefulWidget for &ReactionBar<'_> {
    type State = ReactionState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut ReactionState) {
        let area = area.intersection(buf.area);
        state.buttons.clear();
        let w = self.width().min(area.width);
        let area = Rect::new(area.x, area.y, w, self.height().min(area.height));
        state.area = area;
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let row = if self.framed {
            if area.width < 6 || area.height < 3 {
                return;
            }
            let ground = look
                .paint("reaction-bar.base.rest.bar", "ground")
                .unwrap_or_else(|| look.color("popover"));
            let edge = look
                .paint("reaction-bar.base.rest.bar", "edge")
                .unwrap_or_else(|| look.color("border-strong"));
            Clear.render(area, buf);
            let block = Block::new()
                .borders(Borders::ALL)
                .border_set(look.border_set("radius-surface"))
                .border_style(Style::new().fg(t(edge)).bg(t(look.color("background"))));
            let inner = block.inner(area);
            block.render(area, buf);
            buf.set_style(inner, Style::new().bg(t(ground)));
            Rect::new(inner.x + 1, inner.y, inner.width.saturating_sub(2), 1)
        } else {
            Rect::new(area.x, area.y, area.width, area.height.min(1))
        };
        if row.width < BUTTON_COLS || row.height == 0 {
            return;
        }
        let n = self.reactions.len();
        let more_w = if self.has_more() { BUTTON_COLS + 1 } else { 0 };
        // The reactions that fit before more, scrolled to keep the focused one in view.
        let fit = ((row.width.saturating_sub(more_w) + 1) / (BUTTON_COLS + 1)) as usize;
        if state.focus < n {
            if state.focus < state.offset {
                state.offset = state.focus;
            } else if fit > 0 && state.focus >= state.offset + fit {
                state.offset = state.focus + 1 - fit;
            }
        }
        state.offset = state.offset.min(n.saturating_sub(fit));
        let mut x = row.x;
        for k in state.offset..n.min(state.offset + fit) {
            let (face, ring) = self.face(state, k);
            chat::control(
                look,
                buf,
                x,
                row.y,
                BUTTON_COLS,
                &self.reactions[k].emoji,
                Style::new(),
                face,
                ring,
            );
            state.buttons.push((k, Rect::new(x, row.y, BUTTON_COLS, 1)));
            x += BUTTON_COLS + 1;
        }
        if self.has_more() {
            let mx = row.right().saturating_sub(BUTTON_COLS).max(row.x);
            let mx = if fit >= n { x.min(mx) } else { mx };
            let (face, ring) = self.face(state, n);
            chat::control(
                look,
                buf,
                mx,
                row.y,
                BUTTON_COLS,
                look.glyphs().react,
                Style::new(),
                face,
                ring,
            );
            state.buttons.push((n, Rect::new(mx, row.y, BUTTON_COLS, 1)));
        }
    }
}

/// One reaction given to a message: its id, its emoji, its label, how many gave it, and whether
/// one of them is the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReactionChip {
    pub id: String,
    pub icon: String,
    pub label: String,
    pub count: u64,
    pub mine: bool,
}

impl ReactionChip {
    pub fn new(id: impl Into<String>, icon: impl Into<String>, label: impl Into<String>, count: u64) -> ReactionChip {
        ReactionChip {
            id: id.into(),
            icon: icon.into(),
            label: label.into(),
            count,
            mine: false,
        }
    }

    pub fn mine(mut self, mine: bool) -> Self {
        self.mine = mine;
        self
    }

    /// The columns it takes: a pad, the emoji, a column, the count, a pad.
    fn width(&self) -> u16 {
        (text::width(&self.icon) + text::width(&chat::thousands(self.count)) + 3) as u16
    }
}

/// What a key or the pointer did to the chips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChipsEvent {
    Ignored,
    Moved,
    /// A chip pressed, by its id (`onReact`): the person's reaction added or taken back.
    Toggle(String),
    /// The add button pressed with no bar to open (`onAddReaction`): the app answers it.
    Add,
    /// The bar opened over the add button, or closed (focus back on add).
    BarOpened,
    BarClosed,
    /// A reaction given from the bar (`onReaction`).
    React {
        emoji: String,
        name: String,
    },
}

/// The chips' state, kept by the app between frames.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChipsState {
    /// The stop with focus: a chip by its index, the add button after them.
    pub focus: usize,
    pub hover: Option<usize>,
    pub keyboard: bool,
    /// The bar is open over the add button (ReactionPopover).
    pub bar_open: bool,
    pub bar: ReactionState,
    stops: Vec<(usize, Rect)>,
}

impl ChipsState {
    /// Where each chip and the add button were last drawn.
    pub fn stops(&self) -> &[(usize, Rect)] {
        &self.stops
    }
}

/// The reactions under a message. Build it each frame; draw it with its [`ChipsState`], and the
/// open bar over everything with [`ReactionChips::render_bar`].
#[derive(Debug, Clone)]
pub struct ReactionChips<'a> {
    look: &'a Look,
    chips: Vec<ReactionChip>,
    add: bool,
    bar: Option<ReactionBar<'a>>,
    focused: bool,
    words: ReactionWords,
}

impl<'a> ReactionChips<'a> {
    pub fn new(look: &'a Look, chips: impl IntoIterator<Item = ReactionChip>) -> ReactionChips<'a> {
        ReactionChips {
            look,
            chips: chips.into_iter().collect(),
            add: false,
            bar: None,
            focused: false,
            words: ReactionWords::default(),
        }
    }

    /// Offers the add button, which the app answers (`onAddReaction`).
    pub fn add_button(mut self, on: bool) -> Self {
        self.add = on;
        self
    }

    /// Offers the add button, which opens this bar in a popover over it (`onReaction`): unframed,
    /// the person's own reactions pressed in it.
    pub fn bar(mut self, bar: ReactionBar<'a>) -> Self {
        let mine: Vec<String> = self.chips.iter().filter(|c| c.mine).map(|c| c.icon.clone()).collect();
        self.bar = Some(bar.framed(false).selected(mine).focused(true));
        self.add = true;
        self
    }

    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn words(mut self, words: ReactionWords) -> Self {
        self.words = words;
        self
    }

    fn stops(&self) -> usize {
        self.chips.len() + usize::from(self.add)
    }

    /// Where the chips and the add button stand at `width` columns: each its row and column.
    fn place(&self, width: u16) -> Vec<(u16, u16, u16)> {
        let mut out = Vec::new();
        let (mut row, mut x) = (0u16, 0u16);
        let widths = self.chips.iter().map(ReactionChip::width).chain(self.add.then_some(3));
        for w in widths {
            // A column before each, outside the first, for the gap and the focus ring.
            if x > 0 && x + 1 + w > width {
                row += 1;
                x = 0;
            }
            let at = if x == 0 { 1 } else { x + 1 };
            out.push((row, at, w));
            x = at + w;
        }
        out
    }

    /// The rows it takes at `width` columns: none with no chips and no add button.
    pub fn height(&self, width: u16) -> u16 {
        self.place(width).last().map_or(0, |&(r, _, _)| r + 1)
    }

    /// A chip's name: `thumbs up, 3`; the add button's words.
    pub fn name(&self, k: usize) -> Option<String> {
        if let Some(c) = self.chips.get(k) {
            return Some(self.words.count(&c.label, c.count));
        }
        (k == self.chips.len() && self.add).then(|| self.words.react.clone())
    }

    pub fn tip(&self, state: &ChipsState) -> Option<String> {
        if state.bar_open {
            return self.bar.as_ref().and_then(|b| b.tip(&state.bar));
        }
        self.focused.then(|| self.name(state.focus)).flatten()
    }

    fn press(&self, state: &mut ChipsState, k: usize) -> ChipsEvent {
        if let Some(c) = self.chips.get(k) {
            return ChipsEvent::Toggle(c.id.clone());
        }
        if k == self.chips.len() && self.add {
            if self.bar.is_none() {
                return ChipsEvent::Add;
            }
            if state.bar_open {
                state.bar_open = false;
                return ChipsEvent::BarClosed;
            }
            state.bar_open = true;
            state.bar = ReactionState {
                keyboard: state.keyboard,
                ..ReactionState::default()
            };
            return ChipsEvent::BarOpened;
        }
        ChipsEvent::Ignored
    }

    fn close_bar(&self, state: &mut ChipsState) -> ChipsEvent {
        state.bar_open = false;
        state.focus = self.chips.len();
        ChipsEvent::BarClosed
    }

    fn bar_event(&self, state: &mut ChipsState, ev: ReactionEvent) -> ChipsEvent {
        match ev {
            ReactionEvent::React { emoji, name } => {
                self.close_bar(state);
                ChipsEvent::React { emoji, name }
            }
            ReactionEvent::Ignored => ChipsEvent::Ignored,
            _ => ChipsEvent::Moved,
        }
    }

    /// Answer a key while focus is on the chips, or in the open bar.
    pub fn handle(&self, state: &mut ChipsState, key: KeyPress) -> ChipsEvent {
        if key.alt {
            return ChipsEvent::Ignored;
        }
        if state.bar_open
            && let Some(bar) = &self.bar
        {
            if key.is(Key::Escape) && !state.bar.more_open {
                return self.close_bar(state);
            }
            let ev = bar.handle(&mut state.bar, key);
            return self.bar_event(state, ev);
        }
        if key.ctrl {
            return ChipsEvent::Ignored;
        }
        state.keyboard = true;
        let n = self.stops();
        if n == 0 {
            return ChipsEvent::Ignored;
        }
        state.focus = state.focus.min(n - 1);
        match key.key {
            Key::Left if state.focus > 0 => {
                state.focus -= 1;
                ChipsEvent::Moved
            }
            Key::Right if state.focus + 1 < n => {
                state.focus += 1;
                ChipsEvent::Moved
            }
            Key::Enter | Key::Char(' ') => self.press(state, state.focus),
            _ => ChipsEvent::Ignored,
        }
    }

    /// Where the open bar stands: a popover over the add button, lined up at its start.
    pub fn bar_area(&self, window: Rect, state: &ChipsState) -> Option<Rect> {
        let bar = self.bar.as_ref()?;
        let add = state.stops.iter().find(|(k, _)| *k == self.chips.len())?.1;
        let w = (bar.width() + 4).min(window.width);
        let h = 3u16.min(window.height);
        let x = add.x.min(window.right().saturating_sub(w)).max(window.x);
        let y = if add.y >= window.y + h {
            add.y - h
        } else {
            add.bottom().min(window.bottom().saturating_sub(h))
        };
        Some(Rect::new(x, y, w, h))
    }

    /// A pointer event, where the chips and the open bar were last drawn.
    pub fn pointer(&self, state: &mut ChipsState, window: Rect, p: Pointer) -> ChipsEvent {
        if state.bar_open
            && let Some(bar) = &self.bar
        {
            let area = self.bar_area(window, state);
            let in_picker =
                state.bar.more_open && bar.picker_area(window, &state.bar).is_some_and(|r| r.contains(p.at));
            if area.is_some_and(|r| r.contains(p.at)) || in_picker {
                let ev = bar.pointer(&mut state.bar, window, p);
                return self.bar_event(state, ev);
            }
            if p.kind == PointerKind::Press {
                return self.close_bar(state);
            }
            return ChipsEvent::Ignored;
        }
        let hit = state.stops.iter().find(|(_, r)| r.contains(p.at)).map(|(k, _)| *k);
        match p.kind {
            PointerKind::Move => {
                if state.hover == hit {
                    return ChipsEvent::Ignored;
                }
                state.hover = hit;
                ChipsEvent::Moved
            }
            PointerKind::Press => match hit {
                Some(k) => {
                    state.focus = k;
                    state.keyboard = false;
                    self.press(state, k)
                }
                None => ChipsEvent::Ignored,
            },
            _ => ChipsEvent::Ignored,
        }
    }

    /// Draw the open bar over everything, last: in a box on the popup's look, its full list over it.
    pub fn render_bar(&self, window: Rect, buf: &mut Buffer, state: &mut ChipsState) {
        if !state.bar_open {
            return;
        }
        let (Some(bar), Some(area)) = (&self.bar, self.bar_area(window, state)) else {
            return;
        };
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let area = area.intersection(buf.area);
        if area.width < 6 || area.height < 3 {
            return;
        }
        Clear.render(area, buf);
        let ground = look
            .paint("reaction-bar.base.rest.bar", "ground")
            .unwrap_or_else(|| look.color("popover"));
        let edge = look
            .paint("reaction-bar.base.rest.bar", "edge")
            .unwrap_or_else(|| look.color("border-strong"));
        let block = Block::new()
            .borders(Borders::ALL)
            .border_set(look.border_set("radius-surface"))
            .border_style(Style::new().fg(t(edge)).bg(t(look.color("background"))));
        let inner = block.inner(area);
        block.render(area, buf);
        buf.set_style(inner, Style::new().bg(t(ground)));
        let row = Rect::new(inner.x + 1, inner.y, inner.width.saturating_sub(2), 1);
        bar.render(row, buf, &mut state.bar);
        bar.render_picker(window, buf, &mut state.bar);
    }
}

impl StatefulWidget for &ReactionChips<'_> {
    type State = ChipsState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut ChipsState) {
        let area = area.intersection(buf.area);
        state.stops.clear();
        if area.width < 4 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        for (k, &(row, at, w)) in self.place(area.width).iter().enumerate() {
            if row >= area.height {
                break;
            }
            let (x, y) = (area.x + at, area.y + row);
            let is_add = k == self.chips.len();
            let focused = self.focused && state.keyboard && state.focus == k && !state.bar_open;
            let hovered = state.hover == Some(k);
            let piece = if is_add { "add" } else { "chip" };
            let mine = self.chips.get(k).is_some_and(|c| c.mine);
            let st_key = if mine {
                "mine"
            } else if is_add && state.bar_open {
                "open"
            } else if hovered {
                "hover"
            } else {
                "rest"
            };
            let key = format!("reaction-bar.base.{st_key}.{piece}");
            let ground = look.paint(&key, "ground");
            let ink = look
                .paint(&key, "ink")
                .unwrap_or_else(|| look.color("muted-foreground"));
            let edge = look.shows(&key, "edge").then(|| look.paint(&key, "edge")).flatten();
            let ring = focused.then(|| {
                Ring::Outside(
                    look.ring(&format!("reaction-bar.base.focus.{piece}"), "ring")
                        .unwrap_or_else(|| look.color("ring")),
                )
            });
            let face = Face { ground, ink, edge };
            if let Some(c) = self.chips.get(k) {
                chat::control(look, buf, x, y, w, "", Style::new(), face, ring);
                let st = legible(look, ground, ink);
                let iw = chat::put(buf, x + 1, y, &c.icon, w.saturating_sub(2), st);
                let count = chat::thousands(c.count);
                chat::put(
                    buf,
                    x + 2 + iw,
                    y,
                    &count,
                    w.saturating_sub(3 + iw),
                    TextRole::Badge.style(look).patch(st),
                );
            } else {
                chat::control(look, buf, x, y, w, glyphs.react, Style::new(), face, ring);
            }
            state.stops.push((k, Rect::new(x, y, w, 1)));
        }
    }
}

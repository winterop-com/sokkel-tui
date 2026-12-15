//! Keys as the parts read them.
//!
//! A key is matched by the character it types, never by its place on the keyboard, so a layout
//! that types `/` with Shift still reaches what `/` does. Mod is Ctrl in a terminal: Cmd almost
//! never reaches a terminal program. No part answers an Alt chord.

use ratatui::layout::{Position, Rect};

/// A key a part can answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A typed character, as typed (Shift already applied).
    Char(char),
    Enter,
    Escape,
    Tab,
    /// Shift+Tab.
    BackTab,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    /// A function key by its number: `F(2)` is F2.
    F(u8),
}

/// A key and whether Ctrl (Mod), Alt or Shift was held with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress {
    pub key: Key,
    pub ctrl: bool,
    /// Alt was held. Parts ignore such a press: with Option as Meta, Alt chords fight keyboards
    /// that type their brackets with Option.
    pub alt: bool,
    /// Shift was held with a key that types no character (an arrow, Delete, Backspace), where the
    /// terminal reports it, as most do. A typed character carries its Shift in the character, so
    /// this is never set with [`Key::Char`]. [`KeyPress::is`] does not look at it.
    pub shift: bool,
}

impl KeyPress {
    pub fn new(key: Key) -> KeyPress {
        KeyPress {
            key,
            ctrl: false,
            alt: false,
            shift: false,
        }
    }

    pub fn ctrl(key: Key) -> KeyPress {
        KeyPress {
            key,
            ctrl: true,
            alt: false,
            shift: false,
        }
    }

    /// `key` with Shift held: a key that types no character.
    pub fn shift(key: Key) -> KeyPress {
        KeyPress {
            key,
            ctrl: false,
            alt: false,
            shift: !matches!(key, Key::Char(_)),
        }
    }

    /// A press of `key` with no Ctrl and no Alt; Shift is not looked at.
    pub fn is(&self, key: Key) -> bool {
        self.key == key && !self.ctrl && !self.alt
    }

    /// Enter or Space, unmodified: what presses a button.
    pub fn is_press(&self) -> bool {
        self.is(Key::Enter) || self.is(Key::Char(' '))
    }

    /// A move a place, where a spec gives Alt with an arrow (`index.json`'s cell rule, principle
    /// 17): `,` moves earlier (`Some(false)`, up or toward the start) and `.` later (`Some(true)`).
    pub fn place_move(&self) -> Option<bool> {
        if self.is(Key::Char(',')) {
            Some(false)
        } else if self.is(Key::Char('.')) {
            Some(true)
        } else {
            None
        }
    }
}

impl From<Key> for KeyPress {
    fn from(key: Key) -> KeyPress {
        KeyPress::new(key)
    }
}

impl KeyPress {
    /// A key a script names: `tab`, `shift-tab`, `up`, `down`, `left`, `right`, `home`, `end`,
    /// `pageup`, `pagedown`, `enter`, `esc`, `space`, `backspace`, `delete`, `f1` to `f12`, `ctrl-`
    /// and a character, `shift-` and a key that types no character (`shift-left`, `shift-delete`),
    /// or one character.
    pub fn named(name: &str) -> Option<KeyPress> {
        let key = |k| Some(KeyPress::new(k));
        match name {
            "tab" => key(Key::Tab),
            "shift-tab" => key(Key::BackTab),
            "up" => key(Key::Up),
            "down" => key(Key::Down),
            "left" => key(Key::Left),
            "right" => key(Key::Right),
            "home" => key(Key::Home),
            "end" => key(Key::End),
            "pageup" => key(Key::PageUp),
            "pagedown" => key(Key::PageDown),
            "enter" => key(Key::Enter),
            "esc" => key(Key::Escape),
            "space" => key(Key::Char(' ')),
            "backspace" => key(Key::Backspace),
            "delete" => key(Key::Delete),
            s if s.len() > 1 && s.starts_with('f') && s[1..].parse::<u8>().is_ok_and(|n| (1..=12).contains(&n)) => {
                s[1..].parse().ok().map(|n| KeyPress::new(Key::F(n)))
            }
            s if s.starts_with("shift-") => KeyPress::named(&s[6..])
                .filter(|k| !matches!(k.key, Key::Char(_)) && !k.ctrl)
                .map(|k| KeyPress::shift(k.key)),
            s if s.starts_with("ctrl-") => s.chars().nth(5).map(|c| KeyPress::ctrl(Key::Char(c))),
            s if s.chars().count() == 1 => s.chars().next().map(|c| KeyPress::new(Key::Char(c))),
            _ => None,
        }
    }

    /// A crossterm key event as the parts read it; `None` for a release, a repeat the terminal
    /// reports apart, or a key no part answers.
    pub fn from_crossterm(ev: &ratatui::crossterm::event::KeyEvent) -> Option<KeyPress> {
        use ratatui::crossterm::event::{KeyCode, KeyEventKind, KeyModifiers};
        if ev.kind == KeyEventKind::Release {
            return None;
        }
        let key = match ev.code {
            KeyCode::Char(c) => Key::Char(c),
            KeyCode::Enter => Key::Enter,
            KeyCode::Esc => Key::Escape,
            KeyCode::Tab => Key::Tab,
            KeyCode::BackTab => Key::BackTab,
            KeyCode::Backspace => Key::Backspace,
            KeyCode::Delete => Key::Delete,
            KeyCode::Left => Key::Left,
            KeyCode::Right => Key::Right,
            KeyCode::Up => Key::Up,
            KeyCode::Down => Key::Down,
            KeyCode::Home => Key::Home,
            KeyCode::End => Key::End,
            KeyCode::PageUp => Key::PageUp,
            KeyCode::PageDown => Key::PageDown,
            KeyCode::F(n) => Key::F(n),
            _ => return None,
        };
        Some(KeyPress {
            key,
            ctrl: ev.modifiers.contains(KeyModifiers::CONTROL),
            alt: ev.modifiers.contains(KeyModifiers::ALT),
            shift: !matches!(key, Key::Char(_)) && ev.modifiers.contains(KeyModifiers::SHIFT),
        })
    }
}

/// What the pointer did, where the terminal reports it. A terminal sends pointer events only to a
/// program that asks for them (mouse capture); the keyboard is the main input, and every part works
/// without them.
///
/// Mouse capture asks for SGR reporting (crossterm's `EnableMouseCapture`: xterm's modes 1000,
/// 1002, 1003 and 1006), which every current terminal speaks, kitty's included: each button's
/// press and release, a drag a cell at a time, the wheel, and Shift, Alt and Ctrl held with them.
/// What it never carries is time (a double click is the reader's clock, [`PointerReader`]) and Cmd.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PointerKind {
    /// The main button went down.
    Press,
    /// The pointer moved, with no button down: hover.
    Move,
    ScrollUp,
    ScrollDown,
    /// The pointer moved with the main button down.
    Drag,
    /// The main button came up.
    Release,
    /// The middle button went down, where the terminal reports it (mouse capture reports every
    /// button): a closable tab closes on it (parts/pane-tabs). No other part reads it.
    MiddlePress,
    /// The right button went down, where the terminal reports it: a part with a context menu
    /// (parts/tree's row menu) opens it here, as the web's right click does. Without mouse
    /// capture the right button is the terminal's own.
    RightPress,
}

/// A pointer event at a cell, with what the terminal reports held with it and the presses in a
/// row the reader counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pointer {
    pub kind: PointerKind,
    pub at: ratatui::layout::Position,
    /// The presses in a row this one ends, by [`PointerReader`]'s clock: 2 is a double click, 3 a
    /// triple. 1 for a press alone and for every other kind.
    pub clicks: u8,
    /// Mod (Ctrl in a terminal) held, where the terminal reports it: SGR reporting carries it on a
    /// press, a drag and a release. Cmd never reaches a terminal.
    pub ctrl: bool,
    /// Shift held, where the terminal reports it. Many terminals keep Shift with a press for their
    /// own selection under mouse capture, so a part reads it where it comes and keeps a key for
    /// the same act (Shift with the arrows).
    pub shift: bool,
}

impl Pointer {
    /// A pointer event of `kind` at `at`: one click, nothing held.
    pub const fn new(kind: PointerKind, at: ratatui::layout::Position) -> Pointer {
        Pointer {
            kind,
            at,
            clicks: 1,
            ctrl: false,
            shift: false,
        }
    }

    /// The same event as the `n`th press in a row (2 a double click).
    pub const fn clicks(mut self, n: u8) -> Pointer {
        self.clicks = n;
        self
    }

    /// The same event with Ctrl (Mod) held.
    pub const fn ctrl(mut self) -> Pointer {
        self.ctrl = true;
        self
    }

    /// The same event with Shift held.
    pub const fn shift(mut self) -> Pointer {
        self.shift = true;
        self
    }

    /// Whether this is the second press of a double click (or a later one).
    pub fn is_double(&self) -> bool {
        self.kind == PointerKind::Press && self.clicks >= 2
    }

    /// A crossterm mouse event as the parts read it, with no clock (every press one click); `None`
    /// for what no part answers (the middle and right buttons' drag and release). A program reads
    /// them through [`PointerReader`], which counts double clicks.
    pub fn from_crossterm(ev: &ratatui::crossterm::event::MouseEvent) -> Option<Pointer> {
        use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEventKind};
        let kind = match ev.kind {
            MouseEventKind::Down(MouseButton::Left) => PointerKind::Press,
            MouseEventKind::Moved => PointerKind::Move,
            MouseEventKind::ScrollUp => PointerKind::ScrollUp,
            MouseEventKind::ScrollDown => PointerKind::ScrollDown,
            MouseEventKind::Drag(MouseButton::Left) => PointerKind::Drag,
            MouseEventKind::Up(MouseButton::Left) => PointerKind::Release,
            MouseEventKind::Down(MouseButton::Middle) => PointerKind::MiddlePress,
            MouseEventKind::Down(MouseButton::Right) => PointerKind::RightPress,
            _ => return None,
        };
        let mut p = Pointer::new(kind, ratatui::layout::Position::new(ev.column, ev.row));
        p.ctrl = ev.modifiers.contains(KeyModifiers::CONTROL);
        p.shift = ev.modifiers.contains(KeyModifiers::SHIFT);
        Some(p)
    }
}

/// The time two presses may be apart and still be a double click, in ms: the web leaves it to the
/// system, whose usual default this is.
pub const DOUBLE_CLICK_MS: u64 = 500;

/// Reads the terminal's pointer events with a clock, the one place a double click is counted: a
/// terminal reports each press alone and no time, so a press on the same cell as the last within
/// [`DOUBLE_CLICK_MS`] is the next click in a row ([`Pointer::clicks`]). Any other event between
/// them but the release (a drag, the pointer moving off the cell) starts the count again.
#[derive(Debug, Clone, Default)]
pub struct PointerReader {
    last: Option<(u64, ratatui::layout::Position, u8)>,
}

impl PointerReader {
    pub fn new() -> PointerReader {
        PointerReader::default()
    }

    /// The pointer event `p` read at `now_ms` (any clock in ms, rising), with its clicks counted.
    pub fn read(&mut self, p: Pointer, now_ms: u64) -> Pointer {
        match p.kind {
            PointerKind::Press => {
                let n = match self.last {
                    Some((t, at, n)) if at == p.at && now_ms.saturating_sub(t) <= DOUBLE_CLICK_MS => {
                        n.saturating_add(1)
                    }
                    _ => 1,
                };
                self.last = Some((now_ms, p.at, n));
                p.clicks(n)
            }
            PointerKind::Release => p,
            PointerKind::Move if self.last.is_some_and(|(_, at, _)| at == p.at) => p,
            _ => {
                self.last = None;
                p
            }
        }
    }

    /// A crossterm mouse event read at `now_ms`: [`Pointer::from_crossterm`] with its clicks.
    pub fn read_crossterm(&mut self, ev: &ratatui::crossterm::event::MouseEvent, now_ms: u64) -> Option<Pointer> {
        Pointer::from_crossterm(ev).map(|p| self.read(p, now_ms))
    }
}

/// A press a part holds until the main button comes up: what it went down on, the cell, and
/// whether the pointer has left that cell since. This is the one drag threshold: a drag starts
/// once the pointer leaves the pressed cell (the web's few pixels are less than a cell, and a
/// terminal reports a drag a cell at a time); a press let go on its cell is a click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held<T> {
    pub on: T,
    pub from: ratatui::layout::Position,
    pub dragged: bool,
}

impl<T> Held<T> {
    /// A press on `on` at the pointer's cell.
    pub fn new(on: T, p: &Pointer) -> Held<T> {
        Held {
            on,
            from: p.at,
            dragged: false,
        }
    }

    /// The pointer dragged to `p`: whether it is a drag now (it has left the pressed cell).
    pub fn drag(&mut self, p: &Pointer) -> bool {
        if p.at != self.from {
            self.dragged = true;
        }
        self.dragged
    }
}

/// A thing carried by the pointer from one part to another (the web's `DragData`): its kind (an
/// asset grid's tiles are `asset`), the words that name it (the copy that follows the pointer is
/// the status line's), and its value, an id. A part that hands a drag out ([`AssetGrid`]'s
/// `Carry` and `Drop`) and one that takes it ([`Tree::drag_over`], [`Tree::drop_on`]) meet in the
/// app, which sends the one's drag to the other: a terminal has no drag area of its own.
///
/// [`AssetGrid`]: crate::asset_grid::AssetGrid
/// [`Tree::drag_over`]: crate::tree::Tree::drag_over
/// [`Tree::drop_on`]: crate::tree::Tree::drop_on
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DragData {
    pub kind: String,
    pub label: String,
    pub value: String,
}

impl DragData {
    pub fn new(kind: impl Into<String>, label: impl Into<String>, value: impl Into<String>) -> DragData {
        DragData {
            kind: kind.into(),
            label: label.into(),
            value: value.into(),
        }
    }
}

/// How much a step across an arrow's way counts against one along it, in choosing where a carried
/// thing goes (the web's `ACROSS`).
const CARRY_ACROSS: i64 = 2;

/// A cell rectangle's middle in half cells, a row counted as two columns, as the web's pixels
/// measure a cell twice as tall as it is wide.
fn carry_middle(r: Rect) -> (i64, i64) {
    (2 * r.x as i64 + r.width as i64, 2 * (2 * r.y as i64 + r.height as i64))
}

fn carry_holds(r: Rect, (x, y): (i64, i64)) -> bool {
    x >= 2 * r.x as i64 && x <= 2 * r.right() as i64 && y >= 4 * r.y as i64 && y <= 4 * r.bottom() as i64
}

/// Whether two boxes share some of their extent across the arrow's way: some width going up or
/// down, some height going sideways.
fn carry_in_line(a: Rect, b: Rect, sideways: bool) -> bool {
    if sideways {
        a.y < b.bottom() && b.y < a.bottom()
    } else {
        a.x < b.right() && b.x < a.right()
    }
}

/// Where a thing carried by the keyboard goes on an arrow, from where it stands to the places that
/// take it (the web's `carriedTo`): the nearest place whose middle lies ahead that way, one off
/// to the side counting as farther (a step across twice a step along); up and down keep to the
/// places in line with it, left and right take those in line first and the nearest anywhere that
/// way after. The smallest place around where it stands is where it is, not a step. None for a key
/// that is no arrow, or with nothing that way.
pub fn carried_to(key: Key, from: Rect, places: &[Rect]) -> Option<Rect> {
    let (wx, wy): (i64, i64) = match key {
        Key::Down => (0, 1),
        Key::Up => (0, -1),
        Key::Right => (1, 0),
        Key::Left => (-1, 0),
        _ => return None,
    };
    let probe = carry_middle(from);
    let size = |r: &Rect| r.width as u32 * r.height as u32;
    let here = places
        .iter()
        .filter(|r| carry_holds(**r, probe))
        .min_by_key(|r| size(r))
        .copied();
    let nearest = |lined: bool| {
        places
            .iter()
            .filter(|r| Some(**r) == here || !carry_holds(**r, probe))
            .filter(|r| !lined || carry_in_line(from, **r, wx != 0))
            .filter_map(|r| {
                let end = carry_middle(*r);
                let along = (end.0 - probe.0) * wx + (end.1 - probe.1) * wy;
                (along > 0).then(|| {
                    let across = ((end.0 - probe.0) * wy).abs() + ((end.1 - probe.1) * wx).abs();
                    (along + CARRY_ACROSS * across, *r)
                })
            })
            .min_by_key(|(score, _)| *score)
            .map(|(_, r)| r)
    };
    nearest(true).or_else(|| if wx == 0 { None } else { nearest(false) })
}

/// What a key did to a thing carried by the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarryEvent {
    /// Not the carry's: the arrow found nothing that way, or the key is none of its own.
    Ignored,
    /// It stands over the place at this cell now (the place's middle): the app hands the drag to
    /// the part there ([`crate::Tree::drag_over`]).
    Over(Position),
    /// Let go (Space or Enter) over the place at this cell: the app's drop
    /// ([`crate::Tree::drop_on`]); none where it never left its own place, which puts it back.
    Drop(Option<Position>),
    /// Put back (Escape): the app tells the part it stood over that it left
    /// ([`crate::TreeViewState::drag_leave`]).
    Cancel,
}

/// A thing carried by the keyboard from one part to another (the web's drag area, picked up from
/// the keyboard by a grip): Space or Enter on a part's grip picks it up, the arrows carry it from
/// one place that takes it to the next ([`carried_to`]), Space or Enter lets it go there, and
/// Escape puts it back. The places are the app's to gather each key from the parts that take the
/// drag ([`crate::Tree::carry_targets`]), as a terminal has no drag area of its own; the app hands
/// where it stands to the part there as a pointer's drag would be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyCarry {
    pub drag: DragData,
    /// Where it was picked up: its grip.
    pub from: Rect,
    /// The place it stands over, once an arrow has carried it.
    pub over: Option<Rect>,
}

impl KeyCarry {
    /// `drag` picked up at `from`.
    pub fn new(drag: DragData, from: Rect) -> KeyCarry {
        KeyCarry { drag, from, over: None }
    }

    /// A key while it is carried, `places` the cells that take it now: an arrow carries it, Space
    /// or Enter lets it go, Escape puts it back. Tab and Shift+Tab are held, focus staying while
    /// it is carried.
    pub fn key(&mut self, key: KeyPress, places: &[Rect]) -> CarryEvent {
        if key.ctrl || key.alt {
            return CarryEvent::Ignored;
        }
        let mid = |r: Rect| Position::new(r.x + r.width / 2, r.y + r.height / 2);
        match key.key {
            Key::Up | Key::Down | Key::Left | Key::Right => {
                match carried_to(key.key, self.over.unwrap_or(self.from), places) {
                    Some(r) => {
                        self.over = Some(r);
                        CarryEvent::Over(mid(r))
                    }
                    None => CarryEvent::Ignored,
                }
            }
            Key::Enter | Key::Char(' ') => CarryEvent::Drop(self.over.map(mid)),
            Key::Escape => CarryEvent::Cancel,
            _ => CarryEvent::Ignored,
        }
    }
}

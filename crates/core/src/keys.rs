//! Keys as the parts read them.
//!
//! A key is matched by the character it types, never by its place on the keyboard, so a layout
//! that types `/` with Shift still reaches what `/` does. Mod is Ctrl in a terminal: Cmd almost
//! never reaches a terminal program. No part answers an Alt chord.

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

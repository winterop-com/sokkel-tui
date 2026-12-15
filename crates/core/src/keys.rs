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
}

/// A pointer event at a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pointer {
    pub kind: PointerKind,
    pub at: ratatui::layout::Position,
}

impl Pointer {
    /// A crossterm mouse event as the parts read it; `None` for what no part answers (the right
    /// button, the middle one's drag and release).
    pub fn from_crossterm(ev: &ratatui::crossterm::event::MouseEvent) -> Option<Pointer> {
        use ratatui::crossterm::event::{MouseButton, MouseEventKind};
        let kind = match ev.kind {
            MouseEventKind::Down(MouseButton::Left) => PointerKind::Press,
            MouseEventKind::Moved => PointerKind::Move,
            MouseEventKind::ScrollUp => PointerKind::ScrollUp,
            MouseEventKind::ScrollDown => PointerKind::ScrollDown,
            MouseEventKind::Drag(MouseButton::Left) => PointerKind::Drag,
            MouseEventKind::Up(MouseButton::Left) => PointerKind::Release,
            MouseEventKind::Down(MouseButton::Middle) => PointerKind::MiddlePress,
            _ => return None,
        };
        Some(Pointer {
            kind,
            at: ratatui::layout::Position::new(ev.column, ev.row),
        })
    }
}

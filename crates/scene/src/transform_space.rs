//! TransformSpace, from sokkel-design `parts/transform-space`.
//!
//! The switch between world and local axes for a viewport's handles: one button that says which
//! is in use, World with a globe or Local with a box, switching to the other when pressed; drawn
//! pressed while local. The app keeps the space and hears it switched ([`SpaceEvent::Switch`]).
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c51):
//!
//! - **The button.** One row at `sm` and `md` alike: a column of padding each side (10 px), the
//!   icon, a column (4 px), the word in the help role at `sm` and the body role at `md` (500 is
//!   not bold in a cell). Its paint's flat ground and ink: rest with no ground of its own, hover on its
//!   flat hover ground, pressed (local) on `muted`. Without color, local in bold.
//! - **Focus.** `focus-ring-start` and `focus-ring-end` in `ring` beside its ends (its ring has an
//!   offset); without color reverse video.
//! - **The icons.** glyphs.json has neither (Lucide's `globe`, `box`): sokkel-tui's own, each with
//!   an ASCII form.
//! - **The tooltip.** The status line says the label word and the space (`Space: World`).

use crate::glyph;
use crate::transform_tools::{ToolSize, draw_toggle};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;
use sokkel_tui::look::Look;
use sokkel_tui::{KeyPress, Pointer, PointerKind, TextRole, Tip, text};

/// The axes a viewport's handles use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Space {
    #[default]
    World,
    Local,
}

impl Space {
    /// The other one: what a press switches to.
    pub fn other(self) -> Space {
        match self {
            Space::World => Space::Local,
            Space::Local => Space::World,
        }
    }

    /// Its icon in `look`'s character set: a globe for world, a box for local.
    pub fn icon(self, look: &Look) -> &'static str {
        match self {
            Space::World => glyph(look, "⊕", "o"),
            Space::Local => glyph(look, "⬡", "#"),
        }
    }
}

/// The words the button says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceWords {
    pub label: String,
    pub world: String,
    pub local: String,
}

impl Default for SpaceWords {
    fn default() -> SpaceWords {
        SpaceWords {
            label: "Space".into(),
            world: "World".into(),
            local: "Local".into(),
        }
    }
}

impl SpaceWords {
    /// A word by its message id's key (`transformSpace.world` is `world`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id.strip_prefix("transformSpace.").unwrap_or(id) {
            "label" => &self.label,
            "world" => &self.world,
            "local" => &self.local,
            _ => return None,
        })
    }

    pub fn of(&self, space: Space) -> &str {
        match space {
            Space::World => &self.world,
            Space::Local => &self.local,
        }
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceEvent {
    Ignored,
    Hovered,
    /// Switch to this space (`onValueChange`).
    Switch(Space),
}

/// The world-or-local button. Build it each frame with the space in use.
#[derive(Debug, Clone)]
pub struct TransformSpace<'a> {
    look: &'a Look,
    value: Space,
    size: ToolSize,
    focused: bool,
    hovered: bool,
    words: SpaceWords,
}

impl<'a> TransformSpace<'a> {
    /// World at the start (`defaultValue`).
    pub fn new(look: &'a Look) -> TransformSpace<'a> {
        TransformSpace {
            look,
            value: Space::World,
            size: ToolSize::Sm,
            focused: false,
            hovered: false,
            words: SpaceWords::default(),
        }
    }

    pub fn value(mut self, space: Space) -> Self {
        self.value = space;
        self
    }

    pub fn size(mut self, size: ToolSize) -> Self {
        self.size = size;
        self
    }

    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    pub fn hovered(mut self, on: bool) -> Self {
        self.hovered = on;
        self
    }

    pub fn words(mut self, words: SpaceWords) -> Self {
        self.words = words;
        self
    }

    /// The columns it takes: a column each side, the icon, a column, the word.
    pub fn width(&self) -> u16 {
        (text::width(self.value.icon(self.look)) + 1 + text::width(self.words.of(self.value)) + 2) as u16
    }

    /// What the status line says while it has focus: the label word and the space in use.
    pub fn tip(&self) -> Tip {
        Tip {
            words: format!("{}: {}", self.words.label, self.words.of(self.value)),
            shortcut: Some("Enter Space".into()),
        }
    }

    /// Enter or Space switch to the other space.
    pub fn handle(&self, key: KeyPress) -> SpaceEvent {
        if self.focused && key.is_press() && !key.ctrl && !key.alt {
            SpaceEvent::Switch(self.value.other())
        } else {
            SpaceEvent::Ignored
        }
    }

    /// A pointer event on the button drawn at `area`: a press switches; a move says whether the
    /// pointer came onto it or left it.
    pub fn pointer(&self, area: Rect, p: Pointer) -> SpaceEvent {
        let on = area.contains(p.at);
        match p.kind {
            PointerKind::Press if on => SpaceEvent::Switch(self.value.other()),
            PointerKind::Move if on != self.hovered => SpaceEvent::Hovered,
            _ => SpaceEvent::Ignored,
        }
    }
}

impl Widget for &TransformSpace<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        let w = self.width();
        if area.width < w || area.height == 0 {
            return;
        }
        let look = self.look;
        let r = Rect::new(area.x, area.y, w, 1);
        let pressed = self.value == Space::Local;
        let st = if pressed {
            "pressed"
        } else if self.hovered {
            "hover"
        } else {
            "rest"
        };
        let style = draw_toggle(look, buf, r, ("transform-space", "button"), st, self.focused, pressed);
        let role = match self.size {
            ToolSize::Sm => TextRole::Help,
            ToolSize::Md => TextRole::Body,
        };
        let icon = self.value.icon(look);
        buf.set_string(r.x + 1, r.y, icon, style);
        let x = r.x + 1 + text::width(icon) as u16 + 1;
        buf.set_string(x, r.y, self.words.of(self.value), style.patch(role.style(look)));
    }
}

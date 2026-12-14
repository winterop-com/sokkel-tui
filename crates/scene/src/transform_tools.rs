//! TransformTools, from sokkel-design `parts/transform-tools`.
//!
//! The tool bar of a 3D viewport: select, move, rotate, scale and rect as icon buttons, one
//! pressed. The bar holds no canvas: the app keeps the tool, gives it as the value, and hears it
//! picked ([`ToolsEvent::Pick`]); [`SceneTool::of_key`] reads the canvas's keys (Q, W, E, R) for an
//! app whose viewport takes them.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c51):
//!
//! - **A tool.** Three columns on one row at `sm` and `md` alike: a column of padding each side
//!   (10 px) and its icon, at least square. Its paint's flat ground and ink: rest with no ground of
//!   its own (on the bar's, `popover`), hover on its flat hover ground, pressed on its flat
//!   `primary/15` with the `primary-ink`. Without color the pressed tool in bold, its icon all a
//!   cell can mark.
//! - **The bar.** Down by default: a tool a row, no row between them (2 px). Across: a column
//!   between tools (2 px).
//! - **Focus.** The ring has an offset: `focus-ring-start` and `focus-ring-end` in `ring` in the
//!   cell beside each end of the tool, outside it; without color the tool in reverse video. Tab
//!   reaches the pressed tool; the arrows move focus among them, wrapping.
//! - **The icons.** glyphs.json has none of the five (Lucide's `mouse-pointer-2`, `move`,
//!   `rotate-3d`, `scaling`, `square-dashed`): sokkel-tui's own, each with an ASCII form.
//! - **The tooltip.** The status line says the tool's word and its key (none for rect), as a
//!   tooltip with a key cap would (principle 23).

use crate::glyph;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;
use sokkel_tui::look::{Depth, Look, Rgba};
use sokkel_tui::{Key, KeyPress, Pointer, PointerKind, TextRole, Tip};

/// What a press in a viewport does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SceneTool {
    Select,
    Move,
    Rotate,
    Scale,
    Rect,
}

impl SceneTool {
    /// All five, in the bar's order.
    pub const ALL: [SceneTool; 5] = [
        SceneTool::Select,
        SceneTool::Move,
        SceneTool::Rotate,
        SceneTool::Scale,
        SceneTool::Rect,
    ];

    /// The tool's name in the contract (`select`, `move`, ...).
    pub fn key(self) -> &'static str {
        match self {
            SceneTool::Select => "select",
            SceneTool::Move => "move",
            SceneTool::Rotate => "rotate",
            SceneTool::Scale => "scale",
            SceneTool::Rect => "rect",
        }
    }

    /// The key that picks it in a viewport (Q, W, E, R); the box tool has none.
    pub fn shortcut(self) -> Option<char> {
        match self {
            SceneTool::Select => Some('Q'),
            SceneTool::Move => Some('W'),
            SceneTool::Rotate => Some('E'),
            SceneTool::Scale => Some('R'),
            SceneTool::Rect => None,
        }
    }

    /// The tool a typed character picks, in either case.
    pub fn of_key(c: char) -> Option<SceneTool> {
        let up = c.to_ascii_uppercase();
        SceneTool::ALL.into_iter().find(|t| t.shortcut() == Some(up))
    }

    /// Its icon in `look`'s character set.
    pub fn icon(self, look: &Look) -> &'static str {
        match self {
            SceneTool::Select => glyph(look, "↖", "^"),
            SceneTool::Move => glyph(look, "✥", "+"),
            SceneTool::Rotate => glyph(look, "⟳", "@"),
            SceneTool::Scale => glyph(look, "⤡", "/"),
            SceneTool::Rect => glyph(look, "⬚", "#"),
        }
    }
}

/// The words the bar says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolsWords {
    pub label: String,
    pub select: String,
    pub move_: String,
    pub rotate: String,
    pub scale: String,
    pub rect: String,
}

impl Default for ToolsWords {
    fn default() -> ToolsWords {
        ToolsWords {
            label: "Tools".into(),
            select: "Select".into(),
            move_: "Move".into(),
            rotate: "Rotate".into(),
            scale: "Scale".into(),
            rect: "Rect".into(),
        }
    }
}

impl ToolsWords {
    /// A word by its message id's key (`transformTools.move` is `move`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id.strip_prefix("transformTools.").unwrap_or(id) {
            "label" => &self.label,
            "select" => &self.select,
            "move" => &self.move_,
            "rotate" => &self.rotate,
            "scale" => &self.scale,
            "rect" => &self.rect,
            _ => return None,
        })
    }

    /// A tool's word.
    pub fn of(&self, tool: SceneTool) -> &str {
        match tool {
            SceneTool::Select => &self.select,
            SceneTool::Move => &self.move_,
            SceneTool::Rotate => &self.rotate,
            SceneTool::Scale => &self.scale,
            SceneTool::Rect => &self.rect,
        }
    }
}

/// The way the buttons run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Orientation {
    Horizontal,
    #[default]
    Vertical,
}

/// The buttons' step. One row at either in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToolSize {
    #[default]
    Sm,
    Md,
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolsEvent {
    Ignored,
    Moved,
    Hovered,
    /// The tool picked (`onValueChange`); a press on the tool in use picks it again.
    Pick(SceneTool),
}

/// The focus and the pointer: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct ToolsState {
    /// Keyboard focus on a tool, by its place in the bar.
    pub focus: Option<usize>,
    pub hover: Option<usize>,
    areas: Vec<Rect>,
}

impl ToolsState {
    pub fn new() -> ToolsState {
        ToolsState::default()
    }

    pub fn focused(mut self, k: Option<usize>) -> ToolsState {
        self.focus = k;
        self
    }

    pub fn hovered(mut self, k: Option<usize>) -> ToolsState {
        self.hover = k;
        self
    }
}

/// The transform tool bar. Build it each frame with the tool in use; draw it with its
/// [`ToolsState`].
#[derive(Debug, Clone)]
pub struct TransformTools<'a> {
    look: &'a Look,
    tools: Vec<SceneTool>,
    value: SceneTool,
    orientation: Orientation,
    size: ToolSize,
    words: ToolsWords,
}

impl<'a> TransformTools<'a> {
    /// All five tools, move in use (`defaultValue`).
    pub fn new(look: &'a Look) -> TransformTools<'a> {
        TransformTools {
            look,
            tools: SceneTool::ALL.to_vec(),
            value: SceneTool::Move,
            orientation: Orientation::Vertical,
            size: ToolSize::Sm,
            words: ToolsWords::default(),
        }
    }

    /// The tool in use.
    pub fn value(mut self, tool: SceneTool) -> Self {
        self.value = tool;
        self
    }

    /// The tools offered, in this order.
    pub fn tools(mut self, tools: impl IntoIterator<Item = SceneTool>) -> Self {
        self.tools = tools.into_iter().collect();
        self
    }

    pub fn orientation(mut self, o: Orientation) -> Self {
        self.orientation = o;
        self
    }

    pub fn size(mut self, size: ToolSize) -> Self {
        self.size = size;
        self
    }

    pub fn words(mut self, words: ToolsWords) -> Self {
        self.words = words;
        self
    }

    pub fn tools_offered(&self) -> &[SceneTool] {
        &self.tools
    }

    pub fn get_value(&self) -> SceneTool {
        self.value
    }

    /// Where Tab enters: the pressed tool, else the first.
    pub fn entry(&self) -> usize {
        self.tools.iter().position(|&t| t == self.value).unwrap_or(0)
    }

    /// Its size in cells: three columns a tool, a row a tool down, a column between tools across.
    pub fn size_cells(&self) -> (u16, u16) {
        let n = self.tools.len() as u16;
        match self.orientation {
            Orientation::Vertical => (3, n),
            Orientation::Horizontal => ((4 * n).saturating_sub(1), 1),
        }
    }

    /// Each tool's place in `area`.
    pub fn layout(&self, area: Rect) -> Vec<Rect> {
        (0..self.tools.len() as u16)
            .map(|k| match self.orientation {
                Orientation::Vertical => Rect::new(area.x, area.y + k, 3, 1),
                Orientation::Horizontal => Rect::new(area.x + 4 * k, area.y, 3, 1),
            })
            .map(|r| r.intersection(area))
            .collect()
    }

    /// What the status line says on a tool (focus, else the pointer): its word and its key.
    pub fn tip(&self, state: &ToolsState) -> Option<Tip> {
        let tool = *self.tools.get(state.focus.or(state.hover)?)?;
        Some(Tip {
            words: self.words.of(tool).to_string(),
            shortcut: tool.shortcut().map(String::from),
        })
    }

    /// Answer a key while a tool has focus: Down and Right move focus to the next tool, Up and
    /// Left to the one before, wrapping; Enter and Space pick it.
    pub fn handle(&self, state: &mut ToolsState, key: KeyPress) -> ToolsEvent {
        let n = self.tools.len();
        let Some(at) = state.focus else {
            return ToolsEvent::Ignored;
        };
        if n == 0 || key.alt || key.ctrl {
            return ToolsEvent::Ignored;
        }
        match key.key {
            Key::Down | Key::Right => {
                state.focus = Some((at + 1) % n);
                ToolsEvent::Moved
            }
            Key::Up | Key::Left => {
                state.focus = Some((at + n - 1) % n);
                ToolsEvent::Moved
            }
            _ if key.is_press() => ToolsEvent::Pick(self.tools[at.min(n - 1)]),
            _ => ToolsEvent::Ignored,
        }
    }

    /// A pointer event on the bar drawn last frame: a press picks the tool under it.
    pub fn pointer(&self, state: &mut ToolsState, p: Pointer) -> ToolsEvent {
        let under = state.areas.iter().position(|r| r.contains(p.at));
        match p.kind {
            PointerKind::Move if under != state.hover => {
                state.hover = under;
                ToolsEvent::Hovered
            }
            PointerKind::Press => match under {
                Some(k) => {
                    state.focus = Some(k);
                    ToolsEvent::Pick(self.tools[k])
                }
                None => ToolsEvent::Ignored,
            },
            _ => ToolsEvent::Ignored,
        }
    }
}

/// A one-row toggle's look: its paint's ground and ink, the ring beside it, reverse video for
/// focus and bold for pressed without color. The transform space's button draws the same way.
pub(crate) fn draw_toggle(
    look: &Look,
    buf: &mut Buffer,
    r: Rect,
    (part, piece): (&str, &str),
    state: &str,
    focused: bool,
    pressed: bool,
) -> Style {
    let t = |c: Rgba| look.terminal(c);
    let key = format!("{part}.base.{state}.{piece}");
    let ink = look.paint(&key, "ink").unwrap_or_else(|| look.color("foreground"));
    let mut style = TextRole::Body.style(look).fg(t(ink));
    // A ground of none is no ground: the toggle stands on the bar's.
    if look.shows(&key, "ground")
        && let Some(ground) = look.paint(&key, "ground")
    {
        style = style.bg(t(ground));
    }
    let bare = look.depth() == Depth::None;
    if bare && pressed {
        style = style.add_modifier(Modifier::BOLD);
    }
    if bare && focused {
        style = style.add_modifier(Modifier::REVERSED);
    }
    buf.set_style(r, style);
    if focused && !bare {
        let ring = look
            .ring(&format!("{part}.base.focus.{piece}"), "outline")
            .unwrap_or_else(|| look.color("ring"));
        let glyphs = look.glyphs();
        let rs = Style::new().fg(t(ring));
        if r.x > buf.area.x {
            buf[(r.x - 1, r.y)].set_symbol(glyphs.ring_start).set_style(rs);
        }
        if r.right() < buf.area.right() {
            buf[(r.right(), r.y)].set_symbol(glyphs.ring_end).set_style(rs);
        }
    }
    style
}

impl StatefulWidget for &TransformTools<'_> {
    type State = ToolsState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut ToolsState) {
        let area = area.intersection(buf.area);
        state.areas.clear();
        if area.width < 3 || area.height == 0 {
            return;
        }
        let look = self.look;
        for (k, r) in self.layout(area).into_iter().enumerate() {
            if r.width < 3 {
                continue;
            }
            state.areas.push(r);
            let tool = self.tools[k];
            let pressed = tool == self.value;
            let st = if pressed {
                "pressed"
            } else if state.hover == Some(k) {
                "hover"
            } else {
                "rest"
            };
            let style = draw_toggle(
                look,
                buf,
                r,
                ("transform-tools", "tool"),
                st,
                state.focus == Some(k),
                pressed,
            );
            buf.set_string(r.x + 1, r.y, tool.icon(look), style);
        }
    }
}

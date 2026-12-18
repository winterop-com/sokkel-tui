//! SceneCanvas, from sokkel-design `parts/scene-canvas`: its terminal counterpart.
//!
//! A terminal cannot draw a three.js scene, and pretending to (a scene rasterized into block
//! glyphs by the part) would not be the contract's scene: its lights, its fog, its handles. What a
//! terminal can draw honestly is the canvas's frame, its states and its keys, with the scene
//! itself the app's, in the cells the canvas hands it ([`SceneCanvas::scene_area`]), as the video
//! parts leave a picture to the app (principle 21). An app with a picture of its scene (a
//! graphics protocol, a rendered still) draws it there; one without draws what it has.
//!
//! sokkel-tui's reading (proposal c56):
//!
//! - **The viewport.** Fills its box on the viewport's `canvas` ground, its corners square. Ready,
//!   the whole box is the scene's: the app's cells, the overlays (parts/viewport-overlay) over
//!   them. One stop; keyboard focus draws `focus-ring-start` and `focus-ring-end` in `ring` in its
//!   first and last columns on every row (the ring is inside), over the scene, after the app
//!   draws it ([`SceneCanvas::render_focus`]); without color its first and last columns in
//!   reverse video.
//! - **Loading.** The spinner and the loading word centered, in `muted-foreground`, the help role.
//! - **Unavailable.** The unavailable words, wrapped and centered, in the message's
//!   `muted-foreground`, the help role (`text.sm`): the spec's default, which names no browser
//!   or engine (proposal c56), or the app's own.
//! - **Failed.** The failed words centered, then a blank row, then Try again (parts/button,
//!   outline, with `rotate-cw`), which takes the canvas's stop while it shows.
//! - **No overlays** while it is not ready: [`SceneCanvas::shows_overlays`].
//! - **The keys.** As the spec's, on the focused viewport: Q, W, E and R pick a tool (by the
//!   character typed, either case), F frames, Escape drops the selection, the arrows pick the next
//!   or the one before through the app's objects (wrapping, the first or the last with none), the
//!   picked object's name said once in the status line (the polite announcer), Enter hands the
//!   selected object to the inspector. The pointer's presses, drags and wheel in the scene are the
//!   app's ([`CanvasEvent::Pointer`]): it knows where its objects stand. The handles are the app's.

use crate::transform_tools::SceneTool;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};
use sokkel_tui::look::{Depth, Look, Rgba};
use sokkel_tui::{Button, ButtonVariant, IconPlace, Key, KeyPress, Pointer, PointerKind, TextRole, Tip, text};

/// Where the canvas stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CanvasStatus {
    /// The scene drawn by the app.
    #[default]
    Ready,
    /// The engine loading, for this many ms so far (the spinner turns).
    Loading(u64),
    /// The scene cannot be drawn here.
    Unavailable,
    /// The engine did not load: Try again.
    Failed,
}

/// The words the canvas says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanvasWords {
    pub label: String,
    pub loading: String,
    pub unavailable: String,
    pub failed: String,
    pub retry: String,
}

impl Default for CanvasWords {
    fn default() -> CanvasWords {
        CanvasWords {
            label: "3D viewport".into(),
            loading: "Loading the 3D view".into(),
            unavailable: "This view cannot draw the scene.".into(),
            failed: "The 3D engine could not be loaded.".into(),
            retry: "Try again".into(),
        }
    }
}

impl CanvasWords {
    /// A word by its message id's key (`sceneCanvas.retry` is `retry`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id.strip_prefix("sceneCanvas.").unwrap_or(id) {
            "label" => &self.label,
            "loading" => &self.loading,
            "unavailable" => &self.unavailable,
            "failed" => &self.failed,
            "retry" => &self.retry,
            _ => return None,
        })
    }
}

/// One of the app's objects, as the canvas's keys walk them: its id and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneObject {
    pub id: String,
    pub name: String,
}

impl SceneObject {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> SceneObject {
        SceneObject {
            id: id.into(),
            name: name.into(),
        }
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasEvent {
    Ignored,
    /// Pick a tool (`onToolChange`).
    Tool(SceneTool),
    /// Frame the selection, or the whole scene with none (F).
    Frame,
    /// The selection: an object's id, or none (`onSelectedChange`).
    Select(Option<String>),
    /// Hand the selected object to the inspector (`onInspect`).
    Inspect(String),
    /// Try loading the engine again.
    Retry,
    /// A pointer event in the scene, for the app: a press picks (or clears) where its objects
    /// stand, a drag turns the camera, the wheel zooms. The canvas took focus on a press.
    Pointer(Pointer),
}

/// Focus, the last word said and where things landed: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct CanvasState {
    /// Keyboard focus on the viewport (on Try again while it failed).
    pub focused: bool,
    /// Focus came by a press: no ring.
    pub by_pointer: bool,
    /// The picked object's name, said once in the status line.
    pub said: Option<String>,
    pub retry_hover: bool,
    view: Rect,
    retry: Rect,
}

impl CanvasState {
    pub fn new() -> CanvasState {
        CanvasState::default()
    }

    pub fn focused(mut self, on: bool) -> CanvasState {
        self.focused = on;
        self.by_pointer = false;
        self
    }
}

/// The scene canvas's frame. Build it each frame with its status, the app's objects and the
/// selection; draw it, the app's scene in [`SceneCanvas::scene_area`], the overlays where
/// [`SceneCanvas::shows_overlays`], then [`SceneCanvas::render_focus`].
#[derive(Debug, Clone)]
pub struct SceneCanvas<'a> {
    look: &'a Look,
    status: CanvasStatus,
    objects: Vec<SceneObject>,
    selected: Option<String>,
    words: CanvasWords,
}

impl<'a> SceneCanvas<'a> {
    pub fn new(look: &'a Look) -> SceneCanvas<'a> {
        SceneCanvas {
            look,
            status: CanvasStatus::Ready,
            objects: Vec::new(),
            selected: None,
            words: CanvasWords::default(),
        }
    }

    pub fn status(mut self, status: CanvasStatus) -> Self {
        self.status = status;
        self
    }

    /// The app's objects in the hierarchy's order, which the arrows walk.
    pub fn objects(mut self, objects: impl IntoIterator<Item = SceneObject>) -> Self {
        self.objects = objects.into_iter().collect();
        self
    }

    pub fn selected(mut self, id: Option<&str>) -> Self {
        self.selected = id.map(String::from);
        self
    }

    pub fn words(mut self, words: CanvasWords) -> Self {
        self.words = words;
        self
    }

    /// The scene's cells, the app's to draw: the whole box while ready, none otherwise.
    pub fn scene_area(&self, area: Rect) -> Option<Rect> {
        (self.status == CanvasStatus::Ready).then_some(area)
    }

    /// Whether the bars over the scene are drawn: only while it is ready.
    pub fn shows_overlays(&self) -> bool {
        self.status == CanvasStatus::Ready
    }

    fn retry_button(&self, focused: bool, hovered: bool) -> Button<'a> {
        Button::new(self.look, self.words.retry.clone())
            .variant(ButtonVariant::Outline)
            .with_icon(self.look.glyphs().retry, IconPlace::Start)
            .focused(focused)
            .hovered(hovered)
    }

    /// What the status line says: the picked object's name once, Try again's words on it, else
    /// the label while the viewport has focus.
    pub fn tip(&self, state: &CanvasState) -> Option<Tip> {
        if let Some(name) = &state.said {
            return Some(Tip {
                words: name.clone(),
                shortcut: None,
            });
        }
        if !state.focused {
            return None;
        }
        Some(Tip {
            words: match self.status {
                CanvasStatus::Failed => self.words.retry.clone(),
                _ => self.words.label.clone(),
            },
            shortcut: None,
        })
    }

    /// Answer a key while the viewport has focus.
    pub fn handle(&self, state: &mut CanvasState, key: KeyPress) -> CanvasEvent {
        if !state.focused || key.alt || key.ctrl {
            return CanvasEvent::Ignored;
        }
        state.said = None;
        state.by_pointer = false;
        match self.status {
            CanvasStatus::Failed if key.is_press() => return CanvasEvent::Retry,
            CanvasStatus::Ready => {}
            _ => return CanvasEvent::Ignored,
        }
        let n = self.objects.len();
        let at = self
            .selected
            .as_ref()
            .and_then(|s| self.objects.iter().position(|o| o.id == *s));
        let pick = |k: usize, state: &mut CanvasState| -> CanvasEvent {
            let o = &self.objects[k];
            state.said = Some(o.name.clone());
            CanvasEvent::Select(Some(o.id.clone()))
        };
        match key.key {
            Key::Char(c) if SceneTool::of_key(c).is_some() => CanvasEvent::Tool(SceneTool::of_key(c).expect("a tool")),
            Key::Char('f' | 'F') => CanvasEvent::Frame,
            Key::Escape if self.selected.is_some() => CanvasEvent::Select(None),
            Key::Right | Key::Down if n > 0 => pick(at.map_or(0, |k| (k + 1) % n), state),
            Key::Left | Key::Up if n > 0 => pick(at.map_or(n - 1, |k| (k + n - 1) % n), state),
            Key::Enter => match &self.selected {
                Some(id) => CanvasEvent::Inspect(id.clone()),
                None => CanvasEvent::Ignored,
            },
            _ => CanvasEvent::Ignored,
        }
    }

    /// A pointer event on the canvas drawn last frame: Try again's press while it failed; in the
    /// scene, a press focuses it (without the ring) and every event is handed to the app.
    pub fn pointer(&self, state: &mut CanvasState, p: Pointer) -> CanvasEvent {
        if self.status == CanvasStatus::Failed {
            let over = state.retry.contains(p.at);
            return match p.kind {
                PointerKind::Move => {
                    state.retry_hover = over;
                    CanvasEvent::Ignored
                }
                PointerKind::Press if over => {
                    state.focused = true;
                    state.by_pointer = true;
                    CanvasEvent::Retry
                }
                _ => CanvasEvent::Ignored,
            };
        }
        if self.status != CanvasStatus::Ready || !state.view.contains(p.at) {
            return CanvasEvent::Ignored;
        }
        if p.kind == PointerKind::Press {
            state.focused = true;
            state.by_pointer = true;
        }
        CanvasEvent::Pointer(p)
    }

    /// The focus ring inside the viewport, over the app's scene and the overlays: draw it last.
    pub fn render_focus(&self, buf: &mut Buffer, state: &CanvasState) {
        let r = state.view.intersection(buf.area);
        if !state.focused || state.by_pointer || self.status == CanvasStatus::Failed || r.width < 2 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        if look.depth() == Depth::None {
            for y in r.top()..r.bottom() {
                buf[(r.x, y)].modifier.insert(Modifier::REVERSED);
                buf[(r.right() - 1, y)].modifier.insert(Modifier::REVERSED);
            }
            return;
        }
        let ring = look
            .ring("scene-canvas.base.focus.viewport", "outline")
            .unwrap_or_else(|| look.color("ring"));
        let rs = Style::new().fg(look.terminal(ring));
        for y in r.top()..r.bottom() {
            buf[(r.x, y)].set_symbol(glyphs.ring_start).set_style(rs);
            buf[(r.right() - 1, y)].set_symbol(glyphs.ring_end).set_style(rs);
        }
    }
}

impl StatefulWidget for &SceneCanvas<'_> {
    type State = CanvasState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut CanvasState) {
        let area = area.intersection(buf.area);
        state.view = area;
        state.retry = Rect::default();
        if area.is_empty() {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let ground = look
            .paint("scene-canvas.base.rest.viewport", "ground")
            .unwrap_or_else(|| look.color("canvas"));
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                buf[(x, y)].reset();
                buf[(x, y)].set_bg(t(ground));
            }
        }
        let ink = look
            .paint("scene-canvas.base.rest.message", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let style = TextRole::Help.style(look).fg(t(ink)).bg(t(ground));
        let room = area.width.saturating_sub(4) as usize;
        let centered = |buf: &mut Buffer, y: u16, words: &str| {
            let w = text::width(words) as u16;
            let x = area.x + area.width.saturating_sub(w) / 2;
            buf.set_stringn(x, y, words, room, style);
        };
        let mid = area.y + area.height.saturating_sub(1) / 2;
        match self.status {
            CanvasStatus::Ready => {}
            CanvasStatus::Loading(ms) => {
                let words = format!("{} {}", look.spinner_frame(ms), self.words.loading);
                centered(buf, mid, &words);
            }
            CanvasStatus::Unavailable => {
                let lines = text::wrap(&self.words.unavailable, room.max(1));
                let top = mid.saturating_sub((lines.len() as u16).saturating_sub(1) / 2);
                for (k, line) in lines.iter().enumerate() {
                    let y = top + k as u16;
                    if y < area.bottom() {
                        centered(buf, y, line);
                    }
                }
            }
            CanvasStatus::Failed => {
                let lines = text::wrap(&self.words.failed, room.max(1));
                let n = lines.len() as u16;
                let top = mid.saturating_sub(n.div_ceil(2));
                for (k, line) in lines.iter().enumerate() {
                    let y = top + k as u16;
                    if y < area.bottom() {
                        centered(buf, y, line);
                    }
                }
                let b = self.retry_button(state.focused && !state.by_pointer, state.retry_hover);
                let w = b.width();
                let y = top + n + 1;
                if y < area.bottom() {
                    let r = Rect::new(area.x + area.width.saturating_sub(w) / 2, y, w, 1).intersection(area);
                    b.render(r, buf);
                    state.retry = r;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Position;
    use sokkel_tui::Scheme;

    fn objects() -> Vec<SceneObject> {
        vec![
            SceneObject::new("pier", "Pier"),
            SceneObject::new("skiff", "Skiff"),
            SceneObject::new("buoy", "Buoy"),
        ]
    }

    #[test]
    fn the_arrows_pick_in_turn_and_say_the_name() {
        let look = Look::new("tidevann", Scheme::Dark).unwrap();
        let c = SceneCanvas::new(&look).objects(objects());
        let mut st = CanvasState::new().focused(true);
        assert_eq!(
            c.handle(&mut st, KeyPress::new(Key::Right)),
            CanvasEvent::Select(Some("pier".into()))
        );
        assert_eq!(st.said.as_deref(), Some("Pier"));
        let c = c.selected(Some("pier"));
        assert_eq!(
            c.handle(&mut st, KeyPress::new(Key::Left)),
            CanvasEvent::Select(Some("buoy".into()))
        );
        assert_eq!(
            c.handle(&mut st, KeyPress::new(Key::Enter)),
            CanvasEvent::Inspect("pier".into())
        );
        assert_eq!(c.handle(&mut st, KeyPress::new(Key::Escape)), CanvasEvent::Select(None));
        assert_eq!(
            c.handle(&mut st, KeyPress::new(Key::Char('e'))),
            CanvasEvent::Tool(SceneTool::Rotate)
        );
        assert_eq!(c.handle(&mut st, KeyPress::new(Key::Char('F'))), CanvasEvent::Frame);
        assert_eq!(st.said, None);
    }

    #[test]
    fn the_words_are_the_specs() {
        let w = CanvasWords::default();
        assert_eq!(w.by_id("sceneCanvas.label"), Some("3D viewport"));
        assert_eq!(w.by_id("sceneCanvas.loading"), Some("Loading the 3D view"));
        assert_eq!(
            w.by_id("sceneCanvas.unavailable"),
            Some("This view cannot draw the scene.")
        );
        assert_eq!(
            w.by_id("sceneCanvas.failed"),
            Some("The 3D engine could not be loaded.")
        );
        assert_eq!(w.by_id("sceneCanvas.retry"), Some("Try again"));
    }

    #[test]
    fn failed_offers_try_again() {
        let look = Look::new("tidevann", Scheme::Dark).unwrap();
        let c = SceneCanvas::new(&look).status(CanvasStatus::Failed);
        let mut st = CanvasState::new().focused(true);
        let mut buf = Buffer::empty(Rect::new(0, 0, 60, 12));
        c.render(buf.area, &mut buf, &mut st);
        assert!(!c.shows_overlays());
        assert_eq!(c.scene_area(buf.area), None);
        assert_eq!(c.handle(&mut st, KeyPress::new(Key::Enter)), CanvasEvent::Retry);
        let at = Position::new(st.retry.x + 1, st.retry.y);
        let press = Pointer::new(PointerKind::Press, at);
        assert_eq!(c.pointer(&mut st, press), CanvasEvent::Retry);
    }

    #[test]
    fn a_press_in_the_scene_is_the_apps() {
        let look = Look::new("tidevann", Scheme::Dark).unwrap();
        let c = SceneCanvas::new(&look);
        let mut st = CanvasState::new();
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 10));
        c.render(buf.area, &mut buf, &mut st);
        let press = Pointer::new(PointerKind::Press, Position::new(10, 4));
        assert_eq!(c.pointer(&mut st, press), CanvasEvent::Pointer(press));
        assert!(st.focused && st.by_pointer);
    }
}

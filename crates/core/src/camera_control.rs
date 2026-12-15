//! CameraControl, from sokkel-design `parts/camera-control`.
//!
//! The controls of a camera that turns and zooms: a pad of eight directions around a home button,
//! a zoom in and out beside it, and the camera's presets under them. A direction or a zoom acts
//! for as long as it is held.
//!
//! In cells, as the spec's `cells` note says (proposal c10, decided):
//! - The pad is three rows of three icon buttons (secondary, 3 columns each), a column apart, on
//!   the pad's flat ground padded a column across and no row down: 13 columns. Up and left, up, up
//!   and right; left, home (ghost), right; down and left, down, down and right, in glyphs.json's
//!   `diagonal-*`, `arrow-*` and `house`.
//! - The zoom is a column of two icon buttons a column right of the pad, `zoom-in` over
//!   `zoom-out`, in the pad's first two rows. The whole is 17 columns wide.
//! - The presets are a row of small outline buttons under the pad, the one the camera stands at
//!   secondary, a column apart, wrapping; a blank row above them at regular, none at compact.
//! - Held (`cells.rules`): a terminal reports a key's press and its repeats, not its release. From
//!   the keyboard a direction or a zoom acts while presses keep coming and stops 500 ms after the
//!   last ([`CameraControl::advance`], called each frame); where the terminal reports the release
//!   (the kitty keyboard protocol with release events) [`CameraControl::release`] stops it at once.
//!   A pointer press holds until its release. The arrows on the focused pad move it; a diagonal is
//!   reached only by its own button, since two arrows held at once never arrive. A held button is
//!   drawn in its hover paint: the pointer is on it while it is held, and a cell has no active look.
//! - Tab reaches the pad, home, zoom in, zoom out and each preset. Home on the focused pad sends
//!   the camera home, as the home button does; Enter or Space on a zoom button zooms while its
//!   presses keep coming, as a held arrow turns. Without `home` (`onHome`) the home button is off
//!   and no stop, and Home does nothing. Focus on a button is as on any one-row control; on the
//!   pad, `focus-ring-start` and `focus-ring-end` in the pad's focus ring down its padding columns
//!   (an inset ring has no rows to take here), reverse video without color. The status line says
//!   the focused stop's name.

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::cells::gap_rows;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// How long a held control waits for the next press before it stops, in ms (`cells.rules`).
pub const HOLD_MS: u64 = 500;

/// The pad's width and the whole control's, in columns.
const PAD_W: u16 = 13;
const WIDTH: u16 = 17;

/// The control's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraControlWords {
    pub pad: String,
    pub up: String,
    pub down: String,
    pub left: String,
    pub right: String,
    pub up_left: String,
    pub up_right: String,
    pub down_left: String,
    pub down_right: String,
    pub home: String,
    pub zoom_in: String,
    pub zoom_out: String,
    pub presets: String,
}

impl Default for CameraControlWords {
    fn default() -> CameraControlWords {
        CameraControlWords {
            pad: "Pan and tilt".into(),
            up: "Tilt up".into(),
            down: "Tilt down".into(),
            left: "Pan left".into(),
            right: "Pan right".into(),
            up_left: "Up and left".into(),
            up_right: "Up and right".into(),
            down_left: "Down and left".into(),
            down_right: "Down and right".into(),
            home: "Home".into(),
            zoom_in: "Zoom in".into(),
            zoom_out: "Zoom out".into(),
            presets: "Presets".into(),
        }
    }
}

impl CameraControlWords {
    /// A word by its message id (`cameraControl.home`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "cameraControl.pad" => &self.pad,
            "cameraControl.up" => &self.up,
            "cameraControl.down" => &self.down,
            "cameraControl.left" => &self.left,
            "cameraControl.right" => &self.right,
            "cameraControl.upLeft" => &self.up_left,
            "cameraControl.upRight" => &self.up_right,
            "cameraControl.downLeft" => &self.down_left,
            "cameraControl.downRight" => &self.down_right,
            "cameraControl.home" => &self.home,
            "cameraControl.zoomIn" => &self.zoom_in,
            "cameraControl.zoomOut" => &self.zoom_out,
            "cameraControl.presets" => &self.presets,
            _ => return None,
        })
    }

    /// A direction's name.
    fn direction(&self, pan: i8, tilt: i8) -> &str {
        match (pan, tilt) {
            (-1, -1) => &self.up_left,
            (0, -1) => &self.up,
            (1, -1) => &self.up_right,
            (-1, 0) => &self.left,
            (1, 0) => &self.right,
            (-1, 1) => &self.down_left,
            (0, 1) => &self.down,
            (1, 1) => &self.down_right,
            _ => &self.home,
        }
    }
}

/// A preset the camera keeps: its id and name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraPreset {
    pub id: String,
    pub name: String,
}

impl CameraPreset {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> CameraPreset {
        CameraPreset {
            id: id.into(),
            name: name.into(),
        }
    }
}

/// Which of the control's stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraFocus {
    #[default]
    None,
    Pad,
    Home,
    ZoomIn,
    ZoomOut,
    Preset(usize),
}

/// What is held: a direction (pan and tilt, each -1, 0 or 1) or a zoom (1 in, -1 out).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraHeld {
    Move { pan: i8, tilt: i8 },
    Zoom(i8),
}

/// What holds it: the keyboard's presses, or the pointer until its release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeldBy {
    Keys { quiet_ms: u64, key: Key },
    Pointer,
}

/// What lives between frames: the focus, what is held, and where the buttons were drawn.
#[derive(Debug, Clone, Default)]
pub struct CameraControlState {
    pub focus: CameraFocus,
    held: Option<(CameraHeld, HeldBy)>,
    buttons: Vec<(Rect, Stop)>,
}

impl CameraControlState {
    pub fn focused(mut self, focus: CameraFocus) -> Self {
        self.focus = focus;
        self
    }

    /// What is held now, if anything.
    pub fn held(&self) -> Option<CameraHeld> {
        self.held.map(|(h, _)| h)
    }

    /// Hold `what` as the pointer holds it, until a release: for a picture of the held look.
    pub fn holding(mut self, what: CameraHeld) -> Self {
        self.held = Some((what, HeldBy::Pointer));
        self
    }
}

/// What a key, a press, a release or a frame did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CameraEvent {
    Ignored,
    Moved,
    /// Turn this way (`onMove`), while held: said on each press that keeps it held.
    Move {
        pan: i8,
        tilt: i8,
    },
    /// The direction let go (`onMove` with nothing).
    MoveEnd,
    /// Zoom in (1) or out (-1) while held, and 0 once let go (`onZoom`).
    Zoom(i8),
    Home,
    /// A preset pressed, by its id (`onPreset`).
    Preset(String),
}

/// A pressable piece, for the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Direction(i8, i8),
    Home,
    Zoom(i8),
    Preset(usize),
}

/// A camera's pan, tilt, zoom and presets. Build it each frame and draw it with its state.
#[derive(Debug, Clone)]
pub struct CameraControl<'a> {
    look: &'a Look,
    zoom: bool,
    home: bool,
    presets: Vec<CameraPreset>,
    preset: Option<String>,
    disabled: bool,
    words: CameraControlWords,
}

impl<'a> CameraControl<'a> {
    pub fn new(look: &'a Look) -> CameraControl<'a> {
        CameraControl {
            look,
            zoom: true,
            home: true,
            presets: Vec::new(),
            preset: None,
            disabled: false,
            words: CameraControlWords::default(),
        }
    }

    /// Whether the zoom is there (`onZoom`); it is by default.
    pub fn zoom(mut self, on: bool) -> Self {
        self.zoom = on;
        self
    }

    /// Whether the camera has a home place to go to (`onHome`); it has by default. Without one
    /// the home button is off and no stop, and Home on the pad does nothing.
    pub fn home(mut self, on: bool) -> Self {
        self.home = on;
        self
    }

    pub fn presets(mut self, presets: impl IntoIterator<Item = CameraPreset>) -> Self {
        self.presets = presets.into_iter().collect();
        self
    }

    /// The preset the camera stands at, by id.
    pub fn preset(mut self, id: impl Into<String>) -> Self {
        self.preset = Some(id.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn words(mut self, words: CameraControlWords) -> Self {
        self.words = words;
        self
    }

    /// Its columns: the pad, a column and the zoom (the pad alone without it).
    pub fn width(&self) -> u16 {
        if self.zoom { WIDTH } else { PAD_W }
    }

    /// The presets' rows at `width` columns, wrapped.
    fn preset_rows(&self, width: u16) -> Vec<Vec<(usize, u16)>> {
        let mut rows: Vec<Vec<(usize, u16)>> = Vec::new();
        let mut x = 0u16;
        for (k, p) in self.presets.iter().enumerate() {
            let w = self.preset_button(p, false).width();
            if rows.is_empty() || (x > 0 && x + w > width) {
                rows.push(Vec::new());
                x = 0;
            }
            rows.last_mut().expect("a row").push((k, x));
            x += w + 1;
        }
        rows
    }

    /// Its rows at `width` columns: the pad's three, and the presets' under a blank row at regular.
    pub fn height(&self, width: u16) -> u16 {
        let rows = self.preset_rows(width.max(self.width())).len() as u16;
        if rows == 0 {
            3
        } else {
            3 + gap_rows(self.look, 12.0) + rows
        }
    }

    fn stops(&self) -> Vec<CameraFocus> {
        let mut out = vec![CameraFocus::Pad];
        if self.home {
            out.push(CameraFocus::Home);
        }
        if self.zoom {
            out.extend([CameraFocus::ZoomIn, CameraFocus::ZoomOut]);
        }
        out.extend((0..self.presets.len()).map(CameraFocus::Preset));
        out
    }

    /// What the status line says while a stop has focus: its name.
    pub fn tip(&self, state: &CameraControlState) -> Option<String> {
        Some(match state.focus {
            CameraFocus::None => return None,
            CameraFocus::Pad => self.words.pad.clone(),
            CameraFocus::Home => self.words.home.clone(),
            CameraFocus::ZoomIn => self.words.zoom_in.clone(),
            CameraFocus::ZoomOut => self.words.zoom_out.clone(),
            CameraFocus::Preset(k) => self.presets.get(k)?.name.clone(),
        })
    }

    fn hold(&self, state: &mut CameraControlState, what: CameraHeld, by: HeldBy) -> CameraEvent {
        state.held = Some((what, by));
        match what {
            CameraHeld::Move { pan, tilt } => CameraEvent::Move { pan, tilt },
            CameraHeld::Zoom(z) => CameraEvent::Zoom(z),
        }
    }

    fn let_go(&self, state: &mut CameraControlState) -> CameraEvent {
        match state.held.take() {
            Some((CameraHeld::Move { .. }, _)) => CameraEvent::MoveEnd,
            Some((CameraHeld::Zoom(_), _)) => CameraEvent::Zoom(0),
            None => CameraEvent::Ignored,
        }
    }

    /// A key while a stop has focus. Tab moves along the stops (past them it is the app's); an
    /// arrow on the pad turns the camera while its presses keep coming, and Home sends it home;
    /// Enter or Space presses a button, and holds a zoom while its presses keep coming. While the
    /// pointer holds a control the keys wait for its release, as the web's do.
    pub fn handle(&self, state: &mut CameraControlState, key: KeyPress) -> CameraEvent {
        if self.disabled || key.ctrl || key.alt {
            return CameraEvent::Ignored;
        }
        if key.is(Key::Tab) || key.is(Key::BackTab) {
            let stops = self.stops();
            let next = match (stops.iter().position(|f| *f == state.focus), key.is(Key::Tab)) {
                (None, true) => Some(0),
                (None, false) => stops.len().checked_sub(1),
                (Some(k), true) => k.checked_add(1),
                (Some(k), false) => k.checked_sub(1),
            };
            let stop = self.let_go(state);
            return match next.and_then(|n| stops.get(n)) {
                Some(f) => {
                    state.focus = *f;
                    if stop == CameraEvent::Ignored {
                        CameraEvent::Moved
                    } else {
                        stop
                    }
                }
                None => {
                    state.focus = CameraFocus::None;
                    CameraEvent::Ignored
                }
            };
        }
        let by = HeldBy::Keys {
            quiet_ms: 0,
            key: key.key,
        };
        if matches!(state.held, Some((_, HeldBy::Pointer))) {
            return CameraEvent::Ignored;
        }
        match state.focus {
            CameraFocus::Pad if key.key == Key::Home => {
                if self.home {
                    CameraEvent::Home
                } else {
                    CameraEvent::Ignored
                }
            }
            CameraFocus::Pad => {
                let (pan, tilt) = match key.key {
                    Key::Up => (0, -1),
                    Key::Down => (0, 1),
                    Key::Left => (-1, 0),
                    Key::Right => (1, 0),
                    _ => return CameraEvent::Ignored,
                };
                self.hold(state, CameraHeld::Move { pan, tilt }, by)
            }
            CameraFocus::Home if key.is_press() && self.home => CameraEvent::Home,
            CameraFocus::ZoomIn if key.is_press() && self.zoom => self.hold(state, CameraHeld::Zoom(1), by),
            CameraFocus::ZoomOut if key.is_press() && self.zoom => self.hold(state, CameraHeld::Zoom(-1), by),
            CameraFocus::Preset(k) if key.is_press() => match self.presets.get(k) {
                Some(p) => CameraEvent::Preset(p.id.clone()),
                None => CameraEvent::Ignored,
            },
            _ => CameraEvent::Ignored,
        }
    }

    /// A key's release, where the terminal reports one (the kitty keyboard protocol with release
    /// events): the control it held stops at once.
    pub fn release(&self, state: &mut CameraControlState, key: Key) -> CameraEvent {
        match state.held {
            Some((_, HeldBy::Keys { key: k, .. })) if k == key => self.let_go(state),
            _ => CameraEvent::Ignored,
        }
    }

    /// Time passing: a control held from the keyboard stops [`HOLD_MS`] after its last press. The
    /// app calls it each frame.
    pub fn advance(&self, state: &mut CameraControlState, elapsed_ms: u64) -> CameraEvent {
        if let Some((_, HeldBy::Keys { quiet_ms, .. })) = &mut state.held {
            *quiet_ms += elapsed_ms;
            if *quiet_ms >= HOLD_MS {
                return self.let_go(state);
            }
        }
        CameraEvent::Ignored
    }

    /// A press holds a direction or a zoom until its release, presses home and a preset.
    pub fn pointer(&self, state: &mut CameraControlState, p: Pointer) -> CameraEvent {
        if self.disabled {
            return CameraEvent::Ignored;
        }
        match p.kind {
            PointerKind::Press => {
                let Some((_, stop)) = state.buttons.iter().find(|(r, _)| r.contains(p.at)).copied() else {
                    return CameraEvent::Ignored;
                };
                match stop {
                    Stop::Direction(pan, tilt) => {
                        state.focus = CameraFocus::Pad;
                        self.hold(state, CameraHeld::Move { pan, tilt }, HeldBy::Pointer)
                    }
                    Stop::Zoom(z) => {
                        state.focus = if z > 0 {
                            CameraFocus::ZoomIn
                        } else {
                            CameraFocus::ZoomOut
                        };
                        self.hold(state, CameraHeld::Zoom(z), HeldBy::Pointer)
                    }
                    Stop::Home if self.home => {
                        state.focus = CameraFocus::Home;
                        CameraEvent::Home
                    }
                    Stop::Home => CameraEvent::Ignored,
                    Stop::Preset(k) => {
                        state.focus = CameraFocus::Preset(k);
                        CameraEvent::Preset(self.presets[k].id.clone())
                    }
                }
            }
            PointerKind::Release if matches!(state.held, Some((_, HeldBy::Pointer))) => self.let_go(state),
            _ => CameraEvent::Ignored,
        }
    }

    fn preset_button(&self, p: &CameraPreset, focused: bool) -> Button<'a> {
        let at = self.preset.as_deref() == Some(p.id.as_str());
        Button::new(self.look, p.name.clone())
            .size(ButtonSize::Sm)
            .variant(if at {
                ButtonVariant::Secondary
            } else {
                ButtonVariant::Outline
            })
            .disabled(self.disabled)
            .focused(focused)
    }

    /// The pad's glyph and its direction, by row and column.
    fn pad_glyph(&self, row: u16, col: u16) -> (&'static str, i8, i8) {
        let g = self.look.glyphs();
        let (pan, tilt) = (col as i8 - 1, row as i8 - 1);
        let glyph = match (pan, tilt) {
            (-1, -1) => g.diagonals[0],
            (0, -1) => g.arrow_up,
            (1, -1) => g.diagonals[1],
            (-1, 0) => g.arrow_left,
            (0, 0) => g.house,
            (1, 0) => g.arrow_right,
            (-1, 1) => g.diagonals[2],
            (0, 1) => g.arrow_down,
            _ => g.diagonals[3],
        };
        (glyph, pan, tilt)
    }
}

impl StatefulWidget for &CameraControl<'_> {
    type State = CameraControlState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut CameraControlState) {
        let area = area.intersection(buf.area);
        state.buttons.clear();
        if area.width < PAD_W || area.height < 3 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let held = state.held();
        let pad_focus = state.focus == CameraFocus::Pad;
        let pad_key = if pad_focus {
            "camera-control.base.focus.pad"
        } else {
            "camera-control.base.rest.pad"
        };
        let pad_ground = look.paint(pad_key, "ground").unwrap_or_else(|| look.color("muted"));
        let pad = Rect::new(area.x, area.y, PAD_W, 3);
        buf.set_style(pad, Style::new().bg(t(pad_ground)));
        for y in pad.y..pad.bottom() {
            for x in pad.x..pad.right() {
                buf[(x, y)].set_symbol(" ");
            }
        }
        for row in 0..3u16 {
            for col in 0..3u16 {
                let (glyph, pan, tilt) = self.pad_glyph(row, col);
                let home = pan == 0 && tilt == 0;
                let label = self.words.direction(pan, tilt).to_string();
                let held_here = !home && held == Some(CameraHeld::Move { pan, tilt });
                let b = Button::icon(look, glyph, label)
                    .variant(if home {
                        ButtonVariant::Ghost
                    } else {
                        ButtonVariant::Secondary
                    })
                    .disabled(self.disabled || (home && !self.home))
                    .hovered(held_here)
                    .focused(home && state.focus == CameraFocus::Home);
                let r = Rect::new(pad.x + 1 + col * 4, pad.y + row, 3, 1);
                b.render(r, buf);
                if home {
                    // A ghost button stands on the pad's ground.
                    for x in r.x..r.right() {
                        buf[(x, r.y)].set_bg(t(pad_ground));
                    }
                }
                state
                    .buttons
                    .push((r, if home { Stop::Home } else { Stop::Direction(pan, tilt) }));
            }
        }
        if pad_focus {
            let ring = look
                .ring("camera-control.base.focus.pad", "ring")
                .unwrap_or_else(|| look.color("ring"));
            for y in pad.y..pad.bottom() {
                if look.depth() == Depth::None {
                    for x in pad.x..pad.right() {
                        buf[(x, y)].modifier.insert(Modifier::REVERSED);
                    }
                } else {
                    buf[(pad.x, y)].set_symbol(g.ring_start).set_fg(t(ring));
                    buf[(pad.right() - 1, y)].set_symbol(g.ring_end).set_fg(t(ring));
                }
            }
        }
        if self.zoom && area.width >= WIDTH {
            for (k, (glyph, label, z, f)) in [
                (g.zoom_in, &self.words.zoom_in, 1i8, CameraFocus::ZoomIn),
                (g.zoom_out, &self.words.zoom_out, -1i8, CameraFocus::ZoomOut),
            ]
            .into_iter()
            .enumerate()
            {
                let b = Button::icon(look, glyph, label.clone())
                    .variant(ButtonVariant::Secondary)
                    .disabled(self.disabled)
                    .hovered(held == Some(CameraHeld::Zoom(z)))
                    .focused(state.focus == f);
                let r = Rect::new(pad.right() + 1, pad.y + k as u16, 3, 1);
                b.render(r, buf);
                state.buttons.push((r, Stop::Zoom(z)));
            }
        }
        // The presets, wrapping under the pad.
        let first = pad.bottom() + gap_rows(look, 12.0);
        for (y, row) in (first..).zip(self.preset_rows(area.width)) {
            if y >= area.bottom() {
                break;
            }
            for (k, x) in row {
                let p = &self.presets[k];
                let b = self.preset_button(p, state.focus == CameraFocus::Preset(k));
                let r = Rect::new(area.x + x, y, b.width(), 1).intersection(area);
                (&b).render(r, buf);
                state.buttons.push((r, Stop::Preset(k)));
            }
        }
    }
}

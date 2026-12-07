//! CameraWall, from sokkel-design `parts/camera-wall`.
//!
//! Cameras side by side, as a watch room shows them: each feed in a tile of the video's shape with
//! its name, its state, how many things the finder sees in it and a critical ring on one that calls
//! for a look; the focused camera first and two tiles across.
//!
//! In cells, as the spec's `cells` note says (proposal c10, decided):
//! - As many tiles across as fit at `min` (xs, sm, md and lg read as 24, 32, 40 and 48 columns), a
//!   column apart, no blank row between rows. A tile is 16:9 by the cell's shape: `w` columns wide,
//!   `round(w * 9 / 32)` rows. The focused camera is first and two across and two down from 42 rem
//!   (80 columns), the others packed around it.
//! - The picture is the app's (principle 21): the tile leaves its picture cells to it
//!   ([`CameraWall::pictures`], the whole feed in each) and draws the chips, the name row and the
//!   ring over and around them. With no picture the tile is `terminal`'s ground; offline, no picture
//!   and `video-off` in the middle in `terminal-faint`.
//! - The state chip on the top row, a column in: `status-dot` (live `good`, recording `critical`,
//!   offline and asleep `terminal-faint`) or, connecting, the spinner, then the state's word, on
//!   the chip's flat ground over `terminal`. Recording's breath is a steady dot, as every pulse in
//!   cells.
//! - At the same row's end the detections chip (`scan-eye` and the count's phrase; the count alone
//!   where the row has no room for the phrase, sokkel-tui's reading), and with
//!   `onFocusChange` on a tile with a picture the enlarge button after it (`maximize-2`, or
//!   `minimize-2` on the focused tile), 3 columns.
//! - The name on the foot row, a column in, cut with an ellipsis, on `terminal` as one solid row
//!   (the fade from 85 percent has no cell form: the row is the fade's start).
//! - Alert: the tile inside a box in `critical`, its first and last row and column the ring's.
//!   Keyboard focus is the inset ring's box in `ring` round the tile; without color the name row
//!   in reverse video. The status line says the focused tile's enlarge words.
//! - Hover, with `onFocusChange`: the pointer over a tile lays its hover flat ground
//!   (`base.hover.tile`, `terminal-foreground` at 5 percent over the tile's `terminal`, which the
//!   tile stands on since sokkel-design e5af65b) on the tile's cells where no picture is drawn:
//!   all of a tile without a picture, none of one with it, whose picture is the app's. The chips
//!   and the name row keep their own grounds. In sixteen colors the wash differs from the tile's
//!   rest ground in a state a reader acts in, so it is reverse video (`colorDepth.ansi16`,
//!   `faintWash` and `reverse`, T1).
//! - Asleep, as proposal c38 reads the spec (its `cells` note leaves it unread): the tile's
//!   picture is the app's last picture, handed back as any other, and its dimming is the app's
//!   (60 percent has no cell form over cells another draws). The state chip's dot is
//!   `terminal-faint`. With `onWake` ([`CameraWall::wakes`]) the wake is one row in the middle of
//!   the picture cells: a pad column, `moon`, a column, the wake's words cut with an ellipsis, a pad
//!   column, at most nine tenths of the tile across, on the wake's flat ground in its ink; it is
//!   the tile's stop in place of the tile (Enter wakes it, the status line says its words), its
//!   keyboard focus the ring beside each end in the wake's flat ring, reverse video without color.
//!   The wake's own hover flattens to its rest ground over `terminal`, so under the pointer it
//!   takes the tile's hover flat ground (`base.hover.tile`) instead, reverse video in sixteen
//!   colors and without color (C38). On a tile drawing the app's picture in a wall with
//!   `onFocusChange`, enlarge is a Tab stop of its own after the wake: its focus is the ring beside
//!   its three columns in the button's flat ring, reverse video without color, its words in the
//!   status line. Without `onWake`,
//!   `moon` alone in the middle in `terminal-faint`.
//! - The facts (c38): on the foot row after the name, a column after it, each a chip of a pad
//!   column, the app's icon and a column (none where it gives none), the value, a pad column, a
//!   column apart, on the fact's flat ground. The name keeps its width; the facts take the room
//!   it leaves at the row's end, a column in, whole chips only, the last ones going first. The
//!   pointer over a fact says its label in the status line ([`CameraWall::tip`]).

use crate::button::{Button, ButtonVariant};
use crate::cells::picture_rows;
use crate::detections::{Picture, Share};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, Plural, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Borders, StatefulWidget, Widget};

/// The wall's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraWallWords {
    pub live: String,
    pub recording: String,
    pub offline: String,
    pub connecting: String,
    pub asleep: String,
    pub detections: Plural,
    /// `{name}` written in.
    pub enlarge: String,
    /// `{name}` written in.
    pub wake: String,
}

impl Default for CameraWallWords {
    fn default() -> CameraWallWords {
        CameraWallWords {
            live: "Live".into(),
            recording: "Recording".into(),
            offline: "Offline".into(),
            connecting: "Connecting".into(),
            asleep: "Asleep".into(),
            detections: Plural::new("{count} detection", "{count} detections"),
            enlarge: "Show {name} large".into(),
            wake: "View {name} live".into(),
        }
    }
}

impl CameraWallWords {
    /// A word by its message id (`cameraWall.live`); the plural's `other` form for
    /// `cameraWall.detections`.
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "cameraWall.live" => &self.live,
            "cameraWall.recording" => &self.recording,
            "cameraWall.offline" => &self.offline,
            "cameraWall.connecting" => &self.connecting,
            "cameraWall.asleep" => &self.asleep,
            "cameraWall.detections" => &self.detections.other,
            "cameraWall.enlarge" => &self.enlarge,
            "cameraWall.wake" => &self.wake,
            _ => return None,
        })
    }

    pub fn state(&self, s: CameraState) -> &str {
        match s {
            CameraState::Live => &self.live,
            CameraState::Recording => &self.recording,
            CameraState::Offline => &self.offline,
            CameraState::Connecting => &self.connecting,
            CameraState::Asleep => &self.asleep,
        }
    }
}

/// A camera's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraState {
    #[default]
    Live,
    Recording,
    Offline,
    Connecting,
    Asleep,
}

/// A short fact about a camera's health, a chip at its tile's foot: its battery, its signal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraFact {
    pub id: String,
    /// What it is (Battery, Signal), said in the status line when the pointer is over it.
    pub label: String,
    /// The value as the app writes it: 84%, -62 dBm, 1.2 s behind.
    pub value: String,
    /// A mark before the value, the app's, in the reader's character set (one cell wide).
    pub icon: Option<String>,
}

impl CameraFact {
    pub fn new(id: impl Into<String>, label: impl Into<String>, value: impl Into<String>) -> CameraFact {
        CameraFact {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            icon: None,
        }
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    /// Its chip's columns: a pad column, the icon and a column, the value, a pad column.
    fn width(&self) -> u16 {
        let icon = self.icon.as_deref().map_or(0, |g| text::width(g) + 1);
        (icon + text::width(&self.value) + 2) as u16
    }
}

/// One camera on the wall.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Camera {
    pub id: String,
    pub name: String,
    pub state: CameraState,
    /// The app draws a picture in the tile (its feed, poster or own picture).
    pub picture: bool,
    pub detections: usize,
    pub alert: bool,
    /// Facts about its health, chips at the tile's foot after its name.
    pub facts: Vec<CameraFact>,
}

impl Camera {
    pub fn new(id: impl Into<String>, name: impl Into<String>, state: CameraState) -> Camera {
        Camera {
            id: id.into(),
            name: name.into(),
            state,
            picture: state != CameraState::Offline,
            detections: 0,
            alert: false,
            facts: Vec::new(),
        }
    }

    pub fn picture(mut self, on: bool) -> Self {
        self.picture = on && self.state != CameraState::Offline;
        self
    }

    pub fn detections(mut self, count: usize) -> Self {
        self.detections = count;
        self
    }

    pub fn alert(mut self, alert: bool) -> Self {
        self.alert = alert;
        self
    }

    pub fn facts(mut self, facts: impl IntoIterator<Item = CameraFact>) -> Self {
        self.facts = facts.into_iter().collect();
        self
    }
}

/// The narrowest a tile gets before a column goes (`min`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WallMin {
    Xs,
    #[default]
    Sm,
    Md,
    Lg,
}

impl WallMin {
    /// In columns: 7.5, 10, 14 and 18 rem read as 24, 32, 40 and 48.
    pub fn cols(self) -> u16 {
        match self {
            WallMin::Xs => 24,
            WallMin::Sm => 32,
            WallMin::Md => 40,
            WallMin::Lg => 48,
        }
    }
}

/// The focused tile and where the last frame drew the tiles.
#[derive(Debug, Clone, Default)]
pub struct CameraWallState {
    /// The tile with keyboard focus, by its place in `cameras`.
    pub focus: Option<usize>,
    /// The tile under the pointer, by its place in `cameras`.
    pub hovered: Option<usize>,
    /// The fact under the pointer: its camera's place in `cameras` and its own among the facts.
    pub hovered_fact: Option<(usize, usize)>,
    /// The wake under the pointer, by its tile's place in `cameras`.
    pub hovered_wake: Option<usize>,
    /// Keyboard focus is on the focused tile's enlarge button, the stop after its wake (an asleep
    /// tile drawing the app's picture, with `onWake` and `onFocusChange`).
    pub on_enlarge: bool,
    tiles: Vec<(Rect, usize)>,
    wakes: Vec<(Rect, usize)>,
    enlarges: Vec<(Rect, usize)>,
    facts: Vec<(Rect, usize, usize)>,
}

impl CameraWallState {
    pub fn focused(mut self, focus: usize) -> Self {
        self.focus = Some(focus);
        self.on_enlarge = false;
        self
    }

    /// Keyboard focus on this tile's enlarge button, the stop after its wake.
    pub fn focused_enlarge(mut self, focus: usize) -> Self {
        self.focus = Some(focus);
        self.on_enlarge = true;
        self
    }

    /// The pointer over this tile's wake, by its place in `cameras`.
    pub fn hovered_wake(mut self, k: usize) -> Self {
        self.hovered_wake = Some(k);
        self
    }

    /// The pointer over this tile, by its place in `cameras`.
    pub fn hovered(mut self, k: usize) -> Self {
        self.hovered = Some(k);
        self
    }

    /// The pointer over a fact: its camera's place in `cameras`, its own among the facts.
    pub fn hovered_fact(mut self, k: usize, fact: usize) -> Self {
        self.hovered_fact = Some((k, fact));
        self
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CameraWallEvent {
    Ignored,
    Moved,
    /// Take this camera large, or put the large one back (`onFocusChange` with nothing).
    Focus(Option<String>),
    /// Wake this asleep camera (`onWake`).
    Wake(String),
}

/// Cameras side by side. Build it each frame and draw it with its state.
#[derive(Debug, Clone)]
pub struct CameraWall<'a> {
    look: &'a Look,
    cameras: &'a [Camera],
    focused: Option<String>,
    focus_change: bool,
    wakes: bool,
    min: WallMin,
    elapsed_ms: u64,
    words: CameraWallWords,
}

impl<'a> CameraWall<'a> {
    pub fn new(look: &'a Look, cameras: &'a [Camera]) -> CameraWall<'a> {
        CameraWall {
            look,
            cameras,
            focused: None,
            focus_change: false,
            wakes: false,
            min: WallMin::Sm,
            elapsed_ms: 0,
            words: CameraWallWords::default(),
        }
    }

    /// The camera taken large, by id.
    pub fn focused(mut self, id: impl Into<String>) -> Self {
        self.focused = Some(id.into());
        self
    }

    /// Each tile is a button that takes it large or puts the large one back (`onFocusChange`).
    pub fn focus_change(mut self, on: bool) -> Self {
        self.focus_change = on;
        self
    }

    /// An asleep camera's tile shows a button that wakes it (`onWake`).
    pub fn wakes(mut self, on: bool) -> Self {
        self.wakes = on;
        self
    }

    pub fn min(mut self, min: WallMin) -> Self {
        self.min = min;
        self
    }

    /// How long the spinners have turned, for a connecting camera's.
    pub fn elapsed_ms(mut self, ms: u64) -> Self {
        self.elapsed_ms = ms;
        self
    }

    pub fn words(mut self, words: CameraWallWords) -> Self {
        self.words = words;
        self
    }

    /// The cameras in the order drawn: the focused first.
    fn order(&self) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.cameras.len()).collect();
        if let Some(f) = &self.focused
            && let Some(p) = out.iter().position(|&k| &self.cameras[k].id == f)
        {
            let k = out.remove(p);
            out.insert(0, k);
        }
        out
    }

    /// The columns across at `width`: as many as fit at `min`, a column apart.
    pub fn columns(&self, width: u16) -> u16 {
        ((width + 1) / (self.min.cols() + 1)).max(1)
    }

    /// Each camera's tile at `area`, by its place in `cameras`, densely packed.
    pub fn layout(&self, area: Rect) -> Vec<(usize, Rect)> {
        let cols = self.columns(area.width) as usize;
        let tw = (area.width + 1) / cols as u16 - 1;
        let th = picture_rows(tw, 16.0, 9.0).max(3);
        let col_x = |c: usize| area.x + c as u16 * (tw + 1);
        let order = self.order();
        let big = self.focused.is_some() && cols >= 2 && area.width >= 80 && !order.is_empty();
        let mut taken: Vec<Vec<bool>> = Vec::new();
        let mut out = Vec::new();
        let free = |taken: &mut Vec<Vec<bool>>| -> (usize, usize) {
            let mut r = 0;
            loop {
                while taken.len() <= r {
                    taken.push(vec![false; cols]);
                }
                if let Some(c) = taken[r].iter().position(|t| !t) {
                    taken[r][c] = true;
                    return (r, c);
                }
                r += 1;
            }
        };
        for (n, &k) in order.iter().enumerate() {
            if n == 0 && big {
                taken.push(vec![false; cols]);
                taken.push(vec![false; cols]);
                for row in taken.iter_mut().take(2) {
                    row[0] = true;
                    row[1] = true;
                }
                out.push((k, Rect::new(col_x(0), area.y, 2 * tw + 1, 2 * th)));
                continue;
            }
            let (r, c) = free(&mut taken);
            out.push((k, Rect::new(col_x(c), area.y + r as u16 * th, tw, th)));
        }
        out
    }

    /// Its rows at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        self.layout(Rect::new(0, 0, width, 0))
            .iter()
            .map(|(_, r)| r.bottom())
            .max()
            .unwrap_or(0)
    }

    /// The pictures the app draws, by camera id: each tile's picture cells (inside its ring when
    /// it has one) and the whole feed. A camera without a picture is left out.
    pub fn pictures(&self, area: Rect, state: &CameraWallState) -> Vec<(String, Picture)> {
        self.layout(area)
            .into_iter()
            .filter(|(k, _)| self.cameras[*k].picture)
            .map(|(k, r)| {
                (
                    self.cameras[k].id.clone(),
                    Picture {
                        cells: self.inner(k, r, state),
                        view: Share::WHOLE,
                    },
                )
            })
            .collect()
    }

    /// The tile's stop is its wake: asleep, with `onWake`.
    fn wake_stop(&self, k: usize) -> bool {
        self.wakes && self.cameras[k].state == CameraState::Asleep
    }

    /// The tile is a Tab stop: a button that takes it large, or its wake.
    fn is_stop(&self, k: usize) -> bool {
        self.focus_change || self.wake_stop(k)
    }

    /// Its enlarge button is a stop of its own after the wake: an asleep tile with a wake drawing
    /// the app's picture, in a wall with `onFocusChange`.
    fn enlarge_stop(&self, k: usize) -> bool {
        self.wake_stop(k) && self.focus_change && self.cameras[k].picture
    }

    /// Keyboard focus is on tile `k`'s enlarge stop.
    fn on_enlarge(&self, k: usize, state: &CameraWallState) -> bool {
        state.focus == Some(k) && state.on_enlarge && self.enlarge_stop(k)
    }

    /// The tile itself is a button that takes it large (the web leaves it out under a wake).
    fn presses_tile(&self, k: usize) -> bool {
        self.focus_change && !self.wake_stop(k)
    }

    fn ringed(&self, k: usize, state: &CameraWallState) -> bool {
        let keyboard = self.presses_tile(k) && state.focus == Some(k) && self.look.depth() != Depth::None;
        self.cameras[k].alert || keyboard
    }

    fn inner(&self, k: usize, r: Rect, state: &CameraWallState) -> Rect {
        if self.ringed(k, state) && r.width > 2 && r.height > 2 {
            Rect::new(r.x + 1, r.y + 1, r.width - 2, r.height - 2)
        } else {
            r
        }
    }

    fn enlarge_words(&self, k: usize) -> String {
        self.words.enlarge.replace("{name}", &self.cameras[k].name)
    }

    fn wake_words(&self, k: usize) -> String {
        self.words.wake.replace("{name}", &self.cameras[k].name)
    }

    /// What the status line says: while a tile has focus, its enlarge words, or its wake's on an
    /// asleep tile with `onWake` (enlarge's again on the stop after the wake); else, with the
    /// pointer over a fact, the fact's label.
    pub fn tip(&self, state: &CameraWallState) -> Option<String> {
        if let Some(k) = state.focus.filter(|&k| k < self.cameras.len() && self.is_stop(k)) {
            return Some(if self.wake_stop(k) && !self.on_enlarge(k, state) {
                self.wake_words(k)
            } else {
                self.enlarge_words(k)
            });
        }
        let (k, n) = state.hovered_fact?;
        Some(self.cameras.get(k)?.facts.get(n)?.label.clone())
    }

    fn toggle(&self, k: usize) -> CameraWallEvent {
        let id = &self.cameras[k].id;
        if self.focused.as_ref() == Some(id) {
            CameraWallEvent::Focus(None)
        } else {
            CameraWallEvent::Focus(Some(id.clone()))
        }
    }

    /// Tab and Shift+Tab move along the tiles that are stops, in the order drawn (past them it is
    /// the app's), an asleep tile's enlarge after its wake where it is a stop; Enter takes the
    /// focused tile large or puts the large one back, or on an asleep tile's wake wakes it.
    pub fn handle(&self, state: &mut CameraWallState, key: KeyPress) -> CameraWallEvent {
        if !(self.focus_change || self.wakes) || key.ctrl || key.alt {
            return CameraWallEvent::Ignored;
        }
        let order: Vec<(usize, bool)> = self
            .order()
            .into_iter()
            .filter(|&k| self.is_stop(k))
            .flat_map(|k| std::iter::once((k, false)).chain(self.enlarge_stop(k).then_some((k, true))))
            .collect();
        if key.is(Key::Tab) || key.is(Key::BackTab) {
            let at = state.focus.and_then(|f| {
                let here = (f, self.on_enlarge(f, state));
                order.iter().position(|&s| s == here)
            });
            let next = match (at, key.is(Key::Tab)) {
                (None, true) => Some(0),
                (None, false) => order.len().checked_sub(1),
                (Some(n), true) => n.checked_add(1),
                (Some(n), false) => n.checked_sub(1),
            };
            return match next.and_then(|n| order.get(n)) {
                Some(&(k, enlarge)) => {
                    state.focus = Some(k);
                    state.on_enlarge = enlarge;
                    CameraWallEvent::Moved
                }
                None => {
                    state.focus = None;
                    state.on_enlarge = false;
                    CameraWallEvent::Ignored
                }
            };
        }
        match state.focus {
            Some(k) if key.is(Key::Enter) && k < self.cameras.len() && self.on_enlarge(k, state) => self.toggle(k),
            Some(k) if key.is(Key::Enter) && k < self.cameras.len() && self.wake_stop(k) => {
                CameraWallEvent::Wake(self.cameras[k].id.clone())
            }
            Some(k) if key.is(Key::Enter) && k < self.cameras.len() && self.focus_change => self.toggle(k),
            _ => CameraWallEvent::Ignored,
        }
    }

    /// A press on a tile takes it large, or puts the large one back; on a wake it wakes the
    /// camera, and on an asleep tile with a wake only the wake and the enlarge button take it. The
    /// pointer over a tile hovers it, over a wake the wake, over a fact the fact (`Moved` when any
    /// changes).
    pub fn pointer(&self, state: &mut CameraWallState, p: Pointer) -> CameraWallEvent {
        let hit = |list: &[(Rect, usize)]| list.iter().find(|(r, _)| r.contains(p.at)).map(|&(_, k)| k);
        let tile = hit(&state.tiles);
        match p.kind {
            PointerKind::Move => {
                let fact = state
                    .facts
                    .iter()
                    .find(|(r, _, _)| r.contains(p.at))
                    .map(|&(_, k, n)| (k, n));
                let over = tile.filter(|&k| self.presses_tile(k));
                let wake = hit(&state.wakes);
                let was = (
                    std::mem::replace(&mut state.hovered, over),
                    std::mem::replace(&mut state.hovered_fact, fact),
                    std::mem::replace(&mut state.hovered_wake, wake),
                );
                if was == (over, fact, wake) {
                    CameraWallEvent::Ignored
                } else {
                    CameraWallEvent::Moved
                }
            }
            PointerKind::Press => {
                if let Some(k) = hit(&state.wakes) {
                    CameraWallEvent::Wake(self.cameras[k].id.clone())
                } else if let Some(k) = hit(&state.enlarges) {
                    self.toggle(k)
                } else {
                    tile.filter(|&k| self.presses_tile(k))
                        .map_or(CameraWallEvent::Ignored, |k| self.toggle(k))
                }
            }
            _ => CameraWallEvent::Ignored,
        }
    }

    /// Asleep: the wake in the middle of the picture cells with `onWake`, else the moon alone.
    fn draw_asleep(&self, k: usize, inner: Rect, buf: &mut Buffer, state: &mut CameraWallState) {
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let mid = inner.y + inner.height / 2;
        // Clear of the chips' top row and the name's foot row.
        if mid <= inner.y || mid + 1 >= inner.bottom() {
            return;
        }
        if !self.wakes {
            let x = inner.x + inner.width / 2;
            buf[(x, mid)].set_symbol(g.moon).set_fg(look.token("terminal-faint"));
            return;
        }
        let focused = state.focus == Some(k) && !self.on_enlarge(k, state);
        let hovered = state.hovered_wake == Some(k);
        let paint = if focused {
            "camera-wall.base.focus.wake"
        } else {
            "camera-wall.base.rest.wake"
        };
        let ground = look.paint(paint, "ground").unwrap_or_else(|| look.color("terminal"));
        // Under the pointer: the wake's own hover flattens to its rest ground over terminal, so it
        // takes the tile's hover flat ground, the one lift a cell can show (reverse video in
        // sixteen colors by faintWash, and without color).
        let ground = if hovered {
            look.paint("camera-wall.base.hover.tile", "ground").unwrap_or(ground)
        } else {
            ground
        };
        let ink = look
            .paint(paint, "ink")
            .unwrap_or_else(|| look.color("terminal-foreground"));
        // A pad column, the moon, a column, the words, a pad column: at most 9/10 of the tile.
        let words = self.wake_words(k);
        let moon_w = text::width(g.moon) as u16;
        let most = inner.width * 9 / 10;
        let lead = moon_w + 2;
        if most < lead + 2 {
            return;
        }
        let shown = text::truncate(&words, (most - lead - 1) as usize, g.ellipsis);
        let w = lead + text::width(&shown) as u16 + 1;
        let x = inner.x + (inner.width - w) / 2;
        let area = Rect::new(x, mid, w, 1);
        let mut st = TextRole::Body.style(look).bg(t(ground)).fg(t(ink));
        let bare = look.depth() == Depth::None;
        if (focused || hovered) && bare {
            st = st.add_modifier(Modifier::REVERSED);
        }
        buf.set_stringn(x, mid, " ".repeat(w as usize), w as usize, st);
        buf.set_stringn(x + 1, mid, g.moon, moon_w as usize, st);
        buf.set_stringn(x + lead, mid, &shown, (w - lead - 1) as usize, st);
        if focused && !bare {
            let ring = look
                .ring("camera-wall.base.focus.wake", "ring")
                .unwrap_or_else(|| look.color("ring"));
            if x > inner.x {
                buf[(x - 1, mid)].set_symbol(g.ring_start).set_fg(t(ring));
            }
            if area.right() < inner.right() {
                buf[(area.right(), mid)].set_symbol(g.ring_end).set_fg(t(ring));
            }
        }
        state.wakes.push((area, k));
    }

    /// The facts on the foot row between `from` and `to`: whole chips, at the row's end, the last
    /// going first where the name leaves too little room.
    fn draw_facts(&self, k: usize, from: u16, to: u16, y: u16, buf: &mut Buffer, state: &mut CameraWallState) {
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let facts = &self.cameras[k].facts;
        let room = to.saturating_sub(from);
        let mut used = 0u16;
        let mut shown = 0;
        for f in facts {
            let w = f.width() + u16::from(shown > 0);
            if used + w > room {
                break;
            }
            used += w;
            shown += 1;
        }
        if shown == 0 {
            return;
        }
        let ground = look
            .paint("camera-wall.base.rest.fact", "ground")
            .unwrap_or_else(|| look.color("terminal"));
        let ink = look
            .paint("camera-wall.base.rest.tile", "ink")
            .unwrap_or_else(|| look.color("terminal-foreground"));
        let st = TextRole::Help.style(look).bg(t(ground)).fg(t(ink));
        let mut x = to - used;
        for (n, f) in facts.iter().take(shown).enumerate() {
            let w = f.width();
            buf.set_stringn(x, y, " ".repeat(w as usize), w as usize, st);
            let mut at = x + 1;
            if let Some(icon) = &f.icon {
                buf.set_stringn(at, y, icon, text::width(icon), st);
                at += text::width(icon) as u16 + 1;
            }
            buf.set_stringn(at, y, &f.value, text::width(&f.value), st);
            state.facts.push((Rect::new(x, y, w, 1), k, n));
            x += w + 1;
        }
    }

    fn draw_tile(&self, k: usize, r: Rect, buf: &mut Buffer, state: &mut CameraWallState) {
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let cam = &self.cameras[k];
        let tile_ground = look
            .paint("camera-wall.base.rest.tile", "ground")
            .unwrap_or_else(|| look.color("terminal"));
        let ink = look
            .paint("camera-wall.base.rest.tile", "ink")
            .unwrap_or_else(|| look.color("terminal-foreground"));
        let terminal = look.token("terminal");
        let inner = self.inner(k, r, state);
        // Under the pointer the tile's own cells (no picture drawn there) take its hover ground.
        let hovered = self.presses_tile(k) && state.hovered == Some(k);
        let tile_ground = if hovered {
            look.paint("camera-wall.base.hover.tile", "ground")
                .unwrap_or(tile_ground)
        } else {
            tile_ground
        };
        if !cam.picture {
            buf.set_style(r, Style::new().bg(t(tile_ground)).fg(t(ink)));
            for y in r.top()..r.bottom() {
                for x in r.left()..r.right() {
                    buf[(x, y)].set_symbol(" ");
                }
            }
        }
        // The ring: keyboard focus over alert.
        let keyboard = self.presses_tile(k) && state.focus == Some(k);
        if self.ringed(k, state) && inner != r {
            let ring = if keyboard {
                look.ring("camera-wall.base.focus.tile", "ring")
                    .unwrap_or_else(|| look.color("ring"))
            } else {
                look.ring("camera-wall.base.alert.tile", "ring")
                    .unwrap_or_else(|| look.color("critical"))
            };
            Block::new()
                .borders(Borders::ALL)
                .border_set(look.border_set("radius-surface"))
                .border_style(Style::new().fg(t(ring)).bg(terminal))
                .render(r, buf);
        }
        if cam.state == CameraState::Offline && inner.height > 2 {
            let x = inner.x + inner.width / 2;
            let y = inner.y + inner.height / 2;
            buf[(x, y)].set_symbol(g.video_off).set_fg(look.token("terminal-faint"));
        }
        if cam.state == CameraState::Asleep {
            self.draw_asleep(k, inner, buf, state);
        }
        let chip_ground = look
            .paint("camera-wall.base.rest.state", "ground")
            .unwrap_or_else(|| look.color("terminal"));
        let chip = TextRole::Help.style(look).bg(t(chip_ground)).fg(t(ink));
        let top = inner.y;
        let right = inner.right().saturating_sub(1);
        // The row's end: the enlarge button, then the detections chip before it.
        let mut end = right;
        let on_enlarge = self.on_enlarge(k, state);
        let mut enlarge_at = None;
        if self.focus_change && cam.picture && inner.width >= 12 {
            let bx = end.saturating_sub(3);
            let glyph = if self.focused.as_ref() == Some(&cam.id) {
                g.minimize_2
            } else {
                g.maximize_2
            };
            let area = Rect::new(bx, top, 3, 1);
            Button::icon(look, glyph, self.enlarge_words(k))
                .variant(ButtonVariant::Ghost)
                .focused(on_enlarge)
                .render(area, buf);
            state.enlarges.push((area, k));
            enlarge_at = Some(bx);
            // On the chips' ground in the tile's ink, as the web's button stands on terminal/70.
            for x in area.x..area.right() {
                buf[(x, top)].set_bg(t(chip_ground)).set_fg(t(ink));
                // Its keyboard focus without color: its three columns in reverse video.
                if on_enlarge && look.depth() == Depth::None {
                    buf[(x, top)].modifier.insert(Modifier::REVERSED);
                }
            }
            end = bx.saturating_sub(1);
        }
        let state_words = self.words.state(cam.state);
        let state_w = text::width(state_words) as u16 + 4;
        if cam.detections > 0 && cam.state != CameraState::Offline {
            // The count's phrase; where the row has no room for it, the count alone.
            let phrase = self.words.detections.say(cam.detections);
            let count = cam.detections.to_string();
            let left_limit = inner.x + 1 + state_w + 1;
            let fits = |words: &str| {
                let w = text::width(words) as u16 + 4;
                (end + 1 >= left_limit + w).then_some(w)
            };
            let shown = fits(&phrase)
                .map(|w| (phrase.clone(), w))
                .or_else(|| fits(&count).map(|w| (count, w)));
            if let Some((words, w)) = shown {
                let x = end + 1 - w;
                buf.set_stringn(x, top, " ".repeat(w as usize), w as usize, chip);
                buf[(x + 1, top)].set_symbol(g.scan_eye);
                buf.set_stringn(x + 3, top, &words, (w - 4) as usize, chip);
                end = x.saturating_sub(1);
            }
        }
        // The state chip, a column in.
        let x = inner.x + 1;
        let room = (end + 1).saturating_sub(x).min(state_w);
        if room >= 3 {
            buf.set_stringn(x, top, " ".repeat(room as usize), room as usize, chip);
            let dot = match cam.state {
                CameraState::Live => look.token("good"),
                CameraState::Recording => look.token("critical"),
                CameraState::Offline | CameraState::Asleep => look.token("terminal-faint"),
                CameraState::Connecting => t(ink),
            };
            let mark = if cam.state == CameraState::Connecting {
                look.spinner_frame(self.elapsed_ms)
            } else {
                g.status_dot
            };
            buf[(x + 1, top)].set_symbol(mark).set_fg(dot);
            let words = text::truncate(state_words, room.saturating_sub(4) as usize, g.ellipsis);
            buf.set_stringn(x + 3, top, words, room.saturating_sub(4) as usize, chip);
        }
        // Keyboard focus on enlarge, the stop after a wake: the ring beside its three columns in
        // the button's flat ring, drawn after the chips so the one before it stays (T4).
        if let Some(bx) = enlarge_at.filter(|_| on_enlarge && look.depth() != Depth::None) {
            let ring = look
                .ring("button.ghost.focus.container", "outline")
                .unwrap_or_else(|| look.color("ring"));
            if bx > inner.x {
                buf[(bx - 1, top)].set_symbol(g.ring_start).set_fg(t(ring));
            }
            if bx + 3 < inner.right() {
                buf[(bx + 3, top)].set_symbol(g.ring_end).set_fg(t(ring));
            }
        }
        // The name on the foot row, on terminal as one solid row.
        let foot = inner.bottom().saturating_sub(1);
        if foot > top {
            let row = Rect::new(inner.x, foot, inner.width, 1);
            let st = TextRole::Help.style(look).bg(terminal).fg(t(ink));
            buf.set_style(row, st);
            for x in row.x..row.right() {
                buf[(x, foot)].set_symbol(" ");
            }
            let room = inner.width.saturating_sub(2) as usize;
            let name = text::truncate(&cam.name, room, g.ellipsis);
            let name_w = text::width(&name) as u16;
            buf.set_stringn(inner.x + 1, foot, name, room, st);
            self.draw_facts(
                k,
                inner.x + 1 + name_w + 1,
                inner.right().saturating_sub(1),
                foot,
                buf,
                state,
            );
            if keyboard && look.depth() == Depth::None {
                for x in row.x..row.right() {
                    buf[(x, foot)].modifier.insert(Modifier::REVERSED);
                }
            }
        }
    }
}

impl StatefulWidget for &CameraWall<'_> {
    type State = CameraWallState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut CameraWallState) {
        let area = area.intersection(buf.area);
        state.tiles.clear();
        state.wakes.clear();
        state.enlarges.clear();
        state.facts.clear();
        if area.width < 12 || area.height < 3 {
            return;
        }
        for (k, r) in self.layout(area) {
            let r = r.intersection(area);
            if r.height < 3 {
                continue;
            }
            self.draw_tile(k, r, buf, state);
            state.tiles.push((r, k));
        }
    }
}

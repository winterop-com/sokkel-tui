//! AxisGizmo, from sokkel-design `parts/axis-gizmo`.
//!
//! The axes of a 3D viewport turned as its camera is: X, Y and Z in their axis colors with their
//! letters, the opposite ends faint, the nearer drawn over the farther. An end looks down its axis
//! ([`GizmoEvent::Look`]); the view's name stands under it. The app holds the view and the camera's
//! turn: a terminal draws no scene, so no canvas turns it.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c55):
//!
//! - **The face.** A disc square by the cell's shape: `md` (72 px) 9 columns by 5 rows, `sm` (56 px)
//!   7 by 4, its cells on the face's flat ground (`popover`; 70 percent has no cell form), a
//!   row's ends cut as a disc's are. Its 1 px `border` edge has no cell of its own.
//! - **An end.** One cell, `reach` (26 of the face's 35) out from the middle as the camera sees it,
//!   rounded to the cell: a positive end its letter in `on-fill` on its axis color, a negative end
//!   the hollow dot in its axis color (40 percent has no cell form; the hollow is the faint form),
//!   the filled `status-dot` under the pointer (70 percent). Ends drawn farthest first, so the
//!   nearest is on top where two share a cell.
//! - **An axis.** From the middle toward each positive end, the cells between in its axis color:
//!   `rule` across, the square box's `down` (ASCII's `|`), `line-rising` and `line-falling` on a slant.
//! - **The label.** The row under the face (4 px is no row): the view's word in the help role in
//!   `muted-foreground`, centered, a column of padding each side on the label's flat ground with
//!   `edge-start` and `edge-end` in its `border` in the padding (the one-row edge, T3). It keeps its
//!   size: a word wider than the face (Perspective) widens the gizmo, the face centered over it.
//!   Hidden with `hideLabel`.
//! - **Focus.** Tab moves through the six ends farthest first; `focus-ring-start` and
//!   `focus-ring-end` in `ring` in the cells beside the focused end (its ring has an offset);
//!   without color the end in reverse video. Enter or Space looks down its axis. The status line
//!   says its view's word.
//! - **The pointer.** An end pressed and let go on its cell looks down its axis. The face dragged
//!   (from an end or between them) turns the camera round its target as an orbit does, the world's
//!   up kept up: across by [`TURN_PER_COLUMN`] a column, up and down by [`TURN_PER_ROW`] a row
//!   (a row is two columns tall), short of the poles. The turn is [`GizmoEvent::Turn`], from the
//!   turn the press found, for the app to give back as `orientation` with the view `persp`
//!   (proposal c88).

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;
use sokkel_tui::Charset;
use sokkel_tui::look::{Depth, Look, Rgba};
use sokkel_tui::{Held, Key, KeyPress, Pointer, PointerKind, TextRole, Tip, text};

/// How a viewport looks at its scene: in perspective, or down one of the six axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SceneView {
    #[default]
    Persp,
    Top,
    Bottom,
    Front,
    Back,
    Right,
    Left,
}

impl SceneView {
    pub const ALL: [SceneView; 7] = [
        SceneView::Persp,
        SceneView::Top,
        SceneView::Bottom,
        SceneView::Front,
        SceneView::Back,
        SceneView::Right,
        SceneView::Left,
    ];

    pub fn key(self) -> &'static str {
        match self {
            SceneView::Persp => "persp",
            SceneView::Top => "top",
            SceneView::Bottom => "bottom",
            SceneView::Front => "front",
            SceneView::Back => "back",
            SceneView::Right => "right",
            SceneView::Left => "left",
        }
    }

    /// Where the camera stands from its target in this view, as a direction. Above and below lean
    /// a hair toward the front, so up stays defined.
    pub fn direction(self) -> [f64; 3] {
        match self {
            SceneView::Persp => [0.6, 0.45, 0.66],
            SceneView::Right => [1.0, 0.0, 0.0],
            SceneView::Left => [-1.0, 0.0, 0.0],
            SceneView::Top => [0.0, 1.0, 0.001],
            SceneView::Bottom => [0.0, -1.0, 0.001],
            SceneView::Front => [0.0, 0.0, 1.0],
            SceneView::Back => [0.0, 0.0, -1.0],
        }
    }

    /// The view down an axis's end: X right, -X left, Y top, -Y bottom, Z front, -Z back.
    pub fn of_end(axis: Axis, positive: bool) -> SceneView {
        match (axis, positive) {
            (Axis::X, true) => SceneView::Right,
            (Axis::X, false) => SceneView::Left,
            (Axis::Y, true) => SceneView::Top,
            (Axis::Y, false) => SceneView::Bottom,
            (Axis::Z, true) => SceneView::Front,
            (Axis::Z, false) => SceneView::Back,
        }
    }
}

/// One of the world's axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub fn letter(self) -> &'static str {
        match self {
            Axis::X => "X",
            Axis::Y => "Y",
            Axis::Z => "Z",
        }
    }

    /// Its color token.
    pub fn color(self) -> &'static str {
        match self {
            Axis::X => "axis-x",
            Axis::Y => "axis-y",
            Axis::Z => "axis-z",
        }
    }
}

/// A turn as a unit quaternion `[x, y, z, w]`, as three.js writes one.
pub type Quaternion = [f64; 4];

fn normalize([x, y, z]: [f64; 3]) -> [f64; 3] {
    let l = (x * x + y * y + z * z).sqrt();
    let l = if l == 0.0 { 1.0 } else { l };
    [x / l, y / l, z / l]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `v` turned by `q`.
pub fn rotate([x, y, z]: [f64; 3], [qx, qy, qz, qw]: Quaternion) -> [f64; 3] {
    let tx = 2.0 * (qy * z - qz * y);
    let ty = 2.0 * (qz * x - qx * z);
    let tz = 2.0 * (qx * y - qy * x);
    [
        x + qw * tx + (qy * tz - qz * ty),
        y + qw * ty + (qz * tx - qx * tz),
        z + qw * tz + (qx * ty - qy * tx),
    ]
}

/// The turn of a camera standing along `direction` from its target, looking at it with the
/// world's up as its up (three.js's `lookAt`).
pub fn look_orientation(direction: [f64; 3]) -> Quaternion {
    let back = normalize(direction);
    let right = normalize(cross([0.0, 1.0, 0.0], back));
    let up = cross(back, right);
    let [m00, m10, m20] = right;
    let [m01, m11, m21] = up;
    let [m02, m12, m22] = back;
    let trace = m00 + m11 + m22;
    if trace > 0.0 {
        let s = 0.5 / (trace + 1.0).sqrt();
        return [(m21 - m12) * s, (m02 - m20) * s, (m10 - m01) * s, 0.25 / s];
    }
    if m00 > m11 && m00 > m22 {
        let s = 2.0 * (1.0 + m00 - m11 - m22).sqrt();
        return [0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s];
    }
    if m11 > m22 {
        let s = 2.0 * (1.0 + m11 - m00 - m22).sqrt();
        return [(m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s];
    }
    let s = 2.0 * (1.0 + m22 - m00 - m11).sqrt();
    [(m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s]
}

/// One end of an axis as the camera sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GizmoEnd {
    pub axis: Axis,
    pub positive: bool,
    /// Across and down the face from its middle, as a fraction of the reach (-1 to 1).
    pub x: f64,
    pub y: f64,
    /// How near the viewer: drawn later over one drawn before.
    pub depth: f64,
}

impl GizmoEnd {
    pub fn view(&self) -> SceneView {
        SceneView::of_end(self.axis, self.positive)
    }
}

/// The six ends as a camera turned by `q` sees them, farthest first.
pub fn gizmo_ends(q: Quaternion) -> Vec<GizmoEnd> {
    let inverse = [-q[0], -q[1], -q[2], q[3]];
    let mut ends = Vec::new();
    for axis in [Axis::X, Axis::Y, Axis::Z] {
        for positive in [true, false] {
            let s = if positive { 1.0 } else { -1.0 };
            let unit = match axis {
                Axis::X => [s, 0.0, 0.0],
                Axis::Y => [0.0, s, 0.0],
                Axis::Z => [0.0, 0.0, s],
            };
            let [x, y, z] = rotate(unit, inverse);
            ends.push(GizmoEnd {
                axis,
                positive,
                x,
                y: -y,
                depth: z,
            });
        }
    }
    ends.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    ends
}

/// The face's width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GizmoSize {
    Sm,
    #[default]
    Md,
}

impl GizmoSize {
    /// The face in cells: columns and rows.
    pub fn face(self) -> (u16, u16) {
        match self {
            GizmoSize::Sm => (7, 4),
            GizmoSize::Md => (9, 5),
        }
    }
}

/// The words the gizmo says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GizmoWords {
    pub label: String,
    /// Each view's word, in [`SceneView::ALL`]'s order.
    pub views: [String; 7],
}

impl Default for GizmoWords {
    fn default() -> GizmoWords {
        GizmoWords {
            label: "View axes".into(),
            views: ["Perspective", "Top", "Bottom", "Front", "Back", "Right", "Left"].map(String::from),
        }
    }
}

impl GizmoWords {
    /// A word by its message id's key (`axisGizmo.persp` is `persp`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        let key = id.strip_prefix("axisGizmo.").unwrap_or(id);
        if key == "label" {
            return Some(&self.label);
        }
        let k = SceneView::ALL.iter().position(|v| v.key() == key)?;
        Some(&self.views[k])
    }

    pub fn of(&self, view: SceneView) -> &str {
        let k = SceneView::ALL.iter().position(|&v| v == view).unwrap_or(0);
        &self.views[k]
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GizmoEvent {
    /// Not the gizmo's: Tab past the last end, Shift+Tab before the first.
    Ignored,
    Moved,
    Hovered,
    /// Look down this view's axis (`onViewChange`).
    Look(SceneView),
    /// The face dragged: the camera's new turn, the view off the axes (`persp`).
    Turn(Quaternion),
}

/// How far a drag across the face turns the camera round its target, a column at a time: 15
/// degrees, a whole turn in 24 columns.
pub const TURN_PER_COLUMN: f64 = std::f64::consts::PI / 12.0;

/// How far a drag up or down the face turns the camera over its target, a row at a time: a row is
/// about two columns tall, so 30 degrees.
pub const TURN_PER_ROW: f64 = std::f64::consts::PI / 6.0;

/// The turn `q` orbited round its target by `across` and `down` cells: the camera's direction from
/// the target turned about the world's up by `across` columns and toward the poles by `down` rows
/// (a drag down raises the camera, as an orbit's does), short of the poles, the world's up kept
/// up.
pub fn orbit(q: Quaternion, across: i32, down: i32) -> Quaternion {
    let [x, y, z] = rotate([0.0, 0.0, 1.0], q);
    let theta = x.atan2(z) - across as f64 * TURN_PER_COLUMN;
    let phi = (y.clamp(-1.0, 1.0).acos() - down as f64 * TURN_PER_ROW).clamp(0.01, std::f64::consts::PI - 0.01);
    look_orientation([phi.sin() * theta.sin(), phi.cos(), phi.sin() * theta.cos()])
}

/// An end by its axis and sign.
type End = (Axis, bool);

/// The focused end, the one under the pointer and where the ends landed: what lives between
/// frames.
#[derive(Debug, Clone, Default)]
pub struct GizmoState {
    /// Keyboard focus on an end, by its axis and sign.
    pub focus: Option<(Axis, bool)>,
    pub hover: Option<(Axis, bool)>,
    cells: Vec<((Axis, bool), Position)>,
    /// The face's cells as drawn.
    face: Rect,
    /// The end (or none) the main button went down on, and the turn it found there.
    held: Option<(Held<Option<End>>, Quaternion)>,
}

impl GizmoState {
    pub fn new() -> GizmoState {
        GizmoState::default()
    }

    pub fn focused(mut self, end: Option<(Axis, bool)>) -> GizmoState {
        self.focus = end;
        self
    }

    pub fn hovered(mut self, end: Option<(Axis, bool)>) -> GizmoState {
        self.hover = end;
        self
    }
}

/// The axis gizmo. Build it each frame with the view and the camera's turn; draw it with its
/// [`GizmoState`].
#[derive(Debug, Clone)]
pub struct AxisGizmo<'a> {
    look: &'a Look,
    view: SceneView,
    orientation: Option<Quaternion>,
    size: GizmoSize,
    hide_label: bool,
    words: GizmoWords,
}

impl<'a> AxisGizmo<'a> {
    pub fn new(look: &'a Look) -> AxisGizmo<'a> {
        AxisGizmo {
            look,
            view: SceneView::Persp,
            orientation: None,
            size: GizmoSize::Md,
            hide_label: false,
            words: GizmoWords::default(),
        }
    }

    /// The view named under it.
    pub fn view(mut self, view: SceneView) -> Self {
        self.view = view;
        self
    }

    /// The camera's turn; without it, the view's.
    pub fn orientation(mut self, q: Quaternion) -> Self {
        self.orientation = Some(q);
        self
    }

    pub fn size(mut self, size: GizmoSize) -> Self {
        self.size = size;
        self
    }

    pub fn hide_label(mut self, on: bool) -> Self {
        self.hide_label = on;
        self
    }

    pub fn words(mut self, words: GizmoWords) -> Self {
        self.words = words;
        self
    }

    /// The ends as drawn, farthest first.
    pub fn ends(&self) -> Vec<GizmoEnd> {
        gizmo_ends(
            self.orientation
                .unwrap_or_else(|| look_orientation(self.view.direction())),
        )
    }

    /// Its size in cells: the face, and the label's row unless hidden.
    /// The label keeps its size: a word wider than the face widens the gizmo, the face centered
    /// over it.
    pub fn size_cells(&self) -> (u16, u16) {
        let (w, h) = self.size.face();
        if self.hide_label {
            return (w, h);
        }
        (w.max(text::width(self.words.of(self.view)) as u16 + 2), h + 1)
    }

    /// Where each end stands on a face drawn at `face`.
    fn cell_of(&self, face: Rect, e: &GizmoEnd) -> Position {
        let (w, h) = (face.width as f64, face.height as f64);
        let reach = 26.0 / 35.0;
        let cx = face.x as f64 + (w - 1.0) / 2.0;
        let cy = face.y as f64 + (h - 1.0) / 2.0;
        let x = (cx + e.x * reach * (w - 1.0) / 2.0).round();
        let y = (cy + e.y * reach * (h - 1.0) / 2.0 + 0.0001).round();
        Position::new(x as u16, y as u16)
    }

    /// Whether a cell of a face `w` by `h` is on the disc.
    fn on_disc(w: u16, h: u16, x: u16, y: u16) -> bool {
        let (rx, ry) = (w as f64 / 2.0, h as f64 / 2.0);
        let dx = (x as f64 + 0.5 - rx) / rx;
        let dy = (y as f64 + 0.5 - ry) / ry;
        dx * dx + dy * dy <= 1.15
    }

    /// What the status line says: the focused end's view, else the one under the pointer.
    pub fn tip(&self, state: &GizmoState) -> Option<Tip> {
        let (axis, positive) = state.focus.or(state.hover)?;
        Some(Tip {
            words: self.words.of(SceneView::of_end(axis, positive)).to_string(),
            shortcut: None,
        })
    }

    /// Answer a key: Tab and Shift+Tab move through the ends farthest first (past the ends it is
    /// the app's); Enter or Space looks down the focused end's axis.
    pub fn handle(&self, state: &mut GizmoState, key: KeyPress) -> GizmoEvent {
        if key.alt || key.ctrl {
            return GizmoEvent::Ignored;
        }
        let order: Vec<(Axis, bool)> = self.ends().iter().map(|e| (e.axis, e.positive)).collect();
        let at = state.focus.and_then(|f| order.iter().position(|&o| o == f));
        match key.key {
            Key::Tab => match at {
                None => {
                    state.focus = order.first().copied();
                    GizmoEvent::Moved
                }
                Some(k) if k + 1 < order.len() => {
                    state.focus = Some(order[k + 1]);
                    GizmoEvent::Moved
                }
                _ => GizmoEvent::Ignored,
            },
            Key::BackTab => match at {
                Some(k) if k > 0 => {
                    state.focus = Some(order[k - 1]);
                    GizmoEvent::Moved
                }
                _ => GizmoEvent::Ignored,
            },
            _ if key.is_press() => match state.focus {
                Some((axis, positive)) => GizmoEvent::Look(SceneView::of_end(axis, positive)),
                None => GizmoEvent::Ignored,
            },
            _ => GizmoEvent::Ignored,
        }
    }

    /// The camera's turn the ends are drawn by.
    fn turn(&self) -> Quaternion {
        self.orientation
            .unwrap_or_else(|| look_orientation(self.view.direction()))
    }

    /// Whether `at` is on the face's disc as drawn last frame.
    fn on_face(state: &GizmoState, at: Position) -> bool {
        let f = state.face;
        f.contains(at) && AxisGizmo::on_disc(f.width, f.height, at.x - f.x, at.y - f.y)
    }

    /// A pointer event on the gizmo drawn last frame: an end pressed and let go on it looks down
    /// its axis; the face dragged turns the camera ([`GizmoEvent::Turn`]).
    pub fn pointer(&self, state: &mut GizmoState, p: Pointer) -> GizmoEvent {
        // The nearest end is drawn last: found first from the end.
        let under = state.cells.iter().rev().find(|(_, c)| *c == p.at).map(|&(e, _)| e);
        match p.kind {
            PointerKind::Drag => {
                let Some((held, q)) = state.held.as_mut() else {
                    return GizmoEvent::Ignored;
                };
                if !held.drag(&p) {
                    return GizmoEvent::Ignored;
                }
                let across = p.at.x as i32 - held.from.x as i32;
                let down = p.at.y as i32 - held.from.y as i32;
                GizmoEvent::Turn(orbit(*q, across, down))
            }
            PointerKind::Release => match state.held.take() {
                Some((held, _)) if !held.dragged && held.on.is_some() && held.on == under => {
                    let (axis, positive) = under.unwrap_or((Axis::X, true));
                    state.focus = Some((axis, positive));
                    GizmoEvent::Look(SceneView::of_end(axis, positive))
                }
                _ => GizmoEvent::Ignored,
            },
            PointerKind::Move if under != state.hover => {
                state.hover = under;
                GizmoEvent::Hovered
            }
            PointerKind::Press if under.is_some() || AxisGizmo::on_face(state, p.at) => {
                state.held = Some((Held::new(under, &p), self.turn()));
                GizmoEvent::Moved
            }
            _ => GizmoEvent::Ignored,
        }
    }
}

impl StatefulWidget for &AxisGizmo<'_> {
    type State = GizmoState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut GizmoState) {
        let area = area.intersection(buf.area);
        state.cells.clear();
        let (fw, fh) = self.size.face();
        if area.width < fw || area.height < fh {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let width = area.width.min(self.size_cells().0);
        let face = Rect::new(area.x + (width - fw) / 2, area.y, fw, fh);
        state.face = face;
        let ground = look
            .paint("axis-gizmo.base.rest.face", "ground")
            .unwrap_or_else(|| look.color("popover"));
        for y in 0..fh {
            for x in 0..fw {
                if AxisGizmo::on_disc(fw, fh, x, y) {
                    let cell = &mut buf[(face.x + x, face.y + y)];
                    cell.reset();
                    cell.set_bg(t(ground));
                }
            }
        }
        let center = Position::new(face.x + (fw - 1) / 2, face.y + (fh - 1) / 2);
        let ends = self.ends();
        // Each axis's line to its positive end, under every end.
        for e in ends.iter().filter(|e| e.positive) {
            let to = self.cell_of(face, e);
            let (dx, dy) = (to.x as i32 - center.x as i32, to.y as i32 - center.y as i32);
            let steps = dx.abs().max(dy.abs());
            let line = if dy == 0 {
                glyphs.rule
            } else if dx == 0 {
                match look.charset() {
                    Charset::Ascii => glyphs.box_ascii.down,
                    Charset::Unicode => glyphs.box_square.down,
                }
            } else if (dx > 0) == (dy < 0) {
                glyphs.line_rise
            } else {
                glyphs.line_fall
            };
            for k in 0..steps {
                let x = center.x as i32 + dx * k / steps.max(1);
                let y = center.y as i32 + dy * k / steps.max(1);
                if k == 0 && steps > 1 {
                    continue;
                }
                buf[(x as u16, y as u16)]
                    .set_symbol(line)
                    .set_fg(t(look.color(e.axis.color())));
            }
        }
        // The ends, farthest first.
        for e in &ends {
            let at = self.cell_of(face, e);
            let me = (e.axis, e.positive);
            let color = look.color(e.axis.color());
            let cell = &mut buf[(at.x, at.y)];
            if e.positive {
                let ink = look
                    .paint("axis-gizmo.base.rest.end", "ink")
                    .unwrap_or_else(|| look.color("on-fill"));
                let mut style = TextRole::Badge.style(look).fg(t(ink)).bg(t(color));
                if bare {
                    style = style.add_modifier(Modifier::BOLD);
                }
                cell.set_symbol(e.axis.letter()).set_style(style);
            } else {
                let glyph = if state.hover == Some(me) {
                    glyphs.status_dot
                } else {
                    glyphs.dot_hollow
                };
                cell.set_symbol(glyph).set_fg(t(color));
            }
            state.cells.push((me, at));
        }
        // Focus: the ring beside the focused end.
        if let Some(f) = state.focus
            && let Some(&(_, at)) = state.cells.iter().rev().find(|(e, _)| *e == f)
        {
            if bare {
                buf[(at.x, at.y)].modifier.insert(Modifier::REVERSED);
            } else {
                let ring = look
                    .ring("axis-gizmo.base.focus.end", "outline")
                    .unwrap_or_else(|| look.color("ring"));
                let rs = Style::new().fg(t(ring));
                if at.x > buf.area.x {
                    buf[(at.x - 1, at.y)].set_symbol(glyphs.ring_start).set_style(rs);
                }
                if at.x + 1 < buf.area.right() {
                    buf[(at.x + 1, at.y)].set_symbol(glyphs.ring_end).set_style(rs);
                }
            }
        }
        // The view's name under the face.
        if !self.hide_label && area.height > fh {
            let key = "axis-gizmo.base.rest.label";
            let lg = look.paint(key, "ground").unwrap_or_else(|| look.color("popover"));
            let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("border"));
            let ink = look.paint(key, "ink").unwrap_or_else(|| look.color("muted-foreground"));
            let room = width.saturating_sub(2) as usize;
            let words = text::truncate(self.words.of(self.view), room, glyphs.ellipsis);
            let w = text::width(&words) as u16 + 2;
            let x = area.x + width.saturating_sub(w) / 2;
            let y = face.bottom();
            let label = Rect::new(x, y, w, 1).intersection(area);
            buf.set_style(label, Style::new().bg(t(lg)));
            buf.set_string(x + 1, y, &words, TextRole::Help.style(look).fg(t(ink)).bg(t(lg)));
            let es = Style::new().fg(t(edge)).bg(t(lg));
            buf[(label.x, y)].set_symbol(glyphs.edge_start).set_style(es);
            buf[(label.right() - 1, y)].set_symbol(glyphs.edge_end).set_style(es);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sokkel_tui::Scheme;

    #[test]
    fn looking_down_an_axis_puts_its_end_in_the_middle() {
        // From the front, Z points at the viewer: its end nearest, X to the right, Y up.
        let ends = gizmo_ends(look_orientation(SceneView::Front.direction()));
        let z = ends.last().unwrap();
        assert_eq!((z.axis, z.positive), (Axis::Z, true));
        let x = ends.iter().find(|e| e.axis == Axis::X && e.positive).unwrap();
        assert!((x.x - 1.0).abs() < 1e-6 && x.y.abs() < 1e-6);
        let y = ends.iter().find(|e| e.axis == Axis::Y && e.positive).unwrap();
        assert!((y.y + 1.0).abs() < 1e-6);
    }

    #[test]
    fn tab_runs_farthest_first_and_enter_looks() {
        let look = Look::new("tidevann", Scheme::Dark).unwrap();
        let g = AxisGizmo::new(&look);
        let mut st = GizmoState::new();
        assert_eq!(g.handle(&mut st, KeyPress::new(Key::Tab)), GizmoEvent::Moved);
        let first = g.ends()[0];
        assert_eq!(st.focus, Some((first.axis, first.positive)));
        for _ in 0..5 {
            assert_eq!(g.handle(&mut st, KeyPress::new(Key::Tab)), GizmoEvent::Moved);
        }
        assert_eq!(g.handle(&mut st, KeyPress::new(Key::Tab)), GizmoEvent::Ignored);
        let last = g.ends()[5];
        assert_eq!(
            g.handle(&mut st, KeyPress::new(Key::Enter)),
            GizmoEvent::Look(last.view())
        );
    }

    #[test]
    fn a_press_on_an_end_looks_down_it() {
        let look = Look::new("tidevann", Scheme::Dark).unwrap();
        let g = AxisGizmo::new(&look).view(SceneView::Front);
        let mut st = GizmoState::new();
        let mut buf = Buffer::empty(Rect::new(0, 0, 9, 6));
        g.render(buf.area, &mut buf, &mut st);
        // From the front, X stands right of the middle.
        let (_, at) = *st.cells.iter().find(|(e, _)| *e == (Axis::X, true)).unwrap();
        assert_eq!(buf[(at.x, at.y)].symbol(), "X");
        assert_eq!(at.y, 2);
        assert!(at.x > 4);
        let press = Pointer::new(PointerKind::Press, at);
        assert_eq!(
            g.pointer(&mut st, press),
            GizmoEvent::Moved,
            "pressed, it waits for the let go"
        );
        let release = Pointer::new(PointerKind::Release, at);
        assert_eq!(g.pointer(&mut st, release), GizmoEvent::Look(SceneView::Right));
        assert_eq!(buf[(3, 5)].symbol(), "r");
    }

    #[test]
    fn a_drag_on_the_face_turns_the_camera() {
        let look = Look::new("tidevann", Scheme::Dark).unwrap();
        let g = AxisGizmo::new(&look).view(SceneView::Front);
        let mut st = GizmoState::new();
        let mut buf = Buffer::empty(Rect::new(0, 0, 9, 6));
        g.render(buf.area, &mut buf, &mut st);
        let (_, x_end) = *st.cells.iter().find(|(e, _)| *e == (Axis::X, true)).unwrap();
        let at = |kind, x, y| Pointer::new(kind, Position::new(x, y));
        assert_eq!(
            g.pointer(&mut st, at(PointerKind::Press, x_end.x, x_end.y)),
            GizmoEvent::Moved
        );
        assert_eq!(
            g.pointer(&mut st, at(PointerKind::Drag, x_end.x, x_end.y)),
            GizmoEvent::Ignored,
            "on its cell it is still a press"
        );
        // Six columns left: the camera goes 90 degrees round to the right, looking down -X.
        let GizmoEvent::Turn(q) = g.pointer(&mut st, at(PointerKind::Drag, x_end.x - 6, x_end.y)) else {
            panic!()
        };
        let [x, y, z] = rotate([0.0, 0.0, 1.0], q);
        assert!(
            (x - 1.0).abs() < 1e-9 && y.abs() < 1e-9 && z.abs() < 1e-9,
            "{x} {y} {z}"
        );
        assert_eq!(
            g.pointer(&mut st, at(PointerKind::Release, x_end.x - 6, x_end.y)),
            GizmoEvent::Ignored,
            "a drag let go does not look"
        );
        // Three rows down from the middle: over the top, short of the pole, the up kept up.
        let mid = Position::new(4, 2);
        g.pointer(&mut st, at(PointerKind::Press, mid.x, mid.y));
        let GizmoEvent::Turn(q) = g.pointer(&mut st, at(PointerKind::Drag, mid.x, mid.y + 3)) else {
            panic!()
        };
        let [_, y, _] = rotate([0.0, 0.0, 1.0], q);
        assert!(y > 0.99 && y < 1.0, "{y}");
        // Off the face, a press is not the gizmo's.
        assert_eq!(g.pointer(&mut st, at(PointerKind::Press, 0, 0)), GizmoEvent::Ignored);
    }

    #[test]
    fn words_by_id() {
        let w = GizmoWords::default();
        assert_eq!(w.by_id("axisGizmo.persp"), Some("Perspective"));
        assert_eq!(w.by_id("axisGizmo.label"), Some("View axes"));
    }
}

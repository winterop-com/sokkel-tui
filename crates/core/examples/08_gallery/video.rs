//! The video sheet: the detection timeline, the camera control, the detection overlay and the
//! video follow over a plain stand-in for the app's picture (sokkel-tui draws no picture), the
//! camera wall and the detection gallery. Tidevann's cameras watch its harbor, Juniper yard and
//! Larkspur dock.

use ratatui::{Frame, layout::Rect, style::Style, widgets::StatefulWidget};
use sokkel_tui::detections::{self, Share};
use sokkel_tui::{
    Affiliation, Camera, CameraControl, CameraControlState, CameraFocus, CameraHeld, CameraPreset, CameraState,
    CameraWall, CameraWallState, Detection, DetectionGallery, DetectionOverlay, DetectionSpan, DetectionTimeline,
    DetectionTimelineState, GalleryState, Look, MarkLook, OverlayState, Picture, Sample, Sighting, TextRole,
    VideoFollow, VideoFollowState, WallMin,
};

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        let room = f.area().right().saturating_sub(x) as usize;
        f.buffer_mut().set_stringn(x, y, words, room, style);
    }
}

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

/// The app's picture, as a plain stand-in: a sky on `terminal-bar` over a quay on `terminal`, a
/// faint dot every few shares, all placed by the picture's shares so a followed view comes in on
/// it.
fn stand_in(f: &mut Frame, look: &Look, p: Picture) {
    let r = p.cells.intersection(f.area());
    let buf = f.buffer_mut();
    let sky = Style::new().bg(look.token("terminal-bar"));
    let quay = Style::new().bg(look.token("terminal"));
    let dot = look.glyphs().dot;
    let faint = look.token("terminal-faint");
    let (w, h) = (p.cells.width.max(1) as f64, p.cells.height.max(1) as f64);
    let share_x = |x: u16| p.view.x + (x - p.cells.x) as f64 / w * p.view.w;
    let share_y = |y: u16| p.view.y + (y - p.cells.y) as f64 / h * p.view.h;
    // A grid line of the quay crosses a cell: twelve across, six down.
    let crosses = |a: f64, b: f64, n: f64| (a * n).floor() != (b * n).floor();
    for y in r.y..r.bottom() {
        let (sy0, sy1) = (share_y(y), share_y(y + 1));
        for x in r.x..r.right() {
            let (sx0, sx1) = (share_x(x), share_x(x + 1));
            let cell = &mut buf[(x, y)];
            cell.set_symbol(" ");
            let land = (sy0 + sy1) / 2.0 >= 0.42;
            cell.set_style(if land { quay } else { sky });
            if land && crosses(sx0, sx1, 12.0) && crosses(sy0, sy1, 6.0) {
                cell.set_symbol(dot).set_fg(faint);
            }
        }
    }
}

/// What the finder saw on the harbor camera, about twelve seconds in.
fn harbor() -> Vec<Detection> {
    // Every half second for ten seconds from t0, moving dx a sample.
    let walk = |t0: f64, x: f64, y: f64, w: f64, h: f64, dx: f64, c: f64| {
        (0..20).map(move |k| Sample::new(t0 + k as f64 * 0.5, x + dx * k as f64, y, w, h).confidence(c))
    };
    vec![
        Detection::new("p-23")
            .label("person")
            .samples(walk(6.0, 0.22, 0.38, 0.07, 0.3, 0.006, 0.92).chain(walk(40.0, 0.4, 0.4, 0.07, 0.3, 0.0, 0.88))),
        Detection::new("v-7")
            .label("vehicle")
            .affiliation(Affiliation::Neutral)
            .samples(walk(5.0, 0.5, 0.58, 0.16, 0.14, 0.004, 0.81).chain(walk(70.0, 0.5, 0.5, 0.2, 0.22, 0.01, 0.77))),
        Detection::new("s-4")
            .label("vessel")
            .affiliation(Affiliation::Unknown)
            .samples(walk(3.0, 0.04, 0.12, 0.17, 0.14, 0.0, 0.67).chain(walk(90.0, 0.1, 0.12, 0.17, 0.14, 0.0, 0.7))),
        Detection::new("p-31")
            .label("person")
            .affiliation(Affiliation::Hostile)
            .samples(walk(10.0, 0.86, 0.46, 0.02, 0.06, 0.0, 0.58)),
    ]
}

const NOW: f64 = 12.0;

fn timeline(f: &mut Frame, look: &Look, x: u16, y: u16, w: u16) -> u16 {
    heading(f, look, x, y, "DetectionTimeline");
    note(
        f,
        look,
        x,
        y + 1,
        "the alerts lane first, a lane per kind, the playhead at 0:12, a span focused",
    );
    let found = harbor();
    // The hostile person calls for a look: its span stands on the alerts lane.
    let mut spans = detections::spans(&found, detections::HOLD, detections::GAP);
    for s in &mut spans {
        s.alert = s.id == "p-31";
    }
    spans.push(DetectionSpan::new("v-9", 96.0, 104.0).label("vehicle").alert(true));
    let tl = DetectionTimeline::new(look, &spans, 120.0).time(NOW).seeks(true);
    let mut st = DetectionTimelineState::default().focused(3);
    let h = tl.height();
    tl.render(Rect::new(x, y + 3, w, h), f.buffer_mut(), &mut st);
    if let Some(tip) = tl.tip(&st) {
        note(f, look, x, y + 3 + h, &format!("focus says: {tip}"));
    }
    h + 5
}

fn controls(f: &mut Frame, look: &Look, x: u16, y: u16, w: u16) -> u16 {
    heading(f, look, x, y, "CameraControl");
    let presets = || {
        [
            CameraPreset::new("gate", "Gate"),
            CameraPreset::new("quay", "Quay"),
            CameraPreset::new("ramp", "Ferry ramp"),
        ]
    };
    let col = ((w - 4) / 3).max(17);
    let cases: [(&str, CameraControl, CameraControlState); 3] = [
        (
            "rest, at Quay",
            CameraControl::new(look).presets(presets()).preset("quay"),
            CameraControlState::default(),
        ),
        (
            "pad focused, held",
            CameraControl::new(look).presets(presets()).preset("gate"),
            CameraControlState::default()
                .focused(CameraFocus::Pad)
                .holding(CameraHeld::Move { pan: -1, tilt: -1 }),
        ),
        (
            "disabled",
            CameraControl::new(look).presets(presets()).disabled(true),
            CameraControlState::default(),
        ),
    ];
    let mut tall = 0;
    for (k, (name, part, mut st)) in cases.into_iter().enumerate() {
        let cx = x + k as u16 * (col + 2);
        note(f, look, cx, y + 2, name);
        let h = part.height(col);
        (&part).render(Rect::new(cx + 1, y + 3, col - 1, h), f.buffer_mut(), &mut st);
        tall = tall.max(h);
    }
    tall + 5
}

fn overlays(f: &mut Frame, look: &Look, x: u16, y: u16, w: u16) -> u16 {
    heading(f, look, x, y, "DetectionOverlay");
    note(
        f,
        look,
        x,
        y + 1,
        "over the app's picture, a tag focused | brackets, no picture, p-23 selected",
    );
    let pw = (w - 2) / 2;
    let ph = sokkel_tui::cells::picture_rows(pw, 16.0, 9.0);
    let found = harbor();
    let a = Rect::new(x, y + 3, pw, ph);
    stand_in(
        f,
        look,
        Picture {
            cells: a,
            view: Share::WHOLE,
        },
    );
    let over = DetectionOverlay::new(look, &found, NOW).ids(true).selects(true);
    let mut st = OverlayState::default().focused(1);
    over.render(a, f.buffer_mut(), &mut st);
    let b = Rect::new(x + pw + 2, y + 3, pw, ph);
    let over = DetectionOverlay::new(look, &found, NOW)
        .mark_look(MarkLook::Brackets)
        .picture(false)
        .selected("p-23");
    over.render(b, f.buffer_mut(), &mut OverlayState::default());
    ph + 4
}

fn follows(f: &mut Frame, look: &Look, x: u16, y: u16, w: u16) -> u16 {
    heading(f, look, x, y, "VideoFollow");
    note(
        f,
        look,
        x,
        y + 1,
        "the view is handed to the app, the marks scaled to it | lost, held",
    );
    let pw = (w - 2) / 2;
    let ph = sokkel_tui::cells::picture_rows(pw, 16.0, 9.0);
    let found = harbor();
    for (k, (who, time)) in [(1usize, NOW), (0usize, 30.0)].into_iter().enumerate() {
        let area = Rect::new(x + k as u16 * (pw + 2), y + 3, pw, ph);
        let follow = VideoFollow::new(look, &found[who], time);
        let mut st = VideoFollowState::default().focused(k == 1);
        let pic = follow.picture(&st, area);
        stand_in(f, look, pic);
        let over = DetectionOverlay::new(look, &found, time).view(pic.view);
        over.render(area, f.buffer_mut(), &mut OverlayState::default());
        follow.render(area, f.buffer_mut(), &mut st);
    }
    ph + 4
}

fn wall(f: &mut Frame, look: &Look, x: u16, y: u16, w: u16) -> u16 {
    heading(f, look, x, y, "CameraWall");
    note(
        f,
        look,
        x,
        y + 1,
        "Harbor gate large (from 80 columns), Juniper yard alert, Ferry ramp focused, the pointer over Quay north",
    );
    let cams = [
        Camera::new("gate", "Harbor gate", CameraState::Live).detections(3),
        Camera::new("yard", "Juniper yard", CameraState::Recording)
            .detections(1)
            .alert(true),
        Camera::new("dock", "Larkspur dock", CameraState::Offline),
        Camera::new("quay", "Quay north", CameraState::Connecting).picture(false),
        Camera::new("ramp", "Ferry ramp", CameraState::Live),
        Camera::new("pier", "Fuel pier", CameraState::Asleep),
    ];
    let part = CameraWall::new(look, &cams)
        .focused("gate")
        .focus_change(true)
        .min(WallMin::Xs)
        .elapsed_ms(300);
    let mut st = CameraWallState::default().focused(4).hovered(3);
    let h = part.height(w);
    let area = Rect::new(x, y + 3, w, h);
    for (_, pic) in part.pictures(area, &st) {
        stand_in(f, look, pic);
    }
    part.render(area, f.buffer_mut(), &mut st);
    if let Some(tip) = part.tip(&st) {
        note(f, look, x, y + 3 + h, &format!("focus says: {tip}"));
    }
    h + 5
}

fn gallery(f: &mut Frame, look: &Look, x: u16, y: u16, w: u16) -> u16 {
    heading(f, look, x, y, "DetectionGallery");
    note(
        f,
        look,
        x,
        y + 1,
        "the crops are the app's; v-7 picked, the vessel an alert and focused, the pointer over v-12",
    );
    let sightings = [
        Sighting::new("p-23", "Harbor gate", "14:02:04")
            .label("person")
            .bbox(Share::new(0.3, 0.38, 0.07, 0.3))
            .confidence(0.92),
        Sighting::new("v-7", "Harbor gate", "14:02:09")
            .label("vehicle")
            .affiliation(Affiliation::Neutral)
            .bbox(Share::new(0.52, 0.56, 0.26, 0.26))
            .confidence(0.81),
        Sighting::new("s-4", "Larkspur dock", "13:58:40")
            .label("vessel")
            .affiliation(Affiliation::Unknown)
            .bbox(Share::new(0.04, 0.12, 0.17, 0.14))
            .confidence(0.67)
            .alert(true),
        Sighting::new("p-31", "Juniper yard", "13:41:12")
            .label("person")
            .affiliation(Affiliation::Hostile)
            .confidence(0.58)
            .picture(false),
        Sighting::new("v-12", "Quay north", "13:40:55")
            .label("vehicle")
            .affiliation(Affiliation::Friend)
            .confidence(0.74),
    ];
    let part = DetectionGallery::new(look, &sightings).selected("v-7").selects(true);
    let mut st = GalleryState::default().focused(2).hovered(4);
    let h = part.height(w);
    let area = Rect::new(x, y + 3, w, h);
    for (_, pic) in part.pictures(area) {
        stand_in(f, look, pic);
    }
    part.render(area, f.buffer_mut(), &mut st);
    if let Some(tip) = part.tip(&st) {
        note(f, look, x, y + 3 + h, &format!("focus says: {tip}"));
    }
    h + 5
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x = area.x + 2;
    let w = area.width.saturating_sub(4);
    let mut y = area.y + 1;
    y += timeline(f, look, x, y, w);
    y += controls(f, look, x, y, w);
    y += overlays(f, look, x, y, w);
    y += follows(f, look, x, y, w);
    y += wall(f, look, x, y, w);
    gallery(f, look, x, y, w);
}

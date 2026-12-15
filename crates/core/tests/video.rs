//! The video parts (proposal c10, decided in sokkel-design bff250b): the detection timeline, the
//! camera control, the detection overlay, the video follow, the camera wall and the detection
//! gallery, each over or around the app's own picture.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier};
use ratatui::widgets::StatefulWidget;
use sokkel_tui::cells::{PX_PER_ROW, contract_px_per_row, picture_rows};
use sokkel_tui::detections::{self, Share, crop_around, follow_region, time_words};
use sokkel_tui::text;
use sokkel_tui::{
    Affiliation, Camera, CameraControl, CameraControlState, CameraControlWords, CameraEvent, CameraFact, CameraFocus,
    CameraHeld, CameraPreset, CameraState, CameraWall, CameraWallEvent, CameraWallState, CameraWallWords, Charset,
    Depth, Detection, DetectionGallery, DetectionGalleryWords, DetectionOverlay, DetectionOverlayWords, DetectionSpan,
    DetectionTimeline, DetectionTimelineEvent, DetectionTimelineFocus, DetectionTimelineState, DetectionTimelineWords,
    GalleryEvent, GalleryState, Key, KeyPress, Look, MarkLook, OverlayEvent, OverlayState, Pointer, PointerKind, Rgba,
    Sample, Scheme, Sighting, VideoFollow, VideoFollowEvent, VideoFollowState, VideoFollowWords, WallMin, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

fn at(kind: PointerKind, x: u16, y: u16) -> Pointer {
    Pointer::new(kind, Position::new(x, y))
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn person() -> Detection {
    Detection::new("p-23").label("person").samples(
        (0..6).map(|k| Sample::new(10.0 + k as f64 * 0.5, 0.2 + k as f64 * 0.02, 0.3, 0.2, 0.4).confidence(0.92)),
    )
}

fn vehicle() -> Detection {
    Detection::new("v-7")
        .label("vehicle")
        .affiliation(Affiliation::Neutral)
        .samples([
            Sample::new(10.0, 0.6, 0.5, 0.3, 0.4).confidence(0.81),
            Sample::new(11.0, 0.6, 0.5, 0.3, 0.4).confidence(0.81),
        ])
}

#[test]
fn a_picture_takes_its_rows_by_the_cells_shape() {
    assert_eq!(contract_px_per_row(), PX_PER_ROW, "cells.pxPerRow");
    assert_eq!(picture_rows(32, 16.0, 9.0), 9, "16:9 is round(w * 9 / 32)");
    assert_eq!(picture_rows(40, 16.0, 9.0), 11, "11.25 rounds to 11");
    assert_eq!(picture_rows(30, 16.0, 9.0), 8, "8.4375 rounds to 8");
    assert_eq!(picture_rows(16, 1.0, 1.0), 8, "a square is round(w / 2)");
    assert_eq!(picture_rows(17, 1.0, 1.0), 9, "halves round up");
}

#[test]
fn a_detection_glides_holds_and_goes() {
    let d = person();
    assert!(d.at(9.9, 0.5, 1.0).is_none(), "nowhere before its first sample");
    let mid = d.at(10.25, 0.5, 1.0).unwrap();
    assert!((mid.bbox.x - 0.21).abs() < 1e-9, "glides between samples");
    assert!(d.at(12.9, 0.5, 1.0).is_some(), "held after its last");
    assert!(d.at(13.1, 0.5, 1.0).is_none(), "gone once the hold is over");
    let spans = detections::spans(&[person(), vehicle()], 0.5, 1.0);
    assert_eq!(spans.len(), 2);
    assert_eq!((spans[0].start, spans[0].end), (10.0, 13.0));
    assert_eq!(time_words(4.0), "0:04");
    assert_eq!(time_words(3725.0), "1:02:05");
    assert_eq!(detections::percent(0.915), "92%");
}

#[test]
fn a_crop_and_a_followed_view_stay_inside_the_picture() {
    let b = Share::new(0.9, 0.1, 0.05, 0.1);
    let c = crop_around(b, 16.0 / 9.0, 1.4);
    assert!((c.h - 0.14).abs() < 1e-9, "1.4 times the larger side");
    assert!(c.x + c.w <= 1.0 + 1e-9 && c.x >= 0.0, "kept inside: {c:?}");
    let v = follow_region(Share::new(0.5, 0.5, 0.01, 0.01), 3.0);
    assert!((v.w - 0.2).abs() < 1e-9, "never closer than a fifth");
    let whole = follow_region(Share::new(0.0, 0.0, 0.6, 0.6), 3.0);
    assert_eq!(whole, Share::WHOLE, "never more than all of it");
}

#[test]
fn the_new_glyphs_come_from_glyphs_json() {
    let g = Charset::Unicode.glyphs();
    assert_eq!(g.diagonals, ["↖", "↗", "↙", "↘"]);
    assert_eq!((g.arrow_left, g.arrow_right, g.house), ("←", "→", "⌂"));
    assert_eq!((g.zoom_in, g.zoom_out, g.crosshair), ("+", "−", "⌖"));
    assert_eq!(
        (g.scan_eye, g.maximize_2, g.minimize_2, g.video_off),
        ("◉", "⤢", "⤡", "⊘")
    );
    assert_eq!(g.box_heavy.top_start, "┏");
    assert_eq!(g.moon, "☾");
    let a = Charset::Ascii.glyphs();
    assert_eq!(a.moon, "z");
    assert_eq!(a.diagonals, ["\\", "/", "/", "\\"]);
    assert_eq!(a.box_heavy.top_start, "+", "heavy takes ascii's in ASCII");
}

#[test]
fn every_word_answers_by_its_message_id() {
    assert_eq!(
        DetectionTimelineWords::default().by_id("detectionTimeline.alerts"),
        Some("Alerts")
    );
    assert_eq!(
        CameraControlWords::default().by_id("cameraControl.downRight"),
        Some("Down and right")
    );
    assert_eq!(
        DetectionOverlayWords::default().by_id("detectionOverlay.detections"),
        Some("Detections")
    );
    assert_eq!(
        VideoFollowWords::default().by_id("videoFollow.release"),
        Some("Stop following")
    );
    assert_eq!(
        CameraWallWords::default().by_id("cameraWall.wake"),
        Some("View {name} live")
    );
    assert_eq!(CameraWallWords::default().detections.say(1), "1 detection");
    assert_eq!(CameraWallWords::default().detections.say(3), "3 detections");
    assert_eq!(
        DetectionGalleryWords::default().by_id("detectionGallery.open"),
        Some("Go to {name} at {when}")
    );
}

fn spans() -> Vec<DetectionSpan> {
    vec![
        DetectionSpan::new("p-23", 4.0, 10.0).label("person"),
        DetectionSpan::new("v-7", 30.0, 60.0)
            .label("vehicle")
            .affiliation(Affiliation::Neutral),
        DetectionSpan::new("p-31", 50.0, 50.5).label("person").alert(true),
    ]
}

#[test]
fn the_timeline_lays_its_lanes_alerts_first() {
    let look = look();
    let s = spans();
    let tl = DetectionTimeline::new(&look, &s, 100.0).time(40.0).seeks(true);
    assert_eq!(tl.height(), 4, "three lanes and the axis");
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 4));
    let mut st = DetectionTimelineState::default();
    tl.render(buf.area, &mut buf, &mut st);
    assert!(row(&buf, 0).starts_with("Alerts "), "{}", row(&buf, 0));
    assert!(row(&buf, 1).starts_with("person "));
    assert!(row(&buf, 2).starts_with("vehicle"));
    assert!(row(&buf, 3).contains("0:00"), "the axis: {}", row(&buf, 3));
    // Names 7 wide, a column, the track from column 8, 52 wide.
    let track_x = 8u16;
    let vehicle = look.terminal(look.color("track-neutral"));
    assert_eq!(
        buf[(track_x + 52 * 30 / 100, 2)].bg,
        vehicle,
        "the span in its track color"
    );
    assert_eq!(
        buf[(track_x + 52 * 50 / 100, 0)].bg,
        look.terminal(look.color("critical"))
    );
    let head = track_x + (0.4f64 * 52.0).floor() as u16;
    assert_eq!(buf[(head, 1)].symbol(), look.glyphs().scroll_track, "the playhead");
    // A span half a second long still takes a column.
    let (_, w) = tl.span_columns(Rect::new(0, 0, 52, 1), &s[2]);
    assert_eq!(w, 1);
}

#[test]
fn the_timeline_seeks_by_tab_enter_and_press() {
    let look = look();
    let s = spans();
    let tl = DetectionTimeline::new(&look, &s, 100.0).seeks(true);
    let mut st = DetectionTimelineState::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 4));
    tl.render(buf.area, &mut buf, &mut st);
    assert_eq!(tl.handle(&mut st, key(Key::Tab)), DetectionTimelineEvent::Moved);
    assert_eq!(st.focus, DetectionTimelineFocus::Playhead, "the playhead first");
    assert_eq!(tl.handle(&mut st, key(Key::Tab)), DetectionTimelineEvent::Moved);
    assert_eq!(
        tl.handle(&mut st, key(Key::Enter)),
        DetectionTimelineEvent::Seek(50.0),
        "then the alert"
    );
    assert_eq!(tl.tip(&st).as_deref(), Some("Go to person p-31 at 0:50"));
    tl.handle(&mut st, key(Key::Tab));
    assert_eq!(tl.handle(&mut st, key(Key::Enter)), DetectionTimelineEvent::Seek(4.0));
    tl.handle(&mut st, key(Key::Tab));
    assert_eq!(
        tl.handle(&mut st, key(Key::Tab)),
        DetectionTimelineEvent::Ignored,
        "past the last"
    );
    // A press on the bare lane seeks to that column's moment, and the playhead takes focus.
    match tl.pointer(&mut st, at(PointerKind::Press, 8 + 26, 1)) {
        DetectionTimelineEvent::Seek(t) => assert!((t - 50.0).abs() < 0.01, "{t}"),
        e => panic!("{e:?}"),
    }
    assert_eq!(st.focus, DetectionTimelineFocus::Playhead);
    // Without seeking, the keys are the app's.
    let quiet = DetectionTimeline::new(&look, &s, 100.0);
    assert_eq!(
        quiet.handle(&mut DetectionTimelineState::default(), key(Key::Tab)),
        DetectionTimelineEvent::Ignored
    );
}

#[test]
fn the_timeline_rings_a_focused_span_beside_it() {
    let look = look();
    let s = spans();
    let tl = DetectionTimeline::new(&look, &s, 100.0).seeks(true);
    let mut st = DetectionTimelineState::default().focused(DetectionTimelineFocus::Span(2));
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 4));
    tl.render(buf.area, &mut buf, &mut st);
    let (x, w) = tl.span_columns(Rect::new(8, 2, 52, 1), &s[1]);
    assert_eq!(buf[(x - 1, 2)].symbol(), look.glyphs().ring_start);
    assert_eq!(buf[(x + w, 2)].symbol(), look.glyphs().ring_end);
    let bare = look.clone().with_depth(Depth::None);
    let tl = DetectionTimeline::new(&bare, &s, 100.0).seeks(true);
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 4));
    tl.render(buf.area, &mut buf, &mut st);
    assert_eq!(
        buf[(x, 2)].symbol(),
        bare.glyphs().swatch,
        "without color a span is the swatch"
    );
    assert!(buf[(x, 2)].modifier.contains(Modifier::REVERSED) || buf[(x - 1, 2)].symbol() == bare.glyphs().ring_start);
}

#[test]
fn the_playhead_is_a_slider_the_keys_move() {
    let look = look();
    let s = spans();
    let seek = |tl: &DetectionTimeline, st: &mut DetectionTimelineState, k: KeyPress| match tl.handle(st, k) {
        DetectionTimelineEvent::Seek(t) => t,
        e => panic!("{e:?}"),
    };
    let tl = DetectionTimeline::new(&look, &s, 100.0).time(40.0).seeks(true);
    let mut st = DetectionTimelineState::default().focused(DetectionTimelineFocus::Playhead);
    assert_eq!(seek(&tl, &mut st, key(Key::Right)), 41.0, "a step, a second by default");
    assert_eq!(seek(&tl, &mut st, key(Key::Up)), 41.0);
    assert_eq!(seek(&tl, &mut st, key(Key::Left)), 39.0);
    assert_eq!(seek(&tl, &mut st, key(Key::Down)), 39.0);
    assert_eq!(tl.tick_step(), 30.0);
    assert_eq!(
        seek(&tl, &mut st, KeyPress::shift(Key::Right)),
        70.0,
        "Shift, a tick of the axis"
    );
    assert_eq!(seek(&tl, &mut st, key(Key::PageUp)), 50.0, "ten steps");
    assert_eq!(seek(&tl, &mut st, key(Key::PageDown)), 30.0);
    assert_eq!(seek(&tl, &mut st, key(Key::Home)), 0.0);
    assert_eq!(seek(&tl, &mut st, key(Key::End)), 100.0);
    assert_eq!(tl.tip(&st).as_deref(), Some("Time shown: 0:40"));
    // Held inside the video, and by its own step.
    let near = DetectionTimeline::new(&look, &s, 100.0)
        .time(98.0)
        .step(5.0)
        .seeks(true);
    assert_eq!(seek(&near, &mut st, key(Key::Right)), 100.0);
    assert_eq!(seek(&near, &mut st, key(Key::PageDown)), 48.0);
    assert_eq!(
        near.handle(&mut st, key(Key::Enter)),
        DetectionTimelineEvent::Ignored,
        "Enter is a span's"
    );
    // Its column in reverse video in each lane's row while it has focus.
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 4));
    tl.render(buf.area, &mut buf, &mut st);
    let head = 8 + (0.4f64 * 52.0).floor() as u16;
    for y in 0..3 {
        assert!(buf[(head, y)].modifier.contains(Modifier::REVERSED), "row {y}");
        assert_eq!(buf[(head, y)].symbol(), look.glyphs().scroll_track);
    }
    assert!(!buf[(head + 1, 1)].modifier.contains(Modifier::REVERSED));
    // Without seeking the keys are the app's.
    let quiet = DetectionTimeline::new(&look, &s, 100.0).time(40.0);
    assert_eq!(quiet.handle(&mut st, key(Key::Right)), DetectionTimelineEvent::Ignored);
    assert_eq!(
        DetectionTimelineWords::default().by_id("detectionTimeline.position"),
        Some("Time shown")
    );
}

#[test]
fn the_camera_pad_is_thirteen_columns_and_the_zoom_beside_it() {
    let look = look();
    let cc = CameraControl::new(&look).presets([CameraPreset::new("gate", "Gate"), CameraPreset::new("quay", "Quay")]);
    assert_eq!(cc.width(), 17);
    assert_eq!(cc.height(17), 5, "the pad's three, a blank row, the presets");
    let mut buf = Buffer::empty(Rect::new(0, 0, 20, 5));
    let mut st = CameraControlState::default();
    (&cc).render(buf.area, &mut buf, &mut st);
    let g = look.glyphs();
    assert_eq!(buf[(2, 0)].symbol(), g.diagonals[0]);
    assert_eq!(buf[(6, 1)].symbol(), g.house);
    assert_eq!(buf[(10, 2)].symbol(), g.diagonals[3]);
    assert_eq!(buf[(15, 0)].symbol(), g.zoom_in);
    assert_eq!(buf[(15, 1)].symbol(), g.zoom_out);
    assert!(row(&buf, 4).contains("Gate") && row(&buf, 4).contains("Quay"));
    let pad = look.terminal(look.paint("camera-control.base.rest.pad", "ground").unwrap());
    assert_eq!(buf[(0, 0)].bg, pad, "padded a column on the pad's ground");
}

#[test]
fn a_held_key_moves_until_its_presses_stop() {
    let look = look();
    let cc = CameraControl::new(&look);
    let mut st = CameraControlState::default().focused(CameraFocus::Pad);
    assert_eq!(cc.handle(&mut st, key(Key::Up)), CameraEvent::Move { pan: 0, tilt: -1 });
    assert_eq!(st.held(), Some(CameraHeld::Move { pan: 0, tilt: -1 }));
    assert_eq!(cc.advance(&mut st, 300), CameraEvent::Ignored);
    // The terminal's repeat keeps it held.
    cc.handle(&mut st, key(Key::Up));
    assert_eq!(cc.advance(&mut st, 300), CameraEvent::Ignored);
    assert_eq!(
        cc.advance(&mut st, 200),
        CameraEvent::MoveEnd,
        "500 ms after the last press"
    );
    assert_eq!(st.held(), None);
    // Where the terminal reports the release, it stops at once.
    cc.handle(&mut st, key(Key::Left));
    assert_eq!(
        cc.release(&mut st, Key::Right),
        CameraEvent::Ignored,
        "another key's release"
    );
    assert_eq!(cc.release(&mut st, Key::Left), CameraEvent::MoveEnd);
    // A zoom from the keyboard, by Enter.
    st.focus = CameraFocus::ZoomOut;
    assert_eq!(cc.handle(&mut st, key(Key::Enter)), CameraEvent::Zoom(-1));
    assert_eq!(cc.advance(&mut st, 600), CameraEvent::Zoom(0));
}

#[test]
fn home_on_the_pad_sends_the_camera_home_and_space_held_zooms() {
    let look = look();
    let cc = CameraControl::new(&look);
    let mut st = CameraControlState::default().focused(CameraFocus::Pad);
    assert_eq!(cc.handle(&mut st, key(Key::Home)), CameraEvent::Home);
    assert_eq!(st.held(), None, "Home holds nothing");
    // Space held on a zoom button zooms while its presses keep coming, and stops at its release.
    st.focus = CameraFocus::ZoomIn;
    let space = key(Key::Char(' '));
    assert_eq!(cc.handle(&mut st, space), CameraEvent::Zoom(1));
    for _ in 0..4 {
        assert_eq!(cc.advance(&mut st, 300), CameraEvent::Ignored);
        assert_eq!(cc.handle(&mut st, space), CameraEvent::Zoom(1), "the terminal's repeat");
    }
    assert_eq!(st.held(), Some(CameraHeld::Zoom(1)));
    assert_eq!(cc.release(&mut st, Key::Enter), CameraEvent::Ignored);
    assert_eq!(cc.release(&mut st, Key::Char(' ')), CameraEvent::Zoom(0));
    // Held by the pointer, the keys wait for its release.
    let mut buf = Buffer::empty(Rect::new(0, 0, 20, 3));
    (&cc).render(buf.area, &mut buf, &mut st);
    cc.pointer(&mut st, at(PointerKind::Press, 15, 0));
    st.focus = CameraFocus::ZoomOut;
    assert_eq!(cc.handle(&mut st, key(Key::Enter)), CameraEvent::Ignored);
    assert_eq!(st.held(), Some(CameraHeld::Zoom(1)));
    // Without a home place, the home button is off and no stop, and Home does nothing.
    let homeless = CameraControl::new(&look).home(false);
    let mut st = CameraControlState::default().focused(CameraFocus::Pad);
    assert_eq!(homeless.handle(&mut st, key(Key::Home)), CameraEvent::Ignored);
    assert_eq!(homeless.handle(&mut st, key(Key::Tab)), CameraEvent::Moved);
    assert_eq!(st.focus, CameraFocus::ZoomIn, "past the home button");
    let mut buf = Buffer::empty(Rect::new(0, 0, 20, 3));
    (&homeless).render(buf.area, &mut buf, &mut st);
    assert_eq!(
        homeless.pointer(&mut st, at(PointerKind::Press, 6, 1)),
        CameraEvent::Ignored
    );
}

#[test]
fn a_pointer_holds_until_its_release_and_tab_walks_the_stops() {
    let look = look();
    let cc = CameraControl::new(&look).presets([CameraPreset::new("gate", "Gate")]);
    let mut st = CameraControlState::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 20, 5));
    (&cc).render(buf.area, &mut buf, &mut st);
    assert_eq!(
        cc.pointer(&mut st, at(PointerKind::Press, 10, 2)),
        CameraEvent::Move { pan: 1, tilt: 1 },
        "a diagonal by its own button"
    );
    assert_eq!(cc.advance(&mut st, 2000), CameraEvent::Ignored, "the pointer holds");
    assert_eq!(
        cc.pointer(&mut st, at(PointerKind::Release, 10, 2)),
        CameraEvent::MoveEnd
    );
    assert_eq!(cc.pointer(&mut st, at(PointerKind::Press, 6, 1)), CameraEvent::Home);
    let mut st = CameraControlState::default();
    let stops: Vec<CameraFocus> = (0..5)
        .map(|_| {
            cc.handle(&mut st, key(Key::Tab));
            st.focus
        })
        .collect();
    assert_eq!(
        stops,
        [
            CameraFocus::Pad,
            CameraFocus::Home,
            CameraFocus::ZoomIn,
            CameraFocus::ZoomOut,
            CameraFocus::Preset(0)
        ]
    );
    assert_eq!(cc.handle(&mut st, key(Key::Enter)), CameraEvent::Preset("gate".into()));
    assert_eq!(cc.tip(&st).as_deref(), Some("Gate"));
    let off = CameraControl::new(&look).disabled(true);
    let mut st = CameraControlState::default().focused(CameraFocus::Pad);
    assert_eq!(
        off.handle(&mut st, key(Key::Up)),
        CameraEvent::Ignored,
        "every control off"
    );
}

#[test]
fn the_overlay_draws_boxes_tags_and_markers_over_the_picture() {
    let look = look();
    let found = [
        person(),
        vehicle(),
        Detection::new("x-1").samples([Sample::new(10.0, 0.9, 0.9, 0.01, 0.01)]),
    ];
    let ov = DetectionOverlay::new(&look, &found, 10.0).ids(true);
    let area = Rect::new(0, 0, 40, 12);
    let mut buf = Buffer::empty(area);
    // The app's picture: a ground the overlay keeps.
    let app = Color::Rgb(1, 2, 3);
    for y in 0..12 {
        for x in 0..40 {
            buf[(x, y)].set_bg(app);
        }
    }
    let mut st = OverlayState::default();
    ov.render(area, &mut buf, &mut st);
    let cells = ov.mark_cells(area);
    let p = cells.iter().find(|(id, _)| id == "p-23").unwrap().1;
    assert_eq!(p, Rect::new(8, 3, 8, 6), "snapped outward to whole cells");
    let rounded = look.box_glyphs("radius-mini");
    assert_eq!(buf[(p.x, p.y)].symbol(), rounded.top_start);
    assert_eq!(buf[(p.x, p.y)].bg, app, "the picture's ground kept");
    assert_eq!(
        buf[(p.x, p.y)].fg,
        look.terminal(look.color("primary")),
        "primary without an affiliation"
    );
    assert!(
        row(&buf, 2).contains("person p-23 92%"),
        "the tag above: {}",
        row(&buf, 2)
    );
    // A box under two cells is a marker.
    assert_eq!(buf[(36, 10)].symbol(), look.glyphs().status_dot);
    let v = cells.iter().find(|(id, _)| id == "v-7").unwrap().1;
    assert_eq!(buf[(v.x, v.y)].fg, look.terminal(look.color("track-neutral")));
}

#[test]
fn a_selected_mark_is_heavy_and_the_rest_step_back() {
    let look = look();
    let found = [
        person(),
        Detection::new("q-2").samples([Sample::new(10.0, 0.6, 0.1, 0.3, 0.4)]),
    ];
    let ov = DetectionOverlay::new(&look, &found, 10.0)
        .selected("q-2")
        .picture(false)
        .mark_look(MarkLook::Box);
    let area = Rect::new(0, 0, 40, 12);
    let mut buf = Buffer::empty(area);
    ov.render(area, &mut buf, &mut OverlayState::default());
    let cells = ov.mark_cells(area);
    let q = cells.iter().find(|(id, _)| id == "q-2").unwrap().1;
    assert_eq!(buf[(q.x, q.y)].symbol(), "┏", "box.heavy");
    let wash = look.paint("detection-overlay.base.selected.mark", "ground").unwrap();
    assert_eq!(
        buf[(q.x + 1, q.y + 1)].bg,
        look.terminal(wash),
        "the wash with no picture"
    );
    let p = cells.iter().find(|(id, _)| id == "p-23").unwrap().1;
    let back = look
        .faded_as("detection-overlay.base.rest.mark", "edge", "steppedBack")
        .unwrap();
    assert_eq!(
        buf[(p.x, p.y)].fg,
        look.terminal(back),
        "stepped back, the mark's faded form"
    );
    assert_eq!(buf[(0, 11)].bg, look.token("terminal"), "no picture: terminal's ground");
}

#[test]
fn a_track_color_steps_back_and_is_washed_in_primarys_forms() {
    // C10, decided: in cells a track color's stepped-back form and selected wash are primary's.
    let look = look();
    let back = look
        .faded_as("detection-overlay.base.rest.mark", "edge", "steppedBack")
        .unwrap();
    let wash = look.paint("detection-overlay.base.selected.mark", "ground").unwrap();
    let area = Rect::new(0, 0, 40, 12);
    let found = [person(), vehicle()];
    let ov = DetectionOverlay::new(&look, &found, 10.0)
        .selected("p-23")
        .picture(false)
        .mark_look(MarkLook::Box);
    let mut buf = Buffer::empty(area);
    ov.render(area, &mut buf, &mut OverlayState::default());
    let cells = ov.mark_cells(area);
    let v = cells.iter().find(|(id, _)| id == "v-7").unwrap().1;
    assert_eq!(
        buf[(v.x, v.y)].fg,
        look.terminal(back),
        "neutral steps back to primary's form"
    );
    let ov = DetectionOverlay::new(&look, &found, 10.0)
        .selected("v-7")
        .picture(false)
        .mark_look(MarkLook::Box);
    let mut buf = Buffer::empty(area);
    ov.render(area, &mut buf, &mut OverlayState::default());
    let neutral = Affiliation::Neutral.color(&look);
    assert_eq!(
        buf[(v.x, v.y)].fg,
        look.terminal(neutral),
        "its outline keeps its track color"
    );
    assert_eq!(buf[(v.x + 1, v.y + 1)].bg, look.terminal(wash), "washed in primary's");
    // A lost follow's crosshair, with an affiliation, takes primary's stepped-back form.
    let d = vehicle();
    let lost = VideoFollow::new(&look, &d, 20.0);
    assert!(lost.lost());
    let mut buf = Buffer::empty(area);
    lost.render(area, &mut buf, &mut VideoFollowState::default());
    assert_eq!(buf[(1, 0)].symbol(), look.glyphs().crosshair);
    assert_eq!(buf[(1, 0)].fg, look.terminal(back));
}

#[test]
fn the_overlay_selects_by_keys_and_press_and_rings_by_reverse() {
    let look = look();
    let found = [person(), vehicle()];
    let ov = DetectionOverlay::new(&look, &found, 10.0).selects(true).selected("v-7");
    let mut st = OverlayState::default();
    let area = Rect::new(0, 0, 40, 12);
    let mut buf = Buffer::empty(area);
    ov.render(area, &mut buf, &mut st);
    assert_eq!(ov.handle(&mut st, key(Key::Tab)), OverlayEvent::Moved);
    assert_eq!(
        ov.handle(&mut st, key(Key::Enter)),
        OverlayEvent::Select(Some("p-23".into()))
    );
    assert_eq!(ov.tip(&st).as_deref(), Some("person p-23"));
    ov.handle(&mut st, key(Key::Tab));
    assert_eq!(
        ov.handle(&mut st, key(Key::Enter)),
        OverlayEvent::Select(None),
        "lets the selected go"
    );
    let v = ov.mark_cells(area).into_iter().find(|(id, _)| id == "v-7").unwrap().1;
    assert_eq!(
        ov.pointer(&mut st, at(PointerKind::Press, v.x, v.y)),
        OverlayEvent::Select(None)
    );
    let mut buf = Buffer::empty(area);
    ov.render(area, &mut buf, &mut OverlayState::default().focused(0));
    let tag_y = ov.mark_cells(area)[0].1.y - 1;
    assert!(
        (0..40).any(|x| buf[(x, tag_y)].modifier.contains(Modifier::REVERSED)),
        "focus is the tag in reverse video"
    );
}

#[test]
fn the_follow_hands_the_view_to_the_app_and_says_lost() {
    let look = look();
    let d = person();
    let f = VideoFollow::new(&look, &d, 10.0);
    assert!(!f.lost());
    assert_eq!(f.banner_words(), "Following person p-23");
    let st = VideoFollowState::default();
    let pic = f.picture(&st, Rect::new(0, 0, 40, 11));
    assert!(
        (pic.view.w - 1.0).abs() < 1e-9,
        "0.4 tall times 3 is held to the whole: {:?}",
        pic.view
    );
    let lost = VideoFollow::new(&look, &d, 20.0);
    assert!(lost.lost());
    assert_eq!(lost.banner_words(), "Lost person p-23");
    let small = Detection::new("s-4").samples([Sample::new(1.0, 0.5, 0.5, 0.05, 0.05)]);
    let f = VideoFollow::new(&look, &small, 1.0);
    let mut st = VideoFollowState::default();
    assert!(matches!(f.advance(&mut st, 16), VideoFollowEvent::View(_)));
    let v = st.view.unwrap();
    assert!((v.w - 0.2).abs() < 1e-9, "a fifth of the picture");
    // The banner: a pad, the crosshair, the words, the release button.
    let area = Rect::new(0, 0, 40, 11);
    let mut buf = Buffer::empty(area);
    let mut st = VideoFollowState::default();
    f.render(area, &mut buf, &mut st);
    assert_eq!(buf[(1, 0)].symbol(), look.glyphs().crosshair);
    assert!(row(&buf, 0).contains("Following s-4"), "{}", row(&buf, 0));
    assert!(row(&buf, 0).contains(look.glyphs().close));
    let ground = look.paint("video-follow.base.rest.container", "ground").unwrap();
    assert_eq!(buf[(0, 0)].bg, look.terminal(ground));
    let x = row(&buf, 0).find(look.glyphs().close).unwrap() as u16;
    let x = snapshot::text(&buf).lines().next().unwrap()[..x as usize]
        .chars()
        .count() as u16;
    assert_eq!(
        f.pointer(&mut st, at(PointerKind::Press, x, 0)),
        VideoFollowEvent::Release
    );
    assert_eq!(f.handle(&mut st, key(Key::Tab)), VideoFollowEvent::Moved);
    assert_eq!(f.handle(&mut st, key(Key::Enter)), VideoFollowEvent::Release);
    assert_eq!(f.tip(&st).as_deref(), Some("Stop following"));
}

fn cameras() -> Vec<Camera> {
    vec![
        Camera::new("gate", "Harbor gate", CameraState::Live).detections(3),
        Camera::new("yard", "Juniper yard", CameraState::Recording).alert(true),
        Camera::new("dock", "Larkspur dock", CameraState::Offline),
        Camera::new("ramp", "Ferry ramp", CameraState::Connecting).picture(false),
    ]
}

#[test]
fn the_wall_lays_tiles_at_sixteen_nine_and_the_focused_large() {
    let look = look();
    let cams = cameras();
    let wall = CameraWall::new(&look, &cams).min(WallMin::Xs);
    assert_eq!(wall.columns(99), 4);
    let l = wall.layout(Rect::new(0, 0, 99, 40));
    assert_eq!(l[0].1, Rect::new(0, 0, 24, 7), "24 columns are round(24 * 9 / 32) rows");
    assert_eq!(l[1].1.x, 25, "a column apart");
    let wall = wall.focused("dock");
    let l = wall.layout(Rect::new(0, 0, 99, 40));
    assert_eq!(
        l[0],
        (2, Rect::new(0, 0, 49, 14)),
        "the focused first, two across and two down"
    );
    assert_eq!(l[1].1, Rect::new(50, 0, 24, 7));
    assert_eq!(l[3].1, Rect::new(50, 7, 24, 7), "packed around it");
    assert_eq!(wall.height(99), 14);
    // Under 80 columns it stays one tile.
    let narrow = wall.layout(Rect::new(0, 0, 76, 40));
    assert_eq!(narrow[0].1.width, 24);
}

#[test]
fn the_wall_hands_pictures_back_and_draws_its_chips() {
    let look = look();
    let cams = cameras();
    let wall = CameraWall::new(&look, &cams).min(WallMin::Xs).focus_change(true);
    let area = Rect::new(0, 0, 99, 7);
    let st = CameraWallState::default();
    let pics = wall.pictures(area, &st);
    let ids: Vec<&str> = pics.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["gate", "yard"], "offline and no picture are left out");
    assert_eq!(pics[1].1.cells, Rect::new(26, 1, 22, 5), "inside the alert ring");
    let mut buf = Buffer::empty(area);
    let mut st = CameraWallState::default();
    wall.render(area, &mut buf, &mut st);
    let g = look.glyphs();
    assert!(row(&buf, 0).contains("Live"));
    assert!(
        row(&buf, 0).contains(&format!("{} 3 ", g.scan_eye)),
        "the count alone where the phrase has no room: {}",
        row(&buf, 0)
    );
    let roomy = CameraWall::new(&look, &cams).min(WallMin::Lg);
    let mut wide = Buffer::empty(Rect::new(0, 0, 60, 14));
    roomy.render(wide.area, &mut wide, &mut CameraWallState::default());
    assert!(row(&wide, 0).contains("3 detections"), "{}", row(&wide, 0));
    assert!(row(&buf, 0).contains(g.maximize_2), "enlarge on a tile with a picture");
    assert!(row(&buf, 6).contains("Harbor gate"), "the name on the foot row");
    assert_eq!(
        buf[(25, 0)].symbol(),
        look.box_glyphs("radius-surface").top_start,
        "the alert ring"
    );
    let ring = look.ring("camera-wall.base.alert.tile", "ring").unwrap();
    assert_eq!(buf[(25, 0)].fg, look.terminal(ring));
    assert!(snapshot::text(&buf).contains(g.video_off), "offline");
    assert_eq!(buf[(1, 0)].symbol(), " ");
    assert_eq!(buf[(2, 0)].fg, look.token("good"), "live's dot");
    assert_eq!(buf[(77, 3)].bg, look.token("terminal"), "no picture: terminal's ground");
    // Keys and presses.
    assert_eq!(wall.handle(&mut st, key(Key::Tab)), CameraWallEvent::Moved);
    assert_eq!(wall.tip(&st).as_deref(), Some("Show Harbor gate large"));
    assert_eq!(
        wall.handle(&mut st, key(Key::Enter)),
        CameraWallEvent::Focus(Some("gate".into()))
    );
    let large = CameraWall::new(&look, &cams).focus_change(true).focused("gate");
    assert_eq!(large.handle(&mut st, key(Key::Enter)), CameraWallEvent::Focus(None));
    assert_eq!(
        wall.pointer(&mut st, at(PointerKind::Press, 30, 3)),
        CameraWallEvent::Focus(Some("yard".into()))
    );
}

fn sightings() -> Vec<Sighting> {
    vec![
        Sighting::new("p-23", "Harbor gate", "14:02:04")
            .label("person")
            .bbox(Share::new(0.3, 0.4, 0.1, 0.3))
            .confidence(0.92),
        Sighting::new("s-4", "Larkspur dock", "13:58:40")
            .label("vessel")
            .affiliation(Affiliation::Unknown)
            .confidence(0.67)
            .alert(true)
            .picture(false),
    ]
}

#[test]
fn the_gallery_lays_square_crops_and_hands_them_back() {
    let look = look();
    let s = sightings();
    let gal = DetectionGallery::new(&look, &s).selects(true).selected("p-23");
    let area = Rect::new(0, 0, 33, 10);
    let l = gal.layout(area);
    assert_eq!(
        l[0],
        Rect::new(0, 0, 16, 10),
        "a square crop of 8 rows and two rows under it"
    );
    assert_eq!(l[1].x, 17);
    let pics = gal.pictures(area);
    assert_eq!(pics.len(), 1, "no picture is left out");
    assert_eq!(pics[0].1.cells, Rect::new(0, 0, 16, 8));
    assert!((pics[0].1.view.h - 0.42).abs() < 1e-9, "1.4 times the larger side");
    let mut buf = Buffer::empty(area);
    let mut st = GalleryState::default().focused(1);
    gal.render(area, &mut buf, &mut st);
    let g = look.glyphs();
    assert!(row(&buf, 0).contains("92%") && row(&buf, 0).contains("67%"));
    assert!(row(&buf, 8).contains("person") && row(&buf, 8).contains("vessel"));
    assert!(
        row(&buf, 9).contains(&format!("Harbor gate {}", g.separator)),
        "{}",
        row(&buf, 9)
    );
    assert_eq!(buf[(0, 8)].symbol(), g.focus_mark, "selected: focus-mark in primary");
    assert_eq!(buf[(0, 8)].fg, look.token("primary"));
    assert_eq!(
        buf[(18, 8)].fg,
        look.terminal(look.color("track-unknown")),
        "the dot in its track color"
    );
    let critical = look.ring("detection-gallery.base.alert.crop", "ring").unwrap();
    assert_eq!(buf[(17, 7)].fg, look.terminal(critical), "the alert's bottom rule");
    assert_eq!(buf[(16, 8)].symbol(), g.ring_start, "focus beside the rows");
    assert_eq!(gal.tip(&st).as_deref(), Some("Go to vessel at 13:58:40"));
    assert_eq!(gal.handle(&mut st, key(Key::Enter)), GalleryEvent::Select("s-4".into()));
    assert_eq!(
        gal.pointer(&mut st, at(PointerKind::Press, 3, 3)),
        GalleryEvent::Select("p-23".into())
    );
}

#[test]
fn the_pointer_washes_a_tile_where_no_picture_is_drawn() {
    // The tile stands on terminal (sokkel-design e5af65b): in light its hover is a step on the
    // dark tile, not the near-white it was laid over background.
    let look = Look::new("tidevann", Scheme::Light).unwrap();
    let cams = cameras();
    let wall = CameraWall::new(&look, &cams).min(WallMin::Xs).focus_change(true);
    let area = Rect::new(0, 0, 99, 7);
    let mut st = CameraWallState::default();
    let mut buf = Buffer::empty(area);
    wall.render(area, &mut buf, &mut st);
    let rest = look.terminal(look.paint("camera-wall.base.rest.tile", "ground").unwrap());
    let hover = look.paint("camera-wall.base.hover.tile", "ground").unwrap();
    assert_eq!(
        hover,
        Rgba(0x25, 0x2a, 0x2f, 255),
        "base.hover.tile's flat form over terminal"
    );
    let hover = look.terminal(hover);
    assert_ne!(hover, rest);
    assert_eq!(buf[(77, 3)].bg, rest, "no picture at rest: the tile's ground");
    // The pointer over the tile without a picture (the fourth): Moved, then its ground washed.
    assert_eq!(
        wall.pointer(&mut st, at(PointerKind::Move, 80, 3)),
        CameraWallEvent::Moved
    );
    assert_eq!(st.hovered, Some(3));
    assert_eq!(
        wall.pointer(&mut st, at(PointerKind::Move, 81, 3)),
        CameraWallEvent::Ignored
    );
    let mut buf = Buffer::empty(area);
    wall.render(area, &mut buf, &mut st);
    assert_eq!(buf[(77, 3)].bg, hover, "the hover wash where no picture is drawn");
    assert_eq!(buf[(77, 6)].bg, look.token("terminal"), "the name row keeps terminal");
    // Over a tile with a picture the wash has no cells of its own: the picture is the app's.
    let mut st = CameraWallState::default().hovered(0);
    let mut buf = Buffer::empty(area);
    wall.render(area, &mut buf, &mut st);
    assert!((0..24).all(|x| (0..7).all(|y| buf[(x, y)].bg != hover)));
    // Without onFocusChange a tile is no button and takes no hover.
    let still = CameraWall::new(&look, &cams).min(WallMin::Xs);
    let mut st = CameraWallState::default();
    assert_eq!(
        still.pointer(&mut st, at(PointerKind::Move, 80, 3)),
        CameraWallEvent::Ignored
    );
    let mut st = CameraWallState::default().hovered(3);
    let mut buf = Buffer::empty(area);
    still.render(area, &mut buf, &mut st);
    assert_eq!(buf[(77, 3)].bg, rest);
    // The pointer off the wall: no tile hovered.
    let mut st = CameraWallState::default().hovered(3);
    let mut buf = Buffer::empty(area);
    wall.render(area, &mut buf, &mut st);
    assert_eq!(
        wall.pointer(&mut st, at(PointerKind::Move, 40, 20)),
        CameraWallEvent::Moved
    );
    assert_eq!(st.hovered, None);
}

#[test]
fn a_hovered_tile_is_reverse_video_in_sixteen_colors() {
    for scheme in [Scheme::Light, Scheme::Dark] {
        let look = Look::new("tidevann", scheme).unwrap().with_depth(Depth::Ansi16);
        let cams = cameras();
        let wall = CameraWall::new(&look, &cams).min(WallMin::Xs).focus_change(true);
        let area = Rect::new(0, 0, 99, 7);
        let draw = |st: &mut CameraWallState| {
            let mut buf = Buffer::empty(area);
            wall.render(area, &mut buf, st);
            look.finish(&mut buf);
            buf
        };
        let rest = draw(&mut CameraWallState::default());
        assert!(
            !rest[(77, 3)].modifier.contains(Modifier::REVERSED),
            "{scheme:?}: at rest"
        );
        let hovered = draw(&mut CameraWallState::default().hovered(3));
        let cell = &hovered[(77, 3)];
        assert!(cell.modifier.contains(Modifier::REVERSED), "{scheme:?}: hovered");
        assert_eq!(
            (cell.fg, cell.bg),
            (Color::Reset, Color::Reset),
            "{scheme:?}: own colors"
        );
        // The state chip keeps its own ground over the wash.
        assert!(
            !hovered[(76, 0)].modifier.contains(Modifier::REVERSED),
            "{scheme:?}: chip"
        );
    }
}

fn asleep() -> Vec<Camera> {
    vec![
        Camera::new("gate", "Harbor gate", CameraState::Live),
        Camera::new("pier", "Pier", CameraState::Asleep).facts([
            CameraFact::new("battery", "Battery", "84%"),
            CameraFact::new("signal", "Signal", "-62 dBm").icon("@"),
        ]),
    ]
}

#[test]
fn an_asleep_camera_shows_its_wake_in_the_middle() {
    let look = look();
    let cams = asleep();
    let g = look.glyphs();
    assert_eq!(text::width(g.moon), 1, "the moon is one cell");
    let wall = CameraWall::new(&look, &cams).min(WallMin::Xs).wakes(true);
    let area = Rect::new(0, 0, 49, 7);
    let mut st = CameraWallState::default();
    let mut buf = Buffer::empty(area);
    wall.render(area, &mut buf, &mut st);
    assert_eq!(
        wall.pictures(area, &st).len(),
        2,
        "the asleep picture is the app's, as any other"
    );
    // A pad column, the moon, a column, the words, a pad column: 18 columns in the 24's middle.
    assert!(
        row(&buf, 3).contains(&format!(" {} View Pier live ", g.moon)),
        "{}",
        row(&buf, 3)
    );
    assert_eq!(buf[(29, 3)].symbol(), g.moon);
    let ground = look.terminal(look.paint("camera-wall.base.rest.wake", "ground").unwrap());
    assert_eq!(buf[(28, 3)].bg, ground, "on the wake's flat ground");
    assert_eq!(buf[(27, 0)].fg, look.token("terminal-faint"), "the state's dot faint");
    // Its stop is the wake: the only one on a wall without onFocusChange.
    assert_eq!(wall.handle(&mut st, key(Key::Tab)), CameraWallEvent::Moved);
    assert_eq!(st.focus, Some(1));
    assert_eq!(wall.tip(&st).as_deref(), Some("View Pier live"));
    assert_eq!(
        wall.handle(&mut st, key(Key::Enter)),
        CameraWallEvent::Wake("pier".into())
    );
    assert_eq!(wall.handle(&mut st, key(Key::Tab)), CameraWallEvent::Ignored);
    // Focus: the ring beside each end, the tile unringed.
    let mut st = CameraWallState::default().focused(1);
    let mut buf = Buffer::empty(area);
    wall.render(area, &mut buf, &mut st);
    let ring = look.terminal(look.ring("camera-wall.base.focus.wake", "outline").unwrap());
    assert_eq!(buf[(27, 3)].symbol(), g.ring_start);
    assert_eq!(buf[(27, 3)].fg, ring);
    assert_eq!(buf[(46, 3)].symbol(), g.ring_end);
    assert_ne!(buf[(25, 0)].symbol(), look.box_glyphs("radius-surface").top_start);
    // Presses: the wake wakes; the tile under it is no button, nor the other without onFocusChange.
    assert_eq!(
        wall.pointer(&mut st, at(PointerKind::Press, 35, 3)),
        CameraWallEvent::Wake("pier".into())
    );
    assert_eq!(
        wall.pointer(&mut st, at(PointerKind::Press, 35, 1)),
        CameraWallEvent::Ignored
    );
    assert_eq!(
        wall.pointer(&mut st, at(PointerKind::Press, 5, 3)),
        CameraWallEvent::Ignored
    );
    // With onFocusChange too, the asleep tile's stop is still its wake, and its tile takes no hover.
    let both = CameraWall::new(&look, &cams)
        .min(WallMin::Xs)
        .wakes(true)
        .focus_change(true);
    let mut st = CameraWallState::default();
    let mut buf = Buffer::empty(area);
    both.render(area, &mut buf, &mut st);
    assert_eq!(
        both.pointer(&mut st, at(PointerKind::Move, 35, 1)),
        CameraWallEvent::Ignored
    );
    assert_eq!(st.hovered, None);
    assert_eq!(
        both.pointer(&mut st, at(PointerKind::Press, 5, 3)),
        CameraWallEvent::Focus(Some("gate".into()))
    );
    st.focus = Some(1);
    assert_eq!(
        both.handle(&mut st, key(Key::Enter)),
        CameraWallEvent::Wake("pier".into())
    );
}

#[test]
fn an_asleep_camera_without_a_wake_shows_the_moon_alone() {
    let look = look();
    let cams = asleep();
    let wall = CameraWall::new(&look, &cams).min(WallMin::Xs);
    let area = Rect::new(0, 0, 49, 7);
    let mut buf = Buffer::empty(area);
    wall.render(area, &mut buf, &mut CameraWallState::default());
    let g = look.glyphs();
    assert_eq!(buf[(37, 3)].symbol(), g.moon);
    assert_eq!(buf[(37, 3)].fg, look.token("terminal-faint"));
    assert!(!row(&buf, 3).contains("View"));
}

#[test]
fn a_focused_wake_is_reverse_video_without_color() {
    let look = Look::new("tidevann", Scheme::Dark)
        .unwrap()
        .with_depth(Depth::None)
        .with_charset(Charset::Ascii);
    let cams = asleep();
    let wall = CameraWall::new(&look, &cams).min(WallMin::Xs).wakes(true);
    let area = Rect::new(0, 0, 49, 7);
    let mut buf = Buffer::empty(area);
    wall.render(area, &mut buf, &mut CameraWallState::default().focused(1));
    assert!(row(&buf, 3).contains(" z View Pier live "), "{}", row(&buf, 3));
    assert!((28..46).all(|x| buf[(x, 3)].modifier.contains(Modifier::REVERSED)));
}

#[test]
fn a_wake_under_the_pointer_takes_the_tiles_hover_ground() {
    let look = look();
    let cams = asleep();
    let wall = CameraWall::new(&look, &cams).min(WallMin::Xs).wakes(true);
    let area = Rect::new(0, 0, 49, 7);
    let mut st = CameraWallState::default();
    let mut buf = Buffer::empty(area);
    wall.render(area, &mut buf, &mut st);
    assert_eq!(
        wall.pointer(&mut st, at(PointerKind::Move, 35, 3)),
        CameraWallEvent::Moved
    );
    assert_eq!(st.hovered_wake, Some(1));
    let mut buf = Buffer::empty(area);
    wall.render(area, &mut buf, &mut st);
    let hover = look.terminal(look.paint("camera-wall.base.hover.tile", "ground").unwrap());
    let rest = look.terminal(look.paint("camera-wall.base.rest.wake", "ground").unwrap());
    assert_ne!(hover, rest, "the wake's own hover would flatten to its rest");
    assert!((28..46).all(|x| buf[(x, 3)].bg == hover), "{}", row(&buf, 3));
    // Off it again, the rest ground.
    assert_eq!(
        wall.pointer(&mut st, at(PointerKind::Move, 35, 1)),
        CameraWallEvent::Moved
    );
    assert_eq!(st.hovered_wake, None);
    // In sixteen colors and without color, reverse video.
    for depth in [Depth::Ansi16, Depth::None] {
        let look = Look::new("tidevann", Scheme::Light).unwrap().with_depth(depth);
        let wall = CameraWall::new(&look, &cams).min(WallMin::Xs).wakes(true);
        let draw = |st: &mut CameraWallState| {
            let mut buf = Buffer::empty(area);
            wall.render(area, &mut buf, st);
            look.finish(&mut buf);
            buf
        };
        let rest = draw(&mut CameraWallState::default());
        assert!(
            !rest[(30, 3)].modifier.contains(Modifier::REVERSED),
            "{depth:?}: at rest"
        );
        let hovered = draw(&mut CameraWallState::default().hovered_wake(1));
        assert!(
            (28..46).all(|x| hovered[(x, 3)].modifier.contains(Modifier::REVERSED)),
            "{depth:?}: hovered"
        );
    }
}

#[test]
fn enlarge_is_its_own_stop_after_the_wake_on_a_tile_with_a_picture() {
    let look = look();
    let g = look.glyphs();
    let cams = asleep();
    let wall = CameraWall::new(&look, &cams)
        .min(WallMin::Xs)
        .wakes(true)
        .focus_change(true);
    let area = Rect::new(0, 0, 49, 7);
    let mut st = CameraWallState::default();
    // The live tile, the asleep tile's wake, then its enlarge, then out.
    assert_eq!(wall.handle(&mut st, key(Key::Tab)), CameraWallEvent::Moved);
    assert_eq!((st.focus, st.on_enlarge), (Some(0), false));
    assert_eq!(wall.handle(&mut st, key(Key::Tab)), CameraWallEvent::Moved);
    assert_eq!((st.focus, st.on_enlarge), (Some(1), false));
    assert_eq!(wall.tip(&st).as_deref(), Some("View Pier live"));
    assert_eq!(wall.handle(&mut st, key(Key::Tab)), CameraWallEvent::Moved);
    assert_eq!((st.focus, st.on_enlarge), (Some(1), true));
    assert_eq!(wall.tip(&st).as_deref(), Some("Show Pier large"));
    assert_eq!(
        wall.handle(&mut st, key(Key::Enter)),
        CameraWallEvent::Focus(Some("pier".into()))
    );
    assert_eq!(wall.handle(&mut st, key(Key::Tab)), CameraWallEvent::Ignored);
    assert_eq!(st.focus, None);
    // Shift+Tab comes back through enlarge to the wake.
    assert_eq!(wall.handle(&mut st, key(Key::BackTab)), CameraWallEvent::Moved);
    assert_eq!((st.focus, st.on_enlarge), (Some(1), true));
    assert_eq!(wall.handle(&mut st, key(Key::BackTab)), CameraWallEvent::Moved);
    assert_eq!((st.focus, st.on_enlarge), (Some(1), false));
    // Its focus: the ring beside its three columns in the button's flat ring; the wake unringed.
    let mut st = CameraWallState::default().focused_enlarge(1);
    let mut buf = Buffer::empty(area);
    wall.render(area, &mut buf, &mut st);
    let ring = look.terminal(look.ring("button.ghost.focus.container", "outline").unwrap());
    assert_eq!(buf[(46, 0)].symbol(), g.maximize_2);
    assert_eq!((buf[(44, 0)].symbol(), buf[(44, 0)].fg), (g.ring_start, ring));
    assert_eq!((buf[(48, 0)].symbol(), buf[(48, 0)].fg), (g.ring_end, ring));
    assert_ne!(buf[(27, 3)].symbol(), g.ring_start, "the wake is not focused");
    // A tile without the app's picture keeps the wake as its one stop.
    let bare = [
        cams[0].clone(),
        Camera::new("pier", "Pier", CameraState::Asleep).picture(false),
    ];
    let wall = CameraWall::new(&look, &bare)
        .min(WallMin::Xs)
        .wakes(true)
        .focus_change(true);
    let mut st = CameraWallState::default().focused(1);
    assert_eq!(wall.handle(&mut st, key(Key::Tab)), CameraWallEvent::Ignored);
    // Without onFocusChange there is no enlarge, so no stop after the wake.
    let wall = CameraWall::new(&look, &cams).min(WallMin::Xs).wakes(true);
    let mut st = CameraWallState::default().focused(1);
    assert_eq!(wall.handle(&mut st, key(Key::Tab)), CameraWallEvent::Ignored);
}

#[test]
fn a_focused_enlarge_after_a_wake_is_reverse_video_without_color() {
    let look = Look::new("tidevann", Scheme::Dark)
        .unwrap()
        .with_depth(Depth::None)
        .with_charset(Charset::Ascii);
    let cams = asleep();
    let wall = CameraWall::new(&look, &cams)
        .min(WallMin::Xs)
        .wakes(true)
        .focus_change(true);
    let area = Rect::new(0, 0, 49, 7);
    let mut buf = Buffer::empty(area);
    wall.render(area, &mut buf, &mut CameraWallState::default().focused_enlarge(1));
    assert!((45..48).all(|x| buf[(x, 0)].modifier.contains(Modifier::REVERSED)));
    assert!(
        !buf[(30, 3)].modifier.contains(Modifier::REVERSED),
        "the wake is not focused"
    );
}

#[test]
fn the_facts_take_the_room_the_name_leaves() {
    let look = look();
    let cams = asleep();
    let wall = CameraWall::new(&look, &cams).min(WallMin::Xs);
    let area = Rect::new(0, 0, 49, 7);
    let mut st = CameraWallState::default();
    let mut buf = Buffer::empty(area);
    wall.render(area, &mut buf, &mut st);
    // The name a column in, then the chips at the row's end, a column in, a column apart.
    assert_eq!(&row(&buf, 6)[25..], " Pier  84%   @ -62 dBm  ", "{}", row(&buf, 6));
    let ground = look.terminal(look.paint("camera-wall.base.rest.fact", "ground").unwrap());
    assert_eq!(buf[(32, 6)].bg, ground);
    // The pointer over a fact says its label, without onFocusChange too.
    assert_eq!(
        wall.pointer(&mut st, at(PointerKind::Move, 33, 6)),
        CameraWallEvent::Moved
    );
    assert_eq!(st.hovered_fact, Some((1, 0)));
    assert_eq!(wall.tip(&st).as_deref(), Some("Battery"));
    assert_eq!(
        wall.pointer(&mut st, at(PointerKind::Move, 40, 6)),
        CameraWallEvent::Moved
    );
    assert_eq!(wall.tip(&st).as_deref(), Some("Signal"));
    // A longer name keeps its width: the last fact goes, whole.
    let long = [Camera::new("pier", "Fuel pier north", CameraState::Asleep).facts(cams[1].facts.clone())];
    let wall = CameraWall::new(&look, &long).min(WallMin::Xs);
    let mut buf = Buffer::empty(Rect::new(0, 0, 24, 7));
    wall.render(buf.area, &mut buf, &mut CameraWallState::default());
    assert_eq!(row(&buf, 6), " Fuel pier north   84%  ", "{}", row(&buf, 6));
}

#[test]
fn the_pointer_washes_a_sightings_rows_unless_it_is_selected() {
    let look = Look::new("tidevann", Scheme::Light).unwrap();
    let s = sightings();
    let gal = DetectionGallery::new(&look, &s).selects(true);
    let area = Rect::new(0, 0, 33, 10);
    let hover = look.terminal(look.paint("detection-gallery.base.hover.tile", "ground").unwrap());
    let mut st = GalleryState::default();
    let mut buf = Buffer::empty(area);
    gal.render(area, &mut buf, &mut st);
    assert_ne!(buf[(5, 8)].bg, hover, "at rest the tile has no ground of its own");
    assert_eq!(gal.pointer(&mut st, at(PointerKind::Move, 3, 3)), GalleryEvent::Moved);
    assert_eq!(st.hovered, Some(0));
    let mut buf = Buffer::empty(area);
    gal.render(area, &mut buf, &mut st);
    for y in [8, 9] {
        assert_eq!(buf[(5, y)].bg, hover, "the rows under the crop on the hover ground");
        assert_ne!(buf[(20, y)].bg, hover, "the other tile at rest");
    }
    assert_ne!(buf[(5, 3)].bg, hover, "the crop is the app's: no wash over it");
    // Selected keeps its own ground under the pointer.
    let picked = DetectionGallery::new(&look, &s).selects(true).selected("p-23");
    let chosen = look.terminal(look.paint("detection-gallery.base.selected.tile", "ground").unwrap());
    let mut buf = Buffer::empty(area);
    picked.render(area, &mut buf, &mut GalleryState::default().hovered(0));
    assert_eq!(buf[(5, 8)].bg, chosen);
    // A gallery that does not pick has no buttons, and no wash.
    let still = DetectionGallery::new(&look, &s);
    let mut buf = Buffer::empty(area);
    still.render(area, &mut buf, &mut GalleryState::default().hovered(0));
    assert_ne!(buf[(5, 8)].bg, hover);
    // Sixteen colors: the hover tells a state a reader acts in, so reverse video.
    for scheme in [Scheme::Light, Scheme::Dark] {
        let look = Look::new("tidevann", scheme).unwrap().with_depth(Depth::Ansi16);
        let gal = DetectionGallery::new(&look, &s).selects(true);
        let mut buf = Buffer::empty(area);
        gal.render(area, &mut buf, &mut GalleryState::default().hovered(0));
        look.finish(&mut buf);
        assert!(buf[(5, 8)].modifier.contains(Modifier::REVERSED), "{scheme:?}: hovered");
        assert!(
            !buf[(20, 8)].modifier.contains(Modifier::REVERSED),
            "{scheme:?}: at rest"
        );
    }
}

// The clip timeline (proposal c27, sokkel-tui's reading until the spec has a `cells` note).

mod clip_timeline {
    use super::*;
    use sokkel_tui::clip_timeline::{fit_zoom, place_clip, timecode, zoom_step};
    use sokkel_tui::{
        Arrival, ArrivalPlace, Clip, ClipChange, ClipColor, ClipFocus, ClipTimeline, ClipTimelineEvent,
        ClipTimelineState, ClipTimelineWords, ClipTrack, ClipTrackKind, TrackToggle,
    };

    fn tracks() -> Vec<ClipTrack> {
        vec![
            ClipTrack::new("v1", "Video", ClipTrackKind::Video),
            ClipTrack::new("t1", "Titles", ClipTrackKind::Title),
            ClipTrack::new("a1", "Voice", ClipTrackKind::Audio).locked(true),
        ]
    }

    fn clips() -> Vec<Clip> {
        vec![
            Clip::new("c1", "v1", 0.0, 10.0, "harbor-wide"),
            Clip::new("c2", "v1", 10.0, 10.0, "juniper-pan").color(ClipColor::Teal),
            Clip::new("c3", "t1", 2.0, 4.0, "Tidevann"),
            Clip::new("c4", "a1", 0.0, 20.0, "voice-ada").waveform([0.2, 0.9, 0.5, 0.1]),
        ]
    }

    fn draw(tl: &ClipTimeline, st: &mut ClipTimelineState, w: u16) -> Buffer {
        let area = Rect::new(0, 0, w, tl.height());
        let mut buf = Buffer::empty(area);
        tl.render(area, &mut buf, st);
        buf
    }

    #[test]
    fn timecode_fit_ticks_and_placing() {
        assert_eq!(timecode(5.5, 30.0), "00:00:05:15");
        assert_eq!(timecode(3725.0, 30.0), "01:02:05:00");
        assert_eq!(fit_zoom(640.0, 10.0), 64.0, "the length fills the room");
        assert_eq!(
            fit_zoom(640.0, 3600.0),
            960.0 / 3600.0,
            "a long length fitted to 960 px"
        );
        assert_eq!(zoom_step(16.0, 1), 20.0);
        assert_eq!(zoom_step(1000.0, 0), 600.0, "held to zoomMax");
        let others = [(0.0, 10.0), (10.0, 10.0)];
        assert_eq!(place_clip(25.0, 4.0, &others), Some(25.0), "free where asked");
        assert_eq!(
            place_clip(18.0, 4.0, &others),
            Some(20.0),
            "the nearest free place beside"
        );
        assert_eq!(place_clip(5.0, 2.0, &others), None, "nothing free within its length");
        let tr = tracks();
        let cl = clips();
        let look = look();
        let tl = ClipTimeline::new(&look, &tr, &cl, 20.0);
        // A labeled tick keeps its timecode and two columns: 13 columns, 109.2 px.
        assert_eq!(tl.tick_step(16.0), 10.0);
        assert_eq!(
            tl.tick_step(600.0),
            10.0 / 30.0,
            "ten frames at 30 fps: five are 100 px"
        );
    }

    #[test]
    fn the_box_holds_the_ruler_the_headers_and_two_rows_a_track() {
        let look = look();
        let tr = tracks();
        let cl = clips();
        let tl = ClipTimeline::new(&look, &tr, &cl, 20.0).playhead(5.0).selected(["c1"]);
        assert_eq!(tl.height(), 12, "box 2, ruler 2, three tracks of 2 and 2 rules");
        let mut st = ClipTimelineState::default();
        let buf = draw(&tl, &mut st, 120);
        assert!(row(&buf, 0).starts_with("╭─"), "{}", row(&buf, 0));
        assert!(row(&buf, 1).contains("00:00:05:00"), "the corner: {}", row(&buf, 1));
        assert!(row(&buf, 1).contains("00:00:10:00"), "a labeled tick: {}", row(&buf, 1));
        assert!(
            row(&buf, 2).contains('▼'),
            "the knob on the ruler's rule: {}",
            row(&buf, 2)
        );
        assert!(row(&buf, 3).contains("Video") && row(&buf, 3).contains("juniper-pan"));
        assert!(row(&buf, 3).contains("harbor-wide"));
        assert!(row(&buf, 2).contains('┏'), "the chosen clip's ring over the rule above");
        assert!(
            row(&buf, 5).starts_with('├'),
            "a rule row between tracks: {}",
            row(&buf, 5)
        );
        assert!(
            row(&buf, 6).contains("┆T Tidevann"),
            "a title dashed with T: {}",
            row(&buf, 6)
        );
        assert!(row(&buf, 10).chars().any(|c| "▁▂▃▄▅▆▇█".contains(c)), "the waveform");
        assert!(row(&buf, 11).starts_with('╰'));
        // 120 columns is 1008 px: the headers are 176 px, 21 columns.
        assert_eq!(tl.header_width(120), 21);
        assert_eq!(tl.header_width(70), 13, "under 640 px, 112 px");
        // The clip's wash is its color's flat ground.
        let x = row(&buf, 3).chars().position(|c| c == 'j').unwrap() as u16;
        let wash = look.paint("clip-timeline.teal.rest.container", "ground").unwrap();
        assert_eq!(buf[(x, 4)].bg, look.terminal(wash));
    }

    #[test]
    fn the_playhead_keeps_a_letter_and_faded_clips_take_their_faded_forms() {
        let look = look();
        let tr = vec![
            ClipTrack::new("v1", "Video", ClipTrackKind::Video),
            ClipTrack::new("v2", "Hidden", ClipTrackKind::Video).hidden(true),
            ClipTrack::new("a1", "Voice", ClipTrackKind::Audio),
        ];
        let cl = vec![
            Clip::new("c1", "v1", 0.0, 10.0, "harbor-wide"),
            Clip::new("c2", "v2", 0.0, 10.0, "juniper-pan"),
            Clip::new("c3", "a1", 0.0, 20.0, "voice-ada").waveform([0.0, 0.0, 0.9, 0.9]),
        ];
        let tl = ClipTimeline::new(&look, &tr, &cl, 20.0).playhead(0.5);
        let mut st = ClipTimelineState::default();
        let buf = draw(&tl, &mut st, 120);
        let knob = row(&buf, 2).chars().position(|c| c == '▼').expect("the knob") as u16;
        let primary = look.terminal(look.color("primary"));
        let blue = "clip-timeline.blue.rest.container";
        // Over harbor-wide's label the cell keeps its letter, in primary on the clip's wash.
        let cell = &buf[(knob, 3)];
        assert!(
            cell.symbol().chars().all(char::is_alphabetic),
            "a letter: {}",
            row(&buf, 3)
        );
        assert_eq!(cell.fg, primary);
        assert_eq!(cell.bg, look.terminal(look.paint(blue, "ground").unwrap()));
        // Elsewhere the column is the box's down glyph.
        assert_eq!(buf[(knob, 4)].symbol(), "│");
        // The hidden track's clip in its color's faded forms, never the lane's ground.
        let faded = |f| look.terminal(look.faded_as(blue, f, "faded").unwrap());
        let x = row(&buf, 6).chars().position(|c| c == 'j').unwrap() as u16;
        assert_eq!(buf[(x, 6)].bg, faded("ground"));
        assert_eq!(buf[(x, 6)].fg, faded("ink"));
        // The waveform in its color's solid ink, a silent column blank.
        let wave = row(&buf, 10);
        let lanes = wave.chars().position(|c| "▁▂▃▄▅▆▇█".contains(c)).expect("a level");
        assert!(lanes > knob as usize + 2, "the silent half is blank: {wave}");
        assert!(!wave.contains('▁'), "no lowest level for silence: {wave}");
        let solid = look
            .solid_on("clip-timeline.green.rest.waveform", "ink", "card")
            .unwrap();
        assert_eq!(buf[(lanes as u16, 10)].fg, look.terminal(solid));
    }

    #[test]
    fn keys_walk_seek_choose_split_and_delete() {
        let look = look();
        let tr = tracks();
        let cl = clips();
        let tl = ClipTimeline::new(&look, &tr, &cl, 20.0)
            .playhead(5.0)
            .selected(["c1", "c4"])
            .selects(true)
            .changes(true)
            .splits(true)
            .deletes(true)
            .track_toggles(true);
        let mut st = ClipTimelineState::default();
        draw(&tl, &mut st, 120);
        assert_eq!(tl.handle(&mut st, key(Key::Tab)), ClipTimelineEvent::Moved);
        assert_eq!(st.focus, Some(ClipFocus::Toggle(0, false)));
        assert_eq!(tl.tip(&st).as_deref(), Some("Hide"));
        assert_eq!(
            tl.handle(&mut st, key(Key::Enter)),
            ClipTimelineEvent::Track("v1".into(), TrackToggle::Hidden(true))
        );
        for _ in 0..6 {
            tl.handle(&mut st, key(Key::Tab));
        }
        assert_eq!(st.focus, Some(ClipFocus::Playhead));
        assert_eq!(tl.tip(&st).as_deref(), Some("Playhead at 00:00:05:00"));
        let ClipTimelineEvent::Playhead(t) = tl.handle(&mut st, key(Key::Right)) else {
            panic!("a frame later")
        };
        assert!((t - (5.0 + 1.0 / 30.0)).abs() < 1e-9);
        assert_eq!(st.said.as_deref(), Some("Playhead at 00:00:05:01"));
        assert_eq!(tl.handle(&mut st, key(Key::End)), ClipTimelineEvent::Playhead(20.0));
        tl.handle(&mut st, key(Key::Tab));
        assert_eq!(st.focus, Some(ClipFocus::Clip("c1".into())));
        assert_eq!(tl.tip(&st).as_deref(), Some("harbor-wide, 00:00:00:00 to 00:00:10:00"));
        assert_eq!(
            tl.handle(&mut st, key(Key::Enter)),
            ClipTimelineEvent::Selected(vec!["c1".into()])
        );
        assert_eq!(
            tl.handle(&mut st, KeyPress::ctrl(Key::Char(' '))),
            ClipTimelineEvent::Selected(vec!["c4".into()]),
            "Ctrl takes a chosen clip away"
        );
        // S splits the chosen clips the playhead stands in, not on a locked track.
        assert_eq!(
            tl.handle(&mut st, key(Key::Char('s'))),
            ClipTimelineEvent::Split(vec!["c1".into()], 5.0)
        );
        assert_eq!(st.said.as_deref(), Some("harbor-wide split at 00:00:05:00"));
        assert_eq!(
            tl.handle(&mut st, key(Key::Delete)),
            ClipTimelineEvent::Delete(vec!["c1".into()], false)
        );
        assert_eq!(st.said.as_deref(), Some("Clip deleted"));
        // Shift with Delete or Backspace ripples, where the terminal reports the Shift.
        assert_eq!(
            tl.handle(&mut st, KeyPress::shift(Key::Backspace)),
            ClipTimelineEvent::Delete(vec!["c1".into()], true)
        );
        assert_eq!(st.said.as_deref(), Some("Clip deleted, the gap closed"));
        // PageDown and PageUp, and Shift with an arrow, step a second.
        let at = |e| match e {
            ClipTimelineEvent::Playhead(t) => t,
            e => panic!("the playhead moved: {e:?}"),
        };
        assert_eq!(at(tl.handle(&mut st, key(Key::PageDown))), 6.0);
        assert_eq!(at(tl.handle(&mut st, key(Key::PageUp))), 4.0);
        assert_eq!(at(tl.handle(&mut st, KeyPress::shift(Key::Right))), 6.0);
        assert_eq!(at(tl.handle(&mut st, KeyPress::shift(Key::Left))), 4.0);
        assert_eq!(KeyPress::named("shift-delete"), Some(KeyPress::shift(Key::Delete)));
        assert!(
            !KeyPress::shift(Key::Char('a')).shift,
            "a character carries its own Shift"
        );
        // Alt is never answered; , and . nudge, all or none.
        let alt = KeyPress {
            key: Key::Left,
            ctrl: false,
            alt: true,
            shift: false,
        };
        assert_eq!(tl.handle(&mut st, alt), ClipTimelineEvent::Ignored);
        assert_eq!(tl.handle(&mut st, key(Key::Char('.'))), ClipTimelineEvent::Moved);
        assert_eq!(
            st.said.as_deref(),
            Some("harbor-wide cannot go there"),
            "it would cover juniper-pan"
        );
        let one = ClipTimeline::new(&look, &tr, &cl, 20.0).selected(["c3"]).changes(true);
        let ClipTimelineEvent::Clips(ch) = one.handle(&mut st, key(Key::Char(','))) else {
            panic!("moved a frame")
        };
        assert_eq!(ch[0].id, "c3");
        assert!((ch[0].start.unwrap() - (2.0 - 1.0 / 30.0)).abs() < 1e-9);
    }

    #[test]
    fn a_pointer_scrubs_chooses_drags_and_trims() {
        let look = look();
        let tr = tracks();
        let cl = clips();
        let tl = ClipTimeline::new(&look, &tr, &cl, 20.0)
            .selects(true)
            .changes(true)
            .zoom(42.0);
        let mut st = ClipTimelineState::default();
        draw(&tl, &mut st, 120);
        // 42 px a second is 5 columns; the lanes start at column 23.
        let x = |t: f64| 23 + (t * 5.0) as u16;
        assert_eq!(
            tl.pointer(&mut st, at(PointerKind::Press, x(4.0), 1)),
            ClipTimelineEvent::Playhead(4.0)
        );
        assert_eq!(
            tl.pointer(&mut st, at(PointerKind::Drag, x(6.0), 1)),
            ClipTimelineEvent::Playhead(6.0)
        );
        tl.pointer(&mut st, at(PointerKind::Release, x(6.0), 1));
        // A press on the title chooses it; carried 3 s on it moves.
        assert_eq!(
            tl.pointer(&mut st, at(PointerKind::Press, x(4.0), 6)),
            ClipTimelineEvent::Selected(vec!["c3".into()])
        );
        tl.pointer(&mut st, at(PointerKind::Drag, x(7.0), 6));
        assert!(st.dragging());
        let buf = draw(&tl, &mut st, 120);
        assert!(snapshot::text(&buf).contains("Start 00:00:05:00"), "the card");
        assert_eq!(
            tl.pointer(&mut st, at(PointerKind::Release, x(7.0), 6)),
            ClipTimelineEvent::Clips(vec![ClipChange {
                id: "c3".into(),
                start: Some(5.0),
                ..ClipChange::default()
            }])
        );
        assert_eq!(st.said.as_deref(), Some("Tidevann moved to 00:00:05:00"));
        // Its end column is a grip: dragged, it trims, never past the end of a neighbor.
        tl.pointer(&mut st, at(PointerKind::Press, x(6.0) - 1, 6));
        tl.pointer(&mut st, at(PointerKind::Drag, x(8.0) - 1, 6));
        let ClipTimelineEvent::Clips(ch) = tl.pointer(&mut st, at(PointerKind::Release, x(8.0) - 1, 6)) else {
            panic!("trimmed")
        };
        assert!((ch[0].duration.unwrap() - 6.0).abs() < 0.3, "{ch:?}");
        // Escape puts a carried clip back.
        tl.pointer(&mut st, at(PointerKind::Press, x(4.0), 6));
        tl.pointer(&mut st, at(PointerKind::Drag, x(9.0), 6));
        assert_eq!(tl.handle(&mut st, key(Key::Escape)), ClipTimelineEvent::Moved);
        assert!(!st.dragging());
        // Let go on juniper-pan, it goes to the nearest free place beside it.
        tl.pointer(&mut st, at(PointerKind::Press, x(4.0), 3));
        tl.pointer(&mut st, at(PointerKind::Drag, x(18.0), 3));
        tl.pointer(&mut st, at(PointerKind::Release, x(18.0), 3));
        assert_eq!(
            st.said.as_deref(),
            Some("harbor-wide moved to 00:00:20:00"),
            "beside it"
        );
        // A press on an empty lane chooses none; a locked track's clip does not move.
        assert_eq!(
            tl.pointer(&mut st, at(PointerKind::Press, x(15.0), 6)),
            ClipTimelineEvent::Selected(vec![])
        );
        tl.pointer(&mut st, at(PointerKind::Press, x(5.0), 9));
        assert_eq!(
            tl.pointer(&mut st, at(PointerKind::Drag, x(8.0), 9)),
            ClipTimelineEvent::Ignored
        );
    }

    #[test]
    fn a_thing_from_outside_lands_where_a_track_takes_it() {
        let look = look();
        let tr = tracks();
        let cl = clips();
        let tl = ClipTimeline::new(&look, &tr, &cl, 30.0).drops(true).zoom(42.0);
        let mut st = ClipTimelineState::default();
        draw(&tl, &mut st, 120);
        let x = |t: f64| 23 + (t * 5.0) as u16;
        st.arrival = Some(Arrival::new(
            "harbor-night",
            Some(4.0),
            ArrivalPlace::At(Position::new(x(10.0), 6)),
        ));
        let buf = draw(&tl, &mut st, 120);
        assert!(row(&buf, 6).contains('╭') && row(&buf, 7).contains('╰'), "the landing");
        assert_eq!(
            tl.let_go(&mut st),
            ClipTimelineEvent::Dropped(sokkel_tui::clip_timeline::ClipDrop {
                label: "harbor-night".into(),
                track: "t1".into(),
                at: 10.0,
            })
        );
        assert_eq!(st.said.as_deref(), Some("harbor-night added to Titles at 00:00:10:00"));
        // A locked track takes nothing.
        st.arrival = Some(Arrival::new("x", None, ArrivalPlace::Track("a1".into())));
        assert_eq!(tl.let_go(&mut st), ClipTimelineEvent::Moved);
    }

    #[test]
    fn its_words_answer_by_message_id_and_say_the_samples() {
        let w = ClipTimelineWords::default();
        assert_eq!(w.by_id("clipTimeline.kinds.audio"), Some("Audio"));
        assert_eq!(w.by_id("clipTimeline.zoomFit"), Some("Fit"));
        assert_eq!(
            w.clip("harbor-wide", "00:00:04:00", "00:00:09:15"),
            "harbor-wide, 00:00:04:00 to 00:00:09:15"
        );
        assert_eq!(
            w.moved("harbor-wide", "00:00:06:00", Some("B-roll")),
            "harbor-wide moved to B-roll at 00:00:06:00"
        );
        assert_eq!(w.deleted(1200, false), "1,200 clips deleted");
        assert_eq!(w.deleted(1, true), "Clip deleted, the gap closed");
        assert_eq!(
            w.dropped("juniper-pan", "Video", "00:00:12:00"),
            "juniper-pan added to Video at 00:00:12:00"
        );
        assert_eq!(w.at("00:00:01:12"), "Playhead at 00:00:01:12");
    }
}

mod picture_zones {
    use super::{at, key, look, row};
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::style::{Color, Modifier};
    use ratatui::widgets::StatefulWidget;
    use sokkel_tui::{
        Key, KeyPress, PictureZone, PictureZones, PictureZonesEvent, PictureZonesState, PictureZonesWords, PointerKind,
        ZoneKind, ZoneTone, ZonesFocus,
    };

    fn zones() -> Vec<PictureZone> {
        vec![
            PictureZone::new(
                "quay",
                "Quay",
                ZoneKind::Region,
                [(0.1, 0.5), (0.5, 0.5), (0.5, 0.9), (0.1, 0.9)],
            ),
            PictureZone::new("fence", "Fence", ZoneKind::Line, [(0.0, 0.2), (1.0, 0.2)]).tone(ZoneTone::Critical),
        ]
    }

    fn draw(part: &PictureZones, st: &mut PictureZonesState) -> Buffer {
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 10));
        part.render(Rect::new(0, 0, 40, 10), &mut buf, st);
        buf
    }

    #[test]
    fn words_answer_by_message_id_and_say_a_corner() {
        let w = PictureZonesWords::default();
        assert_eq!(w.by_id("pictureZones.zones"), Some("Zones"));
        assert_eq!(
            w.by_id("pictureZones.drawing"),
            Some("Click or press Enter to add points; Enter on the last point finishes")
        );
        assert_eq!(w.point("Quay", 2), "Point 2 of Quay");
        assert_eq!(w.cursor(50, 25), "Cursor at 50% across, 25% down");
        assert_eq!(w.placed(3), "Point 3 placed");
        assert_eq!(w.by_id("pictureZones.placed"), Some("Point {place} placed"));
    }

    #[test]
    fn a_line_never_crosses_a_name() {
        let look = look();
        // The fence runs along row 2; Quay's name stands on row 4, above its first point. A line
        // through the name's row keeps off its letters.
        let mut zs = zones();
        zs.push(PictureZone::new(
            "wire",
            "Wire",
            ZoneKind::Line,
            [(0.0, 0.45), (1.0, 0.45)],
        ));
        let part = PictureZones::new(&look, &zs);
        let buf = draw(&part, &mut PictureZonesState::default());
        assert!(row(&buf, 4).contains("Quay"), "{:?}", row(&buf, 4));
        assert!(row(&buf, 1).contains("Fence"), "{:?}", row(&buf, 1));
        // The fence is dashed at rest: two cells of three.
        assert!(row(&buf, 2).contains("── ──"), "{:?}", row(&buf, 2));
    }

    #[test]
    fn a_region_is_filled_only_where_no_picture_is_drawn() {
        let look = look();
        let zs = zones();
        let fill = look.paint("picture-zones.primary.rest.container", "ground").unwrap();
        let fill = Color::Rgb(fill.0, fill.1, fill.2);
        let over = draw(&PictureZones::new(&look, &zs), &mut PictureZonesState::default());
        assert_ne!(over[(10, 7)].bg, fill);
        let bare = draw(
            &PictureZones::new(&look, &zs).picture(false),
            &mut PictureZonesState::default(),
        );
        assert_eq!(bare[(10, 7)].bg, fill);
    }

    #[test]
    fn each_tone_fills_and_edges_its_region_at_rest_and_picked() {
        let look = look();
        let rgb = |key: &str, field: &str| {
            let c = look.paint(key, field).unwrap();
            Color::Rgb(c.0, c.1, c.2)
        };
        for tone in [ZoneTone::Primary, ZoneTone::Warning, ZoneTone::Critical] {
            let zs = vec![zones().remove(0).tone(tone)];
            let name = tone.name();
            for picked in [false, true] {
                let state = if picked { "selected" } else { "rest" };
                let key = format!("picture-zones.{name}.{state}.container");
                let mut part = PictureZones::new(&look, &zs).picture(false);
                if picked {
                    part = part.selected("quay");
                }
                let buf = draw(&part, &mut PictureZonesState::default());
                assert_eq!(buf[(10, 7)].bg, rgb(&key, "ground"), "{key}");
                // The edge runs along row 5 from column 4 to 20.
                assert_eq!(buf[(10, 5)].fg, rgb(&key, "edge"), "{key}");
                let across = if picked { "━" } else { "─" };
                assert_eq!(buf[(10, 5)].symbol(), across, "{key}");
            }
        }
        let rest = look.paint("picture-zones.warning.rest.container", "ground");
        assert_ne!(rest, look.paint("picture-zones.warning.selected.container", "ground"));
    }

    #[test]
    fn the_larger_step_is_shift_with_an_arrow_and_the_page_keys() {
        let look = look();
        let zs = zones();
        let part = PictureZones::new(&look, &zs).selected("quay").changes(true);
        let mut st = PictureZonesState::default().focused(ZonesFocus::Handle(1));
        draw(&part, &mut st);
        let corner = |e: PictureZonesEvent| match e {
            PictureZonesEvent::ZonesChange(z) => z[0].points[1],
            e => panic!("the corner moves: {e:?}"),
        };
        // At 40 columns the fifth cell's middle is farther than five hundredths.
        let (x, _) = corner(part.handle(&mut st, KeyPress::shift(Key::Right)));
        assert!((x - 25.5 / 40.0).abs() < 1e-9, "{x}");
        let (x, _) = corner(part.handle(&mut st, key(Key::End)));
        assert!((x - 25.5 / 40.0).abs() < 1e-9, "{x}");
        let (x, _) = corner(part.handle(&mut st, key(Key::Home)));
        assert!((x - 15.5 / 40.0).abs() < 1e-9, "{x}");
        // Ten rows: five cells down from row 5 runs past the foot and is kept inside the picture.
        let (_, y) = corner(part.handle(&mut st, key(Key::PageUp)));
        assert!((y - 0.5 / 10.0).abs() < 1e-9, "{y}");
        let (_, y) = corner(part.handle(&mut st, KeyPress::shift(Key::Down)));
        assert_eq!(y, 1.0);
        let (_, y) = corner(part.handle(&mut st, key(Key::PageDown)));
        assert_eq!(y, 1.0);
        // In a wide picture five hundredths is farther than five cells.
        let mut wide = Buffer::empty(Rect::new(0, 0, 400, 10));
        part.render(Rect::new(0, 0, 400, 10), &mut wide, &mut st);
        let (x, _) = corner(part.handle(&mut st, KeyPress::shift(Key::Left)));
        assert!((x - 0.45).abs() < 1e-9, "{x}");
    }

    #[test]
    fn tab_reaches_each_handle_and_an_arrow_moves_its_corner_a_cell() {
        let look = look();
        let zs = zones();
        let part = PictureZones::new(&look, &zs).selected("quay").changes(true);
        let mut st = PictureZonesState::default();
        draw(&part, &mut st);
        assert_eq!(part.handle_cells(Rect::new(0, 0, 40, 10)).len(), 4);
        assert_eq!(part.handle(&mut st, key(Key::Tab)), PictureZonesEvent::Moved);
        assert_eq!(part.handle(&mut st, key(Key::Tab)), PictureZonesEvent::Moved);
        assert_eq!(st.focus, Some(ZonesFocus::Handle(1)));
        assert_eq!(part.tip(&st).as_deref(), Some("Point 2 of Quay"));
        let PictureZonesEvent::ZonesChange(moved) = part.handle(&mut st, key(Key::Right)) else {
            panic!("an arrow moves the corner");
        };
        // A hundredth is under a cell at 40 columns: the corner moves to the next cell's middle.
        let (x, y) = moved[0].points[1];
        assert!((x - 21.5 / 40.0).abs() < 1e-9, "{x}");
        assert_eq!(y, 0.5);
        let PictureZonesEvent::ZonesChange(moved) = part.handle(&mut st, key(Key::Up)) else {
            panic!("an arrow moves the corner");
        };
        assert!((moved[0].points[1].1 - 4.5 / 10.0).abs() < 1e-9);
        for _ in 0..3 {
            part.handle(&mut st, key(Key::Tab));
        }
        assert_eq!(st.focus, None, "past the last handle it is the app's");
    }

    #[test]
    fn a_press_picks_a_zone_and_lets_it_go() {
        let look = look();
        let zs = zones();
        let mut st = PictureZonesState::default();
        let part = PictureZones::new(&look, &zs).selects(true);
        draw(&part, &mut st);
        assert_eq!(
            part.pointer(&mut st, at(PointerKind::Press, 10, 7)),
            PictureZonesEvent::Select(Some("quay".into()))
        );
        assert_eq!(
            part.pointer(&mut st, at(PointerKind::Press, 30, 2)),
            PictureZonesEvent::Select(Some("fence".into()))
        );
        let part = PictureZones::new(&look, &zs).selects(true).selected("quay");
        assert_eq!(
            part.pointer(&mut st, at(PointerKind::Press, 10, 7)),
            PictureZonesEvent::Select(None)
        );
        assert_eq!(
            part.pointer(&mut st, at(PointerKind::Press, 35, 8)),
            PictureZonesEvent::Ignored
        );
    }

    #[test]
    fn a_handle_is_dragged() {
        let look = look();
        let zs = zones();
        let part = PictureZones::new(&look, &zs).selected("quay").changes(true);
        let mut st = PictureZonesState::default();
        draw(&part, &mut st);
        assert_eq!(
            part.pointer(&mut st, at(PointerKind::Press, 20, 5)),
            PictureZonesEvent::Moved
        );
        assert_eq!(st.dragging(), Some(1));
        let PictureZonesEvent::ZonesChange(moved) = part.pointer(&mut st, at(PointerKind::Drag, 30, 3)) else {
            panic!("a drag moves the corner");
        };
        assert_eq!(moved[0].points[1], (30.5 / 40.0, 3.5 / 10.0));
        part.pointer(&mut st, at(PointerKind::Release, 30, 3));
        assert_eq!(st.dragging(), None);
    }

    #[test]
    fn drawing_adds_points_and_hands_them_back() {
        let look = look();
        let zs = zones();
        let part = PictureZones::new(&look, &zs).draws(Some(ZoneKind::Region));
        let mut st = PictureZonesState::default();
        let buf = draw(&part, &mut st);
        assert!(row(&buf, 8).contains("Click or press Enter"), "{:?}", row(&buf, 8));
        assert!(matches!(
            part.pointer(&mut st, at(PointerKind::Press, 5, 1)),
            PictureZonesEvent::Point(_)
        ));
        part.pointer(&mut st, at(PointerKind::Press, 15, 1));
        // Two points are too few for a region: Enter sets them aside.
        assert_eq!(part.handle(&mut st, key(Key::Enter)), PictureZonesEvent::Moved);
        assert!(st.drawn.is_empty());
        for (x, y) in [(5, 1), (15, 1), (15, 6)] {
            part.pointer(&mut st, at(PointerKind::Press, x, y));
        }
        // A press on the last point's cell finishes, as a double press does.
        let PictureZonesEvent::Drawn(points) = part.pointer(&mut st, at(PointerKind::Press, 15, 6)) else {
            panic!("the drawn zone is handed back");
        };
        assert_eq!(points.len(), 3);
        part.pointer(&mut st, at(PointerKind::Press, 5, 1));
        assert_eq!(part.handle(&mut st, key(Key::Escape)), PictureZonesEvent::DrawCancel);
        assert!(st.drawn.is_empty());
        assert_eq!(
            part.tip(&st).as_deref(),
            Some("Click or press Enter to add points; Enter on the last point finishes")
        );
    }

    #[test]
    fn the_cursor_moves_a_cell_and_enter_places_a_point_at_it() {
        let look = look();
        let zs = zones();
        let part = PictureZones::new(&look, &zs).draws(Some(ZoneKind::Line));
        let mut st = PictureZonesState::default().focused(ZonesFocus::Draw);
        let buf = draw(&part, &mut st);
        // In the middle cell at the start, in reverse video.
        assert_eq!(st.cursor(), (0.5, 0.5));
        assert!(buf[(20, 5)].modifier.contains(Modifier::REVERSED));
        assert_eq!(part.handle(&mut st, key(Key::Left)), PictureZonesEvent::Moved);
        assert_eq!(st.cursor(), (19.5 / 40.0, 5.5 / 10.0), "a cell, to its middle");
        assert_eq!(part.tip(&st).as_deref(), Some("Cursor at 49% across, 55% down"));
        assert_eq!(
            part.handle(&mut st, KeyPress::shift(Key::Left)),
            PictureZonesEvent::Moved
        );
        assert_eq!(st.cursor().0, 14.5 / 40.0, "five with Shift");
        part.handle(&mut st, key(Key::PageUp));
        assert_eq!(st.cursor().1, 0.5 / 10.0, "five up, kept inside");
        part.handle(&mut st, key(Key::End));
        assert_eq!(st.cursor().0, 19.5 / 40.0);
        let PictureZonesEvent::Point(p) = part.handle(&mut st, key(Key::Enter)) else {
            panic!("Enter places a point at the cursor");
        };
        assert_eq!(p, st.cursor());
        assert_eq!(part.tip(&st).as_deref(), Some("Point 1 placed"));
        for _ in 0..3 {
            part.handle(&mut st, key(Key::Down));
        }
        assert!(matches!(
            part.handle(&mut st, key(Key::Enter)),
            PictureZonesEvent::Point(_)
        ));
        assert_eq!(st.drawn.len(), 2);
        // On the last point's cell Enter finishes.
        let PictureZonesEvent::Drawn(points) = part.handle(&mut st, key(Key::Enter)) else {
            panic!("Enter on the last point finishes");
        };
        assert_eq!(points.len(), 2);
        // A press moves the cursor to its point.
        part.pointer(&mut st, at(PointerKind::Press, 30, 8));
        assert_eq!(st.cursor(), (30.5 / 40.0, 8.5 / 10.0));
    }

    #[test]
    fn a_new_draw_starts_afresh_with_the_cursor_in_the_middle() {
        let look = look();
        let zs = zones();
        let line = PictureZones::new(&look, &zs).draws(Some(ZoneKind::Line));
        let mut st = PictureZonesState::default()
            .focused(ZonesFocus::Draw)
            .drawing([(0.2, 0.2)]);
        draw(&line, &mut st);
        assert_eq!(st.drawn.len(), 1, "the first draw keeps the points it was given");
        line.handle(&mut st, key(Key::Left));
        line.handle(&mut st, key(Key::Enter));
        assert_ne!(st.cursor(), (0.5, 0.5));
        assert_eq!(st.drawn.len(), 2);
        // The same draw again keeps the cursor where it stands.
        draw(&line, &mut st);
        assert_ne!(st.cursor(), (0.5, 0.5));
        // Another draw: the points go and the cursor is in the middle again.
        let region = PictureZones::new(&look, &zs).draws(Some(ZoneKind::Region));
        let buf = draw(&region, &mut st);
        assert_eq!(st.cursor(), (0.5, 0.5));
        assert!(st.drawn.is_empty());
        assert!(buf[(20, 5)].modifier.contains(Modifier::REVERSED));
        // Off and on again, from a key.
        region.handle(&mut st, key(Key::Right));
        let off = PictureZones::new(&look, &zs);
        draw(&off, &mut st);
        region.handle(&mut st, key(Key::Down));
        assert_eq!(st.cursor(), (20.5 / 40.0, 6.5 / 10.0), "from the middle, a cell down");
    }

    #[test]
    fn the_names_are_a_list_of_one_tab_stop() {
        let look = look();
        let zs = vec![
            PictureZone::new("quay", "Quay", ZoneKind::Region, [(0.1, 0.5), (0.3, 0.5), (0.2, 0.9)]),
            PictureZone::new("gate", "Gate", ZoneKind::Region, [(0.6, 0.5), (0.8, 0.5), (0.7, 0.9)]),
            PictureZone::new("fence", "Fence", ZoneKind::Line, [(0.1, 0.2), (0.9, 0.2)]),
        ];
        let part = PictureZones::new(&look, &zs)
            .selects(true)
            .selected("gate")
            .changes(true);
        let mut st = PictureZonesState::default();
        draw(&part, &mut st);
        assert_eq!(part.handle(&mut st, key(Key::Tab)), PictureZonesEvent::Moved);
        assert_eq!(st.focus, Some(ZonesFocus::List), "the list first, on the picked zone");
        assert_eq!(part.tip(&st).as_deref(), Some("Zones: Gate"));
        assert_eq!(part.handle(&mut st, key(Key::Down)), PictureZonesEvent::Moved);
        assert_eq!(part.tip(&st).as_deref(), Some("Zones: Fence"));
        part.handle(&mut st, key(Key::Right));
        assert_eq!(part.tip(&st).as_deref(), Some("Zones: Fence"), "stopping at the end");
        part.handle(&mut st, key(Key::Home));
        assert_eq!(part.tip(&st).as_deref(), Some("Zones: Quay"));
        part.handle(&mut st, key(Key::Up));
        assert_eq!(part.tip(&st).as_deref(), Some("Zones: Quay"), "stopping at the start");
        part.handle(&mut st, key(Key::End));
        part.handle(&mut st, key(Key::Left));
        assert_eq!(
            part.handle(&mut st, key(Key::Enter)),
            PictureZonesEvent::Select(None),
            "the picked one let go"
        );
        part.handle(&mut st, key(Key::Up));
        assert_eq!(
            part.handle(&mut st, key(Key::Char(' '))),
            PictureZonesEvent::Select(Some("quay".into()))
        );
        // One stop: Tab goes on to the picked zone's handles.
        assert_eq!(part.handle(&mut st, key(Key::Tab)), PictureZonesEvent::Moved);
        assert_eq!(st.focus, Some(ZonesFocus::Handle(0)));
        assert_eq!(part.handle(&mut st, key(Key::BackTab)), PictureZonesEvent::Moved);
        assert_eq!(st.focus, Some(ZonesFocus::List));
        // Its name ringed beside its chip, the list's place kept.
        let buf = draw(&part, &mut st);
        let y = (0..10).find(|y| row(&buf, *y).contains("Quay")).expect("Quay's name");
        let x = row(&buf, y).split("Quay").next().unwrap().chars().count() as u16;
        let g = look.glyphs();
        assert_eq!(buf[(x - 2, y)].symbol(), g.ring_start, "{:?}", row(&buf, y));
        assert_eq!(buf[(x + 5, y)].symbol(), g.ring_end);
        // Without onSelect, or while drawing, there is no list.
        let quiet = PictureZones::new(&look, &zs);
        let mut st = PictureZonesState::default();
        assert_eq!(quiet.handle(&mut st, key(Key::Tab)), PictureZonesEvent::Ignored);
        let drawing = PictureZones::new(&look, &zs).selects(true).draws(Some(ZoneKind::Line));
        drawing.handle(&mut st, key(Key::Tab));
        assert_eq!(st.focus, Some(ZonesFocus::Draw));
    }
}

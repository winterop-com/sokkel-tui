//! The checkbox field, the progress cell and the refresh control: their cells, states, keys and
//! presses.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use sokkel_tui::{
    CheckboxField, CheckboxList, CheckboxTone, Depth, Key, KeyPress, Kind, Look, Pointer, PointerKind, ProgressCell,
    ProgressState, ProgressTone, Quiet, RefreshControl, RefreshEvent, RefreshFocus, RefreshState, RefreshWords, Scheme,
    progress_count_chars, progress_share, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn draw(w: u16, h: u16, f: impl FnOnce(&mut ratatui::Frame)) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(f).unwrap();
    term.backend().buffer().clone()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

fn press(x: u16, y: u16) -> Pointer {
    Pointer {
        kind: PointerKind::Press,
        at: Position::new(x, y),
        clicks: 1,
        ctrl: false,
        shift: false,
    }
}

#[test]
fn a_checkbox_field_is_its_box_a_column_and_its_label() {
    let look = look();
    let g = look.glyphs();
    let field = CheckboxField::new(&look, true, "Retry sync-inventory");
    let buf = draw(40, 1, |f| f.render_widget(&field, f.area()));
    let r = row(&buf, 0);
    assert!(
        r.starts_with(&format!(" {} Retry sync-inventory", g.checkbox_on)),
        "{r}"
    );
    assert_eq!(buf[(1, 0)].fg, look.fill("checkbox-field.base.checked.box", "ground"));
    let off = CheckboxField::new(&look, false, "Retry");
    let buf = draw(40, 1, |f| f.render_widget(&off, f.area()));
    assert_eq!(buf[(1, 0)].symbol(), g.checkbox_off);
    assert_eq!(buf[(1, 0)].fg, look.token("muted-foreground"));
    let mixed = CheckboxField::new(&look, true, "Every job").indeterminate(true);
    let buf = draw(40, 1, |f| f.render_widget(&mixed, f.area()));
    assert_eq!(buf[(1, 0)].symbol(), g.checkbox_mixed);
}

#[test]
fn a_long_label_and_its_description_wrap_under_themselves() {
    let look = look();
    let field = CheckboxField::new(&look, false, "Keep the last run's logs for rebuild-index")
        .description("The logs are kept for 14 days before they are removed.");
    assert!(field.height(30) > 2);
    let h = field.height(30);
    let buf = draw(30, h, |f| f.render_widget(&field, f.area()));
    // Every line of words starts at the label's column, under itself.
    for y in 1..h {
        assert_eq!(buf[(2, y)].symbol(), " ", "row {y}: {}", row(&buf, y));
        assert_ne!(buf[(3, y)].symbol(), " ", "row {y}: {}", row(&buf, y));
    }
    assert_eq!(
        buf[(4, h - 1)].fg,
        look.fill("checkbox-field.base.rest.description", "ink")
    );
}

#[test]
fn focus_rings_the_box_and_quiet_mutes_the_label() {
    let look = look();
    let g = look.glyphs();
    let field = CheckboxField::new(&look, true, "Rotate the key")
        .quiet(Quiet::Checked)
        .focused(true);
    let buf = draw(30, 1, |f| f.render_widget(&field, f.area()));
    assert_eq!(buf[(0, 0)].symbol(), g.ring_start);
    assert_eq!(buf[(2, 0)].symbol(), g.ring_end);
    assert_eq!(buf[(3, 0)].fg, look.fill("checkbox-field.base.quiet.label", "ink"));
    assert!(buf[(3, 0)].modifier.contains(Modifier::CROSSED_OUT));
    // Quiet while unticked: muted, not struck.
    let field = CheckboxField::new(&look, true, "larkspur").quiet(Quiet::Unchecked);
    let buf = draw(30, 1, |f| f.render_widget(&field, f.area()));
    assert_eq!(buf[(3, 0)].fg, look.token("foreground"));
}

#[test]
fn a_dot_leads_the_label_in_its_kind_color() {
    let look = look();
    let field = CheckboxField::new(&look, true, "larkspur").dot(Kind::Violet);
    let buf = draw(30, 1, |f| f.render_widget(&field, f.area()));
    assert_eq!(buf[(3, 0)].symbol(), look.glyphs().status_dot);
    assert_eq!(buf[(3, 0)].fg, look.token("kind-violet"));
    assert!(row(&buf, 0).contains(" larkspur"));
}

#[test]
fn the_critical_tone_frames_the_row() {
    let look = look();
    let field = CheckboxField::new(&look, false, "I understand").tone(CheckboxTone::Critical);
    assert_eq!(field.height(30), 3);
    let buf = draw(30, 3, |f| f.render_widget(&field, f.area()));
    let edge = look.fill("checkbox-field.critical.rest.container", "edge");
    assert_eq!(buf[(0, 0)].fg, edge);
    assert_eq!(buf[(0, 1)].fg, edge);
    assert_eq!(buf[(2, 1)].symbol(), look.glyphs().checkbox_off);
    // No hover wash in the critical tone.
    let hovered = field.clone().hovered(true);
    let again = draw(30, 3, |f| f.render_widget(&hovered, f.area()));
    assert_eq!(again, buf);
}

#[test]
fn keys_and_presses_tick_it_unless_shut() {
    let look = look();
    let field = CheckboxField::new(&look, false, "Pause import-orders").description("Until it is resumed");
    assert!(field.toggles(KeyPress::from(Key::Char(' '))));
    assert!(field.toggles(KeyPress::from(Key::Enter)));
    assert!(!field.toggles(KeyPress::from(Key::Char('x'))));
    let area = Rect::new(0, 0, 40, 4);
    // Anywhere on its rows, the description's too; not under them.
    assert!(field.pointer(area, press(30, 0)));
    assert!(field.pointer(area, press(10, 1)));
    assert!(!field.pointer(area, press(10, 3)));

    let shut = field.clone().reason(Some("Only grace can change this"));
    assert!(shut.is_stop());
    assert!(!shut.toggles(KeyPress::from(Key::Enter)));
    assert!(!shut.pointer(area, press(4, 0)));
    assert_eq!(shut.tip().as_deref(), Some("Only grace can change this"));
    let buf = draw(40, 2, |f| f.render_widget(&shut.clone().focused(true), f.area()));
    assert_eq!(buf[(1, 0)].fg, look.token("faint"));
    assert_eq!(buf[(3, 0)].fg, look.token("faint"));
    // A shut box keeps its ring: it is still a stop.
    assert_eq!(buf[(0, 0)].symbol(), look.glyphs().ring_start);

    let off = field.disabled(true);
    assert!(!off.is_stop());
    assert!(!off.toggles(KeyPress::from(Key::Char(' '))));
    assert_eq!(off.tip(), None);
}

#[test]
fn a_list_stacks_its_fields_under_its_title() {
    let look = look();
    let list = CheckboxList::new(
        &look,
        [
            CheckboxField::new(&look, true, "harbor"),
            CheckboxField::new(&look, false, "juniper"),
        ],
    )
    .title("Calendars");
    assert_eq!(list.height(30), 3);
    let buf = draw(30, 3, |f| f.render_widget(&list, f.area()));
    assert!(row(&buf, 0).starts_with("Calendars"));
    assert!(row(&buf, 2).contains("juniper"));
    assert_eq!(list.pointer(Rect::new(0, 0, 30, 3), press(12, 2)), Some(1));
    assert_eq!(list.pointer(Rect::new(0, 0, 30, 3), press(12, 0)), None);
}

#[test]
fn a_progress_cell_is_its_track_a_column_and_its_count() {
    let look = look();
    let cell = ProgressCell::new(&look, 2, 4);
    let buf = draw(20, 1, |f| f.render_widget(&cell, f.area()));
    let r = row(&buf, 0);
    assert!(r.ends_with("2/4"), "{r}");
    // The count's room is max/max's (3), a column, and the track in the rest: 16 columns, 8 filled.
    let ind = look.fill_ink("progress-cell.base.rest.indicator").unwrap();
    let track = look.fill_ink("progress-cell.base.rest.track").unwrap();
    assert_eq!(buf[(7, 0)].fg, look.terminal(ind));
    assert_eq!(buf[(8, 0)].fg, look.terminal(track));
    assert_eq!(buf[(15, 0)].fg, look.terminal(track));
    assert_eq!(buf[(16, 0)].symbol(), " ");
    assert_eq!(buf[(0, 0)].symbol(), look.glyphs().heavy_rule);
    assert_eq!(buf[(17, 0)].fg, look.fill("progress-cell.base.rest.count", "ink"));
}

#[test]
fn a_progress_cells_state_comes_from_its_count() {
    let look = look();
    let c = |v, m| ProgressCell::new(&look, v, m);
    assert_eq!(c(1, 3).state(), ProgressState::Rest);
    assert_eq!(c(1, 3).tone(ProgressTone::Good).state(), ProgressState::Good);
    assert_eq!(c(3, 3).state(), ProgressState::Done);
    assert_eq!(c(9, 3).state(), ProgressState::Done);
    assert_eq!(c(9, 3).count(), "3/3");
    assert_eq!(c(0, 3).state(), ProgressState::Zero);
    assert_eq!(c(-2, 3).count(), "0/3");
    assert_eq!(c(0, 0).state(), ProgressState::Zero);
    assert_eq!(c(0, 0).count(), "0/0");
    assert_eq!(c(3, 3).failed(true).state(), ProgressState::Failed);
    // A column sorts by the share: 1 of 2 before 7 of 12 before 2 of 3.
    assert!(progress_share(1, 2) < progress_share(7, 12));
    assert!(progress_share(7, 12) < progress_share(2, 3));
    assert_eq!(progress_share(4, 0), 0.0);
    assert_eq!(progress_count_chars(12), 5);
    assert_eq!(c(1200, 1500).say(), "1,200 of 1,500");
    assert_eq!(c(2, 3).say(), "2 of 3");

    // Nothing done: no indicator, the count in the zero ink.
    let buf = draw(16, 1, |f| f.render_widget(&c(0, 5), f.area()));
    let track = look.terminal(look.fill_ink("progress-cell.base.rest.track").unwrap());
    assert_eq!(buf[(0, 0)].fg, track);
    assert_eq!(buf[(15, 0)].fg, look.fill("progress-cell.base.zero.count", "ink"));
    // Failed: critical and critical-ink.
    let buf = draw(16, 1, |f| f.render_widget(&c(4, 5).failed(true), f.area()));
    assert_eq!(
        buf[(0, 0)].fg,
        look.terminal(look.fill_ink("progress-cell.base.failed.indicator").unwrap())
    );
    assert_eq!(buf[(15, 0)].fg, look.fill("progress-cell.base.failed.count", "ink"));
    // Done: good, full.
    let buf = draw(16, 1, |f| f.render_widget(&c(5, 5), f.area()));
    let good = look.terminal(look.fill_ink("progress-cell.base.done.indicator").unwrap());
    assert_eq!(buf[(11, 0)].fg, good);
}

#[test]
fn quiet_draws_each_piece_in_its_faded_form() {
    let look = look();
    let quiet = ProgressCell::new(&look, 1, 4).quiet(true);
    let buf = draw(16, 1, |f| f.render_widget(&quiet, f.area()));
    let faded = |k: &str, field: &str| look.terminal(look.faded_as(k, field, "quiet").unwrap());
    assert_eq!(buf[(0, 0)].fg, faded("progress-cell.base.rest.indicator", "ground"));
    assert_eq!(buf[(11, 0)].fg, faded("progress-cell.base.rest.track", "ground"));
    assert_eq!(buf[(15, 0)].fg, faded("progress-cell.base.rest.count", "ink"));
    // A state the contract resolves no faded form for keeps its color, dimmed.
    let done = ProgressCell::new(&look, 4, 4).quiet(true);
    let buf = draw(16, 1, |f| f.render_widget(&done, f.area()));
    assert!(buf[(0, 0)].modifier.contains(Modifier::DIM));
}

#[test]
fn without_color_the_track_past_the_share_is_the_light_rule() {
    let look = look().with_depth(Depth::None);
    let buf = draw(16, 1, |f| f.render_widget(&ProgressCell::new(&look, 1, 2), f.area()));
    let g = look.glyphs();
    assert_eq!(buf[(0, 0)].symbol(), g.heavy_rule);
    assert_eq!(buf[(11, 0)].symbol(), g.rule);
}

#[test]
fn the_refresh_controls_interval_is_written_from_its_words() {
    let w = RefreshWords::default();
    assert_eq!(w.interval(0), "Off");
    assert_eq!(w.interval(10), "10s");
    assert_eq!(w.interval(60), "1m");
    assert_eq!(w.interval(300), "5m");
    assert_eq!(w.interval(90), "1.5m");
}

#[test]
fn the_refresh_control_is_its_updated_words_and_its_group() {
    let look = look();
    let control = RefreshControl::new(&look, 30).updated("updated 2 min ago");
    let w = control.width();
    let state = RefreshState::default();
    let buf = draw(w, 1, |f| control.render(f.area(), f.buffer_mut(), &state));
    let r = row(&buf, 0);
    assert!(r.starts_with("updated 2 min ago "), "{r}");
    assert!(r.contains(look.glyphs().retry), "{r}");
    assert!(r.contains("30s"), "{r}");
    assert!(r.contains(look.glyphs().chevron_down), "{r}");
    // No pause without onPausedChange.
    assert_eq!(control.stops(), vec![RefreshFocus::Refresh, RefreshFocus::Interval]);
    // Below sm the updated words are left out.
    let narrow = control.clone().window(60);
    assert!(narrow.width() < w);
    // A pause while an interval is set; none while it is off.
    let pausable = RefreshControl::new(&look, 30).paused(false);
    assert_eq!(
        pausable.stops(),
        vec![RefreshFocus::Refresh, RefreshFocus::Pause, RefreshFocus::Interval]
    );
    assert_eq!(RefreshControl::new(&look, 0).paused(false).stops().len(), 2);
}

#[test]
fn the_refresh_controls_keys() {
    let look = look();
    let control = RefreshControl::new(&look, 30).paused(false);
    let mut state = RefreshState {
        focus: Some(RefreshFocus::Refresh),
        ..RefreshState::default()
    };
    let enter = KeyPress::from(Key::Enter);
    assert_eq!(control.handle(&mut state, enter), RefreshEvent::Refresh);
    state.focus = Some(RefreshFocus::Pause);
    assert_eq!(control.handle(&mut state, enter), RefreshEvent::Paused(true));
    assert_eq!(control.tip(&state).as_deref(), Some("Pause"));
    let paused = RefreshControl::new(&look, 30).paused(true);
    assert_eq!(paused.handle(&mut state, enter), RefreshEvent::Paused(false));
    assert_eq!(paused.tip(&state).as_deref(), Some("Resume"));
    // The interval opens its menu on Down; a choice sets the interval and closes it.
    state.focus = Some(RefreshFocus::Interval);
    assert_eq!(control.tip(&state).as_deref(), Some("Refresh every: 30s"));
    assert_eq!(
        control.handle(&mut state, KeyPress::from(Key::Down)),
        RefreshEvent::Menu
    );
    assert!(state.menu.open);
    control.handle(&mut state, KeyPress::from(Key::Down));
    assert_eq!(control.handle(&mut state, enter), RefreshEvent::Interval(10));
    assert!(!state.menu.open);
    assert_eq!(state.focus, Some(RefreshFocus::Interval));
    // Escape closes it without a choice.
    control.handle(&mut state, enter);
    assert!(state.menu.open);
    assert_eq!(
        control.handle(&mut state, KeyPress::from(Key::Escape)),
        RefreshEvent::Menu
    );
    assert!(!state.menu.open);
}

#[test]
fn the_refresh_controls_presses() {
    let look = look();
    let control = RefreshControl::new(&look, 60).paused(false);
    let mut state = RefreshState::default();
    let area = Rect::new(0, 0, control.width(), 1);
    let window = Rect::new(0, 0, 40, 12);
    let areas = control.areas(area, &state);
    let at = |f: RefreshFocus| areas.iter().find(|(g, _)| *g == f).unwrap().1;
    let r = at(RefreshFocus::Refresh);
    assert_eq!(
        control.pointer(&mut state, area, window, press(r.x + 1, 0)),
        RefreshEvent::Refresh
    );
    let p = at(RefreshFocus::Pause);
    assert_eq!(
        control.pointer(&mut state, area, window, press(p.x + 1, 0)),
        RefreshEvent::Paused(true)
    );
    let i = at(RefreshFocus::Interval);
    assert_eq!(
        control.pointer(&mut state, area, window, press(i.x + 1, 0)),
        RefreshEvent::Menu
    );
    assert!(state.menu.open);
    // The menu's rows under the interval, Off first: a press on 5m sets it.
    let buf = draw(40, 12, |f| {
        control.render(area, f.buffer_mut(), &state);
        control.render_menu(area, window, f.buffer_mut(), &state);
    });
    let y = (0..12)
        .find(|y| row(&buf, *y).contains("5m"))
        .expect("the menu's 5m row");
    let line = row(&buf, y);
    let x = sokkel_tui::text::width(&line[..line.find("5m").unwrap()]) as u16;
    assert_eq!(
        control.pointer(&mut state, area, window, press(x, y)),
        RefreshEvent::Interval(300)
    );
}

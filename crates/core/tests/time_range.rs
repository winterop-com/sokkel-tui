//! The time range picker: its trigger, presets, the span picked in the calendar, the limits, the
//! times and the keys.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use sokkel_tui::{
    Day, Key, KeyPress, Look, Moment, Pointer, PointerKind, RangeFocus, RangeLimits, RangePreset, Scheme,
    TimeRangeEvent, TimeRangePicker, TimeRangeState, TimeRangeValue, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn day(y: i32, m: u32, d: u32) -> Day {
    Day::new(y, m, d).unwrap()
}

const TODAY: (i32, u32, u32) = (2026, 10, 20);

fn today() -> Day {
    day(TODAY.0, TODAY.1, TODAY.2)
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn custom(from: Day, to: Day) -> TimeRangeValue {
    TimeRangeValue::Custom {
        from: Moment::midnight(from),
        to: Moment::midnight(to),
    }
}

/// Draw the trigger at the window's start and the popover, as an app would each frame.
fn frame(picker: &TimeRangePicker, state: &mut TimeRangeState, w: u16, h: u16) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| {
        let area = f.area();
        f.render_stateful_widget(picker, Rect::new(0, 0, picker.width(), 1), state);
        picker.render_popover(area, f.buffer_mut(), state);
    })
    .unwrap();
    term.backend().buffer().clone()
}

fn text(buf: &Buffer) -> String {
    snapshot::text(buf)
}

fn opened(picker: &TimeRangePicker, w: u16, h: u16) -> TimeRangeState {
    let mut s = TimeRangeState::new().focused(RangeFocus::Trigger);
    frame(picker, &mut s, w, h);
    assert_eq!(
        picker.handle(&mut s, Rect::new(0, 0, w, h), key(Key::Enter)),
        TimeRangeEvent::Opened
    );
    s
}

#[test]
fn the_trigger_names_the_preset_or_the_span() {
    let look = look();
    let p = TimeRangePicker::new(&look, TimeRangeValue::Preset("7d".into())).today(today());
    assert_eq!(p.label(), "Last 7 days");
    let p = TimeRangePicker::new(&look, custom(day(2026, 10, 3), day(2026, 10, 17)));
    assert_eq!(p.label(), "Oct 3 to Oct 17, 2026");
    let at = |d: Day, t: &str| Moment::at(d, t);
    let p = TimeRangePicker::new(
        &look,
        TimeRangeValue::Custom {
            from: at(day(2026, 10, 3), "09:00"),
            to: at(day(2026, 10, 17), "17:30"),
        },
    );
    assert_eq!(p.label(), "Oct 3, 09:00 to Oct 17, 2026, 17:30");
    let p = TimeRangePicker::new(
        &look,
        TimeRangeValue::Custom {
            from: at(day(2026, 10, 3), "09:00"),
            to: at(day(2026, 10, 3), "17:30"),
        },
    );
    assert_eq!(p.label(), "Oct 3, 2026, 09:00 to 17:30");
    let mut s = TimeRangeState::new();
    let buf = frame(&p, &mut s, 60, 3);
    let top = text(&buf).lines().next().unwrap().to_string();
    assert!(top.contains("Oct 3, 2026, 09:00 to 17:30"), "{top}");
    assert!(top.contains(look.glyphs().chevron_down), "{top}");
}

#[test]
fn the_default_presets_say_their_words_with_counts() {
    let look = look();
    let p = TimeRangePicker::new(&look, TimeRangeValue::Preset("1h".into()));
    let names: Vec<String> = RangePreset::defaults().iter().map(|r| p.preset_name(r)).collect();
    assert_eq!(
        names,
        [
            "Last hour",
            "Last 24 hours",
            "Last 7 days",
            "Last 30 days",
            "Last 90 days"
        ]
    );
    let mut words = sokkel_tui::TimeRangeWords::default();
    assert_eq!(words.last_days.say(1200), "Last 1,200 days");
    assert_eq!(words.longest.say(1), "At most 1 day");
    words.last_days = sokkel_tui::Plural::new("Siste dag", "Siste {count} dager");
    let p = p.words(words);
    assert_eq!(p.preset_name(&RangePreset::defaults()[2]), "Siste 7 dager");
}

#[test]
fn a_preset_reaching_outside_the_limits_is_turned_off_never_shortened() {
    let look = look();
    let p = TimeRangePicker::new(&look, TimeRangeValue::Preset("7d".into()))
        .today(today())
        .max_days(30);
    let d = RangePreset::defaults();
    assert!(!p.preset_off(&d[3]));
    assert!(p.preset_off(&d[4]));
    // min: the last 30 days start on Sep 21.
    let p = TimeRangePicker::new(&look, TimeRangeValue::Preset("7d".into()))
        .today(today())
        .min(day(2026, 10, 1));
    assert!(!p.preset_off(&d[2]));
    assert!(p.preset_off(&d[3]));
    // max before today: a relative preset ends on max; an absolute one past it is off.
    let q = RangePreset::absolute("q3", "Q3", day(2026, 7, 1), day(2026, 9, 30));
    assert_eq!(
        d[2].span(today(), Some(day(2026, 10, 10))),
        Some((day(2026, 10, 4), day(2026, 10, 10)))
    );
    let p = TimeRangePicker::new(&look, TimeRangeValue::Preset("7d".into()))
        .today(today())
        .max(day(2026, 9, 15));
    assert!(p.preset_off(&q));
    assert!(!p.preset_off(&d[2]));
}

#[test]
fn a_preset_applies_at_once_and_one_turned_off_takes_no_press() {
    let look = look();
    let p = TimeRangePicker::new(&look, TimeRangeValue::Preset("24h".into()))
        .today(today())
        .max_days(30);
    let window = Rect::new(0, 0, 120, 30);
    let mut s = opened(&p, 120, 30);
    // Focus opens on the chosen preset.
    assert_eq!(s.focus, RangeFocus::Preset(1));
    s.focus = RangeFocus::Preset(4);
    assert_eq!(p.tip(&s).as_deref(), Some("At most 30 days"));
    assert_eq!(p.handle(&mut s, window, key(Key::Enter)), TimeRangeEvent::Ignored);
    assert!(s.open);
    s.focus = RangeFocus::Preset(2);
    assert_eq!(
        p.handle(&mut s, window, key(Key::Char(' '))),
        TimeRangeEvent::Change(TimeRangeValue::Preset("7d".into()))
    );
    assert!(!s.open);
    assert_eq!(s.focus, RangeFocus::Trigger);
}

#[test]
fn tab_goes_through_the_presets_the_chevrons_the_day_and_apply_round_again() {
    let look = look();
    let p = TimeRangePicker::new(&look, custom(day(2026, 10, 3), day(2026, 10, 17))).today(today());
    let window = Rect::new(0, 0, 120, 30);
    let mut s = opened(&p, 120, 30);
    // A custom span: focus on the first preset.
    assert_eq!(s.focus, RangeFocus::Preset(0));
    let mut seen = vec![s.focus];
    for _ in 0..8 {
        p.handle(&mut s, window, key(Key::Tab));
        seen.push(s.focus);
    }
    assert_eq!(
        seen,
        [
            RangeFocus::Preset(0),
            RangeFocus::Preset(1),
            RangeFocus::Preset(2),
            RangeFocus::Preset(3),
            RangeFocus::Preset(4),
            RangeFocus::Back,
            RangeFocus::Next,
            RangeFocus::Day,
            RangeFocus::Apply,
        ]
    );
    p.handle(&mut s, window, key(Key::Tab));
    assert_eq!(s.focus, RangeFocus::Preset(0));
    p.handle(&mut s, window, KeyPress::new(Key::BackTab));
    assert_eq!(s.focus, RangeFocus::Apply);
    // Below sm the popover holds the presets alone.
    assert_eq!(p.stops(Rect::new(0, 0, 60, 30)).len(), 5);
}

#[test]
fn a_span_is_picked_by_the_keyboard_and_applied() {
    let look = look();
    let p = TimeRangePicker::new(&look, TimeRangeValue::Preset("7d".into())).today(today());
    let window = Rect::new(0, 0, 120, 30);
    let mut s = opened(&p, 120, 30);
    s.focus = RangeFocus::Apply;
    // Nothing picked: Apply waits.
    assert_eq!(p.handle(&mut s, window, key(Key::Enter)), TimeRangeEvent::Ignored);
    s.focus = RangeFocus::Day;
    assert_eq!(s.focused_day(), Some(today()));
    for _ in 0..7 {
        p.handle(&mut s, window, key(Key::Left));
    }
    assert_eq!(p.handle(&mut s, window, key(Key::Enter)), TimeRangeEvent::Picked);
    assert_eq!(s.draft(), Some((day(2026, 10, 13), Some(day(2026, 10, 13)))));
    p.handle(&mut s, window, key(Key::Down));
    p.handle(&mut s, window, key(Key::Char(' ')));
    assert_eq!(s.draft(), Some((day(2026, 10, 13), Some(day(2026, 10, 20)))));
    p.handle(&mut s, window, key(Key::Tab));
    assert_eq!(s.focus, RangeFocus::Apply);
    assert_eq!(
        p.handle(&mut s, window, key(Key::Enter)),
        TimeRangeEvent::Change(custom(day(2026, 10, 13), day(2026, 10, 20)))
    );
    assert!(!s.open);
}

#[test]
fn a_day_before_the_first_starts_the_span_there() {
    let look = look();
    let p = TimeRangePicker::new(&look, custom(day(2026, 10, 10), day(2026, 10, 12))).today(today());
    let window = Rect::new(0, 0, 120, 30);
    let mut s = opened(&p, 120, 30);
    s.focus = RangeFocus::Day;
    assert_eq!(s.focused_day(), Some(day(2026, 10, 10)));
    p.handle(&mut s, window, key(Key::Up));
    p.handle(&mut s, window, key(Key::Enter));
    assert_eq!(s.draft(), Some((day(2026, 10, 3), Some(day(2026, 10, 12)))));
}

#[test]
fn max_days_shuts_the_days_past_a_first_days_reach() {
    let limits = RangeLimits {
        min: Some(day(2026, 10, 2)),
        max: Some(today()),
        max_days: Some(14),
    };
    let first = Some(day(2026, 10, 12));
    assert!(limits.shuts(None, day(2026, 10, 1)));
    assert!(!limits.shuts(None, day(2026, 9, 30).plus(5)));
    assert!(limits.shuts(None, day(2026, 10, 21)));
    assert!(!limits.shuts(first, day(2026, 10, 2)));
    // 14 days touching Oct 12: Sep 29 to Oct 25, both whole.
    assert!(!limits.shuts(first, day(2026, 10, 18)));
    assert!(limits.fits(day(2026, 10, 3), day(2026, 10, 16)));
    assert!(!limits.fits(day(2026, 10, 3), day(2026, 10, 17)));

    let look = look();
    let p = TimeRangePicker::new(&look, TimeRangeValue::Preset("7d".into()))
        .today(today())
        .max_days(5);
    let window = Rect::new(0, 0, 120, 30);
    let mut s = opened(&p, 120, 30);
    s.focus = RangeFocus::Day;
    p.handle(&mut s, window, key(Key::Enter));
    assert!(p.is_shut(&s, day(2026, 10, 25)));
    assert!(!p.is_shut(&s, day(2026, 10, 24)));
    assert!(p.is_shut(&s, day(2026, 10, 15)));
    // A shut day takes no pick.
    for _ in 0..5 {
        p.handle(&mut s, window, key(Key::Right));
    }
    assert_eq!(p.handle(&mut s, window, key(Key::Enter)), TimeRangeEvent::Ignored);
}

#[test]
fn the_popover_draws_presets_heading_two_months_and_apply() {
    let look = look();
    let p = TimeRangePicker::new(&look, custom(day(2026, 10, 3), day(2026, 10, 17)))
        .today(today())
        .max_days(30);
    let mut s = opened(&p, 120, 30);
    let buf = frame(&p, &mut s, 120, 30);
    let all = text(&buf);
    for words in [
        "Last hour",
        "Last 90 days",
        "Custom range",
        "At most 30 days",
        "October 2026",
        "November 2026",
        "Apply",
    ] {
        assert!(all.contains(words), "{words}\n{all}");
    }
    let area = p.popover_area(&s, Rect::new(0, 0, 120, 30)).unwrap();
    assert_eq!(area.y, 1);
    // The span's ends on primary, a day between on muted.
    let picked = look.fill("time-range-picker.base.picked.calendar", "ground");
    let muted = look.token("muted");
    let mut ends = 0;
    let mut between = 0;
    for y in 0..30 {
        for x in 0..120 {
            let c = &buf[(x, y)];
            if c.bg == picked && c.symbol().trim().parse::<u32>().is_ok() {
                ends += 1;
            }
            if c.bg == muted && c.symbol().trim().parse::<u32>().is_ok() {
                between += 1;
            }
        }
    }
    // 3 and 17: three figures on primary; the days between on muted.
    assert_eq!(ends, 3, "{all}");
    assert!(between >= 13 * 2 - 9, "{between}");
}

#[test]
fn below_md_the_months_stand_one_over_the_other_and_below_sm_the_presets_alone() {
    let look = look();
    let p = TimeRangePicker::new(&look, custom(day(2026, 10, 3), day(2026, 10, 17))).today(today());
    let mut s = opened(&p, 80, 40);
    let buf = frame(&p, &mut s, 80, 40);
    let all = text(&buf);
    let row = |w: &str| all.lines().position(|l| l.contains(w)).unwrap();
    assert!(row("November 2026") > row("October 2026"), "{all}");
    let mut s = opened(&p, 60, 20);
    let buf = frame(&p, &mut s, 60, 20);
    let all = text(&buf);
    assert!(all.contains("Last 90 days"));
    assert!(!all.contains("Custom range"));
    assert!(!all.contains("Apply"));
}

#[test]
fn with_times_the_span_takes_its_times_and_waits_for_an_end_after_its_start() {
    let look = look();
    let p = TimeRangePicker::new(
        &look,
        TimeRangeValue::Custom {
            from: Moment::at(day(2026, 10, 9), "09:00"),
            to: Moment::at(day(2026, 10, 9), "17:30"),
        },
    )
    .today(today())
    .times(true);
    let window = Rect::new(0, 0, 120, 30);
    let mut s = opened(&p, 120, 30);
    let buf = frame(&p, &mut s, 120, 30);
    let all = text(&buf);
    assert!(all.contains("Start time") && all.contains("End time"), "{all}");
    assert!(all.contains("09:00") && all.contains("17:30"), "{all}");
    assert_eq!(s.times(), ("09:00", "17:30"));
    // Tab from the day into the start time, type an end before the start: Apply waits.
    s.focus = RangeFocus::Day;
    p.handle(&mut s, window, key(Key::Tab));
    assert_eq!(s.focus, RangeFocus::Start);
    frame(&p, &mut s, 120, 30);
    for _ in 0..5 {
        p.handle(&mut s, window, key(Key::Backspace));
    }
    for c in "18:00".chars() {
        p.handle(&mut s, window, key(Key::Char(c)));
    }
    // The start field's own stops first: the input, then its pick.
    p.handle(&mut s, window, key(Key::Tab));
    assert_eq!(s.focus, RangeFocus::Start);
    p.handle(&mut s, window, key(Key::Tab));
    assert_eq!(s.focus, RangeFocus::End);
    assert_eq!(s.times().0, "18:00");
    assert_eq!(p.picked(&s), None);
    s.focus = RangeFocus::Apply;
    assert_eq!(p.handle(&mut s, window, key(Key::Enter)), TimeRangeEvent::Ignored);
}

#[test]
fn escape_closes_without_applying_and_a_press_outside_too() {
    let look = look();
    let p = TimeRangePicker::new(&look, TimeRangeValue::Preset("24h".into())).today(today());
    let window = Rect::new(0, 0, 120, 30);
    let mut s = opened(&p, 120, 30);
    s.focus = RangeFocus::Day;
    p.handle(&mut s, window, key(Key::Enter));
    assert_eq!(p.handle(&mut s, window, key(Key::Escape)), TimeRangeEvent::Closed);
    assert!(!s.open);
    assert_eq!(s.focus, RangeFocus::Trigger);

    let mut s = opened(&p, 120, 30);
    frame(&p, &mut s, 120, 30);
    let ev = p.pointer(&mut s, window, Pointer::new(PointerKind::Press, Position::new(5, 29)));
    assert_eq!(ev, TimeRangeEvent::Closed);
}

#[test]
fn the_pointer_picks_a_preset_and_days() {
    let look = look();
    let p = TimeRangePicker::new(&look, TimeRangeValue::Preset("24h".into())).today(today());
    let window = Rect::new(0, 0, 120, 30);
    let mut s = TimeRangeState::new();
    frame(&p, &mut s, 120, 30);
    let ev = p.pointer(&mut s, window, Pointer::new(PointerKind::Press, Position::new(1, 0)));
    assert_eq!(ev, TimeRangeEvent::Opened);
    let buf = frame(&p, &mut s, 120, 30);
    let area = p.popover_area(&s, window).unwrap();
    // A day: find "15" in the first month.
    let lines: Vec<String> = text(&buf).lines().map(String::from).collect();
    let (y, x) = lines
        .iter()
        .enumerate()
        .find_map(|(y, l)| {
            let at = l.find("15")?;
            (y as u16 > area.y).then(|| (y as u16, l[..at].chars().count() as u16))
        })
        .unwrap();
    let ev = p.pointer(&mut s, window, Pointer::new(PointerKind::Press, Position::new(x, y)));
    assert_eq!(ev, TimeRangeEvent::Picked);
    assert_eq!(s.draft(), Some((day(2026, 10, 15), Some(day(2026, 10, 15)))));
    // The third preset's row.
    let ev = p.pointer(
        &mut s,
        window,
        Pointer::new(PointerKind::Press, Position::new(area.x + 3, area.y + 3)),
    );
    assert_eq!(ev, TimeRangeEvent::Change(TimeRangeValue::Preset("7d".into())));
}

#[test]
fn the_chevrons_page_the_months() {
    let look = look();
    let p = TimeRangePicker::new(&look, TimeRangeValue::Preset("24h".into()))
        .today(today())
        .default_month(day(2026, 8, 1))
        .max(today());
    let window = Rect::new(0, 0, 120, 30);
    let mut s = opened(&p, 120, 30);
    assert_eq!(s.month(), Some(day(2026, 8, 1)));
    s.focus = RangeFocus::Next;
    assert_eq!(p.tip(&s).as_deref(), Some("Next month"));
    p.handle(&mut s, window, key(Key::Enter));
    assert_eq!(s.month(), Some(day(2026, 9, 1)));
    // October and November shown would pass max: shut.
    assert_eq!(p.handle(&mut s, window, key(Key::Enter)), TimeRangeEvent::Ignored);
    s.focus = RangeFocus::Back;
    p.handle(&mut s, window, key(Key::Enter));
    assert_eq!(s.month(), Some(day(2026, 8, 1)));
}

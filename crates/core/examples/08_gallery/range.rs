//! The range sheet: the time range picker's trigger naming a preset, a custom span, one with
//! times and one on a 12-hour clock; then the popover open with a span picked and the longest
//! span said (a preset too long for it turned off), and with times, one day picked shutting the
//! days past its reach, an end time not after the start, Apply waiting. At 80 columns the months
//! stand one over the other.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    Clock, Day, Key, KeyPress, Look, Moment, RangeFocus, TextRole, TimeRangePicker, TimeRangeState, TimeRangeValue,
    text,
};

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, w: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        f.buffer_mut()
            .set_string(x, y, text::truncate(words, w as usize, look.glyphs().ellipsis), style);
    }
}

fn day(y: i32, m: u32, d: u32) -> Day {
    Day::new(y, m, d).expect("a day")
}

fn custom(from: Day, to: Day) -> TimeRangeValue {
    TimeRangeValue::Custom {
        from: Moment::midnight(from),
        to: Moment::midnight(to),
    }
}

/// The open picker: its trigger at `x`, `y`, the popover under it in `window`; the rows it took.
fn open(f: &mut Frame, picker: &TimeRangePicker, state: &mut TimeRangeState, x: u16, y: u16, window: Rect) -> u16 {
    f.render_stateful_widget(picker, Rect::new(x, y, picker.width(), 1), state);
    let area = picker.popover_area(state, window).unwrap_or_default();
    picker.render_popover(window, f.buffer_mut(), state);
    area.bottom().saturating_sub(y)
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let w = area.width.saturating_sub(4);
    let mut y = area.y + 1;
    let today = day(2026, 10, 20);

    heading(f, look, x0, y, "Time range picker");
    y += 2;
    let triggers: Vec<(&str, TimeRangePicker)> = vec![
        (
            "a preset",
            TimeRangePicker::new(look, TimeRangeValue::Preset("24h".into())).today(today),
        ),
        (
            "a custom span",
            TimeRangePicker::new(look, custom(day(2026, 10, 3), day(2026, 10, 17))).today(today),
        ),
        (
            "with times",
            TimeRangePicker::new(
                look,
                TimeRangeValue::Custom {
                    from: Moment::at(day(2026, 10, 3), "09:00"),
                    to: Moment::at(day(2026, 10, 17), "17:30"),
                },
            )
            .times(true)
            .today(today),
        ),
        (
            "12-hour clock, one day",
            TimeRangePicker::new(
                look,
                TimeRangeValue::Custom {
                    from: Moment::at(day(2026, 10, 9), "09:00"),
                    to: Moment::at(day(2026, 10, 9), "17:30"),
                },
            )
            .times(true)
            .clock(Clock::H12)
            .today(today),
        ),
    ];
    let mut x = x0;
    for (what, p) in &triggers {
        let pw = p.width().max(text::width(what) as u16);
        if x > x0 && x + pw > x0 + w {
            x = x0;
            y += 3;
        }
        note(f, look, x, y, pw, what);
        let mut state = TimeRangeState::new();
        if y + 1 < area.bottom() {
            f.render_stateful_widget(p, Rect::new(x, y + 1, p.width(), 1), &mut state);
        }
        x += pw + 3;
    }
    y += 4;

    // Open: a span picked, at most 30 days, the last 90 days turned off and focused, so the
    // status line would say the longest span.
    note(
        f,
        look,
        x0,
        y,
        w,
        "open: a span picked, at most 30 days; Last 90 days turned off and focused",
    );
    y += 1;
    let window = Rect::new(x0, y, w, area.bottom().saturating_sub(y));
    let picker = TimeRangePicker::new(look, custom(day(2026, 10, 3), day(2026, 10, 17)))
        .today(today)
        .min(day(2026, 6, 1))
        .max_days(30);
    let mut s = TimeRangeState::new().focused(RangeFocus::Trigger);
    picker.handle(&mut s, window, KeyPress::new(Key::Enter));
    s.focus = RangeFocus::Preset(4);
    y += open(f, &picker, &mut s, x0, y, window) + 1;

    // Open with times: one day picked, the days past 14 days' reach shut, the end time not after
    // the start, Apply waiting and focused.
    note(
        f,
        look,
        x0,
        y,
        w,
        "with times: one day picked, the days past 14 days' reach shut; an end not after the start, Apply waiting",
    );
    y += 1;
    let window = Rect::new(x0, y, w, area.bottom().saturating_sub(y));
    let picker = TimeRangePicker::new(look, TimeRangeValue::Preset("7d".into()))
        .today(today)
        .times(true)
        .max(today)
        .max_days(14);
    let mut s = TimeRangeState::new().focused(RangeFocus::Trigger);
    picker.handle(&mut s, window, KeyPress::new(Key::Enter));
    // The day as a reader reaches it: from today eight days back, picked; then on to Apply.
    s.focus = RangeFocus::Day;
    for _ in 0..8 {
        picker.handle(&mut s, window, KeyPress::new(Key::Left));
    }
    picker.handle(&mut s, window, KeyPress::new(Key::Enter));
    // On through the start time's stops to the end time, typed as 00:00.
    for _ in 0..3 {
        picker.handle(&mut s, window, KeyPress::new(Key::Tab));
    }
    for _ in 0..5 {
        picker.handle(&mut s, window, KeyPress::new(Key::Backspace));
    }
    for c in "00:00".chars() {
        picker.handle(&mut s, window, KeyPress::new(Key::Char(c)));
    }
    for _ in 0..2 {
        picker.handle(&mut s, window, KeyPress::new(Key::Tab));
    }
    s.focus = RangeFocus::Apply;
    open(f, &picker, &mut s, x0, y, window);
}

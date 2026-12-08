//! The calendar parts: agenda, repeat field and series scope dialog.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::StatefulWidget;
use sokkel_tui::date_field::Day;
use sokkel_tui::{
    Agenda, AgendaEvent, AgendaItem, AgendaState, Density, EmptyDays, Frequency, Key, KeyPress, Look, Pointer,
    PointerKind, RepeatEnd, RepeatEvent, RepeatField, RepeatRule, RepeatState, RepeatStop, Scheme, SeriesAction,
    SeriesScope, SeriesScopeDialog, SeriesScopeEvent, SeriesScopeFocus, SeriesScopeState, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Light).unwrap()
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn day(s: &str) -> Day {
    Day::parse(s).unwrap()
}

fn text(buf: &Buffer) -> String {
    snapshot::text(buf)
}

fn find(buf: &Buffer, words: &str) -> Option<(u16, u16)> {
    for (y, line) in text(buf).lines().enumerate() {
        if let Some(b) = line.find(words) {
            return Some((line[..b].chars().count() as u16, y as u16));
        }
    }
    None
}

fn events() -> Vec<AgendaItem> {
    vec![
        AgendaItem::timed("e1", "Planning", day("2026-12-03"), 9 * 60, 10 * 60).detail("harbor"),
        AgendaItem::all_day("e2", "Release freeze", day("2026-12-03")).color("kind-violet"),
        AgendaItem::timed("e3", "nightly-export review", day("2026-12-03"), 15 * 60, 15 * 60 + 30),
        AgendaItem::timed("e4", "send-digest", day("2026-12-04"), 8 * 60, 8 * 60 + 15),
    ]
}

fn days() -> Vec<Day> {
    vec![day("2026-12-03"), day("2026-12-04"), day("2026-12-05")]
}

#[test]
fn the_agenda_lists_each_day_under_its_head_all_day_first_with_the_line_at_now() {
    let look = look();
    let agenda = Agenda::new(&look, days(), events()).now(day("2026-12-03"), 12 * 60 + 5);
    let mut st = AgendaState::default();
    let area = Rect::new(0, 0, 60, agenda.height());
    let mut buf = Buffer::empty(area);
    agenda.render(area, &mut buf, &mut st);
    let t = text(&buf);
    let lines: Vec<&str> = t.lines().collect();
    assert!(lines[0].starts_with("Thursday, December 3 Today"), "{t}");
    assert!(
        lines[2].contains("All day") && lines[2].contains("Release freeze"),
        "{t}"
    );
    assert!(
        lines[3].contains("09:00–10:00") && lines[3].contains("Planning  harbor"),
        "{t}"
    );
    assert!(lines[4].contains("12:05"), "the line at now before the next: {t}");
    assert!(lines[5].contains("nightly-export review"), "{t}");
    assert!(lines[7].starts_with("Friday, December 4 Tomorrow"), "{t}");
    assert!(!t.contains("Saturday"), "a day with nothing on it is left out: {t}");
    let tc = |c| look.terminal(c);
    assert_eq!(
        buf[(0, 0)].fg,
        tc(look.paint("agenda.base.today.head", "ink").unwrap()),
        "today's date in primary-ink"
    );
    assert_eq!(buf[(0, 7)].fg, tc(look.paint("agenda.base.rest.head", "ink").unwrap()));
    assert_eq!(buf[(5, 4)].fg, tc(look.color("critical-ink")));
    // Its calendar's color as the bar.
    let (bx, by) = find(&buf, "Release freeze").unwrap();
    assert_eq!(buf[(bx - 2, by)].fg, tc(look.color("kind-violet")));
    // Shown, an empty day says so; compact drops the blank row between days.
    let shown = Agenda::new(&look, days(), events())
        .now(day("2026-12-03"), 12 * 60 + 5)
        .empty_days(EmptyDays::Show);
    assert_eq!(
        shown.height(),
        agenda.height() + 1 + 3,
        "a blank row, a head, a rule and the line"
    );
    let compact = look.clone().with_density(Density::Compact);
    let tight = Agenda::new(&compact, days(), events()).now(day("2026-12-03"), 12 * 60 + 5);
    assert_eq!(tight.height(), agenda.height() - 1);
    // No events at all: one line says so.
    let none = Agenda::new(&look, days(), []);
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 3));
    none.render(buf.area, &mut buf, &mut AgendaState::default());
    assert!(text(&buf).contains("Nothing scheduled"));
}

#[test]
fn tab_reaches_each_event_and_enter_opens_it_the_head_staying_at_the_top() {
    let look = look();
    let agenda = Agenda::new(&look, days(), events())
        .now(day("2026-12-03"), 12 * 60)
        .details(true)
        .focused(true);
    let mut st = AgendaState::default();
    let area = Rect::new(0, 0, 60, 6);
    let mut buf = Buffer::empty(area);
    agenda.render(area, &mut buf, &mut st);
    assert_eq!(agenda.stop_count(), 4);
    assert_eq!(agenda.handle(&mut st, key(Key::Tab)), AgendaEvent::Moved);
    assert_eq!(agenda.focused_event(&st), Some("e2"), "all-day first");
    agenda.handle(&mut st, key(Key::Tab));
    assert_eq!(agenda.handle(&mut st, key(Key::Enter)), AgendaEvent::Open("e1".into()));
    assert_eq!(agenda.tip(&st).as_deref(), Some("Planning, 09:00–10:00, harbor"));
    agenda.handle(&mut st, key(Key::Tab));
    agenda.handle(&mut st, key(Key::Tab));
    assert_eq!(agenda.focused_event(&st), Some("e4"));
    assert_eq!(
        agenda.handle(&mut st, key(Key::Tab)),
        AgendaEvent::Ignored,
        "hands on past the last"
    );
    // Scrolled into Friday's events, Friday's head stays at the top.
    let mut more = events();
    more.push(AgendaItem::timed(
        "e5",
        "sync-inventory",
        day("2026-12-04"),
        9 * 60,
        10 * 60,
    ));
    more.push(AgendaItem::timed(
        "e6",
        "rebuild-index",
        day("2026-12-04"),
        11 * 60,
        12 * 60,
    ));
    let agenda = Agenda::new(&look, days(), more).now(day("2026-12-03"), 12 * 60);
    let area = Rect::new(0, 0, 60, 4);
    st.top = 8;
    let mut buf = Buffer::empty(area);
    agenda.render(area, &mut buf, &mut st);
    assert!(text(&buf).contains("rebuild-index"));
    let t = text(&buf);
    assert!(t.lines().next().unwrap().starts_with("Friday, December 4"), "{t}");
    // Scrolled into Thursday's events, Thursday's.
    st.top = 3;
    let mut buf = Buffer::empty(area);
    agenda.render(area, &mut buf, &mut st);
    let t = text(&buf);
    assert!(t.lines().next().unwrap().starts_with("Thursday, December 3"), "{t}");
    // Without details, a press says the event was pressed.
    let plain = Agenda::new(&look, days(), events());
    let mut st = AgendaState::default();
    let mut buf = Buffer::empty(area);
    plain.render(area, &mut buf, &mut st);
    let ev = plain.pointer(
        &mut st,
        Pointer {
            at: Position::new(20, 3),
            kind: PointerKind::Press,
        },
    );
    assert_eq!(ev, AgendaEvent::Select("e1".into()));
}

#[test]
fn the_repeat_field_names_its_ready_rules_from_the_first_day_and_says_the_rule() {
    let look = look();
    let first = day("2026-12-03");
    let f = RepeatField::new(&look, first, None);
    let rule = RepeatRule::new(Frequency::Weekly)
        .every(2)
        .on([0, 3])
        .ends(RepeatEnd::Count(10));
    // describe says the rule without its end; the summary adds the end in withEnd.
    assert_eq!(f.describe(&rule), "Every 2 weeks on Monday and Thursday");
    assert_eq!(f.summary(&rule), "Every 2 weeks on Monday and Thursday, 10 times");
    assert_eq!(
        f.describe(&RepeatRule::new(Frequency::Weekly).on([0, 2, 4])),
        "Every week on Monday, Wednesday, and Friday"
    );
    assert_eq!(f.end_words(RepeatEnd::Count(1)).as_deref(), Some("once"));
    assert_eq!(f.end_words(RepeatEnd::Never), None);
    assert_eq!(f.last_day(day("2027-03-03")), "March 3, 2027");
    assert_eq!(
        f.describe(&RepeatRule::new(Frequency::Monthly)),
        "Every month on the 3rd"
    );
    assert_eq!(
        f.describe(&RepeatRule::new(Frequency::Yearly)),
        "Every year on December 3"
    );
    assert_eq!(
        f.describe(&RepeatRule::new(Frequency::Weekly).on(0..5)),
        "Every weekday"
    );
    assert_eq!(
        f.summary(&RepeatRule::new(Frequency::Daily).ends(RepeatEnd::Until(day("2027-03-03")))),
        "Every day, until March 3, 2027"
    );
    assert_eq!(sokkel_tui::repeat_field::ordinal(21), "21st");
    assert_eq!(sokkel_tui::repeat_field::ordinal(12), "12th");
    // Choosing from the choice: the list names the ready rules.
    let mut st = RepeatState::new();
    st.focus = Some(RepeatStop::Choice);
    let f = f.focused(true);
    assert_eq!(f.handle(&mut st, key(Key::Enter)), RepeatEvent::Opened);
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 20));
    f.render(Rect::new(0, 0, 80, 20), &mut buf, &mut st);
    f.render_layer(buf.area, &mut buf, &st);
    let t = text(&buf);
    for words in [
        "Does not repeat",
        "Every day",
        "Every weekday",
        "Every week on Thursday",
        "Every month on the 3rd",
        "Every year on December 3",
        "Custom",
    ] {
        assert!(t.contains(words), "{words}: {t}");
    }
    f.handle(&mut st, key(Key::Down));
    f.handle(&mut st, key(Key::Down));
    f.handle(&mut st, key(Key::Down));
    assert_eq!(
        f.handle(&mut st, key(Key::Enter)),
        RepeatEvent::ValueChange(Some(RepeatRule::new(Frequency::Weekly).on([3])))
    );
}

#[test]
fn custom_shows_every_the_period_and_the_weekdays_the_last_staying_pressed() {
    let look = look();
    let first = day("2026-12-03");
    let rule = RepeatRule::new(Frequency::Weekly).every(2).on([0, 3]);
    let f = RepeatField::new(&look, first, Some(rule.clone())).focused(true);
    let mut st = RepeatState::new();
    let area = Rect::new(0, 0, 80, 20);
    assert_eq!(f.height(80, &st), 2 + 1 + 2 + 1 + 2 + 1 + 2 + 1 + 1);
    let mut buf = Buffer::empty(area);
    f.render(area, &mut buf, &mut st);
    let t = text(&buf);
    assert!(
        t.contains("Custom") && t.contains("Every") && t.contains("Period") && t.contains("weeks"),
        "{t}"
    );
    assert!(t.contains("On") && t.contains("Mo") && t.contains("Su"), "{t}");
    assert!(t.contains("Every 2 weeks on Monday and Thursday"), "{t}");
    // Monday's toggle is pressed: on primary.
    let mo = st.areas().iter().find(|(s, _)| *s == RepeatStop::Weekday(0)).unwrap().1;
    let primary = look.terminal(look.paint("repeat-field.base.pressed.weekdays", "ground").unwrap());
    assert_eq!(buf[(mo.x + 1, mo.y)].bg, primary);
    let tu = st.areas().iter().find(|(s, _)| *s == RepeatStop::Weekday(1)).unwrap().1;
    assert_ne!(buf[(tu.x + 1, tu.y)].bg, primary);
    // Tab's order: the choice, every, the period, each weekday, ends.
    let stops = f.stops(&st);
    assert_eq!(
        &stops[..3],
        &[RepeatStop::Choice, RepeatStop::Every, RepeatStop::Period]
    );
    assert_eq!(stops[3], RepeatStop::Weekday(0));
    assert_eq!(*stops.last().unwrap(), RepeatStop::Ends);
    st.focus = Some(RepeatStop::Weekday(1));
    assert_eq!(
        f.handle(&mut st, key(Key::Char(' '))),
        RepeatEvent::ValueChange(Some(rule.clone().on([0, 1, 3])))
    );
    let one = RepeatField::new(&look, first, Some(RepeatRule::new(Frequency::Weekly).every(2).on([3]))).focused(true);
    st.focus = Some(RepeatStop::Weekday(3));
    assert_eq!(
        one.handle(&mut st, key(Key::Enter)),
        RepeatEvent::ValueChange(Some(RepeatRule::new(Frequency::Weekly).every(2).on([3]))),
        "the last weekday pressed stays pressed"
    );
    // Every steps with Up and takes digits only.
    st.focus = Some(RepeatStop::Every);
    assert_eq!(
        f.handle(&mut st, key(Key::Up)),
        RepeatEvent::ValueChange(Some(rule.clone().every(3)))
    );
    assert_eq!(f.handle(&mut st, key(Key::Char('x'))), RepeatEvent::Moved);
    // Narrow, Every and the period stand one under the other.
    assert_eq!(
        f.height(40, &RepeatState::new()),
        f.height(80, &RepeatState::new()) + 1 + 2
    );
}

#[test]
fn the_ends_select_offers_a_last_day_or_a_count() {
    let look = look();
    let first = day("2026-12-03");
    let rule = RepeatRule::new(Frequency::Daily).ends(RepeatEnd::Count(10));
    let f = RepeatField::new(&look, first, Some(rule)).focused(true);
    let mut st = RepeatState::new();
    let area = Rect::new(0, 0, 80, 12);
    let mut buf = Buffer::empty(area);
    f.render(area, &mut buf, &mut st);
    let t = text(&buf);
    assert!(
        t.contains("Ends") && t.contains("After a number of times") && t.contains("Times"),
        "{t}"
    );
    assert!(t.contains("Every day, 10 times"), "{t}");
    assert_eq!(
        f.stops(&st),
        vec![RepeatStop::Choice, RepeatStop::Ends, RepeatStop::Count]
    );
    st.focus = Some(RepeatStop::Ends);
    f.handle(&mut st, key(Key::Enter));
    f.handle(&mut st, key(Key::Up));
    assert_eq!(
        f.handle(&mut st, key(Key::Enter)),
        RepeatEvent::ValueChange(Some(
            RepeatRule::new(Frequency::Daily).ends(RepeatEnd::Until(day("2027-01-03")))
        ))
    );
    let until = RepeatField::new(
        &look,
        first,
        Some(RepeatRule::new(Frequency::Daily).ends(RepeatEnd::Until(day("2027-01-03")))),
    );
    let mut buf = Buffer::empty(area);
    until.render(area, &mut buf, &mut RepeatState::new());
    let t = text(&buf);
    assert!(t.contains("Last day") && t.contains("2027-01-03"), "{t}");
    // Tab walks out past the last stop.
    let mut st = RepeatState::new();
    st.focus = Some(RepeatStop::Ends);
    assert_eq!(
        until.focused(true).handle(&mut st, key(Key::BackTab)),
        RepeatEvent::Moved
    );
    assert_eq!(st.focus, Some(RepeatStop::Choice));
}

#[test]
fn the_series_scope_dialog_asks_which_events_and_confirms_with_the_verb() {
    let look = look();
    let d = SeriesScopeDialog::new(&look, "Planning");
    assert_eq!(d.title(), "Change Planning?");
    let mut st = SeriesScopeState::default();
    assert_eq!(d.chosen(&st), SeriesScope::This, "the first chosen");
    let window = Rect::new(0, 0, 80, 24);
    let area = d.area(window, &st);
    assert_eq!(area.width, 46, "the dialog's sm width");
    let mut buf = Buffer::empty(window);
    d.render(area, &mut buf, &st);
    let t = text(&buf);
    for words in [
        "Change Planning?",
        "It repeats. Which of its events?",
        "This event",
        "This and the following events",
        "All events",
        "Cancel",
        "Save",
    ] {
        assert!(t.contains(words), "{words}: {t}");
    }
    assert_eq!(d.handle(&mut st, key(Key::Down)), SeriesScopeEvent::Changed);
    assert_eq!(d.chosen(&st), SeriesScope::Following);
    assert_eq!(d.handle(&mut st, key(Key::Down)), SeriesScopeEvent::Changed);
    assert_eq!(d.handle(&mut st, key(Key::Down)), SeriesScopeEvent::Changed, "wrapping");
    assert_eq!(d.chosen(&st), SeriesScope::This);
    d.handle(&mut st, key(Key::Up));
    assert_eq!(
        d.handle(&mut st, key(Key::Enter)),
        SeriesScopeEvent::Select(SeriesScope::All)
    );
    d.handle(&mut st, key(Key::Tab));
    assert_eq!(st.focus, SeriesScopeFocus::Cancel);
    assert_eq!(d.handle(&mut st, key(Key::Enter)), SeriesScopeEvent::OpenChange(false));
    assert_eq!(d.handle(&mut st, key(Key::Escape)), SeriesScopeEvent::OpenChange(false));
    // A delete: its verb Delete, destructive; the scopes offered and the default kept.
    let del = SeriesScopeDialog::new(&look, "Planning")
        .action(SeriesAction::Delete)
        .scopes([SeriesScope::This, SeriesScope::All])
        .default_scope(SeriesScope::All);
    let mut st = SeriesScopeState::default();
    assert_eq!(del.title(), "Delete Planning?");
    assert_eq!(del.chosen(&st), SeriesScope::All);
    let area = del.area(window, &st);
    let mut buf = Buffer::empty(window);
    del.render(area, &mut buf, &st);
    let t = text(&buf);
    assert!(t.contains("Delete") && !t.contains("following"), "{t}");
    // Enter on the choices never deletes: only a press on Delete does.
    assert_eq!(del.handle(&mut st, key(Key::Enter)), SeriesScopeEvent::Ignored);
    st.focus = SeriesScopeFocus::Confirm;
    assert_eq!(
        del.handle(&mut st, key(Key::Enter)),
        SeriesScopeEvent::Select(SeriesScope::All)
    );
}

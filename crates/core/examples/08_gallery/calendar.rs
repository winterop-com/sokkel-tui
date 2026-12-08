//! The calendar sheet, in preview: the agenda (with the line at now and a focused event, scrolled
//! with its head kept at the top, with empty days shown, and empty), the repeat field (not
//! repeating, a ready rule ending after a count, a custom weekly rule with a weekday focused, a
//! last day, and its choice open), and the series scope dialog for a change and for a delete.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::date_field::Day;
use sokkel_tui::{
    Agenda, AgendaItem, AgendaState, EmptyDays, Frequency, Key, KeyPress, Look, RepeatEnd, RepeatField, RepeatRule,
    RepeatState, RepeatStop, SeriesAction, SeriesScope, SeriesScopeDialog, SeriesScopeFocus, SeriesScopeState,
    TextRole, text,
};

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str, room: u16) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        let room = room.min(f.area().right().saturating_sub(x)) as usize;
        f.buffer_mut()
            .set_string(x, y, text::truncate(words, room, look.glyphs().ellipsis), style);
    }
}

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

fn day(iso: &str) -> Day {
    Day::parse(iso).unwrap_or_else(Day::today)
}

fn events() -> Vec<AgendaItem> {
    vec![
        AgendaItem::timed("e1", "Planning", day("2026-12-03"), 9 * 60, 10 * 60)
            .detail("harbor, with ada and grace")
            .color("kind-blue"),
        AgendaItem::all_day("e2", "Release freeze", day("2026-12-03"))
            .until(day("2026-12-04"))
            .color("kind-violet"),
        AgendaItem::timed("e3", "nightly-export review", day("2026-12-03"), 15 * 60, 15 * 60 + 30)
            .detail("juniper")
            .color("kind-jade"),
        AgendaItem::timed("e4", "send-digest", day("2026-12-04"), 8 * 60, 8 * 60 + 15).color("kind-pink"),
        AgendaItem::timed("e5", "sync-inventory", day("2026-12-04"), 11 * 60, 12 * 60)
            .detail("larkspur")
            .color("kind-teal"),
        AgendaItem::timed("e6", "rebuild-index", day("2026-12-07"), 13 * 60, 14 * 60).color("kind-green"),
    ]
}

fn days() -> Vec<Day> {
    (0..5).map(|k| day("2026-12-03").plus(k)).collect()
}

/// The agendas: the rows they took.
fn agendas(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Agenda");
    y += 2;
    let agenda = Agenda::new(look, days(), events())
        .now(day("2026-12-03"), 12 * 60 + 5)
        .details(true)
        .focused(true);
    let mut st = AgendaState {
        area: Rect::new(x, y + 1, w, agenda.height()),
        ..AgendaState::default()
    };
    agenda.handle(&mut st, KeyPress::new(Key::Tab));
    agenda.handle(&mut st, KeyPress::new(Key::Tab));
    note(
        f,
        look,
        x,
        y,
        &format!("now 12:05 on Thursday, focus: {}", agenda.tip(&st).unwrap_or_default()),
        w,
    );
    let h = agenda.height();
    f.render_stateful_widget(&agenda, Rect::new(x, y + 1, w, h), &mut st);
    y += 1 + h + 1;

    let rows = 6;
    let mut st = AgendaState {
        top: 8,
        ..AgendaState::default()
    };
    note(f, look, x, y, "scrolled into Friday: its head kept at the top", w);
    let plain = Agenda::new(look, days(), events()).now(day("2026-12-03"), 12 * 60 + 5);
    f.render_stateful_widget(&plain, Rect::new(x, y + 1, w, rows), &mut st);
    y += 1 + rows + 1;

    let shown = Agenda::new(look, days(), events()).empty_days(EmptyDays::Show);
    let mut st = AgendaState {
        top: 6,
        ..AgendaState::default()
    };
    note(f, look, x, y, "empty days shown, from Friday", w);
    f.render_stateful_widget(&shown, Rect::new(x, y + 1, w, 9), &mut st);
    y += 1 + 9 + 1;

    let none = Agenda::new(look, days(), []);
    note(f, look, x, y, "no events", w);
    f.render_stateful_widget(&none, Rect::new(x, y + 1, w, 1), &mut AgendaState::default());
    y += 3;
    y - y0
}

/// The repeat fields: the rows they took.
fn repeats(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Repeat field");
    y += 2;
    let first = day("2026-12-03");
    let draw = |f: &mut Frame, y: &mut u16, what: &str, field: RepeatField, st: &mut RepeatState| {
        note(f, look, x, *y, what, w);
        let h = field.height(w, st);
        f.render_stateful_widget(&field, Rect::new(x, *y + 1, w, h), st);
        *y += 1 + h + 1;
    };
    draw(
        f,
        &mut y,
        "does not repeat",
        RepeatField::new(look, first, None),
        &mut RepeatState::new(),
    );
    draw(
        f,
        &mut y,
        "a ready rule, ending after 10 times",
        RepeatField::new(
            look,
            first,
            Some(RepeatRule::new(Frequency::Weekly).on([3]).ends(RepeatEnd::Count(10))),
        ),
        &mut RepeatState::new(),
    );
    let mut st = RepeatState::new();
    st.focus = Some(RepeatStop::Weekday(1));
    st.keyboard = true;
    draw(
        f,
        &mut y,
        "custom, every 2 weeks on Monday and Thursday: Tuesday focused",
        RepeatField::new(
            look,
            first,
            Some(
                RepeatRule::new(Frequency::Weekly)
                    .every(2)
                    .on([0, 3])
                    .ends(RepeatEnd::Count(10)),
            ),
        )
        .focused(true),
        &mut st,
    );
    draw(
        f,
        &mut y,
        "every month, until a last day",
        RepeatField::new(
            look,
            first,
            Some(RepeatRule::new(Frequency::Monthly).ends(RepeatEnd::Until(day("2027-06-03")))),
        ),
        &mut RepeatState::new(),
    );
    // The choice open, its list over what is under it.
    let open = RepeatField::new(look, first, None).focused(true);
    let mut st = RepeatState::new();
    st.focus = Some(RepeatStop::Choice);
    open.handle(&mut st, KeyPress::new(Key::Enter));
    note(
        f,
        look,
        x,
        y,
        "the choice open: the ready rules named from Thursday, December 3",
        w,
    );
    let h = open.height(w, &st);
    f.render_stateful_widget(&open, Rect::new(x, y + 1, w, h), &mut st);
    let window = Rect::new(x, y + 1, w, 12).intersection(f.area());
    open.render_layer(window, f.buffer_mut(), &st);
    y += 1 + 12;
    y - y0
}

/// The series scope dialogs: the rows they took.
fn scopes(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Series scope dialog");
    y += 2;
    let change = SeriesScopeDialog::new(look, "Planning");
    let mut st = SeriesScopeState::default();
    change.handle(&mut st, KeyPress::new(Key::Down));
    note(f, look, x, y, "a change, the following events chosen with the keys", w);
    let window = Rect::new(x, y + 1, w, 14);
    let area = change.area(window, &st);
    change.render(Rect { y: y + 1, ..area }, f.buffer_mut(), &st);
    y += 1 + area.height + 1;

    let delete = SeriesScopeDialog::new(look, "nightly-export review").action(SeriesAction::Delete);
    let st = SeriesScopeState {
        scope: Some(SeriesScope::All),
        focus: SeriesScopeFocus::Confirm,
        keyboard: true,
    };
    note(f, look, x, y, "a delete, all events, Delete focused", w);
    let area = delete.area(window, &st);
    delete.render(Rect { y: y + 1, ..area }, f.buffer_mut(), &st);
    y += 1 + area.height + 1;
    y - y0
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let y = area.y + 1;
    let w = area.width.saturating_sub(4);
    if area.width >= 100 {
        let col = (w - 2) / 2;
        let a = agendas(f, look, x0, y, col);
        scopes(f, look, x0, y + a, col);
        repeats(f, look, x0 + col + 2, y, col);
    } else {
        let mut y = y;
        y += agendas(f, look, x0, y, w);
        y += repeats(f, look, x0, y, w);
        scopes(f, look, x0, y, w);
    }
}

//! The code and time parts: the one-time code field, the phone number, the code readout and the
//! countdown, in cells (proposals c68 to c71).

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use sokkel_tui::{
    Charset, CodeCharacters, CodeIssuePlacement, CodeReadout, CodeReadoutEvent, CodeReadoutWords, CodeVariant,
    Countdown, CountdownShape, CountdownState, CountdownTone, CountdownWords, Depth, Issue, Key, KeyPress, Look,
    OneTimeCodeEvent, OneTimeCodeField, OneTimeCodeFocus, OneTimeCodeState, PhoneEvent, PhoneNumber, PhoneNumberWords,
    Pointer, PointerKind, Scheme, code_chunks, code_from_paste, code_groups, countdown_at, countdown_ms,
    countdown_text, snapshot, spoken_code, tel_href,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn buffer(w: u16, h: u16, draw: impl FnOnce(&mut ratatui::Frame)) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(draw).unwrap();
    term.backend().buffer().clone()
}

fn rows(buf: &Buffer) -> Vec<String> {
    snapshot::text(buf).lines().map(|l| l.trim_end().to_string()).collect()
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn code_rows(field: &OneTimeCodeField, state: &mut OneTimeCodeState, w: u16) -> Vec<String> {
    let h = field.height(w);
    let buf = buffer(w, h, |f| f.render_stateful_widget(field, Rect::new(0, 0, w, h), state));
    rows(&buf)
}

#[test]
fn the_places_split_into_groups_that_add_up() {
    assert_eq!(code_groups(6, &[3, 3]), vec![vec![0, 1, 2], vec![3, 4, 5]]);
    assert_eq!(
        code_groups(6, &[2, 2]),
        vec![vec![0, 1, 2, 3, 4, 5]],
        "not adding up: one group"
    );
    assert_eq!(code_groups(4, &[]), vec![vec![0, 1, 2, 3]]);
}

#[test]
fn a_code_field_draws_its_places_in_groups_with_a_dash_between() {
    let look = look();
    let field = OneTimeCodeField::new(&look, "Sign-in code", "481").groups([3, 3]);
    let mut st = OneTimeCodeState::new();
    let r = code_rows(&field, &mut st, 80);
    assert_eq!(r[0], "Sign-in code");
    assert_eq!(r[1], "▏ 4 │ 8 │ 1 ▕ − ▏   │   │   ▕");
    assert_eq!(field.height(80), 2);
    // Narrower than the row, it wraps between the groups.
    let r = code_rows(&field, &mut st, 20);
    assert_eq!(&r[1..], ["▏ 4 │ 8 │ 1 ▕ −", "▏   │   │   ▕"]);
    // In ASCII the ends are brackets.
    let ascii = look.clone().with_charset(Charset::Ascii);
    let field = OneTimeCodeField::new(&ascii, "Sign-in code", "48").length(4);
    let r = code_rows(&field, &mut st, 40);
    assert_eq!(r[1], "[ 4 | 8 |   |   ]");
}

#[test]
fn typing_fills_the_next_place_and_completes_the_code() {
    let look = look();
    let mut st = OneTimeCodeState::new().focused(OneTimeCodeFocus::Input);
    let field = OneTimeCodeField::new(&look, "Code", "4812").length(6);
    assert_eq!(
        field.handle(&mut st, key(Key::Char('2'))),
        OneTimeCodeEvent::ValueChange("48122".into())
    );
    assert_eq!(
        field.handle(&mut st, key(Key::Char('x'))),
        OneTimeCodeEvent::Ignored,
        "digits only"
    );
    assert_eq!(
        field.handle(&mut st, key(Key::Backspace)),
        OneTimeCodeEvent::ValueChange("481".into())
    );
    let field = OneTimeCodeField::new(&look, "Code", "48122").length(6);
    assert_eq!(
        field.handle(&mut st, key(Key::Char('6'))),
        OneTimeCodeEvent::Complete("481226".into())
    );
    let full = OneTimeCodeField::new(&look, "Code", "481226");
    assert_eq!(
        full.handle(&mut st, key(Key::Char('1'))),
        OneTimeCodeEvent::Ignored,
        "no place left"
    );
    // Letters with alphanumeric.
    let field = OneTimeCodeField::new(&look, "Code", "").characters(CodeCharacters::Alphanumeric);
    assert_eq!(
        field.handle(&mut st, key(Key::Char('H'))),
        OneTimeCodeEvent::ValueChange("H".into())
    );
}

#[test]
fn a_code_pasted_whole_fills_the_places() {
    let look = look();
    let st = OneTimeCodeState::new().focused(OneTimeCodeFocus::Input);
    let field = OneTimeCodeField::new(&look, "Code", "");
    assert_eq!(field.paste(&st, "481 226"), OneTimeCodeEvent::Complete("481226".into()));
    assert_eq!(
        field.paste(&st, "48a1226"),
        OneTimeCodeEvent::Ignored,
        "a character it does not take"
    );
    let field = OneTimeCodeField::new(&look, "Code", "48");
    assert_eq!(
        field.paste(&st, "12269999"),
        OneTimeCodeEvent::Complete("481226".into())
    );
}

#[test]
fn a_paste_leaves_its_separators_out() {
    let look = look();
    let st = OneTimeCodeState::new().focused(OneTimeCodeFocus::Input);
    let field = OneTimeCodeField::new(&look, "Code", "");
    for pasted in [
        "481-226",
        "481\u{2010}226",
        "481\u{2011}226",
        "481\u{2012}226",
        "481\u{2013}226",
        "481\u{2014}226",
        "481\u{2015}226",
        "481\u{2212}226",
        " 481 - 226\t",
        "481\u{a0}226",
    ] {
        assert_eq!(
            field.paste(&st, pasted),
            OneTimeCodeEvent::Complete("481226".into()),
            "{pasted:?}"
        );
    }
    assert_eq!(
        code_from_paste("12\u{2016}34"),
        "12\u{2016}34",
        "the double bar is no dash"
    );
    assert_eq!(
        field.paste(&st, "481_226"),
        OneTimeCodeEvent::Ignored,
        "an underscore is no separator"
    );
    assert_eq!(field.paste(&st, "- -"), OneTimeCodeEvent::Ignored, "separators alone");
}

#[test]
fn the_active_place_takes_the_cursor_and_its_edges() {
    let look = look();
    let field = OneTimeCodeField::new(&look, "Code", "48").length(4);
    let mut st = OneTimeCodeState::new().focused(OneTimeCodeFocus::Input);
    let h = field.height(40);
    let buf = buffer(40, h, |f| {
        f.render_stateful_widget(&field, Rect::new(0, 0, 40, h), &mut st)
    });
    // The third place (index 2) is active: the cursor in it, its edges in ring.
    assert_eq!(st.cursor_position(), Some(Position::new(10, 1)));
    let ring = look.terminal(look.color("ring"));
    assert_eq!(buf[(8, 1)].fg, ring);
    assert_eq!(buf[(12, 1)].fg, ring);
    assert_ne!(buf[(4, 1)].fg, ring);
    // Without color it is in reverse video.
    let bare = look.clone().with_depth(Depth::None);
    let field = OneTimeCodeField::new(&bare, "Code", "48").length(4);
    let buf = buffer(40, h, |f| {
        f.render_stateful_widget(&field, Rect::new(0, 0, 40, h), &mut st)
    });
    assert!(buf[(10, 1)].modifier.contains(Modifier::REVERSED));
    assert!(!buf[(6, 1)].modifier.contains(Modifier::REVERSED));
}

#[test]
fn the_apps_refusal_is_said_under_the_places_or_behind_the_mark() {
    let look = look();
    let field = OneTimeCodeField::new(&look, "Code", "481226")
        .error(Some("That code is wrong"))
        .help("Sent to ada@example.org");
    let mut st = OneTimeCodeState::new().focused(OneTimeCodeFocus::Input);
    let r = code_rows(&field, &mut st, 60);
    assert_eq!(r[2], "! That code is wrong");
    assert_eq!(r[3], "Sent to ada@example.org");
    assert_eq!(field.stops(), vec![OneTimeCodeFocus::Input]);
    assert_eq!(field.tip(&st).unwrap().words, "Error: That code is wrong");
    // Every place edged in critical.
    let h = field.height(60);
    let buf = buffer(60, h, |f| {
        f.render_stateful_widget(&field, Rect::new(0, 0, 60, h), &mut st)
    });
    let critical = look.terminal(look.paint("one-time-code-field.base.invalid.places", "edge").unwrap());
    assert_eq!(buf[(0, 1)].fg, critical);
    // Behind the mark: a stop after the input, its popover on Space.
    let field = OneTimeCodeField::new(&look, "Code", "481226")
        .issues([Issue::warning("This code expires soon")])
        .issue_placement(CodeIssuePlacement::Mark);
    assert_eq!(field.stops(), vec![OneTimeCodeFocus::Input, OneTimeCodeFocus::Mark]);
    let r = code_rows(&field, &mut st, 60);
    assert_eq!(field.height(60), 2);
    assert_eq!(
        r[1], "▏ 4 │ 8 │ 1 │ 2 │ 2 │ 6 ▕  ▲",
        "the mark a column after the places"
    );
    assert_eq!(field.handle(&mut st, key(Key::Tab)), OneTimeCodeEvent::Moved);
    assert_eq!(st.focus, OneTimeCodeFocus::Mark);
    assert_eq!(
        field.handle(&mut st, key(Key::Char(' '))),
        OneTimeCodeEvent::IssuesOpened
    );
    assert!(field.popover(&st).is_some());
    assert_eq!(field.handle(&mut st, key(Key::Escape)), OneTimeCodeEvent::IssuesClosed);
    assert_eq!(
        field.handle(&mut st, key(Key::Tab)),
        OneTimeCodeEvent::Ignored,
        "past the last stop"
    );
}

#[test]
fn a_reason_shuts_the_field_and_says_why() {
    let look = look();
    let field = OneTimeCodeField::new(&look, "Code", "").reason(Some("Wait 30 seconds to try again"));
    let mut st = OneTimeCodeState::new().focused(OneTimeCodeFocus::Input);
    let r = code_rows(&field, &mut st, 60);
    assert_eq!(r[1], "Wait 30 seconds to try again");
    assert_eq!(field.handle(&mut st, key(Key::Char('4'))), OneTimeCodeEvent::Ignored);
    assert_eq!(field.tip(&st).unwrap().words, "Wait 30 seconds to try again");
    assert_eq!(field.stops(), vec![OneTimeCodeFocus::Input]);
    let off = OneTimeCodeField::new(&look, "Code", "").disabled(true);
    assert!(off.stops().is_empty());
}

#[test]
fn a_phone_number_is_a_tel_link_named_call() {
    let look = look();
    assert_eq!(tel_href("+47 22 33 44 55"), "tel:+4722334455");
    assert_eq!(tel_href("(555) 010-4477 ext. 12#"), "tel:555010447712#");
    assert_eq!(
        PhoneNumberWords::default().by_id("phoneNumber.call"),
        Some("Call {phone}")
    );
    let p = PhoneNumber::new(&look, "+47 22 33 44 55").focused(true);
    assert_eq!(p.width(), 17);
    assert_eq!(p.tip().unwrap().words, "Call +47 22 33 44 55");
    assert_eq!(p.handle(key(Key::Enter)), PhoneEvent::Follow("tel:+4722334455".into()));
    let at = |x| Pointer::new(PointerKind::Press, Position::new(x, 0));
    assert_eq!(
        p.pointer(Rect::new(0, 0, 40, 1), at(5)),
        PhoneEvent::Follow("tel:+4722334455".into())
    );
    assert_eq!(p.pointer(Rect::new(0, 0, 40, 1), at(30)), PhoneEvent::Ignored);
    let buf = buffer(24, 1, |f| f.render_widget(&p, Rect::new(1, 0, 20, 1)));
    let r = rows(&buf);
    assert_eq!(r[0], "┃☎ +47 22 33 44 55┃");
    assert!(buf[(3, 0)].modifier.contains(Modifier::UNDERLINED));
    // Plain: no link, no stop, no underline.
    let plain = PhoneNumber::new(&look, "+47 22 33 44 55").plain(true).focused(true);
    assert!(!plain.focusable());
    assert_eq!(plain.handle(key(Key::Enter)), PhoneEvent::Ignored);
    let buf = buffer(24, 1, |f| f.render_widget(&plain, Rect::new(0, 0, 20, 1)));
    assert!(!buf[(2, 0)].modifier.contains(Modifier::UNDERLINED));
    // ASCII and no color.
    let ascii = look.clone().with_charset(Charset::Ascii).with_depth(Depth::None);
    let p = PhoneNumber::new(&ascii, "22 33 44 55").focused(true);
    let buf = buffer(20, 1, |f| f.render_widget(&p, Rect::new(0, 0, 20, 1)));
    assert_eq!(rows(&buf)[0], "T 22 33 44 55");
    assert!(buf[(2, 0)].modifier.contains(Modifier::REVERSED));
}

#[test]
fn a_code_readout_groups_its_code_and_copies_it() {
    let look = look();
    assert_eq!(code_chunks("481226", Some(3)), vec!["481", "226"]);
    assert_eq!(code_chunks("481226", Some(6)), vec!["481226"]);
    assert_eq!(code_chunks("481226", None), vec!["481226"]);
    assert_eq!(spoken_code("481 226"), "4 8 1 2 2 6");
    assert_eq!(CodeReadoutWords::default().by_id("copyButton.copied"), Some("Copied"));
    assert_eq!(
        CodeReadoutWords::default().by_id("codeReadout.expired"),
        Some("Expired")
    );
    let c = CodeReadout::new(&look, "481226")
        .label("Pairing code")
        .group(3)
        .note("Type it on the kiosk at harbor");
    let buf = buffer(40, c.height(40), |f| f.render_widget(&c, Rect::new(0, 0, 40, 3)));
    let r = rows(&buf);
    assert_eq!(r[0], format!("Pairing code{}⧉", " ".repeat(26)));
    assert_eq!(r[1], "481 226");
    assert_eq!(r[2], "Type it on the kiosk at harbor");
    assert!(buf[(0, 1)].modifier.contains(Modifier::BOLD), "the statistic role");
    let c = c.focused(true);
    assert_eq!(c.tip().unwrap().words, "Copy");
    assert_eq!(c.handle(key(Key::Enter)), CodeReadoutEvent::Copy("481226".into()));
    assert_eq!(c.clone().copied(true).tip().unwrap().words, "Copied");
    // Narrow, the groups wrap whole.
    let narrow = CodeReadout::new(&look, "H4RB7Q2X").group(4).copy(false);
    assert_eq!(narrow.height(6), 3);
    // Expired: faint, no copy button, the word beside the label.
    let gone = CodeReadout::new(&look, "481226").label("Pairing code").expired(true);
    assert!(!gone.focusable());
    let buf = buffer(40, 2, |f| f.render_widget(&gone, Rect::new(0, 0, 40, 2)));
    assert_eq!(rows(&buf)[0], "Pairing code Expired");
    let faint = look.terminal(look.paint("code-readout.base.expired.code", "ink").unwrap());
    assert_eq!(buf[(0, 1)].fg, faint);
}

#[test]
fn a_code_readout_tile_is_a_card_of_its_own() {
    let look = look();
    let c = CodeReadout::new(&look, "481226")
        .label("Pickup code")
        .variant(CodeVariant::Tile)
        .copy(false);
    assert_eq!(c.height(30), 6);
    let buf = buffer(30, 6, |f| f.render_widget(&c, Rect::new(0, 0, 30, 6)));
    let r = rows(&buf);
    assert!(r[0].starts_with('╭') && r[5].starts_with('╰'), "{r:?}");
    assert_eq!(r[2].trim_end(), "│  Pickup code               │");
    assert!(r[3].starts_with("│  481226"));
}

#[test]
fn a_countdown_writes_the_time_left_as_a_clock() {
    assert_eq!(countdown_text(42), "0:42");
    assert_eq!(countdown_text(545), "9:05");
    assert_eq!(countdown_text(3723), "1:02:03");
    assert_eq!(countdown_at(0, 60_000, 17_500), (43, 42_500.0 / 60_000.0));
    assert_eq!(countdown_at(0, 60_000, 90_000), (0, 0.0));
    assert_eq!(countdown_ms("1765792800000"), Some(1_765_792_800_000));
    assert_eq!(countdown_ms("2025-12-15T10:00:00Z"), Some(1_765_792_800_000));
    assert_eq!(countdown_ms("soon"), None);
    assert_eq!(
        CountdownWords::default().by_id("countdown.left"),
        Some("{remaining} left")
    );
}

#[test]
fn a_countdown_bar_empties_and_turns_critical_then_ends() {
    let look = look();
    let c = |now| Countdown::new(&look, 0, 60_000).now(now).label("Offer ends");
    let draw = |c: &Countdown, w| buffer(w, 2, |f| f.render_widget(c, Rect::new(0, 0, w, 2)));
    let at = c(30_000);
    assert_eq!(at.tone(), CountdownTone::Rest);
    assert_eq!(at.said(), "0:30 left");
    let buf = draw(&at, 40);
    let r = rows(&buf);
    assert_eq!(r[0], format!("Offer ends{}0:30", " ".repeat(26)));
    assert_eq!(r[1], "━".repeat(40));
    let primary = look.terminal(look.paint("countdown.base.rest.fill", "ground").unwrap());
    let track = look.terminal(look.paint("countdown.base.rest.track", "ground").unwrap());
    assert_eq!(buf[(19, 1)].fg, primary);
    assert_eq!(buf[(20, 1)].fg, track);
    // The last ten seconds in the critical tone.
    let late = c(52_000);
    assert_eq!(late.tone(), CountdownTone::Critical);
    let buf = draw(&late, 40);
    assert_eq!(
        buf[(36, 0)].fg,
        look.terminal(look.paint("countdown.base.critical.time", "ink").unwrap())
    );
    assert_eq!(
        buf[(0, 1)].fg,
        look.terminal(look.paint("countdown.base.critical.fill", "ground").unwrap())
    );
    // Over: the words, the bar all track, heard once.
    let over = c(61_000);
    assert_eq!(over.tone(), CountdownTone::Ended);
    assert_eq!(over.time_text(), "Time is up");
    let buf = draw(&over, 80);
    assert!(rows(&buf)[0].ends_with("Time is up"));
    assert_eq!(buf[(0, 1)].fg, track);
    let mut st = CountdownState::new();
    assert!(over.expired(&mut st));
    assert!(!over.expired(&mut st), "once");
    assert!(!c(10_000).expired(&mut CountdownState::new()));
    // Without color the track past the share is the light rule.
    let bare = look.clone().with_depth(Depth::None);
    let b = Countdown::new(&bare, 0, 60_000).now(30_000);
    let buf = draw(&b, 10);
    assert_eq!(rows(&buf)[1], "━━━━━─────");
}

#[test]
fn a_countdown_ring_is_one_cell_by_the_share_left() {
    let look = look();
    let ring = |now| {
        Countdown::new(&look, 0, 60_000)
            .now(now)
            .label("Code works for")
            .shape(CountdownShape::Ring)
    };
    let draw = |c: &Countdown, w| rows(&buffer(w, 1, |f| f.render_widget(c, Rect::new(0, 0, w, 1))))[0].clone();
    assert_eq!(draw(&ring(0), 40), "● Code works for 1:00");
    assert_eq!(draw(&ring(30_000), 40), "◑ Code works for 0:30");
    assert_eq!(draw(&ring(59_000), 40), "◔ Code works for 0:01");
    assert_eq!(draw(&ring(60_000), 40), "○ Code works for Time is up");
    assert_eq!(draw(&ring(30_000), 14), "◑ Code w… 0:30");
    assert_eq!(ring(0).height(), 1);
    let ascii = look.clone().with_charset(Charset::Ascii);
    let a = Countdown::new(&ascii, 0, 60_000)
        .now(15_000)
        .shape(CountdownShape::Ring);
    assert_eq!(draw(&a, 10), "+ 0:45");
}

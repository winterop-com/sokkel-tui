use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier};
use sokkel_tui::{
    Charset, Depth, InboxEvent, InboxFocus, InboxState, Key, KeyPress, Look, Notice, NotificationInbox, Pointer,
    PointerKind, Scheme, StatusTone, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

fn notices() -> Vec<Notice> {
    vec![
        Notice::new("n1", "nightly-export failed", "2 min ago")
            .line("Exit code 1 on build-03.example.org")
            .tone(StatusTone::Critical)
            .unread(true),
        Notice::new("n2", "grace mentioned you", "1 h ago")
            .line("On rebuild-index: can you look?")
            .unread(true),
        Notice::new("n3", "sync-inventory finished", "Yesterday")
            .line("4,210 rows in 3 min")
            .tone(StatusTone::Good),
    ]
}

/// The bell at the window's top end, and the panel over everything, last.
fn frame(w: u16, h: u16, inbox: &NotificationInbox, state: &mut InboxState) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| {
        let window = f.area();
        let bw = inbox.bell_width();
        let bell = Rect::new(w - bw - 1, 0, bw, 1);
        f.render_stateful_widget(inbox, bell, state);
        inbox.render_panel(window, bell, f.buffer_mut(), state);
    })
    .unwrap();
    term.backend().buffer().clone()
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

#[test]
fn the_bell_without_unread_is_the_icon_button_alone() {
    let look = look();
    let read: Vec<Notice> = notices().into_iter().map(|n| n.unread(false)).collect();
    let inbox = NotificationInbox::new(&look, read);
    assert_eq!(inbox.unread(), 0);
    assert_eq!(inbox.count(), None);
    assert_eq!(inbox.bell_width(), 3);
    assert_eq!(inbox.bell_words(), "Notifications", "the message's =0 form");
    let mut state = InboxState::default();
    let buf = frame(10, 1, &inbox, &mut state);
    assert_eq!(row(&buf, 0), format!("       {}  ", look.glyphs().bell));
    assert_eq!(state.bell(), Rect::new(6, 0, 3, 1));
}

#[test]
fn the_bell_carries_its_count_in_critical() {
    let look = look();
    let inbox = NotificationInbox::new(&look, notices()).focused(true);
    assert_eq!(inbox.unread(), 2);
    assert_eq!(inbox.count().as_deref(), Some("2"));
    assert_eq!(inbox.bell_width(), 4);
    assert_eq!(inbox.bell_words(), "Notifications, 2 unread");
    let mut state = InboxState::default();
    assert_eq!(inbox.tip(&state).as_deref(), Some("Notifications, 2 unread"));
    let buf = frame(10, 1, &inbox, &mut state);
    let bell = look.glyphs().bell;
    assert_eq!(
        row(&buf, 0),
        format!("    ┃ {bell}2 ┃"),
        "the ring outside the bell and its count"
    );
    let c = &buf[(7, 0)];
    assert_eq!(c.symbol(), "2");
    assert_eq!(c.bg, look.token("critical"));
    assert_eq!(c.fg, look.token("critical-foreground"));
    assert!(c.modifier.contains(Modifier::BOLD), "the badge role");

    let one = NotificationInbox::new(&look, notices().into_iter().take(1));
    assert_eq!(one.bell_words(), "Notifications, 1 unread");
    let many = NotificationInbox::new(
        &look,
        (0..120).map(|k| Notice::new(format!("n{k}"), "send-digest sent", "now").unread(true)),
    );
    assert_eq!(many.count().as_deref(), Some("99+"));
    assert_eq!(many.bell_width(), 6);
}

#[test]
fn enter_on_the_bell_opens_and_escape_closes() {
    let look = look();
    let inbox = NotificationInbox::new(&look, notices());
    let mut state = InboxState::default();
    assert_eq!(inbox.handle(&mut state, key(Key::Char('x'))), InboxEvent::Ignored);
    assert_eq!(inbox.handle(&mut state, key(Key::Enter)), InboxEvent::Opened);
    assert!(state.open);
    assert_eq!(state.focus, InboxFocus::Notice(0), "focus on the first notice");
    assert_eq!(
        inbox.handle(
            &mut state,
            KeyPress {
                alt: true,
                ..key(Key::Escape)
            }
        ),
        InboxEvent::Ignored
    );
    assert_eq!(inbox.handle(&mut state, key(Key::Escape)), InboxEvent::Closed);
    assert!(!state.open);
    assert_eq!(state.focus, InboxFocus::None);
}

#[test]
fn the_head_shows_mark_all_as_read_while_any_is_unread_and_the_app_wants_it() {
    let look = look();
    for (w, want) in [(80u16, true), (120, true), (80, false)] {
        let inbox = NotificationInbox::new(&look, notices()).mark_all_read(want);
        let mut state = InboxState::default();
        inbox.handle(&mut state, key(Key::Enter));
        let buf = frame(w, 24, &inbox, &mut state);
        let panel = state.panel();
        assert_eq!(panel.width, 38, "320 px");
        assert_eq!(panel.right(), state.bell().right(), "aligned to the bell's end");
        assert_eq!(panel.y, 1, "under the bell");
        let head = row(&buf, 2);
        assert!(head.contains("Notifications"), "{head}");
        assert_eq!(head.contains("Mark all as read"), want, "{head}");
        let title_x = panel.x + 2;
        assert!(buf[(title_x, 2)].modifier.contains(Modifier::BOLD), "the head role");
        let rule = row(&buf, 3);
        assert!(
            rule.trim_start().starts_with('├') && rule.trim_end().ends_with('┤'),
            "{rule}"
        );
        assert_eq!(buf[(panel.x + 5, 3)].fg, look.token("border"));
    }
    // All read: no Mark all as read, whatever the app wants.
    let read: Vec<Notice> = notices().into_iter().map(|n| n.unread(false)).collect();
    let inbox = NotificationInbox::new(&look, read).mark_all_read(true);
    assert!(!inbox.shows_mark_all());
}

#[test]
fn unread_and_read_notices() {
    let look = look();
    let inbox = NotificationInbox::new(&look, notices());
    let mut state = InboxState::default();
    state.open = true;
    let buf = frame(80, 24, &inbox, &mut state);
    let panel = state.panel();
    let (x0, xr) = (panel.x + 1, panel.right() - 1);
    // The first notice, unread, rows 4 to 6.
    assert!(row(&buf, 4).contains("nightly-export failed"));
    assert!(row(&buf, 5).contains("Exit code 1 on build-03"));
    assert!(row(&buf, 6).contains("2 min ago"));
    let unread = look.fill("notification-inbox.base.unread.notice", "ground");
    for y in 4..7 {
        assert_eq!(buf[(x0 + 1, y)].bg, unread, "the unread ground, row {y}");
        assert_eq!(buf[(x0, y)].bg, look.token("popover"), "the list's padding");
    }
    let dot = &buf[(x0 + 2, 4)];
    assert_eq!(dot.symbol(), "●");
    assert_eq!(dot.fg, look.token("critical"), "the tone's dot");
    let end = &buf[(xr - 3, 4)];
    assert_eq!(end.symbol(), "●", "the unread dot at the title row's end");
    assert_eq!(end.fg, look.token("primary"));
    // An unread title is medium (450, contract 0.37.5): not bold in a cell.
    assert!(
        !buf[(x0 + 4, 4)].modifier.contains(Modifier::BOLD),
        "unread: the body role"
    );
    assert_eq!(buf[(x0 + 4, 5)].fg, look.token("muted-foreground"), "the line");
    assert_eq!(buf[(x0 + 4, 6)].fg, look.token("muted-foreground"), "when");
    // The second, unread and neutral: its dot in muted-foreground.
    assert_eq!(buf[(x0 + 2, 7)].fg, look.token("muted-foreground"));
    // The third, read: rows 10 to 12, on the popover, its title in the body role, no end dot.
    assert!(row(&buf, 10).contains("sync-inventory finished"));
    assert_eq!(buf[(x0 + 1, 10)].bg, look.token("popover"));
    assert!(
        !buf[(x0 + 4, 10)].modifier.contains(Modifier::BOLD),
        "read: the body role"
    );
    assert_eq!(buf[(xr - 3, 10)].symbol(), " ");
    assert_eq!(buf[(x0 + 2, 10)].fg, look.token("good"));
    assert!(row(&buf, 13).contains('╰'), "the box ends under the last notice");
}

#[test]
fn the_empty_inbox_says_so() {
    let look = look();
    let inbox = NotificationInbox::new(&look, Vec::new()).mark_all_read(true);
    let mut state = InboxState::default();
    assert_eq!(inbox.handle(&mut state, key(Key::Enter)), InboxEvent::Opened);
    assert_eq!(state.focus, InboxFocus::None);
    assert_eq!(inbox.handle(&mut state, key(Key::Tab)), InboxEvent::Ignored);
    let buf = frame(80, 24, &inbox, &mut state);
    assert!(!row(&buf, 2).contains("Mark all as read"));
    let p = state.panel();
    assert!(
        (p.x + 1..p.right() - 1).all(|x| buf[(x, 4)].symbol() == " "),
        "32 px down: a blank row"
    );
    let words = row(&buf, 6);
    assert!(words.contains("You are all caught up"), "{words}");
    let at = row(&buf, 6).chars().position(|c| c == 'Y').unwrap() as u16;
    assert_eq!(buf[(at, 6)].fg, look.token("muted-foreground"));
    assert!(
        row(&buf, 5).contains(look.glyphs().bell_off),
        "the bell struck through over the words"
    );
    let inner = state.panel().width - 2;
    let start = at - state.panel().x - 1;
    let after = inner - start - "You are all caught up".len() as u16;
    assert!(start.abs_diff(after) <= 1, "centered: {start} and {after}");
    assert_eq!(row(&buf, 8).trim_start().chars().next(), Some('╰'));
}

#[test]
fn tab_moves_between_mark_all_and_the_notices_and_enter_opens() {
    let look = look();
    let inbox = NotificationInbox::new(&look, notices()).mark_all_read(true);
    let mut state = InboxState::default();
    inbox.handle(&mut state, key(Key::Enter));
    frame(80, 24, &inbox, &mut state);
    assert_eq!(inbox.handle(&mut state, key(Key::Tab)), InboxEvent::Moved);
    assert_eq!(state.focus, InboxFocus::Notice(1));
    let buf = frame(80, 24, &inbox, &mut state);
    let x0 = state.panel().x + 1;
    for y in 7..10 {
        assert_eq!(buf[(x0 + 1, y)].symbol(), "▌", "the focus mark down the notice");
        // The focus outline in ring (the contract's review dropped ring/50).
        let ring = look.ring("notification-inbox.base.focus.notice", "outline").unwrap();
        assert_eq!(buf[(x0 + 1, y)].fg, look.terminal(ring));
    }
    assert_eq!(buf[(x0 + 1, 4)].symbol(), " ");
    assert_eq!(
        inbox.tip(&state).as_deref(),
        Some("grace mentioned you  On rebuild-index: can you look?  Unread"),
        "the line cut short said whole, and Unread in words"
    );
    assert_eq!(
        inbox.handle(&mut state, key(Key::Enter)),
        InboxEvent::OpenNotice("n2".into())
    );
    assert!(state.open, "the app marks it read; the inbox stays open");

    inbox.handle(&mut state, key(Key::Tab));
    assert_eq!(state.focus, InboxFocus::Notice(2));
    assert_eq!(inbox.tip(&state), None, "read and whole: nothing more to say");
    inbox.handle(&mut state, key(Key::Tab));
    assert_eq!(state.focus, InboxFocus::MarkAllRead, "round, from the last to the head");
    let buf = frame(80, 24, &inbox, &mut state);
    assert!(row(&buf, 2).contains("┃ Mark all as read ┃"), "{}", row(&buf, 2));
    assert_eq!(inbox.handle(&mut state, key(Key::Enter)), InboxEvent::MarkAllRead);
    inbox.handle(&mut state, key(Key::BackTab));
    assert_eq!(state.focus, InboxFocus::Notice(2));

    // Up and Down between the notices, Home and End to the ends.
    inbox.handle(&mut state, key(Key::Up));
    assert_eq!(state.focus, InboxFocus::Notice(1));
    inbox.handle(&mut state, key(Key::Home));
    assert_eq!(state.focus, InboxFocus::Notice(0));
    inbox.handle(&mut state, key(Key::Up));
    assert_eq!(state.focus, InboxFocus::Notice(0));
    inbox.handle(&mut state, key(Key::End));
    assert_eq!(state.focus, InboxFocus::Notice(2));

    // All marked read, Mark all as read goes, and focus with it to the first notice.
    let read: Vec<Notice> = notices().into_iter().map(|n| n.unread(false)).collect();
    let after = NotificationInbox::new(&look, read).mark_all_read(true);
    state.focus = InboxFocus::MarkAllRead;
    frame(80, 24, &after, &mut state);
    assert_eq!(state.focus, InboxFocus::Notice(0));
}

#[test]
fn without_on_open_the_notices_take_no_focus() {
    let look = look();
    let inbox = NotificationInbox::new(&look, notices())
        .opens(false)
        .mark_all_read(true);
    let mut state = InboxState::default();
    inbox.handle(&mut state, key(Key::Enter));
    assert_eq!(state.focus, InboxFocus::MarkAllRead);
    inbox.handle(&mut state, key(Key::Tab));
    assert_eq!(state.focus, InboxFocus::MarkAllRead);
    assert_eq!(inbox.handle(&mut state, key(Key::Down)), InboxEvent::Ignored);
}

#[test]
fn more_notices_than_fit_scroll() {
    let look = look();
    let jobs = [
        "nightly-export",
        "sync-inventory",
        "rebuild-index",
        "send-digest",
        "import-orders",
    ];
    let many: Vec<Notice> = (0..10)
        .map(|k| {
            Notice::new(
                format!("n{k}"),
                format!("{} finished", jobs[k % 5]),
                format!("{k} h ago"),
            )
            .line("On harbor")
            .unread(k < 3)
        })
        .collect();
    for (w, h) in [(80u16, 40u16), (120, 40)] {
        let inbox = NotificationInbox::new(&look, many.clone());
        let mut state = InboxState::default();
        inbox.handle(&mut state, key(Key::Enter));
        let buf = frame(w, h, &inbox, &mut state);
        let panel = state.panel();
        assert_eq!(panel.height, 4 + 21, "the list at most 21 rows (384 px)");
        assert!(state.scroll.overflows());
        let bar = panel.right() - 2;
        assert_eq!(
            buf[(bar, 4)].symbol(),
            look.glyphs().scroll_thumb,
            "the scroller at the top"
        );
        assert!(snapshot::text(&buf).contains("6 h ago") && !snapshot::text(&buf).contains("7 h ago"));

        assert_eq!(inbox.handle(&mut state, key(Key::End)), InboxEvent::Moved);
        assert_eq!(state.focus, InboxFocus::Notice(9));
        assert!(state.scroll.top > 0, "the last notice brought into view");
        let buf = frame(w, h, &inbox, &mut state);
        assert!(snapshot::text(&buf).contains("9 h ago"));
        assert!(!snapshot::text(&buf).contains("0 h ago"));

        // The wheel over the list moves it back.
        let p = Pointer {
            kind: PointerKind::ScrollUp,
            at: Position::new(panel.x + 5, panel.y + 6),
        };
        let top = state.scroll.top;
        assert_eq!(inbox.pointer(&mut state, p), InboxEvent::Moved);
        assert!(state.scroll.top < top);
    }
}

#[test]
fn the_panel_keeps_to_a_short_window() {
    let look = look();
    let inbox = NotificationInbox::new(&look, notices());
    let mut state = InboxState::default();
    inbox.handle(&mut state, key(Key::Enter));
    frame(80, 8, &inbox, &mut state);
    assert_eq!(state.panel().bottom(), 8);
    assert!(state.scroll.overflows());
}

#[test]
fn the_pointer_opens_presses_and_closes() {
    let look = look();
    let inbox = NotificationInbox::new(&look, notices()).mark_all_read(true);
    let mut state = InboxState::default();
    frame(80, 24, &inbox, &mut state);
    let press = |x, y| Pointer {
        kind: PointerKind::Press,
        at: Position::new(x, y),
    };
    let bell = state.bell();
    assert_eq!(inbox.pointer(&mut state, press(bell.x + 1, 0)), InboxEvent::Opened);
    let buf = frame(80, 24, &inbox, &mut state);
    let panel = state.panel();
    assert!(!snapshot::text(&buf).contains('▌'), "no ring for a press");
    let mv = Pointer {
        kind: PointerKind::Move,
        at: Position::new(panel.x + 10, 11),
    };
    assert_eq!(inbox.pointer(&mut state, mv), InboxEvent::Moved);
    assert_eq!(state.hover, Some(2));
    let buf = frame(80, 24, &inbox, &mut state);
    assert_eq!(
        buf[(panel.x + 2, 11)].bg,
        look.fill("notification-inbox.base.hover.notice", "ground")
    );
    assert_eq!(
        inbox.pointer(&mut state, press(panel.x + 10, 11)),
        InboxEvent::OpenNotice("n3".into())
    );
    let mark = panel.right() - 5;
    assert_eq!(inbox.pointer(&mut state, press(mark, 2)), InboxEvent::MarkAllRead);
    assert_eq!(inbox.pointer(&mut state, press(panel.x + 3, 2)), InboxEvent::Ignored);
    assert_eq!(inbox.pointer(&mut state, press(2, 20)), InboxEvent::Closed);
    assert!(!state.open);
    inbox.pointer(&mut state, press(bell.x, 0));
    assert_eq!(
        inbox.pointer(&mut state, press(bell.x, 0)),
        InboxEvent::Closed,
        "the bell again"
    );
}

#[test]
fn ascii_and_no_color_still_read() {
    let look = Look::new("tidevann", Scheme::Light)
        .unwrap()
        .with_charset(Charset::Ascii)
        .with_depth(Depth::None);
    let inbox = NotificationInbox::new(&look, notices())
        .mark_all_read(true)
        .focused(true);
    let mut state = InboxState::default();
    let buf = frame(80, 24, &inbox, &mut state);
    assert_eq!(row(&buf, 0).trim(), "[!2]", "the bell's bare ends and its count");
    assert!(
        buf[(76, 0)].modifier.contains(Modifier::REVERSED),
        "focus without color"
    );
    inbox.handle(&mut state, key(Key::Enter));
    let buf = frame(80, 24, &inbox, &mut state);
    let text = snapshot::text(&buf);
    assert!(text.is_ascii(), "{text}");
    assert!(row(&buf, 1).trim_start().starts_with('+'), "{}", row(&buf, 1));
    assert!(row(&buf, 2).contains("Notifications"));
    assert!(row(&buf, 2).contains("[Mark all as read]"));
    let first = row(&buf, 4);
    assert!(first.contains(">* nightly-export failed"), "{first}");
    assert!(
        first.trim_end().trim_end_matches('|').trim_end().ends_with('*'),
        "the unread dot: {first}"
    );
    let x0 = state.panel().x + 1;
    assert!(
        !buf[(x0 + 4, 4)].modifier.contains(Modifier::BOLD),
        "medium is not bold"
    );
    assert!(
        buf[(x0 + 4, 4)].modifier.contains(Modifier::REVERSED),
        "focus without color"
    );
    assert!(
        buf.content()
            .iter()
            .all(|c| c.fg == Color::Reset && c.bg == Color::Reset)
    );
}

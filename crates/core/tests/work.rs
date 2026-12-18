//! The toast and the board, from sokkel-design `parts/toast` and `parts/board`: their words,
//! cells, keys and timers, and the toasts in the shell's runtime.

use jiff::civil::date;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::Widget;
use sokkel_tui::app::{Chrome, Cx, ShellApp};
use sokkel_tui::{
    Board, BoardColumn, BoardEvent, BoardFocus, BoardItem, BoardLabel, BoardLane, BoardState, BoardWords, Key,
    KeyPress, Look, Pointer, PointerKind, Rail, Scheme, StatusLine, Toast, ToastEvent, ToastFocus, ToastPriority,
    ToastStack, ToastType, ToastWords, Toaster, TopBar, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn find(buf: &Buffer, words: &str) -> Option<(u16, u16)> {
    let text = snapshot::text(buf);
    text.lines().enumerate().find_map(|(y, line)| {
        let at = line.find(words)?;
        Some((line[..at].chars().count() as u16, y as u16))
    })
}

// The toast.

#[test]
fn a_toasts_words_are_the_specs() {
    let w = ToastWords::default();
    assert_eq!(w.by_id("toast.close"), Some("Close toast"));
    assert_eq!(w.by_id("toast.region"), Some("Notifications"));
}

#[test]
fn three_show_newest_first_and_a_fourth_waits_its_turn() {
    let mut t = Toaster::new();
    let ids: Vec<u64> = (1..=4).map(|n| t.add(Toast::new(format!("Run {n}")))).collect();
    let shown: Vec<u64> = t.visible().iter().map(|(id, _)| *id).collect();
    assert_eq!(shown, vec![ids[3], ids[2], ids[1]], "the newest three, newest first");
    assert_eq!(t.waiting(), 1);
    // The one waiting holds its timer: the three close first, then it shows its whole time.
    t.tick(0);
    t.tick(5000);
    let mut closed = t.take_closed();
    closed.sort();
    assert_eq!(closed, vec![ids[1], ids[2], ids[3]]);
    assert_eq!(t.visible()[0].0, ids[0]);
    t.tick(9999);
    assert!(!t.is_empty(), "its 5000 ms began when it came into view");
    t.tick(10_000);
    assert!(t.is_empty());
}

#[test]
fn a_timer_holds_while_focus_is_in_the_toasts_and_0_keeps_one() {
    let mut t = Toaster::new();
    let kept = t.add(Toast::new("Token copied").timeout(0));
    let run = t.add(Toast::new("Run started"));
    t.tick(0);
    assert!(t.enter(), "F6");
    assert_eq!(t.focus(), Some(ToastFocus::Toast(run)), "the newest first");
    t.tick(60_000);
    assert!(t.get(run).is_some(), "held while focus is in them");
    assert_eq!(t.handle(key(Key::Escape)), ToastEvent::Closed(run));
    assert_eq!(t.focus(), Some(ToastFocus::Toast(kept)), "focus to the next toast");
    t.handle(key(Key::Escape));
    assert!(t.is_empty() && !t.focused());
}

#[test]
fn tab_reaches_each_toast_its_action_and_its_close_then_leaves() {
    let mut t = Toaster::new();
    let a = t.add(Toast::new("sync-inventory failed").action("View run"));
    let b = t.add(Toast::new("Run started"));
    t.enter();
    let mut seen = vec![t.focus().unwrap()];
    loop {
        match t.handle(key(Key::Tab)) {
            ToastEvent::Moved => seen.push(t.focus().unwrap()),
            ToastEvent::Left => break,
            e => panic!("{e:?}"),
        }
    }
    assert_eq!(
        seen,
        vec![
            ToastFocus::Toast(b),
            ToastFocus::Close(b),
            ToastFocus::Toast(a),
            ToastFocus::Action(a),
            ToastFocus::Close(a)
        ]
    );
    assert!(!t.focused(), "past the last, focus goes back where it was");
    t.enter();
    assert_eq!(
        t.handle(KeyPress::shift(Key::Tab)),
        ToastEvent::Left,
        "Shift Tab before the first"
    );
    t.enter();
    for _ in 0..3 {
        t.handle(key(Key::Tab));
    }
    assert_eq!(t.handle(key(Key::Enter)), ToastEvent::Action(a));
    t.handle(key(Key::Tab));
    assert_eq!(t.handle(key(Key::Char(' '))), ToastEvent::Closed(a));
}

#[test]
fn a_high_priority_toast_is_said_at_once() {
    let mut t = Toaster::new();
    t.add(Toast::new("Run started"));
    assert_eq!(t.take_said(), None, "low waits its turn in the region");
    t.add(
        Toast::new("Disk full")
            .description("harbor.example.org")
            .priority(ToastPriority::High),
    );
    assert_eq!(t.take_said().as_deref(), Some("Disk full: harbor.example.org"));
}

#[test]
fn toasts_stand_in_the_rooms_end_corner_a_row_apart() {
    let look = look();
    let mut t = Toaster::new();
    t.add(
        Toast::new("Run started")
            .kind(ToastType::Info)
            .description("nightly-export #4182"),
    );
    t.add(
        Toast::new("sync-inventory failed")
            .kind(ToastType::Error)
            .action("View run"),
    );
    let stack = ToastStack::new(&look, &t);
    let room = Rect::new(0, 0, 120, 30);
    let places = stack.places(room);
    let (newest, older) = (places[0], places[1]);
    assert_eq!(newest.area.width, 46, "384 px");
    assert_eq!(newest.area.right(), 119, "a column in from the end");
    assert_eq!(newest.area.bottom(), 29, "a row up from the room's bottom");
    assert_eq!(newest.area.height, 3, "one row without a description");
    assert_eq!(older.area.height, 4, "the description under the title");
    assert_eq!(older.area.bottom() + 1, newest.area.y, "a row apart");
    assert_eq!(newest.close.width, 3);
    let action = newest.action.unwrap();
    assert_eq!(
        action.right() + 1,
        newest.close.x,
        "the action a column before the close"
    );
    assert_eq!(ToastStack::width(30), 28, "the room less 2 where it is narrower");

    let mut buf = Buffer::empty(room);
    (&stack).render(room, &mut buf);
    let g = look.glyphs();
    let (mx, my) = find(&buf, "sync-inventory failed").unwrap();
    assert_eq!(buf[(mx - 2, my)].symbol(), g.issue_critical, "circle-alert for error");
    assert_eq!(
        buf[(mx - 2, my)].fg,
        look.terminal(look.paint("toast.error.rest.container", "mark").unwrap()),
        "the type's ink"
    );
    let (dx, dy) = find(&buf, "nightly-export #4182").unwrap();
    assert_eq!(
        buf[(dx, dy)].fg,
        look.terminal(look.paint("toast.base.rest.description", "ink").unwrap())
    );
    assert_eq!(
        buf[(newest.area.x, newest.area.y)].fg,
        look.terminal(look.paint("toast.base.rest.toast", "edge").unwrap()),
        "border-strong"
    );
    // A press on the close closes, on the action presses it.
    let press = |x, y| Pointer::new(PointerKind::Press, Position::new(x, y));
    assert_eq!(
        stack.pointer(room, press(newest.close.x + 1, newest.close.y)),
        ToastEvent::Closed(newest.id)
    );
    assert_eq!(
        stack.pointer(room, press(action.x, action.y)),
        ToastEvent::Action(newest.id)
    );
}

#[test]
fn focus_on_a_toast_draws_its_edge_in_the_ring_and_says_its_title() {
    let look = look();
    let mut t = Toaster::new();
    let id = t.add(Toast::new(
        "An export with a title far too long for the toast to show it whole at all",
    ));
    t.enter();
    let room = Rect::new(0, 0, 80, 10);
    let mut buf = Buffer::empty(room);
    let stack = ToastStack::new(&look, &t);
    (&stack).render(room, &mut buf);
    let p = stack.places(room)[0];
    assert_eq!(buf[(p.area.x, p.area.y)].fg, look.terminal(look.color("ring")));
    let row = snapshot::text(&buf)
        .lines()
        .nth(p.title.y as usize)
        .unwrap()
        .to_string();
    assert!(row.contains(look.glyphs().ellipsis), "cut: {row}");
    assert_eq!(
        t.tip(&ToastWords::default()).as_deref(),
        Some("An export with a title far too long for the toast to show it whole at all")
    );
    t.handle(key(Key::Tab));
    assert_eq!(t.focus(), Some(ToastFocus::Close(id)));
    assert_eq!(t.tip(&ToastWords::default()).as_deref(), Some("Close toast"));
}

/// An app with a toaster: a run started on the page.
#[derive(Default)]
struct Runs {
    toaster: Toaster,
    added: bool,
    actions: usize,
}

impl ShellApp for Runs {
    fn chrome<'a>(&'a self, look: &'a Look) -> Chrome<'a> {
        Chrome {
            rail: Rail::new(look, "T", "Tidevann"),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look)),
        }
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut Cx) {
        if !self.added {
            self.added = true;
            self.toaster.add(
                Toast::new("Run started")
                    .kind(ToastType::Info)
                    .action("View run")
                    .timeout(0),
            );
        }
        let words = format!("actions {}", self.actions);
        f.buffer_mut()
            .set_string(area.x, area.y, words, ratatui::style::Style::new());
    }

    fn toaster(&mut self) -> Option<&mut Toaster> {
        Some(&mut self.toaster)
    }

    fn toast_event(&mut self, event: ToastEvent) {
        if let ToastEvent::Action(id) = event {
            self.actions += 1;
            self.toaster.close(id);
        }
    }
}

#[test]
fn the_shell_draws_the_toasts_and_f6_reaches_them() {
    let keys = |names: &[&str]| -> Vec<KeyPress> { names.iter().filter_map(|k| KeyPress::named(k)).collect() };
    let shot = |names: &[&str]| {
        snapshot::text(&sokkel_tui::app::shot(
            Runs::default(),
            look(),
            (120, 30),
            |_| {},
            &keys(names),
        ))
    };
    let at_rest = shot(&["right"]);
    assert!(
        at_rest.contains("Run started") && at_rest.contains("View run"),
        "{at_rest}"
    );
    // F6, Tab to the action, Enter presses it: the app counts it and closes the toast.
    let pressed = shot(&["f6", "tab", "enter"]);
    assert!(
        pressed.contains("actions 1") && !pressed.contains("Run started"),
        "{pressed}"
    );
    // F6 then Escape closes it.
    let closed = shot(&["f6", "esc"]);
    assert!(!closed.contains("Run started"), "{closed}");
}

// The board.

fn columns() -> Vec<BoardColumn> {
    vec![
        BoardColumn::new("backlog", "Backlog").cards([
            BoardItem::new("a", "Export orders as Parquet").code("HRB-151"),
            BoardItem::new("b", "Show the last five runs").code("JNP-88").menu(true),
        ]),
        BoardColumn::new("progress", "In progress").limit(1).cards([
            BoardItem::new("c", "nightly-export fails when the orders feed is empty")
                .code("HRB-142")
                .labels([BoardLabel::new("bug")])
                .due(date(2026, 11, 3))
                .comments(7)
                .checklist(3, 5)
                .assignee("ada"),
            BoardItem::new("d", "Rebuild the search index").code("JNP-86"),
        ]),
        BoardColumn::new("locked", "Frozen").locked(true),
        BoardColumn::new("done", "Done").empty("No items"),
    ]
}

#[test]
fn a_boards_words_are_the_specs() {
    let w = BoardWords::default();
    assert_eq!(BoardWords::due(date(2026, 12, 3)), "Dec 3");
    assert_eq!(w.due_title(date(2026, 12, 3), false), "Due Thursday, December 3");
    assert_eq!(
        w.due_title(date(2026, 12, 3), true),
        "Overdue, was due Thursday, December 3"
    );
    assert_eq!(w.limit(2, 4), "2 of a limit of 4");
    assert_eq!(w.over(1, 2), "1 over the limit of 2");
    assert_eq!(w.comments.say(1), "1 comment");
    assert_eq!(w.comments.say(1200), "1,200 comments");
    assert_eq!(w.checklist(2, 5), "2 of 5 checklist items done");
    assert_eq!(w.assignee("grace"), "Assigned to grace");
    assert_eq!(w.move_card("HRB-142"), "Move HRB-142");
    assert_eq!(w.column_move("In progress"), "Move In progress");
    assert_eq!(w.by_id("boardLane.collapse"), Some("Fold the lane"));
    assert_eq!(w.by_id("boardLane.expand"), Some("Unfold the lane"));
    assert_eq!(w.by_id("boardCard.menu"), Some("More actions"));
}

#[test]
fn tab_reaches_the_grips_then_each_card_and_its_menu() {
    let look = look();
    let cols = columns();
    let board = Board::new(&look, &cols, date(2026, 11, 5)).column_moves(true);
    let stops = board.stops();
    assert_eq!(stops[0], BoardFocus::ColumnGrip("backlog".into()));
    let cards: Vec<&BoardFocus> = stops
        .iter()
        .filter(|s| !matches!(s, BoardFocus::ColumnGrip(_)))
        .collect();
    assert_eq!(
        cards,
        vec![
            &BoardFocus::Card("a".into()),
            &BoardFocus::Card("b".into()),
            &BoardFocus::Menu("b".into()),
            &BoardFocus::Card("c".into()),
            &BoardFocus::Card("d".into()),
        ]
    );
    let mut st = BoardState::focused(BoardFocus::Card("b".into()));
    assert_eq!(board.handle(&mut st, key(Key::Enter)), BoardEvent::Select("b".into()));
    board.handle(&mut st, key(Key::Tab));
    assert_eq!(board.handle(&mut st, key(Key::Enter)), BoardEvent::Menu("b".into()));
    assert_eq!(board.tip(&st).as_deref(), Some("More actions"));
}

#[test]
fn the_arrows_move_focus_between_cards() {
    let look = look();
    let cols = columns();
    let board = Board::new(&look, &cols, date(2026, 11, 5));
    let mut st = BoardState::focused(BoardFocus::Card("a".into()));
    board.handle(&mut st, key(Key::Down));
    assert_eq!(st.focus, Some(BoardFocus::Card("b".into())));
    board.handle(&mut st, key(Key::Right));
    assert_eq!(st.focus, Some(BoardFocus::Card("d".into())), "the same place beside");
    assert_eq!(
        board.handle(&mut st, key(Key::Right)),
        BoardEvent::Ignored,
        "no cards past it"
    );
}

#[test]
fn space_picks_a_card_up_the_arrows_carry_it_and_space_lets_it_go() {
    let look = look();
    let cols = columns();
    let refuse_done = |_: &str, to: &str| to != "done";
    let board = Board::new(&look, &cols, date(2026, 11, 5));
    let mut st = BoardState::focused(BoardFocus::Card("a".into()));
    assert_eq!(board.handle(&mut st, key(Key::Char(' '))), BoardEvent::PickedUp);
    assert!(st.carrying());
    assert_eq!(board.handle(&mut st, key(Key::Right)), BoardEvent::Carried);
    assert_eq!(board.handle(&mut st, key(Key::Down)), BoardEvent::Carried);
    assert_eq!(board.tip(&st).as_deref(), Some("Move HRB-151: In progress"));
    // The drop line between c and d.
    let area = Rect::new(0, 0, 160, 40);
    let l = board.layout(area, &mut st);
    let line = l.drop_line.expect("the line");
    let c = l.cards.iter().find(|(id, _)| id == "c").unwrap().1;
    assert_eq!(line.y, c.bottom(), "under c");
    let BoardEvent::Move(m) = board.handle(&mut st, key(Key::Char(' '))) else {
        panic!("a move")
    };
    assert_eq!(
        (m.card.as_str(), m.from.column.as_str(), m.to.column.as_str(), m.index),
        ("a", "backlog", "progress", 1)
    );
    // A locked column is passed over; one can_drop refuses is too.
    let mut st = BoardState::focused(BoardFocus::Card("c".into()));
    board.handle(&mut st, key(Key::Char(' ')));
    board.handle(&mut st, key(Key::Right));
    let BoardEvent::Move(m) = board.handle(&mut st, key(Key::Enter)) else {
        panic!()
    };
    assert_eq!(m.to.column, "done", "Frozen passed over");
    let picky = Board::new(&look, &cols, date(2026, 11, 5)).can_drop(&refuse_done);
    let mut st = BoardState::focused(BoardFocus::Card("c".into()));
    picky.handle(&mut st, key(Key::Char(' ')));
    assert_eq!(picky.handle(&mut st, key(Key::Right)), BoardEvent::Ignored);
    // Escape puts it back; let go where it was, nothing moved.
    assert_eq!(picky.handle(&mut st, key(Key::Escape)), BoardEvent::Cancelled);
    picky.handle(&mut st, key(Key::Char(' ')));
    assert_eq!(picky.handle(&mut st, key(Key::Char(' '))), BoardEvent::Cancelled);
}

#[test]
fn a_column_is_carried_by_its_grip_and_never_across_a_locked_one() {
    let look = look();
    let cols = columns();
    let board = Board::new(&look, &cols, date(2026, 11, 5)).column_moves(true);
    let mut st = BoardState::focused(BoardFocus::ColumnGrip("backlog".into()));
    assert_eq!(board.tip(&st).as_deref(), Some("Move Backlog"));
    board.handle(&mut st, key(Key::Char(' ')));
    board.handle(&mut st, key(Key::Right));
    assert_eq!(
        board.handle(&mut st, key(Key::Right)),
        BoardEvent::Ignored,
        "Frozen is locked"
    );
    assert_eq!(
        board.handle(&mut st, key(Key::Enter)),
        BoardEvent::ColumnMove { from: 0, to: 1 }
    );
}

#[test]
fn a_column_head_counts_and_warns_past_its_limit() {
    let look = look();
    let cols = columns();
    let board = Board::new(&look, &cols, date(2026, 11, 5));
    let area = Rect::new(0, 0, 160, 30);
    let mut buf = Buffer::empty(area);
    let mut st = BoardState::default();
    board.render(area, &mut buf, &mut st);
    let (x, y) = find(&buf, " 2/1 ").expect("count/limit");
    assert_eq!(
        buf[(x + 1, y)].bg,
        look.terminal(look.paint("board.base.over.count", "ground").unwrap())
    );
    assert_eq!(
        buf[(x + 1, y)].fg,
        look.terminal(look.paint("board.base.over.count", "ink").unwrap())
    );
    let (bx, by) = find(&buf, " 2 ").expect("the backlog's count");
    assert_eq!(
        buf[(bx + 1, by)].bg,
        look.terminal(look.paint("board.base.rest.count", "ground").unwrap())
    );
    assert_eq!(board.count_tip(&cols[1]).as_deref(), Some("1 over the limit of 1"));
    // Columns 34 wide (288 px), a column apart; the empty one's words in its dashed box.
    let l = board.layout(area, &mut st);
    assert_eq!(l.heads[1].1.x - l.heads[0].1.x, 35);
    let (ex, ey) = find(&buf, "No items").unwrap();
    assert_eq!(
        buf[(ex, ey)].fg,
        look.terminal(look.paint("board.base.rest.empty", "ink").unwrap())
    );
    assert!(snapshot::text(&buf).contains(look.glyphs().dashed_across));
}

#[test]
fn a_card_shows_its_code_title_labels_and_foot_and_focus_and_selection_draw_its_edge() {
    let look = look();
    let cols = columns();
    let board = Board::new(&look, &cols, date(2026, 11, 5)).selected(Some("d"));
    let area = Rect::new(0, 0, 160, 40);
    let mut buf = Buffer::empty(area);
    let mut st = BoardState::focused(BoardFocus::Card("c".into()));
    board.render(area, &mut buf, &mut st);
    let l = board.layout(area, &mut st);
    let c = l.cards.iter().find(|(id, _)| id == "c").unwrap().1;
    let d = l.cards.iter().find(|(id, _)| id == "d").unwrap().1;
    assert_eq!(c.width, 32, "a column in from each side of the column");
    assert_eq!(buf[(c.x, c.y)].fg, look.terminal(look.color("ring")), "focus");
    assert_eq!(
        buf[(d.x, d.y)].fg,
        look.terminal(look.paint("board.base.selected.card", "edge").unwrap()),
        "selected"
    );
    let text = snapshot::text(&buf);
    assert!(text.contains("HRB-142") && text.contains("bug"), "{text}");
    let (nx, ny) = find(&buf, "Nov 3").unwrap();
    assert_eq!(buf[(nx, ny)].fg, look.terminal(look.color("critical-ink")), "overdue");
    assert!(text.contains("3/5") && text.contains("ada"));
    let (tx, ty) = find(&buf, "nightly-export fails").unwrap();
    assert!(
        buf[(tx, ty)].modifier.contains(ratatui::style::Modifier::BOLD),
        "section-title"
    );
    assert_eq!(
        board.tip(&st).as_deref(),
        Some(
            "nightly-export fails when the orders feed is empty, Overdue, was due Tuesday, November 3, 7 comments, \
             3 of 5 checklist items done, Assigned to ada, bug"
        )
    );
}

#[test]
fn a_title_is_cut_at_its_lines() {
    let look = look();
    let cols = vec![BoardColumn::new("a", "A").cards([BoardItem::new(
        "x",
        "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen",
    )])];
    let one = Board::new(&look, &cols, date(2026, 11, 5)).title_lines(1);
    let three = Board::new(&look, &cols, date(2026, 11, 5));
    let card = &cols[0].cards[0];
    assert_eq!(three.card_height(card, 32) - one.card_height(card, 32), 2);
}

#[test]
fn lanes_fold_and_hold_their_own_cards() {
    let look = look();
    let cols = vec![
        BoardColumn::new("a", "A").cards([
            BoardItem::new("h1", "Harbor work").lane("harbor"),
            BoardItem::new("j1", "Juniper work").lane("juniper"),
        ]),
        BoardColumn::new("b", "B"),
    ];
    let lanes = [
        BoardLane::new("harbor", "harbor"),
        BoardLane::new("juniper", "juniper").collapsed(true),
    ];
    let board = Board::new(&look, &cols, date(2026, 11, 5)).lanes(&lanes);
    assert_eq!(
        board.stops(),
        vec![
            BoardFocus::LaneToggle("harbor".into()),
            BoardFocus::Card("h1".into()),
            BoardFocus::LaneToggle("juniper".into()),
        ],
        "a folded lane's cards are out of reach"
    );
    let mut st = BoardState::focused(BoardFocus::LaneToggle("juniper".into()));
    assert_eq!(board.tip(&st).as_deref(), Some("Unfold the lane"));
    assert_eq!(
        board.handle(&mut st, key(Key::Enter)),
        BoardEvent::Collapse {
            lane: "juniper".into(),
            collapsed: false
        }
    );
    let area = Rect::new(0, 0, 100, 30);
    let mut buf = Buffer::empty(area);
    board.render(area, &mut buf, &mut st);
    let text = snapshot::text(&buf);
    assert!(text.contains("Harbor work") && !text.contains("Juniper work"), "{text}");
    let (_, hy) = find(&buf, "harbor").unwrap();
    assert!(hy > 1, "under the heads and their rule");
    // Carried within its lane: the move names it.
    let mut st = BoardState::focused(BoardFocus::Card("h1".into()));
    board.handle(&mut st, key(Key::Char(' ')));
    board.handle(&mut st, key(Key::Right));
    let BoardEvent::Move(m) = board.handle(&mut st, key(Key::Enter)) else {
        panic!()
    };
    assert_eq!(m.to.lane.as_deref(), Some("harbor"));
}

#[test]
fn a_press_opens_a_card_and_the_board_scrolls_to_the_focus() {
    let look = look();
    let cols = columns();
    let board = Board::new(&look, &cols, date(2026, 11, 5));
    let area = Rect::new(0, 0, 80, 30);
    let mut st = BoardState::focused(BoardFocus::Card("a".into()));
    let l = board.layout(area, &mut st);
    let (_, r) = l.cards[0].clone();
    let press = Pointer::new(PointerKind::Press, Position::new(r.x + 2, r.y + 1));
    assert_eq!(
        board.pointer(&mut st, area, press),
        BoardEvent::Moved,
        "a press holds it"
    );
    let release = Pointer::new(PointerKind::Release, press.at);
    assert_eq!(
        board.pointer(&mut st, area, release),
        BoardEvent::Select("a".into()),
        "let go on it, it opens"
    );
    assert_eq!(board.fit(80), 2, "two whole columns at 80");
    st.focus = Some(BoardFocus::Card("d".into()));
    let _ = board.layout(area, &mut st);
    assert_eq!(st.first, 0, "In progress is in view");
    let cols2: Vec<BoardColumn> = cols
        .iter()
        .cloned()
        .chain([BoardColumn::new("x", "Extra").cards([BoardItem::new("z", "Far")])])
        .collect();
    let wide = Board::new(&look, &cols2, date(2026, 11, 5));
    let mut st = BoardState::focused(BoardFocus::Card("z".into()));
    let l = wide.layout(area, &mut st);
    assert_eq!(st.first, 3, "scrolled across to it");
    assert!(l.cards.iter().any(|(id, _)| id == "z"));
}

fn ptr(kind: PointerKind, x: u16, y: u16) -> Pointer {
    Pointer::new(kind, Position::new(x, y))
}

#[test]
fn a_columns_foot_is_a_stop_and_a_press() {
    let look = look();
    let cols: Vec<BoardColumn> = columns()
        .into_iter()
        .map(|c| if c.id == "backlog" { c.foot("Add item") } else { c })
        .collect();
    let board = Board::new(&look, &cols, date(2026, 11, 5));
    let stops = board.stops();
    let k = stops
        .iter()
        .position(|s| *s == BoardFocus::Foot("backlog".into()))
        .unwrap();
    assert_eq!(stops[k - 1], BoardFocus::Menu("b".into()), "after the column's cards");
    let area = Rect::new(0, 0, 80, 20);
    let mut st = BoardState::focused(BoardFocus::Foot("backlog".into()));
    assert_eq!(board.tip(&st).as_deref(), Some("Add item"));
    assert_eq!(
        board.handle(&mut st, key(Key::Enter)),
        BoardEvent::Foot("backlog".into())
    );
    let mut buf = Buffer::empty(area);
    board.render(area, &mut buf, &mut st);
    let (fx, fy) = find(&buf, "Add item").unwrap();
    assert_eq!(fy, 19, "on the column's last row");
    let l = board.layout(area, &mut st);
    assert_eq!(l.feet.len(), 1);
    let mut st = BoardState::default();
    assert_eq!(
        board.pointer(&mut st, area, ptr(PointerKind::Press, fx, fy)),
        BoardEvent::Foot("backlog".into())
    );
    assert!(
        l.cards.iter().all(|(_, r)| r.bottom() <= 19),
        "the cards scroll above it"
    );
}

#[test]
fn a_card_dragged_by_the_pointer_lands_where_it_is_let_go() {
    let look = look();
    let cols = columns();
    let board = Board::new(&look, &cols, date(2026, 11, 5));
    let area = Rect::new(0, 0, 80, 30);
    let mut st = BoardState::default();
    let l = board.layout(area, &mut st);
    let rect = |id: &str| l.cards.iter().find(|(c, _)| c == id).unwrap().1;
    let (a, d) = (rect("a"), rect("d"));
    assert_eq!(
        board.pointer(&mut st, area, ptr(PointerKind::Press, a.x + 2, a.y + 1)),
        BoardEvent::Moved
    );
    assert_eq!(
        board.pointer(&mut st, area, ptr(PointerKind::Drag, a.x + 2, a.y + 1)),
        BoardEvent::Ignored,
        "on its cell it is still a click"
    );
    assert_eq!(
        board.pointer(&mut st, area, ptr(PointerKind::Drag, a.x + 3, a.y + 1)),
        BoardEvent::PickedUp
    );
    assert!(st.dragging() && st.carrying());
    // Into In progress, past its middle card's middle: after d.
    assert_eq!(
        board.pointer(&mut st, area, ptr(PointerKind::Drag, d.x + 4, d.bottom() - 1)),
        BoardEvent::Carried
    );
    assert_eq!(board.tip(&st).as_deref(), Some("Move HRB-151: In progress"));
    let mut buf = Buffer::empty(area);
    board.render(area, &mut buf, &mut st);
    assert!(board.layout(area, &mut st).drop_line.is_some());
    let BoardEvent::Move(m) = board.pointer(&mut st, area, ptr(PointerKind::Release, d.x + 4, d.bottom() - 1)) else {
        panic!()
    };
    assert_eq!((m.card.as_str(), m.to.column.as_str(), m.index), ("a", "progress", 2));
    assert!(!st.carrying() && !st.dragging());

    // Let go where it started, it is put back.
    let mut st = BoardState::default();
    board.pointer(&mut st, area, ptr(PointerKind::Press, a.x + 2, a.y + 1));
    board.pointer(&mut st, area, ptr(PointerKind::Drag, a.x + 2, a.y + 2));
    assert_eq!(
        board.pointer(&mut st, area, ptr(PointerKind::Drag, a.x + 2, a.y)),
        BoardEvent::Ignored,
        "still before b, its place"
    );
    assert_eq!(
        board.pointer(&mut st, area, ptr(PointerKind::Release, a.x + 2, a.y)),
        BoardEvent::Cancelled
    );

    // Escape while held puts it back, and the drag that follows does nothing.
    let mut st = BoardState::default();
    board.pointer(&mut st, area, ptr(PointerKind::Press, a.x + 2, a.y + 1));
    board.pointer(&mut st, area, ptr(PointerKind::Drag, d.x + 2, d.y + 1));
    assert_eq!(board.handle(&mut st, key(Key::Escape)), BoardEvent::Cancelled);
    assert_eq!(
        board.pointer(&mut st, area, ptr(PointerKind::Drag, d.x + 2, d.y + 2)),
        BoardEvent::Ignored
    );
    assert_eq!(
        board.pointer(&mut st, area, ptr(PointerKind::Release, d.x + 2, d.y + 2)),
        BoardEvent::Ignored
    );

    // The right button on a card with a menu opens it.
    let b = rect("b");
    assert_eq!(
        board.pointer(&mut st, area, ptr(PointerKind::RightPress, b.x + 2, b.y + 1)),
        BoardEvent::Menu("b".into())
    );
}

#[test]
fn the_pointer_steps_past_the_edge_and_carries_a_column() {
    let look = look();
    let cols = columns();
    let board = Board::new(&look, &cols, date(2026, 11, 5)).column_moves(true);
    let area = Rect::new(0, 0, 80, 30);
    let mut st = BoardState::default();
    let l = board.layout(area, &mut st);
    let a = l.cards[0].1;
    board.pointer(&mut st, area, ptr(PointerKind::Press, a.x + 2, a.y + 1));
    board.pointer(&mut st, area, ptr(PointerKind::Drag, a.x + 2, a.y + 2));
    // At the end edge: the next column out of view is the locked one, which does not take it.
    assert_eq!(
        board.pointer(&mut st, area, ptr(PointerKind::Drag, 79, a.y + 2)),
        BoardEvent::Ignored
    );
    board.handle(&mut st, key(Key::Escape));

    // A column's grip dragged onto the next column's place.
    let grip = l.grips.iter().find(|(id, _)| id == "backlog").unwrap().1;
    let second = l.heads.iter().find(|(c, _)| *c == 1).unwrap().1;
    assert_eq!(
        board.pointer(&mut st, area, ptr(PointerKind::Press, grip.x + 1, grip.y)),
        BoardEvent::Moved
    );
    assert_eq!(st.focus, Some(BoardFocus::ColumnGrip("backlog".into())));
    assert_eq!(
        board.pointer(&mut st, area, ptr(PointerKind::Drag, second.x + 4, second.y)),
        BoardEvent::PickedUp
    );
    assert_eq!(
        board.pointer(&mut st, area, ptr(PointerKind::Release, second.x + 4, second.y)),
        BoardEvent::ColumnMove { from: 0, to: 1 }
    );
}

#[test]
fn a_card_is_carried_into_another_lane() {
    let look = look();
    let cols = vec![
        BoardColumn::new("a", "A").cards([
            BoardItem::new("h1", "Harbor work").lane("harbor"),
            BoardItem::new("j1", "Juniper work").lane("juniper"),
        ]),
        BoardColumn::new("b", "B"),
    ];
    let lanes = [BoardLane::new("harbor", "harbor"), BoardLane::new("juniper", "juniper")];
    let board = Board::new(&look, &cols, date(2026, 11, 5)).lanes(&lanes);
    // By the keyboard: Down past the zone's last place goes to the lane below, at its start.
    let mut st = BoardState::focused(BoardFocus::Card("h1".into()));
    board.handle(&mut st, key(Key::Char(' ')));
    assert_eq!(board.handle(&mut st, key(Key::Down)), BoardEvent::Carried);
    assert_eq!(board.tip(&st).as_deref(), Some("Move Harbor work: A"));
    let mut down = st.clone();
    let BoardEvent::Move(m) = board.handle(&mut st, key(Key::Enter)) else {
        panic!()
    };
    assert_eq!((m.to.lane.as_deref(), m.index), (Some("juniper"), 0));
    assert_eq!(board.handle(&mut down, key(Key::Down)), BoardEvent::Carried, "past j1");
    assert_eq!(
        board.handle(&mut down, key(Key::Down)),
        BoardEvent::Ignored,
        "no lane below"
    );
    // Up from the lane's first place goes to the lane above, at its end.
    let mut st = BoardState::focused(BoardFocus::Card("j1".into()));
    board.handle(&mut st, key(Key::Char(' ')));
    board.handle(&mut st, key(Key::Up));
    let BoardEvent::Move(m) = board.handle(&mut st, key(Key::Enter)) else {
        panic!()
    };
    assert_eq!((m.to.lane.as_deref(), m.index), (Some("harbor"), 1));

    // By the pointer: dragged down over the juniper lane's cells.
    let area = Rect::new(0, 0, 80, 30);
    let mut st = BoardState::default();
    let l = board.layout(area, &mut st);
    let h = l.cards.iter().find(|(c, _)| c == "h1").unwrap().1;
    let j = l.cards.iter().find(|(c, _)| c == "j1").unwrap().1;
    board.pointer(&mut st, area, ptr(PointerKind::Press, h.x + 2, h.y + 1));
    board.pointer(&mut st, area, ptr(PointerKind::Drag, h.x + 2, h.y + 2));
    board.pointer(&mut st, area, ptr(PointerKind::Drag, j.x + 2, j.bottom() - 1));
    let BoardEvent::Move(m) = board.pointer(&mut st, area, ptr(PointerKind::Release, j.x + 2, j.bottom() - 1)) else {
        panic!()
    };
    assert_eq!((m.to.lane.as_deref(), m.index), (Some("juniper"), 1));
}

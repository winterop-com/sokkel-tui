//! The content parts: markdown view, JSON tree, letter, item card, task card, sortable grid and
//! board item panel.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use ratatui::widgets::{StatefulWidget, Widget};
use sokkel_tui::markdown_tree::EmbedKind;
use sokkel_tui::{
    ActivityEvent, Block, BoardItemEvent, BoardItemPanel, CalloutKind, CardEvent, CardFocus, CardStatus, Charset,
    ChecklistStep, Depth, Inline, ItemCard, JsonTree, JsonTreeEvent, JsonTreeState, JsonTreeWords, Key, KeyPress,
    Letter, Look, MarkdownEvent, MarkdownState, MarkdownTree, MarkdownView, MentionPerson, Pointer, PointerKind,
    Scheme, Slot, SortEvent, SortState, SortableGrid, SortableWords, Status, TaskAction, TaskCard, TaskEvent,
    TaskState, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Light).unwrap()
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf)
        .lines()
        .nth(y as usize)
        .unwrap_or("")
        .trim_end()
        .to_string()
}

fn find(buf: &Buffer, words: &str) -> Option<(u16, u16)> {
    let text = snapshot::text(buf);
    for (y, line) in text.lines().enumerate() {
        if let Some(b) = line.find(words) {
            let x = line[..b].chars().count();
            return Some((x as u16, y as u16));
        }
    }
    None
}

fn press(at: (u16, u16)) -> Pointer {
    Pointer::new(PointerKind::Press, Position::new(at.0, at.1))
}

// JSON tree

fn value() -> serde_json::Value {
    serde_json::json!({
        "job": "nightly-export",
        "run": 4182,
        "ok": true,
        "error": null,
        "targets": ["juniper", "larkspur", "harbor"],
        "owner": {"name": "ada", "teams": ["harbor", "ops"]}
    })
}

fn draw_tree(tree: &JsonTree, st: &mut JsonTreeState, w: u16, h: u16) -> Buffer {
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    tree.render(Rect::new(0, 0, w, h), &mut buf, st);
    buf
}

#[test]
fn json_tree_opens_two_levels_and_inks_by_type() {
    let look = look();
    let v = value();
    let tree = JsonTree::new(&look, &v);
    let mut st = JsonTreeState::new();
    let buf = draw_tree(&tree, &mut st, 50, 20);
    assert_eq!(row(&buf, 0), format!(" {} {{", look.glyphs().chevron_down).trim_end());
    assert!(row(&buf, 1).starts_with(" │   job: \"nightly-export\""));
    // Below the depth a node is folded with its bare count for a list.
    let (x, y) = find(&buf, "teams: [ 2 ]").expect("teams folded");
    assert!(row(&buf, y).contains(look.glyphs().chevron));
    let (rx, ry) = find(&buf, "4182").unwrap();
    assert_eq!(
        buf[(rx, ry)].fg,
        look.terminal(look.paint("json-tree.base.rest.number", "ink").unwrap())
    );
    let (sx, sy) = find(&buf, "\"ada\"").unwrap();
    assert_eq!(
        buf[(sx, sy)].fg,
        look.terminal(look.paint("json-tree.base.rest.string", "ink").unwrap())
    );
    assert_eq!(
        buf[(1, 1)].fg,
        look.terminal(look.paint("json-tree.base.rest.guide", "rule").unwrap())
    );
    let _ = x;
    // The closing bracket stands two columns in, under the key.
    assert_eq!(row(&buf, tree.height(&st, 50) - 1), "   }");
}

#[test]
fn json_tree_folds_by_keys_and_draws_more_by_step() {
    let look = look();
    let v = value();
    let tree = JsonTree::new(&look, &v).limit(2);
    let mut st = JsonTreeState::new();
    st.area = Rect::new(0, 0, 50, 20);
    // The stops: the top, its step (limit 2), in the order drawn.
    assert_eq!(tree.handle(&mut st, key(Key::Tab)), JsonTreeEvent::Moved);
    assert_eq!(tree.tip(&st).as_deref(), Some("6 keys"));
    assert_eq!(tree.handle(&mut st, key(Key::Tab)), JsonTreeEvent::Moved);
    assert_eq!(tree.tip(&st).as_deref(), Some("Show 2 more"));
    assert_eq!(
        tree.handle(&mut st, key(Key::Enter)),
        JsonTreeEvent::More(String::new(), 4)
    );
    let buf = draw_tree(&tree, &mut st, 50, 20);
    assert!(find(&buf, "error: null").is_some());
    // Folding the top: its count in keys, then the closing bracket.
    st.focus = Some(0);
    assert_eq!(
        tree.handle(&mut st, key(Key::Char(' '))),
        JsonTreeEvent::Toggled(String::new(), false)
    );
    let buf = draw_tree(&tree, &mut st, 50, 20);
    assert!(row(&buf, 0).contains(&format!("{} {{ 6 keys }}", look.glyphs().chevron)));
    // Tab passes on at the end.
    assert_eq!(tree.handle(&mut st, key(Key::Tab)), JsonTreeEvent::Ignored);
}

#[test]
fn json_tree_words_group_thousands_and_rings_focus() {
    let w = JsonTreeWords::default();
    assert_eq!(w.keys(0), "0 keys");
    assert_eq!(w.keys(1), "1 key");
    assert_eq!(w.items(1200), "1,200 items");
    assert_eq!(w.more(1200), "Show 1,200 more");
    let look = look();
    let v = value();
    let tree = JsonTree::new(&look, &v);
    let mut st = JsonTreeState::new().focused(true);
    let buf = draw_tree(&tree, &mut st, 50, 20);
    assert_eq!(buf[(0, 0)].symbol(), look.glyphs().ring_start);
    assert_eq!(buf[(0, 0)].fg, look.terminal(look.color("ring")));
    // A press on a node folds it.
    let (x, y) = find(&buf, "owner").unwrap();
    assert!(matches!(tree.pointer(&mut st, press((x, y))), JsonTreeEvent::Toggled(p, false) if p == "/owner"));
}

#[test]
fn json_tree_wraps_a_long_string_at_any_character() {
    let look = look();
    let v = serde_json::json!({"host": "harbor.example.org/a/very/long/path"});
    let tree = JsonTree::new(&look, &v);
    let mut st = JsonTreeState::new();
    let buf = draw_tree(&tree, &mut st, 24, 6);
    assert_eq!(tree.height(&st, 24), 5);
    let first = row(&buf, 1);
    let second = row(&buf, 2);
    assert!(first.contains("host: \"harbor"));
    // The rest stands at the value's start column.
    assert_eq!(second.find(|c: char| c != ' ' && c != '│'), first.find('"'));
}

// Letter

#[test]
fn letter_folded_shows_snippet_and_attachment() {
    let look = look();
    let l = Letter::new(&look, "ada lovelace", "Mon 09:12")
        .snippet("The export missed larkspur")
        .attached(true)
        .focused(true);
    assert_eq!(l.initials(), "AL");
    let h = l.height(60);
    assert_eq!(h, 1 + 2 + 1 + 1);
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, h));
    (&l).render(Rect::new(0, 0, 60, h), &mut buf);
    assert!(row(&buf, 1).contains("AL"));
    assert!(
        row(&buf, 1)
            .trim_end()
            .ends_with(&format!("{} Mon 09:12{}", look.glyphs().plus, look.glyphs().ring_end))
    );
    assert!(row(&buf, 2).contains("The export missed larkspur"));
    assert_eq!(buf[(0, h - 1)].symbol(), look.glyphs().rule);
    assert_eq!(l.tip().as_deref(), Some("Has attachments"));
    assert_eq!(l.handle(key(Key::Enter)), Some(true));
    assert_eq!(l.pointer(Rect::new(0, 0, 60, h), press((10, 1))), Some(true));
}

#[test]
fn letter_open_shows_address_recipients_and_body() {
    let look = look();
    let l = Letter::new(&look, "grace", "Mon 11:05")
        .address("grace@example.org")
        .to(["me", "linus", "margaret"])
        .foldable(false)
        .body(["It ran clean."]);
    assert!(l.is_open());
    assert_eq!(l.to_words(), "to me, linus, margaret");
    assert_eq!(l.handle(key(Key::Enter)), None);
    let w = 100;
    let h = l.height(w);
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    (&l).render(Rect::new(0, 0, w, h), &mut buf);
    assert!(row(&buf, 1).contains("grace grace@example.org"));
    assert!(row(&buf, 2).contains("to me, linus, margaret"));
    // From md the padding is three columns, the body under the name.
    let (nx, _) = find(&buf, "grace").unwrap();
    let (bx, by) = find(&buf, "It ran clean.").unwrap();
    assert_eq!(by, 4);
    assert_eq!(bx, nx);
    assert_eq!(nx, 3 + 5);
    // Below 76 columns no address.
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, h));
    (&l).render(Rect::new(0, 0, 60, h), &mut buf);
    assert!(find(&buf, "grace@").is_none());
}

// Item card

#[test]
fn item_card_draws_its_pieces_in_their_paints() {
    let look = look();
    let c = ItemCard::new(&look, "harbor")
        .code("proj/harbor")
        .status([
            CardStatus::State(Status::of("running")),
            CardStatus::Words("3 jobs".into()),
        ])
        .description("The warehouse exports.")
        .facts([("Owner", "ada"), ("Runs", "1,200")])
        .menu(true)
        .control(true);
    let w = 40;
    let h = c.height(w);
    assert_eq!(h, 2 + 2 + 2 + 1 + 1 + 3);
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    (&c).render(Rect::new(0, 0, w, h), &mut buf);
    let edge = look.terminal(look.paint("item-card.base.rest.card", "edge").unwrap());
    assert_eq!(buf[(0, 0)].fg, edge);
    assert_eq!(buf[(3, 2)].symbol(), "h");
    assert_eq!(
        buf[(3, 2)].bg,
        look.terminal(look.paint("item-card.base.rest.card", "ground").unwrap())
    );
    assert!(buf[(3, 2)].modifier.contains(Modifier::BOLD));
    assert!(row(&buf, 3).contains("proj/harbor"));
    assert!(row(&buf, 4).contains("running 3 jobs"));
    // The facts behind a rule teed into the edge.
    let b = look.box_glyphs("radius-surface");
    assert_eq!(buf[(0, 7)].symbol(), b.tee_start);
    assert!(row(&buf, 8).contains("Owner") && row(&buf, 8).contains("Runs"));
    assert!(row(&buf, 9).contains("1,200"));
    assert!(row(&buf, 2).contains(look.glyphs().more));
}

#[test]
fn item_card_keys_and_states() {
    let look = look();
    let c = ItemCard::new(&look, "juniper").menu(true).control(true);
    assert_eq!(c.handle(key(Key::Tab)), CardEvent::Moved(CardFocus::Card));
    let on_card = c.clone().focus(CardFocus::Card, true);
    assert_eq!(on_card.handle(key(Key::Enter)), CardEvent::Select);
    assert_eq!(on_card.handle(key(Key::Tab)), CardEvent::Moved(CardFocus::Menu));
    let on_menu = c.clone().focus(CardFocus::Menu, true);
    assert_eq!(on_menu.handle(key(Key::Down)), CardEvent::OpenMenu);
    assert_eq!(on_menu.handle(key(Key::Tab)), CardEvent::Ignored);
    assert_eq!(on_menu.tip().as_deref(), Some("More actions"));
    // Focus draws the edge in ring; selected in primary with the check.
    let w = 30;
    let h = on_card.height(w);
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    (&on_card).render(Rect::new(0, 0, w, h), &mut buf);
    assert_eq!(buf[(0, 0)].fg, look.terminal(look.color("ring")));
    let sel = ItemCard::coded(&look, "larkspur-eu").selected(true);
    let mut buf = Buffer::empty(Rect::new(0, 0, w, sel.height(w)));
    (&sel).render(Rect::new(0, 0, w, sel.height(w)), &mut buf);
    assert_eq!(
        buf[(0, 0)].fg,
        look.terminal(look.paint("item-card.base.selected.card", "edge").unwrap())
    );
    assert!(row(&buf, 2).contains(look.glyphs().check));
    // A press on the menu opens it, elsewhere selects.
    let area = Rect::new(0, 0, w, h);
    let m = c.layout(area).menu.unwrap();
    assert_eq!(c.pointer(area, press((m.x + 1, m.y))), CardEvent::OpenMenu);
    assert_eq!(c.pointer(area, press((3, 2))), CardEvent::Select);
}

// Task card

#[test]
fn task_card_head_line_and_clock() {
    assert_eq!(TaskCard::clock(247_000), "4:07");
    assert_eq!(TaskCard::clock(3_847_000), "1:04:07");
    let look = look();
    let c = TaskCard::new(&look, "Investigate")
        .code("T-118")
        .state(TaskState::Failed)
        .elapsed(247_000)
        .from("@", "ada")
        .to("#", "harbor")
        .facts([("Host", "harbor.example.org")]);
    let w = 60;
    let h = c.height(w);
    assert_eq!(h, 2 + 2 + 3);
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    (&c).render(Rect::new(0, 0, w, h), &mut buf);
    let head = row(&buf, 2);
    // The state is a status chip: a pad column, its dot, the word, a pad column, on the critical
    // chip's ground as it stands on the card.
    assert!(head.contains("Investigate T-118  ● failed"));
    assert!(head.trim_end().ends_with("4:07 │"));
    let (fx, fy) = find(&buf, "failed").unwrap();
    let chip = look.paint_on("chip.critical.rest.container", "ground", "card").unwrap();
    assert_eq!(
        buf[(fx, fy)].fg,
        look.terminal(look.paint("chip.critical.rest.container", "ink").unwrap())
    );
    for x in fx - 3..fx + 7 {
        assert_eq!(buf[(x, fy)].bg, look.terminal(chip), "column {x}");
    }
    assert_eq!(buf[(fx - 2, fy)].fg, look.terminal(look.color("critical")));
    assert_ne!(buf[(fx - 4, fy)].bg, look.terminal(chip));
    assert!(row(&buf, 3).contains(&format!("@ ada {} # harbor", look.glyphs().chevron)));
    assert_eq!(c.line_words().as_deref(), Some("ada to harbor"));
    assert!(row(&buf, 4).contains("Host harbor.example.org"));
}

#[test]
fn task_card_state_chip_by_state() {
    let look = look();
    let cases = [
        (TaskState::Pending, "status-pending", "status-pending", "pending"),
        (TaskState::Executing, "status-running", "status-running", "executing"),
        (TaskState::Paused, "warning", "warning", "paused"),
        (TaskState::Done, "good", "good", "done"),
        (TaskState::Failed, "critical", "critical", "failed"),
    ];
    for (state, variant, dot, word) in cases {
        let c = TaskCard::new(&look, "Follow").state(state).elapsed(64_000);
        let w = 50;
        let mut buf = Buffer::empty(Rect::new(0, 0, w, c.height(w)));
        (&c).render(Rect::new(0, 0, w, c.height(w)), &mut buf);
        let (fx, fy) = find(&buf, word).unwrap();
        let key = format!("chip.{variant}.rest.container");
        let ground = look.paint_on(&key, "ground", "card").unwrap();
        assert_eq!(buf[(fx, fy)].bg, look.terminal(ground), "{word}");
        assert_eq!(
            buf[(fx, fy)].fg,
            look.terminal(look.paint(&key, "ink").unwrap()),
            "{word}"
        );
        // The dot, still: the same glyph every frame, in the state's color.
        assert_eq!(buf[(fx - 2, fy)].symbol(), look.glyphs().status_dot, "{word}");
        assert_eq!(buf[(fx - 2, fy)].fg, look.terminal(look.color(dot)), "{word}");
        assert_eq!(c.state_chip().unwrap().width(), word.chars().count() as u16 + 4);
    }
    // Room short: the chip is cut, never the clock.
    let c = TaskCard::new(&look, "Investigate the harbor export")
        .code("T-118")
        .state(TaskState::Executing)
        .elapsed(247_000);
    let mut buf = Buffer::empty(Rect::new(0, 0, 30, c.height(30)));
    (&c).render(Rect::new(0, 0, 30, c.height(30)), &mut buf);
    assert!(row(&buf, 2).trim_end().ends_with("4:07 │"));
}

#[test]
fn task_card_actions_run_or_ask_first() {
    let look = look();
    let c = TaskCard::new(&look, "Investigate").actions([
        TaskAction::new("Pause"),
        TaskAction::new("Cancel")
            .destructive()
            .confirm("Cancel it?", Some("Its notes are kept.")),
    ]);
    assert_eq!(c.handle(key(Key::Tab)), TaskEvent::Moved(0));
    let c0 = c.clone().focus(Some(0));
    assert_eq!(c0.handle(key(Key::Enter)), TaskEvent::Run(0));
    assert_eq!(c0.handle(key(Key::Tab)), TaskEvent::Moved(1));
    let c1 = c.clone().focus(Some(1));
    assert_eq!(c1.handle(key(Key::Char(' '))), TaskEvent::Confirm(1));
    assert_eq!(c1.handle(key(Key::Tab)), TaskEvent::Ignored);
    assert!(c.confirm_dialog(1).is_some());
    assert!(c.confirm_dialog(0).is_none());
    let area = Rect::new(0, 0, 40, c.height(40));
    let (k, r) = c.action_areas(area)[1];
    assert_eq!(c.pointer(area, press((r.x + 1, r.y))), TaskEvent::Confirm(k));
    // Selected draws its edge in primary.
    let s = TaskCard::new(&look, "Report").selected(true);
    let mut buf = Buffer::empty(Rect::new(0, 0, 30, s.height(30)));
    (&s).render(Rect::new(0, 0, 30, s.height(30)), &mut buf);
    assert_eq!(buf[(0, 0)].fg, look.terminal(look.color("primary")));
}

// Sortable grid

#[test]
fn sortable_grid_lays_out_and_moves_by_keys() {
    let look = look();
    let labels = ["harbor", "juniper", "larkspur"];
    let grid = SortableGrid::new(&look, labels, 3);
    assert_eq!(grid.columns(80), 3);
    assert_eq!(grid.columns(40), 1);
    let area = Rect::new(0, 0, 80, grid.height(80));
    let mut st = SortState::new();
    let cells = grid.cells(area, &st);
    assert_eq!(cells[0].area, Rect::new(1, 0, 25, 3));
    assert_eq!(cells[1].area.x, 27);
    assert_eq!(grid.handle(&mut st, key(Key::Tab)), SortEvent::Focused(0));
    assert_eq!(grid.tip(&st).as_deref(), Some("Move harbor"));
    assert_eq!(
        grid.handle(&mut st, key(Key::Right)),
        SortEvent::Move { from: 0, to: 1 }
    );
    assert_eq!(st.focus, Some(1));
    assert_eq!(grid.tip(&st).as_deref(), Some("harbor moved to 2 of 3"));
    // Picked up, moved on, Escape puts it back where it was picked up.
    assert_eq!(grid.handle(&mut st, key(Key::Enter)), SortEvent::Picked(1));
    assert_eq!(grid.handle(&mut st, key(Key::Down)), SortEvent::Move { from: 1, to: 2 });
    assert_eq!(
        grid.handle(&mut st, key(Key::Escape)),
        SortEvent::Move { from: 2, to: 1 }
    );
    assert_eq!(st.lifted, None);
    assert_eq!(grid.handle(&mut st, key(Key::Left)), SortEvent::Move { from: 1, to: 0 });
    assert_eq!(grid.handle(&mut st, key(Key::Up)), SortEvent::Ignored);
    // The ring beside the focused cell.
    let mut buf = Buffer::empty(area);
    (&grid).render(area, &mut buf, &mut st);
    assert_eq!(buf[(0, 0)].symbol(), look.glyphs().ring_start);
    assert_eq!(buf[(26, 2)].symbol(), look.glyphs().ring_end);
    let w = SortableWords::default();
    assert_eq!(w.moved("juniper", 2, 1200), "juniper moved to 2 of 1,200");
}

#[test]
fn sortable_grid_drags_with_the_pointer() {
    let look = look();
    let grid = SortableGrid::new(&look, ["harbor", "juniper", "larkspur"], 3).heights([3, 5, 2]);
    let area = Rect::new(0, 0, 80, grid.height(80));
    assert_eq!(area.height, 5);
    let mut st = SortState::new();
    let mut buf = Buffer::empty(area);
    (&grid).render(area, &mut buf, &mut st);
    assert_eq!(grid.pointer(&mut st, press((2, 1))), SortEvent::Picked(0));
    let drag = Pointer::new(PointerKind::Drag, Position::new(60, 1));
    assert_eq!(grid.pointer(&mut st, drag), SortEvent::Move { from: 0, to: 2 });
    let up = Pointer::new(PointerKind::Release, Position::new(60, 1));
    assert_eq!(grid.pointer(&mut st, up), SortEvent::Dropped(2));
    let off = SortableGrid::new(&look, ["harbor"], 1).disabled(true);
    let mut st = SortState::new().focused(true);
    assert_eq!(off.handle(&mut st, key(Key::Enter)), SortEvent::Ignored);
}

#[test]
fn sortable_grid_moves_by_its_grips_with_handle_grip() {
    use sokkel_tui::SortHandle;
    let look = look();
    let grid = SortableGrid::new(&look, ["harbor", "juniper", "larkspur"], 3).handle_by(SortHandle::Grip);
    let area = Rect::new(0, 0, 80, grid.height(80));
    let mut st = SortState::new();
    let mut buf = Buffer::empty(area);
    (&grid).render(area, &mut buf, &mut st);
    // The grip a column in from the end of each card's first row, in grip-vertical.
    let cells = grid.cells(area, &st);
    let g = cells[0].grip.expect("a grip");
    assert_eq!(g, Rect::new(cells[0].area.right() - 2, 0, 1, 1));
    assert_eq!(buf[(g.x, g.y)].symbol(), look.glyphs().grip);
    // A press on the card is the app's; one on the grip picks the card up.
    assert_eq!(grid.pointer(&mut st, press((2, 1))), SortEvent::Ignored);
    assert_eq!(grid.pointer(&mut st, press((g.x, g.y))), SortEvent::Picked(0));
    let up = Pointer::new(PointerKind::Release, Position::new(g.x, g.y));
    assert_eq!(grid.pointer(&mut st, up), SortEvent::Dropped(0));
    // Tab reaches each grip: its ring beside it, not the card's.
    let mut st = SortState::new();
    assert_eq!(grid.handle(&mut st, key(Key::Tab)), SortEvent::Focused(0));
    assert_eq!(
        grid.handle(&mut st, key(Key::Right)),
        SortEvent::Move { from: 0, to: 1 }
    );
    let mut buf = Buffer::empty(area);
    (&grid).render(area, &mut buf, &mut st);
    let g = grid.cells(area, &st)[1].grip.unwrap();
    assert_eq!(buf[(g.x - 1, g.y)].symbol(), look.glyphs().ring_start);
    assert_eq!(buf[(g.x + 1, g.y)].symbol(), look.glyphs().ring_end);
    assert_ne!(buf[(cells[1].area.x - 1, 0)].symbol(), look.glyphs().ring_start);
}

#[test]
fn sortable_grid_carries_a_card_out_to_a_target_of_its_kind() {
    let look = look();
    let grid = SortableGrid::new(&look, ["harbor", "juniper", "larkspur"], 3)
        .kind("project")
        .keys(["p-1", "p-2", "p-3"]);
    let area = Rect::new(0, 0, 80, grid.height(80));
    let mut st = SortState::new();
    let mut buf = Buffer::empty(area);
    (&grid).render(area, &mut buf, &mut st);
    let drag = |x, y| Pointer::new(PointerKind::Drag, Position::new(x, y));
    assert_eq!(grid.pointer(&mut st, press((2, 1))), SortEvent::Picked(0));
    assert_eq!(grid.pointer(&mut st, drag(30, 1)), SortEvent::Move { from: 0, to: 1 });
    // Out of the grid: back to its place first, then carried.
    assert_eq!(grid.pointer(&mut st, drag(30, 10)), SortEvent::Move { from: 1, to: 0 });
    assert_eq!(
        grid.pointer(&mut st, drag(31, 10)),
        SortEvent::Carry(0, Position::new(31, 10))
    );
    assert_eq!(grid.tip(&st).as_deref(), Some("harbor"));
    assert_eq!(
        grid.drag_data(0),
        Some(sokkel_tui::DragData::new("project", "harbor", "p-1"))
    );
    // Faint in its place while carried out.
    let mut buf = Buffer::empty(area);
    (&grid).render(area, &mut buf, &mut st);
    assert!(buf[(2, 1)].modifier.contains(ratatui::style::Modifier::DIM));
    let up = Pointer::new(PointerKind::Release, Position::new(31, 10));
    assert_eq!(grid.pointer(&mut st, up), SortEvent::Drop(0, Position::new(31, 10)));
    assert!(!st.out && st.lifted.is_none());
    // Without a kind the grid's own places alone take it: out of the grid nothing happens.
    let own = SortableGrid::new(&look, ["harbor", "juniper"], 3);
    let mut st = SortState::new();
    let mut buf = Buffer::empty(area);
    (&own).render(area, &mut buf, &mut st);
    own.pointer(&mut st, press((2, 1)));
    assert_eq!(own.pointer(&mut st, drag(30, 10)), SortEvent::Ignored);
    assert_eq!(own.drag_data(0), None);
}

// Board item panel

fn panel(look: &Look) -> BoardItemPanel<'_> {
    BoardItemPanel::new(look, "Move the nightly export to UTC")
        .code("HRB-142")
        .state("In progress", None)
        .labels(["harbor"])
        .description("The export runs at 02:00.")
        .fields([("Project", Some("harbor")), ("Due", None)])
        .checklist([
            ChecklistStep::new("Change the cron", true),
            ChecklistStep::new("Watch the first run", false),
        ])
        .activity([ActivityEvent::new("Created by grace", "Mon 09:00")])
}

#[test]
fn board_item_panel_draws_its_sections() {
    let look = look();
    let p = panel(&look).editable(true);
    let w = 50;
    let h = p.height(w);
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    (&p).render(Rect::new(0, 0, w, h), &mut buf);
    assert_eq!(row(&buf, 1).trim(), "HRB-142");
    assert!(buf[(2, 2)].modifier.contains(Modifier::BOLD));
    let (cx, cy) = find(&buf, "In progress").unwrap();
    assert_eq!(
        buf[(cx, cy)].bg,
        look.terminal(look.paint("board-item-panel.base.rest.stateChip", "ground").unwrap())
    );
    for heading in ["DESCRIPTION", "FIELDS", "CHECKLIST 1/2", "ACTIVITY"] {
        let (x, y) = find(&buf, heading).unwrap_or_else(|| panic!("{heading}"));
        assert_eq!(
            buf[(x, y)].fg,
            look.terminal(look.paint("board-item-panel.base.rest.heading", "ink").unwrap())
        );
    }
    let (_, dy) = find(&buf, "Due").unwrap();
    assert!(row(&buf, dy).contains(look.glyphs().missing));
    // The bar half filled.
    let (_, by) = find(&buf, "CHECKLIST").unwrap();
    let bar = by + 1;
    assert_eq!(
        buf[(2, bar)].fg,
        look.terminal(look.paint("board-item-panel.base.rest.fill", "ground").unwrap())
    );
    assert_eq!(
        buf[(47, bar)].fg,
        look.terminal(look.paint("board-item-panel.base.rest.progress", "ground").unwrap())
    );
    // A done step struck through and quiet.
    let (sx, sy) = find(&buf, "Change the cron").unwrap();
    assert!(buf[(sx, sy)].modifier.contains(Modifier::CROSSED_OUT));
    assert_eq!(buf[(sx - 2, sy)].symbol(), look.glyphs().checkbox_on);
    // No rule under the last section.
    assert_ne!(buf[(0, h - 1)].symbol(), look.glyphs().rule);
}

#[test]
fn board_item_panel_ticks_steps() {
    let look = look();
    let p = panel(&look).editable(true);
    assert_eq!(p.handle(key(Key::Tab)), BoardItemEvent::Moved(0));
    let f = panel(&look).editable(true).focus(Some(1));
    assert_eq!(f.handle(key(Key::Char(' '))), BoardItemEvent::Step(1, true));
    assert_eq!(f.handle(key(Key::Tab)), BoardItemEvent::Ignored);
    assert_eq!(f.tip().as_deref(), Some("Checklist done 50%"));
    let area = Rect::new(0, 0, 50, p.height(50));
    let (k, r) = p.step_areas(area)[0];
    assert_eq!(
        p.pointer(area, press((r.right() - 2, r.y))),
        BoardItemEvent::Step(k, false)
    );
    // Read only: nothing.
    let ro = panel(&look).focus(Some(0));
    assert_eq!(ro.handle(key(Key::Enter)), BoardItemEvent::Ignored);
    assert_eq!(ro.pointer(area, press((r.x + 3, r.y))), BoardItemEvent::Ignored);
    assert_eq!(
        sokkel_tui::BoardItemWords::default().checklist(1200, 1200),
        "Checklist 1,200/1,200"
    );
}

// Markdown

#[test]
fn markdown_reads_the_vault_into_its_tree() {
    let text = "---\ntitle: Exports\ntags: [ops]\n---\n# Exports %%hidden%%\n\n\
        > [!tip]- Retries are cheap\n> Run it again.\n\n\
        > [!todo]\n> later\n\n\
        See [[Runbook#Retries|the runbook]], #oncall and ==larkspur==.\n\n\
        ![[Exports]]\n\n![[chart.png|300x200]]\n\n<!-- part:runs -->\n\n<!-- a comment -->\n\n- [x] done\n- [ ] not\n";
    let tree = MarkdownTree::parse(text);
    assert_eq!(tree.frontmatter(), Some("title: Exports\ntags: [ops]"));
    assert!(
        matches!(&tree.blocks[1], Block::Heading { level: 1, .. }),
        "{:?}",
        tree.blocks[1]
    );
    match &tree.blocks[2] {
        Block::Callout {
            kind,
            fold,
            title,
            blocks,
            ..
        } => {
            assert_eq!(*kind, CalloutKind::Tip);
            assert_eq!(*fold, Some(false));
            assert_eq!(title.as_deref(), Some(&[Inline::Text("Retries are cheap".into())][..]));
            assert_eq!(blocks.len(), 1);
        }
        other => panic!("{other:?}"),
    }
    match &tree.blocks[3] {
        Block::Callout { kind, title, .. } => {
            assert_eq!(*kind, CalloutKind::Note);
            assert_eq!(title.as_deref(), Some(&[Inline::Text("Todo".into())][..]));
        }
        other => panic!("{other:?}"),
    }
    let Block::Paragraph(p) = &tree.blocks[4] else { panic!() };
    assert!(p.contains(&Inline::WikiLink {
        target: "Runbook".into(),
        heading: Some("Retries".into()),
        label: Some("the runbook".into())
    }));
    assert!(p.contains(&Inline::Tag("oncall".into())));
    assert!(p.contains(&Inline::Highlight(vec![Inline::Text("larkspur".into())])));
    assert_eq!(
        tree.blocks[5],
        Block::Embed {
            target: "Exports".into(),
            heading: None
        }
    );
    let Block::Paragraph(img) = &tree.blocks[6] else {
        panic!()
    };
    assert!(matches!(
        &img[0],
        Inline::Embed {
            kind: EmbedKind::Image {
                width: Some(300),
                height: Some(200),
                ..
            },
            ..
        }
    ));
    assert_eq!(tree.blocks[7], Block::Part("runs".into()));
    assert!(
        matches!(&tree.blocks[8], Block::List { items, .. } if items[0].task == Some(true) && items[1].task == Some(false))
    );
    assert_eq!(tree.headings()[0].2, "exports");
}

#[test]
fn markdown_reads_the_contracts_mdast() {
    let root = serde_json::json!({
        "type": "root",
        "children": [
            {"type": "heading", "depth": 2, "children": [{"type": "text", "value": "Runs"}]},
            {"type": "callout", "kind": "warning", "marker": "attention", "children": [
                {"type": "calloutTitle", "children": [{"type": "text", "value": "Slow"}]},
                {"type": "paragraph", "children": [
                    {"type": "text", "value": "See "},
                    {"type": "wikiLink", "target": "harbor", "children": [{"type": "text", "value": "harbor"}]},
                    {"type": "tag", "tag": "ops"}
                ]}
            ]}
        ]
    });
    let tree = MarkdownTree::from_mdast(&root);
    assert!(matches!(&tree.blocks[0], Block::Heading { level: 2, .. }));
    let Block::Callout { kind, blocks, .. } = &tree.blocks[1] else {
        panic!()
    };
    assert_eq!(*kind, CalloutKind::Warning);
    let Block::Paragraph(p) = &blocks[0] else { panic!() };
    assert_eq!(p[2], Inline::Tag("ops".into()));
    let look = look();
    let view = MarkdownView::new(&look, &tree);
    let mut st = MarkdownState::new();
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 10));
    (&view).render(Rect::new(0, 0, 40, 10), &mut buf, &mut st);
    assert!(find(&buf, "Slow").is_some());
}

fn draw_md(view: &MarkdownView, st: &mut MarkdownState, w: u16, h: u16) -> Buffer {
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    view.render(Rect::new(0, 0, w, h), &mut buf, st);
    buf
}

#[test]
fn markdown_draws_prose_in_its_paints() {
    let look = look();
    let tree = MarkdownTree::parse(
        "# Exports\n\nRuns **nightly** on `harbor` with [docs](https://example.org).\n\n> quoted\n\n---\n\n- one\n- two\n\n1. first\n2. second\n",
    );
    let view = MarkdownView::new(&look, &tree);
    let mut st = MarkdownState::new();
    let buf = draw_md(&view, &mut st, 60, 20);
    assert_eq!(row(&buf, 0), "Exports");
    assert!(buf[(0, 0)].modifier.contains(Modifier::BOLD));
    assert_eq!(row(&buf, 1), "");
    let (bx, by) = find(&buf, "nightly").unwrap();
    assert!(buf[(bx, by)].modifier.contains(Modifier::BOLD));
    let (cx, cy) = find(&buf, "harbor").unwrap();
    assert_eq!(
        buf[(cx, cy)].bg,
        look.terminal(look.paint("markdown-view.base.rest.inlineCode", "ground").unwrap())
    );
    let (lx, ly) = find(&buf, "docs").unwrap();
    assert_eq!(
        buf[(lx, ly)].fg,
        look.terminal(look.paint("markdown-view.base.rest.link", "ink").unwrap())
    );
    assert!(buf[(lx, ly)].modifier.contains(Modifier::UNDERLINED));
    let (_, qy) = find(&buf, "quoted").unwrap();
    assert_eq!(buf[(0, qy)].symbol(), look.glyphs().rule_start);
    assert_eq!(
        buf[(2, qy)].fg,
        look.terminal(look.paint("markdown-view.base.rest.quote", "ink").unwrap())
    );
    assert_eq!(buf[(0, qy + 2)].symbol(), look.glyphs().rule);
    assert_eq!(row(&buf, qy + 4), format!("{} one", look.glyphs().bullet));
    assert_eq!(row(&buf, qy + 5), format!("{} two", look.glyphs().bullet));
    assert_eq!(row(&buf, qy + 7), "1. first");
}

#[test]
fn markdown_draws_callouts_tables_and_fences() {
    let look = look();
    let tree = MarkdownTree::parse(
        "> [!caution] Careful\n> It deletes.\n\n| Job | Owner |\n|---|---|\n| nightly-export | ada |\n\n```rust\nlet x = 1; // one\n```\n",
    );
    let view = MarkdownView::new(&look, &tree);
    let mut st = MarkdownState::new();
    let buf = draw_md(&view, &mut st, 40, 20);
    let key = "markdown-view.caution.rest.container";
    assert_eq!(buf[(0, 0)].fg, look.terminal(look.paint(key, "edge").unwrap()));
    let (tx, ty) = find(&buf, "Careful").unwrap();
    assert_eq!(buf[(tx, ty)].fg, look.terminal(look.paint(key, "ink").unwrap()));
    assert_eq!(buf[(tx, ty)].bg, look.terminal(look.paint(key, "ground").unwrap()));
    assert!(row(&buf, 2).contains("It deletes."));
    let (hx, hy) = find(&buf, "Job").unwrap();
    assert_eq!(
        buf[(hx, hy)].bg,
        look.terminal(look.paint("markdown-view.base.rest.tableHead", "ground").unwrap())
    );
    assert!(row(&buf, hy + 1).contains("│ nightly-export │ ada"));
    let (_, fy) = find(&buf, " rust ").unwrap();
    assert!(row(&buf, fy).contains("Copy"));
    let (kx, ky) = find(&buf, "let x").unwrap();
    assert_eq!(buf[(kx, ky)].fg, look.terminal(look.color("code-keyword")));
    let (nx, ny) = find(&buf, "// one").unwrap();
    assert_eq!(buf[(nx, ny)].fg, look.terminal(look.color("code-comment")));
}

#[test]
fn markdown_stops_follow_links_copy_and_fold() {
    let look = look();
    let tree = MarkdownTree::parse(
        "See [docs](https://example.org), [bad](javascript:alert(1)) and [[harbor]] #ops.\n\n> [!note]- Folded\n> hidden\n\n```\ncode\n```\n",
    );
    let view = MarkdownView::new(&look, &tree);
    let mut st = MarkdownState::new();
    let buf = draw_md(&view, &mut st, 60, 20);
    assert!(find(&buf, "hidden").is_none());
    assert_eq!(view.stop_count(&st), 5);
    assert_eq!(view.handle(&mut st, key(Key::Tab)), MarkdownEvent::Moved);
    assert_eq!(view.tip(&st).as_deref(), Some("https://example.org"));
    assert_eq!(
        view.handle(&mut st, key(Key::Enter)),
        MarkdownEvent::Link("https://example.org".into())
    );
    let buf = draw_md(&view, &mut st, 60, 20);
    let (dx, dy) = find(&buf, "docs").unwrap();
    assert!(buf[(dx, dy)].modifier.contains(Modifier::REVERSED));
    view.handle(&mut st, key(Key::Tab));
    assert_eq!(
        view.handle(&mut st, key(Key::Enter)),
        MarkdownEvent::Open {
            target: "harbor".into(),
            heading: None
        }
    );
    view.handle(&mut st, key(Key::Tab));
    assert_eq!(view.handle(&mut st, key(Key::Enter)), MarkdownEvent::Tag("ops".into()));
    view.handle(&mut st, key(Key::Tab));
    assert_eq!(view.handle(&mut st, key(Key::Char(' '))), MarkdownEvent::Fold(0, true));
    let buf = draw_md(&view, &mut st, 60, 20);
    assert!(find(&buf, "hidden").is_some());
    view.handle(&mut st, key(Key::Tab));
    assert_eq!(
        view.handle(&mut st, key(Key::Enter)),
        MarkdownEvent::Copy("code".into())
    );
    let buf = draw_md(&view, &mut st, 60, 20);
    assert!(find(&buf, "Copied").is_some());
    assert_eq!(view.handle(&mut st, key(Key::Tab)), MarkdownEvent::Ignored);
    // The bad link is its words; not live, none is a stop.
    assert!(find(&buf, "bad").is_some());
    let dead = MarkdownView::new(&look, &tree).live(false);
    assert_eq!(dead.stop_count(&st), 1);
    // A press on a link follows it.
    let (dx, dy) = find(&buf, "docs").unwrap();
    assert_eq!(
        view.pointer(&mut st, press((dx, dy))),
        MarkdownEvent::Link("https://example.org".into())
    );
}

#[test]
fn markdown_scrolls_marks_and_holds_parts() {
    let look = look();
    let mut text = String::new();
    for k in 0..30 {
        text += &format!("Paragraph {k} about harbor.\n\n");
    }
    text += "<!-- part:chart -->\n";
    let tree = MarkdownTree::parse(&text);
    let view = MarkdownView::new(&look, &tree).highlight("HARBOR").part("chart", 3);
    let mut st = MarkdownState::new();
    assert_eq!(view.height(&st, 40), 30 * 2 + 3);
    let buf = draw_md(&view, &mut st, 40, 10);
    let (hx, hy) = find(&buf, "harbor").unwrap();
    assert_eq!(
        buf[(hx, hy)].fg,
        look.terminal(look.paint("markdown-view.base.rest.searchMark", "ink").unwrap())
    );
    assert_eq!(view.handle(&mut st, key(Key::End)), MarkdownEvent::Moved);
    assert_eq!(st.top, 63 - 10);
    let buf = draw_md(&view, &mut st, 40, 10);
    assert!(
        snapshot::text(&buf).contains("Paragraph 29"),
        "{}",
        snapshot::text(&buf)
    );
    let slots = view.slots(&st);
    assert_eq!(slots, vec![(Slot::Part("chart".into()), Rect::new(0, 7, 40, 3))]);
}

#[test]
fn markdown_in_ascii_and_sixteen_colors() {
    let look = look().with_charset(Charset::Ascii).with_depth(Depth::Ansi16);
    let tree = MarkdownTree::parse("> [!warning]\n> Slow #ops\n\n- [x] done\n");
    let view = MarkdownView::new(&look, &tree);
    let mut st = MarkdownState::new();
    let buf = draw_md(&view, &mut st, 30, 8);
    assert_eq!(buf[(0, 0)].symbol(), "+");
    assert!(row(&buf, 1).contains("Warning"));
    assert!(row(&buf, 5).starts_with("[x] done"));
    // The callout's wash is faint and at rest: the terminal's own ground (`faintWash`), the words
    // read on it by the legibility rule (`Look::finish`).
    let mut buf = buf;
    look.finish(&mut buf);
    let (tx, ty) = find(&buf, "Warning").unwrap();
    let cell = &buf[(tx, ty)];
    assert!(
        cell.modifier.contains(ratatui::style::Modifier::REVERSED)
            || cell.fg != cell.bg
            || cell.bg == ratatui::style::Color::Reset,
        "the words read on the callout"
    );
}

#[test]
fn a_link_between_notes_takes_the_glyph_sets_chevron() {
    let tree = MarkdownTree::parse("See [[Runbook#Retries]].\n");
    for (charset, words) in [
        (Charset::Unicode, "Runbook \u{203a} Retries"),
        (Charset::Ascii, "Runbook > Retries"),
    ] {
        let look = look().with_charset(charset);
        let view = MarkdownView::new(&look, &tree);
        let mut st = MarkdownState::new();
        let buf = draw_md(&view, &mut st, 40, 3);
        assert!(row(&buf, 0).contains(words), "{charset:?}: {}", row(&buf, 0));
        if charset == Charset::Ascii {
            assert!(snapshot::text(&buf).is_ascii(), "{}", snapshot::text(&buf));
        }
    }
}

#[test]
fn links_label_gives_a_link_without_words_of_its_own_the_apps() {
    let look = look();
    let tree = MarkdownTree::parse(
        "See [[runbooks/sync-inventory]], [[runbooks/sync-inventory#Retries]], [[runbooks/x|the steps]] and [[nowhere]].\n\n![[runbooks/sync-inventory]]\n",
    );
    let view = MarkdownView::new(&look, &tree).link_label(|target, heading| match (target, heading) {
        ("runbooks/sync-inventory", None) => Some("Sync inventory".into()),
        ("runbooks/sync-inventory", Some(h)) => Some(format!("Sync inventory: {h}")),
        ("runbooks/x", _) => Some("never asked".into()),
        _ => Some(String::new()),
    });
    let mut st = MarkdownState::new();
    let buf = draw_md(&view, &mut st, 120, 6);
    let all = snapshot::text(&buf);
    assert!(
        row(&buf, 0).contains("See Sync inventory, Sync inventory: Retries, the steps and nowhere."),
        "{all}"
    );
    assert!(!all.contains("never asked"), "{all}");
    // The embed drawn as its framed link takes the app's words too.
    assert!(all.lines().skip(1).any(|l| l.contains("Sync inventory")), "{all}");
    // The link still opens its target, which the status line says.
    view.handle(&mut st, KeyPress::new(Key::Tab));
    assert_eq!(view.tip(&st).as_deref(), Some("runbooks/sync-inventory"));
}

#[test]
fn mentions_of_the_people_given_are_chips_the_readers_own_on_the_warning_wash() {
    let look = look();
    let tree = MarkdownTree::parse(
        "Ask @Grace or (@ada). Not @nobody, me@linus or `@ada`, nor [@ada](https://example.org).\n",
    );
    let people = [
        MentionPerson::new("u1", "ada lovelace", "ada"),
        MentionPerson::new("u2", "grace hopper", "grace"),
        MentionPerson::new("u3", "linus t", "linus"),
    ];
    let view = MarkdownView::new(&look, &tree).mentions(people.clone(), Some("u1"), true);
    let mut st = MarkdownState::new();
    let buf = draw_md(&view, &mut st, 100, 6);
    let t = |c| look.terminal(c);
    let (gx, gy) = find(&buf, "@Grace").unwrap();
    let chip = t(look.paint("markdown-view.base.rest.mention", "ground").unwrap());
    assert_eq!(buf[(gx, gy)].bg, chip);
    assert_eq!(buf[(gx - 1, gy)].bg, chip, "padded a column");
    assert_eq!(
        buf[(gx, gy)].fg,
        t(look.paint("markdown-view.base.rest.mention", "ink").unwrap())
    );
    let (ax, ay) = find(&buf, "@ada").unwrap();
    assert_eq!(
        buf[(ax, ay)].bg,
        t(look.paint("markdown-view.base.rest.mentionMe", "ground").unwrap())
    );
    assert_eq!(
        buf[(ax, ay)].fg,
        t(look.paint("markdown-view.base.rest.mentionMe", "ink").unwrap()),
        "the reader's own"
    );
    let (nx, ny) = find(&buf, "@nobody").unwrap();
    assert_ne!(buf[(nx, ny)].bg, chip, "an @ naming no one stays text");
    let (lx, ly) = find(&buf, "@linus").unwrap();
    assert_ne!(buf[(lx, ly)].bg, chip, "not after a word");
    // Two stops (the link is the third); Enter follows the person, the tip their name.
    assert_eq!(view.stop_count(&st), 3);
    view.handle(&mut st, key(Key::Tab));
    assert_eq!(view.tip(&st).as_deref(), Some("grace hopper"));
    assert_eq!(
        view.handle(&mut st, key(Key::Enter)),
        MarkdownEvent::Mention("u2".into())
    );
    // Without open they are chips and no stops.
    let still = MarkdownView::new(&look, &tree).mentions(people, None, false);
    let mut st = MarkdownState::new();
    let buf = draw_md(&still, &mut st, 100, 6);
    assert_eq!(still.stop_count(&st), 1);
    let (ax, ay) = find(&buf, "@ada").unwrap();
    assert_eq!(buf[(ax, ay)].bg, chip, "no reader given: every mention alike");
}

#[test]
fn markdown_reads_the_lines_each_block_was_written_on() {
    let text = "---\ntitle: harbor\n---\n# Runs\n\nnightly-export %% a note\nover lines %% ran.\n\n- ada\n- grace\n\n  reviews\n\n> [!warning] Slow\n>\n> On juniper.\n";
    let tree = MarkdownTree::parse(text);
    let at = |path: &[u16]| tree.positions.iter().find(|p| p.path == path).map(|p| (p.start, p.end));
    assert_eq!(at(&[0]), Some((1, 3)), "the frontmatter");
    assert_eq!(at(&[1]), Some((4, 4)), "the heading");
    assert_eq!(at(&[2]), Some((6, 7)), "a paragraph across a dropped comment");
    assert_eq!(at(&[3]), Some((9, 12)), "the list");
    assert_eq!(at(&[3, 1]), Some((10, 12)), "its second item");
    assert_eq!(at(&[3, 1, 1]), Some((12, 12)), "the item's second paragraph");
    assert_eq!(at(&[4]), Some((14, 16)), "the callout");
    assert_eq!(
        at(&[4, 0]),
        Some((16, 16)),
        "the callout's body, its title's paragraph dropped"
    );
    assert_eq!(tree.block_at(12).map(|p| p.path.clone()), Some(vec![3, 1, 1]));
    assert_eq!(
        tree.block_at(8).map(|p| p.path.clone()),
        Some(vec![3, 0, 0]),
        "the innermost first after a blank line"
    );
    assert_eq!(tree.block_at(99), None);
}

#[test]
fn markdown_reads_an_mdast_trees_positions() {
    let pos = |a: u64, b: u64| serde_json::json!({"start": {"line": a}, "end": {"line": b}});
    let root = serde_json::json!({
        "type": "root",
        "children": [
            {"type": "heading", "depth": 1, "position": pos(1, 1), "children": [{"type": "text", "value": "Runs"}]},
            {"type": "blockquote", "position": pos(3, 4), "children": [
                {"type": "paragraph", "position": pos(3, 4), "children": [{"type": "text", "value": "ok"}]}
            ]}
        ]
    });
    let tree = MarkdownTree::from_mdast(&root);
    assert_eq!(tree.block_at(4).map(|p| p.path.clone()), Some(vec![1, 0]));
}

#[test]
fn markdown_opens_at_a_line_and_marks_the_block_it_reached() {
    let look = look();
    let mut text = String::new();
    for k in 1..=12 {
        text += &format!("Run {k} of [nightly-export](https://example.org/{k}).\n\n");
    }
    let tree = MarkdownTree::parse(&text);
    let area = Rect::new(0, 0, 40, 6);
    let mut st = MarkdownState::new();
    // Line 17 is the ninth paragraph.
    let view = MarkdownView::new(&look, &tree).line(17, 1000);
    let mut buf = Buffer::empty(area);
    (&view).render(area, &mut buf, &mut st);
    assert_eq!(find(&buf, "Run 9 of").map(|p| p.1), Some(0), "scrolled to the block");
    let reached = look.terminal(look.paint("markdown-view.base.rest.reached", "ground").unwrap());
    assert_eq!(buf[(30, 0)].bg, reached, "marked as reached");

    // Drawn again for anything else, it keeps where the reader scrolled.
    st.top = 0;
    let view = MarkdownView::new(&look, &tree).line(17, 2500);
    let mut buf = Buffer::empty(area);
    (&view).render(area, &mut buf, &mut st);
    assert_eq!(st.top, 0);

    // After 2 seconds the mark is gone.
    st.top = 16;
    let view = MarkdownView::new(&look, &tree).line(17, 3100);
    let mut buf = Buffer::empty(area);
    (&view).render(area, &mut buf, &mut st);
    assert_ne!(buf[(30, 0)].bg, reached);

    // The next Tab moves to the first stop at the block.
    assert_eq!(view.handle(&mut st, key(Key::Tab)), MarkdownEvent::Moved);
    assert_eq!(st.focus, Some(8));

    // Another line opens again.
    let view = MarkdownView::new(&look, &tree).line(3, 4000);
    let mut buf = Buffer::empty(area);
    (&view).render(area, &mut buf, &mut st);
    assert_eq!(find(&buf, "Run 2 of").map(|p| p.1), Some(0));
    assert_eq!(st.focus, None);
}

#[test]
fn a_part_marked_in_a_sentence_is_drawn_under_its_block() {
    let look = look();
    // A paragraph: the part a blank row under it, at the full width; the next block a row under.
    let tree = MarkdownTree::parse("The runs <!-- part:chart --> by hour.\n\nNext.\n");
    let view = MarkdownView::new(&look, &tree).part("chart", 2);
    let mut st = MarkdownState::new();
    let buf = draw_md(&view, &mut st, 40, 8);
    assert_eq!(row(&buf, 0).trim_end(), "The runs by hour.");
    assert_eq!(
        view.slots(&st),
        vec![(Slot::Part("chart".into()), Rect::new(0, 2, 40, 2))]
    );
    assert_eq!(row(&buf, 5).trim_end(), "Next.");
    assert_eq!(view.height(&st, 40), 6);
    // A list item: under the item, at the item's inset, before the next item.
    let tree = MarkdownTree::parse("- one **<!-- part:chart -->**\n- two\n");
    let view = MarkdownView::new(&look, &tree).part("chart", 2);
    let mut st = MarkdownState::new();
    let buf = draw_md(&view, &mut st, 40, 8);
    assert_eq!(
        view.slots(&st),
        vec![(Slot::Part("chart".into()), Rect::new(2, 2, 38, 2))]
    );
    assert!(row(&buf, 4).contains("two"), "{}", snapshot::text(&buf));
    // A table: under the table.
    let tree = MarkdownTree::parse("| Job | Chart |\n|---|---|\n| nightly-export | <!-- part:chart --> |\n");
    let view = MarkdownView::new(&look, &tree).part("chart", 1);
    let mut st = MarkdownState::new();
    let _ = draw_md(&view, &mut st, 40, 8);
    assert_eq!(
        view.slots(&st),
        vec![(Slot::Part("chart".into()), Rect::new(0, 3, 40, 1))]
    );
    // A part the app does not draw takes no rows.
    let tree = MarkdownTree::parse("The runs <!-- part:other --> by hour.\n");
    let view = MarkdownView::new(&look, &tree).part("chart", 2);
    assert_eq!(view.height(&MarkdownState::new(), 40), 1);
}

#[test]
fn allowed_html_is_drawn_in_markdowns_own_looks_a_script_and_a_style_dropped() {
    let look = look();
    let text = "<script>alert('run')</script>\n\n<style>p { color: red }</style>\n\n\
        <blockquote>Quoted <b>words</b></blockquote>\n\n\
        <pre><code class=\"language-rust\">let retries = 2;</code></pre>\n\n\
        <table><tr><th>Job</th><th>Owner</th></tr><tr><td>nightly-export</td><td>ada</td></tr></table>\n\n\
        <ul><li><input type=\"checkbox\" checked> done</li><li>open</li></ul>\n\n\
        Run <script>steal()</script>a <mark>marked</mark> word,<br>a break and x<sup>2</sup> &amp; more.\n";
    let tree = MarkdownTree::parse(text);
    let view = MarkdownView::new(&look, &tree).allow_html(true);
    let mut st = MarkdownState::new();
    let h = view.height(&st, 60);
    let buf = draw_md(&view, &mut st, 60, h);
    let all = snapshot::text(&buf);
    for gone in ["alert", "color", "steal", "<", ">"] {
        assert!(!all.contains(gone), "{gone}: {all}");
    }
    let g = look.glyphs();
    let (qx, qy) = find(&buf, "Quoted").unwrap();
    assert_eq!(buf[(qx - 2, qy)].symbol(), g.rule_start, "a quote: {all}");
    let (wx, wy) = find(&buf, "words").unwrap();
    assert!(buf[(wx, wy)].modifier.contains(Modifier::BOLD));
    let (cx, cy) = find(&buf, "let retries = 2;").unwrap();
    assert!(
        row(&buf, cy - 1).contains("rust"),
        "a code block with its language: {all}"
    );
    assert!(cx > 0);
    assert!(all.contains("nightly-export"));
    let (_, jy) = find(&buf, "JOB").or_else(|| find(&buf, "Job")).unwrap();
    assert!(
        row(&buf, jy).contains(look.box_glyphs("radius-surface").down),
        "a table: {all}"
    );
    assert!(all.contains(&format!("{} done", g.checkbox_on)), "a task's box: {all}");
    let (mx, my) = find(&buf, "marked").unwrap();
    assert_eq!(
        buf[(mx, my)].bg,
        look.terminal(look.paint("markdown-view.base.rest.mark", "ground").unwrap())
    );
    assert!(row(&buf, my).trim_end().ends_with("word,"), "a line break: {all}");
    assert!(row(&buf, my + 1).starts_with("a break and x2 & more."), "{all}");
    // Not allowed: shown as typed.
    let view = MarkdownView::new(&look, &tree);
    let mut st = MarkdownState::new();
    let buf = draw_md(&view, &mut st, 60, 40);
    assert!(snapshot::text(&buf).contains("<script>alert('run')</script>"));
}

#[test]
fn a_mermaid_fence_is_drawn_as_its_source_with_its_copy() {
    let look = look();
    let tree = MarkdownTree::parse("```mermaid\ngraph TD\n  a --> b\n```\n");
    let view = MarkdownView::new(&look, &tree);
    let mut st = MarkdownState::new();
    let buf = draw_md(&view, &mut st, 40, 5);
    let all = snapshot::text(&buf);
    assert!(
        row(&buf, 0).contains("mermaid") && row(&buf, 0).contains("Copy"),
        "{all}"
    );
    assert!(all.contains("a --> b"), "{all}");
    assert_eq!(view.stop_count(&st), 1, "its copy, no toggle or expand");
}

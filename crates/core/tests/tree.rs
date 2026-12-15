//! The tree, from sokkel-design `parts/tree`, as proposal c48 reads it in cells.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::StatefulWidget;
use sokkel_tui::{
    Charset, Key, KeyPress, LevelLoad, Look, Pointer, PointerKind, RowToggle, Scheme, Tree, TreeChoosing, TreeNode,
    TreeSearch, TreeSelection, TreeViewEvent, TreeViewFocus, TreeViewState, TreeViewWords, cut_label, label_tail,
    move_tree_node,
    popup::{Item, PopupRow},
    snapshot,
    text::Cut,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn ascii() -> Look {
    look().with_charset(Charset::Ascii)
}

fn buffer(w: u16, h: u16, draw: impl FnOnce(&mut ratatui::Frame)) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(draw).unwrap();
    term.backend().buffer().clone()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf)
        .lines()
        .nth(y as usize)
        .unwrap_or("")
        .trim_end()
        .to_string()
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn nodes() -> Vec<TreeNode> {
    vec![
        TreeNode::branch(
            "harbor",
            "harbor",
            [
                TreeNode::leaf("nightly-export", "nightly-export").meta("12"),
                TreeNode::leaf("sync-inventory", "sync-inventory"),
                TreeNode::leaf("rebuild-index", "rebuild-index"),
            ],
        ),
        TreeNode::branch("juniper", "juniper", [TreeNode::leaf("send-digest", "send-digest")]),
        TreeNode::lazy("larkspur", "larkspur"),
        TreeNode::branch("drafts", "drafts", []),
    ]
}

fn draw(tree: &Tree, st: &mut TreeViewState, w: u16, h: u16) -> Buffer {
    buffer(w, h, |f| tree.render(f.area(), f.buffer_mut(), st))
}

#[test]
fn a_row_is_its_indent_toggle_icon_label_and_meta() {
    let look = ascii();
    let tree = Tree::new(&look, "Jobs", nodes());
    let mut st = TreeViewState::new();
    st.expand("harbor");
    let buf = draw(&tree, &mut st, 40, 8);
    assert_eq!(row(&buf, 0), " v harbor");
    assert_eq!(row(&buf, 1), "     nightly-export                  12");
    assert_eq!(row(&buf, 4), " > juniper");
    assert_eq!(tree.height(&st), 7);
}

#[test]
fn the_arrows_move_open_and_close() {
    let look = look();
    let tree = Tree::new(&look, "Jobs", nodes());
    let mut st = TreeViewState::new().focused(TreeViewFocus::Row);
    assert_eq!(tree.handle(&mut st, key(Key::Right)), TreeViewEvent::Toggled);
    assert!(st.is_expanded("harbor"));
    assert_eq!(tree.handle(&mut st, key(Key::Right)), TreeViewEvent::Moved);
    assert_eq!(st.focused_id(), Some("nightly-export"));
    tree.handle(&mut st, key(Key::Left));
    assert_eq!(st.focused_id(), Some("harbor"));
    assert_eq!(tree.handle(&mut st, key(Key::Left)), TreeViewEvent::Toggled);
    assert!(!st.is_expanded("harbor"));
    tree.handle(&mut st, key(Key::End));
    assert_eq!(st.focused_id(), Some("drafts"));
    tree.handle(&mut st, key(Key::Home));
    assert_eq!(st.focused_id(), Some("harbor"));
}

#[test]
fn a_lazy_level_loads_and_says_its_state() {
    let look = ascii();
    let tree = Tree::new(&look, "Jobs", nodes());
    let mut st = TreeViewState::new().focused(TreeViewFocus::Row).focus_on("larkspur");
    assert_eq!(
        tree.handle(&mut st, key(Key::Right)),
        TreeViewEvent::Load("larkspur".into())
    );
    let loading = Tree::new(&look, "Jobs", nodes()).load("larkspur", LevelLoad::Loading);
    let buf = draw(&loading, &mut st, 40, 6);
    assert!(row(&buf, 3).contains("Loading"));
    let failed = Tree::new(&look, "Jobs", nodes()).load("larkspur", LevelLoad::Failed);
    let buf = draw(&failed, &mut st, 50, 6);
    assert!(row(&buf, 3).contains("This level did not load."));
    assert!(row(&buf, 3).ends_with("Try again"));
    // The failed row is reached by the arrows, and Enter retries.
    failed.handle(&mut st, key(Key::Down));
    assert_eq!(
        failed.handle(&mut st, key(Key::Enter)),
        TreeViewEvent::Retry("larkspur".into())
    );
    // An open branch with nothing in it.
    st.expand("drafts");
    let buf = draw(&failed, &mut st, 50, 7);
    assert_eq!(row(&buf, 5), "     Empty");
}

#[test]
fn single_choice_and_shut_rows() {
    let look = look();
    let tree = Tree::new(&look, "Jobs", nodes()).unavailable("juniper", "Paused by grace");
    let mut st = TreeViewState::new().focused(TreeViewFocus::Row);
    assert_eq!(
        tree.handle(&mut st, key(Key::Enter)),
        TreeViewEvent::SelectedChange(vec!["harbor".into()])
    );
    tree.handle(&mut st, key(Key::Down));
    assert_eq!(tree.handle(&mut st, key(Key::Char(' '))), TreeViewEvent::Ignored);
    let tip = tree.tip(&st).unwrap();
    assert_eq!(tip.words, "juniper: Paused by grace");
    let none = Tree::new(&look, "Jobs", nodes()).selection(TreeSelection::None);
    assert_eq!(none.handle(&mut st, key(Key::Enter)), TreeViewEvent::Ignored);
}

#[test]
fn an_outside_choice_opens_the_tree_down_to_it() {
    let look = look();
    let tree = Tree::new(&look, "Jobs", nodes()).selected(["rebuild-index"]);
    let mut st = TreeViewState::new();
    draw(&tree, &mut st, 40, 2);
    assert!(st.is_expanded("harbor"));
    assert_eq!(st.focused_id(), Some("rebuild-index"));
    assert_eq!(st.top(), 2);
}

#[test]
fn multiple_choice_toggles_runs_and_dashes() {
    let look = ascii();
    let tree = Tree::new(&look, "Jobs", nodes())
        .selection(TreeSelection::Multiple)
        .selected(["sync-inventory"]);
    let mut st = TreeViewState::new().focused(TreeViewFocus::Row);
    let buf = draw(&tree, &mut st, 40, 4);
    assert_eq!(row(&buf, 0), ">> [-] harbor");
    st.expand("harbor");
    tree.handle(&mut st, key(Key::Down));
    assert_eq!(
        tree.handle(&mut st, key(Key::Char(' '))),
        TreeViewEvent::SelectedChange(vec!["sync-inventory".into(), "nightly-export".into()])
    );
    assert_eq!(
        tree.handle(&mut st, KeyPress::shift(Key::Down)),
        TreeViewEvent::SelectedChange(vec!["nightly-export".into(), "sync-inventory".into()])
    );
    assert_eq!(
        tree.handle(&mut st, KeyPress::shift(Key::Down)),
        TreeViewEvent::SelectedChange(vec![
            "nightly-export".into(),
            "sync-inventory".into(),
            "rebuild-index".into()
        ])
    );
    // Replacing: Enter chooses the row alone, Space adds it.
    let replace = Tree::new(&look, "Jobs", nodes())
        .selection(TreeSelection::Multiple)
        .choosing(TreeChoosing::Replace)
        .selected(["harbor"]);
    assert_eq!(
        replace.handle(&mut st, key(Key::Enter)),
        TreeViewEvent::SelectedChange(vec!["rebuild-index".into()])
    );
    assert_eq!(
        replace.handle(&mut st, key(Key::Char(' '))),
        TreeViewEvent::SelectedChange(vec!["harbor".into(), "rebuild-index".into()])
    );
    let buf = draw(&replace, &mut st, 40, 6);
    assert_eq!(row(&buf, 0), " v harbor");
}

#[test]
fn trails_mark_the_branches_above_an_unloaded_choice() {
    let look = ascii();
    let tree = Tree::new(&look, "Jobs", nodes())
        .selection(TreeSelection::Multiple)
        .selected(["larkspur-7"])
        .trail(["larkspur"]);
    let mut st = TreeViewState::new();
    let buf = draw(&tree, &mut st, 40, 4);
    assert_eq!(row(&buf, 2), " > [-] larkspur");
}

#[test]
fn a_query_keeps_matches_under_their_ancestors() {
    let look = ascii();
    let tree = Tree::new(&look, "Jobs", nodes()).query("in");
    let mut st = TreeViewState::new().focused(TreeViewFocus::Row);
    let buf = draw(&tree, &mut st, 40, 5);
    assert_eq!(row(&buf, 0), ">v harbor");
    assert_eq!(row(&buf, 1), "     sync-inventory");
    assert_eq!(row(&buf, 2), "     rebuild-index");
    assert_eq!(row(&buf, 3), "");
    // Left does not close a branch while a query is set.
    assert_eq!(tree.handle(&mut st, key(Key::Left)), TreeViewEvent::Ignored);
    let none = Tree::new(&look, "Jobs", nodes()).query("ledger");
    let buf = draw(&none, &mut st, 40, 3);
    assert!(row(&buf, 1).contains("Nothing matches."));
}

#[test]
fn the_apps_search_lists_each_answer_with_its_trail() {
    let look = ascii();
    let found = vec![(
        TreeNode::leaf("i7", "index-7"),
        vec!["larkspur".to_string(), "2025".to_string()],
    )];
    let tree = Tree::new(&look, "Jobs", nodes())
        .query("index")
        .search(TreeSearch::Found(found));
    let mut st = TreeViewState::new().focused(TreeViewFocus::Row);
    let buf = draw(&tree, &mut st, 40, 2);
    assert_eq!(row(&buf, 0), ">  index-7 larkspur / 2025");
    assert_eq!(tree.tip(&st).unwrap().words, "index-7, larkspur / 2025");
    let searching = Tree::new(&look, "Jobs", nodes())
        .query("index")
        .search(TreeSearch::Searching);
    let buf = draw(&searching, &mut st, 40, 2);
    assert!(row(&buf, 0).ends_with("Searching"));
    let failed = Tree::new(&look, "Jobs", nodes())
        .query("index")
        .search(TreeSearch::Failed);
    let buf = draw(&failed, &mut st, 50, 2);
    assert!(row(&buf, 0).contains("The search did not answer."));
    assert_eq!(failed.handle(&mut st, key(Key::Enter)), TreeViewEvent::SearchRetry);
}

#[test]
fn a_middle_cut_keeps_the_tail() {
    let label = "Run log of nightly-export: run 1284";
    assert_eq!(&label[label_tail(label)..], ": run 1284");
    assert_eq!(cut_label(label, 24, Cut::Middle, "..."), "Run log of...: run 1284");
    assert_eq!(cut_label(label, 24, Cut::End, "..."), "Run log of nightly-ex...");
    // Too narrow to keep four characters of the head: cut at the end.
    assert_eq!(cut_label(label, 14, Cut::Middle, "..."), "Run log of...");
    assert_eq!(cut_label("harbor", 10, Cut::Middle, "..."), "harbor");
}

#[test]
fn row_toggles_and_the_actions_follow_the_row_in_tab_order() {
    let look = ascii();
    let g = look.glyphs();
    let tree = Tree::new(&look, "Jobs", nodes())
        .row_toggle(
            RowToggle::new("show", "Show", g.eye)
                .icon_off(g.eye_off)
                .set_on(["harbor"]),
        )
        .actions([
            PopupRow::Item(Item::new("Rename")),
            PopupRow::Item(Item::new("Delete").destructive()),
        ]);
    let mut st = TreeViewState::new().focused(TreeViewFocus::Row);
    let buf = draw(&tree, &mut st, 40, 5);
    // The focused row shows its actions; an unset toggle shows only on the focused row.
    assert!(row(&buf, 0).ends_with(&format!("{}  ", g.more).trim_end().to_string()));
    assert!(!row(&buf, 1).contains(g.eye_off));
    assert_eq!(tree.handle(&mut st, key(Key::Tab)), TreeViewEvent::Moved);
    assert_eq!(st.focus, TreeViewFocus::Toggle(0));
    assert_eq!(
        tree.handle(&mut st, key(Key::Char(' '))),
        TreeViewEvent::RowToggle {
            toggle: "show".into(),
            id: "harbor".into(),
            on: false
        }
    );
    tree.handle(&mut st, key(Key::Tab));
    assert_eq!(st.focus, TreeViewFocus::Actions);
    assert_eq!(tree.handle(&mut st, key(Key::Tab)), TreeViewEvent::Ignored);
    assert_eq!(tree.handle(&mut st, key(Key::Enter)), TreeViewEvent::MenuOpened);
    draw(&tree, &mut st, 40, 5);
    assert!(st.menu_anchor().is_some());
    tree.handle(&mut st, key(Key::Down));
    assert_eq!(
        tree.handle(&mut st, key(Key::Enter)),
        TreeViewEvent::MenuAction {
            id: "harbor".into(),
            index: 1
        }
    );
}

#[test]
fn rename_keeps_drops_and_says_a_refusal() {
    let look = ascii();
    let tree = Tree::new(&look, "Jobs", nodes()).renames(true);
    let mut st = TreeViewState::new().focused(TreeViewFocus::Row);
    assert_eq!(tree.handle(&mut st, key(Key::F(2))), TreeViewEvent::RenameOpened);
    assert_eq!(st.renaming(), Some(("harbor", "harbor")));
    // Unchanged: dropped.
    assert_eq!(tree.handle(&mut st, key(Key::Enter)), TreeViewEvent::RenameClosed);
    tree.handle(&mut st, key(Key::F(2)));
    tree.handle(&mut st, key(Key::Backspace));
    tree.paste(&mut st, "ours");
    assert_eq!(
        tree.handle(&mut st, key(Key::Enter)),
        TreeViewEvent::Rename {
            id: "harbor".into(),
            name: "harboours".into()
        }
    );
    st.refuse("harbor", "juniper", "A project named juniper exists.");
    let buf = draw(&tree, &mut st, 40, 6);
    assert_eq!(row(&buf, 0), " > [juniper                           ]");
    assert!(row(&buf, 2).contains("A project named juniper exists."));
    assert!(st.cursor_position().is_some());
    // Changing the name clears the refusal; Escape drops it.
    tree.handle(&mut st, key(Key::Char('2')));
    assert_eq!(st.refusal(), None);
    assert_eq!(tree.handle(&mut st, key(Key::Escape)), TreeViewEvent::RenameClosed);
    assert_eq!(st.focus, TreeViewFocus::Row);
    let fixed = Tree::new(&look, "Jobs", vec![TreeNode::leaf("a", "ada").renamable(false)]).renames(true);
    assert_eq!(fixed.handle(&mut st, key(Key::F(2))), TreeViewEvent::Ignored);
}

#[test]
fn rows_move_from_the_keyboard_and_say_where() {
    let look = look();
    let mut all = nodes();
    let tree = Tree::new(&look, "Jobs", all.clone()).movable(true);
    let mut st = TreeViewState::new()
        .focused(TreeViewFocus::Row)
        .focus_on("sync-inventory");
    st.expand("harbor");
    let ev = tree.handle(&mut st, key(Key::Char('.')));
    assert_eq!(
        ev,
        TreeViewEvent::Move {
            id: "sync-inventory".into(),
            into: Some("harbor".into()),
            index: 2
        }
    );
    assert_eq!(tree.tip(&st).unwrap().words, "sync-inventory moved to 3 of 3 in harbor");
    if let TreeViewEvent::Move { id, into, index } = ev {
        assert!(move_tree_node(&mut all, &id, into.as_deref(), index));
    }
    let kids: Vec<_> = all[0]
        .children
        .as_ref()
        .unwrap()
        .iter()
        .map(|n| n.id.as_str())
        .collect();
    assert_eq!(kids, ["nightly-export", "rebuild-index", "sync-inventory"]);
    // Out beside its parent, then into the branch above.
    let tree = Tree::new(&look, "Jobs", all.clone()).movable(true);
    assert_eq!(
        tree.handle(&mut st, key(Key::Char('<'))),
        TreeViewEvent::Move {
            id: "sync-inventory".into(),
            into: None,
            index: 1
        }
    );
    assert_eq!(
        tree.tip(&st).unwrap().words,
        "sync-inventory moved to 2 of 5 in the top level"
    );
    let mut st = TreeViewState::new().focused(TreeViewFocus::Row).focus_on("juniper");
    assert_eq!(
        tree.handle(&mut st, key(Key::Char('>'))),
        TreeViewEvent::Move {
            id: "juniper".into(),
            into: Some("harbor".into()),
            index: 3
        }
    );
    // Nothing goes into itself or below itself.
    assert!(!move_tree_node(&mut all, "harbor", Some("harbor"), 0));
    // Not while a query is set.
    let q = Tree::new(&look, "Jobs", nodes()).movable(true).query("j");
    assert_eq!(q.handle(&mut st, key(Key::Char(','))), TreeViewEvent::Ignored);
}

#[test]
fn a_press_on_the_chevron_toggles_on_the_row_chooses() {
    let look = look();
    let tree = Tree::new(&look, "Jobs", nodes());
    let mut st = TreeViewState::new();
    let window = Rect::new(0, 0, 40, 6);
    draw(&tree, &mut st, 40, 6);
    let press = |x, y| Pointer::new(PointerKind::Press, Position::new(x, y));
    assert_eq!(tree.pointer(&mut st, window, press(1, 0)), TreeViewEvent::Toggled);
    assert!(st.is_expanded("harbor"));
    draw(&tree, &mut st, 40, 6);
    assert_eq!(
        tree.pointer(&mut st, window, press(12, 1)),
        TreeViewEvent::SelectedChange(vec!["nightly-export".into()])
    );
}

#[test]
fn words_say_with_thousands_apart() {
    let w = TreeViewWords::default();
    assert_eq!(
        w.say_moved("send-digest", 2, 1200, &w.top_level),
        "send-digest moved to 2 of 1,200 in the top level"
    );
    assert_eq!(w.by_id("emptyBranch"), Some("Empty"));
}

// The pointer (proposal c84).

fn at(kind: PointerKind, x: u16, y: u16) -> Pointer {
    Pointer::new(kind, Position::new(x, y))
}

#[test]
fn a_row_dragged_lands_inside_a_branch_after_a_leaf_or_before_a_row() {
    let look = look();
    let tree = Tree::new(&look, "Jobs", nodes()).movable(true);
    let window = Rect::new(0, 0, 40, 10);
    let mut st = TreeViewState::new();
    st.expand("harbor");
    draw(&tree, &mut st, 40, 10);
    // Rows: harbor, nightly-export, sync-inventory, rebuild-index, juniper, larkspur, drafts.
    tree.pointer(&mut st, window, at(PointerKind::Press, 12, 2));
    assert_eq!(st.dragging(), None, "a press is no drag");
    assert_eq!(
        tree.pointer(&mut st, window, at(PointerKind::Drag, 12, 2)),
        TreeViewEvent::Ignored
    );
    // Over juniper's label: inside it, at its end.
    assert_eq!(
        tree.pointer(&mut st, window, at(PointerKind::Drag, 12, 4)),
        TreeViewEvent::Carried
    );
    assert_eq!(st.dragging(), Some("sync-inventory"));
    let d = st.drop_at().unwrap();
    assert_eq!((d.into.as_deref(), d.index), (Some("juniper"), 1));
    assert_eq!(tree.tip(&st).unwrap().words, "sync-inventory");
    // The box round juniper's row, over the rows above and under it.
    let buf = draw(&tree, &mut st, 40, 10);
    assert!(row(&buf, 3).starts_with('╭'), "{:?}", row(&buf, 3));
    assert!(row(&buf, 5).starts_with('╰'), "{:?}", row(&buf, 5));
    // Over nightly-export's label: after it, where it is already, so no place.
    tree.pointer(&mut st, window, at(PointerKind::Drag, 12, 1));
    assert_eq!(st.drop_at(), None);
    // Over rebuild-index's label: after it, counted without the row moved.
    tree.pointer(&mut st, window, at(PointerKind::Drag, 12, 3));
    let d = st.drop_at().unwrap();
    assert_eq!((d.into.as_deref(), d.index), (Some("harbor"), 2));
    // Over juniper's indent: before it, at the top level.
    tree.pointer(&mut st, window, at(PointerKind::Drag, 1, 4));
    let d = st.drop_at().unwrap();
    assert_eq!((d.into.as_deref(), d.index), (None, 1));
    let buf = draw(&tree, &mut st, 40, 10);
    // The line is the row above's underline, from juniper's indent.
    assert!(buf[(1, 3)].modifier.contains(ratatui::style::Modifier::UNDERLINED));
    assert!(!buf[(1, 4)].modifier.contains(ratatui::style::Modifier::UNDERLINED));
    let ev = tree.pointer(&mut st, window, at(PointerKind::Release, 1, 4));
    assert_eq!(
        ev,
        TreeViewEvent::Move {
            id: "sync-inventory".into(),
            into: None,
            index: 1
        }
    );
    assert_eq!(
        tree.tip(&st).unwrap().words,
        "sync-inventory moved to 2 of 5 in the top level"
    );
    assert_eq!(st.dragging(), None);
    assert_eq!(st.drop_at(), None);
}

#[test]
fn a_drag_never_lands_in_itself_and_holds_a_closed_branch_open() {
    let look = look();
    let tree = Tree::new(&look, "Jobs", nodes()).movable(true);
    let window = Rect::new(0, 0, 40, 10);
    let mut st = TreeViewState::new();
    st.expand("harbor");
    draw(&tree, &mut st, 40, 10);
    tree.pointer(&mut st, window, at(PointerKind::Press, 8, 0));
    // harbor over its own child: no place.
    tree.pointer(&mut st, window, at(PointerKind::Drag, 12, 1));
    assert_eq!(st.drop_at(), None);
    assert_eq!(
        tree.pointer(&mut st, window, at(PointerKind::Release, 12, 1)),
        TreeViewEvent::Moved
    );
    // A row held inside the closed juniper opens it after 600 ms.
    tree.pointer(&mut st, window, at(PointerKind::Press, 12, 2));
    tree.pointer(&mut st, window, at(PointerKind::Drag, 12, 4));
    assert_eq!(tree.tick(&mut st, 1000), TreeViewEvent::Ignored);
    assert_eq!(tree.tick(&mut st, 1400), TreeViewEvent::Ignored);
    assert_eq!(tree.tick(&mut st, 1600), TreeViewEvent::Toggled);
    assert!(st.is_expanded("juniper"));
    // Below the rows: the top level's end, the ring down the tree's sides.
    tree.pointer(&mut st, window, at(PointerKind::Drag, 12, 9));
    let d = st.drop_at().unwrap();
    assert_eq!((d.id.as_deref(), d.into.as_deref(), d.index), (None, None, 4));
}

#[test]
fn an_order_keeps_a_row_in_its_band_and_a_sorted_tree_only_goes_in() {
    use sokkel_tui::TreeOrder;
    let look = look();
    fn band(n: &TreeNode) -> String {
        if n.is_branch() { "folders".into() } else { "jobs".into() }
    }
    let flat = vec![
        TreeNode::branch("harbor", "harbor", []),
        TreeNode::branch("juniper", "juniper", []),
        TreeNode::leaf("nightly-export", "nightly-export"),
        TreeNode::leaf("send-digest", "send-digest"),
    ];
    let tree = Tree::new(&look, "Jobs", flat.clone()).movable(true).order(TreeOrder {
        band: Some(band),
        sorted: false,
    });
    let window = Rect::new(0, 0, 40, 8);
    let mut st = TreeViewState::new();
    draw(&tree, &mut st, 40, 8);
    tree.pointer(&mut st, window, at(PointerKind::Press, 12, 3));
    // Before juniper (a folder): not its band's place.
    tree.pointer(&mut st, window, at(PointerKind::Drag, 1, 1));
    assert_eq!(st.drop_at(), None);
    // Before nightly-export: first among the jobs.
    tree.pointer(&mut st, window, at(PointerKind::Drag, 1, 2));
    let d = st.drop_at().unwrap();
    assert_eq!((d.into.as_deref(), d.index), (None, 0));
    // From the keyboard too: up among its band, never past the folders.
    let mut ks = TreeViewState::new()
        .focused(TreeViewFocus::Row)
        .focus_on("nightly-export");
    assert_eq!(tree.handle(&mut ks, key(Key::Char(','))), TreeViewEvent::Ignored);

    let sorted = Tree::new(&look, "Jobs", flat).movable(true).order(TreeOrder {
        band: Some(band),
        sorted: true,
    });
    let mut st = TreeViewState::new();
    draw(&sorted, &mut st, 40, 8);
    sorted.pointer(&mut st, window, at(PointerKind::Press, 12, 3));
    sorted.pointer(&mut st, window, at(PointerKind::Drag, 12, 2));
    assert_eq!(st.drop_at(), None, "beside a row is not a sorted tree's place");
    sorted.pointer(&mut st, window, at(PointerKind::Drag, 12, 0));
    let d = st.drop_at().unwrap();
    assert_eq!((d.into.as_deref(), d.index), (Some("harbor"), 0));
}

#[test]
fn a_thing_from_another_part_drops_or_moves_the_node_it_stands_for() {
    use sokkel_tui::DragData;
    let look = look();
    fn assets(d: &DragData) -> bool {
        d.kind == "asset"
    }
    fn node_of(d: &DragData) -> Option<String> {
        d.value.strip_prefix("job:").map(String::from)
    }
    let tree = Tree::new(&look, "Jobs", nodes())
        .drops(true)
        .accepts(assets)
        .node_of(node_of);
    let mut st = TreeViewState::new();
    draw(&tree, &mut st, 40, 10);
    let file = DragData::new("asset", "beam.lua", "beam");
    // Over juniper: inside it; a thing it does not accept draws nothing.
    assert_eq!(
        tree.drag_over(&mut st, &file, Position::new(12, 1)),
        TreeViewEvent::Carried
    );
    assert_eq!(tree.tip(&st).unwrap().words, "beam.lua");
    let other = DragData::new("person", "ada", "ada");
    assert_eq!(
        tree.drag_over(&mut st, &other, Position::new(12, 1)),
        TreeViewEvent::Ignored
    );
    assert_eq!(st.drop_at(), None);
    assert_eq!(
        tree.drop_on(&mut st, &file, Position::new(12, 1)),
        TreeViewEvent::Drop {
            drag: file.clone(),
            into: Some("juniper".into()),
            index: 1
        }
    );
    assert_eq!(st.drop_at(), None);
    // One that stands for a node moves it.
    let job = DragData::new("asset", "send-digest", "job:send-digest");
    assert_eq!(
        tree.drop_on(&mut st, &job, Position::new(12, 0)),
        TreeViewEvent::Move {
            id: "send-digest".into(),
            into: Some("harbor".into()),
            index: 3
        }
    );
    st.drag_leave();
    assert_eq!(
        tree.tip(&st).map(|t| t.words),
        Some("send-digest moved to 4 of 4 in harbor".into())
    );
}

#[test]
fn a_double_click_renames_the_right_button_opens_the_menu_and_modifiers_choose() {
    let look = look();
    let tree = Tree::new(&look, "Jobs", nodes())
        .renames(true)
        .actions([PopupRow::Item(Item::new("Rename")), PopupRow::Item(Item::new("Delete"))]);
    let window = Rect::new(0, 0, 40, 10);
    let mut st = TreeViewState::new();
    draw(&tree, &mut st, 40, 10);
    assert_eq!(
        tree.pointer(&mut st, window, at(PointerKind::Press, 12, 1)),
        TreeViewEvent::SelectedChange(vec!["juniper".into()])
    );
    assert_eq!(
        tree.pointer(&mut st, window, at(PointerKind::Press, 12, 1).clicks(2)),
        TreeViewEvent::RenameOpened
    );
    assert_eq!(st.renaming(), Some(("juniper", "juniper")));
    tree.handle(&mut st, key(Key::Escape));
    assert_eq!(
        tree.pointer(&mut st, window, at(PointerKind::RightPress, 12, 2)),
        TreeViewEvent::MenuOpened
    );
    draw(&tree, &mut st, 40, 10);
    assert!(st.menu_anchor().is_some());
    tree.handle(&mut st, key(Key::Escape));

    let many = Tree::new(&look, "Jobs", nodes())
        .selection(TreeSelection::Multiple)
        .choosing(TreeChoosing::Replace)
        .selected(["harbor"]);
    let mut st = TreeViewState::new();
    draw(&many, &mut st, 40, 10);
    many.pointer(&mut st, window, at(PointerKind::Press, 12, 0));
    assert_eq!(
        many.pointer(&mut st, window, at(PointerKind::Press, 12, 1).ctrl()),
        TreeViewEvent::SelectedChange(vec!["harbor".into(), "juniper".into()])
    );
    assert_eq!(
        many.pointer(&mut st, window, at(PointerKind::Press, 12, 3).shift()),
        TreeViewEvent::SelectedChange(vec!["juniper".into(), "larkspur".into(), "drafts".into()])
    );
    assert_eq!(
        many.pointer(&mut st, window, at(PointerKind::Press, 12, 2)),
        TreeViewEvent::SelectedChange(vec!["larkspur".into()])
    );
}

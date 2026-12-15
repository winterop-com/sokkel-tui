//! The tree sheet: Tidevann's projects, jobs and hosts as a tree, in its states. One choice with
//! icons, meta, a shut row, a level loading and one that did not load, focus with the row's
//! toggles and actions; several with checkboxes (a dash on a branch holding choices); replacing,
//! washed; a query marked under its ancestors; the app's search with each answer's trail, still
//! searching and failed; nothing matches; a long label cut at its end and before its tail; a row
//! renamed with its refusal; a move said in the status line; the row menu open; a row dragged by
//! the pointer into a branch, and before a row.

use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::Style,
};
use sokkel_tui::{
    Key, KeyPress, LevelLoad, Look, Pointer, PointerKind, RowToggle, TextRole, Tree, TreeChoosing, TreeNode,
    TreeSearch, TreeSelection, TreeViewFocus, TreeViewState,
    popup::{Item, PopupRow},
    text::{self, Cut},
};

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

/// A column of parts: a note over each, the rows taken.
struct Column {
    x: u16,
    y: u16,
    w: u16,
}

impl Column {
    fn note(&mut self, f: &mut Frame, look: &Look, words: &str) {
        for line in text::wrap(words, self.w as usize) {
            note(f, look, self.x, self.y, &line);
            self.y += 1;
        }
    }

    fn heading(&mut self, f: &mut Frame, look: &Look, words: &str) {
        heading(f, look, self.x, self.y, words);
        self.y += 2;
    }

    fn take(&mut self, f: &Frame, h: u16) -> Option<Rect> {
        let r = Rect::new(self.x, self.y, self.w, h);
        self.y += h + 1;
        (r.bottom() <= f.area().bottom()).then_some(r)
    }
}

/// Tidevann's projects, their jobs, and the hosts.
fn nodes(look: &Look) -> Vec<TreeNode> {
    let g = look.glyphs();
    let job = |id: &str| TreeNode::leaf(id, id);
    vec![
        TreeNode::branch(
            "harbor",
            "harbor",
            [
                job("nightly-export").meta("12"),
                job("sync-inventory").meta("4"),
                job("rebuild-index").meta("1"),
            ],
        )
        .icon(g.table)
        .meta("3 jobs"),
        TreeNode::branch(
            "juniper",
            "juniper",
            [job("send-digest").meta("30"), job("import-orders")],
        )
        .icon(g.table)
        .meta("2 jobs"),
        TreeNode::lazy("larkspur", "larkspur").icon(g.table),
        TreeNode::lazy("archive", "archive").icon(g.table),
        TreeNode::branch(
            "hosts",
            "hosts",
            [
                TreeNode::leaf("db1", "db1.example.org").icon(g.settings),
                TreeNode::leaf("web1", "web1.example.org").icon(g.settings),
            ],
        )
        .icon(g.settings),
        TreeNode::branch("drafts", "drafts", []).icon(g.table),
    ]
}

fn open(state: &mut TreeViewState, ids: &[&str]) {
    for id in ids {
        state.expand(*id);
    }
}

fn menu(look: &Look) -> Vec<PopupRow> {
    let g = look.glyphs();
    vec![
        PopupRow::Item(Item::new("Rename").icon(g.title)),
        PopupRow::Item(Item::new("Run now").icon(g.play)),
        PopupRow::Separator,
        PopupRow::Item(Item::new("Delete").destructive()),
    ]
}

fn toggles(look: &Look) -> [RowToggle; 2] {
    let g = look.glyphs();
    [
        RowToggle::new("show", "Show", g.eye).icon_off(g.eye_off).set_on([
            "harbor",
            "nightly-export",
            "sync-inventory",
            "juniper",
            "hosts",
        ]),
        RowToggle::new("lock", "Lock", g.lock)
            .icon_off(g.lock_open)
            .set_on(["db1"]),
    ]
}

fn single(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Tree");
    c.note(
        f,
        look,
        "one choice: icons, meta, a shut row, larkspur loading, archive failed, drafts empty; focus on nightly-export with its toggles and actions",
    );
    let tree = Tree::new(look, "Jobs", nodes(look))
        .selected(["sync-inventory"])
        .unavailable("rebuild-index", "Paused by grace")
        .load("larkspur", LevelLoad::Loading)
        .load("archive", LevelLoad::Failed)
        .actions(menu(look))
        .row_toggle(toggles(look)[0].clone())
        .row_toggle(toggles(look)[1].clone());
    let mut st = TreeViewState::new()
        .focused(TreeViewFocus::Row)
        .focus_on("nightly-export");
    open(&mut st, &["harbor", "larkspur", "archive", "hosts", "drafts"]);
    let h = tree.height(&st);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&tree, r, &mut st);
    }
}

fn multiple(f: &mut Frame, look: &Look, c: &mut Column) {
    c.note(
        f,
        look,
        "several, with checkboxes: harbor holds choices (the dash); hover on juniper",
    );
    let tree = Tree::new(look, "Jobs", nodes(look))
        .selection(TreeSelection::Multiple)
        .selected(["nightly-export", "rebuild-index", "db1"])
        .unavailable("import-orders", "Owned by margaret");
    let mut st = TreeViewState::new().hover_row(4);
    open(&mut st, &["harbor", "juniper"]);
    let h = tree.height(&st);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&tree, r, &mut st);
    }

    c.note(f, look, "several, replacing: no boxes, the chosen rows washed");
    let tree = Tree::new(look, "Jobs", nodes(look))
        .selection(TreeSelection::Multiple)
        .choosing(TreeChoosing::Replace)
        .selected(["nightly-export", "sync-inventory"]);
    let mut st = TreeViewState::new();
    open(&mut st, &["harbor"]);
    let h = 5;
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&tree, r, &mut st);
    }
}

fn queries(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Queries");
    c.note(
        f,
        look,
        "\"in\" over the loaded nodes: each match under its ancestors, marked",
    );
    let tree = Tree::new(look, "Jobs", nodes(look)).query("in");
    let mut st = TreeViewState::new();
    let h = tree.height(&st);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&tree, r, &mut st);
    }

    c.note(f, look, "the app's search: each answer with its trail");
    let found = vec![
        (
            TreeNode::leaf("larkspur-index", "index-larkspur"),
            vec!["larkspur".to_string()],
        ),
        (
            TreeNode::leaf("archive-index", "index-2025"),
            vec!["archive".to_string(), "2025".to_string()],
        ),
    ];
    let tree = Tree::new(look, "Jobs", nodes(look))
        .query("index")
        .search(TreeSearch::Found(found));
    let mut st = TreeViewState::new();
    let h = tree.height(&st);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&tree, r, &mut st);
    }

    for (what, answer) in [
        ("still searching", TreeSearch::Searching),
        ("the search failed", TreeSearch::Failed),
    ] {
        c.note(f, look, what);
        let tree = Tree::new(look, "Jobs", nodes(look)).query("ledger").search(answer);
        let mut st = TreeViewState::new();
        if let Some(r) = c.take(f, 1) {
            f.render_stateful_widget(&tree, r, &mut st);
        }
    }
    c.note(f, look, "nothing matches");
    let tree = Tree::new(look, "Jobs", nodes(look)).query("ledger");
    let mut st = TreeViewState::new();
    let h = tree.height(&st);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&tree, r, &mut st);
    }
}

fn long(look: &Look) -> Vec<TreeNode> {
    let g = look.glyphs();
    vec![TreeNode::branch(
        "log",
        "Run log",
        [
            TreeNode::leaf("l1", "Run log of nightly-export on db1.example.org: run 1284").icon(g.clock),
            TreeNode::leaf("l2", "Run log of nightly-export on db1.example.org: run 1285").icon(g.clock),
        ],
    )]
}

fn editing(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Long labels, rename, moves");
    for (what, cut) in [("cut at the end", Cut::End), ("cut before the tail", Cut::Middle)] {
        c.note(f, look, what);
        let tree = Tree::new(look, "Logs", long(look))
            .cut(cut)
            .selection(TreeSelection::None);
        let mut st = TreeViewState::new();
        open(&mut st, &["log"]);
        if let Some(mut r) = c.take(f, 3) {
            r.width = r.width.min(40);
            f.render_stateful_widget(&tree, r, &mut st);
        }
    }

    c.note(f, look, "send-digest renamed to an existing name: refused");
    let tree = Tree::new(look, "Jobs", nodes(look)).renames(true);
    let mut st = TreeViewState::new();
    open(&mut st, &["juniper"]);
    st.refuse(
        "send-digest",
        "import-orders",
        "A job named import-orders is in juniper already.",
    );
    if let Some(r) = c.take(f, 7) {
        f.render_stateful_widget(&tree, r, &mut st);
    }

    c.note(f, look, "import-orders moved up with ',': said in the status line");
    let mut all = nodes(look);
    let tree = Tree::new(look, "Jobs", all.clone()).movable(true);
    let mut st = TreeViewState::new()
        .focused(TreeViewFocus::Row)
        .focus_on("import-orders");
    open(&mut st, &["juniper"]);
    if let sokkel_tui::TreeViewEvent::Move { id, into, index } = tree.handle(&mut st, KeyPress::new(Key::Char(','))) {
        sokkel_tui::move_tree_node(&mut all, &id, into.as_deref(), index);
    }
    let said = tree.tip(&st).map(|t| t.words).unwrap_or_default();
    let tree = Tree::new(look, "Jobs", all).movable(true);
    if let Some(r) = c.take(f, 4) {
        f.render_stateful_widget(&tree, r, &mut st);
    }
    c.note(f, look, &format!("status line: {said}"));
    c.y += 1;

    c.note(f, look, "the row menu open on web1.example.org");
    let tree = Tree::new(look, "Hosts", nodes(look)).actions(menu(look));
    let mut st = TreeViewState::new().focused(TreeViewFocus::Row).focus_on("web1");
    open(&mut st, &["hosts"]);
    tree.handle(&mut st, KeyPress::new(Key::Tab));
    tree.handle(&mut st, KeyPress::new(Key::Enter));
    if let Some(r) = c.take(f, 8) {
        f.render_stateful_widget(&tree, r, &mut st);
        let window = f.area();
        tree.render_menu(window, f.buffer_mut(), &st);
    }
}

/// One tree drawn, then a drag from `from` to `to` (cells inside it), then drawn again.
fn dragged(
    f: &mut Frame,
    look: &Look,
    c: &mut Column,
    tree: &Tree,
    st: &mut TreeViewState,
    from: (u16, u16),
    to: (u16, u16),
) {
    let h = tree.height(st);
    if let Some(r) = c.take(f, h) {
        let window = f.area();
        f.render_stateful_widget(tree, r, st);
        let cell = |(x, y): (u16, u16)| Position::new(r.x + x, r.y + y);
        tree.pointer(st, window, Pointer::new(PointerKind::Press, cell(from)));
        tree.pointer(st, window, Pointer::new(PointerKind::Drag, cell(to)));
        f.render_stateful_widget(tree, r, st);
        let said = tree.tip(st).map(|t| t.words).unwrap_or_default();
        c.note(f, look, &format!("status line: {said}"));
    }
}

fn drags(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Drags");
    c.note(
        f,
        look,
        "sync-inventory dragged by the pointer into juniper: the box round its row",
    );
    let tree = Tree::new(look, "Jobs", nodes(look)).movable(true);
    let mut st = TreeViewState::new();
    open(&mut st, &["harbor"]);
    dragged(f, look, c, &tree, &mut st, (12, 2), (12, 4));
    c.y += 1;
    c.note(f, look, "nightly-export over hosts' indent: the line before it");
    let mut st = TreeViewState::new();
    open(&mut st, &["harbor"]);
    dragged(f, look, c, &tree, &mut st, (12, 1), (1, 7));
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let y0 = area.y + 1;
    let wide = area.width >= 100;
    let col = if wide { (area.width - 6) / 2 } else { area.width - 4 };
    let w = col.min(56);
    type Part = fn(&mut Frame, &Look, &mut Column);
    let first: [Part; 3] = [single, multiple, drags];
    let second: [Part; 2] = [queries, editing];
    let mut left = Column { x: x0, y: y0, w };
    for s in first {
        s(f, look, &mut left);
    }
    let mut right = if wide {
        Column {
            x: x0 + col + 2,
            y: y0,
            w,
        }
    } else {
        Column {
            x: x0,
            y: left.y + 1,
            w,
        }
    };
    for s in second {
        s(f, look, &mut right);
    }
}

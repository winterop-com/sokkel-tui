//! The content sheet: the markdown view, the JSON tree, a thread of letters, item cards in a
//! sortable grid, a sortable grid moved by its grips with a card carried out of it, task cards and
//! a board item panel.

use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::Style,
};
use sokkel_tui::{
    ActivityEvent, BoardItemPanel, CardFocus, CardStatus, ChecklistStep, ItemCard, JsonTree, JsonTreeState, Key,
    KeyPress, Letter, Look, MarkdownState, MarkdownTree, MarkdownView, MentionPerson, Meter, Pointer, PointerKind,
    SortHandle, SortState, SortableGrid, Status, TaskAction, TaskCard, TaskState, TextRole,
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

const NOTE: &str = "# nightly-export

The export runs at **02:00** on `harbor.example.org` and writes to the *juniper* bucket. \
See [the runbook](https://docs.example.org/runbook), [[Runbook#Retries]] or [[Exports#Retries]].

> [!warning] Retries
> A failed run is retried twice, then @grace is paged. #oncall

- [x] Move the cron to UTC, @ada
- [ ] Add ==larkspur== to the targets
- Ask @linus about the quota[^1]

| Job | Owner | Last run |
|---|---|---|
| nightly-export | ada | 02:00 |
| sync-inventory | grace | 02:15 |

```bash
# run it by hand
curl -X POST https://harbor.example.org/jobs/nightly-export/run --data '{\"retries\": 2}'
```

> Keep the export small: margaret reads it on her phone.

[^1]: Raised in the harbor review.
";

/// The markdown view, a link focused, mentions of grace and linus and the reader's own (ada):
/// the rows it took.
fn markdown(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    heading(f, look, x, y0, "Markdown view");
    let tree = MarkdownTree::parse(NOTE);
    let people = [
        MentionPerson::new("u1", "ada lovelace", "ada"),
        MentionPerson::new("u2", "grace hopper", "grace"),
        MentionPerson::new("u3", "linus t", "linus"),
    ];
    let view = MarkdownView::new(look, &tree)
        .missing_notes(["Exports"])
        .link_label(|target, heading| (target == "Runbook").then(|| format!("Runbook: {}", heading.unwrap_or("all"))))
        .mentions(people.clone(), Some("u1"), true);
    let mut st = MarkdownState::new();
    st.area = Rect::new(x, y0 + 2, w, 40);
    view.handle(&mut st, KeyPress::new(Key::Tab));
    let h = view.height(&st, w);
    let area = Rect::new(x, y0 + 2, w, h).intersection(f.area());
    f.render_stateful_widget(&view, area, &mut st);
    // The reader's own mention with keyboard focus, beside one at rest.
    let y = y0 + 2 + h + 1;
    note(f, look, x, y, "the reader's own mention focused, then at rest:");
    let line = MarkdownTree::parse("Over to @ada, then back to @ada.\n");
    let mine = MarkdownView::new(look, &line).mentions(people, Some("u1"), true);
    let mut st = MarkdownState::new();
    st.area = Rect::new(x, y + 1, w, 1);
    mine.handle(&mut st, KeyPress::new(Key::Tab));
    let area = Rect::new(x, y + 1, w, 1).intersection(f.area());
    f.render_stateful_widget(&mine, area, &mut st);
    // Allowed HTML in markdown's own looks, and a part marked in a sentence drawn under it.
    let y = y + 3;
    note(f, look, x, y, "allowed HTML, a part marked in a sentence:");
    let html = MarkdownTree::parse(HTML);
    let quota = Meter::new(look, "juniper quota", 72.0).bounds(Some(60.0), Some(85.0));
    let view = MarkdownView::new(look, &html)
        .allow_html(true)
        .part("quota", quota.height());
    let mut st = MarkdownState::new();
    let hh = view.height(&st, w);
    st.area = Rect::new(x, y + 1, w, hh);
    let area = st.area.intersection(f.area());
    f.render_stateful_widget(&view, area, &mut st);
    for (_, r) in view.slots(&st) {
        if r.bottom() <= f.area().bottom() {
            f.render_widget(quota.clone(), r);
        }
    }
    h + 5 + 3 + hh
}

const HTML: &str = "The <b>juniper</b> quota <!-- part:quota --> is <mark>near its limit</mark>.<br>\
Ask <i>grace</i> before the next run. <script>track()</script>

<style>p { color: red }</style>

<blockquote>Keep the export small.</blockquote>

<table><tr><th>Job</th><th>Done</th></tr><tr><td>nightly-export</td><td><input type=\"checkbox\" checked></td></tr>\
<tr><td>sync-inventory</td><td><input type=\"checkbox\"></td></tr></table>
";

fn run_value() -> serde_json::Value {
    serde_json::json!({
        "job": "nightly-export",
        "run": 4182,
        "ok": true,
        "host": "harbor.example.org",
        "error": null,
        "retries": {"max": 2, "used": 0},
        "owner": {"name": "ada", "teams": ["harbor", "ops"]},
        "targets": ["juniper", "larkspur", "harbor", "juniper-eu", "larkspur-eu", "harbor-eu", "juniper-us", "larkspur-us", "harbor-us", "juniper-ap"]
    })
}

/// The JSON tree: a node focused, a list past its limit, a node folded below the depth.
fn json(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    heading(f, look, x, y0, "JSON tree");
    let value = run_value();
    let tree = JsonTree::new(look, &value).limit(8).surface("background");
    let mut st = JsonTreeState::new();
    st.area = Rect::new(x, y0 + 2, w, 30);
    for _ in 0..4 {
        tree.handle(&mut st, KeyPress::new(Key::Tab));
    }
    let h = tree.height(&st, w);
    st.hover = Some(6);
    let area = Rect::new(x, y0 + 2, w, h).intersection(f.area());
    f.render_stateful_widget(&tree, area, &mut st);
    note(f, look, x, y0 + 2 + h, "focus on teams, folded below the depth");
    h + 3
}

/// A thread of letters: two folded, the head of the second focused, the latest open and fixed.
fn letters(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    heading(f, look, x, y0, "Letter");
    let mut y = y0 + 2;
    let thread = [
        Letter::new(look, "ada", "Mon 09:12")
            .snippet("The export missed larkspur again last night, logs attached.")
            .attached(true),
        Letter::new(look, "linus", "Mon 10:40")
            .snippet("I raised the quota on juniper, can you try again?")
            .focused(true),
        Letter::new(look, "grace", "Mon 11:05")
            .address("grace@example.org")
            .to(["me", "linus", "margaret"])
            .foldable(false)
            .body([
                "It ran clean this morning: all five targets in 41 minutes.",
                "I will keep an eye on it through the week.",
            ]),
    ];
    for l in &thread {
        let h = l.height(w);
        f.render_widget(l, Rect::new(x, y, w, h).intersection(f.area()));
        y += h;
    }
    y - y0
}

/// Item cards in a sortable grid, the second focused.
fn cards(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    heading(f, look, x, y0, "Item card in a sortable grid");
    let glyphs = look.glyphs();
    let cards = [
        ItemCard::new(look, "harbor")
            .icon(glyphs.search)
            .code("proj/harbor")
            .status([
                CardStatus::State(Status::of("running")),
                CardStatus::Words("3 jobs".into()),
            ])
            .description("The warehouse exports and their nightly checks.")
            .facts([("Owner", "ada"), ("Runs", "1,200")])
            .menu(true)
            .control(true)
            .focus(CardFocus::Menu, true),
        ItemCard::new(look, "juniper")
            .description("Inventory sync for the juniper stores.")
            .facts([("Owner", "grace"), ("Runs", "312")])
            .selected(true)
            .control(true),
        ItemCard::coded(look, "larkspur-eu")
            .status([CardStatus::State(Status::of("failed"))])
            .control(true)
            .hovered(true, false),
    ];
    let labels = ["harbor", "juniper", "larkspur-eu"];
    let grid_probe = SortableGrid::new(look, labels, 1);
    let cols = grid_probe.columns(w);
    let cell_w = (w.saturating_sub(2) + 1) / cols as u16 - 1;
    let grid = SortableGrid::new(look, labels, 1).heights(cards.iter().map(|c| c.height(cell_w)));
    let mut st = SortState::new().focused(true);
    grid.handle(&mut st, KeyPress::new(Key::Tab));
    let area = Rect::new(x.saturating_sub(1), y0 + 2, w + 2, grid.height(w + 2)).intersection(f.area());
    for cell in grid.cells(area, &st) {
        f.render_widget(&cards[cell.index], cell.area);
    }
    f.render_stateful_widget(&grid, area, &mut st);
    let y = y0 + 2 + area.height;
    note(f, look, x, y, &grid.tip(&st).unwrap_or_default());
    area.height + 3
}

/// A sortable grid moved by its grips (`handle` grip): focus on the second grip; then the third card
/// pressed by its grip and dragged out of the grid to a target of its kind, faint in its place.
fn grips(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    heading(f, look, x, y0, "Sortable grid by its grips, a card carried out");
    let labels = ["harbor", "juniper", "larkspur"];
    let grid = SortableGrid::new(look, labels, 1)
        .heights([3, 3, 3])
        .handle_by(SortHandle::Grip)
        .kind("project");
    let h = grid.height(w + 2);
    let text = Style::new().fg(look.token("foreground"));
    let mut y = y0 + 2;
    let draw = |f: &mut Frame, st: &mut SortState, y: u16| -> Rect {
        let area = Rect::new(x.saturating_sub(1), y, w + 2, h).intersection(f.area());
        for cell in grid.cells(area, st) {
            let r = cell.area;
            if r.height > 1 && r.y + 1 < f.area().bottom() {
                f.buffer_mut()
                    .set_stringn(r.x + 1, r.y + 1, labels[cell.index], r.width as usize - 4, text);
            }
        }
        f.render_stateful_widget(&grid, area, st);
        area
    };
    let mut st = SortState::new().focused(true);
    grid.handle(&mut st, KeyPress::new(Key::Tab));
    draw(f, &mut st, y);
    note(f, look, x, y + h, &grid.tip(&st).unwrap_or_default());
    y += h + 2;
    // The third pressed by its grip and dragged below the grid: carried out.
    let mut out = SortState::new();
    let area = Rect::new(x.saturating_sub(1), y, w + 2, h).intersection(f.area());
    out.area = area;
    if let Some(g) = grid.cells(area, &out).get(2).and_then(|c| c.grip) {
        let _ = grid.pointer(&mut out, Pointer::new(PointerKind::Press, g.as_position()));
        let below = Position::new(g.x, area.bottom() + 3);
        let _ = grid.pointer(&mut out, Pointer::new(PointerKind::Drag, below));
        let _ = grid.pointer(&mut out, Pointer::new(PointerKind::Drag, below));
    }
    draw(f, &mut out, y);
    note(
        f,
        look,
        x,
        y + h,
        &format!("carried out: {}", grid.tip(&out).unwrap_or_default()),
    );
    y += h + 1;
    y - y0
}

/// Task cards: one under way with an action focused, one done and chosen, one waiting, one
/// given up on: each state its status chip.
fn tasks(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    heading(f, look, x, y0, "Task card");
    let mut y = y0 + 2;
    let glyphs = look.glyphs();
    let list = [
        TaskCard::new(look, "Investigate")
            .code("T-118")
            .state(TaskState::Executing)
            .elapsed(247_000)
            .from(glyphs.status_dot, "ada")
            .to(glyphs.search, "nightly-export")
            .facts([("Host", "harbor.example.org"), ("Try", "2 of 3")])
            .actions([
                TaskAction::new("Pause"),
                TaskAction::new("Report").primary(),
                TaskAction::new("Cancel")
                    .destructive()
                    .confirm("Cancel the investigation?", Some("Its notes are kept.")),
            ])
            .focus(Some(1)),
        TaskCard::new(look, "Report")
            .code("T-117")
            .state(TaskState::Done)
            .elapsed(3_847_000)
            .from(glyphs.status_dot, "grace")
            .to(glyphs.search, "sync-inventory")
            .selected(true),
        TaskCard::new(look, "Follow").code("T-119").state(TaskState::Pending),
        TaskCard::new(look, "Investigate")
            .code("T-116")
            .state(TaskState::Failed)
            .elapsed(48_000),
    ];
    for c in &list {
        let h = c.height(w);
        f.render_widget(c, Rect::new(x, y, w, h).intersection(f.area()));
        y += h + 1;
    }
    y - y0
}

/// The board item panel: every section, a step focused.
fn panel(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    heading(f, look, x, y0, "Board item panel");
    let p = BoardItemPanel::new(look, "Move the nightly export to UTC")
        .code("HRB-142")
        .state("In progress", Some(look.glyphs().status_dot))
        .labels(["harbor", "ops"])
        .description("The export runs at 02:00 local time and misses the larkspur window twice a year.")
        .fields([("Project", Some("harbor")), ("Assignee", Some("ada")), ("Due", None)])
        .checklist([
            ChecklistStep::new("Change the cron to UTC", true),
            ChecklistStep::new("Tell margaret about the new time", true),
            ChecklistStep::new("Watch the first run", false),
            ChecklistStep::new("Close the alert", false),
        ])
        .editable(true)
        .focus(Some(2))
        .activity([
            ActivityEvent::new("Created by grace", "Mon 09:00"),
            ActivityEvent::new("Moved to In progress", "Mon 10:12").detail("by ada"),
        ]);
    let h = p.height(w);
    f.render_widget(&p, Rect::new(x, y0 + 2, w, h).intersection(f.area()));
    h + 2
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
    if wide {
        let x1 = x0 + col + 2;
        let mut l = y0;
        l += markdown(f, look, x0, l, col) + 1;
        l += json(f, look, x0, l, col) + 1;
        panel(f, look, x0, l, col);
        let mut r = y0;
        r += letters(f, look, x1, r, col) + 1;
        r += cards(f, look, x1, r, col) + 1;
        r += grips(f, look, x1, r, col) + 1;
        tasks(f, look, x1, r, col);
    } else {
        let mut y = y0;
        y += markdown(f, look, x0, y, col) + 1;
        y += json(f, look, x0, y, col) + 1;
        y += letters(f, look, x0, y, col) + 1;
        y += cards(f, look, x0, y, col) + 1;
        y += grips(f, look, x0, y, col) + 1;
        y += tasks(f, look, x0, y, col) + 1;
        panel(f, look, x0, y, col);
    }
}

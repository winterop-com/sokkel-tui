//! The values sheet: the preview parts that hold or take a value (the meter in each tone, the rating
//! shown and chosen) and the notification inbox.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    InboxState, Key, KeyPress, Look, Meter, Notice, NotificationInbox, Optimum, Rating, StatusTone, TagsField,
    TagsState, TextRole,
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

/// The meters, one under the other in a column `w` wide: the rows it took.
fn meters(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Meter");
    y += 2;
    let bounded = |label: &str, v: f64| Meter::new(look, label.to_string(), v).bounds(Some(60.0), Some(85.0));
    let rows: Vec<(&str, Meter)> = vec![
        ("no bounds", Meter::new(look, "harbor disk", 42.0)),
        ("good", bounded("juniper quota", 38.0)),
        ("warning", bounded("larkspur quota", 72.0)),
        ("critical", bounded("harbor quota", 93.0)),
        (
            "optimum high, the app's words",
            Meter::new(look, "rebuild-index cache left", 18.0)
                .range(0.0, 64.0)
                .bounds(Some(16.0), Some(32.0))
                .optimum(Optimum::High)
                .value_words("18 of 64 GB"),
        ),
    ];
    for (what, m) in rows {
        note(f, look, x, y, what);
        y += 1;
        let h = m.height();
        if y + h <= f.area().bottom() {
            f.render_widget(m, Rect::new(x, y, w, h));
        }
        y += h + 1;
    }
    y - y0
}

/// The ratings: shown whole and in fractions, chosen at rest, focused, under the pointer and off.
fn ratings(f: &mut Frame, look: &Look, x: u16, y0: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Rating");
    y += 2;
    let rows: Vec<(String, Rating)> = vec![
        ("shown, 4".into(), Rating::new(look, "nightly-export", 4.0)),
        {
            let r = Rating::new(look, "sync-inventory", 3.6);
            (format!("shown, {}", r.rated()), r)
        },
        (
            "a choice of 10, 7".into(),
            Rating::new(look, "send-digest", 7.0).max(10).choice(true),
        ),
        {
            let r = Rating::new(look, "rebuild-index", 2.0).choice(true).focused(true);
            (format!("focus: {}", r.tip().unwrap_or_default()), r)
        },
        (
            "pointer over the fourth".into(),
            Rating::new(look, "import-orders", 1.0).choice(true).hovered(Some(4)),
        ),
        (
            "disabled".into(),
            Rating::new(look, "import-orders", 3.0).choice(true).disabled(true),
        ),
    ];
    for (what, r) in rows {
        let w = r.width();
        if y < f.area().bottom() {
            // The rating stands a column in, so the focus ring before the first star has its cell.
            f.render_widget(r, Rect::new(x + 1, y, w, 1));
        }
        note(f, look, x + 1 + w + 2, y, &what);
        y += 2;
    }
    y - y0
}

/// The tags fields, in a column `w` wide: at rest, empty, typing with the suggestions open (drawn
/// last), a duplicate refused, and disabled. The rows it took.
fn tags(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Tags field");
    y += 2;
    let projects = ["harbor", "juniper", "larkspur"];
    let jobs = [
        "nightly-export",
        "sync-inventory",
        "rebuild-index",
        "send-digest",
        "import-orders",
    ];
    let field = |label: &str, tags: &[&str]| {
        TagsField::new(look, label.to_string(), tags.iter().copied())
            .suggestions(jobs)
            .placeholder("Add a job")
    };
    let mut typed = TagsState::new().focused(true);
    typed.set_input("in");
    field("Jobs", &["send-digest"]).handle(&mut typed, KeyPress::new(Key::Down));
    let mut refused = TagsState::new().focused(true);
    refused.set_input("harbor");
    let refusing = TagsField::new(look, "Projects", projects).max(4);
    refusing.handle(&mut refused, KeyPress::new(Key::Enter));
    let rows = vec![
        (
            "rest",
            field("Jobs", &["nightly-export", "send-digest"]),
            TagsState::new(),
        ),
        ("empty, its placeholder", field("Jobs", &[]), TagsState::new()),
        (
            "focus, typing: the first marked",
            field("Jobs", &["send-digest"]),
            typed,
        ),
        ("a duplicate refused", refusing, refused),
        (
            "disabled",
            field("Jobs", &["nightly-export"]).disabled(true),
            TagsState::new(),
        ),
    ];
    let mut open = None;
    for (k, (what, t, mut st)) in rows.into_iter().enumerate() {
        note(f, look, x, y, what);
        y += 1;
        let h = t.height(w);
        if y + h <= f.area().bottom() {
            f.render_stateful_widget(&t, Rect::new(x + 1, y, w, h), &mut st);
        }
        y += h + 1;
        if k == 2 {
            // Room under it for the suggestions it opens.
            y += t.list(&st).map_or(0, |l| l.area(f.area()).height);
            open = Some((t, st));
        }
    }
    // The suggestions are a layer: drawn after what lies under them.
    if let Some((t, st)) = &open
        && let Some(list) = t.list(st)
    {
        let area = list.area(f.area());
        f.render_widget(list, area);
    }
    y - y0
}

fn notices() -> Vec<Notice> {
    vec![
        Notice::new("n1", "nightly-export failed", "2 min ago")
            .line("Exit code 2 on harbor.example.org")
            .tone(StatusTone::Critical)
            .unread(true),
        Notice::new("n2", "grace mentioned you", "14 min ago")
            .line("On sync-inventory: can you look at the retries?")
            .unread(true),
        Notice::new("n3", "rebuild-index is slow", "1 h ago")
            .line("Took 41 min, against 12 on average")
            .tone(StatusTone::Warning),
        Notice::new("n4", "send-digest finished", "Yesterday").tone(StatusTone::Good),
    ]
}

/// The notification inbox: the bell with and without unread, the panel open with keyboard focus on
/// a notice, and the empty panel. The rows it took.
fn inbox(f: &mut Frame, look: &Look, x: u16, y0: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Notification inbox");
    y += 2;
    let full = NotificationInbox::new(look, notices()).mark_all_read(true);
    let read = NotificationInbox::new(look, notices().into_iter().map(|n| n.unread(false)));
    let bells = [("2 unread", &full), ("none unread", &read)];
    let mut bx = x + 1;
    for (what, b) in bells {
        let w = b.bell_width();
        let mut st = InboxState::default();
        f.render_stateful_widget(b, Rect::new(bx, y, w, 1), &mut st);
        note(f, look, bx + w + 1, y, what);
        bx += w + 1 + what.len() as u16 + 4;
    }
    y += 2;

    // Open, keyboard focus moved to the second notice.
    note(f, look, x, y, "open, focus on the second notice");
    y += 1;
    let anchor = Rect::new(x + 1, y, full.bell_width(), 1);
    let mut st = InboxState::default();
    full.handle(&mut st, KeyPress::new(Key::Enter));
    full.handle(&mut st, KeyPress::new(Key::Down));
    f.render_stateful_widget(&full, anchor, &mut st);
    let window = Rect::new(x, f.area().y, 42.min(f.area().right() - x), f.area().height);
    let panel = full.panel_area(window, anchor);
    full.render_panel(window, anchor, f.buffer_mut(), &mut st);
    y = panel.bottom() + 1;

    note(f, look, x, y, "empty");
    y += 1;
    let empty = NotificationInbox::new(look, Vec::new());
    let anchor = Rect::new(x + 1, y, empty.bell_width(), 1);
    let mut st = InboxState::default();
    empty.handle(&mut st, KeyPress::new(Key::Enter));
    f.render_stateful_widget(&empty, anchor, &mut st);
    let panel = empty.panel_area(window, anchor);
    empty.render_panel(window, anchor, f.buffer_mut(), &mut st);
    panel.bottom() - y0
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
    let left = meters(f, look, x0, y0, col.min(48));
    if wide {
        inbox(f, look, x0, y0 + left + 1);
        let r = ratings(f, look, x0 + col + 2, y0);
        tags(f, look, x0 + col + 2, y0 + r + 1, col.min(48) - 2);
    } else {
        let r = ratings(f, look, x0, y0 + left + 1);
        let t = tags(f, look, x0, y0 + left + 1 + r + 1, col.min(48) - 2);
        inbox(f, look, x0, y0 + left + 1 + r + 1 + t + 1);
    }
}

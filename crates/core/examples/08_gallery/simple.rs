//! The simple sheet: the badge, the chip, the group label, the stat, the unfoldable, the choice
//! list, the description list, the issue count, the API link and the problem, in their variants and
//! states.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    ApiLink, ApiPart, Badge, BadgeVariant, Button, ButtonSize, ButtonVariant, Chip, ChipFace, ChipHue, ChipPart,
    ChipSize, ChipTone, ChoiceList, ChoiceOption, DescriptionItem, DescriptionList, Direction, GroupLabel, IconPlace,
    IssueCount, IssueCountState, IssueEntry, Item, Key, KeyPress, Kind, ListLayout, Look, MenuState, PopupRow, Problem,
    ProblemTone, Stat, StatSize, StatVariant, TermWidth, TextRole, Unfoldable,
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

/// Lays out pieces `w` wide left to right from `x0`, a note over each, wrapping at the sheet's
/// width: the place of each piece, and the row after the last.
struct Flow {
    x0: u16,
    x: u16,
    y: u16,
    right: u16,
    gap: u16,
}

impl Flow {
    fn new(x0: u16, y: u16, right: u16) -> Flow {
        Flow {
            x0,
            x: x0,
            y,
            right,
            gap: 3,
        }
    }

    /// The place for a piece `w` wide whose note is `label`: the note row is `y`, the piece `y + 1`.
    fn next(&mut self, w: u16, label: &str) -> (u16, u16) {
        let w = w.max(label.len() as u16);
        if self.x > self.x0 && self.x + w > self.right {
            self.x = self.x0;
            self.y += 3;
        }
        let at = (self.x, self.y);
        self.x += w + self.gap;
        at
    }

    fn end(&self) -> u16 {
        self.y + 3
    }
}

fn badges(f: &mut Frame, look: &Look, x0: u16, y: u16) -> u16 {
    heading(f, look, x0, y, "Badge");
    let right = f.area().right() - 2;
    let mut flow = Flow::new(x0 + 1, y + 2, right);
    let variants = [
        BadgeVariant::Default,
        BadgeVariant::Secondary,
        BadgeVariant::Destructive,
        BadgeVariant::Outline,
        BadgeVariant::Ghost,
        BadgeVariant::Link,
    ];
    for v in variants {
        let b = Badge::new(look, "v2.4.1").variant(v);
        let (x, y) = flow.next(b.width(), v.key());
        note(f, look, x, y, v.key());
        f.render_widget(&b, Rect::new(x, y + 1, b.width(), 1));
    }
    for kind in Kind::ALL {
        let b = Badge::new(look, "harbor").kind(kind);
        let label = format!("kind {}", kind.key());
        let (x, y) = flow.next(b.width(), &label);
        note(f, look, x, y, &label);
        f.render_widget(&b, Rect::new(x, y + 1, b.width(), 1));
    }
    let named = Badge::new(look, "sync-inventory").kind(Kind::of("sync-inventory"));
    let (x, y) = flow.next(named.width(), "kind of its name");
    note(f, look, x, y, "kind of its name");
    f.render_widget(&named, Rect::new(x, y + 1, named.width(), 1));
    let more: Vec<(&str, Badge)> = vec![
        (
            "icon",
            Badge::new(look, "3 failed")
                .variant(BadgeVariant::Destructive)
                .icon(look.glyphs().issue_critical, IconPlace::Start),
        ),
        (
            "link, focus",
            Badge::new(look, "run 1184")
                .variant(BadgeVariant::Link)
                .link(true)
                .focused(true),
        ),
        (
            "link, hover",
            Badge::new(look, "run 1184").variant(BadgeVariant::Link).hovered(true),
        ),
        (
            "ghost, hover",
            Badge::new(look, "draft").variant(BadgeVariant::Ghost).hovered(true),
        ),
    ];
    for (label, b) in more {
        let (x, y) = flow.next(b.width(), label);
        note(f, look, x, y, label);
        f.render_widget(&b, Rect::new(x, y + 1, b.width(), 1));
    }
    flow.end()
}

fn chips(f: &mut Frame, look: &Look, x0: u16, y: u16) -> u16 {
    heading(f, look, x0, y, "Chip");
    let right = f.area().right() - 2;
    let mut flow = Flow::new(x0 + 1, y + 2, right);
    let tones = [
        ChipTone::Neutral,
        ChipTone::Good,
        ChipTone::Critical,
        ChipTone::Warning,
        ChipTone::Info,
        ChipTone::Outline,
        ChipTone::Absent,
    ];
    for tone in tones {
        let words = if tone == ChipTone::Absent { "no owner" } else { "harbor" };
        let c = Chip::new(look, words).tone(tone);
        let (x, y) = flow.next(c.width(), tone.key());
        note(f, look, x, y, tone.key());
        f.render_widget(&c, Rect::new(x, y + 1, c.width(), 1));
    }
    let hues: Vec<ChipHue> = (1..=5)
        .map(ChipHue::Chart)
        .chain(Kind::ALL.iter().copied().map(ChipHue::Kind))
        .collect();
    for hue in hues {
        let c = Chip::new(look, "larkspur").hue(hue);
        let k = hue.key();
        let (x, y) = flow.next(c.width(), &k);
        note(f, look, x, y, &k);
        f.render_widget(&c, Rect::new(x, y + 1, c.width(), 1));
    }
    let more: Vec<(&str, Chip)> = vec![
        (
            "toggle, selected",
            Chip::new(look, "juniper").face(ChipFace::Button).selected(true),
        ),
        (
            "good, selected",
            Chip::new(look, "succeeded")
                .tone(ChipTone::Good)
                .face(ChipFace::Button)
                .selected(true),
        ),
        (
            "focus",
            Chip::new(look, "harbor")
                .face(ChipFace::Button)
                .focused(Some(ChipPart::Face)),
        ),
        (
            "hover",
            Chip::new(look, "harbor")
                .face(ChipFace::Button)
                .hovered(Some(ChipPart::Face)),
        ),
        ("menu", Chip::new(look, "ada").face(ChipFace::Menu)),
        (
            "external link",
            Chip::new(look, "docs").face(ChipFace::Link { external: true }),
        ),
        ("remove", Chip::new(look, "send-digest").removable(true)),
        (
            "remove, focus",
            Chip::new(look, "send-digest")
                .removable(true)
                .focused(Some(ChipPart::Remove)),
        ),
        (
            "remove, hover",
            Chip::new(look, "send-digest")
                .tone(ChipTone::Info)
                .removable(true)
                .hovered(Some(ChipPart::Remove)),
        ),
        ("md, mono", Chip::new(look, "job-7f3a").size(ChipSize::Md).mono(true)),
        (
            "icon",
            Chip::new(look, "grace")
                .tone(ChipTone::Outline)
                .icon(look.glyphs().status_dot),
        ),
    ];
    for (label, c) in more {
        let (x, y) = flow.next(c.width(), label);
        note(f, look, x, y, label);
        f.render_widget(&c, Rect::new(x, y + 1, c.width(), 1));
    }
    // A menu's trigger with its menu open under it, the chip holding it.
    let y = flow.end();
    note(f, look, x0 + 1, y, "menu, open: the chip's own dropdown menu");
    let c = Chip::new(look, "ada")
        .menu([
            PopupRow::Item(Item::new("Assign to grace")),
            PopupRow::Item(Item::new("Assign to linus")),
            PopupRow::Separator,
            PopupRow::Item(Item::new("Unassign").destructive()),
        ])
        .focused(Some(ChipPart::Face));
    let at = Rect::new(x0 + 1, y + 1, c.width(), 1);
    f.render_widget(&c, at);
    let mut open = MenuState::default();
    c.menu_key(&mut open, KeyPress::new(Key::Down));
    c.menu_key(&mut open, KeyPress::new(Key::Down));
    c.render_menu(f.area(), at, f.buffer_mut(), &open);
    y + 2 + 6 + 1
}

fn group_labels(f: &mut Frame, look: &Look, x0: u16, y: u16) -> u16 {
    heading(f, look, x0, y, "Group label");
    let mut x = x0 + 1;
    for words in ["Jobs", "Recent runs", "Projects"] {
        let g = GroupLabel::new(look, words);
        f.render_widget(&g, Rect::new(x, y + 2, g.width(), 1));
        x += g.width() + 4;
    }
    y + 4
}

fn stats(f: &mut Frame, look: &Look, x0: u16, y0: u16) -> u16 {
    heading(f, look, x0, y0, "Stat");
    let area = f.area();
    let w = 24u16;
    let per = ((area.width - x0 - 2) / (w + 2)).max(1);
    let place = |k: u16, top: u16| (x0 + 1 + (k % per) * (w + 2), top);
    let plain = [
        Stat::new(look, "Runs today", "1,284").change("+12%").good(true),
        Stat::new(look, "Failure rate", "2.1")
            .unit("%")
            .change("+0.4%")
            .good(false)
            .note("vs last week"),
        Stat::new(look, "Median duration", "41")
            .unit("s")
            .change("-3s")
            .dot("status-running")
            .trend([42.0, 44.0, 47.0, 43.0, 41.0, 45.0, 40.0, 38.0, 41.0]),
        Stat::new(look, "Queued", "7").size(StatSize::Lg).dot("status-queued"),
        Stat::new(look, "Retries", "4")
            .change("0")
            .direction(Direction::Flat)
            .note("flat: the arrow across"),
        Stat::new(look, "Disk free", "61")
            .unit("%")
            .change("\u{2212}4%")
            .good(false)
            .note("a minus sign: down"),
        Stat::new(look, "Backlog", "12")
            .change("(3)")
            .direction(Direction::Down)
            .good(true)
            .note("down as the app says"),
    ];
    let mut y = y0 + 2;
    let mut bottom = y;
    let mut row_h = 0;
    for (k, s) in plain.iter().enumerate() {
        let (x, _) = place(k as u16, y);
        if (k as u16).is_multiple_of(per) && k > 0 {
            y += row_h + 1;
            row_h = 0;
        }
        let h = s.height(w);
        f.render_widget(s, Rect::new(x, y, w, h));
        row_h = row_h.max(h);
        bottom = y + row_h;
    }
    y = bottom + 1;
    note(f, look, x0 + 1, y, "tiles: rest, emphasis, focus, hover");
    y += 1;
    let tiles = [
        Stat::new(look, "Failed runs", "3")
            .variant(StatVariant::Tile)
            .dot("status-failed")
            .note("in the last 24 hours"),
        Stat::new(look, "Failed runs", "3")
            .variant(StatVariant::Tile)
            .dot("status-failed")
            .emphasis(true)
            .change("+2")
            .good(false),
        Stat::new(look, "Succeeded", "1,281")
            .variant(StatVariant::Tile)
            .dot("status-succeeded")
            .pressable(true)
            .focused(true),
        Stat::new(look, "Sent", "96")
            .variant(StatVariant::Tile)
            .pressable(true)
            .hovered(true)
            .trend([3.0, 5.0, 4.0, 8.0, 9.0, 7.0, 12.0]),
    ];
    let mut row_h = 0;
    for (k, s) in tiles.iter().enumerate() {
        let (x, _) = place(k as u16, y);
        if (k as u16).is_multiple_of(per) && k > 0 {
            y += row_h + 1;
            row_h = 0;
        }
        let h = s.height(w);
        f.render_widget(s, Rect::new(x, y, w, h));
        row_h = row_h.max(h);
        bottom = y + row_h;
    }
    bottom + 1
}

fn unfoldables(f: &mut Frame, look: &Look, x0: u16, y0: u16, w: u16) -> u16 {
    heading(f, look, x0, y0, "Unfoldable");
    let mut y = y0 + 2;
    let facts = DescriptionList::new(
        look,
        [
            DescriptionItem::new("Host", "harbor.example.org").code(),
            DescriptionItem::new("Owner", "ada"),
        ],
    )
    .term_width(TermWidth::Px(56.0));
    let rows: Vec<(&str, Unfoldable)> = vec![
        (
            "shut, a summary and an aside",
            Unfoldable::new(look, "Schedule")
                .summary("Every night at 02:00, the host's time")
                .aside("2 rules")
                .content_rows(2),
        ),
        (
            "open, focus",
            Unfoldable::new(look, "Where it runs")
                .open(true)
                .aside("1 host")
                .content_rows(facts.height(w.saturating_sub(3)))
                .focused(true),
        ),
        (
            "hover",
            Unfoldable::new(look, "Retries")
                .summary("Three, a minute apart")
                .hovered(true),
        ),
        (
            "forced, as a filter holds it",
            Unfoldable::new(look, "Notifications").forced(true).content_rows(1),
        ),
        (
            "static: nothing to unfold",
            Unfoldable::new(look, "Labels").fixed().aside("none"),
        ),
    ];
    for (what, u) in rows {
        note(f, look, x0 + 1, y, what);
        y += 1;
        let h = u.height(w);
        let r = Rect::new(x0, y, w, h);
        f.render_widget(&u, r);
        if let Some(c) = u.content_area(r) {
            if what.starts_with("open") {
                f.render_widget(&facts, c);
            } else {
                let s = TextRole::Body.style(look).fg(look.token("foreground"));
                f.buffer_mut()
                    .set_stringn(c.x, c.y, "Email ada on failure", c.width as usize, s);
            }
        }
        y += h + 1;
    }
    y
}

fn choices(f: &mut Frame, look: &Look, x0: u16, y0: u16, w: u16) -> u16 {
    heading(f, look, x0, y0, "Choice list");
    let mut y = y0 + 2;
    let options = || {
        [
            ChoiceOption::new("now", "Run now").description("Starts a run of nightly-export at once."),
            ChoiceOption::new("next", "At the next slot").description("Waits for 02:00, the schedule's time."),
            ChoiceOption::new("never", "Do not run"),
        ]
    };
    let focused = ChoiceList::new(look, options())
        .value(Some("next"))
        .label("When")
        .focused(true);
    note(
        f,
        look,
        x0 + 1,
        y,
        &format!("chosen, focus: {}", focused.tip().unwrap_or_default()),
    );
    y += 1;
    f.render_widget(&focused, Rect::new(x0, y, w, focused.height()));
    y += focused.height() + 1;
    let hover = ChoiceList::new(look, options()).hovered(Some(2));
    note(f, look, x0 + 1, y, "none chosen, the pointer over the last");
    y += 1;
    f.render_widget(&hover, Rect::new(x0, y, w, hover.height()));
    y + hover.height() + 1
}

fn descriptions(f: &mut Frame, look: &Look, x0: u16, y0: u16, w: u16) -> u16 {
    heading(f, look, x0, y0, "Description list");
    let mut y = y0 + 2;
    let items = || {
        vec![
            DescriptionItem::new("State", "failed"),
            DescriptionItem::new("Duration", "4m 12s").numeric(),
            DescriptionItem::new("Started by", "the schedule, on behalf of margaret"),
            DescriptionItem::missing("Retried"),
            DescriptionItem::new("Base address", "https://api.example.org/v2/jobs/nightly-export")
                .code()
                .wide(),
        ]
    };
    let lists = vec![
        ("side by side", DescriptionList::new(look, items())),
        (
            "stacked, two columns from md",
            DescriptionList::new(look, items())
                .layout(ListLayout::Stacked)
                .columns(2),
        ),
        (
            "in a row that wraps",
            DescriptionList::new(look, items().into_iter().take(4)).layout(ListLayout::Row),
        ),
        (
            "term width auto",
            DescriptionList::new(look, items().into_iter().take(3)).term_width(TermWidth::Auto),
        ),
    ];
    for (what, l) in lists {
        note(f, look, x0, y, what);
        y += 1;
        let h = l.height(w);
        f.render_widget(&l, Rect::new(x0, y, w, h));
        y += h + 1;
    }
    y
}

fn issue_counts(f: &mut Frame, look: &Look, x0: u16, y0: u16) -> u16 {
    heading(f, look, x0, y0, "Issue count");
    let list = || {
        vec![
            IssueEntry::critical("Schedule", "Not a schedule: the hour is 0 to 23."),
            IssueEntry::critical("Host", "harbor.example.org does not answer."),
            IssueEntry::warning("Timeout", "Longer than the host allows; runs stop at 60m."),
        ]
    };
    let right = f.area().right() - 2;
    // The open one's list stands above its face: room for it first.
    let open = IssueCount::new(look, 2, 1).list(list());
    let mut open_state = IssueCountState {
        open: true,
        marked: 1,
        ..Default::default()
    };
    let mut flow = Flow::new(x0 + 1, y0 + 2, right);
    let faces: Vec<(&str, IssueCount, IssueCountState)> = vec![
        ("errors", IssueCount::new(look, 3, 0), IssueCountState::default()),
        ("warnings only", IssueCount::new(look, 0, 2), IssueCountState::default()),
        (
            "both, focus",
            IssueCount::new(look, 2, 1).list(list()),
            IssueCountState {
                focused: true,
                ..Default::default()
            },
        ),
        (
            "hover",
            IssueCount::new(look, 1200, 0).list(list()),
            IssueCountState {
                hovered: true,
                ..Default::default()
            },
        ),
    ];
    for (what, c, mut st) in faces {
        let (x, y) = flow.next(c.width(), what);
        note(f, look, x, y, what);
        f.render_stateful_widget(&c, Rect::new(x, y + 1, c.width(), 1), &mut st);
    }
    let nothing = IssueCount::new(look, 0, 0);
    let (x, y) = flow.next(14, "zero: nothing");
    note(f, look, x, y, "zero: nothing");
    f.render_stateful_widget(&nothing, Rect::new(x, y + 1, 14, 1), &mut IssueCountState::default());
    // Open, the second entry marked: its list stands above the face, over the rows kept for it.
    let list_h = 2 * 3 + 2;
    let y = flow.end() + list_h;
    let face = Rect::new(x0 + 1, y, open.width(), 1);
    f.render_stateful_widget(&open, face, &mut open_state);
    note(
        f,
        look,
        face.right() + 2,
        y,
        &format!("open; its name: {}", open.name()),
    );
    if let Some(l) = open.popup(&open_state, face) {
        let area = f.area();
        f.render_widget(l, area);
    }
    y + 2
}

fn api_links(f: &mut Frame, look: &Look, x0: u16, y0: u16) -> u16 {
    heading(f, look, x0, y0, "API link");
    let right = f.area().right() - 2;
    let mut flow = Flow::new(x0 + 1, y0 + 2, right);
    let links: Vec<(&str, ApiLink)> = vec![
        ("a read", ApiLink::new(look, "/api/jobs/nightly-export")),
        (
            "a write",
            ApiLink::new(look, "/api/jobs/sync-inventory/runs").method("post"),
        ),
        ("a delete", ApiLink::new(look, "/api/jobs/send-digest").method("DELETE")),
        (
            "href, path focus",
            ApiLink::new(look, "/api/runs/1184")
                .href("https://api.example.org/docs#runs")
                .focused(Some(ApiPart::Path)),
        ),
        (
            "copy focus",
            ApiLink::new(look, "/api/hosts").focused(Some(ApiPart::Copy)),
        ),
        (
            "copied",
            ApiLink::new(look, "/api/hosts")
                .copied(true)
                .hovered(Some(ApiPart::Copy)),
        ),
        (
            "open, hover",
            ApiLink::new(look, "/api/projects/harbor")
                .open(true)
                .hovered(Some(ApiPart::Chip)),
        ),
        (
            "open, focus",
            ApiLink::new(look, "/api/projects/juniper")
                .open(true)
                .focused(Some(ApiPart::Chip)),
        ),
    ];
    for (what, l) in links {
        let (x, y) = flow.next(l.width(), what);
        note(f, look, x, y, what);
        f.render_widget(&l, Rect::new(x, y + 1, l.width(), 1));
    }
    let cut = ApiLink::new(look, "/api/projects/larkspur/jobs/rebuild-index/runs/latest/log");
    let (x, y) = flow.next(30, "cut to its room");
    note(f, look, x, y, "cut to its room");
    f.render_widget(&cut, Rect::new(x, y + 1, 30, 1));
    flow.end()
}

fn problems(f: &mut Frame, look: &Look, x0: u16, y0: u16, w: u16) -> u16 {
    heading(f, look, x0, y0, "Problem");
    let mut y = y0 + 2;
    let error = Problem::new(look, "The export could not reach the host.")
        .detail("Check `harbor.example.org` answers on port `443`, then try again.")
        .technical("connect ECONNREFUSED 10.0.4.12:443")
        .technical_hovered(true)
        .actions([
            Button::new(look, "Retry")
                .size(ButtonSize::Sm)
                .variant(ButtonVariant::Outline),
            Button::new(look, "Open the host")
                .size(ButtonSize::Sm)
                .variant(ButtonVariant::Outline),
        ]);
    let warning = Problem::new(look, "Two rows were skipped.")
        .tone(ProblemTone::Warning)
        .detail("Rows 18 and 41 have no `order_id`; the rest were imported.")
        .technical("row 18: missing field order_id\nrow 41: missing field order_id at line 41, column 7 of import-orders-2026-11-30.csv")
        .technical_open(true)
        .technical_focused(true);
    for (what, p) in [
        ("error, the pointer on its technical row", error),
        ("warning, details open and focused", warning),
    ] {
        note(f, look, x0, y, what);
        y += 1;
        let h = p.height(w);
        f.render_widget(&p, Rect::new(x0, y, w, h));
        y += h + 1;
    }
    y
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let mut y = area.y + 1;
    y = badges(f, look, x0, y) + 1;
    y = chips(f, look, x0, y) + 1;
    y = group_labels(f, look, x0, y) + 1;
    y = stats(f, look, x0, y) + 1;
    y = issue_counts(f, look, x0, y) + 1;
    y = api_links(f, look, x0, y) + 1;
    // Two columns where there is room.
    let two = area.width >= 100;
    let col_w = if two { (area.width - 4 - 4) / 2 } else { area.width - 4 };
    let x1 = if two { x0 + col_w + 4 } else { x0 };
    let top = y;
    let left = unfoldables(f, look, x0, top, col_w);
    let left = choices(f, look, x0, left + 1, col_w);
    let right_top = if two { top } else { left + 1 };
    let right = descriptions(f, look, x1, right_top, col_w);
    let y = left.max(right) + 1;
    problems(f, look, x0, y, if two { col_w } else { area.width - 4 });
}

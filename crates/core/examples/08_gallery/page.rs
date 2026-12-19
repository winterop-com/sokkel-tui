//! The page sheet: PageState in each read, PageHeader at its widths, Section in its variants and
//! tones, the Banner in its tones with its actions and dismiss, a side panel's head over a
//! DetailPane, and the TopBar with controls in its middle, wide and below md.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    Banner, BannerHit, BannerTone, Button, ButtonVariant, DetailPane, IconPlace, Item, Look, Outcome, PageHeader,
    PageState, PaneSection, PanelSide, PanelTab, PopupRow, Section, SectionTone, SectionVariant, SidePanel,
    SidePanelHit, StateTone, TextRole, TopBar, TopBarFocus, cells::Width,
};

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
    if y < f.area().bottom() {
        f.buffer_mut().set_string(x, y, words, style);
    }
}

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
    if y < f.area().bottom() {
        f.buffer_mut().set_string(x, y, words, style);
    }
}

/// Lays parts down in one column, or two where the width allows.
struct Columns {
    x0: u16,
    w: u16,
    two: bool,
    y: [u16; 2],
}

impl Columns {
    fn new(area: Rect, y: u16) -> Columns {
        let two = area.width >= 100;
        let w = if two { (area.width - 8) / 2 } else { area.width - 4 };
        Columns {
            x0: area.x + 2,
            w,
            two,
            y: [y, y],
        }
    }

    /// The area for the next part of `h` rows under a note line.
    fn take(&mut self, h: u16) -> (Rect, u16) {
        let c = if self.two {
            if self.y[0] <= self.y[1] { 0 } else { 1 }
        } else {
            0
        };
        let x = self.x0 + c as u16 * (self.w + 4);
        let note_y = self.y[c];
        self.y[c] += h + 2;
        (Rect::new(x, note_y + 1, self.w, h), note_y)
    }

    fn bottom(&self) -> u16 {
        self.y[0].max(self.y[1])
    }
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let mut y = area.y + 1;

    // Page headers: one wide, one with items folding, one outside a shell with a trail and back.
    heading(f, look, x0, y, "PageHeader");
    y += 2;
    let w = area.width - 4;
    let headers: Vec<(&str, PageHeader)> = vec![
        (
            "title, count, actions",
            PageHeader::new(look, "Runs").count("1,200 runs").actions([
                Button::new(look, "Filter").variant(ButtonVariant::Secondary),
                Button::new(look, "New"),
            ]),
        ),
        (
            "described, items folding into More",
            PageHeader::new(look, "nightly-export")
                .code("job/nightly-export")
                .description("Exports the day's orders to the harbor warehouse every night at two.")
                .meta(["harbor", "ada", "every day at 02:00"])
                .items([
                    Button::new(look, "Run now"),
                    Button::new(look, "Pause"),
                    Button::new(look, "Duplicate"),
                    Button::new(look, "Delete").destructive_hover(true),
                ])
                .primary(Button::new(look, "Edit")),
        ),
        (
            "outside a shell: trail and back",
            PageHeader::new(look, "Run 4812")
                .back(true)
                .trail(["Tidevann", "Runs"], false)
                .count("failed"),
        ),
        (
            "aside, lead, one line, words only",
            PageHeader::new(look, "nightly-export, run 4812 from the schedule of every day at two")
                .aside("n", "kind-blue")
                .single_line(true)
                .meta(["harbor", "ada"])
                .lead("failed")
                .words_only(true)
                .items([
                    Button::new(look, "Retry").with_icon(look.glyphs().retry, IconPlace::Start),
                    Button::new(look, "Logs").with_icon(look.glyphs().menu, IconPlace::Start),
                ])
                .primary(Button::new(look, "Open job").with_icon("→", IconPlace::End)),
        ),
    ];
    for (name, h) in &headers {
        note(f, look, x0, y, name);
        let hh = h.height(w);
        f.render_widget(h, Rect::new(x0, y + 1, w, hh).intersection(area));
        y += hh + 2;
    }

    // Page states and sections, in columns.
    heading(f, look, x0, y, "PageState");
    y += 2;
    let mut cols = Columns::new(area, y);
    let states: Vec<(&str, PageState)> = vec![
        ("loading", PageState::loading(look, 300)),
        (
            "failed, by the server's answer",
            PageState::failed(look, Some(Outcome::Status(422)))
                .diagnostic("The schedule `0 25 * * *` is not a schedule.")
                .problems([
                    "The hour is 0 to 23.",
                    "send-digest runs at the same minute: `0 2 * * *`.",
                ])
                .retry(true),
        ),
        (
            "not answering",
            PageState::failed(look, Some(Outcome::Unreachable))
                .diagnostic("api.example.org did not answer in 30 seconds.")
                .retry(false),
        ),
        ("missing (404)", PageState::failed(look, Some(Outcome::Status(404)))),
        (
            "warning: part of the page",
            PageState::failed(look, Some(Outcome::Status(500)))
                .tone(StateTone::Warning)
                .diagnostic("The hosts could not be read; the runs are current."),
        ),
        (
            "unframed",
            PageState::failed(look, Some(Outcome::Status(503)))
                .framed(false)
                .diagnostic("The runs are being moved; try again in a minute."),
        ),
        (
            "empty",
            PageState::empty(look, "No runs yet. A job's first run shows here."),
        ),
    ];
    for (name, s) in &states {
        let (r, ny) = cols.take(s.height(cols.w));
        note(f, look, r.x, ny, name);
        f.render_widget(s, r.intersection(area));
    }
    y = cols.bottom() + 1;

    heading(f, look, x0, y, "Section");
    y += 2;
    let mut cols = Columns::new(area, y);
    let sections: Vec<(&str, Section, u16)> = vec![
        (
            "boxed, meta, actions",
            Section::new(look, "Recent runs")
                .meta("12")
                .actions([Button::new(look, "All runs").variant(ButtonVariant::Ghost)]),
            2,
        ),
        (
            "described",
            Section::new(look, "Schedule").description("When the job runs and who is told when it fails."),
            2,
        ),
        (
            "critical",
            Section::new(look, "Failing hosts")
                .tone(SectionTone::Critical)
                .meta("2"),
            2,
        ),
        ("graph", Section::new(look, "Runs by hour").tone(SectionTone::Graph), 3),
        (
            "flat",
            Section::new(look, "Settings").variant(SectionVariant::Flat).meta("4"),
            2,
        ),
        ("fill", Section::new(look, "Last runs").meta("12").fill(12, 3), 4),
        (
            "actions under a title left too little room",
            Section::new(look, "Recent runs of nightly-export")
                .meta("3 of 12")
                .actions([
                    Button::new(look, "Retry failed").variant(ButtonVariant::Ghost),
                    Button::new(look, "Cancel queued").variant(ButtonVariant::Ghost),
                    Button::new(look, "All runs").variant(ButtonVariant::Ghost),
                ]),
            2,
        ),
        (
            "meta under a title left too little room",
            Section::new(look, "Failing hosts in the north hall")
                .meta("2 of 40 hosts, since 14:12 today, in the north hall"),
            2,
        ),
    ];
    for (name, s, body) in &sections {
        let (r, ny) = cols.take(s.height(cols.w, *body));
        note(f, look, r.x, ny, name);
        f.render_widget(s, r.intersection(area));
        let b = s.body(r);
        let words = TextRole::Body.style(look).fg(look.token("muted-foreground"));
        if *name == "fill" {
            // Twelve runs in four rows' room, scrolled to the fourth.
            let words = TextRole::Body
                .style(look)
                .fg(look.token("muted-foreground"))
                .bg(look.token("card"));
            for k in 0..b.height {
                let run = ["nightly-export", "sync-inventory", "rebuild-index", "send-digest"][(k as usize + 3) % 4];
                if b.y + k < area.bottom() {
                    f.buffer_mut().set_stringn(
                        b.x,
                        b.y + k,
                        format!("{run}  {:02}:04", 12 - k - 3),
                        b.width as usize,
                        words,
                    );
                }
            }
        } else if *name != "graph" && b.y < area.bottom() {
            f.buffer_mut().set_stringn(
                b.x,
                b.y,
                "nightly-export  succeeded  6m 19s",
                b.width as usize,
                words.bg(look.token(if *name == "flat" { "background" } else { "card" })),
            );
        }
    }
    y = cols.bottom() + 1;

    // Banners: each tone, the app's actions and the dismiss at the row's end.
    heading(f, look, x0, y, "Banner");
    y += 2;
    let w = area.width.saturating_sub(4);
    let banners = [
        (
            "critical, Retry and the dismiss, the dismiss focused",
            Banner::new(look, BannerTone::Critical, "harbor.example.org is not answering")
                .actions(["Retry"])
                .dismiss(true)
                .focused(Some(BannerHit::Dismiss)),
        ),
        (
            "warning, cut short: the whole in the status line",
            Banner::new(
                look,
                BannerTone::Warning,
                "This instance is read only while juniper.example.org is moved to its new host",
            )
            .actions(["Details"]),
        ),
        (
            "info",
            Banner::new(look, BannerTone::Info, "A newer version is ready").dismiss(true),
        ),
        (
            "good",
            Banner::new(look, BannerTone::Good, "harbor.example.org answers again"),
        ),
    ];
    for (name, b) in &banners {
        if y + 1 >= area.bottom() {
            break;
        }
        note(f, look, x0, y, name);
        f.render_widget(b, Rect::new(x0, y + 1, w, 1));
        y += 3;
    }

    // A side panel's head (its tabs, the second focused) over a detail pane: a section's actions
    // at its heading's end, a wide fact under its term.
    heading(f, look, x0, y, "SidePanel, DetailPane");
    y += 2;
    let pw = w.min(46);
    let pane = DetailPane::new(look)
        .sections([
            PaneSection::new("Run")
                .summary("ada started it by hand.")
                .actions(["Clear"])
                .facts([("State", Some("failed")), ("Took", Some("2m 41s")), ("Retried", None)])
                .wide_fact("Log", Some("https://harbor.example.org/runs/sync-inventory/1200/log")),
            PaneSection::new("Host").facts([("Host", Some("juniper.example.org"))]),
        ])
        .actions([Button::new(look, "Retry").variant(ButtonVariant::Outline)]);
    let h = 2 + pane.height(pw.saturating_sub(1));
    let panel = Rect::new(x0, y, pw, h).intersection(area);
    if panel.height > 2 {
        let ground = look
            .paint("side-panel.base.rest.panel", "ground")
            .unwrap_or_else(|| look.color("sidebar"));
        let edge = look
            .paint("side-panel.base.rest.panel", "edge")
            .unwrap_or_else(|| look.color("border-strong"));
        f.buffer_mut().set_style(panel, Style::new().bg(look.terminal(ground)));
        let down = look.box_glyphs("radius-surface").down;
        for py in panel.y..panel.bottom() {
            f.buffer_mut()[(panel.x, py)]
                .set_symbol(down)
                .set_fg(look.terminal(edge));
        }
        let inner = Rect {
            x: panel.x + 1,
            width: panel.width - 1,
            ..panel
        };
        let head = SidePanel::new(
            look,
            [
                PanelTab::new("detail", "Detail"),
                PanelTab::new("log", "Log"),
                PanelTab::new("runs", "Runs"),
            ],
        )
        .focused(Some(1));
        head.render(inner, f.buffer_mut(), true);
        let room = head.layout(inner).content;
        f.render_widget(&pane, room);
    }
    y = panel.bottom() + 1;

    // A left panel: closable tabs, the pointer on Log's close, add and the panel's menu at its end.
    note(f, look, x0, y, "side left: closable tabs, add and more");
    y += 1;
    let panel = Rect::new(x0, y, pw, 4).intersection(area);
    if panel.height > 2 {
        let ground = look
            .paint("side-panel.base.rest.panel", "ground")
            .unwrap_or_else(|| look.color("sidebar"));
        let edge = look
            .paint("side-panel.base.rest.panel", "edge")
            .unwrap_or_else(|| look.color("border-strong"));
        f.buffer_mut().set_style(panel, Style::new().bg(look.terminal(ground)));
        let down = look.box_glyphs("radius-surface").down;
        let end = panel.right() - 1;
        for py in panel.y..panel.bottom() {
            f.buffer_mut()[(end, py)].set_symbol(down).set_fg(look.terminal(edge));
        }
        let inner = Rect {
            width: panel.width - 1,
            ..panel
        };
        let head = SidePanel::new(
            look,
            [
                PanelTab::new("detail", "Detail"),
                PanelTab::new("log", "Log").closable(true),
                PanelTab::new("runs", "Runs").closable(true),
            ],
        )
        .side(PanelSide::Left)
        .add_button(true)
        .menu([PopupRow::Item(Item::new("Close all"))])
        .hit_hovered(Some(SidePanelHit::Close(1)));
        head.render(inner, f.buffer_mut(), true);
        let room = head.layout(inner).content;
        let body = TextRole::Body.style(look).fg(look.token("muted-foreground"));
        f.buffer_mut().set_string(room.x + 1, room.y, "No run chosen.", body);
    }
    y = panel.bottom() + 1;

    // The top bar with controls in its middle (`center`): centered on the bar whatever its start
    // and end hold; below md on a row of their own under them, the bar a row taller.
    heading(f, look, x0, y, "TopBar");
    y += 2;
    let g = look.glyphs();
    let controls = || {
        [
            Button::icon(look, g.step_back, "Step back"),
            Button::icon(look, g.play, "Play"),
            Button::icon(look, g.step_forward, "Step forward"),
        ]
    };
    for (name, width, focus) in [
        (
            "center: play controls, Play focused",
            Width::Medium,
            TopBarFocus::Center(1),
        ),
        ("center below md: a row of its own", Width::Narrow, TopBarFocus::None),
    ] {
        let bar = TopBar::new(look)
            .trail(["Tidevann", "Runs", "nightly-export"])
            .window(width)
            .center(controls())
            .focus(focus);
        let bw = if width == Width::Narrow { w.min(60) } else { w };
        note(f, look, x0, y, name);
        let r = Rect::new(x0, y + 1, bw, bar.rows()).intersection(area);
        f.render_widget(&bar, r);
        y += bar.rows() + 2;
    }
}

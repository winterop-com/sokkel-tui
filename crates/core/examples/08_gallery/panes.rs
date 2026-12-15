//! The panes sheet: a workspace pane's tab strip and the swatch picker, in preview. Pane tabs on a
//! left pane (counts, a closable tab, a disabled one with its hint, focus, add and more), as icons
//! where the labels do not fit, scrolled where they do not and a tab has no icon, a bottom pane at
//! xs with the shown tab's actions and its menu open upward, the close button under the pointer,
//! and a tab carried by a drag, marked by the app through renderTab. The swatch picker at md with focus on the chosen sky, at sm, at lg, hovered, and
//! disabled, over plain stand-ins for the app's pictures.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    Key, KeyPress, Look, PaneAction, PaneFocus, PaneHit, PaneSide, PaneSize, PaneTab, PaneTabs, PaneTabsState, Swatch,
    SwatchPicker, SwatchSize, SwatchState, TextRole,
    popup::{Item, PopupRow},
    text,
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

    /// The part's room: a column in, so a focus ring before it has its cell.
    fn take(&mut self, f: &Frame, h: u16) -> Option<Rect> {
        let r = Rect::new(self.x + 1, self.y, self.w - 2, h);
        self.y += h + 1;
        (r.bottom() <= f.area().bottom()).then_some(r)
    }
}

/// The pane's ground under the strip and its panel: a side pane stands on `sidebar`.
fn pane(f: &mut Frame, look: &Look, r: Rect) {
    f.buffer_mut().set_style(r, Style::new().bg(look.token("sidebar")));
}

fn left_tabs(look: &Look) -> Vec<PaneTab> {
    let g = look.glyphs();
    vec![
        PaneTab::new("runs", "Runs").icon(g.play).count(12),
        PaneTab::new("jobs", "Jobs").icon(g.clock),
        PaneTab::new("log", "Run log").icon(g.list_filter).closable(true),
        PaneTab::new("hosts", "Hosts")
            .icon(g.settings)
            .disabled(true)
            .hint("No host reports to harbor yet"),
    ]
}

fn menu(look: &Look) -> Vec<PopupRow> {
    let g = look.glyphs();
    vec![
        PopupRow::Item(Item::new("Reload").icon(g.retry)),
        PopupRow::Item(Item::new("Move to the right")),
        PopupRow::Separator,
        PopupRow::Item(Item::new("Close the pane")),
    ]
}

fn pane_tabs(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Pane tabs");
    let window = f.area();

    c.note(
        f,
        look,
        "left pane: counts, a closable tab, a disabled one, focus on Jobs, add and more",
    );
    let strip = PaneTabs::new(look, left_tabs(look))
        .value(Some("runs"))
        .removable(true)
        .add_button(true)
        .menu(menu(look));
    if let Some(r) = c.take(f, 4) {
        pane(f, look, r);
        let mut st = PaneTabsState::new().focused(PaneFocus::Tab(1));
        f.render_stateful_widget(&strip, r, &mut st);
        let l = strip.layout(r, st.focus);
        note(
            f,
            look,
            l.content.x + 1,
            l.content.y,
            "The shown tab's runs, drawn by the app.",
        );
    }

    c.note(
        f,
        look,
        "narrow: each tab as its icon, focus on the disabled one (its hint in the status line)",
    );
    let narrow = PaneTabs::new(look, left_tabs(look)).value(Some("log")).add_button(true);
    if let Some(mut r) = c.take(f, 2) {
        r.width = r.width.min(26);
        pane(f, look, r);
        let mut st = PaneTabsState::new().focused(PaneFocus::Tab(3));
        f.render_stateful_widget(&narrow, r, &mut st);
        if let Some(tip) = narrow.tip(&st, r.width) {
            c.note(f, look, &tip.words);
            c.y += 1;
        }
    }

    c.note(
        f,
        look,
        "narrow, a tab without an icon: the labels scroll to the shown one",
    );
    let scrolled = PaneTabs::new(
        look,
        [
            PaneTab::new("nightly-export", "nightly-export"),
            PaneTab::new("sync-inventory", "sync-inventory"),
            PaneTab::new("rebuild-index", "rebuild-index").closable(true),
        ],
    )
    .value(Some("rebuild-index"))
    .removable(true);
    if let Some(mut r) = c.take(f, 2) {
        r.width = r.width.min(34);
        pane(f, look, r);
        f.render_stateful_widget(&scrolled, r, &mut PaneTabsState::new());
    }

    c.note(f, look, "close under the pointer, the More button focused");
    if let Some(r) = c.take(f, 2) {
        pane(f, look, r);
        let mut st = PaneTabsState::new()
            .hovered(Some(PaneHit::Close(2)))
            .focused(PaneFocus::More);
        f.render_stateful_widget(&strip, r, &mut st);
        if let Some(tip) = strip.tip(&st, r.width) {
            note(f, look, r.x, r.bottom(), &tip.words);
        }
        c.y += 1;
    }

    c.note(
        f,
        look,
        "renderTab: Jobs carried by a drag, each tab handed to the app, which marks the carried one",
    );
    if let Some(r) = c.take(f, 2) {
        pane(f, look, r);
        let mut st = PaneTabsState::new();
        f.render_stateful_widget(&strip, r, &mut st);
        let jobs = st
            .areas()
            .iter()
            .find(|(h, _)| *h == PaneHit::Tab(1))
            .map(|&(_, a)| a)
            .unwrap_or_default();
        let at = |kind, x| sokkel_tui::Pointer {
            kind,
            at: ratatui::layout::Position::new(x, jobs.y),
        };
        strip.pointer(&mut st, window, at(sokkel_tui::PointerKind::Press, jobs.x + 1));
        strip.pointer(&mut st, window, at(sokkel_tui::PointerKind::Drag, jobs.x + 3));
        let carried = st.carrying();
        let mark = Style::new()
            .bg(look.token("accent"))
            .fg(look.token("accent-foreground"));
        strip.render_with(r, f.buffer_mut(), &mut st, |tab, cells, buf| {
            if carried.is_some_and(|k| strip.tabs().get(k).is_some_and(|t| t.id == tab.id)) {
                buf.set_style(cells, mark);
            }
        });
    }

    c.note(
        f,
        look,
        "bottom pane at xs: the shown tab's actions, an add menu, its menu open upward",
    );
    let g = look.glyphs();
    let bottom = PaneTabs::new(
        look,
        [
            PaneTab::new("console", "Console").action(PaneAction::new(g.copy, "Copy the output")),
            PaneTab::new("problems", "Problems").count(3),
            PaneTab::new("output", "Output").closable(true),
        ],
    )
    .side(PaneSide::Bottom)
    .size(PaneSize::Xs)
    .value(Some("console"))
    .removable(true)
    .add_menu([PopupRow::Item(Item::new("Run log")), PopupRow::Item(Item::new("Hosts"))])
    .menu(menu(look))
    .end(3);
    // The menu opens upward over the rows above the strip, so the strip stands lower.
    c.y += 6;
    if let Some(r) = c.take(f, 4) {
        pane(f, look, r);
        let mut st = PaneTabsState::new().focused(PaneFocus::More);
        f.render_stateful_widget(&bottom, r, &mut st);
        let l = bottom.layout(r, st.focus);
        // The app's own end control: a fold chevron.
        f.buffer_mut().set_string(
            l.end.x + 1,
            l.end.y,
            g.chevron_down,
            Style::new().fg(look.token("muted-foreground")),
        );
        note(f, look, l.content.x + 1, l.content.y, "$ tidevann run nightly-export");
        bottom.handle(&mut st, KeyPress::new(Key::Enter));
        f.render_stateful_widget(&bottom, r, &mut st);
        bottom.render_menu(window, f.buffer_mut(), &st);
    }
}

/// The app's picture, as a plain stand-in: an upper ground over a lower one, split a third down.
fn picture(f: &mut Frame, look: &Look, r: Rect, upper: &str, lower: &str) {
    let r = r.intersection(f.area());
    let buf = f.buffer_mut();
    let split = r.y + r.height / 3 + 1;
    for y in r.y..r.bottom() {
        let ground = look.token(if y < split { upper } else { lower });
        for x in r.x..r.right() {
            buf[(x, y)].set_symbol(" ").set_bg(ground);
        }
    }
}

fn skies() -> Vec<(Swatch, &'static str, &'static str)> {
    vec![
        (Swatch::new("dawn", "Harbor dawn"), "terminal-bar", "terminal"),
        (Swatch::new("noon", "Juniper noon"), "card", "muted"),
        (Swatch::new("dusk", "Larkspur dusk"), "primary", "terminal"),
        (Swatch::new("night", "Night"), "terminal", "terminal-bar"),
        (Swatch::new("overcast", "Overcast"), "muted", "border"),
    ]
}

fn swatches(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Swatch picker");
    let rows: Vec<(&str, SwatchSize, SwatchState, bool, u16)> = vec![
        (
            "md: the chosen sky ringed, focus on it",
            SwatchSize::Md,
            SwatchState::new().focused(true),
            false,
            0,
        ),
        (
            "sm, Night under the pointer",
            SwatchSize::Sm,
            SwatchState::new().hovered(Some(3)),
            false,
            0,
        ),
        ("lg in a narrow room", SwatchSize::Lg, SwatchState::new(), false, 36),
        ("disabled", SwatchSize::Sm, SwatchState::new(), true, 0),
    ];
    for (what, size, mut st, disabled, narrow) in rows {
        c.note(f, look, what);
        let picker = SwatchPicker::new(look, skies().into_iter().map(|(s, _, _)| s))
            .value(Some("dusk"))
            .label("Sky")
            .size(size)
            .disabled(disabled);
        let w = if narrow > 0 { narrow } else { c.w - 2 };
        let h = picker.height(w);
        if let Some(mut r) = c.take(f, h) {
            r.width = w;
            f.render_stateful_widget(&picker, r, &mut st);
            let all = skies();
            for (k, cells) in picker.pictures(r) {
                picture(f, look, cells, all[k].1, all[k].2);
            }
            if let Some(tip) = picker.tip(&st) {
                c.note(f, look, &tip);
                c.y += 1;
            }
        }
    }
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
    let mut left = Column { x: x0, y: y0, w };
    pane_tabs(f, look, &mut left);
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
    swatches(f, look, &mut right);
}

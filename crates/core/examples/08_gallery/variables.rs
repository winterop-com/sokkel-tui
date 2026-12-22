//! The variables sheet: a dashboard's variables bar (selects and a toggle, the end's controls at
//! its end, focus on a select and on a toggle, a select's choices open, wrapped where narrow), then
//! dashboard rows (open over its grid with an action, collapsed with its count, focused, hovered,
//! a long title cut before the rule).

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::dashboard::grid;
use sokkel_tui::{
    Button, ButtonSize, ButtonVariant, DashboardPanel, DashboardRow, Look, SelectState, Span, TextRole, Variable,
    VariablesBar, VariablesState, text,
};

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, w: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        f.buffer_mut()
            .set_string(x, y, text::truncate(words, w as usize, look.glyphs().ellipsis), style);
    }
}

fn variables() -> Vec<Variable> {
    vec![
        Variable::select("project", "Project", ["harbor", "juniper", "larkspur"], 0),
        Variable::select(
            "host",
            "Host",
            ["All hosts", "harbor.example.org", "juniper.example.org"],
            0,
        ),
        Variable::select(
            "job",
            "Job",
            ["nightly-export", "sync-inventory", "rebuild-index", "send-digest"],
            1,
        ),
        Variable::toggle("retries", "Retries", true),
    ]
}

/// The end's controls, stand-ins for the range picker and the refresh: outline buttons at sm.
fn end<'a>(look: &'a Look) -> Vec<Button<'a>> {
    vec![
        Button::new(look, "Last 24 hours")
            .variant(ButtonVariant::Outline)
            .size(ButtonSize::Sm),
        Button::new(look, "Refresh")
            .variant(ButtonVariant::Outline)
            .size(ButtonSize::Sm),
    ]
}

/// One bar at `w` columns with `state`, its end drawn where it says. The rows it took.
fn bar(f: &mut Frame, look: &Look, x: u16, y: u16, w: u16, state: &VariablesState, list: bool) -> u16 {
    let buttons = end(look);
    let b = VariablesBar::new(look, variables()).end(buttons.iter().map(|b| b.width()));
    let area = Rect::new(x, y, w, b.height(w));
    if area.bottom() > f.area().bottom() {
        return area.height;
    }
    b.render(area, f.buffer_mut(), state);
    let l = b.layout(area);
    for (btn, r) in buttons.iter().zip(&l.end) {
        f.render_widget(btn, *r);
    }
    if list {
        let window = f.area();
        b.render_list(window, area, f.buffer_mut(), state);
    }
    area.height
}

fn bars(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Variables bar");
    y += 2;
    note(
        f,
        look,
        x,
        y,
        w,
        "rest: selects and a toggle, the end's controls at the end",
    );
    y += 1;
    y += bar(f, look, x, y, w, &VariablesState::default(), false) + 1;
    note(f, look, x, y, w, "focus on Job, then on the Retries toggle");
    y += 1;
    let job = VariablesState {
        focus: Some(2),
        ..VariablesState::default()
    };
    y += bar(f, look, x, y, w, &job, false) + 1;
    let retries = VariablesState {
        focus: Some(3),
        ..VariablesState::default()
    };
    y += bar(f, look, x, y, w, &retries, false) + 1;
    let narrow = w.min(52);
    note(
        f,
        look,
        x,
        y,
        w,
        &format!("{narrow} columns: wrapped, the end on the last line's end; Host's choices open"),
    );
    y += 1;
    let open = VariablesState {
        focus: Some(1),
        open: Some(1),
        select: SelectState {
            open: true,
            highlight: 1,
            by_pointer: false,
        },
    };
    y += bar(f, look, x, y, narrow, &open, true);
    // The open list hangs under the bar: keep its rows.
    y + 5 - y0
}

fn panel<'a>(look: &'a Look, title: &str) -> DashboardPanel<'a> {
    DashboardPanel::new(look, title.to_string())
}

fn rows(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Dashboard row");
    y += 2;
    note(
        f,
        look,
        x,
        y,
        w,
        "open, with an action at the head's end, over its grid",
    );
    y += 1;
    let add = Button::new(look, "Add panel")
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::Sm);
    let spans = [(Span::Quarter, 4); 4];
    let row = DashboardRow::new(look, "Overview").count(4).actions(add.width());
    // The grid's rows at this width: its panels side by side, or one under another.
    let probe = grid(look, Rect::new(x, y + 1, w, 0), &spans);
    let grid_rows = probe.iter().map(|r| r.bottom()).max().unwrap_or(y + 1) - (y + 1);
    let area = Rect::new(x, y, w, row.height(grid_rows));
    if area.bottom() <= f.area().bottom() {
        f.render_widget(&row, area);
        f.render_widget(&add, row.actions_area(area));
        let l = row.layout(area);
        let g = l.grid.expect("an open row's grid");
        let titles = ["Runs today", "Failed runs", "Queue", "Retries"];
        for (r, t) in grid(look, g, &spans).iter().zip(titles) {
            f.render_widget(&panel(look, t), *r);
        }
    }
    y += area.height + 1;
    let cases: Vec<(&str, DashboardRow)> = vec![
        (
            "collapsed, its count after the title",
            DashboardRow::new(look, "Latency").count(4).open(false),
        ),
        (
            "collapsed, keyboard focus",
            DashboardRow::new(look, "Errors").count(1).open(false).focused(true),
        ),
        (
            "open, the pointer on the toggle",
            DashboardRow::new(look, "Throughput").hovered(true),
        ),
    ];
    for (what, r) in &cases {
        note(f, look, x, y, w, what);
        y += 1;
        if y < f.area().bottom() {
            f.render_widget(r, Rect::new(x, y, w, 1));
        }
        y += 2;
    }
    let narrow = w.min(30);
    note(
        f,
        look,
        x,
        y,
        w,
        &format!("{narrow} columns: the title cut before the rule"),
    );
    y += 1;
    let long = DashboardRow::new(look, "Runs by project and job")
        .count(12)
        .open(false)
        .actions(add.width());
    let area = Rect::new(x, y, narrow, 1);
    if y < f.area().bottom() {
        f.render_widget(&long, area);
        f.render_widget(&add, long.actions_area(area));
    }
    y + 1 - y0
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let mut y = area.y + 1;
    let w = area.width.saturating_sub(4);
    y += bars(f, look, x0, y, w) + 1;
    rows(f, look, x0, y, w);
}

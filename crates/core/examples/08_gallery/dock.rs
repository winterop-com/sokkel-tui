//! The dock sheet: the dock layout, in preview. Tidevann's workspace with the runs and jobs on
//! the left, the hosts on the right and the console below the documents: at rest with focus on a
//! tab; the left pane's edge focused; the right pane folded to its strip and the bottom one too, a
//! title without an icon down its strip; a tab carried to the bottom pane's tabs, one dragged by the
//! pointer over the left pane, and one carried to an empty pane's drop edge; the bottom pane maximized; the bottom spanning the whole workspace with its
//! pane menu open; and on a phone, the side panes as strips, one open over the documents. Below
//! 90 columns every frame is the phone's.

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Position, Rect},
    style::Style,
    widgets::StatefulWidget,
};
use sokkel_tui::{
    BottomSpan, Carry, DockAction, DockFocus, DockLayout, DockPane, DockPanel, DockSide, DockState, DockTarget,
    DockValue, Key, KeyPress, Look, PaneAction, PaneFocus, PaneHit, Pointer, PointerKind, TextRole, text,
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

fn panels(look: &Look) -> Vec<DockPanel> {
    let g = look.glyphs();
    vec![
        DockPanel::new("runs", "Runs").icon(g.play),
        DockPanel::new("jobs", "Jobs").icon(g.clock),
        DockPanel::new("hosts", "Hosts").icon(g.settings),
        DockPanel::new("console", "Console").action(PaneAction::new(g.copy, "Copy the output")),
        DockPanel::new("problems", "Problems").icon(g.issue_warning),
        DockPanel::new("log", "Run log"),
    ]
}

fn value() -> DockValue {
    DockValue {
        left: DockPane::new(["runs", "jobs"]),
        right: DockPane::new(["hosts"]),
        bottom: DockPane::new(["console", "problems"]),
        closed: vec!["log".into()],
        ..DockValue::default()
    }
}

/// What the app draws: the documents (before the layout) or each shown panel (after it), as plain
/// words.
fn contents(f: &mut Frame, look: &Look, dock: &DockLayout, area: Rect, state: &DockState, documents: bool) {
    let a = dock.areas(area, state);
    let words = |id: &str| match id {
        "runs" => "nightly-export  succeeded",
        "jobs" => "sync-inventory  every hour",
        "hosts" => "harbor.example.org  up",
        "console" => "$ tidevann run rebuild-index",
        "problems" => "send-digest: 2 retries",
        _ => "import-orders  queued",
    };
    let d = a.documents;
    if documents {
        if d.width > 4 && d.height > 1 {
            let style = TextRole::Body.style(look).fg(look.token("muted-foreground"));
            let line = text::truncate("rebuild-index.yaml", d.width as usize - 2, "…");
            f.buffer_mut().set_string(d.x + 1, d.y, line, style);
        }
        return;
    }
    for (_, id, r) in a.panels {
        if r.width > 2 && r.height > 0 {
            let style = TextRole::Body.style(look).fg(look.token("foreground"));
            let line = text::truncate(words(&id), r.width as usize - 2, "…");
            f.buffer_mut().set_string(r.x + 1, r.y, line, style);
        }
    }
}

/// One frame: the note over it, the documents, the layout, the panels, then what lies over them.
/// The layout's areas come from the state as last drawn, so the documents go first.
#[allow(clippy::too_many_arguments)]
fn frame(
    f: &mut Frame,
    look: &Look,
    x: u16,
    y: &mut u16,
    w: u16,
    h: u16,
    what: &str,
    dock: &DockLayout,
    state: &mut DockState,
) {
    note(f, look, x, *y, what);
    let area = Rect::new(x, *y + 1, w, h);
    *y += h + 3;
    if area.bottom() > f.area().bottom() {
        return;
    }
    let window = f.area();
    contents(f, look, dock, area, state, true);
    f.render_stateful_widget(dock, area, state);
    contents(f, look, dock, area, state, false);
    dock.render_over(window, f.buffer_mut(), state);
    if let Some(tip) = dock.tip(state) {
        note(f, look, x, area.bottom(), &format!("says: {}", tip.words));
    }
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x = area.x + 2;
    let w = area.width - 4;
    let mut y = area.y + 1;
    heading(f, look, x, y, "Dock layout");
    y += 2;
    let h = 20;

    let dock = DockLayout::new(look, panels(look), &value());
    let mut st = DockState::new().focused(DockFocus::Pane(DockSide::Left, PaneFocus::Tab(1)));
    frame(
        f,
        look,
        x,
        &mut y,
        w,
        h,
        "at rest, focus on the Jobs tab",
        &dock,
        &mut st,
    );

    let mut st = DockState::new().focused(DockFocus::Edge(DockSide::Left));
    frame(f, look, x, &mut y, w, h, "the left pane's edge focused", &dock, &mut st);

    let folded = value()
        .reduce(&DockAction::Fold(DockSide::Right, true))
        .reduce(&DockAction::Fold(DockSide::Bottom, true))
        .reduce(&DockAction::Move {
            panel: "log".into(),
            to: DockSide::Right,
            at: None,
        })
        .reduce(&DockAction::Fold(DockSide::Right, true));
    let dock = DockLayout::new(look, panels(look), &folded);
    let mut st = DockState::new().focused(DockFocus::Strip(DockSide::Right, 1));
    frame(
        f,
        look,
        x,
        &mut y,
        w,
        h,
        "right and bottom folded, Run log's title down the right strip",
        &dock,
        &mut st,
    );

    let dock = DockLayout::new(look, panels(look), &value());
    let mut st = DockState::new().carrying(Some(Carry {
        panel: "runs".into(),
        target: DockTarget::Tab(DockSide::Bottom, 1),
    }));
    frame(
        f,
        look,
        x,
        &mut y,
        w,
        h,
        "Runs carried from the keyboard, before Problems",
        &dock,
        &mut st,
    );

    // The same carry by the pointer: Console pressed on its tab and dragged over the left pane (its
    // strip on a phone). The frame is drawn once out of sight for the tabs' places.
    let dock = DockLayout::new(look, panels(look), &value());
    let mut st = DockState::new();
    let area = Rect::new(x, y + 1, w, h);
    let mut scratch = Buffer::empty(f.area());
    (&dock).render(area, &mut scratch, &mut st);
    let console = st.tabs[2]
        .areas()
        .iter()
        .find(|(hit, _)| *hit == PaneHit::Tab(0))
        .map(|&(_, r)| Position::new(r.x + 1, r.y));
    if let Some(console) = console {
        let window = f.area();
        let _ = dock.pointer(&mut st, window, Pointer::new(PointerKind::Press, console));
        let over = Position::new(x + 1, y + 4);
        let _ = dock.pointer(&mut st, window, Pointer::new(PointerKind::Drag, over));
        (&dock).render(area, &mut scratch, &mut st);
        let _ = dock.pointer(&mut st, window, Pointer::new(PointerKind::Drag, over));
    }
    frame(
        f,
        look,
        x,
        &mut y,
        w,
        h,
        "Console dragged by the pointer over the left pane",
        &dock,
        &mut st,
    );

    let empty = value().reduce(&DockAction::Close("hosts".into()));
    let dock = DockLayout::new(look, panels(look), &empty);
    let mut st = DockState::new().carrying(Some(Carry {
        panel: "console".into(),
        target: DockTarget::Edge(DockSide::Right),
    }));
    frame(
        f,
        look,
        x,
        &mut y,
        w,
        h,
        "Console carried to the empty right pane's drop edge",
        &dock,
        &mut st,
    );

    let max = value().reduce(&DockAction::Maximize(Some(DockSide::Bottom)));
    let dock = DockLayout::new(look, panels(look), &max);
    let mut st = DockState::new().focused(DockFocus::Fold(DockSide::Bottom));
    frame(
        f,
        look,
        x,
        &mut y,
        w,
        8,
        "the bottom pane maximized, restore focused",
        &dock,
        &mut st,
    );

    let dock = DockLayout::new(look, panels(look), &value()).bottom_span(BottomSpan::Full);
    let mut st = DockState::new().focused(DockFocus::Pane(DockSide::Bottom, PaneFocus::More));
    // The menu opens upward from the bottom pane's strip.
    let _ = dock.handle(&mut st, KeyPress::new(Key::Tab));
    st.set_focus(DockFocus::Pane(DockSide::Bottom, PaneFocus::More));
    frame(
        f,
        look,
        x,
        &mut y,
        w,
        h,
        "the bottom pane under the whole workspace, its menu",
        &dock,
        &mut st,
    );
    // Open the menu once the frame's areas are known, and draw it again.
    y -= h + 3;
    let _ = dock.handle(&mut st, KeyPress::new(Key::Enter));
    frame(
        f,
        look,
        x,
        &mut y,
        w,
        h,
        "the bottom pane under the whole workspace, its menu",
        &dock,
        &mut st,
    );

    let pw = w.min(60);
    let dock = DockLayout::new(look, panels(look), &value());
    let mut st = DockState::new().over(Some(DockSide::Left));
    st.set_focus(DockFocus::Pane(DockSide::Left, PaneFocus::Tab(0)));
    frame(
        f,
        look,
        x,
        &mut y,
        pw,
        h,
        "a phone: the sides as strips, the left open over the documents",
        &dock,
        &mut st,
    );
}

//! The dashboard row and the variables bar: their cells, keys and presses.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use sokkel_tui::{
    DashboardRow, DashboardRowWords, Key, KeyPress, Look, Pointer, PointerKind, Scheme, Variable, VariablesBar,
    VariablesEvent, VariablesState, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn draw(w: u16, h: u16, f: impl FnOnce(&mut ratatui::Frame)) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(f).unwrap();
    term.backend().buffer().clone()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

fn press(x: u16, y: u16) -> Pointer {
    Pointer::new(PointerKind::Press, Position::new(x, y))
}

#[test]
fn an_open_row_is_its_toggle_and_a_rule_over_its_grid() {
    let look = look();
    let r = DashboardRow::new(&look, "Overview").count(3).actions(9);
    let buf = draw(40, 1, |f| f.render_widget(&r, f.area()));
    let head = row(&buf, 0);
    // Chevron down while open, the count hidden, a rule to a column before the actions.
    assert!(head.starts_with(" \u{25be} Overview"), "{head}");
    assert!(!head.contains("panels"), "{head}");
    assert_eq!(buf[(12, 0)].symbol(), " ");
    assert_eq!(buf[(13, 0)].symbol(), "\u{2500}");
    assert_eq!(buf[(29, 0)].symbol(), "\u{2500}");
    assert_eq!(buf[(30, 0)].symbol(), " ");
    assert_eq!(buf[(13, 0)].fg, look.fill("dashboard-row.base.rest.rule", "ground"));
    let l = r.layout(Rect::new(0, 0, 40, 10));
    assert_eq!(l.actions, Rect::new(31, 0, 9, 1));
    assert_eq!(l.grid, Some(Rect::new(0, 1, 40, 9)));
    assert_eq!(r.height(8), 9);
}

#[test]
fn a_collapsed_row_points_at_its_title_and_says_its_count() {
    let look = look();
    let r = DashboardRow::new(&look, "Latency").count(4).open(false);
    let buf = draw(40, 1, |f| f.render_widget(&r, f.area()));
    let head = row(&buf, 0);
    assert!(head.starts_with(" \u{203a} Latency 4 panels"), "{head}");
    assert_eq!(buf[(11, 0)].fg, look.fill("dashboard-row.base.collapsed.count", "ink"));
    assert_eq!(r.height(8), 1);
    assert_eq!(r.layout(Rect::new(0, 0, 40, 10)).grid, None);
    assert_eq!(DashboardRowWords::default().panels(1), "1 panel");
    assert_eq!(DashboardRowWords::default().panels(1200), "1,200 panels");
}

#[test]
fn the_toggle_opens_and_collapses_by_keys_and_a_press_and_shows_focus() {
    let look = look();
    let r = DashboardRow::new(&look, "Errors").open(false).focused(true);
    assert_eq!(r.handle(KeyPress::new(Key::Enter)), Some(true));
    assert_eq!(r.handle(KeyPress::new(Key::Char(' '))), Some(true));
    assert_eq!(r.handle(KeyPress::new(Key::Char('x'))), None);
    let area = Rect::new(0, 0, 40, 1);
    assert_eq!(r.pointer(area, press(3, 0)), Some(true));
    assert_eq!(r.pointer(area, press(30, 0)), None);
    let buf = draw(40, 1, |f| f.render_widget(&r, f.area()));
    let ring = look.fill("dashboard-row.base.focus.toggle", "ring");
    assert_eq!(buf[(0, 0)].symbol(), look.glyphs().ring_start);
    assert_eq!(buf[(0, 0)].fg, ring);
    assert_eq!(buf[(9, 0)].symbol(), look.glyphs().ring_end);
    assert_eq!(r.tip().as_deref(), Some("Errors"));
}

#[test]
fn a_narrow_head_cuts_the_title_before_the_actions() {
    let look = look();
    let r = DashboardRow::new(&look, "Runs by project and job").actions(9);
    let buf = draw(24, 1, |f| f.render_widget(&r, f.area()));
    let head = row(&buf, 0);
    assert!(head.contains('\u{2026}'), "{head}");
    assert_eq!(r.layout(Rect::new(0, 0, 24, 1)).toggle.right(), 14);
}

fn bar(look: &Look) -> VariablesBar<'_> {
    VariablesBar::new(
        look,
        [
            Variable::select("project", "Project", ["harbor", "juniper", "larkspur"], 1),
            Variable::toggle("retries", "Retries", false),
        ],
    )
    .end([8])
}

#[test]
fn a_chip_is_its_label_on_secondary_then_its_control() {
    let look = look();
    let b = bar(&look);
    let area = Rect::new(0, 0, 60, 1);
    let l = b.layout(area);
    // Project: the label and its pads (9), then a select of at least 12 columns.
    assert_eq!(l.chips[0], Rect::new(0, 0, 21, 1));
    assert_eq!(l.controls[0], Rect::new(9, 0, 12, 1));
    // Retries a column on: its label (9), a column, the small switch.
    assert_eq!(l.chips[1].x, 22);
    assert_eq!(l.controls[1], Rect::new(32, 0, 3, 1));
    assert_eq!(l.end, vec![Rect::new(52, 0, 8, 1)]);
    let buf = draw(60, 1, |f| b.render(area, f.buffer_mut(), &VariablesState::default()));
    let text = row(&buf, 0);
    assert!(text.starts_with("\u{258f}Project  juniper"), "{text}");
    let label = look.fill("variables-bar.base.rest.label", "ground");
    assert_eq!(buf[(1, 0)].bg, label);
    assert_eq!(buf[(1, 0)].fg, look.fill("variables-bar.base.rest.label", "ink"));
    assert_eq!(buf[(19, 0)].symbol(), "\u{25be}");
    assert_eq!(buf[(20, 0)].symbol(), "\u{2595}");
}

#[test]
fn the_bar_wraps_and_keeps_its_end_at_the_last_lines_end() {
    let look = look();
    let b = bar(&look);
    assert_eq!(b.height(60), 1);
    let l = b.layout(Rect::new(0, 0, 30, 5));
    assert_eq!(l.chips[1].y, 1);
    assert_eq!(l.end, vec![Rect::new(22, 1, 8, 1)]);
    assert_eq!(l.rows, 2);
    // Where the end does not fit after the chips, a line of its own.
    assert_eq!(
        bar(&look).end([20]).layout(Rect::new(0, 0, 30, 5)).end,
        vec![Rect::new(10, 2, 20, 1)]
    );
}

#[test]
fn keys_open_a_select_choose_and_turn_a_toggle() {
    let look = look();
    let b = bar(&look);
    let mut s = VariablesState {
        focus: Some(0),
        ..VariablesState::default()
    };
    assert_eq!(b.tip(&s).as_deref(), Some("Project: juniper"));
    assert_eq!(b.handle(&mut s, KeyPress::new(Key::Down)), VariablesEvent::Moved);
    assert_eq!(s.open, Some(0));
    assert_eq!(s.select.highlight, 1);
    b.handle(&mut s, KeyPress::new(Key::Down));
    assert_eq!(b.handle(&mut s, KeyPress::new(Key::Enter)), VariablesEvent::Chose(0, 2));
    assert_eq!(s.open, None);
    assert_eq!(b.handle(&mut s, KeyPress::new(Key::Tab)), VariablesEvent::Moved);
    assert_eq!(s.focus, Some(1));
    assert_eq!(
        b.handle(&mut s, KeyPress::new(Key::Char(' '))),
        VariablesEvent::Turned(1, true)
    );
    assert_eq!(b.handle(&mut s, KeyPress::new(Key::Tab)), VariablesEvent::Leave(true));
    assert_eq!(s.focus, None);
}

#[test]
fn a_press_opens_a_select_chooses_and_turns_a_toggle_by_its_label() {
    let look = look();
    let b = bar(&look);
    let window = Rect::new(0, 0, 60, 10);
    let area = Rect::new(0, 0, 60, 1);
    let mut s = VariablesState::default();
    assert_eq!(b.pointer(&mut s, window, area, press(2, 0)), VariablesEvent::Moved);
    assert_eq!((s.focus, s.open), (Some(0), Some(0)));
    // The list under the select's start, its border a row, then the options.
    let list = Rect::new(9, 1, 1, 1);
    let buf = draw(60, 10, |f| {
        b.render(area, f.buffer_mut(), &s);
        b.render_list(window, area, f.buffer_mut(), &s);
    });
    assert!(row(&buf, 2).contains("harbor"), "{}", row(&buf, 2));
    assert_eq!(
        b.pointer(&mut s, window, area, press(list.x + 3, 4)),
        VariablesEvent::Chose(0, 2)
    );
    assert_eq!(
        b.pointer(&mut s, window, area, press(24, 0)),
        VariablesEvent::Turned(1, true)
    );
    assert_eq!(s.focus, Some(1));
}

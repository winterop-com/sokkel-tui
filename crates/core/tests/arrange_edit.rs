//! An arranged dashboard's palette, end, outline, carry and edit mode.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use sokkel_tui::dashboard_arrange::{aim_line, arranged_aim, place_outline};
use sokkel_tui::{
    Aim, ArrangeCarry, ArrangeCarryEvent, ArrangeEditWords, Arranged, ButtonSize, Carried, DashboardEdit,
    DashboardPanel, EditAction, EndZone, Key, KeyPress, Look, PaletteWidget, PanelEvent, PanelTool, Scheme, Span,
    WidgetPalette, WidgetPaletteEvent, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn draw(w: u16, h: u16, f: impl FnOnce(&mut Buffer)) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|fr| f(fr.buffer_mut())).unwrap();
    term.backend().buffer().clone()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn palette(look: &Look) -> WidgetPalette<'_> {
    WidgetPalette::new(
        look,
        [
            PaletteWidget::new("log", "Run log", "=", Span::Third),
            PaletteWidget::new("table", "Table", "#", Span::Half),
        ],
    )
}

#[test]
fn the_palette_is_a_row_of_widgets_a_column_apart() {
    let look = look();
    let p = palette(&look).focus(Some(1));
    let area = Rect::new(1, 0, 30, 2);
    assert_eq!(p.layout(area), vec![Rect::new(1, 0, 11, 1), Rect::new(13, 0, 9, 1)]);
    // A row of widgets and the blank row under it at regular.
    assert_eq!(p.height(30), 2);
    assert_eq!(p.rows(12), 2);
    let buf = draw(30, 2, |b| p.render(area, b));
    assert_eq!(
        row(&buf, 0).trim_end(),
        " \u{258f}= Run log\u{2595}\u{2503}\u{258f}# Table\u{2595}\u{2503}"
    );
    assert_eq!(
        buf[(2, 0)].bg,
        look.fill("dashboard-arrange.base.rest.widget", "ground")
    );
    assert_eq!(buf[(1, 0)].fg, look.fill("dashboard-arrange.base.rest.widget", "edge"));
    assert_eq!(p.tip(1).as_deref(), Some("Add Table"));
    assert_eq!(p.key(0, key(Key::Enter)), WidgetPaletteEvent::Add(0));
    assert_eq!(p.key(0, key(Key::Char(' '))), WidgetPaletteEvent::Lift(0));
    assert_eq!(p.key(0, key(Key::Char('x'))), WidgetPaletteEvent::Ignored);
    assert_eq!(p.hit(area, Position::new(14, 0)), Some(1));
}

#[test]
fn the_end_is_a_dashed_place_with_its_words_and_takes_its_aimed_look() {
    let look = look();
    let buf = draw(40, 3, |b| EndZone::new(&look).render(Rect::new(0, 0, 40, 3), b));
    let g = look.glyphs();
    assert_eq!(buf[(5, 0)].symbol(), g.dashed_across);
    assert_eq!(buf[(0, 1)].symbol(), g.dashed_down);
    assert!(
        row(&buf, 1).contains("+ Drop here to add at the end"),
        "{}",
        row(&buf, 1)
    );
    assert_eq!(buf[(5, 0)].fg, look.fill("dashboard-arrange.base.rest.end", "edge"));
    let buf = draw(40, 3, |b| {
        EndZone::new(&look).aimed(true).render(Rect::new(0, 0, 40, 3), b)
    });
    assert_eq!(buf[(5, 0)].fg, look.fill("dashboard-arrange.base.aimed.end", "edge"));
    assert_eq!(buf[(5, 1)].bg, look.fill("dashboard-arrange.base.aimed.end", "ground"));
}

#[test]
fn an_arranged_place_is_its_box_drawn_dashed() {
    let look = look();
    let r = Rect::new(0, 0, 20, 5);
    let buf = draw(20, 5, |b| {
        ratatui::widgets::Widget::render(&DashboardPanel::new(&look, "Hosts"), r, b);
        place_outline(&look, b, r, false);
    });
    let g = look.glyphs();
    assert_eq!(buf[(4, 0)].symbol(), g.dashed_across);
    assert_eq!(buf[(19, 2)].symbol(), g.dashed_down);
    assert_eq!(
        buf[(4, 4)].fg,
        look.fill("dashboard-arrange.base.arranging.place", "outline")
    );
    assert!(row(&buf, 1).contains("Hosts"));
}

#[test]
fn the_aim_is_beside_a_panel_by_its_half_or_the_end() {
    let areas = [Rect::new(0, 0, 10, 4), Rect::new(11, 0, 10, 4)];
    let end = Some(Rect::new(0, 5, 21, 3));
    assert_eq!(
        arranged_aim(&areas, end, Position::new(2, 1)),
        Some(Aim::Panel { at: 0, after: false })
    );
    assert_eq!(
        arranged_aim(&areas, end, Position::new(17, 1)),
        Some(Aim::Panel { at: 1, after: true })
    );
    assert_eq!(arranged_aim(&areas, end, Position::new(3, 6)), Some(Aim::End));
    assert_eq!(arranged_aim(&areas, end, Position::new(10, 1)), None);
    assert_eq!(Aim::Panel { at: 1, after: true }.index(2), 2);
    let look = look();
    let buf = draw(22, 4, |b| {
        aim_line(&look, b, &areas, Aim::Panel { at: 1, after: false })
    });
    assert_eq!(buf[(10, 0)].symbol(), look.glyphs().box_heavy.down);
    assert_eq!(buf[(10, 3)].fg, look.fill("dashboard-arrange.base.aimed.aim", "ground"));
}

#[test]
fn a_grip_picks_its_panel_up_and_the_arrows_carry_it() {
    let look = look();
    let p = DashboardPanel::new(&look, "Hosts").arranged(Arranged::new(Span::Third));
    assert_eq!(p.key(PanelTool::Grip, key(Key::Enter)), PanelEvent::Lift);
    assert_eq!(p.key(PanelTool::Grip, key(Key::Char(' '))), PanelEvent::Lift);
    let mut c = ArrangeCarry::panel(1);
    assert_eq!(c.aim(4), None);
    assert_eq!(c.key(key(Key::Right), 4), ArrangeCarryEvent::Moved);
    assert_eq!(c.aim(4), Some(Aim::Panel { at: 2, after: true }));
    c.key(key(Key::Up), 4);
    c.key(key(Key::Left), 4);
    assert_eq!(c.aim(4), Some(Aim::Panel { at: 0, after: false }));
    assert_eq!(c.key(key(Key::Left), 4), ArrangeCarryEvent::Ignored);
    assert_eq!(c.key(key(Key::Char(' ')), 4), ArrangeCarryEvent::Drop(0));
    assert_eq!(c.key(key(Key::Escape), 4), ArrangeCarryEvent::Back);
    // A widget starts at the end and lands at any place up to it.
    let mut w = ArrangeCarry::widget(0, 3);
    assert_eq!(w.what, Carried::Widget(0));
    assert_eq!(w.aim(3), Some(Aim::End));
    assert_eq!(w.key(key(Key::Down), 3), ArrangeCarryEvent::Ignored);
    w.key(key(Key::Up), 3);
    assert_eq!(w.aim(3), Some(Aim::Panel { at: 2, after: false }));
    assert_eq!(w.key(key(Key::Enter), 3), ArrangeCarryEvent::Drop(2));
}

#[test]
fn edit_mode_holds_the_edits_in_a_draft() {
    let kept = vec![("hosts", Span::Half), ("runs", Span::Full)];
    let mut e = DashboardEdit::new(kept.clone()).default_layout(kept.clone());
    assert!(!e.editing());
    let look = look();
    let words = ArrangeEditWords::default();
    let names = |e: &DashboardEdit<(&str, Span)>| {
        e.actions(&look, ButtonSize::Sm, &words)
            .into_iter()
            .map(|(a, _)| a)
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&e), vec![EditAction::Edit]);
    e.press(EditAction::Edit);
    assert_eq!(names(&e), vec![EditAction::Reset, EditAction::Cancel, EditAction::Done]);
    assert!(e.is_default());
    // Reset is shut while the layout is the default, its reason the words.
    let reset = e.actions(&look, ButtonSize::Sm, &words).remove(0).1;
    assert_eq!(
        reset.tip().map(|t| t.words).as_deref(),
        Some("The dashboard is as it comes.")
    );
    e.layout_mut().swap(0, 1);
    assert!(e.changed());
    assert_eq!(e.kept(), &kept[..]);
    e.press(EditAction::Cancel);
    assert_eq!(e.layout(), &kept[..]);
    e.edit();
    e.change(vec![("runs", Span::Full)]);
    assert!(!e.is_default());
    e.press(EditAction::Reset);
    assert_eq!(e.layout(), &kept[..]);
    e.change(vec![("runs", Span::Full)]);
    assert_eq!(e.press(EditAction::Done), Some(vec![("runs", Span::Full)]));
    assert_eq!(e.layout(), &[("runs", Span::Full)][..]);
    // Done with nothing changed saves nothing.
    e.edit();
    assert_eq!(e.done(), None);
    assert_eq!(words.by_id("dashboardArrange.end"), Some("Drop here to add at the end"));
}

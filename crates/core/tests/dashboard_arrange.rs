//! An arranged dashboard's tools in a panel's head (proposal c35): the grip moving its panel a
//! place on `,` and `.` or the arrows, the size menu's widths, remove, their stops and names, the
//! head taking a second row in a narrow panel, and a drag carrying a panel over the others.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::Widget;
use sokkel_tui::dashboard::{arranged_drag, arranged_step};
use sokkel_tui::{
    ArrangeWords, Arranged, DashboardPanel, Item, Key, KeyPress, Look, MenuEvent, MenuState, PanelEvent, PanelRead,
    PanelTool, Scheme, Span, move_item, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn draw(area: Rect, p: &DashboardPanel<'_>) -> String {
    let mut buf = Buffer::empty(area);
    p.render(area, &mut buf);
    snapshot::text(&buf)
}

#[test]
fn an_arranged_panel_ends_its_head_in_the_grip_the_size_and_remove() {
    let look = look();
    let p = DashboardPanel::new(&look, "Runs per hour")
        .expandable(true)
        .menu_items([Item::new("Download CSV").into()])
        .arranged(Arranged::new(Span::Half));
    let area = Rect::new(0, 0, 60, 10);
    let l = p.layout(area);
    let (expand, menu) = (l.expand.unwrap(), l.menu.unwrap());
    let (grip, size, remove) = (l.grip.unwrap(), l.size.unwrap(), l.remove.unwrap());
    assert!(expand.x < menu.x && menu.x < grip.x && grip.x < size.x && size.x < remove.x);
    assert_eq!(remove.right(), area.right() - 2, "a pad column before the box's edge");
    assert_eq!((grip.width, grip.y), (3, 1), "three columns each, on the head's row");
    let shown = draw(area, &p);
    let g = look.glyphs();
    let head = shown.lines().nth(1).unwrap();
    for glyph in [g.grip, g.stretch, g.close] {
        assert!(head.contains(glyph), "{shown}");
    }
    assert!(head.contains("Runs per hour"), "{shown}");
    assert_eq!(
        p.stops(),
        vec![
            PanelTool::Expand,
            PanelTool::Menu,
            PanelTool::Grip,
            PanelTool::Size,
            PanelTool::Remove
        ],
        "the panel's own tools, then the arranged grid's"
    );
    assert_eq!(p.hit(area, Position::new(grip.x + 1, 1)), Some(PanelTool::Grip));
    assert_eq!(p.hit(area, Position::new(remove.x, 1)), Some(PanelTool::Remove));
    assert_eq!(p.tip(Some(PanelTool::Grip)).as_deref(), Some("Move Runs per hour"));
    assert_eq!(p.tip(Some(PanelTool::Size)).as_deref(), Some("Size of Runs per hour"));
    assert_eq!(p.tip(Some(PanelTool::Remove)).as_deref(), Some("Remove Runs per hour"));
    let named = DashboardPanel::new(&look, "p95").arranged(Arranged::new(Span::Third).label("Latency"));
    assert_eq!(named.tip(Some(PanelTool::Grip)).as_deref(), Some("Move Latency"));
}

#[test]
fn the_grip_moves_on_comma_and_period_and_the_arrows() {
    let look = look();
    let p = DashboardPanel::new(&look, "Hosts").arranged(Arranged::new(Span::Third));
    let key = |k: Key| p.key(PanelTool::Grip, KeyPress::new(k));
    assert_eq!(key(Key::Char(',')), PanelEvent::Move { later: false });
    assert_eq!(key(Key::Char('.')), PanelEvent::Move { later: true });
    assert_eq!(key(Key::Left), PanelEvent::Move { later: false });
    assert_eq!(key(Key::Up), PanelEvent::Move { later: false });
    assert_eq!(key(Key::Right), PanelEvent::Move { later: true });
    assert_eq!(key(Key::Down), PanelEvent::Move { later: true });
    assert_eq!(
        key(Key::Enter),
        PanelEvent::Ignored,
        "no pick-up: every move is a place"
    );
    assert_eq!(p.key(PanelTool::Size, KeyPress::new(Key::Down)), PanelEvent::Size);
    assert_eq!(p.key(PanelTool::Size, KeyPress::new(Key::Char(' '))), PanelEvent::Size);
    assert_eq!(p.key(PanelTool::Remove, KeyPress::new(Key::Enter)), PanelEvent::Remove);
    // Outside an arranged grid the grip is not there and binds nothing.
    let plain = DashboardPanel::new(&look, "Hosts");
    assert_eq!(
        plain.key(PanelTool::Grip, KeyPress::new(Key::Char('.'))),
        PanelEvent::Ignored
    );
    assert_eq!(plain.layout(Rect::new(0, 0, 40, 8)).grip, None);
    // Without sizes or remove, only the grip.
    let bare = DashboardPanel::new(&look, "Hosts").arranged(Arranged::new(Span::Third).sizes(false).removable(false));
    assert_eq!(bare.stops(), vec![PanelTool::Grip]);
    assert_eq!(
        bare.key(PanelTool::Remove, KeyPress::new(Key::Enter)),
        PanelEvent::Ignored
    );
}

#[test]
fn a_move_steps_a_place_and_says_where_it_landed() {
    assert_eq!(arranged_step(0, true, 3), Some(1));
    assert_eq!(arranged_step(2, false, 3), Some(1));
    assert_eq!(arranged_step(0, false, 3), None, "the first stays first");
    assert_eq!(arranged_step(2, true, 3), None, "the last stays last");
    let mut layout = vec!["hosts", "latency", "runs"];
    let to = arranged_step(0, true, layout.len()).unwrap();
    move_item(&mut layout, 0, to);
    assert_eq!(layout, ["latency", "hosts", "runs"]);
    let words = ArrangeWords::default();
    assert_eq!(words.moved("Hosts", to + 1, 3), "Hosts moved to 2 of 3");
    assert_eq!(words.by_id("dashboardArrange.size"), Some("Size of {panel}"));
    assert_eq!(words.by_id("dashboardArrange.spans.two-thirds"), Some("Two thirds"));
    assert_eq!(words.by_id("dashboardArrange.spans.wide"), None);
    // A drag carries the held panel onto the place of the one under the pointer.
    let areas = [Rect::new(0, 0, 20, 5), Rect::new(21, 0, 20, 5), Rect::new(0, 6, 41, 5)];
    assert_eq!(arranged_drag(&areas, 0, Position::new(30, 2)), Some(1));
    assert_eq!(arranged_drag(&areas, 0, Position::new(5, 2)), None, "over itself");
    assert_eq!(arranged_drag(&areas, 1, Position::new(20, 2)), None, "between panels");
}

#[test]
fn the_size_menu_offers_every_width_the_panels_own_chosen() {
    let look = look();
    let p = DashboardPanel::new(&look, "Hosts").arranged(Arranged::new(Span::Half));
    let menu = p.size_menu();
    let mut state = MenuState {
        open: true,
        highlight: 0,
        sub: None,
    };
    let anchor = p.layout(Rect::new(0, 0, 60, 10)).size.unwrap();
    let window = Rect::new(0, 0, 80, 24);
    let mut buf = Buffer::empty(window);
    menu.render(window, anchor, &mut buf, &state);
    let shown = snapshot::text(&buf);
    for words in ["Sixth", "Quarter", "Third", "Half", "Two thirds", "Full width"] {
        assert!(shown.contains(words), "{shown}");
    }
    let (m, _) = menu.areas(window, anchor, &state);
    assert_eq!(m.right(), anchor.right(), "lined up at its button's end");
    // Choosing a row names its width in Span::ALL.
    state.highlight = 5;
    assert_eq!(
        menu.handle(&mut state, KeyPress::new(Key::Enter)),
        MenuEvent::Action(5, None)
    );
    assert_eq!(Span::ALL[5], Span::Full);
    let chosen = shown.lines().find(|l| l.contains("Half")).unwrap();
    let other = shown.lines().find(|l| l.contains("Third")).unwrap();
    assert!(
        chosen.contains('\u{25CF}') && !other.contains('\u{25CF}'),
        "the chosen width's dot: {shown}"
    );
}

#[test]
fn a_narrow_head_gives_the_tools_a_row_of_their_own_and_keeps_the_title() {
    let look = look();
    let p = DashboardPanel::new(&look, "Runs by project")
        .subtitle("today")
        .stale("since 11:58")
        .menu(true)
        .arranged(Arranged::new(Span::Third));
    let wide = Rect::new(0, 0, 60, 10);
    assert!(!p.head_wraps(wide));
    let narrow = Rect::new(0, 0, 26, 10);
    assert!(p.head_wraps(narrow));
    let (l, lw) = (p.layout(narrow), p.layout(wide));
    assert_eq!(l.body.y, lw.body.y + 1, "the body a row lower");
    assert_eq!(l.grip.unwrap().y, 2, "the tools on the head's second row");
    let shown = draw(narrow, &p);
    let lines: Vec<&str> = shown.lines().collect();
    assert!(lines[1].contains("Runs by project"), "{shown}");
    assert!(
        lines[2].contains(look.glyphs().stale),
        "the stale mark on the second row: {shown}"
    );
    assert!(lines[2].contains(look.glyphs().grip), "{shown}");
    assert!(
        lines[3].starts_with(look.box_glyphs("radius-surface").tee_start),
        "the head's rule under both rows: {shown}"
    );
    // Too narrow for every tool: the panel's own give way before the arranged grid's.
    let tight = DashboardPanel::new(&look, "Hosts")
        .expandable(true)
        .menu(true)
        .arranged(Arranged::new(Span::Sixth));
    let l = tight.layout(Rect::new(0, 0, 22, 8));
    assert!(l.grip.is_some() && l.size.is_some() && l.remove.is_some());
    assert_eq!(l.expand, None);
    assert!(l.menu.unwrap().x >= 2, "inside the pad");
    // Failed, the stale mark goes and the head may stay one row.
    let failed = DashboardPanel::new(&look, "Hosts")
        .read(PanelRead::Failed(None))
        .arranged(Arranged::new(Span::Third));
    assert!(!failed.head_wraps(Rect::new(0, 0, 40, 10)));
}

#[test]
fn expanded_the_panel_draws_no_arranged_tools_and_a_held_grip_is_lit() {
    let look = look();
    let p = DashboardPanel::new(&look, "Runs per hour")
        .expandable(true)
        .arranged(Arranged::new(Span::Full).held(true));
    let window = Rect::new(0, 0, 120, 30);
    let mut buf = Buffer::empty(window);
    let r = p.render_expanded(window, &mut buf);
    assert!(!snapshot::text(&buf).contains(look.glyphs().grip));
    assert_eq!(p.clone().expanded(true).layout(r).grip, None);
    // Held, the grip stands on the tool's hover ground in foreground.
    let area = Rect::new(0, 0, 60, 8);
    let mut buf = Buffer::empty(area);
    p.render(area, &mut buf);
    let g = p.layout(area).grip.unwrap();
    let hover = look.terminal(look.paint("dashboard-panel.base.hover.tool", "ground").unwrap());
    assert_eq!(buf[(g.x, g.y)].bg, hover);
    assert_eq!(buf[(g.x + 1, g.y)].fg, look.terminal(look.color("foreground")));
}

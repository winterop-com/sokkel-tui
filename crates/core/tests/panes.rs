//! A workspace pane's parts: the pane tabs and the swatch picker.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use sokkel_tui::{
    Charset, Depth, Key, KeyPress, Look, PaneAction, PaneEvent, PaneFocus, PaneHit, PaneSide, PaneTab, PaneTabs,
    PaneTabsState, PaneTabsWords, Pointer, PointerKind, Scheme, Swatch, SwatchEvent, SwatchPicker, SwatchSize,
    SwatchState,
    popup::{Item, PopupRow},
    snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn buffer(w: u16, h: u16, draw: impl FnOnce(&mut ratatui::Frame)) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(draw).unwrap();
    term.backend().buffer().clone()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn at(kind: PointerKind, x: u16, y: u16) -> Pointer {
    Pointer {
        kind,
        at: Position::new(x, y),
    }
}

// Pane tabs.

fn tabs(look: &Look) -> Vec<PaneTab> {
    let g = look.glyphs();
    vec![
        PaneTab::new("runs", "Runs").icon(g.play).count(1200),
        PaneTab::new("jobs", "Jobs").icon(g.clock),
        PaneTab::new("log", "Run log").icon(g.list_filter).closable(true),
        PaneTab::new("hosts", "Hosts")
            .icon(g.settings)
            .disabled(true)
            .hint("No host reports yet"),
    ]
}

fn menu() -> Vec<PopupRow> {
    vec![
        PopupRow::Item(Item::new("Reload")),
        PopupRow::Item(Item::new("Close the pane")),
    ]
}

#[test]
fn pane_tabs_draw_small_capitals_counts_and_the_line_under_the_shown_tab() {
    let look = look();
    let strip = PaneTabs::new(&look, tabs(&look)).value(Some("jobs")).removable(true);
    let buf = buffer(60, 4, |f| {
        f.render_stateful_widget(&strip, Rect::new(0, 0, 60, 4), &mut PaneTabsState::new())
    });
    let tabs_row = row(&buf, 0);
    assert!(
        tabs_row.starts_with("  RUNS 1,200   JOBS   RUN LOG ×   HOSTS"),
        "{tabs_row}"
    );
    // The line spans the shown tab's words, a column in from each side; the rule runs on.
    let rule = row(&buf, 1);
    let jobs = tabs_row.find("JOBS").unwrap();
    let chars: Vec<char> = rule.chars().collect();
    assert_eq!(chars[jobs..jobs + 4].iter().collect::<String>(), "━━━━");
    assert_eq!(chars[jobs - 1], '─');
    assert_eq!(chars[jobs + 4], '─');
    // The shown tab in foreground, a rest one in muted-foreground, the disabled one in faint.
    let fg = look.terminal(look.paint("pane-tabs.base.selected.tab", "ink").unwrap());
    let muted = look.terminal(look.paint("pane-tabs.base.rest.tab", "ink").unwrap());
    let faint = look.terminal(look.paint("pane-tabs.base.disabled.tab", "ink").unwrap());
    assert_eq!(buf[(jobs as u16, 0)].fg, fg);
    assert_eq!(buf[(2, 0)].fg, muted);
    assert_eq!(buf[(tabs_row.find("HOSTS").unwrap() as u16, 0)].fg, faint);
}

#[test]
fn pane_tabs_stand_as_icons_where_the_labels_do_not_fit() {
    let look = look();
    let strip = PaneTabs::new(&look, tabs(&look));
    let l = strip.layout(Rect::new(0, 0, 24, 2), PaneFocus::None);
    assert!(l.icons);
    assert_eq!(l.tabs.len(), 4);
    // Focus on an icon tab says its label, and a disabled one's hint after it.
    let st = PaneTabsState::new().focused(PaneFocus::Tab(1));
    assert_eq!(strip.tip(&st, 24).unwrap().words, "Jobs");
    let st = PaneTabsState::new().focused(PaneFocus::Tab(3));
    assert_eq!(strip.tip(&st, 24).unwrap().words, "Hosts: No host reports yet");
    // Wide enough, the labels; and a disabled tab with labels says its hint alone.
    assert!(!strip.layout(Rect::new(0, 0, 80, 2), PaneFocus::None).icons);
    assert_eq!(strip.tip(&st, 80).unwrap().words, "No host reports yet");
    // One tab without an icon: the labels scroll to the shown tab.
    let mut some = tabs(&look);
    some[0].icon = None;
    let strip = PaneTabs::new(&look, some).value(Some("hosts"));
    let l = strip.layout(Rect::new(0, 0, 24, 2), PaneFocus::None);
    assert!(!l.icons);
    assert!(l.tabs.iter().any(|&(k, _)| k == 3));
    assert!(l.tabs.iter().all(|&(k, _)| k != 0));
}

#[test]
fn pane_tabs_keys_move_focus_show_and_close() {
    let look = look();
    let strip = PaneTabs::new(&look, tabs(&look))
        .value(Some("runs"))
        .removable(true)
        .add_button(true)
        .menu(menu());
    // Tab enters at the shown tab, then the add and more buttons, then leaves.
    assert_eq!(strip.stops(), vec![PaneFocus::Tab(0), PaneFocus::Add, PaneFocus::More]);
    let mut st = PaneTabsState::new().focused(PaneFocus::Tab(0));
    assert_eq!(strip.handle(&mut st, key(Key::Left)), PaneEvent::Moved);
    assert_eq!(st.focus, PaneFocus::Tab(3));
    assert_eq!(strip.handle(&mut st, key(Key::Right)), PaneEvent::Moved);
    assert_eq!(st.focus, PaneFocus::Tab(0));
    assert_eq!(strip.handle(&mut st, key(Key::End)), PaneEvent::Moved);
    // A disabled tab takes focus and is not shown.
    assert_eq!(strip.handle(&mut st, key(Key::Enter)), PaneEvent::Ignored);
    strip.handle(&mut st, key(Key::Home));
    strip.handle(&mut st, key(Key::Right));
    assert_eq!(strip.handle(&mut st, key(Key::Char(' '))), PaneEvent::Show(1));
    // Delete closes a closable tab only.
    assert_eq!(strip.handle(&mut st, key(Key::Delete)), PaneEvent::Ignored);
    strip.handle(&mut st, key(Key::Right));
    assert_eq!(strip.handle(&mut st, key(Key::Backspace)), PaneEvent::Remove(2));
    // Without onRemove nothing closes.
    let kept = PaneTabs::new(&look, tabs(&look));
    let mut st2 = PaneTabsState::new().focused(PaneFocus::Tab(2));
    assert_eq!(kept.handle(&mut st2, key(Key::Delete)), PaneEvent::Ignored);
    // Tab past the tabs, the add button, the menu.
    assert_eq!(strip.handle(&mut st, key(Key::Tab)), PaneEvent::Moved);
    assert_eq!(st.focus, PaneFocus::Add);
    assert_eq!(strip.handle(&mut st, key(Key::Enter)), PaneEvent::Add);
    strip.handle(&mut st, key(Key::Tab));
    assert_eq!(strip.handle(&mut st, key(Key::Enter)), PaneEvent::MenuOpened);
    assert!(st.menu.open);
    assert_eq!(strip.handle(&mut st, key(Key::Down)), PaneEvent::Moved);
    assert_eq!(strip.handle(&mut st, key(Key::Enter)), PaneEvent::MenuAction(1));
    assert!(!st.menu.open);
    assert_eq!(strip.handle(&mut st, key(Key::Tab)), PaneEvent::Ignored);
    // Ctrl and Alt chords are not the strip's.
    let mut alt = key(Key::Right);
    alt.alt = true;
    assert_eq!(strip.handle(&mut st, alt), PaneEvent::Ignored);
}

#[test]
fn pane_tabs_presses_show_close_and_open_the_add_menu() {
    let look = look();
    let strip = PaneTabs::new(&look, tabs(&look))
        .value(Some("runs"))
        .removable(true)
        .add_menu([PopupRow::Item(Item::new("Hosts"))])
        .menu(menu())
        .end(3);
    let window = Rect::new(0, 0, 60, 12);
    let mut st = PaneTabsState::new();
    let area = Rect::new(0, 0, 60, 4);
    buffer(60, 12, |f| f.render_stateful_widget(&strip, area, &mut st));
    let place = |st: &PaneTabsState, hit: PaneHit| st.areas().iter().find(|(h, _)| *h == hit).unwrap().1;
    let jobs = place(&st, PaneHit::Tab(1));
    assert_eq!(
        strip.pointer(&mut st, window, at(PointerKind::Press, jobs.x + 1, 0)),
        PaneEvent::Show(1)
    );
    assert_eq!(st.focus, PaneFocus::Tab(1));
    let close = place(&st, PaneHit::Close(2));
    assert_eq!(
        strip.pointer(&mut st, window, at(PointerKind::Move, close.x, 0)),
        PaneEvent::Hovered
    );
    assert_eq!(strip.tip(&st, 60).unwrap().words, "Close Run log");
    assert_eq!(
        strip.pointer(&mut st, window, at(PointerKind::Press, close.x, 0)),
        PaneEvent::Remove(2)
    );
    // The add button opens its menu in place of onAdd; the app's end keeps its columns.
    let add = place(&st, PaneHit::Add);
    let more = place(&st, PaneHit::More);
    let l = strip.layout(area, st.focus);
    assert_eq!(l.end.width, 3);
    assert!(add.right() < more.x && more.right() < l.end.x);
    assert_eq!(
        strip.pointer(&mut st, window, at(PointerKind::Press, add.x + 1, 0)),
        PaneEvent::MenuOpened
    );
    assert_eq!(strip.handle(&mut st, key(Key::Enter)), PaneEvent::AddMenu(0));
    // The panel is the rows under the strip.
    assert_eq!(l.content, Rect::new(0, 2, 60, 2));
}

#[test]
fn pane_tabs_close_by_a_middle_click_and_hand_out_a_drag_and_each_tab() {
    let look = look();
    let strip = PaneTabs::new(&look, tabs(&look)).value(Some("runs")).removable(true);
    let window = Rect::new(0, 0, 60, 12);
    let area = Rect::new(0, 0, 60, 4);
    let mut st = PaneTabsState::new();
    // renderTab: each tab drawn is handed over with its cells, to draw over.
    let mut handed = Vec::new();
    let buf = buffer(60, 12, |f| {
        strip.render_with(area, f.buffer_mut(), &mut st, |tab, r, buf| {
            handed.push((tab.id.clone(), r));
            if tab.id == "jobs" {
                buf[(r.x, r.y)].set_symbol("*");
            }
        })
    });
    let ids: Vec<&str> = handed.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["runs", "jobs", "log", "hosts"]);
    let place = |st: &PaneTabsState, hit: PaneHit| st.areas().iter().find(|(h, _)| *h == hit).unwrap().1;
    assert_eq!(handed[1].1, place(&st, PaneHit::Tab(1)));
    assert!(row(&buf, 0).contains("*JOBS"), "{:?}", row(&buf, 0));
    // A middle click closes a closable tab, on its words or its x, and nothing else.
    let log = place(&st, PaneHit::Tab(2));
    assert_eq!(
        strip.pointer(&mut st, window, at(PointerKind::MiddlePress, log.x + 1, 0)),
        PaneEvent::Remove(2)
    );
    let close = place(&st, PaneHit::Close(2));
    assert_eq!(
        strip.pointer(&mut st, window, at(PointerKind::MiddlePress, close.x, 0)),
        PaneEvent::Remove(2)
    );
    let jobs = place(&st, PaneHit::Tab(1));
    assert_eq!(
        strip.pointer(&mut st, window, at(PointerKind::MiddlePress, jobs.x + 1, 0)),
        PaneEvent::Ignored,
        "not closable"
    );
    assert_eq!(st.focus, PaneFocus::None, "a middle click takes no focus");
    // A drag that starts on a tab carries it, wherever the pointer goes, until it is let go.
    assert_eq!(
        strip.pointer(&mut st, window, at(PointerKind::Press, jobs.x + 1, 0)),
        PaneEvent::Show(1)
    );
    assert_eq!(st.carrying(), None);
    assert_eq!(
        strip.pointer(&mut st, window, at(PointerKind::Drag, 20, 8)),
        PaneEvent::Carry(1, Position::new(20, 8))
    );
    assert_eq!(st.carrying(), Some(1));
    assert_eq!(
        strip.pointer(&mut st, window, at(PointerKind::Release, 30, 9)),
        PaneEvent::Drop(1, Position::new(30, 9))
    );
    assert_eq!(st.carrying(), None);
    // A press let go without a drag is no drop.
    strip.pointer(&mut st, window, at(PointerKind::Press, jobs.x + 1, 0));
    assert_eq!(
        strip.pointer(&mut st, window, at(PointerKind::Release, jobs.x + 1, 0)),
        PaneEvent::Ignored
    );
}

#[test]
fn pane_tabs_menu_opens_up_from_a_bottom_pane() {
    let look = look();
    let draw = |side: PaneSide| {
        let strip = PaneTabs::new(&look, tabs(&look)).menu(menu()).side(side);
        let mut st = PaneTabsState::new().focused(PaneFocus::More);
        let buf = buffer(60, 20, |f| {
            let area = Rect::new(0, 8, 60, 2);
            f.render_stateful_widget(&strip, area, &mut st);
            strip.handle(&mut st, key(Key::Enter));
            strip.render_menu(f.area(), f.buffer_mut(), &st);
        });
        let text = snapshot::text(&buf);
        text.lines().position(|l| l.contains("Reload")).unwrap()
    };
    assert!(draw(PaneSide::Bottom) < 8);
    assert!(draw(PaneSide::Left) > 8);
}

#[test]
fn pane_tabs_actions_and_focus_without_color() {
    let look = look();
    let g = look.glyphs();
    let strip = PaneTabs::new(
        &look,
        [
            PaneTab::new("console", "Console").action(PaneAction::new(g.copy, "Copy the output")),
            PaneTab::new("problems", "Problems"),
        ],
    );
    assert_eq!(strip.stops(), vec![PaneFocus::Tab(0), PaneFocus::Action(0)]);
    let mut st = PaneTabsState::new().focused(PaneFocus::Action(0));
    assert_eq!(strip.handle(&mut st, key(Key::Enter)), PaneEvent::Action(0, 0));
    assert_eq!(strip.tip(&st, 60).unwrap().words, "Copy the output");
    // Without color the focused tab is in reverse video; in ASCII the line is `=`.
    let bare = look.clone().with_depth(Depth::None).with_charset(Charset::Ascii);
    let strip = PaneTabs::new(
        &bare,
        [PaneTab::new("console", "Console"), PaneTab::new("p", "Problems")],
    );
    let mut st = PaneTabsState::new().focused(PaneFocus::Tab(1));
    let buf = buffer(40, 2, |f| {
        f.render_stateful_widget(&strip, Rect::new(0, 0, 40, 2), &mut st)
    });
    let x = row(&buf, 0).find("PROBLEMS").unwrap() as u16;
    assert!(buf[(x, 0)].modifier.contains(Modifier::REVERSED));
    assert!(row(&buf, 1).starts_with("--=======-"), "{}", row(&buf, 1));
    assert_eq!(PaneTabsWords::default().close("Console"), "Close Console");
    assert_eq!(PaneTabsWords::default().by_id("paneTabs.add"), Some("Add a tab"));
}

// Swatch picker.

fn skies() -> Vec<Swatch> {
    vec![
        Swatch::new("dawn", "Harbor dawn"),
        Swatch::new("noon", "Juniper noon"),
        Swatch::new("dusk", "Larkspur dusk"),
    ]
}

#[test]
fn swatch_picker_lays_tiles_at_their_least_width_and_leaves_the_picture_to_the_app() {
    let look = look();
    let picker = SwatchPicker::new(&look, skies()).value(Some("noon"));
    // md is 10 columns at least, a column apart: 54 columns hold five places, three used.
    assert_eq!(picker.columns(54), 5);
    let tiles = picker.layout(Rect::new(0, 0, 54, 40));
    assert_eq!(tiles[0].width, 10);
    assert_eq!(tiles[1].x, 11);
    // The picture is 4 by 3 by the cell's shape inside the ring's box.
    let pics = picker.pictures(Rect::new(0, 0, 54, 40));
    assert_eq!(pics[0].1, Rect::new(2, 1, 6, 2));
    assert_eq!(picker.height(54), 5);
    let lg = SwatchPicker::new(&look, skies()).size(SwatchSize::Lg);
    assert_eq!(lg.columns(32), 2);
    assert_eq!(lg.height(32), 2 * lg.layout(Rect::new(0, 0, 32, 99))[0].height);
    // 38 columns: three tiles of 12, their pictures 8 by 3.
    let buf = buffer(40, 7, |f| {
        f.render_stateful_widget(&picker, Rect::new(1, 0, 38, 7), &mut SwatchState::new())
    });
    // The chosen one's box heavy, the others rounded; the names cut with the ellipsis.
    assert!(row(&buf, 0).contains("┏"), "{}", row(&buf, 0));
    assert!(row(&buf, 0).contains("╭"));
    assert!(row(&buf, 5).contains("Juniper n…"), "{}", row(&buf, 5));
    // The picture's cells on terminal's ground until the app draws them.
    assert_eq!(buf[(3, 1)].bg, look.token("terminal"));
}

#[test]
fn swatch_picker_arrows_choose_and_wrap() {
    let look = look();
    let picker = SwatchPicker::new(&look, skies()).value(Some("dawn")).label("Sky");
    let mut st = SwatchState::new();
    assert_eq!(picker.handle(&mut st, key(Key::Right)), SwatchEvent::Ignored);
    st.focused = true;
    assert_eq!(picker.handle(&mut st, key(Key::Right)), SwatchEvent::Choose(1));
    assert_eq!(picker.handle(&mut st, key(Key::Down)), SwatchEvent::Choose(1));
    assert_eq!(picker.handle(&mut st, key(Key::Left)), SwatchEvent::Choose(2));
    assert_eq!(picker.handle(&mut st, key(Key::Up)), SwatchEvent::Choose(2));
    assert_eq!(picker.tip(&st).unwrap(), "Sky: Harbor dawn");
    // None chosen: focus on the first, Space chooses it.
    let none = SwatchPicker::new(&look, skies());
    assert_eq!(none.focus_tile(), 0);
    assert_eq!(none.handle(&mut st, key(Key::Char(' '))), SwatchEvent::Choose(0));
    // Disabled takes no key and no press.
    let shut = SwatchPicker::new(&look, skies()).disabled(true);
    assert_eq!(shut.handle(&mut st, key(Key::Right)), SwatchEvent::Ignored);
    let mut st = SwatchState::new();
    buffer(40, 7, |f| {
        f.render_stateful_widget(&shut, Rect::new(1, 0, 38, 7), &mut st)
    });
    assert_eq!(
        shut.pointer(&mut st, at(PointerKind::Press, 3, 1)),
        SwatchEvent::Ignored
    );
}

#[test]
fn swatch_picker_press_chooses_and_focus_rings_the_tile() {
    let look = look();
    let picker = SwatchPicker::new(&look, skies()).value(Some("noon"));
    let mut st = SwatchState::new();
    buffer(40, 7, |f| {
        f.render_stateful_widget(&picker, Rect::new(1, 0, 38, 7), &mut st)
    });
    // The tiles at 1, 14 and 27, twelve wide; the gap between them is no tile's.
    assert_eq!(
        picker.pointer(&mut st, at(PointerKind::Move, 13, 2)),
        SwatchEvent::Ignored
    );
    assert_eq!(
        picker.pointer(&mut st, at(PointerKind::Move, 30, 2)),
        SwatchEvent::Hovered
    );
    assert_eq!(st.hover, Some(2));
    assert_eq!(
        picker.pointer(&mut st, at(PointerKind::Press, 30, 2)),
        SwatchEvent::Choose(2)
    );
    assert!(st.focused);
    let buf = buffer(40, 7, |f| {
        f.render_stateful_widget(&picker, Rect::new(1, 0, 38, 7), &mut st)
    });
    // The ring beside the chosen tile on each of its rows.
    let g = look.glyphs();
    for y in 0..6 {
        assert_eq!(buf[(13, y)].symbol(), g.ring_start);
        assert_eq!(buf[(26, y)].symbol(), g.ring_end);
    }
    // Without color the chosen name is bold and the focused one reversed.
    let bare = look.clone().with_depth(Depth::None);
    let picker = SwatchPicker::new(&bare, skies()).value(Some("noon"));
    let mut st = SwatchState::new().focused(true);
    let buf = buffer(40, 7, |f| {
        f.render_stateful_widget(&picker, Rect::new(1, 0, 38, 7), &mut st)
    });
    assert!(buf[(15, 5)].modifier.contains(Modifier::BOLD));
    assert!(buf[(15, 5)].modifier.contains(Modifier::REVERSED));
}

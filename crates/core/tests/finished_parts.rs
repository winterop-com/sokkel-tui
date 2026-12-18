//! The partly drawn parts brought to their specs (proposal c14): the banner's actions and dismiss,
//! the detail pane's section actions and wide facts, the side panel's head and edge, the dropdown
//! menu's radio dots, inset, alignment and scrolling, the palette's description, tones, ranks and
//! filters, the dashboard panel's actions, menu, expanded dialog and tips, the chart's legend,
//! marks and targets, the rail's body, the table's select editor, and words by message id.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::{StatefulWidget, Widget};
use sokkel_tui::app::{Chrome, Cx, ShellApp};
use sokkel_tui::{
    Banner, BannerHit, BannerTone, BannerWords, BodyPlaces, Cell, ChartLine, ChartWords, Column, Command, CommandGroup,
    CommandPalette, CommandTone, DashboardPanel, DetailPane, DropdownMenu, Item, Key, KeyPress, Legend, Look,
    MenuAlign, MenuState, PaletteFilter, PaletteState, PaletteWords, PaneSection, PanelEvent, PanelRead, PanelTab,
    PanelTool, PanelWords, PopupRow, Rail, RailBody, RailEntry, RailGroup, RailView, RailWords, Row, Scheme, Series,
    Shell, ShellState, SidePanel, SidePanelEvent, SidePanelWords, StatusLine, Table, TableEvent, TableState,
    TableWords, TimeSeriesPanel, TopBar, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn text(buf: &Buffer) -> String {
    snapshot::text(buf)
}

fn draw(w: u16, h: u16, widget: impl Widget) -> String {
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    widget.render(buf.area, &mut buf);
    text(&buf)
}

#[test]
fn a_banner_ends_in_its_actions_and_its_dismiss() {
    let look = look();
    let b = Banner::new(&look, BannerTone::Critical, "The server is not answering")
        .actions(["Retry"])
        .dismiss(true);
    let row = Rect::new(0, 0, 80, 1);
    let l = b.layout(row);
    let dismiss = l.dismiss.expect("a dismiss");
    assert_eq!(
        (dismiss.width, dismiss.right()),
        (3, 79),
        "three columns, a column from the end"
    );
    let (_, retry) = l.actions[0];
    assert_eq!(retry.right() + 1, dismiss.x, "the actions a column before the dismiss");
    assert!(l.words.right() < retry.x, "the words a column before the actions");
    let shown = draw(80, 1, &b);
    assert!(
        shown.contains("The server is not answering") && shown.contains("Retry"),
        "{shown}"
    );
    assert!(shown.contains(look.glyphs().close), "the x: {shown}");
    assert_eq!(b.hit(row, Position::new(dismiss.x + 1, 0)), Some(BannerHit::Dismiss));
    assert_eq!(b.hit(row, Position::new(retry.x, 0)), Some(BannerHit::Action(0)));
    assert_eq!(
        b.stops(),
        vec![BannerHit::Action(0), BannerHit::Dismiss],
        "the row's order"
    );
    // The dismiss says its name in the status line while it has focus; the mark is the tone's.
    assert_eq!(
        b.clone().focused(Some(BannerHit::Dismiss)).focus_tip().as_deref(),
        Some("Dismiss")
    );
    assert!(b.cut(40), "the end's controls count against the words");
    let good = draw(40, 1, &Banner::new(&look, BannerTone::Good, "Back"));
    assert!(good.contains(look.glyphs().circle_check), "{good}");
    assert_eq!(BannerWords::default().by_id("banner.dismiss"), Some("Dismiss"));
}

/// An app with a banner that can be dismissed, and a Retry.
#[derive(Default)]
struct Disconnected {
    dismissed: bool,
    retried: usize,
}

impl ShellApp for Disconnected {
    fn chrome<'a>(&'a self, look: &'a Look) -> Chrome<'a> {
        Chrome {
            rail: Rail::new(look, "T", "Tidevann"),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look)),
        }
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut Cx) {
        let words = format!("retried {} dismissed {}", self.retried, self.dismissed);
        f.buffer_mut()
            .set_string(area.x, area.y, words, ratatui::style::Style::new());
    }

    fn banner(&self) -> Option<(BannerTone, String)> {
        (!self.dismissed).then(|| (BannerTone::Critical, "harbor.example.org is not answering".into()))
    }

    fn banner_actions(&self) -> Vec<String> {
        vec!["Retry".into()]
    }

    fn banner_dismissible(&self) -> bool {
        true
    }

    fn banner_action(&mut self, _action: usize) {
        self.retried += 1;
    }

    fn banner_open_change(&mut self, open: bool) {
        self.dismissed = !open;
    }
}

#[test]
fn tab_reaches_the_banners_controls_and_enter_presses_them() {
    let keys = |names: &[&str]| -> Vec<KeyPress> { names.iter().filter_map(|k| KeyPress::named(k)).collect() };
    let shot = |names: &[&str]| {
        text(&sokkel_tui::app::shot(
            Disconnected::default(),
            look(),
            (120, 30),
            |_| {},
            &keys(names),
        ))
    };
    let at_rest = shot(&[]);
    assert!(at_rest.contains("retried 0 dismissed false"), "{at_rest}");
    // Tab goes along the frame's stops; somewhere along it are Retry, then the dismiss.
    let pressed = (1..8)
        .map(|n| {
            let mut k = vec!["tab"; n];
            k.push("enter");
            shot(&k)
        })
        .collect::<Vec<_>>();
    assert!(
        pressed.iter().any(|s| s.contains("retried 1")),
        "Retry reached and pressed"
    );
    assert!(
        pressed
            .iter()
            .any(|s| s.contains("dismissed true") && !s.contains("is not answering")),
        "the dismiss reached and pressed: the banner gone"
    );
}

#[test]
fn a_detail_pane_holds_section_actions_wide_facts_and_a_term_width() {
    let look = look();
    let pane = DetailPane::new(&look).sections([
        PaneSection::new("Run")
            .actions(["Clear"])
            .facts([("State", Some("failed")), ("By", Some("ada"))])
            .wide_fact("Log", Some("s3://harbor.example.org/runs/nightly-export/1200.log")),
        PaneSection::new("Host").facts([("Host", Some("juniper.example.org"))]),
    ]);
    let area = Rect::new(0, 0, 40, pane.height(40));
    let l = pane.layout(area);
    let ((s, k), clear) = l.section_actions[0];
    assert_eq!((s, k), (0, 0));
    assert_eq!(clear.right(), 38, "at the heading row's end, inside the pad");
    let mut buf = Buffer::empty(area);
    (&pane).render(area, &mut buf);
    let lines: Vec<String> = text(&buf).lines().map(String::from).collect();
    let log = lines
        .iter()
        .position(|l| l.trim() == "Log")
        .expect("the wide term on a row of its own");
    assert!(
        lines[log + 1].trim_start().starts_with("s3://"),
        "its value under it: {lines:?}"
    );
    assert_eq!(pane.press_section(area, Position::new(clear.x, clear.y)), Some((0, 0)));
    // A term width the app names holds the column.
    let held = DetailPane::new(&look)
        .term_width(Some(10))
        .sections([PaneSection::new("Run").facts([("By", Some("ada"))])]);
    let shown = draw(40, held.height(40), &held);
    let by = shown.lines().find(|l| l.contains("By")).unwrap();
    assert_eq!(
        by.find("ada").unwrap() - by.find("By").unwrap(),
        12,
        "10 columns and the gap: {by:?}"
    );
}

#[test]
fn a_side_panels_head_holds_its_tabs_or_its_title() {
    let look = look();
    let tabs = [
        PanelTab::new("detail", "Detail").icon("i"),
        PanelTab::new("log", "Log").icon("l"),
    ];
    let head = SidePanel::new(&look, tabs.clone()).active(1);
    let area = Rect::new(1, 0, 40, 10);
    let l = head.layout(area);
    assert_eq!(l.tabs.len(), 2);
    assert_eq!(l.tabs[0].1.x, 2, "a column at the head's start");
    assert_eq!(l.tabs[1].1.x, l.tabs[0].1.right() + 1, "a column apart");
    assert_eq!(
        l.content,
        Rect::new(1, 2, 40, 8),
        "the content under the head and its rule"
    );
    let mut buf = Buffer::empty(Rect::new(0, 0, 41, 10));
    head.render(area, &mut buf, true);
    let bx = look.box_glyphs("radius-surface");
    assert_eq!(buf[(0, 1)].symbol(), bx.tee_start, "the rule meets the edge in a tee");
    let sel = look.paint("side-panel.base.selected.tab", "ground").unwrap();
    assert_eq!(
        buf[(l.tabs[1].1.x, 0)].bg,
        look.terminal(sel),
        "the shown tab on secondary"
    );
    // The keys: Left and Right wrap without showing, Enter shows.
    assert_eq!(head.key(0, KeyPress::new(Key::Left)), SidePanelEvent::Focus(1));
    assert_eq!(head.key(1, KeyPress::new(Key::Right)), SidePanelEvent::Focus(0));
    assert_eq!(head.key(0, KeyPress::new(Key::Enter)), SidePanelEvent::Show(0));
    // Labels that do not fit stand as their icons, each named in the status line: the head keeps
    // a column at its start and 6 at its end for the shell's panel toggle, so 7 of 14 are theirs.
    let narrow = Rect::new(0, 0, 14, 4);
    assert_eq!(
        head.layout(narrow)
            .tabs
            .iter()
            .map(|(_, r)| r.width)
            .collect::<Vec<_>>(),
        [3, 3]
    );
    assert_eq!(head.tip(narrow, 0).as_deref(), Some("Detail"));
    // In the sheet the end keeps a column (headEndSheet); the panel strip's sheet heads it with
    // its title, the strip holding the tabs; the sheet over the page keeps its tabs.
    let wide = SidePanel::new(&look, tabs.clone()).active(1);
    let many = SidePanel::new(
        &look,
        (0..8).map(|k| PanelTab::new(format!("t{k}"), format!("Tab {k}"))),
    );
    let row = Rect::new(0, 0, 30, 4);
    let last = many.layout(row).tabs.last().unwrap().1;
    assert!(last.right() <= 30 - 6, "a tab never runs under the toggle: {last:?}");
    let sheet = wide.clone().strip_sheet(true).layout(row).title.unwrap();
    assert_eq!((sheet.x, sheet.right()), (1, 29), "a column at each end in the sheet");
    let over = wide.sheet(true).layout(row);
    assert!(over.title.is_none() && over.tabs.len() == 2, "{over:?}");
    // One tab with soleTab title: its label is the head.
    let titled = SidePanel::new(&look, [PanelTab::new("detail", "nightly-export")]);
    assert!(titled.titled() && titled.layout(area).title.is_some());
    assert_eq!(SidePanel::sizes(), (33, 42, 76), "280, 352 and 640 px");
    assert_eq!(
        SidePanelWords::default().by_id("sidePanel.resize"),
        Some("Resize the side panel")
    );
}

#[test]
fn a_side_panels_edge_resizes_it_by_its_keys() {
    let look = look();
    let shell = Shell::new(
        &look,
        Rail::new(&look, "T", "Tidevann"),
        TopBar::new(&look),
        StatusLine::new(&look),
    )
    .panel(Some(42))
    .panel_head(Some(SidePanel::new(&look, [PanelTab::new("d", "Detail")])));
    let mut state = ShellState::default();
    let window = Rect::new(0, 0, 200, 30);
    let mut buf = Buffer::empty(window);
    shell.render(window, &mut buf, &mut state);
    let edge = state.panel_edge_area().expect("a resize edge");
    assert_eq!(edge.x, 200 - 42);
    let room = state.panel_area().unwrap();
    assert_eq!(room.y, edge.y + 2, "the content under the head");
    assert!(state.panel_edge_key(KeyPress::new(Key::Left)), "Left widens it");
    shell.render(window, &mut buf, &mut state);
    assert_eq!(state.panel_edge_area().unwrap().x, 200 - 44, "16 px wider");
    state.panel_edge_key(KeyPress::new(Key::End));
    shell.render(window, &mut buf, &mut state);
    assert_eq!(state.panel_edge_area().unwrap().x, 200 - 76, "the widest");
    state.panel_edge_key(KeyPress::new(Key::Enter));
    assert_eq!(state.panel_size, None, "Enter puts the app's width back");
}

fn radio_menu(look: &Look) -> DropdownMenu<'_> {
    DropdownMenu::new(
        look,
        [
            PopupRow::Label("Scheme".into()),
            Item::new("Light").radio(false).into(),
            Item::new("Dark").radio(true).into(),
            PopupRow::Separator,
            Item::new("Export").inset().into(),
        ],
    )
}

#[test]
fn a_menus_labels_and_inset_rows_step_in_by_the_gutter() {
    let look = look();
    let m = radio_menu(&look);
    let st = MenuState {
        open: true,
        highlight: 1,
        sub: None,
    };
    let window = Rect::new(0, 0, 40, 12);
    let mut buf = Buffer::empty(window);
    m.render(window, Rect::new(0, 0, 10, 1), &mut buf, &st);
    let lines: Vec<String> = text(&buf).lines().map(String::from).collect();
    let at = |w: &str| lines.iter().find_map(|l| l.find(w)).unwrap();
    assert_eq!(at("Scheme"), at("Light"), "the label's words level with the rows'");
    assert_eq!(at("Export"), at("Light"), "an inset row too");
}

#[test]
fn a_menu_lines_up_with_its_trigger_and_scrolls_when_taller_than_the_window() {
    let look = look();
    let window = Rect::new(0, 0, 60, 8);
    let anchor = Rect::new(40, 0, 10, 1);
    let end = radio_menu(&look).align(MenuAlign::End);
    let st = MenuState {
        open: true,
        highlight: 1,
        sub: None,
    };
    let (area, _) = end.areas(window, anchor, &st);
    assert_eq!(area.right(), anchor.right(), "lined up at its end");
    // At most the window less 2 columns.
    let wide = DropdownMenu::new(&look, [Item::new("x".repeat(80)).into()]);
    assert_eq!(wide.areas(window, anchor, &st).0.width, 58);
    // Taller than its room it scrolls, the highlight kept in view.
    let many: Vec<PopupRow> = (0..20).map(|k| Item::new(format!("row {k}")).into()).collect();
    let tall = DropdownMenu::new(&look, many);
    let st = MenuState {
        open: true,
        highlight: 15,
        sub: None,
    };
    let mut buf = Buffer::empty(window);
    tall.render(window, Rect::new(0, 0, 10, 1), &mut buf, &st);
    let shown = text(&buf);
    assert!(shown.contains("row 15") && !shown.contains("row 0 "), "{shown}");
    let (area, _) = tall.areas(window, Rect::new(0, 0, 10, 1), &st);
    let row15 = shown.lines().position(|l| l.contains("row 15")).unwrap() as u16;
    assert_eq!(
        tall.hit(window, Rect::new(0, 0, 10, 1), Position::new(area.x + 2, row15), &st),
        Some((15, None))
    );
}

#[test]
fn the_pointer_on_a_submenu_row_opens_its_submenu() {
    let look = look();
    let m = DropdownMenu::new(&look, [Item::new("Run now").into(), Item::new("Run with").into()])
        .submenu(1, [Item::new("harbor").into(), Item::new("juniper").into()]);
    let mut st = MenuState {
        open: true,
        highlight: 0,
        sub: None,
    };
    m.hover(&mut st, (1, None));
    assert_eq!(st.sub, Some((1, 0)), "subOpen by the pointer");
}

fn palette_groups() -> Vec<CommandGroup> {
    vec![
        CommandGroup::new(
            "Jobs",
            [
                Command::new("open-export", "nightly-export")
                    .kind("Job")
                    .hint("every night"),
                Command::new("open-sync", "sync-inventory")
                    .kind("Job")
                    .hint("failed twice")
                    .tone(CommandTone::Critical),
            ],
        )
        .kind("Job")
        .verb("Open")
        .rank(2),
        CommandGroup::new("General", [Command::new("settings", "Settings")]).rank(1),
    ]
}

#[test]
fn a_palette_lists_by_rank_says_its_description_and_leaves_its_groups_kind_off() {
    let look = look();
    let p = CommandPalette::new(&look, palette_groups())
        .description("Choose a job to open")
        .foot("Tidevann", None);
    let mut st = PaletteState::default();
    let window = Rect::new(0, 0, 100, 30);
    let area = p.area(window, &st);
    let mut buf = Buffer::empty(window);
    p.render(area, &mut buf, &mut st);
    let shown = text(&buf);
    let lines: Vec<&str> = shown.lines().collect();
    let row = |w: &str| lines.iter().position(|l| l.contains(w)).unwrap();
    assert!(
        row("Choose a job to open") < row("Search or run a command"),
        "the description over the search"
    );
    assert!(row("General") < row("Jobs"), "listed by rank");
    assert!(
        !lines[row("nightly-export")].contains("Job "),
        "the group's kind is left off its rows"
    );
    // The hint in its tone's ink.
    let crit = look.paint("command-palette.base.critical.hint", "ink").unwrap();
    let y = row("failed twice") as u16;
    let x = lines[y as usize].find("failed twice").unwrap() as u16;
    assert_eq!(buf[(x, y)].fg, look.terminal(crit));
    // The active row's group verb beside Enter in the foot, once a job is active.
    st.query = "night".into();
    let mut buf = Buffer::empty(window);
    let area = p.area(window, &st);
    p.render(area, &mut buf, &mut st);
    assert!(text(&buf).contains("Open"), "{}", text(&buf));
}

#[test]
fn a_palette_matches_every_term_with_the_terms_filter() {
    let look = look();
    let groups = vec![CommandGroup::new(
        "Jobs",
        [
            Command::new("a", "Run nightly-export"),
            Command::new("b", "Run sync-inventory"),
        ],
    )];
    let terms = CommandPalette::new(&look, groups.clone()).filter(PaletteFilter::Terms);
    assert_eq!(terms.matches("run export"), vec![(0, vec![0])], "every word typed");
    assert!(terms.matches("rn").is_empty(), "no letters in order");
    let fuzzy = CommandPalette::new(&look, groups);
    assert!(!fuzzy.matches("rn").is_empty());
    assert_eq!(
        PaletteWords::default().see_all_for("harbor"),
        "See all results for \u{201c}harbor\u{201d}"
    );
    assert_eq!(PaletteWords::default().by_id("paletteSearch.retry"), Some("Retry"));
}

#[test]
fn a_dashboard_panel_holds_actions_a_menu_and_opens_expanded() {
    let look = look();
    let p = DashboardPanel::new(&look, "Runs per hour")
        .actions(["Refresh"])
        .expandable(true)
        .menu_items([
            Item::new("Download CSV").into(),
            Item::new("Remove").destructive().into(),
        ]);
    let area = Rect::new(0, 0, 60, 10);
    let shown = draw(60, 10, &p);
    assert!(
        shown.contains("Refresh") && shown.contains(look.glyphs().maximize),
        "{shown}"
    );
    let bx = look.box_glyphs("radius-surface");
    assert!(
        shown.lines().nth(2).unwrap().starts_with(bx.tee_start),
        "the head's rule in tees: {shown}"
    );
    let actions = p.action_areas(area);
    let l = p.layout(area);
    assert!(
        actions[0].1.right() < l.expand.unwrap().x,
        "the actions before the tools"
    );
    assert_eq!(
        p.hit(area, Position::new(actions[0].1.x, 1)),
        Some(PanelTool::Action(0))
    );
    assert_eq!(
        p.stops(),
        vec![PanelTool::Action(0), PanelTool::Expand, PanelTool::Menu],
        "the actions, then the tools"
    );
    assert_eq!(p.key(PanelTool::Menu, KeyPress::new(Key::Down)), PanelEvent::Menu);
    assert_eq!(p.key(PanelTool::Expand, KeyPress::new(Key::Enter)), PanelEvent::Expand);
    assert_eq!(p.tip(Some(PanelTool::Menu)).as_deref(), Some("Panel actions"));
    // The panel menu, lined up at its button's end, at least 176 px wide.
    let menu = l.menu.unwrap();
    let st = MenuState {
        open: true,
        highlight: 0,
        sub: None,
    };
    let (m, _) = p.dropdown().areas(Rect::new(0, 0, 80, 24), menu, &st);
    assert_eq!(m.right(), menu.right());
    assert!(m.width >= 21);
    // Expanded: the panel over the window, no expand tool.
    let window = Rect::new(0, 0, 120, 30);
    let mut buf = Buffer::empty(window);
    let r = p.render_expanded(window, &mut buf);
    assert_eq!(r, DashboardPanel::expanded_area(window));
    assert!(
        !text(&buf).contains(look.glyphs().maximize),
        "no expand tool while expanded"
    );
    // Retry's tip is the raw message.
    let failed = DashboardPanel::new(&look, "Hosts")
        .read(PanelRead::Failed(None))
        .technical("502 Bad Gateway");
    assert_eq!(failed.tip(Some(PanelTool::Retry)).as_deref(), Some("502 Bad Gateway"));
    assert_eq!(PanelWords::default().by_id("panelState.retry"), Some("Retry"));
}

#[test]
fn a_charts_legend_hides_its_series_and_its_figures_go_to_the_status_line() {
    let look = look();
    let hours: Vec<String> = (0..6).map(|h| format!("{h:02}")).collect();
    let chart = |hidden: &[&str]| {
        TimeSeriesPanel::new(DashboardPanel::new(&look, "Runs per hour"), hours.clone())
            .series([
                Series::new("succeeded", [5.0, 6.0, 7.0, 8.0, 9.0, 10.0]),
                Series::new("failed", [1.0, 0.0, 2.0, 1.0, 0.0, 3.0]),
            ])
            .hidden(hidden.iter().copied())
            .legend(Legend::List)
    };
    let area = Rect::new(0, 0, 60, 16);
    let shown = chart(&[]);
    let entries = shown.legend_areas(area);
    assert_eq!(entries.len(), 2);
    // A hidden series' entry in its faded form (`faded.hidden`), its swatch hollow.
    let hidden = chart(&["failed"]);
    let mut buf = Buffer::empty(area);
    (&hidden).render(area, &mut buf);
    let (_, r) = entries[1];
    let faded = look
        .faded_as("chart.base.hidden.legendItem", "ink", "hidden")
        .expect("the hidden entry's faded form");
    assert_eq!(buf[(r.x + 2, r.y)].fg, look.terminal(faded));
    assert_eq!(buf[(r.x, r.y)].symbol(), look.glyphs().swatch_hollow);
    // The tooltip's figures in words for the status line, a hidden series left out.
    assert_eq!(shown.say(2).as_deref(), Some("02  succeeded 7, failed 2"));
    assert_eq!(hidden.say(2).as_deref(), Some("02  succeeded 7"));
    let c = shown.category_at(area, Position::new(entries[0].1.x + 40, 5));
    assert!(c.is_some());
    assert_eq!(ChartWords::default().by_id("chartLegend.current"), Some("Current"));
}

#[test]
fn a_chart_draws_its_marks_down_and_its_targets_across() {
    let look = look();
    let chart = TimeSeriesPanel::new(DashboardPanel::new(&look, "p95"), ["a", "b", "c", "d"])
        .series([Series::new("p95", [1.0, 2.0, 3.0, 2.0])])
        .range(None, Some(6.0))
        .targets([ChartLine::new(4.0).label("Target")])
        .marks([ChartLine::new(2.0).label("release")])
        .legend(Legend::None);
    let shown = draw(50, 14, &chart);
    assert!(shown.contains("Target 4"), "a target's label and value: {shown}");
    assert!(shown.contains("release"), "a mark's label: {shown}");
}

#[test]
fn a_rail_holds_a_body_under_its_back_row() {
    let look = look();
    let rail = Rail::new(&look, "T", "Tidevann").groups([RailGroup::new(
        None,
        [RailEntry::new("Runs").icon(">").active(), RailEntry::new("Jobs")],
    )]);
    let area = Rect::new(0, 0, 29, 20);
    let behind = rail.clone().body(Some(RailBody::new().title("Files")), RailView::Body);
    let l = behind.layout(area, 0);
    assert!(
        l.back.is_some() && l.entries.is_empty(),
        "the places behind the back row"
    );
    assert!(l.body_title.unwrap().y < l.body.unwrap().y);
    let shown = draw(29, 20, &behind);
    assert!(
        shown.contains(&RailWords::default().places) && shown.contains("FILES"),
        "{shown}"
    );
    // The places' view: the groups, no back row.
    let places = rail
        .clone()
        .body(Some(RailBody::new()), RailView::Places)
        .layout(area, 0);
    assert!(places.back.is_none() && places.entries.len() == 2 && places.body.is_none());
    // Places above: both at once.
    let above = rail
        .clone()
        .body(Some(RailBody::new().places(BodyPlaces::Above)), RailView::Body)
        .layout(area, 0);
    assert!(above.back.is_none() && above.entries.len() == 2);
    assert!(above.body.unwrap().y > above.entries[1].1.y);
    // Collapsed, the places show.
    let collapsed = rail
        .body(Some(RailBody::new()), RailView::Body)
        .collapsed(true, true)
        .layout(area, 0);
    assert!(collapsed.body.is_none() && collapsed.entries.len() == 2);
    assert_eq!(RailWords::default().by_id("rail.places"), Some("All places"));
}

#[test]
fn a_select_editor_steps_through_its_choices_in_place() {
    let look = look();
    let c = vec![
        Column::new("Job"),
        Column::new("Host").choices(["harbor", "juniper", "larkspur"]),
    ];
    let rows = vec![Row::new([Cell::text("sync-inventory"), Cell::text("harbor")])];
    let table = Table::new(&look, &c, &rows).editing(true).focused(true);
    let mut s = TableState::default();
    s.handle(&table, KeyPress::new(Key::Right));
    s.handle(&table, KeyPress::new(Key::Enter));
    assert_eq!(s.edit.as_ref().unwrap().value(), "harbor");
    s.handle(&table, KeyPress::new(Key::Down));
    assert_eq!(s.edit.as_ref().unwrap().value(), "juniper");
    s.handle(&table, KeyPress::new(Key::Char('l')));
    assert_eq!(s.edit.as_ref().unwrap().value(), "larkspur", "a typed letter");
    let mut buf = Buffer::empty(Rect::new(0, 0, 100, 6));
    StatefulWidget::render(&table, buf.area, &mut buf, &mut s);
    assert!(
        text(&buf).contains(look.glyphs().chevron_down),
        "the chevron at the cell's end: {}",
        text(&buf)
    );
    assert_eq!(
        s.handle(&table, KeyPress::new(Key::Enter)),
        TableEvent::Edited { row: 0, column: 1 }
    );
    assert_eq!(s.saved.as_deref(), Some("larkspur"));
    assert_eq!(TableWords::default().by_id("dataTable.empty"), Some("Nothing here."));
}

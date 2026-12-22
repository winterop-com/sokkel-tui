use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;
use sokkel_tui::cells::Width;
use sokkel_tui::{
    Button, Density, Fact, Look, NoteTone, Rail, RailEntry, RailFolds, RailFoot, RailGroup, Scheme, ShellLayout,
    StatusLine, Tip, TopBar, TopBarFocus, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn lines(buf: &Buffer) -> Vec<String> {
    snapshot::text(buf).lines().map(str::to_string).collect()
}

fn draw(w: u16, h: u16, widget: impl Widget) -> Vec<String> {
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    widget.render(buf.area, &mut buf);
    lines(&buf)
}

fn rail(look: &Look) -> Rail<'_> {
    Rail::new(look, "T", "Tidevann")
        .groups([
            RailGroup::new(
                Some("Workspace"),
                [
                    RailEntry::new("Runs").icon(">").count("1,200").active(),
                    RailEntry::new("Hosts").icon("#").unread(),
                ],
            ),
            RailGroup::new(Some("Projects"), [RailEntry::new("harbor")]),
        ])
        .collapsed(false, true)
        .foot(RailFoot {
            letter: "a".into(),
            color: "kind-violet".into(),
            name: "ada".into(),
        })
}

#[test]
fn the_frame_puts_the_rail_beside_the_bar_page_and_foot() {
    let look = look();
    let s = ShellLayout::new(&look, Rect::new(0, 0, 120, 30), 29);
    assert_eq!(s.rail, Some(Rect::new(0, 0, 29, 30)), "the window's full height");
    assert_eq!(s.top, Rect::new(29, 0, 91, 2), "the bar and its rule at regular");
    assert_eq!(s.foot, Rect::new(29, 28, 91, 2));
    assert_eq!(s.content, Rect::new(29, 2, 91, 26));
    assert_eq!(s.width, Width::Wide);
    let page = s.page(&look);
    assert_eq!((page.x, page.y), (31, 3), "the page inset, a blank row on top");

    let narrow = ShellLayout::new(&look, Rect::new(0, 0, 80, 24), 29);
    assert_eq!(narrow.rail, None, "below md the rail is a drawer");
    assert_eq!(
        ShellLayout::drawer(Rect::new(0, 0, 30, 24), 29).width,
        26,
        "at most the window less four"
    );

    let compact = look.with_density(Density::Compact);
    let c = ShellLayout::new(&compact, Rect::new(0, 0, 120, 30), 29);
    assert_eq!((c.top.height, c.foot.height), (1, 1), "no rule rows at compact");
}

#[test]
fn the_rail_draws_its_head_groups_entries_and_foot() {
    let look = look();
    let l = draw(29, 12, rail(&look));
    assert!(
        l[0].starts_with("  T  Tidevann"),
        "a column of padding, the mark tile: {l:?}"
    );
    assert!(l[0].contains("«"), "the collapse control");
    assert!(l[1].trim().ends_with('│'), "the row level with the top bar's rule");
    assert!(l[2].starts_with(" WORKSPACE"));
    assert!(l[3].starts_with("▌> Runs"), "the active entry's bar");
    assert!(l[3].contains("1,200"));
    assert!(l[4].contains("Hosts") && l[4].contains('●'), "an unread dot");
    assert!(
        l[5].trim_matches(|c| c == ' ' || c == '│').is_empty(),
        "a blank row before a title"
    );
    assert!(l[6].starts_with(" PROJECTS"));
    assert!(
        l[10].starts_with('─'),
        "the foot cell's rule, level with the status line's"
    );
    assert!(l[11].contains(" a ") && l[11].contains("ada"));
    assert!(
        l.iter().all(|r| r.ends_with('│')),
        "the edge: a column of the track glyph"
    );
}

#[test]
fn collapsed_it_is_its_icons_and_says_a_focused_one_in_the_status_line() {
    let look = look();
    let r = rail(&look).collapsed(true, true).focused(Some((0, 1)));
    assert_eq!(r.width(), 7);
    let l = draw(7, 12, &r);
    assert!(l[0].contains(" T ") && !l[0].contains('»'), "the mark alone expands it");
    assert!(l[2].contains('─'), "a rule in a title's place");
    assert!(l[3].contains('>'));
    assert!(l[4].starts_with('▌'), "keyboard focus at the entry's start");
    assert_eq!(r.tip().as_deref(), Some("Hosts  Unread"));
    let layout = r.layout(Rect::new(0, 0, 7, 12), 0);
    assert_eq!(layout.entries.len(), 3);
    assert_eq!(
        layout.collapse,
        Some(Rect::new(0, 0, 6, 1)),
        "collapsed, the head expands it"
    );
}

#[test]
fn the_top_bar_holds_search_trail_palette_and_actions() {
    let look = look();
    let bar = TopBar::new(&look)
        .trail(["Tidevann", "Runs"])
        .window(Width::Wide)
        .search("")
        .actions([Button::new(&look, "New")]);
    let l = draw(100, 2, &bar);
    assert!(l[0].contains("⌕ Search"), "{l:?}");
    assert!(l[0].contains("Tidevann › Runs"));
    assert!(l[0].contains("▏Ctrl K▕"), "beside the field, its keys alone: {l:?}");
    assert!(!l[0].contains("Open the command palette"));
    // With no field it is field-like, 224 px: the magnifier, Search and the keys.
    let bare = TopBar::new(&look).trail(["Tidevann", "Runs"]).window(Width::Wide);
    let l2 = draw(100, 1, &bare);
    assert!(l2[0].contains("⌕ Search"), "{l2:?}");
    assert_eq!(bare.layout(Rect::new(0, 0, 100, 1)).palette.unwrap().width, 27);
    assert!(l[0].trim_end().ends_with("New"));
    assert!(l[1].chars().all(|c| c == '─'), "the rule under the bar at regular");
    let layout = bar.layout(Rect::new(0, 0, 100, 1));
    assert_eq!(layout.search.unwrap().width, 30, "256 px from lg");
    assert_eq!(layout.crumbs.len(), 2);
}

#[test]
fn a_trail_longer_than_its_room_gives_way_before_the_palettes_button() {
    let look = look();
    let bar = TopBar::new(&look)
        .trail(["Tidevann", "harbor", "nightly-export run 412 of the inventory sync"])
        .window(Width::Wide)
        .search("");
    let area = Rect::new(0, 0, 100, 1);
    let layout = bar.layout(area);
    let palette = layout.palette.unwrap();
    let last = *layout.crumbs.last().unwrap();
    assert_eq!(layout.crumbs.len(), 3, "every crumb kept");
    assert!(
        last.right() + 2 <= palette.x,
        "clear of the button: {last:?} {palette:?}"
    );
    let l = draw(100, 1, &bar);
    assert!(l[0].contains("Ctrl K"), "{l:?}");
    assert!(l[0].contains("nightly-export"), "the current crumb shows, cut: {l:?}");
    assert!(l[0].contains('…'), "{l:?}");
    // Where it fits, nothing is cut.
    let l = draw(160, 1, &bar);
    assert!(l[0].contains("nightly-export run 412 of the inventory sync"), "{l:?}");
}

#[test]
fn below_md_it_is_the_menu_the_last_crumb_and_the_search_icon() {
    let look = look();
    let bar = TopBar::new(&look)
        .trail(["Tidevann", "Runs"])
        .window(Width::Narrow)
        .search("")
        .focus(TopBarFocus::Menu);
    let l = draw(60, 1, &bar);
    assert!(l[0].starts_with("┃ ≡ ┃"), "{l:?}");
    assert!(l[0].contains("‹ Runs") && !l[0].contains("Tidevann"));
    assert!(l[0].trim_end().ends_with('⌕'));
}

#[test]
fn the_status_line_says_its_note_its_facts_and_a_focused_tip() {
    let look = look();
    let line = StatusLine::new(&look).note("Live", NoteTone::Live).live(true).facts([
        Fact::labeled("host", "api.example.org").code(),
        Fact::new("Updated 12s ago"),
    ]);
    let l = draw(80, 2, &line);
    assert!(l[0].chars().all(|c| c == '─'));
    assert!(l[1].starts_with(" ● Live"));
    assert!(
        l[1].trim_end().ends_with("host api.example.org  Updated 12s ago"),
        "{l:?}"
    );
    let tipped = line.clone().tip(Some(Tip {
        words: "Nothing to export yet".into(),
        shortcut: Some("Ctrl E".into()),
    }));
    let l = draw(80, 2, &tipped);
    assert!(
        l[1].starts_with(" Nothing to export yet  Ctrl E"),
        "the tip takes the note's place"
    );
    let l = draw(30, 2, &line);
    assert!(
        l[1].trim_end().ends_with("host api.example.o\u{2026}") && !l[1].contains("Updated"),
        "facts take at most 70 percent; the one left alone has its value cut: {l:?}"
    );
}

#[test]
fn a_fact_with_no_room_left_drops_whole_from_the_end() {
    let look = look();
    let line = StatusLine::new(&look).facts([
        Fact::new("ada"),
        Fact::labeled("host", "api.example.org").code(),
        Fact::new("Updated 12s ago"),
    ]);
    // 60 columns: 58 inside, 40 for the facts. ada (3) and host api.example.org (2 + 20) fit; the
    // last (2 + 15) does not and drops whole, never cut.
    let l = draw(60, 1, &line);
    assert!(l[0].trim_end().ends_with("ada  host api.example.org"), "{l:?}");
    assert!(!l[0].contains("Updated") && !l[0].contains('\u{2026}'), "{l:?}");
    // Room for all three: each whole.
    let l = draw(80, 1, &line);
    assert!(
        l[0].trim_end().ends_with("ada  host api.example.org  Updated 12s ago"),
        "{l:?}"
    );
    // 12 columns: 7 for the facts. ada alone fits whole; the rest drop.
    let l = draw(12, 1, &line);
    assert!(l[0].trim_end().ends_with("ada"), "{l:?}");
    assert!(!l[0].contains("host"), "{l:?}");
    // A fact alone in a strip too narrow for it has its value cut inside its own box.
    let alone = StatusLine::new(&look).facts([Fact::labeled("host", "api.example.org")]);
    let l = draw(20, 1, &alone);
    assert!(l[0].trim_end().ends_with("host api.ex\u{2026}"), "{l:?}");
    // Too narrow even for its label and an ellipsis: no fact shows.
    let l = draw(8, 1, &alone);
    assert!(!l[0].contains("host"), "{l:?}");
}

#[test]
fn a_parent_folds_its_children_and_an_entry_says_its_description() {
    let look = look();
    let rail = |open: bool| {
        Rail::new(&look, "T", "Tidevann").groups([RailGroup::new(
            None,
            [
                RailEntry::new("Schedules").description("Every job's next run"),
                RailEntry::new("Hosts").parent(open),
                RailEntry::new("api.example.org").child(),
            ],
        )])
    };
    let shut = rail(false).layout(Rect::new(0, 0, 29, 20), 0);
    assert_eq!(shut.entries.len(), 2, "the shut parent's child left out");
    assert_eq!(shut.entries[0].1.height, 2, "an entry and its description");
    let open = rail(true).layout(Rect::new(0, 0, 29, 20), 0);
    assert_eq!(open.entries.len(), 3);
    assert_eq!(open.entries[2].0, (0, 2));
    let l = draw(29, 12, rail(true));
    assert!(l.iter().any(|r| r.contains("Every job's next run")));
    assert!(
        l.iter().any(|r| r.starts_with("   api.example.org")),
        "under the parent's label: {l:?}"
    );
    assert!(l.iter().any(|r| r.contains("Hosts") && r.contains('▾')));
    let collapsed = rail(true).collapsed(true, true).layout(Rect::new(0, 0, 7, 20), 0);
    assert_eq!(collapsed.entries.len(), 2, "collapsed, children wait for their flyout");
}

#[test]
fn a_rail_entry_shows_its_status_dot_and_says_its_word_when_focused() {
    use sokkel_tui::StatusTone;
    let look = look();
    let rail = Rail::new(&look, "T", "Tidevann")
        .groups([RailGroup::new(
            None,
            [RailEntry::new("juniper").status(StatusTone::Critical, "fail")],
        )])
        .focused(Some((0, 0)));
    let mut buf = Buffer::empty(Rect::new(0, 0, 29, 8));
    (&rail).render(buf.area, &mut buf);
    let l = lines(&buf);
    let y = l.iter().position(|r| r.contains("juniper")).unwrap();
    let x = l[y].rfind('●').unwrap();
    let x = l[y][..x].chars().count() as u16;
    assert_eq!(buf[(x, y as u16)].fg, look.token("critical"));
    assert_eq!(rail.tip().as_deref(), Some("juniper  fail"));
}

#[test]
fn the_rails_edge_resizes_it_by_a_drag_and_by_keys() {
    use ratatui::layout::Position;
    use sokkel_tui::{Key, KeyPress, Pointer, PointerKind, Shell, ShellState};
    let look = look();
    let shell = Shell::new(&look, rail(&look), TopBar::new(&look), StatusLine::new(&look));
    let mut state = ShellState::default();
    let window = Rect::new(0, 0, 120, 30);
    let mut buf = Buffer::empty(window);
    shell.render(window, &mut buf, &mut state);
    let (min, own, max) = Rail::sizes();
    let edge = state.edge_area().expect("an expanded rail beside the page");
    assert_eq!(edge.x, own - 1, "the rail's last column");
    let at = |kind, x| Pointer::new(kind, Position::new(x, 10));
    state.pointer(at(PointerKind::Press, edge.x));
    state.pointer(at(PointerKind::Drag, edge.x + 6));
    assert_eq!(state.rail_size, Some(own + 6), "the edge follows the pointer");
    state.pointer(at(PointerKind::Drag, 2));
    assert_eq!(state.rail_size, Some(min), "never narrower than minSize");
    state.pointer(at(PointerKind::Release, 2));
    state.pointer(at(PointerKind::Drag, 60));
    assert_eq!(state.rail_size, Some(min), "let go, a drag moves nothing");
    shell.render(window, &mut buf, &mut state);
    assert_eq!(state.edge_area().unwrap().x, min - 1, "drawn at its new width");
    assert!(state.edge_key(KeyPress::new(Key::End)));
    assert_eq!(state.rail_size, Some(max));
    assert!(state.edge_key(KeyPress::new(Key::Left)));
    assert_eq!(state.rail_size, Some(max - 2), "16 px a press");
    assert!(state.edge_key(KeyPress::new(Key::Enter)));
    assert_eq!(state.rail_size, None, "Enter puts back its own width");
}

#[test]
fn a_strip_is_its_icons_over_short_labels_and_never_resizes() {
    use sokkel_tui::{Shell, ShellState};
    let look = look();
    let strip = rail(&look).strip();
    assert_eq!(strip.width(), 9, "72 wide");
    assert_eq!(
        strip.clone().collapsed(false, true).width(),
        9,
        "it neither collapses nor expands"
    );
    let lines = draw(9, 20, strip.clone());
    let icon = lines
        .iter()
        .position(|l| l.trim() == ">" || l.contains(" > "))
        .expect("Runs' icon");
    assert!(lines[icon + 1].contains("Runs"), "its label under it: {lines:?}");
    let shell = Shell::new(&look, strip, TopBar::new(&look), StatusLine::new(&look));
    let mut state = ShellState::default();
    let window = Rect::new(0, 0, 120, 30);
    shell.render(window, &mut Buffer::empty(window), &mut state);
    assert_eq!(state.edge_area(), None, "no edge to drag");
}

#[test]
fn a_strip_without_labels_is_the_collapsed_rail_at_its_width() {
    use sokkel_tui::{Shell, ShellState};
    let look = look();
    let groups = [
        RailGroup::new(
            None,
            [
                RailEntry::new("Runs").icon(">").active(),
                RailEntry::new("Hosts").icon("#").unread(),
            ],
        ),
        RailGroup::new(None, [RailEntry::new("harbor").icon("*")]),
    ];
    let foot = RailFoot {
        letter: "a".into(),
        color: "kind-violet".into(),
        name: "ada".into(),
    };
    let strip = Rail::new(&look, "T", "Tidevann")
        .home("runs")
        .groups(groups)
        .foot(foot)
        .strip()
        .labels(false);
    assert_eq!(strip.width(), 7, "the collapsed rail's 57");
    assert_eq!(strip.clone().collapsed(false, true).width(), 7, "it never expands");
    let area = Rect::new(0, 0, 7, 14);
    let mut buf = Buffer::empty(area);
    (&strip).render(area, &mut buf);
    let l = lines(&buf);
    assert!(
        !l.iter().any(|r| r.contains("Runs") || r.contains("Hosts")),
        "no labels: {l:?}"
    );
    let runs = l.iter().position(|r| r.contains('>')).expect("Runs' icon");
    assert!(l[runs + 1].contains('#'), "each entry one row, as collapsed: {l:?}");
    // A rule before the second group, though it has no title; its tile stays the head's.
    assert!(l[runs + 2..].iter().any(|r| r.contains('─')), "{l:?}");
    assert!(l[0].contains(" T "), "{l:?}");
    let layout = strip.layout(area, 0);
    assert_eq!(layout.home, Some(Rect::new(0, 0, 6, 1)), "its tile links home");
    assert_eq!(layout.entries.len(), 3);
    assert!(layout.entries.iter().all(|(_, r)| r.height == 1));
    // The account's compact face: its tile alone, centered, no name.
    let foot_row = &l[13];
    assert!(foot_row.contains(" a ") && !foot_row.contains("ada"), "{foot_row:?}");
    assert_eq!(strip.compact_tip(false, true).as_deref(), Some("ada"));
    assert_eq!(strip.compact_tip(true, false).as_deref(), Some("Tidevann"));
    // The focused entry's label in the status line, as a collapsed rail says it.
    assert_eq!(strip.clone().focused(Some((0, 0))).tip().as_deref(), Some("Runs"));
    // In a shell: no edge, the tile pressed goes home.
    let shell = Shell::new(&look, strip, TopBar::new(&look), StatusLine::new(&look));
    let mut state = ShellState::default();
    let window = Rect::new(0, 0, 120, 30);
    shell.render(window, &mut Buffer::empty(window), &mut state);
    assert_eq!(state.edge_area(), None);
    assert_eq!(state.home_area(), Some(Rect::new(0, 0, 6, 1)));
    let press = sokkel_tui::Pointer::new(sokkel_tui::PointerKind::Press, ratatui::layout::Position::new(2, 0));
    assert_eq!(state.pointer(press), sokkel_tui::ShellEvent::Home);
}

#[test]
fn the_expanded_heads_mark_and_name_link_home() {
    let look = look();
    let r = rail(&look).home("runs");
    let home = r.layout(Rect::new(0, 0, 29, 12), 0).home.expect("a link home");
    assert_eq!((home.x, home.y, home.width), (0, 0, 13), "the mark and the name");
    let collapse = r.layout(Rect::new(0, 0, 29, 12), 0).collapse.unwrap();
    assert!(home.right() <= collapse.x, "clear of the collapse control");
    assert_eq!(
        r.clone().collapsed(true, true).layout(Rect::new(0, 0, 7, 12), 0).home,
        None,
        "collapsed, the mark expands the rail"
    );
    assert_eq!(
        rail(&look).layout(Rect::new(0, 0, 29, 12), 0).home,
        None,
        "no markHref, no link"
    );
    assert_eq!(r.compact_tip(true, true), None, "expanded, the names are written");
}

#[test]
fn a_side_panel_stands_at_the_contents_end_and_is_a_sheet_over_the_page_below_lg() {
    use sokkel_tui::{Shell, ShellState};
    let look = look();
    let shell = Shell::new(&look, rail(&look), TopBar::new(&look), StatusLine::new(&look)).panel(Some(40));
    let mut state = ShellState::default();
    let wide = Rect::new(0, 0, 140, 30);
    let page = shell.render(wide, &mut Buffer::empty(wide), &mut state);
    let panel = state.panel_area().expect("a panel");
    assert_eq!(panel.right(), 140, "at the content's end");
    assert_eq!(panel.width, 39, "40 behind its edge");
    assert!(page.right() < panel.x, "the page beside it");
    assert_eq!(state.panel_sheet(), None, "a column from lg");
    // Below lg (side-panel's cells: a column from 120, a sheet below it) the panel is a sheet from
    // the window's end, the window less 6 columns, the page kept whole under it.
    for w in [80, 100] {
        let window = Rect::new(0, 0, w, 24);
        let page = shell.render(window, &mut Buffer::empty(window), &mut state);
        let sheet = state.panel_sheet().expect("a sheet");
        assert_eq!((sheet.width, sheet.right()), (w - 6, w), "the window less 6");
        assert!(page.height > 0, "the page under it");
        assert_eq!(state.panel_edge_area(), None, "a sheet does not resize");
    }
}

#[test]
fn a_detail_pane_sets_its_terms_in_one_column_and_presses_its_verbs() {
    use ratatui::layout::Position;
    use sokkel_tui::{Button, DetailPane, PaneSection};
    let look = look();
    let pane = DetailPane::new(&look)
        .sections([
            PaneSection::new("Run").facts([("State", Some("failed")), ("Started by", None)]),
            PaneSection::new("Host").facts([("Host", Some("juniper.example.org"))]),
        ])
        .actions([Button::new(&look, "Retry"), Button::new(&look, "Cancel run")]);
    let area = Rect::new(0, 0, 40, pane.height(40));
    let lines = draw(40, area.height, &pane);
    let at = |w: &str| lines.iter().position(|l| l.contains(w)).unwrap();
    assert!(lines[at("RUN")].starts_with("  RUN"), "upper case, padded: {lines:?}");
    let col = |w: &str| lines[at(w)].find(w).unwrap();
    assert_eq!(
        col("failed"),
        lines[at("Started by")].find('—').unwrap(),
        "values in one column"
    );
    let l = pane.layout(area);
    let (_, cancel) = l.actions[1];
    assert_eq!(pane.press(area, Position::new(cancel.x + 1, cancel.y)), Some(1));
}

#[test]
fn a_rail_fits_its_longest_label_and_says_a_cut_one_whole() {
    use sokkel_tui::{Shell, ShellState};
    let look = look();
    let long = "Chap Core master, climate-demo-niger";
    let rail = || {
        Rail::new(&look, "C", "chap-checker").groups([RailGroup::new(
            Some("Instances"),
            [RailEntry::new(long).icon("●"), RailEntry::new("local").icon("●")],
        )])
    };
    let (min, own, max) = Rail::sizes();
    assert_eq!(rail().width(), own, "its own width unless it fits");
    let fitted = rail().fit().width();
    assert!(fitted > own && fitted <= max, "{fitted}");
    assert!(draw(fitted, 6, rail().fit()).iter().any(|l| l.contains(long)), "whole");
    assert_eq!(rail().size(Some(min)).width(), min, "the app's own size");
    // Cut short, the focused entry says the whole label in the status line.
    let shell = Shell::new(&look, rail(), TopBar::new(&look), StatusLine::new(&look));
    let mut state = ShellState::default();
    state.rail_focus = Some((0, 0));
    let window = Rect::new(0, 0, 120, 30);
    let mut buf = Buffer::empty(window);
    shell.render(window, &mut buf, &mut state);
    assert!(lines(&buf)[29].contains(long), "{:?}", lines(&buf)[29]);
}

#[test]
fn the_rails_width_is_kept_across_runs() {
    use sokkel_tui::app::{read_rail_size, write_rail_size};
    let dir = std::env::temp_dir().join(format!("sokkel-tui-rail-{}", std::process::id()));
    let look_path = dir.join("tidevann").join("appearance.json");
    assert_eq!(read_rail_size(&look_path), None);
    write_rail_size(&look_path, Some(36)).unwrap();
    assert_eq!(read_rail_size(&look_path), Some(36));
    write_rail_size(&look_path, None).unwrap();
    assert_eq!(read_rail_size(&look_path), None, "its own width again");
}

#[test]
fn a_detail_panes_long_fact_wraps_in_its_column() {
    use sokkel_tui::{DetailPane, PaneSection};
    let look = look();
    let url = "https://climate-demo.dhis2.example.org/api/routes/run";
    let pane = DetailPane::new(&look)
        .sections([PaneSection::new("Check").facts([("URL", Some(url)), ("State", Some("failed"))])]);
    let width = 40;
    let h = pane.height(width);
    let lines = draw(width, h, &pane);
    // The whole URL, over two rows in the value's column, and the next fact under it.
    let joined: String = lines.iter().map(|l| l.trim()).collect::<Vec<_>>().join("");
    assert!(joined.replace("URL", "").contains(url), "{lines:?}");
    let at = |w: &str| lines.iter().position(|l| l.contains(w)).unwrap();
    assert!(at("State") >= at("URL") + 2, "{lines:?}");
    let col = lines[at("URL")].find("https").unwrap();
    assert_eq!(
        lines[at("URL") + 1].find(|c: char| c != ' ').unwrap(),
        col,
        "in the value's column"
    );
}

#[test]
fn the_rail_gives_way_to_a_page_that_needs_the_room() {
    use ratatui::layout::Position;
    use sokkel_tui::{Pointer, PointerKind, Shell, ShellState};
    let look = look();
    let shell = Shell::new(&look, rail(&look).fit(), TopBar::new(&look), StatusLine::new(&look)).page_needs(Some(69));
    let page = |w: u16, state: &mut ShellState| {
        let window = Rect::new(0, 0, w, 30);
        shell.render(window, &mut Buffer::empty(window), state)
    };
    // Room enough: the rail as it is.
    let mut s = ShellState::default();
    assert!(page(140, &mut s).width >= 69 && !s.gave_way());
    // Short: narrower first, then its icons, the page keeping what it needs.
    let p = page(100, &mut s);
    assert!(p.width >= 69 && !s.gave_way(), "narrowed: {p:?}");
    let p = page(90, &mut s);
    assert!(p.width >= 69 && s.gave_way(), "collapsed: {p:?}");
    // Expand on a rail that gave way keeps it open, the page then as it may.
    let mark = Position::new(1, 0);
    s.pointer(Pointer::new(PointerKind::Press, mark));
    assert!(s.kept_open && !s.collapsed);
    page(90, &mut s);
    assert!(!s.gave_way());
    // A width the reader dragged wins too.
    let mut dragged = ShellState::default();
    dragged.rail_size = Some(Rail::sizes().2);
    page(100, &mut dragged);
    assert!(!dragged.gave_way() && dragged.edge_area().unwrap().x == Rail::sizes().2 - 1);
}

#[test]
fn a_status_reads_the_same_in_a_cell_a_header_and_a_pane() {
    use sokkel_tui::{Cell, DetailPane, PageHeader, PaneSection, Status, StatusTone};
    let look = look();
    let color = |t: &str| look.color(t);
    // Health states through the contract's map: ok good, warn warning, fail and error critical.
    assert_eq!(Status::of("ok").colors(&look).0, color("good"));
    assert_eq!(Status::of("warn").colors(&look).0, color("warning"));
    assert_eq!(Status::of("fail").colors(&look).0, color("critical"));
    assert_eq!(Status::of("error").colors(&look).0, color("critical"));
    // A run's state by its own color; one no map knows in neutral; an app's own tone wins.
    assert_eq!(Status::of("failed").colors(&look).0, color("status-failed"));
    assert_eq!(Status::of("completed-with-errors").words(), "completed-with-errors");
    assert_eq!(Status::of("unheard-of").colors(&look).0, color("faint"));
    assert_eq!(
        Status::toned("degraded", StatusTone::Warning).colors(&look).0,
        color("warning")
    );
    // The same status as a cell, a header's lead and a pane's fact: its dot in its color.
    let dot = look.glyphs().status_dot;
    let warn = Status::of("warn");
    let ink_at = |buf: &Buffer| {
        buf.content()
            .iter()
            .find(|c| c.symbol() == dot)
            .map(|c| c.fg)
            .expect("a dot")
    };
    let want = look.terminal(color("warning"));
    let header = PageHeader::new(&look, "climate-demo-niger").lead_status(warn.clone());
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 4));
    (&header).render(buf.area, &mut buf);
    assert_eq!(ink_at(&buf), want, "the header's lead");
    let pane = DetailPane::new(&look).sections([PaneSection::new("Check").status("Health", warn.clone())]);
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, pane.height(40)));
    (&pane).render(buf.area, &mut buf);
    assert_eq!(ink_at(&buf), want, "the pane's fact");
    assert!(lines(&buf).iter().any(|l| l.contains("warn")));
    assert_eq!(Cell::state(warn).words(), "warn");
}

#[test]
fn a_long_name_cut_in_the_middle_keeps_its_end() {
    use sokkel_tui::text::truncate_middle;
    use sokkel_tui::{Cell, Column, Cut, Row, Table, TableState};
    let look = look();
    let e = look.glyphs().ellipsis;
    let cut = truncate_middle("OpenClimateService-read-replica-03", 20, e);
    assert!(
        cut.starts_with("OpenClima") && cut.ends_with("replica-03") && cut.contains(e),
        "{cut}"
    );
    assert_eq!(sokkel_tui::text::width(&cut), 20);
    assert_eq!(truncate_middle("short", 20, e), "short", "uncut when it fits");
    // In the rail, where it opts in; the default cuts the end.
    let rail = |cut| {
        Rail::new(&look, "C", "chap-checker")
            .groups([RailGroup::new(
                None,
                [RailEntry::new("Chap Core master on the climate-demo Niamey region").icon("●")],
            )])
            .cut(cut)
    };
    assert!(draw(30, 4, rail(Cut::Middle)).iter().any(|l| l.contains("region")));
    assert!(!draw(30, 4, rail(Cut::End)).iter().any(|l| l.contains("region")));
    // In a column that opts in.
    let c = vec![Column::new("Instance").cut(Cut::Middle), Column::new("State")];
    let r = vec![Row::new([
        Cell::text("OpenClimateService-read-replica-03-niger-large"),
        Cell::status("ok"),
    ])];
    let table = Table::new(&look, &c, &r);
    let mut buf = Buffer::empty(Rect::new(0, 0, 70, 6));
    let mut s = TableState::default();
    ratatui::widgets::StatefulWidget::render(&table, buf.area, &mut buf, &mut s);
    assert!(
        lines(&buf).iter().any(|l| l.contains("niger-large")),
        "{:?}",
        lines(&buf)
    );
}

#[test]
fn a_detail_pane_has_no_ground_of_its_own_and_scrolls_in_a_room_too_short() {
    use ratatui::layout::Position;
    use ratatui::style::{Color, Style};
    use sokkel_tui::{Button, DetailPane, Key, KeyPress, PaneSection, Pointer, PointerKind, Scroll};
    let look = look();
    let pane = DetailPane::new(&look)
        .sections((0..6).map(|k| PaneSection::new(format!("Step {k}")).facts([("State", Some("ok"))])))
        .actions([Button::new(&look, "Retry")]);
    let area = Rect::new(0, 0, 40, 8);
    let mut buf = Buffer::empty(area);
    // The ground it is drawn on, a dialog's say, stays under it, rules included.
    buf.set_style(area, Style::new().bg(Color::Rgb(1, 2, 3)));
    let mut scroll = Scroll::default();
    let rows = pane.height(Scroll::content_area(area, pane.height(40)).width);
    assert!(rows > area.height);
    scroll.render(&look, &mut buf, area, rows, |b, room| (&pane).render(room, b));
    for y in 0..area.height {
        for x in 0..area.width - 1 {
            assert_eq!(buf[(x, y)].bg, Color::Rgb(1, 2, 3), "the ground under it at {x},{y}");
        }
    }
    let text = lines(&buf).join("\n");
    assert!(text.contains("STEP 0") && !text.contains("Retry"), "{text}");
    // The wheel and End move it; a press on a verb lands where it was drawn.
    let wheel = Pointer::new(PointerKind::ScrollDown, Position::new(2, 2));
    assert!(scroll.pointer(wheel));
    assert_eq!(scroll.top, 3);
    assert!(scroll.key(KeyPress::new(Key::End)));
    let mut buf = Buffer::empty(area);
    scroll.render(&look, &mut buf, area, rows, |b, room| (&pane).render(room, b));
    let text = lines(&buf);
    let y = text
        .iter()
        .position(|l| l.contains("Retry"))
        .expect("the verbs in view") as u16;
    let x = text[y as usize].find("Retry").unwrap() as u16;
    let at = scroll.at(Position::new(x, y)).unwrap();
    let room = Scroll::content_area(area, rows);
    assert_eq!(pane.press(Rect { height: rows, ..room }, at), Some(0));
}

fn places(active: &str) -> Vec<RailGroup> {
    let e = |label: &str| {
        let e = RailEntry::new(label);
        if label == active { e.active() } else { e }
    };
    vec![RailGroup::new(
        Some("Workspace"),
        [
            e("Runs"),
            e("Hosts").parent(false),
            e("api.example.org").child(),
            e("harbor.example.org").child(),
            e("Projects").parent(false),
            e("harbor").child(),
        ],
    )]
}

#[test]
fn a_parent_the_active_entry_is_in_or_moves_into_unfolds_the_others_stay() {
    let look = look();
    // The active entry under a parent: it starts unfolded.
    let mut folds = RailFolds::new().unfolded(["Projects"]);
    assert!(folds.follow(&places("api.example.org")));
    assert!(folds.is_open("Hosts") && folds.is_open("Projects"));
    // The reader folds both; following the same active entry changes nothing.
    folds.toggle("Hosts");
    folds.toggle("Projects");
    assert!(!folds.follow(&places("api.example.org")));
    assert!(!folds.is_open("Hosts"));
    // The active entry moves into Projects: it unfolds, Hosts stays folded.
    assert!(folds.follow(&places("harbor")));
    assert!(folds.is_open("Projects") && !folds.is_open("Hosts"));
    // A parent that is itself the active entry starts unfolded.
    let mut own = RailFolds::new();
    own.follow(&places("Hosts"));
    assert!(own.is_open("Hosts"));
    // The rail draws the parents as the folds keep them.
    let rail = Rail::new(&look, "T", "Tidevann").groups(places("harbor")).folds(&folds);
    let text = draw(40, 12, &rail).join("\n");
    assert!(text.contains("harbor") && !text.contains("api.example.org"), "{text}");
}

/// Runs the place shown, Details a press entry pressed beside it.
fn pressed_rail(look: &Look) -> Rail<'_> {
    Rail::new(look, "T", "Tidevann").groups([RailGroup::new(
        Some("Workspace"),
        [
            RailEntry::new("Runs").icon(">").active(),
            RailEntry::new("Jobs").icon("#"),
            RailEntry::new("Details").icon("=").press().active(),
        ],
    )])
}

/// The row whose text holds `words`, and the column where they start.
fn find(buf: &Buffer, words: &str) -> (u16, u16) {
    let l = lines(buf);
    let y = l.iter().position(|r| r.contains(words)).expect(words);
    let at = l[y].find(words).unwrap();
    (l[y][..at].chars().count() as u16, y as u16)
}

#[test]
fn a_pressed_entry_shows_the_accent_on_its_icon_alone_with_no_wash_and_no_bar() {
    use ratatui::style::Modifier;
    for scheme in [Scheme::Dark, Scheme::Light] {
        let look = Look::new("tidevann", scheme).unwrap();
        let t = |c| look.terminal(c);
        let paint = |key: &str, field: &str| look.paint(&format!("rail.base.{key}"), field).unwrap();
        let frame = t(paint("rest.frame", "ground"));
        let accent = t(paint("pressed.entryIcon", "ink"));
        assert_eq!(accent, t(look.color("sidebar-primary")));
        assert_eq!(t(paint("pressed.iconEntry", "ink")), accent);
        assert_eq!(t(paint("pressed.entry", "ink")), t(look.color("foreground")));

        // Expanded: no bar, the row on the rail's own ground, the icon in the accent, the label
        // foreground at 450 (the label role).
        let r = pressed_rail(&look);
        let mut buf = Buffer::empty(Rect::new(0, 0, 29, 8));
        (&r).render(buf.area, &mut buf);
        let (lx, y) = find(&buf, "Details");
        assert_ne!(buf[(0, y)].symbol(), "▌", "no bar");
        assert!((0..28).all(|x| buf[(x, y)].bg == frame), "no wash");
        assert_eq!(buf[(lx - 2, y)].symbol(), "=");
        assert_eq!(buf[(lx - 2, y)].fg, accent, "its icon in sidebar-primary");
        assert_eq!(buf[(lx, y)].fg, t(paint("pressed.entry", "ink")));
        assert!(buf[(lx, y)].modifier.contains(Modifier::BOLD), "at 450");
        // The place shown keeps its bar and wash.
        let (_, runs) = find(&buf, "Runs");
        assert_eq!(buf[(0, runs)].symbol(), "▌");
        assert_eq!(buf[(5, runs)].bg, t(paint("active.entry", "ground")));

        // Collapsed: the icon alone in the accent, no ground, no bar.
        let r = pressed_rail(&look).collapsed(true, true);
        let mut buf = Buffer::empty(Rect::new(0, 0, 7, 8));
        (&r).render(buf.area, &mut buf);
        let (ix, y) = find(&buf, "=");
        assert_eq!(buf[(ix, y)].fg, accent);
        assert!((0..6).all(|x| buf[(x, y)].bg == frame), "no ground");
        assert_ne!(buf[(0, y)].symbol(), "▌");

        // A strip: the tile's icon in the accent, the label foreground at 450, no ground.
        let r = pressed_rail(&look).strip();
        let mut buf = Buffer::empty(Rect::new(0, 0, 9, 12));
        (&r).render(buf.area, &mut buf);
        let (ix, y) = find(&buf, "=");
        assert_eq!(buf[(ix, y)].fg, t(paint("pressed.stripTile", "ink")));
        let (lx, ly) = find(&buf, "Det");
        assert_eq!(ly, y + 1, "its label under its icon");
        assert_eq!(buf[(lx, ly)].fg, t(paint("pressed.stripEntry", "ink")));
        assert!(buf[(lx, ly)].modifier.contains(Modifier::BOLD), "at 450");
        assert!((0..8).all(|x| buf[(x, y)].bg == frame && buf[(x, ly)].bg == frame));
        assert!(buf[(0, y)].symbol() != "▌" && buf[(0, ly)].symbol() != "▌");
    }
}

#[test]
fn in_a_ribbon_a_press_while_active_is_marked_and_no_place_is() {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let look = Look::new("tidevann", scheme).unwrap();
        let t = |c| look.terminal(c);
        let paint = |key: &str, field: &str| look.paint(&format!("rail.base.{key}"), field).unwrap();
        let frame = t(paint("rest.frame", "ground"));

        // Expanded: Details wears the place's bar and wash, Runs (the place shown) neither.
        let r = pressed_rail(&look).ribbon(true);
        let mut buf = Buffer::empty(Rect::new(0, 0, 29, 8));
        (&r).render(buf.area, &mut buf);
        let (lx, y) = find(&buf, "Details");
        assert_eq!(buf[(0, y)].symbol(), "▌", "the bar");
        assert_eq!(buf[(5, y)].bg, t(paint("active.entry", "ground")));
        assert_eq!(buf[(lx, y)].fg, t(paint("active.entry", "ink")));
        assert_ne!(
            buf[(lx - 2, y)].fg,
            t(paint("pressed.entryIcon", "ink")),
            "not the accent"
        );
        let (_, runs) = find(&buf, "Runs");
        assert_ne!(buf[(0, runs)].symbol(), "▌");
        assert!((0..28).all(|x| buf[(x, runs)].bg == frame), "the place unmarked");

        // Collapsed: the icon entry's wash on the press, none on the place.
        let r = pressed_rail(&look).collapsed(true, true).ribbon(true);
        let mut buf = Buffer::empty(Rect::new(0, 0, 7, 8));
        (&r).render(buf.area, &mut buf);
        let (_, y) = find(&buf, "=");
        assert_eq!(buf[(1, y)].bg, t(paint("active.entry", "ground")));
        let (_, runs) = find(&buf, ">");
        assert!((0..6).all(|x| buf[(x, runs)].bg == frame));

        // Nothing pressed (the column folded): nothing is marked.
        let r = Rail::new(&look, "T", "Tidevann")
            .groups([RailGroup::new(
                Some("Workspace"),
                [
                    RailEntry::new("Runs").icon(">").active(),
                    RailEntry::new("Details").icon("=").press(),
                ],
            )])
            .ribbon(true);
        let mut buf = Buffer::empty(Rect::new(0, 0, 29, 8));
        (&r).render(buf.area, &mut buf);
        assert!(lines(&buf).iter().all(|l| !l.contains('▌')), "{:?}", lines(&buf));
    }
}

#[test]
fn a_pressed_entry_is_no_place_the_folds_follow() {
    let pressed = RailEntry::new("Details").press().active();
    assert!(pressed.is_pressed() && !pressed.is_place_shown());
    let place = RailEntry::new("Runs").active();
    assert!(place.is_place_shown() && !place.is_pressed());
    assert!(
        !RailEntry::new("Details").press().is_pressed(),
        "pressed only while active"
    );
    // A press under a parent, active: no place moved, so nothing unfolds.
    let groups = vec![RailGroup::new(
        None,
        [
            RailEntry::new("Runs"),
            RailEntry::new("Hosts").parent(false),
            RailEntry::new("Inspect a host").child().press().active(),
        ],
    )];
    let mut folds = RailFolds::new();
    assert!(!folds.follow(&groups));
    assert!(!folds.is_open("Hosts"));
}

#[test]
fn the_panel_toggle_stands_in_the_windows_top_right_corner() {
    use ratatui::layout::Position;
    use sokkel_tui::{PanelTab, Pointer, PointerKind, Shell, ShellEvent, ShellState, ShellWords, SidePanel};
    let look = look();
    let glyphs = look.glyphs();
    let shell = |open: bool| {
        Shell::new(&look, rail(&look), TopBar::new(&look), StatusLine::new(&look))
            .panel(open.then_some(40))
            .panel_head(Some(SidePanel::new(&look, [PanelTab::new("d", "Detail")])))
            .panel_toggle(true)
    };
    let window = Rect::new(0, 0, 140, 30);
    // Closed: over the top bar's end, a column from the window's end; the bar keeps 6 columns.
    let mut state = ShellState::default();
    let mut buf = Buffer::empty(window);
    shell(false).render(window, &mut buf, &mut state);
    assert_eq!(state.panel_toggle_area(), Some(Rect::new(136, 0, 3, 1)));
    assert_eq!(buf[(137, 0)].symbol(), glyphs.panel_right);
    // glyphs.json's panel-right, in its Unicode and its ASCII form.
    let icon = &sokkel_tui::tokens::glyphs()["icons"]["panel-right"];
    assert_eq!(glyphs.panel_right, icon["unicode"]);
    assert_eq!(sokkel_tui::Charset::Ascii.glyphs().panel_right, icon["ascii"]);
    assert!(
        state.palette_area().unwrap().right() <= 140 - 6,
        "the bar keeps the toggle's room"
    );
    let rest = look.paint("shell.base.rest.panelToggle", "ink").unwrap();
    assert_eq!(buf[(137, 0)].fg, look.terminal(rest));
    // Open from lg: the panel a column level with the top bar, its head on the bar's row with the
    // toggle in its corner, the bar ending at the panel's edge.
    let mut buf = Buffer::empty(window);
    shell(true).render(window, &mut buf, &mut state);
    let edge = state.panel_edge_area().unwrap();
    assert_eq!((edge.x, edge.y), (100, 0), "level with the top bar");
    assert_eq!(
        state.panel_area().unwrap().y,
        2,
        "the content under the head and its rule"
    );
    assert!(
        state.palette_area().unwrap().right() <= 100,
        "the bar stops at the panel"
    );
    assert_eq!(state.panel_toggle_area(), Some(Rect::new(136, 0, 3, 1)));
    let open = look.paint("shell.base.panelOpen.panelToggle", "ink").unwrap();
    assert_eq!(buf[(137, 0)].fg, look.terminal(open), "foreground while open");
    let row: String = (101..136).map(|x| buf[(x, 0)].symbol().to_string()).collect();
    assert!(row.contains("Detail"), "the head's title: {row:?}");
    // A press on it, and its name in the status line while it has focus.
    let press = Pointer::new(PointerKind::Press, Position::new(137, 0));
    assert_eq!(state.pointer(press), ShellEvent::PanelToggle);
    state.panel_toggle_focus = true;
    let mut buf = Buffer::empty(window);
    shell(true).render(window, &mut buf, &mut state);
    assert_eq!(buf[(135, 0)].symbol(), glyphs.ring_start);
    assert!(lines(&buf)[29].contains("Hide the panel"), "{:?}", lines(&buf)[29]);
    let mut buf = Buffer::empty(window);
    shell(false).render(window, &mut buf, &mut state);
    assert!(lines(&buf)[29].contains("Show the panel"));
    // Below lg the panel is a sheet under the top bar: the toggle stays over the bar's end.
    let small = Rect::new(0, 0, 100, 24);
    let mut buf = Buffer::empty(small);
    shell(true).render(small, &mut buf, &mut state);
    assert!(state.panel_sheet().is_some());
    assert_eq!(state.panel_toggle_area(), Some(Rect::new(96, 0, 3, 1)));
    assert_eq!(ShellWords::default().by_id("shell.showPanel"), Some("Show the panel"));
    assert_eq!(ShellWords::default().by_id("shell.hidePanel"), Some("Hide the panel"));
}

#[test]
fn from_lg_up_to_xl_the_open_panel_narrows_the_rail_to_its_icons() {
    use ratatui::layout::Position;
    use sokkel_tui::cells::{LG_COLS, XL_COLS};
    use sokkel_tui::{Pointer, PointerKind, Shell, ShellState};
    let look = look();
    let shell = |open: bool| {
        Shell::new(&look, rail(&look), TopBar::new(&look), StatusLine::new(&look)).panel(open.then_some(40))
    };
    let icons = rail(&look).collapsed(true, true).width();
    let draw = |cols: u16, open: bool, state: &mut ShellState| {
        let window = Rect::new(0, 0, cols, 30);
        let mut buf = Buffer::empty(window);
        shell(open).render(window, &mut buf, state);
        state.entries()[0].1.width + 1
    };
    let mut state = ShellState::default();
    // From lg up to xl, open: its icons, whatever the app holds.
    for cols in [LG_COLS, 135, XL_COLS - 1] {
        assert_eq!(draw(cols, true, &mut state), icons, "{cols} columns, open");
        assert!(state.narrowed() && state.rail_collapsed());
    }
    // Closed, from xl, and below lg (a sheet over the page): as the app holds it.
    for (cols, open) in [(135, false), (XL_COLS, true), (160, true), (LG_COLS - 1, true)] {
        assert!(draw(cols, open, &mut state) > icons, "{cols} columns, open {open}");
        assert!(!state.narrowed());
    }
    // The mark widens a narrowed rail for the reader, until the narrowing ends.
    draw(135, true, &mut state);
    let press = Pointer::new(PointerKind::Press, Position::new(1, 0));
    state.pointer(press);
    assert!(draw(135, true, &mut state) > icons, "widened");
    assert!(draw(135, true, &mut state) > icons, "kept widened");
    state.toggle_rail();
    assert_eq!(draw(135, true, &mut state), icons, "collapse narrows it again");
    state.toggle_rail();
    draw(135, false, &mut state);
    assert_eq!(draw(135, true, &mut state), icons, "opened again, narrowed again");
    assert!(state.rail_folded());
}

#[test]
fn below_md_the_panels_tabs_stand_in_a_strip_at_the_foot() {
    use ratatui::layout::Position;
    use sokkel_tui::{PanelTab, Shell, ShellState, SidePanel};
    let look = look();
    let glyphs = look.glyphs();
    let tabs = |icons: bool| {
        let (run, log) = (PanelTab::new("run", "Run"), PanelTab::new("log", "Log"));
        if icons {
            vec![run.icon(">"), log.icon("=")]
        } else {
            vec![run, log]
        }
    };
    let shell = |open: bool, icons: bool| {
        Shell::new(&look, rail(&look), TopBar::new(&look), StatusLine::new(&look))
            .panel(open.then_some(40))
            .panel_head(Some(SidePanel::new(&look, tabs(icons))))
            .panel_toggle(true)
            .panel_strip(true)
    };
    let window = Rect::new(0, 0, 80, 24);
    let mut state = ShellState::default();
    let mut buf = Buffer::empty(window);
    shell(false, true).render(window, &mut buf, &mut state);
    // Its rule, then each tab its icon over its label; the status line above it; no toggle.
    assert_eq!(state.strip_area(), Some(Rect::new(0, 21, 80, 3)));
    assert_eq!(
        state.panel_toggle_area(),
        None,
        "the strip stands in the toggle's place"
    );
    let across = look.box_glyphs("radius-surface").across;
    assert!((0..80).all(|x| buf[(x, 21)].symbol() == across));
    let text = lines(&buf);
    assert!(text[22].contains('>') && text[23].contains("Run") && text[23].contains("Log"));
    let tabs_at = state.strip_tabs().to_vec();
    assert_eq!(tabs_at.len(), 2);
    assert_eq!(tabs_at[0].1, Rect::new(1, 22, 39, 2), "a column in from the end");
    assert_eq!(tabs_at[1].1, Rect::new(41, 22, 38, 2), "a column apart");
    assert_eq!(state.strip_hit(Position::new(50, 23)), Some(1));
    assert_eq!(state.panel_sheet(), None);
    // Open: the sheet rises from the strip across the window, from under the top bar, over the
    // status line; the strip is drawn over the scrim, its shown tab chosen.
    let mut buf = Buffer::empty(window);
    let s = shell(true, true);
    s.render(window, &mut buf, &mut state);
    look.scrim(&mut buf, window);
    s.render_panel(&mut buf, &mut state);
    let top = TopBar::height(&look);
    assert_eq!(state.panel_sheet(), Some(Rect::new(0, top, 80, 21 - top)));
    assert_eq!(
        state.panel_area().map(|r| (r.x, r.width)),
        Some((0, 80)),
        "no start edge"
    );
    let chosen = look.paint("side-panel.base.selected.tab", "ground").unwrap();
    assert_eq!(buf[(5, 23)].bg, look.terminal(chosen));
    assert_eq!(buf[(50, 23)].bg, buf[(0, 23)].bg, "the other tab on the strip's ground");
    // Keyboard focus: the ring beside each end of the tab, on both its rows.
    state.strip_focus = Some(1);
    let mut buf = Buffer::empty(window);
    shell(false, true).render(window, &mut buf, &mut state);
    assert_eq!(buf[(40, 22)].symbol(), glyphs.ring_start);
    assert_eq!(buf[(79, 23)].symbol(), glyphs.ring_end);
    // With no icons, a row of labels under the rule.
    let mut buf = Buffer::empty(window);
    shell(false, false).render(window, &mut buf, &mut state);
    assert_eq!(state.strip_area(), Some(Rect::new(0, 22, 80, 2)));
    // From md the toggle again, no strip.
    let wide = Rect::new(0, 0, 100, 24);
    let mut buf = Buffer::empty(wide);
    shell(false, true).render(wide, &mut buf, &mut state);
    assert_eq!(state.strip_area(), None);
    assert!(state.panel_toggle_area().is_some());
}

#[test]
fn the_panel_strip_wears_side_panels_paints_and_its_labels_role() {
    use sokkel_tui::text::TextRole;
    use sokkel_tui::{PanelStrip, PanelTab};
    let look = look();
    let t = |c| look.terminal(c);
    let panel = |f: &str| look.paint("side-panel.base.rest.panel", f).unwrap();
    let area = Rect::new(0, 0, 40, 2);
    // No icons: one row of labels in the label role, under a rule row in the panel's edge.
    let tabs = [PanelTab::new("d", "Detail"), PanelTab::new("l", "Log")];
    let mut buf = Buffer::empty(area);
    PanelStrip::new(&look, tabs.clone()).open(true).render(area, &mut buf);
    let across = look.box_glyphs("radius-surface").across;
    assert_eq!(buf[(5, 0)].symbol(), across);
    assert_eq!(buf[(5, 0)].fg, t(panel("edge")));
    assert_eq!(buf[(5, 0)].bg, t(panel("ground")));
    let label = TextRole::Label.style(&look).add_modifier;
    let (_, rest) = PanelStrip::new(&look, tabs.clone()).layout(area)[1];
    let x = (rest.x..rest.right()).find(|&x| buf[(x, 1)].symbol() == "L").unwrap();
    assert_eq!(buf[(x, 1)].modifier, label, "a tab at rest in the label role");
    assert_eq!(
        buf[(x, 1)].fg,
        t(look.paint("side-panel.base.rest.tab", "ink").unwrap())
    );
    // With icons: the label under its icon in the help role.
    let tabs = [
        PanelTab::new("d", "Detail").icon("i"),
        PanelTab::new("l", "Log").icon("i"),
    ];
    let area = Rect::new(0, 0, 40, 3);
    let mut buf = Buffer::empty(area);
    PanelStrip::new(&look, tabs).render(area, &mut buf);
    let x = (0..40).find(|&x| buf[(x, 2)].symbol() == "L").unwrap();
    assert_eq!(buf[(x, 2)].modifier, TextRole::Help.style(&look).add_modifier);
}

#[test]
fn a_move_keeps_a_parent_with_its_children_and_a_child_among_its_siblings() {
    let look = look();
    let groups = [
        RailGroup::new(None, [RailEntry::new("Runs"), RailEntry::new("Jobs")]),
        RailGroup::new(
            None,
            [
                RailEntry::new("harbor"),
                RailEntry::new("Hosts").parent(true),
                RailEntry::new("api").child(),
                RailEntry::new("db").child(),
                RailEntry::new("larkspur"),
            ],
        )
        .reorder(),
    ];
    let r = Rail::new(&look, "T", "Tidevann").groups(groups.clone());
    // A group without onReorder takes no move.
    assert_eq!(r.reorder(0, 0, true), None);
    // harbor down: past Hosts and its children.
    let m = r.reorder(1, 0, true).unwrap();
    assert_eq!((m.from, m.to, m.len, m.place, m.count), (0, 3, 1, 2, 3));
    assert_eq!(r.moved(&m), "harbor moved to 2 of 3");
    let mut g = groups[1].clone();
    g.apply(&m);
    let labels: Vec<&str> = g.entries.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(labels, ["Hosts", "api", "db", "harbor", "larkspur"]);
    // Hosts up: with its children.
    let m = r.reorder(1, 1, false).unwrap();
    assert_eq!((m.from, m.to, m.len, m.place), (1, 0, 3, 1));
    let mut g = groups[1].clone();
    g.apply(&m);
    let labels: Vec<&str> = g.entries.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(labels, ["Hosts", "api", "db", "harbor", "larkspur"]);
    // Hosts down: past larkspur.
    let m = r.reorder(1, 1, true).unwrap();
    assert_eq!((m.from, m.to, m.len), (1, 2, 3));
    let mut g = groups[1].clone();
    g.apply(&m);
    let labels: Vec<&str> = g.entries.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(labels, ["harbor", "larkspur", "Hosts", "api", "db"]);
    // A child among its parent's: api down, then no further than db.
    let m = r.reorder(1, 2, true).unwrap();
    assert_eq!((m.from, m.to, m.len, m.place, m.count), (2, 3, 1, 2, 2));
    assert_eq!(r.reorder(1, 3, true), None, "db is the last child");
    assert_eq!(r.reorder(1, 2, false), None, "api is the first child");
    // The ends.
    assert_eq!(r.reorder(1, 0, false), None);
    assert_eq!(r.reorder(1, 4, true), None);
}

#[test]
fn the_foot_items_stack_up_from_the_foot_row_under_its_rule() {
    use sokkel_tui::RailFootItem;
    let look = look();
    let strip = rail(&look)
        .foot_items([RailFootItem::new("+", "New project"), RailFootItem::new("?", "Help")])
        .strip()
        .labels(false);
    let area = Rect::new(0, 0, 7, 16);
    let mut buf = Buffer::empty(area);
    (&strip).render(area, &mut buf);
    let l = lines(&buf);
    // The account on the foot row, the last item over it, the first over that, the rule on top.
    assert!(l[15].contains(" a "), "{l:?}");
    assert_eq!(l[14].chars().nth(2), Some('?'), "an icon alone, centered: {l:?}");
    assert_eq!(l[13].chars().nth(2), Some('+'), "{l:?}");
    assert!(l[12].contains('─'), "the rule over the topmost: {l:?}");
    let layout = strip.layout(area, 0);
    assert_eq!(
        layout.foot_items,
        vec![(0, Rect::new(0, 13, 6, 1)), (1, Rect::new(0, 14, 6, 1))]
    );
    assert_eq!(layout.account, Some(Rect::new(0, 15, 6, 1)));
    assert!(layout.entries.iter().all(|(_, r)| r.bottom() <= 12), "{layout:?}");
    assert_eq!(strip.foot_tip(1).as_deref(), Some("Help"), "named in the status line");
    let mut buf = Buffer::empty(area);
    (&strip.clone().foot_focused(Some(0))).render(area, &mut buf);
    assert!(lines(&buf)[13].starts_with('▌'), "focus-mark at its row's start");
    // Without an account the last item stands on the foot row; at compact no rule.
    let compact = look.clone().with_density(Density::Compact);
    let bare = Rail::new(&compact, "T", "Tidevann")
        .foot_items([RailFootItem::new("+", "New project")])
        .strip()
        .labels(false);
    let mut buf = Buffer::empty(area);
    (&bare).render(area, &mut buf);
    let l = lines(&buf);
    assert_eq!(l[15].chars().nth(2), Some('+'), "{l:?}");
    assert!(!l[14].contains('─'), "no rule at compact: {l:?}");
    // Expanded: the icon and the label, as an entry's; the label written, so no tip.
    let open = rail(&look).foot_items([RailFootItem::new("+", "New project")]);
    let l = draw(29, 16, &open);
    assert!(l[14].contains("+ New project"), "{l:?}");
    assert_eq!(open.foot_tip(0), None);
}

#[test]
fn the_top_bars_middle_stands_at_its_center_and_below_md_on_a_row_of_its_own() {
    let look = look();
    let g = look.glyphs();
    let controls = || {
        [
            Button::icon(&look, g.play, "Play"),
            Button::icon(&look, g.pause, "Pause"),
        ]
    };
    let bar = TopBar::new(&look)
        .trail(["Tidevann", "Runs", "nightly-export"])
        .window(Width::Medium)
        .center(controls());
    let l = bar.layout(Rect::new(0, 0, 100, 1));
    assert_eq!(
        l.center,
        vec![Rect::new(46, 0, 3, 1), Rect::new(50, 0, 3, 1)],
        "centered, a column apart"
    );
    assert!(
        l.crumbs.last().unwrap().right() <= 44,
        "the trail gives way before the middle"
    );
    assert_eq!(bar.rows(), TopBar::height(&look));
    let narrow = TopBar::new(&look)
        .trail(["Tidevann", "Runs"])
        .window(Width::Narrow)
        .center(controls());
    assert_eq!(narrow.rows(), TopBar::height(&look) + 1);
    let l = narrow.layout(Rect::new(0, 0, 60, 1));
    assert_eq!(l.center[0], Rect::new(26, 1, 3, 1), "the row under the bar's");
    let drawn = draw(60, 3, &narrow);
    assert!(
        drawn[2].chars().all(|c| c == '─'),
        "the rule under both rows: {drawn:?}"
    );
}

#[test]
fn the_side_panels_head_closes_tabs_and_ends_in_add_and_more() {
    use ratatui::layout::Position;
    use sokkel_tui::{
        Item, KeyPress, PanelSide, PanelTab, PopupRow, SidePanel, SidePanelEvent, SidePanelHit, snapshot,
    };
    let look = look();
    let head = SidePanel::new(
        &look,
        [
            PanelTab::new("detail", "Detail"),
            PanelTab::new("log", "Log").closable(true),
        ],
    )
    .side(PanelSide::Left)
    .add_button(true)
    .menu([PopupRow::Item(Item::new("Close all"))]);
    let area = Rect::new(0, 0, 40, 4);
    let mut buf = Buffer::empty(area);
    head.render(area, &mut buf, true);
    let text = snapshot::text(&buf);
    let first = text.lines().next().unwrap();
    // Upper case, the closable tab's x; add and more three columns each, a column apart, before
    // the column kept at a left panel's end.
    assert!(first.starts_with("  DETAIL   LOG ×"), "{text}");
    assert!(first.ends_with(" +   …  "), "{text}");
    let l = head.layout(area);
    assert_eq!(l.more, Some(Rect::new(36, 0, 3, 1)));
    assert_eq!(l.add, Some(Rect::new(32, 0, 3, 1)));
    let (_, log) = l.tabs[1];
    assert_eq!(
        head.hit_piece(area, Position::new(log.right() - 2, 0)),
        Some(SidePanelHit::Close(1))
    );
    assert_eq!(
        head.hit_piece(area, Position::new(log.x + 1, 0)),
        Some(SidePanelHit::Tab(1))
    );
    assert_eq!(head.press(SidePanelHit::More), SidePanelEvent::More);
    assert_eq!(
        head.key(1, KeyPress::new(sokkel_tui::Key::Delete)),
        SidePanelEvent::Remove(1)
    );
    assert_eq!(
        head.key(0, KeyPress::new(sokkel_tui::Key::Delete)),
        SidePanelEvent::Ignored
    );
}

/// A screen that hands the shell its own side panel (parts/shell-panel): held by the shell, or by
/// the screen when `open` is given.
struct Screen {
    open: Option<bool>,
    calls: std::rc::Rc<std::cell::RefCell<Vec<bool>>>,
}

impl sokkel_tui::app::ShellApp for Screen {
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann"),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look)),
        }
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut()
            .set_string(area.x, area.y, "runs of nightly-export", ratatui::style::Style::new());
    }

    fn shell_panel(&self) -> Option<sokkel_tui::ShellPanel> {
        let p = sokkel_tui::ShellPanel::new("runs");
        Some(match self.open {
            Some(o) => p.open(o),
            None => p,
        })
    }

    fn panel(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut()
            .set_string(area.x, area.y, "run 1,200 detail", ratatui::style::Style::new());
    }

    fn open_panel(&mut self) {
        self.calls.borrow_mut().push(true);
        if self.open.is_some() {
            self.open = Some(true);
        }
    }

    fn close_panel(&mut self) {
        self.calls.borrow_mut().push(false);
        if self.open.is_some() {
            self.open = Some(false);
        }
    }
}

fn screen_shot(open: Option<bool>, size: (u16, u16), keys: &[&str]) -> (String, Vec<bool>) {
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let app = Screen {
        open,
        calls: calls.clone(),
    };
    let keys: Vec<sokkel_tui::KeyPress> = keys.iter().filter_map(|k| sokkel_tui::KeyPress::named(k)).collect();
    let text = snapshot::text(&sokkel_tui::app::shot(app, look(), size, |_| {}, &keys));
    let calls = calls.borrow().clone();
    (text, calls)
}

/// The Tabs from the page's start to the panel toggle, found by the words it says on focus.
fn tabs_to_toggle(open: Option<bool>, size: (u16, u16), words: &str) -> usize {
    (1..20)
        .find(|&n| screen_shot(open, size, &vec!["tab"; n]).0.contains(words))
        .expect("the toggle is a stop that says its words")
}

#[test]
fn a_screens_panel_held_by_the_shell_opens_from_lg_and_names_the_toggle() {
    use sokkel_tui::ShellPanelWords;
    let words = ShellPanelWords::default();
    assert_eq!(words.by_id("shellPanel.show"), Some("Show the details"));
    assert_eq!(words.by_id("shellPanel.hide"), Some("Hide the details"));
    assert_eq!(words.by_id("shellPanel.close"), None);
    // From lg the shell holds it open, as a column beside the page.
    let (text, _) = screen_shot(None, (160, 30), &[]);
    assert!(
        text.contains("run 1,200 detail") && text.contains("runs of nightly-export"),
        "{text}"
    );
    // Below lg the shell holds it closed.
    let (text, _) = screen_shot(None, (80, 24), &[]);
    assert!(!text.contains("run 1,200 detail"), "{text}");
    // The toggle says this part's words, and Enter on it closes the panel and opens it again.
    let n = tabs_to_toggle(None, (160, 30), "Hide the details");
    let mut keys = vec!["tab"; n];
    keys.push("enter");
    let (text, calls) = screen_shot(None, (160, 30), &keys);
    assert!(
        !text.contains("run 1,200 detail") && text.contains("Show the details"),
        "{text}"
    );
    assert_eq!(calls, vec![false], "onOpenChange heard");
    keys.push("enter");
    let (text, calls) = screen_shot(None, (160, 30), &keys);
    assert!(
        text.contains("run 1,200 detail") && text.contains("Hide the details"),
        "{text}"
    );
    assert_eq!(calls, vec![false, true]);
}

#[test]
fn a_screens_panel_held_by_the_screen_follows_its_open() {
    // Closed by the screen, it stays closed at any width; the toggle asks the screen to open it.
    let (text, _) = screen_shot(Some(false), (160, 30), &[]);
    assert!(!text.contains("run 1,200 detail"), "{text}");
    let n = tabs_to_toggle(Some(false), (160, 30), "Show the details");
    let mut keys = vec!["tab"; n];
    keys.push("enter");
    let (text, calls) = screen_shot(Some(false), (160, 30), &keys);
    assert_eq!(calls, vec![true]);
    assert!(text.contains("run 1,200 detail"), "{text}");
    // Open below lg, it is the sheet over the page, and Escape closes it.
    let (text, _) = screen_shot(Some(true), (80, 24), &[]);
    assert!(text.contains("run 1,200 detail"), "{text}");
    let (text, calls) = screen_shot(Some(true), (80, 24), &["esc"]);
    assert_eq!(calls, vec![false]);
    assert!(!text.contains("run 1,200 detail"), "{text}");
}

#[test]
fn the_panels_sheet_keeps_its_tabs_add_and_more_and_the_strips_sheet_its_title() {
    use ratatui::layout::Position;
    use sokkel_tui::side_panel::SidePanelHit;
    use sokkel_tui::{Item, PanelTab, Pointer, PointerKind, Shell, ShellState, SidePanel};
    let look = look();
    let shell = |strip: bool| {
        Shell::new(&look, rail(&look), TopBar::new(&look), StatusLine::new(&look))
            .panel(Some(40))
            .panel_head(Some(
                SidePanel::new(&look, [PanelTab::new("run", "Run"), PanelTab::new("log", "Log")])
                    .add_button(true)
                    .menu([Item::new("Pin the panel").into()]),
            ))
            .panel_toggle(true)
            .panel_strip(strip)
    };
    // From md below lg the sheet over the page keeps its tabs, add and more.
    let window = Rect::new(0, 0, 100, 24);
    let mut state = ShellState::default();
    let mut buf = Buffer::empty(window);
    let s = shell(false);
    s.render(window, &mut buf, &mut state);
    s.render_panel(&mut buf, &mut state);
    assert!(state.panel_sheet().is_some());
    assert_eq!(state.panel_tabs().len(), 2);
    let (add, more) = (state.panel_add_area().unwrap(), state.panel_more_area().unwrap());
    assert_eq!(
        more.right(),
        window.right() - 1,
        "the sheet's head keeps one column at its end"
    );
    assert_eq!(add.right() + 1, more.x);
    assert_eq!(
        state.panel_hit(Position::new(add.x + 1, add.y)),
        Some(SidePanelHit::Add)
    );
    assert_eq!(state.panel_hit(Position::new(more.x, more.y)), Some(SidePanelHit::More));
    // The pointer over add lights it.
    state.pointer(Pointer::new(PointerKind::Move, Position::new(add.x + 1, add.y)));
    let mut lit = Buffer::empty(window);
    s.render(window, &mut lit, &mut state);
    s.render_panel(&mut lit, &mut state);
    assert_ne!(lit[(add.x + 1, add.y)].bg, buf[(add.x + 1, add.y)].bg);
    // Below md the sheet the strip raises names the shown tab alone; the strip holds the tabs.
    let window = Rect::new(0, 0, 80, 24);
    let mut state = ShellState::default();
    let mut buf = Buffer::empty(window);
    let s = shell(true);
    s.render(window, &mut buf, &mut state);
    s.render_panel(&mut buf, &mut state);
    assert!(state.panel_tabs().is_empty() && state.panel_add_area().is_none() && state.panel_more_area().is_none());
    assert_eq!(state.strip_tabs().len(), 2);
}

#[test]
fn a_frame_with_no_foot_gives_its_rows_to_the_content() {
    let look = look();
    let s = ShellLayout::new(&look, Rect::new(0, 0, 120, 30), 29).without_foot();
    assert_eq!(
        s.content,
        Rect::new(29, 2, 91, 28),
        "the content reaches the window's bottom edge"
    );
    assert_eq!(s.foot, Rect::new(29, 30, 91, 0), "no foot row");
    assert_eq!(s.rail, Some(Rect::new(0, 0, 29, 30)), "the rail as before");
}

#[test]
fn a_shell_with_no_foot_draws_no_strip_and_keeps_the_page_in_place() {
    use sokkel_tui::{Shell, ShellState};
    let look = look();
    let window = Rect::new(0, 0, 120, 30);
    let frame = |foot: Option<StatusLine<'_>>| {
        let shell = Shell::new(&look, rail(&look), TopBar::new(&look), foot);
        let mut state = ShellState::default();
        let mut buf = Buffer::empty(window);
        let page = shell.render(window, &mut buf, &mut state);
        (page, state, buf)
    };
    let (with, _, footed) = frame(Some(StatusLine::new(&look).note("Live", NoteTone::Live).live(true)));
    let (without, state, bare) = frame(None);
    assert_eq!(
        (without.x, without.y, without.width),
        (with.x, with.y, with.width),
        "showing or hiding the foot keeps the page where it is"
    );
    assert_eq!(without.bottom(), 30, "the page reaches the window's bottom edge");
    assert_eq!(without.height, with.height + StatusLine::height(&look));
    let footed = lines(&footed);
    let bare = lines(&bare);
    assert!(footed[29].contains("Live"), "{}", footed[29]);
    for (y, row) in bare.iter().enumerate().skip(26) {
        assert_eq!(row.chars().skip(29).filter(|c| *c != ' ').count(), 0, "row {y}: {row}");
    }
    let account = state.account().expect("the account in the rail's foot cell");
    assert_eq!(account.bottom(), 30, "the foot cell stays at the rail's own foot");
    assert!(bare[account.y as usize].contains("ada"), "{}", bare[account.y as usize]);
}

#[test]
fn with_no_foot_a_tip_is_said_over_the_contents_foot_rows() {
    use sokkel_tui::{Shell, ShellState};
    let look = look();
    let window = Rect::new(0, 0, 120, 30);
    let tip = Tip {
        words: "Retry sync-inventory".into(),
        shortcut: None,
    };
    let shell = Shell::new(&look, rail(&look), TopBar::new(&look), None).tip(Some(tip));
    let mut state = ShellState::default();
    let mut buf = Buffer::empty(window);
    let page = shell.render(window, &mut buf, &mut state);
    // The page draws to its bottom row; the tip stands over it, the page not moved.
    buf.set_string(
        page.x,
        page.bottom() - 1,
        "the page's last row",
        ratatui::style::Style::new(),
    );
    shell.render_tip(&mut buf, &state);
    let l = lines(&buf);
    assert!(l[29].contains("Retry sync-inventory"), "{}", l[29]);
    assert!(!l[29].contains("the page's last row"));
    assert_eq!(page.bottom(), 30);

    // Nothing to say: nothing drawn over the page.
    let quiet = Shell::new(&look, rail(&look), TopBar::new(&look), None);
    let mut state = ShellState::default();
    let mut buf = Buffer::empty(window);
    let page = quiet.render(window, &mut buf, &mut state);
    buf.set_string(
        page.x,
        page.bottom() - 1,
        "the page's last row",
        ratatui::style::Style::new(),
    );
    quiet.render_tip(&mut buf, &state);
    assert!(lines(&buf)[29].contains("the page's last row"));

    // With a foot the tip is the status line's, and render_tip draws nothing.
    let footed = Shell::new(&look, rail(&look), TopBar::new(&look), StatusLine::new(&look)).tip(Some(Tip {
        words: "Retry sync-inventory".into(),
        shortcut: None,
    }));
    let mut state = ShellState::default();
    let mut buf = Buffer::empty(window);
    let page = footed.render(window, &mut buf, &mut state);
    assert!(lines(&buf)[29].contains("Retry sync-inventory"));
    assert_eq!(page.bottom(), 28);
}

#[test]
fn a_kiosk_with_no_foot_fills_the_window() {
    use sokkel_tui::{Shell, ShellState};
    let look = look();
    let window = Rect::new(0, 0, 120, 30);
    let shell = Shell::new(&look, rail(&look), TopBar::new(&look), None);
    let mut state = ShellState::default();
    state.kiosk = true;
    let mut buf = Buffer::empty(window);
    let page = shell.render(window, &mut buf, &mut state);
    assert_eq!(page.bottom(), 30);
}

/// An app with no live state to report: no foot, and its page's tip said over the content.
struct Quiet;

impl sokkel_tui::app::ShellApp for Quiet {
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: rail(look),
            top: TopBar::new(look),
            foot: None,
        }
    }

    fn tip(&self) -> Option<Tip> {
        Some(Tip {
            words: "Pause nightly-export".into(),
            shortcut: None,
        })
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        let style = ratatui::style::Style::new();
        f.buffer_mut()
            .set_string(area.x, area.y, "runs of nightly-export", style);
        f.buffer_mut()
            .set_string(area.x, area.bottom() - 3, "the page's foot", style);
    }
}

#[test]
fn the_runtime_draws_no_foot_for_an_app_with_none_and_says_its_tip_over_the_page() {
    let look = look();
    for (cols, rows) in [(120, 30), (80, 24)] {
        let buf = sokkel_tui::app::shot(Quiet, look.clone(), (cols, rows), |_| {}, &[]);
        let l = lines(&buf);
        let last = rows as usize - 1;
        assert!(l[last].contains("Pause nightly-export"), "{cols}: {}", l[last]);
        assert!(
            l[last - 2].contains("the page's foot"),
            "{cols}: the page reaches the edge: {}",
            l[last - 2]
        );
    }
}

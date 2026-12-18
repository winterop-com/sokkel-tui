//! The runtime's pieces: the settings dialog's choices, Tab order and presses, the shell's state.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::Widget;
use sokkel_tui::settings::{look_chose, look_section};
use sokkel_tui::{
    Density, Fact, Key, KeyPress, Look, NoteTone, Pointer, PointerKind, Rail, RailEntry, RailGroup, Scheme, Setting,
    SettingsDialog, SettingsEvent, SettingsFocus, SettingsGroup, SettingsSection, SettingsState, Shell, ShellEvent,
    ShellState, StatusLine, TopBar,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn press(at: (u16, u16)) -> Pointer {
    Pointer::new(PointerKind::Press, Position::new(at.0, at.1))
}

#[test]
fn a_choice_turns_by_key_and_by_press_and_the_look_follows() {
    let look = look();
    let dialog = SettingsDialog::new(&look, [SettingsGroup::new(None, [look_section(&look)])]);
    let mut st = SettingsState::default();
    // Tab goes from the search through the entry to the first choice.
    assert_eq!(
        dialog.order(&st)[..3],
        [
            SettingsFocus::Search,
            SettingsFocus::Entry(0, 0),
            SettingsFocus::Control(0)
        ]
    );
    dialog.handle(&mut st, KeyPress::new(Key::Tab));
    dialog.handle(&mut st, KeyPress::new(Key::Tab));
    dialog.handle(&mut st, KeyPress::new(Key::Tab));
    assert_eq!(st.focus, SettingsFocus::Control(1));
    // The scheme is dark (option 1): a press turns it to light (option 0).
    let event = dialog.handle(&mut st, KeyPress::new(Key::Enter));
    assert_eq!(event, SettingsEvent::Chose(1, 0));
    let id = dialog.setting(&st, 1).unwrap().id.clone();
    let light = look_chose(&look, &id, 0).unwrap();
    assert_eq!(light.scheme(), Scheme::Light);
    // By the pointer: the dialog drawn, a press on the density's control.
    let window = Rect::new(0, 0, 120, 40);
    let area = dialog.area(window);
    let mut buf = Buffer::empty(window);
    dialog.render(area, &mut buf, &mut st);
    let control = dialog.layout(area, &st).controls[2].1;
    let event = dialog.press(&mut st, area, Position::new(control.x, control.y));
    assert_eq!(event, SettingsEvent::Chose(2, 1));
    assert_eq!(look_chose(&look, "density", 1).unwrap().density(), Density::Compact);
    // A press outside closes it.
    assert_eq!(dialog.press(&mut st, area, Position::new(0, 0)), SettingsEvent::Close);
}

#[test]
fn a_choice_is_drawn_saying_its_option() {
    let look = look();
    let section = SettingsSection::new(
        "frame",
        "Frame",
        [Setting::new("rail", "Rail", 0).choice(["Expanded", "Collapsed"], 1)],
    );
    let dialog = SettingsDialog::new(&look, [SettingsGroup::new(None, [section])]);
    let window = Rect::new(0, 0, 120, 40);
    let mut buf = Buffer::empty(window);
    let mut st = SettingsState::default();
    dialog.render(dialog.area(window), &mut buf, &mut st);
    assert!(sokkel_tui::snapshot::text(&buf).contains("▏Collapsed▕"));
}

fn shell(look: &Look) -> Shell<'_> {
    Shell::new(
        look,
        Rail::new(look, "T", "Tidevann")
            .groups([RailGroup::new(None, [RailEntry::new("Runs"), RailEntry::new("Jobs")])]),
        TopBar::new(look).trail(["Tidevann", "Runs"]),
        StatusLine::new(look)
            .note("Live", NoteTone::Live)
            .facts([Fact::new("12s ago")]),
    )
}

#[test]
fn the_shell_collapses_goes_to_entries_and_opens_its_drawer_below_md() {
    let look = look();
    let mut st = ShellState::default();
    let wide = Rect::new(0, 0, 120, 30);
    let mut buf = Buffer::empty(wide);
    let page = shell(&look).render(wide, &mut buf, &mut st);
    assert!(page.x > 29, "the page beside the rail: {page:?}");
    // The collapse control at the head's end.
    assert_eq!(st.pointer(press((26, 0))), ShellEvent::Changed);
    assert!(st.collapsed);
    shell(&look).render(wide, &mut buf, &mut st);
    // Collapsed, the head expands it again.
    assert_eq!(st.pointer(press((1, 0))), ShellEvent::Changed);
    assert!(!st.collapsed);
    shell(&look).render(wide, &mut buf, &mut st);
    let ShellEvent::Entry(0, 1) = st.pointer(press((3, 3))) else {
        panic!("a press on Jobs goes there")
    };
    // Below md: the menu button opens the drawer, Escape closes it.
    let narrow = Rect::new(0, 0, 60, 30);
    let mut buf = Buffer::empty(narrow);
    shell(&look).render(narrow, &mut buf, &mut st);
    assert_eq!(st.pointer(press((1, 0))), ShellEvent::Changed);
    assert!(st.drawer);
    shell(&look).render_drawer(&mut buf, &mut st);
    assert!(st.covers(Position::new(2, 5)));
    assert_eq!(st.key(KeyPress::new(Key::Escape)), ShellEvent::Changed);
    assert!(!st.drawer);
}

#[test]
fn a_press_on_the_account_asks_for_its_menu() {
    use sokkel_tui::RailFoot;
    let look = look();
    let shell = Shell::new(
        &look,
        Rail::new(&look, "T", "Tidevann")
            .groups([RailGroup::new(None, [RailEntry::new("Runs")])])
            .foot(RailFoot {
                letter: "a".into(),
                color: "kind-violet".into(),
                name: "ada".into(),
            }),
        TopBar::new(&look),
        StatusLine::new(&look),
    );
    let window = Rect::new(0, 0, 120, 30);
    let mut buf = Buffer::empty(window);
    let mut st = ShellState::default();
    shell.render(window, &mut buf, &mut st);
    assert_eq!(st.account(), Some(Rect::new(0, 29, 28, 1)));
    assert_eq!(st.pointer(press((5, 29))), ShellEvent::Account);
}

#[test]
fn the_search_takes_typing_until_enter_and_says_where_the_cursor_is() {
    let look = look();
    let shell = Shell::new(
        &look,
        Rail::new(&look, "T", "Tidevann"),
        TopBar::new(&look).search(""),
        StatusLine::new(&look),
    );
    let window = Rect::new(0, 0, 120, 30);
    let mut buf = Buffer::empty(window);
    let mut st = ShellState::default();
    shell.render(window, &mut buf, &mut st);
    assert!(st.focus_search());
    for c in "sync".chars() {
        assert_eq!(st.key(KeyPress::new(Key::Char(c))), ShellEvent::Search);
    }
    assert_eq!(st.query, "sync");
    shell.render(window, &mut buf, &mut st);
    let cursor = st.cursor_position().expect("a cursor while typing");
    // The field at column 30 (the rail, its edge, a gap): edge, magnifier, a space, the query.
    assert_eq!(cursor.x, 30 + 3 + 4, "after the magnifier and the query: {cursor:?}");
    assert!(sokkel_tui::snapshot::text(&buf).contains("⌕ sync"));
    assert_eq!(
        st.key(KeyPress::new(Key::Enter)),
        ShellEvent::Submit,
        "the app answers it"
    );
    assert!(!st.searching);
    assert_eq!(st.query, "sync", "the query is kept for the app");
    shell.render(window, &mut buf, &mut st);
    assert_eq!(st.cursor_position(), None);
}

#[test]
fn down_leaves_the_search_for_the_page_and_escape_clears_before_it_leaves() {
    let look = look();
    let shell = Shell::new(
        &look,
        Rail::new(&look, "T", "Tidevann"),
        TopBar::new(&look).search(""),
        StatusLine::new(&look),
    );
    let window = Rect::new(0, 0, 120, 30);
    let mut buf = Buffer::empty(window);
    let mut st = ShellState::default();
    shell.render(window, &mut buf, &mut st);
    assert!(st.focus_search());
    st.key(KeyPress::new(Key::Char('x')));
    assert_eq!(
        st.key(KeyPress::new(Key::Escape)),
        ShellEvent::Search,
        "the query cleared"
    );
    assert!(st.searching && st.query.is_empty());
    assert_eq!(
        st.key(KeyPress::new(Key::Escape)),
        ShellEvent::Changed,
        "then it leaves"
    );
    assert!(!st.searching);
    assert!(st.focus_search());
    assert_eq!(st.key(KeyPress::new(Key::Down)), ShellEvent::ToPage);
    assert!(!st.searching);
}

#[test]
fn the_look_is_kept_under_the_webs_keys_and_read_back() {
    use sokkel_tui::app::{APPEARANCE_KEY, SCHEME_KEY, read_look, write_look};
    let dir = std::env::temp_dir().join(format!("sokkel-tui-kept-{}", std::process::id()));
    let path = dir.join("appearance.json");
    let amber = Look::new("amber", Scheme::Light)
        .unwrap()
        .with_density(Density::Compact);
    write_look(&path, &amber).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains(SCHEME_KEY) && text.contains(APPEARANCE_KEY) && text.contains("\"amber\""));
    let back = read_look(&path, &look()).unwrap();
    assert_eq!(
        (back.theme(), back.scheme(), back.density()),
        ("amber", Scheme::Light, Density::Compact)
    );
    assert!(read_look(&dir.join("missing.json"), &look()).is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

/// A small app on the runtime: one refused command.
struct Refuses;

impl sokkel_tui::app::ShellApp for Refuses {
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann").groups([RailGroup::new(None, [RailEntry::new("Runs")])]),
            top: TopBar::new(look).trail(["Tidevann", "Runs"]),
            foot: Some(StatusLine::new(look)),
        }
    }

    fn page(&mut self, _f: &mut ratatui::Frame, _area: Rect, _cx: &mut sokkel_tui::app::Cx) {}

    fn commands(&self) -> Vec<sokkel_tui::CommandGroup> {
        vec![sokkel_tui::CommandGroup::new(
            "Runs",
            [sokkel_tui::Command::new("retry", "Retry sync-inventory")],
        )]
    }

    fn command(&mut self, _id: &str) -> sokkel_tui::app::Ran {
        sokkel_tui::app::Ran::Refused(Some("sync-inventory is already running".into()))
    }
}

#[test]
fn the_runtime_opens_the_palette_and_keeps_it_open_with_a_refusal() {
    let keys: Vec<KeyPress> = ["ctrl-k", "r", "e", "t", "r", "y", "enter"]
        .iter()
        .filter_map(|k| KeyPress::named(k))
        .collect();
    let buf = sokkel_tui::app::shot(Refuses, look(), (120, 30), |_| {}, &keys);
    let text = sokkel_tui::snapshot::text(&buf);
    assert!(text.contains("⌕ retry"), "the query kept: {text}");
    assert!(text.contains("sync-inventory is already running"));
    // A second Ctrl+K closes it; Escape with nothing open leaves the app running.
    let keys: Vec<KeyPress> = ["ctrl-k", "ctrl-k", "esc"]
        .iter()
        .filter_map(|k| KeyPress::named(k))
        .collect();
    let text = sokkel_tui::snapshot::text(&sokkel_tui::app::shot(Refuses, look(), (120, 30), |_| {}, &keys));
    assert!(!text.contains("Search or run a command"));
}

/// An app with two places: `b` goes to the second, the page says where it is.
struct Places {
    at: String,
}

impl sokkel_tui::app::ShellApp for Places {
    fn route(&self) -> String {
        self.at.clone()
    }

    fn go(&mut self, route: &str) {
        self.at = route.into();
    }

    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann"),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look)),
        }
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut()
            .set_string(area.x, area.y, format!("at {}", self.at), ratatui::style::Style::new());
    }

    fn shortcuts(&self) -> Vec<sokkel_tui::Binding<String>> {
        vec![sokkel_tui::Binding::new(
            sokkel_tui::Keys::Char('b'),
            "b".into(),
            "Go to b",
        )]
    }

    fn command(&mut self, id: &str) -> sokkel_tui::app::Ran {
        self.at = id.into();
        sokkel_tui::app::Ran::Done
    }
}

#[test]
fn escape_with_nothing_open_goes_back_along_the_routes() {
    let shot = |keys: &[&str]| {
        let keys: Vec<KeyPress> = keys.iter().filter_map(|k| KeyPress::named(k)).collect();
        let app = Places { at: "a".into() };
        sokkel_tui::snapshot::text(&sokkel_tui::app::shot(app, look(), (120, 30), |_| {}, &keys))
    };
    assert!(shot(&["b"]).contains("at b"));
    assert!(shot(&["b", "backspace"]).contains("at b"), "Backspace is no Back key");
    assert!(shot(&["b", "esc"]).contains("at a"));
    assert!(shot(&["b", "esc", "esc"]).contains("at a"), "nothing further back");
}

#[test]
fn a_banner_takes_its_row_under_the_top_bar_and_its_words_go_to_the_status_line_when_cut() {
    use sokkel_tui::{Banner, BannerTone};
    let look = look();
    let words = "disconnected from https://api.example.org: connection refused (os error 61)";
    let shell = |banner: bool| {
        Shell::new(
            &look,
            Rail::new(&look, "T", "Tidevann"),
            TopBar::new(&look),
            StatusLine::new(&look).note("Live", NoteTone::Live),
        )
        .banner(banner.then(|| Banner::new(&look, BannerTone::Critical, words)))
    };
    let narrow = Rect::new(0, 0, 60, 20);
    let mut buf = Buffer::empty(narrow);
    let mut st = ShellState::default();
    let without = shell(false).render(narrow, &mut buf, &mut st);
    let mut buf = Buffer::empty(narrow);
    let with = shell(true).render(narrow, &mut buf, &mut st);
    assert_eq!(with.y, without.y + 1, "the page a row lower while it shows");
    let text = sokkel_tui::snapshot::text(&buf);
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines[2].starts_with(" ! disconnected from") && lines[2].contains('…'),
        "{lines:?}"
    );
    // The status line takes the words as its tip, in place of its note: as much as its row holds.
    assert!(lines[19].contains("disconnected from https://api.example.org") && !lines[19].contains("Live"));
    assert_eq!(
        buf[(3, 2)].bg,
        look.terminal(look.paint("banner.critical.rest.container", "ground").unwrap())
    );
}

#[test]
fn full_screen_drops_the_rail_and_the_top_bar_and_escape_leaves_it() {
    let look = look();
    let shell = Shell::new(
        &look,
        Rail::new(&look, "T", "Tidevann").groups([RailGroup::new(None, [RailEntry::new("Runs")])]),
        TopBar::new(&look).trail(["Tidevann", "Runs"]),
        StatusLine::new(&look).note("Live", NoteTone::Live),
    );
    let window = Rect::new(0, 0, 120, 30);
    let mut buf = Buffer::empty(window);
    let mut st = ShellState::default();
    st.kiosk = true;
    let page = shell.render(window, &mut buf, &mut st);
    assert!(page.x < 5 && page.y < 3, "the page from the window's start: {page:?}");
    let text = sokkel_tui::snapshot::text(&buf);
    assert!(
        !text.contains("Tidevann") && text.contains("Live"),
        "no rail, no top bar, the status line kept"
    );
    assert_eq!(st.key(KeyPress::new(Key::Escape)), ShellEvent::Changed);
    assert!(!st.kiosk);
}

/// An app whose rail has a parent of two hosts; the page says which entry was chosen.
struct Hosts {
    chosen: String,
}

impl sokkel_tui::app::ShellApp for Hosts {
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann").groups([RailGroup::new(
                None,
                [
                    RailEntry::new("Hosts").icon("▣").parent(false),
                    RailEntry::new("api.example.org").child(),
                    RailEntry::new("harbor.example.org").child(),
                ],
            )]),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look)),
        }
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut().set_string(
            area.x + 30,
            area.bottom() - 1,
            format!("chose {}", self.chosen),
            ratatui::style::Style::new(),
        );
    }

    fn entry(&mut self, group: usize, entry: usize) {
        self.chosen = format!("{group}.{entry}");
    }
}

#[test]
fn a_collapsed_parent_opens_its_children_in_a_flyout() {
    let shot = |keys: &[&str]| {
        let keys: Vec<KeyPress> = keys.iter().filter_map(|k| KeyPress::named(k)).collect();
        let app = Hosts { chosen: "none".into() };
        sokkel_tui::snapshot::text(&sokkel_tui::app::shot(
            app,
            look(),
            (100, 24),
            |s| s.collapsed = true,
            &keys,
        ))
    };
    let open = shot(&["tab", "enter"]);
    assert!(
        open.contains("api.example.org") && open.contains("harbor.example.org"),
        "{open}"
    );
    assert!(open.contains("chose none"), "the parent itself is no place");
    assert!(
        shot(&["tab", "enter", "down", "enter"]).contains("chose 0.2"),
        "harbor, by its place"
    );
}

/// A tall page beside a side panel.
struct Paneled;

impl sokkel_tui::app::ShellApp for Paneled {
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann"),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look)),
        }
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut()
            .set_string(area.x, area.y, "the page", ratatui::style::Style::new());
    }

    fn page_rows(&self, _look: &Look, _width: u16) -> Option<u16> {
        Some(200)
    }

    fn panel_width(&self) -> Option<u16> {
        Some(44)
    }

    fn panel(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut()
            .set_string(area.x, area.y, "the panel", ratatui::style::Style::new());
    }
}

#[test]
fn a_panel_over_a_tall_page_below_lg_is_a_sheet_over_it() {
    // Below lg the panel is a sheet over the page, which stays under the scrim out of reach.
    let text = sokkel_tui::snapshot::text(&sokkel_tui::app::shot(Paneled, look(), (80, 30), |_| {}, &[]));
    assert!(text.contains("the panel") && !text.contains("the page"), "{text}");
    // Wide, the tall page scrolls beside it.
    let text = sokkel_tui::snapshot::text(&sokkel_tui::app::shot(Paneled, look(), (160, 45), |_| {}, &[]));
    assert!(text.contains("the panel") && text.contains("the page"), "{text}");
}

#[test]
fn left_and_right_go_back_and_forward_along_the_routes() {
    let shot = |keys: &[&str]| {
        let keys: Vec<KeyPress> = keys.iter().filter_map(|k| KeyPress::named(k)).collect();
        let app = Places { at: "a".into() };
        sokkel_tui::snapshot::text(&sokkel_tui::app::shot(app, look(), (120, 30), |_| {}, &keys))
    };
    assert!(shot(&["b", "left"]).contains("at a"), "Left the page leaves goes back");
    assert!(
        shot(&["b", "left", "right"]).contains("at b"),
        "Right goes forward again"
    );
    assert!(
        shot(&["b", "left", "right", "right"]).contains("at b"),
        "nothing further forward"
    );
    // A new route clears what Forward had: back to a, then b again by its shortcut, then Right
    // has nowhere to go.
    assert!(shot(&["b", "esc", "b", "right"]).contains("at b"));
    assert!(shot(&["b", "esc", "b", "left"]).contains("at a"));
}

/// Places whose page holds one control; passing, it lets the arrows it leaves go on.
struct Stopped(Places, bool);

impl sokkel_tui::app::ShellApp for Stopped {
    fn route(&self) -> String {
        self.0.route()
    }
    fn go(&mut self, route: &str) {
        self.0.go(route)
    }
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        self.0.chrome(look)
    }
    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, cx: &mut sokkel_tui::app::Cx) {
        self.0.page(f, area, cx);
        let at = Rect {
            y: area.y + 1,
            height: 1,
            ..area
        };
        if self.1 {
            cx.focus.stop_passing(sokkel_tui::FocusId::new("control"), at);
        } else {
            cx.focus.stop(sokkel_tui::FocusId::new("control"), at);
        }
    }
    fn shortcuts(&self) -> Vec<sokkel_tui::Binding<String>> {
        self.0.shortcuts()
    }
    fn command(&mut self, id: &str) -> sokkel_tui::app::Ran {
        self.0.command(id)
    }
}

#[test]
fn a_focused_control_on_the_page_keeps_its_arrows() {
    let shot = |keys: &[&str]| {
        let keys: Vec<KeyPress> = keys.iter().filter_map(|k| KeyPress::named(k)).collect();
        let app = Stopped(Places { at: "a".into() }, false);
        sokkel_tui::snapshot::text(&sokkel_tui::app::shot(app, look(), (120, 30), |_| {}, &keys))
    };
    // On b, focus moves to the page's control: Left is the control's, though it leaves it.
    assert!(shot(&["b", "left"]).contains("at b"));
    // Escape still goes back.
    assert!(shot(&["b", "esc"]).contains("at a"));
    // A stop that passes the arrows it leaves (a table) lets Left go back.
    let passing = |keys: &[&str]| {
        let keys: Vec<KeyPress> = keys.iter().filter_map(|k| KeyPress::named(k)).collect();
        let app = Stopped(Places { at: "a".into() }, true);
        sokkel_tui::snapshot::text(&sokkel_tui::app::shot(app, look(), (120, 30), |_| {}, &keys))
    };
    assert!(passing(&["b", "left"]).contains("at a"));
}

/// A page with one control that says whether it has focus; with or without a route.
struct Says(bool);

impl sokkel_tui::app::ShellApp for Says {
    fn route(&self) -> String {
        if self.0 { "overview".into() } else { String::new() }
    }
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann"),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look)),
        }
    }
    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, cx: &mut sokkel_tui::app::Cx) {
        let id = sokkel_tui::FocusId::new("instances");
        cx.focus.stop_passing(id, Rect { height: 1, ..area });
        let words = if cx.focus.is(id) { "focused" } else { "unfocused" };
        f.buffer_mut()
            .set_string(area.x, area.y, words, ratatui::style::Style::new());
    }
}

#[test]
fn the_pages_first_stop_has_focus_from_the_start() {
    for routed in [true, false] {
        let keys: Vec<KeyPress> = ["home"].iter().filter_map(|k| KeyPress::named(k)).collect();
        let text = sokkel_tui::snapshot::text(&sokkel_tui::app::shot(Says(routed), look(), (150, 40), |_| {}, &keys));
        assert!(
            text.contains("focused") && !text.contains("unfocused"),
            "routed {routed}: {text}"
        );
    }
}

/// An app that hands the terminal over: `g` launches (a command answering Suspend), `x` asks the
/// runtime for the palette as a press on its own dialog's button would, `q` quits by a command.
struct Launches {
    at: String,
    ran: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    asked: Option<String>,
}

impl sokkel_tui::app::ShellApp for Launches {
    fn route(&self) -> String {
        self.at.clone()
    }

    fn go(&mut self, route: &str) {
        self.at = route.into();
    }

    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann")
                .groups([RailGroup::new(None, [RailEntry::new("Runs"), RailEntry::new("Jobs")])]),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look)),
        }
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut()
            .set_string(area.x, area.y, format!("at {}", self.at), ratatui::style::Style::new());
    }

    fn shortcuts(&self) -> Vec<sokkel_tui::Binding<String>> {
        vec![
            sokkel_tui::Binding::new(sokkel_tui::Keys::Char('b'), "b".into(), "Go to b"),
            sokkel_tui::Binding::new(sokkel_tui::Keys::Char('g'), "launch".into(), "Launch"),
            sokkel_tui::Binding::new(
                sokkel_tui::Keys::Mod('p'),
                sokkel_tui::app::OPEN_PALETTE.into(),
                "Open the command palette",
            ),
        ]
    }

    fn command(&mut self, id: &str) -> sokkel_tui::app::Ran {
        match id {
            "launch" => sokkel_tui::app::Ran::Suspend,
            _ => {
                self.at = id.into();
                sokkel_tui::app::Ran::Done
            }
        }
    }

    fn commands(&self) -> Vec<sokkel_tui::CommandGroup> {
        vec![sokkel_tui::CommandGroup::new(
            "Jobs",
            [sokkel_tui::Command::new("launch", "Launch nightly-export")],
        )]
    }

    fn suspended(&mut self, id: &str) {
        self.ran.borrow_mut().push(id.into());
    }

    fn key(&mut self, key: KeyPress, _cx: &mut sokkel_tui::app::Cx) -> sokkel_tui::app::Flow {
        if key.is(Key::Char('x')) {
            self.asked = Some(sokkel_tui::app::OPEN_PALETTE.into());
            return sokkel_tui::app::Flow::Handled;
        }
        if key.is(Key::Char('l')) {
            self.asked = Some("launch".into());
            return sokkel_tui::app::Flow::Handled;
        }
        sokkel_tui::app::Flow::Ignored
    }

    fn take_command(&mut self) -> Option<String> {
        self.asked.take()
    }
}

fn launches(keys: &[&str], collapsed: bool) -> (String, Vec<String>) {
    let ran = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let app = Launches {
        at: "a".into(),
        ran: ran.clone(),
        asked: None,
    };
    let keys: Vec<KeyPress> = keys.iter().filter_map(|k| KeyPress::named(k)).collect();
    let buf = sokkel_tui::app::shot(app, look(), (120, 30), |s| s.collapsed = collapsed, &keys);
    let ran = ran.borrow().clone();
    (sokkel_tui::snapshot::text(&buf), ran)
}

#[test]
fn a_command_that_suspends_hands_the_terminal_over_and_the_frame_stays_as_it_was() {
    let (open, _) = launches(&["b"], true);
    let (text, ran) = launches(&["b", "g"], true);
    assert_eq!(ran, ["launch"], "the app ran with the terminal given back");
    assert!(text.contains("at b"), "the route kept: {text}");
    assert_eq!(text, open, "the frame as it was, the rail still collapsed");
    // From the palette too: it closes, and the app runs outside.
    let (text, ran) = launches(&["ctrl-k", "l", "a", "u", "n", "c", "h", "enter"], false);
    assert!(!text.contains("Search or run a command"), "the palette closed");
    assert_eq!(ran, ["launch"]);
}

#[test]
fn the_app_asks_for_a_command_from_its_own_keys_and_presses() {
    // A key of the app's (a dialog's button pressed, say) asks for a command the runtime runs.
    let (_, ran) = launches(&["l", "b"], false);
    assert_eq!(ran, ["launch"]);
    let (text, _) = launches(&["x", "b"], false);
    assert!(text.contains("⌕ b"), "the palette, asked for, takes the typing: {text}");
}

#[test]
fn an_app_binds_a_key_of_its_own_to_the_palette() {
    let (text, _) = launches(&["ctrl-p"], false);
    assert!(text.contains("Search or run a command"), "{text}");
    // Mod+K stays the palette's own.
    let (text, _) = launches(&["ctrl-k"], false);
    assert!(text.contains("Search or run a command"));
}

#[test]
fn an_app_says_where_its_look_is_kept() {
    use sokkel_tui::app::ShellApp;
    struct Named;
    impl ShellApp for Named {
        fn id(&self) -> Option<&str> {
            Some("tidevann")
        }
        fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
            sokkel_tui::app::Chrome {
                rail: Rail::new(look, "T", "Tidevann"),
                top: TopBar::new(look),
                foot: Some(StatusLine::new(look)),
            }
        }
        fn page(&mut self, _f: &mut ratatui::Frame, _area: Rect, _cx: &mut sokkel_tui::app::Cx) {}
    }
    struct Elsewhere;
    impl ShellApp for Elsewhere {
        fn kept_path(&self) -> Option<std::path::PathBuf> {
            Some("/Volumes/harbor/tidevann/appearance.json".into())
        }
        fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
            Named.chrome(look)
        }
        fn page(&mut self, _f: &mut ratatui::Frame, _area: Rect, _cx: &mut sokkel_tui::app::Cx) {}
    }
    assert_eq!(
        Named.kept_path(),
        sokkel_tui::app::kept_path("tidevann"),
        "under its id by default"
    );
    assert_eq!(
        Elsewhere.kept_path(),
        Some("/Volumes/harbor/tidevann/appearance.json".into()),
        "where the app says"
    );
}

/// An app with a side panel taller than the window: forty rows of detail.
struct Tall;

impl sokkel_tui::app::ShellApp for Tall {
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann"),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look)),
        }
    }

    fn page(&mut self, _f: &mut ratatui::Frame, _area: Rect, _cx: &mut sokkel_tui::app::Cx) {}

    fn panel_width(&self) -> Option<u16> {
        Some(40)
    }

    fn panel_rows(&self, _look: &Look, _width: u16) -> Option<u16> {
        Some(40)
    }

    fn panel(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        assert_eq!(area.height, 40, "drawn whole");
        for k in 0..area.height {
            f.buffer_mut()
                .set_string(area.x, area.y + k, format!("row {k}"), ratatui::style::Style::new());
        }
    }
}

#[test]
fn a_side_panel_taller_than_the_window_scrolls() {
    let look = look();
    let buf = sokkel_tui::app::shot(Tall, look.clone(), (160, 20), |_| {}, &[]);
    let text = sokkel_tui::snapshot::text(&buf);
    assert!(text.contains("row 0") && !text.contains("row 39"), "{text}");
    let thumb = look.glyphs().scroll_thumb;
    assert!(
        sokkel_tui::snapshot::text(&buf).lines().any(|l| l.ends_with(thumb)),
        "a scroller at its end: {text}"
    );
}

#[test]
fn the_status_line_keeps_each_fact_whole_and_drops_the_last_that_has_no_room() {
    let look = look();
    let line = StatusLine::new(&look).facts([
        Fact::new("12s ago"),
        Fact::labeled("Host", "nightly-export.example.org").code(),
    ]);
    // One row: 38 columns inside the padding, 26 of them for the facts. The host has no room
    // left and drops out of sight whole; the first fact stays whole.
    let area = Rect::new(0, 0, 40, 1);
    let mut buf = Buffer::empty(area);
    (&line).render(area, &mut buf);
    let row = sokkel_tui::snapshot::text(&buf);
    let row = row.lines().next().unwrap();
    assert!(row.ends_with(" 12s ago "), "{row:?}");
    assert!(!row.contains("Host") && !row.contains('\u{2026}'), "{row:?}");
}

/// Places whose page on b holds two controls and, opened, puts the focus on the second itself.
struct Puts(Places, bool);

impl sokkel_tui::app::ShellApp for Puts {
    fn route(&self) -> String {
        self.0.route()
    }
    fn go(&mut self, route: &str) {
        self.0.go(route)
    }
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        self.0.chrome(look)
    }
    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, cx: &mut sokkel_tui::app::Cx) {
        self.0.page(f, area, cx);
        let row = |k: u16| Rect {
            y: area.y + 1 + k,
            height: 1,
            ..area
        };
        let (first, second) = (sokkel_tui::FocusId::new("first"), sokkel_tui::FocusId::new("second"));
        cx.focus.stop(first, row(0));
        cx.focus.stop(second, row(1));
        // Opened at b, once, as a markdown view opened at a line puts it.
        if self.0.at == "b" && !self.1 {
            self.1 = true;
            cx.focus.set(second);
        }
        let says = if cx.focus.is(second) { "second has focus" } else { "" };
        f.buffer_mut()
            .set_string(area.x, area.y + 3, says, ratatui::style::Style::new());
    }
    fn shortcuts(&self) -> Vec<sokkel_tui::Binding<String>> {
        self.0.shortcuts()
    }
    fn command(&mut self, id: &str) -> sokkel_tui::app::Ran {
        self.0.command(id)
    }
}

#[test]
fn a_route_change_leaves_the_focus_where_the_new_page_put_it() {
    let keys: Vec<KeyPress> = ["b", "x"].iter().filter_map(|k| KeyPress::named(k)).collect();
    let app = Puts(Places { at: "a".into() }, false);
    let text = sokkel_tui::snapshot::text(&sokkel_tui::app::shot(app, look(), (120, 30), |_| {}, &keys));
    assert!(text.contains("at b") && text.contains("second has focus"), "{text}");
    // A page that puts it nowhere: its first stop takes it, as before.
    let keys: Vec<KeyPress> = ["b", "x"].iter().filter_map(|k| KeyPress::named(k)).collect();
    let app = Puts(Places { at: "a".into() }, true);
    let text = sokkel_tui::snapshot::text(&sokkel_tui::app::shot(app, look(), (120, 30), |_| {}, &keys));
    assert!(text.contains("at b") && !text.contains("second has focus"), "{text}");
}

/// An app with someone signed in: the account menu has a name to head it.
struct Signed;

impl sokkel_tui::app::ShellApp for Signed {
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann")
                .groups([RailGroup::new(None, [RailEntry::new("Runs")])])
                .foot(sokkel_tui::RailFoot {
                    letter: "a".into(),
                    color: "kind-violet".into(),
                    name: "ada".into(),
                }),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look)),
        }
    }

    fn page(&mut self, _f: &mut ratatui::Frame, _area: Rect, _cx: &mut sokkel_tui::app::Cx) {}
}

#[test]
fn the_account_menu_has_no_scheme_and_its_appearance_opens_the_settings_there() {
    let shot = |names: &[&str]| {
        let keys: Vec<KeyPress> = names.iter().filter_map(|k| KeyPress::named(k)).collect();
        sokkel_tui::snapshot::text(&sokkel_tui::app::shot(Signed, look(), (120, 30), |_| {}, &keys))
    };
    // Tab goes along the frame's stops to the account; Enter opens its menu.
    let opened = (1..12)
        .map(|n| {
            let mut k = vec!["tab"; n];
            k.push("enter");
            k
        })
        .find(|k| shot(k).contains("Keyboard shortcuts"))
        .expect("the account menu reached and opened");
    let menu = shot(&opened);
    assert!(menu.contains("Appearance"), "{menu}");
    for word in ["Scheme", "Light", "Dark"] {
        assert!(!menu.contains(word), "no {word} row in the account menu: {menu}");
    }
    // Settings is highlighted first; Down then Enter chooses Appearance.
    let mut keys = opened.clone();
    keys.extend(["down", "enter"]);
    let settings = shot(&keys);
    assert!(
        settings.contains("Light or dark."),
        "the settings at Appearance: {settings}"
    );
    // The palette still switches the scheme.
    assert!(shot(&["ctrl-k", "l", "i", "g", "h", "t"]).contains("Switch light and dark"));
}

#[test]
fn below_md_tab_reaches_the_account_in_the_drawer_and_keys_open_its_menu() {
    let shot = |names: &[&str]| {
        let keys: Vec<KeyPress> = names.iter().filter_map(|k| KeyPress::named(k)).collect();
        let open_drawer = |st: &mut ShellState| st.drawer = true;
        sokkel_tui::snapshot::text(&sokkel_tui::app::shot(Signed, look(), (80, 24), open_drawer, &keys))
    };
    let at_rest = shot(&[]);
    assert!(at_rest.contains("ada") && !at_rest.contains("Appearance"), "{at_rest}");
    // Tab goes along the stops to the account in the drawer's foot; Enter opens its menu.
    let tabs = (1..16)
        .map(|n| vec!["tab"; n])
        .find(|k| {
            let mut k = k.clone();
            k.push("enter");
            shot(&k).contains("Appearance")
        })
        .expect("the account in the drawer reached by Tab");
    for press in ["enter", "space"] {
        let mut k = tabs.clone();
        k.push(press);
        let menu = shot(&k);
        assert!(
            menu.contains("Settings") && menu.contains("Appearance"),
            "{press}: {menu}"
        );
    }
    // Escape closes the menu, the drawer stays, and focus is back on the account: Enter opens it
    // again.
    let mut k = tabs.clone();
    k.extend(["enter", "esc"]);
    let closed = shot(&k);
    assert!(
        !closed.contains("Appearance") && closed.contains("Tidevann"),
        "{closed}"
    );
    k.push("enter");
    assert!(shot(&k).contains("Appearance"), "focus returned to the account");
}

#[test]
fn below_md_keys_alone_open_the_drawer_and_tab_stays_inside_it() {
    let shot = |names: &[&str]| {
        let keys: Vec<KeyPress> = names.iter().filter_map(|k| KeyPress::named(k)).collect();
        sokkel_tui::snapshot::text(&sokkel_tui::app::shot(Signed, look(), (80, 24), |_| {}, &keys))
    };
    let at_rest = shot(&[]);
    assert!(!at_rest.contains("Tidevann"), "the rail is hidden below md: {at_rest}");
    // The menu button is the first stop: Tab then Enter (or Space) opens the drawer.
    for press in ["enter", "space"] {
        let open = shot(&["tab", press]);
        assert!(open.contains("Tidevann") && open.contains("ada"), "{press}: {open}");
    }
    let open = ["tab", "enter"];
    let with = |more: &[&'static str]| {
        let mut k = open.to_vec();
        k.extend_from_slice(more);
        shot(&k)
    };
    // Inside the drawer the stops are its entry and the account, round and round: the second Tab
    // and the fourth reach the account, Shift+Tab from nothing reaches it too; none reaches the
    // search, the palette's button or the page under the scrim.
    for keys in [&["tab", "tab"][..], &["tab", "tab", "tab", "tab"], &["shift-tab"]] {
        let mut k = keys.to_vec();
        k.push("enter");
        let menu = with(&k);
        assert!(menu.contains("Appearance"), "{keys:?} then Enter: {menu}");
    }
    for n in 1..8 {
        let mut k = vec!["tab"; n];
        k.push("enter");
        let after = with(&k);
        assert!(
            !after.contains("Search or run a command"),
            "Tab {n} left the drawer: {after}"
        );
    }
    // Escape closes the drawer and gives focus back to the menu button: Enter opens it again.
    let closed = with(&["esc"]);
    assert!(!closed.contains("Tidevann"), "{closed}");
    assert!(
        with(&["esc", "enter"]).contains("Tidevann"),
        "focus back on the menu button"
    );
}

/// A side panel the panel toggle shows and hides.
struct Toggled(bool);

impl sokkel_tui::app::ShellApp for Toggled {
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann"),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look)),
        }
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut()
            .set_string(area.x, area.y, "the page", ratatui::style::Style::new());
    }

    fn panel_width(&self) -> Option<u16> {
        self.0.then_some(44)
    }

    fn panel_toggle(&self) -> bool {
        true
    }

    fn open_panel(&mut self) {
        self.0 = true;
    }

    fn close_panel(&mut self) {
        self.0 = false;
    }

    fn panel(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut()
            .set_string(area.x, area.y, "in the panel", ratatui::style::Style::new());
    }
}

#[test]
fn the_panel_toggle_is_a_stop_after_the_top_bar_and_shows_and_hides_the_panel() {
    let shot = |open: bool, keys: &[&str], size: (u16, u16)| {
        let keys: Vec<KeyPress> = keys.iter().filter_map(|k| KeyPress::named(k)).collect();
        sokkel_tui::snapshot::text(&sokkel_tui::app::shot(Toggled(open), look(), size, |_| {}, &keys))
    };
    for size in [(140, 30), (100, 24)] {
        // Tab from the page reaches the toggle; its name is in the status line.
        let tabs = (1..12)
            .find(|&n| {
                let keys = vec!["tab"; n];
                shot(false, &keys, size).contains("Show the panel")
            })
            .expect("the toggle is a stop");
        let mut keys = vec!["tab"; tabs];
        keys.push("enter");
        let opened = shot(false, &keys, size);
        assert!(opened.contains("in the panel"), "Enter shows it: {opened}");
        assert!(opened.contains("Hide the panel"), "focus kept on it: {opened}");
        keys.push("space");
        let closed = shot(false, &keys, size);
        assert!(!closed.contains("in the panel"), "Space hides it: {closed}");
    }
}

/// A side panel with two tabs, in a strip at the foot below md.
struct Stripped {
    open: bool,
    tab: usize,
}

impl sokkel_tui::app::ShellApp for Stripped {
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann"),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look)),
        }
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut()
            .set_string(area.x, area.y, "the page", ratatui::style::Style::new());
    }

    fn panel_width(&self) -> Option<u16> {
        self.open.then_some(44)
    }

    fn panel_tabs(&self) -> Vec<sokkel_tui::PanelTab> {
        vec![
            sokkel_tui::PanelTab::new("run", "Run").icon(">"),
            sokkel_tui::PanelTab::new("log", "Log").icon("="),
        ]
    }

    fn panel_tab(&self) -> usize {
        self.tab
    }

    fn show_panel_tab(&mut self, tab: usize) {
        self.tab = tab;
    }

    fn panel_toggle(&self) -> bool {
        true
    }

    fn panel_strip(&self) -> bool {
        true
    }

    fn open_panel(&mut self) {
        self.open = true;
    }

    fn close_panel(&mut self) {
        self.open = false;
    }

    fn panel(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        let words = if self.tab == 0 { "the run" } else { "the log" };
        f.buffer_mut()
            .set_string(area.x, area.y, words, ratatui::style::Style::new());
    }
}

#[test]
fn the_panels_strip_raises_switches_and_lowers_the_sheet_by_keys() {
    let ring = look().glyphs().ring_start;
    let shot = |keys: &[&str]| {
        let keys: Vec<KeyPress> = keys.iter().filter_map(|k| KeyPress::named(k)).collect();
        let buf = sokkel_tui::app::shot(Stripped { open: false, tab: 0 }, look(), (80, 24), |_| {}, &keys);
        sokkel_tui::snapshot::text(&buf)
    };
    let foot = |text: &str| text.lines().skip(21).collect::<Vec<_>>().join("\n");
    // Tab reaches the shown tab: its ring in the strip.
    let n = (1..10)
        .find(|&n| foot(&shot(&vec!["tab"; n])).contains(ring))
        .expect("the strip's shown tab is a stop");
    let to = vec!["tab"; n];
    let with = |more: &[&str]| {
        let mut keys = to.clone();
        keys.extend_from_slice(more);
        shot(&keys)
    };
    let raised = with(&["enter"]);
    assert!(raised.contains("the run") && !raised.contains("the page"), "{raised}");
    let lowered = with(&["enter", "space"]);
    assert!(
        lowered.contains("the page") && !lowered.contains("the run"),
        "{lowered}"
    );
    // Right moves focus along without pressing; Enter there raises the sheet on that tab.
    assert!(with(&["right"]).contains("the page"));
    let log = with(&["right", "enter"]);
    assert!(log.contains("the log"), "{log}");
    // With the sheet up, another tab switches it; Escape lowers it.
    assert!(with(&["enter", "right", "enter"]).contains("the log"));
    assert!(with(&["enter", "esc"]).contains("the page"));
    // From md, no strip: the toggle.
    let wide = sokkel_tui::snapshot::text(&sokkel_tui::app::shot(
        Stripped { open: false, tab: 0 },
        look(),
        (100, 24),
        |_| {},
        &[],
    ));
    assert!(!wide.lines().last().unwrap_or("").contains("Run"));
}

/// A strip without its labels, its tile linking home, the account in its foot.
struct Icons {
    at: String,
}

impl sokkel_tui::app::ShellApp for Icons {
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann")
                .home("runs")
                .groups([RailGroup::new(
                    None,
                    [
                        RailEntry::new("Runs").icon(">").active(),
                        RailEntry::new("Jobs").icon("#"),
                    ],
                )])
                .foot(sokkel_tui::RailFoot {
                    letter: "a".into(),
                    color: "kind-violet".into(),
                    name: "ada".into(),
                })
                .strip()
                .labels(false),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look).facts([Fact::new("12s ago")])),
        }
    }

    fn route(&self) -> String {
        self.at.clone()
    }

    fn go(&mut self, route: &str) {
        self.at = route.into();
    }

    fn entry(&mut self, _g: usize, e: usize) {
        self.at = ["runs", "jobs"][e].into();
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut()
            .set_string(area.x, area.y, format!("at {}", self.at), ratatui::style::Style::new());
    }
}

#[test]
fn a_strip_without_labels_keeps_its_link_home_and_the_accounts_compact_face() {
    let shot = |at: &str, names: &[&str]| {
        let keys: Vec<KeyPress> = names.iter().filter_map(|k| KeyPress::named(k)).collect();
        sokkel_tui::app::shot(Icons { at: at.into() }, look(), (120, 30), |_| {}, &keys)
    };
    let text = |b: &Buffer| sokkel_tui::snapshot::text(b);
    // Tab reaches the tile first: the status line names it, Enter goes home.
    let first = text(&shot("jobs", &["tab"]));
    let foot = first.lines().last().unwrap();
    assert!(foot.contains("Tidevann"), "the tile's name in the status line: {foot}");
    assert!(text(&shot("jobs", &["tab", "enter"])).contains("at runs"));
    // The account: its name in the status line while it has focus, never beside its tile.
    let tabs = (1..12)
        .map(|n| vec!["tab"; n])
        .find(|k| text(&shot("runs", k)).lines().last().unwrap().contains("ada"))
        .expect("the account reached by Tab");
    let rest = text(&shot("runs", &[]));
    assert!(!rest.contains("ada"), "no name at rest: {rest}");
    let mut k = tabs.clone();
    k.push("enter");
    let buf = shot("runs", &k);
    let menu = text(&buf);
    assert!(menu.contains("Settings") && menu.contains("Appearance"), "{menu}");
    // Beside the strip, past its edge, its last row level with the foot.
    let rows: Vec<&str> = menu.lines().collect();
    let settings = rows.iter().position(|r| r.contains("Settings")).unwrap();
    let x = rows[settings].find("Settings").unwrap();
    assert!(x > 7, "beside the strip: {menu}");
    assert_eq!(buf[(7, 29)].symbol(), "╰", "past its edge, as the flyout opens: {menu}");
    let last = (0..30u16)
        .rev()
        .find(|&y| (7..40u16).any(|x| matches!(buf[(x, y)].symbol(), "╰" | "└" | "+")))
        .unwrap_or_else(|| panic!("the menu's foot: {menu}"));
    assert_eq!(last, 29, "level with the strip's foot: {menu}");
}

/// A rail whose projects the reader puts in order, with a foot item over the account.
#[derive(Default)]
struct Ordered {
    moves: Vec<sokkel_tui::RailMove>,
    at: String,
    strip: bool,
}

impl sokkel_tui::app::ShellApp for Ordered {
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        let projects = self.moves.iter().fold(
            RailGroup::new(
                Some("Projects"),
                [
                    RailEntry::new("harbor").icon("*"),
                    RailEntry::new("juniper").icon("*"),
                    RailEntry::new("larkspur").icon("*"),
                ],
            )
            .reorder(),
            |mut g, m| {
                g.apply(m);
                g
            },
        );
        let rail = Rail::new(look, "T", "Tidevann")
            .groups([
                RailGroup::new(None, [RailEntry::new("Runs").icon(">").active()]),
                projects,
            ])
            .foot_items([sokkel_tui::RailFootItem::new("+", "New project")])
            .foot(sokkel_tui::RailFoot {
                letter: "a".into(),
                color: "kind-violet".into(),
                name: "ada".into(),
            });
        sokkel_tui::app::Chrome {
            rail: if self.strip { rail.strip().labels(false) } else { rail },
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look).facts([Fact::new("12s ago")])),
        }
    }

    fn reorder(&mut self, m: sokkel_tui::RailMove) {
        self.moves.push(m);
    }

    fn foot_item(&mut self, k: usize) {
        self.at = format!("foot item {k}");
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut()
            .set_string(area.x, area.y, format!("at {}", self.at), ratatui::style::Style::new());
    }
}

fn ordered(strip: bool, names: &[&str]) -> String {
    let keys: Vec<KeyPress> = names.iter().filter_map(|k| KeyPress::named(k)).collect();
    let app = Ordered {
        strip,
        ..Ordered::default()
    };
    sokkel_tui::snapshot::text(&sokkel_tui::app::shot(app, look(), (120, 30), |_| {}, &keys))
}

#[test]
fn comma_and_period_move_a_rail_entry_a_place_and_focus_stays_on_it() {
    let order = |text: &str| {
        let at = |name: &str| text.find(name).unwrap_or_else(|| panic!("{name} in {text}"));
        let mut names = ["harbor", "juniper", "larkspur"];
        names.sort_by_key(|n| at(n));
        names
    };
    // With no stop on the page, the first stop after it is the foot's: Tab goes on to the account,
    // Runs, then harbor.
    let text = ordered(false, &["tab", "tab", "tab", "."]);
    assert_eq!(order(&text), ["juniper", "harbor", "larkspur"], "{text}");
    let foot = text.lines().last().unwrap();
    assert!(foot.contains("harbor moved to 2 of 3"), "the move said: {foot}");
    // Focus stays on it: a second move takes it on to the end, and no further.
    let text = ordered(false, &["tab", "tab", "tab", ".", ".", "."]);
    assert_eq!(order(&text), ["juniper", "larkspur", "harbor"], "{text}");
    let text = ordered(false, &["tab", "tab", "tab", ".", ".", ","]);
    assert_eq!(order(&text), ["juniper", "harbor", "larkspur"], "{text}");
    assert!(text.lines().last().unwrap().contains("harbor moved to 2 of 3"));
    // What the move said goes with the next key.
    let text = ordered(false, &["tab", "tab", "tab", ".", "down"]);
    assert!(!text.lines().last().unwrap().contains("moved"), "{text}");
    // At the top `,` moves nothing and opens nothing: the settings' key is the move's here.
    let text = ordered(false, &["tab", "tab", "tab", ","]);
    assert_eq!(order(&text), ["harbor", "juniper", "larkspur"]);
    assert!(!text.contains("Appearance"), "no settings: {text}");
    // On an entry whose group takes no reordering, `,` is the settings still.
    let text = ordered(false, &["tab", "tab", ","]);
    assert!(text.contains("Settings"), "{text}");
    // In a strip without labels too, by the same keys.
    let text = ordered(true, &["tab", "tab", "tab", "."]);
    assert!(
        text.lines().last().unwrap().contains("harbor moved to 2 of 3"),
        "{text}"
    );
}

#[test]
fn a_foot_item_stands_over_the_account_and_is_a_stop() {
    let text = ordered(false, &[]);
    let rows: Vec<&str> = text.lines().collect();
    assert!(rows[29].contains("ada"), "the account on the foot row: {text}");
    assert!(rows[28].contains("+ New project"), "the item over it: {text}");
    assert!(rows[27].contains('─'), "the rule over the topmost: {text}");
    // In a strip, its icon alone, its label in the status line while it has focus.
    let tabs = (1..12)
        .map(|n| vec!["tab"; n])
        .find(|k| ordered(true, k).lines().last().unwrap().contains("New project"))
        .expect("the foot item reached by Tab");
    let text = ordered(true, &tabs);
    let rows: Vec<&str> = text.lines().collect();
    assert!(rows[28].starts_with("▌ "), "focus-mark at its row's start: {text}");
    assert_eq!(rows[28].chars().nth(2), Some('+'), "centered: {text}");
    assert!(!rows[28].contains("New project"));
    // The account after it: Tab goes on to it.
    let mut on = tabs.clone();
    on.push("tab");
    assert!(ordered(true, &on).lines().last().unwrap().contains("ada"));
    // Enter presses it.
    let mut press = tabs;
    press.push("enter");
    assert!(ordered(true, &press).contains("at foot item 0"));
}

/// A side panel with add and a menu, open: the page says what its menu last did.
struct Added {
    tabs: Vec<&'static str>,
    tab: usize,
    did: &'static str,
}

impl sokkel_tui::app::ShellApp for Added {
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann"),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look)),
        }
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut()
            .set_string(area.x, area.y, self.did, ratatui::style::Style::new());
    }

    fn panel_width(&self) -> Option<u16> {
        Some(44)
    }

    fn panel_tabs(&self) -> Vec<sokkel_tui::PanelTab> {
        self.tabs.iter().map(|t| sokkel_tui::PanelTab::new(*t, *t)).collect()
    }

    fn panel_tab(&self) -> usize {
        self.tab
    }

    fn show_panel_tab(&mut self, tab: usize) {
        self.tab = tab;
    }

    fn panel_add(&self) -> bool {
        true
    }

    fn add_panel_tab(&mut self) {
        self.tabs.push("Notes");
        self.tab = self.tabs.len() - 1;
    }

    fn panel_menu(&self) -> Vec<sokkel_tui::PopupRow> {
        vec![
            sokkel_tui::Item::new("Show the log").into(),
            sokkel_tui::Item::new("Pin the panel").into(),
        ]
    }

    fn panel_menu_row(&mut self, row: usize, _sub: Option<usize>) {
        self.did = if row == 1 { "pinned" } else { "log shown" };
    }

    fn panel(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        let words = self.tabs.get(self.tab).copied().unwrap_or_default();
        f.buffer_mut().set_string(
            area.x,
            area.y,
            format!("in {words}, {}", self.did),
            ratatui::style::Style::new(),
        );
    }
}

fn added() -> Added {
    Added {
        tabs: vec!["Run", "Log"],
        tab: 0,
        did: "the page",
    }
}

#[test]
fn the_side_panels_add_and_more_are_stops_the_runtime_wires_in_the_column_and_the_sheet() {
    for size in [(140, 30), (100, 24)] {
        let shot = |keys: &[&str]| {
            let keys: Vec<KeyPress> = keys.iter().filter_map(|k| KeyPress::named(k)).collect();
            sokkel_tui::snapshot::text(&sokkel_tui::app::shot(added(), look(), size, |_| {}, &keys))
        };
        // The head holds the tabs, add and more, in the column and in the sheet below lg alike.
        let head = shot(&[]);
        let row = head.lines().find(|l| l.contains("RUN")).expect("the tabs").to_string();
        assert!(
            row.contains("LOG") && row.contains('+') && row.contains('…'),
            "{size:?}: {row}"
        );
        // Tab reaches add: its name in the status line; Enter adds a tab and shows it.
        let n = (1..20)
            .find(|&n| shot(&vec!["tab"; n]).contains("Add a tab"))
            .unwrap_or_else(|| panic!("{size:?}: add is a stop"));
        let mut keys = vec!["tab"; n];
        keys.push("enter");
        let more = shot(&keys);
        assert!(more.contains("NOTES") && more.contains("in Notes"), "{size:?}: {more}");
        // The next stop is more: its name, and Enter opens the menu under it.
        let mut keys = vec!["tab"; n + 1];
        assert!(shot(&keys).contains("More actions"), "{size:?}");
        keys.push("enter");
        assert!(shot(&keys).contains("Pin the panel"), "{size:?}: the menu is open");
        keys.extend(["down", "enter"]);
        let chose = shot(&keys);
        assert!(
            chose.contains("pinned") && !chose.contains("Pin the panel"),
            "{size:?}: {chose}"
        );
    }
}

/// The frame's rail mode as the app asks it.
struct Moded(sokkel_tui::RailMode);

impl sokkel_tui::app::ShellApp for Moded {
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann").groups([RailGroup::new(None, [RailEntry::new("Runs").active()])]),
            top: TopBar::new(look).trail(["Tidevann", "Runs"]),
            foot: Some(StatusLine::new(look)),
        }
    }

    fn rail_mode(&self) -> sokkel_tui::RailMode {
        self.0
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut()
            .set_string(area.x, area.y, "the page", ratatui::style::Style::new());
    }
}

#[test]
fn rail_mode_none_draws_no_rail_no_drawer_and_no_menu_button_and_hidden_opens_the_drawer_at_every_width() {
    use sokkel_tui::RailMode;
    let menu = look().glyphs().menu;
    let shot = |mode, size, keys: &[&str]| {
        let keys: Vec<KeyPress> = keys.iter().filter_map(|k| KeyPress::named(k)).collect();
        sokkel_tui::snapshot::text(&sokkel_tui::app::shot(Moded(mode), look(), size, |_| {}, &keys))
    };
    for size in [(140, 24), (80, 24)] {
        let none = shot(RailMode::None, size, &[]);
        assert!(!none.contains("T  Tidevann"), "{size:?}: no rail: {none}");
        assert!(
            !none.lines().next().unwrap_or("").contains(menu),
            "{size:?}: no menu button"
        );
        assert!(none.contains("the page"), "{size:?}");
        // Tab finds no menu button to open a drawer with.
        let tabbed = shot(RailMode::None, size, &["tab", "enter"]);
        assert!(!tabbed.contains("T  Tidevann"), "{size:?}: {tabbed}");
        // Hidden: the menu button at every width; Tab reaches it, Enter opens the drawer.
        let hidden = shot(RailMode::Hidden, size, &[]);
        assert!(hidden.lines().next().unwrap_or("").contains(menu), "{size:?}: {hidden}");
        assert!(!hidden.contains("T  Tidevann"), "{size:?}: not in the frame");
        let opened = shot(RailMode::Hidden, size, &["tab", "enter"]);
        assert!(opened.contains("T  Tidevann"), "{size:?}: the drawer: {opened}");
    }
    // Collapsed: from md the rail is its icons alone, its name not drawn.
    let app = shot(RailMode::App, (140, 24), &[]);
    assert!(app.contains("T  Tidevann"), "{app}");
    let collapsed = shot(RailMode::Collapsed, (140, 24), &[]);
    assert!(
        !collapsed.contains("T  Tidevann") && collapsed.contains(" T "),
        "{collapsed}"
    );
}

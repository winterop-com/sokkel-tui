//! The rail as an app's own list (parts/rail's four options in cells): a group's sentence title, a
//! parent's open icon and its fold button, an entry's menu from its more button, and the place
//! shown on its wash alone.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::Widget;
use sokkel_tui::popup::{Item, PopupRow};
use sokkel_tui::{
    Fact, KeyPress, Look, Rail, RailActiveStyle, RailEntry, RailFolds, RailGroup, RailTitleStyle, RailWords, Scheme,
    StatusLine, TextRole, TopBar,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn menu() -> Vec<PopupRow> {
    vec![
        PopupRow::Item(Item::new("Rename")),
        PopupRow::Separator,
        PopupRow::Item(Item::new("Delete").destructive()),
    ]
}

/// A chat app's sidebar: a place, Pinned and Projects titled as written, harbor a folder with a
/// page of its own, its conversation the place shown.
fn groups(harbor_open: bool) -> Vec<RailGroup> {
    vec![
        RailGroup::new(None, [RailEntry::new("New chat").icon("+")]),
        RailGroup::new(
            Some("Pinned"),
            [RailEntry::new("Weekly runs review").count("3").actions(menu())],
        )
        .title_style(RailTitleStyle::Sentence),
        RailGroup::new(
            Some("Projects"),
            [
                RailEntry::new("harbor")
                    .icon("D")
                    .open_icon("O")
                    .own_page()
                    .parent(harbor_open)
                    .actions(menu()),
                RailEntry::new("Plan for rebuild-index")
                    .child()
                    .active()
                    .actions(menu()),
                RailEntry::new("juniper").icon("D").open_icon("O").parent(false),
            ],
        )
        .title_style(RailTitleStyle::Sentence),
    ]
}

fn draw(rail: &Rail, w: u16, h: u16) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    rail.render(area, &mut buf);
    buf
}

fn row(buf: &Buffer, y: u16) -> String {
    (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
}

fn find(buf: &Buffer, words: &str) -> u16 {
    (0..buf.area.height)
        .find(|&y| row(buf, y).contains(words))
        .unwrap_or_else(|| panic!("{words} in {}", sokkel_tui::snapshot::text(buf)))
}

#[test]
fn a_sentence_title_is_written_as_given_in_muted_ink_from_the_icon_column() {
    let look = look();
    let rail = Rail::new(&look, "T", "Tidevann").groups(groups(true));
    let buf = draw(&rail, 29, 20);
    let y = find(&buf, "Pinned");
    assert!(!row(&buf, y).contains("PINNED"));
    // From the entries' icon column, where the + of New chat stands.
    let icon_x = row(&buf, find(&buf, "New chat")).find('+').unwrap() as u16;
    assert_eq!(row(&buf, y).find("Pinned").unwrap() as u16, icon_x);
    let cell = &buf[(icon_x, y)];
    let muted = look.terminal(look.paint("rail.base.rest.sentenceTitle", "ink").unwrap());
    assert_eq!(cell.fg, muted);
    assert_eq!(cell.modifier, TextRole::Label.style(&look).add_modifier);
    // The default stays upper case.
    let caps = Rail::new(&look, "T", "Tidevann").groups([RailGroup::new(Some("Pinned"), [RailEntry::new("a")])]);
    assert!(sokkel_tui::snapshot::text(&draw(&caps, 29, 10)).contains("PINNED"));
    // Collapsed, the rule in its place as for a caps title.
    let collapsed = Rail::new(&look, "T", "Tidevann")
        .groups(groups(true))
        .collapsed(true, true);
    let text = sokkel_tui::snapshot::text(&draw(&collapsed, 7, 20));
    assert!(!text.contains("Pinned") && text.contains('─'), "{text}");
}

#[test]
fn an_unfolded_parent_draws_its_open_icon_and_no_chevron() {
    let look = look();
    let g = look.glyphs();
    let open = draw(&Rail::new(&look, "T", "Tidevann").groups(groups(true)), 29, 20);
    let harbor = row(&open, find(&open, "harbor"));
    assert!(harbor.contains("O harbor"), "{harbor}");
    assert!(!harbor.contains(g.chevron_down), "no chevron: {harbor}");
    let juniper = row(&open, find(&open, "juniper"));
    assert!(
        juniper.contains("D juniper") && !juniper.contains(g.chevron),
        "{juniper}"
    );
    // Folded, its own icon.
    let shut = draw(&Rail::new(&look, "T", "Tidevann").groups(groups(false)), 29, 20);
    assert!(row(&shut, find(&shut, "harbor")).contains("D harbor"));
    // A parent without an open icon keeps its chevron.
    let plain = Rail::new(&look, "T", "Tidevann").groups([RailGroup::new(
        None,
        [
            RailEntry::new("hosts").icon("D").parent(false),
            RailEntry::new("a").child(),
        ],
    )]);
    assert!(row(&draw(&plain, 29, 8), 2).contains(g.chevron));
}

#[test]
fn a_parent_with_a_page_and_an_open_icon_has_a_fold_button_after_its_row() {
    let look = look();
    let rail = Rail::new(&look, "T", "Tidevann").groups(groups(true));
    let area = Rect::new(0, 0, 29, 20);
    let l = rail.layout(area, 0);
    // harbor alone: juniper has no page of its own.
    assert_eq!(l.folds.len(), 1);
    let ((g, e), fold) = l.folds[0];
    assert_eq!((g, e), (2, 0));
    let row_at = l.entries.iter().find(|(k, _)| *k == (2, 0)).unwrap().1;
    assert_eq!(
        (fold.x, fold.y, fold.width),
        (row_at.x + 1, row_at.y, 1),
        "its icon's column"
    );
    // Focus on it: focus-mark at the row's start, the label and what Enter does said in words
    // (foldingRail.fold while it is open, foldingRail.unfold while it is folded).
    let focused = rail.clone().fold_focused(Some((2, 0)));
    let buf = draw(&focused, 29, 20);
    assert_eq!(buf[(0, row_at.y)].symbol(), look.glyphs().focus_mark);
    assert_eq!(focused.tip().unwrap(), "harbor  Fold");
    let shut = Rail::new(&look, "T", "Tidevann")
        .groups(groups(false))
        .fold_focused(Some((2, 0)));
    assert_eq!(shut.tip().unwrap(), "harbor  Unfold");
    // Collapsed and in a strip there is none.
    assert!(rail.clone().collapsed(true, true).layout(area, 0).folds.is_empty());
    assert!(rail.clone().strip().layout(area, 0).folds.is_empty());
}

#[test]
fn the_more_button_stands_over_the_rows_end_while_the_row_has_focus() {
    let look = look();
    let rail = Rail::new(&look, "T", "Tidevann").groups(groups(true));
    let area = Rect::new(0, 0, 29, 20);
    let l = rail.layout(area, 0);
    // Every entry with items, shown or not: Weekly runs review, harbor and its conversation.
    let at: Vec<_> = l.more.iter().map(|(k, _)| *k).collect();
    assert_eq!(at, [(1, 0), (2, 0), (2, 1)]);
    let (_, more) = l.more[0];
    assert_eq!((more.x, more.width), (28 - 3, 3), "the row's last three columns");
    // At rest it is not drawn: the count shows.
    let rest = draw(&rail, 29, 20);
    let y = find(&rest, "Weekly");
    assert!(row(&rest, y).contains('3') && !row(&rest, y).contains(look.glyphs().more));
    // With focus on the row or on the button: the ellipsis, the count hidden under it.
    for focused in [
        rail.clone().focused(Some((1, 0))),
        rail.clone().more_focused(Some((1, 0))),
        rail.clone().menu_open(Some((1, 0))),
        rail.clone().hover(Some(Position::new(5, y))),
    ] {
        let buf = draw(&focused, 29, 20);
        let r = row(&buf, y);
        assert_eq!(buf[(more.x + 1, y)].symbol(), look.glyphs().more, "{r}");
        assert!(!r.contains('3'), "{r}");
    }
    // The focused button wears the ring's glyphs either side and says its name.
    let focused = rail.clone().more_focused(Some((1, 0)));
    let buf = draw(&focused, 29, 20);
    assert_eq!(buf[(more.x, y)].symbol(), look.glyphs().ring_start);
    assert_eq!(focused.tip().unwrap(), "Actions for Weekly runs review");
    // Beside a chevron, three columns before it.
    let chevron = Rail::new(&look, "T", "Tidevann").groups([RailGroup::new(
        None,
        [
            RailEntry::new("hosts").icon("D").parent(true).actions(menu()),
            RailEntry::new("a").child(),
        ],
    )]);
    let (_, m) = chevron.layout(area, 0).more[0];
    assert_eq!(m.right(), 28 - 2);
    // Only separators is no menu; collapsed, none.
    let none = Rail::new(&look, "T", "Tidevann").groups([RailGroup::new(
        None,
        [RailEntry::new("a").actions([PopupRow::Separator])],
    )]);
    assert!(none.layout(area, 0).more.is_empty());
    assert!(rail.clone().collapsed(true, true).layout(area, 0).more.is_empty());
    assert!(rail.entry_menu(1, 0).is_some() && rail.entry_menu(0, 0).is_none());
}

#[test]
fn the_actions_word_is_the_specs() {
    let words = RailWords::default();
    assert_eq!(words.by_id("rail.actions"), Some("Actions for {item}"));
    assert_eq!(words.actions_for("harbor"), "Actions for harbor");
}

#[test]
fn the_wash_marks_the_place_shown_with_no_bar() {
    let look = look();
    let bar = Rail::new(&look, "T", "Tidevann").groups(groups(true));
    let wash = bar.clone().active_style(RailActiveStyle::Wash);
    let b = draw(&bar, 29, 20);
    let w = draw(&wash, 29, 20);
    let y = find(&w, "Plan for");
    assert_eq!(b[(0, y)].symbol(), look.glyphs().focus_mark, "the bar");
    assert_eq!(w[(0, y)].symbol(), " ", "no bar glyph");
    let ground = look.terminal(look.paint("rail.base.active.washEntry", "ground").unwrap());
    assert_eq!(w[(0, y)].bg, ground);
    assert_eq!(w[(20, y)].bg, ground);
    // Keyboard focus still draws focus-mark in ring there.
    let focused = draw(&wash.clone().focused(Some((2, 1))), 29, 20);
    assert_eq!(focused[(0, y)].symbol(), look.glyphs().focus_mark);
    // The pointer over another row: its hover ground.
    let other = find(&w, "Weekly");
    let hovered = draw(&wash.hover(Some(Position::new(5, other))), 29, 20);
    let hover = look.terminal(look.paint("rail.base.hover.washEntry", "ground").unwrap());
    assert_eq!(hovered[(10, other)].bg, hover);
}

#[test]
fn a_parent_unfolded_over_the_place_shown_is_holding() {
    let look = look();
    let buf = draw(&Rail::new(&look, "T", "Tidevann").groups(groups(true)), 29, 20);
    let y = find(&buf, "harbor");
    let x = row(&buf, y).find("harbor").unwrap() as u16;
    let ink = look.terminal(look.paint("rail.base.holding.entry", "ink").unwrap());
    assert_eq!(buf[(x, y)].fg, ink);
    assert_eq!(buf[(x, y)].modifier, TextRole::Label.style(&look).add_modifier);
}

/// The sidebar in the runtime: harbor folds by its fold button, each entry's menu opens from its
/// more button, and the app hears what was chosen.
#[derive(Default)]
struct Sidebar {
    folds: RailFolds,
    heard: String,
}

impl sokkel_tui::app::ShellApp for Sidebar {
    fn chrome<'a>(&'a self, look: &'a Look) -> sokkel_tui::app::Chrome<'a> {
        let mut folds = self.folds.clone();
        let g = groups(false);
        folds.follow(&g);
        sokkel_tui::app::Chrome {
            rail: Rail::new(look, "T", "Tidevann")
                .groups(g)
                .folds(&folds)
                .active_style(RailActiveStyle::Wash),
            top: TopBar::new(look),
            foot: Some(StatusLine::new(look).facts([Fact::new("12s ago")])),
        }
    }

    fn fold(&mut self, group: usize, entry: usize) {
        let mut folds = self.folds.clone();
        folds.follow(&groups(false));
        let open = folds.toggle("harbor");
        self.folds = folds;
        self.heard = format!("fold {group} {entry} {open}");
    }

    fn rail_action(&mut self, group: usize, entry: usize, row: usize, _sub: Option<usize>) {
        self.heard = format!("action {group} {entry} {row}");
    }

    fn page(&mut self, f: &mut ratatui::Frame, area: Rect, _cx: &mut sokkel_tui::app::Cx) {
        f.buffer_mut().set_string(
            area.x,
            area.y,
            format!("heard {}", self.heard),
            ratatui::style::Style::new(),
        );
    }
}

fn shot(names: &[&str]) -> String {
    let keys: Vec<KeyPress> = names.iter().filter_map(|k| KeyPress::named(k)).collect();
    sokkel_tui::snapshot::text(&sokkel_tui::app::shot(
        Sidebar::default(),
        look(),
        (120, 30),
        |_| {},
        &keys,
    ))
}

fn status(text: &str) -> &str {
    text.lines().last().unwrap()
}

/// The Tabs that bring the status line to say `words`.
fn tabs_to(words: &str) -> Vec<&'static str> {
    (1..16)
        .map(|n| vec!["tab"; n])
        .find(|k| status(&shot(k)).contains(words))
        .unwrap_or_else(|| panic!("{words} reached by Tab"))
}

#[test]
fn tab_reaches_the_more_button_after_its_entry_and_enter_opens_its_menu() {
    // Weekly runs review's more button, then harbor's fold button, then harbor's more button.
    let more = tabs_to("Actions for Weekly runs review");
    let mut fold = more.clone();
    fold.extend(["tab", "tab"]);
    assert!(status(&shot(&fold)).contains("harbor"), "{}", shot(&fold));
    let mut harbor_more = fold.clone();
    harbor_more.push("tab");
    assert!(status(&shot(&harbor_more)).contains("Actions for harbor"));
    // Enter, Space or Down opens the menu, focus on its first item; Enter chooses it.
    for opens in ["enter", "space", "down"] {
        let mut k = more.clone();
        k.push(opens);
        let text = shot(&k);
        assert!(text.contains("Rename") && text.contains("Delete"), "{opens}: {text}");
        k.push("enter");
        assert!(shot(&k).contains("heard action 1 0 0"), "{opens}");
    }
    // Escape closes it, focus back on the button.
    let mut k = more.clone();
    k.extend(["enter", "esc"]);
    let text = shot(&k);
    assert!(!text.contains("Rename"), "{text}");
    assert!(status(&text).contains("Actions for Weekly runs review"), "{text}");
}

#[test]
fn enter_on_the_fold_button_folds_its_parent() {
    let mut fold = tabs_to("Actions for Weekly runs review");
    fold.extend(["tab", "tab"]);
    // harbor holds the place shown: it starts unfolded, and the button folds it.
    let before = shot(&fold);
    assert!(before.contains("Plan for rebuild-index"), "{before}");
    assert!(status(&before).contains("harbor  Fold"), "{before}");
    fold.push("enter");
    let after = shot(&fold);
    assert!(after.contains("heard fold 2 0 false"), "{after}");
    assert!(!after.contains("Plan for rebuild-index"), "{after}");
    assert!(status(&after).contains("harbor  Unfold"), "{after}");
}

#[test]
fn the_arrows_fold_a_parent_from_its_row_and_from_its_entries() {
    let more = tabs_to("Actions for Weekly runs review");
    // On harbor's row: Left folds it, Right unfolds it again.
    let mut row = more.clone();
    row.extend(["tab", "left"]);
    let text = shot(&row);
    assert!(
        text.contains("heard fold 2 0 false") && !text.contains("Plan for rebuild-index"),
        "{text}"
    );
    row.push("right");
    let text = shot(&row);
    assert!(
        text.contains("heard fold 2 0 true") && text.contains("Plan for rebuild-index"),
        "{text}"
    );
    // On its conversation (past its fold and more buttons): Left folds harbor and moves focus to
    // its row, where Right unfolds it (on the conversation Right would fold nothing).
    let mut child = more.clone();
    child.extend(["tab", "tab", "tab", "tab"]);
    child.push("left");
    assert!(shot(&child).contains("heard fold 2 0 false"));
    child.push("right");
    assert!(shot(&child).contains("heard fold 2 0 true"));
}

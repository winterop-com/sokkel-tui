//! The simple parts: badge, chip, stat, group label, unfoldable, choice list, description list,
//! issue count, API link and problem. Their cells, colors, keys and words.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use sokkel_tui::{
    ApiLink, ApiLinkEvent, ApiPart, Badge, BadgeVariant, Button, Charset, Chip, ChipEvent, ChipFace, ChipHue, ChipPart,
    ChipTone, ChoiceList, ChoiceOption, Depth, DescriptionItem, DescriptionList, Direction, GroupLabel, IssueCount,
    IssueCountEvent, IssueCountState, IssueEntry, Key, KeyPress, Kind, ListLayout, Look, Pointer, PointerKind, Problem,
    ProblemTone, Scheme, Stat, StatVariant, TermWidth, Unfoldable, snapshot,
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

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

#[test]
fn a_badge_is_its_words_padded_on_its_flat_ground() {
    let look = look();
    let b = Badge::new(&look, "v2.4.1");
    assert_eq!(b.width(), 8);
    let buf = draw(12, 1, |f| f.render_widget(&b, Rect::new(1, 0, 8, 1)));
    assert_eq!(row(&buf, 0), "  v2.4.1    ");
    let ground = look.fill("badge.default.rest.container", "ground");
    assert_eq!(buf[(1, 0)].bg, ground);
    assert_eq!(buf[(2, 0)].fg, look.fill("badge.default.rest.container", "ink"));
    assert!(buf[(2, 0)].modifier.contains(Modifier::BOLD), "the badge role is bold");
    // An outline or a kind draws its edge in the pad cells.
    let buf = draw(10, 1, |f| {
        f.render_widget(Badge::new(&look, "harbor").kind(Kind::Teal), f.area())
    });
    assert_eq!(buf[(0, 0)].symbol(), look.glyphs().edge_start);
    assert_eq!(buf[(7, 0)].symbol(), look.glyphs().edge_end);
    assert_eq!(buf[(0, 0)].fg, look.fill("badge.kind-teal.rest.container", "edge"));
}

#[test]
fn a_kind_is_picked_steadily_from_a_name() {
    assert_eq!(Kind::of("harbor"), Kind::of("harbor"));
    let kinds: std::collections::HashSet<_> = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"]
        .iter()
        .map(|n| Kind::of(n))
        .collect();
    assert!(kinds.len() > 2);
}

#[test]
fn a_link_badge_takes_focus_and_enter() {
    let look = look();
    let b = Badge::new(&look, "run 1184")
        .variant(BadgeVariant::Link)
        .link(true)
        .focused(true);
    assert!(b.focusable());
    assert!(b.presses(key(Key::Enter)));
    assert!(!Badge::new(&look, "x").presses(key(Key::Enter)));
    let buf = draw(14, 1, |f| f.render_widget(&b, Rect::new(1, 0, b.width(), 1)));
    assert_eq!(buf[(0, 0)].symbol(), look.glyphs().ring_start);
    assert_eq!(buf[(1 + b.width(), 0)].symbol(), look.glyphs().ring_end);
}

#[test]
fn a_chip_draws_its_tone_and_its_remove_button() {
    let look = look();
    let c = Chip::new(&look, "harbor").tone(ChipTone::Good).removable(true);
    assert_eq!(c.width(), 10);
    let buf = draw(12, 1, |f| f.render_widget(&c, f.area()));
    assert_eq!(row(&buf, 0), " harbor ×   ");
    assert_eq!(buf[(1, 0)].bg, look.fill("chip.good.rest.container", "ground"));
    assert_eq!(buf[(1, 0)].fg, look.fill("chip.good.rest.container", "ink"));
    let remove = look.terminal(look.solid_on("chip.good.rest.remove", "ink", "background").unwrap());
    assert_eq!(buf[(8, 0)].fg, remove);
    assert_eq!(
        c.part_at(Rect::new(0, 0, 12, 1), Position::new(8, 0)),
        Some(ChipPart::Remove)
    );
    assert_eq!(c.pointer(Rect::new(0, 0, 12, 1), press(8, 0)), Some(ChipEvent::Remove));
    assert_eq!(c.handle(ChipPart::Remove, key(Key::Enter)), Some(ChipEvent::Remove));
    assert_eq!(
        c.clone().focused(Some(ChipPart::Remove)).tip().as_deref(),
        Some("Remove harbor")
    );
}

#[test]
fn a_chips_face_presses_by_what_it_is() {
    let look = look();
    let button = Chip::new(&look, "juniper").face(ChipFace::Button);
    assert_eq!(button.stops(), vec![ChipPart::Face]);
    assert_eq!(
        button.handle(ChipPart::Face, key(Key::Char(' '))),
        Some(ChipEvent::Select)
    );
    let menu = Chip::new(&look, "ada").face(ChipFace::Menu);
    assert_eq!(menu.handle(ChipPart::Face, key(Key::Down)), Some(ChipEvent::OpenMenu));
    let link = Chip::new(&look, "docs")
        .face(ChipFace::Link { external: true })
        .focused(Some(ChipPart::Face));
    assert_eq!(link.handle(ChipPart::Face, key(Key::Enter)), Some(ChipEvent::Follow));
    assert_eq!(link.tip().as_deref(), Some("docs, opens in a new tab"));
    let buf = draw(10, 1, |f| f.render_widget(&link, Rect::new(1, 0, link.width(), 1)));
    assert!(row(&buf, 0).contains(look.glyphs().external));
    assert_eq!(buf[(0, 0)].symbol(), look.glyphs().ring_start);
    // A plain chip takes no stop.
    assert!(Chip::new(&look, "x").stops().is_empty());
}

#[test]
fn a_selected_or_hued_chip_is_edged() {
    let look = look();
    let c = Chip::new(&look, "juniper").face(ChipFace::Button).selected(true);
    assert_eq!(c.key(), "chip.neutral.selected.container");
    let buf = draw(10, 1, |f| f.render_widget(&c, f.area()));
    assert_eq!(buf[(0, 0)].symbol(), look.glyphs().edge_start);
    let h = Chip::new(&look, "larkspur").hue(ChipHue::Chart(2));
    assert_eq!(h.key(), "chip.hue-2.rest.container");
    let buf = draw(12, 1, |f| f.render_widget(h.clone().on("card"), f.area()));
    let flat = look.paint_on("chip.hue-2.rest.container", "ground", "card").unwrap();
    assert_eq!(buf[(1, 0)].bg, look.terminal(flat));
}

#[test]
fn without_color_a_chip_is_bracketed() {
    let look = look().with_depth(Depth::None).with_charset(Charset::Ascii);
    let buf = draw(10, 1, |f| f.render_widget(Chip::new(&look, "harbor"), f.area()));
    assert_eq!(row(&buf, 0), "[harbor]  ");
}

#[test]
fn a_plain_stat_is_its_label_value_and_change() {
    let look = look();
    let s = Stat::new(&look, "Failure rate", "2.1")
        .unit("%")
        .change("+0.4%")
        .good(false)
        .note("vs last week");
    assert_eq!(s.height(30), 3);
    let buf = draw(30, 3, |f| f.render_widget(&s, f.area()));
    assert_eq!(row(&buf, 0).trim_end(), "Failure rate");
    assert_eq!(
        row(&buf, 1).trim_end(),
        format!("2.1 % {} +0.4%", look.glyphs().arrow_up)
    );
    assert_eq!(row(&buf, 2).trim_end(), "vs last week");
    assert_eq!(buf[(0, 0)].fg, look.fill("stat.base.rest.label", "ink"));
    assert_eq!(buf[(8, 1)].fg, look.fill("stat.base.bad.change", "ink"));
    let good = Stat::new(&look, "Median", "41").change("-3s").good(true);
    let buf = draw(20, 2, |f| f.render_widget(&good, f.area()));
    assert!(row(&buf, 1).contains(look.glyphs().arrow_down));
    assert_eq!(buf[(3, 1)].fg, look.fill("stat.base.good.change", "ink"));
}

#[test]
fn a_stats_arrow_follows_its_direction_else_a_leading_minus() {
    let look = look();
    let g = look.glyphs();
    let arrow = |s: Stat| {
        let buf = draw(30, 2, |f| f.render_widget(&s, f.area()));
        row(&buf, 1)
    };
    let s = |change: &str| Stat::new(&look, "Disk free", "61").change(change);
    assert!(arrow(s("\u{2212}4%")).contains(g.arrow_down), "a locale's minus sign");
    assert!(arrow(s("-4%")).contains(g.arrow_down));
    assert!(arrow(s("+4%")).contains(g.arrow_up));
    assert_eq!(
        arrow(s("0").direction(Direction::Flat)).trim_end(),
        format!("61 {} 0", g.arrow_right),
        "flat: the arrow across"
    );
    assert!(arrow(s("(3)").direction(Direction::Down)).contains(g.arrow_down));
    assert!(
        arrow(s("-4%").direction(Direction::Up)).contains(g.arrow_up),
        "the app's way wins"
    );
    assert_eq!(Direction::of("\u{2212}1"), Direction::Down);
    assert_eq!(Direction::of("4"), Direction::Up);
}

#[test]
fn a_stat_tile_is_a_box_on_card_and_a_control_when_pressable() {
    let look = look();
    let s = Stat::new(&look, "Succeeded", "1,281")
        .variant(StatVariant::Tile)
        .pressable(true)
        .focused(true);
    // The edge, a blank row each side at regular, the label and the value.
    assert_eq!(s.height(24), 6);
    let buf = draw(24, 6, |f| f.render_widget(&s, f.area()));
    assert_eq!(buf[(0, 0)].fg, look.token("ring"));
    assert_eq!(
        row(&buf, 1).chars().filter(|c| *c != ' ').count(),
        2,
        "a blank row under the edge"
    );
    assert_eq!(row(&buf, 2).chars().skip(3).take(9).collect::<String>(), "Succeeded");
    assert!(
        buf[(3, 2)].modifier.contains(Modifier::BOLD),
        "a tile's label is the label role"
    );
    assert!(s.handle(key(Key::Enter)));
    assert!(s.pointer(Rect::new(0, 0, 24, 6), press(3, 3)));
    assert_eq!(s.tip().as_deref(), Some("Succeeded, 1,281"));
    let emph = Stat::new(&look, "Failed", "3")
        .variant(StatVariant::Tile)
        .dot("status-failed")
        .emphasis(true);
    let buf = draw(24, 6, |f| f.render_widget(&emph, f.area()));
    assert_eq!(buf[(0, 0)].fg, look.token("status-failed"));
    assert!(!Stat::new(&look, "a", "1").handle(key(Key::Enter)));
}

#[test]
fn a_group_label_is_in_capitals_in_faint() {
    let look = look();
    let buf = draw(14, 1, |f| {
        f.render_widget(GroupLabel::new(&look, "Recent runs"), f.area())
    });
    assert_eq!(row(&buf, 0), "RECENT RUNS   ");
    assert_eq!(buf[(0, 0)].fg, look.fill("group-label.base.rest.label", "ink"));
    assert!(!buf[(0, 0)].modifier.contains(Modifier::BOLD));
}

#[test]
fn an_unfoldable_opens_from_its_row() {
    let look = look();
    let u = Unfoldable::new(&look, "Schedule")
        .summary("Every night at 02:00")
        .aside("2 rules")
        .content_rows(3);
    assert_eq!(u.height(40), 2);
    let buf = draw(40, 2, |f| f.render_widget(&u, f.area()));
    assert_eq!(
        row(&buf, 0),
        format!(" {} Schedule                     2 rules ", look.glyphs().chevron)
    );
    assert_eq!(row(&buf, 1).trim_end(), "   Every night at 02:00");
    assert_eq!(buf[(3, 1)].fg, look.fill("unfoldable.base.rest.summary", "ink"));
    assert_eq!(u.handle(key(Key::Enter)), Some(true));
    assert_eq!(u.pointer(Rect::new(0, 0, 40, 2), press(10, 0)), Some(true));
    let open = u.clone().open(true);
    assert_eq!(open.height(40), 4);
    assert_eq!(open.content_area(Rect::new(0, 0, 40, 4)), Some(Rect::new(3, 1, 37, 3)));
    assert_eq!(open.handle(key(Key::Char(' '))), Some(false));
    // Forced: held open, static, its chevron in faint.
    let forced = Unfoldable::new(&look, "Labels").forced(true).content_rows(1);
    assert!(forced.is_open() && !forced.focusable());
    assert_eq!(forced.handle(key(Key::Enter)), None);
    let buf = draw(20, 2, |f| f.render_widget(&forced, f.area()));
    assert_eq!(buf[(1, 0)].fg, look.fill("unfoldable.base.forced.chevron", "ink"));
    // Static: no chevron, the heading where the others' stands.
    let fixed = Unfoldable::new(&look, "Labels").fixed();
    let buf = draw(20, 1, |f| f.render_widget(&fixed, f.area()));
    assert_eq!(row(&buf, 0).trim_end(), "   Labels");
}

#[test]
fn an_unfoldables_focus_is_the_ring_in_its_pad_columns() {
    let look = look();
    let u = Unfoldable::new(&look, "Retries").focused(true);
    let buf = draw(20, 1, |f| f.render_widget(&u, f.area()));
    assert_eq!(buf[(0, 0)].symbol(), look.glyphs().ring_start);
    assert_eq!(buf[(19, 0)].symbol(), look.glyphs().ring_end);
    assert_eq!(u.tip().as_deref(), Some("Retries"));
}

fn options() -> Vec<ChoiceOption> {
    vec![
        ChoiceOption::new("now", "Run now").description("Starts at once."),
        ChoiceOption::new("next", "At the next slot"),
        ChoiceOption::new("never", "Do not run"),
    ]
}

#[test]
fn a_choice_list_moves_and_chooses_with_the_arrows() {
    let look = look();
    let l = ChoiceList::new(&look, options()).value(Some("next")).focused(true);
    assert_eq!(l.height(), 4);
    assert_eq!(l.chosen(), Some(1));
    assert_eq!(l.handle(key(Key::Down)), Some(2));
    assert_eq!(l.handle(key(Key::Up)), Some(0));
    let last = ChoiceList::new(&look, options()).value(Some("never"));
    assert_eq!(last.handle(key(Key::Right)), Some(0), "wrapping");
    let none = ChoiceList::new(&look, options()).value(None::<String>);
    assert_eq!(none.handle(key(Key::Char(' '))), Some(0));
    assert_eq!(none.pointer(Rect::new(0, 0, 30, 4), press(5, 3)), Some(2));
    assert_eq!(
        none.pointer(Rect::new(0, 0, 30, 4), press(5, 1)),
        Some(0),
        "a description row"
    );
}

#[test]
fn a_choice_lists_chosen_row_is_filled_and_its_radio_is_the_dot() {
    let look = look();
    let l = ChoiceList::new(&look, options()).value(Some("next")).focused(true);
    let buf = draw(30, 4, |f| f.render_widget(&l, f.area()));
    let g = look.glyphs();
    assert_eq!(buf[(1, 2)].symbol(), g.status_dot);
    assert_eq!(buf[(1, 2)].fg, look.fill("choice-list.base.chosen.radio", "ground"));
    assert_eq!(buf[(1, 0)].symbol(), g.dot);
    assert_eq!(buf[(10, 2)].bg, look.fill("choice-list.base.chosen.row", "ground"));
    assert_eq!(buf[(0, 2)].symbol(), g.ring_start);
    assert_eq!(buf[(2, 2)].symbol(), g.ring_end);
    assert_eq!(row(&buf, 1).trim_end(), "   Starts at once.");
    assert_eq!(l.tip().as_deref(), Some("At the next slot"));
}

#[test]
fn a_description_list_stands_side_by_side_with_a_quiet_dash() {
    let look = look();
    let l = DescriptionList::new(
        &look,
        [
            DescriptionItem::new("State", "failed"),
            DescriptionItem::missing("Retried"),
            DescriptionItem::new("Base address", "https://api.example.org").wide(),
        ],
    );
    assert_eq!(l.term_columns(60), 11);
    assert_eq!(l.height(60), 4);
    let buf = draw(60, 4, |f| f.render_widget(&l, f.area()));
    assert_eq!(row(&buf, 0).trim_end(), "State       failed");
    assert_eq!(
        row(&buf, 1).trim_end(),
        format!("Retried     {}", look.glyphs().missing)
    );
    assert_eq!(row(&buf, 2).trim_end(), "Base address");
    assert_eq!(row(&buf, 3).trim_end(), "https://api.example.org");
    assert_eq!(buf[(0, 0)].fg, look.fill("description-list.base.rest.term", "ink"));
    assert_eq!(buf[(12, 1)].fg, look.fill("description-list.base.missing.value", "ink"));
}

#[test]
fn a_description_list_stacks_wraps_in_a_row_and_measures_auto() {
    let look = look();
    let items = || {
        [
            DescriptionItem::new("State", "failed"),
            DescriptionItem::new("Host", "harbor"),
        ]
    };
    let stacked = DescriptionList::new(&look, items()).layout(ListLayout::Stacked);
    assert_eq!(stacked.height(40), 4);
    let two = DescriptionList::new(&look, items())
        .layout(ListLayout::Stacked)
        .columns(2);
    assert_eq!(two.height(100), 2, "two to a row from md");
    assert_eq!(two.height(60), 4);
    let row_list = DescriptionList::new(&look, items()).layout(ListLayout::Row);
    assert_eq!(row_list.height(40), 1);
    assert_eq!(row_list.height(14), 2);
    let buf = draw(40, 1, |f| f.render_widget(&row_list, f.area()));
    assert_eq!(row(&buf, 0).trim_end(), "State failed  Host harbor");
    let auto = DescriptionList::new(&look, items()).term_width(TermWidth::Auto);
    assert_eq!(auto.term_columns(40), 5);
}

#[test]
fn an_issue_count_says_its_counts_and_draws_nothing_at_zero() {
    let look = look();
    let c = IssueCount::new(&look, 2, 1);
    assert_eq!(c.name(), "2 errors, 1 warning");
    assert_eq!(IssueCount::new(&look, 1200, 0).name(), "1,200 errors");
    assert_eq!(IssueCount::new(&look, 0, 3).name(), "3 warnings");
    let none = IssueCount::new(&look, 0, 0);
    assert!(!none.shows());
    assert_eq!(none.width(), 0);
    let g = look.glyphs();
    let buf = draw(14, 1, |f| {
        f.render_stateful_widget(&c, f.area(), &mut IssueCountState::default())
    });
    assert_eq!(
        row(&buf, 0).trim_end(),
        format!(
            "{}{} 2 {} {} 1{}",
            g.edge_start,
            g.issue_critical,
            look.box_glyphs("radius-control").down,
            g.issue_warning,
            g.edge_end
        )
    );
    assert_eq!(buf[(1, 0)].fg, look.fill("issue-count.base.rest.figure", "ink"));
    assert_eq!(buf[(1, 0)].bg, look.fill("issue-count.base.rest.face", "ground"));
    // Warnings only: the warning tone.
    let buf = draw(8, 1, |f| {
        f.render_stateful_widget(&IssueCount::new(&look, 0, 2), f.area(), &mut IssueCountState::default())
    });
    assert_eq!(buf[(1, 0)].bg, look.fill("issue-count.base.warning.face", "ground"));
}

#[test]
fn an_issue_counts_list_opens_and_goes_to_a_field() {
    let look = look();
    let c = IssueCount::new(&look, 1, 1).list([
        IssueEntry::critical("Schedule", "Not a schedule."),
        IssueEntry::warning("Timeout", "Longer than the host allows."),
    ]);
    let mut st = IssueCountState {
        focused: true,
        ..Default::default()
    };
    assert_eq!(c.tip(&st).as_deref(), Some("1 error, 1 warning"));
    assert_eq!(c.handle(&mut st, key(Key::Enter)), Some(IssueCountEvent::Opened));
    assert!(st.open);
    assert_eq!(c.handle(&mut st, key(Key::Down)), Some(IssueCountEvent::Moved));
    assert_eq!(c.tip(&st).as_deref(), Some("Timeout: Longer than the host allows."));
    assert_eq!(c.handle(&mut st, key(Key::Enter)), Some(IssueCountEvent::Go(1)));
    assert!(!st.open);
    c.handle(&mut st, key(Key::Char(' ')));
    assert_eq!(c.handle(&mut st, key(Key::Escape)), Some(IssueCountEvent::Shut));
    // The list stands above the face, its entries two rows each.
    let face = Rect::new(2, 10, c.width(), 1);
    let window = Rect::new(0, 0, 60, 12);
    let area = c.list_area(face, window);
    assert_eq!((area.y, area.height, area.width), (4, 6, 42));
    let mut st = IssueCountState::default();
    assert_eq!(
        c.pointer(&mut st, face, window, press(3, 10)),
        Some(IssueCountEvent::Opened)
    );
    assert_eq!(
        c.pointer(&mut st, face, window, press(5, 7)),
        Some(IssueCountEvent::Go(1))
    );
}

#[test]
fn an_api_link_inks_its_method_and_copies_the_request() {
    let look = look();
    let l = ApiLink::new(&look, "/api/jobs/nightly-export");
    assert_eq!(l.method_state(), "rest");
    assert_eq!(ApiLink::new(&look, "/x").method("post").method_state(), "write");
    assert_eq!(ApiLink::new(&look, "/x").method("DELETE").method_state(), "delete");
    let g = look.glyphs();
    let buf = draw(40, 1, |f| f.render_widget(&l, f.area()));
    assert_eq!(
        row(&buf, 0).trim_end(),
        format!("{}GET /api/jobs/nightly-export {}{}", g.edge_start, g.copy, g.edge_end)
    );
    assert_eq!(buf[(1, 0)].fg, look.fill("api-link.base.rest.method", "ink"));
    assert_eq!(buf[(1, 0)].bg, look.fill("api-link.chip.rest.container", "ground"));
    assert_eq!(l.stops(), vec![ApiPart::Copy]);
    assert_eq!(
        l.handle(ApiPart::Copy, key(Key::Enter)),
        Some(ApiLinkEvent::Copy("GET /api/jobs/nightly-export".into()))
    );
    let copy_x = l.width() - 2;
    assert_eq!(
        l.pointer(Rect::new(0, 0, 40, 1), press(copy_x, 0)),
        Some(ApiLinkEvent::Copy("GET /api/jobs/nightly-export".into()))
    );
    let copied = l.clone().copied(true).focused(Some(ApiPart::Copy));
    assert_eq!(copied.tip().as_deref(), Some("Copied"));
    let custom = ApiLink::new(&look, "/api/hosts").copy_value("curl https://api.example.org/api/hosts");
    assert_eq!(
        custom.handle(ApiPart::Copy, key(Key::Char(' '))),
        Some(ApiLinkEvent::Copy("curl https://api.example.org/api/hosts".into()))
    );
}

#[test]
fn an_api_links_href_and_open_are_links() {
    let look = look();
    let l = ApiLink::new(&look, "/api/runs/1184").href("https://api.example.org/docs");
    assert_eq!(l.stops(), vec![ApiPart::Path, ApiPart::Copy]);
    assert_eq!(
        l.handle(ApiPart::Path, key(Key::Enter)),
        Some(ApiLinkEvent::Open("https://api.example.org/docs".into()))
    );
    assert_eq!(l.handle(ApiPart::Path, key(Key::Char(' '))), None);
    let open = ApiLink::new(&look, "/api/projects/harbor").open(true);
    assert_eq!(open.stops(), vec![ApiPart::Chip]);
    assert_eq!(
        open.handle(ApiPart::Chip, key(Key::Enter)),
        Some(ApiLinkEvent::Open("/api/projects/harbor".into()))
    );
    let buf = draw(40, 1, |f| f.render_widget(&open, f.area()));
    assert!(!row(&buf, 0).contains(look.glyphs().copy));
    assert!(row(&buf, 0).contains(look.glyphs().external));
    // Cut to its room, its whole text in the tip.
    let long =
        ApiLink::new(&look, "/api/projects/larkspur/jobs/rebuild-index/runs/latest").focused(Some(ApiPart::Copy));
    let buf = draw(24, 1, |f| f.render_widget(&long, f.area()));
    assert!(row(&buf, 0).contains(look.glyphs().ellipsis));
    assert_eq!(
        long.focused(None).hovered(Some(ApiPart::Copy)).tip().as_deref(),
        Some("Copy the request")
    );
}

#[test]
fn a_problem_is_ruled_on_its_tones_ground() {
    let look = look();
    let p = Problem::new(&look, "The export could not reach the host.")
        .detail("Check `harbor.example.org` answers.")
        .technical("connect ECONNREFUSED 10.0.4.12:443")
        .actions([Button::new(&look, "Retry")]);
    // The title, the detail, the technical row, a blank row, the actions.
    assert_eq!(p.height(60), 5);
    let g = look.glyphs();
    let buf = draw(60, 5, |f| f.render_widget(&p, f.area()));
    assert_eq!(buf[(0, 0)].symbol(), g.rule_start);
    assert_eq!(buf[(0, 0)].fg, look.fill("problem.base.rest.box", "rule"));
    assert_eq!(buf[(5, 0)].bg, look.fill("problem.base.rest.box", "ground"));
    assert_eq!(buf[(2, 0)].symbol(), g.issue_critical);
    assert!(row(&buf, 0).contains("The export could not reach the host."));
    assert!(buf[(4, 0)].modifier.contains(Modifier::BOLD));
    assert_eq!(
        row(&buf, 1).trim_end(),
        format!("{}   Check harbor.example.org answers.", g.rule_start)
    );
    assert_eq!(buf[(10, 1)].bg, look.fill("problem.base.rest.code", "ground"));
    assert_eq!(
        row(&buf, 2).trim_end(),
        format!("{}   {} Technical details", g.rule_start, g.chevron)
    );
    assert_eq!(p.action_areas(Rect::new(0, 0, 60, 5)), vec![Rect::new(4, 4, 7, 1)]);
    assert_eq!(p.handle(key(Key::Enter)), Some(true));
    assert_eq!(p.pointer(Rect::new(0, 0, 60, 5), press(6, 2)), Some(true));
}

#[test]
fn a_problems_technical_details_open_under_their_row() {
    let look = look();
    let p = Problem::new(&look, "Two rows were skipped.")
        .tone(ProblemTone::Warning)
        .technical("row 18: missing\nrow 41: missing")
        .technical_open(true)
        .technical_focused(true);
    assert_eq!(p.height(40), 4);
    let g = look.glyphs();
    let buf = draw(40, 4, |f| f.render_widget(&p, f.area()));
    assert_eq!(buf[(0, 0)].fg, look.fill("problem.base.warning.box", "rule"));
    assert_eq!(buf[(2, 0)].symbol(), g.issue_warning);
    assert_eq!(buf[(3, 1)].symbol(), g.ring_start);
    assert_eq!(row(&buf, 2).trim_end(), format!("{}     row 18: missing", g.rule_start));
    assert_eq!(buf[(6, 2)].bg, look.fill("problem.base.rest.technicalText", "ground"));
    assert_eq!(p.tip().as_deref(), Some("Technical details"));
    assert_eq!(p.handle(key(Key::Char(' '))), Some(false));
}

#[test]
fn a_problems_technical_row_under_the_pointer_takes_foreground() {
    // Proposal c105: the web's wash has no flat form over the box's tint, so the row's ink says it.
    let look = look();
    let p = Problem::new(&look, "The export could not reach the host.").technical("connect ECONNREFUSED");
    let area = Rect::new(0, 0, 60, 2);
    let over = Pointer::new(PointerKind::Move, ratatui::layout::Position::new(8, 1));
    let off = Pointer::new(PointerKind::Move, ratatui::layout::Position::new(40, 1));
    assert_eq!(p.hovers(area, over), Some(true));
    assert_eq!(p.hovers(area, off), Some(false));
    assert_eq!(p.hovers(area, press(8, 1)), None, "a press is not a hover");
    let rest = draw(60, 2, |f| f.render_widget(&p, f.area()));
    let hovered = p.clone().technical_hovered(true);
    let buf = draw(60, 2, |f| f.render_widget(&hovered, f.area()));
    assert_eq!(rest[(6, 1)].fg, look.fill("problem.base.rest.technical", "ink"));
    assert_eq!(buf[(6, 1)].fg, look.token("foreground"));
    assert_eq!(buf[(4, 1)].fg, look.token("foreground"), "the chevron too");
    assert_eq!(buf[(6, 1)].bg, rest[(6, 1)].bg, "the box's ground kept");
}

#[test]
fn a_status_chip_wears_its_status_paint_from_the_contract() {
    // Every color in index.json's statuses has a chip paint: a tone's, or a run color's own.
    for scheme in [Scheme::Light, Scheme::Dark] {
        let look = Look::new("tidevann", scheme).unwrap();
        for (color, variant) in [
            ("pending", "status-pending"),
            ("running", "status-running"),
            ("completed_with_errors", "status-completed-with-errors"),
            ("good", "good"),
            ("neutral", "neutral"),
        ] {
            let chip = Chip::new(&look, "harbor").status(color).on("card");
            let key = format!("chip.{variant}.rest.container");
            assert_eq!(chip.key(), key, "{color}");
            let (ground, _, ink) = chip.colors();
            assert_eq!(ground, look.paint_on(&key, "ground", "card"), "{color}");
            assert_eq!(ink, look.paint(&key, "ink").unwrap(), "{color}");
        }
        // Pending's own wash differs from the neutral chip's in the dark scheme.
        let pending = Chip::new(&look, "pending").status("pending").on("card").colors();
        let neutral = Chip::new(&look, "pending").tone(ChipTone::Neutral).on("card").colors();
        if scheme == Scheme::Dark {
            assert_ne!(pending.0, neutral.0);
        }
    }
    let look = look();
    // A color no map knows wears neutral's; a status chip has no selected paint and no remove button.
    assert_eq!(
        Chip::new(&look, "x").status("draft").key(),
        "chip.neutral.rest.container"
    );
    let chip = Chip::new(&look, "pending")
        .status("pending")
        .selected(true)
        .removable(true);
    assert_eq!(chip.key(), "chip.status-pending.rest.container");
    assert!(chip.stops().is_empty());
    assert_eq!(chip.width(), Chip::new(&look, "pending").status("pending").width());
}

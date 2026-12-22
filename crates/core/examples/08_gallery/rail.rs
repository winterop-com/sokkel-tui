//! The rail sheet: the rail as an app's own list, a chat app's sidebar in the Tidevann workspace.
//! Its places at the top, then Pinned, Projects (folders that open, each with a page of its own)
//! and Recent, titled as written; the conversation shown on its wash alone. Then the same list in
//! its states: keyboard focus on a more button and on a fold button, the pointer over a row, an
//! entry's menu open under its row, and the rail collapsed; last, the default looks beside it
//! (caps titles, the bar, chevrons) for comparison, and an editor's ribbon whose press carries the
//! selection. Under them the sub navigation column beside a page: a tree of folders under its
//! title; a search with an action; its edge focused; a drag past its fold; folded, its closed edge
//! focused.

use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::Style,
};
use sokkel_tui::{
    Button, ButtonVariant, Charset, FieldState, Look, Pointer, PointerKind, Rail, RailActiveStyle, RailEntry, RailFoot,
    RailGroup, RailTitleStyle, SubNav, SubNavState, TextField, TextRole, Tree, TreeNode, TreeViewState,
    menu::MenuState,
    popup::{Item, PopupRow},
    text,
};

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, w: u16, words: &str) -> u16 {
    let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
    let mut rows = 0;
    for line in text::wrap(words, w as usize) {
        if y + rows < f.area().bottom() {
            f.buffer_mut().set_string(x, y + rows, &line, style);
        }
        rows += 1;
    }
    rows
}

/// An app's glyph in the look's character set: its Unicode form, or its ASCII one.
fn icon(look: &Look, unicode: &'static str, ascii: &'static str) -> &'static str {
    if look.charset() == Charset::Ascii {
        ascii
    } else {
        unicode
    }
}

/// The menu each conversation and project carries.
fn menu(look: &Look) -> Vec<PopupRow> {
    let g = look.glyphs();
    vec![
        PopupRow::Item(Item::new("Rename").icon(g.title)),
        PopupRow::Item(Item::new("Pin")),
        PopupRow::Item(Item::new("Move to project")),
        PopupRow::Separator,
        PopupRow::Item(Item::new("Delete").destructive()),
    ]
}

/// The chat app's sidebar: its places, Pinned, Projects and Recent.
fn groups(look: &Look, harbor_open: bool) -> Vec<RailGroup> {
    let folder = icon(look, "▭", "D");
    let open = icon(look, "▱", "O");
    let chat = icon(look, "▫", "-");
    let actions = menu(look);
    let talk = |label: &str| RailEntry::new(label).actions(actions.clone());
    let sentence = |title: &str, entries: Vec<RailEntry>| {
        RailGroup::new(Some(title), entries).title_style(RailTitleStyle::Sentence)
    };
    let project = |label: &str, unfolded: bool| {
        RailEntry::new(label)
            .icon(folder)
            .open_icon(open)
            .own_page()
            .parent(unfolded)
            .actions(actions.clone())
    };
    vec![
        RailGroup::new(
            None,
            [
                RailEntry::new("New chat").icon(look.glyphs().plus),
                RailEntry::new("Search").icon(icon(look, "⌕", "/")),
                RailEntry::new("Library").icon(icon(look, "▦", "#")),
            ],
        ),
        sentence(
            "Pinned",
            vec![
                RailEntry::new("Weekly runs review").icon(chat).actions(actions.clone()),
                RailEntry::new("On-call handover").icon(chat).actions(actions.clone()),
            ],
        ),
        sentence(
            "Projects",
            vec![
                project("harbor", harbor_open),
                talk("Why nightly-export failed").child(),
                talk("Plan for rebuild-index").child().active(),
                project("juniper", false),
                talk("Hosts to retire").child(),
                project("larkspur", false),
            ],
        ),
        sentence(
            "Recent",
            vec![
                talk("send-digest wording").unread(),
                talk("import-orders retries"),
                talk("A shorter sync-inventory").count("3"),
            ],
        ),
    ]
}

fn rail<'a>(look: &'a Look) -> Rail<'a> {
    Rail::new(look, "T", "Tidevann")
        .groups(groups(look, true))
        .active_style(RailActiveStyle::Wash)
        .foot(RailFoot {
            letter: "a".into(),
            color: "kind-violet".into(),
            name: "ada".into(),
        })
}

/// An editor's ribbon: Home a place, shown; Pages, Search and Tags presses that switch the column
/// beside it, Pages pressed.
fn ribbon<'a>(look: &'a Look) -> Rail<'a> {
    let g = look.glyphs();
    Rail::new(look, "T", "Tidevann")
        .groups([RailGroup::new(
            None,
            [
                RailEntry::new("Home").icon(icon(look, "⌂", "H")).active(),
                RailEntry::new("Pages").icon(g.table).press().active(),
                RailEntry::new("Search").icon(icon(look, "⌕", "/")).press(),
                RailEntry::new("Tags").icon("#").press(),
            ],
        )])
        .collapsed(true, false)
        .ribbon(true)
}

/// The same places in the default looks: caps titles, the bar, chevrons, no menus.
fn plain<'a>(look: &'a Look) -> Rail<'a> {
    let groups = groups(look, true)
        .into_iter()
        .map(|mut g| {
            g.title_style = RailTitleStyle::Caps;
            for e in &mut g.entries {
                e.open_icon = None;
                e.own_page = false;
                e.actions.clear();
            }
            g
        })
        .collect::<Vec<_>>();
    Rail::new(look, "T", "Tidevann").groups(groups).foot(RailFoot {
        letter: "a".into(),
        color: "kind-violet".into(),
        name: "ada".into(),
    })
}

/// The rows a rail takes on this sheet.
const TALL: u16 = 24;

/// A panel: its words over the rail, and the rail drawn under them, with what the status line
/// would say.
struct Panel<'a> {
    words: &'static str,
    rail: Rail<'a>,
    width: u16,
    /// The entry whose menu is drawn open under its more button.
    menu: Option<(usize, usize)>,
    /// The entry the pointer is over, a few columns into its row.
    hover: Option<(usize, usize)>,
}

fn panels(look: &Look) -> Vec<Panel<'_>> {
    let w = Rail::sizes().1;
    vec![
        Panel {
            words: "A chat app's sidebar: sentence titles, folders that open, the wash alone.",
            rail: rail(look),
            width: w,
            menu: None,
            hover: None,
        },
        Panel {
            words: "Focus on a more button: shown over the row's end, its count hidden.",
            rail: rail(look).more_focused(Some((3, 2))),
            width: w,
            menu: None,
            hover: None,
        },
        Panel {
            words: "Focus on harbor's fold button; the pointer over a Recent row.",
            rail: rail(look).fold_focused(Some((2, 0))),
            width: w,
            menu: None,
            hover: Some((3, 1)),
        },
        Panel {
            words: "An entry's menu open under its row, its end at the row's end.",
            rail: rail(look).menu_open(Some((1, 0))),
            width: w,
            menu: Some((1, 0)),
            hover: None,
        },
        Panel {
            words: "Collapsed: icons, rules for titles.",
            rail: rail(look).collapsed(true, true),
            width: Rail::new(look, "T", "").collapsed(true, true).width(),
            menu: None,
            hover: None,
        },
        Panel {
            words: "A ribbon: Pages pressed, Home not marked.",
            rail: ribbon(look),
            width: ribbon(look).width(),
            menu: None,
            hover: None,
        },
        Panel {
            words: "The default looks: caps titles, the bar, chevrons.",
            rail: plain(look),
            width: w,
            menu: None,
            hover: None,
        },
    ]
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let (x0, y0) = (area.x + 2, area.y + 1);
    let note_rows = 3;
    let mut x = x0;
    let mut y = y0;
    // The menus are drawn last, over the panels beside and under them.
    let mut menus = Vec::new();
    for panel in panels(look) {
        let w = panel.width.max(13);
        if x > x0 && x + w > area.right().saturating_sub(1) {
            x = x0;
            y += note_rows + TALL + 3;
        }
        let words_w = w;
        note(f, look, x, y, words_w, panel.words);
        let r = Rect::new(x, y + note_rows, panel.width, TALL);
        if r.bottom() <= area.bottom() && r.right() <= area.right() {
            let mut rail = panel.rail.clone();
            if let Some(at) = panel.hover
                && let Some(row) = rail
                    .layout(r, 0)
                    .entries
                    .iter()
                    .find(|(k, _)| *k == at)
                    .map(|(_, row)| *row)
            {
                rail = rail.hover(Some(Position::new(row.x + 6, row.y)));
            }
            f.render_widget(&rail, r);
            if let Some(tip) = rail.tip() {
                let said = format!("Status line: {tip}");
                note(f, look, x, r.bottom(), words_w + 4, &said);
            }
            if let Some((g, e)) = panel.menu
                && let Some(anchor) = rail
                    .layout(r, 0)
                    .more
                    .iter()
                    .find(|(k, _)| *k == (g, e))
                    .map(|(_, a)| *a)
                && let Some(m) = rail.entry_menu(g, e)
            {
                menus.push((m, anchor));
            }
        }
        x += w + 3;
    }
    y += note_rows + TALL + 3;
    sub_navs(f, look, x0, y);
    for (m, anchor) in menus {
        let state = MenuState {
            open: true,
            highlight: 0,
            sub: None,
        };
        m.render(area, anchor, f.buffer_mut(), &state);
    }
}

/// The rows a sub navigation column takes on this sheet.
pub const SUB_NAV_TALL: u16 = 12;

/// Tidevann's folders, for the column's content.
fn folders(look: &Look) -> Vec<TreeNode> {
    let g = look.glyphs();
    let leaf = |id: &str, label: &str, meta: &str| TreeNode::leaf(id, label).meta(meta.to_string());
    vec![
        TreeNode::branch(
            "harbor",
            "harbor",
            [
                leaf("harbor/exports", "exports", "214"),
                TreeNode::branch(
                    "harbor/shared",
                    "shared",
                    [leaf("harbor/shared/reports", "reports", "18")],
                ),
            ],
        )
        .icon(g.table),
        TreeNode::branch("juniper", "juniper", [leaf("juniper/index", "index", "6")]).icon(g.table),
        TreeNode::branch("larkspur", "larkspur", [leaf("larkspur/digests", "digests", "52")]).icon(g.table),
    ]
}

/// The sub navigation column in its states, each beside a page's first columns.
fn sub_navs(f: &mut Frame, look: &Look, x0: u16, y0: u16) {
    let area = f.area();
    if y0 < area.bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x0, y0, "Sub nav", style);
    }
    let note_rows = 2;
    let page = 6;
    let w = SubNav::new(look).widths().1 + page;
    let (mut x, mut y) = (x0, y0 + 2);
    for k in 0..5 {
        if x > x0 && x + w > area.right().saturating_sub(1) {
            x = x0;
            y += note_rows + SUB_NAV_TALL + 2;
        }
        let words = [
            "Folders: a tree under its title.",
            "A search with an action beside it.",
            "Focus on its edge.",
            "Dragged past its fold: a release folds it.",
            "Folded: its closed edge focused.",
        ][k];
        note(f, look, x, y, w, words);
        let r = Rect::new(x, y + note_rows, w, SUB_NAV_TALL);
        if r.bottom() > area.bottom() || r.right() > area.right() {
            x += w + 3;
            continue;
        }
        f.buffer_mut().set_style(
            r,
            Style::new().bg(look.token("background")).fg(look.token("foreground")),
        );
        let mut nav = SubNav::new(look).folds(true);
        nav = match k {
            1 => nav.label("Pages").search(true).actions(3),
            _ => nav.title("Folders"),
        };
        nav = nav.edge_focused(k == 2 || k == 4);
        let mut st = SubNavState::new();
        if k == 4 {
            st.open = false;
        }
        if k == 3 {
            let l = nav.layout(r, &st);
            let edge = l.edge.unwrap_or_default();
            nav.pointer(
                &mut st,
                &l,
                Pointer::new(PointerKind::Press, Position::new(edge.x, edge.y)),
            );
            nav.pointer(
                &mut st,
                &l,
                Pointer::new(PointerKind::Drag, Position::new(r.x + 8, edge.y)),
            );
        }
        let l = nav.layout(r, &st);
        f.render_stateful_widget(&nav, r, &mut st);
        if st.open {
            let tree = Tree::new(look, "Folders", folders(look))
                .selected(["harbor/exports"])
                .on_surface("sidebar");
            let mut ts = TreeViewState::new();
            ts.expand("harbor");
            ts.expand("harbor/shared");
            f.render_stateful_widget(&tree, l.content, &mut ts);
        }
        if let Some(s) = l.search {
            let field = TextField::new(look, "Search pages")
                .bare(true)
                .placeholder("Search pages");
            let mut fs = FieldState::new("");
            f.render_stateful_widget(&field, s, &mut fs);
        }
        if let Some(a) = l.actions {
            let add = Button::icon(look, "+", "New page").variant(ButtonVariant::Ghost);
            f.render_widget(
                &add,
                Rect {
                    x: a.right().saturating_sub(add.width()),
                    width: add.width(),
                    ..a
                },
            );
        }
        nav.finish(f.buffer_mut(), &l, &st);
        let style = TextRole::Body.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(l.rest.x + 1, l.rest.y + 1, "exports", style);
        if k == 2 || k == 4 {
            note(f, look, x, r.bottom(), w, &format!("Status line: {}", nav.tip(&st)));
        }
        x += w + 3;
    }
}

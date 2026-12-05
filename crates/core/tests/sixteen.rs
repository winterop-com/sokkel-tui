//! Sixteen colors: a ground in a role's index never swallows its words. A wash takes its token's
//! index whole (`destructive/20` is ansi-red), so an ink in that index, or the terminal's own
//! foreground on a bright index, is drawn by [`Look::finish`] in whichever of the terminal's two own
//! colors reads farther from the index.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use ratatui::widgets::{StatefulWidget, Widget};
use sokkel_tui::{
    Banner, BannerTone, Button, ButtonVariant, Chip, ChipTone, Command, CommandGroup, CommandPalette, Depth, Look,
    MarkdownState, MarkdownTree, MarkdownView, MentionPerson, Outcome, PageState, PaletteState, Scheme, StateTone,
    TreeNode, TreeSelect, TreeState, snapshot,
};

fn sixteen(scheme: Scheme) -> Look {
    Look::new("tidevann", scheme).unwrap().with_depth(Depth::Ansi16)
}

/// The ink and the ground a cell shows, reverse video taken in: `Reset` stands for the
/// terminal's own color of that field, so an ink and a ground of `Reset` are the two apart.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Shown {
    TermInk,
    TermGround,
    Index(u8),
}

fn shown(buf: &Buffer, x: u16, y: u16) -> (Shown, Shown) {
    let cell = &buf[(x, y)];
    let as_ink = |c: Color| match c {
        Color::Indexed(i) => Shown::Index(i),
        _ => Shown::TermInk,
    };
    let as_ground = |c: Color| match c {
        Color::Indexed(i) => Shown::Index(i),
        _ => Shown::TermGround,
    };
    if cell.modifier.contains(Modifier::REVERSED) {
        (
            match cell.bg {
                Color::Indexed(i) => Shown::Index(i),
                _ => Shown::TermGround,
            },
            match cell.fg {
                Color::Indexed(i) => Shown::Index(i),
                _ => Shown::TermInk,
            },
        )
    } else {
        (as_ink(cell.fg), as_ground(cell.bg))
    }
}

/// Every drawn letter in `buf` shows its ink apart from its ground, and on a colored index the
/// ink is the terminal's own ground in the dark scheme (the farther of the two there).
fn assert_legible(buf: &Buffer, what: &str, scheme: Scheme) {
    let area = buf.area;
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let sym = buf[(x, y)].symbol();
            if sym.trim().is_empty() || sym.chars().any(|c| ('\u{2580}'..='\u{259f}').contains(&c)) {
                continue;
            }
            let (ink, ground) = shown(buf, x, y);
            assert_ne!(
                ink,
                ground,
                "{what}: {sym:?} at ({x},{y}) vanishes into its ground\n{}",
                snapshot::text(buf)
            );
            if scheme == Scheme::Dark
                && let Shown::Index(g @ (1..=6 | 9..=14)) = ground
            {
                assert_eq!(
                    ink,
                    Shown::TermGround,
                    "{what}: {sym:?} at ({x},{y}) on index {g} takes the terminal's ground"
                );
            }
        }
    }
}

fn draw(look: &Look, w: u16, h: u16, f: impl FnOnce(&mut Buffer)) -> Buffer {
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    f(&mut buf);
    look.finish(&mut buf);
    buf
}

#[test]
fn a_destructive_button_keeps_its_label_in_sixteen_colors() {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let look = sixteen(scheme);
        for focused in [false, true] {
            let b = Button::new(&look, "Delete")
                .variant(ButtonVariant::Destructive)
                .focused(focused);
            let buf = draw(&look, 14, 1, |buf| b.render(buf.area, buf));
            assert!(snapshot::text(&buf).contains("Delete"));
            assert_legible(&buf, "destructive button", scheme);
            // `destructive/20` is a faint wash at rest (`colorDepth.ansi16.faintWash`): the ground
            // is the terminal's own and the label carries the tone in ansi-red where red reads on
            // the theme's background (dark); under 3:1 (light) it is the terminal's own ink.
            let x = snapshot::text(&buf).find("Delete").unwrap() as u16;
            let ink = if scheme == Scheme::Dark {
                Shown::Index(1)
            } else {
                Shown::TermInk
            };
            assert_eq!(
                shown(&buf, x, 0),
                (ink, Shown::TermGround),
                "the label on the plain ground"
            );
        }
    }
}

#[test]
fn banners_keep_their_words_on_their_tone() {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let look = sixteen(scheme);
        for tone in [
            BannerTone::Critical,
            BannerTone::Warning,
            BannerTone::Info,
            BannerTone::Good,
        ] {
            let b = Banner::new(&look, tone, "This instance is read only");
            let buf = draw(&look, 40, 1, |buf| b.render(buf.area, buf));
            assert_legible(&buf, "banner", scheme);
        }
    }
}

#[test]
fn a_warning_page_state_keeps_its_words() {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let look = sixteen(scheme);
        let s = PageState::failed(&look, Some(Outcome::Status(500)))
            .tone(StateTone::Warning)
            .diagnostic("The runs could not be read.");
        let h = s.height(50);
        let buf = draw(&look, 50, h, |buf| (&s).render(buf.area, buf));
        assert_legible(&buf, "warning page state", scheme);
    }
}

#[test]
fn the_palette_search_row_keeps_its_placeholder_and_query() {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let look = sixteen(scheme);
        let pal = CommandPalette::new(
            &look,
            [CommandGroup::new("Runs", [Command::new("a", "nightly-export")])],
        );
        for query in ["", "nightly"] {
            let mut st = PaletteState::default();
            st.query = query.into();
            let buf = draw(&look, 60, 12, |buf| pal.render(buf.area, buf, &mut st));
            assert_legible(&buf, "command palette", scheme);
        }
    }
}

#[test]
fn tree_select_matches_keep_their_letters() {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let look = sixteen(scheme);
        let s = TreeSelect::new(
            &look,
            "Host",
            vec![TreeNode::branch(
                "harbor",
                "harbor",
                [
                    TreeNode::leaf("harbor-db", "db.harbor.example.org"),
                    TreeNode::leaf("harbor-web", "web.harbor.example.org"),
                ],
            )],
        );
        let mut st = TreeState::new();
        st.open = true;
        st.set_query("db");
        let buf = draw(&look, 50, 10, |buf| {
            s.render(Rect::new(0, 0, 48, 2), buf, &mut st);
            if let Some(p) = s.popup(&st) {
                p.render(buf.area, buf);
            }
        });
        assert!(snapshot::text(&buf).contains("db.harbor"), "{}", snapshot::text(&buf));
        assert_legible(&buf, "tree select", scheme);
    }
}

#[test]
fn a_block_glyph_and_a_legible_ink_are_left_as_they_are() {
    let look = sixteen(Scheme::Dark);
    let mut buf = Buffer::empty(Rect::new(0, 0, 2, 1));
    buf[(0, 0)]
        .set_symbol("█")
        .set_fg(Color::Indexed(1))
        .set_bg(Color::Indexed(1));
    buf[(1, 0)]
        .set_symbol("x")
        .set_fg(Color::Indexed(15))
        .set_bg(Color::Indexed(0));
    look.finish(&mut buf);
    assert_eq!(buf[(0, 0)].bg, Color::Indexed(1), "a block's fill stays");
    assert!(!buf[(0, 0)].modifier.contains(Modifier::REVERSED));
    assert_eq!(
        buf[(1, 0)].fg,
        Color::Indexed(15),
        "an ink that reads on its ground stays"
    );
    // Truecolor is never touched.
    let true_color = Look::new("tidevann", Scheme::Dark).unwrap();
    let mut buf = Buffer::empty(Rect::new(0, 0, 1, 1));
    buf[(0, 0)]
        .set_symbol("x")
        .set_fg(Color::Rgb(1, 2, 3))
        .set_bg(Color::Rgb(1, 2, 3));
    true_color.finish(&mut buf);
    assert_eq!(buf[(0, 0)].fg, Color::Rgb(1, 2, 3));
}

#[test]
fn a_toned_chip_at_rest_is_plain_and_carries_its_tone_in_its_words() {
    // `colorDepth.ansi16.faintWash`: a chip's tone wash is under half of its token, so at rest the
    // chip keeps the plain ground and its words carry the tone's index.
    for scheme in [Scheme::Dark, Scheme::Light] {
        let look = sixteen(scheme);
        for (tone, index) in [(ChipTone::Critical, 1), (ChipTone::Warning, 3), (ChipTone::Good, 2)] {
            let chip = Chip::new(&look, "failed").tone(tone);
            let buf = draw(&look, 12, 1, |buf| (&chip).render(buf.area, buf));
            let x = snapshot::text(&buf).find("failed").unwrap() as u16;
            // In light, red and yellow words read under 3:1 on the background and take the
            // terminal's own ink (`colorDepth.ansi16.legibility`); green reads.
            let keeps = scheme == Scheme::Dark || tone == ChipTone::Good;
            let ink = if keeps { Shown::Index(index) } else { Shown::TermInk };
            assert_eq!(
                shown(&buf, x, 0),
                (ink, Shown::TermGround),
                "{scheme:?} {tone:?}: the words"
            );
            assert_legible(&buf, "chip", scheme);
        }
    }
}

#[test]
fn an_ink_on_ansi_black_keeps_its_index_under_three_to_one() {
    // `colorDepth.ansi16.onBlack`: bright black on the theme's ansi-black reads under 3:1, and
    // still keeps its index, the theme's black standing for the terminal's own.
    let look = sixteen(Scheme::Dark);
    let mut buf = Buffer::empty(Rect::new(0, 0, 1, 1));
    buf[(0, 0)]
        .set_symbol("x")
        .set_fg(Color::Indexed(8))
        .set_bg(Color::Indexed(0));
    look.finish(&mut buf);
    assert_eq!(buf[(0, 0)].fg, Color::Indexed(8));
    assert!(!buf[(0, 0)].modifier.contains(Modifier::REVERSED));
}

#[test]
fn a_selected_row_draws_in_reverse_where_its_ground_shares_a_color_with_muted() {
    // A dark theme's `secondary` (a selected row's ground) is the same color as its `muted`:
    // the row's ground goes by the token its source names (`colorDepth.ansi16.paints`), so it is
    // reverse video, and a muted ground stays the terminal's own.
    use sokkel_tui::{Cell, Column, Row, Table, TableState};
    for scheme in [Scheme::Dark, Scheme::Light] {
        let look = sixteen(scheme);
        let c = vec![Column::new("Job"), Column::new("State")];
        let r = vec![
            Row::new([Cell::text("nightly-export"), Cell::status("running")]),
            Row::new([Cell::text("rebuild-index"), Cell::status("succeeded")]),
        ];
        let table = Table::new(&look, &c, &r).selectable(true);
        let mut buf = Buffer::empty(Rect::new(0, 0, 80, 8));
        let mut s = TableState::default();
        s.selected.insert(1);
        table.render(buf.area, &mut buf, &mut s);
        look.finish(&mut buf);
        let row = |job: &str| {
            (0..buf.area.height)
                .find(|&y| {
                    (0..buf.area.width)
                        .map(|x| buf[(x, y)].symbol())
                        .collect::<String>()
                        .contains(job)
                })
                .unwrap_or_else(|| panic!("{job} is drawn:\n{}", snapshot::text(&buf)))
        };
        let (picked, plain) = (row("rebuild-index"), row("nightly-export"));
        let x = (0..buf.area.width).find(|&x| buf[(x, picked)].symbol() == "r").unwrap();
        assert!(
            buf[(x, picked)].modifier.contains(Modifier::REVERSED),
            "{scheme:?}: the selected row is reverse video"
        );
        assert!(
            !buf[(x, plain)].modifier.contains(Modifier::REVERSED),
            "{scheme:?}: a row not selected is not"
        );
    }
    let look = sixteen(Scheme::Dark);
    assert_eq!(
        look.color_hex("secondary"),
        look.color_hex("muted"),
        "the clash this is about"
    );
    assert_eq!(
        look.terminal(look.color("muted")),
        Color::Reset,
        "muted: the terminal's own ground"
    );
}

#[test]
fn every_paint_field_draws_as_its_source_in_every_theme() {
    // `colorDepth.ansi16.paints`: a paint field takes the role of the first token its source
    // names, whatever other token resolves to the same color in that theme; a ground by
    // `faintWash` and `reverse` too ([`Look::ansi16_by_source`]).
    use sokkel_tui::tokens::{resolved, themes};
    let mut wrong = Vec::new();
    let mut seen = 0;
    for theme in themes() {
        for scheme in [Scheme::Light, Scheme::Dark] {
            let look = Look::new(theme, scheme).unwrap().with_depth(Depth::Ansi16);
            let sources = resolved()["paintSources"][scheme.key()].as_object().unwrap();
            for (key, fields) in sources {
                if resolved()["paints"][theme][scheme.key()].get(key).is_none() {
                    continue;
                }
                for field in fields.as_object().unwrap().keys() {
                    let (Some(want), Some(c)) = (look.ansi16_by_source(key, field), look.paint(key, field)) else {
                        continue;
                    };
                    seen += 1;
                    if look.terminal(c) != want {
                        wrong.push(format!("{theme} {scheme:?} {key}.{field}"));
                    }
                }
            }
        }
    }
    assert!(seen > 10_000, "the walk reached the paints: {seen}");
    assert!(
        wrong.is_empty(),
        "{} fields off their role, as {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(8)]
    );
}

#[test]
fn a_faint_wash_is_plain_at_rest_and_reverse_where_it_tells_a_state() {
    // `colorDepth.ansi16.faintWash` and `reverse` (contract 0.38.12).
    let look = sixteen(Scheme::Dark);
    let by = |key: &str| look.ansi16_by_source(key, "ground").unwrap();
    assert_eq!(
        by("table.base.toneCritical.row"),
        Color::Reset,
        "a toned row stays plain"
    );
    assert_eq!(
        by("table.base.selected.row"),
        Color::Indexed(16),
        "a selected row is reverse"
    );
    assert_eq!(
        by("table.base.hover.row"),
        Color::Indexed(16),
        "a hovered row is reverse"
    );
    assert_eq!(
        by("button.secondary.rest.container"),
        Color::Reset,
        "a secondary button at rest"
    );
    assert_eq!(
        by("markdown-view.base.rest.mark"),
        Color::Indexed(16),
        "a text mark is reverse"
    );
    assert_eq!(
        by("button.destructive.rest.container"),
        Color::Reset,
        "a faint wash at rest"
    );
    assert_eq!(
        by("button.default.rest.container"),
        Color::Indexed(4),
        "a full ground keeps its index"
    );
}

#[test]
fn words_on_the_plain_ground_read_and_marks_keep_their_tone() {
    // `colorDepth.ansi16.legibility` (0.38.12): words on the terminal's own ground under 3:1
    // against the theme's background take the terminal's foreground; a mark keeps its index.
    let light = sixteen(Scheme::Light);
    let dark = sixteen(Scheme::Dark);
    let mut buf = Buffer::empty(Rect::new(0, 0, 3, 1));
    let tri = light.glyphs().issue_warning;
    for (look, word_keeps) in [(&light, false), (&dark, true)] {
        buf[(0, 0)]
            .set_symbol("w")
            .set_fg(Color::Indexed(3))
            .set_bg(Color::Reset);
        buf[(1, 0)]
            .set_symbol(tri)
            .set_fg(Color::Indexed(3))
            .set_bg(Color::Reset);
        buf[(2, 0)]
            .set_symbol("▅")
            .set_fg(Color::Indexed(3))
            .set_bg(Color::Reset);
        buf[(0, 0)].modifier = Modifier::empty();
        look.finish(&mut buf);
        let want = if word_keeps { Color::Indexed(3) } else { Color::Reset };
        assert_eq!(buf[(0, 0)].fg, want, "{:?}: a yellow word", look.scheme());
        assert_eq!(
            buf[(1, 0)].fg,
            Color::Indexed(3),
            "{:?}: a warning's glyph keeps yellow",
            look.scheme()
        );
        assert_eq!(
            buf[(2, 0)].fg,
            Color::Indexed(3),
            "{:?}: a block fill keeps yellow",
            look.scheme()
        );
        // Quiet words stay quiet: ansi-bright-black keeps its index (be1a3e1).
        buf[(0, 0)]
            .set_symbol("q")
            .set_fg(Color::Indexed(8))
            .set_bg(Color::Reset);
        look.finish(&mut buf);
        assert_eq!(
            buf[(0, 0)].fg,
            Color::Indexed(8),
            "{:?}: a quiet word keeps its gray",
            look.scheme()
        );
    }
}

#[test]
fn a_faint_block_fill_stays_dim_and_a_line_mark_is_reverse() {
    // `colorDepth.ansi16.faintWash` (0.38.12).
    let look = sixteen(Scheme::Dark);
    let ahead = look.fill_ink("playback-timeline.base.rest.barAhead").unwrap();
    assert_eq!(
        look.terminal(ahead),
        Color::Indexed(8),
        "unplayed bars in ansi-bright-black"
    );
    let played = look.fill_ink("playback-timeline.base.rest.barPlayed").unwrap();
    assert_eq!(
        look.terminal(played),
        Color::Indexed(4),
        "played bars keep primary's blue"
    );
    assert_eq!(
        look.ansi16_by_source("code-editor.base.warning.lineMark", "ground"),
        Some(Color::Indexed(16)),
        "a marked line is reverse video"
    );
}

#[test]
fn a_mention_chip_has_a_ground_apart_from_body_text_in_both_schemes() {
    let tree = MarkdownTree::parse("Ask @grace about it.\n");
    let people = [MentionPerson::new("u2", "grace hopper", "grace")];
    for scheme in [Scheme::Light, Scheme::Dark] {
        let look = sixteen(scheme);
        let view = MarkdownView::new(&look, &tree).mentions(people.clone(), None, true);
        let buf = draw(&look, 40, 2, |buf| {
            view.render(buf.area, buf, &mut MarkdownState::new())
        });
        assert_legible(&buf, "mention", scheme);
        let text = snapshot::text(&buf);
        let x = text.find("@grace").unwrap() as u16;
        let body = shown(&buf, 0, 0);
        assert_eq!(body, (Shown::TermInk, Shown::TermGround), "body text");
        // The chip and its padding a column each side stand on ansi-blue (primary's index), the
        // words in whichever of the terminal's own two colors reads on it.
        for cx in x - 1..=x + 6 {
            let chip = shown(&buf, cx, 0);
            assert_ne!(chip, body, "{scheme:?}: the chip at {cx} reads as body text\n{text}");
            assert_eq!(chip.1, Shown::Index(4), "{scheme:?}: the chip's ground at {cx}");
        }
        // Focused, it is reverse video on the terminal's own colors: apart from the chip at rest.
        let mut st = MarkdownState::new();
        st.focus = Some(0);
        st.keyboard = true;
        let focused = draw(&look, 40, 2, |buf| view.render(buf.area, buf, &mut st));
        assert_eq!(
            shown(&focused, x, 0),
            (Shown::TermGround, Shown::TermInk),
            "{scheme:?}: focused"
        );
    }
}

#[test]
fn the_readers_own_mention_shows_its_focus_apart_from_its_rest() {
    let tree = MarkdownTree::parse("Ask @grace about it.\n");
    let people = [MentionPerson::new("u2", "grace hopper", "grace")];
    for scheme in [Scheme::Light, Scheme::Dark] {
        let look = sixteen(scheme);
        let view = MarkdownView::new(&look, &tree).mentions(people.clone(), Some("u2"), true);
        let rest = draw(&look, 40, 2, |buf| {
            view.render(buf.area, buf, &mut MarkdownState::new())
        });
        let text = snapshot::text(&rest);
        let x = text.find("@grace").unwrap() as u16;
        // At rest the reader's own is reverse video (faintWash), padding and all.
        for cx in x - 1..=x + 6 {
            assert!(
                rest[(cx, 0)].modifier.contains(Modifier::REVERSED),
                "{scheme:?}: mentionMe at rest at {cx}"
            );
        }
        let mut st = MarkdownState::new();
        st.focus = Some(0);
        st.keyboard = true;
        let focused = draw(&look, 40, 2, |buf| view.render(buf.area, buf, &mut st));
        assert_legible(&focused, "mentionMe focused", scheme);
        // Focused, the ring in its padding columns on the terminal's own ground, the words still
        // reversed: not the look it has at rest.
        let g = look.glyphs();
        let Color::Indexed(i) = look.token("ring") else {
            panic!("ring has an index in sixteen colors")
        };
        let ring = Shown::Index(i);
        for (cx, glyph) in [(x - 1, g.ring_start), (x + 6, g.ring_end)] {
            let cell = &focused[(cx, 0)];
            assert_eq!(cell.symbol(), glyph, "{scheme:?}: the ring at {cx}");
            assert_eq!(shown(&focused, cx, 0), (ring, Shown::TermGround), "{scheme:?}: at {cx}");
        }
        for cx in x..x + 6 {
            assert!(
                focused[(cx, 0)].modifier.contains(Modifier::REVERSED),
                "{scheme:?}: the words stay reversed at {cx}"
            );
        }
        let row = |b: &Buffer| (x - 1..=x + 6).map(|cx| shown(b, cx, 0)).collect::<Vec<_>>();
        assert_ne!(row(&rest), row(&focused), "{scheme:?}: focus looks like rest");
    }
}

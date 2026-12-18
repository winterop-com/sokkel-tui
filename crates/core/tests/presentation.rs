//! The presentation parts: the slide layouts on their stage and the titles over a picture.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use ratatui::widgets::Widget;
use sokkel_tui::slide::{balanced, figure};
use sokkel_tui::{
    Canvas, ChapterBadge, ChapterBadgeWords, ChapterSegment, Charset, ComparisonSlide, ComparisonSlideWords, Depth,
    Kicker, Look, LowerThird, MediaChapter, OverlayTone, PictureSlide, QuoteSlide, Scheme, Slide, SlideContent,
    SlideStep, StatementSlide, StepState, StepsLater, StepsSlide, TitleSlide, chapter_index, chapter_segments, in_span,
    snapshot, stage_rect, step_states,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn light() -> Look {
    Look::new("tidevann", Scheme::Light).unwrap()
}

fn text(buf: &Buffer) -> String {
    snapshot::text(buf)
}

fn row(buf: &Buffer, y: u16) -> String {
    text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

/// A slide drawn on a stage `w` columns wide, at `at`.
fn stage(s: &dyn SlideContent, w: u16, at: SlideStep) -> Buffer {
    let h = sokkel_tui::cells::picture_rows(w, 16.0, 9.0);
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    s.draw(buf.area, &mut buf, at);
    buf
}

fn find(buf: &Buffer, words: &str) -> Option<(u16, u16)> {
    text(buf)
        .lines()
        .enumerate()
        .find_map(|(y, l)| l.find(words).map(|b| (l[..b].chars().count() as u16, y as u16)))
}

fn paint(look: &Look, key: &str, field: &str) -> Color {
    look.fill(key, field)
}

#[test]
fn the_stage_is_the_largest_sixteen_by_nine_its_room_holds() {
    assert_eq!(stage_rect(Rect::new(0, 0, 80, 24)), Rect::new(0, 0, 80, 23));
    // Too short for its width: narrower, centered.
    let r = stage_rect(Rect::new(0, 0, 120, 20));
    assert_eq!(r.height, 20);
    assert_eq!(r.width, 72, "72 columns are 20.25 rows, 20");
    assert_eq!(r.x, (120 - 72) / 2);
    let c = Canvas::new(Rect::new(0, 0, 80, 23));
    assert_eq!(c.across(48.0), 4, "48 px of 1024 across 80 columns");
    assert_eq!(c.down(48.0), 2, "48 px of 576 down 23 rows");
    assert_eq!(c.down(8.0), 0, "under 12 px no row");
    assert_eq!(c.down(12.0), 1, "from 12 px at least a row");
    assert_eq!(c.frame(), Rect::new(4, 2, 72, 19));
}

#[test]
fn a_headline_is_balanced_over_its_rows() {
    assert_eq!(balanced("Every night on time", 40), ["Every night on time"]);
    let lines = balanced("Every night, on time, for a whole year", 30);
    assert_eq!(lines.len(), 2);
    let widths: Vec<usize> = lines.iter().map(|l| l.chars().count()).collect();
    assert!(widths[0].abs_diff(widths[1]) <= 6, "{lines:?}");
}

#[test]
fn a_figure_is_three_rows_of_block_figures_where_it_can_be() {
    let rows = figure::rows("99.8%", Charset::Unicode).unwrap();
    assert_eq!(rows[0], "█▀█ █▀█     █▀█ ▀ █");
    assert_eq!(rows[1], "▀▀█ ▀▀█     █▀█ ▄▀ ");
    assert_eq!(rows[2], "▀▀▀ ▀▀▀  ▀  ▀▀▀ ▀ ▀");
    assert_eq!(figure::width("99.8%"), 19);
    assert!(
        figure::rows("12 ms", Charset::Unicode).is_none(),
        "a letter has no block form"
    );
    assert!(figure::rows("42", Charset::Ascii).is_none(), "ASCII draws the words");

    let look = look();
    let s = StatementSlide::new(&look, "of runs finished on time").figure("99.8%");
    let buf = stage(&s, 80, SlideStep::OUTSIDE);
    let (x, y) = find(&buf, "█▀█ █▀█").expect("the figure in block figures");
    assert_eq!(
        buf[(x, y)].fg,
        paint(&s_look(&look), "statement-slide.base.rest.figure", "ink")
    );
    assert!(
        row(&buf, y + 4).contains("of runs finished on time"),
        "the statement a row under it"
    );
    let ascii = look.clone().with_charset(Charset::Ascii);
    let buf = stage(
        &StatementSlide::new(&ascii, "of runs").figure("99.8%"),
        80,
        SlideStep::OUTSIDE,
    );
    assert!(find(&buf, "99.8%").is_some(), "in ASCII the figure is its words");
}

/// The look a slide wears: the dark scheme.
fn s_look(look: &Look) -> Look {
    sokkel_tui::slide::stage_look(look)
}

#[test]
fn a_slide_wears_the_dark_scheme_in_either() {
    let light = light();
    let s = TitleSlide::new(&light, "Nightly exports, rebuilt").kicker("Harbor, 2026");
    let buf = stage(&s, 80, SlideStep::OUTSIDE);
    let dark = look();
    assert_eq!(buf[(0, 0)].bg, paint(&dark, "deck.base.rest.stage", "ground"));
    let (x, y) = find(&buf, "HARBOR, 2026").expect("the kicker in capitals");
    assert_eq!(buf[(x, y)].fg, paint(&dark, "kicker.primary.rest.container", "ink"));
    assert!(buf[(x, y)].modifier.contains(Modifier::BOLD));
    let (x, y) = find(&buf, "Nightly exports, rebuilt").unwrap();
    assert!(
        buf[(x, y)].modifier.contains(Modifier::BOLD),
        "a headline is a bold line"
    );
    assert_eq!(x, 4, "from the frame's start, 48 px in");
}

#[test]
fn a_kicker_is_in_capitals_in_its_tone() {
    let look = look();
    let k = Kicker::new(&look, "Late tonight").tone(OverlayTone::Warning);
    assert_eq!(k.words(), "LATE TONIGHT");
    let mut buf = Buffer::empty(Rect::new(0, 0, 8, 1));
    (&k).render(buf.area, &mut buf);
    assert_eq!(row(&buf, 0), "LATE TO…");
    assert_eq!(buf[(0, 0)].fg, paint(&look, "kicker.warning.rest.container", "ink"));
}

#[test]
fn the_steps_follow_the_deck_slides_step() {
    assert_eq!(
        step_states(3, Some(1)),
        [StepState::Done, StepState::Current, StepState::Later]
    );
    assert_eq!(step_states(2, None), [StepState::Done, StepState::Done]);
    let look = look();
    let dark = s_look(&look);
    let s = StepsSlide::new(&look, ["Fetch", "Transform", "Validate"]).headline("Three steps");
    assert_eq!(s.steps(), 3);
    // In a deck the deck says the step; given its own outside one, the slide offers the words.
    assert_eq!(s.tip(), None);
    assert_eq!(s.clone().step(1).tip().as_deref(), Some("Step 2 of 3"));
    assert_eq!(
        s.clone().step(9).step_of("{number}/{count}").tip().as_deref(),
        Some("3/3")
    );
    let buf = stage(&s, 80, SlideStep::at(1, 3));
    let (tx, ty) = find(&buf, " 2 ").expect("the current tile");
    assert_eq!(
        buf[(tx + 1, ty)].bg,
        paint(&dark, "steps-slide.base.current.tile", "ground")
    );
    assert_eq!(
        buf[(tx + 1, ty)].fg,
        paint(&dark, "steps-slide.base.current.tile", "ink")
    );
    let (_, dy) = find(&buf, "Fetch").unwrap();
    assert_eq!(
        buf[(tx + 1, dy)].bg,
        paint(&dark, "steps-slide.base.rest.tile", "ground")
    );
    let (vx, vy) = find(&buf, "Validate").unwrap();
    let dim = dark.faded_as("steps-slide.base.rest.text", "ink", "later").unwrap();
    assert_eq!(buf[(vx, vy)].fg, dark.terminal(dim), "a step to come is dimmed");
    // Hidden: its place kept, nothing drawn.
    let hidden = StepsSlide::new(&look, ["Fetch", "Transform", "Validate"]).later(StepsLater::Hidden);
    let buf = stage(&hidden, 80, SlideStep::at(0, 3));
    assert!(find(&buf, "Transform").is_none());
    let (_, fy) = find(&buf, "Fetch").unwrap();
    let all = stage(&hidden, 80, SlideStep::OUTSIDE);
    assert_eq!(find(&all, "Fetch").unwrap().1, fy, "the list does not move");
    // Without color the current tile is in reverse video and those to come dim.
    let plain = look.clone().with_depth(Depth::None);
    let buf = stage(
        &StepsSlide::new(&plain, ["Fetch", "Transform"]),
        80,
        SlideStep::at(0, 2),
    );
    let (tx, ty) = find(&buf, " 1 ").unwrap();
    assert!(buf[(tx, ty)].modifier.contains(Modifier::REVERSED));
    let (x, y) = find(&buf, "Transform").unwrap();
    assert!(buf[(x, y)].modifier.contains(Modifier::DIM));
}

#[test]
fn the_after_panel_comes_in_at_the_second_step() {
    let look = look();
    let dark = s_look(&look);
    let s = ComparisonSlide::new(&look, "A cron line", "A scheduled job").headline("From cron");
    let first = stage(&s, 80, SlideStep::at(0, 2));
    assert!(find(&first, "BEFORE").is_some());
    assert!(find(&first, "AFTER").is_none());
    assert!(find(&first, "→").is_none(), "the arrow comes with it");
    let second = stage(&s, 80, SlideStep::at(1, 2));
    let (ax, ay) = find(&second, "→").expect("the arrow");
    assert_eq!(
        second[(ax, ay)].fg,
        paint(&dark, "comparison-slide.base.rest.arrow", "ink")
    );
    let (_, right, after) = s.panels(second.area);
    assert_eq!(second[(after.x, after.y)].symbol(), "▌", "the bar down its start edge");
    assert_eq!(
        second[(after.x, after.y)].fg,
        paint(&dark, "comparison-slide.base.rest.bar", "mark")
    );
    assert_eq!(
        second[(after.x + 1, after.y)].bg,
        paint(&dark, "comparison-slide.base.rest.panel", "ground")
    );
    assert!(right.width >= 2);
    assert!(stage(&s.clone().revealed(false), 80, SlideStep::OUTSIDE).area.width > 0);
    assert!(find(&stage(&s.clone().revealed(false), 80, SlideStep::OUTSIDE), "AFTER").is_none());
    assert!(
        find(&stage(&s, 80, SlideStep::OUTSIDE), "AFTER").is_some(),
        "outside a deck, at once"
    );
    assert_eq!(
        ComparisonSlideWords::default().by_id("comparisonSlide.after"),
        Some("After")
    );
}

#[test]
fn a_quote_has_its_mark_its_words_and_its_credit() {
    let look = look();
    let s = QuoteSlide::new(&look, "Now it tells me in the morning.")
        .name("Margaret")
        .role("On call for larkspur");
    let buf = stage(&s, 80, SlideStep::OUTSIDE);
    let (mx, my) = find(&buf, "▄▀ ▄▀").expect("the mark");
    assert_eq!(row(&buf, my + 1).trim(), "██ ██");
    assert!(
        row(&buf, my + 2).contains("Now it tells me"),
        "the words close under it"
    );
    let (nx, ny) = find(&buf, "Margaret").unwrap();
    assert_eq!(nx, mx);
    assert!(buf[(nx, ny)].modifier.contains(Modifier::BOLD));
    assert!(row(&buf, ny).contains("Margaret On call for larkspur"));
    let ascii = look.clone().with_charset(Charset::Ascii);
    let buf = stage(&QuoteSlide::new(&ascii, "Now."), 80, SlideStep::OUTSIDE);
    assert!(find(&buf, "\"").is_some());
}

#[test]
fn a_picture_slide_reads_its_picture_by_its_alt_text_and_draws_the_lower_third_over_it() {
    let look = look();
    let s = PictureSlide::new(&look)
        .alt("The harbor at dawn")
        .kicker("Larkspur")
        .headline("Juniper is now Larkspur");
    let bare = stage(&s, 80, SlideStep::at(0, 2));
    assert!(find(&bare, "The harbor at dawn").is_some());
    assert!(find(&bare, "╭").is_some(), "a frame round it");
    assert!(
        find(&bare, "Juniper").is_none(),
        "the lower third comes in at the second step"
    );
    let shown = stage(&s, 80, SlideStep::at(1, 2).held(4));
    let (_, y) = find(&shown, "Juniper").unwrap();
    assert!(y < 23 - 4, "kept above what the deck holds");
    // Drawn by the app: the slide keeps its cells.
    let drawn = PictureSlide::new(&look).drawn(true).headline("Larkspur");
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 23));
    buf[(40, 2)].set_symbol("x");
    drawn.draw(buf.area, &mut buf, SlideStep::OUTSIDE);
    assert_eq!(buf[(40, 2)].symbol(), "x");
}

#[test]
fn a_lower_third_shows_in_its_span_at_the_pictures_lower_start_corner() {
    assert!(in_span(5.0, Some(5.0), Some(9.0)));
    assert!(!in_span(9.0, Some(5.0), Some(9.0)), "up to, not into");
    assert!(in_span(100.0, None, None));
    let look = look();
    let l = LowerThird::new(&look, "rebuild-index failed")
        .kicker("Failed")
        .tone(OverlayTone::Critical);
    assert!(l.shown());
    let spanned = l.clone().span(Some(5.0), Some(9.0));
    assert!(!spanned.shown(), "a span with no position hides it");
    assert!(spanned.clone().position(6.0).shown());
    let mut told = false;
    assert_eq!(spanned.clone().position(6.0).open_change(&mut told), Some(true));
    assert_eq!(spanned.clone().position(7.0).open_change(&mut told), None);
    assert_eq!(spanned.clone().position(9.5).open_change(&mut told), Some(false));
    assert!(!l.clone().open(false).shown());

    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 17));
    (&l).render(buf.area, &mut buf);
    let card = l.card(buf.area).unwrap();
    assert_eq!(card.x, 1, "inset 8 px from the start");
    assert_eq!(card.bottom(), 17, "8 px from the foot is no row");
    let dark = s_look(&look);
    assert_eq!(buf[(card.x, card.y)].symbol(), "▌");
    assert_eq!(
        buf[(card.x, card.y)].fg,
        paint(&dark, "lower-third.critical.rest.container", "mark")
    );
    assert_eq!(
        buf[(card.x + 1, card.y)].bg,
        paint(&dark, "lower-third.critical.rest.container", "ground")
    );
    assert!(row(&buf, card.y).contains("FAILED"));
    assert!(row(&buf, card.y + 1).contains("rebuild-index failed"));
    // Above what the player holds.
    let held = l.clone().held(3);
    assert_eq!(held.card(buf.area).unwrap().bottom(), 14);
    // Hidden, nothing is drawn.
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 17));
    (&l.clone().open(false)).render(buf.area, &mut buf);
    assert!(text(&buf).trim().is_empty());
}

#[test]
fn a_chapter_badge_counts_and_draws_its_segments_in_eighths() {
    assert_eq!(chapter_index(&[0.0, 60.0, 120.0], 90.0), Some(1));
    assert_eq!(chapter_index(&[10.0, 60.0], 5.0), None);
    assert_eq!(
        chapter_segments(1, 3),
        [ChapterSegment::Past, ChapterSegment::Current, ChapterSegment::Later]
    );
    let look = look();
    let chapters: Vec<MediaChapter> = ["Opening", "The harbor at dawn", "Juniper yard", "Larkspur dock"]
        .iter()
        .enumerate()
        .map(|(i, t)| MediaChapter::new(*t, i as f64 * 60.0))
        .collect();
    let b = ChapterBadge::new(&look).chapters(chapters.clone()).position(70.0);
    assert_eq!(b.playing(), Some((1, 4)));
    assert_eq!(b.reading().as_deref(), Some("Chapter 2 of 4: The harbor at dawn"));
    // From lg the title shows.
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 20));
    (&b).render(buf.area, &mut buf);
    let card = b.card(buf.area).unwrap();
    assert_eq!(card.right(), 80 - 1, "inset 12 px from the end");
    assert!(
        row(&buf, card.y).contains("2 / 4 THE HARBOR AT DAWN"),
        "{}",
        row(&buf, card.y)
    );
    let dark = s_look(&look);
    let segs = card.y + 1;
    let x = card.x + 1;
    // 16 px a segment and 4 a gap from lg: two cells a chapter, the second partly filled.
    assert_eq!(buf[(x, segs)].symbol(), "█");
    assert_eq!(buf[(x + 1, segs)].symbol(), "▋");
    assert_eq!(buf[(x, segs)].fg, dark.token("terminal-foreground"), "played");
    assert_eq!(
        buf[(x + 2, segs)].fg,
        paint(&dark, "chapter-badge.primary.rest.container", "mark")
    );
    assert_eq!(
        buf[(x + 4, segs)].fg,
        paint(&dark, "chapter-badge.base.rest.segments", "ground")
    );
    // Narrower than lg the title is left out.
    let mut buf = Buffer::empty(Rect::new(0, 0, 50, 14));
    (&b).render(buf.area, &mut buf);
    assert!(!text(&buf).contains("HARBOR"));
    assert!(text(&buf).contains("2 / 4"));
    // Before the first chapter, nothing.
    assert!(
        ChapterBadge::new(&look)
            .chapters(vec![MediaChapter::new("Late", 30.0)])
            .position(5.0)
            .card(buf.area)
            .is_none()
    );
    // Without color the playing segment is a whole cell and those to come a light shade.
    let plain = ChapterBadge::new(&look.clone().with_depth(Depth::None))
        .index(1)
        .count(3);
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 10));
    (&plain).render(buf.area, &mut buf);
    let segs = text(&buf);
    assert!(segs.contains("▊█░"), "{segs}");
    assert_eq!(ChapterBadgeWords::default().chapter_of(3, 10, None), "Chapter 3 of 10");
}

#[test]
fn a_free_slide_hands_the_app_its_body() {
    let look = look();
    let draw = |r: Rect, buf: &mut Buffer, _: SlideStep| {
        buf.set_string(r.x, r.y, "nightly-export", ratatui::style::Style::new());
    };
    let s = Slide::new(&look)
        .kicker("Last night")
        .headline("The runs")
        .content(&draw);
    let buf = stage(&s, 80, SlideStep::OUTSIDE);
    let body = s.body(buf.area);
    assert_eq!(body.y, 2 + 2 + 1, "under the header and 32 px");
    assert_eq!(find(&buf, "nightly-export"), Some((body.x, body.y)));
}

#[test]
fn the_badges_words_are_the_specs() {
    assert_eq!(
        ChapterBadgeWords::default().by_id("chapterBadge.chapterOf"),
        Some("Chapter {number} of {count}")
    );
    assert_eq!(
        ChapterBadgeWords::default().chapter_of(3, 10, Some("The harbor at dawn")),
        "Chapter 3 of 10: The harbor at dawn"
    );
}

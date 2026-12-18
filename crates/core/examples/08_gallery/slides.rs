//! The slides sheet, in preview: every slide layout on its 16:9 stage (the title, a statement with
//! its figure and without, the steps at a step, the comparison revealed and before it, the quote,
//! the picture by its alt text with its lower third, and a free slide holding the app's own
//! drawing), the lower third in its tones and the chapter badge over a stand-in picture. Tidevann
//! tells how its nightly jobs moved to one scheduler.

use ratatui::{Frame, buffer::Buffer, layout::Rect, style::Style, widgets::Widget};
use sokkel_tui::{
    ChapterBadge, ComparisonSlide, Look, LowerThird, MediaChapter, OverlayTone, PictureSlide, QuoteSlide, Slide,
    SlideContent, SlideStep, StatementSlide, StepsLater, StepsSlide, TextRole, TitleSlide, cells, text,
};

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, w: u16, words: &str) -> u16 {
    let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
    let mut rows = 0;
    for line in text::wrap(words, w as usize) {
        if y + rows < f.area().bottom() {
            f.buffer_mut().set_stringn(x, y + rows, line, w as usize, style);
        }
        rows += 1;
    }
    rows
}

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

/// The runs a free slide draws in its body, as an app's own table would.
fn runs(area: Rect, buf: &mut Buffer, _step: SlideStep, look: &Look) {
    let rows = [
        ("nightly-export", "succeeded", "4m 12s"),
        ("sync-inventory", "succeeded", "1m 48s"),
        ("rebuild-index", "failed", "0m 31s"),
        ("send-digest", "running", "0m 09s"),
    ];
    let quiet = Style::new().fg(look.token("terminal-muted"));
    let plain = Style::new().fg(look.token("terminal-foreground"));
    for (k, (job, state, took)) in rows.iter().enumerate() {
        let y = area.y + k as u16;
        if y >= area.bottom() {
            break;
        }
        let line = format!("{job:<16}{state:<11}{took}");
        let style = if *state == "failed" { plain } else { quiet };
        buf.set_stringn(area.x, y, line, area.width as usize, style);
    }
}

/// A stand-in for the app's picture: a sky over a quay, as the video sheet draws one.
fn stand_in(buf: &mut Buffer, look: &Look, r: Rect) {
    let r = r.intersection(buf.area);
    for y in r.y..r.bottom() {
        let land = (y - r.y) as f64 / r.height.max(1) as f64 >= 0.45;
        let ground = look.token(if land { "terminal" } else { "terminal-bar" });
        for x in r.x..r.right() {
            buf[(x, y)].reset();
            buf[(x, y)].set_symbol(" ").set_bg(ground);
        }
    }
}

/// What a stage shows: its heading, its note, the slide and its step.
type Item<'a> = (&'a str, &'a str, &'a dyn SlideContent, SlideStep);

/// One stage `w` columns wide at `(x, y)`, its heading and note over it: the rows taken.
fn stage(f: &mut Frame, look: &Look, (x, y, w): (u16, u16, u16), (title, says, s, at): Item) -> u16 {
    heading(f, look, x, y, title);
    let n = note(f, look, x, y + 1, w, says);
    let h = cells::picture_rows(w, 16.0, 9.0);
    let r = Rect::new(x, y + 1 + n, w, h).intersection(f.area());
    s.draw(r, f.buffer_mut(), at);
    1 + n + h + 1
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let wide = area.width >= 100;
    let w = if wide { (area.width - 6) / 2 } else { area.width - 4 };
    let w = w.min(60);
    let (x0, x1) = (area.x + 2, area.x + 4 + w);

    let title = TitleSlide::new(look, "Nightly exports, rebuilt")
        .kicker("Harbor, 2026")
        .subtitle("How nightly-export and sync-inventory moved to one scheduler, told by ada and grace");
    let figure = StatementSlide::new(look, "of nightly-export runs finished on time")
        .figure("99.8%")
        .kicker("A year on")
        .detail("365 nights of run history on harbor");
    let statement = StatementSlide::new(look, "Every night, on time, for a year").detail("Since the move in March");
    let steps = StepsSlide::new(
        look,
        [
            "Fetch the orders",
            "Transform them",
            "Validate the inventory",
            "Upload to harbor",
        ],
    )
    .kicker("The pipeline")
    .headline("Four steps a night")
    .step(1);
    let steps_said = format!(
        "its own step outside a deck, said \"{}\": done raised, current in the accent, to come dimmed",
        steps.tip().unwrap_or_default()
    );
    let hidden = StepsSlide::new(look, ["Fetch", "Transform", "Validate", "Upload", "Index", "Notify"])
        .headline("Six steps, the rest to come")
        .later(StepsLater::Hidden);
    let comparison = ComparisonSlide::new(look, "A cron line on one host", "A scheduled job, retried twice")
        .kicker("Scheduling")
        .headline("From cron to the scheduler");
    let quote = QuoteSlide::new(
        look,
        "The rebuild-index job used to wake me at three. Now it tells me in the morning.",
    )
    .name("Margaret")
    .role("On call for larkspur")
    .kicker("From the team");
    let picture = PictureSlide::new(look)
        .alt("The harbor at dawn, cranes over the quay")
        .kicker("Same project, new name")
        .headline("Juniper is now Larkspur");
    let free_look = Slide::new(look).look().clone();
    let body = move |r: Rect, buf: &mut Buffer, at: SlideStep| runs(r, buf, at, &free_look);
    let free = Slide::new(look)
        .kicker("Last night")
        .headline("The runs on harbor")
        .content(&body);

    type Item<'a> = (&'a str, &'a str, &'a dyn SlideContent, SlideStep);
    let items: [Item; 10] = [
        (
            "TitleSlide",
            "the kicker, the title bold and the subtitle muted, centered down",
            &title,
            SlideStep::OUTSIDE,
        ),
        (
            "StatementSlide",
            "the figure in block figures over its statement",
            &figure,
            SlideStep::OUTSIDE,
        ),
        (
            "StatementSlide",
            "a statement alone, bold and centered",
            &statement,
            SlideStep::OUTSIDE,
        ),
        ("StepsSlide", &steps_said, &steps, SlideStep::OUTSIDE),
        (
            "StepsSlide",
            "six steps a size down, those to come hidden in their places",
            &hidden,
            SlideStep::at(2, 6),
        ),
        (
            "ComparisonSlide",
            "both sides: the after panel's bar and the arrow in the accent",
            &comparison,
            SlideStep::OUTSIDE,
        ),
        (
            "ComparisonSlide",
            "the first of two steps: the before panel alone",
            &comparison,
            SlideStep::at(0, 2),
        ),
        (
            "QuoteSlide",
            "the mark in half blocks, the words, the name and the role",
            &quote,
            SlideStep::OUTSIDE,
        ),
        (
            "PictureSlide",
            "no picture drawn: its alt text in a frame, the lower third over it",
            &picture,
            SlideStep::at(1, 2).held(1),
        ),
        (
            "Slide",
            "a free slide: the app draws its runs in the body",
            &free,
            SlideStep::OUTSIDE,
        ),
    ];
    let mut y = area.y + 1;
    let mut k = 0;
    while k < items.len() {
        let left = stage(f, look, (x0, y, w), items[k]);
        let right = if wide && k + 1 < items.len() {
            k += 1;
            stage(f, look, (x1, y, w), items[k])
        } else {
            0
        };
        y += left.max(right);
        k += 1;
    }

    // The overlays over a stand-in picture: the lower third in its tones, the chapter badge.
    heading(f, look, x0, y, "LowerThird and ChapterBadge");
    y += 1;
    y += note(
        f,
        look,
        x0,
        y,
        area.width - 4,
        "over a stand-in for the app's picture: the badge at chapter 3 of 10, its segments in eighths, and a lower third; under it, narrower than lg, the badge's title left out and a lower third per tone",
    );
    let pw = area.width - 4;
    let ph = cells::picture_rows(pw, 16.0, 9.0).min(24);
    let r = Rect::new(x0, y, pw, ph).intersection(area);
    stand_in(f.buffer_mut(), look, r);
    let chapters = [
        "Before the move",
        "The old cron",
        "The harbor at dawn",
        "Juniper yard",
        "Retries",
        "Larkspur dock",
        "Alerts",
        "The digest",
        "What broke",
        "What is next",
    ];
    let badge = ChapterBadge::new(look)
        .chapters(
            chapters
                .iter()
                .enumerate()
                .map(|(i, t)| MediaChapter::new(*t, i as f64 * 60.0)),
        )
        .position(150.0);
    badge.render(r, f.buffer_mut());
    LowerThird::new(look, "Juniper is now Larkspur")
        .kicker("Same project, new name")
        .render(r, f.buffer_mut());
    y += ph + 1;
    {
        let r2 = Rect::new(x0, y, w, cells::picture_rows(w, 16.0, 9.0)).intersection(area);
        stand_in(f.buffer_mut(), look, r2);
        let mut bottom = r2.bottom();
        for (tone, words) in [
            (OverlayTone::Critical, "rebuild-index failed at 03:12"),
            (OverlayTone::Warning, "sync-inventory ran late"),
            (OverlayTone::Neutral, "grace, this week"),
        ] {
            let kicker = match tone {
                OverlayTone::Critical => "Failed",
                OverlayTone::Warning => "Late",
                _ => "On call",
            };
            let l = LowerThird::new(look, words).kicker(kicker).tone(tone);
            let room = Rect::new(r2.x, r2.y, r2.width, bottom - r2.y);
            if let Some(card) = l.card(room) {
                l.render(room, f.buffer_mut());
                bottom = card.y;
            }
        }
        ChapterBadge::new(look)
            .index(9)
            .count(10)
            .title("What is next")
            .tone(OverlayTone::Neutral)
            .render(r2, f.buffer_mut());
    }
}

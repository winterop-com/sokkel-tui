//! The deck sheet, in preview: a deck in the audience's view at the steps slide's second step, a
//! timed deck at a cue with its caption and a chapter badge over every slide, the presenter's view
//! (the next slide, the notes, the facts and the time), its last stop with the end of the deck, and
//! the deck player's narration row. Tidevann tells how its nightly jobs moved to one scheduler.

use ratatui::{Frame, layout::Rect, style::Style, widgets::StatefulWidget};
use sokkel_tui::{
    ChapterBadge, ComparisonSlide, Deck, DeckCaption, DeckCue, DeckPlayer, DeckPlayerState, DeckSlide, DeckState,
    DeckView, Look, MediaChapter, PictureSlide, QuoteSlide, StatementSlide, StepsSlide, TextRole, TitleSlide, cells,
    text,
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

/// The deck's slides, its cues and its captions.
struct Talk {
    title: TitleSlide,
    steps: StepsSlide,
    comparison: ComparisonSlide,
    figure: StatementSlide,
    quote: QuoteSlide,
    picture: PictureSlide,
}

impl Talk {
    fn new(look: &Look) -> Talk {
        Talk {
            title: TitleSlide::new(look, "Nightly exports, rebuilt")
                .kicker("Harbor, 2026")
                .subtitle("How nightly-export moved to one scheduler"),
            steps: StepsSlide::new(
                look,
                [
                    "Fetch the orders",
                    "Transform them",
                    "Validate the inventory",
                    "Upload to harbor",
                ],
            )
            .kicker("The pipeline")
            .headline("Four steps a night"),
            comparison: ComparisonSlide::new(look, "A cron line on one host", "A scheduled job, retried twice")
                .kicker("Scheduling")
                .headline("From cron to the scheduler"),
            figure: StatementSlide::new(look, "of runs finished on time")
                .figure("99.8%")
                .detail("365 nights on harbor"),
            quote: QuoteSlide::new(look, "Now it tells me in the morning.")
                .name("Margaret")
                .role("On call for larkspur"),
            picture: PictureSlide::new(look)
                .alt("Larkspur dock at night")
                .kicker("Same project, new name")
                .headline("Juniper is now Larkspur"),
        }
    }

    fn slides(&self) -> Vec<DeckSlide<'_>> {
        vec![
            DeckSlide::new(&self.title)
                .title("Nightly exports, rebuilt")
                .notes("Welcome. This is how the nightly jobs on harbor moved from cron lines to the scheduler."),
            DeckSlide::new(&self.steps)
                .steps(self.steps.steps())
                .title("The pipeline")
                .notes("Walk through the four steps.\nValidation is where rebuild-index failed last spring."),
            DeckSlide::new(&self.comparison)
                .steps(2)
                .title("From cron to the scheduler"),
            DeckSlide::new(&self.figure).title("On time"),
            DeckSlide::new(&self.quote).title("From the team"),
            DeckSlide::new(&self.picture).steps(2).title("Larkspur"),
        ]
    }
}

const CUES: [DeckCue; 6] = [
    DeckCue {
        start: 0.0,
        slide: 0,
        step: 0,
    },
    DeckCue {
        start: 12.0,
        slide: 1,
        step: 0,
    },
    DeckCue {
        start: 24.0,
        slide: 1,
        step: 1,
    },
    DeckCue {
        start: 36.0,
        slide: 2,
        step: 0,
    },
    DeckCue {
        start: 44.0,
        slide: 2,
        step: 1,
    },
    DeckCue {
        start: 60.0,
        slide: 3,
        step: 0,
    },
];

fn captions() -> Vec<DeckCaption> {
    vec![
        DeckCaption::new(36.0, 44.0, "The export used to run from a cron line on one host."),
        DeckCaption::new(44.0, 60.0, "Now the scheduler runs it, and retries it twice."),
    ]
}

fn chapters(look: &Look, position: f64) -> ChapterBadge {
    let names = [
        "Opening",
        "The pipeline",
        "Scheduling",
        "On time",
        "From the team",
        "Larkspur",
    ];
    ChapterBadge::new(look)
        .chapters(
            CUES.iter()
                .filter(|c| c.step == 0)
                .zip(names)
                .map(|(c, n)| MediaChapter::new(n, c.start)),
        )
        .position(position)
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let wide = area.width >= 100;
    let half = if wide { (area.width - 6) / 2 } else { area.width - 4 };
    let w = half.min(60);
    let (x0, x1) = (area.x + 2, area.x + 4 + w);
    let talk = Talk::new(look);
    let slides = talk.slides();
    let caps = captions();
    let deck_rows = |w: u16| cells::picture_rows(w, 16.0, 9.0) + 1;

    // The audience's view, live.
    let mut y = area.y + 1;
    heading(f, look, x0, y, "Deck");
    let n = note(
        f,
        look,
        x0,
        y + 1,
        w,
        "live, the steps slide at its second step; the controls under the stage",
    );
    let deck = Deck::new(look, &slides);
    let mut st = DeckState::at(1, 1).focused(true);
    let r = Rect::new(x0, y + 1 + n, w, deck_rows(w)).intersection(area);
    deck.render(r, f.buffer_mut(), &mut st);
    let mut left = 1 + n + r.height + 1;
    if let Some(tip) = deck.tip(&st) {
        left += note(f, look, x0, y + left - 1, w, &format!("status line: {tip}"));
    }

    // Timed, at a cue, with its caption and the chapter badge over every slide.
    let (tx, ty) = if wide { (x1, y) } else { (x0, y + left + 1) };
    heading(f, look, tx, ty, "Deck, timed");
    let n = note(
        f,
        look,
        tx,
        ty + 1,
        w,
        "at 0:48, the cue's slide and step, the caption at its foot and a chapter badge over every slide",
    );
    let badge = chapters(look, 48.0);
    let timed = Deck::new(look, &slides)
        .timed(&CUES, 48.0)
        .seeks(true)
        .captions(&caps)
        .overlay(&badge);
    let mut st = DeckState::default();
    let r = Rect::new(tx, ty + 1 + n, w, deck_rows(w)).intersection(area);
    timed.render(r, f.buffer_mut(), &mut st);
    let right = 1 + n + r.height + 1;
    y = if wide { y + left.max(right) } else { ty + right };

    // The presenter's view.
    let pw = area.width - 4;
    heading(f, look, x0, y, "Deck, presenter view");
    let n = note(
        f,
        look,
        x0,
        y + 1,
        pw,
        "the stage at two thirds from 91 columns (under it narrower), the next stop, the notes and the facts with the time elapsed",
    );
    let rows = if pw >= cells::cols(768.0) {
        cells::picture_rows(pw * 2 / 3, 16.0, 9.0) + 1
    } else {
        30
    };
    let presenter = Deck::new(look, &slides).elapsed(754.0);
    let mut st = DeckState::at(1, 1).view(DeckView::Presenter);
    let r = Rect::new(x0, y + 1 + n, pw, rows).intersection(area);
    presenter.render(r, f.buffer_mut(), &mut st);
    y += 1 + n + rows + 1;

    // The last stop: the end of the deck in the next slide's place.
    heading(f, look, x0, y, "Deck, presenter view at the last stop");
    let n = note(
        f,
        look,
        x0,
        y + 1,
        pw,
        "a dashed box says the deck ends; the slide has no notes",
    );
    let mut st = DeckState::at(5, 1).view(DeckView::Presenter);
    let r = Rect::new(x0, y + 1 + n, pw, rows).intersection(area);
    presenter.render(r, f.buffer_mut(), &mut st);
    y += 1 + n + rows + 1;

    // The deck player: the narration's row under the controls.
    heading(f, look, x0, y, "DeckPlayer");
    let n = note(
        f,
        look,
        x0,
        y + 1,
        pw,
        "no audio in a terminal: the narration's clock at 0:26 of 1:30, playing, its waveform under the controls",
    );
    let levels: Vec<f64> = (0..90).map(|k| (k as f64 * 0.37).sin().abs() * 0.8 + 0.1).collect();
    let mut st = DeckPlayerState::at(26.0, true);
    let player = DeckPlayer::new(look, &slides, &CUES, st.position)
        .captions(&caps)
        .duration(90.0)
        .waveform(&levels);
    let r = Rect::new(x0, y + 1 + n, w, deck_rows(w) + 1).intersection(area);
    player.render(r, f.buffer_mut(), &mut st);
}

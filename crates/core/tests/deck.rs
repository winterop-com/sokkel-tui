//! The deck and the deck player: the stage, its keys, its timing, captions and the presenter's view.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Color;
use ratatui::widgets::StatefulWidget;
use sokkel_tui::{
    ChapterBadgeWords, ComparisonSlide, Deck, DeckCaption, DeckCue, DeckEvent, DeckPlayer, DeckPlayerState,
    DeckPlayerWords, DeckSlide, DeckState, DeckStop, DeckView, DeckWords, Key, KeyPress, Look, Pointer, PointerKind,
    Scheme, StepsSlide, TitleSlide, cue_at, cue_seek, deck_stops, move_stop, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn light() -> Look {
    Look::new("tidevann", Scheme::Light).unwrap()
}

fn key(k: Key) -> KeyPress {
    k.into()
}

fn text(buf: &Buffer) -> String {
    snapshot::text(buf)
}

fn row(buf: &Buffer, y: u16) -> String {
    text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

fn find(buf: &Buffer, words: &str) -> Option<(u16, u16)> {
    text(buf)
        .lines()
        .enumerate()
        .find_map(|(y, l)| l.find(words).map(|b| (l[..b].chars().count() as u16, y as u16)))
}

/// The look a slide wears: the dark scheme.
fn s_look(look: &Look) -> Look {
    sokkel_tui::slide::stage_look(look)
}

fn paint(look: &Look, key: &str, field: &str) -> Color {
    look.fill(key, field)
}

/// A talk of three slides: a title, steps of three and a comparison of two.
struct Talk {
    title: TitleSlide,
    steps: StepsSlide,
    comparison: ComparisonSlide,
}

impl Talk {
    fn new(look: &Look) -> Talk {
        Talk {
            title: TitleSlide::new(look, "Nightly exports"),
            steps: StepsSlide::new(look, ["Fetch", "Transform", "Validate"]),
            comparison: ComparisonSlide::new(look, "Cron", "Scheduler"),
        }
    }

    fn slides(&self) -> Vec<DeckSlide<'_>> {
        vec![
            DeckSlide::new(&self.title).title("Opening").notes("Welcome everyone."),
            DeckSlide::new(&self.steps).steps(3).title("The pipeline"),
            DeckSlide::new(&self.comparison).steps(2),
        ]
    }
}

#[test]
fn the_keys_go_on_and_back_a_step_at_a_time() {
    let look = look();
    let talk = Talk::new(&look);
    let slides = talk.slides();
    let deck = Deck::new(&look, &slides);
    let mut st = DeckState::default().focused(true);
    assert_eq!(
        deck.handle(&mut st, key(Key::Right)),
        DeckEvent::Stop {
            stop: DeckStop { slide: 1, step: 0 },
            slide_changed: true
        }
    );
    assert_eq!(
        deck.handle(&mut st, key(Key::Char(' '))),
        DeckEvent::Stop {
            stop: DeckStop { slide: 1, step: 1 },
            slide_changed: false
        }
    );
    assert_eq!(
        deck.tip(&st).as_deref(),
        Some("Slide 2 of 3: The pipeline. Step 2 of 3")
    );
    deck.handle(&mut st, key(Key::PageUp));
    deck.handle(&mut st, key(Key::Up));
    assert_eq!((st.slide, st.step), (0, 0));
    assert_eq!(
        deck.handle(&mut st, key(Key::Left)),
        DeckEvent::Ignored,
        "held at the first"
    );
    deck.handle(&mut st, key(Key::End));
    assert_eq!((st.slide, st.step), (2, 1), "the last slide's last step");
    deck.handle(&mut st, key(Key::Home));
    assert_eq!((st.slide, st.step), (0, 0));
    assert_eq!(
        deck.handle(&mut st, KeyPress::shift(Key::Down)),
        DeckEvent::Stop {
            stop: DeckStop { slide: 1, step: 0 },
            slide_changed: true
        }
    );
    let mut back = KeyPress::from(Key::Char(' '));
    back.shift = true;
    deck.handle(&mut st, back);
    assert_eq!(
        (st.slide, st.step),
        (0, 0),
        "Shift+Space goes back where the terminal reports it"
    );
    assert_eq!(
        deck.handle(&mut st, key(Key::Char('p'))),
        DeckEvent::View(DeckView::Presenter)
    );
    assert_eq!(deck.handle(&mut st, key(Key::Char('F'))), DeckEvent::Fullscreen(true));
    assert_eq!(
        deck.handle(&mut st, key(Key::Char('c'))),
        DeckEvent::Ignored,
        "no captions"
    );
    let mut ctrl = KeyPress::from(Key::Right);
    ctrl.ctrl = true;
    assert_eq!(deck.handle(&mut st, ctrl), DeckEvent::Ignored);
    assert_eq!(
        move_stop(&[1, 3, 2], DeckStop { slide: 1, step: 2 }, 1),
        DeckStop { slide: 2, step: 0 }
    );
    assert_eq!(deck_stops(&[1, 2]).len(), 3);
}

#[test]
fn the_audience_sees_the_stage_its_progress_and_the_controls() {
    let look = light();
    let talk = Talk::new(&look);
    let slides = talk.slides();
    let deck = Deck::new(&look, &slides);
    let mut st = DeckState::at(1, 1);
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 24));
    (&deck).render(buf.area, &mut buf, &mut st);
    assert_eq!(st.stage(), Rect::new(0, 0, 80, 23));
    let dark = s_look(&look);
    // Stop 3 of 6: two fifths of the way, in the mark.
    assert_eq!(buf[(0, 22)].symbol(), "━");
    assert_eq!(buf[(31, 22)].fg, paint(&dark, "deck.base.rest.progress", "mark"));
    assert_eq!(buf[(33, 22)].fg, paint(&dark, "deck.base.rest.progress", "ground"));
    let controls = row(&buf, 23);
    assert!(controls.contains("2 / 3"), "{controls}");
    let (cx, cy) = find(&buf, "2 / 3").unwrap();
    assert_eq!(
        buf[(cx, cy)].fg,
        look.token("foreground"),
        "the controls in the page's look"
    );
    assert_eq!(buf[(cx + 2, cy)].fg, look.token("muted-foreground"));
    // A press on next goes on.
    let next = Pointer::new(PointerKind::Press, Position::new(5, 23));
    assert!(matches!(deck.pointer(&mut st, next), DeckEvent::Stop { .. }));
    assert_eq!((st.slide, st.step), (1, 2));
    // In the audience's full screen the controls go; a press on the start third goes back.
    let mut st = st.fullscreen(true);
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 30));
    (&deck).render(buf.area, &mut buf, &mut st);
    assert!(!row(&buf, 29).contains("/ 3"));
    let s = st.stage();
    assert!(matches!(
        deck.pointer(
            &mut st,
            Pointer::new(PointerKind::Press, Position::new(s.x + 2, s.y + 2))
        ),
        DeckEvent::Stop { .. }
    ));
    assert_eq!((st.slide, st.step), (1, 1));
}

#[test]
fn timed_the_cue_in_force_sets_the_stop_and_the_keys_ask_for_a_seek() {
    let look = look();
    let talk = Talk::new(&look);
    let slides = talk.slides();
    let cues = [
        DeckCue::new(0.0, 0, 0),
        DeckCue::new(10.0, 1, 0),
        DeckCue::new(20.0, 1, 2),
        DeckCue::new(30.0, 2, 1),
    ];
    assert_eq!(cue_at(&cues, 15.0), Some(1));
    assert_eq!(cue_seek(&cues, 15.0, 1), Some(20.0));
    assert_eq!(cue_seek(&cues, 15.0, -5), Some(0.0));
    let deck = Deck::new(&look, &slides).timed(&cues, 25.0);
    let mut st = DeckState::default();
    assert_eq!(deck.stop(&st), DeckStop { slide: 1, step: 2 });
    assert_eq!(deck.handle(&mut st, key(Key::Right)), DeckEvent::Ignored, "no onSeek");
    let deck = deck.seeks(true);
    assert_eq!(deck.handle(&mut st, key(Key::Right)), DeckEvent::Seek(30.0));
    assert_eq!(deck.handle(&mut st, key(Key::Home)), DeckEvent::Seek(0.0));
    assert_eq!(deck.handle(&mut st, key(Key::End)), DeckEvent::Seek(30.0));
    // A cue moving the deck is told once.
    assert!(matches!(
        deck.follow(&mut st),
        DeckEvent::Stop {
            slide_changed: true,
            ..
        }
    ));
    assert_eq!(deck.follow(&mut st), DeckEvent::Ignored);
    let later = Deck::new(&look, &slides).timed(&cues, 31.0);
    assert_eq!(
        later.follow(&mut st),
        DeckEvent::Stop {
            stop: DeckStop { slide: 2, step: 1 },
            slide_changed: true
        }
    );
}

#[test]
fn captions_run_above_the_progress_line_and_c_turns_them_off() {
    let look = look();
    let talk = Talk::new(&look);
    let slides = talk.slides();
    let cues = [DeckCue::new(0.0, 0, 0)];
    let caps = [DeckCaption::new(2.0, 8.0, "The export used to run from cron.")];
    let deck = Deck::new(&look, &slides).timed(&cues, 4.0).captions(&caps);
    let mut st = DeckState::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 24));
    (&deck).render(buf.area, &mut buf, &mut st);
    let (x, y) = find(&buf, "The export used to run from cron.").expect("the caption");
    assert_eq!(y, 22 - 2, "a row above the progress line on the stage's last row");
    assert_eq!(buf[(x, y)].fg, look.token("caption-white"));
    assert!(row(&buf, 23).contains("▭"), "the captions toggle");
    assert_eq!(deck.handle(&mut st, key(Key::Char('c'))), DeckEvent::Captions(false));
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 24));
    (&deck).render(buf.area, &mut buf, &mut st);
    assert!(find(&buf, "The export").is_none());
}

#[test]
fn the_presenter_sees_the_next_stop_the_notes_and_the_time() {
    let look = look();
    let talk = Talk::new(&look);
    let slides = talk.slides();
    let deck = Deck::new(&look, &slides).elapsed(754.0);
    let mut st = DeckState::default().view(DeckView::Presenter);
    let mut buf = Buffer::empty(Rect::new(0, 0, 120, 30));
    (&deck).render(buf.area, &mut buf, &mut st);
    let all = text(&buf);
    assert!(all.contains("NEXT SLIDE"));
    assert!(all.contains("NOTES"));
    assert!(all.contains("Welcome everyone."));
    assert!(all.contains("Slide 1 of 3"));
    assert!(all.contains("Elapsed 12:34"));
    assert!(st.stage().width <= 80, "the stage at two thirds");
    // At the last stop: the end of the deck; a slide with no notes says so.
    let mut st = DeckState::at(2, 1).view(DeckView::Presenter);
    let mut buf = Buffer::empty(Rect::new(0, 0, 120, 30));
    (&deck).render(buf.area, &mut buf, &mut st);
    let all = text(&buf);
    assert!(all.contains("End of the deck"));
    assert!(all.contains("No notes"));
    assert!(all.contains("Step 2 of 2"));
    // Narrower, the aside under the stage.
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 40));
    let mut st = DeckState::default().view(DeckView::Presenter);
    (&deck).render(buf.area, &mut buf, &mut st);
    let (_, y) = find(&buf, "NEXT SLIDE").unwrap();
    assert!(y > st.stage().bottom());
}

#[test]
fn the_deck_player_keeps_the_narrations_clock() {
    let look = look();
    let talk = Talk::new(&look);
    let slides = talk.slides();
    let cues = [DeckCue::new(0.0, 0, 0), DeckCue::new(10.0, 1, 0)];
    let mut st = DeckPlayerState::at(9.5, true);
    let player = DeckPlayer::new(&look, &slides, &cues, st.position).duration(60.0);
    assert!(
        matches!(player.advance(&mut st, 0), DeckEvent::Stop { .. }),
        "the first stop is told"
    );
    let player = DeckPlayer::new(&look, &slides, &cues, st.position).duration(60.0);
    player.advance(&mut st, 1000);
    assert_eq!(st.position, 10.5);
    let player = DeckPlayer::new(&look, &slides, &cues, st.position).duration(60.0);
    assert!(matches!(
        player.advance(&mut st, 0),
        DeckEvent::Stop {
            slide_changed: true,
            ..
        }
    ));
    assert_eq!(
        player.handle(&mut st, key(Key::Char('k'))),
        DeckEvent::Playing(false),
        "K pauses"
    );
    assert!(!st.playing);
    assert_eq!(player.handle(&mut st, key(Key::Left)), DeckEvent::Seek(0.0));
    assert_eq!(st.position, 0.0, "a seek moves the narration");
    let player = DeckPlayer::new(&look, &slides, &cues, st.position).duration(60.0);
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 25));
    (&player).render(buf.area, &mut buf, &mut st);
    assert!(row(&buf, 24).contains("Narration  0:00 / 1:00"), "{}", row(&buf, 24));
    assert_eq!(
        DeckPlayerWords::default().by_id("deckPlayer.narration"),
        Some("Narration")
    );
}

#[test]
fn the_words_are_the_specs() {
    let w = DeckWords::default();
    for (id, en) in [
        ("deck.deck", "Slides"),
        ("deck.slide", "Slide"),
        ("deck.previous", "Previous"),
        ("deck.next", "Next"),
        ("deck.fullscreen", "Fullscreen"),
        ("deck.exitFullscreen", "Exit fullscreen"),
        ("deck.presenter", "Presenter view"),
        ("deck.audience", "Audience view"),
        ("deck.captions", "Captions"),
        ("deck.notes", "Notes"),
        ("deck.noNotes", "No notes"),
        ("deck.nextSlide", "Next slide"),
        ("deck.end", "End of the deck"),
        ("deck.elapsed", "Elapsed"),
        ("deck.slideOf", "Slide {number} of {count}"),
        ("deck.stepOf", "Step {number} of {count}"),
    ] {
        assert_eq!(w.by_id(id), Some(en), "{id}");
    }
    assert_eq!(w.slide_of(3, 8), "Slide 3 of 8");
    assert_eq!(w.step_of(2, 4), "Step 2 of 4");
    assert_eq!(
        ChapterBadgeWords::default().chapter_of(3, 10, Some("The harbor at dawn")),
        "Chapter 3 of 10: The harbor at dawn"
    );
}

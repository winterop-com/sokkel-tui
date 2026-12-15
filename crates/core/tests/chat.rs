use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier};
use ratatui::widgets::{StatefulWidget, Widget};
use sokkel_tui::{
    Attachment, CallBar, CallBarItem, CallBarState, CallControl, CallEvent, CallTile, Charset, ChipsEvent, ChipsState,
    CodeLanguage, Composer, ComposerEvent, ComposerFocus, ComposerLayout, ComposerMode, ComposerState, Depth, Device,
    DeviceKind, DeviceList, Emoji, EmojiGroup, EmojiGroupKind, EmojiPicker, Key, KeyPress, Look, MarkdownEvent,
    MentionPerson, Mentions, MessageComposer, MessageEvent, MessageFile, MessageFormat, MessageState, MessageStop,
    PickerEvent, PickerFocus, PickerState, Pointer, PointerKind, ReactionBar, ReactionChip, ReactionChips,
    ReactionEvent, ReactionState, ScheduleTime, Scheme, snapshot,
};

const THUMBS: &str = "\u{1F44D}";
const PARTY: &str = "\u{1F389}";

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn typed(s: &str) -> Vec<KeyPress> {
    s.chars().map(|c| key(Key::Char(c))).collect()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

fn groups() -> Vec<EmojiGroup> {
    vec![
        EmojiGroup::new(
            EmojiGroupKind::Smileys,
            (0..10).map(|k| Emoji::new(format!("{}", char::from_u32(0x1F600 + k).unwrap()), format!("face {k}"))),
        ),
        EmojiGroup::new(
            EmojiGroupKind::People,
            [
                Emoji::new(THUMBS, "thumbs up").keywords(["yes", "agree"]).tones(true),
                Emoji::new("\u{1F44B}", "waving hand").keywords(["hello"]).tones(true),
            ],
        ),
        EmojiGroup::new(
            EmojiGroupKind::Symbols,
            [
                Emoji::new(PARTY, "party popper").keywords(["done"]),
                Emoji::new("\u{1F3C6}", "trophy").keywords(["win", "done"]),
            ],
        ),
    ]
}

#[test]
fn an_emoji_in_a_skin_tone_is_its_modifier_after_it_and_two_columns_wide() {
    let e = Emoji::new(THUMBS, "thumbs up").tones(true);
    assert_eq!(e.in_tone(3), "\u{1F44D}\u{1F3FD}");
    assert_eq!(e.in_tone(0), THUMBS);
    assert_eq!(
        Emoji::new(PARTY, "party popper").in_tone(3),
        PARTY,
        "one that takes no tone keeps its own"
    );
    assert_eq!(sokkel_tui::text::width(&e.in_tone(5)), 2, "measured, never counted");
}

#[test]
fn the_search_finds_by_name_and_keyword_named_first_then_starting_with_it() {
    let look = look();
    let p = EmojiPicker::new(&look, groups());
    let names = |q: &str| p.found(q).iter().map(|e| e.name.clone()).collect::<Vec<_>>();
    assert_eq!(names("done"), ["party popper", "trophy"], "keywords count");
    assert_eq!(names("trophy"), ["trophy"]);
    assert_eq!(names("thumbs up"), ["thumbs up"], "every word must be held");
    assert!(names("whale").is_empty());
}

#[test]
fn the_picker_keys_go_from_the_search_into_the_grid_and_across_sections() {
    let look = look();
    let p = EmojiPicker::new(&look, groups());
    let mut st = PickerState::new("");
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 21));
    p.render(Rect::new(0, 0, 38, 21), &mut buf, &mut st);
    assert_eq!(p.handle(&mut st, key(Key::Down)), PickerEvent::Moved);
    assert_eq!(st.focus, PickerFocus::Cell);
    assert_eq!(st.cell, 0);
    // The second row of the smileys holds two; Down from its column 1 goes to the people's row.
    p.handle(&mut st, key(Key::Right));
    p.handle(&mut st, key(Key::Down));
    assert_eq!(st.cell, 9, "the short row's last");
    p.handle(&mut st, key(Key::Down));
    assert_eq!(st.cell, 11, "across into the next section, the same column or its last");
    assert_eq!(p.tip(&st).as_deref(), Some("waving hand"));
    p.handle(&mut st, key(Key::End));
    assert_eq!(st.cell, 13);
    p.handle(&mut st, key(Key::Right));
    assert_eq!(st.cell, 13, "it stops at the last");
    p.handle(&mut st, key(Key::Home));
    assert_eq!(p.handle(&mut st, key(Key::Up)), PickerEvent::Moved);
    assert_eq!(
        st.focus,
        PickerFocus::Search,
        "Up from the first row back to the search"
    );
}

#[test]
fn enter_in_the_search_picks_the_first_found_in_the_chosen_tone_and_escape_clears_then_closes() {
    let look = look();
    let p = EmojiPicker::new(&look, groups());
    let mut st = PickerState::new("");
    st.tone = 2;
    for k in typed("thumbs") {
        assert_eq!(p.handle(&mut st, k), PickerEvent::Searched);
    }
    assert_eq!(
        p.handle(&mut st, key(Key::Enter)),
        PickerEvent::Select {
            emoji: "\u{1F44D}\u{1F3FC}".into(),
            name: "thumbs up".into()
        }
    );
    assert_eq!(p.handle(&mut st, key(Key::Escape)), PickerEvent::Searched);
    assert_eq!(st.query, "");
    assert_eq!(p.handle(&mut st, key(Key::Escape)), PickerEvent::OpenChange(false));
}

#[test]
fn the_tone_choice_opens_in_the_head_and_a_choice_closes_it() {
    let look = look();
    let p = EmojiPicker::new(&look, groups());
    let mut st = PickerState::new("");
    p.handle(&mut st, key(Key::Tab));
    assert_eq!(st.focus, PickerFocus::ToneButton);
    p.handle(&mut st, key(Key::Enter));
    assert!(st.tone_open);
    assert_eq!(st.focus, PickerFocus::Tone(0), "focus starts on the chosen one");
    p.handle(&mut st, key(Key::Right));
    p.handle(&mut st, key(Key::Right));
    assert_eq!(p.tip(&st).as_deref(), Some("Skin tone, Medium-light"));
    assert_eq!(p.handle(&mut st, key(Key::Enter)), PickerEvent::Tone(2));
    assert!(!st.tone_open);
    assert_eq!(st.focus, PickerFocus::ToneButton);
}

#[test]
fn recent_keeps_the_newest_first_without_doubles_cut_to_the_limit() {
    let mut recent = vec![PARTY.to_string(), THUMBS.to_string()];
    EmojiPicker::remember(&mut recent, THUMBS, 24);
    assert_eq!(recent, [THUMBS, PARTY]);
    EmojiPicker::remember(&mut recent, "\u{1F3C6}", 2);
    assert_eq!(recent, ["\u{1F3C6}", THUMBS]);
}

#[test]
fn the_picker_draws_eight_cells_of_four_columns_and_the_heading_stays_at_the_top() {
    let look = look();
    let p = EmojiPicker::new(&look, groups()).recent([THUMBS]);
    let mut st = PickerState::new("");
    let mut buf = Buffer::empty(Rect::new(0, 0, 38, 21));
    p.render(Rect::new(0, 0, 38, 21), &mut buf, &mut st);
    assert!(row(&buf, 2).contains("Recent"));
    assert!(row(&buf, 4).contains("Smileys and emotion"));
    // Cells are four columns: an emoji every fourth column from the grid's start.
    let first = (0..38)
        .find(|&x| buf[(x, 5)].symbol().starts_with('\u{1F600}'))
        .unwrap();
    assert!(buf[(first + 4, 5)].symbol().starts_with('\u{1F601}'));
    assert!(
        !buf[(first + 1, 5)].symbol().starts_with(char::is_alphanumeric),
        "the emoji's second column"
    );
    // In a short box scrolled into the smileys' rows, their heading stays drawn on the top row.
    let mut buf = Buffer::empty(Rect::new(0, 0, 38, 10));
    st.scroll = 3;
    p.render(Rect::new(0, 0, 38, 10), &mut buf, &mut st);
    assert_eq!(st.scroll, 3);
    assert!(row(&buf, 2).contains("Smileys and emotion"));
    assert!(row(&buf, 3).contains('\u{1F608}'), "the second row of smileys under it");
}

#[test]
fn a_press_on_a_cell_picks_it() {
    let look = look();
    let p = EmojiPicker::new(&look, groups());
    let mut st = PickerState::new("");
    let mut buf = Buffer::empty(Rect::new(0, 0, 38, 21));
    p.render(Rect::new(0, 0, 38, 21), &mut buf, &mut st);
    let x = (0..38)
        .find(|&x| buf[(x, 3)].symbol().starts_with('\u{1F600}'))
        .unwrap();
    let ev = p.pointer(
        &mut st,
        Pointer {
            kind: PointerKind::Press,
            at: Position::new(x, 3),
        },
    );
    assert_eq!(
        ev,
        PickerEvent::Select {
            emoji: "\u{1F600}".into(),
            name: "face 0".into()
        }
    );
}

#[test]
fn the_reaction_bar_gives_a_reaction_and_its_more_button_opens_the_full_list() {
    let look = look();
    let bar = ReactionBar::new(&look)
        .picker(EmojiPicker::new(&look, groups()))
        .focused(true);
    let mut st = ReactionState::default();
    bar.handle(&mut st, key(Key::Right));
    assert_eq!(bar.tip(&st).as_deref(), Some("thumbs up"));
    assert_eq!(
        bar.handle(&mut st, key(Key::Enter)),
        ReactionEvent::React {
            emoji: THUMBS.into(),
            name: "thumbs up".into()
        }
    );
    bar.handle(&mut st, key(Key::End));
    assert_eq!(bar.tip(&st).as_deref(), Some("More reactions"));
    assert_eq!(bar.handle(&mut st, key(Key::Enter)), ReactionEvent::MoreOpened);
    // The keys go to the full list now.
    for k in typed("trophy") {
        bar.handle(&mut st, k);
    }
    assert_eq!(
        bar.handle(&mut st, key(Key::Enter)),
        ReactionEvent::React {
            emoji: "\u{1F3C6}".into(),
            name: "trophy".into()
        }
    );
    assert!(!st.more_open, "a pick closes it");
    bar.handle(&mut st, key(Key::Enter));
    assert_eq!(bar.handle(&mut st, key(Key::Escape)), ReactionEvent::MoreClosed);
}

#[test]
fn the_reaction_bar_is_four_columns_a_reaction_a_column_apart_and_scrolls_in_a_narrow_room() {
    let look = look();
    let bar = ReactionBar::new(&look).framed(false).focused(true);
    assert_eq!(bar.width(), 9 * 4 + 8);
    let mut st = ReactionState::default();
    for _ in 0..8 {
        bar.handle(&mut st, key(Key::Right));
    }
    let mut buf = Buffer::empty(Rect::new(0, 0, 20, 1));
    bar.render(Rect::new(0, 0, 20, 1), &mut buf, &mut st);
    assert!(
        st.buttons().iter().any(|(k, _)| *k == 8),
        "the focused one kept in view"
    );
    assert!(!st.buttons().iter().any(|(k, _)| *k == 0));
}

/// Whether a drawn cell's ink shows apart from its ground after [`Look::finish`]: reverse video
/// on the terminal's own colors, or two different colors.
fn shows(cell: &ratatui::buffer::Cell) -> bool {
    if cell.modifier.contains(ratatui::style::Modifier::REVERSED) {
        // Reverse video of the terminal's own two colors shows: they swap.
        cell.fg != cell.bg || cell.fg == Color::Reset
    } else {
        cell.fg != cell.bg || cell.fg == Color::Reset
    }
}

#[test]
fn a_given_reaction_is_drawn_pressed_and_in_sixteen_colors_its_wash_never_hides_its_ink() {
    let look = look().with_depth(Depth::Ansi16);
    let bar = ReactionBar::new(&look).framed(false).selected([THUMBS]);
    let mut st = ReactionState::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 50, 1));
    bar.render(Rect::new(0, 0, 50, 1), &mut buf, &mut st);
    assert_eq!(
        buf[(5, 0)].symbol(),
        look.glyphs().edge_start,
        "pressed: the ring as the edge in the pad"
    );
    // The pressed wash tells a state: reverse video (`colorDepth.ansi16.faintWash`).
    look.finish(&mut buf);
    for x in 0..50 {
        let cell = &buf[(x, 0)];
        let sym = cell.symbol();
        if sym.trim().is_empty() || sym.chars().any(|c| ('\u{2580}'..='\u{259f}').contains(&c)) {
            continue;
        }
        assert!(shows(cell), "{sym:?} at {x} vanishes into its ground");
    }
}

#[test]
fn chips_say_their_count_with_thousands_and_wrap() {
    let look = look();
    let chips = ReactionChips::new(
        &look,
        [
            ReactionChip::new("r1", THUMBS, "thumbs up", 1200).mine(true),
            ReactionChip::new("r2", PARTY, "party popper", 1),
        ],
    )
    .add_button(true)
    .focused(true);
    assert_eq!(chips.name(0).as_deref(), Some("thumbs up, 1,200"));
    assert_eq!(chips.name(2).as_deref(), Some("Add a reaction"));
    assert_eq!(chips.height(80), 1);
    assert_eq!(chips.height(10), 3);
    let mut st = ChipsState::default();
    assert_eq!(chips.handle(&mut st, key(Key::Enter)), ChipsEvent::Toggle("r1".into()));
    chips.handle(&mut st, key(Key::End));
    chips.handle(&mut st, key(Key::Right));
    chips.handle(&mut st, key(Key::Right));
    assert_eq!(chips.handle(&mut st, key(Key::Enter)), ChipsEvent::Add);
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 1));
    chips.render(Rect::new(0, 0, 40, 1), &mut buf, &mut st);
    assert!(row(&buf, 0).contains("1,200"));
}

#[test]
fn the_add_button_opens_the_bar_and_a_reaction_closes_it() {
    let look = look();
    let chips = ReactionChips::new(&look, [ReactionChip::new("r1", THUMBS, "thumbs up", 2)])
        .bar(ReactionBar::new(&look))
        .focused(true);
    let mut st = ChipsState::default();
    chips.handle(&mut st, key(Key::Right));
    assert_eq!(chips.handle(&mut st, key(Key::Enter)), ChipsEvent::BarOpened);
    assert!(matches!(
        chips.handle(&mut st, key(Key::Enter)),
        ChipsEvent::React { .. }
    ));
    assert!(!st.bar_open);
    chips.handle(&mut st, key(Key::Enter));
    assert_eq!(chips.handle(&mut st, key(Key::Escape)), ChipsEvent::BarClosed);
}

#[test]
fn the_composer_sends_with_enter_only_while_ready() {
    let look = look();
    let c = Composer::new(&look).focused(true);
    let mut st = ComposerState::new("");
    assert_eq!(
        c.handle(&mut st, key(Key::Enter)),
        ComposerEvent::Ignored,
        "nothing written"
    );
    for k in typed("Is harbor up?") {
        c.handle(&mut st, k);
    }
    assert_eq!(
        c.handle(&mut st, key(Key::Enter)),
        ComposerEvent::Send("Is harbor up?".into())
    );
    let uploading = Composer::new(&look).attachments([Attachment::new("a", "orders.csv").uploading(Some(0.4))]);
    assert!(!uploading.ready(&st), "a file uploading");
    assert_eq!(uploading.send_words(), "Waiting for files to upload");
    let busy = Composer::new(&look).busy(true).stop(true);
    st.focus = ComposerFocus::Send;
    assert_eq!(busy.handle(&mut st, key(Key::Enter)), ComposerEvent::Stop);
}

#[test]
fn the_line_feed_breaks_the_line_and_the_text_grows() {
    let look = look();
    let c = Composer::new(&look);
    let mut st = ComposerState::new("first");
    let one = c.height(40, &st);
    assert_eq!(
        c.handle(&mut st, KeyPress::ctrl(Key::Char('j'))),
        ComposerEvent::ValueChange
    );
    c.handle(&mut st, key(Key::Char('x')));
    assert_eq!(st.value(), "first\nx");
    assert_eq!(c.height(40, &st), one + 1);
    st.set_value("word ".repeat(40));
    assert!(c.height(40, &st) <= 2 + 13 + 1, "the text stops growing at 13 rows");
}

#[test]
fn backspace_takes_an_emoji_whole() {
    let look = look();
    let c = Composer::new(&look);
    let mut st = ComposerState::new("ok \u{1F44D}\u{1F3FD}");
    c.handle(&mut st, key(Key::Backspace));
    assert_eq!(st.value(), "ok ");
}

#[test]
fn an_inline_composer_is_a_pill_until_its_text_needs_a_line() {
    let look = look();
    let c = Composer::new(&look).layout(ComposerLayout::Inline).attach(true);
    let mut st = ComposerState::new("short");
    assert_eq!(c.height(60, &st), 3);
    st.set_value("a much longer question about nightly-export and its failed runs");
    assert!(c.height(60, &st) > 3);
    let files = Composer::new(&look)
        .layout(ComposerLayout::Inline)
        .attachments([Attachment::new("a", "orders.csv")]);
    assert!(files.height(60, &ComposerState::new("")) > 3, "a file opens it");
}

#[test]
fn tab_moves_through_files_text_attach_and_send_then_hands_on() {
    let look = look();
    let c = Composer::new(&look)
        .attach(true)
        .attachments([Attachment::new("a", "orders.csv").detail("4 KB")])
        .focused(true);
    let mut st = ComposerState::new("hi");
    c.handle(&mut st, key(Key::BackTab));
    assert_eq!(st.focus, ComposerFocus::File(0));
    assert_eq!(c.tip(&st).as_deref(), Some("Remove orders.csv  4 KB"));
    assert_eq!(c.handle(&mut st, key(Key::Delete)), ComposerEvent::Remove("a".into()));
    c.handle(&mut st, key(Key::Tab));
    c.handle(&mut st, key(Key::Tab));
    assert_eq!(st.focus, ComposerFocus::Attach);
    assert_eq!(c.handle(&mut st, key(Key::Enter)), ComposerEvent::Attach);
    c.handle(&mut st, key(Key::Tab));
    assert_eq!(st.focus, ComposerFocus::Send);
    assert_eq!(
        c.handle(&mut st, key(Key::Tab)),
        ComposerEvent::Ignored,
        "past the last"
    );
}

#[test]
fn the_composer_draws_its_box_its_text_and_its_caret() {
    let look = look();
    let c = Composer::new(&look).attach(true).focused(true);
    let mut st = ComposerState::new("Is harbor up?");
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 5));
    c.render(Rect::new(0, 0, 40, 5), &mut buf, &mut st);
    assert!(row(&buf, 0).starts_with('\u{256D}'), "rounded by radius-composer");
    assert!(row(&buf, 1).contains("Is harbor up?"));
    assert!(row(&buf, 2).contains(look.glyphs().arrow_up));
    assert_eq!(st.cursor_position(), Some(Position::new(2 + 13, 1)));
}

fn message() -> (Look, MessageState) {
    (look(), MessageState::new(""))
}

#[test]
fn the_message_composer_sends_what_is_written_and_not_blank() {
    let (look, mut st) = message();
    let m = MessageComposer::new(&look).focused(true);
    assert_eq!(m.handle(&mut st, key(Key::Enter)), MessageEvent::Ignored);
    for k in typed("  ") {
        m.handle(&mut st, k);
    }
    assert_eq!(m.handle(&mut st, key(Key::Enter)), MessageEvent::Ignored, "only spaces");
    for k in typed("ok") {
        m.handle(&mut st, k);
    }
    assert_eq!(
        m.handle(&mut st, key(Key::Enter)),
        MessageEvent::Send("  ok".into(), Vec::new())
    );
}

#[test]
fn a_format_puts_its_marks_in_at_the_caret() {
    let (look, mut st) = message();
    let m = MessageComposer::new(&look).focused(true);
    st.set_value("ship it");
    st.focus = MessageStop::Format(MessageFormat::Bold);
    assert_eq!(m.handle(&mut st, key(Key::Enter)), MessageEvent::ValueChange);
    assert_eq!(st.value(), "ship it****");
    assert_eq!(st.focus, MessageStop::Text, "back to the text, to type in them");
    m.handle(&mut st, key(Key::Char('x')));
    assert_eq!(st.value(), "ship it**x**");
    st.set_value("one\ntwo");
    st.focus = MessageStop::Format(MessageFormat::Bullets);
    m.handle(&mut st, key(Key::Enter));
    assert_eq!(st.value(), "one\n- two", "a list's mark at the line's start");
}

#[test]
fn the_code_block_asks_for_its_language_and_fences_it() {
    let (look, mut st) = message();
    let m = MessageComposer::new(&look)
        .code_languages([CodeLanguage::new("rust", "Rust")])
        .focused(true);
    st.set_value("see");
    st.focus = MessageStop::Format(MessageFormat::CodeBlock);
    assert!(matches!(m.handle(&mut st, key(Key::Enter)), MessageEvent::Opened(_)));
    m.handle(&mut st, key(Key::Down));
    assert_eq!(m.handle(&mut st, key(Key::Enter)), MessageEvent::ValueChange);
    assert_eq!(st.value(), "see\n```rust\n\n```");
    assert!(st.open.is_none());
}

#[test]
fn the_schedule_menu_hands_on_the_time_chosen() {
    let (look, mut st) = message();
    let m = MessageComposer::new(&look)
        .schedule([ScheduleTime::new("t1", "Tomorrow at 9:00")])
        .send_later(true)
        .focused(true);
    st.set_value("later");
    st.focus = MessageStop::Chevron;
    assert!(matches!(m.handle(&mut st, key(Key::Enter)), MessageEvent::Opened(_)));
    assert_eq!(m.handle(&mut st, key(Key::Enter)), MessageEvent::Schedule("t1".into()));
}

#[test]
fn previewing_shuts_the_formats_and_draws_the_draft_as_markdown() {
    let (look, mut st) = message();
    let m = MessageComposer::new(&look).focused(true);
    st.set_value("**bold** words");
    st.mode = ComposerMode::Preview;
    st.focus = MessageStop::Format(MessageFormat::Bold);
    assert_eq!(m.handle(&mut st, key(Key::Enter)), MessageEvent::Ignored);
    let mut buf = Buffer::empty(Rect::new(0, 0, 70, 6));
    m.render(Rect::new(0, 0, 70, 6), &mut buf, &mut st);
    assert!(row(&buf, 2).contains("bold words"), "{}", row(&buf, 2));
    assert!(!row(&buf, 2).contains("**"), "the marks are read, not shown");
    let at = row(&buf, 2).find("bold").unwrap() as u16;
    assert!(buf[(at, 2)].modifier.contains(Modifier::BOLD), "strong is bold");
    assert!(row(&buf, 1).contains("Write"), "Write and Preview from 53 columns");
}

fn people() -> Vec<MentionPerson> {
    vec![
        MentionPerson::new("u1", "ada lovelace", "ada"),
        MentionPerson::new("u2", "grace hopper", "grace"),
    ]
}

/// The composer drawn at `w` columns, as tall as it asks: the buffer.
fn drawn(m: &MessageComposer, st: &mut MessageState, w: u16) -> Buffer {
    let h = m.height(w, st);
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    m.render(Rect::new(0, 0, w, h), &mut buf, st);
    buf
}

#[test]
fn write_and_preview_switch_and_nothing_is_typed_while_previewing() {
    let (look, mut st) = message();
    let m = MessageComposer::new(&look)
        .emoji_picker(EmojiPicker::new(&look, groups()))
        .mentions(Mentions::list(people()))
        .focused(true);
    st.set_value("# Harbor");
    drawn(&m, &mut st, 70);
    st.focus = MessageStop::Preview;
    assert_eq!(
        m.handle(&mut st, key(Key::Enter)),
        MessageEvent::Mode(ComposerMode::Preview)
    );
    let buf = drawn(&m, &mut st, 70);
    assert!(row(&buf, 2).contains("Harbor") && !row(&buf, 2).contains('#'));
    // Nothing is typed, pasted or put in; Enter does not send.
    st.focus = MessageStop::Text;
    for k in typed("xy") {
        m.handle(&mut st, k);
    }
    assert_eq!(m.paste(&mut st, "more"), MessageEvent::Ignored);
    assert_eq!(m.handle(&mut st, key(Key::Enter)), MessageEvent::Ignored);
    assert_eq!(st.value(), "# Harbor");
    // The emoji picker and the composer's own mention are shut, as the formats are.
    let stops: Vec<MessageStop> = st.stops().iter().map(|(s, _)| *s).collect();
    assert!(stops.contains(&MessageStop::Emoji));
    st.focus = MessageStop::Emoji;
    assert_eq!(m.handle(&mut st, key(Key::Enter)), MessageEvent::Ignored);
    st.focus = MessageStop::Mention;
    assert_eq!(m.handle(&mut st, key(Key::Enter)), MessageEvent::Ignored);
    assert_eq!(st.value(), "# Harbor");
    // Write goes back to the text.
    st.focus = MessageStop::Write;
    assert_eq!(
        m.handle(&mut st, key(Key::Enter)),
        MessageEvent::Mode(ComposerMode::Write)
    );
    let buf = drawn(&m, &mut st, 70);
    assert!(row(&buf, 2).contains("# Harbor"), "the text as typed again");
    // Hiding the toolbar while previewing goes back to the text too.
    st.mode = ComposerMode::Preview;
    st.focus = MessageStop::TextStyle;
    assert_eq!(m.handle(&mut st, key(Key::Enter)), MessageEvent::Formatting(false));
    assert_eq!(st.mode, ComposerMode::Write);
}

#[test]
fn an_empty_draft_previews_its_words() {
    let (look, mut st) = message();
    let m = MessageComposer::new(&look).focused(true);
    st.set_value("   ");
    st.mode = ComposerMode::Preview;
    let buf = drawn(&m, &mut st, 70);
    assert!(row(&buf, 2).contains("Nothing to preview"));
    let at = row(&buf, 2).find("Nothing").unwrap() as u16;
    assert_eq!(buf[(at, 2)].fg, look.terminal(look.color("muted-foreground")));
    let mut words = sokkel_tui::MessageWords::default();
    assert_eq!(
        words.by_id("messageComposer.nothingToPreview"),
        Some("Nothing to preview")
    );
    assert_eq!(words.by_id("messageComposer.format.codeBlock"), Some("Code block"));
    words.nothing_to_preview = "Ingenting".into();
    let m = MessageComposer::new(&look).words(words);
    let buf = drawn(&m, &mut st, 70);
    assert!(row(&buf, 2).contains("Ingenting"));
}

#[test]
fn the_preview_draws_a_heading_a_list_a_code_block_and_a_mention() {
    let (look, mut st) = message();
    let m = MessageComposer::new(&look)
        .mentions(Mentions::list(people()))
        .focused(true);
    st.set_value("## Nightly export\n\n- harbor\n- juniper\n\n```rust\nfn main() {}\n```\n\nThanks @grace");
    st.mode = ComposerMode::Preview;
    let buf = drawn(&m, &mut st, 70);
    let text = snapshot::text(&buf);
    let find = |s: &str| -> (u16, u16) {
        text.lines()
            .enumerate()
            .find_map(|(y, l)| l.find(s).map(|x| (l[..x].chars().count() as u16, y as u16)))
            .unwrap_or_else(|| panic!("{s} in\n{text}"))
    };
    let (hx, hy) = find("Nightly export");
    assert!(!row(&buf, hy).contains("##"), "the heading's marks read");
    assert!(buf[(hx, hy)].modifier.contains(Modifier::BOLD), "a heading's role");
    let (_, ly) = find("harbor");
    assert!(!row(&buf, ly).contains("- "), "the list's marker is the bullet glyph");
    assert!(row(&buf, ly).contains(look.glyphs().bullet));
    let (_, cy) = find("fn main");
    assert!(
        text.lines().nth(cy as usize - 1).unwrap().contains("rust"),
        "the fence names its language"
    );
    assert!(!text.contains("```"));
    let (mx, my) = find("@grace");
    let field = buf[(2, 2)].bg;
    assert_ne!(buf[(mx, my)].bg, field, "the mention a chip on its own ground");
    assert!(
        m.height(70, &st) > 2 + 1 + 1 + 1,
        "the preview as tall as the markdown asks"
    );
}

#[test]
fn a_tall_preview_stops_at_384_px_and_scrolls() {
    let (look, mut st) = message();
    let m = MessageComposer::new(&look).focused(true);
    let lines: Vec<String> = (1..=40).map(|k| format!("{k}. step {k}")).collect();
    st.set_value(lines.join("\n"));
    st.mode = ComposerMode::Preview;
    st.focus = MessageStop::Text;
    assert_eq!(m.height(70, &st), 2 + 1 + 21 + 1, "21 rows of preview at most");
    let buf = drawn(&m, &mut st, 70);
    assert!(row(&buf, 2).contains("step 1"));
    assert!(!snapshot::text(&buf).contains("step 40"));
    assert_eq!(m.handle(&mut st, key(Key::Down)), MessageEvent::Moved);
    assert_eq!(st.preview.top, 1);
    let buf = drawn(&m, &mut st, 70);
    assert!(row(&buf, 2).contains("step 2"));
    m.handle(&mut st, key(Key::End));
    let buf = drawn(&m, &mut st, 70);
    assert!(row(&buf, 2 + 20).contains("step 40"), "End reaches the last item");
    m.handle(&mut st, key(Key::Home));
    assert_eq!(st.preview.top, 0);
    // The wheel scrolls it too.
    let at = Position::new(5, 5);
    m.pointer(
        &mut st,
        Rect::new(0, 0, 70, 30),
        Pointer {
            kind: PointerKind::ScrollDown,
            at,
        },
    );
    assert_eq!(st.preview.top, 3);
    // Write and back opens the preview at its top.
    st.focus = MessageStop::Write;
    m.handle(&mut st, key(Key::Enter));
    st.focus = MessageStop::Preview;
    m.handle(&mut st, key(Key::Enter));
    assert_eq!(st.preview.top, 0);
}

#[test]
fn tab_steps_through_the_previews_copy_and_enter_copies() {
    let (look, mut st) = message();
    let m = MessageComposer::new(&look).focused(true);
    st.set_value("```sql\nselect 1;\n```");
    st.mode = ComposerMode::Preview;
    st.focus = MessageStop::Text;
    drawn(&m, &mut st, 70);
    assert_eq!(m.handle(&mut st, key(Key::Tab)), MessageEvent::Moved);
    assert_eq!(st.focus, MessageStop::Text);
    assert_eq!(st.preview.focus, Some(0));
    assert_eq!(m.tip(&st).as_deref(), Some("Copy"));
    assert_eq!(
        m.handle(&mut st, key(Key::Enter)),
        MessageEvent::Preview(MarkdownEvent::Copy("select 1;".into()))
    );
    assert_eq!(m.handle(&mut st, key(Key::Tab)), MessageEvent::Moved);
    assert_ne!(
        st.focus,
        MessageStop::Text,
        "past the preview's last stop, on to the row"
    );
    assert_eq!(st.preview.focus, None);
}

#[test]
fn a_narrow_message_composer_puts_what_does_not_fit_behind_more() {
    let (look, mut st) = message();
    let m = MessageComposer::new(&look);
    let mut buf = Buffer::empty(Rect::new(0, 0, 30, 6));
    m.render(Rect::new(0, 0, 30, 6), &mut buf, &mut st);
    let stops: Vec<MessageStop> = st.stops().iter().map(|(s, _)| *s).collect();
    assert!(stops.contains(&MessageStop::MoreFormatting));
    assert!(
        stops.contains(&MessageStop::PreviewAction),
        "narrow: the one Preview action"
    );
    assert!(!stops.contains(&MessageStop::Format(MessageFormat::CodeBlock)));
}

fn call(look: &Look) -> CallBar<'_> {
    CallBar::new(look)
        .microphone(false)
        .microphones([DeviceList::new(
            "mics",
            "Microphone",
            [Device::new("m1", "Built-in"), Device::new("m2", "Headset")],
        )
        .selected("m1")])
        .camera(true)
        .share(false)
        .hand(false)
        .more([CallBarItem::new("captions", "Captions")])
        .leave(true)
        .shortcuts(true)
        .focused(true)
}

#[test]
fn ctrl_d_and_ctrl_e_answer_anywhere_with_shortcuts_bound() {
    let look = look();
    let bar = call(&look);
    assert_eq!(bar.shortcut(KeyPress::ctrl(Key::Char('d'))), CallEvent::Muted(true));
    assert_eq!(
        bar.shortcut(KeyPress::ctrl(Key::Char('e'))),
        CallEvent::CameraOff(false)
    );
    assert_eq!(bar.shortcut(key(Key::Char('d'))), CallEvent::Ignored);
    assert_eq!(bar.bindings().len(), 2);
    let st = CallBarState::default();
    assert_eq!(bar.tip(&st).as_deref(), Some("Mute  Ctrl D"));
}

#[test]
fn the_call_bar_moves_presses_and_chooses_a_device() {
    let look = look();
    let bar = call(&look);
    let mut st = CallBarState::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 100, 3));
    bar.render(Rect::new(0, 0, 100, 3), &mut buf, &mut st);
    assert_eq!(bar.handle(&mut st, key(Key::Enter)), CallEvent::Muted(true));
    bar.handle(&mut st, key(Key::Right));
    assert_eq!(st.focus, CallControl::MicrophoneDevices);
    assert!(matches!(bar.handle(&mut st, key(Key::Enter)), CallEvent::Opened(_)));
    bar.handle(&mut st, key(Key::Down));
    assert_eq!(
        bar.handle(&mut st, key(Key::Enter)),
        CallEvent::Device {
            kind: DeviceKind::Microphone,
            list: "mics".into(),
            device: "m2".into()
        }
    );
    assert_eq!(bar.handle(&mut st, key(Key::Escape)), CallEvent::Closed);
    assert_eq!(st.focus, CallControl::MicrophoneDevices, "focus back on what opened it");
    bar.handle(&mut st, key(Key::End));
    assert_eq!(bar.handle(&mut st, key(Key::Enter)), CallEvent::Leave);
    assert!(row(&buf, 1).contains("Leave"), "a pill with its words in a wide room");
}

#[test]
fn in_a_narrow_room_share_and_hand_move_into_more() {
    let look = look();
    let bar = call(&look);
    let mut st = CallBarState::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 44, 3));
    bar.render(Rect::new(0, 0, 44, 3), &mut buf, &mut st);
    let cs: Vec<CallControl> = st.controls().iter().map(|(c, _)| *c).collect();
    assert_eq!(
        cs,
        [
            CallControl::Microphone,
            CallControl::Camera,
            CallControl::More,
            CallControl::Leave
        ]
    );
    assert!(!row(&buf, 1).contains("Leave"), "Leave its glyph alone");
    st.focus = CallControl::More;
    bar.handle(&mut st, key(Key::Enter));
    // Microphone (a submenu), Share screen, Raise hand, a separator, Captions.
    bar.handle(&mut st, key(Key::Down));
    assert_eq!(bar.handle(&mut st, key(Key::Enter)), CallEvent::Sharing(true));
}

#[test]
fn the_tray_opens_over_the_controls_and_gives_reactions() {
    let look = look();
    let bar = call(&look).reactions(ReactionBar::new(&look));
    let mut st = CallBarState::default();
    st.focus = CallControl::Reactions;
    let closed = bar.height(&st);
    assert!(matches!(bar.handle(&mut st, key(Key::Enter)), CallEvent::Opened(_)));
    assert_eq!(bar.height(&st), closed + 1);
    assert!(matches!(bar.handle(&mut st, key(Key::Enter)), CallEvent::React { .. }));
    assert_eq!(bar.handle(&mut st, key(Key::Escape)), CallEvent::Closed);
}

#[test]
fn a_muted_microphone_in_sixteen_colors_keeps_its_glyph_legible() {
    let look = look().with_depth(Depth::Ansi16);
    let bar = CallBar::new(&look).microphone(true);
    let mut st = CallBarState::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 3));
    bar.render(Rect::new(0, 0, 80, 3), &mut buf, &mut st);
    let r = st.controls()[0].1;
    look.finish(&mut buf);
    let cell = &buf[(r.x + 1, r.y)];
    assert_eq!(cell.symbol(), look.glyphs().microphone_off);
    assert!(shows(cell), "the struck microphone reads on its state's wash");
    // `critical/15` is a faint wash that tells a state (the microphone turned off): reverse video
    // on the terminal's own colors (`colorDepth.ansi16.faintWash`).
    assert!(cell.modifier.contains(ratatui::style::Modifier::REVERSED));
    assert_eq!(cell.fg, Color::Reset);
}

#[test]
fn a_tile_is_sixteen_by_nine_in_cells_with_its_name_at_the_foot() {
    let look = look();
    assert_eq!(CallTile::height(32), 9);
    assert_eq!(CallTile::height(64), 18);
    let tile = CallTile::new(&look, "grace hopper").muted(true).hand_raised(true);
    assert_eq!(tile.initials(), "GH");
    assert_eq!(tile.words_said(), "grace hopper, Muted, Hand raised");
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 17));
    (&tile).render(Rect::new(0, 0, 60, 17), &mut buf);
    let foot = row(&buf, 16);
    assert!(foot.contains("grace hopper"));
    assert!(foot.contains(look.glyphs().microphone_off) && foot.contains(look.glyphs().hand));
    assert!(snapshot::text(&buf).contains("GH"));
}

#[test]
fn with_video_the_tile_leaves_the_picture_to_the_app() {
    let look = look();
    let tile = CallTile::new(&look, "linus").video(true);
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 11));
    buf[(10, 3)].set_symbol("v");
    (&tile).render(Rect::new(0, 0, 40, 11), &mut buf);
    assert_eq!(buf[(10, 3)].symbol(), "v", "the app's picture stays");
    assert!(row(&buf, 10).contains("linus"));
}

#[test]
fn an_uploading_file_says_its_share_apart_by_the_glyph_sets_dot() {
    let st = {
        let mut st = ComposerState::new("");
        st.focus = ComposerFocus::File(0);
        st
    };
    let files = [Attachment::new("a", "orders.csv").uploading(Some(0.4))];
    let unicode = look();
    let tip = Composer::new(&unicode)
        .focused(true)
        .attachments(files.clone())
        .tip(&st);
    assert_eq!(tip.as_deref(), Some("Cancel upload orders.csv  Uploading \u{b7} 40%"));
    let ascii = look().with_charset(Charset::Ascii);
    let tip = Composer::new(&ascii).focused(true).attachments(files).tip(&st);
    assert_eq!(tip.as_deref(), Some("Cancel upload orders.csv  Uploading . 40%"));
}

#[test]
fn attach_asks_for_the_picker_and_holds_the_files_until_send() {
    let (look, mut st) = message();
    let m = MessageComposer::new(&look).attach_files(true).focused(true);
    st.focus = MessageStop::Add;
    assert_eq!(m.handle(&mut st, key(Key::Enter)), MessageEvent::PickFiles);
    // Send is open with files alone.
    st.focus = MessageStop::Text;
    assert_eq!(m.handle(&mut st, key(Key::Enter)), MessageEvent::Ignored, "nothing yet");
    st.add_files([
        MessageFile::new("harbor.png", 24 * 1024),
        MessageFile::new("nightly-export.log", 512),
    ]);
    assert_eq!(st.files()[0].detail(), "PNG, 24 KB");
    assert_eq!(st.files()[1].detail(), "LOG, 512 B");
    assert_eq!(MessageFile::new("README", 3 * 1024 * 1024 / 2).detail(), "1.5 MB");
    let area = Rect::new(0, 0, 70, m.height(70, &st));
    let mut buf = Buffer::empty(area);
    m.render(area, &mut buf, &mut st);
    // The toolbar, the text, then a row a file between the text and the row.
    assert!(row(&buf, 3).contains("harbor.png") && row(&buf, 3).contains("PNG, 24 KB"));
    assert!(row(&buf, 4).contains("nightly-export.log"));
    let stops: Vec<MessageStop> = st.stops().iter().map(|(s, _)| *s).collect();
    let text = stops.iter().position(|s| *s == MessageStop::Text).unwrap();
    assert_eq!(
        stops[text + 1],
        MessageStop::File(0),
        "Tab from the text reaches the files"
    );
    assert_eq!(stops[text + 2], MessageStop::File(1));
    // The send arrow is on primary with files held.
    let send = st.stops().iter().find(|(s, _)| *s == MessageStop::Send).unwrap().1;
    let primary = look.terminal(look.paint("message-composer.base.rest.send", "ground").unwrap());
    assert_eq!(buf[(send.x + 1, send.y)].bg, primary);
    // A file's remove says its name, and lets it go.
    st.focus = MessageStop::File(1);
    assert_eq!(m.tip(&st).as_deref(), Some("Remove nightly-export.log"));
    assert_eq!(
        m.handle(&mut st, key(Key::Delete)),
        MessageEvent::Files(vec![MessageFile::new("harbor.png", 24 * 1024)])
    );
    assert_eq!(st.focus, MessageStop::File(0));
    st.focus = MessageStop::Text;
    assert_eq!(
        m.handle(&mut st, key(Key::Enter)),
        MessageEvent::Send(String::new(), vec![MessageFile::new("harbor.png", 24 * 1024)])
    );
    assert!(st.files().is_empty(), "sent files are let go");
}

#[test]
fn a_paste_of_paths_holds_the_files_and_other_words_are_typed() {
    let (look, mut st) = message();
    let dir = std::env::temp_dir().join(format!("sokkel-tui-paste-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let a = dir.join("sync inventory.csv");
    std::fs::write(&a, b"sku,count\n").unwrap();
    let escaped = a.to_string_lossy().replace(' ', "\\ ");
    let m = MessageComposer::new(&look).attach_files(true).focused(true);
    let ev = m.paste(&mut st, &format!("{escaped} "));
    let MessageEvent::Files(files) = ev else {
        panic!("{ev:?}")
    };
    assert_eq!(files[0].name, "sync inventory.csv");
    assert_eq!(files[0].size, 10);
    assert_eq!(st.value(), "", "not typed");
    // Quoted and with file://, held too; a path that is not a file is typed.
    let quoted = format!("'file://{}'", a.to_string_lossy());
    assert!(matches!(m.paste(&mut st, &quoted), MessageEvent::Files(_)));
    assert_eq!(st.files().len(), 2);
    assert_eq!(m.paste(&mut st, "/no/such/file.txt"), MessageEvent::ValueChange);
    assert_eq!(st.value(), "/no/such/file.txt");
    // Without attach a path is words.
    let plain = MessageComposer::new(&look).focused(true);
    let mut st2 = MessageState::new("");
    assert_eq!(plain.paste(&mut st2, &escaped), MessageEvent::ValueChange);
    std::fs::remove_dir_all(&dir).ok();
}

/// A directory of its own under the system's temporary one, holding `names` as small files.
fn dropped(names: &[&str]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sokkel-tui-composer-{}-{}", std::process::id(), names.len()));
    std::fs::create_dir_all(&dir).unwrap();
    for n in names {
        std::fs::write(dir.join(n), b"tidevann").unwrap();
    }
    dir
}

#[test]
fn a_pasted_path_list_is_the_drop_taken_or_refused_by_accept() {
    let look = look();
    let dir = dropped(&["harbor runs.csv", "dock.mp4"]);
    let csv = dir.join("harbor runs.csv");
    let mp4 = dir.join("dock.mp4");
    let paste = format!("'{}' {}", csv.display(), mp4.display());
    let c = Composer::new(&look)
        .attach(true)
        .accept(".csv,text/plain")
        .focused(true);
    let mut st = ComposerState::new("");
    st.focus = ComposerFocus::Send;
    match c.paste(&mut st, &paste) {
        ComposerEvent::Files { taken, refused } => {
            assert_eq!(taken.len(), 1);
            assert_eq!(taken[0].name, "harbor runs.csv");
            assert_eq!(refused.len(), 1);
            assert_eq!(refused[0].name, "dock.mp4");
            let chip = Attachment::from_file(&refused[0]);
            assert_eq!(chip.kind, sokkel_tui::AttachmentKind::Video);
            assert_eq!(chip.detail.as_deref(), Some("MP4, 8 B"));
        }
        other => panic!("not the drop: {other:?}"),
    }
    assert_eq!(st.value(), "", "never typed");
    // Without attach, or with a path that is not there, it is text.
    st.focus = ComposerFocus::Text;
    let plain = Composer::new(&look);
    assert_eq!(plain.paste(&mut st, &paste), ComposerEvent::ValueChange);
    let mut st = ComposerState::new("");
    let missing = format!("{} {}/nowhere.csv", csv.display(), dir.display());
    assert_eq!(c.paste(&mut st, &missing), ComposerEvent::ValueChange);
    assert!(st.value().contains("nowhere.csv"));
}

#[test]
fn accept_reads_names_and_the_types_they_say() {
    use sokkel_tui::composer::accepts;
    assert!(accepts("a.CSV", ".csv"));
    assert!(accepts("a.png", "image/*"));
    assert!(accepts("a.log", "text/plain"));
    assert!(!accepts("a.mp4", "image/*, .csv"));
    assert!(!accepts("notes", "text/*"));
    assert!(accepts("anything", ""));
}

#[test]
fn attach_says_the_drop_where_the_web_draws_its_overlay() {
    let look = look();
    let c = Composer::new(&look).attach(true).focused(true);
    let mut st = ComposerState::new("");
    st.focus = ComposerFocus::Attach;
    assert_eq!(c.tip(&st).as_deref(), Some("Attach files  Drop files to attach them"));
}

#[test]
fn the_microphone_starts_finishes_and_cancels_the_apps_dictation() {
    use sokkel_tui::{Dictation, DictationProblem};
    let look = look();
    let idle = Composer::new(&look)
        .attach(true)
        .tools(6)
        .dictation(Dictation::idle())
        .focused(true);
    let mut st = ComposerState::new("Rerun");
    for _ in 0..3 {
        idle.handle(&mut st, key(Key::Tab));
    }
    assert_eq!(st.focus, ComposerFocus::Dictate, "after the tools, before Send");
    assert_eq!(idle.tip(&st).as_deref(), Some("Dictate"));
    assert_eq!(idle.handle(&mut st, key(Key::Enter)), ComposerEvent::Dictate);
    assert!(idle.ready(&st));

    let hearing = Composer::new(&look)
        .attach(true)
        .tools(6)
        .dictation(Dictation::recording(7).levels([0.1, 0.5, 1.0]))
        .focused(true);
    assert!(!hearing.ready(&st), "Send waits while it hears");
    assert_eq!(hearing.tip(&st).as_deref(), Some("Finish dictating"));
    assert_eq!(hearing.handle(&mut st, key(Key::Enter)), ComposerEvent::FinishDictating);
    st.focus = ComposerFocus::Attach;
    assert_eq!(hearing.tip(&st).as_deref(), Some("Cancel dictation"));
    assert_eq!(hearing.handle(&mut st, key(Key::Enter)), ComposerEvent::CancelDictation);
    st.focus = ComposerFocus::Text;
    assert_eq!(
        hearing.handle(&mut st, key(Key::Escape)),
        ComposerEvent::CancelDictation
    );
    st.focus = ComposerFocus::Attach;
    hearing.handle(&mut st, key(Key::Tab));
    assert_eq!(st.focus, ComposerFocus::Dictate, "the tools give way to the strip");

    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 4));
    hearing.render(Rect::new(0, 0, 40, 4), &mut buf, &mut st);
    let controls = row(&buf, 2);
    assert!(controls.contains(look.glyphs().status_dot), "{controls}");
    assert!(controls.contains("0:07"), "{controls}");
    let spark = look.glyphs().spark;
    assert!(
        controls.contains(&format!("{}{}{}", spark[1], spark[4], spark[7])),
        "{controls}"
    );
    assert!(controls.contains(look.glyphs().check));

    let heard = Composer::new(&look).dictation(Dictation::recording(65).heard("rerun send-digest after rebuild-index"));
    let mut buf = Buffer::empty(Rect::new(0, 0, 44, 4));
    heard.render(Rect::new(0, 0, 44, 4), &mut buf, &mut st);
    let controls = row(&buf, 2);
    assert!(
        controls.contains("rebuild-index 1:05"),
        "the latest words kept: {controls}"
    );

    let failed = Composer::new(&look)
        .layout(ComposerLayout::Inline)
        .dictation(Dictation::failed(DictationProblem::Missing));
    let mut st = ComposerState::new("");
    assert_eq!(
        failed.height(40, &st),
        5,
        "a failure opens the pill, on a row of its own"
    );
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 5));
    failed.render(Rect::new(0, 0, 40, 5), &mut buf, &mut st);
    assert!(row(&buf, 2).contains("! No microphone was found."), "{}", row(&buf, 2));
    assert_eq!(failed.handle(&mut st, key(Key::Escape)), ComposerEvent::CancelDictation);
}

#[test]
fn what_was_heard_goes_in_at_the_caret_a_space_from_its_words() {
    let mut st = ComposerState::new("Rerun");
    assert!(st.insert_transcript("  send-digest "));
    assert_eq!(st.value(), "Rerun send-digest");
    let mut st = ComposerState::new("before after");
    let look = look();
    let c = Composer::new(&look);
    for _ in 0..6 {
        c.handle(&mut st, key(Key::Left));
    }
    st.insert_transcript("the middle");
    assert_eq!(st.value(), "before the middle after");
    assert_eq!(st.cursor(), "before the middle".len());
    assert!(!st.insert_transcript("   "));
}

#[test]
fn a_video_plays_in_its_dialog_with_the_room_for_the_apps_picture() {
    let look = look();
    let c = Composer::new(&look)
        .attachments([Attachment::new("v", "dock.mp4")
            .kind(sokkel_tui::AttachmentKind::Video)
            .detail("MP4, 2 MB")])
        .focused(true);
    let mut st = ComposerState::new("");
    c.handle(&mut st, key(Key::BackTab));
    assert_eq!(st.focus, ComposerFocus::File(0));
    assert_eq!(c.tip(&st).as_deref(), Some("Play dock.mp4  MP4, 2 MB"));
    assert_eq!(c.handle(&mut st, key(Key::Enter)), ComposerEvent::Play("v".into()));
    let window = Rect::new(0, 0, 120, 40);
    let mut buf = Buffer::empty(window);
    c.render(Rect::new(0, 30, 120, 5), &mut buf, &mut st);
    let picture = c.render_player(window, &mut buf, &mut st).expect("the dialog");
    assert_eq!(picture.cells.width, 80 - 6);
    assert_eq!(picture.cells.height, (74.0f64 * 9.0 / 32.0).round() as u16);
    assert!(snapshot::text(&buf).contains("dock.mp4"));
    c.handle(&mut st, key(Key::Tab));
    assert_eq!(c.tip(&st).as_deref(), Some("Close"));
    assert_eq!(
        c.handle(&mut st, key(Key::Escape)),
        ComposerEvent::ClosePlayer("v".into())
    );
    assert_eq!(st.playing, None);
    assert_eq!(c.handle(&mut st, key(Key::Delete)), ComposerEvent::Remove("v".into()));
}

#[test]
fn the_level_is_in_primary_and_the_words_heard_in_muted_foreground() {
    use sokkel_tui::Dictation;
    let look = look();
    let mut st = ComposerState::new("");
    let hearing = Composer::new(&look).dictation(Dictation::recording(7).levels([1.0]));
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 4));
    hearing.render(Rect::new(0, 0, 40, 4), &mut buf, &mut st);
    let spark = look.glyphs().spark[7];
    let at = (0..40).find(|&x| buf[(x, 2)].symbol() == spark).expect("the level");
    assert_eq!(buf[(at, 2)].fg, look.terminal(look.color("primary")));

    let heard = Composer::new(&look).dictation(Dictation::recording(7).heard("send-digest"));
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 4));
    heard.render(Rect::new(0, 0, 40, 4), &mut buf, &mut st);
    let line = row(&buf, 2);
    let at = line.find("send-digest").expect("the words heard");
    let x = line[..at].chars().count() as u16;
    assert_eq!(buf[(x, 2)].fg, look.terminal(look.color("muted-foreground")));
}

#[test]
fn a_refused_microphone_says_the_catalogs_words() {
    assert_eq!(
        sokkel_tui::DictationWords::default().refused,
        "The microphone is not allowed. Allow it to dictate."
    );
}

#[test]
fn a_recording_is_a_files_row_with_its_duration_and_no_waveform() {
    use sokkel_tui::AttachmentKind;
    let look = look();
    let c = Composer::new(&look)
        .attachments([
            Attachment::new("a", "standup-note.m4a")
                .kind(AttachmentKind::Audio)
                .duration(84),
            Attachment::new("b", "harbor.m4a")
                .kind(AttachmentKind::Audio)
                .duration(84)
                .detail("M4A, 1 MB"),
        ])
        .focused(true);
    let mut st = ComposerState::new("");
    st.focus = ComposerFocus::File(0);
    assert_eq!(c.tip(&st).as_deref(), Some("Remove standup-note.m4a  1:24"));
    st.focus = ComposerFocus::File(1);
    assert_eq!(
        c.tip(&st).as_deref(),
        Some("Remove harbor.m4a  M4A, 1 MB"),
        "its own detail first"
    );
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 5));
    c.render(Rect::new(0, 0, 60, 5), &mut buf, &mut st);
    let files = row(&buf, 1);
    assert!(files.contains("standup-note.m4a 1:24"), "{files}");
    assert!(!files.contains(look.glyphs().play), "no player: {files}");
}

#[test]
fn a_videos_chip_is_named_play_and_its_file() {
    use sokkel_tui::AttachmentKind;
    let look = look();
    let c = Composer::new(&look)
        .attachments([Attachment::new("v", "harbor-dock.mp4").kind(AttachmentKind::Video)])
        .focused(true);
    let mut st = ComposerState::new("");
    st.focus = ComposerFocus::File(0);
    assert_eq!(c.tip(&st).as_deref(), Some("Play harbor-dock.mp4"));
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 5));
    c.render(Rect::new(0, 0, 60, 5), &mut buf, &mut st);
    assert!(row(&buf, 1).contains(&format!("{} harbor-dock.mp4", look.glyphs().play)));
}

#[test]
fn a_composers_note_stands_under_its_controls_and_opens_the_pill() {
    let look = look();
    let mut st = ComposerState::new("Retry send-digest");
    let plain = Composer::new(&look).layout(ComposerLayout::Inline);
    assert_eq!(plain.height(60, &st), 3);
    let noted = plain.clone().note("Changes apply to the harbor project only.");
    // The box's edges, the text, the controls' row and the note's.
    assert_eq!(noted.height(60, &st), 5);
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 5));
    noted.render(Rect::new(0, 0, 60, 5), &mut buf, &mut st);
    let text = snapshot::text(&buf);
    assert!(
        text.lines()
            .nth(3)
            .unwrap()
            .contains("Changes apply to the harbor project only."),
        "{text}"
    );
}

#[test]
fn context_chips_stand_over_the_files_and_the_text_and_can_be_removed() {
    use sokkel_tui::{ComposerContext, Pointer, PointerKind};
    let look = look();
    let context = [
        ComposerContext::new("job", "nightly-export").icon("▤"),
        ComposerContext::new("host", "db1.example.org"),
    ];
    let c = Composer::new(&look)
        .context(context.clone())
        .remove_context(true)
        .attachments([Attachment::new("a", "orders.csv")])
        .focused(true);
    let mut st = ComposerState::new("");
    let area = Rect::new(0, 0, 60, c.height(60, &st));
    assert_eq!(
        area.height,
        2 + 1 + 1 + 1 + 1,
        "the chips' row, the files', the text, the controls"
    );
    let mut buf = Buffer::empty(area);
    StatefulWidget::render(&c, area, &mut buf, &mut st);
    let chips = row(&buf, 1);
    assert!(
        chips.contains("▤ nightly-export ×") && chips.contains("db1.example.org ×"),
        "{chips:?}"
    );
    assert!(row(&buf, 2).contains("orders.csv"), "the files under the chips");
    // Each chip is a stop before the files: Delete removes it, the status line names it.
    let mut st = ComposerState::new("");
    c.handle(&mut st, key(Key::BackTab));
    assert_eq!(st.focus, ComposerFocus::File(0));
    c.handle(&mut st, key(Key::BackTab));
    assert_eq!(st.focus, ComposerFocus::Context(1));
    assert_eq!(c.tip(&st).as_deref(), Some("Remove db1.example.org"));
    assert_eq!(
        c.handle(&mut st, key(Key::Delete)),
        ComposerEvent::RemoveContext("host".into())
    );
    c.handle(&mut st, key(Key::BackTab));
    assert_eq!(st.focus, ComposerFocus::Context(0));
    assert_eq!(
        c.handle(&mut st, key(Key::Enter)),
        ComposerEvent::RemoveContext("job".into())
    );
    // A press on a chip's x removes it; on a file's x the file.
    let mut buf = Buffer::empty(area);
    StatefulWidget::render(&c, area, &mut buf, &mut st);
    let x_of = |y: u16, after: usize| {
        let line = row(&buf, y);
        let at = line.char_indices().filter(|&(_, ch)| ch == '×').nth(after).unwrap().0;
        line[..at].chars().count() as u16
    };
    let press = |x, y| Pointer {
        kind: PointerKind::Press,
        at: Position::new(x, y),
    };
    assert_eq!(
        c.pointer(&mut st, press(x_of(1, 0), 1)),
        ComposerEvent::RemoveContext("job".into())
    );
    assert_eq!(
        c.pointer(&mut st, press(x_of(2, 0), 2)),
        ComposerEvent::Remove("a".into())
    );
    // Without onRemoveContext the chips take no focus and have no x.
    let quiet = Composer::new(&look).context(context).focused(true);
    let mut st = ComposerState::new("");
    quiet.handle(&mut st, key(Key::BackTab));
    assert_eq!(st.focus, ComposerFocus::Text);
    let area = Rect::new(0, 0, 60, quiet.height(60, &st));
    let mut buf = Buffer::empty(area);
    StatefulWidget::render(&quiet, area, &mut buf, &mut st);
    assert!(!row(&buf, 1).contains('×'));
    // Inline, any opens the pill into the box.
    let inline = Composer::new(&look)
        .layout(ComposerLayout::Inline)
        .context([ComposerContext::new("job", "nightly-export")]);
    assert!(inline.height(60, &ComposerState::new("")) > 3);
}

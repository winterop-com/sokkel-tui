//! The mention list both composers share: typing, filtering, picking by keys and pointer,
//! dismissing, the app's search, and the text put in.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::StatefulWidget;
use sokkel_tui::{
    Composer, ComposerEvent, ComposerState, Key, KeyPress, Look, MentionPerson, Mentions, MessageComposer,
    MessageEvent, MessageState, MessageStop, Pointer, PointerKind, Scheme, mention_query, mentions_in, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn people() -> Vec<MentionPerson> {
    vec![
        MentionPerson::new("u1", "Ada Berg", "ada").detail("On call"),
        MentionPerson::new("u2", "Grace Lund", "grace").detail("Data"),
        MentionPerson::new("u3", "Linus Dahl", "linus"),
        MentionPerson::new("u4", "Margaret Holm", "margaret"),
    ]
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn typed(c: &Composer, st: &mut ComposerState, s: &str) {
    for ch in s.chars() {
        c.handle(st, key(Key::Char(ch)));
    }
}

const WINDOW: Rect = Rect::new(0, 0, 60, 20);

/// The composer drawn at the window's foot and its list over it; the buffer's text.
fn draw(c: &Composer, st: &mut ComposerState) -> (Buffer, String) {
    let mut buf = Buffer::empty(WINDOW);
    let h = c.height(56, st);
    c.render(Rect::new(2, WINDOW.bottom() - h, 56, h), &mut buf, st);
    c.render_layer(WINDOW, &mut buf, st);
    let text = snapshot::text(&buf);
    (buf, text)
}

fn composer(look: &Look) -> Composer<'_> {
    Composer::new(look).focused(true).mentions(Mentions::list(people()))
}

#[test]
fn an_at_opens_the_list_with_everyone_and_typing_filters_it() {
    let look = look();
    let c = composer(&look);
    let mut st = ComposerState::new("ask ");
    typed(&c, &mut st, "@");
    assert!(st.mentions.is_open());
    assert_eq!(st.mentions.query(), Some(""));
    let (_, text) = draw(&c, &mut st);
    for name in ["Ada Berg", "Grace Lund", "Linus Dahl", "Margaret Holm", "@margaret"] {
        assert!(text.contains(name), "{name} in\n{text}");
    }
    typed(&c, &mut st, "l");
    let (_, text) = draw(&c, &mut st);
    // A handle that starts with it, then a name with a word that does, then one that holds it.
    let at = |n: &str| text.find(n).unwrap_or(usize::MAX);
    assert!(at("Linus Dahl") < at("Grace Lund") && at("Grace Lund") < at("Margaret Holm"));
    assert!(!text.contains("Ada Berg"));
    typed(&c, &mut st, "zz");
    let (_, text) = draw(&c, &mut st);
    assert!(text.contains("No one by that name"), "{text}");
}

#[test]
fn an_at_inside_a_word_opens_nothing() {
    let look = look();
    let c = composer(&look);
    let mut st = ComposerState::new("");
    typed(&c, &mut st, "ada@example.org");
    assert!(!st.mentions.is_open());
    assert_eq!(mention_query("mail ada@ex", 11), None);
}

#[test]
fn the_list_stands_over_the_caret_line_its_words_under_the_at() {
    let look = look();
    let c = composer(&look);
    let mut st = ComposerState::new("ping ");
    typed(&c, &mut st, "@gr");
    let (_, _) = draw(&c, &mut st);
    let list = st.mentions.list_area().expect("drawn");
    let caret = st.cursor_position().expect("caret");
    assert_eq!(list.bottom(), caret.y, "its last row touches the caret's line");
    // The text starts two columns in from the box; the name stands under the `@`.
    let at_x = caret.x - 3;
    assert_eq!(list.x + 2, at_x);
    assert_eq!(list.width, 30);
    assert_eq!(list.height, 3);
}

#[test]
fn the_arrows_stop_at_the_ends_home_and_end_reach_them_and_the_chosen_row_wears_accent() {
    let look = look();
    let c = composer(&look);
    let mut st = ComposerState::new("");
    typed(&c, &mut st, "@");
    assert_eq!(c.handle(&mut st, key(Key::Up)), ComposerEvent::Moved);
    assert_eq!(st.mentions.active, 0);
    for _ in 0..6 {
        c.handle(&mut st, key(Key::Down));
    }
    assert_eq!(st.mentions.active, 3);
    c.handle(&mut st, key(Key::Home));
    assert_eq!(st.mentions.active, 0);
    c.handle(&mut st, key(Key::End));
    assert_eq!(st.mentions.active, 3);
    c.handle(&mut st, key(Key::Up));
    let (buf, _) = draw(&c, &mut st);
    let list = st.mentions.list_area().unwrap();
    let lit = look.terminal(look.paint("dropdown-menu.base.highlighted.item", "ground").unwrap());
    // Linus (the third row) on the highlight.
    assert_eq!(buf[(list.x + 3, list.y + 3)].bg, lit);
    assert_ne!(buf[(list.x + 3, list.y + 1)].bg, lit);
    assert_eq!(c.tip(&st).as_deref(), Some("People to mention  Linus Dahl @linus"));
}

#[test]
fn enter_puts_the_chosen_in_with_a_space_and_the_caret_after_it_never_sending() {
    let look = look();
    let c = composer(&look);
    let mut st = ComposerState::new("ask ");
    typed(&c, &mut st, "@gr");
    assert_eq!(c.handle(&mut st, key(Key::Enter)), ComposerEvent::ValueChange);
    assert_eq!(st.value(), "ask @grace ");
    assert_eq!(st.cursor(), st.value().len());
    assert!(!st.mentions.is_open());
    typed(&c, &mut st, "look");
    assert_eq!(st.value(), "ask @grace look");
    // Closed now, Enter sends.
    assert_eq!(
        c.handle(&mut st, key(Key::Enter)),
        ComposerEvent::Send("ask @grace look".into())
    );
}

#[test]
fn tab_picks_and_a_handle_the_caret_stands_in_is_replaced_whole() {
    let look = look();
    let c = composer(&look);
    let mut st = ComposerState::new("@mar there");
    // The caret after "@ma".
    for _ in 0..7 {
        c.handle(&mut st, key(Key::Left));
    }
    assert_eq!(st.mentions.query(), Some("ma"));
    assert_eq!(c.handle(&mut st, key(Key::Tab)), ComposerEvent::ValueChange);
    assert_eq!(st.value(), "@margaret there");
    assert_eq!(st.cursor(), "@margaret ".len());
    assert_eq!(mentions_in(st.value(), &people()), vec!["u4".to_string()]);
}

#[test]
fn escape_closes_the_list_until_the_next_at() {
    let look = look();
    let c = composer(&look);
    let mut st = ComposerState::new("");
    typed(&c, &mut st, "@li");
    assert_eq!(c.handle(&mut st, key(Key::Escape)), ComposerEvent::Moved);
    assert!(!st.mentions.is_open());
    typed(&c, &mut st, "n");
    assert!(!st.mentions.is_open(), "the same @ stays closed");
    let (_, text) = draw(&c, &mut st);
    assert!(!text.contains("Linus Dahl"));
    // Enter sends again.
    assert!(matches!(c.handle(&mut st, key(Key::Enter)), ComposerEvent::Send(_)));
    typed(&c, &mut st, " @");
    assert!(st.mentions.is_open());
}

#[test]
fn the_pointer_chooses_the_row_under_it_and_a_press_puts_it_in() {
    let look = look();
    let c = composer(&look);
    let mut st = ComposerState::new("");
    typed(&c, &mut st, "@");
    draw(&c, &mut st);
    let list = st.mentions.list_area().unwrap();
    let row = |k: u16| Position::new(list.x + 4, list.y + 1 + k);
    let ev = c.pointer(
        &mut st,
        Pointer {
            kind: PointerKind::Move,
            at: row(1),
        },
    );
    assert_eq!(ev, ComposerEvent::Moved);
    assert_eq!(st.mentions.active, 1);
    let ev = c.pointer(
        &mut st,
        Pointer {
            kind: PointerKind::Press,
            at: row(3),
        },
    );
    assert_eq!(ev, ComposerEvent::ValueChange);
    assert_eq!(st.value(), "@margaret ");
}

#[test]
fn the_app_search_is_asked_once_a_query_and_enter_waits_for_its_answer() {
    let look = look();
    let c = Composer::new(&look).focused(true).mentions(Mentions::search());
    let mut st = ComposerState::new("");
    typed(&c, &mut st, "@g");
    assert_eq!(st.mentions.asked().as_deref(), Some("g"));
    assert_eq!(st.mentions.asked(), None);
    let (_, text) = draw(&c, &mut st);
    assert!(text.contains("Searching"), "{text}");
    // Held: no pick and no send.
    assert_eq!(c.handle(&mut st, key(Key::Enter)), ComposerEvent::Moved);
    assert_eq!(st.value(), "@g");
    typed(&c, &mut st, "r");
    // An answer to the older query is dropped.
    st.mentions.answer("g", people());
    let (_, text) = draw(&c, &mut st);
    assert!(text.contains("Searching"));
    assert_eq!(st.mentions.asked().as_deref(), Some("gr"));
    st.mentions.answer("gr", [people()[1].clone()]);
    let (_, text) = draw(&c, &mut st);
    assert!(text.contains("Grace Lund"));
    c.handle(&mut st, key(Key::Enter));
    assert_eq!(st.value(), "@grace ");
}

#[test]
fn the_message_composer_mention_button_puts_an_at_in_and_opens_the_list() {
    let look = look();
    let m = MessageComposer::new(&look)
        .focused(true)
        .mentions(Mentions::list(people()));
    let mut st = MessageState::new("thanks");
    let mut buf = Buffer::empty(WINDOW);
    let h = m.height(56, &st);
    m.render(Rect::new(2, WINDOW.bottom() - h, 56, h), &mut buf, &mut st);
    st.focus = MessageStop::Mention;
    assert_eq!(m.handle(&mut st, key(Key::Enter)), MessageEvent::ValueChange);
    assert_eq!(st.value(), "thanks @");
    assert_eq!(st.focus, MessageStop::Text);
    assert!(st.mentions.is_open());
    let mut buf = Buffer::empty(WINDOW);
    m.render(Rect::new(2, WINDOW.bottom() - h, 56, h), &mut buf, &mut st);
    m.render_layer(WINDOW, &mut buf, &mut st);
    let text = snapshot::text(&buf);
    assert!(text.contains("Ada Berg On call"), "{text}");
    m.handle(&mut st, key(Key::Down));
    assert_eq!(m.handle(&mut st, key(Key::Enter)), MessageEvent::ValueChange);
    assert_eq!(st.value(), "thanks @grace ");
    // Closed, Enter sends.
    assert!(matches!(m.handle(&mut st, key(Key::Enter)), MessageEvent::Send(..)));
}

#[test]
fn home_and_end_belong_to_the_open_list_in_both_composers_and_the_caret_stays() {
    // sokkel-design e5af65b (c16, item 9): Home and End reach the first and the last person
    // suggested while the list is open; the caret stays where it is.
    let look = look();
    let c = composer(&look);
    let mut st = ComposerState::new("ask ");
    typed(&c, &mut st, "@");
    let caret = st.cursor();
    assert_eq!(c.handle(&mut st, key(Key::End)), ComposerEvent::Moved);
    assert_eq!(st.mentions.active, 3);
    assert_eq!(st.cursor(), caret, "End leaves the caret");
    assert_eq!(c.handle(&mut st, key(Key::Home)), ComposerEvent::Moved);
    assert_eq!(st.mentions.active, 0);
    assert_eq!(st.cursor(), caret, "Home leaves the caret");
    assert_eq!(st.value(), "ask @");

    let m = MessageComposer::new(&look)
        .focused(true)
        .mentions(Mentions::list(people()));
    let mut st = MessageState::new("ask ");
    for ch in "@".chars() {
        m.handle(&mut st, key(Key::Char(ch)));
    }
    assert!(st.mentions.is_open());
    let caret = st.cursor();
    assert_eq!(m.handle(&mut st, key(Key::End)), MessageEvent::Moved);
    assert_eq!(st.mentions.active, 3);
    assert_eq!(st.cursor(), caret, "End leaves the caret");
    assert_eq!(m.handle(&mut st, key(Key::Home)), MessageEvent::Moved);
    assert_eq!(st.mentions.active, 0);
    assert_eq!(st.cursor(), caret, "Home leaves the caret");
    assert_eq!(st.value(), "ask @");
}

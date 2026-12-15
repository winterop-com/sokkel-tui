//! The money parts: money, the money field, the money choice field and line items.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use sokkel_tui::{
    Charset, Density, Key, KeyPress, LineItem, LineItems, Look, Money, MoneyChoiceEvent, MoneyChoiceField,
    MoneyChoiceFocus, MoneyChoiceState, MoneyChoiceWords, MoneyDisplay, MoneyEvent, MoneyField, MoneyLocale, MoneySign,
    MoneyStyle, MoneyWords, NumberFocus, NumberState, Scheme, currency_exponent, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn buffer(w: u16, h: u16, draw: impl FnOnce(&mut ratatui::Frame)) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(draw).unwrap();
    term.backend().buffer().clone()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn style(currency: &str, locale: &str) -> MoneyStyle {
    let mut s = MoneyStyle::new(currency);
    s.locale = MoneyLocale::of(locale);
    s
}

const NB: char = '\u{a0}';

#[test]
fn sums_are_written_as_the_locale_writes_them() {
    assert_eq!(style("NOK", "en-US").write(7250), format!("NOK{NB}72.50"));
    assert_eq!(style("NOK", "nb-NO").write(7250), format!("72,50{NB}kr"));
    assert_eq!(style("NOK", "nb-NO").write(125050), format!("1{NB}250,50{NB}kr"));
    assert_eq!(style("USD", "en-US").write(-1500), "\u{2212}$15.00");
    assert_eq!(style("JPY", "en-US").write(1250), "¥1,250");
    assert_eq!(style("KWD", "en-US").write(1250), format!("KWD{NB}1.250"));
    assert_eq!(style("EUR", "de-DE").write(125050), format!("1.250,50{NB}€"));
    assert_eq!(style("USD", "en-GB").write(100), "US$1.00");
    assert_eq!(
        style("XTS", "en-US").write(100),
        format!("XTS{NB}1.00"),
        "an unknown code, two decimals"
    );
    assert_eq!(currency_exponent("JPY"), 0);
    assert_eq!(currency_exponent("kwd"), 3);
    assert_eq!(currency_exponent("NOK"), 2);

    let mut s = style("NOK", "en-US");
    s.display = MoneyDisplay::Name;
    assert_eq!(s.write(124950), "1,249.50 Norwegian kroner");
    s.trim = true;
    assert_eq!(s.write(100), "1 Norwegian krone");
    s.display = MoneyDisplay::NarrowSymbol;
    assert_eq!(s.write(5000), format!("kr{NB}50"));
    s.display = MoneyDisplay::Code;
    assert_eq!(s.write(5050), format!("NOK{NB}50.50"), "trim keeps a fraction");
    s.display = MoneyDisplay::None;
    assert_eq!(s.write(5000), "50");

    let mut s = style("USD", "en-US");
    s.sign = MoneySign::Always;
    assert_eq!(s.write(400), "+$4.00");
    assert_eq!(s.write(0), "+$0.00");
    s.sign = MoneySign::ExceptZero;
    assert_eq!(s.write(0), "$0.00");
    assert_eq!(s.write(-400), "\u{2212}$4.00");

    // ASCII: a hyphen, plain spaces, and a mark that is not ASCII as the code.
    let mut s = style("EUR", "nb-NO");
    s.ascii = true;
    assert_eq!(s.write(-125050), "-1 250,50 EUR");
    let mut s = style("USD", "en-US");
    s.ascii = true;
    assert_eq!(s.write(-1500), "-$15.00");
}

#[test]
fn typed_sums_read_in_the_locale_marks() {
    let en = style("USD", "en-US");
    assert_eq!(en.read("1,250.50"), Some(1250.5));
    assert_eq!(en.read("1250.5"), Some(1250.5));
    assert_eq!(en.read("\u{2212}15"), Some(-15.0));
    assert_eq!(en.read("1,25"), None, "groups of three");
    assert_eq!(en.read("12.3.4"), None);
    let nb = style("NOK", "nb-NO");
    assert_eq!(nb.read("1 250,50"), Some(1250.5), "any space for a spaced group");
    assert_eq!(nb.read(&format!("1{NB}250,5")), Some(1250.5));
    assert_eq!(nb.read("72,505"), Some(72.505), "read unrounded");
    let f = nb.number_format();
    assert_eq!(f.write(1250.5), format!("1{NB}250,50"));
    assert_eq!(style("JPY", "en-US").number_format().write(1250.0), "1,250");
}

#[test]
fn money_draws_the_former_struck_before_the_sum() {
    let look = look();
    let m = Money::new(&look, 7200, "USD").was(Some(9000));
    assert_eq!(m.text(), "$72.00");
    assert_eq!(m.former_text().as_deref(), Some("$90.00"));
    assert_eq!(m.said(), "Was $90.00, now $72.00");
    assert_eq!(m.width(), 13);
    let buf = buffer(20, 1, |f| f.render_widget(&m, Rect::new(0, 0, 20, 1)));
    assert_eq!(row(&buf, 0).trim_end(), "$90.00 $72.00");
    let former = look.terminal(look.paint("money.base.rest.former", "ink").unwrap());
    let sum = look.terminal(look.paint("money.base.former.sum", "ink").unwrap());
    assert_eq!(buf[(0, 0)].fg, former);
    assert!(buf[(0, 0)].modifier.contains(Modifier::CROSSED_OUT));
    assert!(!buf[(7, 0)].modifier.contains(Modifier::CROSSED_OUT));
    assert_eq!(buf[(7, 0)].fg, sum);
    // Too narrow for both: the former is left out.
    let buf = buffer(8, 1, |f| f.render_widget(&m, Rect::new(0, 0, 8, 1)));
    assert_eq!(row(&buf, 0).trim_end(), "$72.00");
    // The words by their ids.
    assert_eq!(MoneyWords::default().by_id("money.was"), Some("Was {was}, now {now}"));
    // ASCII writes the minus as a hyphen.
    let ascii = look.clone().with_charset(Charset::Ascii);
    assert_eq!(Money::new(&ascii, -1500, "USD").text(), "-$15.00");
}

#[test]
fn money_field_writes_the_sum_with_its_mark_and_refuses_a_finer_one() {
    let look = look();
    let f = MoneyField::new(&look, "Budget for harbor", Some(7250), "USD");
    let mut st = NumberState::new().focused(NumberFocus::Input);
    let buf = buffer(30, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(0, 0, 30, 2), &mut st)
    });
    assert_eq!(row(&buf, 0).trim(), "Budget for harbor");
    assert!(row(&buf, 1).contains("$ 72.50"), "{}", row(&buf, 1));
    let mark = look.terminal(look.paint("money-field.base.rest.mark", "ink").unwrap());
    assert_eq!(buf[(1, 1)].fg, mark, "the mark in its paint");
    // Up steps to the next whole unit, in minor units (a sum between steps moves onto the grid).
    assert_eq!(f.handle(&mut st, key(Key::Up)), MoneyEvent::ValueChange(Some(7300)));
    assert_eq!(
        f.handle(&mut st, key(Key::PageDown)),
        MoneyEvent::ValueChange(Some(6300))
    );
    // A sum finer than a cent is said and not taken.
    let f = MoneyField::new(&look, "Budget for harbor", Some(7250), "USD");
    let mut st = NumberState::new().focused(NumberFocus::Input);
    st.set_typed("72.505");
    assert_eq!(f.leave(&mut st), MoneyEvent::Unreadable);
    let issue = f.own_issue(&st).unwrap();
    assert_eq!(issue.text, "Enter at most 2 decimals");
    assert_eq!(issue.detail.as_deref(), Some("As in 1,250.50."));
    // Typing reads in minor units; the app keeps each value it hears.
    let mut value = Some(7250);
    let mut st = NumberState::new().focused(NumberFocus::Input);
    buffer(30, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(0, 0, 30, 2), &mut st)
    });
    st.set_typed("");
    for c in "12.5".chars() {
        let f = MoneyField::new(&look, "Budget for harbor", value, "USD");
        if let MoneyEvent::ValueChange(v) = f.handle(&mut st, key(Key::Char(c))) {
            value = v;
        }
    }
    assert_eq!(value, Some(1250));
    // Yen has no decimals: a fraction is not a whole number.
    let yen = MoneyField::new(&look, "Fee", Some(1250), "JPY");
    let mut st = NumberState::new().focused(NumberFocus::Input);
    st.set_typed("12.5");
    assert_eq!(yen.own_issue(&st).unwrap().text, "Enter a whole number");
}

#[test]
fn money_field_says_a_bound_in_its_currency() {
    let look = look();
    let f = MoneyField::new(&look, "Budget", Some(60000), "USD")
        .min(1000)
        .max(50000);
    let st = NumberState::new();
    let issue = f.own_issue(&st).unwrap();
    assert_eq!(issue.text, "Enter $500.00 or less");
    assert_eq!(issue.actions, vec!["Use $500.00".to_string()]);
    let mut st = NumberState::new();
    assert_eq!(f.use_bound(&mut st), MoneyEvent::ValueChange(Some(50000)));
    let low = MoneyField::new(&look, "Budget", Some(500), "USD").min(1000);
    assert_eq!(low.own_issue(&NumberState::new()).unwrap().text, "Enter $10.00 or more");
}

#[test]
fn money_field_puts_the_mark_where_the_locale_does() {
    let look = look();
    let f = MoneyField::new(&look, "Budsjett", Some(125050), "NOK").locale("nb-NO");
    let mut st = NumberState::new();
    let buf = buffer(30, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(0, 0, 30, 2), &mut st)
    });
    let control = row(&buf, 1);
    assert!(
        control.contains(&format!("1{NB}250,50")) && control.trim_end().ends_with("kr▕"),
        "{control}"
    );
    assert_eq!(f.height(30), 2);
    let none = MoneyField::new(&look, "Budget", Some(100), "NOK").display(MoneyDisplay::None);
    let buf = buffer(30, 2, |fr| {
        fr.render_stateful_widget(&none, Rect::new(0, 0, 30, 2), &mut NumberState::new())
    });
    assert!(!row(&buf, 1).contains("NOK"), "{}", row(&buf, 1));
}

#[test]
fn money_choice_field_offers_the_sums_then_other() {
    let look = look();
    let f = MoneyChoiceField::new(&look, "Tip for grace", [500, 1000, 2000], "USD", None);
    let mut st = MoneyChoiceState::new();
    let buf = buffer(60, 3, |fr| {
        fr.render_stateful_widget(&f, Rect::new(0, 0, 60, 3), &mut st)
    });
    let choices = row(&buf, 1);
    for w in ["$5", "$10", "$20", "Other"] {
        assert!(choices.contains(w), "{choices}");
    }
    assert!(!choices.contains("$5.00"), "the sums offered are trimmed");
    assert_eq!(f.height(60, &st), 2);
    assert_eq!(f.stops(&st), (0..4).map(MoneyChoiceFocus::Option).collect::<Vec<_>>());
    // Enter on a sum chooses it.
    st.set_focus(MoneyChoiceFocus::Option(1));
    assert_eq!(
        f.handle(&mut st, key(Key::Enter)),
        MoneyChoiceEvent::ValueChange(Some(1000))
    );
    // Tab past Other leaves the field while Other is not chosen.
    st.set_focus(MoneyChoiceFocus::Option(3));
    assert_eq!(f.handle(&mut st, key(Key::Tab)), MoneyChoiceEvent::Ignored);
    // Other opens the typed field with the focus in it.
    assert_eq!(f.handle(&mut st, key(Key::Char(' '))), MoneyChoiceEvent::OtherChosen);
    assert!(st.other());
    assert_eq!(st.focus(), MoneyChoiceFocus::Field(NumberFocus::Input));
    assert_eq!(
        f.height(60, &st),
        2 + 1 + 2,
        "a blank row, then the typed field's label and control"
    );
    let buf = buffer(60, 5, |fr| {
        fr.render_stateful_widget(&f, Rect::new(0, 0, 60, 5), &mut st)
    });
    assert_eq!(row(&buf, 3).trim(), MoneyChoiceWords::default().amount);
    for c in "12.75".chars() {
        f.handle(&mut st, key(Key::Char(c)));
    }
    let typed = MoneyChoiceField::new(&look, "Tip for grace", [500, 1000, 2000], "USD", Some(1275));
    // Shift+Tab from the typed field goes back to Other.
    assert_eq!(typed.handle(&mut st, key(Key::BackTab)), MoneyChoiceEvent::Moved);
    assert_eq!(st.focus(), MoneyChoiceFocus::Option(3));
    assert_eq!(typed.handle(&mut st, key(Key::Tab)), MoneyChoiceEvent::Moved);
    assert_eq!(st.focus(), MoneyChoiceFocus::Field(NumberFocus::Input));
}

#[test]
fn money_choice_field_types_into_other_and_opens_it_for_a_sum_not_offered() {
    let look = look();
    let f = MoneyChoiceField::new(&look, "Tip", [500, 1000], "USD", None);
    let mut st = MoneyChoiceState::new().focused(MoneyChoiceFocus::Option(2));
    assert_eq!(f.handle(&mut st, key(Key::Enter)), MoneyChoiceEvent::OtherChosen);
    let mut last = MoneyChoiceEvent::Ignored;
    for c in "7".chars() {
        last = f.handle(&mut st, key(Key::Char(c)));
    }
    assert_eq!(last, MoneyChoiceEvent::ValueChange(Some(700)));
    // A value given that is not offered opens Other with it.
    let g = MoneyChoiceField::new(&look, "Tip", [500, 1000], "USD", Some(1234)).help("Goes to ada");
    let mut st = MoneyChoiceState::new();
    let buf = buffer(40, 6, |fr| {
        fr.render_stateful_widget(&g, Rect::new(0, 0, 40, 6), &mut st)
    });
    assert!(st.other());
    assert!(row(&buf, 4).contains("12.34"), "{}", row(&buf, 4));
    assert_eq!(row(&buf, 5).trim(), "Goes to ada", "the help under the typed field");
    // At compact the blank row goes.
    let compact = look.clone().with_density(Density::Compact);
    let g = MoneyChoiceField::new(&compact, "Tip", [500, 1000], "USD", Some(1234));
    assert_eq!(g.height(40, &MoneyChoiceState::new()), 2 + 2);
    assert_eq!(
        MoneyChoiceWords::default().by_id("moneyChoiceField.other"),
        Some("Other")
    );
}

#[test]
fn line_items_line_up_their_sums_and_total_them() {
    let look = look();
    let items = [
        LineItem::new("Hosting for harbor", 12000).detail("3 hosts on example.org"),
        LineItem::new("Support", 4550),
        LineItem::new("Credit", -2000),
    ];
    let li = LineItems::new(&look, items.clone(), "USD").note("Includes $24.00 in tax");
    assert_eq!(li.total_sum(), Some(14550));
    assert_eq!(li.height(40), 4 + 2 + 1);
    let buf = buffer(40, 7, |f| f.render_widget(&li, Rect::new(0, 0, 40, 7)));
    assert_eq!(
        row(&buf, 0).trim_end(),
        format!("Hosting for harbor{}$120.00", " ".repeat(40 - 18 - 7))
    );
    assert_eq!(row(&buf, 1).trim_end(), "3 hosts on example.org");
    assert!(row(&buf, 2).ends_with(" $45.50"));
    assert!(row(&buf, 3).ends_with("\u{2212}$20.00"));
    assert_eq!(row(&buf, 4), look.glyphs().rule.repeat(40));
    assert!(row(&buf, 5).starts_with("Total") && row(&buf, 5).ends_with("$145.50"));
    assert_eq!(row(&buf, 6).trim_end(), "Includes $24.00 in tax");
    let good = look.terminal(look.paint("line-items.base.credit.amount", "ink").unwrap());
    assert_eq!(buf[(39, 3)].fg, good, "a credit in good-ink");
    assert!(
        buf[(0, 5)].modifier.contains(Modifier::BOLD),
        "the total in the strong weight"
    );
    assert!(buf[(39, 5)].modifier.contains(Modifier::BOLD));
    let detail = look.terminal(look.paint("line-items.base.rest.detail", "ink").unwrap());
    assert_eq!(buf[(0, 1)].fg, detail);
    // No total, and a total named by the app.
    let none = LineItems::new(&look, items.clone(), "USD").total(None);
    assert_eq!(none.height(40), 4);
    let due = LineItems::new(&look, items, "USD")
        .total(Some(10000))
        .total_label("Due");
    let buf = buffer(40, 6, |f| f.render_widget(&due, Rect::new(0, 0, 40, 6)));
    assert!(row(&buf, 5).starts_with("Due") && row(&buf, 5).ends_with("$100.00"));
}

#[test]
fn line_items_wrap_a_label_in_a_narrow_room() {
    let look = look();
    let li = LineItems::new(
        &look,
        [LineItem::new("Rebuild-index runs for larkspur in March", 98000)],
        "NOK",
    )
    .locale("nb-NO");
    let w = 24;
    let buf = buffer(w, 6, |f| f.render_widget(&li, Rect::new(0, 0, w, 6)));
    assert!(row(&buf, 0).ends_with(&format!("980,00{NB}kr")), "{}", row(&buf, 0));
    assert!(li.height(w) > 3, "the label wraps in its column");
    assert_eq!(
        sokkel_tui::LineItemsWords::default().by_id("lineItems.total"),
        Some("Total")
    );
}

//! The money sheet: money in its locales, displays and signs, a price lowered with its former; the
//! money field at rest, focused, in a locale that writes the mark after the sum, refusing a sum finer
//! than a cent and past its bound; the money choice field with a sum chosen and with Other open; and
//! line items with a credit, a total and a note, in preview. The issue popover is drawn last.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    Key, KeyPress, LineItem, LineItems, Look, Money, MoneyChoiceField, MoneyChoiceFocus, MoneyChoiceState,
    MoneyDisplay, MoneyField, MoneySign, NumberFocus, NumberState, RequiredMark, SegmentedVariant, TextRole, text,
};

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

/// A column of parts: a note over each, the rows taken.
struct Column {
    x: u16,
    y: u16,
    w: u16,
}

impl Column {
    fn note(&mut self, f: &mut Frame, look: &Look, words: &str) {
        for line in text::wrap(words, self.w as usize) {
            note(f, look, self.x, self.y, &line);
            self.y += 1;
        }
    }

    fn heading(&mut self, f: &mut Frame, look: &Look, words: &str) {
        heading(f, look, self.x, self.y, words);
        self.y += 2;
    }

    /// The part's room: a column in, so a focus ring before it has its cell.
    fn take(&mut self, f: &Frame, h: u16) -> Option<Rect> {
        let r = Rect::new(self.x + 1, self.y, self.w - 2, h);
        self.y += h + 1;
        (r.bottom() <= f.area().bottom()).then_some(r)
    }
}

fn money(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Money");
    let rows: Vec<(&str, Money)> = vec![
        ("en-US, the symbol", Money::new(look, 7250, "USD")),
        ("en-US, a negative sum", Money::new(look, -1500, "USD")),
        ("en-US, NOK as its code", Money::new(look, 7250, "NOK")),
        ("nb-NO, the mark after", Money::new(look, 125050, "NOK").locale("nb-NO")),
        ("yen, no decimals", Money::new(look, 1250, "JPY")),
        (
            "a name, trimmed",
            Money::new(look, 100000, "NOK").display(MoneyDisplay::Name).trim(true),
        ),
        (
            "a change, sign always",
            Money::new(look, 400, "USD").sign(MoneySign::Always),
        ),
        ("a price lowered: was", Money::new(look, 7200, "USD").was(Some(9000))),
    ];
    let label = rows.iter().map(|(w, _)| text::width(w) as u16).max().unwrap_or(0) + 2;
    for (what, m) in rows {
        note(f, look, c.x, c.y, what);
        if c.y < f.area().bottom() {
            let r = Rect::new(c.x + label, c.y, c.w.saturating_sub(label), 1);
            f.render_widget(&m, r);
        }
        c.y += 1;
    }
    c.y += 1;
}

fn money_fields<'a>(f: &mut Frame, look: &'a Look, c: &mut Column) -> Vec<(MoneyField<'a>, NumberState)> {
    c.heading(f, look, "Money field");
    let mut refused = NumberState::new().focused(NumberFocus::Input);
    refused.set_typed("72.505");
    let rows: Vec<(&str, MoneyField, NumberState)> = vec![
        (
            "rest, with the stepper",
            MoneyField::new(look, "Budget for harbor", Some(125050), "USD")
                .stepper(true)
                .help("Billed monthly."),
            NumberState::new(),
        ),
        (
            "focus, nb-NO: the mark after",
            MoneyField::new(look, "Budsjett for juniper", Some(125050), "NOK").locale("nb-NO"),
            NumberState::new().focused(NumberFocus::Input),
        ),
        (
            "a sum finer than a cent, left",
            MoneyField::new(look, "Fee for larkspur", Some(7250), "USD").required(RequiredMark::Star),
            refused,
        ),
        (
            "past its bound, the mark open",
            MoneyField::new(look, "Limit for ada", Some(60000), "USD").max(50000),
            NumberState::new().focused(NumberFocus::Mark),
        ),
        (
            "disabled, yen",
            MoneyField::new(look, "Fee for linus", Some(1250), "JPY").disabled(true),
            NumberState::new(),
        ),
    ];
    let mut out = Vec::new();
    for (what, field, mut st) in rows {
        c.note(f, look, what);
        if st.typed().is_some() {
            field.leave(&mut st);
        }
        if st.focus == NumberFocus::Mark {
            field.handle(&mut st, KeyPress::new(Key::Enter));
        }
        let h = field.height(c.w - 2);
        if let Some(r) = c.take(f, h) {
            f.render_stateful_widget(&field, r, &mut st);
        }
        out.push((field, st));
    }
    out
}

fn choices(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Money choice field");
    let chosen = MoneyChoiceField::new(look, "Tip for grace", [500, 1000, 2000], "USD", Some(1000))
        .help("Goes to the team at harbor.");
    let mut st = MoneyChoiceState::new().focused(MoneyChoiceFocus::Option(1));
    c.note(f, look, "a sum chosen, focus on it");
    let h = chosen.height(c.w - 2, &st);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&chosen, r, &mut st);
    }
    let other = MoneyChoiceField::new(look, "Gave to juniper", [5000, 10000, 20000], "NOK", Some(7500))
        .locale("nb-NO")
        .variant(SegmentedVariant::Outline)
        .required(RequiredMark::Star)
        .help("Any sum from 10 kr.");
    let mut st = MoneyChoiceState::new().focused(MoneyChoiceFocus::Field(NumberFocus::Input));
    c.note(f, look, "nb-NO, outline: Other open, typed");
    let h = other.height(c.w - 2, &st);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&other, r, &mut st);
    }
}

fn lines(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Line items");
    let items = [
        LineItem::new("Hosting for harbor", 12000).detail("3 hosts on example.org"),
        LineItem::new("Support for juniper", 4550),
        LineItem::new("Credit for the outage", -2000),
    ];
    let li = LineItems::new(look, items.clone(), "USD").note("Includes $24.00 in tax.");
    c.note(f, look, "a credit, the total, a note");
    let h = li.height(c.w - 2);
    if let Some(r) = c.take(f, h) {
        f.render_widget(&li, r);
    }
    let due = LineItems::new(look, items, "NOK")
        .locale("nb-NO")
        .total(Some(14550))
        .total_label("Due");
    c.note(f, look, "nb-NO, the total named Due");
    let h = due.height(c.w - 2);
    if let Some(r) = c.take(f, h) {
        f.render_widget(&due, r);
    }
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let y0 = area.y + 1;
    let wide = area.width >= 100;
    let col = if wide { (area.width - 6) / 2 } else { area.width - 4 };
    let w = col.min(48);
    let mut left = Column { x: x0, y: y0, w };
    money(f, look, &mut left);
    lines(f, look, &mut left);
    let mut right = if wide {
        Column {
            x: x0 + col + 2,
            y: y0,
            w,
        }
    } else {
        Column { x: x0, y: left.y, w }
    };
    let drawn = money_fields(f, look, &mut right);
    choices(f, look, &mut right);
    // The popovers last, over what lies below.
    for (field, st) in &drawn {
        if let Some(p) = field.popover(st) {
            f.render_widget(p, area);
        }
    }
}

//! The codes sheet, in preview: the one-time code field in its states, the phone number, the code
//! readout plain and as a tile, and the countdown as a bar and as a ring.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    CodeCharacters, CodeIssuePlacement, CodeReadout, CodeSize, CodeVariant, Countdown, CountdownShape, Issue, Look,
    OneTimeCodeField, OneTimeCodeFocus, OneTimeCodeState, PhoneNumber, RequiredMark, TextRole, text,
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

fn codes(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "One-time code field");
    let input = || OneTimeCodeState::new().focused(OneTimeCodeFocus::Input);
    let rows: Vec<(&str, OneTimeCodeField, OneTimeCodeState)> = vec![
        (
            "empty, focus on the first place",
            OneTimeCodeField::new(look, "Sign-in code", "")
                .groups([3, 3])
                .hint("sent to ada@example.org")
                .required(RequiredMark::Star),
            input(),
        ),
        (
            "half typed",
            OneTimeCodeField::new(look, "Sign-in code", "481").groups([3, 3]),
            input(),
        ),
        (
            "refused, said under the places",
            OneTimeCodeField::new(look, "Sign-in code", "481226")
                .groups([3, 3])
                .error(Some("That code is wrong"))
                .help("Ask for a new code after 30 seconds."),
            OneTimeCodeState::new(),
        ),
        (
            "letters and digits, a warning behind the mark",
            OneTimeCodeField::new(look, "Pairing code", "H4RB")
                .length(8)
                .groups([4, 4])
                .characters(CodeCharacters::Alphanumeric)
                .issues([Issue::warning("This code expires in a minute")])
                .issue_placement(CodeIssuePlacement::Mark),
            input(),
        ),
        (
            "shut, with its reason",
            OneTimeCodeField::new(look, "Sign-in code", "")
                .length(4)
                .reason(Some("Wait 30 seconds to try again")),
            OneTimeCodeState::new(),
        ),
        (
            "disabled",
            OneTimeCodeField::new(look, "Sign-in code", "4812")
                .length(4)
                .disabled(true),
            OneTimeCodeState::new(),
        ),
    ];
    for (what, field, mut st) in rows {
        c.note(f, look, what);
        let h = field.height(c.w - 2);
        if let Some(r) = c.take(f, h) {
            f.render_stateful_widget(&field, r, &mut st);
        }
    }
}

fn phones(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Phone number");
    let rows: Vec<(&str, PhoneNumber)> = vec![
        ("a link", PhoneNumber::new(look, "+47 22 33 44 55")),
        (
            "under the pointer",
            PhoneNumber::new(look, "+47 22 33 44 55").hovered(true),
        ),
        (
            "focus: Call +47 22 33 44 55",
            PhoneNumber::new(look, "+47 22 33 44 55").focused(true),
        ),
        ("plain", PhoneNumber::new(look, "+1 555 010 4477").plain(true)),
    ];
    for (what, p) in rows {
        c.note(f, look, what);
        if let Some(r) = c.take(f, 1) {
            f.render_widget(&p, r);
        }
    }
}

fn readouts(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Code readout");
    let rows: Vec<(&str, CodeReadout)> = vec![
        (
            "plain, in groups of three",
            CodeReadout::new(look, "481226")
                .label("Pairing code")
                .group(3)
                .note("Type it on the kiosk at harbor."),
        ),
        (
            "copy focused, just copied",
            CodeReadout::new(look, "H4RB7Q2X")
                .label("Pickup code for import-orders")
                .group(4)
                .focused(true)
                .copied(true),
        ),
        (
            "expired",
            CodeReadout::new(look, "481226")
                .label("Pairing code")
                .group(3)
                .expired(true)
                .note("Ask for a new one."),
        ),
        (
            "a tile at lg",
            CodeReadout::new(look, "7Q2X")
                .label("Pickup code")
                .variant(CodeVariant::Tile)
                .size(CodeSize::Lg)
                .note("Show it at the juniper desk."),
        ),
    ];
    for (what, r) in rows {
        c.note(f, look, what);
        let h = r.height(c.w - 2);
        if let Some(a) = c.take(f, h) {
            f.render_widget(&r, a);
        }
    }
}

fn countdowns(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Countdown");
    let bar = |now: i64| Countdown::new(look, 0, 300_000).now(now).label("Offer for harbor ends");
    let ring = |now: i64| {
        Countdown::new(look, 0, 60_000)
            .now(now)
            .label("Code works for")
            .shape(CountdownShape::Ring)
    };
    let rows: Vec<(&str, Countdown)> = vec![
        ("a bar, time left", bar(78_000)),
        ("the last ten seconds", bar(292_000)),
        ("time is up", bar(300_000)),
        ("a ring, three quarters left", ring(15_000)),
        ("a ring, critical", ring(55_000)),
        ("a ring, over", ring(61_000)),
    ];
    for (what, cd) in rows {
        c.note(f, look, what);
        if let Some(r) = c.take(f, cd.height()) {
            f.render_widget(&cd, r);
        }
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
    type Section = fn(&mut Frame, &Look, &mut Column);
    let first: [Section; 1] = [codes];
    let second: [Section; 3] = [phones, readouts, countdowns];
    let mut left = Column { x: x0, y: y0, w };
    for s in first {
        s(f, look, &mut left);
    }
    let mut right = if wide {
        Column {
            x: x0 + col + 2,
            y: y0,
            w,
        }
    } else {
        Column { x: x0, y: left.y, w }
    };
    for s in second {
        s(f, look, &mut right);
    }
}

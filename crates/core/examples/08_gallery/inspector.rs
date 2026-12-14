//! The inspector sheet: the scene editor's form parts in their states. The segmented control in
//! its four looks (with dots, icons, counts, an icon alone, an off option, focus, fill, wrapped,
//! disabled) and the number field (a unit, the stepper at a bound, a scrub handle, an issue, bare,
//! read only, disabled).

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    FieldSize, Look, NumberField, NumberFocus, NumberState, RequiredMark, Segment, Segmented, SegmentedSize,
    SegmentedState, SegmentedVariant, TextRole, text,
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

fn states() -> Vec<Segment> {
    vec![
        Segment::new("all", "All").count(42),
        Segment::new("running", "Live").dot("#2f9e66").count(3),
        Segment::new("failed", "Failed").dot("#d9534f").count(1),
        Segment::new("queued", "Queued")
            .disabled(true)
            .hint("Nothing is queued"),
    ]
}

fn segmented(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Segmented");
    let variants = [
        ("track", SegmentedVariant::Track),
        ("tint", SegmentedVariant::Tint),
        ("outline", SegmentedVariant::Outline),
        ("solid", SegmentedVariant::Solid),
    ];
    for (name, v) in variants {
        c.note(
            f,
            look,
            &format!("{name}: dots, counts, an off option, focus on Failed"),
        );
        let s = Segmented::new(look, "Runs", states()).variant(v).value(Some("running"));
        let mut st = SegmentedState::new().focused(2);
        let h = s.height(c.w - 2);
        if let Some(r) = c.take(f, h) {
            f.render_stateful_widget(&s, r, &mut st);
        }
    }
    let g = look.glyphs();
    let rows: Vec<(&str, Segmented, SegmentedState)> = vec![
        (
            "md, fill, icons and an icon alone",
            Segmented::new(
                look,
                "View",
                [
                    Segment::new("table", "Table").icon(g.table),
                    Segment::new("grid", "Grid").icon(g.layout_grid),
                    Segment::new("columns", "Columns").icon_only(g.columns),
                ],
            )
            .size(SegmentedSize::Md)
            .fill(true)
            .value(Some("grid")),
            SegmentedState::new(),
        ),
        (
            "wrapped where the room is narrower than the options",
            Segmented::new(
                look,
                "Project",
                [
                    Segment::new("harbor", "harbor"),
                    Segment::new("juniper", "juniper"),
                    Segment::new("larkspur", "larkspur"),
                    Segment::new("tidevann", "tidevann"),
                    Segment::new("archive", "archive"),
                ],
            )
            .variant(SegmentedVariant::Outline)
            .value(Some("larkspur")),
            SegmentedState::new(),
        ),
        (
            "disabled",
            Segmented::new(
                look,
                "Scheme",
                [Segment::new("light", "Light"), Segment::new("dark", "Dark")],
            )
            .value(Some("dark"))
            .disabled(true),
            SegmentedState::new(),
        ),
    ];
    for (what, s, mut st) in rows {
        c.note(f, look, what);
        // The wrapped one is drawn narrow on purpose.
        let w = if what.starts_with("wrapped") { 30 } else { c.w - 2 };
        let h = s.height(w);
        if let Some(mut r) = c.take(f, h) {
            r.width = r.width.min(w);
            f.render_stateful_widget(&s, r, &mut st);
        }
    }
}

fn number(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Number field");
    let rows: Vec<(&str, NumberField, NumberState)> = vec![
        (
            "a unit, the stepper, focus",
            NumberField::new(look, "Timeout", Some(30.0))
                .suffix("s")
                .min(1.0)
                .max(3600.0)
                .stepper(true)
                .help("How long a run of nightly-export may take."),
            NumberState::new().focused(NumberFocus::Input),
        ),
        (
            "at its bound: the plus shut; a prefix",
            NumberField::new(look, "Budget", Some(500.0))
                .prefix("$")
                .max(500.0)
                .step(50.0)
                .stepper(true)
                .required(RequiredMark::Star),
            NumberState::new(),
        ),
        (
            "over its bound: said, with Use 3600",
            NumberField::new(look, "Retry after", Some(4000.0))
                .suffix("ms")
                .max(3600.0),
            NumberState::new(),
        ),
        (
            "scrub: the label is the handle",
            NumberField::new(look, "Opacity", Some(0.8))
                .step(0.05)
                .min(0.0)
                .max(1.0)
                .scrub(true)
                .size(FieldSize::Sm),
            NumberState::new(),
        ),
        (
            "bare, read only",
            NumberField::new(look, "Run id", Some(1284.0))
                .bare(true)
                .read_only(true),
            NumberState::new(),
        ),
        (
            "disabled, the stepper gone",
            NumberField::new(look, "Workers", Some(4.0))
                .stepper(true)
                .disabled(true),
            NumberState::new(),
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
    let w = col.min(56);
    type Section = fn(&mut Frame, &Look, &mut Column);
    let first: [Section; 1] = [segmented];
    let second: [Section; 1] = [number];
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

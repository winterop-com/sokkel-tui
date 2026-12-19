//! The inspector sheet: the scene editor's form parts in their states. The segmented control in
//! its four looks (with dots, icons, counts, an icon alone, an off option, focus, fill, wrapped,
//! md's two-wide grid in a narrow window, disabled), the number field (a unit, the stepper at a bound, a scrub handle, an issue, bare,
//! read only, disabled), the slider field (stacked, inline, editable, disabled), the vector field
//! (three axes, two, four wrapped, disabled), the reference field (set, none, a drop over it,
//! invalid, its list open, loaded by the app with more to come and failed), and an inspector: component sections of property rows, one folded,
//! one off, one with its menu open.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    ComponentSection, FieldSize, Look, NumberField, NumberFocus, NumberState, PropertyGroup, Reference,
    ReferenceAnswer, ReferenceField, ReferenceFocus, ReferenceState, RequiredMark, SectionFocus, SectionState, Segment,
    Segmented, SegmentedOptionWidth, SegmentedSize, SegmentedState, SegmentedVariant, SliderField, SliderFocus,
    SliderState, TextRole, VectorField, VectorState,
    popup::{Item, PopupRow},
    text,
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
            "optionWidth content: each option as wide as its own label",
            Segmented::new(
                look,
                "Size",
                [
                    Segment::new("xs", "XS"),
                    Segment::new("md", "Medium"),
                    Segment::new("xl", "Extra large"),
                ],
            )
            .option_width(SegmentedOptionWidth::Content)
            .value(Some("md")),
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
            "md below breakpoint-md: a grid two wide, the odd last spanning both",
            Segmented::new(
                look,
                "Schedule",
                [
                    Segment::new("hourly", "Hourly"),
                    Segment::new("nightly", "Nightly"),
                    Segment::new("weekly", "Weekly"),
                    Segment::new("hand", "By hand"),
                    Segment::new("never", "Never"),
                ],
            )
            .size(SegmentedSize::Md)
            .window(sokkel_tui::cells::Width::Narrow)
            .value(Some("nightly")),
            SegmentedState::new().focused(3),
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
        let w = if what.starts_with("wrapped") {
            30
        } else if what.starts_with("md below") {
            (c.w - 2).min(40)
        } else {
            c.w - 2
        };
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

fn slider(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Slider field");
    let rows: Vec<(&str, SliderField, SliderState)> = vec![
        (
            "stacked, a unit and help, focus on the thumb",
            SliderField::new(look, "Workers", 6.0)
                .min(1.0)
                .max(16.0)
                .help("How many runs of sync-inventory go at once."),
            SliderState::new().focused(SliderFocus::Thumb),
        ),
        (
            "inline, its value beside it",
            SliderField::new(look, "Sample rate", 25.0).unit("%").inline(true),
            SliderState::new(),
        ),
        (
            "inline and editable at sm",
            SliderField::new(look, "Timeout", 90.0)
                .max(600.0)
                .step(10.0)
                .unit("s")
                .inline(true)
                .editable(true)
                .size(FieldSize::Sm),
            SliderState::new(),
        ),
        (
            "disabled",
            SliderField::new(look, "Retries", 3.0).max(10.0).disabled(true),
            SliderState::new(),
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

fn vector(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Vector field");
    let rows: Vec<(&str, VectorField, VectorState, u16)> = vec![
        (
            "three axes, focus on Y",
            VectorField::new(look, "Backoff", &[5.0, 30.0, 120.0]).step(1.0),
            VectorState::new().focused(1),
            0,
        ),
        (
            "two axes at sm, a precision of 2",
            VectorField::new(look, "Window", &[0.25, 0.75])
                .precision(2)
                .size(FieldSize::Sm),
            VectorState::new(),
            0,
        ),
        (
            "four axes, narrow: two by two",
            VectorField::new(look, "Weights", &[1.0, 0.5, 0.25, 0.0]),
            VectorState::new(),
            30,
        ),
        (
            "disabled",
            VectorField::new(look, "Backoff", &[5.0, 30.0, 120.0]).disabled(true),
            VectorState::new(),
            0,
        ),
    ];
    for (what, field, mut st, narrow) in rows {
        c.note(f, look, what);
        let w = if narrow > 0 { narrow } else { c.w - 2 };
        let h = field.height(w);
        if let Some(mut r) = c.take(f, h) {
            r.width = w;
            f.render_stateful_widget(&field, r, &mut st);
        }
    }
}

fn things(look: &Look) -> Vec<Reference> {
    let g = look.glyphs();
    vec![
        Reference::new("nightly-export", "nightly-export")
            .kind("job")
            .icon(g.play),
        Reference::new("sync-inventory", "sync-inventory")
            .kind("job")
            .icon(g.play),
        Reference::new("rebuild-index", "rebuild-index")
            .kind("job")
            .icon(g.play),
        Reference::new("send-digest", "send-digest").kind("job").icon(g.play),
        Reference::new("db1", "db1.example.org").kind("host").icon(g.settings),
    ]
}

fn reference(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Reference field");
    let all = things(look);
    let rows: Vec<(&str, ReferenceField, ReferenceState)> = vec![
        (
            "set, focus on Clear",
            ReferenceField::new(look, Some(all[0].clone())).label("Runs after"),
            ReferenceState::new().focused(ReferenceFocus::Clear),
        ),
        (
            "pointing at nothing",
            ReferenceField::new(look, None),
            ReferenceState::new(),
        ),
        (
            "a job carried over it",
            ReferenceField::new(look, None)
                .accept(["job"])
                .drop_over(Some(all[2].clone())),
            ReferenceState::new(),
        ),
        (
            "invalid",
            ReferenceField::new(look, Some(all[4].clone())).invalid(true),
            ReferenceState::new(),
        ),
        (
            "disabled",
            ReferenceField::new(look, Some(all[1].clone())).disabled(true),
            ReferenceState::new(),
        ),
    ];
    for (what, field, mut st) in rows {
        c.note(f, look, what);
        if let Some(r) = c.take(f, field.height()) {
            f.render_stateful_widget(&field, r, &mut st);
        }
    }
    c.note(f, look, "its list open, narrowed to jobs, typed \"in\"");
    let field = ReferenceField::new(look, Some(all[1].clone()))
        .options(all.clone())
        .accept(["job"]);
    let mut st = ReferenceState::new().focused(ReferenceFocus::Pick);
    field.handle(&mut st, sokkel_tui::KeyPress::new(sokkel_tui::Key::Enter));
    field.handle(&mut st, sokkel_tui::KeyPress::new(sokkel_tui::Key::Char('i')));
    field.handle(&mut st, sokkel_tui::KeyPress::new(sokkel_tui::Key::Char('n')));
    if let Some(r) = c.take(f, 1) {
        f.render_stateful_widget(&field, r, &mut st);
        let window = f.area();
        field.render_list(window, f.buffer_mut(), &mut st);
    }
    // The open list stands over the rows under the field.
    c.y += 6;
    // loadOptions: the app's search answers between frames; here a page with more to come, the
    // next loading, and a search that did not answer.
    let found: Vec<Reference> = all.iter().take(3).cloned().collect();
    let shown: Vec<(&str, ReferenceAnswer, u16)> = vec![
        (
            "loadOptions: a page found for \"in\", the next loading",
            ReferenceAnswer::new(found).more(true).loading_more(true),
            7,
        ),
        ("loadOptions: the search did not answer", ReferenceAnswer::failed(), 4),
    ];
    for (what, answer, below) in shown {
        c.note(f, look, what);
        let field = ReferenceField::new(look, None)
            .accept(["job"])
            .load(answer)
            .elapsed(240);
        let mut st = ReferenceState::new().focused(ReferenceFocus::Pick);
        field.handle(&mut st, sokkel_tui::KeyPress::new(sokkel_tui::Key::Enter));
        field.paste(&mut st, "in");
        if let Some(r) = c.take(f, 1) {
            f.render_stateful_widget(&field, r, &mut st);
            let window = f.area();
            field.render_list(window, f.buffer_mut(), &mut st);
        }
        c.y += below;
    }
}

fn inspector(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Inspector: component sections of property rows");
    let g = look.glyphs();
    let group = PropertyGroup::new(look);
    let all = things(look);

    // An open section with its box on, focus on the chevron, its rows.
    let menu = [
        PopupRow::Item(Item::new("Reset").icon(g.retry)),
        PopupRow::Separator,
        PopupRow::Item(Item::new("Remove").destructive()),
    ];
    let section = ComponentSection::new(look, "Retry policy")
        .icon(g.retry)
        .enabled(Some(true))
        .menu(menu.clone());
    let rows = 4;
    let Some(area) = c.take(f, section.height(rows)) else {
        return;
    };
    let mut st = SectionState::new().focused(SectionFocus::Chevron);
    f.render_stateful_widget(&section, area, &mut st);
    let body = section.body_area(area);
    let places = group.stack(body, &[1, 1, 1, 1]);
    let r0 = group.row("Attempts").scrub(true).hovered(true).required(true);
    f.render_widget(&r0, places[0]);
    let n = NumberField::new(look, "Attempts", Some(3.0))
        .bare(true)
        .scrub(true)
        .size(FieldSize::Sm)
        .min(0.0)
        .max(10.0);
    let mut ns = NumberState::new();
    ns.handle(Some(r0.label_area(places[0])));
    f.render_stateful_widget(&n, r0.control_area(places[0]), &mut ns);
    let r1 = group.row("Backoff");
    f.render_widget(&r1, places[1]);
    let v = VectorField::new(look, "Backoff", &[5.0, 30.0, 120.0])
        .size(FieldSize::Sm)
        .step(1.0);
    f.render_stateful_widget(&v, r1.control_area(places[1]), &mut VectorState::new());
    let r2 = group.row("Jitter");
    f.render_widget(&r2, places[2]);
    let s = SliderField::new(look, "Jitter", 20.0)
        .unit("%")
        .inline(true)
        .editable(true)
        .size(FieldSize::Sm);
    f.render_stateful_widget(&s, r2.control_area(places[2]), &mut SliderState::new());
    let r3 = group.row("Then run");
    f.render_widget(&r3, places[3]);
    let rf = ReferenceField::new(look, Some(all[3].clone())).size(FieldSize::Sm);
    f.render_stateful_widget(&rf, r3.control_area(places[3]), &mut ReferenceState::new());

    // Folded.
    let folded = ComponentSection::new(look, "Schedule").icon(g.clock).open(false);
    if let Some(area) = c.take(f, folded.height(3)) {
        f.render_stateful_widget(&folded, area, &mut SectionState::new());
    }

    // Off: its title muted and its body dimmed, its menu open.
    let off = ComponentSection::new(look, "Notifications")
        .icon(g.bell)
        .enabled(Some(false))
        .menu(menu);
    let Some(area) = c.take(f, off.height(2)) else {
        return;
    };
    let mut st = SectionState::new().focused(SectionFocus::Menu);
    off.handle(&mut st, sokkel_tui::KeyPress::new(sokkel_tui::Key::Enter));
    f.render_stateful_widget(&off, area, &mut st);
    let body = off.body_area(area);
    let places = group.stack(body, &[1, 1]);
    let r0 = group.row("Channel");
    f.render_widget(&r0, places[0]);
    let seg = Segmented::new(
        look,
        "Channel",
        [Segment::new("mail", "Mail"), Segment::new("chat", "Chat")],
    )
    .value(Some("mail"))
    .fill(true);
    f.render_stateful_widget(&seg, r0.control_area(places[0]), &mut SegmentedState::new());
    let r1 = group.row("Notify");
    f.render_widget(&r1, places[1]);
    let who = ReferenceField::new(look, Some(Reference::new("grace", "grace"))).size(FieldSize::Sm);
    f.render_stateful_widget(&who, r1.control_area(places[1]), &mut ReferenceState::new());
    off.dim_body(f.buffer_mut(), area);
    let window = f.area();
    off.render_menu(window, f.buffer_mut(), &st);
    c.y += 3;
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
    let first: [Section; 3] = [segmented, slider, inspector];
    let second: [Section; 3] = [number, vector, reference];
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

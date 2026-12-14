//! The fields sheet: the second batch of fields in their states (yes-no, time, date, computed,
//! secret, color), the repeated group, the period picker, the tree select and the code editor.
//! The popups each opens are drawn last, over what lies below.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    Clock, CodeEditor, ColorField, ColorFocus, ColorState, ComputedField, DateField, DateFocus, DateState, EditorState,
    EditorVariant, Key, KeyPress, Language, Look, Mark, MarkTone, PeriodFocus, PeriodPicker, PeriodState, PeriodType,
    RepeatedFocus, RepeatedGroup, RepeatedState, RequiredMark, SecretField, SecretFocus, SecretState, TextRole,
    TimeField, TimeFocus, TimeState, TreeFocus, TreeNode, TreeSelect, TreeState, YesNoField, YesNoFocus, YesNoState,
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
    /// A note over the next part, wrapped to the column.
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

fn yes_no(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Yes-no field");
    let rows: Vec<(&str, YesNoField, YesNoState)> = vec![
        (
            "unanswered",
            YesNoField::new(look, "Retry failed runs", None).help("Runs that fail are tried once more."),
            YesNoState::new(),
        ),
        (
            "answered, focus on No",
            YesNoField::new(look, "Notify grace", Some(false)),
            YesNoState::new().focused(YesNoFocus::No),
        ),
        (
            "required, an error",
            YesNoField::new(look, "Keep the export", Some(true))
                .required(RequiredMark::Star)
                .error(Some("Choose whether to keep it")),
            YesNoState::new(),
        ),
        (
            "yes only, disabled",
            YesNoField::new(look, "Archive harbor", Some(true))
                .yes_only(true)
                .disabled(true),
            YesNoState::new(),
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

fn computed(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Computed field");
    let rows = vec![
        (
            "a value, its formula",
            ComputedField::new(
                look,
                "Rows per run",
                Some("1,240"),
                "The rows imported divided by the runs that finished.",
            )
            .unit("rows")
            .formula("imported / finished"),
        ),
        (
            "pending",
            ComputedField::new(
                look,
                "Disk left on harbor",
                None::<String>,
                "The quota less what the exports hold.",
            ),
        ),
    ];
    for (what, field) in rows {
        c.note(f, look, what);
        let h = field.height(c.w - 2);
        if let Some(r) = c.take(f, h) {
            f.render_widget(&field, r);
        }
    }
}

fn secret(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Secret field");
    let mut typed = SecretState::new().focused(SecretFocus::Input);
    typed.set_typed("tidevann-token");
    let mut shown = SecretState::new().focused(SecretFocus::Reveal);
    shown.set_typed("hunter2");
    let field = SecretField::new(look, "Token");
    field.handle(&mut shown, KeyPress::new(Key::Enter));
    let mut replacing = SecretState::replacing().focused(SecretFocus::Cancel);
    replacing.set_typed("new");
    let rows: Vec<(&str, SecretField, SecretState)> = vec![
        (
            "nothing set, typing",
            SecretField::new(look, "Token").placeholder("Paste the token"),
            typed,
        ),
        (
            "revealed, focus on the reveal",
            SecretField::new(look, "Password"),
            shown,
        ),
        (
            "sealed, focus on Replace",
            SecretField::new(look, "Token").sealed(true).set_when("3 days ago"),
            SecretState::new().focused(SecretFocus::Replace),
        ),
        (
            "open for a new secret, focus on Cancel",
            SecretField::new(look, "Token").sealed(true),
            replacing,
        ),
        (
            "an error",
            SecretField::new(look, "Token").error(Some("The token has expired")),
            SecretState::new(),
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

/// The time fields; the open list is returned to be drawn last.
fn time(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Time field");
    let mut bad = TimeState::new().focused(TimeFocus::Input);
    bad.set_typed("25:00");
    TimeField::new(look, "Starts at", None).leave(&mut bad);
    let rows: Vec<(&str, TimeField, TimeState)> = vec![
        (
            "a time, its zone",
            TimeField::new(look, "Starts at", Some("21:30")).zone("UTC"),
            TimeState::new(),
        ),
        (
            "12-hour, empty",
            TimeField::new(look, "Starts at", None).clock(Clock::H12),
            TimeState::new(),
        ),
        ("unreadable once left", TimeField::new(look, "Starts at", None), bad),
        (
            "before its min",
            TimeField::new(look, "Ends at", Some("05:00")).min("06:00"),
            TimeState::new(),
        ),
    ];
    for (what, field, mut st) in rows {
        c.note(f, look, what);
        let h = field.height(c.w - 2);
        if let Some(r) = c.take(f, h) {
            f.render_stateful_widget(&field, r, &mut st);
        }
    }
    c.note(f, look, "the list open");
    let field = TimeField::new(look, "Starts at", Some("09:00"))
        .step(15)
        .min("08:00")
        .max("18:00");
    let mut st = TimeState::new().focused(TimeFocus::Pick);
    field.handle(&mut st, KeyPress::new(Key::Enter));
    field.handle(&mut st, KeyPress::new(Key::Down));
    let h = field.height(c.w - 2);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&field, r, &mut st);
        if let Some(list) = field.list(&st) {
            let a = list.area(f.area());
            c.y = c.y.max(a.bottom() + 1);
            f.render_widget(list, f.area());
        }
    }
}

fn date(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Date field");
    let rows: Vec<(&str, DateField, DateState)> = vec![
        (
            "a date, written DD.MM.YYYY",
            DateField::new(look, "Report day", Some("2026-11-30")).format("DD.MM.YYYY"),
            DateState::new(),
        ),
        (
            "after its max",
            DateField::new(look, "Report day", Some("2026-12-24")).max("2026-12-01"),
            DateState::new(),
        ),
    ];
    for (what, field, mut st) in rows {
        c.note(f, look, what);
        let h = field.height(c.w - 2);
        if let Some(r) = c.take(f, h) {
            f.render_stateful_widget(&field, r, &mut st);
        }
    }
    c.note(f, look, "the calendar open, today the 30th, the days after Dec 4 shut");
    let field = DateField::new(look, "Report day", Some("2026-11-24"))
        .today("2026-11-30")
        .max("2026-12-04");
    let mut st = DateState::new().focused(DateFocus::Pick);
    field.handle(&mut st, KeyPress::new(Key::Enter));
    field.handle(&mut st, KeyPress::new(Key::Right));
    let h = field.height(c.w - 2);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&field, r, &mut st);
        if let Some(cal) = field.calendar(&st) {
            let a = cal.area(f.area());
            c.y = c.y.max(a.bottom() + 1);
            f.render_widget(cal, f.area());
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
    let first: [Section; 6] = [yes_no, computed, secret, repeated, period, editor];
    let second: [Section; 4] = [time, date, color, tree];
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

const SWATCHES: [(&str, &str); 8] = [
    ("Harbor", "#1f6f8b"),
    ("Juniper", "#3a7d44"),
    ("Larkspur", "#6c5ce7"),
    ("Ember", "#d9534f"),
    ("Sand", "#e0b252"),
    ("Slate", "#5b6770"),
    ("Mist", "#c9d6df"),
    ("Ink", "#1b1f24"),
];

fn color(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Color field");
    let rows: Vec<(&str, ColorField, ColorState)> = vec![
        (
            "a color",
            ColorField::new(look, "Accent for harbor", Some("#1f6f8b")),
            ColorState::new(),
        ),
        (
            "empty, required",
            ColorField::new(look, "Accent for juniper", None).required(RequiredMark::Star),
            ColorState::new(),
        ),
        (
            "with alpha: the hex, then its percent",
            ColorField::new(look, "Highlight for harbor", Some("#1f6f8b80")).alpha(true),
            ColorState::new(),
        ),
    ];
    for (what, field, mut st) in rows {
        c.note(f, look, what);
        let h = field.height(c.w - 2);
        if let Some(r) = c.take(f, h) {
            f.render_stateful_widget(&field, r, &mut st);
        }
    }
    c.note(f, look, "the picker open with its alpha row, focus on a swatch");
    let field = ColorField::new(look, "Accent for larkspur", Some("#6c5ce7cc"))
        .alpha(true)
        .swatches(SWATCHES);
    let mut st = ColorState::new().focused(ColorFocus::Swatch);
    field.handle(&mut st, KeyPress::new(Key::Enter));
    field.handle(&mut st, KeyPress::new(Key::Tab));
    field.handle(&mut st, KeyPress::new(Key::Tab));
    field.handle(&mut st, KeyPress::new(Key::Tab));
    field.handle(&mut st, KeyPress::new(Key::Right));
    let h = field.height(c.w - 2);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&field, r, &mut st);
        if let Some(p) = field.picker(&st) {
            let a = p.area(f.area());
            c.y = c.y.max(a.bottom() + 1);
            f.render_widget(p, f.area());
        }
    }
}

/// A row's fields as an app draws them in the room the group gives: here one line of words.
fn row_words(f: &mut Frame, look: &Look, st: &RepeatedState, words: &[&str]) {
    let style = TextRole::Body.style(look).fg(look.token("foreground"));
    for (fa, w) in st.field_areas().iter().zip(words) {
        if fa.bottom() <= f.area().bottom() {
            f.buffer_mut().set_stringn(fa.x, fa.y, w, fa.width as usize, style);
        }
    }
}

fn repeated(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Repeated group");
    c.note(f, look, "two rows, focus on the first row's Move down");
    let group = RepeatedGroup::new(look, "Steps", [1, 1])
        .description("Each step runs after the one before it.")
        .required(RequiredMark::Star)
        .adds(true)
        .removes(true)
        .moves(true)
        .min(1)
        .max(4);
    let mut st = RepeatedState::new().focused(RepeatedFocus::MoveDown(0));
    let h = group.height(c.w - 2);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&group, r, &mut st);
        row_words(f, look, &st, &["Job: nightly-export", "Job: rebuild-index"]);
    }
    c.note(
        f,
        look,
        "inside a RepeatedDrag: the second row picked up by its grip and moved up a place",
    );
    let group = RepeatedGroup::new(look, "Steps", [1, 1, 1]).moves(true).drags(true);
    let mut st = RepeatedState::new().focused(RepeatedFocus::Grip(1));
    group.handle(&mut st, KeyPress::new(Key::Char(' ')));
    group.handle(&mut st, KeyPress::new(Key::Up));
    let h = group.height(c.w - 2);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&group, r, &mut st);
        row_words(
            f,
            look,
            &st,
            &["Job: rebuild-index", "Job: nightly-export", "Job: send-digest"],
        );
    }
    c.y -= 1;
    c.note(f, look, &group.tip(&st).unwrap_or_default());
    c.y += 1;
    c.note(f, look, "read only, an issue for the whole group");
    let group = RepeatedGroup::new(look, "Recipients", [1])
        .adds(true)
        .removes(true)
        .error(Some("Add at least two recipients"))
        .read_only(true);
    let mut st = RepeatedState::new();
    let h = group.height(c.w - 2);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&group, r, &mut st);
        row_words(f, look, &st, &["ada@example.org"]);
    }
}

fn period(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Period picker");
    let rows: Vec<(&str, PeriodPicker, PeriodState)> = vec![
        (
            "a month chosen",
            PeriodPicker::new(look, "Report period", PeriodType::Monthly, Some("202610")).today("2026-11-30"),
            PeriodState::new(),
        ),
        (
            "an older week, on the typed input",
            PeriodPicker::new(look, "Week", PeriodType::Weekly, Some("2025W12")).today("2026-11-30"),
            PeriodState::new(),
        ),
    ];
    for (what, p, mut st) in rows {
        c.note(f, look, what);
        let h = p.height(c.w - 2, &st);
        if let Some(r) = c.take(f, h) {
            f.render_stateful_widget(&p, r, &mut st);
        }
    }
    c.note(f, look, "typed, refused: an id of another type");
    let p = PeriodPicker::new(look, "Quarter", PeriodType::Quarterly, None).today("2026-11-30");
    let mut st = PeriodState::new().focused(PeriodFocus::Typed);
    st.set_typed("2026W45");
    let h = p.height(c.w - 2, &st);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&p, r, &mut st);
    }
    c.note(f, look, "the list open");
    let p = PeriodPicker::new(look, "Report period", PeriodType::Quarterly, Some("2026Q3")).today("2026-11-30");
    let mut st = PeriodState::new().focused(PeriodFocus::Trigger);
    p.handle(&mut st, KeyPress::new(Key::Enter));
    p.handle(&mut st, KeyPress::new(Key::Down));
    let h = p.height(c.w - 2, &st);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&p, r, &mut st);
        if let Some(list) = p.list(&st) {
            let a = list.area(f.area());
            c.y = c.y.max(a.bottom() + 1);
            f.render_widget(list, f.area());
        }
    }
}

fn hosts() -> Vec<TreeNode> {
    vec![
        TreeNode::branch(
            "harbor",
            "harbor",
            [
                TreeNode::leaf("harbor-db", "db.harbor.example.org").meta("3"),
                TreeNode::leaf("harbor-web", "web.harbor.example.org").meta("12"),
            ],
        ),
        TreeNode::branch(
            "juniper",
            "juniper",
            [
                TreeNode::leaf("juniper-db", "db.juniper.example.org").meta("2"),
                TreeNode::leaf("juniper-cache", "cache.juniper.example.org"),
            ],
        ),
        TreeNode::lazy("larkspur", "larkspur"),
    ]
}

fn tree(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Tree select");
    let rows: Vec<(&str, TreeSelect, TreeState)> = vec![
        (
            "one choice, its path",
            TreeSelect::new(look, "Host", hosts()).value(["harbor-web"]),
            TreeState::new(),
        ),
        (
            "several, their count, focused",
            TreeSelect::new(look, "Hosts", hosts())
                .multiple(true)
                .value(["harbor-db", "juniper-db"]),
            TreeState::new().focused(TreeFocus::Trigger),
        ),
    ];
    for (what, s, mut st) in rows {
        c.note(f, look, what);
        let h = s.height(c.w - 2);
        if let Some(r) = c.take(f, h) {
            f.render_stateful_widget(&s, r, &mut st);
        }
    }
    c.note(f, look, "open, multiple: a branch's dash, a shut row");
    let s = TreeSelect::new(look, "Hosts", hosts())
        .multiple(true)
        .value(["harbor-db"])
        .unavailable("juniper-cache", "Retired");
    let mut st = TreeState::new().focused(TreeFocus::Trigger);
    s.handle(&mut st, KeyPress::new(Key::Enter));
    st.expand("juniper");
    s.handle(&mut st, KeyPress::new(Key::Down));
    let h = s.height(c.w - 2);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&s, r, &mut st);
        if let Some(p) = s.popup(&st) {
            let a = p.area(f.area());
            c.y = c.y.max(a.bottom() + 1);
            f.render_widget(p, f.area());
        }
    }
    c.note(f, look, "a search: the matches with their paths");
    let s = TreeSelect::new(look, "Host", hosts()).optional(true);
    let mut st = TreeState::new().focused(TreeFocus::Trigger);
    s.handle(&mut st, KeyPress::new(Key::Enter));
    st.set_query("db");
    let h = s.height(c.w - 2);
    if let Some(r) = c.take(f, h) {
        f.render_stateful_widget(&s, r, &mut st);
        if let Some(p) = s.popup(&st) {
            let a = p.area(f.area());
            c.y = c.y.max(a.bottom() + 1);
            f.render_widget(p, f.area());
        }
    }
}

const DOC: &str = "{\n  \"job\": \"nightly-export\",\n  \"retries\": 3,\n  \"notify\": true,\n  \"hosts\": [\"db.harbor.example.org\", \"cache.harbor.example.org\"]\n}";

fn editor(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Code editor");
    c.note(f, look, "JSON, focused, a value marked with a message");
    let e = CodeEditor::new(look)
        .language(Language::Json)
        .marks([Mark::range(3, 14, 15, MarkTone::Error).message("Expected a string")]);
    let mut st = EditorState::new(DOC).focused(true);
    st.set_caret(3, 5);
    if let Some(r) = c.take(f, 6) {
        f.render_stateful_widget(&e, r, &mut st);
    }
    c.note(
        f,
        look,
        "a selection over two lines; the caret by a bracket, its partner marked",
    );
    let e = CodeEditor::new(look).language(Language::Json);
    let mut st = EditorState::new(DOC).focused(true);
    st.select((2, 11), (3, 12));
    if let Some(r) = c.take(f, 6) {
        f.render_stateful_widget(&e, r, &mut st);
    }
    let mut st = EditorState::new(DOC).focused(true);
    st.set_caret(1, 2);
    if let Some(r) = c.take(f, 6) {
        f.render_stateful_widget(&e, r, &mut st);
    }
    c.note(f, look, "find and replace, the current match selected, Next focused");
    let e = CodeEditor::new(look).language(Language::Json).search(true);
    let mut st = EditorState::new(DOC).focused(true);
    st.open_find("harbor");
    e.handle(&mut st, KeyPress::new(Key::Enter));
    e.handle(&mut st, KeyPress::new(Key::Tab));
    if let Some(r) = c.take(f, 8) {
        f.render_stateful_widget(&e, r, &mut st);
    }
    c.note(f, look, "YAML in a pane, a line marked");
    let e = CodeEditor::new(look)
        .language(Language::Yaml)
        .variant(EditorVariant::Pane)
        .marks([Mark::line(2, MarkTone::Warning)]);
    let mut st = EditorState::new("# rebuild-index\nschedule: \"0 3 * * *\"\nowner: grace\nenabled: yes");
    if let Some(r) = c.take(f, 4) {
        f.render_stateful_widget(&e, r, &mut st);
    }
    c.note(f, look, "the line variant, a query");
    let e = CodeEditor::new(look)
        .language(Language::Sql)
        .variant(EditorVariant::Line)
        .runs(true);
    let mut st = EditorState::new("select job, state from runs where state = 'failed' limit 20");
    if let Some(r) = c.take(f, 1) {
        f.render_stateful_widget(&e, r, &mut st);
    }
}

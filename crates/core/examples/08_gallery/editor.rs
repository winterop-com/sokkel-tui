//! The editor sheet, in preview: the code editor's find bar with its regexp switch and a button
//! under the pointer, a folded block and its mark under the pointer, markdown with its `[[links]]`
//! underlined while Ctrl is held, a schema's problems, completion list and tooltip, and the reading
//! aids: bracket colors, indent guides, a wrapped line, jq and Jinja colored.

use ratatui::{
    Frame,
    layout::{Position, Rect},
};
use sokkel_tui::{
    CodeEditor, Completion, EditorState, EditorVariant, HOVER_MS, Key, KeyPress, Language, Look, Pointer, PointerKind,
    TextRole, text,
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

/// Draw an editor, move the pointer to where `at` finds on the drawn text, and draw it again.
fn under_pointer(
    f: &mut Frame,
    e: &CodeEditor,
    st: &mut EditorState,
    r: Rect,
    at: impl Fn(&mut Frame, Rect) -> Option<Position>,
    ctrl: bool,
) {
    f.render_stateful_widget(e, r, st);
    if let Some(p) = at(f, r) {
        let mut over = Pointer::new(PointerKind::Move, p);
        if ctrl {
            over = over.ctrl();
        }
        e.pointer(st, over);
        f.render_stateful_widget(e, r, st);
    }
}

/// Where a piece of text first stands in a rect's rows.
fn find(f: &mut Frame, r: Rect, words: &str) -> Option<Position> {
    let buf = f.buffer_mut();
    for y in r.y..r.bottom() {
        let row: String = (r.x..r.right()).map(|x| buf[(x, y)].symbol()).collect();
        if let Some(i) = row.find(words) {
            return Some(Position::new(r.x + row[..i].chars().count() as u16, y));
        }
    }
    None
}

const JOB: &str = "{\n  \"job\": \"nightly-export\",\n  \"steps\": [\n    { \"run\": \"export\", \"to\": \"db.harbor.example.org\" },\n    { \"run\": \"notify\", \"people\": [\"ada\", \"grace\"] }\n  ],\n  \"retries\": 3\n}";

fn find_bar(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Find and replace");
    c.note(f, look, "regexp on, the current match selected, next under the pointer");
    let e = CodeEditor::new(look).language(Language::Json).search(true);
    let mut st = EditorState::new(JOB).focused(true);
    st.open_find(r"\w+\.example\.org");
    for _ in 0..4 {
        e.handle(&mut st, KeyPress::new(Key::Tab));
    }
    e.handle(&mut st, KeyPress::new(Key::Char(' ')));
    e.handle(&mut st, KeyPress::ctrl(Key::Char('g')));
    let rows = if c.w >= 100 { 7 } else { 9 };
    if let Some(r) = c.take(f, rows) {
        under_pointer(f, &e, &mut st, r, |f, r| find(f, r, "next"), false);
    }
}

fn folding(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Folding");
    c.note(
        f,
        look,
        "the steps folded by Ctrl+., its placeholder where the block was",
    );
    let e = CodeEditor::new(look).language(Language::Json).folding(true);
    let mut st = EditorState::new(JOB).focused(true);
    st.set_caret(3, 3);
    e.handle(&mut st, KeyPress::ctrl(Key::Char('.')));
    if let Some(r) = c.take(f, 5) {
        f.render_stateful_widget(&e, r, &mut st);
    }
    c.note(
        f,
        look,
        "open, the steps' mark under the pointer; YAML in a pane, folded by indent",
    );
    let mut st = EditorState::new(JOB);
    if let Some(r) = c.take(f, 8) {
        let mark = look.glyphs().chevron_down;
        under_pointer(
            f,
            &e,
            &mut st,
            r,
            |f, r| find(f, Rect::new(r.x, r.y + 2, r.width, 1), mark),
            false,
        );
    }
    let y = CodeEditor::new(look)
        .language(Language::Yaml)
        .variant(EditorVariant::Pane)
        .folding(true);
    let mut st = EditorState::new("job: rebuild-index\nsteps:\n  - run: export\n  - run: notify\nowner: grace");
    st.set_caret(2, 1);
    y.handle(&mut st, KeyPress::ctrl(Key::Char('.')));
    st.set_caret(5, 1);
    if let Some(r) = c.take(f, 3) {
        f.render_stateful_widget(&y, r, &mut st);
    }
}

const FILTER: &str =
    "def late: .runs[] | select(.state == \"failed\");\n[late | {job, at: .started}] | @csv \"\\(.job)\"";

const TEMPLATE: &str =
    "{# the digest #}\n{% for run in runs if run.failed %}\n  {{ run.job | upper }} at {{ run.at }}\n{% endfor %}";

const PROMPT: &str = "Summarize the failed runs of nightly-export for ada and grace, one line each, with the host and the time it stopped.";

fn reading(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Reading aids");
    c.note(f, look, "bracket colors by depth and indent guides");
    let e = CodeEditor::new(look)
        .language(Language::Json)
        .bracket_colors(true)
        .indent_guides(true);
    let mut st = EditorState::new(JOB);
    if let Some(r) = c.take(f, 8) {
        f.render_stateful_widget(&e, r, &mut st);
    }
    c.note(f, look, "jq and Jinja colored");
    let q = CodeEditor::new(look).language(Language::Jq);
    let mut st = EditorState::new(FILTER);
    if let Some(r) = c.take(f, 2) {
        f.render_stateful_widget(&q, r, &mut st);
    }
    let j = CodeEditor::new(look).language(Language::Jinja);
    let mut st = EditorState::new(TEMPLATE);
    if let Some(r) = c.take(f, 4) {
        f.render_stateful_widget(&j, r, &mut st);
    }
    c.note(f, look, "a long line wrapped at the edge, the caret on its second row");
    let w = CodeEditor::new(look).wrap(true);
    let mut st = EditorState::new(PROMPT).focused(true);
    st.set_caret(0, 0);
    if let Some(r) = c.take(f, 3) {
        f.render_stateful_widget(&w, r, &mut st);
        w.handle(&mut st, KeyPress::new(Key::Down));
        f.render_stateful_widget(&w, r, &mut st);
    }
}

const NOTE: &str = "# Harbor\n\nThe nightly export runs at two; see [[Nightly export#Steps|the steps]].\n- Owner: ada, with [[grace]]\n> Pause it before a `rebuild-index`. #ops";

fn links(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Markdown and links");
    c.note(
        f,
        look,
        "a note, Ctrl held over it: its [[links]] underlined, Ctrl with a press follows one",
    );
    let e = CodeEditor::new(look)
        .language(Language::Markdown)
        .follows(true)
        .folding(true);
    let mut st = EditorState::new(NOTE);
    if let Some(r) = c.take(f, 5) {
        under_pointer(f, &e, &mut st, r, |f, r| find(f, r, "Harbor"), true);
    }
}

fn job_schema() -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "required": ["job"],
        "additionalProperties": false,
        "properties": {
            "job": { "type": "string", "description": "The job's name, as the runs list it." },
            "owner": { "enum": ["ada", "grace", "linus", "margaret"] },
            "retries": { "type": "integer", "minimum": 0, "maximum": 5, "default": 3 },
            "retry": {
                "type": "object",
                "required": ["attempts", "backoff"],
                "properties": {
                    "attempts": { "type": "integer" },
                    "backoff": { "enum": ["linear", "exponential"] }
                }
            }
        }
    })
}

fn checks(f: &mut Frame, look: &Look, c: &mut Column) {
    c.heading(f, look, "Schema, completion and hover");
    let schema = job_schema();
    c.note(f, look, "JSON checked as it is typed, the caret on a problem");
    let e = CodeEditor::new(look).language(Language::Json).schema(&schema);
    let mut st =
        EditorState::new("{\n  \"job\": \"nightly-export\",\n  \"retries\": 9,\n  \"host\": \"db\"\n}").focused(true);
    st.set_caret(3, 15);
    if let Some(r) = c.take(f, 5) {
        f.render_stateful_widget(&e, r, &mut st);
    }
    c.note(f, look, "the owner's values offered by Ctrl+Space, the second chosen");
    let mut st = EditorState::new("{\n  \"job\": \"sync-inventory\",\n  \"owner\": \n}").focused(true);
    st.set_caret(3, 12);
    e.handle(&mut st, KeyPress::ctrl(Key::Char(' ')));
    e.handle(&mut st, KeyPress::new(Key::Down));
    let list = c.take(f, 4);
    c.y += 3;
    if let Some(r) = list {
        f.render_stateful_widget(&e, r, &mut st);
        let window = f.area();
        e.render_popups(window, f.buffer_mut(), &st);
    }
    c.note(
        f,
        look,
        "YAML, the pointer resting on a key: what the schema says of it",
    );
    let y = CodeEditor::new(look)
        .language(Language::Yaml)
        .schema(&schema)
        .completions([Completion::new("nightly-export")]);
    let mut st = EditorState::new("job: rebuild-index\nretries: 2");
    // Room over it for the tooltip.
    c.y += 4;
    if let Some(r) = c.take(f, 3) {
        f.render_stateful_widget(&y, r, &mut st);
        if let Some(p) = find(f, Rect::new(r.x, r.y, r.width, 1), "job") {
            y.pointer(&mut st, Pointer::new(PointerKind::Move, Position::new(p.x + 1, p.y)));
            y.tick(&mut st, 0);
            y.tick(&mut st, HOVER_MS);
            let window = f.area();
            y.render_popups(window, f.buffer_mut(), &st);
        }
    }
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        ratatui::style::Style::new()
            .bg(look.token("background"))
            .fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let y0 = area.y + 1;
    let wide = area.width >= 100;
    let w = area.width - 4;
    let mut top = Column { x: x0, y: y0, w };
    find_bar(f, look, &mut top);
    let half = if wide { (area.width - 6) / 2 } else { w };
    let mut left = Column {
        x: x0,
        y: top.y,
        w: half,
    };
    folding(f, look, &mut left);
    left.y += 1;
    reading(f, look, &mut left);
    let mut right = if wide {
        Column {
            x: x0 + half + 2,
            y: top.y,
            w: half,
        }
    } else {
        Column { x: x0, y: left.y, w }
    };
    links(f, look, &mut right);
    right.y += 1;
    checks(f, look, &mut right);
}

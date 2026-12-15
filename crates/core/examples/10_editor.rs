//! 10: the code editor. A job's definition in JSON, edited in a real terminal: the selection, the
//! bracket matching the one at the caret, copy, cut and paste, the find and replace bar, and
//! folding.
//!
//! Usage: cargo run --example 10_editor [-- light]
//! Keys: type to edit; Shift with an arrow, Home or End selects, Ctrl+A everything, Ctrl+L a line
//! (again for the next); Ctrl+C, Ctrl+X and Ctrl+V copy, cut and paste; Ctrl+F finds, F3 or
//! Ctrl+G goes to the next match; Ctrl+. folds the block at the caret and Ctrl+Shift+. unfolds it
//! (where the terminal reports them), as a press on the fold mark does; a press puts the caret, a
//! drag selects, the wheel scrolls; Ctrl+Enter saves; Escape then Tab leaves the editor for Save.
//! Ctrl+Q quits, and Ctrl+C while nothing is selected.

use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{StatefulWidget, Widget};
use sokkel_tui::app;
use sokkel_tui::{
    Button, CodeEditor, EditorEvent, EditorState, Fact, Focus, FocusId, Key, KeyPress, Language, Look, NoteTone,
    Pointer, PointerKind, StatusLine, TextRole, Tip,
};

const EDITOR: &str = "editor";
const SAVE: &str = "save";

const DOC: &str = r#"{
  "job": "nightly-export",
  "schedule": "0 2 * * *",
  "owner": "ada",
  "project": "harbor",
  "steps": [
    { "run": "export", "target": "db.harbor.example.org" },
    { "run": "notify", "people": ["ada", "grace"] }
  ],
  "retries": 3
}"#;

struct App {
    look: Look,
    focus: Focus,
    doc: EditorState,
    saved: Option<String>,
    quit: bool,
}

/// The editor: JSON, with the find bar and folding, Ctrl+Enter saving.
fn editor(look: &Look) -> CodeEditor<'_> {
    CodeEditor::new(look)
        .language(Language::Json)
        .search(true)
        .folding(true)
        .runs(true)
}

impl App {
    fn key(&mut self, key: KeyPress) {
        if key.ctrl && key.key == Key::Char('q') {
            self.quit = true;
            return;
        }
        let at = |n: &str| FocusId::new(n);
        if self.focus.is(at(EDITOR)) {
            let editor = editor(&self.look);
            match editor.handle(&mut self.doc, key) {
                EditorEvent::Run => self.saved = Some("Saved nightly-export.".into()),
                EditorEvent::Copied => self.saved = Some("Copied.".into()),
                EditorEvent::Ignored if matches!(key.key, Key::Tab | Key::BackTab) => {
                    self.focus.handle(key);
                }
                EditorEvent::ValueChange => self.saved = None,
                _ => {}
            }
            return;
        }
        if self.focus.handle(key) {
            return;
        }
        if self.focus.is(at(SAVE)) && key.is_press() {
            self.saved = Some("Saved nightly-export.".into());
        } else if key.is(Key::Escape) {
            self.quit = true;
        }
    }

    fn draw(&mut self, f: &mut ratatui::Frame) {
        let look = &self.look;
        let area = f.area();
        f.buffer_mut().set_style(
            area,
            Style::new().bg(look.token("background")).fg(look.token("foreground")),
        );
        let at = |n: &str| FocusId::new(n);
        let w = area.width.saturating_sub(4).min(96);
        let x = area.x + 2;
        let y = area.y + 1;
        f.buffer_mut().set_string(
            x,
            y,
            "nightly-export",
            TextRole::PageTitle.style(look).fg(look.token("foreground")),
        );
        let fh = StatusLine::height(look);
        let h = area.height.saturating_sub(y + 3 + 2 + fh).max(3);

        self.focus.begin();
        self.doc.focused = self.focus.is(at(EDITOR));
        let r = Rect::new(x, y + 2, w, h);
        self.focus.text_stop(at(EDITOR), r);
        let editor = editor(look);
        (&editor).render(r, f.buffer_mut(), &mut self.doc);
        let tip = self.doc.focused.then(|| editor.tip(&self.doc)).flatten();

        let save = Button::new(look, "Save").focused(self.focus.ring(at(SAVE)));
        let sr = Rect::new(x + w - save.width(), y + 3 + h, save.width(), 1);
        self.focus.stop(at(SAVE), sr);
        (&save).render(sr, f.buffer_mut());
        self.focus.end();

        if let Some(said) = &self.saved {
            let style = TextRole::Body.style(look).fg(look.token("status-succeeded-ink"));
            f.buffer_mut().set_string(x, y + 3 + h, said, style);
        }
        if let Some(p) = self.doc.cursor_position() {
            f.set_cursor_position(p);
        }
        let (line, col) = self.doc.caret();
        let foot = StatusLine::new(look)
            .note("Ctrl+F finds  Ctrl+Q quits", NoteTone::Plain)
            .tip(tip.map(|words| Tip { words, shortcut: None }))
            .facts([Fact::labeled("at", format!("{line}:{col}")).code()]);
        f.render_widget(
            &foot,
            Rect::new(area.x, area.bottom().saturating_sub(fh), area.width, fh),
        );
    }
}

impl app::Program for App {
    fn look(&self) -> &Look {
        &self.look
    }

    fn draw(&mut self, f: &mut ratatui::Frame) {
        App::draw(self, f);
    }

    fn key(&mut self, key: KeyPress) -> bool {
        App::key(self, key);
        self.quit
    }

    fn paste(&mut self, text: &str) {
        if self.focus.is(FocusId::new(EDITOR)) {
            let editor = editor(&self.look);
            editor.paste(&mut self.doc, text);
        }
    }

    fn pointer(&mut self, p: Pointer) {
        if p.kind == PointerKind::Press
            && let Some(id) = self.focus.press(p.at)
            && id == FocusId::new(SAVE)
        {
            self.saved = Some("Saved nightly-export.".into());
        }
        let editor = editor(&self.look);
        if self.focus.is(FocusId::new(EDITOR)) || p.kind == PointerKind::Move {
            editor.pointer(&mut self.doc, p);
        }
    }

    fn copies(&self) -> bool {
        self.focus.is(FocusId::new(EDITOR)) && self.doc.selected().is_some()
    }

    fn done(&self) -> bool {
        self.quit
    }
}

fn main() -> std::io::Result<()> {
    let mut focus = Focus::new();
    focus.set(FocusId::new(EDITOR));
    let mut app = App {
        look: app::look_from_args("tidevann"),
        focus,
        doc: EditorState::new(DOC),
        saved: None,
        quit: false,
    };
    app::run(&mut app)
}

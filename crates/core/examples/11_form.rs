//! 11: a form drawn from a JSON Schema. One Tidevann job's settings: its job, schedule, timeout, a
//! switch, an address, the host it runs on (a reference), a nested retry policy with a vector and
//! a slider, a color, and its labels edited as JSON.
//!
//! Usage: cargo run --example 11_form [-- light] [-- inline]
//! Keys: Tab and Shift+Tab move between the fields; each field keeps its part's keys (Space turns
//! a switch, Enter opens a select, Up and Down step a number); Ctrl+L switches the grid and the
//! inline rows; Ctrl+S submits, so every issue is said; Ctrl+Q quits. The wheel scrolls.

use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::StatefulWidget;
use serde_json::{Value, json};
use sokkel_tui::app;
use sokkel_tui::{
    Fact, Key, KeyPress, Look, NoteTone, Pointer, Reference, SchemaForm, SchemaFormLayout, SchemaFormState, StatusLine,
    TextRole,
};

fn schema() -> Value {
    json!({
        "type": "object",
        "required": ["job", "schedule"],
        "properties": {
            "job": {
                "title": "Job",
                "type": "string",
                "enum": ["nightly-export", "sync-inventory", "rebuild-index", "send-digest", "import-orders"]
            },
            "schedule": {
                "title": "Schedule",
                "type": "string",
                "maxLength": 64,
                "description": "When it runs, as cron writes it.",
                "examples": ["0 2 * * *"]
            },
            "timeout": {
                "title": "Timeout",
                "type": "integer",
                "minimum": 1,
                "maximum": 3600,
                "default": 600,
                "description": "Seconds a run may take."
            },
            "enabled": {"title": "Enabled", "type": "boolean", "default": true, "description": "Runs on its schedule while on."},
            "notify": {"title": "Notify", "type": "string", "format": "email", "description": "Who hears of a failed run."},
            "host": {"title": "Runs on", "type": "string", "x-widget": "reference", "x-accept": "host"},
            "retry": {
                "title": "Retry policy",
                "type": "object",
                "description": "What happens after a failed run.",
                "properties": {
                    "attempts": {"title": "Attempts", "type": "integer", "minimum": 0, "maximum": 10, "default": 3},
                    "backoff": {"title": "Backoff", "type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
                    "jitter": {"title": "Jitter", "type": "number", "minimum": 0, "maximum": 100, "x-widget": "slider"}
                }
            },
            "color": {"title": "Color", "type": "string", "format": "color"},
            "labels": {"title": "Labels", "type": "array", "items": {"type": "string"}}
        }
    })
}

struct App {
    look: Look,
    schema: Value,
    hosts: Vec<Reference>,
    layout: SchemaFormLayout,
    state: SchemaFormState,
    said: Option<String>,
    window: Rect,
    quit: bool,
}

/// The form as the app draws it, borrowing the look and the schema alone so the state stays free.
fn form_of<'a>(look: &'a Look, schema: &'a Value, layout: SchemaFormLayout, hosts: &[Reference]) -> SchemaForm<'a> {
    SchemaForm::new(look, schema)
        .layout(layout)
        .references(hosts.iter().cloned())
        .fallbacks(layout == SchemaFormLayout::Grid)
}

impl App {
    fn key(&mut self, key: KeyPress) {
        if app::quits(key) {
            self.quit = true;
            return;
        }
        if key.ctrl && key.key == Key::Char('l') {
            self.layout = match self.layout {
                SchemaFormLayout::Grid => SchemaFormLayout::Inline,
                SchemaFormLayout::Inline => SchemaFormLayout::Grid,
            };
            return;
        }
        if key.ctrl && key.key == Key::Char('s') {
            let form = SchemaForm::new(&self.look, &self.schema);
            let ok = self.state.submit(&form);
            self.said = Some(if ok {
                "Saved.".into()
            } else {
                "Some fields need a look.".into()
            });
            return;
        }
        let form = form_of(&self.look, &self.schema, self.layout, &self.hosts);
        if form.handle(&mut self.state, key) == sokkel_tui::SchemaFormEvent::Ignored
            && matches!(key.key, Key::Tab | Key::BackTab)
        {
            // Past either end: round to the other.
            form.focus(&mut self.state, key.key == Key::BackTab);
        }
    }

    fn draw(&mut self, f: &mut ratatui::Frame) {
        let look = self.look.clone();
        let area = f.area();
        f.buffer_mut().set_style(
            area,
            Style::new().bg(look.token("background")).fg(look.token("foreground")),
        );
        let x = area.x + 2;
        f.buffer_mut().set_string(
            x,
            area.y + 1,
            "nightly-export",
            TextRole::PageTitle.style(&look).fg(look.token("foreground")),
        );
        let fh = StatusLine::height(&look);
        let w = area
            .width
            .saturating_sub(4)
            .min(if self.layout == SchemaFormLayout::Inline {
                60
            } else {
                100
            });
        let body = Rect::new(x, area.y + 3, w, area.height.saturating_sub(4 + fh));
        let form = form_of(&self.look, &self.schema, self.layout, &self.hosts);
        form.render(body, f.buffer_mut(), &mut self.state);
        let window = f.area();
        self.window = window;
        form.render_overlays(window, f.buffer_mut(), &mut self.state);
        if let Some(p) = self.state.cursor_position() {
            f.set_cursor_position(p);
        }
        let tip = form.tip(&self.state);
        let note = self
            .said
            .clone()
            .unwrap_or_else(|| "Tab moves  Ctrl+L layout  Ctrl+S submit  Ctrl+Q quits".into());
        let foot = StatusLine::new(&look)
            .note(note, NoteTone::Plain)
            .tip(tip)
            .facts([Fact::labeled("theme", look.theme()).code()]);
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

    fn pointer(&mut self, p: Pointer) {
        form_of(&self.look, &self.schema, self.layout, &self.hosts).pointer(&mut self.state, self.window, p);
    }

    fn paste(&mut self, text: &str) {
        form_of(&self.look, &self.schema, self.layout, &self.hosts).paste(&mut self.state, text);
    }

    fn done(&self) -> bool {
        self.quit
    }
}

fn main() -> std::io::Result<()> {
    let look = app::look_from_args("tidevann");
    let g = look.glyphs();
    let hosts = ["db1", "db2", "worker1"]
        .into_iter()
        .map(|h| {
            Reference::new(h, format!("{h}.example.org"))
                .kind("host")
                .icon(g.settings)
        })
        .collect();
    let layout = if std::env::args().any(|a| a == "inline") {
        SchemaFormLayout::Inline
    } else {
        SchemaFormLayout::Grid
    };
    let schema = schema();
    let state = SchemaFormState::new(sokkel_tui::schema_form::initial_value(&schema));
    let mut app = App {
        look,
        schema,
        hosts,
        layout,
        state,
        said: None,
        window: Rect::default(),
        quit: false,
    };
    app::run(&mut app)
}

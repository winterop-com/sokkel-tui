//! The form sheet: the switch in its states, the switch field, the bare text field, and the schema
//! form drawn from one Tidevann job's schema in both layouts: the grid (two columns, a nested
//! object's box, issues shown once left, a required field missing once submitted) and the inline
//! rows of an inspector (property rows, a component section, the widgets), with the fold.

use ratatui::{Frame, layout::Rect, style::Style};
use serde_json::{Value, json};
use sokkel_tui::{
    FieldFocus, FieldState, Issue, Key, KeyPress, Look, Reference, SchemaForm, SchemaFormLayout, SchemaFormState,
    Switch, SwitchField, SwitchSize, TextField, TextRole, text,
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

/// One job's settings: every kind the form draws.
pub fn schema() -> Value {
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
            "enabled": {
                "title": "Enabled",
                "type": "boolean",
                "default": true,
                "description": "Runs on its schedule while on."
            },
            "notify": {
                "title": "Notify",
                "type": "string",
                "format": "email",
                "description": "Who hears of a failed run."
            },
            "host": {
                "title": "Runs on",
                "type": "string",
                "x-widget": "reference",
                "x-accept": "host"
            },
            "retry": {
                "title": "Retry policy",
                "type": "object",
                "description": "What happens after a failed run.",
                "properties": {
                    "attempts": {"title": "Attempts", "type": "integer", "minimum": 0, "maximum": 10, "default": 3},
                    "backoff": {
                        "title": "Backoff",
                        "type": "array",
                        "items": {"type": "number"},
                        "minItems": 3,
                        "maxItems": 3
                    },
                    "jitter": {"title": "Jitter", "type": "number", "minimum": 0, "maximum": 100, "x-widget": "slider"}
                }
            },
            "color": {"title": "Color", "type": "string", "format": "color"},
            "labels": {"title": "Labels", "type": "array", "items": {"type": "string"}}
        }
    })
}

pub fn hosts(look: &Look) -> Vec<Reference> {
    let g = look.glyphs();
    ["db1", "db2", "worker1"]
        .into_iter()
        .map(|h| {
            Reference::new(h, format!("{h}.example.org"))
                .kind("host")
                .icon(g.settings)
        })
        .collect()
}

fn blocks(f: &mut Frame, look: &Look, x: u16, mut y: u16, w: u16) -> u16 {
    heading(f, look, x, y, "Switch");
    y += 2;
    let row: [(&str, Switch); 6] = [
        ("off", Switch::new(look, false, "Notify")),
        ("on", Switch::new(look, true, "Notify")),
        ("focus", Switch::new(look, true, "Notify").focused(true)),
        ("sm", Switch::new(look, false, "Notify").size(SwitchSize::Sm)),
        ("off, shut", Switch::new(look, false, "Notify").disabled(true)),
        ("on, shut", Switch::new(look, true, "Notify").disabled(true)),
    ];
    let mut cx = x;
    for (name, s) in &row {
        let cell = (text::width(name) as u16).max(s.width() + 2) + 2;
        if cx + cell > x + w {
            cx = x;
            y += 3;
        }
        note(f, look, cx + 1, y, name);
        if y + 1 < f.area().bottom() {
            f.render_widget(s, Rect::new(cx + 1, y + 1, s.width(), 1));
        }
        cx += cell;
    }
    y += 3;
    heading(f, look, x, y, "Switch field");
    y += 2;
    let fields = [
        SwitchField::new(look, true, "Run on weekends").note("default"),
        SwitchField::new(look, false, "Keep failed runs").focused(true),
        SwitchField::new(look, true, "Send digest").reason(Some("Only grace can change this")),
        SwitchField::new(look, false, "Notify ada").issues([Issue::critical("Turn this on for a nightly job")]),
        SwitchField::new(
            look,
            false,
            "Keep the failed runs of every nightly job for a month before removing them",
        )
        .note("default")
        .reason(Some(
            "Only grace can change this while the harbor project is locked for its audit",
        )),
    ];
    for sf in &fields {
        let h = sf.rows(w - 2);
        if y + h <= f.area().bottom() {
            f.render_widget(sf, Rect::new(x + 1, y, w - 2, h));
        }
        y += h + 1;
    }
    heading(f, look, x, y, "Bare text field");
    y += 2;
    let bare: [(&str, TextField, FieldState); 3] = [
        (
            "rest, a placeholder",
            TextField::new(look, "Schedule").bare(true).placeholder("0 2 * * *"),
            FieldState::new(""),
        ),
        (
            "focus",
            TextField::new(look, "Host").bare(true),
            FieldState::new("db1.example.org").focused(FieldFocus::Control),
        ),
        (
            "an issue",
            TextField::new(look, "Notify")
                .bare(true)
                .error(Some("Enter an email address")),
            FieldState::new("ada@"),
        ),
    ];
    for (what, field, mut st) in bare {
        note(f, look, x, y, what);
        if y + 1 < f.area().bottom() {
            f.render_stateful_widget(&field, Rect::new(x + 1, y + 1, w - 2, 1), &mut st);
        }
        y += 3;
    }
    y
}

/// The grid's value: a few fields set, two left with an issue, one required field missing.
fn grid_state() -> SchemaFormState {
    let mut st = SchemaFormState::new(json!({
        "job": "nightly-export",
        "timeout": 4000,
        "notify": "ada@",
        "host": "db1",
        "retry": {"attempts": 3, "backoff": [5, 30, 120], "jitter": 20},
        "color": "#2f9e66",
        "labels": ["harbor", "nightly"]
    }));
    st.touch("/timeout");
    st.touch("/notify");
    st
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let wide = area.width >= 100;
    let col = if wide { (area.width - 6) / 2 } else { area.width - 4 };
    let w = col.min(56);
    let schema = schema();
    let hosts = hosts(look);

    // The building blocks, and beside them (or under them) the inline form.
    let left_end = blocks(f, look, x0, area.y + 1, w);
    let (ix, mut iy) = if wide {
        (x0 + col + 2, area.y + 1)
    } else {
        (x0, left_end + 1)
    };
    heading(f, look, ix, iy, "Schema form, inline: an inspector's rows");
    iy += 2;
    let inline = SchemaForm::new(look, &schema)
        .layout(SchemaFormLayout::Inline)
        .references(hosts.clone());
    let mut st = grid_state();
    // Focus on Timeout, its row's label the scrub handle.
    inline.focus_field(&mut st, "/timeout");
    let h = inline.height(&st, w);
    if iy + h <= area.bottom() {
        let r = Rect::new(ix + 1, iy, w - 2, h);
        f.render_stateful_widget(&inline, r, &mut st);
    }
    iy += h + 1;
    note(
        f,
        look,
        ix,
        iy,
        "fold: the fields neither required nor set behind one button",
    );
    iy += 1;
    let folded = SchemaForm::new(look, &schema)
        .layout(SchemaFormLayout::Inline)
        .fold(true)
        .marks(false);
    let mut fs = SchemaFormState::new(json!({"job": "send-digest", "enabled": false}));
    let h = folded.height(&fs, w - 2);
    if iy + h <= area.bottom() {
        let r = Rect::new(ix + 1, iy, w - 2, h);
        f.render_stateful_widget(&folded, r, &mut fs);
    }
    iy += h + 1;

    // The grid across the sheet, submitted: the missing Schedule said too.
    let mut y = left_end.max(if wide { iy } else { 0 }) + 1;
    if !wide {
        y = iy + 1;
    }
    let gw = area.width - 4;
    heading(
        f,
        look,
        x0,
        y,
        "Schema form, grid: submitted, issues shown, the marks' strip at its end",
    );
    y += 1;
    note(
        f,
        look,
        x0,
        y,
        "Tab from Timeout reaches the form's mark beside it, Enter opens its popover",
    );
    y += 1;
    let grid = SchemaForm::new(look, &schema).references(hosts).fallbacks(true);
    let mut gs = grid_state();
    let _ = gs.submit(&grid);
    grid.focus_field(&mut gs, "/timeout");
    let h = grid.height(&gs, gw);
    let r = Rect::new(x0 + 1, y, gw - 1, h);
    // Laid out off the sheet first, as the last frame would have, for Tab to find the mark.
    let mut scratch = ratatui::buffer::Buffer::empty(r);
    ratatui::widgets::StatefulWidget::render(&grid, r, &mut scratch, &mut gs);
    grid.handle(&mut gs, KeyPress::new(Key::Tab));
    grid.handle(&mut gs, KeyPress::new(Key::Enter));
    if y + h <= area.bottom() {
        f.render_stateful_widget(&grid, r, &mut gs);
        grid.render_overlays(area, f.buffer_mut(), &mut gs);
    }
    if let Some(tip) = grid.tip(&gs)
        && y + h + 1 < area.bottom()
    {
        note(f, look, x0, y + h + 1, &format!("says: {}", tip.words));
    }
}

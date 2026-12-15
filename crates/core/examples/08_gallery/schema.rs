//! The schema sheet: the schema form's blocks (proposal c81) in both layouts, from one Tidevann
//! job's schema: a list of tags, a set of days, a choice of scalar types, a map of variables, a
//! record group of steps, a pattern refused, a color with its alpha and the app's own control;
//! then the banner over a form whose pattern cannot be checked.

use ratatui::{Frame, layout::Rect, style::Style};
use serde_json::{Value, json};
use sokkel_tui::{Look, OwnField, SchemaForm, SchemaFormLayout, SchemaFormState, TextRole};

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

/// One job's settings, every block the form draws.
pub fn schema() -> Value {
    json!({
        "type": "object",
        "required": ["name"],
        "properties": {
            "name": {
                "title": "Name",
                "type": "string",
                "maxLength": 40,
                "pattern": "^[a-z][a-z0-9-]*$",
                "description": "Lower case letters, digits and hyphens."
            },
            "batch": {"title": "Batch size", "type": ["integer", "string"], "description": "A number, or auto."},
            "tint": {"title": "Tint", "type": "string", "format": "color", "x-alpha": true},
            "window": {"title": "Window", "type": "string", "x-widget": "cron", "description": "When it may run."},
            "days": {
                "title": "Days",
                "type": "array",
                "uniqueItems": true,
                "items": {"enum": ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]}
            },
            "tags": {"title": "Tags", "type": "array", "items": {"type": "string"}, "maxItems": 4},
            "env": {
                "title": "Environment",
                "type": "object",
                "description": "Variables each run sees.",
                "additionalProperties": {"type": "string"}
            },
            "steps": {
                "title": "Steps",
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["run"],
                    "properties": {
                        "run": {"title": "Run", "type": "string"},
                        "timeout": {"title": "Timeout", "type": "integer", "minimum": 1}
                    }
                }
            }
        }
    })
}

fn state() -> SchemaFormState {
    let mut st = SchemaFormState::new(json!({
        "name": "Nightly Export",
        "batch": 500,
        "tint": "#2f9e6680",
        "window": "0 2 * * *",
        "days": ["mon", "fri"],
        "tags": ["harbor", "nightly"],
        "env": {"REGION": "eu-north", "LOG_LEVEL": "info"},
        "steps": [{"run": "export", "timeout": 600}, {"run": "upload"}]
    }));
    st.touch("/name");
    st
}

/// The app's own control for the window: a cron line it draws itself.
fn own(field: &sokkel_tui::SchemaField) -> Option<OwnField> {
    (field.schema.get("x-widget").and_then(Value::as_str) == Some("cron")).then(|| OwnField::rows(1).note("cron"))
}

/// What the app draws in its own control's room.
fn draw_own(f: &mut Frame, look: &Look, st: &SchemaFormState) {
    if let Some((r, _)) = st.own_area("/window") {
        let ink = Style::new().fg(look.token("foreground")).bg(look.token("muted"));
        f.buffer_mut().set_style(r, ink);
        f.buffer_mut().set_stringn(
            r.x + 1,
            r.y,
            "0 2 * * *  every day at 02:00",
            r.width.saturating_sub(2) as usize,
            ink,
        );
    }
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let wide = area.width >= 100;
    let schema = schema();

    let gw = if wide { (area.width - 6) / 2 } else { area.width - 4 };
    let mut y = area.y + 1;
    heading(f, look, x0, y, "Schema form, grid: the blocks, a pattern refused");
    y += 2;
    let grid = SchemaForm::new(look, &schema).field(own);
    let mut gs = state();
    grid.focus_field(&mut gs, "/tags/1");
    let h = grid.height(&gs, gw);
    if y + h <= area.bottom() {
        f.render_stateful_widget(&grid, Rect::new(x0 + 1, y, gw - 1, h), &mut gs);
        draw_own(f, look, &gs);
    }
    let grid_end = y + h;

    let (ix, mut iy) = if wide {
        (x0 + gw + 2, area.y + 1)
    } else {
        (x0, grid_end + 1)
    };
    heading(f, look, ix, iy, "Schema form, inline: the blocks in an inspector");
    iy += 2;
    let inline = SchemaForm::new(look, &schema)
        .layout(SchemaFormLayout::Inline)
        .field(own);
    let mut is = state();
    inline.focus_field(&mut is, "/days");
    let ih = inline.height(&is, gw);
    if iy + ih <= area.bottom() {
        f.render_stateful_widget(&inline, Rect::new(ix + 1, iy, gw - 1, ih), &mut is);
        draw_own(f, look, &is);
    }
    iy += ih + 1;

    // A pattern the engine cannot read: nothing can be checked, and the banner says so.
    let unread = json!({
        "type": "object",
        "properties": {
            "host": {"title": "Host", "type": "string", "pattern": "^(?!localhost).+$"}
        }
    });
    let by = if wide { iy.max(grid_end) + 1 } else { iy };
    note(
        f,
        look,
        x0,
        by,
        "a pattern the checker cannot read: the banner, and the form fails closed",
    );
    let banner = SchemaForm::new(look, &unread).marks(false);
    let mut bs = SchemaFormState::new(json!({"host": "db1.example.org"}));
    let bw = if wide { gw } else { area.width - 4 };
    let bh = banner.height(&bs, bw);
    if by + 1 + bh <= area.bottom() {
        f.render_stateful_widget(&banner, Rect::new(x0 + 1, by + 1, bw - 1, bh), &mut bs);
    }
}

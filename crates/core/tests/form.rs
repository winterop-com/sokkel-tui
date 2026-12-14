//! The switch, the bare text field and the schema form.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use serde_json::{Value, json};
use sokkel_tui::schema_form::{Kind, SchemaWidget, kind_of, label_of, widget_of};
use sokkel_tui::{
    FieldState, Key, KeyPress, Look, Pointer, PointerKind, Reference, SchemaForm, SchemaFormEvent, SchemaFormLayout,
    SchemaFormState, SchemaIssueWords, Scheme, Switch, SwitchField, SwitchSize, TextField, Tone, schema_form, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn buffer(w: u16, h: u16, draw: impl FnOnce(&mut ratatui::Frame)) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(draw).unwrap();
    term.backend().buffer().clone()
}

fn text(buf: &Buffer) -> String {
    snapshot::text(buf)
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn schema() -> Value {
    json!({
        "type": "object",
        "required": ["job", "schedule"],
        "properties": {
            "job": {"title": "Job", "type": "string", "enum": ["nightly-export", "sync-inventory"]},
            "schedule": {"title": "Schedule", "type": "string", "maxLength": 64, "description": "When it runs."},
            "timeout": {"title": "Timeout", "type": "integer", "minimum": 1, "maximum": 3600},
            "enabled": {"title": "Enabled", "type": "boolean", "default": true},
            "notify": {"title": "Notify", "type": "string", "format": "email"},
            "host": {"title": "Runs on", "type": "string", "x-widget": "reference", "x-accept": "host"},
            "retry": {
                "title": "Retry policy",
                "type": "object",
                "properties": {
                    "attempts": {"title": "Attempts", "type": "integer", "minimum": 0, "maximum": 10},
                    "backoff": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}
                }
            }
        }
    })
}

// Switch.

#[test]
fn a_switch_is_four_columns_and_three_small() {
    let look = look();
    assert_eq!(Switch::new(&look, false, "Notify").width(), 4);
    assert_eq!(Switch::new(&look, false, "Notify").size(SwitchSize::Sm).width(), 3);
}

#[test]
fn a_switch_puts_its_thumb_at_its_end_while_on() {
    let look = look();
    let dot = look.glyphs().status_dot;
    let buf = buffer(10, 1, |f| {
        f.render_widget(&Switch::new(&look, false, "a"), Rect::new(1, 0, 4, 1));
        f.render_widget(&Switch::new(&look, true, "b"), Rect::new(6, 0, 4, 1));
    });
    assert_eq!(buf[(1, 0)].symbol(), dot);
    assert_eq!(buf[(9, 0)].symbol(), dot);
    assert_eq!(buf[(1, 0)].bg, look.token("input"));
    assert_eq!(buf[(6, 0)].bg, look.token("primary"));
}

#[test]
fn a_switch_turns_on_space_and_enter_and_a_press_but_not_shut() {
    let look = look();
    let s = Switch::new(&look, false, "Notify");
    assert!(s.turns(key(Key::Char(' '))));
    assert!(s.turns(key(Key::Enter)));
    assert!(!s.turns(key(Key::Char('x'))));
    let press = Pointer {
        kind: PointerKind::Press,
        at: Position::new(2, 0),
    };
    assert!(s.pointer(Rect::new(0, 0, 10, 1), press));
    assert!(!s.clone().disabled(true).turns(key(Key::Char(' '))));
    let field = SwitchField::new(&look, true, "Send digest").reason(Some("Only grace can change this"));
    assert!(!field.turns(key(Key::Char(' '))));
    assert_eq!(field.height(), 2);
    assert_eq!(field.tip().as_deref(), Some("Only grace can change this"));
}

#[test]
fn a_switch_field_draws_its_label_note_and_switch_at_the_end() {
    let look = look();
    let field = SwitchField::new(&look, true, "Run on weekends").note("default");
    let buf = buffer(40, 1, |f| f.render_widget(&field, Rect::new(0, 0, 40, 1)));
    let row = text(&buf);
    assert!(row.starts_with("Run on weekends default"), "{row}");
    assert_eq!(buf[(38, 0)].symbol(), look.glyphs().status_dot);
}

// The bare text field.

#[test]
fn a_bare_text_field_is_its_control_alone() {
    let look = look();
    let field = TextField::new(&look, "Schedule").bare(true).help("When it runs.");
    assert_eq!(field.height(30), 1);
    let mut st = FieldState::new("0 2 * * *");
    let buf = buffer(30, 3, |f| {
        f.render_stateful_widget(&field, Rect::new(0, 0, 30, 3), &mut st)
    });
    let all = text(&buf);
    assert!(all.lines().next().unwrap().contains("0 2 * * *"));
    assert!(!all.contains("Schedule"));
    assert!(!all.contains("When it runs."));
}

// Reading and checking.

#[test]
fn a_field_is_read_by_its_schema() {
    let s = schema();
    let props = &s["properties"];
    assert_eq!(kind_of(&props["job"], &s), Kind::Enum);
    assert_eq!(kind_of(&props["enabled"], &s), Kind::Boolean);
    assert_eq!(kind_of(&props["retry"], &s), Kind::Object);
    assert_eq!(widget_of(&props["host"], &s), Some(SchemaWidget::Reference));
    assert_eq!(
        widget_of(&props["retry"]["properties"]["backoff"], &s),
        Some(SchemaWidget::Vector)
    );
    assert_eq!(widget_of(&json!({"type": "string", "x-widget": "slider"}), &s), None);
    assert_eq!(
        label_of(&props["host"], "host"),
        ("Runs on".into(), false, Some("host".into()))
    );
    assert_eq!(label_of(&json!({}), "retries"), ("retries".into(), true, None));
}

#[test]
fn the_schema_says_what_is_wrong_each_at_its_field() {
    let s = schema();
    let v = json!({"timeout": 4000, "notify": "ada@", "retry": {"attempts": -1}});
    let issues = schema_form::schema_issues(&s, &v, &SchemaIssueWords::default());
    let at = |p: &str| issues.iter().find(|i| i.at == p).cloned();
    assert!(at("/job").unwrap().missing);
    assert_eq!(at("/schedule").unwrap().text, "Enter a value");
    let t = at("/timeout").unwrap();
    assert_eq!(t.text, "Must be at most 3,600");
    assert_eq!(t.fix, Some(json!(3600)));
    assert_eq!(t.issue("Use {fix}").actions, vec!["Use 3600".to_string()]);
    assert_eq!(at("/notify").unwrap().text, "Enter an email address");
    assert_eq!(at("/retry/attempts").unwrap().text, "Must be at least 0");
    assert!(issues.iter().all(|i| i.tone == Tone::Critical));
}

// The form.

fn draw(form: &SchemaForm, st: &mut SchemaFormState, w: u16, h: u16) -> Buffer {
    buffer(w, h, |f| f.render_stateful_widget(form, Rect::new(0, 0, w, h), st))
}

#[test]
fn issues_show_once_left_and_every_one_once_submitted() {
    let look = look();
    let s = schema();
    let form = SchemaForm::new(&look, &s);
    let mut st = SchemaFormState::new(json!({"notify": "ada@"}));
    let buf = draw(&form, &mut st, 100, 40);
    assert!(!text(&buf).contains('!'));
    st.touch("/notify");
    let buf = draw(&form, &mut st, 100, 40);
    assert!(text(&buf).contains('!'));
    assert_eq!(st.marks().len(), 1);
    assert!(!st.submit(&form));
    draw(&form, &mut st, 100, 40);
    let marked: Vec<&str> = st.marks().iter().map(|(k, _)| k.as_str()).collect();
    assert!(marked.contains(&"/job") && marked.contains(&"/schedule"), "{marked:?}");
}

#[test]
fn short_fields_share_a_row_in_the_grid_once_it_is_wide() {
    let look = look();
    let s = schema();
    let form = SchemaForm::new(&look, &s).marks(false);
    let mut st = SchemaFormState::new(json!({}));
    let wide = text(&draw(&form, &mut st, 100, 60));
    let first = wide.lines().next().unwrap();
    assert!(first.contains("Job") && first.contains("Schedule"), "{first}");
    let narrow = text(&draw(&form, &mut st, 50, 80));
    let first = narrow.lines().next().unwrap();
    assert!(first.contains("Job") && !first.contains("Schedule"), "{first}");
}

#[test]
fn tab_walks_the_fields_and_typing_writes_the_value() {
    let look = look();
    let s = schema();
    let form = SchemaForm::new(&look, &s);
    let mut st = SchemaFormState::new(json!({}));
    draw(&form, &mut st, 100, 60);
    form.focus(&mut st, false);
    assert_eq!(st.focused_field(), Some("/job"));
    // A character chooses the option it starts.
    assert_eq!(form.handle(&mut st, key(Key::Char('s'))), SchemaFormEvent::Changed);
    assert_eq!(st.value()["job"], json!("sync-inventory"));
    form.handle(&mut st, key(Key::Tab));
    assert_eq!(st.focused_field(), Some("/schedule"));
    for c in "0 2 * * *".chars() {
        form.handle(&mut st, key(Key::Char(c)));
    }
    assert_eq!(st.value()["schedule"], json!("0 2 * * *"));
    form.handle(&mut st, key(Key::Tab));
    assert_eq!(st.focused_field(), Some("/timeout"));
    for c in "4000".chars() {
        form.handle(&mut st, key(Key::Char(c)));
    }
    assert_eq!(st.value()["timeout"], json!(4000));
    form.handle(&mut st, key(Key::Tab));
    assert_eq!(st.focused_field(), Some("/enabled"));
    // The switch starts at its default and turns off.
    assert_eq!(form.handle(&mut st, key(Key::Char(' '))), SchemaFormEvent::Changed);
    assert_eq!(st.value()["enabled"], json!(false));
    // Timeout was left past its bound: said now, with its fix.
    let buf = draw(&form, &mut st, 100, 60);
    assert!(st.marks().iter().any(|(k, _)| k == "/timeout"));
    assert!(text(&buf).contains('!'));
    form.handle(&mut st, key(Key::BackTab));
    assert_eq!(st.focused_field(), Some("/timeout"));
    assert!(form.tip(&st).unwrap().words.contains("Must be at most 3,600"));
}

#[test]
fn shift_tab_off_the_first_field_leaves_the_form() {
    let look = look();
    let s = schema();
    let form = SchemaForm::new(&look, &s);
    let mut st = SchemaFormState::new(json!({}));
    draw(&form, &mut st, 100, 60);
    form.focus(&mut st, false);
    assert_eq!(form.handle(&mut st, key(Key::BackTab)), SchemaFormEvent::Ignored);
    assert_eq!(st.focused_field(), None);
}

#[test]
fn inline_rows_are_one_row_each_and_a_section_folds() {
    let look = look();
    let s = schema();
    let form = SchemaForm::new(&look, &s)
        .layout(SchemaFormLayout::Inline)
        .references([Reference::new("db1", "db1.example.org").kind("host")]);
    let mut st = SchemaFormState::new(json!({"host": "db1", "retry": {"backoff": [5, 30, 120]}}));
    let buf = draw(&form, &mut st, 60, 12);
    let all = text(&buf);
    // Six rows, the section's header, its two rows and its rule.
    assert_eq!(form.height(&st, 60), 10);
    assert!(all.lines().nth(5).unwrap().contains("db1.example.org"), "{all}");
    assert!(all.lines().nth(6).unwrap().contains("Retry policy"), "{all}");
    // Tab to the section's header and fold it.
    form.focus(&mut st, false);
    // Runs on takes two: its Clear and its pick.
    for _ in 0..7 {
        form.handle(&mut st, key(Key::Tab));
    }
    assert!(form.tip(&st).unwrap().words.contains("Retry policy"));
    form.handle(&mut st, key(Key::Enter));
    assert_eq!(form.height(&st, 60), 8);
}

#[test]
fn the_fold_keeps_the_fields_neither_required_nor_set_behind_one_button() {
    let look = look();
    let s = schema();
    let form = SchemaForm::new(&look, &s)
        .layout(SchemaFormLayout::Inline)
        .fold(true)
        .marks(false);
    let mut st = SchemaFormState::new(json!({"enabled": false}));
    let all = text(&draw(&form, &mut st, 60, 10));
    assert!(all.contains("4 more fields"), "{all}");
    assert!(!all.contains("Notify"));
    form.focus(&mut st, true);
    assert_eq!(form.handle(&mut st, key(Key::Enter)), SchemaFormEvent::Moved);
    let all = text(&draw(&form, &mut st, 60, 20));
    assert!(all.contains("Fewer fields") && all.contains("Notify"), "{all}");
}

#[test]
fn a_press_on_a_switch_row_turns_it() {
    let look = look();
    let s = json!({"type": "object", "properties": {"on": {"title": "On", "type": "boolean"}}});
    let form = SchemaForm::new(&look, &s).marks(false);
    let mut st = SchemaFormState::new(json!({}));
    draw(&form, &mut st, 40, 3);
    let press = Pointer {
        kind: PointerKind::Press,
        at: Position::new(2, 0),
    };
    assert_eq!(
        form.pointer(&mut st, Rect::new(0, 0, 40, 3), press),
        SchemaFormEvent::Changed
    );
    assert_eq!(st.value()["on"], json!(true));
}

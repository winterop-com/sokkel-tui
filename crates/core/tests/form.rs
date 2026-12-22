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
    let press = Pointer::new(PointerKind::Press, Position::new(2, 0));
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

#[test]
fn a_long_label_and_reason_wrap_beside_the_switch() {
    let look = look();
    let field = SwitchField::new(&look, true, "Keep the failed runs of every nightly job for a month")
        .note("default")
        .reason(Some(
            "Only grace can change this setting while the harbor project is locked",
        ));
    // 30 columns: the switch's 4 and a column leave 25 for the words.
    assert_eq!(field.rows(30), 6);
    let buf = buffer(30, 6, |f| f.render_widget(&field, Rect::new(0, 0, 30, 6)));
    let rows: Vec<String> = text(&buf).lines().map(|l| l.trim_end().to_string()).collect();
    assert_eq!(rows[0], "Keep the failed runs of");
    assert_eq!(rows[1], "every nightly job for a");
    assert!(rows[2].starts_with("month default "), "{}", rows[2]);
    assert_eq!(rows[3], "Only grace can change");
    // The switch centered down the rows, at the end.
    assert_eq!(buf[(29, 2)].symbol(), " ");
    assert_eq!(buf[(28, 2)].symbol(), look.glyphs().status_dot);
    // Shut, the label keeps its ink; the reason is muted.
    assert_eq!(buf[(0, 0)].fg, look.token("foreground"));
    assert_eq!(buf[(0, 3)].fg, look.token("muted-foreground"));
    // A press anywhere on its rows would turn it, were it not shut.
    let open = SwitchField::new(&look, true, "Keep the failed runs of every nightly job for a month");
    let press = Pointer::new(PointerKind::Press, Position::new(3, 2));
    assert!(open.pointer(Rect::new(0, 0, 30, 6), press));
    assert!(!open.pointer(
        Rect::new(0, 0, 30, 6),
        Pointer::new(PointerKind::Press, Position::new(3, 3))
    ));
}

#[test]
fn a_switch_field_given_one_row_cuts_its_label() {
    let look = look();
    let field = SwitchField::new(&look, false, "Keep the failed runs of every nightly job");
    let buf = buffer(30, 1, |f| f.render_widget(&field, Rect::new(0, 0, 30, 1)));
    let row = text(&buf);
    assert!(row.starts_with("Keep the failed runs of"), "{row}");
    assert!(row.contains('…'), "{row}");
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
    // The number has no mark of its own: the form's is a stop after it, Shift+Tab reaching it
    // first, its words in the status line.
    form.handle(&mut st, key(Key::BackTab));
    assert_eq!(st.focused_mark(), Some(("/timeout", false)));
    assert!(form.tip(&st).unwrap().words.contains("Must be at most 3,600"));
    let buf = draw(&form, &mut st, 100, 60);
    let m = st.mark_area("/timeout").expect("the form's mark");
    assert_eq!(buf[(m.x - 1, m.y)].symbol(), look.glyphs().ring_start);
    assert_eq!(buf[(m.x + 1, m.y)].symbol(), look.glyphs().ring_end);
    // Enter opens its popover, drawn over what lies below; Enter there puts the fix in.
    form.handle(&mut st, key(Key::Enter));
    assert_eq!(st.focused_mark(), Some(("/timeout", true)));
    let over = buffer(100, 60, |f| {
        f.render_stateful_widget(&form, Rect::new(0, 0, 100, 60), &mut st);
        form.render_overlays(Rect::new(0, 0, 100, 60), f.buffer_mut(), &mut st);
    });
    assert!(text(&over).contains("Use 3600"), "{}", text(&over));
    assert_eq!(form.handle(&mut st, key(Key::Enter)), SchemaFormEvent::Changed);
    assert_eq!(st.value()["timeout"], json!(3600));
    assert_eq!(
        st.focused_field(),
        Some("/timeout"),
        "the mark gone, focus back on the control"
    );
}

#[test]
fn the_forms_mark_on_a_select_a_switch_and_a_widget_is_a_stop_and_a_press() {
    let look = look();
    let s = json!({
        "type": "object",
        "required": ["job"],
        "properties": {
            "job": {"title": "Job", "type": "string", "enum": ["nightly-export", "sync-inventory"]},
            "enabled": {"title": "Enabled", "type": "boolean", "const": true},
            "host": {"title": "Runs on", "type": "string", "x-widget": "reference", "x-accept": "host", "minLength": 3},
            "after": {"title": "After", "type": "string"}
        }
    });
    let form = SchemaForm::new(&look, &s);
    let mut st = SchemaFormState::new(json!({"enabled": false, "host": "ab"}));
    assert!(!st.submit(&form));
    draw(&form, &mut st, 100, 60);
    // Each field with an issue: its control, then the form's mark.
    form.focus(&mut st, false);
    let mut walk = vec![];
    for _ in 0..8 {
        walk.push(match (st.focused_field(), st.focused_mark()) {
            (Some(f), _) => f.to_string(),
            (_, Some((m, _))) => format!("mark {m}"),
            _ => String::new(),
        });
        draw(&form, &mut st, 100, 60);
        if form.handle(&mut st, key(Key::Tab)) == SchemaFormEvent::Ignored {
            break;
        }
    }
    let marks: Vec<&String> = walk.iter().filter(|w| w.starts_with("mark")).collect();
    assert_eq!(marks, ["mark /job", "mark /enabled", "mark /host"], "{walk:?}");
    // A press on a mark focuses it and opens its popover; Escape closes it.
    draw(&form, &mut st, 100, 60);
    let m = st.mark_area("/enabled").expect("the switch's mark");
    let press = Pointer::new(PointerKind::Press, Position::new(m.x, m.y));
    assert_eq!(
        form.pointer(&mut st, Rect::new(0, 0, 100, 60), press),
        SchemaFormEvent::Moved
    );
    assert_eq!(st.focused_mark(), Some(("/enabled", true)));
    form.handle(&mut st, key(Key::Escape));
    assert_eq!(st.focused_mark(), Some(("/enabled", false)));
    // Without color the focused mark is reverse video.
    let plain = look.clone().with_depth(sokkel_tui::Depth::None);
    let form = SchemaForm::new(&plain, &s);
    let buf = draw(&form, &mut st, 100, 60);
    let m = st.mark_area("/enabled").unwrap();
    assert!(buf[(m.x, m.y)].modifier.contains(ratatui::style::Modifier::REVERSED));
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
    let press = Pointer::new(PointerKind::Press, Position::new(2, 0));
    assert_eq!(
        form.pointer(&mut st, Rect::new(0, 0, 40, 3), press),
        SchemaFormEvent::Changed
    );
    assert_eq!(st.value()["on"], json!(true));
}

// The schema form's blocks (proposal c81).

fn blocks() -> Value {
    json!({
        "type": "object",
        "properties": {
            "tags": {"title": "Tags", "type": "array", "items": {"type": "string"}},
            "days": {"title": "Days", "type": "array", "items": {"enum": ["mon", "tue", "wed"]}},
            "env": {"title": "Environment", "type": "object", "additionalProperties": {"type": "string"}},
            "steps": {
                "title": "Steps",
                "type": "array",
                "items": {"type": "object", "properties": {"run": {"title": "Run", "type": "string"}}}
            },
            "batch": {"title": "Batch size", "type": ["integer", "string"]}
        }
    })
}

#[test]
fn blocks_are_read_by_their_kind() {
    let s = blocks();
    let p = &s["properties"];
    assert_eq!(kind_of(&p["tags"], &s), Kind::List);
    assert_eq!(kind_of(&p["days"], &s), Kind::Choices);
    assert_eq!(kind_of(&p["env"], &s), Kind::Map);
    assert_eq!(kind_of(&p["steps"], &s), Kind::Records);
    assert_eq!(kind_of(&p["batch"], &s), Kind::Scalars);
}

#[test]
fn a_list_adds_moves_and_removes_its_items() {
    let look = look();
    let s = blocks();
    let form = SchemaForm::new(&look, &s);
    let mut st = SchemaFormState::new(json!({"tags": ["harbor", "juniper"]}));
    draw(&form, &mut st, 60, 60);
    let all = text(&draw(&form, &mut st, 60, 60));
    assert!(all.contains("harbor") && all.contains("juniper"), "{all}");
    // The first item's field, then its up (shut, the first), its down.
    form.focus_field(&mut st, "/tags/0");
    form.handle(&mut st, key(Key::Tab));
    assert_eq!(form.handle(&mut st, key(Key::Enter)), SchemaFormEvent::Moved);
    assert!(form.tip(&st).unwrap().words.contains("Already first"));
    form.handle(&mut st, key(Key::Tab));
    assert_eq!(form.handle(&mut st, key(Key::Enter)), SchemaFormEvent::Changed);
    assert_eq!(st.value()["tags"], json!(["juniper", "harbor"]));
    // Remove: the next item's remove takes the focus.
    form.handle(&mut st, key(Key::Tab));
    assert_eq!(form.handle(&mut st, key(Key::Enter)), SchemaFormEvent::Changed);
    assert_eq!(st.value()["tags"], json!(["juniper"]));
    // Add, then type into the new item.
    form.focus(&mut st, false);
    assert_eq!(form.handle(&mut st, key(Key::Enter)), SchemaFormEvent::Changed);
    assert_eq!(st.value()["tags"], json!(["juniper", ""]));
    form.focus_field(&mut st, "/tags/1");
    for c in "larkspur".chars() {
        form.handle(&mut st, key(Key::Char(c)));
    }
    assert_eq!(st.value()["tags"], json!(["juniper", "larkspur"]));
}

#[test]
fn a_set_of_choices_toggles_each_with_space() {
    let look = look();
    let s = blocks();
    let form = SchemaForm::new(&look, &s);
    let mut st = SchemaFormState::new(json!({"days": ["wed"]}));
    draw(&form, &mut st, 60, 60);
    form.focus_field(&mut st, "/days");
    assert_eq!(form.handle(&mut st, key(Key::Char(' '))), SchemaFormEvent::Changed);
    // Added at the end, as sokkel-ui does.
    assert_eq!(st.value()["days"], json!(["wed", "mon"]));
    // Tab walks the choices, then leaves.
    form.handle(&mut st, key(Key::Tab));
    form.handle(&mut st, key(Key::Tab));
    form.handle(&mut st, key(Key::Char(' ')));
    assert_eq!(st.value()["days"], json!(["mon"]));
    form.handle(&mut st, key(Key::Tab));
    assert_ne!(st.focused_field(), Some("/days"));
}

#[test]
fn a_map_keeps_a_row_without_a_key_out_and_says_a_repeated_one() {
    let look = look();
    let s = json!({
        "type": "object",
        "properties": {"env": {"title": "Environment", "type": "object", "additionalProperties": {"type": "string"}}}
    });
    let form = SchemaForm::new(&look, &s);
    let mut st = SchemaFormState::new(json!({"env": {"REGION": "eu-north"}}));
    draw(&form, &mut st, 60, 30);
    form.focus(&mut st, false);
    // Add: a row with no key yet leaves the value as it was.
    assert_eq!(form.handle(&mut st, key(Key::Enter)), SchemaFormEvent::Moved);
    assert_eq!(st.value()["env"], json!({"REGION": "eu-north"}));
    let all = text(&draw(&form, &mut st, 60, 30));
    assert!(all.contains("Key") && all.contains("Value"), "{all}");
    // The new row's key: past the first row's key, value and remove.
    for _ in 0..4 {
        form.handle(&mut st, key(Key::Tab));
    }
    for c in "REGION".chars() {
        form.handle(&mut st, key(Key::Char(c)));
    }
    assert!(!st.submit(&form));
    assert!(
        form.issues(&st)
            .iter()
            .any(|i| i.at == "/env" && i.text == "Each key only once")
    );
    // A new key: both rows in the value.
    form.handle(&mut st, key(Key::Char('2')));
    assert_eq!(st.value()["env"], json!({"REGION": "eu-north", "REGION2": ""}));
    assert!(form.issues(&st).is_empty());
}

#[test]
fn a_record_group_draws_a_box_an_item_and_adds_one() {
    let look = look();
    let s = blocks();
    let form = SchemaForm::new(&look, &s);
    let mut st = SchemaFormState::new(json!({"steps": [{"run": "export"}]}));
    let all = text(&draw(&form, &mut st, 60, 60));
    assert!(all.contains("Item 1") && all.contains("export"), "{all}");
    form.focus_field(&mut st, "/steps/0/run");
    form.handle(&mut st, key(Key::BackTab));
    assert!(form.tip(&st).unwrap().words.contains("Remove"));
    form.handle(&mut st, key(Key::BackTab));
    assert_eq!(form.handle(&mut st, key(Key::Enter)), SchemaFormEvent::Changed);
    assert_eq!(st.value()["steps"], json!([{"run": "export"}, {}]));
    let all = text(&draw(&form, &mut st, 60, 60));
    assert!(all.contains("Item 2"), "{all}");
}

#[test]
fn a_choice_of_scalar_types_reads_the_narrowest() {
    let look = look();
    let s = blocks();
    let form = SchemaForm::new(&look, &s);
    let mut st = SchemaFormState::new(json!({}));
    draw(&form, &mut st, 60, 60);
    form.focus_field(&mut st, "/batch");
    for c in "500".chars() {
        form.handle(&mut st, key(Key::Char(c)));
    }
    assert_eq!(st.value()["batch"], json!(500));
    form.handle(&mut st, key(Key::Char('x')));
    assert_eq!(st.value()["batch"], json!("500x"));
}

#[test]
fn a_pattern_is_checked_and_one_it_cannot_read_closes_the_form() {
    let look = look();
    let s = json!({
        "type": "object",
        "properties": {"name": {"type": "string", "pattern": "^[a-z-]+$"}}
    });
    let form = SchemaForm::new(&look, &s);
    let st = SchemaFormState::new(json!({"name": "Nightly Export"}));
    let issues = form.issues(&st);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].text, "Not in the expected form");
    assert_eq!(issues[0].detail.as_deref(), Some("It must match ^[a-z-]+$."));
    let st = SchemaFormState::new(json!({"name": "nightly-export"}));
    assert!(form.issues(&st).is_empty());

    let s = json!({
        "type": "object",
        "properties": {"host": {"type": "string", "pattern": "^(?!localhost).+$"}}
    });
    let form = SchemaForm::new(&look, &s);
    let mut st = SchemaFormState::new(json!({"host": "db1.example.org"}));
    let issues = form.issues(&st);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].at, "");
    assert!(!st.submit(&form));
    // The banner over the fields, shown at once.
    let all = text(&draw(&form, &mut st, 80, 12));
    assert!(all.lines().next().unwrap().contains("cannot be checked"), "{all}");
}

#[test]
fn a_color_keeps_its_alpha_where_the_schema_says_so() {
    assert!(schema_form::color_alpha(&json!({"format": "color", "x-alpha": true})));
    assert!(schema_form::color_alpha(&json!({"pattern": "^#[0-9a-f]{8}$"})));
    assert!(!schema_form::color_alpha(&json!({"pattern": "^#[0-9a-f]{6}$"})));
    let look = look();
    let s = json!({
        "type": "object",
        "properties": {"tint": {"title": "Tint", "type": "string", "format": "color", "x-alpha": true}}
    });
    let form = SchemaForm::new(&look, &s);
    let mut st = SchemaFormState::new(json!({"tint": "#2f9e6680"}));
    let all = text(&draw(&form, &mut st, 60, 6));
    assert!(all.contains("50%"), "{all}");
}

#[test]
fn the_apps_own_control_takes_its_keys_and_says_its_room() {
    let look = look();
    let s = json!({
        "type": "object",
        "properties": {
            "window": {"title": "Window", "type": "string", "x-widget": "cron"},
            "note": {"title": "Note", "type": "string"}
        }
    });
    let form = SchemaForm::new(&look, &s).field(|f: &sokkel_tui::SchemaField| {
        (f.schema.get("x-widget").and_then(Value::as_str) == Some("cron")).then(|| sokkel_tui::OwnField::rows(1))
    });
    let mut st = SchemaFormState::new(json!({"window": "0 2 * * *"}));
    draw(&form, &mut st, 60, 12);
    let (r, _) = st.own_area("/window").expect("the app's room");
    assert_eq!(r.height, 1);
    form.focus_field(&mut st, "/window");
    assert_eq!(
        form.handle(&mut st, key(Key::Char('x'))),
        SchemaFormEvent::Own("/window".into())
    );
    assert_eq!(
        form.set_field(&mut st, "/window", Some(json!("0 3 * * *"))),
        SchemaFormEvent::Changed
    );
    assert_eq!(st.value()["window"], json!("0 3 * * *"));
    form.handle(&mut st, key(Key::Tab));
    assert_eq!(st.focused_field(), Some("/note"));
}

#[test]
fn a_reference_widget_asks_the_app_to_search_and_shows_its_answer() {
    let look = look();
    let s = json!({
        "type": "object",
        "properties": {"host": {"title": "Runs on", "type": "string", "x-widget": "reference"}}
    });
    let mut st = SchemaFormState::new(json!({}));
    let form = SchemaForm::new(&look, &s).load_references(sokkel_tui::ReferenceAnswer::searching());
    draw(&form, &mut st, 60, 12);
    form.focus_field(&mut st, "/host");
    let mut asked = None;
    for k in [Key::Enter, Key::Down, Key::Char(' ')] {
        if let SchemaFormEvent::LoadReferences { at, query, more } = form.handle(&mut st, key(k)) {
            asked = Some((at, query, more));
            break;
        }
    }
    assert_eq!(asked, Some(("/host".to_string(), String::new(), false)));
    let ev = form.paste(&mut st, "db");
    assert_eq!(
        ev,
        SchemaFormEvent::LoadReferences {
            at: "/host".into(),
            query: "db".into(),
            more: false
        }
    );
    // The app's answer: the list shows it, and the pick writes the id.
    let form =
        SchemaForm::new(&look, &s).load_references(sokkel_tui::ReferenceAnswer::new([sokkel_tui::Reference::new(
            "db1",
            "db1.example.org",
        )]));
    let mut buf = draw(&form, &mut st, 60, 12);
    form.render_overlays(Rect::new(0, 0, 60, 12), &mut buf, &mut st);
    assert!(text(&buf).contains("db1.example.org"), "{}", text(&buf));
    assert_eq!(form.handle(&mut st, key(Key::Enter)), SchemaFormEvent::Changed);
    assert_eq!(st.value()["host"], json!("db1"));
}

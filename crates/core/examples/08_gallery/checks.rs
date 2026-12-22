//! The checks sheet: the checkbox field in its states (ticked, mixed, a description, a dot, quiet,
//! the critical tone, under the pointer, focused, shut and disabled) and a titled list; the progress
//! cell in its states down a column of runs; and the refresh control at rest, refreshing, paused,
//! focused and with its menu open.

use ratatui::{Frame, layout::Rect};
use sokkel_tui::{
    CheckboxField, CheckboxList, CheckboxTone, Kind, Look, ProgressCell, ProgressTone, Quiet, RefreshControl,
    RefreshFocus, RefreshState, TextRole, progress_count_chars, text,
};

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, w: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        f.buffer_mut()
            .set_string(x, y, text::truncate(words, w as usize, look.glyphs().ellipsis), style);
    }
}

/// The checkbox fields, each under its note, in a column `w` wide: the rows taken.
fn checkboxes(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Checkbox field");
    y += 2;
    let fields: Vec<(&str, CheckboxField)> = vec![
        (
            "rest",
            CheckboxField::new(look, false, "Notify ada when nightly-export fails"),
        ),
        (
            "ticked",
            CheckboxField::new(look, true, "Retry sync-inventory on a timeout"),
        ),
        (
            "indeterminate",
            CheckboxField::new(look, true, "Every job in harbor").indeterminate(true),
        ),
        (
            "a description, wrapping",
            CheckboxField::new(look, true, "Keep the last run's logs").description(
                "rebuild-index writes up to 2 GB a run; the logs are kept for 14 days before they are removed.",
            ),
        ),
        (
            "a dot, quiet while unticked",
            CheckboxField::new(look, false, "larkspur calendar")
                .dot(Kind::Violet)
                .quiet(Quiet::Unchecked),
        ),
        (
            "quiet while ticked: done",
            CheckboxField::new(look, true, "Rotate the send-digest key").quiet(Quiet::Checked),
        ),
        (
            "under the pointer",
            CheckboxField::new(look, false, "Pause import-orders").hovered(true),
        ),
        (
            "focus",
            CheckboxField::new(look, false, "Pause import-orders").focused(true),
        ),
        (
            "critical tone",
            CheckboxField::new(look, false, "I understand juniper's runs are deleted for good")
                .tone(CheckboxTone::Critical),
        ),
        (
            "shut, with a reason (focused)",
            CheckboxField::new(look, true, "Run on every push")
                .reason(Some("Only grace can change this"))
                .focused(true),
        ),
        (
            "disabled",
            CheckboxField::new(look, false, "Run on every push").disabled(true),
        ),
    ];
    for (what, field) in fields {
        let what = match (what, field.tip()) {
            ("shut, with a reason (focused)", Some(tip)) => format!("shut, focused; the status line: {tip}"),
            _ => what.to_string(),
        };
        note(f, look, x, y, w, &what);
        y += 1;
        let h = field.height(w);
        if y + h <= f.area().bottom() {
            f.render_widget(&field, Rect::new(x, y, w, h));
        }
        y += h + 1;
    }
    note(f, look, x, y, w, "a list with its title");
    y += 1;
    let list = CheckboxList::new(
        look,
        [
            CheckboxField::new(look, true, "harbor").dot(Kind::Blue),
            CheckboxField::new(look, false, "juniper")
                .dot(Kind::Jade)
                .quiet(Quiet::Unchecked),
            CheckboxField::new(look, true, "larkspur").dot(Kind::Pink),
        ],
    )
    .title("Calendars");
    let h = list.height(w);
    if y + h <= f.area().bottom() {
        f.render_widget(&list, Rect::new(x, y, w, h));
    }
    y += h;
    y - y0
}

/// The progress cells down a column of runs, every bar in line: the rows taken.
fn progress(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Progress cell");
    y += 2;
    let rows: Vec<(&str, &str, ProgressCell)> = vec![
        ("nightly-export", "partial", ProgressCell::new(look, 2, 3)),
        (
            "sync-inventory",
            "partial, tone good",
            ProgressCell::new(look, 7, 12).tone(ProgressTone::Good),
        ),
        ("rebuild-index", "done", ProgressCell::new(look, 12, 12)),
        ("send-digest", "nothing done", ProgressCell::new(look, 0, 5)),
        ("import-orders", "failed", ProgressCell::new(look, 4, 9).failed(true)),
        (
            "nightly-export",
            "quiet, done",
            ProgressCell::new(look, 3, 3).quiet(true),
        ),
        (
            "sync-inventory",
            "quiet, partial",
            ProgressCell::new(look, 1, 4).quiet(true),
        ),
        ("rebuild-index", "no steps", ProgressCell::new(look, 0, 0)),
    ];
    let name_w = 16u16;
    let what_w = 20u16;
    let cell_w = w.saturating_sub(name_w + what_w).clamp(12, 30);
    // The widest count the column holds, so every bar starts and ends in line.
    let chars = progress_count_chars(12);
    for (name, what, cell) in rows {
        let cell = cell.count_chars(chars);
        if y < f.area().bottom() {
            f.buffer_mut()
                .set_string(x, y, name, TextRole::Body.style(look).fg(look.token("foreground")));
            f.render_widget(&cell, Rect::new(x + name_w, y, cell_w, 1));
            note(
                f,
                look,
                x + name_w + cell_w + 2,
                y,
                what_w,
                &format!("{what}, {}", cell.say()),
            );
        }
        y += 1;
    }
    y - y0
}

/// The refresh control in its states: the rows taken.
fn refresh(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Refresh control");
    y += 2;
    let window = f.area();
    let rows: Vec<(&str, RefreshControl, RefreshState)> = vec![
        (
            "rest",
            RefreshControl::new(look, 30).updated("updated 2 min ago"),
            RefreshState::default(),
        ),
        (
            "refreshing",
            RefreshControl::new(look, 30)
                .updated("updated just now")
                .refreshing(true, 200),
            RefreshState::default(),
        ),
        (
            "with a pause",
            RefreshControl::new(look, 60).paused(false).updated("updated 1 min ago"),
            RefreshState::default(),
        ),
        (
            "paused",
            RefreshControl::new(look, 60).paused(true).updated("updated 6 min ago"),
            RefreshState::default(),
        ),
        (
            "off, focus on refresh",
            RefreshControl::new(look, 0).paused(false),
            RefreshState {
                focus: Some(RefreshFocus::Refresh),
                ..RefreshState::default()
            },
        ),
        (
            "below sm: no updated words",
            RefreshControl::new(look, 10).updated("updated 2 min ago").window(60),
            RefreshState::default(),
        ),
    ];
    for (what, control, state) in rows {
        let cw = control.width().min(w);
        if y < f.area().bottom() {
            let said = control.tip(&state).map(|t| format!("; says {t}")).unwrap_or_default();
            note(f, look, x, y, w.saturating_sub(cw + 2), &format!("{what}{said}"));
            control.render(Rect::new(x + w - cw, y, cw, 1), f.buffer_mut(), &state);
        }
        y += 2;
    }
    // The menu open on the interval, drawn last.
    note(f, look, x, y, w, "the interval's menu open");
    y += 1;
    let control = RefreshControl::new(look, 30).paused(false).updated("updated 2 min ago");
    let mut state = RefreshState {
        focus: Some(RefreshFocus::Interval),
        ..RefreshState::default()
    };
    control.handle(&mut state, sokkel_tui::KeyPress::from(sokkel_tui::Key::Enter));
    let cw = control.width().min(w);
    let at = Rect::new(x + w - cw, y, cw, 1);
    if y < f.area().bottom() {
        control.render(at, f.buffer_mut(), &state);
        control.render_menu(at, window, f.buffer_mut(), &state);
    }
    y += 8;
    y - y0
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
    if area.width >= 110 {
        let w = (area.width - 6) / 2;
        checkboxes(f, look, x0, y0, w);
        let mut y = y0;
        y += progress(f, look, x0 + w + 2, y, w) + 2;
        refresh(f, look, x0 + w + 2, y, w);
    } else {
        let w = area.width.saturating_sub(4).min(76);
        let mut y = y0;
        y += checkboxes(f, look, x0, y, w) + 2;
        y += progress(f, look, x0, y, w) + 2;
        refresh(f, look, x0, y, w);
    }
}

//! The filters sheet: the filter bar and its chips (`parts/filter-bar`, `parts/filter-chip`) on a
//! listing of Tidevann's runs, with nothing filtered, set and unset, wrapped, and each kind of
//! editor open: the fields with their search, a long set with its search, a number's range, a
//! date and a text; then the filter chip on its own: unset, set with its remove, several values,
//! its own menu with Any, and a long one's search.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    Filter, FilterBar, FilterBarState, FilterChip, FilterChipPart, FilterChipState, FilterField, FilterOperator,
    FilterOption, FilterStop, Key, KeyPress, Look, TextRole,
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

/// The runs' fields: ten, so the fields menu leads with its search; the hosts twelve, so the
/// host's editor does.
fn fields(look: &Look) -> Vec<FilterField> {
    let dot = look.glyphs().status_dot;
    let set = |id: &str, label: &str, values: &[&str]| {
        FilterField::new(id, label, values.iter().map(|v| FilterOption::new(*v, *v)).collect())
    };
    let states = ["queued", "running", "succeeded", "failed", "cancelled"]
        .iter()
        .map(|s| {
            let mut label = s.to_string();
            label[..1].make_ascii_uppercase();
            FilterOption::new(*s, label).icon(dot).icon_color(format!("status-{s}"))
        })
        .collect();
    let hosts: Vec<String> = (1..=12).map(|k| format!("node-{k:02}.example.org")).collect();
    let hosts: Vec<&str> = hosts.iter().map(String::as_str).collect();
    vec![
        set(
            "job",
            "Job",
            &[
                "nightly-export",
                "sync-inventory",
                "rebuild-index",
                "send-digest",
                "import-orders",
            ],
        ),
        FilterField::new("state", "State", states),
        set("host", "Host", &hosts),
        set("owner", "Owner", &["ada", "grace", "linus", "margaret"]),
        set("project", "Project", &["harbor", "juniper", "larkspur"]),
        FilterField::text("message", "Message"),
        FilterField::number("duration", "Duration").unit("s"),
        FilterField::number("attempts", "Attempts"),
        FilterField::date("started", "Started"),
        FilterField::date("finished", "Finished"),
    ]
}

fn set_filters() -> Vec<Filter> {
    vec![
        Filter::one_of("job", ["nightly-export"]),
        Filter::one_of("state", ["failed", "cancelled"]),
        Filter::with("duration", FilterOperator::Between, ["60", "1200"]),
        Filter::with("started", FilterOperator::Between, ["2026-11-02", ""]),
        Filter::with("message", FilterOperator::Contains, ["timeout"]),
    ]
}

/// The bar in `w` columns at `y`, then its tip; the rows it took.
fn bar(f: &mut Frame, look: &Look, bar: &FilterBar, st: &mut FilterBarState, x: u16, y: u16, w: u16) -> u16 {
    let h = bar.height(st, w);
    f.render_stateful_widget(bar, Rect::new(x, y, w, h), st);
    let mut rows = h;
    if let Some(tip) = bar.tip(st) {
        note(f, look, x, y + h, &format!("focus says: {tip}"));
        rows += 1;
    }
    rows
}

/// The bar with a menu opened by `keys`, the menu drawn under it in `menu` rows: the rows taken.
#[allow(clippy::too_many_arguments)]
fn opened(
    f: &mut Frame,
    b: &FilterBar,
    st: &mut FilterBarState,
    keys: &[KeyPress],
    x: u16,
    y: u16,
    w: u16,
    menu: u16,
) -> u16 {
    // Drawn once so the menu has its anchor, then the keys, then again with the menu.
    let h = b.height(st, w);
    f.render_stateful_widget(b, Rect::new(x, y, w, h), st);
    for k in keys {
        b.handle(st, *k);
    }
    let h = b.height(st, w);
    f.render_stateful_widget(b, Rect::new(x, y, w, h), st);
    let window = Rect::new(x, y, w, h + menu);
    b.render_menu(window, f.buffer_mut(), st);
    h + menu
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x = area.x + 3;
    let w = area.width.saturating_sub(6);
    let mut y = area.y + 1;
    let fields = fields(look);
    let b = FilterBar::new(look, fields);
    let k = KeyPress::new;
    let typed = |s: &str| s.chars().map(|c| KeyPress::new(Key::Char(c))).collect::<Vec<_>>();

    heading(f, look, x - 1, y, "Filter bar");
    y += 2;
    note(f, look, x, y, "no filter: list-filter and Filter, focus on it");
    y += 1;
    let mut st = FilterBarState::default();
    st.focus = Some(FilterStop::Add);
    y += bar(f, look, &b, &mut st, x, y, w) + 1;

    note(
        f,
        look,
        x,
        y,
        "set: a set, a number's range, a date open at its end, a text; Add is plus",
    );
    y += 1;
    note(f, look, x, y, "the pointer over State's face, focus on Job's remove");
    y += 1;
    let mut st = FilterBarState::new(set_filters());
    st.hover = Some(FilterStop::Chip(1));
    st.focus = Some(FilterStop::Remove(0));
    y += bar(f, look, &b, &mut st, x, y, w) + 1;

    note(f, look, x, y, "in 56 columns: wrapped, Add and Clear all together");
    y += 1;
    let mut st = FilterBarState::new(set_filters());
    st.focus = Some(FilterStop::Clear);
    st.hover = Some(FilterStop::Add);
    y += bar(f, look, &b, &mut st, x, y, w.min(56)) + 1;

    heading(f, look, x - 1, y, "Its menus");
    y += 2;
    note(
        f,
        look,
        x,
        y,
        "Add opened: ten fields, so a search leads them; \"at\" typed",
    );
    y += 1;
    let mut st = FilterBarState::new(vec![Filter::one_of("job", ["nightly-export"])]);
    st.focus = Some(FilterStop::Add);
    let mut keys = vec![k(Key::Enter)];
    keys.extend(typed("at"));
    y += opened(f, &b, &mut st, &keys, x, y, w, 7) + 1;

    note(
        f,
        look,
        x,
        y,
        "Host added: twelve values and a search; \"1\" typed, node-10 ticked",
    );
    y += 1;
    let mut st = FilterBarState::default();
    st.focus = Some(FilterStop::Add);
    let mut keys = vec![k(Key::Enter)];
    keys.extend(typed("host"));
    keys.push(k(Key::Enter));
    keys.extend(typed("1"));
    keys.extend([k(Key::Down), k(Key::Enter)]);
    y += opened(f, &b, &mut st, &keys, x, y, w, 11) + 1;

    note(f, look, x, y, "Duration's editor: between, the caret in To");
    y += 1;
    let mut st = FilterBarState::new(vec![
        Filter::with("duration", FilterOperator::Between, ["60", "1200"]),
        Filter::one_of("state", ["failed"]),
    ]);
    st.focus = Some(FilterStop::Chip(0));
    let keys = [k(Key::Enter), k(Key::Right)];
    y += opened(f, &b, &mut st, &keys, x, y, w, 7) + 1;

    note(f, look, x, y, "Started's editor: after a day, typed as YYYY-MM-DD");
    y += 1;
    let mut st = FilterBarState::new(vec![Filter::with("started", FilterOperator::After, ["2026-11-02"])]);
    st.focus = Some(FilterStop::Chip(0));
    y += opened(f, &b, &mut st, &[k(Key::Enter)], x, y, w, 7) + 1;

    note(f, look, x, y, "Message just added: contains, nothing typed yet");
    y += 1;
    let mut st = FilterBarState::default();
    st.focus = Some(FilterStop::Add);
    let mut keys = vec![k(Key::Enter)];
    keys.extend(typed("mess"));
    keys.push(k(Key::Enter));
    y += opened(f, &b, &mut st, &keys, x, y, w, 7) + 1;
    chips(f, look, x, y, w);
}

/// The filter chip on its own: its faces, then its menu open with Any, and a long one's search.
fn chips(f: &mut Frame, look: &Look, x: u16, mut y: u16, w: u16) {
    heading(f, look, x - 1, y, "Filter chip");
    y += 2;
    let states = || ["queued", "running", "succeeded", "failed"].map(|s| FilterOption::new(s, s));
    let people = || ["ada", "grace", "linus", "margaret"].map(|p| FilterOption::new(p, p));
    let hosts = || (1..=10).map(|n| FilterOption::new(format!("node-{n}"), format!("node-{n}.example.org")));
    note(
        f,
        look,
        x,
        y,
        "unset; set, focus on its remove; three of several; the app's value",
    );
    y += 1;
    let faces: Vec<(FilterChip, FilterChipState)> = vec![
        (FilterChip::new(look, "State").options(states()), FilterChipState::new()),
        (
            FilterChip::new(look, "Project")
                .operator("is")
                .options(["harbor", "juniper", "larkspur"].map(|p| FilterOption::new(p, p)))
                .clearable(true),
            FilterChipState::new()
                .selected(["harbor"])
                .focused(Some(FilterChipPart::Remove)),
        ),
        (
            FilterChip::new(look, "Started by")
                .options(people())
                .multiple(true)
                .clearable(true),
            FilterChipState::new().selected(["ada", "grace", "linus"]),
        ),
        (
            FilterChip::new(look, "Took")
                .operator("at least")
                .value("10m")
                .clearable(true),
            FilterChipState::new(),
        ),
    ];
    let mut cx = x;
    for (c, st) in &faces {
        let cw = c.width(st);
        if cx + cw > x + w {
            break;
        }
        c.render(Rect::new(cx, y, cw, 1), f.buffer_mut(), st);
        cx += cw + 2;
    }
    y += 2;
    note(
        f,
        look,
        x,
        y,
        "State's menu: Any, then one to pick; Host's: ten, a search, \"1\" typed",
    );
    y += 1;
    let window = f.area();
    let state = FilterChip::new(look, "State").options(states());
    let mut st = FilterChipState::new().selected(["failed"]);
    st.focus = Some(FilterChipPart::Face);
    state.handle(&mut st, KeyPress::new(Key::Enter));
    let at = Rect::new(x, y, state.width(&st), 1);
    state.render(at, f.buffer_mut(), &st);
    state.render_menu(window, at, f.buffer_mut(), &mut st);
    let host = FilterChip::new(look, "Host").options(hosts()).multiple(true);
    let mut st = FilterChipState::new().selected(["node-1"]);
    st.focus = Some(FilterChipPart::Face);
    host.handle(&mut st, KeyPress::new(Key::Enter));
    host.handle(&mut st, KeyPress::new(Key::Char('1')));
    let at = Rect::new(x + 30, y, host.width(&st), 1);
    host.render(at, f.buffer_mut(), &st);
    host.render_menu(window, at, f.buffer_mut(), &mut st);
}

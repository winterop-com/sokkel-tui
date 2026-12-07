//! The palette sheet: the command palette at rest, filtered, running past busy-release and refused,
//! and the settings dialog with a search narrowing it.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::cells::Width;
use sokkel_tui::{
    Command, CommandGroup, CommandPalette, CommandTone, Keys, Look, PaletteState, PaletteWords, Select, SelectOption,
    SelectState, Setting, SettingsDialog, SettingsFocus, SettingsGroup, SettingsSection, SettingsState, TextRole,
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

fn groups() -> Vec<CommandGroup> {
    vec![
        CommandGroup::new(
            "Go to",
            [
                Command::new("go-runs", "Runs").icon("▶").keys(Keys::Then('g', 'r')),
                Command::new("go-jobs", "Jobs").icon("◆").keys(Keys::Then('g', 'j')),
                Command::new("go-hosts", "Hosts")
                    .icon("▣")
                    .hint("2 not answering")
                    .kind("Place"),
            ],
        ),
        CommandGroup::new(
            "Runs",
            [
                Command::new("new-run", "New run").icon("+").keys(Keys::Mod('n')),
                Command::new("export", "Export runs")
                    .icon("↓")
                    .meta("1,200", None)
                    .keywords(["download", "csv"]),
                Command::new("retry", "Retry sync-inventory")
                    .icon("↻")
                    .meta("failed", Some(CommandTone::Critical)),
                Command::new("pause", "Pause nightly-export")
                    .icon("‖")
                    .disabled("It is not running"),
            ],
        ),
    ]
}

fn settings(look: &Look) -> SettingsDialog<'_> {
    SettingsDialog::new(
        look,
        [
            SettingsGroup::new(
                None,
                [
                    SettingsSection::new(
                        "general",
                        "General",
                        [
                            Setting::new("theme", "Theme", 16).description("How every page looks."),
                            Setting::new("density", "Density", 14).description("Regular, or compact rows and padding."),
                            Setting::new("motion", "Reduce motion", 5)
                                .description("Spinners stand still; nothing slides.")
                                .choice(["Off", "On"], 0)
                                .note("Follows the system setting until you change it."),
                        ],
                    )
                    .icon("✱")
                    .lead("Applies on this machine."),
                    SettingsSection::new(
                        "notify",
                        "Notifications",
                        [Setting::new("fail", "When a run fails", 12).description("Who is told, and how.")],
                    )
                    .icon("●"),
                ],
            ),
            SettingsGroup::new(
                Some("Workspace"),
                [SettingsSection::new(
                    "hosts",
                    "Hosts",
                    [Setting::new("timeout", "Timeout", 10).description("How long a host may take to answer.")],
                )
                .icon("▣")
                .no_reset()],
            ),
        ],
    )
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let window = Width::of(area);
    let x0 = area.x + 2;
    let mut y = area.y + 1;
    heading(f, look, x0, y, "CommandPalette");
    y += 2;
    let two = area.width >= 100;
    let room_w = if two { (area.width - 6) / 2 } else { area.width - 4 };
    let room_h = 16;
    let words = PaletteWords::default();
    let palette = CommandPalette::new(look, groups()).window(window);
    // The app's search: its results under the commands, and its wait with nothing listed.
    let found = CommandGroup::new(
        "Past runs",
        [
            Command::new("run:1", "sync-inventory at 11:58")
                .icon("▶")
                .detail("failed in juniper"),
            Command::new("run:6", "sync-inventory at 09:58")
                .icon("▶")
                .detail("cancelled in juniper"),
        ],
    )
    .results();
    let mut with_results = groups();
    with_results.push(found);
    let answered = CommandPalette::new(look, with_results).window(window);
    let waiting = CommandPalette::new(look, groups())
        .window(window)
        .search_status(Some(600), false);
    // A chooser: its description over the search, groups by rank, a group's kind left off its
    // rows, a hint in a status ink, the group's verb beside Enter.
    let chooser = CommandPalette::new(
        look,
        [
            CommandGroup::new(
                "Jobs",
                [
                    Command::new("job:export", "nightly-export")
                        .icon("◆")
                        .kind("Job")
                        .hint("every night"),
                    Command::new("job:sync", "sync-inventory")
                        .icon("◆")
                        .kind("Job")
                        .hint("failed twice")
                        .tone(CommandTone::Critical),
                ],
            )
            .kind("Job")
            .verb("Open")
            .rank(1),
            CommandGroup::new("Hosts", [Command::new("host:harbor", "harbor.example.org").icon("▣")]).rank(2),
        ],
    )
    .window(window)
    .description("Choose what the report covers")
    .foot("Tidevann", Some(Keys::Mod('k')));
    // The app's search with a row at its foot to see all its results, as the runtime adds it.
    let mut seen = groups();
    seen.push(
        CommandGroup::new(
            "Past runs",
            [Command::new("run:1", "sync-inventory at 11:58").icon("▶")],
        )
        .results(),
    );
    seen.push(
        CommandGroup::new(
            "",
            [Command::new("see-all", words.see_all_for("inv")).icon(look.glyphs().chevron)],
        )
        .results(),
    );
    let see_all = CommandPalette::new(look, seen).window(window);
    let mut states = [
        ("at rest, the second row active", &palette, PaletteState::default()),
        ("filtered by what was typed", &palette, PaletteState::default()),
        ("a command running past busy-release", &palette, PaletteState::default()),
        ("a command refused", &palette, PaletteState::default()),
        (
            "the app's search answered under the commands",
            &answered,
            PaletteState::default(),
        ),
        (
            "the app's search waiting past wait-shown",
            &waiting,
            PaletteState::default(),
        ),
        (
            "a chooser: description, ranks, a toned hint",
            &chooser,
            PaletteState::default(),
        ),
        (
            "the app's search, and See all at its foot",
            &see_all,
            PaletteState::default(),
        ),
    ];
    states[0].2.active = 1;
    states[1].2.query = "ex".into();
    states[2].2.running("export", 6000);
    states[3].2.active = 4;
    states[4].2.query = "inv".into();
    states[5].2.query = "grace".into();
    states[6].2.active = 1;
    states[7].2.query = "inv".into();
    states[3]
        .2
        .refused(Some("api.example.org refused the export: too many runs".into()), &words);
    for (i, (name, palette, state)) in states.iter_mut().enumerate() {
        let (c, r) = if two { (i % 2, i / 2) } else { (0, i) };
        let room = Rect::new(
            x0 + c as u16 * (room_w + 2),
            y + r as u16 * (room_h + 1),
            room_w,
            room_h,
        );
        if room.bottom() > area.bottom() {
            break;
        }
        note(f, look, room.x, room.y, name);
        let inner = Rect {
            y: room.y + 1,
            height: room.height - 1,
            ..room
        };
        let pa = palette.area(inner, state);
        palette.render(pa, f.buffer_mut(), state);
    }
    y += if two { 4 * (room_h + 1) } else { 8 * (room_h + 1) };

    heading(f, look, x0, y, "SettingsDialog");
    y += 1;
    let dialog = settings(look).window(window);
    // The window it opens in: rows of its own, not the rest of the sheet, so the sheet ends where
    // the dialog does however tall the buffer is.
    let rows = if window == Width::Narrow { 28 } else { 26 };
    let room = Rect::new(area.x, y, area.width, rows.min(area.bottom().saturating_sub(y)));
    let mut state = SettingsState::default();
    state.focus = SettingsFocus::Entry(0, 1);
    if window == Width::Narrow {
        state.in_section = true;
    }
    let da = dialog.area(room);
    dialog.render(da, f.buffer_mut(), &mut state);
    // The app's controls, where the layout puts them: a select for the theme and the density (the
    // motion is a choice the dialog draws itself).
    let layout = dialog.layout(da, &state);
    for (k, r) in layout.controls {
        let select = match k {
            0 => Select::new(look, [SelectOption::new("Tidevann"), SelectOption::new("Terminal")]),
            1 => Select::new(look, [SelectOption::new("Regular"), SelectOption::new("Compact")]),
            _ => continue,
        }
        .value(Some(0))
        .focused(state.focus == SettingsFocus::Control(k));
        let w = select.width().min(r.width);
        // At the row's end, as the dialog sets its own choices.
        let at = Rect {
            x: r.right() - w,
            width: w,
            ..r
        };
        select.render_trigger(at, f.buffer_mut(), &SelectState::default());
    }
}

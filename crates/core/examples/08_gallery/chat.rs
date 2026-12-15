//! The chat sheet: the emoji picker, the reaction bar and chips, the composer (its context chips
//! too), the message
//! composer, the call bar, the call tile and the call stage, in their states. The emoji are the
//! app's data; a few are enough here.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    Attachment, AttachmentKind, CallBar, CallBarItem, CallBarState, CallControl, CallPlacement, CallStage, CallTile,
    ChipsState, CodeLanguage, Composer, ComposerContext, ComposerFocus, ComposerLayout, ComposerMode, ComposerState,
    Device, DeviceList, Dictation, DictationProblem, Emoji, EmojiGroup, EmojiGroupKind, EmojiPicker, Key, KeyPress,
    Kind, Look, MentionPerson, Mentions, MessageComposer, MessageFile, MessageState, MessageStop, PickerFocus,
    PickerState, ReactionBar, ReactionChip, ReactionChips, ReactionState, ScheduleTime, TextRole, text,
};

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    let room = f.area().right().saturating_sub(x);
    note_in(f, look, x, y, words, room);
}

/// A note at most `room` columns wide.
fn note_in(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str, room: u16) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        let room = room.min(f.area().right().saturating_sub(x)) as usize;
        f.buffer_mut().set_stringn(x, y, words, room, style);
    }
}

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

/// A few emoji in a few groups: the app's data.
fn groups() -> Vec<EmojiGroup> {
    vec![
        EmojiGroup::new(
            EmojiGroupKind::Smileys,
            [
                Emoji::new("\u{1F600}", "grinning face").keywords(["smile", "happy"]),
                Emoji::new("\u{1F602}", "face with tears of joy").keywords(["laugh"]),
                Emoji::new("\u{1F914}", "thinking face").keywords(["hmm"]),
                Emoji::new("\u{1F62E}", "face with open mouth").keywords(["wow"]),
                Emoji::new("\u{1F622}", "crying face").keywords(["sad"]),
                Emoji::new("\u{1F634}", "sleeping face").keywords(["tired"]),
                Emoji::new("\u{1F642}", "slightly smiling face"),
                Emoji::new("\u{1F643}", "upside-down face"),
                Emoji::new("\u{1F60E}", "smiling face with sunglasses").keywords(["cool"]),
            ],
        ),
        EmojiGroup::new(
            EmojiGroupKind::People,
            [
                Emoji::new("\u{1F44D}", "thumbs up")
                    .keywords(["yes", "agree"])
                    .tones(true),
                Emoji::new("\u{1F44E}", "thumbs down").keywords(["no"]).tones(true),
                Emoji::new("\u{1F44F}", "clapping hands").tones(true),
                Emoji::new("\u{1F44B}", "waving hand").keywords(["hello"]).tones(true),
                Emoji::new("\u{270B}", "raised hand").tones(true),
            ],
        ),
        EmojiGroup::new(
            EmojiGroupKind::Animals,
            [
                Emoji::new("\u{1F40B}", "whale").keywords(["sea"]),
                Emoji::new("\u{1F30A}", "water wave").keywords(["sea", "tide"]),
            ],
        ),
        EmojiGroup::new(
            EmojiGroupKind::Objects,
            [
                Emoji::new("\u{1F4E6}", "package").keywords(["box", "export"]),
                Emoji::new("\u{1F527}", "wrench").keywords(["fix"]),
            ],
        ),
        EmojiGroup::new(
            EmojiGroupKind::Symbols,
            [
                Emoji::new("\u{2764}\u{FE0F}", "red heart").keywords(["love"]),
                Emoji::new("\u{1F389}", "party popper").keywords(["done"]),
            ],
        ),
    ]
}

/// Emoji pickers side by side as the width allows: at rest with recent emoji and focus in the
/// grid; searching; the tone choice open. The rows it took.
fn pickers(f: &mut Frame, look: &Look, x0: u16, y0: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x0, y, "Emoji picker");
    y += 2;
    let w = EmojiPicker::width();
    let h = EmojiPicker::height();
    let fits = ((f.area().right().saturating_sub(x0) + 2) / (w + 2)).max(1);
    let picker = EmojiPicker::new(look, groups()).recent(["\u{1F44D}", "\u{1F389}"]);
    let mut grid = PickerState::new("");
    for k in [Key::Down, Key::Down, Key::Right] {
        picker.handle(&mut grid, KeyPress::new(k));
    }
    let mut search = PickerState::new("sea");
    search.tone = 3;
    let mut tones = PickerState::new("");
    tones.tone = 2;
    tones.focus = PickerFocus::ToneButton;
    picker.handle(&mut tones, KeyPress::new(Key::Enter));
    picker.handle(&mut tones, KeyPress::new(Key::Right));
    let cases = [
        (
            format!("focus in the grid: {}", picker.tip(&grid).unwrap_or_default()),
            grid,
        ),
        ("searching \"sea\"".to_string(), search),
        ("the tone choice open".to_string(), tones),
    ];
    // Each note wrapped to its picker's width, the pickers level under the longest.
    let shown: Vec<_> = cases.into_iter().take(fits as usize).collect();
    let notes: Vec<Vec<String>> = shown.iter().map(|(what, _)| text::wrap(what, w as usize)).collect();
    let rows = notes.iter().map(Vec::len).max().unwrap_or(1) as u16;
    for (k, ((_, mut st), lines)) in shown.into_iter().zip(notes).enumerate() {
        let x = x0 + k as u16 * (w + 2);
        for (r, line) in lines.iter().enumerate() {
            note_in(f, look, x, y + r as u16, line, w);
        }
        f.render_stateful_widget(&picker, Rect::new(x, y + rows, w, h), &mut st);
    }
    y += rows + h + 1;
    if fits < 3 {
        // Narrow: loading and failed under them.
        let loading = EmojiPicker::new(look, Vec::new()).loading(true, 600);
        let failed = EmojiPicker::new(look, Vec::new()).failed(true);
        for (k, (what, p)) in [("loading", loading), ("failed", failed)].into_iter().enumerate() {
            let x = x0 + k as u16 * (w + 2);
            if x + w > f.area().right() {
                break;
            }
            note(f, look, x, y, what);
            f.render_stateful_widget(&p, Rect::new(x, y + 1, w, 9), &mut PickerState::new(""));
        }
        y += 11;
    }
    y - y0
}

/// The reaction bar framed and unframed, the chips, and the chips' bar open. The rows it took.
fn reactions(f: &mut Frame, look: &Look, x0: u16, y0: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x0, y, "Reaction bar");
    y += 2;
    let bar = ReactionBar::new(look)
        .selected(["\u{1F44D}"])
        .picker(EmojiPicker::new(look, groups()))
        .focused(true);
    let mut st = ReactionState::default();
    bar.handle(&mut st, KeyPress::new(Key::Right));
    note(
        f,
        look,
        x0,
        y,
        &format!("framed, thumbs up given, focus: {}", bar.tip(&st).unwrap_or_default()),
    );
    let room = f.area().right().saturating_sub(x0 + 1);
    f.render_stateful_widget(&bar, Rect::new(x0 + 1, y + 1, room, 3), &mut st);
    y += 5;
    let narrow = ReactionBar::new(look)
        .framed(false)
        .picker(EmojiPicker::new(look, groups()))
        .focused(true);
    let mut st = ReactionState::default();
    for _ in 0..7 {
        narrow.handle(&mut st, KeyPress::new(Key::Right));
    }
    note(f, look, x0, y, "unframed in 30 columns, scrolled to the focused one");
    f.render_stateful_widget(&narrow, Rect::new(x0 + 1, y + 1, 30, 1), &mut st);
    y += 3;

    heading(f, look, x0, y, "Reaction chips");
    y += 2;
    let chips = || {
        vec![
            ReactionChip::new("r1", "\u{1F44D}", "thumbs up", 3).mine(true),
            ReactionChip::new("r2", "\u{1F389}", "party popper", 1200),
            ReactionChip::new("r3", "\u{1F440}", "eyes", 1),
        ]
    };
    let plain = ReactionChips::new(look, chips()).add_button(true).focused(true);
    let mut st = ChipsState::default();
    plain.handle(&mut st, KeyPress::new(Key::Right));
    note(
        f,
        look,
        x0,
        y,
        &format!("yours on the first, focus: {}", plain.tip(&st).unwrap_or_default()),
    );
    f.render_stateful_widget(&plain, Rect::new(x0, y + 1, room, 1), &mut st);
    y += 3;
    let with_bar = ReactionChips::new(look, chips())
        .bar(ReactionBar::new(look))
        .focused(true);
    let mut st = ChipsState::default();
    for k in [Key::End, Key::Right, Key::Right, Key::Right, Key::Enter] {
        with_bar.handle(&mut st, KeyPress::new(k));
    }
    note(f, look, x0, y, "the add button opens the bar over it");
    f.render_stateful_widget(&with_bar, Rect::new(x0, y + 4, room, 1), &mut st);
    with_bar.render_bar(f.area(), f.buffer_mut(), &mut st);
    y += 6;
    y - y0
}

/// Tidevann's people, as an app hands them to the mention list.
fn people() -> Vec<MentionPerson> {
    vec![
        MentionPerson::new("u1", "Ada Berg", "ada").detail("On call"),
        MentionPerson::new("u2", "Grace Lund", "grace").detail("Data"),
        MentionPerson::new("u3", "Linus Dahl", "linus").detail("Platform"),
        MentionPerson::new("u4", "Margaret Holm", "margaret"),
    ]
}

/// The composer stacked with files, inline as a pill and opened, busy. The rows it took.
fn composers(f: &mut Frame, look: &Look, x0: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x0, y, "Composer");
    y += 2;
    let files = [
        Attachment::new("a1", "nightly-export.csv").detail("1.2 MB"),
        Attachment::new("a2", "harbor-runs.log").uploading(Some(0.4)),
    ];
    let stacked = Composer::new(look)
        .attachments(files.clone())
        .attach(true)
        .cancel(true)
        .focused(true);
    let mut st = ComposerState::new(
        "Why did sync-inventory fail twice at 11:58 on harbor.example.org, and should we move it after rebuild-index?",
    );
    note(f, look, x0, y, "stacked, a file uploading: Send waits");
    y += 1;
    let h = stacked.height(w, &st);
    f.render_stateful_widget(&stacked, Rect::new(x0, y, w, h), &mut st);
    y += h + 1;

    let ready = Composer::new(look)
        .attach(true)
        .tools(12)
        .focused(true)
        .note("Changes apply to the harbor project only.");
    let mut st = ComposerState::new("Summarize the last run of send-digest");
    st.focus = ComposerFocus::Send;
    st.keyboard = true;
    note(
        f,
        look,
        x0,
        y,
        &format!(
            "ready, a tools room, a note, focus: {}",
            ready.tip(&st).unwrap_or_default()
        ),
    );
    y += 1;
    let h = ready.height(w, &st);
    f.render_stateful_widget(&ready, Rect::new(x0, y, w, h), &mut st);
    if let Some(r) = st.tools_area() {
        note(f, look, r.x, r.y, "app tools");
    }
    y += h + 1;

    // Context chips over the files and the text: one removable chip focused.
    let about = Composer::new(look)
        .context([
            ComposerContext::new("job", "nightly-export").icon(look.glyphs().table),
            ComposerContext::new("host", "db1.example.org"),
            ComposerContext::new("run", "run 1284, failed at 02:14"),
        ])
        .remove_context(true)
        .attachments([Attachment::new("a1", "nightly-export.csv").detail("1.2 MB")])
        .attach(true)
        .focused(true);
    let mut st = ComposerState::new("Why did this run fail?");
    st.focus = ComposerFocus::Context(1);
    st.keyboard = true;
    note(
        f,
        look,
        x0,
        y,
        &format!("context chips, focus: {}", about.tip(&st).unwrap_or_default()),
    );
    y += 1;
    let h = about.height(w, &st);
    f.render_stateful_widget(&about, Rect::new(x0, y, w, h), &mut st);
    y += h + 1;

    let pill = Composer::new(look).attach(true).layout(ComposerLayout::Inline);
    let mut st = ComposerState::new("");
    note(f, look, x0, y, "inline, a pill while it fits");
    y += 1;
    let h = pill.height(w, &st);
    f.render_stateful_widget(&pill, Rect::new(x0, y, w, h), &mut st);
    y += h + 1;

    let busy = Composer::new(look).layout(ComposerLayout::Inline).busy(true).stop(true);
    let mut st = ComposerState::new(
        "Draft the import-orders report for margaret and the larkspur team, with the failed rows first",
    );
    note(f, look, x0, y, "inline opened, an answer streaming: Stop");
    y += 1;
    let h = busy.height(w, &st);
    f.render_stateful_widget(&busy, Rect::new(x0, y, w, h), &mut st);
    y += h + 1;

    // Mentions: @l typed, the list over the caret's line, the second chosen.
    let mention = Composer::new(look)
        .attach(true)
        .focused(true)
        .mentions(Mentions::list(people()));
    let mut st = ComposerState::new("Who can look at rebuild-index? ");
    for c in "@l".chars() {
        mention.handle(&mut st, KeyPress::new(Key::Char(c)));
    }
    mention.handle(&mut st, KeyPress::new(Key::Down));
    note(f, look, x0, y, "mentions, @l typed, Down: the list at the caret");
    y += 1 + 5;
    let h = mention.height(w, &st);
    f.render_stateful_widget(&mention, Rect::new(x0, y, w, h), &mut st);
    mention.render_layer(f.area(), f.buffer_mut(), &mut st);
    y += h + 1;

    // The app's search not yet answered: Searching.
    let search = Composer::new(look)
        .layout(ComposerLayout::Inline)
        .focused(true)
        .mentions(Mentions::search());
    let mut st = ComposerState::new("Paging ");
    for c in "@mar".chars() {
        search.handle(&mut st, KeyPress::new(Key::Char(c)));
    }
    note(f, look, x0, y, "inline, the app's search answering");
    y += 1 + 3;
    let h = search.height(w, &st);
    f.render_stateful_widget(&search, Rect::new(x0, y, w, h), &mut st);
    search.render_layer(f.area(), f.buffer_mut(), &mut st);
    y += h + 1;

    // Dictation is the app's: hearing, the level in the tools' place, attach its cancel.
    let levels = [
        0.1, 0.3, 0.6, 0.9, 0.7, 0.4, 0.2, 0.5, 0.8, 1.0, 0.6, 0.3, 0.1, 0.4, 0.7, 0.5,
    ];
    let hearing = Composer::new(look)
        .attach(true)
        .tools(12)
        .dictation(Dictation::recording(7).levels(levels.iter().copied().cycle().take(60)))
        .focused(true);
    let mut st = ComposerState::new("Rerun send-digest after");
    st.focus = ComposerFocus::Dictate;
    st.keyboard = true;
    note(
        f,
        look,
        x0,
        y,
        &format!(
            "dictating, the app's level; focus: {}",
            hearing.tip(&st).unwrap_or_default()
        ),
    );
    y += 1;
    let h = hearing.height(w, &st);
    f.render_stateful_widget(&hearing, Rect::new(x0, y, w, h), &mut st);
    y += h + 1;

    // The words heard so far, where the app's recognition gives them, in the level's place.
    let words = Composer::new(look)
        .attach(true)
        .layout(ComposerLayout::Inline)
        .dictation(Dictation::recording(65).heard("rerun send-digest after rebuild-index finishes"));
    let mut st = ComposerState::new("");
    note(f, look, x0, y, "inline, dictating: the words heard so far");
    y += 1;
    let h = words.height(w, &st);
    f.render_stateful_widget(&words, Rect::new(x0, y, w, h), &mut st);
    y += h + 1;

    // The microphone refused: why, over the controls, the pill opened.
    let failed = Composer::new(look)
        .attach(true)
        .layout(ComposerLayout::Inline)
        .dictation(Dictation::failed(DictationProblem::Refused));
    let mut st = ComposerState::new("");
    note(f, look, x0, y, "inline, the dictation failed: Escape clears it");
    y += 1;
    let h = failed.height(w, &st);
    f.render_stateful_widget(&failed, Rect::new(x0, y, w, h), &mut st);
    y += h + 1;

    // A dropped video and a log: pasted paths, made chips by the app; the video's dialog.
    let files = [
        Attachment::new("v1", "harbor-dock.mp4")
            .kind(AttachmentKind::Video)
            .detail("MP4, 2.4 MB"),
        Attachment::new("f1", "rebuild-index.log").detail("LOG, 18 KB"),
        Attachment::new("a1", "standup-note.m4a")
            .kind(AttachmentKind::Audio)
            .duration(84),
    ];
    let dropped = Composer::new(look).attachments(files).attach(true).focused(true);
    let mut st = ComposerState::new("What happened at the dock?");
    st.focus = ComposerFocus::File(0);
    st.keyboard = true;
    note(
        f,
        look,
        x0,
        y,
        &format!("dropped files; focus: {}", dropped.tip(&st).unwrap_or_default()),
    );
    y += 1;
    let h = dropped.height(w, &st);
    f.render_stateful_widget(&dropped, Rect::new(x0, y, w, h), &mut st);
    y += h + 1;
    dropped.handle(&mut st, KeyPress::new(Key::Enter));
    let rows = ((f64::from(w) * 9.0 / 32.0).round() as u16).min(12);
    note(f, look, x0, y, "Enter: the video's dialog, the picture the app's");
    y += 1;
    let window = Rect::new(x0, y, w, rows + 5);
    if let Some(p) = dropped.render_player(window, f.buffer_mut(), &mut st) {
        note_in(f, look, p.cells.x + 1, p.cells.y, "the app's video", p.cells.width);
    }
    y += window.height + 1;
    y - y0
}

/// The message composer, wide with the schedule and also send, narrow previewing, previewing
/// markdown with a mention and an empty draft. The rows it took.
fn messages(f: &mut Frame, look: &Look, x0: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x0, y, "Message composer");
    y += 2;
    let full = MessageComposer::new(look)
        .attach(true)
        .on_emoji(true)
        .mention(true)
        .schedule([
            ScheduleTime::new("t1", "Tomorrow at 9:00").detail("Tue"),
            ScheduleTime::new("t2", "Monday at 9:00").detail("Mon"),
        ])
        .send_later(true)
        .also_send_to("#harbor")
        .code_languages([CodeLanguage::new("rust", "Rust"), CodeLanguage::new("sql", "SQL")])
        .focused(true);
    let mut st = MessageState::new("@grace the nightly-export run is green again; rebuild-index next?");
    st.focus = MessageStop::Format(sokkel_tui::MessageFormat::Bold);
    st.keyboard = true;
    let h = full.height(w, &st);
    f.render_stateful_widget(&full, Rect::new(x0, y + 1, w, h), &mut st);
    note(
        f,
        look,
        x0,
        y,
        &format!("written, a schedule, focus: {}", full.tip(&st).unwrap_or_default()),
    );
    y += 1 + h + 1;

    let narrow_w = w.min(50);
    let narrow = MessageComposer::new(look).attach(true).mention(true).focused(false);
    let mut st = MessageState::new("Moved **send-digest** to 07:00 on juniper.");
    st.mode = ComposerMode::Preview;
    let h = narrow.height(narrow_w, &st);
    note_in(f, look, x0, y, "50 columns, previewing: the formats shut", w);
    f.render_stateful_widget(&narrow, Rect::new(x0, y + 1, narrow_w, h), &mut st);
    y += 1 + h + 1;

    // The preview drawn as markdown: a heading, a list, a code block with its language, a mention.
    let preview = MessageComposer::new(look)
        .attach(true)
        .mentions(Mentions::list(people()))
        .focused(false);
    let mut st = MessageState::new(
        "## Nightly export\n\n- **harbor** green again\n- juniper next\n\n```sql\nselect count(*) from runs;\n```\n\nOver to @grace",
    );
    st.mode = ComposerMode::Preview;
    let h = preview.height(w, &st);
    note(f, look, x0, y, "previewing: the draft as markdown, a mention");
    f.render_stateful_widget(&preview, Rect::new(x0, y + 1, w, h), &mut st);
    y += 1 + h + 1;

    let mut st = MessageState::new("");
    st.mode = ComposerMode::Preview;
    let h = preview.height(w, &st);
    note(f, look, x0, y, "previewing an empty draft");
    f.render_stateful_widget(&preview, Rect::new(x0, y + 1, w, h), &mut st);
    y += 1 + h + 1;

    let empty = MessageComposer::new(look).attach(true).more(true);
    let mut st = MessageState::new("");
    st.formatting = false;
    let h = empty.height(w, &st);
    note(f, look, x0, y, "empty, the toolbar hidden: Send faint");
    f.render_stateful_widget(&empty, Rect::new(x0, y + 1, w, h), &mut st);
    y += 1 + h + 1;

    // Files held with no text: Send open; a file's remove with focus.
    let files = MessageComposer::new(look).attach_files(true).focused(true);
    let mut st = MessageState::new("");
    st.formatting = false;
    st.add_files([
        MessageFile::new("harbor-load.png", 24 * 1024),
        MessageFile::new("nightly-export.log", 512),
    ]);
    st.focus = MessageStop::File(1);
    st.keyboard = true;
    let h = files.height(w, &st);
    note(
        f,
        look,
        x0,
        y,
        &format!(
            "attach, two files held: Send open, focus: {}",
            files.tip(&st).unwrap_or_default()
        ),
    );
    f.render_stateful_widget(&files, Rect::new(x0, y + 1, w, h), &mut st);
    y += 1 + h + 1;

    // Mention pressed: an @ put in after a space, everyone suggested.
    let mention = MessageComposer::new(look)
        .attach(true)
        .on_emoji(true)
        .mentions(Mentions::list(people()))
        .focused(true);
    let mut st = MessageState::new("Moved send-digest to 07:00, thanks");
    note(f, look, x0, y, "mention pressed: everyone, the first chosen");
    y += 1 + 4;
    let h = mention.height(w, &st);
    let r = Rect::new(x0, y, w, h);
    f.render_stateful_widget(&mention, r, &mut st);
    st.focus = MessageStop::Mention;
    mention.handle(&mut st, KeyPress::new(Key::Enter));
    f.render_stateful_widget(&mention, r, &mut st);
    mention.render_layer(f.area(), f.buffer_mut(), &mut st);
    y += h + 1;
    y - y0
}

fn devices() -> Vec<DeviceList> {
    vec![
        DeviceList::new(
            "mics",
            "Microphone",
            [Device::new("m1", "Built-in microphone"), Device::new("m2", "Headset")],
        )
        .selected("m2"),
        DeviceList::new("speakers", "Speaker", [Device::new("s1", "Built-in speakers")]).selected("s1"),
    ]
}

/// The call bar floating, with its tray open, docked, narrow, and a devices menu open; the tiles.
/// The rows it took.
fn calls(f: &mut Frame, look: &Look, x0: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x0, y, "Call bar");
    y += 2;
    let bar = |look| {
        CallBar::new(look)
            .microphone(true)
            .microphones(devices())
            .camera(false)
            .cameras([DeviceList::new("cams", "Camera", [Device::new("c1", "Built-in camera")]).selected("c1")])
            .share(true)
            .hand(false)
            .reactions(ReactionBar::new(look))
            .more([CallBarItem::new("captions", "Captions").checked(false)])
            .leave(true)
            .shortcuts(true)
            .focused(true)
    };
    let b = bar(look);
    let mut st = CallBarState::default();
    st.keyboard = true;
    st.focus = CallControl::Camera;
    note(
        f,
        look,
        x0,
        y,
        &format!("floating, muted, sharing, focus: {}", b.tip(&st).unwrap_or_default()),
    );
    let h = b.height(&st);
    f.render_stateful_widget(&b, Rect::new(x0, y + 1, w, h), &mut st);
    y += 1 + h + 1;

    let mut st = CallBarState::default();
    st.focus = CallControl::Reactions;
    b.handle(&mut st, KeyPress::new(Key::Enter));
    note(f, look, x0, y, "the tray open: the reaction bar over the controls");
    let h = b.height(&st);
    f.render_stateful_widget(&b, Rect::new(x0, y + 1, w, h), &mut st);
    y += 1 + h + 1;

    let docked = bar(look).placement(CallPlacement::Docked).focused(false);
    let mut st = CallBarState::default();
    note(f, look, x0, y, "docked");
    let h = docked.height(&st);
    f.render_stateful_widget(&docked, Rect::new(x0, y + 1, w, h), &mut st);
    y += 1 + h + 1;

    // A devices menu opens over the bar: room above it for the menu.
    let narrow_w = w.min(46);
    let narrow = bar(look);
    let mut st = CallBarState::default();
    st.focus = CallControl::More;
    note(
        f,
        look,
        x0,
        y,
        "46 columns: share, hand and the devices in More, opened",
    );
    y += 1;
    let menu_room = 9;
    let r = Rect::new(x0, y + menu_room, narrow_w, 3);
    f.render_stateful_widget(&narrow, r, &mut st);
    narrow.handle(&mut st, KeyPress::new(Key::Enter));
    f.render_stateful_widget(&narrow, r, &mut st);
    narrow.render_menu(Rect::new(x0, y, narrow_w + 30, menu_room + 3), f.buffer_mut(), &mut st);
    y += menu_room + 3 + 1;

    heading(f, look, x0, y, "Call tile");
    y += 3;
    let tw = (w.saturating_sub(6)) / 4;
    let th = CallTile::height(tw);
    let tiles = [
        CallTile::new(look, "ada lovelace").muted(true),
        CallTile::new(look, "grace hopper").hand_raised(true),
        CallTile::new(look, "linus").video(true),
        CallTile::new(look, "margaret").speaking(true).color(Kind::Violet),
    ];
    note(
        f,
        look,
        x0,
        y - 1,
        "muted, hand raised, the app's video, speaking in their color (violet)",
    );
    for (k, t) in tiles.iter().enumerate() {
        let r = Rect::new(x0 + k as u16 * (tw + 2), y, tw, th);
        if t.words_said().starts_with("linus") {
            // The app's video: here only its ground, the picture being the app's.
            f.buffer_mut()
                .set_style(CallTile::picture_area(r), Style::new().bg(look.token("terminal")));
            note(f, look, r.x + 2, r.y + 1, "the app's video");
        }
        f.render_widget(t, r);
    }
    y += th + 1;
    y += stages(f, look, x0, y, w);
    y - y0
}

/// The app's video in a tile's cells, in the stage's look: here only its ground, the picture
/// being the app's.
fn video(f: &mut Frame, stage: &CallStage, r: Rect) {
    f.buffer_mut()
        .set_style(r, Style::new().bg(stage.look().token("terminal")));
}

/// The call stage: five people with the bar over its foot and a caption as the app's overlay;
/// then filling a short room, its tiles scrolled under the bar. The rows it took.
fn stages(f: &mut Frame, look: &Look, x0: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x0, y, "Call stage");
    y += 2;
    // Built with the page's look: the stage draws its tiles and its bar in the dark scheme.
    let bar = CallBar::new(look)
        .microphone(false)
        .camera(false)
        .share(false)
        .hand(false)
        .reactions(ReactionBar::new(look))
        .leave(true);
    let people = || {
        vec![
            CallTile::new(look, "ada lovelace").speaking(true),
            CallTile::new(look, "grace hopper").hand_raised(true),
            CallTile::new(look, "linus").video(true),
            CallTile::new(look, "margaret").muted(true),
            CallTile::new(look, "ada"),
        ]
    };
    let stage = CallStage::new(look, people()).bar(&bar);
    note(
        f,
        look,
        x0,
        y,
        &format!(
            "five people in {} columns, the bar at its foot, the app's caption over it",
            stage.columns(w)
        ),
    );
    y += 1;
    let area = Rect::new(x0, y, w, stage.height(w));
    let r = stage.tile_areas(area)[2];
    video(f, &stage, r);
    f.render_widget(&stage, area);
    note_in(
        f,
        stage.look(),
        r.x + 2,
        r.y + 1,
        "the app's video",
        r.width.saturating_sub(4),
    );
    // The app's overlay: a caption over the tiles, a row clear of the bar.
    let mut st = CallBarState::default();
    if let Some(b) = stage.bar_area(area, &st) {
        let caption = "grace hopper: the nightly export is done";
        let o = stage.overlay_area(area);
        let cw = (text::width(caption) as u16).min(o.width.saturating_sub(4));
        let dark = stage.look();
        let style = TextRole::Body
            .style(dark)
            .fg(dark.token("terminal-foreground"))
            .bg(dark.token("terminal"));
        let cy = b.y.saturating_sub(2).max(o.y);
        if cy < f.area().bottom() {
            f.buffer_mut()
                .set_stringn(o.x + (o.width - cw) / 2, cy, caption, cw as usize, style);
        }
    }
    stage.render_bar(area, f.buffer_mut(), &mut st);
    y += area.height + 1;

    let rows = 12;
    let filled = CallStage::new(look, people())
        .bar(&bar)
        .fill(true)
        .scroll(4)
        .focused(true);
    note(
        f,
        look,
        x0,
        y,
        &format!(
            "fill, {rows} rows, focus ({}): the tiles scrolled 4 rows, under the bar",
            filled.tip().unwrap_or_default()
        ),
    );
    y += 1;
    let area = Rect::new(x0, y, w, rows);
    let r = filled.tile_areas(area)[2];
    video(f, &filled, r);
    f.render_widget(&filled, area);
    filled.render_bar(area, f.buffer_mut(), &mut CallBarState::default());
    y += rows + 1;
    y - y0
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let mut y = area.y + 1;
    let w = area.width.saturating_sub(4);
    y += pickers(f, look, x0, y);
    y += reactions(f, look, x0, y);
    let wide = area.width >= 100;
    if wide {
        let col = (w - 2) / 2;
        let a = composers(f, look, x0, y, col);
        let b = messages(f, look, x0 + col + 2, y, col);
        y += a.max(b);
    } else {
        y += composers(f, look, x0, y, w);
        y += messages(f, look, x0, y, w);
    }
    calls(f, look, x0, y, w);
}

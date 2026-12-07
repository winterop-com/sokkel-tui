//! 10: the composer in a real terminal, with what the app gives it: files dropped onto the
//! terminal, the app's dictation and a video's dialog.
//!
//! Drag files from a file manager onto the terminal (or paste their paths): those `accept` takes
//! (`.csv`, `.log`, text, images and videos) become chips that upload a moment; the rest are
//! refused, and the line above says so. The microphone (Tab to it, or a press) starts the
//! dictation the app fakes here: a level that moves, the time; the check finishes it and the words
//! go in at the caret after a moment of transcribing. Every second dictation fails as a refused
//! microphone would. Escape cancels a dictation or clears its failure. The video chip plays in its
//! dialog, the picture the app's.
//!
//! Usage: cargo run --example 10_composer [-- light] [inline]
//! Keys: type; Enter sends, Ctrl+J breaks the line; Tab and Shift+Tab move; Enter or Space presses;
//! Delete removes a file; Escape. Ctrl+Q quits.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use sokkel_tui::app::{self, Program};
use sokkel_tui::{
    Attachment, AttachmentKind, Composer, ComposerEvent, ComposerLayout, ComposerState, Dictation, DictationPhase,
    DictationProblem, KeyPress, Look, NoteTone, Pointer, StatusLine, TextRole,
};

/// What the app took the transcriber to have heard.
const HEARD: &str = "rerun send-digest after rebuild-index";

struct Chat {
    look: Look,
    state: ComposerState,
    held: Held,
}

/// What the app holds besides the composer's own state.
struct Held {
    layout: ComposerLayout,
    files: Vec<Attachment>,
    /// When each uploading file started, by its id.
    uploads: Vec<(String, u64)>,
    dictation: Dictation,
    /// When the dictation started or began transcribing.
    since: u64,
    tries: u32,
    sent: Vec<String>,
    said: String,
    now: u64,
}

/// The composer as the app builds it each frame, from what it holds.
fn composer<'a>(look: &'a Look, chat: &Held) -> Composer<'a> {
    Composer::new(look)
        .attachments(chat.files.clone())
        .attach(true)
        .cancel(true)
        .accept(".csv,.log,text/*,image/*,video/*")
        .dictation(chat.dictation.clone())
        .layout(chat.layout)
        .elapsed(chat.now)
        .focused(true)
}

impl Held {
    fn heard(&mut self, state: &mut ComposerState, ev: ComposerEvent) {
        match ev {
            ComposerEvent::Send(text) => {
                let files = self.files.len();
                self.sent.push(if files > 0 {
                    format!("{text}  ({files} files)")
                } else {
                    text
                });
                state.clear();
                self.files.clear();
                self.said = "Sent.".into();
            }
            ComposerEvent::Attach => {
                self.said = "A terminal has no file picker: drop files onto it, or paste their paths.".into();
            }
            ComposerEvent::Files { taken, refused } => {
                for f in &taken {
                    let a = Attachment::from_file(f).uploading(Some(0.0));
                    self.uploads.push((a.id.clone(), self.now));
                    self.files.push(a);
                }
                self.said = match (taken.len(), refused.first()) {
                    (_, Some(r)) => format!("{} is not a file this takes.", r.name),
                    (n, None) => format!("{n} files attached."),
                };
            }
            ComposerEvent::Remove(id) | ComposerEvent::Cancel(id) => {
                self.files.retain(|a| a.id != id);
                self.uploads.retain(|(u, _)| *u != id);
            }
            ComposerEvent::Dictate => {
                self.tries += 1;
                self.since = self.now;
                self.dictation = if self.tries.is_multiple_of(2) {
                    Dictation::failed(DictationProblem::Refused)
                } else {
                    Dictation::recording(0)
                };
            }
            ComposerEvent::FinishDictating => {
                self.since = self.now;
                self.dictation = Dictation::transcribing();
            }
            ComposerEvent::CancelDictation => self.dictation = Dictation::idle(),
            ComposerEvent::Play(id) => self.said = format!("Playing {id}: the app draws the video."),
            ComposerEvent::ClosePlayer(_) => self.said = "Closed.".into(),
            _ => {}
        }
    }
}

impl Program for Chat {
    fn look(&self) -> &Look {
        &self.look
    }

    fn draw(&mut self, f: &mut Frame) {
        let area = f.area();
        let look = &self.look;
        f.buffer_mut().set_style(
            area,
            Style::new().bg(look.token("background")).fg(look.token("foreground")),
        );
        let quiet = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        let body = TextRole::Body.style(look).fg(look.token("foreground"));
        let w = area.width.saturating_sub(4).min(100);
        let x = area.x + 2;
        f.buffer_mut().set_string(x, area.y + 1, "Tidevann assistant", body);
        let held = &self.held;
        let composer = composer(look, held);
        let h = composer.height(w, &self.state).min(area.height.saturating_sub(4));
        let top = area.bottom().saturating_sub(h + 2);
        for (k, line) in held.sent.iter().rev().enumerate() {
            let y = top.saturating_sub(2 + k as u16);
            if y <= area.y + 2 {
                break;
            }
            f.buffer_mut().set_stringn(x, y, line, w as usize, body);
        }
        f.buffer_mut()
            .set_stringn(x, top.saturating_sub(1), &held.said, w as usize, quiet);
        let r = Rect::new(x, top, w, h);
        f.render_stateful_widget(&composer, r, &mut self.state);
        composer.render_layer(area, f.buffer_mut(), &mut self.state);
        if let Some(p) = composer.render_player(area, f.buffer_mut(), &mut self.state) {
            let words = "the app's video plays here";
            let cx = p.cells.x + p.cells.width.saturating_sub(words.len() as u16) / 2;
            f.buffer_mut().set_stringn(
                cx,
                p.cells.y + p.cells.height / 2,
                words,
                p.cells.width as usize,
                Style::new()
                    .fg(look.token("muted-foreground"))
                    .bg(look.token("terminal")),
            );
        }
        if let Some(at) = self.state.cursor_position() {
            f.set_cursor_position(at);
        }
        let tip = composer.tip(&self.state).unwrap_or_default();
        let foot = StatusLine::new(look).note(tip, NoteTone::Plain);
        f.render_widget(&foot, Rect::new(area.x, area.bottom() - 1, area.width, 1));
    }

    fn key(&mut self, key: KeyPress) -> bool {
        if app::quits(key) {
            return true;
        }
        let ev = composer(&self.look, &self.held).handle(&mut self.state, key);
        self.held.heard(&mut self.state, ev);
        false
    }

    fn pointer(&mut self, p: Pointer) {
        let ev = composer(&self.look, &self.held).pointer(&mut self.state, p);
        self.held.heard(&mut self.state, ev);
    }

    fn paste(&mut self, text: &str) {
        let ev = composer(&self.look, &self.held).paste(&mut self.state, text);
        self.held.heard(&mut self.state, ev);
    }

    fn tick(&mut self, now: u64) {
        let state = &mut self.state;
        let held = &mut self.held;
        held.now = now;
        for a in &mut held.files {
            if let Some((_, t)) = held.uploads.iter().find(|(id, _)| *id == a.id) {
                let share = (now.saturating_sub(*t) as f64 / 3000.0).min(1.0);
                if share >= 1.0 {
                    a.uploading = false;
                    a.progress = None;
                } else {
                    a.progress = Some(share);
                }
            }
        }
        let done: Vec<String> = held
            .files
            .iter()
            .filter(|a| !a.uploading)
            .map(|a| a.id.clone())
            .collect();
        held.uploads.retain(|(id, _)| !done.contains(id));
        let gone = now.saturating_sub(held.since);
        match held.dictation.phase {
            DictationPhase::Recording => {
                let levels = (0..(gone / 100)).map(|k| {
                    let t = k as f64 * 0.7;
                    ((t.sin() * 0.5 + 0.5) * (0.6 + 0.4 * (t * 0.31).cos().abs())).clamp(0.0, 1.0)
                });
                held.dictation = Dictation::recording(gone / 1000).levels(levels);
            }
            DictationPhase::Transcribing if gone > 1200 => {
                state.insert_transcript(HEARD);
                held.dictation = Dictation::idle();
            }
            _ => {}
        }
    }
}

fn main() -> std::io::Result<()> {
    let inline = std::env::args().any(|a| a == "inline");
    let held = Held {
        layout: if inline {
            ComposerLayout::Inline
        } else {
            ComposerLayout::Stacked
        },
        files: vec![
            Attachment::new("harbor-dock.mp4", "harbor-dock.mp4")
                .kind(AttachmentKind::Video)
                .detail("MP4, 2.4 MB"),
        ],
        uploads: Vec::new(),
        dictation: Dictation::idle(),
        since: 0,
        tries: 0,
        sent: Vec::new(),
        said: "Drop files onto the terminal, or Tab to the microphone.".into(),
        now: 0,
    };
    let mut chat = Chat {
        look: app::look_from_args("tidevann"),
        state: ComposerState::new(""),
        held,
    };
    app::run(&mut chat)
}

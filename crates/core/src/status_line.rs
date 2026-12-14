//! StatusLine, from sokkel-design `parts/status-line`.
//!
//! The shell's foot: one row with a note at its start (a live dot and words, in a tone) and facts at
//! its end. While a control has keyboard focus, its tooltip's words, or a disabled control's reason,
//! take the note's place (principle 23): a terminal has no floating box for them.
//!
//! In cells (the part's `cells` note) the strip is one row, a column of padding at each end, its
//! items two columns apart; the facts take at most 70 percent of the width from the end and the note
//! the rest, cut short. Each fact keeps its whole width; one with no room left drops out of sight
//! whole, from the end, so only whole facts show, and a fact alone in a strip too narrow for it has
//! its value cut short inside its own box. The rule over the strip is a row of the rule glyph at
//! regular; at compact the strip's ground alone sets it apart.
//!
//! A server among the facts (`server`, [`Fact::server`]): `status-dot` in its state's color (the
//! server menu's: up `status-succeeded`, down `status-failed`, checking `status-skipped`, an app's
//! own state in its tone), a column, then its name (in the code item's ink with `code`); while the
//! server is neither well nor being asked its state's words follow the name a column apart, in the
//! state's ink, the server menu's words (`serverMenu.up`, `down`, `checking`), so the top bar and
//! the foot say a state alike. The pulse while it is asked is not drawn, as the server menu's is
//! not. Cut short alone, the name gives way; the dot and the state's words stay.

use crate::button::Tip;
use crate::cells::by_density;
use crate::look::{Look, Rgba};
use crate::server_menu::{OwnState, ServerMenu, ServerState, ServerWords};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// The note's tone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoteTone {
    #[default]
    Plain,
    Live,
    Warn,
    Error,
}

/// One fact: an optional label and its value, the value in the code face's ink when it is a code;
/// or a server ([`Fact::server`]), its value the server's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub label: Option<String>,
    pub value: String,
    pub code: bool,
    /// A server's state, its own states and their words, for a server fact (`StatusServer`).
    pub server: Option<ServerFact>,
}

/// What a server fact says beside its name: its state, the app's own states, and the words.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ServerFact {
    /// `up`, `down`, `checking`, or a state named in `states`.
    pub state: ServerState,
    /// The app's own states with their words and tones (`degraded` in warning); one named `up`,
    /// `down` or `checking` changes that state's words or tone.
    pub states: Vec<OwnState>,
    /// The states' words: a server menu's, so the two say a state alike.
    pub words: ServerWords,
}

impl Fact {
    pub fn new(value: impl Into<String>) -> Fact {
        Fact {
            label: None,
            value: value.into(),
            code: false,
            server: None,
        }
    }

    /// The server an app talks to (`server`, sokkel-ui's `StatusServer`): a dot in its state's
    /// color and its name, its state's words after the name while it is neither well nor being
    /// asked.
    pub fn server(name: impl Into<String>, state: ServerState) -> Fact {
        Fact {
            server: Some(ServerFact {
                state,
                ..ServerFact::default()
            }),
            ..Fact::new(name)
        }
    }

    /// A server fact's own states (`states`). Nothing for any other fact.
    pub fn states(mut self, states: impl IntoIterator<Item = OwnState>) -> Fact {
        if let Some(s) = &mut self.server {
            s.states = states.into_iter().collect();
        }
        self
    }

    /// A server fact's words (`words`), the server menu's. Nothing for any other fact.
    pub fn server_words(mut self, words: ServerWords) -> Fact {
        if let Some(s) = &mut self.server {
            s.words = words;
        }
        self
    }

    pub fn labeled(label: impl Into<String>, value: impl Into<String>) -> Fact {
        Fact {
            label: Some(label.into()),
            ..Fact::new(value)
        }
    }

    /// The value is a code (a host, a key): drawn in the code item's ink.
    pub fn code(mut self) -> Fact {
        self.code = true;
        self
    }

    /// A server fact read by the server menu: its dot's color, its words' ink, and the words that
    /// follow its name while it is neither well nor being asked.
    fn server_look(&self, look: &Look) -> Option<(Rgba, Rgba, Option<String>)> {
        let s = self.server.as_ref()?;
        let menu = ServerMenu::new(look, self.value.clone(), s.state.clone())
            .states(s.states.clone())
            .words(s.words.clone());
        let (dot, ink) = menu.state_colors(&s.state);
        Some((dot, ink, (!menu.well()).then(|| menu.state_words(&s.state))))
    }

    /// The columns before its value: its label and a column, or a server's dot and a column.
    fn lead_width(&self) -> usize {
        if self.server.is_some() {
            return 2;
        }
        self.label.as_ref().map_or(0, |l| text::width(l) + 1)
    }

    /// The columns after its value: a column and a server's state words, while it is not well.
    fn trail_width(&self, look: &Look) -> usize {
        self.server_look(look)
            .and_then(|(_, _, w)| w)
            .map_or(0, |w| 1 + text::width(&w))
    }

    fn width(&self, look: &Look) -> usize {
        self.lead_width() + text::width(&self.value) + self.trail_width(look)
    }
}

/// The shell's foot.
#[derive(Debug, Clone)]
pub struct StatusLine<'a> {
    look: &'a Look,
    note: Option<String>,
    tone: NoteTone,
    live: bool,
    facts: Vec<Fact>,
    tip: Option<Tip>,
}

impl<'a> StatusLine<'a> {
    pub fn new(look: &'a Look) -> StatusLine<'a> {
        StatusLine {
            look,
            note: None,
            tone: NoteTone::Plain,
            live: false,
            facts: Vec::new(),
            tip: None,
        }
    }

    /// The note at the strip's start, in a tone.
    pub fn note(mut self, words: impl Into<String>, tone: NoteTone) -> Self {
        self.note = Some(words.into());
        self.tone = tone;
        self
    }

    /// The live dot before the note.
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    pub fn facts(mut self, facts: impl IntoIterator<Item = Fact>) -> Self {
        self.facts = facts.into_iter().collect();
        self
    }

    /// A focused control's tip: its words, and its keys after two columns, in the note's place.
    pub fn tip(mut self, tip: Option<Tip>) -> Self {
        self.tip = tip;
        self
    }

    /// The rows it takes: the strip, and its rule at regular.
    pub fn height(look: &Look) -> u16 {
        1 + by_density(look, 1, 0)
    }
}

impl Widget for StatusLine<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &StatusLine<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 4 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let strip = "status-line.base.rest.strip";
        let ground = look
            .paint(strip, "ground")
            .unwrap_or_else(|| look.color("page-foot-ground"));
        buf.set_style(area, Style::new().bg(t(ground)));
        let mut y = area.y;
        if area.height >= 2 && by_density(look, 1, 0) == 1 {
            let rule = look
                .paint(strip, "rule")
                .unwrap_or_else(|| look.color("page-foot-line"));
            for x in area.x..area.right() {
                buf[(x, y)].set_symbol(glyphs.rule).set_fg(t(rule));
            }
            y += 1;
        }
        let ink = |key: &str| {
            look.paint(&format!("status-line.base.{key}"), "ink")
                .unwrap_or_else(|| look.color("page-foot-ink"))
        };
        let help = TextRole::Help.style(look).bg(t(ground));

        // The facts at the end, at most 70 percent of the width, two columns apart. Each keeps its
        // whole width; one with no room left drops out of sight whole, from the end, so only whole
        // facts show. The first fact left alone in a room too narrow for it has its value cut
        // short in its own box, while its label and an ellipsis fit; else no fact shows.
        let inner_w = area.width.saturating_sub(2);
        let room = (inner_w as usize) * 7 / 10;
        let ellipsis_w = text::width(glyphs.ellipsis);
        let mut used = 0;
        let mut count = 0;
        for f in &self.facts {
            let w = f.width(look) + if count > 0 { 2 } else { 0 };
            if used + w > room {
                break;
            }
            used += w;
            count += 1;
        }
        let mut last_value = None;
        if count == 0
            && let Some(alone) = self.facts.first()
        {
            let value_room = room.saturating_sub(alone.lead_width() + alone.trail_width(look));
            if value_room > ellipsis_w {
                let value = text::truncate(&alone.value, value_room, glyphs.ellipsis);
                used = alone.lead_width() + text::width(&value) + alone.trail_width(look);
                count = 1;
                last_value = Some(value);
            }
        }
        let shown = &self.facts[..count];
        let mut x = area.right() - 1 - used as u16;
        for (i, f) in shown.iter().enumerate() {
            if i > 0 {
                x += 2;
            }
            let server = f.server_look(look);
            if let Some((dot, _, _)) = server {
                buf.set_string(x, y, glyphs.status_dot, help.fg(t(dot)));
                x += 2;
            } else if let Some(l) = &f.label {
                buf.set_string(x, y, l, help.fg(t(ink("rest.itemLabel"))));
                x += text::width(l) as u16 + 1;
            }
            let value_ink = if f.code { ink("code.item") } else { ink("rest.item") };
            let value = last_value.as_ref().unwrap_or(&f.value);
            buf.set_string(x, y, value, help.fg(t(value_ink)));
            x += text::width(value) as u16;
            if let Some((_, state_ink, Some(words))) = server {
                buf.set_string(x + 1, y, &words, help.fg(t(state_ink)));
                x += 1 + text::width(&words) as u16;
            }
        }

        // The note in the rest, or a focused control's tip in its place.
        let note_room = (inner_w as usize).saturating_sub(used + if used > 0 { 2 } else { 0 });
        let mut nx = area.x + 1;
        if let Some(tip) = &self.tip {
            let words = text::truncate(&tip.words, note_room, glyphs.ellipsis);
            buf.set_string(nx, y, &words, help.fg(t(ink("rest.note"))));
            nx += text::width(&words) as u16;
            if let Some(keys) = &tip.shortcut
                && text::width(&words) + 2 + text::width(keys) <= note_room
            {
                buf.set_string(nx + 2, y, keys, help.fg(t(ink("code.item"))));
            }
            return;
        }
        let tone = match self.tone {
            NoteTone::Plain => "rest",
            NoteTone::Live => "toneLive",
            NoteTone::Warn => "toneWarn",
            NoteTone::Error => "toneError",
        };
        let note_ink = ink(&format!("{tone}.note"));
        let mut room = note_room;
        if self.live {
            let dot = look
                .paint("status-line.base.live.liveDot", "ground")
                .unwrap_or(note_ink);
            let dot = if self.tone == NoteTone::Plain { dot } else { note_ink };
            buf.set_string(nx, y, glyphs.status_dot, help.fg(t(dot)));
            nx += 2;
            room = room.saturating_sub(2);
        }
        if let Some(n) = &self.note {
            let words = text::truncate(n, room, glyphs.ellipsis);
            buf.set_string(nx, y, words, help.fg(t(note_ink)));
        }
    }
}

//! Banner: a state that holds until it changes (the server not answering, a read-only instance),
//! in a row across the top of the content, from sokkel-design `parts/banner` and the `banner` slot
//! of `patterns/shell` (between the top bar and the content, not scrolling).
//!
//! In cells (the part's `cells` note): one row on the tone's flat ground (`banner.{tone}.rest.
//! container`), in the tone's ink, padded a column at each end. The tone's mark (or the app's icon)
//! and a column, then the words in the body role, cut with the ellipsis where they do not fit (the
//! whole said in the status line, principle 23; [`Banner::cut`]). The app's actions at the row's
//! end as one-row buttons (`sm`, outline), a column apart and a column after the words, then, with
//! a dismiss, the `x` as a three-column icon button in the strip's ink, its name
//! ([`BannerWords::dismiss`]) said in the status line while it has focus. The rule under the strip
//! has no row of its own: the flat ground marks it.

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// A banner's tone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BannerTone {
    Critical,
    Warning,
    #[default]
    Info,
    Good,
}

impl BannerTone {
    fn key(self) -> &'static str {
        match self {
            BannerTone::Critical => "critical",
            BannerTone::Warning => "warning",
            BannerTone::Info => "info",
            BannerTone::Good => "good",
        }
    }
}

/// The words a banner says, with the spec's English defaults, each under its message id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BannerWords {
    /// `banner.dismiss`: the dismiss button's name and tip.
    pub dismiss: String,
}

impl Default for BannerWords {
    fn default() -> Self {
        BannerWords {
            dismiss: "Dismiss".into(),
        }
    }
}

impl BannerWords {
    /// A word by its message id (`banner.dismiss`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        match id {
            "banner.dismiss" => Some(&self.dismiss),
            _ => None,
        }
    }
}

/// What a press or a key reaches in a banner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerHit {
    /// One of the app's actions, by its place.
    Action(usize),
    Dismiss,
}

/// Where a banner drawn in a row put its pieces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BannerLayout {
    /// The words' room.
    pub words: Rect,
    /// Each action, by its place.
    pub actions: Vec<(usize, Rect)>,
    pub dismiss: Option<Rect>,
}

/// A row across the content for a state that holds.
#[derive(Debug, Clone)]
pub struct Banner<'a> {
    look: &'a Look,
    tone: BannerTone,
    words: String,
    icon: Option<String>,
    actions: Vec<String>,
    dismiss: bool,
    focus: Option<BannerHit>,
    banner_words: BannerWords,
}

impl<'a> Banner<'a> {
    pub fn new(look: &'a Look, tone: BannerTone, words: impl Into<String>) -> Banner<'a> {
        Banner {
            look,
            tone,
            words: words.into(),
            icon: None,
            actions: Vec::new(),
            dismiss: false,
            focus: None,
            banner_words: BannerWords::default(),
        }
    }

    pub fn words(&self) -> &str {
        &self.words
    }

    pub fn tone(&self) -> BannerTone {
        self.tone
    }

    /// The app's own glyph in the tone's mark's place.
    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    /// The app's actions at the row's end (Retry, Reload), by their labels.
    pub fn actions(mut self, labels: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.actions = labels.into_iter().map(Into::into).collect();
        self
    }

    /// A dismiss button ends the row (`onDismiss`): the app stops drawing the banner when it is
    /// pressed.
    pub fn dismiss(mut self, on: bool) -> Self {
        self.dismiss = on;
        self
    }

    /// Keyboard focus on an action or on the dismiss: its ring is drawn.
    pub fn focused(mut self, hit: Option<BannerHit>) -> Self {
        self.focus = hit;
        self
    }

    pub fn banner_words(mut self, words: BannerWords) -> Self {
        self.banner_words = words;
        self
    }

    /// What its controls stand for, in Tab order: each action, then the dismiss.
    pub fn stops(&self) -> Vec<BannerHit> {
        (0..self.actions.len())
            .map(BannerHit::Action)
            .chain(self.dismiss.then_some(BannerHit::Dismiss))
            .collect()
    }

    /// What the status line says while `hit` has focus: the dismiss's name.
    pub fn tip(&self, hit: BannerHit) -> Option<String> {
        (hit == BannerHit::Dismiss).then(|| self.banner_words.dismiss.clone())
    }

    /// What the status line says for the control with keyboard focus, if any.
    pub fn focus_tip(&self) -> Option<String> {
        self.focus.and_then(|h| self.tip(h))
    }

    fn button(&self, k: usize) -> Button<'a> {
        Button::new(self.look, self.actions[k].clone())
            .variant(ButtonVariant::Outline)
            .size(ButtonSize::Sm)
            .focused(self.focus == Some(BannerHit::Action(k)))
    }

    /// The columns its end takes: the actions a column apart and a column after the words, then
    /// the dismiss a column after them.
    fn end_w(&self) -> u16 {
        let actions: u16 = (0..self.actions.len()).map(|k| self.button(k).width() + 1).sum();
        actions + if self.dismiss { 4 } else { 0 }
    }

    /// The pad at the start, the mark and the space after it.
    fn lead(&self) -> u16 {
        1 + 2
    }

    /// Where its pieces land in the row `area`.
    pub fn layout(&self, area: Rect) -> BannerLayout {
        let row = Rect { height: 1, ..area };
        let mut out = BannerLayout::default();
        // The end, from the row's last column inward: the pad, the dismiss, the actions.
        let mut end = row.right().saturating_sub(1);
        if self.dismiss {
            end = end.saturating_sub(3);
            out.dismiss = Some(Rect::new(end, row.y, 3, 1));
            end = end.saturating_sub(1);
        }
        let mut places = Vec::new();
        for k in (0..self.actions.len()).rev() {
            let w = self.button(k).width();
            end = end.saturating_sub(w);
            places.push((k, Rect::new(end, row.y, w, 1)));
            end = end.saturating_sub(1);
        }
        places.reverse();
        out.actions = places;
        let x = row.x + self.lead();
        out.words = Rect::new(x, row.y, end.saturating_sub(x), 1);
        out
    }

    /// Whether its words are cut short at `width` columns.
    pub fn cut(&self, width: u16) -> bool {
        text::width(&self.words) as u16 + self.lead() + 1 + self.end_w() > width
    }

    /// What a press at `at` lands on, in a banner drawn in `area`.
    pub fn hit(&self, area: Rect, at: Position) -> Option<BannerHit> {
        let l = self.layout(area);
        if l.dismiss.is_some_and(|r| r.contains(at)) {
            return Some(BannerHit::Dismiss);
        }
        l.actions
            .iter()
            .find(|(_, r)| r.contains(at))
            .map(|(k, _)| BannerHit::Action(*k))
    }

    fn colors(&self) -> (Rgba, Rgba) {
        let look = self.look;
        // The contract's banner container, its tone's ground in its opaque form, and its ink.
        let tone = self.tone.key();
        let key = format!("banner.{tone}.rest.container");
        let card = look.color("card");
        (
            look.paint(&key, "ground").unwrap_or(card),
            look.paint(&key, "ink")
                .unwrap_or_else(|| look.color(&format!("{tone}-ink"))),
        )
    }
}

impl Widget for &Banner<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 6 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let (ground, ink) = self.colors();
        // In sixteen colors a tone's wash and its ink fall to one index (both by the tone's
        // token): the words then take the terminal's own ink (`foreground`), so they still read.
        let ink = if t(ground) == t(ink) {
            look.color("foreground")
        } else {
            ink
        };
        let row = Rect { height: 1, ..area };
        buf.set_style(row, Style::new().bg(t(ground)));
        let mark = self.icon.as_deref().unwrap_or(match self.tone {
            BannerTone::Critical => glyphs.issue_critical,
            BannerTone::Warning => glyphs.issue_warning,
            BannerTone::Info => glyphs.info,
            BannerTone::Good => glyphs.circle_check,
        });
        let style = Style::new().fg(t(ink)).bg(t(ground));
        buf.set_string(row.x + 1, row.y, mark, style);
        let l = self.layout(row);
        let words = text::truncate(&self.words, l.words.width as usize, glyphs.ellipsis);
        buf.set_string(
            l.words.x,
            row.y,
            words,
            TextRole::Body.style(look).fg(t(ink)).bg(t(ground)),
        );
        for (k, r) in &l.actions {
            self.button(*k).render(*r, buf);
        }
        // The dismiss: parts/button's ghost icon button, its glyph in the strip's ink; keyboard
        // focus draws the ring in the columns beside the glyph.
        if let Some(r) = l.dismiss {
            buf.set_string(r.x + 1, r.y, glyphs.close, style);
            if self.focus == Some(BannerHit::Dismiss) {
                let ring = Style::new().fg(t(look.color("ring"))).bg(t(ground));
                buf.set_string(r.x, r.y, glyphs.ring_start, ring);
                buf.set_string(r.x + 2, r.y, glyphs.ring_end, ring);
            }
        }
    }
}

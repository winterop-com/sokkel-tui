//! CallTile, from sokkel-design `parts/call-tile`.
//!
//! One person on a call: a 16:9 tile on the call's dark ground, their video filling it or their
//! picture centered, their name at its foot on a dark chip, with a struck microphone while muted
//! and a hand while raised, and a ring inside its edge while they speak.
//!
//! In cells (the spec's `cells` note, and sokkel-tui's reading where it says nothing, proposal c16,
//! after c10's for the video parts):
//! - The video is the app's (c10, 0): a cell holds no picture. With [`CallTile::video`] the tile
//!   leaves every cell to the app, which draws its picture first ([`CallTile::picture_area`], the
//!   whole tile); the tile then draws only its name chip over it.
//! - A tile `w` columns wide is `round(w * 9 / 32)` rows (c10, 1), at least three.
//! - Without video the tile is its variant's ground, flat on `terminal`: `call-tile.plain` without
//!   a color, `call-tile.<color>` (blue, green, jade, pink, teal, violet) with one. The person's
//!   picture is the app's too, so the tile draws what PersonAvatar draws without one: their
//!   initials (the page-title role) in a box of rounded corners in their color, the opaque
//!   `kind-<color>` token of [`CallTile::color`], or without it the kind their name picks
//!   ([`Kind::of`]). The box is 16 percent of the tile's width, between 64 and 160 px (8 to 19
//!   columns), and half as many rows as columns, a cell being twice as tall as wide; it is left
//!   out where the tile has no room.
//! - The name chip is on the foot row, a column in (8 px): a pad, the struck microphone and a
//!   column while muted, the hand and a column while raised, the name cut with an ellipsis, a pad,
//!   on the name's ground in `terminal-foreground` at the help role. Its 8 px off the foot is no row.
//! - In sixteen colors a variant's ground (a wash) takes no index of its own, so the tile stands on
//!   the stage's `terminal` (ansi-black) and the color is its initials' alone, in their kind's
//!   index, the kind their name picks without one (the spec's `cells` note, settled in 0.38.4);
//!   the initials keep their index on ansi-black (`colorDepth.ansi16.onBlack`); the chip is `terminal` and
//!   `terminal-foreground` (ansi-white), taken by name.
//! - Speaking ([`CallTile::speaking`]): the ring 3 px wide in `good` inside the tile's edge is a
//!   box in its ring color (`call-tile.base.speaking.speaking`) round the tile's outermost cells,
//!   in `radius-surface`'s corners, over the video too; the picture and the name chip stand inside
//!   it, the chip a row up (the spec's `cells` note). Without color the box's glyphs carry it. The
//!   status line says it ([`CallTile::words_said`]).
//! - A tile drawn in a call stage wears the dark scheme: the stage draws it in its own look.

use crate::cells::cols;
use crate::chat::{self, legible};
use crate::chip::Kind;
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Block, Borders, Widget};

/// The picture's share of the tile's width, in percent, and its least and most in px.
const PICTURE_SHARE: f64 = 0.16;
const PICTURE_MIN_PX: f64 = 64.0;
const PICTURE_MAX_PX: f64 = 160.0;

/// A tile's words, with the spec's English defaults: the marks' names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallTileWords {
    pub muted: String,
    pub hand_raised: String,
    pub speaking: String,
}

impl Default for CallTileWords {
    fn default() -> CallTileWords {
        CallTileWords {
            muted: "Muted".into(),
            hand_raised: "Hand raised".into(),
            speaking: "Speaking".into(),
        }
    }
}

/// One person on a call. Build it each frame and draw it in the tile's area.
#[derive(Debug, Clone)]
pub struct CallTile<'a> {
    look: &'a Look,
    name: String,
    muted: bool,
    hand_raised: bool,
    speaking: bool,
    color: Option<Kind>,
    video: bool,
    words: CallTileWords,
}

impl<'a> CallTile<'a> {
    pub fn new(look: &'a Look, name: impl Into<String>) -> CallTile<'a> {
        CallTile {
            look,
            name: name.into(),
            muted: false,
            hand_raised: false,
            speaking: false,
            color: None,
            video: false,
            words: CallTileWords::default(),
        }
    }

    pub fn muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    pub fn hand_raised(mut self, raised: bool) -> Self {
        self.hand_raised = raised;
        self
    }

    /// They are speaking (`speaking`): a ring inside the tile's edge.
    pub fn speaking(mut self, speaking: bool) -> Self {
        self.speaking = speaking;
        self
    }

    /// Their color (`color`): the tile's ground (its variant) and their initials' box and ink;
    /// without it the plain ground and the kind their name picks.
    pub fn color(mut self, color: Kind) -> Self {
        self.color = Some(color);
        self
    }

    /// Their video is shown (`children`): the app draws it in [`CallTile::picture_area`] first.
    pub fn video(mut self, on: bool) -> Self {
        self.video = on;
        self
    }

    pub fn words(mut self, words: CallTileWords) -> Self {
        self.words = words;
        self
    }

    /// Whether their video is shown: the app draws it in the tile's cells.
    pub fn has_video(&self) -> bool {
        self.video
    }

    /// The rows a tile `width` columns wide takes: 16:9 in cells twice as tall as wide.
    pub fn height(width: u16) -> u16 {
        ((width as f64 * 9.0 / 32.0).round() as u16).max(3)
    }

    /// Where the app draws the person's video in a tile drawn at `area`: all of it.
    pub fn picture_area(area: Rect) -> Rect {
        area
    }

    /// Their initials: the first letter of their first two words, upper case.
    pub fn initials(&self) -> String {
        self.name
            .split_whitespace()
            .take(2)
            .filter_map(|w| w.chars().next())
            .flat_map(char::to_uppercase)
            .collect()
    }

    /// What the marks before the name and the ring say, for the status line or a reader:
    /// `ada, Muted, Speaking`.
    pub fn words_said(&self) -> String {
        let mut s = self.name.clone();
        if self.muted {
            s += &format!(", {}", self.words.muted);
        }
        if self.hand_raised {
            s += &format!(", {}", self.words.hand_raised);
        }
        if self.speaking {
            s += &format!(", {}", self.words.speaking);
        }
        s
    }

    /// The person's color: their kind's token, given or picked by their name.
    fn kind_token(&self) -> String {
        let kind = self.color.unwrap_or_else(|| Kind::of(&self.name));
        format!("kind-{}", kind.key())
    }

    /// The paint key of the tile's ground: its variant, plain without a color.
    fn container_key(&self) -> String {
        let variant = self.color.map_or("plain", Kind::key);
        format!("call-tile.{variant}.rest.container")
    }

    /// Draw the tile at `area` in `look`: its own, or the dark scheme a call stage wears.
    pub(crate) fn draw(&self, look: &Look, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 4 || area.height == 0 {
            return;
        }
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let sixteen = look.depth() == Depth::Ansi16;
        let term = look.color("terminal");
        // The variant's ground; in sixteen colors the stage's, by name (see the module's note).
        let ground = if sixteen {
            look.token("terminal")
        } else {
            t(look.paint(&self.container_key(), "ground").unwrap_or(term))
        };
        if !self.video {
            buf.set_style(area, Style::new().bg(ground));
            for y in area.top()..area.bottom() {
                for x in area.left()..area.right() {
                    buf[(x, y)].set_symbol(" ");
                }
            }
        }
        // While they speak, the ring round the outermost cells; the rest stands inside it.
        let area = if self.speaking && area.width >= 6 && area.height >= 4 {
            let ring = look
                .ring("call-tile.base.speaking.speaking", "ring")
                .unwrap_or_else(|| look.color("good"));
            let mut st = Style::new().fg(t(ring));
            if !self.video {
                st = st.bg(ground);
            }
            Block::new()
                .borders(Borders::ALL)
                .border_set(look.border_set("radius-surface"))
                .border_style(st)
                .render(area, buf);
            Rect::new(area.x + 1, area.y + 1, area.width - 2, area.height - 2)
        } else {
            area
        };
        if !self.video {
            // The initials in a rounded box in the person's color, centered over the name row.
            let px =
                (area.width as f64 * crate::cells::PX_PER_COL * PICTURE_SHARE).clamp(PICTURE_MIN_PX, PICTURE_MAX_PX);
            let aw = cols(px).max(3);
            let ah = (aw / 2).max(3);
            let room = area.height.saturating_sub(1);
            if aw + 2 <= area.width && ah <= room {
                let x = area.x + (area.width - aw) / 2;
                let y = area.y + (room - ah) / 2;
                let r = Rect::new(x, y, aw, ah);
                let c = look.token(&self.kind_token());
                let block = Block::new()
                    .borders(Borders::ALL)
                    .border_set(look.border_set("radius-surface"))
                    .border_style(Style::new().fg(c).bg(ground));
                block.render(r, buf);
                let ini = self.initials();
                let iw = text::width(&ini) as u16;
                if iw + 2 <= aw {
                    let st = TextRole::PageTitle.style(look).fg(c).bg(ground);
                    chat::put(buf, x + (aw - iw) / 2, y + (ah - 1) / 2, &ini, iw, st);
                }
            }
        }

        // The name chip on the foot row, a column in.
        let y = area.bottom() - 1;
        let x = area.x + 1;
        let room = area.width.saturating_sub(2);
        if room < 3 {
            return;
        }
        let chip_ground = look.paint("call-tile.base.rest.name", "ground").unwrap_or(term);
        let ink = look
            .paint("call-tile.base.rest.name", "ink")
            .unwrap_or_else(|| look.color("terminal-foreground"));
        let st = if sixteen {
            Style::new()
                .bg(look.token("terminal"))
                .fg(look.token("terminal-foreground"))
        } else {
            legible(look, Some(chip_ground), ink)
        };
        let st = TextRole::Help.style(look).patch(st);
        let mut marks = String::new();
        if self.muted {
            marks += glyphs.microphone_off;
            marks += " ";
        }
        if self.hand_raised {
            marks += glyphs.hand;
            marks += " ";
        }
        let name_room = room.saturating_sub(2 + text::width(&marks) as u16) as usize;
        let name = text::truncate(&self.name, name_room, glyphs.ellipsis);
        let words = format!(" {marks}{name} ");
        let w = (text::width(&words) as u16).min(room);
        chat::put(buf, x, y, &words, w, st);
    }
}

impl Widget for &CallTile<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.draw(self.look, area, buf);
    }
}

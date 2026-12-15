//! ChapterBadge, from sokkel-design `parts/chapter-badge` (preview).
//!
//! Where a long video stands among its chapters, at the picture's upper end corner: the chapter's
//! number over how many there are (`3 / 10`), its title in capitals in the tone's ink, and under
//! them a segment per chapter, those played light, the one playing in the tone's mark and those to
//! come dim. In cells (proposal c112):
//! - The card stands on `chapter-badge.<tone>.rest.container`'s flat ground, a column of padding
//!   each side, its rows the count line and the segments' row with no row between (6 px). Its
//!   lengths are the player's, as the lower third's are ([`crate::LowerThird`]): px in columns over
//!   a video, the canvas's share on a slide.
//! - The count line: the number at the label role (600, bold in a cell) in
//!   `chapter-badge.base.rest.count`, then ` / 10` in `terminal-muted`, then the title a column on
//!   (8 px; 12 from `4xl`) at the eyebrow role in capitals in the tone's ink, cut with an
//!   ellipsis. On a player narrower than `lg` the title is left out, as on the web.
//! - The segments are eighth blocks: each chapter takes whole cells, as many as its segment and the
//!   gap after it come to (at least one), filled from the start in eighths of a cell
//!   (glyphs.json's `bar-levels`) for the segment's share, so the rest of its last cell is the gap.
//!   Played: `terminal-foreground`; playing: the tone's mark; to come:
//!   `chapter-badge.base.rest.segments`' flat ground (25% of the foreground, flattened). Too many
//!   for the room, they narrow together to a cell each, and those past the room are left out.
//!   Without color the one playing is a whole cell (`█`, `@` in ASCII) and those to come a light
//!   shade (`░`, `.`), so the state keeps a glyph.
//! - What a screen reader hears ([`ChapterBadge::reading`]) is the status line's to say where an
//!   app gives it one.

use crate::look::{Depth, Look};
use crate::lower_third::{OverlaySize, OverlayTone, Room, room};
use crate::slide::{self, SlideContent, SlideStep, paint};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// A chapter: its title and the second it starts at.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaChapter {
    pub title: String,
    pub start: f64,
}

impl MediaChapter {
    pub fn new(title: impl Into<String>, start: f64) -> MediaChapter {
        MediaChapter {
            title: title.into(),
            start,
        }
    }
}

/// The chapter playing at `position`: the last started by then, or `None` before the first.
pub fn chapter_index(starts: &[f64], position: f64) -> Option<usize> {
    let mut found = None;
    for (k, s) in starts.iter().enumerate() {
        if *s <= position {
            found = Some(k);
        } else {
            break;
        }
    }
    found
}

/// Where each segment stands against the chapter playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChapterSegment {
    Past,
    Current,
    Later,
}

/// The segments of `count` chapters with chapter `index` (from 0) playing.
pub fn chapter_segments(index: usize, count: usize) -> Vec<ChapterSegment> {
    (0..count)
        .map(|k| match k.cmp(&index) {
            std::cmp::Ordering::Less => ChapterSegment::Past,
            std::cmp::Ordering::Equal => ChapterSegment::Current,
            std::cmp::Ordering::Greater => ChapterSegment::Later,
        })
        .collect()
}

/// The words a chapter badge says, each with an English default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterBadgeWords {
    /// What a screen reader hears: `{number}`, `{count}` and, with a title, `{title}` are put in.
    pub chapter_of: String,
    pub chapter_of_titled: String,
}

impl Default for ChapterBadgeWords {
    fn default() -> ChapterBadgeWords {
        ChapterBadgeWords {
            chapter_of: "Chapter {number} of {count}".into(),
            chapter_of_titled: "Chapter {number} of {count}: {title}".into(),
        }
    }
}

impl ChapterBadgeWords {
    /// A word by its key in the spec (`chapterOf`, `chapterOfTitled`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "chapterBadge.chapterOf" | "chapterOf" => &self.chapter_of,
            "chapterBadge.chapterOfTitled" | "chapterOfTitled" => &self.chapter_of_titled,
            _ => return None,
        })
    }

    /// `Chapter 3 of 10`, or `Chapter 3 of 10: The harbor at dawn`.
    pub fn chapter_of(&self, number: usize, count: usize, title: Option<&str>) -> String {
        let words = if title.is_some() {
            &self.chapter_of_titled
        } else {
            &self.chapter_of
        };
        words
            .replace("{number}", &number.to_string())
            .replace("{count}", &count.to_string())
            .replace("{title}", title.unwrap_or(""))
    }
}

/// Where a video stands among its chapters. Build it each frame and draw it over the picture.
#[derive(Debug, Clone)]
pub struct ChapterBadge {
    look: Look,
    chapters: Vec<MediaChapter>,
    position: Option<f64>,
    index: Option<usize>,
    count: Option<usize>,
    title: Option<String>,
    tone: OverlayTone,
    size: OverlaySize,
    canvas: bool,
    words: ChapterBadgeWords,
}

impl ChapterBadge {
    /// A badge drawn in `look` in the dark scheme, as everything over a picture is.
    pub fn new(look: &Look) -> ChapterBadge {
        ChapterBadge {
            look: slide::stage_look(look),
            chapters: Vec::new(),
            position: None,
            index: None,
            count: None,
            title: None,
            tone: OverlayTone::Primary,
            size: OverlaySize::Md,
            canvas: false,
            words: ChapterBadgeWords::default(),
        }
    }

    /// The chapters, each its title and start (`chapters`).
    pub fn chapters(mut self, chapters: impl IntoIterator<Item = MediaChapter>) -> Self {
        self.chapters = chapters.into_iter().collect();
        self
    }

    /// Where it stands, in seconds, from the app's player or clock (`position`).
    pub fn position(mut self, seconds: f64) -> Self {
        self.position = Some(seconds);
        self
    }

    /// The chapter playing, from 0, in place of finding it from the chapters (`index`).
    pub fn index(mut self, index: usize) -> Self {
        self.index = Some(index);
        self
    }

    /// How many chapters there are (`count`): as many as the chapters by default.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// The title of the chapter playing (`title`): its title in the chapters by default.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn tone(mut self, tone: OverlayTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn size(mut self, size: OverlaySize) -> Self {
        self.size = size;
        self
    }

    /// Laid out on a slide's canvas: its lengths shares of the 1024 px canvas.
    pub fn on_canvas(mut self, on: bool) -> Self {
        self.canvas = on;
        self
    }

    pub fn words(mut self, words: ChapterBadgeWords) -> Self {
        self.words = words;
        self
    }

    /// The chapter playing and how many there are; `None` before the first starts, or with no
    /// chapter at the index given.
    pub fn playing(&self) -> Option<(usize, usize)> {
        let total = self.count.unwrap_or(self.chapters.len());
        let at = match self.index {
            Some(i) => Some(i),
            None => {
                let starts: Vec<f64> = self.chapters.iter().map(|c| c.start).collect();
                chapter_index(&starts, self.position.unwrap_or(0.0))
            }
        }?;
        (at < total).then_some((at, total))
    }

    fn name(&self, at: usize) -> Option<&str> {
        self.title
            .as_deref()
            .or_else(|| self.chapters.get(at).map(|c| c.title.as_str()))
            .filter(|t| !t.is_empty())
    }

    /// What a screen reader hears: `Chapter 3 of 10: The harbor at dawn`.
    pub fn reading(&self) -> Option<String> {
        let (at, total) = self.playing()?;
        Some(self.words.chapter_of(at + 1, total, self.name(at)))
    }

    /// The segment and the gap after it, in px, and the padding across and down, by size and the
    /// player's width.
    fn sizes(&self, room: &Room) -> (f64, f64, f64, f64) {
        let w = room.px();
        let gap = if w >= room::LG { 4.0 } else { 2.0 };
        let (segment, pad_x, pad_y) = match self.size {
            OverlaySize::Sm if w >= room::XL4 => (12.0, 10.0, 6.0),
            OverlaySize::Sm if w >= room::XL3 => (8.0, 10.0, 6.0),
            OverlaySize::Sm if w >= room::LG => (8.0, 8.0, 6.0),
            OverlaySize::Sm => (6.0, 8.0, 6.0),
            OverlaySize::Md if w >= room::XL4 => (24.0, 16.0, 12.0),
            OverlaySize::Md if w >= room::LG => (16.0, 12.0, 8.0),
            OverlaySize::Md => (8.0, 10.0, 6.0),
            OverlaySize::Lg if w >= room::XL4 => (32.0, 20.0, 16.0),
            OverlaySize::Lg if w >= room::LG => (24.0, 16.0, 12.0),
            OverlaySize::Lg => (12.0, 12.0, 8.0),
        };
        (segment, gap, pad_x, pad_y)
    }

    /// Where the card stands over a picture at `area`; `None` when nothing is drawn.
    pub fn card(&self, area: Rect) -> Option<Rect> {
        self.layout(area).map(|l| l.card)
    }

    fn layout(&self, area: Rect) -> Option<Layout> {
        let (at, total) = self.playing()?;
        if area.width < 6 || area.height < 2 {
            return None;
        }
        let room = Room::of(area, self.canvas);
        let inset = room.inset();
        let (inset_x, inset_y) = (room.across(inset), room.down(inset));
        let (segment, gap, pad_x, pad_y) = self.sizes(&room);
        let (pad_x, pad_y) = (room.across(pad_x), room.down(pad_y));
        let mut most = area.width.saturating_sub(2 * inset_x);
        if room.px() >= room::LG {
            most = most.min(area.width / 2);
        }
        let inner = most.saturating_sub(2 * pad_x).max(1);
        // Each chapter's cells: its segment and the gap after it, at least one, fewer as the room narrows.
        let per = match room {
            Room::Cells(_) => (segment + gap) / crate::cells::PX_PER_COL,
            Room::Canvas(c) => (segment + gap) * c.area.width as f64 / slide::CANVAS.0,
        };
        let mut cells = (per.round() as u16).max(1);
        while cells > 1 && cells as usize * total > inner as usize {
            cells -= 1;
        }
        let eighths = ((8.0 * cells as f64 * segment / (segment + gap)).round() as u16).clamp(1, 8 * cells - 1);
        let shown = total.min((inner / cells) as usize);
        let count = format!("{}", at + 1);
        let of = format!(" / {total}");
        let lead = text::width(&count) + text::width(&of);
        let title_gap = room.across(if room.px() >= room::XL4 { 12.0 } else { 8.0 });
        let title = (room.px() >= room::LG)
            .then(|| self.name(at))
            .flatten()
            .map(|t| t.to_uppercase());
        let line = lead + title.as_ref().map_or(0, |t| title_gap as usize + text::width(t));
        let words = (line as u16).max(shown as u16 * cells).min(inner);
        let w = words + 2 * pad_x;
        let h = (2 + 2 * pad_y).min(area.height.saturating_sub(inset_y));
        if h < 2 {
            return None;
        }
        let card = Rect::new(area.right().saturating_sub(inset_x + w), area.y + inset_y, w, h);
        Some(Layout {
            card,
            pad: (pad_x, pad_y),
            at,
            count,
            of,
            title,
            title_gap,
            cells,
            eighths,
            shown,
            total,
        })
    }
}

struct Layout {
    card: Rect,
    pad: (u16, u16),
    at: usize,
    count: String,
    of: String,
    title: Option<String>,
    title_gap: u16,
    cells: u16,
    eighths: u16,
    shown: usize,
    total: usize,
}

impl Widget for &ChapterBadge {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        let Some(l) = self.layout(area) else {
            return;
        };
        let look = &self.look;
        let tone = format!("chapter-badge.{}.rest.container", self.tone.key());
        let ground = paint(look, &tone, "ground");
        for y in l.card.top()..l.card.bottom() {
            for x in l.card.left()..l.card.right() {
                if let Some(c) = buf.cell_mut((x, y)) {
                    c.reset();
                }
                if let Some(c) = buf.cell_mut((x, y)) {
                    c.set_symbol(" ").set_bg(ground);
                }
            }
        }
        let inner = Rect::new(
            l.card.x + l.pad.0,
            l.card.y + l.pad.1,
            l.card.width.saturating_sub(2 * l.pad.0),
            1,
        );
        let room = inner.width as usize;
        let number = TextRole::Label
            .style(look)
            .fg(paint(look, "chapter-badge.base.rest.count", "ink"));
        let quiet = TextRole::Body.style(look).fg(look.token("terminal-muted"));
        let (x, _) = buf.set_stringn(inner.x, inner.y, &l.count, room, number);
        let (x, _) = buf.set_stringn(x, inner.y, &l.of, inner.right().saturating_sub(x) as usize, quiet);
        if let Some(title) = &l.title {
            let x = x + l.title_gap;
            let left = inner.right().saturating_sub(x) as usize;
            if left > 0 {
                let words = text::truncate(title, left, look.glyphs().ellipsis);
                let style = TextRole::Eyebrow.style(look).fg(paint(look, &tone, "ink"));
                buf.set_stringn(x, inner.y, words, left, style);
            }
        }
        // The segments, a row under the count line.
        let y = inner.y + 1;
        if y >= l.card.bottom() {
            return;
        }
        let g = look.glyphs();
        let plain = look.depth() == Depth::None;
        let ascii = !slide::unicode(look);
        for (k, seg) in chapter_segments(l.at, l.total).into_iter().take(l.shown).enumerate() {
            let x0 = inner.x + k as u16 * l.cells;
            let ink = match seg {
                ChapterSegment::Past => look.token("terminal-foreground"),
                ChapterSegment::Current => paint(look, &tone, "mark"),
                ChapterSegment::Later => paint(look, "chapter-badge.base.rest.segments", "ground"),
            };
            for c in 0..l.cells {
                let filled = (l.eighths as i32 - 8 * c as i32).clamp(0, 8) as usize;
                let glyph = match (seg, plain) {
                    (ChapterSegment::Current, true) if ascii => "@",
                    (ChapterSegment::Current, true) => g.bar_levels[7],
                    (ChapterSegment::Later, true) if filled > 0 => g.shades[0],
                    _ if filled == 0 => " ",
                    _ => g.bar_levels[filled - 1],
                };
                if let Some(c) = buf.cell_mut((x0 + c, y)) {
                    c.set_symbol(glyph).set_style(Style::new().fg(ink));
                }
            }
        }
    }
}

impl Widget for ChapterBadge {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

/// Drawn over a deck's slides (the deck's `overlay`): laid out on the stage's canvas.
impl SlideContent for ChapterBadge {
    fn draw(&self, area: Rect, buf: &mut Buffer, _step: SlideStep) {
        let mut on = self.clone();
        on.canvas = true;
        (&on).render(area, buf);
    }
}

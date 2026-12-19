//! Section, from sokkel-design `parts/section`.
//!
//! A titled part of a page. Boxed (the default) is a bordered surface whose head is a bar of its
//! own over a rule, its line and ground a framed table's and a card's. Flat is a heading over a
//! rule with the content on the page's own ground. Either takes a count or fact beside the title,
//! a description under it, and actions at the head's end. A tone draws the body as a graph's dot
//! grid or marks the section critical.
//!
//! In cells (the part's `cells` note) the boxed head is one row on the heads' ground (one more per
//! line of a description), its rule a row of tees joined to the box's sides. The head and body are
//! padded two columns at regular and one at compact; the body has a blank row inside the box at
//! the top and bottom at regular, none at compact. A flat head is its title row and a rule row,
//! then a blank row at regular. A critical box draws its top line heavy in `critical` (sokkel-tui's
//! reading of the web's 2 px rule) and a warning mark before the title. Draw the section, then the
//! body into [`Section::body`].
//!
//! The head wraps as the web's does. The actions stay at the end of the title's row while the title
//! and its meta keep 20 columns (10rem) or their own width, whichever is less; else they go under
//! the title (and the description), lined up at the head's end, onto more rows where they are wider
//! than the head. The meta stays beside the title while the title keeps 12 columns (6rem) or its
//! own width; else it drops to a row of its own under the title, cut with the ellipsis.

use crate::button::Button;
use crate::cells::by_density;
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Block, Borders, Widget};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectionVariant {
    #[default]
    Boxed,
    Flat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectionTone {
    #[default]
    Plain,
    Graph,
    Critical,
}

/// Where the head's pieces stand: whether the meta and the actions keep the title's row, the
/// actions' rows under it when they do not, and the rows it takes.
struct HeadLayout {
    /// Columns for the title and its meta on the title's row, after the mark.
    room: u16,
    meta_beside: bool,
    /// The actions' rows under the title, each its actions by place; empty while they keep the
    /// title's row.
    action_rows: Vec<Vec<usize>>,
    description: Vec<String>,
}

impl HeadLayout {
    fn rows(&self) -> u16 {
        1 + u16::from(!self.meta_beside) + self.description.len() as u16 + self.action_rows.len() as u16
    }
}

/// A titled part of a page.
#[derive(Debug, Clone)]
pub struct Section<'a> {
    look: &'a Look,
    title: String,
    meta: Option<String>,
    description: Option<String>,
    actions: Vec<Button<'a>>,
    variant: SectionVariant,
    tone: SectionTone,
    flush: bool,
    /// `fill`: the body's rows and the first one in view.
    fill: Option<(u16, u16)>,
}

impl<'a> Section<'a> {
    pub fn new(look: &'a Look, title: impl Into<String>) -> Section<'a> {
        Section {
            look,
            title: title.into(),
            meta: None,
            description: None,
            actions: Vec::new(),
            variant: SectionVariant::Boxed,
            tone: SectionTone::Plain,
            flush: false,
            fill: None,
        }
    }

    /// A count or short fact beside the title.
    pub fn meta(mut self, meta: impl Into<String>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// A sentence under the title, in the head.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Controls at the head's end.
    pub fn actions(mut self, actions: impl IntoIterator<Item = Button<'a>>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    pub fn variant(mut self, variant: SectionVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn tone(mut self, tone: SectionTone) -> Self {
        self.tone = tone;
        self
    }

    /// No padding round the body: a table or a list runs to the box's edge.
    pub fn flush(mut self, flush: bool) -> Self {
        self.flush = flush;
        self
    }

    fn boxed(&self) -> bool {
        self.variant == SectionVariant::Boxed
    }

    /// The side padding of the head and the body.
    fn pad_x(&self) -> u16 {
        by_density(self.look, 2, 1)
    }

    /// Body padding across and down.
    fn pad(&self) -> (u16, u16) {
        if self.flush || !self.boxed() {
            (0, 0)
        } else {
            (self.pad_x(), by_density(self.look, 1, 0))
        }
    }

    /// The head's own side padding: inside the box, none over a flat head.
    fn head_pad(&self) -> u16 {
        if self.boxed() { self.pad_x() } else { 0 }
    }

    /// The head's columns inside a section `width` wide.
    fn head_width(&self, width: u16) -> u16 {
        let side = 2 * u16::from(self.boxed());
        width.saturating_sub(side + 2 * self.head_pad())
    }

    fn mark_width(&self) -> u16 {
        if self.tone == SectionTone::Critical { 2 } else { 0 }
    }

    /// The head laid out in `hw` columns.
    fn head(&self, hw: u16) -> HeadLayout {
        let title_w = text::width(&self.title) as u16;
        let meta_w = self.meta.as_ref().map_or(0, |m| text::width(m) as u16);
        let meta_gap = u16::from(self.meta.is_some());
        let widths: Vec<u16> = self.actions.iter().map(Button::width).collect();
        let acts_w = widths.iter().sum::<u16>() + (widths.len() as u16).saturating_sub(1);
        let mark = self.mark_width();
        let group_min = (title_w + meta_gap + meta_w).min(crate::cells::cols(160.0));
        let beside = widths.is_empty() || mark + group_min + 1 + acts_w <= hw;
        let room = hw.saturating_sub(mark + if beside && !widths.is_empty() { acts_w + 1 } else { 0 });
        let meta_beside = self.meta.is_none() || title_w.min(crate::cells::cols(96.0)) + 1 + meta_w <= room;
        // The actions' rows under the title: as many to a row as fit, a column apart.
        let mut action_rows: Vec<Vec<usize>> = Vec::new();
        if !beside {
            let mut used = 0u16;
            for (k, &w) in widths.iter().enumerate() {
                match action_rows.last_mut() {
                    Some(row) if used + 1 + w <= hw => {
                        row.push(k);
                        used += 1 + w;
                    }
                    _ => {
                        action_rows.push(vec![k]);
                        used = w;
                    }
                }
            }
        }
        let description = self
            .description
            .as_ref()
            .map_or_else(Vec::new, |d| text::wrap(d, hw as usize));
        HeadLayout {
            room,
            meta_beside,
            action_rows,
            description,
        }
    }

    /// Rows above the body at `width` columns.
    fn top(&self, width: u16) -> u16 {
        let head = self.head(self.head_width(width)).rows();
        if self.boxed() {
            1 + head + 1
        } else {
            head + 1 + by_density(self.look, 1, 0)
        }
    }

    /// The rows it takes around a body of `body` rows.
    pub fn height(&self, width: u16, body: u16) -> u16 {
        let (_, py) = self.pad();
        self.top(width) + 2 * py + body + u16::from(self.boxed())
    }

    /// `fill`: the box takes the height it is given and its body of `rows` rows scrolls, `offset`
    /// the first in view. The body keeps a column at its end for the scroller, as `scrollbar-width`
    /// keeps its room; the app draws the rows from `offset` into [`Section::body`].
    pub fn fill(mut self, rows: u16, offset: u16) -> Self {
        self.fill = Some((rows, offset));
        self
    }

    /// The offset a filled body of `rows` rows in `area` turns to, moved `by` rows (the wheel, the
    /// arrows), kept in range.
    pub fn scrolled(&self, area: Rect, rows: u16, offset: u16, by: isize) -> u16 {
        let view = self.body(area).height;
        let end = rows.saturating_sub(view) as isize;
        (offset as isize + by).clamp(0, end.max(0)) as u16
    }

    /// Where the body goes in `area`.
    pub fn body(&self, area: Rect) -> Rect {
        let (px, py) = self.pad();
        let side = u16::from(self.boxed());
        let top = self.top(area.width);
        let scroller = u16::from(self.fill.is_some());
        Rect {
            x: area.x + side + px,
            y: area.y + top + py,
            width: area.width.saturating_sub(2 * (side + px) + scroller),
            height: area.height.saturating_sub(top + 2 * py + side),
        }
    }

    /// Where each action lands in `area`, a column apart at the head's end (on the title's row,
    /// or on rows of their own under the title where the head is narrow), for focus stops.
    pub fn action_areas(&self, area: Rect) -> Vec<Rect> {
        let side = u16::from(self.boxed());
        let hw = self.head_width(area.width);
        let head = self.head(hw);
        let end = area.right().saturating_sub(side + self.head_pad());
        let rows: Vec<(u16, Vec<usize>)> = if head.action_rows.is_empty() {
            vec![(area.y + side, (0..self.actions.len()).collect())]
        } else {
            let first = area.y + side + head.rows() - head.action_rows.len() as u16;
            head.action_rows
                .iter()
                .enumerate()
                .map(|(k, r)| (first + k as u16, r.clone()))
                .collect()
        };
        let mut out = vec![Rect::default(); self.actions.len()];
        for (y, row) in rows {
            let mut x = end;
            for &k in row.iter().rev() {
                let w = self.actions[k].width();
                x = x.saturating_sub(w);
                out[k] = Rect::new(x, y, w, 1);
                x = x.saturating_sub(1);
            }
        }
        out
    }
}

impl Widget for Section<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &Section<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 6 || area.height < 2 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let page = look.color("background");
        let critical = self.tone == SectionTone::Critical;
        let paint = |key: &str, field: &str| look.paint(&format!("section.base.{key}"), field);
        let box_ground = paint("rest.box", "ground").unwrap_or(page);
        let head_ground = if self.boxed() {
            paint("rest.head", "ground").unwrap_or(box_ground)
        } else {
            page
        };
        let side = u16::from(self.boxed());
        let layout = self.head(self.head_width(area.width));
        let head_rows = layout.rows();
        let rule_y;
        let bx = look.box_glyphs("radius-surface");

        if self.boxed() {
            // The box: its border on the page, its inside the card, the head's ground over the rule.
            let edge = paint("rest.box", "edge").unwrap_or(box_ground);
            let block = Block::new()
                .borders(Borders::ALL)
                .border_set(look.border_set("radius-surface"))
                .border_style(Style::new().fg(t(edge)).bg(t(page)));
            let inner = block.inner(area);
            block.render(area, buf);
            buf.set_style(inner, Style::new().bg(t(box_ground)));
            if critical {
                let rule = paint("toneCritical.box", "rule").unwrap_or(edge);
                for x in area.x + 1..area.right() - 1 {
                    buf[(x, area.y)]
                        .set_symbol(glyphs.heavy_rule)
                        .set_style(Style::new().fg(t(rule)).bg(t(page)));
                }
            }
            let head = Rect::new(inner.x, inner.y, inner.width, head_rows.min(inner.height));
            buf.set_style(head, Style::new().bg(t(head_ground)));
            rule_y = area.y + 1 + head_rows;
            if rule_y < area.bottom() - 1 {
                let rule = paint("rest.head", "rule").unwrap_or(edge);
                let st = Style::new().fg(t(rule)).bg(t(box_ground));
                buf[(area.x, rule_y)].set_symbol(bx.tee_start).set_style(st.bg(t(page)));
                for x in area.x + 1..area.right() - 1 {
                    buf[(x, rule_y)].set_symbol(bx.across).set_style(st);
                }
                buf[(area.right() - 1, rule_y)]
                    .set_symbol(bx.tee_end)
                    .set_style(st.bg(t(page)));
            }
        } else {
            rule_y = area.y + head_rows;
            if rule_y < area.bottom() {
                let key = if critical {
                    "toneCritical.flatHead"
                } else {
                    "rest.flatHead"
                };
                let rule = paint(key, "rule").unwrap_or(page);
                let line = if critical { glyphs.heavy_rule } else { glyphs.rule };
                for x in area.x..area.right() {
                    buf[(x, rule_y)].set_symbol(line).set_style(Style::new().fg(t(rule)));
                }
            }
        }

        // The head: mark, title, meta, actions at its end, the description under them.
        let hx = area.x + side + self.head_pad();
        let hy = area.y + side;
        let mut x = hx;
        if critical {
            let ink = paint("toneCritical.mark", "ink").unwrap_or_else(|| look.color("critical"));
            buf.set_string(x, hy, glyphs.issue_warning, Style::new().fg(t(ink)));
            x += 2;
        }
        let (role, title_key) = if self.boxed() {
            (TextRole::Head, "rest.title")
        } else {
            (TextRole::SectionTitle, "rest.flatTitle")
        };
        let title_ink = paint(title_key, "ink").unwrap_or_else(|| look.color("foreground"));
        let meta_w = self.meta.as_ref().map_or(0, |m| text::width(m) as u16 + 1);
        let room = if layout.meta_beside {
            layout.room.saturating_sub(meta_w)
        } else {
            layout.room
        };
        let title = text::truncate(&self.title, room as usize, glyphs.ellipsis);
        let group = x;
        buf.set_string(x, hy, &title, role.style(look).fg(t(title_ink)));
        x += text::width(&title) as u16;
        let quiet = TextRole::Help.style(look);
        let mut y = hy + 1;
        if let Some(m) = &self.meta {
            let ink = paint("rest.meta", "ink").unwrap_or_else(|| look.color("muted-foreground"));
            if layout.meta_beside {
                buf.set_string(x + 1, hy, m, quiet.fg(t(ink)));
            } else {
                // Dropped under the title, cut where it is wider still.
                let m = text::truncate(m, layout.room as usize, glyphs.ellipsis);
                if y < rule_y {
                    buf.set_string(group, y, m, quiet.fg(t(ink)));
                }
                y += 1;
            }
        }
        let ink = paint("rest.description", "ink").unwrap_or_else(|| look.color("muted-foreground"));
        for l in &layout.description {
            if y < rule_y {
                buf.set_string(hx, y, l, quiet.fg(t(ink)));
            }
            y += 1;
        }
        for (b, r) in self.actions.iter().zip(self.action_areas(area)) {
            if r.y < rule_y {
                b.render(r, buf);
            }
        }

        // A graph's body: the canvas with a dot every two columns, every row, centered.
        if self.tone == SectionTone::Graph {
            let body = self.body(area);
            let ground = paint("toneGraph.body", "ground").unwrap_or(box_ground);
            let dot = paint("toneGraph.body", "mark").unwrap_or(ground);
            let (px, py) = self.pad();
            let full = Rect {
                x: body.x - px,
                y: body.y - py,
                width: body.width + 2 * px,
                height: body.height + 2 * py,
            };
            buf.set_style(full, Style::new().bg(t(ground)));
            let first = full.x + 1 + (full.width.saturating_sub(1) % 2) / 2;
            for y in full.y..full.bottom() {
                for x in (first..full.right().saturating_sub(1)).step_by(2) {
                    buf[(x, y)]
                        .set_symbol(glyphs.dot)
                        .set_style(Style::new().fg(t(dot)).bg(t(ground)));
                }
            }
        }
        // The scroller of a filled body, in its own column: the track, the thumb where the view is.
        if let Some((rows, offset)) = self.fill {
            let body = self.body(area);
            let view = body.height;
            if rows > view && view > 0 && body.right() < area.right() {
                let x = body.right();
                let ink = t(look.color("border"));
                let thumb_ink = t(look.color("muted-foreground"));
                let len = ((view as u32 * view as u32) / rows as u32).max(1) as u16;
                let end = rows - view;
                let at = ((offset.min(end) as u32 * (view - len) as u32) / end.max(1) as u32) as u16;
                for k in 0..view {
                    let (g, ink) = if (at..at + len).contains(&k) {
                        (glyphs.scroll_thumb, thumb_ink)
                    } else {
                        (glyphs.scroll_track, ink)
                    };
                    buf[(x, body.y + k)].set_symbol(g).set_fg(ink);
                }
            }
        }
    }
}

//! DepartureBoard, from sokkel-design `parts/departure-board` (preview).
//!
//! A station's departures as its board shows them: a head with the title and the clock, then one
//! row a departure with its time, line, destination, status, track and the stops it calls at. A
//! status that changes the journey is said in `warning-ink` with its mark, and a troubled
//! departure's note takes the stops' place.
//!
//! In cells (its `cells` note, contract 0.38.5) the board is a box in `radius-surface`'s corners,
//! its edge `border` so the board shows without color, on the container's `card` ground. Inside it
//! the head is one row on `primary`: the title in the section-title role, the subtitle a column
//! after it in the body role, the track column's head centered over the track column in the help
//! role, and the clock at the end. Each departure is a row, padded a column across, its columns a
//! column apart and lined up down the board: the time, the line's badge ([`crate::LineBadge`],
//! every badge as wide as the widest), the destination, the status word and its mark, the track
//! (bold) centered under its head, the stops or the note, and the operator. The destination and the
//! stops share what is left, one to 1.2, or the destination takes it all when no row has stops or a
//! note. Departures are a rule apart: a row of the box's tees and `rule` in the row's rule color,
//! kept on a short screen. A late departure takes a second row: its planned time struck through in
//! `muted-foreground` over its new time in `warning-ink`. The mark is one cell on `warning` in the
//! `background` ink: `triangle-alert` cancelled, `info` a changed track, `replacement-bus` a
//! replacement bus. Under 80 columns of the board's own width each departure's stops or note go on
//! a second row under its destination, the mark and the track stand at its end, and the status word
//! is left out, the mark, the strike and the note carrying it. Nothing to leave: the empty words
//! centered between two blank rows. Stops are joined by `middle-dot`. `lg` sets the time,
//! destination and head in the page-title role and the badges at `lg`; a cell has one row height,
//! so it is otherwise `md`.
//!
//! A departure given a tone ([`DepartureTone`], contract 0.41.5) draws its time, its mark, its word
//! and its note in that tone's ink, `warning-ink` or `critical-ink`, its mark on that ink: `info` for
//! warning, `triangle-alert` for critical (a replacement bus keeps the bus), and an on-time
//! departure given a tone has the mark and its note too. The critical mark pulses on the web; a
//! cell's ink is held still (principle 21), so it is drawn at rest. A departure's `statusWord`
//! takes the board's word's place. With `fit` the board fills the height it is given and draws
//! only the departures that fit it, then, under a rule, a last row saying how many more in
//! `muted-foreground` (`departureBoard.more`): those that did not fit and the app's `more`, the
//! rows it did not send. A `more` above 0 says the row without `fit` too, as sokkel-ui's does.

use crate::chip::put;
use crate::line_badge::{LineSize, TransitLine};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Borders, Widget};

/// Under this many columns of its own width the board is drawn narrow: 42rem, 672 px.
pub const NARROW_COLS: u16 = 80;

/// How a departure runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DepartureStatus {
    #[default]
    OnTime,
    /// Late, with a new time.
    Delayed,
    Cancelled,
    /// Replaced, such as by a bus.
    Replaced,
    /// Leaving from another track than planned.
    Changed,
}

/// A departure's own ink in place of the status's warning (`tone`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepartureTone {
    /// One to watch: its time, mark, word and note in `warning-ink`.
    Warning,
    /// One about to be lost: in `critical-ink`, its mark a triangle.
    Critical,
}

/// One departure on the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departure {
    pub time: String,
    pub expected: Option<String>,
    pub line: Option<TransitLine>,
    pub destination: String,
    pub via: Vec<String>,
    pub track: Option<String>,
    pub status: DepartureStatus,
    pub note: Option<String>,
    pub operator: Option<String>,
    pub tone: Option<DepartureTone>,
    pub status_word: Option<String>,
}

impl Departure {
    /// A departure at `time` (as the app writes it) to `destination`, on time.
    pub fn new(time: impl Into<String>, destination: impl Into<String>) -> Departure {
        Departure {
            time: time.into(),
            expected: None,
            line: None,
            destination: destination.into(),
            via: Vec::new(),
            track: None,
            status: DepartureStatus::OnTime,
            note: None,
            operator: None,
            tone: None,
            status_word: None,
        }
    }

    /// Its own ink in place of the status's warning: its time, mark, word and note in it. Given to
    /// an on-time departure, it draws the mark and the note too.
    pub fn tone(mut self, tone: DepartureTone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Its own word for the status column, in place of the board's (`statusWord`).
    pub fn status_word(mut self, word: impl Into<String>) -> Self {
        self.status_word = Some(word.into());
        self
    }

    /// Late: the new time, and the status delayed.
    pub fn expected(mut self, time: impl Into<String>) -> Self {
        self.expected = Some(time.into());
        self.status = DepartureStatus::Delayed;
        self
    }

    pub fn line(mut self, line: TransitLine) -> Self {
        self.line = Some(line);
        self
    }

    /// The stops it calls at, in order.
    pub fn via<S: Into<String>>(mut self, stops: impl IntoIterator<Item = S>) -> Self {
        self.via = stops.into_iter().map(Into::into).collect();
        self
    }

    pub fn track(mut self, track: impl Into<String>) -> Self {
        self.track = Some(track.into());
        self
    }

    pub fn status(mut self, status: DepartureStatus) -> Self {
        self.status = status;
        self
    }

    /// What the status means, in the app's words: in place of the stops while it is not on time.
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Who runs it: a short mark at the row's end.
    pub fn operator(mut self, operator: impl Into<String>) -> Self {
        self.operator = Some(operator.into());
        self
    }

    fn late(&self) -> bool {
        self.status == DepartureStatus::Delayed && self.expected.is_some()
    }
}

/// The board's words, with the spec's English defaults (`departureBoard.*`); `{time}` written in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepartureBoardWords {
    pub title: String,
    pub track: String,
    pub cancelled: String,
    pub replaced: String,
    pub changed: String,
    pub delayed: String,
    pub via: String,
    pub empty: String,
    /// The last row's words where rows are left out; `{count}` written in.
    pub more: String,
}

impl Default for DepartureBoardWords {
    fn default() -> DepartureBoardWords {
        DepartureBoardWords {
            title: "Departures".into(),
            track: "Track".into(),
            cancelled: "Cancelled".into(),
            replaced: "Replacement bus".into(),
            changed: "New track".into(),
            delayed: "New time {time}".into(),
            via: "via".into(),
            empty: "No departures".into(),
            more: "and {count} more".into(),
        }
    }
}

/// `Md` for a board in a page, `Lg` for a screen on a wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoardSize {
    #[default]
    Md,
    Lg,
}

/// A departure board. Build it each frame and draw it; it takes no focus.
#[derive(Debug, Clone)]
pub struct DepartureBoard<'a> {
    look: &'a Look,
    departures: Vec<Departure>,
    subtitle: Option<String>,
    clock: Option<String>,
    show_via: bool,
    size: BoardSize,
    fit: bool,
    more: usize,
    words: DepartureBoardWords,
}

/// Where each column stands in a row, from the board's inside.
struct Columns {
    narrow: bool,
    time: (u16, u16),
    badge: (u16, u16),
    destination: (u16, u16),
    status: (u16, u16),
    track: (u16, u16),
    aside: (u16, u16),
    operator: (u16, u16),
}

impl<'a> DepartureBoard<'a> {
    pub fn new(look: &'a Look, departures: impl IntoIterator<Item = Departure>) -> DepartureBoard<'a> {
        DepartureBoard {
            look,
            departures: departures.into_iter().collect(),
            subtitle: None,
            clock: None,
            show_via: true,
            size: BoardSize::Md,
            fit: false,
            more: 0,
            words: DepartureBoardWords::default(),
        }
    }

    /// A second title beside the first, lighter.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// The time at the head's end, as the app writes it.
    pub fn clock(mut self, clock: impl Into<String>) -> Self {
        self.clock = Some(clock.into());
        self
    }

    /// Whether the stops are shown; a troubled departure's note takes their place either way.
    pub fn show_via(mut self, on: bool) -> Self {
        self.show_via = on;
        self
    }

    pub fn size(mut self, size: BoardSize) -> Self {
        self.size = size;
        self
    }

    /// Fills the height it is given and draws only the departures that fit it, then the row
    /// saying how many more, as a board on a wall that never scrolls.
    pub fn fit(mut self, on: bool) -> Self {
        self.fit = on;
        self
    }

    /// Departures the app leaves out beyond those given, counted in the last row.
    pub fn more(mut self, count: usize) -> Self {
        self.more = count;
        self
    }

    /// The last row's words: `and 4 more`.
    pub fn more_text(&self, count: usize) -> String {
        self.words
            .more
            .replace("{count}", &crate::chat::thousands(count as u64))
    }

    /// How many departures it draws, from the first, in `rows` rows of the board's own height
    /// (its edge included) at `width`: every one without `fit` or where all fit and the app left
    /// none out; else as many as fit above the rule and the row saying how many more.
    pub fn shown(&self, width: u16, rows: u16) -> usize {
        let all = self.departures.len();
        if !self.fit {
            return all;
        }
        let narrow = Self::narrow(width);
        // Inside the edge, less the head.
        let room = rows.saturating_sub(3);
        let bottoms: Vec<u16> = self
            .departures
            .iter()
            .scan(0u16, |used, d| {
                *used += u16::from(*used > 0) + self.rows_of(d, narrow);
                Some(*used)
            })
            .collect();
        if self.more == 0 && bottoms.last().is_none_or(|&b| b <= room) {
            return all;
        }
        bottoms.iter().take_while(|&&b| b + 2 <= room).count()
    }

    /// How many the last row counts at `width` in `rows` rows: those not drawn and the app's.
    pub fn hidden(&self, width: u16, rows: u16) -> usize {
        self.departures.len() - self.shown(width, rows) + self.more
    }

    pub fn words(mut self, words: DepartureBoardWords) -> Self {
        self.words = words;
        self
    }

    /// Whether it is drawn narrow at `width`.
    pub fn narrow(width: u16) -> bool {
        width < NARROW_COLS
    }

    /// The status said in its column: its own word, else none while on time, or late with no
    /// new time.
    pub fn status_text(&self, d: &Departure) -> Option<String> {
        if let Some(word) = &d.status_word {
            return Some(word.clone());
        }
        let w = &self.words;
        match d.status {
            DepartureStatus::OnTime => None,
            DepartureStatus::Delayed => d.expected.as_ref().map(|t| w.delayed.replace("{time}", t)),
            DepartureStatus::Cancelled => Some(w.cancelled.clone()),
            DepartureStatus::Replaced => Some(w.replaced.clone()),
            DepartureStatus::Changed => Some(w.changed.clone()),
        }
    }

    /// The stops or the note it shows, and whether it is the note.
    pub fn aside_text(&self, d: &Departure) -> Option<(String, bool)> {
        if let Some(n) = d
            .note
            .as_ref()
            .filter(|_| d.status != DepartureStatus::OnTime || d.tone.is_some())
        {
            return Some((n.clone(), true));
        }
        if self.show_via && !d.via.is_empty() {
            let sep = format!(" {} ", self.look.glyphs().separator);
            return Some((format!("{} {}", self.words.via, d.via.join(&sep)), false));
        }
        None
    }

    /// The mark beside a status that changes the journey, or beside any departure given a tone:
    /// the bus when replaced, the triangle when cancelled or critical, else `info`.
    fn mark(&self, d: &Departure) -> Option<&'static str> {
        let g = self.look.glyphs();
        match (d.status, d.tone) {
            (DepartureStatus::OnTime | DepartureStatus::Delayed, None) => None,
            (DepartureStatus::Replaced, _) => Some(g.bus),
            (DepartureStatus::Cancelled, _) | (_, Some(DepartureTone::Critical)) => Some(g.issue_warning),
            _ => Some(g.info),
        }
    }

    fn badge_size(&self) -> LineSize {
        match self.size {
            BoardSize::Md => LineSize::Md,
            BoardSize::Lg => LineSize::Lg,
        }
    }

    fn badge_width(&self) -> u16 {
        let size = self.badge_size();
        self.departures
            .iter()
            .filter_map(|d| d.line.as_ref())
            .map(|l| l.badge(self.look, size).width())
            .max()
            .unwrap_or(0)
    }

    fn rows_of(&self, d: &Departure, narrow: bool) -> u16 {
        let second = d.late() || (narrow && self.aside_text(d).is_some());
        1 + u16::from(second)
    }

    /// The rows it takes at `width` with every departure drawn: the box, the head, each departure
    /// and the rules between, and the rule and the row saying how many more when the app left
    /// some out. With `fit` it fills the height it is given instead.
    pub fn height(&self, width: u16) -> u16 {
        if self.departures.is_empty() {
            return 2 + 1 + 3;
        }
        let narrow = Self::narrow(width);
        let rows: u16 = self.departures.iter().map(|d| self.rows_of(d, narrow)).sum();
        let more = if self.more > 0 { 2 } else { 0 };
        2 + 1 + rows + self.departures.len() as u16 - 1 + more
    }

    fn columns(&self, inner: Rect) -> Columns {
        let narrow = Self::narrow(inner.width + 2);
        let pad = 1u16;
        let gap = 1u16;
        let w = |s: &str| text::width(s) as u16;
        let ds = &self.departures;
        let time_w = ds
            .iter()
            .map(|d| w(&d.time).max(d.expected.as_deref().map_or(0, w)))
            .max()
            .unwrap_or(0);
        let badge_w = self.badge_width();
        let mark_w = |d: &Departure| self.mark(d).map_or(0, &w);
        let track_w = ds.iter().map(|d| d.track.as_deref().map_or(0, w)).max().unwrap_or(0);
        let any_aside = ds.iter().any(|d| self.aside_text(d).is_some());
        let mut x = inner.x + pad;
        let right = inner.right().saturating_sub(pad);
        let mut take = |width: u16| {
            let at = x;
            if width > 0 {
                x = x.saturating_add(width + gap);
            }
            (at, width)
        };
        let time = take(time_w);
        let badge = take(badge_w);
        if narrow {
            // The mark and the track at the end, a column apart; the destination the rest.
            let end_w = ds
                .iter()
                .map(|d| {
                    let m = mark_w(d);
                    let t = d.track.as_deref().map_or(0, w);
                    m + t + u16::from(m > 0 && t > 0)
                })
                .max()
                .unwrap_or(0);
            let end_x = right.saturating_sub(end_w);
            let dest_w = end_x.saturating_sub(x + if end_w > 0 { gap } else { 0 });
            return Columns {
                narrow,
                time,
                badge,
                destination: (x, dest_w),
                status: (end_x, end_w),
                track: (end_x, end_w),
                aside: (x, dest_w),
                operator: (right, 0),
            };
        }
        let status_w = ds
            .iter()
            .map(|d| {
                let s = self.status_text(d).as_deref().map_or(0, w);
                let m = mark_w(d);
                s + m + u16::from(s > 0 && m > 0)
            })
            .max()
            .unwrap_or(0);
        let track_w = track_w.max(w(&self.words.track));
        let op_w = ds.iter().map(|d| d.operator.as_deref().map_or(0, w)).max().unwrap_or(0);
        let fixed: u16 = [status_w, track_w, op_w]
            .iter()
            .map(|&c| if c > 0 { c + gap } else { 0 })
            .sum();
        let rest = right.saturating_sub(x).saturating_sub(fixed);
        let (dest_w, aside_w) = if any_aside {
            let d = (rest.saturating_sub(gap) as u32 * 10 / 22) as u16;
            (d, rest.saturating_sub(gap).saturating_sub(d))
        } else {
            (rest, 0)
        };
        let destination = (x, dest_w);
        x = x.saturating_add(dest_w + gap);
        let status = (x, status_w);
        if status_w > 0 {
            x = x.saturating_add(status_w + gap);
        }
        let track = (x, track_w);
        x = x.saturating_add(track_w + gap);
        let aside = (x, aside_w);
        if aside_w > 0 {
            x = x.saturating_add(aside_w + gap);
        }
        Columns {
            narrow,
            time,
            badge,
            destination,
            status,
            track,
            aside,
            operator: (x.min(right), op_w),
        }
    }

    fn roles(&self) -> (TextRole, TextRole, TextRole) {
        // The time and destination, the head, the stops and note.
        match self.size {
            BoardSize::Md => (TextRole::Body, TextRole::SectionTitle, TextRole::Help),
            BoardSize::Lg => (TextRole::PageTitle, TextRole::PageTitle, TextRole::Body),
        }
    }
}

impl Widget for DepartureBoard<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &DepartureBoard<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 12 || area.height < 3 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let paint = |key: &str, field: &str, or: &str| look.paint(key, field).unwrap_or_else(|| look.color(or));
        let ground = paint("departure-board.base.rest.container", "ground", "card");
        let ink = paint("departure-board.base.rest.container", "ink", "card-foreground");
        let edge = look.color("border");
        let page = look.color("background");
        let height = if self.fit && !self.departures.is_empty() {
            area.height
        } else {
            self.height(area.width).min(area.height)
        };
        let area = Rect::new(area.x, area.y, area.width, height);
        let block = Block::new()
            .borders(Borders::ALL)
            .border_set(look.border_set("radius-surface"))
            .border_style(Style::new().fg(t(edge)).bg(t(page)));
        let inner = block.inner(area);
        block.render(area, buf);
        let base = Style::new().bg(t(ground)).fg(t(ink));
        buf.set_style(inner, base);
        if inner.height == 0 || inner.width < 4 {
            return;
        }
        let (main_role, head_role, aside_role) = self.roles();
        let cols = self.columns(inner);

        // The head: a band in primary.
        let head_g = paint("departure-board.base.rest.head", "ground", "primary");
        let head_i = paint("departure-board.base.rest.head", "ink", "primary-foreground");
        let hrow = Rect::new(inner.x, inner.y, inner.width, 1);
        let hs = Style::new().bg(t(head_g)).fg(t(head_i));
        buf.set_style(hrow, hs);
        for x in hrow.x..hrow.right() {
            buf[(x, hrow.y)].set_symbol(" ");
        }
        let hend = hrow.right() - 1;
        let mut clock_x = hend;
        if let Some(c) = &self.clock {
            let cw = text::width(c) as u16;
            if hrow.x + 1 + cw < hend {
                clock_x = hend - cw;
                put(buf, clock_x, hrow.y, hend, c, head_role.style(look).patch(hs));
            }
        }
        let mut title_end = clock_x.saturating_sub(1);
        if !cols.narrow && cols.track.1 > 0 {
            let tw = text::width(&self.words.track) as u16;
            let tx = cols.track.0 + (cols.track.1.saturating_sub(tw)) / 2;
            if tx + tw < clock_x {
                put(
                    buf,
                    tx,
                    hrow.y,
                    clock_x,
                    &self.words.track,
                    TextRole::Help.style(look).patch(hs),
                );
                title_end = title_end.min(tx.saturating_sub(1));
            }
        }
        let tx = hrow.x + 1;
        let room = title_end.saturating_sub(tx) as usize;
        let title = text::truncate(&self.words.title, room, glyphs.ellipsis);
        let mut x = put(buf, tx, hrow.y, title_end, &title, head_role.style(look).patch(hs));
        if let Some(sub) = &self.subtitle
            && x + 2 < title_end
        {
            x += 1;
            let room = title_end.saturating_sub(x) as usize;
            let sub = text::truncate(sub, room, glyphs.ellipsis);
            put(buf, x, hrow.y, title_end, &sub, TextRole::Body.style(look).patch(hs));
        }

        let quiet = paint("departure-board.base.rest.via", "ink", "muted-foreground");
        if self.departures.is_empty() {
            let empty = paint("departure-board.base.rest.empty", "ink", "muted-foreground");
            let y = inner.y + 2;
            if y < inner.bottom() {
                let words = text::truncate(&self.words.empty, inner.width as usize - 2, glyphs.ellipsis);
                let ex = inner.x + (inner.width.saturating_sub(text::width(&words) as u16)) / 2;
                put(
                    buf,
                    ex,
                    y,
                    inner.right(),
                    &words,
                    TextRole::Body.style(look).patch(base).fg(t(empty)),
                );
            }
            return;
        }

        // A tone's ink for its words and its mark's ground: warning is the status's own.
        let tone_ink = |tone: Option<DepartureTone>| match tone {
            Some(DepartureTone::Critical) => paint("departure-board.base.critical.status", "ink", "critical-ink"),
            _ => paint("departure-board.base.rest.status", "ink", "warning-ink"),
        };
        let mark_style = |tone: Option<DepartureTone>| {
            let state = if tone == Some(DepartureTone::Critical) {
                "critical"
            } else {
                "rest"
            };
            let key = format!("departure-board.base.{state}.mark");
            let or = if state == "critical" {
                "critical-ink"
            } else {
                "warning-ink"
            };
            Style::new()
                .bg(t(paint(&key, "ground", or)))
                .fg(t(paint(&key, "ink", "background")))
        };
        let rule = paint("departure-board.base.rest.row", "rule", "border");
        let bx = look.box_glyphs("radius-surface");
        let rule_row = |buf: &mut Buffer, y: u16| {
            let rs = Style::new().bg(t(page)).fg(t(edge));
            buf[(area.x, y)].set_symbol(bx.tee_start).set_style(rs);
            buf[(area.right() - 1, y)].set_symbol(bx.tee_end).set_style(rs);
            for x in inner.x..inner.right() {
                buf[(x, y)].set_symbol(bx.across).set_style(base.fg(t(rule)));
            }
        };
        let badge_w = self.badge_width();
        let shown = self.shown(area.width, area.height);
        let mut y = inner.y + 1;
        for (k, d) in self.departures.iter().take(shown).enumerate() {
            if k > 0 {
                if y >= inner.bottom() {
                    break;
                }
                rule_row(buf, y);
                y += 1;
            }
            if y >= inner.bottom() {
                break;
            }
            let rows = self.rows_of(d, cols.narrow);
            let second = y + 1;
            let has_second = rows > 1 && second < inner.bottom();
            let main = main_role.style(look).patch(base);
            let cut = |s: &str, w: u16| text::truncate(s, w as usize, glyphs.ellipsis);
            let warn = tone_ink(d.tone);
            let mark_st = mark_style(d.tone);

            // The time, in its tone's ink when it has one; a late one struck through over its new
            // time.
            let (tx, tw) = cols.time;
            if d.late() {
                let st = main.fg(t(quiet)).add_modifier(Modifier::CROSSED_OUT);
                put(buf, tx, y, tx + tw, &d.time, st);
                if has_second && let Some(e) = &d.expected {
                    put(buf, tx, second, tx + tw, e, main.fg(t(warn)));
                }
            } else if d.tone.is_some() {
                put(buf, tx, y, tx + tw, &d.time, main.fg(t(warn)));
            } else {
                put(buf, tx, y, tx + tw, &d.time, main);
            }

            // The line's badge, every one as wide as the widest.
            if let Some(line) = &d.line {
                let b = line.badge(look, self.badge_size()).min_width(badge_w);
                (&b).render(Rect::new(cols.badge.0, y, cols.badge.1, 1), buf);
            }

            // The destination, struck through when cancelled.
            let (dx, dw) = cols.destination;
            let mut ds = main;
            if d.status == DepartureStatus::Cancelled {
                ds = ds.fg(t(quiet)).add_modifier(Modifier::CROSSED_OUT);
            }
            put(buf, dx, y, dx + dw, &cut(&d.destination, dw), ds);

            // The stops or the note: their own column, or under the destination when narrow.
            if let Some((words, is_note)) = self.aside_text(d) {
                let st = aside_role
                    .style(look)
                    .patch(base)
                    .fg(t(if is_note { warn } else { quiet }));
                let (ax, aw, ay) = if cols.narrow {
                    (cols.aside.0, cols.aside.1, has_second.then_some(second))
                } else {
                    (cols.aside.0, cols.aside.1, Some(y))
                };
                if let Some(ay) = ay
                    && aw > 0
                {
                    put(buf, ax, ay, ax + aw, &cut(&words, aw), st);
                }
            }

            // The status word and its mark, then the track.
            let mark = self.mark(d);
            let track_st = TextRole::Head
                .style(look)
                .patch(base)
                .fg(t(if d.status == DepartureStatus::Changed {
                    warn
                } else {
                    ink
                }));
            if cols.narrow {
                let (ex, ew) = cols.track;
                let end = ex + ew;
                let track = d.track.as_deref().unwrap_or("");
                let tw = text::width(track) as u16;
                let tx = end.saturating_sub(tw);
                put(buf, tx, y, end, track, track_st);
                if let Some(m) = mark {
                    let mx = tx.saturating_sub(if tw > 0 { 2 } else { 1 });
                    put(buf, mx, y, mx + 1, m, mark_st);
                }
            } else {
                let (sx, sw) = cols.status;
                let end = sx + sw;
                let mut right = end;
                if let Some(m) = mark {
                    right = end - 1;
                    put(buf, right, y, end, m, mark_st);
                    right = right.saturating_sub(1);
                }
                if let Some(word) = self.status_text(d) {
                    let ww = text::width(&word) as u16;
                    let wx = right.saturating_sub(ww).max(sx);
                    let st = TextRole::Head.style(look).patch(base).fg(t(warn));
                    put(buf, wx, y, right, &word, st);
                }
                if let Some(track) = &d.track {
                    let (kx, kw) = cols.track;
                    let tw = text::width(track) as u16;
                    let tx = kx + kw.saturating_sub(tw) / 2;
                    put(buf, tx, y, kx + kw, track, track_st);
                }
                if let Some(op) = &d.operator {
                    let (ox, ow) = cols.operator;
                    let st = TextRole::Help.style(look).patch(base).fg(t(quiet));
                    put(buf, ox, y, ox + ow, op, st);
                }
            }
            y += rows;
        }

        // Where rows are left out, a rule and the row saying how many more.
        let hidden = self.hidden(area.width, area.height);
        if hidden > 0 && y + 1 < inner.bottom() {
            rule_row(buf, y);
            let ink = paint("departure-board.base.rest.more", "ink", "muted-foreground");
            let room = inner.width.saturating_sub(2) as usize;
            let words = text::truncate(&self.more_text(hidden), room, glyphs.ellipsis);
            put(
                buf,
                inner.x + 1,
                y + 1,
                inner.right().saturating_sub(1),
                &words,
                aside_role.style(look).patch(base).fg(t(ink)),
            );
        }
    }
}

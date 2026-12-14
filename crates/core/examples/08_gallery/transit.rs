//! The transit sheet, in preview: the line badge in every hue and size, the departure board wide,
//! narrow, at `lg` and empty, departures given a tone and their own word, a board fitted to its
//! height with the row saying how many more, and service notices folded, unfolded, with focus and
//! hovered.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    BoardSize, ChipHue, Departure, DepartureBoard, DepartureStatus, DepartureTone, Kind, LineBadge, LineSize, Look,
    NoticeKind, NoticeLink, NoticePart, Rgba, ServiceNotice, TextRole, TransitLine, text,
};

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        let room = f.area().right().saturating_sub(x) as usize;
        f.buffer_mut()
            .set_string(x, y, text::truncate(words, room, look.glyphs().ellipsis), style);
    }
}

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

/// The line badges: each hue, none, a line's own color, the three sizes. The rows they took.
fn badges(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Line badge");
    y += 2;
    let mut row: Vec<(String, LineBadge)> = Vec::new();
    for n in 1..=5u8 {
        row.push((
            format!("{n}"),
            LineBadge::new(look, format!("R{n}0")).hue(ChipHue::Chart(n)),
        ));
    }
    for (n, k) in Kind::ALL.into_iter().enumerate() {
        let code = format!("{}{}", k.key()[..1].to_uppercase(), n + 1);
        row.push((k.key().to_string(), LineBadge::new(look, code).hue(ChipHue::Kind(k))));
    }
    row.push(("none".into(), LineBadge::new(look, "X3")));
    // A line's own color, as its operator gives it: the app's, the same in either scheme.
    row.push((
        "own".into(),
        LineBadge::new(look, "F4").color(Rgba(0x8a, 0x2b, 0x5c, 255)),
    ));
    let mut bx = x;
    for (what, b) in &row {
        let cw = b.width().max(what.len() as u16) + 2;
        if bx + cw > x + w {
            bx = x;
            y += 3;
        }
        note(f, look, bx, y, what);
        if y + 1 < f.area().bottom() {
            f.render_widget(b, Rect::new(bx, y + 1, b.width(), 1));
        }
        bx += cw;
    }
    y += 3;
    let mut bx = x;
    let hovered = LineBadge::new(look, "R10")
        .hue(ChipHue::Chart(1))
        .name("Harbor to Larkspur")
        .hovered(true);
    for (what, b) in [
        (
            "sm",
            LineBadge::new(look, "H1").hue(ChipHue::Chart(2)).size(LineSize::Sm),
        ),
        ("md", LineBadge::new(look, "H1").hue(ChipHue::Chart(2))),
        (
            "lg",
            LineBadge::new(look, "H1").hue(ChipHue::Chart(2)).size(LineSize::Lg),
        ),
        ("hovered", hovered.clone()),
    ] {
        note(f, look, bx, y, what);
        if y + 1 < f.area().bottom() {
            f.render_widget(&b, Rect::new(bx, y + 1, b.width(), 1));
        }
        bx += b.width().max(what.len() as u16) + 2;
    }
    y += 2;
    note(
        f,
        look,
        x,
        y,
        &format!("tip while hovered: {}", hovered.tip().unwrap_or_default()),
    );
    y + 1 - y0
}

fn departures() -> Vec<Departure> {
    let r10 = TransitLine::new("R10")
        .hue(ChipHue::Chart(1))
        .name("Harbor to Larkspur");
    vec![
        Departure::new("12:05", "Larkspur")
            .line(r10.clone())
            .via(["Harbor Quay", "Juniper", "Mill Road"])
            .track("2")
            .operator("TDV"),
        Departure::new("12:09", "Juniper")
            .expected("12:16")
            .line(TransitLine::new("L2").hue(ChipHue::Kind(Kind::Teal)))
            .via(["Harbor Quay", "Old Ferry"])
            .track("4")
            .operator("TDV"),
        Departure::new("12:12", "Harbor Quay")
            .line(TransitLine::new("F4").hue(ChipHue::Kind(Kind::Jade)))
            .status(DepartureStatus::Cancelled)
            .note("Cancelled between Juniper and Harbor Quay")
            .track("1"),
        Departure::new("12:20", "North Pier")
            .line(TransitLine::new("B12").hue(ChipHue::Kind(Kind::Violet)))
            .status(DepartureStatus::Replaced)
            .note("Buses leave from stop B outside the station"),
        Departure::new("12:24", "Larkspur")
            .line(TransitLine::new("X3"))
            .status(DepartureStatus::Changed)
            .note("Leaves from track 6 today")
            .track("6"),
        Departure::new("12:31", "Juniper")
            .line(r10)
            .via(["Harbor Quay", "Mill Road"])
            .track("3")
            .operator("TDV"),
    ]
}

/// Departures given a tone: one on time with the warning tone and its own word, one critical with
/// its own word, one late and critical, and one cancelled in the board's own words.
fn toned() -> Vec<Departure> {
    vec![
        Departure::new("12:05", "Larkspur")
            .line(TransitLine::new("R10").hue(ChipHue::Chart(1)))
            .track("2")
            .tone(DepartureTone::Warning)
            .status_word("Boarding")
            .note("Board at the front, the rear is closed"),
        Departure::new("12:07", "Juniper")
            .line(TransitLine::new("L2").hue(ChipHue::Kind(Kind::Teal)))
            .track("4")
            .tone(DepartureTone::Critical)
            .status_word("Last call")
            .note("Doors close in one minute"),
        Departure::new("12:09", "Harbor Quay")
            .expected("12:16")
            .line(TransitLine::new("F4").hue(ChipHue::Kind(Kind::Jade)))
            .track("1")
            .tone(DepartureTone::Critical)
            .note("Misses the 12:30 ferry"),
        Departure::new("12:12", "North Pier")
            .line(TransitLine::new("B12").hue(ChipHue::Kind(Kind::Violet)))
            .status(DepartureStatus::Cancelled)
            .note("Cancelled between Juniper and North Pier"),
    ]
}

/// The departure board: at the sheet's width, narrow, at `lg`, and empty. The rows it took.
fn boards(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Departure board");
    y += 2;
    let board = DepartureBoard::new(look, departures())
        .subtitle("Avganger")
        .clock("12:04");
    note(
        f,
        look,
        x,
        y,
        if DepartureBoard::narrow(w) {
            "narrow: the stops and notes under the destination"
        } else {
            "wide: the status said in its column"
        },
    );
    y += 1;
    let h = board.height(w);
    f.render_widget(&board, Rect::new(x, y, w, h));
    y += h + 1;
    let nw = w.min(58);
    let side = w >= 2 * nw + 2;
    let small = DepartureBoard::new(look, departures().into_iter().skip(1).take(3))
        .clock("12:04")
        .show_via(false);
    note(f, look, x, y, "narrow, without the stops");
    let sh = small.height(nw);
    let lg = DepartureBoard::new(look, departures().into_iter().take(2))
        .size(BoardSize::Lg)
        .clock("12:04");
    let lw = if side { w - nw - 2 } else { w };
    let lx = if side { x + nw + 2 } else { x };
    f.render_widget(&small, Rect::new(x, y + 1, nw, sh));
    let ly = if side { y } else { y + 1 + sh + 1 };
    note(f, look, lx, ly, "lg, for a wall");
    let lh = lg.height(lw);
    f.render_widget(&lg, Rect::new(lx, ly + 1, lw, lh));
    y = (y + 1 + sh).max(ly + 1 + lh) + 1;
    note(f, look, x, y, "empty");
    let empty = DepartureBoard::new(look, Vec::new()).clock("23:58");
    let eh = empty.height(nw);
    f.render_widget(&empty, Rect::new(x, y + 1, nw, eh));
    y += 1 + eh + 1;
    note(
        f,
        look,
        x,
        y,
        "a tone and a word of its own: warning, critical, late and critical",
    );
    let toned = DepartureBoard::new(look, toned()).clock("12:04");
    let th = toned.height(w);
    f.render_widget(&toned, Rect::new(x, y + 1, w, th));
    y += 1 + th + 1;
    note(f, look, x, y, "fit to 13 rows, 9 more the app did not send");
    let fitted = DepartureBoard::new(look, departures()).clock("12:04").fit(true).more(9);
    f.render_widget(&fitted, Rect::new(x, y + 1, w, 13));
    y + 1 + 13 - y0
}

/// The service notices: folded in each kind, one unfolded with a link focused and one hovered.
fn notices(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Service notice");
    y += 2;
    let incident = ServiceNotice::new(look, "Harbor Quay to Juniper", NoticeKind::Incident)
        .from("11:48")
        .updated("12:02");
    let work = ServiceNotice::new(look, "Juniper station, track 4", NoticeKind::Work)
        .from("Mon 06:00")
        .to("Fri 22:00")
        .updated("Sun 18:30")
        .focused(Some(NoticePart::Row));
    let planned = ServiceNotice::new(look, "Mill Road to Larkspur", NoticeKind::Planned)
        .from("Sat 22 Nov 23:00")
        .to("Mon 24 Nov 05:00")
        .updated("Tue 18 Nov 09:12")
        .body(
            "Track renewal between Mill Road and Larkspur. Buses replace the trains on R10 and X3; \
             allow 20 minutes more for your journey.",
        )
        .lines([
            TransitLine::new("R10")
                .hue(ChipHue::Chart(1))
                .name("Harbor to Larkspur"),
            TransitLine::new("X3").name("Express to Larkspur"),
        ])
        .stations(["Mill Road", "Old Ferry", "Larkspur"])
        .links([
            NoticeLink::new("Replacement buses", "https://example.org/buses"),
            NoticeLink::new("Plan your journey", "https://example.org/plan"),
            NoticeLink::new("Tidevann traffic", "https://example.org/traffic"),
        ])
        .open(true)
        .focused(Some(NoticePart::Link(1)))
        .hovered(Some(NoticePart::Link(0)));
    for (what, n) in [
        ("incident, folded", &incident),
        ("work under way, the row with focus", &work),
        ("planned work, unfolded: a link with focus, one hovered", &planned),
    ] {
        note(f, look, x, y, what);
        y += 1;
        let h = n.height(w);
        if y < f.area().bottom() {
            f.render_widget(n, Rect::new(x, y, w, h));
        }
        y += h;
        if let Some(tip) = n.tip() {
            note(f, look, x, y, &format!("tip: {tip}"));
            y += 1;
        }
        y += 1;
    }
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
    y += badges(f, look, x0, y, w) + 1;
    y += boards(f, look, x0, y, w) + 1;
    notices(f, look, x0, y, w);
}

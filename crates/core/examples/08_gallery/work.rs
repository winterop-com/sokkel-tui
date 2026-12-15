//! The work sheet: the board in columns (a column past its limit, an empty one, a selected card,
//! keyboard focus on a card, a column's Add item foot), a card carried with its drop line, a card
//! dragged by the pointer into another column, the board in lanes with one folded, and the toasts
//! over its corner, one with focus on its close.

use jiff::civil::date;
use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::Style,
};
use sokkel_tui::{
    Board, BoardColumn, BoardFocus, BoardItem, BoardLabel, BoardLane, BoardState, ChipHue, Key, KeyPress, Kind, Look,
    Pointer, PointerKind, TextRole, Toast, ToastFocus, ToastStack, ToastType, Toaster,
};

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

/// The Tidevann board: backlog, in progress past its limit, review empty, done.
pub fn columns(lanes: bool) -> Vec<BoardColumn> {
    let lane = |c: BoardItem, l: &str| if lanes { c.lane(l) } else { c };
    vec![
        BoardColumn::new("backlog", "Backlog").foot("Add item").cards([
            lane(
                BoardItem::new("HRB-151", "Export orders as Parquet as well as CSV")
                    .code("HRB-151")
                    .labels([BoardLabel::new("feature").hue(ChipHue::Kind(Kind::Blue))])
                    .comments(2)
                    .checklist(0, 3)
                    .assignee("linus"),
                "harbor",
            ),
            lane(
                BoardItem::new("JNP-88", "Show the last five runs on a job's page")
                    .code("JNP-88")
                    .comments(4)
                    .assignee("margaret"),
                "juniper",
            ),
        ]),
        BoardColumn::new("progress", "In progress").limit(2).cards([
            lane(
                BoardItem::new("HRB-142", "nightly-export fails when the orders feed is empty")
                    .code("HRB-142")
                    .labels([
                        BoardLabel::new("bug").hue(ChipHue::Kind(Kind::Pink)),
                        BoardLabel::new("test").hue(ChipHue::Kind(Kind::Green)),
                    ])
                    .due(date(2026, 11, 3))
                    .comments(7)
                    .checklist(3, 5)
                    .assignee("ada")
                    .menu(true),
                "harbor",
            ),
            lane(
                BoardItem::new("JNP-86", "Rebuild the search index without downtime")
                    .code("JNP-86")
                    .due(date(2026, 11, 5))
                    .checklist(2, 6)
                    .assignee("grace"),
                "juniper",
            ),
            lane(
                BoardItem::new("HRB-144", "Validate amounts before upload")
                    .code("HRB-144")
                    .checklist(4, 4)
                    .assignee("ada"),
                "harbor",
            ),
        ]),
        BoardColumn::new("review", "Review").empty("No items"),
        BoardColumn::new("done", "Done").locked(true).cards([lane(
            BoardItem::new("LRK-31", "A dark palette for the graph")
                .code("LRK-31")
                .due(date(2026, 11, 12)),
            "juniper",
        )]),
    ]
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let today = date(2026, 11, 5);
    let x = 2;
    let w = area.width.saturating_sub(4);
    let mut y = 1;

    heading(
        f,
        look,
        x,
        y,
        "Board: a column past its limit, an empty one, focus on a card, one selected, a foot",
    );
    y += 2;
    let cols = columns(false);
    let board = Board::new(look, &cols, today)
        .column_moves(true)
        .selected(Some("JNP-86"));
    let mut st = BoardState::focused(BoardFocus::Card("HRB-142".into()));
    board.render(Rect::new(x, y, w, 24), f.buffer_mut(), &mut st);
    y += 25;

    heading(
        f,
        look,
        x,
        y,
        "Carried: HRB-142 picked up and carried down a place, its drop line shown",
    );
    y += 2;
    let mut st = BoardState::focused(BoardFocus::Card("HRB-142".into()));
    board.handle(&mut st, KeyPress::new(Key::Char(' ')));
    board.handle(&mut st, KeyPress::new(Key::Down));
    board.handle(&mut st, KeyPress::new(Key::Down));
    board.render(Rect::new(x, y, w, 26), f.buffer_mut(), &mut st);
    y += 27;

    heading(
        f,
        look,
        x,
        y,
        "Dragged: HRB-151 dragged by the pointer into In progress, after HRB-142",
    );
    y += 2;
    let room = Rect::new(x, y, w, 26);
    let mut st = BoardState::default();
    let l = board.layout(room, &mut st);
    let at = |id: &str| l.cards.iter().find(|(c, _)| c == id).map(|(_, r)| *r);
    if let (Some(a), Some(c)) = (at("HRB-151"), at("HRB-142")) {
        let ptr = |kind, x, y| Pointer::new(kind, Position::new(x, y));
        board.pointer(&mut st, room, ptr(PointerKind::Press, a.x + 4, a.y + 1));
        board.pointer(&mut st, room, ptr(PointerKind::Drag, a.x + 5, a.y + 1));
        board.pointer(&mut st, room, ptr(PointerKind::Drag, c.x + 6, c.bottom() - 1));
    }
    board.render(room, f.buffer_mut(), &mut st);
    y += 27;

    heading(
        f,
        look,
        x,
        y,
        "Lanes: harbor open, larkspur folded, focus on juniper's fold button",
    );
    y += 2;
    let cols = columns(true);
    let lanes = [
        BoardLane::new("harbor", "harbor"),
        BoardLane::new("juniper", "juniper"),
        BoardLane::new("larkspur", "larkspur").collapsed(true),
    ];
    let board = Board::new(look, &cols, today).lanes(&lanes);
    let mut st = BoardState::focused(BoardFocus::LaneToggle("juniper".into()));
    board.render(Rect::new(x, y, w, 40), f.buffer_mut(), &mut st);
    y += 41;

    heading(
        f,
        look,
        x,
        y,
        "Toasts: newest at the bottom, the loading one turning, focus on a close",
    );
    y += 1;
    let mut toaster = Toaster::new();
    toaster.add(
        Toast::new("Run started")
            .kind(ToastType::Info)
            .description("nightly-export #4182"),
    );
    toaster.add(
        Toast::new("sync-inventory failed")
            .kind(ToastType::Error)
            .description("The warehouse API answered 503 three times; the next try is at 02:40.")
            .action("View run"),
    );
    let id = toaster.add(Toast::new("Exporting orders").kind(ToastType::Loading));
    toaster.enter();
    while toaster.focus() != Some(ToastFocus::Close(id)) {
        toaster.handle(KeyPress::new(Key::Tab));
    }
    let room = Rect::new(x, y, w, 15);
    f.render_widget(&ToastStack::new(look, &toaster), room);
}

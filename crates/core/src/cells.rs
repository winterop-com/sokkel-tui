//! px in cells, as `cells` in sokkel-design's index says.
//!
//! A column stands for `pxPerColumn` px at a 14 px glyph, and a row holds one line of text. A
//! vertical length is never divided: a control, a row, a bar and a head is one row whatever its px
//! height, and room between stacked pieces is whole blank rows. Density changes blank rows and side
//! padding, never a row's height. Each part's own `cells` note says its rows, padding and width.

use crate::look::Look;
use crate::tokens::{Density, index};
use ratatui::layout::Rect;

/// The px a column stands for (`cells.pxPerColumn`).
pub const PX_PER_COL: f64 = 8.4;

/// The px a row stands for (`cells.pxPerRow`): a row is two columns tall.
pub const PX_PER_ROW: f64 = 16.8;

/// Below this many columns the window is drawn as a phone draws it (`cells.breakpoints.md`).
pub const MD_COLS: u16 = 90;
/// From this many columns the shell's side panel is a column (`cells.breakpoints.lg`).
pub const LG_COLS: u16 = 120;
/// Below this many columns, from lg, the rail narrows to its icons while the side panel is open
/// as a column (`cells.breakpoints.xl`).
pub const XL_COLS: u16 = 150;

/// The terminal sizes every specimen is drawn at (`cells.checkSizes`).
pub const CHECK_SIZES: [(u16, u16); 4] = [(60, 20), (80, 24), (120, 40), (200, 50)];

/// The contract's own numbers, to check the constants against.
pub fn contract_px_per_col() -> f64 {
    index()["cells"]["pxPerColumn"].as_f64().unwrap_or(PX_PER_COL)
}

/// The contract's px per row, to check [`PX_PER_ROW`] against.
pub fn contract_px_per_row() -> f64 {
    index()["cells"]["pxPerRow"].as_f64().unwrap_or(PX_PER_ROW)
}

/// The rows a picture `wide` by `tall` takes at `width` columns, by the cell's shape
/// (`cells.rules`: `pxPerRow / pxPerColumn`, halves rounding up): a 16:9 picture is
/// `round(w * 9 / 32)` rows, a square one `round(w / 2)`.
pub fn picture_rows(width: u16, wide: f64, tall: f64) -> u16 {
    (width as f64 * tall / wide * PX_PER_COL / PX_PER_ROW).round() as u16
}

/// What the window's width makes of the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    /// Below `MD_COLS`: the rail is a drawer, dialogs fill the screen.
    Narrow,
    /// `MD_COLS` up to `LG_COLS`: the rail in the frame, the panel a sheet.
    Medium,
    /// From `LG_COLS`: the panel is a column.
    Wide,
}

impl Width {
    pub fn of(area: Rect) -> Width {
        if area.width < MD_COLS {
            Width::Narrow
        } else if area.width < LG_COLS {
            Width::Medium
        } else {
            Width::Wide
        }
    }
}

/// A horizontal px length in whole columns, at least one where the px is not zero.
pub fn cols(px: f64) -> u16 {
    if px <= 0.0 {
        0
    } else {
        ((px / PX_PER_COL).round() as u16).max(1)
    }
}

/// Pieces `widths` wide laid out in rows `room` wide, `gap` columns apart, wrapping as a CSS
/// `flex-wrap` row does: each one's (column, row). A piece wider than the room starts a row of its
/// own; cutting it is the part's.
pub fn flow(widths: impl IntoIterator<Item = u16>, room: u16, gap: u16) -> Vec<(u16, u16)> {
    let (mut x, mut row) = (0u16, 0u16);
    widths
        .into_iter()
        .map(|w| {
            if x > 0 && x.saturating_add(w) > room {
                x = 0;
                row += 1;
            }
            let at = (x, row);
            x = x.saturating_add(w).saturating_add(gap);
            at
        })
        .collect()
}

/// Room between stacked pieces, in blank rows: under 12 px none; from 12 px one at regular and
/// none at compact (`cells.rules`), unless the part's cells say otherwise.
pub fn gap_rows(look: &Look, px: f64) -> u16 {
    u16::from(px >= 12.0 && look.density() == Density::Regular)
}

/// A value a part's cells give per density: `regular` or `compact`.
pub fn by_density(look: &Look, regular: u16, compact: u16) -> u16 {
    match look.density() {
        Density::Regular => regular,
        Density::Compact => compact,
    }
}

/// The page's side inset: `density.page-inset-wide` when the content box is 640 px wide or more,
/// else `-narrow`, in columns.
pub fn page_inset(look: &Look, content: Rect) -> u16 {
    let wide = content.width as f64 * PX_PER_COL >= 640.0;
    cols(look.density_px(if wide { "page-inset-wide" } else { "page-inset-narrow" })).min(2)
}

/// Blank rows between a page's sections: one at regular, none at compact.
pub fn page_gap(look: &Look) -> u16 {
    gap_rows(look, look.density_px("page-gap"))
}

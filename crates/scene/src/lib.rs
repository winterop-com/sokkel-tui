//! sokkel-tui's scene add-on: the bars over a 3D viewport, from sokkel-design's parts in the scene
//! add-on (sokkel-ui's `@winterop-com/sokkel-ui-scene`, sokkel-egui's `sokkel-egui-scene`).
//!
//! A terminal draws no 3D scene: the app draws its viewport (or a picture of it) and these bars
//! over it, holding the tool and the space itself.
//!
//! - [`transform_tools`]: [`TransformTools`], select, move, rotate, scale and rect, one pressed.
//! - [`transform_space`]: [`TransformSpace`], world or local axes for the handles.
//!
//! It stands on the core (`sokkel-tui`), which never depends on it.

pub mod transform_space;
pub mod transform_tools;

pub use transform_space::{Space, SpaceEvent, SpaceWords, TransformSpace};
pub use transform_tools::{Orientation, SceneTool, ToolSize, ToolsEvent, ToolsState, ToolsWords, TransformTools};

use sokkel_tui::Charset;
use sokkel_tui::Look;

/// One of the add-on's own glyphs, in `look`'s character set. glyphs.json has none of the scene's
/// icons yet (proposal c51), so each is sokkel-tui's own, with an ASCII form.
pub(crate) fn glyph(look: &Look, unicode: &'static str, ascii: &'static str) -> &'static str {
    match look.charset() {
        Charset::Unicode => unicode,
        Charset::Ascii => ascii,
    }
}

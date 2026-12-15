//! sokkel-tui's scene add-on: the bars over a 3D viewport, from sokkel-design's parts in the scene
//! add-on (sokkel-ui's `@winterop-com/sokkel-ui-scene`, sokkel-egui's `sokkel-egui-scene`).
//!
//! A terminal draws no 3D scene: the app draws its viewport (or a picture of it) and these bars
//! over it, holding the tool and the space itself.
//!
//! - [`transform_tools`]: [`TransformTools`], select, move, rotate, scale and rect, one pressed.
//! - [`transform_space`]: [`TransformSpace`], world or local axes for the handles.
//! - [`viewport_overlay`]: [`ViewportOverlay`], the bars pinned to a corner or an edge's middle.
//! - [`axis_gizmo`]: [`AxisGizmo`], the axes as the camera sees them, an end looking down its axis.
//! - [`scene_canvas`]: [`SceneCanvas`], the viewport's frame, its states and its keys, the scene
//!   itself the app's.
//!
//! It stands on the core (`sokkel-tui`), which never depends on it.

pub mod axis_gizmo;
pub mod scene_canvas;
pub mod transform_space;
pub mod transform_tools;
pub mod viewport_overlay;

pub use axis_gizmo::{
    Axis, AxisGizmo, GizmoEnd, GizmoEvent, GizmoSize, GizmoState, GizmoWords, Quaternion, SceneView, TURN_PER_COLUMN,
    TURN_PER_ROW, gizmo_ends, look_orientation, orbit,
};
pub use scene_canvas::{CanvasEvent, CanvasState, CanvasStatus, CanvasWords, SceneCanvas, SceneObject};
pub use transform_space::{Space, SpaceEvent, SpaceWords, TransformSpace};
pub use transform_tools::{Orientation, SceneTool, ToolSize, ToolsEvent, ToolsState, ToolsWords, TransformTools};
pub use viewport_overlay::{OverlayLayout, Placement, ViewportOverlay};

use sokkel_tui::Charset;
use sokkel_tui::Look;

/// An icon from glyphs.json by its Lucide name, in `look`'s character set.
pub(crate) fn icon(look: &Look, name: &str) -> &'static str {
    let form = match look.charset() {
        Charset::Unicode => "unicode",
        Charset::Ascii => "ascii",
    };
    sokkel_tui::tokens::glyphs()["icons"][name][form]
        .as_str()
        .unwrap_or_else(|| panic!("glyphs.json has no {form} form for the icon {name}"))
}

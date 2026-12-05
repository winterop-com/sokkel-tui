//! VideoFollow, from sokkel-design `parts/video-follow`.
//!
//! Keeps a video's view on one detection, as map-follow keeps a map on one track: the view comes in
//! on the part of the picture around it and moves with it, and a banner in the corner says what is
//! followed, or that the finder has lost it, with a button that lets it go.
//!
//! In cells, as the spec's `cells` note says (proposal c10, decided):
//! - The view is the app's (principle 21): the part works out the region the anatomy says (`room`
//!   times the detection's larger side, at least a fifth of the picture, kept inside it, held where
//!   it was last seen while lost) and hands it to the app in the picture's shares
//!   ([`VideoFollow::picture`]); the app draws that part of the picture in the cells and a
//!   [`crate::DetectionOverlay`] over them with [`crate::DetectionOverlay::view`] set to it, so the
//!   marks scale with it. The easing is a step a frame over `motion-base`
//!   ([`VideoFollow::advance`]).
//! - The banner is one row in the picture's top start corner, padded a column at its start and none
//!   at its end, on the container's flat ground (the blur behind has no cell form), in
//!   `terminal-foreground` at the help role (`text.xs`; 450 is the body weight in a cell): the
//!   `crosshair` in the detection's color, `Following person p-23` (or `Lost person p-23`) cut with
//!   an ellipsis, then the release button (`x`, an icon button named `Stop following`).
//! - Lost, the crosshair takes its color's stepped-back form, as detection-overlay steps a mark
//!   back. **Not settled (open questions, C10):** that form is resolved for `primary` only; a
//!   detection with an affiliation keeps its full track color, and the banner's word says Lost.
//! - Tab reaches the release button, Enter lets it go; focus is as on any one-row control.

use crate::button::{Button, ButtonVariant};
use crate::detections::{self, Detection, GAP, HOLD, Picture, Share, follow_region};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::{StatefulWidget, Widget};

/// The banner's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFollowWords {
    /// `{name}` written in.
    pub following: String,
    /// `{name}` written in.
    pub lost: String,
    pub release: String,
}

impl Default for VideoFollowWords {
    fn default() -> VideoFollowWords {
        VideoFollowWords {
            following: "Following {name}".into(),
            lost: "Lost {name}".into(),
            release: "Stop following".into(),
        }
    }
}

impl VideoFollowWords {
    /// A word by its message id (`videoFollow.release`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "videoFollow.following" => &self.following,
            "videoFollow.lost" => &self.lost,
            "videoFollow.release" => &self.release,
            _ => return None,
        })
    }
}

/// The release button's focus, the view as eased so far, and where the button was drawn.
#[derive(Debug, Clone, Default)]
pub struct VideoFollowState {
    pub focused: bool,
    /// The view shown now, eased toward the region followed; nothing before the first frame.
    pub view: Option<Share>,
    release: Rect,
}

impl VideoFollowState {
    /// The release button with keyboard focus.
    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }
}

/// What a key, a press or a frame did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VideoFollowEvent {
    Ignored,
    Moved,
    /// Let it go (`onRelease`): the app shows the whole picture again.
    Release,
    /// The view moved a step toward the region: the app draws the picture there.
    View(Share),
}

/// One detection followed. Build it each frame and draw it over the picture's cells.
#[derive(Debug, Clone)]
pub struct VideoFollow<'a> {
    look: &'a Look,
    detection: &'a Detection,
    time: f64,
    offset: f64,
    hold: f64,
    gap: f64,
    room: f64,
    words: VideoFollowWords,
}

impl<'a> VideoFollow<'a> {
    pub fn new(look: &'a Look, detection: &'a Detection, time: f64) -> VideoFollow<'a> {
        VideoFollow {
            look,
            detection,
            time,
            offset: 0.0,
            hold: HOLD,
            gap: GAP,
            room: 3.0,
            words: VideoFollowWords::default(),
        }
    }

    pub fn offset(mut self, offset: f64) -> Self {
        self.offset = offset;
        self
    }

    pub fn hold(mut self, hold: f64) -> Self {
        self.hold = hold;
        self
    }

    pub fn gap(mut self, gap: f64) -> Self {
        self.gap = gap;
        self
    }

    /// How many of the detection's own sizes the view holds around it (3).
    pub fn room(mut self, room: f64) -> Self {
        self.room = room;
        self
    }

    pub fn words(mut self, words: VideoFollowWords) -> Self {
        self.words = words;
        self
    }

    fn moment(&self) -> f64 {
        self.time + self.offset
    }

    /// Whether the finder has lost it: no sample within `hold` of the moment.
    pub fn lost(&self) -> bool {
        self.detection.at(self.moment(), self.hold, self.gap).is_none()
    }

    /// The region the view holds: around where it is, or where it was last seen while lost; the
    /// whole picture before it was ever seen.
    pub fn region(&self) -> Share {
        let t = self.moment();
        self.detection
            .at(t, self.hold, self.gap)
            .or_else(|| self.detection.last_seen(t))
            .map_or(Share::WHOLE, |s| follow_region(s.bbox, self.room))
    }

    /// Where the app draws the picture: the cells at `area` and the view shown in them, as eased.
    pub fn picture(&self, state: &VideoFollowState, area: Rect) -> Picture {
        Picture {
            cells: area,
            view: state.view.unwrap_or_else(|| self.region()),
        }
    }

    /// A frame passing: the view a step toward the region, the step `elapsed_ms` over
    /// `motion-base` of the way there.
    pub fn advance(&self, state: &mut VideoFollowState, elapsed_ms: u64) -> VideoFollowEvent {
        let target = self.region();
        let now = state.view.unwrap_or(target);
        let k = (elapsed_ms as f64 / self.look.duration_ms("motion-base").max(1) as f64).min(1.0);
        let mix = |a: f64, b: f64| a + (b - a) * k;
        let next = Share::new(
            mix(now.x, target.x),
            mix(now.y, target.y),
            mix(now.w, target.w),
            mix(now.h, target.h),
        );
        let moved = state.view != Some(next);
        state.view = Some(next);
        if moved {
            VideoFollowEvent::View(next)
        } else {
            VideoFollowEvent::Ignored
        }
    }

    /// The banner's words: `Following person p-23`, or `Lost person p-23`.
    pub fn banner_words(&self) -> String {
        let name = self.detection.name();
        let w = if self.lost() {
            &self.words.lost
        } else {
            &self.words.following
        };
        w.replace("{name}", &name)
    }

    /// What the status line says while the release button has focus.
    pub fn tip(&self, state: &VideoFollowState) -> Option<String> {
        state.focused.then(|| self.words.release.clone())
    }

    /// Tab reaches the release button (Tab again or Shift+Tab leaves it, the app's); Enter or
    /// Space lets it go.
    pub fn handle(&self, state: &mut VideoFollowState, key: KeyPress) -> VideoFollowEvent {
        if key.ctrl || key.alt {
            return VideoFollowEvent::Ignored;
        }
        if key.is(Key::Tab) || key.is(Key::BackTab) {
            state.focused = !state.focused;
            return if state.focused {
                VideoFollowEvent::Moved
            } else {
                VideoFollowEvent::Ignored
            };
        }
        if state.focused && key.is_press() {
            return VideoFollowEvent::Release;
        }
        VideoFollowEvent::Ignored
    }

    pub fn pointer(&self, state: &mut VideoFollowState, p: Pointer) -> VideoFollowEvent {
        if p.kind == PointerKind::Press && state.release.contains(p.at) {
            return VideoFollowEvent::Release;
        }
        VideoFollowEvent::Ignored
    }
}

impl StatefulWidget for &VideoFollow<'_> {
    type State = VideoFollowState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut VideoFollowState) {
        let area = area.intersection(buf.area);
        state.release = Rect::default();
        if area.width < 8 || area.height == 0 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let ground = look
            .paint("video-follow.base.rest.container", "ground")
            .unwrap_or_else(|| look.color("terminal"));
        let ink = look
            .paint("video-follow.base.rest.container", "ink")
            .unwrap_or_else(|| look.color("terminal-foreground"));
        let affiliation = self.detection.affiliation;
        let mark = if self.lost() {
            detections::stepped_back(look, affiliation)
        } else {
            detections::color(look, affiliation)
        };
        // A pad, the crosshair, a column, the words, a column, the button's three.
        let words = self.banner_words();
        let want = 1 + 1 + 1 + text::width(&words) as u16 + 1 + 3;
        let w = want.min(area.width);
        let row = Rect::new(area.x, area.y, w, 1);
        let st = TextRole::Help.style(look).bg(t(ground)).fg(t(ink));
        buf.set_style(row, st);
        for x in row.x..row.right() {
            buf[(x, row.y)].set_symbol(" ");
        }
        buf[(row.x + 1, row.y)].set_symbol(g.crosshair).set_fg(t(mark));
        let room = w.saturating_sub(3 + 1 + 3) as usize;
        let cut = text::truncate(&words, room, g.ellipsis);
        buf.set_stringn(row.x + 3, row.y, cut, room, st);
        let release = Rect::new(row.right() - 3, row.y, 3, 1);
        Button::icon(look, g.close, self.words.release.clone())
            .variant(ButtonVariant::Ghost)
            .focused(state.focused)
            .render(release, buf);
        // A ghost button stands on the banner's ground, in its ink (on terminal in both schemes).
        for x in release.x..release.right() {
            buf[(x, row.y)].set_bg(t(ground)).set_fg(t(ink));
        }
        state.release = release;
    }
}

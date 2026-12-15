//! The glyphs the parts draw, from sokkel-design's `glyphs.json`, in its Unicode or ASCII form.
//!
//! A terminal cannot choose its font, so every glyph a part draws has a form any terminal shows.
//! Every glyph comes from glyphs.json; the bare brackets a control's ends take without color are the
//! ASCII forms of its edge.

use crate::tokens;
use serde_json::Value;
use std::sync::OnceLock;

/// Which set of glyphs the terminal can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Charset {
    /// glyphs.json's Unicode forms.
    #[default]
    Unicode,
    /// glyphs.json's ASCII forms.
    Ascii,
}

impl Charset {
    /// What the locale says: Unicode where `LC_ALL`, `LC_CTYPE` or `LANG` names UTF-8.
    pub fn detect() -> Charset {
        let utf8 = ["LC_ALL", "LC_CTYPE", "LANG"]
            .iter()
            .filter_map(|v| std::env::var(v).ok())
            .find(|v| !v.is_empty())
            .is_some_and(|v| {
                let v = v.to_ascii_lowercase();
                v.contains("utf-8") || v.contains("utf8")
            });
        if utf8 { Charset::Unicode } else { Charset::Ascii }
    }

    pub fn glyphs(self) -> &'static Glyphs {
        static UNICODE: OnceLock<Glyphs> = OnceLock::new();
        static ASCII: OnceLock<Glyphs> = OnceLock::new();
        match self {
            Charset::Unicode => UNICODE.get_or_init(|| Glyphs::read(self)),
            Charset::Ascii => ASCII.get_or_init(|| Glyphs::read(self)),
        }
    }
}

/// A box's corners, sides, tees and crossing (glyphs.json, `box`).
#[derive(Debug)]
pub struct BoxGlyphs {
    pub top_start: &'static str,
    pub top_end: &'static str,
    pub bottom_start: &'static str,
    pub bottom_end: &'static str,
    pub across: &'static str,
    pub down: &'static str,
    pub tee_start: &'static str,
    pub tee_end: &'static str,
    /// A rule meeting the box's top from inside (a column's rule), and its foot (a ruler's tick on
    /// a rule row).
    pub tee_top: &'static str,
    pub tee_bottom: &'static str,
    /// A rule crossing another.
    pub cross: &'static str,
}

/// One set of glyphs.
#[derive(Debug)]
pub struct Glyphs {
    /// Busy or loading, one frame each `motion-fast`.
    pub spinner: Vec<&'static str>,
    /// A critical issue's mark (`circle-alert`) and a warning's (`triangle-alert`).
    pub issue_critical: &'static str,
    pub issue_warning: &'static str,
    /// Text cut short at its end; ASCII's is three columns.
    pub ellipsis: &'static str,
    pub bullet: &'static str,
    /// Try again's turning arrow (`rotate-cw`).
    pub retry: &'static str,
    /// Back (`chevron-left`).
    pub back: &'static str,
    /// More: the button that holds what did not fit (the `ellipsis` icon).
    pub more: &'static str,
    /// After each crumb of a trail (`chevron-right`).
    pub chevron: &'static str,
    pub chevron_down: &'static str,
    /// The top bar's menu button, below md (`menu`).
    pub menu: &'static str,
    /// The search icon (`search`).
    pub search: &'static str,
    /// The rail's collapse control (`panel-left-close`) and expand control (`panel-left-open`).
    pub collapse: &'static str,
    pub expand: &'static str,
    /// The shell's panel toggle (`panel-right`, sokkel-ui's `PanelRight`), the same open or shut.
    pub panel_right: &'static str,
    /// A dialog's corner close (`x`).
    pub close: &'static str,
    pub sort_ascending: &'static str,
    pub sort_descending: &'static str,
    pub sortable: &'static str,
    pub status_dot: &'static str,
    /// A value that is not there (principle 10).
    pub missing: &'static str,
    pub check: &'static str,
    pub checkbox_off: &'static str,
    pub checkbox_on: &'static str,
    pub checkbox_mixed: &'static str,
    /// The active entry's bar, and keyboard focus at a row's start.
    pub focus_mark: &'static str,
    pub rule: &'static str,
    pub scroll_thumb: &'static str,
    pub scroll_track: &'static str,
    pub box_rounded: BoxGlyphs,
    pub box_square: BoxGlyphs,
    pub box_ascii: BoxGlyphs,
    /// A chosen outline (`box.heavy`: a selected detection's box), square whatever its corner
    /// role; in ASCII it is `box.ascii`'s.
    pub box_heavy: BoxGlyphs,
    /// The required star, a typed character.
    pub required: &'static str,
    /// The edge of a one-row control at its ends (`edge-start`, `edge-end`; T3).
    pub edge_start: &'static str,
    pub edge_end: &'static str,
    /// Keyboard focus on a one-row control, in the cell beside each end (`focus-ring-start`,
    /// `focus-ring-end`; T4).
    pub ring_start: &'static str,
    pub ring_end: &'static str,
    /// A control's ends where no color can show it: typed brackets.
    pub bare_start: &'static str,
    pub bare_end: &'static str,
    /// A critical box's top rule (`rule-heavy`).
    pub heavy_rule: &'static str,
    /// A rule at a block's start (`rule-start`): a problem's, and two px wide in the web, a quote's
    /// and an embed's.
    pub rule_start: &'static str,
    /// An external link's arrow up and right (`arrow-up-right`).
    pub external: &'static str,
    /// A copy button's icon (`copy`, glyphs.json's since c11 and c70).
    pub copy: &'static str,
    /// One dot of the graph tone's dot grid (`grid-dot`).
    pub dot: &'static str,
    /// A sparkline's eight levels, lowest first (`spark-levels`), and a panel's stale mark.
    pub spark: [&'static str; 8],
    pub stale: &'static str,
    /// A swatch: a block in its color (a legend's series, a select's theme).
    pub swatch: &'static str,
    /// A bar's eight widths, narrowest first: left blocks in eighths of a cell (a bar along, a
    /// bar gauge, a donut's slices; `bar-levels`). ASCII has no part of a cell: its forms round to
    /// a whole cell, a blank under half and `#` from half.
    pub bar_levels: [&'static str; 8],
    /// Four shades of one color, lightest first (`shades`): a heatmap's levels, and without color a
    /// series' fill by its order from the darkest.
    pub shades: [&'static str; 4],
    /// A hidden series' swatch in a chart's legend (`swatch-hollow`).
    pub swatch_hollow: &'static str,
    /// One character of a masked value (`mask`): a secret field's input while hidden.
    pub mask: &'static str,
    /// The arrows of a change, up and down (`arrow-up`, `arrow-down`).
    pub arrow_up: &'static str,
    pub arrow_down: &'static str,
    /// Both ways (`arrow-up-down`): the table's sort menu's button while nothing sorts.
    pub arrow_up_down: &'static str,
    /// A banner's mark in the info tone (`info`).
    pub info: &'static str,
    /// A rating's star given (`star`) and not given (`star-empty`).
    pub star: &'static str,
    pub star_empty: &'static str,
    /// The notification inbox's bell, and its empty state's bell struck through (`bell-off`).
    pub bell: &'static str,
    pub bell_off: &'static str,
    /// Add (`plus`): a composer's attach, a message composer's add; also the letter's attachment
    /// mark until glyphs.json has a paperclip.
    pub plus: &'static str,
    /// Take away (`minus`): a number field's stepper.
    pub minus: &'static str,
    /// The filter bar's Add before its word (`list-filter`), left out in ASCII as an icon beside
    /// its own word is.
    pub list_filter: &'static str,
    /// A drag handle's grip (`grip-vertical`).
    pub grip: &'static str,
    /// An arranged dashboard panel's size tool (`stretch-horizontal`).
    pub stretch: &'static str,
    /// An arranged dashboard panel's configure tool (`settings`).
    pub settings: &'static str,
    /// The table's view switch: its table view (`table`) and its grid view (`layout-grid`), each an
    /// icon alone.
    pub table: &'static str,
    pub layout_grid: &'static str,
    /// The table's Columns button, an icon alone (`columns-3`).
    pub columns: &'static str,
    /// A done mark in a circle (`circle-check`): a callout's tip, a banner's mark in the good tone.
    pub circle_check: &'static str,
    /// A dashboard panel's expand tool (`maximize`).
    pub maximize: &'static str,
    /// A hollow dot: a state of no weight or not known yet (an alert ticker's quiet alert, the
    /// status wall's unknown, a stale freshness, a run still to come). glyphs.json has none yet:
    /// sokkel-tui's own (`○`, ASCII `o`), asked for in proposal c15.
    pub dot_hollow: &'static str,
    /// A list that opens upward (`chevron-up`): a call bar's devices.
    pub chevron_up: &'static str,
    /// Recent (`clock`): the emoji picker's first tab.
    pub clock: &'static str,
    /// The microphone (`mic`), glyphs.json's since c37. The chat and call glyphs glyphs.json does
    /// not hold yet, sokkel-tui's own until it does (proposal c16): a smile with a plus, a struck
    /// microphone, a camera and a struck
    /// one, a shared screen, a raised hand, Leave, Stop's square and the message composer's send.
    pub react: &'static str,
    pub microphone: &'static str,
    pub microphone_off: &'static str,
    pub camera: &'static str,
    pub camera_off: &'static str,
    pub share: &'static str,
    pub hand: &'static str,
    pub leave: &'static str,
    pub stop: &'static str,
    pub send: &'static str,
    /// A board card's comment count (`message-square` on the web; glyphs.json has none yet,
    /// proposal c40).
    pub comment: &'static str,
    /// The message composer's formats, in `format`'s order (bold, italic, underline, strike, link,
    /// ordered, bullets, code, code block), and its text style toggle; sokkel-tui's own too.
    pub formats: [&'static str; 9],
    pub text_style: &'static str,
    /// Preview (`eye`): the message composer's one Preview action in a narrow room.
    pub eye: &'static str,
    /// Hidden (`eye-off`): a clip timeline track's Hide toggle while on.
    pub eye_off: &'static str,
    /// A line's steps rising and falling (`line-rising`, `line-falling`: glyphs.json's since
    /// sokkel-design a13fe9c, proposal c28), for the lines a map layer or picture zones step
    /// through cells; and down in its heavy form (`┃`), sokkel-tui's own (proposal c17), the
    /// playback timeline's playhead.
    pub line_rise: &'static str,
    pub line_fall: &'static str,
    pub line_heavy_down: &'static str,
    /// The eight ways an arrow points, north first, clockwise: a compass's needle, and a camera
    /// pad's. All glyphs.json's: `arrow-*` and `diagonal-*` (the diagonals since c10).
    pub arrows: [&'static str; 8],
    /// A triangle turned the eight ways, north first, clockwise: an aircraft's and any other
    /// track's shape turned to its heading.
    pub headings: [&'static str; 8],
    /// A track's kind as one cell: a vessel, a vehicle, a sensor (a ring round a dot), a
    /// satellite, and any other.
    pub vessel: &'static str,
    pub vehicle: &'static str,
    pub sensor: &'static str,
    pub satellite: &'static str,
    pub other: &'static str,
    /// Following (`crosshair`, glyphs.json's since c10), the ruler (`ruler`) and go
    /// (`corner-down-left`).
    pub crosshair: &'static str,
    pub ruler: &'static str,
    pub go: &'static str,
    /// The area tool's buttons: a box (`square-dashed`) and a circle (`circle-dashed`, glyphs.json's
    /// since c76).
    pub square_dashed: &'static str,
    pub circle_dashed: &'static str,
    /// The playback's buttons: play (`play`, glyphs.json's since c37), pause, a step back and a step
    /// on.
    pub play: &'static str,
    pub pause: &'static str,
    pub step_back: &'static str,
    pub step_forward: &'static str,
    /// Between short facts on one line (`middle-dot`): a departure's stops.
    pub separator: &'static str,
    /// A replacement bus on a departure board's mark (`replacement-bus`).
    pub bus: &'static str,
    /// The video parts' glyphs (proposal c10, glyphs.json since sokkel-design bff250b): a camera
    /// pad's arrows left and right, its four diagonals (up and left, up and right, down and left,
    /// down and right), home (`house`), zoom in and out, a camera wall's detections (`scan-eye`),
    /// enlarge and shrink (`maximize-2`, `minimize-2`) and a camera offline (`video-off`).
    pub arrow_left: &'static str,
    pub arrow_right: &'static str,
    pub diagonals: [&'static str; 4],
    pub house: &'static str,
    pub zoom_in: &'static str,
    pub zoom_out: &'static str,
    pub scan_eye: &'static str,
    pub maximize_2: &'static str,
    pub minimize_2: &'static str,
    pub video_off: &'static str,
    /// An asleep camera (`moon`).
    pub moon: &'static str,
    /// The clip timeline's glyphs (glyphs.json since sokkel-design 68629be, proposal c27): a
    /// track's kind (`film`, `audio-lines`, `type`), its toggles' icons (`volume-2`, `volume-x`,
    /// `lock`, `lock-open`), the playhead's knob (`playhead-knob`) and a dashed box's across and
    /// down (`dashed-across`, `dashed-down`: a title's edge, a landing). The rules' crossings are
    /// the box's own ([`BoxGlyphs::tee_top`], [`BoxGlyphs::tee_bottom`], [`BoxGlyphs::cross`]).
    pub film: &'static str,
    pub audio_lines: &'static str,
    /// `type`: a title track's kind, and before a title clip's label.
    pub title: &'static str,
    pub volume: &'static str,
    pub volume_off: &'static str,
    pub lock: &'static str,
    pub lock_open: &'static str,
    pub knob: &'static str,
    pub dashed_across: &'static str,
    pub dashed_down: &'static str,
    /// sokkel-tui's own until glyphs.json holds it (proposal c69): a phone number's glyph
    /// (`phone`).
    pub phone: &'static str,
    /// A countdown's ring in one cell by the share left, empty, a quarter, a half, three quarters
    /// and full (`ring-levels`, glyphs.json's since c71).
    pub ring_levels: [&'static str; 5],
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

impl Glyphs {
    fn read(charset: Charset) -> Glyphs {
        let file = tokens::glyphs();
        let form = match charset {
            Charset::Unicode => "unicode",
            Charset::Ascii => "ascii",
        };
        let pick = |v: &Value, name: &str| -> &'static str {
            leak(
                v.get(form)
                    .and_then(Value::as_str)
                    .unwrap_or_else(|| panic!("glyphs.json has no {form} form for {name}")),
            )
        };
        let glyph = |name: &str| pick(&file["glyphs"][name], name);
        // A glyph glyphs.json does not hold yet: sokkel-tui's own, asked for (proposal c17).
        let icon = |name: &str| pick(&file["icons"][name], name);
        let own = |unicode: &'static str, ascii: &'static str| match charset {
            Charset::Unicode => unicode,
            Charset::Ascii => ascii,
        };
        let boxed = |set: &str| {
            let b = &file["box"][set];
            let g = |k: &str| {
                leak(
                    b[k].as_str()
                        .unwrap_or_else(|| panic!("glyphs.json box {set} has no {k}")),
                )
            };
            BoxGlyphs {
                top_start: g("topStart"),
                top_end: g("topEnd"),
                bottom_start: g("bottomStart"),
                bottom_end: g("bottomEnd"),
                across: g("across"),
                down: g("down"),
                tee_start: g("teeStart"),
                tee_end: g("teeEnd"),
                tee_top: g("teeTop"),
                tee_bottom: g("teeBottom"),
                cross: g("cross"),
            }
        };
        Glyphs {
            spinner: file["glyphs"]["spinner"][form]
                .as_array()
                .expect("glyphs.json has spinner frames")
                .iter()
                .map(|f| leak(f.as_str().unwrap_or("|")))
                .collect(),
            issue_critical: icon("circle-alert"),
            issue_warning: icon("triangle-alert"),
            ellipsis: glyph("ellipsis"),
            bullet: glyph("bullet"),
            retry: icon("rotate-cw"),
            back: icon("chevron-left"),
            more: icon("ellipsis"),
            chevron: glyph("chevron-right"),
            chevron_down: glyph("chevron-down"),
            menu: icon("menu"),
            search: icon("search"),
            collapse: icon("panel-left-close"),
            expand: icon("panel-left-open"),
            panel_right: icon("panel-right"),
            close: icon("x"),
            sort_ascending: glyph("sort-ascending"),
            sort_descending: glyph("sort-descending"),
            sortable: glyph("sortable"),
            status_dot: glyph("status-dot"),
            missing: glyph("missing"),
            check: glyph("check"),
            checkbox_off: glyph("checkbox-off"),
            checkbox_on: glyph("checkbox-on"),
            checkbox_mixed: glyph("checkbox-mixed"),
            focus_mark: glyph("focus-mark"),
            rule: glyph("rule"),
            scroll_thumb: glyph("scroll-thumb"),
            scroll_track: glyph("scroll-track"),
            box_rounded: boxed("rounded"),
            box_square: boxed("square"),
            box_ascii: boxed("ascii"),
            box_heavy: match charset {
                Charset::Unicode => boxed("heavy"),
                Charset::Ascii => boxed("ascii"),
            },
            required: "*",
            edge_start: glyph("edge-start"),
            edge_end: glyph("edge-end"),
            ring_start: glyph("focus-ring-start"),
            ring_end: glyph("focus-ring-end"),
            bare_start: "[",
            bare_end: "]",
            heavy_rule: glyph("rule-heavy"),
            rule_start: glyph("rule-start"),
            external: icon("arrow-up-right"),
            copy: icon("copy"),
            dot: glyph("grid-dot"),
            spark: {
                let levels = file["glyphs"]["spark-levels"][form]
                    .as_array()
                    .unwrap_or_else(|| panic!("glyphs.json has no {form} spark-levels"));
                std::array::from_fn(|k| leak(levels[k].as_str().expect("a spark level")))
            },
            stale: glyph("stale"),
            swatch: glyph("swatch"),
            bar_levels: {
                let levels = file["glyphs"]["bar-levels"][form]
                    .as_array()
                    .unwrap_or_else(|| panic!("glyphs.json has no {form} bar-levels"));
                std::array::from_fn(|k| leak(levels[k].as_str().expect("a bar level")))
            },
            shades: {
                let levels = file["glyphs"]["shades"][form]
                    .as_array()
                    .unwrap_or_else(|| panic!("glyphs.json has no {form} shades"));
                std::array::from_fn(|k| leak(levels[k].as_str().expect("a shade")))
            },
            swatch_hollow: glyph("swatch-hollow"),
            mask: glyph("mask"),
            arrow_up: icon("arrow-up"),
            arrow_down: icon("arrow-down"),
            arrow_up_down: icon("arrow-up-down"),
            info: icon("info"),
            star: icon("star"),
            star_empty: glyph("star-empty"),
            bell: icon("bell"),
            bell_off: icon("bell-off"),
            plus: icon("plus"),
            minus: icon("minus"),
            list_filter: icon("list-filter"),
            grip: icon("grip-vertical"),
            stretch: icon("stretch-horizontal"),
            settings: icon("settings"),
            table: icon("table"),
            layout_grid: icon("layout-grid"),
            columns: icon("columns-3"),
            circle_check: icon("circle-check"),
            maximize: icon("maximize"),
            dot_hollow: match charset {
                Charset::Unicode => "○",
                Charset::Ascii => "o",
            },
            chevron_up: glyph("chevron-up"),
            clock: icon("clock"),
            react: own("\u{2368}", "+"),
            microphone: icon("mic"),
            microphone_off: own("\u{2300}", "x"),
            camera: own("\u{22A1}", "c"),
            camera_off: own("\u{22A0}", "x"),
            share: own("\u{21EA}", "^"),
            hand: own("\u{03A8}", "Y"),
            leave: own("\u{21E5}", ">"),
            stop: own("\u{25A0}", "#"),
            send: own("\u{27A4}", ">"),
            comment: own("\u{2261}", "="),
            formats: [
                "B",
                "I",
                "U",
                "S",
                own("\u{22B8}", "&"),
                "1",
                glyph("bullet"),
                "`",
                own("\u{229E}", "#"),
            ],
            text_style: "A",
            eye: icon("eye"),
            eye_off: icon("eye-off"),
            line_rise: glyph("line-rising"),
            line_fall: glyph("line-falling"),
            line_heavy_down: own("┃", "|"),
            arrows: [
                icon("arrow-up"),
                glyph("diagonal-up-right"),
                icon("arrow-right"),
                glyph("diagonal-down-right"),
                icon("arrow-down"),
                glyph("diagonal-down-left"),
                icon("arrow-left"),
                glyph("diagonal-up-left"),
            ],
            headings: [
                own("▲", "^"),
                own("◥", "/"),
                own("►", ">"),
                own("◢", "\\"),
                own("▼", "v"),
                own("◣", "/"),
                own("◄", "<"),
                own("◤", "\\"),
            ],
            vessel: own("◆", "@"),
            vehicle: own("■", "#"),
            sensor: own("⊙", "o"),
            satellite: own("⊞", "%"),
            other: own("○", "*"),
            crosshair: icon("crosshair"),
            ruler: own("⟷", "="),
            go: own("↵", ">"),
            square_dashed: icon("square-dashed"),
            circle_dashed: icon("circle-dashed"),
            play: icon("play"),
            pause: own("‖", "="),
            step_back: own("◂", "-"),
            step_forward: own("▸", "+"),
            separator: glyph("middle-dot"),
            bus: glyph("replacement-bus"),
            arrow_left: icon("arrow-left"),
            arrow_right: icon("arrow-right"),
            diagonals: [
                glyph("diagonal-up-left"),
                glyph("diagonal-up-right"),
                glyph("diagonal-down-left"),
                glyph("diagonal-down-right"),
            ],
            house: icon("house"),
            zoom_in: icon("zoom-in"),
            zoom_out: icon("zoom-out"),
            scan_eye: icon("scan-eye"),
            maximize_2: icon("maximize-2"),
            minimize_2: icon("minimize-2"),
            video_off: glyph("video-off"),
            moon: glyph("moon"),
            film: icon("film"),
            audio_lines: icon("audio-lines"),
            title: icon("type"),
            volume: icon("volume-2"),
            volume_off: icon("volume-x"),
            lock: icon("lock"),
            lock_open: icon("lock-open"),
            knob: glyph("playhead-knob"),
            dashed_across: glyph("dashed-across"),
            dashed_down: glyph("dashed-down"),
            phone: own("\u{260E}", "T"),
            ring_levels: {
                let levels = file["glyphs"]["ring-levels"][form]
                    .as_array()
                    .unwrap_or_else(|| panic!("glyphs.json has no {form} ring-levels"));
                std::array::from_fn(|k| leak(levels[k].as_str().expect("a ring level")))
            },
        }
    }
}

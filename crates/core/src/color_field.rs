//! ColorField, from sokkel-design `parts/color-field`.
//!
//! A color typed (six or three hex digits after `#`, or `rgb(r, g, b)`) or picked, kept as
//! `#rrggbb`: a field with a swatch of the color at its end that opens a picker of saturation and
//! brightness, hue and swatches.
//!
//! The spec has no `cells` note; sokkel-tui's reading (proposal c12). The field is the text
//! field's frame and control: the input, Clear (`x`) when the field is optional and holds a color,
//! and the swatch, the picker's button, a column at the control's end in the value's color (the
//! empty box glyph while there is none). The value's color is the app's data, drawn as given in the
//! terminal's depth, never a paint; in sixteen colors it has no index and takes the terminal's
//! default (`colorDepth.ansi16.appColor`). The picker is a box under the control: the area and the hue
//! cannot be drawn as gradients without mixing colors, so each is a row of words the arrows change
//! (the area's value words with a swatch of the color, the hue in degrees), then the swatches eight
//! to a row, each a column with its pad columns, which hold its ring: the value's in `foreground`,
//! keyboard focus's in `ring`. A swatch's name is said in the status line ([`ColorField::tip`]).
//!
//! With `alpha` (proposal c62) the value is `#rrggbbaa`: the input writes the hex alone and the
//! alpha's percent stands after it in `muted-foreground`, a column before Clear or the swatch; a
//! color typed with an alpha (`#rgba`, `#rrggbbaa`, `rgba()`, `rgb(r g b / a)`) sets both and one
//! typed without keeps the alpha it had. The swatch is the color whole: a checkerboard under a
//! color that lets it through would be a mix, so the percent says what the web's checkerboard
//! shows. The picker gains the alpha's row after the hue's, its words and percent with a swatch
//! of the color, the arrows a percent, PageUp and PageDown ten. `size` (xs, sm, md) is the number
//! field's: one row at each.
//!
//! The spec opens the picker with Alt+Down and takes a tenth with Shift; a terminal part answers
//! no Alt chord and a key press carries no Shift, so Down in the input opens it and PageUp and
//! PageDown step a tenth.

use crate::field_frame::{self, ButtonLook, Frame, LineEdit, LineInput};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::number_field::FieldSize;
use crate::text::{self, TextRole};
use crate::text_field::{FieldWords, Issue, RequiredMark};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// The words a color field says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorWords {
    pub unreadable: String,
    pub example: String,
    pub pick: String,
    pub clear: String,
    pub area: String,
    /// `{saturation}` and `{brightness}` written in, in percent.
    pub area_value: String,
    pub hue: String,
    pub swatches: String,
    pub alpha: String,
}

impl Default for ColorWords {
    fn default() -> ColorWords {
        ColorWords {
            unreadable: "Enter a color".into(),
            example: "Write six hex digits after #, or rgb(r, g, b).".into(),
            pick: "Choose a color".into(),
            clear: "Clear".into(),
            area: "Saturation and brightness".into(),
            area_value: "Saturation {saturation}%, brightness {brightness}%".into(),
            hue: "Hue".into(),
            swatches: "Swatches".into(),
            alpha: "Alpha".into(),
        }
    }
}

/// Which of the field's stops has focus; the picker's while it is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorFocus {
    #[default]
    None,
    Input,
    Clear,
    /// The swatch at the control's end, the picker's button.
    Swatch,
    Mark,
    /// The picker's saturation and brightness.
    Area,
    Hue,
    /// The picker's alpha, with `alpha`.
    Alpha,
    /// One of the picker's swatches, by its place.
    Swatches(usize),
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorEvent {
    Ignored,
    Moved,
    Hovered,
    Edited,
    /// The color to keep (`onValueChange`): `#rrggbb` (`#rrggbbaa` with alpha), or none once
    /// emptied.
    ValueChange(Option<String>),
    Opened,
    Closed,
    Unreadable,
    IssuesOpened,
    IssuesClosed,
}

/// A color read from `#rgb`, `#rrggbb` or `rgb(r, g, b)`.
pub fn read_color(typed: &str) -> Option<Rgba> {
    read_color_alpha(typed).and_then(|(c, alpha)| (!alpha).then_some(c))
}

/// A color read with its alpha, if it was written with one: `#rgb`, `#rgba`, `#rrggbb`,
/// `#rrggbbaa`, `rgb(r, g, b)`, `rgba(r, g, b, a)` or `rgb(r g b / a)`, the alpha a fraction or a
/// percent. Without one the alpha is whole (255) and the flag false.
pub fn read_color_alpha(typed: &str) -> Option<(Rgba, bool)> {
    let s = typed.trim().to_lowercase();
    if let Some(hex) = s.strip_prefix('#') {
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let v = |h: &str| u8::from_str_radix(h, 16).ok();
        let twice = |k: usize| v(&hex[k..k + 1].repeat(2));
        return match hex.len() {
            3 => Some((Rgba(twice(0)?, twice(1)?, twice(2)?, 255), false)),
            4 => Some((Rgba(twice(0)?, twice(1)?, twice(2)?, twice(3)?), true)),
            6 => Some((Rgba(v(&hex[0..2])?, v(&hex[2..4])?, v(&hex[4..6])?, 255), false)),
            8 => Some((
                Rgba(v(&hex[0..2])?, v(&hex[2..4])?, v(&hex[4..6])?, v(&hex[6..8])?),
                true,
            )),
            _ => None,
        };
    }
    let inner = s
        .strip_prefix("rgba(")
        .or_else(|| s.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    // `r, g, b[, a]` or `r g b[ / a]`.
    let (rgb, a) = match inner.split_once('/') {
        Some((rgb, a)) => (rgb.replace(',', " "), Some(a.trim().to_string())),
        None => {
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            match parts.len() {
                4 => (parts[..3].join(" "), Some(parts[3].to_string())),
                1 => (inner.to_string(), None),
                _ => (parts.join(" "), None),
            }
        }
    };
    let n: Vec<u8> = rgb.split_whitespace().map(|p| p.parse().ok()).collect::<Option<_>>()?;
    if n.len() != 3 {
        return None;
    }
    let alpha = match a {
        None => None,
        Some(a) => {
            let f = match a.strip_suffix('%') {
                Some(p) => p.trim().parse::<f64>().ok()? / 100.0,
                None => a.parse::<f64>().ok()?,
            };
            if !(0.0..=1.0).contains(&f) {
                return None;
            }
            Some((f * 255.0).round() as u8)
        }
    };
    Some((Rgba(n[0], n[1], n[2], alpha.unwrap_or(255)), alpha.is_some()))
}

/// A color as the value is kept: `#rrggbb`.
pub fn hex_of(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

/// A color with its alpha as the value is kept with `alpha`: `#rrggbbaa`.
pub fn hex_alpha_of(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}", c.0, c.1, c.2, c.3)
}

/// Whether two colors are one, their alphas aside: a swatch is the value's whatever its alpha.
fn same_color(a: Rgba, b: Rgba) -> bool {
    (a.0, a.1, a.2) == (b.0, b.1, b.2)
}

/// An alpha (0 to 255) as a percent.
fn percent_of(a: u8) -> u32 {
    (f64::from(a) * 100.0 / 255.0).round() as u32
}

/// A percent (0 to 100) as an alpha.
fn alpha_of(p: u32) -> u8 {
    (f64::from(p.min(100)) * 255.0 / 100.0).round() as u8
}

/// Hue (0 to 359), saturation and brightness (0 to 100) of a color.
fn hsv_of(c: Rgba) -> (u32, u32, u32) {
    let (r, g, b) = (f64::from(c.0) / 255.0, f64::from(c.1) / 255.0, f64::from(c.2) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    (
        (h.round() as u32) % 360,
        (s * 100.0).round() as u32,
        (max * 100.0).round() as u32,
    )
}

/// The color of a hue, saturation and brightness: the value the picker makes.
fn color_of(h: u32, s: u32, v: u32) -> Rgba {
    let (s, v) = (f64::from(s) / 100.0, f64::from(v) / 100.0);
    let c = v * s;
    let hp = f64::from(h % 360) / 60.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let q = |f: f64| ((f + m) * 255.0).round() as u8;
    Rgba(q(r), q(g), q(b), 255)
}

/// The focus, what is typed, the picker: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct ColorState {
    typed: Option<LineInput>,
    pub focus: ColorFocus,
    pub hover: Option<ColorFocus>,
    pub open: bool,
    pub issue_open: bool,
    hsv: (u32, u32, u32),
    /// The picker's alpha in percent, with `alpha`.
    alpha: u32,
    unreadable: bool,
    cursor_at: Option<Position>,
    control_at: Option<Rect>,
    areas: Vec<(ColorFocus, Rect)>,
}

impl ColorState {
    pub fn new() -> ColorState {
        ColorState::default()
    }

    pub fn focused(mut self, focus: ColorFocus) -> ColorState {
        self.focus = focus;
        self
    }

    pub fn set_typed(&mut self, text: impl Into<String>) {
        self.typed = Some(LineInput::new(text));
    }

    pub fn typed(&self) -> Option<&str> {
        self.typed.as_ref().map(LineInput::value)
    }

    pub fn is_unreadable(&self) -> bool {
        self.unreadable
    }

    /// The picker's hue, saturation and brightness.
    pub fn hsv(&self) -> (u32, u32, u32) {
        self.hsv
    }

    /// The picker's alpha in percent, with `alpha`.
    pub fn alpha(&self) -> u32 {
        self.alpha
    }

    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    pub fn control_area(&self) -> Option<Rect> {
        self.control_at
    }
}

/// A color field. Build it each frame with the app's value; draw it with its [`ColorState`], and
/// its picker last ([`ColorField::picker`]).
#[derive(Debug, Clone)]
pub struct ColorField<'a> {
    frame: Frame<'a>,
    value: Option<Rgba>,
    swatches: Vec<(String, Rgba)>,
    words: ColorWords,
    bare: bool,
    alpha: bool,
    size: FieldSize,
}

impl<'a> ColorField<'a> {
    /// `value` as `#rrggbb` (or `#rrggbbaa`, its alpha kept with [`ColorField::alpha`]); one that
    /// does not read is none.
    pub fn new(look: &'a Look, label: impl Into<String>, value: Option<&str>) -> ColorField<'a> {
        ColorField {
            frame: Frame::new(look, label),
            value: value.and_then(read_color_alpha).map(|(c, _)| c),
            swatches: Vec::new(),
            words: ColorWords::default(),
            bare: false,
            alpha: false,
            size: FieldSize::Md,
        }
    }

    /// The color carries its alpha (`alpha`): kept as `#rrggbbaa`, its percent after the hex, the
    /// picker's alpha row.
    pub fn alpha(mut self, on: bool) -> Self {
        self.alpha = on;
        self
    }

    /// The frame's size (`size`): one row at each, as the number field's.
    pub fn size(mut self, size: FieldSize) -> Self {
        self.size = size;
        self
    }

    pub fn field_size(&self) -> FieldSize {
        self.size
    }

    /// The color as the value is kept: `#rrggbbaa` with alpha, else `#rrggbb`.
    fn out(&self, c: Rgba) -> String {
        if self.alpha { hex_alpha_of(c) } else { hex_of(c) }
    }

    /// The alpha the value has, whole without one.
    fn value_alpha(&self) -> u8 {
        self.value.map_or(255, |c| c.3)
    }

    /// What the input reads as, its alpha kept from the value when it is written without one.
    fn read(&self, typed: &str) -> Option<Rgba> {
        if self.alpha {
            read_color_alpha(typed).map(|(c, had)| {
                if had {
                    c
                } else {
                    Rgba(c.0, c.1, c.2, self.value_alpha())
                }
            })
        } else {
            read_color(typed)
        }
    }

    /// The control alone, with no label row, description or help: for a row that names it (a
    /// schema form's inline row). sokkel-tui's reading (proposal c46), as the number field's
    /// `bare`.
    pub fn bare(mut self, on: bool) -> Self {
        self.bare = on;
        self
    }

    /// Colors to pick with one press, each with its name and `#rrggbb`.
    pub fn swatches<'s>(mut self, swatches: impl IntoIterator<Item = (&'s str, &'s str)>) -> Self {
        self.swatches = swatches
            .into_iter()
            .filter_map(|(n, c)| read_color(c).map(|c| (n.to_string(), c)))
            .collect();
        self
    }

    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.frame.description = Some(words.into());
        self
    }

    pub fn help(mut self, words: impl Into<String>) -> Self {
        self.frame.help = Some(words.into());
        self
    }

    /// Marks the label; a required field has no Clear.
    pub fn required(mut self, mark: RequiredMark) -> Self {
        self.frame.required = Some(mark);
        self
    }

    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        if let Some(e) = error {
            self.frame.issues.push(Issue::critical(e));
        }
        self
    }

    pub fn issues(mut self, issues: impl IntoIterator<Item = Issue>) -> Self {
        self.frame.issues.extend(issues);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.frame.disabled = disabled;
        self
    }

    pub fn words(mut self, words: ColorWords) -> Self {
        self.words = words;
        self
    }

    pub fn field_words(mut self, words: FieldWords) -> Self {
        self.frame.words = words;
        self
    }

    pub fn value(&self) -> Option<String> {
        self.value.map(|c| self.out(c))
    }

    fn has_clear(&self, state: &ColorState) -> bool {
        let holds = state
            .typed
            .as_ref()
            .map_or(self.value.is_some(), |t| !t.value().is_empty());
        !self.frame.disabled && self.frame.required.is_none() && holds
    }

    pub fn all_issues(&self, state: &ColorState) -> Vec<Issue> {
        let mut out = self.frame.issues.clone();
        if state.unreadable {
            out.push(Issue::critical(self.words.unreadable.clone()).detail(self.words.example.clone()));
        }
        out
    }

    /// The stops Tab makes in the field, in order; the picker's while it is open.
    pub fn stops(&self, state: &ColorState) -> Vec<ColorFocus> {
        if self.frame.disabled {
            return Vec::new();
        }
        if state.open {
            let mut out = vec![ColorFocus::Area, ColorFocus::Hue];
            if self.alpha {
                out.push(ColorFocus::Alpha);
            }
            if !self.swatches.is_empty() {
                let at = self
                    .value
                    .and_then(|v| self.swatches.iter().position(|(_, c)| same_color(*c, v)))
                    .unwrap_or(0);
                out.push(ColorFocus::Swatches(at));
            }
            return out;
        }
        let mut out = vec![ColorFocus::Input];
        if self.has_clear(state) {
            out.push(ColorFocus::Clear);
        }
        out.push(ColorFocus::Swatch);
        if !self.all_issues(state).is_empty() {
            out.push(ColorFocus::Mark);
        }
        out
    }

    pub fn height(&self, width: u16) -> u16 {
        if self.bare {
            return 1;
        }
        self.frame.head_rows(width) + 1 + self.frame.foot_rows(width)
    }

    /// The picker's area said in words: `Saturation 40%, brightness 70%`.
    pub fn area_words(&self, state: &ColorState) -> String {
        self.words
            .area_value
            .replace("{saturation}", &state.hsv.1.to_string())
            .replace("{brightness}", &state.hsv.2.to_string())
    }

    pub fn tip(&self, state: &ColorState) -> Option<String> {
        match state.focus {
            ColorFocus::None => None,
            ColorFocus::Clear => Some(self.words.clear.clone()),
            ColorFocus::Swatch => Some(self.words.pick.clone()),
            ColorFocus::Area => Some(format!("{}, {}", self.words.area, self.area_words(state))),
            ColorFocus::Hue => Some(format!("{} {}", self.words.hue, state.hsv.0)),
            ColorFocus::Alpha => Some(format!("{} {}%", self.words.alpha, state.alpha)),
            ColorFocus::Swatches(k) => self
                .swatches
                .get(k)
                .map(|(n, c)| format!("{}, {n} {}", self.words.swatches, hex_of(*c))),
            _ => self.frame.said(&self.all_issues(state)),
        }
    }

    /// What the input shows: what is typed, else the value's hex alone (its alpha stands after it).
    pub fn shown(&self, state: &ColorState) -> String {
        match &state.typed {
            Some(t) => t.value().to_string(),
            None => self.value.map_or(String::new(), hex_of),
        }
    }

    /// Read what is typed, as on leaving the field or Enter.
    pub fn leave(&self, state: &mut ColorState) -> ColorEvent {
        let Some(typed) = state.typed.as_ref().map(|t| t.value().to_string()) else {
            return ColorEvent::Ignored;
        };
        if typed.trim().is_empty() {
            state.typed = None;
            state.unreadable = false;
            return if self.value.is_some() {
                ColorEvent::ValueChange(None)
            } else {
                ColorEvent::Ignored
            };
        }
        match self.read(&typed) {
            Some(c) => {
                state.typed = None;
                state.unreadable = false;
                ColorEvent::ValueChange(Some(self.out(c)))
            }
            None => {
                state.unreadable = true;
                ColorEvent::Unreadable
            }
        }
    }

    fn open(&self, state: &mut ColorState) -> ColorEvent {
        state.open = true;
        state.hsv = self.value.map_or((0, 0, 100), hsv_of);
        state.alpha = percent_of(self.value_alpha());
        state.focus = ColorFocus::Area;
        ColorEvent::Opened
    }

    fn close(state: &mut ColorState) -> ColorEvent {
        state.open = false;
        state.focus = ColorFocus::Swatch;
        ColorEvent::Closed
    }

    pub fn handle(&self, state: &mut ColorState, key: KeyPress) -> ColorEvent {
        if self.frame.disabled || key.alt || key.ctrl {
            return ColorEvent::Ignored;
        }
        if state.issue_open && key.is(Key::Escape) {
            state.issue_open = false;
            return ColorEvent::IssuesClosed;
        }
        if state.open && key.is(Key::Escape) {
            return Self::close(state);
        }
        let stops = self.stops(state);
        let at = stops.iter().position(|&s| {
            s == state.focus || matches!((s, state.focus), (ColorFocus::Swatches(_), ColorFocus::Swatches(_)))
        });
        match key.key {
            Key::Tab => {
                return match at {
                    Some(k) if k + 1 < stops.len() => {
                        state.focus = stops[k + 1];
                        ColorEvent::Moved
                    }
                    // Tab stays in the open picker.
                    _ if state.open => {
                        state.focus = stops[0];
                        ColorEvent::Moved
                    }
                    _ => ColorEvent::Ignored,
                };
            }
            Key::BackTab => {
                return match at {
                    Some(k) if k > 0 => {
                        state.focus = stops[k - 1];
                        ColorEvent::Moved
                    }
                    _ if state.open => {
                        state.focus = stops[stops.len() - 1];
                        ColorEvent::Moved
                    }
                    _ => ColorEvent::Ignored,
                };
            }
            _ => {}
        }
        let (h, s, v) = state.hsv;
        let step = |n: u32, by: i32, top: u32| (n as i32 + by).clamp(0, top as i32) as u32;
        let alpha = state.alpha;
        let made = |hsv: (u32, u32, u32), alpha: u32| {
            let c = color_of(hsv.0, hsv.1, hsv.2);
            self.out(Rgba(c.0, c.1, c.2, alpha_of(alpha)))
        };
        let change = |state: &mut ColorState, hsv: (u32, u32, u32)| {
            state.hsv = hsv;
            ColorEvent::ValueChange(Some(made(hsv, state.alpha)))
        };
        // The alpha alone changing keeps the value's color exact, which hue, saturation and
        // brightness in whole numbers would round.
        let value = self.value;
        let change_alpha = |state: &mut ColorState, by: i32| {
            state.alpha = (alpha as i32 + by).clamp(0, 100) as u32;
            let a = alpha_of(state.alpha);
            ColorEvent::ValueChange(Some(match value.filter(|v| hsv_of(*v) == state.hsv) {
                Some(v) => self.out(Rgba(v.0, v.1, v.2, a)),
                None => made(state.hsv, state.alpha),
            }))
        };
        match state.focus {
            ColorFocus::Input => match key.key {
                Key::Enter => self.leave(state),
                Key::Down => self.open(state),
                _ => {
                    let shown = self.shown(state);
                    let input = state.typed.get_or_insert_with(|| LineInput::new(shown));
                    match input.key(key, true) {
                        LineEdit::Edited => {
                            state.unreadable = false;
                            ColorEvent::Edited
                        }
                        LineEdit::Moved => ColorEvent::Moved,
                        LineEdit::Ignored => ColorEvent::Ignored,
                    }
                }
            },
            ColorFocus::Area => match key.key {
                Key::Left => change(state, (h, step(s, -1, 100), v)),
                Key::Right => change(state, (h, step(s, 1, 100), v)),
                Key::Up => change(state, (h, s, step(v, 1, 100))),
                Key::Down => change(state, (h, s, step(v, -1, 100))),
                Key::PageUp => change(state, (h, s, step(v, 10, 100))),
                Key::PageDown => change(state, (h, s, step(v, -10, 100))),
                _ => ColorEvent::Ignored,
            },
            ColorFocus::Hue => match key.key {
                Key::Left | Key::Down => change(state, ((h + 359) % 360, s, v)),
                Key::Right | Key::Up => change(state, ((h + 1) % 360, s, v)),
                Key::PageDown => change(state, ((h + 350) % 360, s, v)),
                Key::PageUp => change(state, ((h + 10) % 360, s, v)),
                _ => ColorEvent::Ignored,
            },
            ColorFocus::Alpha => match key.key {
                Key::Left | Key::Down => change_alpha(state, -1),
                Key::Right | Key::Up => change_alpha(state, 1),
                Key::PageDown => change_alpha(state, -10),
                Key::PageUp => change_alpha(state, 10),
                _ => ColorEvent::Ignored,
            },
            ColorFocus::Swatches(k) => {
                let n = self.swatches.len();
                let to = match key.key {
                    Key::Left => k.saturating_sub(1),
                    Key::Right => (k + 1).min(n.saturating_sub(1)),
                    Key::Up => k.saturating_sub(8),
                    Key::Down => (k + 8).min(n.saturating_sub(1)),
                    _ if key.is_press() => return self.choose(state, k),
                    _ => return ColorEvent::Ignored,
                };
                state.focus = ColorFocus::Swatches(to);
                ColorEvent::Moved
            }
            focus if key.is_press() => self.press(state, focus),
            _ => ColorEvent::Ignored,
        }
    }

    fn choose(&self, state: &mut ColorState, k: usize) -> ColorEvent {
        let Some((_, c)) = self.swatches.get(k) else {
            return ColorEvent::Ignored;
        };
        state.typed = None;
        state.unreadable = false;
        state.hsv = hsv_of(*c);
        Self::close(state);
        // A swatch is `#rrggbb`: the alpha the value had stays.
        ColorEvent::ValueChange(Some(self.out(Rgba(c.0, c.1, c.2, self.value_alpha()))))
    }

    fn press(&self, state: &mut ColorState, on: ColorFocus) -> ColorEvent {
        match on {
            ColorFocus::Clear if self.has_clear(state) => {
                state.typed = None;
                state.unreadable = false;
                state.focus = ColorFocus::Input;
                ColorEvent::ValueChange(None)
            }
            ColorFocus::Swatch => self.open(state),
            ColorFocus::Swatches(k) => self.choose(state, k),
            ColorFocus::Mark => {
                state.issue_open = !state.issue_open;
                if state.issue_open {
                    ColorEvent::IssuesOpened
                } else {
                    ColorEvent::IssuesClosed
                }
            }
            _ => ColorEvent::Ignored,
        }
    }

    pub fn paste(&self, state: &mut ColorState, text: &str) -> ColorEvent {
        if self.frame.disabled || state.focus != ColorFocus::Input {
            return ColorEvent::Ignored;
        }
        let shown = self.shown(state);
        let input = state.typed.get_or_insert_with(|| LineInput::new(shown));
        if input.paste(text) {
            state.unreadable = false;
            ColorEvent::Edited
        } else {
            ColorEvent::Ignored
        }
    }

    /// A pointer event: a press on a swatch picks it, on the swatch button opens the picker, on
    /// Clear empties the field; a press outside the open picker closes it.
    pub fn pointer(&self, state: &mut ColorState, window: Rect, p: Pointer) -> ColorEvent {
        if self.frame.disabled {
            return ColorEvent::Ignored;
        }
        let picker_area = self.picker(state).map(|pk| pk.area(window));
        let under = state.areas.iter().find(|(_, r)| r.contains(p.at)).map(|&(s, _)| s);
        match p.kind {
            PointerKind::Move if under != state.hover => {
                state.hover = under;
                ColorEvent::Hovered
            }
            PointerKind::Press => match under {
                Some(s @ (ColorFocus::Area | ColorFocus::Hue)) => {
                    state.focus = s;
                    ColorEvent::Moved
                }
                Some(ColorFocus::Input) => {
                    state.focus = ColorFocus::Input;
                    ColorEvent::Moved
                }
                Some(s) => {
                    state.focus = s;
                    self.press(state, s)
                }
                None if picker_area.is_some_and(|a| !a.contains(p.at)) => Self::close(state),
                None => ColorEvent::Ignored,
            },
            _ => ColorEvent::Ignored,
        }
    }

    /// The picker, while it is open: draw it after everything else.
    pub fn picker<'f>(&'f self, state: &ColorState) -> Option<ColorPicker<'f, 'a>> {
        let anchor = state.control_at?;
        state.open.then_some(ColorPicker {
            field: self,
            anchor,
            hsv: state.hsv,
            alpha: self.alpha.then_some(state.alpha),
            focus: state.focus,
        })
    }

    /// Where the picker put its stops, for the pointer: call after drawing it.
    pub fn place_picker(&self, state: &mut ColorState, window: Rect) {
        state.areas.retain(|(s, _)| {
            !matches!(
                s,
                ColorFocus::Area | ColorFocus::Hue | ColorFocus::Alpha | ColorFocus::Swatches(_)
            )
        });
        if let Some(pk) = self.picker(state) {
            state.areas.extend(pk.stops(window));
        }
    }
}

impl StatefulWidget for &ColorField<'_> {
    type State = ColorState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut ColorState) {
        let area = area.intersection(buf.area);
        state.areas.clear();
        state.cursor_at = None;
        state.control_at = None;
        if area.width < 8 || area.height == 0 {
            return;
        }
        let frame = &self.frame;
        let look = frame.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let y = if self.bare { area.y } else { frame.draw_head(buf, area) };
        if y >= area.bottom() {
            return;
        }
        let issues = self.all_issues(state);
        let worst = Frame::worst_of(&issues);
        let focus = state.focus == ColorFocus::Input && !frame.disabled;
        let st = field_frame::control_state(frame.disabled, worst, focus);
        let c = field_frame::control_colors(look, "text-field", "control", st);
        let row = Rect::new(area.x, y, area.width, 1);
        state.control_at = Some(row);
        let base = field_frame::draw_control(look, buf, row, c);
        let body = TextRole::Body.style(look).patch(base);
        let mut end = row.right() - 1;
        if let Some(w) = worst {
            let r = field_frame::draw_mark(look, buf, row, w, c.ground, state.focus == ColorFocus::Mark);
            state.areas.push((ColorFocus::Mark, r));
            end = r.x;
        }

        // The swatch: the picker's button, in the value's color; the empty box while there is none.
        let sx = end - 1;
        let shown_color = state.typed.as_ref().and_then(|t| self.read(t.value())).or(self.value);
        // The value is the app's color: no index in sixteen colors (`colorDepth.ansi16.appColor`).
        let (glyph, ink) = match shown_color {
            Some(col) => (glyphs.swatch, look.app_ink(col)),
            None => (glyphs.checkbox_off, t(look.color("muted-foreground"))),
        };
        buf[(sx, y)].set_symbol(glyph).set_style(base.fg(ink));
        if state.focus == ColorFocus::Swatch && !frame.disabled {
            let ring = look.color("ring");
            if look.depth() == Depth::None {
                buf[(sx, y)].modifier.insert(Modifier::REVERSED);
            } else {
                let rs = base.fg(t(ring));
                buf[(sx - 1, y)].set_symbol(glyphs.edge_end).set_style(rs);
                buf[(sx + 1, y)].set_symbol(glyphs.edge_start).set_style(rs);
            }
        }
        state.areas.push((ColorFocus::Swatch, Rect::new(sx, y, 1, 1)));
        end = sx - 1;
        if self.has_clear(state) {
            let x = end - 1;
            let look_of = if state.focus == ColorFocus::Clear {
                ButtonLook::Focus
            } else if state.hover == Some(ColorFocus::Clear) {
                ButtonLook::Hover
            } else {
                ButtonLook::Rest
            };
            field_frame::draw_frame_button(
                look,
                buf,
                x,
                y,
                glyphs.close,
                |s| format!("date-field.base.{s}.clear"),
                c.ground,
                look_of,
            );
            state.areas.push((ColorFocus::Clear, Rect::new(x, y, 1, 1)));
            end = x - 1;
        }
        // With alpha, its percent after the hex, a column before Clear or the swatch.
        if self.alpha
            && let Some(col) = shown_color
        {
            let pct = format!("{}%", percent_of(col.3));
            let w = text::width(&pct) as u16;
            if end > row.x + w + 4 {
                let x = end - w;
                buf.set_string(x, y, &pct, body.fg(t(c.quiet)));
                end = x - 1;
            }
        }
        let start = row.x + 1;
        let room = end.saturating_sub(start) as usize;
        state
            .areas
            .push((ColorFocus::Input, Rect::new(start, y, room as u16, 1)));
        let shown = self.shown(state);
        if shown.is_empty() {
            buf.set_stringn(start, y, "#rrggbb", room, body.fg(t(c.quiet)));
        }
        let mut input = state.typed.clone().unwrap_or_else(|| LineInput::new(shown));
        let at = input.draw(buf, start, y, room, body.fg(t(c.ink)), None);
        if state.typed.is_some() {
            state.typed = Some(input);
        }
        if focus {
            state.cursor_at = Some(at);
        }
        if !self.bare {
            frame.draw_foot(buf, area, y + 1);
        }
    }
}

/// The open picker: a box under the control. Drawn last, over what lies below.
#[derive(Debug, Clone)]
pub struct ColorPicker<'f, 'a> {
    field: &'f ColorField<'a>,
    anchor: Rect,
    hsv: (u32, u32, u32),
    /// The alpha in percent, with `alpha`.
    alpha: Option<u32>,
    focus: ColorFocus,
}

/// Columns inside the picker's edge: eight swatches of three, a pad each side (224 px is 27).
const PICKER_INNER: u16 = 8 * 3 + 2;

impl ColorPicker<'_, '_> {
    fn swatch_rows(&self) -> u16 {
        self.field.swatches.len().div_ceil(8) as u16
    }

    /// The rows of words: the area, the hue and with alpha its row.
    fn word_rows(&self) -> u16 {
        2 + u16::from(self.alpha.is_some())
    }

    pub fn area(&self, window: Rect) -> Rect {
        let rows = self.word_rows()
            + if self.swatch_rows() > 0 {
                1 + self.swatch_rows()
            } else {
                0
            };
        // At least the swatches' 224 px; wider, up to the control's width, so the area's words fit.
        let words = self
            .field
            .words
            .area_value
            .replace("{saturation}", "100")
            .replace("{brightness}", "100");
        let need = (text::width(&words) as u16 + 4).max(PICKER_INNER);
        let w = need.min(self.anchor.width.saturating_sub(2)).max(PICKER_INNER) + 2;
        field_frame::place_under(self.anchor, window, w, rows + 2)
    }

    fn inner(&self, window: Rect) -> Rect {
        let a = self.area(window);
        Rect::new(a.x + 1, a.y + 1, a.width.saturating_sub(2), a.height.saturating_sub(2))
    }

    /// Where each of its stops stands.
    pub fn stops(&self, window: Rect) -> Vec<(ColorFocus, Rect)> {
        let inner = self.inner(window);
        let mut out = vec![
            (ColorFocus::Area, Rect::new(inner.x, inner.y, inner.width, 1)),
            (ColorFocus::Hue, Rect::new(inner.x, inner.y + 1, inner.width, 1)),
        ];
        if self.alpha.is_some() {
            out.push((ColorFocus::Alpha, Rect::new(inner.x, inner.y + 2, inner.width, 1)));
        }
        let top = inner.y + self.word_rows() + 1;
        for k in 0..self.field.swatches.len() {
            let (r, col) = ((k / 8) as u16, (k % 8) as u16);
            out.push((ColorFocus::Swatches(k), Rect::new(inner.x + 1 + col * 3, top + r, 3, 1)));
        }
        out
    }
}

impl Widget for ColorPicker<'_, '_> {
    fn render(self, window: Rect, buf: &mut Buffer) {
        let window = window.intersection(buf.area);
        let area = self.area(window).intersection(window);
        if area.width < PICKER_INNER || area.height < 4 {
            return;
        }
        let field = self.field;
        let look = field.frame.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let ground = look.color("popover");
        let ink = look.color("popover-foreground");
        let quiet = look.color("muted-foreground");
        let inner = field_frame::draw_box(look, buf, area, ground, look.color("border"), "radius-surface");
        let base = Style::new().bg(t(ground));
        let ring = look
            .ring("color-field.base.focus.area", "ring")
            .unwrap_or_else(|| look.color("ring"));
        let room = inner.width.saturating_sub(2) as usize;
        let (h, s, v) = self.hsv;
        let now = color_of(h, s, v);
        let line = |buf: &mut Buffer, y: u16, focus: bool, lead: Option<Rgba>, words: String| {
            let mut x = inner.x + 1;
            if let Some(c) = lead {
                buf.set_string(x, y, glyphs.swatch, base.fg(look.app_ink(c)));
                x += 2;
            }
            let mut st = TextRole::Body.style(look).patch(base).fg(t(ink));
            if focus && bare {
                st = st.add_modifier(Modifier::REVERSED);
            }
            let r = room.saturating_sub((x - inner.x - 1) as usize);
            buf.set_stringn(x, y, text::truncate(&words, r, glyphs.ellipsis), r, st);
            if focus && !bare {
                buf[(inner.x, y)]
                    .set_symbol(glyphs.focus_mark)
                    .set_style(base.fg(t(ring)));
            }
        };
        let area_words = field
            .words
            .area_value
            .replace("{saturation}", &s.to_string())
            .replace("{brightness}", &v.to_string());
        line(buf, inner.y, self.focus == ColorFocus::Area, Some(now), area_words);
        line(
            buf,
            inner.y + 1,
            self.focus == ColorFocus::Hue,
            Some(color_of(h, 100, 100)),
            format!("{} {h}", field.words.hue),
        );
        if let Some(a) = self.alpha {
            line(
                buf,
                inner.y + 2,
                self.focus == ColorFocus::Alpha,
                Some(now),
                format!("{} {a}%", field.words.alpha),
            );
        }
        if field.swatches.is_empty() {
            return;
        }
        let head = inner.y + self.word_rows();
        if head < inner.bottom() {
            buf.set_stringn(
                inner.x + 1,
                head,
                &field.words.swatches,
                room,
                TextRole::Help.style(look).patch(base).fg(t(quiet)),
            );
        }
        let fg = look.color("foreground");
        for (k, (_, c)) in field.swatches.iter().enumerate() {
            let (r, col) = ((k / 8) as u16, (k % 8) as u16);
            let (x, y) = (inner.x + 1 + col * 3, head + 1 + r);
            if y >= inner.bottom() {
                break;
            }
            buf.set_string(x + 1, y, glyphs.swatch, base.fg(look.app_ink(*c)));
            let focused = self.focus == ColorFocus::Swatches(k);
            let is_value = field.value.is_some_and(|v| same_color(v, *c));
            if focused || is_value {
                let rc = if focused { ring } else { fg };
                let rs = if bare { base } else { base.fg(t(rc)) };
                buf[(x, y)].set_symbol(glyphs.ring_start).set_style(rs);
                buf[(x + 2, y)].set_symbol(glyphs.ring_end).set_style(rs);
            }
        }
    }
}

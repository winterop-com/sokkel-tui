//! CallBar, from sokkel-design `parts/call-bar`.
//!
//! The controls of a call, as a round bar floating over the call's picture or a strip docked across
//! its foot: the microphone and the camera, each a toggle with a chevron opening the app's lists of
//! devices; sharing the screen; reactions, which open the reaction bar ([`crate::ReactionBar`]) in
//! the bar's own surface over its controls; raising a hand; more, the app's rows; and Leave. A
//! control is offered only when the app gives it, and one menu is open at a time.
//!
//! In cells (sokkel-tui's reading, proposal c16; the spec has no `cells` note yet):
//! - A control is three columns, its glyph padded a column each side, on `muted`: the
//!   microphone's and the camera's are sokkel-tui's own glyphs until glyphs.json holds them. The
//!   devices chevron (24 px) is three columns too, joined to its toggle with no gap. Controls stand
//!   a column apart (8 px). Leave is the critical pill of its glyph and Leave in the action role,
//!   padded a column; in a narrow room the glyph alone, three columns.
//! - Floating, the bar is a box on the popup's look (`popover` in `border-strong`, rounded), its
//!   6 px pad a column across and no row, centered in its room: three rows, four with the tray.
//!   Docked, a `border` rule row across the room's top over the controls on `background`, the
//!   12 px pad a column; the paints are their `flatOn.background` forms there.
//! - The room is the bar's own width: under 576 px (69 columns) share and raise hand move into
//!   more as check rows; under 416 px (50 columns) the device lists follow as submenus and Leave is
//!   its glyph alone.
//! - Pressed (sharing, a hand raised, the tray open) is the pressed wash in `primary-ink` with its
//!   60 percent ring as the edge glyphs in the pad cells; off (muted, camera off) the critical wash
//!   in `critical-ink`, the toggle and its chevron alike, the glyph struck. Keyboard focus is the
//!   ring in the cell beside each end (a joined half takes it in its own pad cells, its neighbor
//!   touching it); without color, reverse video. In sixteen colors a wash whose index is its ink's
//!   is left out, the ink and the edge carrying it.
//! - The menus are [`crate::DropdownMenu`]s over the bar (its 12 px clear of it is the bar's edge
//!   row); the tray is the reaction bar unframed, a row of its own over the controls.
//!
//! Keys (the spec's `keyboard`): Left and Right move along the controls, each chevron included,
//! stopping at the ends; Enter or Space presses; with [`CallBar::shortcuts`] Ctrl+D mutes or
//! unmutes and Ctrl+E turns the camera off or on, in a text input too ([`CallBar::shortcut`]);
//! Escape closes the open menu or the tray, focus back on the control that opened it. A focused
//! control's name, and its key, is said in the status line ([`CallBar::tip`]).

use crate::chat::{self, Face, Ring};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::menu::{DropdownMenu, MenuEvent, MenuState};
use crate::popup::{Item, PopupRow};
use crate::reaction_bar::{ReactionBar, ReactionEvent, ReactionState};
use crate::shortcuts::{Binding, Keys, ShortcutWords};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Block, Borders, Clear, StatefulWidget, Widget};

/// The room below which share and raise hand move into more (`layout.midRoom`, 576 px).
const MID_ROOM_PX: f64 = 576.0;
/// The room below which the device lists follow (`layout.narrowRoom`, 416 px).
const NARROW_ROOM_PX: f64 = 416.0;
/// A control's columns.
const CONTROL_COLS: u16 = 3;

/// One device in a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub label: String,
}

impl Device {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Device {
        Device {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// A list of devices under its heading (`CallDeviceList`: the microphones, the speakers), the
/// chosen one checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceList {
    pub id: String,
    pub label: String,
    pub devices: Vec<Device>,
    pub selected: Option<String>,
}

impl DeviceList {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        devices: impl IntoIterator<Item = Device>,
    ) -> DeviceList {
        DeviceList {
            id: id.into(),
            label: label.into(),
            devices: devices.into_iter().collect(),
            selected: None,
        }
    }

    pub fn selected(mut self, id: impl Into<String>) -> Self {
        self.selected = Some(id.into());
        self
    }
}

/// One of the app's rows in more (`CallBarItem`): a check row while it toggles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallBarItem {
    pub id: String,
    pub label: String,
    pub icon: Option<String>,
    pub checked: Option<bool>,
    pub disabled: bool,
}

impl CallBarItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> CallBarItem {
        CallBarItem {
            id: id.into(),
            label: label.into(),
            icon: None,
            checked: None,
            disabled: false,
        }
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Where the bar stands (`placement`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CallPlacement {
    /// A round bar on the popup's look over the call's picture.
    #[default]
    Floating,
    /// A strip across its foot on the background.
    Docked,
}

/// The bar's menus, one open at a time (`openMenu`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallMenu {
    Microphone,
    Camera,
    Reactions,
    More,
}

/// One control of the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallControl {
    Microphone,
    MicrophoneDevices,
    Camera,
    CameraDevices,
    Share,
    Reactions,
    Hand,
    More,
    Leave,
}

/// Which device lists a choice was made in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    Microphone,
    Camera,
}

/// The bar's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallBarWords {
    pub label: String,
    pub mute: String,
    pub unmute: String,
    pub microphone_devices: String,
    pub camera_off: String,
    pub camera_on: String,
    pub camera_devices: String,
    pub microphone: String,
    pub camera: String,
    pub share: String,
    pub reactions: String,
    pub raise_hand: String,
    pub more: String,
    pub leave: String,
    pub shortcut_group: String,
    pub shortcut_microphone: String,
    pub shortcut_camera: String,
    pub keys: ShortcutWords,
}

impl Default for CallBarWords {
    fn default() -> CallBarWords {
        CallBarWords {
            label: "Call controls".into(),
            mute: "Mute".into(),
            unmute: "Unmute".into(),
            microphone_devices: "Microphone settings".into(),
            camera_off: "Turn off camera".into(),
            camera_on: "Turn on camera".into(),
            camera_devices: "Camera settings".into(),
            microphone: "Microphone".into(),
            camera: "Camera".into(),
            share: "Share screen".into(),
            reactions: "Reactions".into(),
            raise_hand: "Raise hand".into(),
            more: "More options".into(),
            leave: "Leave".into(),
            shortcut_group: "Call".into(),
            shortcut_microphone: "Mute or unmute".into(),
            shortcut_camera: "Turn the camera on or off".into(),
            keys: ShortcutWords::default(),
        }
    }
}

/// What a key or the pointer did to the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallEvent {
    Ignored,
    Moved,
    /// The microphone pressed (`onMutedChange`): the state it asks for.
    Muted(bool),
    /// The camera pressed (`onCameraOffChange`).
    CameraOff(bool),
    /// Share pressed (`onSharingChange`).
    Sharing(bool),
    /// Raise hand pressed (`onHandRaisedChange`).
    HandRaised(bool),
    /// A device chosen: in which lists, the list's id and the device's.
    Device {
        kind: DeviceKind,
        list: String,
        device: String,
    },
    /// One of the app's rows in more, by its id.
    Item(String),
    /// A reaction given from the tray (`onReact`).
    React {
        emoji: String,
        name: String,
    },
    /// A menu or the tray opened (`onOpenMenuChange`).
    Opened(CallMenu),
    /// The open menu or the tray closed: focus back on its control.
    Closed,
    /// Leave pressed (`onLeave`).
    Leave,
}

/// What a shortcut of the bar does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallShortcut {
    Microphone,
    Camera,
}

/// The bar's state, kept by the app between frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallBarState {
    pub focus: CallControl,
    /// The menu or the tray open (`openMenu`).
    pub open: Option<CallMenu>,
    pub menu: MenuState,
    /// The tray's reaction bar.
    pub tray: ReactionState,
    pub hover: Option<CallControl>,
    /// Focus was reached by the keyboard: the ring shows.
    pub keyboard: bool,
    controls: Vec<(CallControl, Rect)>,
    bar: Rect,
    tray_row: Rect,
}

impl Default for CallBarState {
    fn default() -> CallBarState {
        CallBarState {
            focus: CallControl::Microphone,
            open: None,
            menu: MenuState::default(),
            tray: ReactionState::default(),
            hover: None,
            keyboard: false,
            controls: Vec::new(),
            bar: Rect::default(),
            tray_row: Rect::default(),
        }
    }
}

impl CallBarState {
    /// Where each control was last drawn.
    pub fn controls(&self) -> &[(CallControl, Rect)] {
        &self.controls
    }

    /// Where the bar's surface was last drawn.
    pub fn bar(&self) -> Rect {
        self.bar
    }
}

/// What a row of an open menu stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum MenuRow {
    Device(DeviceKind, String, String),
    Share,
    Hand,
    Item(String),
    Other,
}

/// How much room the bar has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Room {
    Narrow,
    Mid,
    Wide,
}

/// A call's controls. Build it each frame; draw it with its [`CallBarState`], and the open menu
/// over everything with [`CallBar::render_menu`].
#[derive(Debug, Clone)]
pub struct CallBar<'a> {
    look: &'a Look,
    muted: Option<bool>,
    camera_off: Option<bool>,
    microphones: Vec<DeviceList>,
    cameras: Vec<DeviceList>,
    sharing: Option<bool>,
    hand: Option<bool>,
    reactions: Option<ReactionBar<'a>>,
    more: Vec<CallBarItem>,
    leave: bool,
    placement: CallPlacement,
    shortcuts: bool,
    focused: bool,
    words: CallBarWords,
}

impl<'a> CallBar<'a> {
    /// The same bar drawn in `look`: the call stage draws its bar in the dark scheme.
    pub(crate) fn wearing<'b>(&self, look: &'b Look) -> CallBar<'b> {
        CallBar {
            look,
            muted: self.muted,
            camera_off: self.camera_off,
            microphones: self.microphones.clone(),
            cameras: self.cameras.clone(),
            sharing: self.sharing,
            hand: self.hand,
            reactions: self.reactions.as_ref().map(|r| r.wearing(look)),
            more: self.more.clone(),
            leave: self.leave,
            placement: self.placement,
            shortcuts: self.shortcuts,
            focused: self.focused,
            words: self.words.clone(),
        }
    }

    pub fn new(look: &'a Look) -> CallBar<'a> {
        CallBar {
            look,
            muted: None,
            camera_off: None,
            microphones: Vec::new(),
            cameras: Vec::new(),
            sharing: None,
            hand: None,
            reactions: None,
            more: Vec::new(),
            leave: false,
            placement: CallPlacement::Floating,
            shortcuts: false,
            focused: false,
            words: CallBarWords::default(),
        }
    }

    /// Offers the microphone (`onMutedChange`), muted or not.
    pub fn microphone(mut self, muted: bool) -> Self {
        self.muted = Some(muted);
        self
    }

    /// The microphone's device lists, from the chevron beside it.
    pub fn microphones(mut self, lists: impl IntoIterator<Item = DeviceList>) -> Self {
        self.microphones = lists.into_iter().collect();
        self
    }

    /// Offers the camera (`onCameraOffChange`), off or not.
    pub fn camera(mut self, off: bool) -> Self {
        self.camera_off = Some(off);
        self
    }

    pub fn cameras(mut self, lists: impl IntoIterator<Item = DeviceList>) -> Self {
        self.cameras = lists.into_iter().collect();
        self
    }

    /// Offers share (`onSharingChange`), sharing or not.
    pub fn share(mut self, sharing: bool) -> Self {
        self.sharing = Some(sharing);
        self
    }

    /// Offers raise hand (`onHandRaisedChange`), raised or not.
    pub fn hand(mut self, raised: bool) -> Self {
        self.hand = Some(raised);
        self
    }

    /// Offers the reactions toggle (`onReact`), its tray this bar.
    pub fn reactions(mut self, bar: ReactionBar<'a>) -> Self {
        self.reactions = Some(bar.framed(false).focused(true));
        self
    }

    /// The app's rows in more.
    pub fn more(mut self, items: impl IntoIterator<Item = CallBarItem>) -> Self {
        self.more = items.into_iter().collect();
        self
    }

    /// Offers Leave (`onLeave`).
    pub fn leave(mut self, on: bool) -> Self {
        self.leave = on;
        self
    }

    pub fn placement(mut self, placement: CallPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Binds Ctrl+D and Ctrl+E (`shortcuts`): the microphone's and the camera's keys.
    pub fn shortcuts(mut self, on: bool) -> Self {
        self.shortcuts = on;
        self
    }

    /// Keyboard focus is in the bar.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn words(mut self, words: CallBarWords) -> Self {
        self.words = words;
        self
    }

    fn room(width: u16) -> Room {
        let px = width as f64 * crate::cells::PX_PER_COL;
        if px < NARROW_ROOM_PX {
            Room::Narrow
        } else if px < MID_ROOM_PX {
            Room::Mid
        } else {
            Room::Wide
        }
    }

    /// The controls in a room `width` columns wide, in their order.
    fn layout(&self, width: u16) -> Vec<CallControl> {
        let room = Self::room(width);
        let mut c = Vec::new();
        if self.muted.is_some() {
            c.push(CallControl::Microphone);
            if !self.microphones.is_empty() && room != Room::Narrow {
                c.push(CallControl::MicrophoneDevices);
            }
        }
        if self.camera_off.is_some() {
            c.push(CallControl::Camera);
            if !self.cameras.is_empty() && room != Room::Narrow {
                c.push(CallControl::CameraDevices);
            }
        }
        if self.sharing.is_some() && room == Room::Wide {
            c.push(CallControl::Share);
        }
        if self.reactions.is_some() {
            c.push(CallControl::Reactions);
        }
        if self.hand.is_some() && room == Room::Wide {
            c.push(CallControl::Hand);
        }
        if !self.more_rows(width).0.is_empty() {
            c.push(CallControl::More);
        }
        if self.leave {
            c.push(CallControl::Leave);
        }
        c
    }

    /// A control's columns in a room `width` wide.
    fn control_width(&self, c: CallControl, width: u16) -> u16 {
        match c {
            CallControl::Leave if Self::room(width) == Room::Wide => {
                (text::width(&self.words.leave) + text::width(self.look.glyphs().leave) + 3) as u16
            }
            _ => CONTROL_COLS,
        }
    }

    /// Whether a control touches the one after it: a toggle and its chevron.
    fn joined(c: CallControl, next: Option<CallControl>) -> bool {
        matches!(
            (c, next),
            (CallControl::Microphone, Some(CallControl::MicrophoneDevices))
                | (CallControl::Camera, Some(CallControl::CameraDevices))
        )
    }

    /// The controls' row's columns in a room `width` wide.
    fn row_width(&self, width: u16) -> u16 {
        let cs = self.layout(width);
        let mut w = 0;
        for (k, &c) in cs.iter().enumerate() {
            w += self.control_width(c, width);
            if k + 1 < cs.len() && !Self::joined(c, cs.get(k + 1).copied()) {
                w += 1;
            }
        }
        w
    }

    /// Its rows: floating, the box's three; docked, the rule and the row; and the tray's row
    /// while it is open.
    pub fn height(&self, state: &CallBarState) -> u16 {
        let tray = u16::from(state.open == Some(CallMenu::Reactions) && self.reactions.is_some());
        match self.placement {
            CallPlacement::Floating => 3 + tray,
            CallPlacement::Docked => 2 + tray,
        }
    }

    /// A control's name: what its tooltip says.
    pub fn name(&self, c: CallControl) -> String {
        let w = &self.words;
        match c {
            CallControl::Microphone if self.muted == Some(true) => w.unmute.clone(),
            CallControl::Microphone => w.mute.clone(),
            CallControl::MicrophoneDevices => w.microphone_devices.clone(),
            CallControl::Camera if self.camera_off == Some(true) => w.camera_on.clone(),
            CallControl::Camera => w.camera_off.clone(),
            CallControl::CameraDevices => w.camera_devices.clone(),
            CallControl::Share => w.share.clone(),
            CallControl::Reactions => w.reactions.clone(),
            CallControl::Hand => w.raise_hand.clone(),
            CallControl::More => w.more.clone(),
            CallControl::Leave => w.leave.clone(),
        }
    }

    /// The key a control answers to, with shortcuts bound: `Ctrl D`.
    pub fn key_of(&self, c: CallControl) -> Option<String> {
        if !self.shortcuts {
            return None;
        }
        match c {
            CallControl::Microphone if self.muted.is_some() => Some(Keys::Mod('d').label(&self.words.keys)),
            CallControl::Camera if self.camera_off.is_some() => Some(Keys::Mod('e').label(&self.words.keys)),
            _ => None,
        }
    }

    /// The bar's keys for the shortcuts dialog, under `shortcut_group`: heard in a field too.
    pub fn bindings(&self) -> Vec<Binding<CallShortcut>> {
        let mut b = Vec::new();
        if !self.shortcuts {
            return b;
        }
        let mut bind = |keys, action, does: &str| {
            let mut x = Binding::new(keys, action, does);
            x.in_field = true;
            b.push(x);
        };
        if self.muted.is_some() {
            bind(
                Keys::Mod('d'),
                CallShortcut::Microphone,
                &self.words.shortcut_microphone,
            );
        }
        if self.camera_off.is_some() {
            bind(Keys::Mod('e'), CallShortcut::Camera, &self.words.shortcut_camera);
        }
        b
    }

    /// What the status line says: the focused control's name and its key; the tray's own while
    /// it has focus.
    pub fn tip(&self, state: &CallBarState) -> Option<String> {
        if state.open == Some(CallMenu::Reactions)
            && let Some(bar) = &self.reactions
        {
            return bar.tip(&state.tray);
        }
        if !self.focused || state.open.is_some() {
            return None;
        }
        let name = self.name(state.focus);
        Some(match self.key_of(state.focus) {
            Some(k) => format!("{name}  {k}"),
            None => name,
        })
    }

    /// Ctrl+D and Ctrl+E, with shortcuts bound: what the app hands every key to first, in a text
    /// input too.
    pub fn shortcut(&self, key: KeyPress) -> CallEvent {
        if !self.shortcuts || !key.ctrl || key.alt {
            return CallEvent::Ignored;
        }
        match key.key {
            Key::Char('d') | Key::Char('D') => self.muted.map_or(CallEvent::Ignored, |m| CallEvent::Muted(!m)),
            Key::Char('e') | Key::Char('E') => self.camera_off.map_or(CallEvent::Ignored, |o| CallEvent::CameraOff(!o)),
            _ => CallEvent::Ignored,
        }
    }

    fn device_rows(lists: &[DeviceList], kind: DeviceKind, rows: &mut Vec<PopupRow>, map: &mut Vec<MenuRow>) {
        for (k, l) in lists.iter().enumerate() {
            if k > 0 {
                rows.push(PopupRow::Separator);
                map.push(MenuRow::Other);
            }
            rows.push(PopupRow::Label(l.label.clone()));
            map.push(MenuRow::Other);
            for d in &l.devices {
                let on = l.selected.as_deref() == Some(d.id.as_str());
                rows.push(Item::new(d.label.clone()).radio(on).into());
                map.push(MenuRow::Device(kind, l.id.clone(), d.id.clone()));
            }
        }
    }

    /// More's rows in a room `width` wide, what each stands for, and its submenus.
    #[allow(clippy::type_complexity)]
    fn more_rows(&self, width: u16) -> (Vec<PopupRow>, Vec<MenuRow>, Vec<(usize, Vec<PopupRow>, Vec<MenuRow>)>) {
        let room = Self::room(width);
        let (mut rows, mut map, mut subs) = (Vec::new(), Vec::new(), Vec::new());
        if room == Room::Narrow {
            for (lists, kind, label) in [
                (&self.microphones, DeviceKind::Microphone, &self.words.microphone),
                (&self.cameras, DeviceKind::Camera, &self.words.camera),
            ] {
                if lists.is_empty() {
                    continue;
                }
                let (mut sr, mut sm) = (Vec::new(), Vec::new());
                Self::device_rows(lists, kind, &mut sr, &mut sm);
                subs.push((rows.len(), sr, sm));
                rows.push(Item::new(label.clone()).into());
                map.push(MenuRow::Other);
            }
        }
        if room != Room::Wide {
            if let Some(on) = self.sharing {
                rows.push(Item::new(self.words.share.clone()).check(on).into());
                map.push(MenuRow::Share);
            }
            if let Some(on) = self.hand {
                rows.push(Item::new(self.words.raise_hand.clone()).check(on).into());
                map.push(MenuRow::Hand);
            }
        }
        if !self.more.is_empty() {
            if !rows.is_empty() {
                rows.push(PopupRow::Separator);
                map.push(MenuRow::Other);
            }
            for i in &self.more {
                let mut item = Item::new(i.label.clone()).disabled(i.disabled);
                if let Some(g) = &i.icon {
                    item = item.icon(g.clone());
                }
                if let Some(on) = i.checked {
                    item = item.check(on);
                }
                rows.push(item.into());
                map.push(MenuRow::Item(i.id.clone()));
            }
        }
        (rows, map, subs)
    }

    /// The open menu, what each of its rows stands for, and its submenus' (by their row).
    #[allow(clippy::type_complexity)]
    fn open_menu(&self, state: &CallBarState) -> Option<(DropdownMenu<'a>, Vec<MenuRow>, Vec<(usize, Vec<MenuRow>)>)> {
        let width = state.bar_room();
        let (mut rows, mut map) = (Vec::new(), Vec::new());
        match state.open? {
            CallMenu::Microphone => Self::device_rows(&self.microphones, DeviceKind::Microphone, &mut rows, &mut map),
            CallMenu::Camera => Self::device_rows(&self.cameras, DeviceKind::Camera, &mut rows, &mut map),
            CallMenu::More => {
                let (rows, map, subs) = self.more_rows(width);
                let mut menu = DropdownMenu::new(self.look, rows);
                let mut sub_maps = Vec::new();
                for (row, sr, sm) in subs {
                    menu = menu.submenu(row, sr);
                    sub_maps.push((row, sm));
                }
                return Some((menu, map, sub_maps));
            }
            CallMenu::Reactions => return None,
        }
        Some((DropdownMenu::new(self.look, rows), map, Vec::new()))
    }

    /// The control that opens a menu.
    fn opener(menu: CallMenu) -> CallControl {
        match menu {
            CallMenu::Microphone => CallControl::MicrophoneDevices,
            CallMenu::Camera => CallControl::CameraDevices,
            CallMenu::Reactions => CallControl::Reactions,
            CallMenu::More => CallControl::More,
        }
    }

    fn open(&self, state: &mut CallBarState, menu: CallMenu) -> CallEvent {
        if state.open == Some(menu) {
            return self.close(state);
        }
        state.open = Some(menu);
        state.menu = MenuState::default();
        if menu == CallMenu::Reactions {
            state.tray = ReactionState::default();
            state.tray.keyboard = state.keyboard;
        } else if let Some((m, _, _)) = self.open_menu(state) {
            m.handle(&mut state.menu, KeyPress::new(Key::Down));
        }
        CallEvent::Opened(menu)
    }

    fn close(&self, state: &mut CallBarState) -> CallEvent {
        if let Some(m) = state.open.take() {
            state.focus = Self::opener(m);
        }
        state.menu = MenuState::default();
        CallEvent::Closed
    }

    fn press(&self, state: &mut CallBarState, c: CallControl) -> CallEvent {
        match c {
            CallControl::Microphone => self.muted.map_or(CallEvent::Ignored, |m| CallEvent::Muted(!m)),
            CallControl::Camera => self.camera_off.map_or(CallEvent::Ignored, |o| CallEvent::CameraOff(!o)),
            CallControl::MicrophoneDevices => self.open(state, CallMenu::Microphone),
            CallControl::CameraDevices => self.open(state, CallMenu::Camera),
            CallControl::Share => self.sharing.map_or(CallEvent::Ignored, |s| CallEvent::Sharing(!s)),
            CallControl::Hand => self.hand.map_or(CallEvent::Ignored, |h| CallEvent::HandRaised(!h)),
            CallControl::Reactions => self.open(state, CallMenu::Reactions),
            CallControl::More => self.open(state, CallMenu::More),
            CallControl::Leave => CallEvent::Leave,
        }
    }

    fn menu_action(&self, state: &mut CallBarState, ev: MenuEvent) -> CallEvent {
        let Some((_, map, subs)) = self.open_menu(state) else {
            return CallEvent::Ignored;
        };
        match ev {
            MenuEvent::Closed => self.close(state),
            MenuEvent::Action(row, sub) => {
                let what = match sub {
                    Some(k) => subs
                        .iter()
                        .find(|(r, _)| *r == row)
                        .and_then(|(_, m)| m.get(k).cloned()),
                    None => map.get(row).cloned(),
                };
                match what {
                    Some(MenuRow::Device(kind, list, device)) => CallEvent::Device { kind, list, device },
                    Some(MenuRow::Share) => CallEvent::Sharing(!self.sharing.unwrap_or(false)),
                    Some(MenuRow::Hand) => CallEvent::HandRaised(!self.hand.unwrap_or(false)),
                    Some(MenuRow::Item(id)) => CallEvent::Item(id),
                    _ => CallEvent::Moved,
                }
            }
            MenuEvent::Ignored => CallEvent::Ignored,
            _ => CallEvent::Moved,
        }
    }

    /// Answer a key while focus is in the bar, its tray or its open menu.
    pub fn handle(&self, state: &mut CallBarState, key: KeyPress) -> CallEvent {
        let sc = self.shortcut(key);
        if sc != CallEvent::Ignored {
            return sc;
        }
        if key.alt {
            return CallEvent::Ignored;
        }
        state.keyboard = true;
        match state.open {
            Some(CallMenu::Reactions) => {
                let Some(bar) = &self.reactions else {
                    return self.close(state);
                };
                if key.is(Key::Escape) && !state.tray.more_open {
                    return self.close(state);
                }
                return match bar.handle(&mut state.tray, key) {
                    ReactionEvent::React { emoji, name } => CallEvent::React { emoji, name },
                    ReactionEvent::Ignored => CallEvent::Ignored,
                    _ => CallEvent::Moved,
                };
            }
            Some(_) => {
                let Some((menu, _, _)) = self.open_menu(state) else {
                    return self.close(state);
                };
                let ev = menu.handle(&mut state.menu, key);
                return self.menu_action(state, ev);
            }
            None => {}
        }
        if key.ctrl {
            return CallEvent::Ignored;
        }
        let cs = self.layout(state.bar_room());
        if cs.is_empty() {
            return CallEvent::Ignored;
        }
        let at = cs.iter().position(|&c| c == state.focus).unwrap_or(0);
        state.focus = cs[at];
        match key.key {
            Key::Left if at > 0 => {
                state.focus = cs[at - 1];
                CallEvent::Moved
            }
            Key::Right if at + 1 < cs.len() => {
                state.focus = cs[at + 1];
                CallEvent::Moved
            }
            Key::Home if at > 0 => {
                state.focus = cs[0];
                CallEvent::Moved
            }
            Key::End if at + 1 < cs.len() => {
                state.focus = cs[cs.len() - 1];
                CallEvent::Moved
            }
            Key::Enter | Key::Char(' ') => self.press(state, state.focus),
            _ => CallEvent::Ignored,
        }
    }

    /// The anchor the open menu stands on: the control's columns over the whole bar, so the menu
    /// opens clear of it.
    fn anchor(&self, state: &CallBarState) -> Option<Rect> {
        let c = Self::opener(state.open?);
        let r = state.controls.iter().find(|(k, _)| *k == c)?.1;
        Some(Rect::new(r.x, state.bar.y, r.width, state.bar.height))
    }

    /// A pointer event, where the bar and its open menu were last drawn.
    pub fn pointer(&self, state: &mut CallBarState, window: Rect, p: Pointer) -> CallEvent {
        let hit = state.controls.iter().find(|(_, r)| r.contains(p.at)).map(|(c, _)| *c);
        match state.open {
            Some(CallMenu::Reactions) => {
                if let Some(bar) = &self.reactions {
                    let in_tray = state.tray_row.contains(p.at)
                        || (state.tray.more_open
                            && bar.picker_area(window, &state.tray).is_some_and(|r| r.contains(p.at)));
                    if in_tray {
                        return match bar.pointer(&mut state.tray, window, p) {
                            ReactionEvent::React { emoji, name } => CallEvent::React { emoji, name },
                            ReactionEvent::Ignored => CallEvent::Ignored,
                            _ => CallEvent::Moved,
                        };
                    }
                }
                if p.kind == PointerKind::Press && !state.bar.contains(p.at) {
                    return self.close(state);
                }
            }
            Some(_) => {
                if let (Some((menu, _, _)), Some(anchor)) = (self.open_menu(state), self.anchor(state)) {
                    let on_opener = hit.is_some_and(|c| Some(c) == state.open.map(Self::opener));
                    if !on_opener {
                        let ev = menu.pointer(&mut state.menu, window, anchor, p);
                        if ev != MenuEvent::Ignored || p.kind != PointerKind::Press {
                            return self.menu_action(state, ev);
                        }
                    }
                }
            }
            None => {}
        }
        match p.kind {
            PointerKind::Move => {
                if state.hover == hit {
                    return CallEvent::Ignored;
                }
                state.hover = hit;
                CallEvent::Moved
            }
            PointerKind::Press => match hit {
                Some(c) => {
                    state.focus = c;
                    state.keyboard = false;
                    if state.open.is_some() && state.open.map(Self::opener) != Some(c) {
                        self.close(state);
                        state.focus = c;
                    }
                    self.press(state, c)
                }
                None => CallEvent::Ignored,
            },
            _ => CallEvent::Ignored,
        }
    }

    /// Draw the open menu, or the tray's full list, over everything, last.
    pub fn render_menu(&self, window: Rect, buf: &mut Buffer, state: &mut CallBarState) {
        match state.open {
            Some(CallMenu::Reactions) => {
                if let Some(bar) = &self.reactions {
                    bar.render_picker(window, buf, &mut state.tray);
                }
            }
            Some(_) => {
                if let (Some((menu, _, _)), Some(anchor)) = (self.open_menu(state), self.anchor(state)) {
                    menu.render(window, anchor, buf, &state.menu);
                }
            }
            None => {}
        }
    }

    /// A control's paints, on the bar's surface.
    fn face(&self, c: CallControl, state: &CallBarState) -> Face {
        let look = self.look;
        let piece = match c {
            CallControl::MicrophoneDevices | CallControl::CameraDevices => "devices",
            CallControl::Leave => "leave",
            _ => "control",
        };
        let off = match c {
            CallControl::Microphone | CallControl::MicrophoneDevices => self.muted == Some(true),
            CallControl::Camera | CallControl::CameraDevices => self.camera_off == Some(true),
            _ => false,
        };
        let pressed = match c {
            CallControl::Share => self.sharing == Some(true),
            CallControl::Hand => self.hand == Some(true),
            CallControl::Reactions => state.open == Some(CallMenu::Reactions),
            _ => false,
        };
        let open = state
            .open
            .is_some_and(|m| m != CallMenu::Reactions && Self::opener(m) == c);
        let hovered = state.hover == Some(c);
        let st = if off && hovered {
            "off+hover"
        } else if off {
            "off"
        } else if pressed {
            "pressed"
        } else if open {
            "open"
        } else if hovered {
            "hover"
        } else {
            "rest"
        };
        let key = format!("call-bar.base.{st}.{piece}");
        let docked = self.placement == CallPlacement::Docked;
        let get = |field: &str| {
            if docked {
                look.paint_on(&key, field, "background")
            } else {
                look.paint(&key, field)
            }
        };
        let edge = if st == "pressed" { look.ring(&key, "ring") } else { None };
        Face {
            ground: get("ground"),
            ink: get("ink").unwrap_or_else(|| look.color("foreground")),
            edge,
        }
    }

    fn glyph(&self, c: CallControl) -> String {
        let g = self.look.glyphs();
        match c {
            CallControl::Microphone if self.muted == Some(true) => g.microphone_off.into(),
            CallControl::Microphone => g.microphone.into(),
            CallControl::Camera if self.camera_off == Some(true) => g.camera_off.into(),
            CallControl::Camera => g.camera.into(),
            CallControl::MicrophoneDevices | CallControl::CameraDevices => g.chevron_up.into(),
            CallControl::Share => g.share.into(),
            CallControl::Reactions => g.react.into(),
            CallControl::Hand => g.hand.into(),
            CallControl::More => g.more.into(),
            CallControl::Leave => g.leave.into(),
        }
    }
}

impl CallBarState {
    /// The room the bar measured when last drawn, or a wide one before it is.
    fn bar_room(&self) -> u16 {
        if self.bar.width == 0 { 200 } else { self.bar.width }
    }
}

impl StatefulWidget for &CallBar<'_> {
    type State = CallBarState;

    /// Draw the bar in `area`, its room: centered across it, at its foot.
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut CallBarState) {
        let area = area.intersection(buf.area);
        state.controls.clear();
        state.tray_row = Rect::default();
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let h = self.height(state).min(area.height);
        if area.width < 6 || h < 2 {
            return;
        }
        let tray_open = state.open == Some(CallMenu::Reactions) && self.reactions.is_some();
        let room = area.width;
        let cs = self.layout(room);
        let row_w = self.row_width(room);
        let tray_w = if tray_open {
            self.reactions.as_ref().map_or(0, |b| b.width())
        } else {
            0
        };
        let y0 = area.bottom() - h;
        let floating = self.placement == CallPlacement::Floating;
        // The controls' row and the tray's, inside the surface.
        let (row, surface_ground) = if floating {
            let inner_w = row_w.max(tray_w) + 2;
            let w = (inner_w + 2).min(area.width);
            let x = area.x + (area.width - w) / 2;
            let surface = Rect::new(x, y0, w, h);
            state.bar = Rect::new(area.x, y0, area.width, h);
            let ground = look
                .paint("call-bar.base.rest.bar", "ground")
                .unwrap_or_else(|| look.color("popover"));
            let edge = look
                .paint("call-bar.base.rest.bar", "edge")
                .unwrap_or_else(|| look.color("border-strong"));
            Clear.render(surface, buf);
            let block = Block::new()
                .borders(Borders::ALL)
                .border_set(look.border_set("radius-surface"))
                .border_style(Style::new().fg(t(edge)).bg(t(look.color("background"))));
            let inner = block.inner(surface);
            block.render(surface, buf);
            buf.set_style(inner, Style::new().bg(t(ground)));
            (
                Rect::new(inner.x, inner.bottom().saturating_sub(1), inner.width, 1),
                ground,
            )
        } else {
            let surface = Rect::new(area.x, y0, area.width, h);
            state.bar = surface;
            let ground = look
                .paint("call-bar.base.rest.frame", "ground")
                .unwrap_or_else(|| look.color("background"));
            let rule = look
                .paint("call-bar.base.rest.frame", "rule")
                .unwrap_or_else(|| look.color("border"));
            buf.set_style(surface, Style::new().bg(t(ground)));
            for x in surface.x..surface.right() {
                buf[(x, y0)]
                    .set_symbol(look.glyphs().rule)
                    .set_style(Style::new().fg(t(rule)).bg(t(ground)));
                for y in y0 + 1..surface.bottom() {
                    buf[(x, y)].set_symbol(" ");
                }
            }
            (
                Rect::new(surface.x + 1, surface.bottom() - 1, surface.width.saturating_sub(2), 1),
                ground,
            )
        };
        let _ = surface_ground;

        // The tray: the reaction bar, centered over the controls.
        if tray_open && let Some(bar) = &self.reactions {
            let w = tray_w.min(row.width);
            let tray = Rect::new(row.x + (row.width - w) / 2, row.y - 1, w, 1);
            state.tray_row = tray;
            bar.render(tray, buf, &mut state.tray);
        }

        // The controls, centered.
        let mut x = row.x + row.width.saturating_sub(row_w) / 2;
        let focus_ring = look.color("ring");
        for (k, &c) in cs.iter().enumerate() {
            let w = self.control_width(c, room);
            if x + w > row.right() {
                break;
            }
            let next = cs.get(k + 1).copied();
            let prev = k.checked_sub(1).map(|p| cs[p]);
            let joined = CallBar::joined(c, next) || prev.is_some_and(|p| CallBar::joined(p, Some(c)));
            let focused = self.focused && state.keyboard && state.focus == c && state.open.is_none();
            let ring = focused.then_some(if joined {
                Ring::Inside(focus_ring)
            } else {
                Ring::Outside(focus_ring)
            });
            let face = self.face(c, state);
            let glyph = self.glyph(c);
            let content = if c == CallControl::Leave && w > CONTROL_COLS {
                format!("{glyph} {}", self.words.leave)
            } else {
                glyph
            };
            let st = if c == CallControl::Leave {
                TextRole::Action.style(look)
            } else {
                Style::new()
            };
            chat::control(look, buf, x, row.y, w, &content, st, face, ring);
            state.controls.push((c, Rect::new(x, row.y, w, 1)));
            x += w + u16::from(!CallBar::joined(c, next));
        }
    }
}

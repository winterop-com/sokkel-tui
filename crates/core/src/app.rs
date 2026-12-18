//! The app runtime: the terminal taken and given back, a frame each `motion-fast` so spinners turn,
//! keys and the pointer handed on, the mouse captured while the app wants it.
//!
//! Two levels:
//! - [`Program`] and [`run`]: one screen that draws itself and answers keys and the pointer.
//! - [`ShellApp`] and [`run_shell`]: an app in sokkel's frame. The runtime draws the shell (the
//!   rail, the top bar, the status line, the drawer below md) and owns what every app has: the
//!   command palette (Ctrl+K), the settings dialog (`,` or the palette's Settings) with the look
//!   and the frame in it, the rail collapsing, the drawer, and the mouse switched on and off. The
//!   app gives its parts, its page, its commands and settings, and answers what they do.

use crate::cells::Width;
use crate::dialog::{Dialog, DialogFocus, DialogWidth};
use crate::focus::{Focus, FocusId};
use crate::glyphs::Charset;
use crate::keys::{Key, KeyPress, Pointer, PointerKind, PointerReader};
use crate::look::{Depth, Look};
use crate::menu::{DropdownMenu, MenuEvent, MenuState};
use crate::palette::{Command, CommandGroup, CommandPalette, PaletteEvent, PaletteState, PaletteWidth, PaletteWords};
use crate::popup::{Item, PopupRow};
use crate::rail::Rail;
use crate::settings::{
    Setting, SettingsDialog, SettingsEvent, SettingsGroup, SettingsSection, SettingsState, look_chose, look_section,
};
use crate::shell::{Shell, ShellEvent, ShellState};
use crate::shortcuts::{Binding, KeyContext, Keys, ShortcutWords, Shortcuts};
use crate::status_line::StatusLine;
use crate::text::TextRole;
use crate::tokens::{self, Density, Scheme};
use crate::top_bar::TopBar;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event,
};
use ratatui::crossterm::execute;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::Widget;
use std::time::{Duration, Instant};

/// One screen the runtime drives.
pub trait Program {
    fn look(&self) -> &Look;
    fn draw(&mut self, f: &mut Frame);
    /// A key; true quits.
    fn key(&mut self, key: KeyPress) -> bool;
    fn pointer(&mut self, _p: Pointer) {}
    /// Text pasted into the terminal (bracketed paste), whole.
    fn paste(&mut self, _text: &str) {}
    fn tick(&mut self, _now_ms: u64) {}
    /// Whether it is done, after a press or a tick (a key says so by returning true).
    fn done(&self) -> bool {
        false
    }
    /// Whether the mouse is captured. Captured, the terminal's own selection is off.
    fn mouse(&self) -> bool {
        true
    }
    /// Whether it wants the terminal given back for a while (a child process that needs it): the
    /// runtime leaves the alternate screen and raw mode, calls [`Program::outside`], then takes
    /// the terminal again and draws the next frame whole.
    fn wants_outside(&self) -> bool {
        false
    }
    /// Its time with the terminal given back: run the child process here and return when it ends.
    fn outside(&mut self) {}
    /// Whether Ctrl+C copies now (a code editor with focus holds a selection), so it goes to
    /// [`Program::key`] rather than quitting.
    fn copies(&self) -> bool {
        false
    }
}

/// The look a program starts in: `theme`, dark unless `light` is among the arguments, the
/// terminal's color depth and character set.
pub fn look_from_args(theme: &str) -> Look {
    let light = std::env::args().any(|a| a == "light");
    Look::new(theme, if light { Scheme::Light } else { Scheme::Dark })
        .unwrap_or_else(|| panic!("the contract has no theme {theme}"))
        .with_depth(Depth::detect())
        .with_charset(Charset::detect())
}

/// Ctrl+Q and Ctrl+C quit every program; Ctrl+C not while the program copies with it
/// ([`Program::copies`]).
pub fn quits(key: KeyPress) -> bool {
    key.ctrl && matches!(key.key, Key::Char('q') | Key::Char('c'))
}

/// Run `program` in the terminal until it quits, and give the terminal back.
pub fn run(program: &mut impl Program) -> std::io::Result<()> {
    let mut terminal = ratatui::init();
    let mut mouse = program.mouse();
    execute!(std::io::stdout(), EnableBracketedPaste)?;
    if mouse {
        execute!(std::io::stdout(), EnableMouseCapture)?;
    }
    let start = Instant::now();
    let mut reader = PointerReader::new();
    let result = (|| -> std::io::Result<()> {
        loop {
            program.tick(start.elapsed().as_millis() as u64);
            if program.done() {
                return Ok(());
            }
            if program.wants_outside() {
                hand_over(&mut terminal, mouse, || program.outside())?;
                continue;
            }
            terminal.draw(|f| {
                program.draw(f);
                program.look().finish(f.buffer_mut());
            })?;
            let wait = Duration::from_millis(program.look().duration_ms("motion-fast"));
            if event::poll(wait)? {
                match event::read()? {
                    Event::Key(k) => {
                        if let Some(key) = KeyPress::from_crossterm(&k)
                            && ((quits(key) && !(key.key == Key::Char('c') && program.copies())) || program.key(key))
                        {
                            return Ok(());
                        }
                    }
                    Event::Mouse(m) if mouse => {
                        if let Some(p) = reader.read_crossterm(&m, start.elapsed().as_millis() as u64) {
                            program.pointer(p);
                        }
                    }
                    Event::Paste(text) => program.paste(&text),
                    _ => {}
                }
            }
            if program.mouse() != mouse {
                mouse = !mouse;
                if mouse {
                    execute!(std::io::stdout(), EnableMouseCapture)?;
                } else {
                    execute!(std::io::stdout(), DisableMouseCapture)?;
                }
            }
        }
    })();
    if mouse {
        execute!(std::io::stdout(), DisableMouseCapture)?;
    }
    execute!(std::io::stdout(), DisableBracketedPaste)?;
    ratatui::restore();
    result
}

/// The terminal given back for `outside` and taken again: raw mode and the alternate screen left,
/// the mouse and bracketed paste off, the cursor shown; after, all as they were and the screen
/// cleared, so the next frame is drawn whole.
fn hand_over(terminal: &mut ratatui::DefaultTerminal, mouse: bool, outside: impl FnOnce()) -> std::io::Result<()> {
    use ratatui::crossterm::cursor::Show;
    use ratatui::crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode};
    let mut out = std::io::stdout();
    if mouse {
        execute!(out, DisableMouseCapture)?;
    }
    execute!(out, DisableBracketedPaste, LeaveAlternateScreen, Show)?;
    disable_raw_mode()?;
    outside();
    enable_raw_mode()?;
    execute!(out, EnterAlternateScreen, EnableBracketedPaste)?;
    if mouse {
        execute!(out, EnableMouseCapture)?;
    }
    terminal.clear()
}

/// The app's search's answer to one query: its results as groups (a group a kind), or failed.
#[derive(Debug, Clone, Default)]
pub struct SearchAnswer {
    pub query: String,
    pub groups: Vec<CommandGroup>,
    pub failed: bool,
}

/// How the palette asks the app's search (`search`'s `minQuery` and `debounce`, and whether it
/// has `onSeeAll`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteSearch {
    /// The least characters a query holds before it is asked.
    pub min_query: usize,
    /// The pause in typing, in ms, before a changed query is asked; 0 asks each at once.
    pub debounce_ms: u64,
    /// A row at the list's foot sees all results for the query.
    pub see_all: bool,
}

impl Default for PaletteSearch {
    fn default() -> Self {
        PaletteSearch {
            min_query: 1,
            debounce_ms: DEBOUNCE_MS,
            see_all: false,
        }
    }
}

/// The frame's parts an app gives each frame: its rail, its top bar and its foot.
pub struct Chrome<'a> {
    pub rail: Rail<'a>,
    pub top: TopBar<'a>,
    /// The status line, only where the app reports live state the reader needs (a stream, a sync,
    /// a run in progress); `None` for a frame with no foot, the content reaching the window's
    /// bottom edge and the rail's foot cell at the rail's own foot.
    pub foot: Option<StatusLine<'a>>,
}

/// The rows an app adds to the account menu, each with the id its command answers to
/// ([`ShellApp::command`]), and the row that leaves (Sign out, or Sign in where no one is).
#[derive(Debug, Clone, Default)]
pub struct Account {
    pub rows: Vec<(String, Item)>,
    pub leave: Option<(String, Item)>,
}

/// The account menu's words, with sokkel-ui's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountWords {
    pub settings: String,
    pub appearance: String,
    pub shortcuts: String,
}

impl Default for AccountWords {
    fn default() -> Self {
        AccountWords {
            settings: "Settings".into(),
            appearance: "Appearance".into(),
            shortcuts: "Keyboard shortcuts".into(),
        }
    }
}

/// What the runtime hands the app with each frame and event: the look, the window, the one
/// keyboard focus the frame and the page share (the page names its stops in it while it draws),
/// where the pointer is, whether the page has the reader (no layer over it), and the time.
pub struct Cx<'a> {
    pub look: &'a Look,
    pub window: Rect,
    pub focus: &'a mut Focus,
    pub hover: Option<Position>,
    pub active: bool,
    pub now: u64,
}

/// What running one of the app's commands did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ran {
    /// Done: the palette closes.
    Done,
    /// Refused, with why: the palette stays open and says so.
    Refused(Option<String>),
    /// Still going: the palette shows it running (Stop waiting after `busy-release`) until
    /// [`ShellApp::finished`] says it is done.
    Running,
    /// It needs the terminal (a child process, an editor): the palette closes, the runtime gives
    /// the terminal back and calls [`ShellApp::suspended`], then takes it again with the frame as
    /// it was (the rail, the route and its history, focus, the open layer).
    Suspend,
    /// The app is done: the runtime gives the terminal back and [`run_shell`] returns.
    Quit,
}

/// The runtime's command that opens the command palette, for an app to bind to a key of its own
/// ([`ShellApp::shortcuts`]) or to ask for ([`ShellApp::take_command`]), as sokkel-ui's
/// `openPalette`. Mod+K stays the palette's own key.
pub const OPEN_PALETTE: &str = "sokkel.palette";

/// What an app's key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// Not the app's: the runtime's defaults answer it.
    Ignored,
    Handled,
    Quit,
}

/// An app in sokkel's frame. Only [`ShellApp::chrome`] and [`ShellApp::page`] are required.
pub trait ShellApp {
    /// Whether the app starts full screen (a wall display): the reader leaves it with Escape or the
    /// palette.
    fn kiosk(&self) -> bool {
        false
    }
    /// The app's name for what it keeps between runs (its look, under [`kept_path`]); None keeps
    /// nothing.
    fn id(&self) -> Option<&str> {
        None
    }
    /// The file the app's look is kept in (the rail's width beside it, in `layout.json`): by
    /// default [`kept_path`] of its [`ShellApp::id`]; an app that keeps its settings elsewhere (on
    /// a drive of its own) names the file, as sokkel-ui's `setAppearanceStorage` lets it. None
    /// keeps nothing.
    fn kept_path(&self) -> Option<std::path::PathBuf> {
        self.id().and_then(crate::app::kept_path)
    }
    /// Where the app is, as a route it can go back to (`runs`, `jobs/nightly-export`). The runtime
    /// keeps the history: Escape with nothing open goes back (the settings close first, as
    /// Escape closes any layer). Empty keeps none.
    fn route(&self) -> String {
        String::new()
    }
    /// Go to a route the app gave before (Back).
    fn go(&mut self, _route: &str) {}
    /// A banner under the top bar, for a state that holds (the server not answering): its tone and
    /// its words, this frame. None takes no row.
    fn banner(&self) -> Option<(crate::banner::BannerTone, String)> {
        None
    }
    /// The banner's actions at its row's end (Retry, Reload), by their labels: a press, or Enter
    /// or Space on one, comes to [`ShellApp::banner_action`] by its place.
    fn banner_actions(&self) -> Vec<String> {
        Vec::new()
    }
    /// Whether the banner ends in a dismiss (`onOpenChange(false)`): a press comes to
    /// [`ShellApp::banner_open_change`], and the app stops drawing the banner.
    fn banner_dismissible(&self) -> bool {
        false
    }
    /// One of the banner's actions was pressed, by its place.
    fn banner_action(&mut self, _action: usize) {}
    /// The banner's dismiss was pressed (`onOpenChange`): called with false.
    fn banner_open_change(&mut self, _open: bool) {}
    /// The app's toasts (parts/toast): the runtime draws them over the page's bottom end corner,
    /// runs their timers on its clock, says a high priority one in the status line, moves focus
    /// into them on F6 and gives them the keys while they have it. None: no toasts.
    fn toaster(&mut self) -> Option<&mut crate::toast::Toaster> {
        None
    }
    /// What the reader did in the toasts: an action pressed, a toast closed. The runtime has
    /// already closed a toast that was closed.
    fn toast_event(&mut self, _event: crate::toast::ToastEvent) {}
    /// What the page's focused control would say in a tooltip (principle 23): the runtime says it
    /// in the status line, the app's foot or, in a frame with no foot, one drawn over the content's
    /// foot rows while it lasts. None: nothing to say.
    fn tip(&self) -> Option<crate::button::Tip> {
        None
    }
    /// The rail, the top bar and, where the app reports live state, the status line, this frame.
    fn chrome<'a>(&'a self, look: &'a Look) -> Chrome<'a>;
    /// How the frame draws the rail (`railMode`), whatever the reader holds: as the app keeps it
    /// ([`crate::RailMode::App`]), narrowed to its icons, hidden behind the menu button as the
    /// drawer at every width, or not at all (no rail, no drawer, no menu button), for a frame
    /// with no places to go. A screen asks it while it is shown.
    fn rail_mode(&self) -> crate::RailMode {
        crate::RailMode::App
    }
    /// Draw the page in `area`, naming its stops in `cx.focus` as it draws them (after the
    /// frame's: the rail's entries, the search, the palette button).
    fn page(&mut self, f: &mut Frame, area: Rect, cx: &mut Cx);
    /// A side panel at the page's end while this says how wide it is, in columns (40, 320 px, is
    /// the usual): the runtime makes the room and [`ShellApp::panel`] draws in it. Below md it
    /// covers the page.
    fn panel_width(&self) -> Option<u16> {
        None
    }
    /// The screen's own side panel (parts/shell-panel), handed to the shell this frame in place of
    /// the app's: while it answers one, the frame draws the panel toggle named by its words, the
    /// panel is open as [`crate::ShellPanel::open`] says (or as the shell holds it: open from lg),
    /// and [`ShellApp::panel`] draws its content. None: the app's own panel
    /// ([`ShellApp::panel_width`]).
    fn shell_panel(&self) -> Option<crate::shell_panel::ShellPanel> {
        None
    }
    /// Draw the rail's body (a tree with its search) in `area`, while the expanded rail shows it
    /// ([`crate::Rail::body`]), naming its stops in `cx.focus`.
    fn rail_body(&mut self, _f: &mut Frame, _area: Rect, _cx: &mut Cx) {}
    /// The rail's back row was pressed: show its places (`onViewChange`).
    fn rail_view(&mut self, _view: crate::rail::RailView) {}
    /// The side panel's tabs: with more than one (or one and [`ShellApp::panel_sole_tab`] tab), a
    /// row of tabs heads the panel; with one, its label as the panel's title. None draws no head.
    fn panel_tabs(&self) -> Vec<crate::side_panel::PanelTab> {
        Vec::new()
    }
    /// The side panel's shown tab, by its place.
    fn panel_tab(&self) -> usize {
        0
    }
    /// How a panel with one tab heads it.
    fn panel_sole_tab(&self) -> crate::side_panel::SoleTab {
        crate::side_panel::SoleTab::Title
    }
    /// A tab was chosen (a press, or Enter or Space on it): the app shows it.
    fn show_panel_tab(&mut self, _tab: usize) {}
    /// A closable tab ([`crate::side_panel::PanelTab::closable`]) was closed: its close button
    /// pressed, or Delete or Backspace on it (`onRemove`). The app drops it from its tabs.
    fn remove_panel_tab(&mut self, _tab: usize) {}
    /// Whether the side panel's head draws the add button (`onAdd`): at its end, before the
    /// panel toggle's room, a stop after the tabs. Its press, or Enter or Space on it, calls
    /// [`ShellApp::add_panel_tab`].
    fn panel_add(&self) -> bool {
        false
    }
    /// The side panel's add button was pressed (`onAdd`): the app adds a tab, and shows it.
    fn add_panel_tab(&mut self) {}
    /// The rows of the side panel's menu (`menu`): with any, the head draws the more button, a stop
    /// after the tabs and add; its press, or Enter or Space on it, opens them under it as a
    /// dropdown menu, which the runtime keeps; a row chosen is [`ShellApp::panel_menu_row`].
    fn panel_menu(&self) -> Vec<PopupRow> {
        Vec::new()
    }
    /// A row of the side panel's menu was chosen: its place among [`ShellApp::panel_menu`]'s rows,
    /// and its place in a submenu.
    fn panel_menu_row(&mut self, _row: usize, _sub: Option<usize>) {}
    /// The side panel's sheet (below lg) was closed by Escape or a press outside it, or the panel
    /// toggle hid the panel: the app stops asking for the panel ([`ShellApp::panel_width`] answers
    /// None).
    fn close_panel(&mut self) {}
    /// Whether the frame draws the panel toggle (patterns/shell `panelToggle`): the app has a side
    /// panel the reader shows and hides, open while [`ShellApp::panel_width`] answers a width. The
    /// toggle stands in the window's top-right corner, a stop after the top bar's; a press, or
    /// Enter or Space on it, calls [`ShellApp::open_panel`] or [`ShellApp::close_panel`].
    fn panel_toggle(&self) -> bool {
        false
    }
    /// The panel toggle showed the side panel: the app asks for it again
    /// ([`ShellApp::panel_width`] answers its width).
    fn open_panel(&mut self) {}
    /// Whether below md the side panel's tabs ([`ShellApp::panel_tabs`], given while the panel
    /// is closed too) stand in a strip at the window's foot (patterns/shell `panelStrip`), in place
    /// of the panel toggle. A tab pressed, or Enter or Space on it, raises the panel as a sheet on
    /// that tab ([`ShellApp::show_panel_tab`], [`ShellApp::open_panel`]); the open tab, Escape or a
    /// press above the sheet lowers it ([`ShellApp::close_panel`]). The shown tab is a stop after
    /// the panel's; Left, Right, Home and End move along the tabs without pressing them.
    fn panel_strip(&self) -> bool {
        false
    }
    /// The columns the page needs to show itself as it means to (a table's 69, before its rows
    /// turn into cards): the rail gives way to it, narrowing and then collapsing to its icons,
    /// unless the reader dragged its edge or kept it open.
    fn page_width(&self) -> Option<u16> {
        None
    }
    /// Whether the page takes the content to its edges, without the page's inset and blank top
    /// row: a page that is a frame with padding of its own, such as a [`crate::Kiosk`].
    fn page_flush(&self) -> bool {
        false
    }
    /// Draw the side panel's content in `area` (a [`crate::DetailPane`], say), after the page,
    /// naming its stops in `cx.focus`.
    fn panel(&mut self, _f: &mut Frame, _area: Rect, _cx: &mut Cx) {}
    /// The rows the side panel's content needs at `width` columns (a [`crate::DetailPane`]'s
    /// [`crate::DetailPane::height`]): taller than the panel, the runtime scrolls it as the side
    /// panel's content scrolls (the wheel over it, focus kept in view) with a scroller in its last
    /// column, and [`ShellApp::panel`] draws in a room as tall as this, its presses moved to match.
    /// None: the content fits the panel.
    fn panel_rows(&self, _look: &Look, _width: u16) -> Option<u16> {
        None
    }
    /// The rows the page needs at `width` columns, when it is taller than the window can be: the
    /// runtime then scrolls it (the wheel, PageUp and PageDown, focus kept in view) and draws a
    /// scroller at its end. None: the page fits whatever it is given.
    fn page_rows(&self, _look: &Look, _width: u16) -> Option<u16> {
        None
    }
    /// Whether the app has a layer of its own open (a dialog, a menu): keys and presses go to
    /// it first, and the frame's shortcuts keep quiet.
    fn layer_open(&self) -> bool {
        false
    }
    /// Draw the app's open layer, over the frame and the drawer.
    fn layer(&mut self, _f: &mut Frame, _cx: &mut Cx) {}
    /// Whether the app's open layer stands over a scrim (a dialog does; a menu does not): the
    /// runtime lays what is under it under the scrim first.
    fn layer_scrim(&self) -> bool {
        false
    }
    /// How wide the command palette opens from md (`paletteWidth`): wider for rows that say more
    /// than a command's name. [`PaletteWidth::Sm`] by default.
    fn palette_width(&self) -> PaletteWidth {
        PaletteWidth::Sm
    }
    /// The app's commands, shown in the palette before the runtime's own.
    fn commands(&self) -> Vec<CommandGroup> {
        Vec::new()
    }
    /// A command of the app's was run (from the palette, a shortcut or an account row).
    fn command(&mut self, _id: &str) -> Ran {
        Ran::Done
    }
    /// Whether a command that answered [`Ran::Running`] is done.
    fn finished(&self, _id: &str) -> bool {
        true
    }
    /// The reader stopped waiting for a running command: the app lets it go on, or stops it.
    fn stop_waiting(&mut self, _id: &str) {}
    /// The terminal is the app's while this runs, for a command that answered [`Ran::Suspend`]:
    /// run the child process here and return when it ends. The runtime then takes the terminal
    /// back and draws the frame as it was.
    fn suspended(&mut self, _id: &str) {}
    /// A command the app asks the runtime to run, from its own keys or presses (a dialog's button
    /// pressed): taken after each key, press and tick, and run as a shortcut runs it, its
    /// [`Ran`] answered the same way. The runtime's own ids ([`OPEN_PALETTE`]) run too.
    fn take_command(&mut self) -> Option<String> {
        None
    }
    /// The palette's query, for the app's own search (`search`), asked once typing has paused
    /// (`debounce`, 150 ms) and the query is not empty. The app answers through
    /// [`ShellApp::palette_answer`], now or on a later tick.
    fn palette_search(&mut self, _query: &str) {}
    /// What the app's search has answered: the query it answers and its results, by kind, or
    /// that it failed. The runtime shows them under the commands; an earlier query's stay out of
    /// reach while the next one waits.
    fn palette_answer(&self) -> Option<SearchAnswer> {
        None
    }
    /// One of the app's search results was chosen, by its command id: the palette closes.
    fn palette_open(&mut self, _id: &str) {}
    /// How the app's search is asked: the least query, the pause in typing, and whether a row at
    /// the list's foot sees all results ([`ShellApp::palette_see_all`]).
    fn palette_search_options(&self) -> PaletteSearch {
        PaletteSearch::default()
    }
    /// The row to see all of the search's results for `query` was chosen: the palette closes and
    /// the app shows them (`onSeeAll`).
    fn palette_see_all(&mut self, _query: &str) {}
    /// What the palette's search holds each time it opens (`defaultQuery`).
    fn palette_query(&self) -> String {
        String::new()
    }
    /// The app's settings sections, after the runtime's Look and Frame.
    fn settings(&self, _look: &Look) -> Vec<SettingsSection> {
        Vec::new()
    }
    /// A choice in one of the app's settings turned.
    fn chose(&mut self, _id: &str, _option: usize) {}
    /// A rail entry was pressed, by (group, entry).
    fn entry(&mut self, _group: usize, _entry: usize) {}
    /// A rail entry moved a place in a group with [`crate::RailGroup::reorder`] (`,` up, `.`
    /// down, `onReorder`): apply it to the app's list ([`crate::RailMove::apply`]). Focus follows
    /// the entry to [`crate::RailMove::to`], and the status line says the move.
    fn reorder(&mut self, _m: crate::RailMove) {}
    /// A rail parent is to fold or unfold, by (group, entry): its fold button was pressed (a
    /// parent with an open icon and a page of its own, [`crate::RailEntry::own_page`]), or in the
    /// expanded rail ArrowRight unfolded it or ArrowLeft folded it (from its row or one of its
    /// entries). Turn it over ([`crate::RailFolds::toggle`]).
    fn fold(&mut self, _group: usize, _entry: usize) {}
    /// A row of a rail entry's menu was chosen ([`crate::RailEntry::actions`]), by the entry's
    /// (group, entry), the row's place among its rows and its place in a submenu. The menu has
    /// closed, focus back on the entry's more button.
    fn rail_action(&mut self, _group: usize, _entry: usize, _row: usize, _sub: Option<usize>) {}
    /// One of the rail's foot items besides the account was pressed ([`crate::Rail::foot_items`]),
    /// by its place.
    fn foot_item(&mut self, _item: usize) {}
    /// The app's shortcuts, each answering to a command id ([`ShellApp::command`]). The runtime's
    /// own come first: Ctrl+K the palette, `?` the shortcuts, `/` the search, `,` the settings.
    fn shortcuts(&self) -> Vec<Binding<String>> {
        Vec::new()
    }
    /// Whether the reader is typing in one of the page's fields: shortcuts are quiet then.
    fn typing(&self) -> bool {
        false
    }
    /// The top bar's search holds `query` now.
    fn search(&mut self, _query: &str) {}
    /// Enter in the top bar's search: answer `query` (open its first result, say). Focus has gone
    /// on to the page's first stop; the app may move it, by a route change or the next frame's
    /// `cx.focus`.
    fn submit_search(&mut self, _query: &str) {}
    /// The app's rows in the account menu, and its Sign out or Sign in.
    fn account(&self) -> Account {
        Account::default()
    }
    /// A key for the page, or for the app's open layer: `cx.focus` says which of its stops has
    /// focus. Tab and the frame's own keys are the runtime's.
    fn key(&mut self, _key: KeyPress, _cx: &mut Cx) -> Flow {
        Flow::Ignored
    }
    /// A pointer event on the page or on the app's open layer; a press has already focused the
    /// stop under it.
    fn pointer(&mut self, _p: Pointer, _cx: &mut Cx) {}
    /// Text pasted while the page or the app's open layer has the keys (a field takes it with
    /// [`crate::text_field::FieldState::paste`]).
    fn paste(&mut self, _text: &str, _cx: &mut Cx) {}
    fn tick(&mut self, _now_ms: u64) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    None,
    Palette,
    Settings,
    Account,
    Shortcuts,
    /// The side panel's menu, under its head's more button.
    PanelMenu,
    /// A collapsed parent's children, beside the rail: by its group and place.
    Flyout(usize, usize),
    /// A rail entry's menu, under its more button: by its group and place.
    EntryMenu(usize, usize),
}

/// What a shortcut does: the runtime's own, or the app's command.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Act {
    Palette,
    Shortcuts,
    Search,
    Settings,
    App(String),
}

/// The words of the runtime's own shortcuts and the shortcuts dialog.
const WORDS_PALETTE: &str = "Open the command palette";
const WORDS_SHORTCUTS: &str = "Keyboard shortcuts";
const WORDS_SEARCH: &str = "Search";
const WORDS_SETTINGS: &str = "Settings";
const WORDS_TAB: &str = "Move focus";
const WORDS_BACK: &str = "Back";
const WORDS_FORWARD: &str = "Forward";
const WORDS_QUIT: &str = "Quit";

/// What a row of the account menu does.
#[derive(Debug, Clone, PartialEq, Eq)]
enum AccountAct {
    None,
    Settings,
    Appearance,
    Shortcuts,
    App(String),
}

/// The runtime's own commands and settings, by id.
const SETTINGS: &str = "sokkel.settings";
const GO_BACK: &str = "sokkel.back";
const GO_FORWARD: &str = "sokkel.forward";
const SCHEME: &str = "sokkel.scheme";
const DENSITY: &str = "sokkel.density";
const RAIL: &str = "sokkel.rail";
const MOUSE: &str = "sokkel.mouse";
const KIOSK: &str = "sokkel.kiosk";
const THEME: &str = "sokkel.theme:";
const SEARCH_RETRY: &str = "sokkel.search.retry";
const SEARCH_SEE_ALL: &str = "sokkel.search.see-all";
/// The pause in typing before the palette's query goes to the app's search (`debounce`).
const DEBOUNCE_MS: u64 = 150;

/// The frame's own stops.
fn search_stop() -> FocusId {
    FocusId::new("sokkel.search")
}
fn palette_stop() -> FocusId {
    FocusId::new("sokkel.palette")
}
fn menu_stop() -> FocusId {
    FocusId::new("sokkel.menu")
}
/// The drawer, as a focus layer: Tab stays inside it while it is open.
fn drawer_layer() -> FocusId {
    FocusId::new("sokkel.drawer")
}
fn account_stop() -> FocusId {
    FocusId::new("sokkel.account")
}
fn home_stop() -> FocusId {
    FocusId::new("sokkel.home")
}
fn foot_item_stop(k: usize) -> FocusId {
    FocusId::new("sokkel.foot-item").child(k as u64)
}
fn edge_stop() -> FocusId {
    FocusId::new("sokkel.rail-edge")
}
fn rail_back_stop() -> FocusId {
    FocusId::new("sokkel.rail-back")
}
fn panel_toggle_stop() -> FocusId {
    FocusId::new("sokkel.panel-toggle")
}
fn panel_edge_stop() -> FocusId {
    FocusId::new("sokkel.panel-edge")
}
fn panel_tab_stop(k: usize) -> FocusId {
    FocusId::new("sokkel.panel-tab").child(k as u64)
}
fn panel_add_stop() -> FocusId {
    FocusId::new("sokkel.panel-add")
}
fn panel_more_stop() -> FocusId {
    FocusId::new("sokkel.panel-more")
}
fn strip_tab_stop(k: usize) -> FocusId {
    FocusId::new("sokkel.panel-strip").child(k as u64)
}
fn banner_stop(k: usize) -> FocusId {
    FocusId::new("sokkel.banner").child(k as u64)
}
fn entry_stop(g: usize, e: usize) -> FocusId {
    FocusId::new("sokkel.rail").child((g as u64) << 32 | e as u64)
}
fn fold_stop(g: usize, e: usize) -> FocusId {
    FocusId::new("sokkel.rail-fold").child((g as u64) << 32 | e as u64)
}
fn more_stop(g: usize, e: usize) -> FocusId {
    FocusId::new("sokkel.rail-more").child((g as u64) << 32 | e as u64)
}

/// The rail's entries as stops, each followed by its fold button and its more button.
fn rail_stops(focus: &mut Focus, shell: &ShellState) {
    for &((g, e), r) in shell.entries() {
        focus.stop(entry_stop(g, e), r);
        if let Some((_, f)) = shell.rail_folds().iter().find(|(k, _)| *k == (g, e)) {
            focus.stop(fold_stop(g, e), *f);
        }
        if let Some((_, m)) = shell.rail_more().iter().find(|(k, _)| *k == (g, e)) {
            focus.stop(more_stop(g, e), *m);
        }
    }
}

/// The side panel's head as `app` gives it this frame: none without tabs.
fn panel_head_of<'l, A: ShellApp>(app: &A, look: &'l Look) -> Option<crate::side_panel::SidePanel<'l>> {
    let tabs = app.panel_tabs();
    (!tabs.is_empty()).then(|| {
        crate::side_panel::SidePanel::new(look, tabs)
            .active(app.panel_tab())
            .sole_tab(app.panel_sole_tab())
            .add_button(app.panel_add())
            .menu(app.panel_menu())
    })
}

/// The banner as `app` gives it this frame, the ring on the control keyboard focus is on.
fn banner_of<'l, A: ShellApp>(app: &A, look: &'l Look, focus: &Focus) -> Option<crate::banner::Banner<'l>> {
    let (tone, words) = app.banner()?;
    let b = crate::banner::Banner::new(look, tone, words)
        .actions(app.banner_actions())
        .dismiss(app.banner_dismissible());
    let ring = b
        .stops()
        .into_iter()
        .enumerate()
        .find(|(k, _)| focus.ring(banner_stop(*k)))
        .map(|(_, h)| h);
    Some(b.focused(ring))
}

/// A [`ShellApp`] with the frame the runtime keeps for it.
struct Host<A> {
    app: A,
    look: Look,
    shell: ShellState,
    layer: Layer,
    palette: PaletteState,
    palette_at: Option<Rect>,
    settings: SettingsState,
    settings_at: Option<Rect>,
    width: Width,
    mouse: bool,
    account: MenuState,
    flyout: MenuState,
    window: Rect,
    keys: Shortcuts<Act>,
    now: u64,
    /// The app's command still running, and since when.
    running: Option<(String, u64)>,
    /// The palette's query as last seen and when it changed, and the query last asked of the
    /// app's search and when.
    typed: (String, u64),
    asked: Option<(String, u64)>,
    /// Where the look is kept, and the look last kept there.
    kept: Option<std::path::PathBuf>,
    worn: (String, Scheme, Density),
    /// The rail's width as last kept (a width its edge left).
    rail_kept: Option<u16>,
    focus: Focus,
    hover: Option<Position>,
    /// The routes behind this one, and the one shown.
    history: Vec<String>,
    route: String,
    going_back: bool,
    /// The routes Back left, to go forward to again; a new route clears them, as a browser does.
    forward: Vec<String>,
    going_forward: bool,
    /// An arrow went along the routes: focus stays where it was.
    stay: bool,
    /// The page's first stop gets focus after this frame (a route change), unless the page put it
    /// on a stop of its own while it drew (`page_put`).
    to_page: bool,
    page_put: bool,
    page_mark: usize,
    /// What had focus when a layer opened, to get it back when it closes.
    opened_from: Option<FocusId>,
    was_open: bool,
    /// The page's scroll, its view on screen, and its rows.
    scroll: u16,
    view: Rect,
    rows: u16,
    /// A command that asked for the terminal ([`Ran::Suspend`]), waiting for the runtime to give
    /// it back; and whether the app is done ([`Ran::Quit`]).
    outside: Option<String>,
    quit: bool,
    /// The side panel's scroll, where its content is taller than the panel.
    panel_scroll: crate::scroll::Scroll,
    /// The drawer was drawn last frame: its focus layer is open.
    in_drawer: bool,
    /// Whether a screen's panel the shell holds is open, by the screen panel's id.
    held_panel: Option<(String, bool)>,
}

/// Run `app` in sokkel's frame, starting in `look`, or in the look it kept when it has an
/// [`ShellApp::id`] and no `light` or `dark` among the arguments.
pub fn run_shell(app: impl ShellApp, look: Look) -> std::io::Result<()> {
    let kept = app.kept_path();
    let asked = std::env::args().any(|a| a == "light" || a == "dark");
    let look = match &kept {
        Some(path) if !asked => read_look(path, &look).unwrap_or(look),
        _ => look,
    };
    let rail = kept.as_deref().and_then(read_rail_size);
    let mut host = Host::new(app, look, kept);
    host.shell.rail_size = rail;
    host.rail_kept = rail;
    run(&mut host)
}

/// One frame of `app` in a `cols` by `rows` window, after `setup` (the rail collapsed, the
/// drawer open) and the `keys` given, a tenth of a second apart: what a test or a specimen looks
/// at, with nothing kept.
pub fn shot(
    app: impl ShellApp,
    look: Look,
    (cols, rows): (u16, u16),
    setup: impl FnOnce(&mut ShellState),
    keys: &[KeyPress],
) -> Buffer {
    let mut host = Host::new(app, look, None);
    setup(&mut host.shell);
    let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(cols, rows)).expect("a test terminal");
    let frame = |term: &mut ratatui::Terminal<ratatui::backend::TestBackend>, host: &mut Host<_>| {
        term.draw(|f| {
            host.draw(f);
            host.look.finish(f.buffer_mut());
        })
        .expect("a frame");
    };
    frame(&mut term, &mut host);
    for (n, key) in keys.iter().enumerate() {
        host.tick(n as u64 * 100);
        if host.wants_outside() {
            host.outside();
        }
        host.key(*key);
        host.tick(n as u64 * 100 + 50);
        if host.wants_outside() {
            host.outside();
        }
        frame(&mut term, &mut host);
    }
    term.backend().buffer().clone()
}

impl<A: ShellApp> Host<A> {
    /// A key for the toasts: F6 into them, or any key while they have focus. True when taken.
    fn toast_key(&mut self, key: KeyPress) -> bool {
        let words = crate::toast::ToastWords::default();
        let Some(t) = self.app.toaster() else { return false };
        let event = if t.focused() {
            t.handle(key)
        } else if key.is(Key::F(6)) && t.enter() {
            crate::toast::ToastEvent::Moved
        } else {
            return false;
        };
        let tip = t.tip(&words);
        self.shell.said = tip;
        if matches!(
            event,
            crate::toast::ToastEvent::Action(_) | crate::toast::ToastEvent::Closed(_)
        ) {
            self.app.toast_event(event);
        }
        true
    }

    /// A press on a toast's action or close. True when it landed on one.
    fn toast_press(&mut self, p: Pointer) -> bool {
        let view = self.view;
        let look = &self.look;
        let Some(t) = self.app.toaster() else { return false };
        let event = crate::toast::ToastStack::new(look, t).pointer(view, p);
        if let crate::toast::ToastEvent::Closed(id) = event {
            t.close(id);
        }
        if event == crate::toast::ToastEvent::Ignored {
            return false;
        }
        self.app.toast_event(event);
        true
    }

    fn new(app: A, look: Look, kept: Option<std::path::PathBuf>) -> Host<A> {
        let mut host = Host {
            kept,
            worn: (look.theme().to_string(), look.scheme(), look.density()),
            rail_kept: None,
            app,
            look,
            shell: ShellState::default(),
            layer: Layer::None,
            palette: PaletteState::default(),
            palette_at: None,
            settings: SettingsState::default(),
            settings_at: None,
            width: Width::Wide,
            mouse: true,
            account: MenuState::default(),
            flyout: MenuState::default(),
            window: Rect::default(),
            keys: Shortcuts::new(),
            now: 0,
            running: None,
            typed: (String::new(), 0),
            asked: None,
            focus: Focus::new(),
            hover: None,
            history: Vec::new(),
            route: String::new(),
            going_back: false,
            forward: Vec::new(),
            going_forward: false,
            stay: false,
            // The first page takes focus as any page a route opens does, routed or not.
            to_page: true,
            page_put: false,
            page_mark: 0,
            opened_from: None,
            was_open: false,
            scroll: 0,
            view: Rect::default(),
            rows: 0,
            outside: None,
            quit: false,
            panel_scroll: crate::scroll::Scroll::default(),
            in_drawer: false,
            held_panel: None,
        };
        host.route = host.app.route();
        host.shell.kiosk = host.app.kiosk();
        host.keys = host.registry();
        host
    }

    /// A rail entry chosen: a collapsed parent opens its flyout, any other goes to the app.
    fn entry(&mut self, g: usize, e: usize) {
        let rail = self.app.chrome(&self.look).rail;
        let children = rail.children(g, e);
        // A collapsed rail or a strip opens a parent's children in a flyout beside it.
        if (self.shell.collapsed || self.shell.rail_collapsed() || rail.is_strip())
            && !self.shell.drawer
            && !children.is_empty()
        {
            self.layer = Layer::Flyout(g, e);
            self.flyout = MenuState {
                open: true,
                highlight: 0,
                sub: None,
            };
            return;
        }
        self.shell.drawer = false;
        self.app.entry(g, e);
    }

    /// Open a rail entry's menu under its more button, the first item highlighted.
    fn open_entry_menu(&mut self, g: usize, e: usize) {
        let rows = self
            .app
            .chrome(&self.look)
            .rail
            .entry(g, e)
            .map(|x| x.actions.clone())
            .unwrap_or_default();
        if !rows.iter().any(|r| !matches!(r, PopupRow::Separator)) {
            return;
        }
        self.open(Layer::EntryMenu(g, e));
        self.flyout = MenuState {
            open: true,
            highlight: crate::popup::stops(&rows).first().copied().unwrap_or(0),
            sub: None,
        };
    }

    /// A rail entry's menu and where it opens: under its more button, its end at the row's end.
    fn entry_menu(&self, g: usize, e: usize) -> Option<(DropdownMenu<'_>, Rect)> {
        let anchor = self.shell.rail_more().iter().find(|(k, _)| *k == (g, e))?.1;
        let menu = self.app.chrome(&self.look).rail.entry_menu(g, e)?;
        Some((menu, anchor))
    }

    /// What a rail entry's menu did: a row chosen goes to the app; either way, closed, focus goes
    /// back on its more button.
    fn entry_menu_event(&mut self, g: usize, e: usize, event: MenuEvent) {
        match event {
            MenuEvent::Closed => {
                self.layer = Layer::None;
                self.focus.set(more_stop(g, e));
            }
            MenuEvent::Action(i, sub) => {
                self.layer = Layer::None;
                self.focus.set(more_stop(g, e));
                self.app.rail_action(g, e, i, sub);
            }
            _ => {}
        }
    }

    /// The flyout's menu: the parent's children, and the anchor it opens at, beside the rail.
    fn flyout_menu(&self, g: usize, e: usize) -> (DropdownMenu<'_>, Vec<usize>, Rect) {
        let children = self.app.chrome(&self.look).rail.children(g, e);
        let at = self
            .shell
            .entries()
            .iter()
            .find(|(k, _)| *k == (g, e))
            .map_or(Rect::default(), |(_, r)| *r);
        let anchor = Rect::new(at.right() + 1, at.y.saturating_sub(1), 1, 1);
        let places = children.iter().map(|(k, _)| *k).collect();
        let rows = children.into_iter().map(|(_, label)| Item::new(label).into());
        (DropdownMenu::new(&self.look, rows), places, anchor)
    }

    fn flyout_event(&mut self, g: usize, event: MenuEvent, places: &[usize]) {
        match event {
            MenuEvent::Closed => self.layer = Layer::None,
            MenuEvent::Action(i, _) => {
                self.layer = Layer::None;
                if let Some(&k) = places.get(i) {
                    self.app.entry(g, k);
                }
            }
            _ => {}
        }
    }

    /// Back: the settings close first, else the route before this one.
    fn back(&mut self) -> bool {
        if self.layer == Layer::Settings {
            self.layer = Layer::None;
            return true;
        }
        self.go_back()
    }

    /// Back along the routes, the one left kept for Forward.
    fn go_back(&mut self) -> bool {
        match self.history.pop() {
            Some(route) => {
                self.going_back = true;
                self.forward.push(self.route.clone());
                self.app.go(&route);
                true
            }
            None => false,
        }
    }

    /// Whether a control on the page keeps the arrows (not one of the frame's: the rail's entries
    /// and edge, the search, the palette's button, the account; nor a stop that passes them).
    fn page_focused(&self) -> bool {
        let Some(id) = self.focus.current() else {
            return false;
        };
        // A stop that lets the arrows it leaves go on (a table with no use for them).
        if self.focus.passes_arrows() {
            return false;
        }
        let frame = [
            search_stop(),
            palette_stop(),
            panel_toggle_stop(),
            account_stop(),
            home_stop(),
            edge_stop(),
        ];
        let entry = self.shell.entries().iter().any(|&((g, e), _)| entry_stop(g, e) == id)
            || self.shell.rail_folds().iter().any(|&((g, e), _)| fold_stop(g, e) == id)
            || self.shell.rail_more().iter().any(|&((g, e), _)| more_stop(g, e) == id);
        let foot = self.shell.foot_items().iter().any(|&(k, _)| foot_item_stop(k) == id);
        !frame.contains(&id) && !entry && !foot
    }

    /// A tab of the panel's strip pressed: it raises the sheet on that tab, or switches the sheet
    /// to it; the open tab lowers it.
    fn press_strip_tab(&mut self, k: usize) {
        let open = self.panel_open_width().is_some();
        if open && k == self.app.panel_tab() {
            self.close_the_panel();
            return;
        }
        if k != self.app.panel_tab() {
            self.app.show_panel_tab(k);
        }
        if !open {
            self.open_the_panel();
        }
    }

    /// The side panel's width while it is open, or None while it is closed: a screen's panel
    /// (parts/shell-panel) as it or the shell holds it, else the app's own.
    fn panel_open_width(&self) -> Option<u16> {
        match self.app.shell_panel() {
            Some(sp) => {
                let open = sp.held_open().unwrap_or_else(|| {
                    self.held_panel.as_ref().filter(|(id, _)| id == sp.id()).map_or_else(
                        || crate::shell_panel::ShellPanel::opens_at(self.window.width),
                        |&(_, o)| o,
                    )
                });
                open.then(|| sp.columns())
            }
            None => self.app.panel_width(),
        }
    }

    /// A screen's panel the shell holds, kept by its id; the first frame it is handed, open from lg.
    fn hold_panel(&mut self, window: Rect) {
        self.held_panel = match self.app.shell_panel() {
            Some(sp) if sp.held_open().is_none() => match self.held_panel.take() {
                Some((id, open)) if id == sp.id() => Some((id, open)),
                _ => Some((
                    sp.id().to_string(),
                    crate::shell_panel::ShellPanel::opens_at(window.width),
                )),
            },
            _ => None,
        };
    }

    fn set_held_panel(&mut self, open: bool) {
        if let Some((_, o)) = self.held_panel.as_mut() {
            *o = open;
        }
    }

    /// The side panel closed (`onOpenChange(false)`): the shell's own flag for a screen's panel it
    /// holds, and the app told.
    fn close_the_panel(&mut self) {
        self.set_held_panel(false);
        self.app.close_panel();
    }

    /// The side panel opened (`onOpenChange(true)`).
    fn open_the_panel(&mut self) {
        self.set_held_panel(true);
        self.app.open_panel();
    }

    /// The frame's words: the panel toggle named by a screen's panel while one is handed.
    fn shell_words(&self) -> crate::shell::ShellWords {
        let mut words = crate::shell::ShellWords::default();
        if let Some(sp) = self.app.shell_panel() {
            words.show_panel = sp.get_words().show.clone();
            words.hide_panel = sp.get_words().hide.clone();
        }
        words
    }

    /// The panel toggle: the side panel shown, or hidden while it shows.
    fn toggle_panel(&mut self) {
        if self.panel_open_width().is_some() {
            self.close_the_panel();
        } else {
            self.open_the_panel();
        }
    }

    /// Forward to a route Back left.
    fn go_forward(&mut self) -> bool {
        match self.forward.pop() {
            Some(route) => {
                self.going_forward = true;
                self.app.go(&route);
                true
            }
            None => false,
        }
    }

    /// The frame and the page, once: the shell, the frame's stops, the page with its own, the
    /// account last, the drawer, the app's layer.
    fn draw_frame(&mut self, f: &mut Frame) {
        // A new route: the one left goes on the history (unless Back left it), and focus moves to
        // the new page once it has named its stops.
        let route = self.app.route();
        if route != self.route {
            let left = std::mem::replace(&mut self.route, route);
            if !self.going_back && !left.is_empty() {
                self.history.push(left);
            }
            // A route reached neither by Back nor by Forward clears what Forward had.
            if !self.going_back && !self.going_forward {
                self.forward.clear();
            }
            // Focus moves to the new page, unless an arrow went there from the frame.
            self.to_page = !self.stay;
        }
        self.stay = false;
        self.going_back = false;
        self.going_forward = false;
        // A layer opening keeps what had focus; closing gives it back.
        let open = self.layer != Layer::None || self.app.layer_open();
        if open && !self.was_open {
            self.opened_from = self.focus.current();
        } else if !open
            && self.was_open
            && let Some(id) = self.opened_from.take()
        {
            self.focus.set(id);
        }
        self.was_open = open;
        self.hold_panel(f.area());
        let look = &self.look;
        let window = f.area();
        // The ring goes where the keyboard left focus, from the last frame's stops.
        self.shell.rail_focus = self
            .shell
            .entries()
            .iter()
            .map(|(e, _)| *e)
            .find(|&(g, e)| self.focus.ring(entry_stop(g, e)));
        self.shell.rail_fold_focus = self
            .shell
            .rail_folds()
            .iter()
            .map(|(e, _)| *e)
            .find(|&(g, e)| self.focus.ring(fold_stop(g, e)));
        self.shell.rail_more_focus = self
            .shell
            .rail_more()
            .iter()
            .map(|(e, _)| *e)
            .find(|&(g, e)| self.focus.ring(more_stop(g, e)));
        self.shell.rail_menu = match self.layer {
            Layer::EntryMenu(g, e) => Some((g, e)),
            _ => None,
        };
        self.shell.edge_focus = self.focus.ring(edge_stop());
        self.shell.panel_edge_focus = self.focus.ring(panel_edge_stop());
        self.shell.panel_toggle_focus = self.focus.ring(panel_toggle_stop());
        self.shell.rail_back_focus = self.focus.ring(rail_back_stop());
        self.shell.home_focus = self.focus.ring(home_stop());
        self.shell.account_focus = self.focus.ring(account_stop());
        self.shell.foot_focus = self
            .shell
            .foot_items()
            .iter()
            .map(|(k, _)| *k)
            .find(|&k| self.focus.ring(foot_item_stop(k)));
        self.shell.panel_tab_focus = self
            .shell
            .panel_tabs()
            .iter()
            .map(|(k, _)| *k)
            .find(|&k| self.focus.ring(panel_tab_stop(k)));
        self.shell.panel_button_focus = if self.focus.ring(panel_add_stop()) {
            Some(crate::side_panel::SidePanelHit::Add)
        } else if self.focus.ring(panel_more_stop()) {
            Some(crate::side_panel::SidePanelHit::More)
        } else {
            None
        };
        self.shell.strip_focus = self
            .shell
            .strip_tabs()
            .iter()
            .map(|(k, _)| *k)
            .find(|&k| self.focus.ring(strip_tab_stop(k)));
        self.shell.top_focus = if self.focus.ring(palette_stop()) {
            crate::top_bar::TopBarFocus::Palette
        } else if self.focus.ring(menu_stop()) {
            crate::top_bar::TopBarFocus::Menu
        } else {
            crate::top_bar::TopBarFocus::None
        };
        self.shell.note = self
            .keys
            .pending()
            .map(|c| format!("{c} {} …", ShortcutWords::default().then));
        let page = {
            let chrome = self.app.chrome(look);
            let banner = banner_of(&self.app, look, &self.focus);
            Shell::new(look, chrome.rail, chrome.top, chrome.foot)
                .rail_mode(self.app.rail_mode())
                .banner(banner)
                .panel(self.panel_open_width())
                .panel_head(panel_head_of(&self.app, look))
                .panel_toggle(self.app.panel_toggle() || self.app.shell_panel().is_some())
                .words(self.shell_words())
                .tip(self.app.tip())
                .panel_strip(self.app.panel_strip())
                .page_needs(self.app.page_width())
                .page_flush(self.app.page_flush())
                .render(window, f.buffer_mut(), &mut self.shell)
        };
        // The drawer is a layer of focus while it is drawn: Tab and Shift+Tab stay inside it, and
        // closing it gives focus back to what opened it (the menu button, from the keyboard).
        let drawer = self.shell.drawer_shown();
        if drawer && !self.in_drawer {
            self.focus.open_layer(drawer_layer(), None);
        } else if !drawer && self.in_drawer && self.focus.top_layer() == Some(drawer_layer()) {
            self.focus.close_layer();
        }
        self.in_drawer = drawer;
        self.focus.begin();
        // The top bar's menu button below md, before its search (parts/top-bar).
        if let Some(r) = self.shell.menu_area() {
            self.focus.stop(menu_stop(), r);
        }
        if !self.shell.drawer {
            // The link home first, as the rail's keyboard list has it.
            if let Some(r) = self.shell.home_area() {
                self.focus.stop(home_stop(), r);
                self.ring_mark(f, home_stop(), r);
            }
            if let Some(r) = self.shell.rail_back_area() {
                self.focus.stop(rail_back_stop(), r);
            }
            rail_stops(&mut self.focus, &self.shell);
            // The rail's edge, after its entries: keys resize the rail.
            if let Some(r) = self.shell.edge_area() {
                self.focus.stop(edge_stop(), r);
            }
        }
        if let Some(r) = self.shell.search_area() {
            self.focus.text_stop(search_stop(), r);
        }
        if let Some(r) = self.shell.palette_area() {
            self.focus.stop(palette_stop(), r);
        }
        // The panel toggle, at the top bar's end or in the panel head's corner.
        if let Some(r) = self.shell.panel_toggle_area() {
            self.focus.stop(panel_toggle_stop(), r);
        }
        // The banner's actions and its dismiss, in the row's order.
        if let (Some(b), Some(row)) = (self.banner_part(), self.shell.banner_area()) {
            let l = b.layout(row);
            for (k, hit) in b.stops().into_iter().enumerate() {
                let r = match hit {
                    crate::banner::BannerHit::Action(a) => l.actions.iter().find(|(i, _)| *i == a).map(|(_, r)| *r),
                    crate::banner::BannerHit::Dismiss => l.dismiss,
                };
                if let Some(r) = r {
                    self.focus.stop(banner_stop(k), r);
                }
            }
        }
        let active = self.layer == Layer::None && !self.shell.searching && !self.shell.drawer;
        let panel_width = self.panel_open_width();
        let mut cx = Cx {
            look,
            window,
            focus: &mut self.focus,
            hover: self.hover.filter(|_| active),
            active,
            now: self.now,
        };
        // The rail's body, drawn by the app in the rail's room for it.
        if !self.shell.drawer
            && let Some(r) = self.shell.rail_body_area()
        {
            self.app.rail_body(f, r, &mut cx);
        }
        self.page_mark = cx.focus.mark();
        let before = cx.focus.current();
        // A page taller than its view is drawn whole off screen, its stops named where they stand
        // in it, and shown from the scroll; presses are moved by the scroll to match.
        let rows = self
            .app
            .page_rows(look, page.width)
            .unwrap_or(page.height)
            .max(page.height);
        // A page with no room (below md the side panel covers it) is not drawn, nor its scroller.
        let rows = if page.height == 0 || page.width == 0 { 0 } else { rows };
        self.rows = rows;
        self.view = page;
        if rows == 0 {
            self.scroll = 0;
        } else if rows > page.height {
            self.scroll = self.scroll.min(rows - page.height);
            cx.hover = cx
                .hover
                .filter(|p| page.contains(*p))
                .map(|p| Position::new(p.x, p.y + self.scroll));
            let tall = Rect { height: rows, ..page };
            let whole = Rect::new(0, 0, window.width, page.y + rows);
            let mut off = ratatui::Terminal::new(ratatui::backend::TestBackend::new(whole.width, whole.height))
                .expect("an off-screen page");
            let ground = Style::new().bg(look.token("background")).fg(look.token("foreground"));
            let app = &mut self.app;
            off.draw(|g| {
                g.buffer_mut().set_style(tall, ground);
                app.page(g, tall, &mut cx);
            })
            .expect("the page");
            let src = off.backend().buffer();
            for y in 0..page.height {
                for x in page.x..page.right() {
                    f.buffer_mut()[(x, page.y + y)] = src[(x, page.y + y + self.scroll)].clone();
                }
            }
            // The scroller, in the column after the page.
            let x = page.right().min(window.right().saturating_sub(1));
            let glyphs = look.glyphs();
            let len = ((page.height as u32 * page.height as u32) / rows as u32).max(1) as u16;
            let end = rows - page.height;
            let at = (self.scroll as u32 * (page.height - len) as u32 / end.max(1) as u32) as u16;
            for k in 0..page.height {
                let (g, c) = if (at..at + len).contains(&k) {
                    (glyphs.scroll_thumb, look.color("muted-foreground"))
                } else {
                    (glyphs.scroll_track, look.color("border"))
                };
                f.buffer_mut()[(x, page.y + k)].set_symbol(g).set_fg(look.terminal(c));
            }
        } else {
            self.scroll = 0;
            self.app.page(f, page, &mut cx);
        }
        // A part of the new page that moved the focus into it itself (a markdown view opened at a
        // line) keeps it (patterns/shell, 0.38.11).
        self.page_put = cx.focus.current() != before
            && cx
                .focus
                .current()
                .is_some_and(|id| cx.focus.named_after(self.page_mark, id));
        // In a frame with no foot, a tip or the note over the content's foot rows, over the page.
        {
            let chrome = self.app.chrome(look);
            Shell::new(look, chrome.rail, chrome.top, chrome.foot).render_tip(f.buffer_mut(), &self.shell);
        }
        // Below lg the side panel is a sheet over the page: the page under the scrim, out of
        // reach, the sheet drawn over it.
        if self.shell.panel_sheet().is_some() {
            cx.focus.forget_after(self.page_mark);
            look.scrim(f.buffer_mut(), window);
            let chrome = self.app.chrome(look);
            Shell::new(look, chrome.rail, chrome.top, chrome.foot)
                .panel(panel_width)
                .panel_head(panel_head_of(&self.app, look))
                .panel_strip(self.app.panel_strip())
                .render_panel(f.buffer_mut(), &mut self.shell);
        }
        // The side panel's edge and its tabs, then its content's stops.
        if let Some(r) = self.shell.panel_edge_area() {
            cx.focus.stop(panel_edge_stop(), r);
        }
        for &(k, r) in self.shell.panel_tabs() {
            cx.focus.stop(panel_tab_stop(k), r);
        }
        if let Some(r) = self.shell.panel_add_area() {
            cx.focus.stop(panel_add_stop(), r);
        }
        if let Some(r) = self.shell.panel_more_area() {
            cx.focus.stop(panel_more_stop(), r);
        }
        // The side panel, after the page: its stops follow the page's. Taller than the panel, its
        // content is drawn whole off screen and shown from its scroll, as the page is.
        if let Some(r) = self.shell.panel_area() {
            let rows = self
                .app
                .panel_rows(look, r.width)
                .filter(|&n| n > r.height)
                .and_then(|_| self.app.panel_rows(look, r.width.saturating_sub(1)))
                .filter(|&n| n > r.height);
            match rows {
                Some(rows) => {
                    let mut scroll = self.panel_scroll;
                    let room = crate::scroll::Scroll::content_area(r, rows);
                    let top = scroll.top.min(rows - r.height);
                    let shown = Rect::new(room.x, r.y, room.width, r.height);
                    cx.hover = self
                        .hover
                        .filter(|p| active && shown.contains(*p))
                        .map(|p| Position::new(p.x, p.y + top));
                    let app = &mut self.app;
                    scroll.render(look, f.buffer_mut(), r, rows, |buf, room| {
                        let whole = Rect::new(0, 0, room.right(), room.bottom());
                        let mut off =
                            ratatui::Terminal::new(ratatui::backend::TestBackend::new(whole.width, whole.height))
                                .expect("an off-screen panel");
                        off.draw(|g| {
                            for y in room.top()..room.bottom() {
                                for x in room.left()..room.right() {
                                    g.buffer_mut()[(x, y)] = buf[(x, y)].clone();
                                }
                            }
                            app.panel(g, room, &mut cx);
                        })
                        .expect("the panel");
                        let src = off.backend().buffer();
                        for y in room.top()..room.bottom() {
                            for x in room.left()..room.right() {
                                buf[(x, y)] = src[(x, y)].clone();
                            }
                        }
                    });
                    self.panel_scroll = scroll;
                }
                None => {
                    self.panel_scroll = crate::scroll::Scroll::default();
                    self.app.panel(f, r, &mut cx);
                }
            }
        } else {
            self.panel_scroll = crate::scroll::Scroll::default();
        }
        // The panel's strip, after the panel: one stop, the tab focus is on or else the shown one
        // (the arrows move along the others).
        if !self.shell.drawer {
            let tabs = self.shell.strip_tabs();
            let on = tabs
                .iter()
                .find(|(k, _)| self.focus.is(strip_tab_stop(*k)))
                .or_else(|| tabs.iter().find(|(k, _)| *k == self.app.panel_tab()))
                .copied();
            if let Some((k, r)) = on {
                self.focus.stop(strip_tab_stop(k), r);
            }
        }
        // The foot's other items, then the account under them.
        if !self.shell.drawer {
            for &(k, r) in self.shell.foot_items() {
                self.focus.stop(foot_item_stop(k), r);
            }
        }
        if let Some(r) = self.shell.account() {
            self.focus.stop(account_stop(), r);
            if self.focus.ring(account_stop()) {
                let ring = look.color("ring");
                f.buffer_mut()[(r.x, r.y)]
                    .set_symbol(look.glyphs().focus_mark)
                    .set_fg(look.terminal(ring));
            }
        }
        if self.shell.drawer {
            look.scrim(f.buffer_mut(), window);
        }
        {
            let chrome = self.app.chrome(look);
            Shell::new(look, chrome.rail, chrome.top, chrome.foot).render_drawer(f.buffer_mut(), &mut self.shell);
        }
        if self.in_drawer {
            self.focus.enter_layer(drawer_layer());
            if let Some(r) = self.shell.home_area() {
                self.focus.stop(home_stop(), r);
                self.ring_mark(f, home_stop(), r);
            }
            rail_stops(&mut self.focus, &self.shell);
            // The foot's items and the account in the drawer's foot, after its entries, as in the
            // rail's foot.
            for &(k, r) in self.shell.foot_items() {
                self.focus.stop(foot_item_stop(k), r);
            }
            if let Some(r) = self.shell.account() {
                self.focus.stop(account_stop(), r);
                if self.focus.ring(account_stop()) {
                    let ring = self.look.color("ring");
                    f.buffer_mut()[(r.x, r.y)]
                        .set_symbol(self.look.glyphs().focus_mark)
                        .set_fg(self.look.terminal(ring));
                }
            }
            self.focus.leave_layer();
        }
        self.focus.end();
        // Keyboard focus on a page stop out of view: the page scrolls to it.
        if self.rows > self.view.height
            && self.focus.input_kind() == crate::focus::InputKind::Keyboard
            && let Some(r) = self.focus.current().and_then(|id| self.focus.area_of(id))
            && r.y >= self.view.y
            && r.x >= self.view.x
            && r.x < self.view.right()
        {
            let top = self.view.y + self.scroll;
            if r.y < top {
                self.scroll -= top - r.y;
            } else if r.bottom() > top + self.view.height {
                self.scroll += r.bottom() - (top + self.view.height);
            }
        }
        // Keyboard focus on a panel stop out of view: the panel scrolls to it.
        let panel = self.panel_scroll.view();
        if self.panel_scroll.overflows()
            && self.focus.input_kind() == crate::focus::InputKind::Keyboard
            && let Some(r) = self.focus.current().and_then(|id| self.focus.area_of(id))
            && r.x >= panel.x
            && r.x < panel.right()
            && r.y >= panel.y
        {
            self.panel_scroll.reveal(r.y, r.height);
        }
        if self.to_page {
            self.to_page = false;
            if !self.page_put
                && let Some(id) = self.focus.first_after(self.page_mark)
            {
                self.focus.set(id);
            }
        }
        if self.app.layer_open() {
            if self.app.layer_scrim() {
                look.scrim(f.buffer_mut(), window);
            }
            let mut cx = Cx {
                look,
                window,
                focus: &mut self.focus,
                hover: self.hover,
                active: self.layer == Layer::None,
                now: self.now,
            };
            self.app.layer(f, &mut cx);
        }
    }

    /// The banner as the app gives it this frame: its words, actions and dismiss, the ring on the
    /// one of its controls keyboard focus is on.
    fn banner_part(&self) -> Option<crate::banner::Banner<'_>> {
        banner_of(&self.app, &self.look, &self.focus)
    }

    /// A press on one of the banner's controls, or Enter or Space on it.
    fn banner_press(&mut self, hit: crate::banner::BannerHit) {
        match hit {
            crate::banner::BannerHit::Action(k) => self.app.banner_action(k),
            crate::banner::BannerHit::Dismiss => self.app.banner_open_change(false),
        }
    }

    /// A key on one of the frame's own stops: Enter or Space acts, the arrows move along the
    /// rail. True when the frame took it.
    fn frame_key(&mut self, key: KeyPress) -> bool {
        // A parent's fold button: Enter or Space folds or unfolds it.
        if key.is_press()
            && let Some((g, e)) = self
                .shell
                .rail_folds()
                .iter()
                .map(|(k, _)| *k)
                .find(|&(g, e)| self.focus.is(fold_stop(g, e)))
        {
            self.app.fold(g, e);
            return true;
        }
        // An entry's more button: Enter, Space or Down opens its menu.
        if (key.is_press() || key.is(Key::Down))
            && let Some((g, e)) = self
                .shell
                .rail_more()
                .iter()
                .map(|(k, _)| *k)
                .find(|&(g, e)| self.focus.is(more_stop(g, e)))
        {
            self.open_entry_menu(g, e);
            return true;
        }
        let entries: Vec<(usize, usize)> = self.shell.entries().iter().map(|(e, _)| *e).collect();
        let on = entries.iter().position(|&(g, e)| self.focus.is(entry_stop(g, e)));
        if let Some(i) = on
            && self.rail_fold_key(entries[i], key)
        {
            return true;
        }
        if let Some(i) = on {
            let to = match key.key {
                Key::Down => Some((i + 1).min(entries.len() - 1)),
                Key::Up => Some(i.saturating_sub(1)),
                Key::Home => Some(0),
                Key::End => Some(entries.len() - 1),
                _ => None,
            };
            if let Some(to) = to {
                self.focus.saw_key();
                let (g, e) = entries[to];
                self.focus.set(entry_stop(g, e));
                return true;
            }
            if key.is_press() {
                let (g, e) = entries[i];
                self.entry(g, e);
                return true;
            }
        }
        if self.focus.is(edge_stop()) && self.shell.edge_key(key) {
            self.focus.saw_key();
            return true;
        }
        if key.is_press() && self.focus.is(rail_back_stop()) {
            self.app.rail_view(crate::rail::RailView::Places);
            return true;
        }
        if self.focus.is(panel_edge_stop()) && self.shell.panel_edge_key(key) {
            self.focus.saw_key();
            return true;
        }
        let tab = self
            .shell
            .panel_tabs()
            .iter()
            .map(|(k, _)| *k)
            .find(|&k| self.focus.is(panel_tab_stop(k)));
        if let (Some(at), Some(head)) = (tab, panel_head_of(&self.app, &self.look)) {
            match head.key(at, key) {
                crate::side_panel::SidePanelEvent::Focus(k) => {
                    self.focus.saw_key();
                    self.focus.set(panel_tab_stop(k));
                    return true;
                }
                crate::side_panel::SidePanelEvent::Show(k) => {
                    self.app.show_panel_tab(k);
                    return true;
                }
                crate::side_panel::SidePanelEvent::Remove(k) => {
                    self.app.remove_panel_tab(k);
                    return true;
                }
                _ => {}
            }
        }
        let strip = self
            .shell
            .strip_tabs()
            .iter()
            .map(|(k, _)| *k)
            .find(|&k| self.focus.is(strip_tab_stop(k)));
        if let Some(at) = strip {
            let tabs = panel_head_of(&self.app, &self.look).map_or_else(Vec::new, |h| h.tabs().to_vec());
            match crate::side_panel::PanelStrip::new(&self.look, tabs).key(at, key) {
                crate::side_panel::SidePanelEvent::Focus(k) => {
                    self.focus.saw_key();
                    self.focus.set(strip_tab_stop(k));
                    return true;
                }
                crate::side_panel::SidePanelEvent::Show(k) => {
                    self.press_strip_tab(k);
                    return true;
                }
                _ => {}
            }
        }
        if key.is_press()
            && let Some(hit) = self.banner_part().and_then(|b| {
                b.stops()
                    .into_iter()
                    .enumerate()
                    .find(|(k, _)| self.focus.is(banner_stop(*k)))
                    .map(|(_, h)| h)
            })
        {
            self.banner_press(hit);
            return true;
        }
        if key.is_press() && self.focus.is(menu_stop()) {
            self.shell.toggle_drawer();
            return true;
        }
        if key.is_press() && self.focus.is(palette_stop()) {
            self.open(Layer::Palette);
            return true;
        }
        if key.is_press() && self.focus.is(panel_toggle_stop()) {
            self.toggle_panel();
            return true;
        }
        if key.is_press() && self.focus.is(panel_add_stop()) {
            self.app.add_panel_tab();
            return true;
        }
        if (key.is_press() || key.is(Key::Down)) && self.focus.is(panel_more_stop()) {
            self.open(Layer::PanelMenu);
            return true;
        }
        if key.is_press() && self.focus.is(account_stop()) {
            self.open(Layer::Account);
            return true;
        }
        if key.is_press()
            && let Some(k) = self
                .shell
                .foot_items()
                .iter()
                .map(|(k, _)| *k)
                .find(|&k| self.focus.is(foot_item_stop(k)))
        {
            self.foot_item(k);
            return true;
        }
        if key.is_press() && self.focus.is(home_stop()) {
            self.go_home();
            return true;
        }
        false
    }

    /// ArrowRight or ArrowLeft on an entry of the expanded rail (`RailParent`'s keys): Right
    /// unfolds a folded parent; Left folds an unfolded one, and from one of its entries folds it
    /// and moves focus to its row. The app folds it ([`ShellApp::fold`]). True when the rail took
    /// the key: on any parent or child, so the arrows go along the routes elsewhere only.
    fn rail_fold_key(&mut self, (g, e): (usize, usize), key: KeyPress) -> bool {
        if key.ctrl || key.alt || !matches!(key.key, Key::Left | Key::Right) {
            return false;
        }
        let (parent, holder) = {
            let rail = self.app.chrome(&self.look).rail;
            let collapsed =
                (self.shell.collapsed || self.shell.rail_collapsed() || rail.is_strip()) && !self.shell.drawer;
            let Some(group) = rail.group_list().get(g).filter(|_| !collapsed) else {
                return false;
            };
            let Some(entry) = group.entries.get(e) else {
                return false;
            };
            let holder = (entry.depth > 0)
                .then(|| (0..e).rev().find(|&k| group.entries[k].depth == 0))
                .flatten()
                .filter(|&k| group.entries[k].parent.is_some());
            (entry.parent, holder)
        };
        match (key.key, parent, holder) {
            (Key::Right, Some(false), _) | (Key::Left, Some(true), _) => {
                self.focus.saw_key();
                self.app.fold(g, e);
                true
            }
            (_, Some(_), _) => true,
            (Key::Left, None, Some(p)) => {
                self.focus.saw_key();
                self.app.fold(g, p);
                self.focus.set(entry_stop(g, p));
                true
            }
            (_, None, Some(_)) => true,
            _ => false,
        }
    }

    /// `,` or `.` on a rail entry in a group that reorders (`onReorder`): the entry moves a place
    /// up or down, focus staying on it, and the status line says where it went. True when the
    /// rail took the key: in such a group even at an end, so the key does nothing else there.
    fn rail_move(&mut self, key: KeyPress) -> bool {
        let Some(later) = key.place_move() else {
            return false;
        };
        let Some((g, e)) = self
            .shell
            .entries()
            .iter()
            .map(|(e, _)| *e)
            .find(|&(g, e)| self.focus.is(entry_stop(g, e)))
        else {
            return false;
        };
        let (m, said, reorders) = {
            let rail = self.app.chrome(&self.look).rail;
            let reorders = rail.group_list().get(g).is_some_and(|grp| grp.reorder);
            let m = rail.reorder(g, e, later);
            let said = m.as_ref().map(|m| rail.moved(m));
            (m, said, reorders)
        };
        if let Some(m) = m {
            let to = m.to;
            self.app.reorder(m);
            self.focus.saw_key();
            self.focus.set(entry_stop(g, to));
            self.shell.said = said;
        }
        reorders
    }

    /// One of the rail's foot items pressed: the app hears it, the drawer closing.
    fn foot_item(&mut self, k: usize) {
        self.shell.drawer = false;
        self.app.foot_item(k);
    }

    /// Keyboard focus on a frame stop drawn by the frame without a ring of its own: `focus-mark`
    /// in `ring` at its start, as on a rail entry.
    fn ring_mark(&self, f: &mut Frame, id: FocusId, r: Rect) {
        if self.focus.ring(id) {
            let look = &self.look;
            f.buffer_mut()[(r.x, r.y)]
                .set_symbol(look.glyphs().focus_mark)
                .set_fg(look.terminal(look.color("ring")));
        }
    }

    /// The link home pressed: the app goes to the rail's home route, the drawer closing.
    fn go_home(&mut self) {
        let route = self.app.chrome(&self.look).rail.home_route().map(String::from);
        if let Some(route) = route {
            self.shell.drawer = false;
            self.app.go(&route);
        }
    }

    /// Where the account menu opens: over the foot cell, or beside a strip, a column past its
    /// edge (the flyout's gap), its last row level with the foot (`stripAccount`).
    fn account_anchor(&self) -> Option<Rect> {
        let r = self.shell.account()?;
        Some(if self.app.chrome(&self.look).rail.is_strip() {
            Rect::new(r.right() + 1, r.bottom(), 1, 0)
        } else {
            r
        })
    }

    /// The runtime's shortcuts, then the app's.
    fn registry(&self) -> Shortcuts<Act> {
        let mut keys = Shortcuts::new()
            .bind(Binding::new(Keys::Mod('k'), Act::Palette, WORDS_PALETTE).under_layer())
            .bind(Binding::new(Keys::Char('?'), Act::Shortcuts, WORDS_SHORTCUTS))
            .bind(Binding::new(Keys::Char('/'), Act::Search, WORDS_SEARCH))
            .bind(Binding::new(Keys::Char(','), Act::Settings, WORDS_SETTINGS));
        for b in self.app.shortcuts() {
            let mut bound = Binding::new(b.keys, Act::App(b.action), b.does);
            bound.in_field = b.in_field;
            bound.under_layer = b.under_layer;
            keys = keys.bind(bound);
        }
        keys
    }

    fn act(&mut self, act: Act) {
        match act {
            Act::Palette => self.open(Layer::Palette),
            Act::Shortcuts => self.open(Layer::Shortcuts),
            Act::Settings => self.open(Layer::Settings),
            Act::Search => {
                if self.shell.focus_search() {
                    self.focus.saw_key();
                    self.focus.set(search_stop());
                    self.app.search(&self.shell.query.clone());
                } else {
                    // Below md the search gives way to the palette's button.
                    self.open(Layer::Palette);
                }
            }
            Act::App(id) => self.invoke(&id),
        }
    }

    /// The shortcuts dialog's lines: the keys as written, and what they do.
    fn shortcut_lines(&self) -> Vec<(String, String)> {
        let words = ShortcutWords::default();
        self.keys
            .bindings()
            .iter()
            .map(|b| (b.keys.label(&words), b.does.clone()))
            .chain([
                ("Tab".to_string(), WORDS_TAB.to_string()),
                ("Esc".to_string(), WORDS_BACK.to_string()),
                ("←".to_string(), WORDS_BACK.to_string()),
                ("→".to_string(), WORDS_FORWARD.to_string()),
                (Keys::Mod('q').label(&words), WORDS_QUIT.to_string()),
            ])
            .collect()
    }

    fn shortcuts_dialog(&self) -> Dialog<'_> {
        Dialog::new(&self.look, WORDS_SHORTCUTS)
            .width(DialogWidth::Sm)
            .focus(DialogFocus::Close)
            .window(self.width)
    }

    /// The palette as the runtime shows it: the app's commands and its own, its foot saying the
    /// app's name, Enter's verb and the keys that open it.
    fn palette_part(&self, query: &str) -> CommandPalette<'_> {
        let name = self.app.chrome(&self.look).rail.name().to_string();
        let (results, waiting, failed) = self.search_results(query);
        let mut groups = self.groups();
        groups.extend(results);
        CommandPalette::new(&self.look, groups)
            .width(self.app.palette_width())
            .window(self.width)
            .foot(name, Some(Keys::Mod('k')))
            .search_status(waiting, failed)
    }

    /// The app's search under the commands: its answer's groups (held when they answer an earlier
    /// query), how long the query has waited for its own answer, and whether that answer failed.
    fn search_results(&self, query: &str) -> (Vec<CommandGroup>, Option<u64>, bool) {
        let short = query.chars().count() < self.app.palette_search_options().min_query.max(1);
        if short || self.layer != Layer::Palette {
            return (Vec::new(), None, false);
        }
        let answer = self.app.palette_answer();
        let fresh = answer.as_ref().is_some_and(|a| a.query == query);
        // The wait runs from the change of the query, through the pause, to its answer.
        let waiting = (!fresh).then(|| self.now.saturating_sub(self.typed.1));
        let Some(answer) = answer else {
            return (Vec::new(), waiting, false);
        };
        if fresh && answer.failed {
            let retry = Command::new(SEARCH_RETRY, PaletteWords::default().retry).icon("↻");
            return (vec![CommandGroup::new("", [retry]).results()], None, true);
        }
        if answer.failed {
            return (Vec::new(), waiting, false);
        }
        let mut groups: Vec<CommandGroup> = answer.groups.into_iter().map(|g| g.results().held(!fresh)).collect();
        // A row at the list's foot sees all of them, while they answer this query.
        let any = groups.iter().any(|g| !g.commands.is_empty());
        if fresh && any && self.app.palette_search_options().see_all {
            let words = PaletteWords::default();
            let see = Command::new(SEARCH_SEE_ALL, words.see_all_for(query)).icon(self.look.glyphs().chevron);
            groups.push(CommandGroup::new("", [see]).results());
        }
        (groups, waiting, false)
    }

    fn groups(&self) -> Vec<CommandGroup> {
        let look = &self.look;
        let mut groups = self.app.commands();
        let themes = tokens::themes().into_iter().map(|t| {
            let c = Command::new(format!("{THEME}{t}"), format!("Theme: {t}")).icon("◐");
            if t == look.theme() { c.meta("now", None) } else { c }
        });
        let mut general = vec![
            Command::new(SETTINGS, "Settings").icon("⚙").hint(","),
            {
                let c = Command::new(GO_BACK, WORDS_BACK).icon("←").hint("←");
                if self.history.is_empty() {
                    c.disabled("Nothing to go back to")
                } else {
                    c
                }
            },
            {
                let c = Command::new(GO_FORWARD, WORDS_FORWARD).icon("→").hint("→");
                if self.forward.is_empty() {
                    c.disabled("Nothing to go forward to")
                } else {
                    c
                }
            },
            Command::new(SCHEME, "Switch light and dark").icon("◐"),
            Command::new(
                DENSITY,
                if look.density() == Density::Regular {
                    "Compact rows"
                } else {
                    "Regular rows"
                },
            )
            .icon("≡"),
            Command::new(
                RAIL,
                if self.shell.rail_folded() {
                    "Expand the rail"
                } else {
                    "Collapse the rail"
                },
            )
            .icon("▣"),
            Command::new(
                KIOSK,
                if self.shell.kiosk {
                    "Leave full screen"
                } else {
                    "Full screen"
                },
            )
            .icon("□")
            .hint("the page alone, Escape leaves"),
            Command::new(
                MOUSE,
                if self.mouse {
                    "Turn the mouse off"
                } else {
                    "Turn the mouse on"
                },
            )
            .icon("▲")
            .hint(if self.mouse {
                "the terminal selects text again"
            } else {
                "presses and the wheel act again"
            }),
        ];
        general.extend(themes);
        groups.push(CommandGroup::new("General", general));
        groups
    }

    fn frame_section(&self) -> SettingsSection {
        SettingsSection::new(
            "frame",
            "Frame",
            [
                Setting::new(RAIL, "Rail", 0)
                    .description("Expanded, or collapsed to its icons.")
                    .choice(["Expanded", "Collapsed"], usize::from(self.shell.collapsed)),
                Setting::new(KIOSK, "Full screen", 0)
                    .description("The page alone, for a wall display: no rail, no top bar.")
                    .choice(["Off", "On"], usize::from(self.shell.kiosk)),
                Setting::new(MOUSE, "Mouse", 0)
                    .description("Off, the terminal selects text as it does without an app.")
                    .choice(["On", "Off"], usize::from(!self.mouse)),
            ],
        )
        .icon("▣")
        .no_reset()
    }

    fn dialog(&self) -> SettingsDialog<'_> {
        let mut sections = vec![look_section(&self.look), self.frame_section()];
        sections.extend(self.app.settings(&self.look));
        SettingsDialog::new(&self.look, [SettingsGroup::new(None, sections)]).window(self.width)
    }

    /// The account menu, as sokkel-ui's: the name, Settings, Appearance, the app's rows, then Sign
    /// out or Sign in. No scheme of its own (principle 9): light and dark are chosen in Settings at
    /// Appearance, which its Appearance row opens, and in the palette.
    fn account_menu(&self) -> (Vec<PopupRow>, Vec<AccountAct>) {
        let words = AccountWords::default();
        let chrome = self.app.chrome(&self.look);
        let name = chrome.rail.account_name().unwrap_or_default();
        let app = self.app.account();
        let mut rows = vec![PopupRow::Label(name), PopupRow::Separator];
        let mut acts = vec![AccountAct::None, AccountAct::None];
        let mut push = |rows: &mut Vec<PopupRow>, row: PopupRow, act: AccountAct| {
            rows.push(row);
            acts.push(act);
        };
        push(
            &mut rows,
            Item::new(words.settings).icon("⚙").shortcut(",").into(),
            AccountAct::Settings,
        );
        push(
            &mut rows,
            Item::new(words.appearance).icon("◐").into(),
            AccountAct::Appearance,
        );
        // Not below md, where there is no keyboard to speak of (sokkel-ui's account menu).
        if self.width != Width::Narrow {
            push(
                &mut rows,
                Item::new(words.shortcuts).icon("⌨").shortcut("?").into(),
                AccountAct::Shortcuts,
            );
        }
        for (id, item) in app.rows {
            push(&mut rows, item.into(), AccountAct::App(id));
        }
        if let Some((id, item)) = app.leave {
            push(&mut rows, PopupRow::Separator, AccountAct::None);
            push(&mut rows, item.into(), AccountAct::App(id));
        }
        (rows, acts)
    }

    /// What the side panel's menu did: a row chosen goes to the app, the menu closing; closed,
    /// focus goes back to the more button.
    fn panel_menu_event(&mut self, event: MenuEvent) {
        match event {
            MenuEvent::Closed => {
                self.layer = Layer::None;
                self.focus.set(panel_more_stop());
            }
            MenuEvent::Action(i, sub) => {
                self.layer = Layer::None;
                self.focus.set(panel_more_stop());
                self.app.panel_menu_row(i, sub);
            }
            _ => {}
        }
    }

    fn account_event(&mut self, event: MenuEvent, acts: &[AccountAct]) {
        match event {
            MenuEvent::Closed => self.layer = Layer::None,
            MenuEvent::Action(i, _) => {
                self.layer = Layer::None;
                match acts.get(i).cloned().unwrap_or(AccountAct::None) {
                    AccountAct::Settings => {
                        self.open(Layer::Settings);
                        // The app's first section, past the look and the frame, where it has one.
                        if !self.app.settings(&self.look).is_empty() {
                            self.settings.shown = (0, 2);
                        }
                    }
                    AccountAct::Appearance => {
                        self.open(Layer::Settings);
                        // The appearance section, the first of the first group; below md in it,
                        // Back leading to the list.
                        self.settings.shown = (0, 0);
                        self.settings.in_section = true;
                    }
                    AccountAct::Shortcuts => self.open(Layer::Shortcuts),
                    AccountAct::App(id) => self.invoke(&id),
                    AccountAct::None => {}
                }
            }
            _ => {}
        }
    }

    fn open(&mut self, layer: Layer) {
        self.layer = layer;
        self.palette = PaletteState::default();
        if layer == Layer::Palette {
            self.palette.query = self.app.palette_query();
        }
        self.settings = SettingsState::default();
        if layer == Layer::Account {
            let (rows, _) = self.account_menu();
            self.account = MenuState {
                open: true,
                highlight: crate::popup::stops(&rows).first().copied().unwrap_or(0),
                sub: None,
            };
        } else if layer == Layer::PanelMenu {
            // The account's menu state serves the panel's: the two are never open together.
            let rows = self.app.panel_menu();
            self.account = MenuState {
                open: true,
                highlight: crate::popup::stops(&rows).first().copied().unwrap_or(0),
                sub: None,
            };
        } else if !matches!(layer, Layer::EntryMenu(..)) {
            self.shell.drawer = false;
        }
    }

    fn relook(&mut self, scheme: Scheme, density: Density, theme: &str) {
        if let Some(look) = Look::new(theme, scheme) {
            self.look = look
                .with_density(density)
                .with_depth(self.look.depth())
                .with_charset(self.look.charset());
        }
    }

    /// Run a command from the palette: the runtime's own, else the app's.
    fn command(&mut self, id: &str) {
        let (theme, scheme, density) = (self.look.theme().to_string(), self.look.scheme(), self.look.density());
        self.layer = Layer::None;
        match id {
            SETTINGS => self.open(Layer::Settings),
            OPEN_PALETTE => self.open(Layer::Palette),
            GO_BACK => {
                self.go_back();
            }
            GO_FORWARD => {
                self.go_forward();
            }
            SCHEME => self.relook(
                if scheme == Scheme::Dark {
                    Scheme::Light
                } else {
                    Scheme::Dark
                },
                density,
                &theme,
            ),
            DENSITY => self.relook(
                scheme,
                if density == Density::Regular {
                    Density::Compact
                } else {
                    Density::Regular
                },
                &theme,
            ),
            RAIL => self.shell.toggle_rail(),
            KIOSK => self.shell.kiosk = !self.shell.kiosk,
            MOUSE => self.mouse = !self.mouse,
            t if t.starts_with(THEME) => self.relook(scheme, density, &t[THEME.len()..]),
            _ => match self.app.command(id) {
                Ran::Done => self.palette.done(),
                Ran::Refused(why) => {
                    self.layer = Layer::Palette;
                    self.palette.refused(why, &crate::palette::PaletteWords::default());
                }
                Ran::Running => {
                    self.layer = Layer::Palette;
                    self.palette.running(id, 0);
                    self.running = Some((id.to_string(), self.now));
                }
                Ran::Suspend => {
                    self.palette.done();
                    self.outside = Some(id.to_string());
                }
                Ran::Quit => {
                    self.palette.done();
                    self.quit = true;
                }
            },
        }
    }

    /// Run a command from a shortcut, an account row or the app's own asking: the runtime's own
    /// as the palette runs it; the app's, its answer taken without the palette.
    fn invoke(&mut self, id: &str) {
        if id.starts_with("sokkel.") {
            self.command(id);
            return;
        }
        match self.app.command(id) {
            Ran::Suspend => self.outside = Some(id.to_string()),
            Ran::Quit => self.quit = true,
            Ran::Done | Ran::Refused(_) | Ran::Running => {}
        }
    }

    /// What a settings event does: a choice turns the look, the frame, or the app's setting.
    fn settings_event(&mut self, event: SettingsEvent) {
        match event {
            SettingsEvent::Close => self.layer = Layer::None,
            SettingsEvent::Chose(k, option) => {
                let Some(id) = self.dialog().setting(&self.settings, k).map(|s| s.id.clone()) else {
                    return;
                };
                if let Some(look) = look_chose(&self.look, &id, option) {
                    self.look = look;
                } else {
                    match id.as_str() {
                        RAIL => self.shell.collapsed = option == 1,
                        KIOSK => self.shell.kiosk = option == 1,
                        MOUSE => self.mouse = option == 0,
                        _ => self.app.chose(&id, option),
                    }
                }
            }
            _ => {}
        }
    }

    fn palette_event(&mut self, event: PaletteEvent) {
        match event {
            // The app's search: Retry asks again; a result opens and the palette closes.
            PaletteEvent::Select(id) if id == SEARCH_SEE_ALL => {
                let query = self.palette.query.clone();
                self.layer = Layer::None;
                self.app.palette_see_all(&query);
            }
            PaletteEvent::Select(id) if id == SEARCH_RETRY => {
                let query = self.palette.query.clone();
                self.app.palette_search(&query);
                self.asked = Some((query, self.now));
                self.typed.1 = self.now;
            }
            PaletteEvent::Select(id)
                if self
                    .app
                    .palette_answer()
                    .is_some_and(|a| a.groups.iter().any(|g| g.commands.iter().any(|c| c.id == id))) =>
            {
                self.layer = Layer::None;
                self.app.palette_open(&id);
            }
            PaletteEvent::Select(id) => self.command(&id),
            PaletteEvent::StopWaiting => {
                if let Some((id, _)) = self.running.take() {
                    self.app.stop_waiting(&id);
                }
                self.palette.done();
                self.layer = Layer::None;
            }
            PaletteEvent::Close if self.running.is_none() => self.layer = Layer::None,
            _ => {}
        }
    }
}

impl<A: ShellApp> Program for Host<A> {
    fn look(&self) -> &Look {
        &self.look
    }

    /// A paste goes where the keys go: the palette's query, the settings' search, the top bar's
    /// search, else the app (its open layer, or the page).
    fn paste(&mut self, text: &str) {
        let typed = || {
            text.chars()
                .filter(|c| !c.is_control())
                .map(|c| KeyPress::new(Key::Char(c)))
        };
        match self.layer {
            Layer::Settings if self.settings.focus != crate::settings::SettingsFocus::Search => {}
            Layer::Palette | Layer::Settings => {
                for k in typed().collect::<Vec<_>>() {
                    self.key(k);
                }
            }
            Layer::Account | Layer::PanelMenu | Layer::Shortcuts | Layer::Flyout(..) | Layer::EntryMenu(..) => {}
            Layer::None if self.shell.searching => {
                for k in typed().collect::<Vec<_>>() {
                    self.shell.key(k);
                }
                let query = self.shell.query.clone();
                self.app.search(&query);
            }
            Layer::None => {
                let mut cx = Cx {
                    look: &self.look,
                    window: self.window,
                    focus: &mut self.focus,
                    hover: self.hover,
                    active: true,
                    now: self.now,
                };
                self.app.paste(text, &mut cx);
            }
        }
    }

    fn mouse(&self) -> bool {
        self.mouse
    }

    fn done(&self) -> bool {
        self.quit
    }

    fn wants_outside(&self) -> bool {
        self.outside.is_some()
    }

    fn outside(&mut self) {
        if let Some(id) = self.outside.take() {
            self.app.suspended(&id);
        }
    }

    fn tick(&mut self, now: u64) {
        self.now = now;
        self.app.tick(now);
        if let Some(t) = self.app.toaster() {
            t.tick(now);
            if let Some(said) = t.take_said() {
                self.shell.said = Some(said);
            }
        }
        // The commands the app asked for since the last tick, a few at most, so one that asks again
        // each time cannot hold the frame.
        for _ in 0..8 {
            if self.quit || self.outside.is_some() {
                break;
            }
            let Some(id) = self.app.take_command() else { break };
            self.invoke(&id);
        }
        // The palette's query, to the app's search once typing has paused.
        if self.layer == Layer::Palette {
            let query = self.palette.query.clone();
            if query != self.typed.0 {
                self.typed = (query.clone(), now);
            }
            let asked = self.asked.as_ref().is_some_and(|(q, _)| *q == query);
            let options = self.app.palette_search_options();
            let long = !query.is_empty() && query.chars().count() >= options.min_query;
            if long && !asked && now.saturating_sub(self.typed.1) >= options.debounce_ms {
                self.app.palette_search(&query);
                self.asked = Some((query, now));
            }
        } else if self.asked.is_some() {
            self.asked = None;
            self.typed = (String::new(), now);
        }
        if let Some((id, since)) = self.running.clone() {
            if self.app.finished(&id) {
                self.running = None;
                self.palette.done();
                self.layer = Layer::None;
            } else {
                self.palette.running(id, now.saturating_sub(since));
            }
        }
    }

    fn key(&mut self, key: KeyPress) -> bool {
        // What the last move said stands until the next key.
        self.shell.said = None;
        match self.layer {
            Layer::Palette if key.ctrl && key.key == Key::Char('k') => {
                self.layer = Layer::None;
                return false;
            }
            Layer::Shortcuts => {
                if key.is(Key::Escape) || key.is_press() || key.is(Key::Char('?')) {
                    self.layer = Layer::None;
                }
                return false;
            }
            Layer::Palette => {
                let mut st = std::mem::take(&mut self.palette);
                let event = self.palette_part(&st.query).handle(&mut st, key);
                self.palette = st;
                self.palette_event(event);
                return false;
            }
            Layer::Settings => {
                let mut st = std::mem::take(&mut self.settings);
                let event = self.dialog().handle(&mut st, key);
                self.settings = st;
                self.settings_event(event);
                return false;
            }
            Layer::Flyout(g, e) => {
                let (menu, places, _) = self.flyout_menu(g, e);
                let mut st = self.flyout;
                let event = menu.handle(&mut st, key);
                drop(menu);
                self.flyout = st;
                self.flyout_event(g, event, &places);
                return false;
            }
            Layer::Account => {
                let (rows, acts) = self.account_menu();
                let mut st = self.account;
                let event = DropdownMenu::new(&self.look, rows).handle(&mut st, key);
                self.account = st;
                self.account_event(event, &acts);
                return false;
            }
            Layer::PanelMenu => {
                let mut st = self.account;
                let event = DropdownMenu::new(&self.look, self.app.panel_menu()).handle(&mut st, key);
                self.account = st;
                self.panel_menu_event(event);
                return false;
            }
            Layer::EntryMenu(g, e) => {
                let mut st = self.flyout;
                let event = match self.entry_menu(g, e) {
                    Some((menu, _)) => menu.handle(&mut st, key),
                    None => MenuEvent::Closed,
                };
                self.flyout = st;
                self.entry_menu_event(g, e, event);
                return false;
            }
            Layer::None => {}
        }
        if self.app.layer_open() {
            let mut cx = Cx {
                look: &self.look,
                window: self.window,
                focus: &mut self.focus,
                hover: self.hover,
                active: true,
                now: self.now,
            };
            return self.app.key(key, &mut cx) == Flow::Quit;
        }
        // The toasts: F6 moves focus into them; while they have it they take the keys.
        if self.toast_key(key) {
            return false;
        }
        match self.shell.key(key) {
            ShellEvent::Search => {
                let query = self.shell.query.clone();
                self.app.search(&query);
                return false;
            }
            ShellEvent::Submit => {
                self.to_page = true;
                let query = self.shell.query.clone();
                self.app.submit_search(&query);
                return false;
            }
            ShellEvent::ToPage => {
                self.to_page = true;
                return false;
            }
            ShellEvent::Ignored if !self.shell.searching => {}
            _ => {
                // Left the search: Tab goes on from it, Enter and Escape stay on it.
                if matches!(key.key, Key::Tab | Key::BackTab) {
                    self.focus.handle(key);
                }
                return false;
            }
        }
        // A rail entry's move, before the shortcuts: `,` is the settings' elsewhere.
        if self.rail_move(key) {
            return false;
        }
        // The search's stop is a text stop, but once its typing has ended its plain keys are the
        // app's shortcuts again.
        let ended_search = self.focus.is(search_stop()) && !self.shell.searching;
        let cx = KeyContext {
            typing: (self.focus.typing() && !ended_search) || self.app.typing(),
            // Under the drawer only the keys that act under a layer (Ctrl+K) do.
            under_layer: self.in_drawer,
            now_ms: self.now,
        };
        if let Some(act) = self.keys.handle(key, cx) {
            self.act(act);
            return false;
        }
        if self.keys.pending().is_some() {
            return false;
        }
        if self.focus.handle(key) {
            // Tab onto the search starts typing in it.
            if self.focus.is(search_stop()) {
                self.shell.focus_search();
            }
            return false;
        }
        if self.frame_key(key) {
            return false;
        }
        // The page under the drawer takes no keys.
        if self.in_drawer {
            return false;
        }
        let mut cx = Cx {
            look: &self.look,
            window: self.window,
            focus: &mut self.focus,
            hover: self.hover,
            active: true,
            now: self.now,
        };
        // Escape closes the layer on top and never quits (patterns/shell): Ctrl+Q quits. With
        // nothing open and the page not taking it, Escape goes back.
        let flow = self.app.key(key, &mut cx);
        // Keys the page leaves scroll a page that scrolls.
        if flow == Flow::Ignored && self.rows > self.view.height {
            let end = self.rows - self.view.height;
            let page = self.view.height.saturating_sub(1).max(1);
            let to = match key.key {
                Key::PageDown => Some((self.scroll + page).min(end)),
                Key::PageUp => Some(self.scroll.saturating_sub(page)),
                Key::Down if !self.focus.typing() => Some((self.scroll + 1).min(end)),
                Key::Up if !self.focus.typing() => Some(self.scroll.saturating_sub(1)),
                Key::Home => Some(0),
                Key::End => Some(end),
                _ => None,
            };
            if let Some(to) = to {
                self.scroll = to;
                return false;
            }
        }
        match flow {
            Flow::Quit => true,
            // Escape closes the side panel's sheet first.
            Flow::Ignored if key.is(Key::Escape) && self.shell.panel_sheet().is_some() => {
                self.close_the_panel();
                false
            }
            Flow::Ignored if key.is(Key::Escape) => {
                self.back();
                false
            }
            // Left and Right go back and forward along the routes while no control on the page
            // has focus: a focused table, field or button keeps its arrows, even ones it leaves.
            // Focus stays in the frame, so the next arrow goes on along the routes.
            Flow::Ignored if key.is(Key::Left) && !self.app.typing() && !self.page_focused() => {
                self.stay = self.go_back();
                false
            }
            Flow::Ignored if key.is(Key::Right) && !self.app.typing() && !self.page_focused() => {
                self.stay = self.go_forward();
                false
            }
            _ => false,
        }
    }

    fn pointer(&mut self, p: Pointer) {
        match self.layer {
            Layer::Palette => {
                let Some(area) = self.palette_at else { return };
                let mut st = std::mem::take(&mut self.palette);
                let pal = self.palette_part(&st.query);
                let hit = pal.hit(area, p.at, &st);
                let event = match (p.kind, hit) {
                    (PointerKind::Move, Some(h)) => {
                        pal.hover(&mut st, h);
                        PaletteEvent::Ignored
                    }
                    (PointerKind::Press, Some(h)) => pal.press(&mut st, h),
                    (PointerKind::Press, None) if !area.contains(p.at) => PaletteEvent::Close,
                    (PointerKind::ScrollUp, _) => pal.handle(&mut st, KeyPress::new(Key::Up)),
                    (PointerKind::ScrollDown, _) => pal.handle(&mut st, KeyPress::new(Key::Down)),
                    _ => PaletteEvent::Ignored,
                };
                drop(pal);
                self.palette = st;
                self.palette_event(event);
            }
            Layer::Settings => {
                let (Some(area), PointerKind::Press) = (self.settings_at, p.kind) else {
                    return;
                };
                let mut st = std::mem::take(&mut self.settings);
                let event = self.dialog().press(&mut st, area, p.at);
                self.settings = st;
                self.settings_event(event);
            }
            Layer::Shortcuts => {
                if p.kind == PointerKind::Press {
                    self.layer = Layer::None;
                }
            }
            Layer::Flyout(g, e) => {
                let (menu, places, anchor) = self.flyout_menu(g, e);
                let mut st = self.flyout;
                let event = menu.pointer(&mut st, self.window, anchor, p);
                drop(menu);
                self.flyout = st;
                self.flyout_event(g, event, &places);
            }
            Layer::Account => {
                let Some(anchor) = self.account_anchor() else { return };
                let (rows, acts) = self.account_menu();
                let mut st = self.account;
                let event = DropdownMenu::new(&self.look, rows).pointer(&mut st, self.window, anchor, p);
                self.account = st;
                self.account_event(event, &acts);
            }
            Layer::EntryMenu(g, e) => {
                let mut st = self.flyout;
                let window = self.window;
                let event = match self.entry_menu(g, e) {
                    Some((menu, anchor)) => menu.pointer(&mut st, window, anchor, p),
                    None => MenuEvent::Closed,
                };
                self.flyout = st;
                self.entry_menu_event(g, e, event);
            }
            Layer::PanelMenu => {
                let Some(anchor) = self.shell.panel_more_area() else {
                    self.layer = Layer::None;
                    return;
                };
                let mut st = self.account;
                let event = DropdownMenu::new(&self.look, self.app.panel_menu())
                    .align(crate::popup::MenuAlign::End)
                    .pointer(&mut st, self.window, anchor, p);
                self.account = st;
                self.panel_menu_event(event);
            }
            Layer::None => {
                if matches!(p.kind, PointerKind::Move) {
                    self.hover = Some(p.at);
                }
                if p.kind == PointerKind::Press && !self.app.layer_open() && self.toast_press(p) {
                    return;
                }
                if p.kind == PointerKind::Press && !self.app.layer_open() {
                    // An entry's more button opens its menu; a fold button folds its parent.
                    if let Some((g, e)) = self
                        .shell
                        .rail_more()
                        .iter()
                        .find(|(_, r)| r.contains(p.at))
                        .map(|(k, _)| *k)
                    {
                        self.focus.press(p.at);
                        self.open_entry_menu(g, e);
                        return;
                    }
                    if let Some((g, e)) = self
                        .shell
                        .rail_folds()
                        .iter()
                        .find(|(_, r)| r.contains(p.at))
                        .map(|(k, _)| *k)
                    {
                        self.focus.press(p.at);
                        self.app.fold(g, e);
                        return;
                    }
                    if self.shell.rail_back_area().is_some_and(|r| r.contains(p.at)) {
                        self.focus.press(p.at);
                        self.app.rail_view(crate::rail::RailView::Places);
                        return;
                    }
                    // A press on the panel toggle shows or hides the panel.
                    if self.shell.panel_toggle_area().is_some_and(|r| r.contains(p.at)) && !self.shell.drawer {
                        self.focus.press(p.at);
                        self.toggle_panel();
                        return;
                    }
                    // A press on the side panel's add or more button: the app's add, the menu.
                    match self.shell.panel_hit(p.at) {
                        Some(crate::side_panel::SidePanelHit::Add) => {
                            self.focus.press(p.at);
                            self.app.add_panel_tab();
                            return;
                        }
                        Some(crate::side_panel::SidePanelHit::More) => {
                            self.focus.press(p.at);
                            self.open(Layer::PanelMenu);
                            return;
                        }
                        _ => {}
                    }
                    // A press on a side panel's tab shows it; outside the sheet, it closes it.
                    if let Some(k) = self
                        .shell
                        .panel_tabs()
                        .iter()
                        .find(|(_, r)| r.contains(p.at))
                        .map(|(k, _)| *k)
                    {
                        self.focus.press(p.at);
                        let closes = panel_head_of(&self.app, &self.look)
                            .is_some_and(|h| h.tabs().get(k).is_some_and(|t| t.closable))
                            && self
                                .shell
                                .panel_tabs()
                                .iter()
                                .find(|(j, _)| *j == k)
                                .is_some_and(|(_, r)| p.at.x + 2 >= r.right());
                        if closes {
                            self.app.remove_panel_tab(k);
                        } else {
                            self.app.show_panel_tab(k);
                        }
                        return;
                    }
                    // A press on a tab of the panel's strip raises, switches or lowers the sheet.
                    if let Some(k) = self.shell.strip_hit(p.at).filter(|_| !self.shell.drawer) {
                        self.focus.press(p.at);
                        self.press_strip_tab(k);
                        return;
                    }
                    if self.shell.panel_sheet().is_some_and(|r| !r.contains(p.at)) {
                        self.close_the_panel();
                        return;
                    }
                }
                if p.kind == PointerKind::Press
                    && !self.app.layer_open()
                    && let Some(row) = self.shell.banner_area()
                    && let Some(hit) = self.banner_part().and_then(|b| b.hit(row, p.at))
                {
                    self.banner_press(hit);
                    return;
                }
                let mut cx = Cx {
                    look: &self.look,
                    window: self.window,
                    focus: &mut self.focus,
                    hover: self.hover,
                    active: true,
                    now: self.now,
                };
                if self.app.layer_open() {
                    self.app.pointer(p, &mut cx);
                    return;
                }
                match self.shell.pointer(p) {
                    ShellEvent::Account => self.open(Layer::Account),
                    ShellEvent::FootItem(k) => {
                        self.focus.press(p.at);
                        self.foot_item(k);
                    }
                    ShellEvent::Home => self.go_home(),
                    ShellEvent::Entry(g, e) => self.entry(g, e),
                    ShellEvent::Palette => self.open(Layer::Palette),
                    ShellEvent::PanelToggle => self.toggle_panel(),
                    ShellEvent::Search => {
                        self.focus.press(p.at);
                        let query = self.shell.query.clone();
                        self.app.search(&query);
                    }
                    // A pointer never submits the search or leaves it downward.
                    ShellEvent::Changed | ShellEvent::Submit | ShellEvent::ToPage => {}
                    ShellEvent::Ignored if self.shell.covers(p.at) => {}
                    ShellEvent::Ignored if self.panel_scroll.view().contains(p.at) && self.panel_scroll.overflows() => {
                        // A side panel that scrolls: the wheel scrolls it; a press lands where its
                        // content drew, moved by the scroll.
                        if self.panel_scroll.pointer(p) {
                            return;
                        }
                        let Some(at) = self.panel_scroll.at(p.at) else { return };
                        let p = Pointer { at, ..p };
                        if p.kind == PointerKind::Press {
                            cx.focus.press(p.at);
                        }
                        self.app.pointer(p, &mut cx);
                    }
                    ShellEvent::Ignored => {
                        // A page that scrolls: the wheel scrolls it; a press lands where the page
                        // drew, moved by the scroll.
                        let tall = self.rows > self.view.height;
                        if tall && matches!(p.kind, PointerKind::ScrollUp | PointerKind::ScrollDown) {
                            let end = self.rows - self.view.height;
                            self.scroll = if p.kind == PointerKind::ScrollUp {
                                self.scroll.saturating_sub(3)
                            } else {
                                (self.scroll + 3).min(end)
                            };
                            return;
                        }
                        let p = if tall && self.view.contains(p.at) {
                            Pointer {
                                at: Position::new(p.at.x, p.at.y + self.scroll),
                                ..p
                            }
                        } else {
                            p
                        };
                        if p.kind == PointerKind::Press {
                            cx.focus.press(p.at);
                        }
                        self.app.pointer(p, &mut cx);
                    }
                }
            }
        }
    }

    fn draw(&mut self, f: &mut Frame) {
        let window = f.area();
        self.width = Width::of(window);
        self.window = window;
        // A look changed by any way (the palette, the settings, the account menu) is kept.
        let worn = (self.look.theme().to_string(), self.look.scheme(), self.look.density());
        if worn != self.worn {
            if let Some(path) = &self.kept {
                let _ = write_look(path, &self.look);
            }
            self.worn = worn;
        }
        // A width the rail's edge left is kept too, once the drag lets go.
        if self.shell.rail_size != self.rail_kept && !self.shell.dragging() {
            if let Some(path) = &self.kept {
                let _ = write_rail_size(path, self.shell.rail_size);
            }
            self.rail_kept = self.shell.rail_size;
        }
        self.draw_frame(f);
        // The toasts, over the page's bottom end corner and under any layer.
        let view = self.view;
        if let Some(t) = self.app.toaster()
            && !t.is_empty()
        {
            let stack = crate::toast::ToastStack::new(&self.look, t);
            f.render_widget(&stack, view);
        }
        if let Some(pos) = self.shell.cursor_position() {
            f.set_cursor_position(pos);
        }
        self.palette_at = None;
        self.settings_at = None;
        // The palette, the settings and the shortcuts stand over a scrim; the account menu does not.
        if matches!(self.layer, Layer::Palette | Layer::Settings | Layer::Shortcuts) {
            self.look.scrim(f.buffer_mut(), window);
        }
        match self.layer {
            Layer::Palette => {
                let mut st = std::mem::take(&mut self.palette);
                let pal = self.palette_part(&st.query);
                let r = pal.area(window, &st);
                pal.render(r, f.buffer_mut(), &mut st);
                if let Some(pos) = st.cursor_position() {
                    f.set_cursor_position(pos);
                }
                drop(pal);
                self.palette = st;
                self.palette_at = Some(r);
            }
            Layer::Settings => {
                let mut st = std::mem::take(&mut self.settings);
                let d = self.dialog();
                let r = d.area(window);
                d.render(r, f.buffer_mut(), &mut st);
                if let Some(pos) = st.cursor_position() {
                    f.set_cursor_position(pos);
                }
                drop(d);
                self.settings = st;
                self.settings_at = Some(r);
            }
            Layer::Shortcuts => {
                let lines = self.shortcut_lines();
                let d = self.shortcuts_dialog();
                let area = d.area(window, lines.len() as u16);
                (&d).render(area, f.buffer_mut());
                let body = d.layout(area).body;
                let look = &self.look;
                let key_style = TextRole::Badge
                    .style(look)
                    .fg(look.token("muted-foreground"))
                    .bg(look.token("muted"));
                let does_style = TextRole::Body.style(look).fg(look.token("popover-foreground"));
                let key_w = lines
                    .iter()
                    .map(|(k, _)| crate::text::width(k) as u16)
                    .max()
                    .unwrap_or(0)
                    + 2;
                for (k, (keys, does)) in lines.iter().enumerate() {
                    let y = body.y + k as u16;
                    if y >= body.bottom() {
                        break;
                    }
                    f.buffer_mut().set_string(body.x, y, format!(" {keys} "), key_style);
                    f.buffer_mut().set_stringn(
                        body.x + key_w + 2,
                        y,
                        does,
                        body.width.saturating_sub(key_w + 2) as usize,
                        does_style,
                    );
                }
            }
            Layer::Flyout(g, e) => {
                let (menu, _, anchor) = self.flyout_menu(g, e);
                menu.render(window, anchor, f.buffer_mut(), &self.flyout);
            }
            Layer::Account => {
                if let Some(anchor) = self.account_anchor() {
                    let (rows, _) = self.account_menu();
                    DropdownMenu::new(&self.look, rows).render(window, anchor, f.buffer_mut(), &self.account);
                }
            }
            Layer::EntryMenu(g, e) => {
                if let Some((menu, anchor)) = self.entry_menu(g, e) {
                    menu.render(window, anchor, f.buffer_mut(), &self.flyout);
                }
            }
            Layer::PanelMenu => {
                if let Some(anchor) = self.shell.panel_more_area() {
                    DropdownMenu::new(&self.look, self.app.panel_menu())
                        .align(crate::popup::MenuAlign::End)
                        .render(window, anchor, f.buffer_mut(), &self.account);
                }
            }
            Layer::None => {}
        }
    }
}

/// The keys the look is kept under, the web's own (sokkel-ui's `SCHEME_KEY` and `APPEARANCE_KEY`),
/// so an app's look reads the same wherever it is kept.
pub const SCHEME_KEY: &str = "sokkel-ui-scheme";
pub const APPEARANCE_KEY: &str = "sokkel-ui-appearance";

/// Where an app named `id` keeps its look: `appearance.json` in its folder under the user's config
/// directory (`$XDG_CONFIG_HOME`, else `~/.config`, else `%APPDATA%`).
pub fn kept_path(id: &str) -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
        .or_else(|| std::env::var_os("APPDATA").map(std::path::PathBuf::from))?;
    Some(base.join(id).join("appearance.json"))
}

/// The look kept at `path`, worn over `base` (its depth and character set kept); None where
/// nothing is kept or it cannot be read.
pub fn read_look(path: &std::path::Path, base: &Look) -> Option<Look> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    let scheme = match v.get(SCHEME_KEY).and_then(|s| s.as_str()) {
        Some("light") => Scheme::Light,
        Some("dark") => Scheme::Dark,
        _ => base.scheme(),
    };
    let look = v.get(APPEARANCE_KEY);
    let theme = look
        .and_then(|a| a.get("theme"))
        .and_then(|t| t.as_str())
        .unwrap_or(base.theme());
    let density = match look.and_then(|a| a.get("density")).and_then(|d| d.as_str()) {
        Some("compact") => Density::Compact,
        Some("regular") => Density::Regular,
        _ => base.density(),
    };
    Some(
        Look::new(theme, scheme)?
            .with_density(density)
            .with_depth(base.depth())
            .with_charset(base.charset()),
    )
}

/// Where the rail's kept width lives: `layout.json` beside the kept look.
fn layout_path(look_path: &std::path::Path) -> std::path::PathBuf {
    look_path.with_file_name("layout.json")
}

/// The rail's width its edge left in an earlier run, kept beside the look at `look_path`.
pub fn read_rail_size(look_path: &std::path::Path) -> Option<u16> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(layout_path(look_path)).ok()?).ok()?;
    v.get("railSize").and_then(|n| n.as_u64()).map(|n| n as u16)
}

/// Keep the rail's width (`None`: its own) beside the look at `look_path`.
pub fn write_rail_size(look_path: &std::path::Path, size: Option<u16>) -> std::io::Result<()> {
    write_layout_key(look_path, "railSize", serde_json::json!(size))
}

/// Set one key of `layout.json` beside the look at `look_path`, keeping the others.
fn write_layout_key(look_path: &std::path::Path, key: &str, value: serde_json::Value) -> std::io::Result<()> {
    let path = layout_path(look_path);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut v: serde_json::Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    v[key] = value;
    std::fs::write(path, serde_json::to_string_pretty(&v)? + "\n")
}

/// The key a dock layout is kept under: `dock-layout.` and its id, as the web's `dockLayoutKey`.
pub fn dock_layout_key(id: &str) -> String {
    format!("dock-layout.{id}")
}

/// The dock layout kept under `id` in an earlier run (parts/dock-layout's `id`), beside the look at
/// `look_path`; None where nothing is kept or what is kept is not a layout. A terminal has no
/// browser storage: the layout is kept where the app keeps its look, in `layout.json`.
pub fn read_dock_layout(look_path: &std::path::Path, id: &str) -> Option<crate::dock_layout::DockValue> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(layout_path(look_path)).ok()?).ok()?;
    crate::dock_layout::DockValue::from_json(v.get(dock_layout_key(id))?)
}

/// Keep the dock layout under `id` beside the look at `look_path`, the rail's width and other
/// layouts kept as they are.
pub fn write_dock_layout(
    look_path: &std::path::Path,
    id: &str,
    value: &crate::dock_layout::DockValue,
) -> std::io::Result<()> {
    write_layout_key(look_path, &dock_layout_key(id), value.to_json())
}

/// Keep `look` at `path`, under the web's keys.
pub fn write_look(path: &std::path::Path, look: &Look) -> std::io::Result<()> {
    let v = serde_json::json!({
        SCHEME_KEY: if look.scheme() == Scheme::Dark { "dark" } else { "light" },
        APPEARANCE_KEY: {
            "theme": look.theme(),
            "density": if look.density() == Density::Compact { "compact" } else { "regular" },
        },
    });
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(&v)? + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::popup::Item;
    use crate::{RailEntry, RailGroup, Scheme};

    /// A rail with a folder that has a page of its own and a menu on it.
    #[derive(Default)]
    struct Folder {
        open: bool,
        heard: Vec<String>,
    }

    impl ShellApp for Folder {
        fn chrome<'a>(&'a self, look: &'a Look) -> Chrome<'a> {
            let harbor = RailEntry::new("harbor")
                .icon("D")
                .open_icon("O")
                .own_page()
                .parent(self.open)
                .actions([PopupRow::Item(Item::new("Rename"))]);
            Chrome {
                rail: crate::Rail::new(look, "T", "Tidevann")
                    .groups([RailGroup::new(None, [harbor, RailEntry::new("a").child()])]),
                top: crate::TopBar::new(look),
                foot: None,
            }
        }

        fn fold(&mut self, g: usize, e: usize) {
            self.open = !self.open;
            self.heard.push(format!("fold {g} {e}"));
        }

        fn entry(&mut self, g: usize, e: usize) {
            self.heard.push(format!("entry {g} {e}"));
        }

        fn rail_action(&mut self, g: usize, e: usize, row: usize, _sub: Option<usize>) {
            self.heard.push(format!("action {g} {e} {row}"));
        }

        fn page(&mut self, _f: &mut Frame, _area: Rect, _cx: &mut Cx) {}
    }

    fn frame(host: &mut Host<Folder>, term: &mut ratatui::Terminal<ratatui::backend::TestBackend>) {
        term.draw(|f| host.draw(f)).expect("a frame");
    }

    #[test]
    fn a_press_on_the_fold_button_folds_and_one_on_the_more_button_opens_the_menu() {
        let look = Look::new("tidevann", Scheme::Dark).unwrap();
        let mut host = Host::new(Folder::default(), look, None);
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 30)).unwrap();
        frame(&mut host, &mut term);
        let fold = host.shell.rail_folds()[0].1;
        let more = host.shell.rail_more()[0].1;
        let press = |r: Rect| Pointer::new(PointerKind::Press, Position::new(r.x, r.y));
        host.pointer(press(fold));
        assert_eq!(host.app.heard, ["fold 0 0"]);
        assert!(host.app.open);
        frame(&mut host, &mut term);
        // The row beside it goes to its page.
        let row = host.shell.entries()[0].1;
        host.pointer(Pointer::new(PointerKind::Press, Position::new(row.x + 5, row.y)));
        assert_eq!(host.app.heard.last().unwrap(), "entry 0 0");
        frame(&mut host, &mut term);
        host.pointer(press(more));
        assert_eq!(host.layer, Layer::EntryMenu(0, 0));
        frame(&mut host, &mut term);
        assert!(crate::snapshot::text(term.backend().buffer()).contains("Rename"));
        host.key(KeyPress::new(Key::Enter));
        assert_eq!(host.app.heard.last().unwrap(), "action 0 0 0");
        assert_eq!(host.layer, Layer::None);
    }
}

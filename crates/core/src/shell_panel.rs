//! ShellPanel, from sokkel-design `parts/shell-panel` (preview).
//!
//! A screen's side panel handed to the shell while the screen is shown, in place of the app's own
//! panel: the shell stands it as its right column from lg and as its sheet below it, with the
//! panel toggle in the window's corner (and, with `panelStrip`, the panel's tabs in the strip), and
//! the toggle named by this part's words.
//!
//! sokkel-ui mounts it as a component that claims the shell's panel box through a portal. A
//! terminal app has no mounting: the screen shown answers [`crate::app::ShellApp::shell_panel`]
//! with a [`ShellPanel`] this frame, and the runtime reads it as sokkel-tui's proposal c72 says:
//!
//! - While a screen hands one, the frame draws the panel toggle whatever
//!   [`crate::app::ShellApp::panel_toggle`] answers, and names it `words.hide` while the panel is
//!   open and `words.show` while it is closed, in place of the shell's own words; the page's
//!   [`crate::app::ShellApp::panel`] draws the content, as it draws the app's own.
//! - `open` given ([`ShellPanel::open`]): the screen holds it. The toggle, Escape on the sheet, a
//!   press beside it and a strip tab call [`crate::app::ShellApp::open_panel`] and
//!   [`crate::app::ShellApp::close_panel`] (`onOpenChange`), and the screen answers the next frame.
//!   sokkel-ui's `defaultOpen` is the same here: the app keeps the flag it starts from.
//! - `open` not given: the shell holds it, open from lg (120 columns) and closed below it, kept for
//!   as long as the screen hands a panel of the same [`ShellPanel::id`]; the open and close calls
//!   are still made, as `onOpenChange` is heard.
//! - The panel is [`ShellPanel::width`] columns wide while it is a column (40 by default, sokkel's
//!   320 px side panel); none handed, [`crate::app::ShellApp::panel_width`] is the app's own panel
//!   again.

/// The words a screen's panel names the toggle with, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellPanelWords {
    /// `shellPanel.show`: the toggle's name while the panel is closed.
    pub show: String,
    /// `shellPanel.hide`: the toggle's name while the panel is open.
    pub hide: String,
}

impl Default for ShellPanelWords {
    fn default() -> ShellPanelWords {
        ShellPanelWords {
            show: "Show the details".into(),
            hide: "Hide the details".into(),
        }
    }
}

impl ShellPanelWords {
    /// A word by its message id (`shellPanel.show`), or by its key alone.
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id.strip_prefix("shellPanel.").unwrap_or(id) {
            "show" => &self.show,
            "hide" => &self.hide,
            _ => return None,
        })
    }
}

/// A screen's side panel, handed to the shell this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellPanel {
    id: String,
    open: Option<bool>,
    width: u16,
    words: ShellPanelWords,
}

impl ShellPanel {
    /// The panel of the screen named `id` (its route, say): the shell keeps whether it is open
    /// for as long as the same id is handed.
    pub fn new(id: impl Into<String>) -> ShellPanel {
        ShellPanel {
            id: id.into(),
            open: None,
            width: 40,
            words: ShellPanelWords::default(),
        }
    }

    /// Whether the panel is open, held by the screen; left out, the shell holds it.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Its width as a column, in columns (40 by default).
    pub fn width(mut self, columns: u16) -> Self {
        self.width = columns.max(1);
        self
    }

    pub fn words(mut self, words: ShellPanelWords) -> Self {
        self.words = words;
        self
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// Whether the screen holds it open or closed; None while the shell holds it.
    pub fn held_open(&self) -> Option<bool> {
        self.open
    }

    pub fn columns(&self) -> u16 {
        self.width
    }

    pub fn get_words(&self) -> &ShellPanelWords {
        &self.words
    }

    /// Whether the shell opens a panel it holds at a window `columns` wide: from lg.
    pub fn opens_at(columns: u16) -> bool {
        columns >= crate::cells::LG_COLS
    }
}

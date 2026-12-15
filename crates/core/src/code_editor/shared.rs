//! A document several code editors edit as one (sokkel-ui's `SharedDocument`), as Monaco's views
//! share a model: the text and one undo history live here; each editor's [`EditorState`] keeps its
//! own caret, selection, folds and scroll, and takes each edit made in another as it next answers a
//! key or the pointer or is drawn. A new editor opens at the caret the last one left.
//!
//! [`EditorState`]: super::EditorState

use std::cell::RefCell;
use std::rc::Rc;

/// A snapshot in the history: the lines and the caret they were left with.
pub(super) type Step = (Vec<String>, usize, usize);

#[derive(Debug, Default)]
pub(super) struct Shared {
    pub lines: Vec<String>,
    pub undo: Vec<Step>,
    pub redo: Vec<Step>,
    /// Counts the changes, so an editor knows the text moved since it last looked.
    pub version: u64,
    /// The caret the last editor left, a line and a byte on it.
    pub caret: (usize, usize),
}

/// A document several editors edit as one (`useSharedDocument`): give each editor
/// [`EditorState::shared`](super::EditorState::shared). Cloning it is cheap and gives the same
/// document.
#[derive(Debug, Clone, Default)]
pub struct SharedDocument(pub(super) Rc<RefCell<Shared>>);

impl SharedDocument {
    /// A shared document starting with `text`.
    pub fn new(text: &str) -> SharedDocument {
        SharedDocument(Rc::new(RefCell::new(Shared {
            lines: split(text),
            ..Shared::default()
        })))
    }

    /// The document's text now.
    pub fn text(&self) -> String {
        self.0.borrow().lines.join("\n")
    }

    /// Counts the document's changes: a view drawn from the text reads it again when it moves
    /// (`subscribe`).
    pub fn version(&self) -> u64 {
        self.0.borrow().version
    }

    /// Replace the whole text, such as with a file loaded again (`setText`); it cannot be undone,
    /// so the history goes with it.
    pub fn set_text(&self, text: &str) {
        let mut d = self.0.borrow_mut();
        let lines = split(text);
        if lines == d.lines {
            return;
        }
        d.lines = lines;
        d.undo.clear();
        d.redo.clear();
        d.version += 1;
    }

    /// Put in `text` as an edit to undo, as a form or a graph drawn from the text writes its
    /// change back (`replace`): a step of its own in the history.
    pub fn replace(&self, text: &str) {
        let mut d = self.0.borrow_mut();
        let lines = split(text);
        if lines == d.lines {
            return;
        }
        let (l, c) = d.caret;
        let before = std::mem::replace(&mut d.lines, lines);
        d.undo.push((before, l, c));
        d.redo.clear();
        d.version += 1;
    }

    /// Whether there is an edit to undo.
    pub fn can_undo(&self) -> bool {
        !self.0.borrow().undo.is_empty()
    }

    /// Whether there is an undone edit to do again.
    pub fn can_redo(&self) -> bool {
        !self.0.borrow().redo.is_empty()
    }

    /// Undo the last edit made in any of its editors; false when there is none.
    pub fn undo(&self) -> bool {
        self.step(true)
    }

    /// Do again the last edit undone; false when there is none.
    pub fn redo(&self) -> bool {
        self.step(false)
    }

    fn step(&self, back: bool) -> bool {
        let mut d = self.0.borrow_mut();
        let d = &mut *d;
        let (from, to) = if back {
            (&mut d.undo, &mut d.redo)
        } else {
            (&mut d.redo, &mut d.undo)
        };
        let Some((lines, l, c)) = from.pop() else {
            return false;
        };
        let (cl, cc) = d.caret;
        to.push((std::mem::replace(&mut d.lines, lines), cl, cc));
        d.caret = (l, c);
        d.version += 1;
        true
    }
}

pub(super) fn split(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n").split('\n').map(String::from).collect()
}

/// Where a line of `old` stands in `new`, the lines between their common start and common end
/// having changed: a line after the change moves by the lines it added or took, a line in it
/// stays where it was, within the new text.
pub(super) fn moved(old: &[String], new: &[String], line: usize) -> usize {
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let room = old.len().min(new.len()) - start;
    let end = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(room)
        .take_while(|(a, b)| a == b)
        .count();
    if line >= old.len() - end && line >= start {
        line + new.len() - old.len()
    } else {
        line.min(new.len().saturating_sub(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_after_the_change_moves_with_it() {
        let old = split("a\nb\nc\nd");
        let new = split("a\nx\ny\nb\nc\nd");
        assert_eq!(moved(&old, &new, 0), 0);
        assert_eq!(moved(&old, &new, 2), 4);
        let new = split("a\nd");
        assert_eq!(moved(&old, &new, 3), 1);
        assert_eq!(moved(&old, &new, 2), 1);
    }
}

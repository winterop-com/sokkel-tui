//! Folding: where a block starts and ends, by the language, as sokkel-ui's languages fold theirs.
//! JSON folds an object or a list from its opening bracket to its closing one, the outermost that
//! opens on the line (CodeMirror's syntax folding); YAML a key's or an item's block by its indent;
//! markdown a heading's section, to the next heading as high or higher. SQL, shell and plain text
//! have no blocks.

use super::{Language, brackets};

/// A block that folds: it opens at `from` on its line (a byte offset, the first byte hidden) and
/// shows again at byte `to.1` of line `to.0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Block {
    pub from: usize,
    pub to: (usize, usize),
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn blank(line: &str) -> bool {
    line.trim().is_empty() || line.trim_start().starts_with('#')
}

/// The block that opens on line `l`, if one does.
pub(super) fn block(lang: Language, lines: &[String], l: usize) -> Option<Block> {
    match lang {
        Language::Json => json(lines, l),
        Language::Yaml => yaml(lines, l),
        Language::Markdown => heading(lines, l),
        _ => None,
    }
}

fn json(lines: &[String], l: usize) -> Option<Block> {
    'opener: for (at, c) in brackets(Language::Json, &lines[l]) {
        if c != b'{' && c != b'[' {
            continue;
        }
        let close = if c == b'{' { b'}' } else { b']' };
        let mut depth = 0usize;
        let mut first = true;
        for (k, line) in lines.iter().enumerate().skip(l) {
            for (i, b) in brackets(Language::Json, line) {
                if first && i <= at {
                    continue;
                }
                if b == c {
                    depth += 1;
                } else if b == close {
                    if depth == 0 {
                        if k == l {
                            continue 'opener;
                        }
                        return Some(Block {
                            from: at + 1,
                            to: (k, i),
                        });
                    }
                    depth -= 1;
                }
            }
            first = false;
            if k > l + 100_000 {
                return None;
            }
        }
    }
    None
}

fn yaml(lines: &[String], l: usize) -> Option<Block> {
    let here = &lines[l];
    if blank(here) {
        return None;
    }
    let base = indent(here);
    let mut end = None;
    for (k, line) in lines.iter().enumerate().skip(l + 1) {
        if blank(line) {
            continue;
        }
        if indent(line) <= base {
            // A list's items under a key may stand at the key's own indent.
            let key = here.trim_end().ends_with(':');
            if !(key
                && indent(line) == base
                && line.trim_start().starts_with("- ")
                && !here.trim_start().starts_with("- "))
            {
                break;
            }
        }
        end = Some(k);
    }
    end.map(|k| Block {
        from: here.len(),
        to: (k, lines[k].len()),
    })
}

fn level(line: &str) -> Option<usize> {
    let t = line.trim_start_matches(' ');
    if line.len() - t.len() > 3 {
        return None;
    }
    let n = t.chars().take_while(|c| *c == '#').count();
    ((1..=6).contains(&n) && t[n..].chars().next().is_none_or(|c| c == ' ')).then_some(n)
}

fn heading(lines: &[String], l: usize) -> Option<Block> {
    let fenced = super::markdown::fenced(lines);
    if fenced[l] {
        return None;
    }
    let n = level(&lines[l])?;
    let mut end = l;
    for (k, line) in lines.iter().enumerate().skip(l + 1) {
        if !fenced[k] && level(line).is_some_and(|m| m <= n) {
            break;
        }
        if !line.trim().is_empty() {
            end = k;
        }
    }
    (end > l).then(|| Block {
        from: lines[l].len(),
        to: (end, lines[end].len()),
    })
}

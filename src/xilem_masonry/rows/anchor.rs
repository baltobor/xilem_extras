//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Scroll anchoring: when rows above the viewport are added or removed, the rows on screen
//! stay where they are, like `overflow-anchor` in a browser.
//!
//! The scroll state knows rows only by index, so an insertion above shifts the content
//! under an unchanged offset. The view knows the rows by key: it keeps the keys of the
//! loaded rows ([`KeyWindow`]), taken from the same app state as the rows, so they stay
//! right even when a source reads its keys from the app state. On the next rebuild the
//! first visible row is looked up by key in the new rows, and scrolled back to its place.
//!
//! - The anchor is the first visible row; if it is gone (an unplugged device), the next
//!   row below it that still exists takes its place.
//! - At the very top there is no anchor: rows added above come into view, as at the top
//!   of a log.
//! - Rows added or removed below the anchor move nothing above it.

use std::ops::Range;

/// The most rows below the anchor that are tried when the anchor itself is gone.
const MAX_CANDIDATES: usize = 64;

/// The keys of a range of rows, as they were in the last rebuild.
#[derive(Debug, Clone)]
pub struct KeyWindow<K> {
    start: usize,
    keys: Vec<Option<K>>,
}

impl<K> Default for KeyWindow<K> {
    fn default() -> Self {
        Self {
            start: 0,
            keys: Vec::new(),
        }
    }
}

impl<K: Clone + PartialEq> KeyWindow<K> {
    /// Takes the keys of `range`.
    pub fn capture(&mut self, range: Range<usize>, key: impl Fn(usize) -> Option<K>) {
        self.start = range.start;
        self.keys = range.map(key).collect();
    }

    /// The rows from `row` downwards that have a key, with the key: the anchor and the
    /// rows that can take its place.
    fn candidates(&self, row: usize) -> impl Iterator<Item = (usize, &K)> {
        let skip = row.checked_sub(self.start).unwrap_or(self.keys.len());
        self.keys
            .iter()
            .enumerate()
            .skip(skip)
            .filter_map(|(i, key)| key.as_ref().map(|key| (self.start + i, key)))
            .take(MAX_CANDIDATES)
    }

    /// Where the anchor `row` is among the new rows: `(old row, new row)` of the first
    /// candidate that still exists. `None` if the window does not cover `row` or none of
    /// the candidates is left.
    ///
    /// The common case, nothing moved, costs one key: the anchor's key is first looked for
    /// at its old index.
    pub fn find(
        &self,
        row: usize,
        len: usize,
        key: impl Fn(usize) -> Option<K>,
    ) -> Option<(usize, usize)> {
        let candidates: Vec<(usize, &K)> = self.candidates(row).collect();
        let (first_row, first_key) = *candidates.first()?;
        if first_row < len && key(first_row).as_ref() == Some(first_key) {
            return Some((first_row, first_row));
        }
        let mut best: Option<(usize, usize, usize)> = None;
        for new_row in 0..len {
            let Some(new_key) = key(new_row) else {
                continue;
            };
            if let Some(rank) = candidates.iter().position(|(_, k)| **k == new_key)
                && best.is_none_or(|(r, ..)| rank < r)
            {
                best = Some((rank, candidates[rank].0, new_row));
                if rank == 0 {
                    break;
                }
            }
        }
        best.map(|(_, old, new)| (old, new))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(keys: &[&'static str], start: usize) -> KeyWindow<&'static str> {
        let mut w = KeyWindow::default();
        w.capture(start..start + keys.len(), |row| Some(keys[row - start]));
        w
    }

    fn lookup<'a>(rows: &'a [&'static str]) -> impl Fn(usize) -> Option<&'static str> + 'a {
        |row| rows.get(row).copied()
    }

    #[test]
    fn unchanged_rows_find_the_anchor_in_place() {
        let w = window(&["a", "b", "c", "d"], 0);
        assert_eq!(w.find(2, 4, lookup(&["a", "b", "c", "d"])), Some((2, 2)));
    }

    #[test]
    fn rows_added_above_move_the_anchor_down() {
        let w = window(&["c", "d", "e"], 2);
        let new = ["a", "b", "x", "y", "c", "d", "e"];
        assert_eq!(w.find(2, new.len(), lookup(&new)), Some((2, 4)));
    }

    #[test]
    fn a_removed_anchor_gives_way_to_the_next_row() {
        let w = window(&["c", "d", "e"], 2);
        let new = ["a", "b", "d", "e"];
        assert_eq!(w.find(2, new.len(), lookup(&new)), Some((3, 2)));
    }

    #[test]
    fn rows_without_key_are_skipped() {
        let mut w = KeyWindow::default();
        w.capture(0..3, |row| [None, Some("b"), Some("c")][row]);
        assert_eq!(
            w.find(0, 2, |row| [Some("z"), Some("b")][row]),
            Some((1, 1))
        );
    }

    #[test]
    fn nothing_to_anchor_outside_the_window_or_when_all_rows_are_gone() {
        let w = window(&["c", "d"], 2);
        assert_eq!(
            w.find(0, 4, lookup(&["a", "b", "c", "d"])),
            None,
            "above the window"
        );
        assert_eq!(w.find(9, 4, lookup(&["a", "b", "c", "d"])), None);
        assert_eq!(w.find(2, 2, lookup(&["a", "b"])), None);
    }
}

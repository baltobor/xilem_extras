//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Type-to-jump: pressing a letter moves to the next row whose label starts with it.
//!
//! The search starts after the current row and wraps around, so pressing the same letter
//! again steps through all rows with that letter one by one. No timer and no typed-prefix
//! buffer are needed: the current row is the whole state.

use std::borrow::Cow;

/// The next row after `current` (or from the top, without a current row) whose label starts
/// with `typed`, ignoring case. Rows without a label (section headers) are skipped.
pub fn next_match<'a>(
    count: usize,
    current: Option<usize>,
    typed: char,
    mut label: impl FnMut(usize) -> Option<Cow<'a, str>>,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let start = current.map_or(0, |row| row + 1);
    (0..count)
        .map(|offset| (start + offset) % count)
        .find(|&row| label(row).is_some_and(|label| starts_with_ignoring_case(&label, typed)))
}

fn starts_with_ignoring_case(label: &str, typed: char) -> bool {
    label
        .chars()
        .next()
        .is_some_and(|first| first.to_lowercase().eq(typed.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 6] = [
        "apple",
        "Banana",
        "avocado",
        "cherry",
        "Apricot",
        "blueberry",
    ];

    fn find(current: Option<usize>, typed: char) -> Option<usize> {
        next_match(NAMES.len(), current, typed, |row| {
            Some(Cow::Borrowed(NAMES[row]))
        })
    }

    #[test]
    fn jumps_to_the_first_match() {
        assert_eq!(find(None, 'c'), Some(3));
    }

    #[test]
    fn ignores_case() {
        assert_eq!(find(None, 'B'), Some(1));
        assert_eq!(find(Some(1), 'b'), Some(5));
    }

    #[test]
    fn repeated_presses_step_through_the_matches_and_wrap() {
        let first = find(None, 'a');
        let second = find(first, 'a');
        let third = find(second, 'a');
        let fourth = find(third, 'a');
        assert_eq!(
            [first, second, third, fourth],
            [Some(0), Some(2), Some(4), Some(0)]
        );
    }

    #[test]
    fn stays_when_the_current_row_is_the_only_match() {
        assert_eq!(find(Some(3), 'c'), Some(3));
    }

    #[test]
    fn no_match() {
        assert_eq!(find(Some(2), 'z'), None);
        assert_eq!(next_match(0, None, 'a', |_| None), None);
    }

    #[test]
    fn skips_rows_without_label() {
        let found = next_match(3, None, 'x', |row| {
            (row == 2).then_some(Cow::Borrowed("x-ray"))
        });
        assert_eq!(found, Some(2));
    }
}

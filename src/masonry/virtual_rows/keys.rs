//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! What keys mean to rows: the navigation keys the rows handle themselves, and the keys a
//! container decides (see [`RowKey`]).

use xilem::masonry::core::keyboard::{Key, NamedKey};

/// A key the row container does not handle itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKey {
    /// Arrow left: collapse, or go to the parent.
    Left,
    /// Arrow right: expand, or go to the first child.
    Right,
    /// Space: toggle.
    Space,
    /// F2: start editing.
    Edit,
    /// Escape: cancel editing.
    Cancel,
    /// A typed character: jump to the next row whose label starts with it.
    Character(char),
}

/// A key the row container reports, with the row that had the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowKeyAction {
    /// The focused row, if any.
    pub row_index: Option<usize>,
    /// What was pressed, reduced to what a container can ask for.
    pub key: RowKey,
}

/// The row a navigation key moves the focus to, among rows `0..=last`; `page` rows fit in
/// the viewport.
pub(super) fn navigation_target(
    key: &Key,
    current: Option<usize>,
    last: usize,
    page: usize,
) -> Option<usize> {
    match key {
        Key::Named(NamedKey::ArrowUp) => Some(current.map_or(0, |i| i.saturating_sub(1))),
        Key::Named(NamedKey::ArrowDown) => Some(current.map_or(0, |i| (i + 1).min(last))),
        Key::Named(NamedKey::Home) => Some(0),
        Key::Named(NamedKey::End) => Some(last),
        Key::Named(NamedKey::PageUp) => Some(current.map_or(0, |i| i.saturating_sub(page))),
        Key::Named(NamedKey::PageDown) => Some(current.map_or(0, |i| (i + page).min(last))),
        _ => None,
    }
}

/// The keys a container wants reported; all others stay unhandled, for its ancestors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReportedKeys {
    /// Left, Right, Space, F2 and Escape.
    pub tree: bool,
    /// Typed characters, for type-to-jump.
    pub typed: bool,
}

/// The key a container decides itself, if it wants it reported; `command` is ⌘/Ctrl, whose
/// shortcuts are not typed characters.
pub(super) fn container_key(key: &Key, command: bool, reported: ReportedKeys) -> Option<RowKey> {
    let row_key = row_key(key, command)?;
    let wanted = match row_key {
        RowKey::Character(_) => reported.typed,
        _ => reported.tree,
    };
    wanted.then_some(row_key)
}

fn row_key(key: &Key, command: bool) -> Option<RowKey> {
    match key {
        Key::Named(NamedKey::ArrowLeft) => Some(RowKey::Left),
        Key::Named(NamedKey::ArrowRight) => Some(RowKey::Right),
        Key::Named(NamedKey::F2) => Some(RowKey::Edit),
        Key::Named(NamedKey::Escape) => Some(RowKey::Cancel),
        Key::Character(c) if c.as_str() == " " => Some(RowKey::Space),
        Key::Character(c) if !command => c.chars().next().map(RowKey::Character),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(key: NamedKey) -> Key {
        Key::Named(key)
    }

    #[test]
    fn navigation_moves_within_the_rows() {
        assert_eq!(
            navigation_target(&named(NamedKey::ArrowDown), None, 9, 4),
            Some(0)
        );
        assert_eq!(
            navigation_target(&named(NamedKey::ArrowDown), Some(9), 9, 4),
            Some(9)
        );
        assert_eq!(
            navigation_target(&named(NamedKey::ArrowUp), Some(0), 9, 4),
            Some(0)
        );
        assert_eq!(
            navigation_target(&named(NamedKey::PageDown), Some(7), 9, 4),
            Some(9)
        );
        assert_eq!(
            navigation_target(&named(NamedKey::PageUp), Some(7), 9, 4),
            Some(3)
        );
        assert_eq!(
            navigation_target(&named(NamedKey::End), None, 9, 4),
            Some(9)
        );
        assert_eq!(
            navigation_target(&named(NamedKey::ArrowLeft), Some(3), 9, 4),
            None
        );
    }

    #[test]
    fn typed_characters_are_container_keys_but_shortcuts_are_not() {
        let a = Key::Character("a".into());
        assert_eq!(row_key(&a, false), Some(RowKey::Character('a')));
        assert_eq!(row_key(&a, true), None);
        assert_eq!(
            row_key(&Key::Character(" ".into()), false),
            Some(RowKey::Space)
        );
        assert_eq!(row_key(&named(NamedKey::F2), false), Some(RowKey::Edit));
    }

    /// Escape in a list must reach the sheet around it, for example.
    #[test]
    fn only_wanted_keys_are_reported() {
        let a = Key::Character("a".into());
        let escape = named(NamedKey::Escape);
        let typed = ReportedKeys {
            typed: true,
            tree: false,
        };
        assert_eq!(
            container_key(&a, false, typed),
            Some(RowKey::Character('a'))
        );
        assert_eq!(container_key(&escape, false, typed), None);
        assert_eq!(container_key(&a, false, ReportedKeys::default()), None);
    }
}

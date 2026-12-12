//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).
//! Matching key presses against the commands' shortcuts.

use super::model::{Key, LayoutItem, MenuLayout, Modifiers, PlatformKind, Shortcut};
use masonry::core::keyboard::{Key as KeyboardKey, KeyboardEvent, NamedKey};

/// The shortcut a key press stands for, if it can stand for one.
pub(crate) fn shortcut_of(event: &KeyboardEvent, platform: PlatformKind) -> Option<Shortcut> {
    let key = menu_key(&event.key)?;
    Some(Shortcut::new(key, menu_modifiers(event, platform)))
}

fn menu_key(key: &KeyboardKey) -> Option<Key> {
    match key {
        KeyboardKey::Character(text) => character_key(text),
        KeyboardKey::Named(NamedKey::Escape) => Some(Key::Escape),
        KeyboardKey::Named(NamedKey::Enter) => Some(Key::Return),
        KeyboardKey::Named(NamedKey::Tab) => Some(Key::Tab),
        KeyboardKey::Named(NamedKey::Backspace | NamedKey::Delete) => Some(Key::Delete),
        KeyboardKey::Named(named) => function_key(named),
    }
}

/// The key of a typed text, if it is a single character.
fn character_key(text: &str) -> Option<Key> {
    let mut chars = text.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    Some(match c {
        ' ' => Key::Space,
        _ => Key::Char(c.to_ascii_uppercase()),
    })
}

/// F1 to F12.
fn function_key(key: &NamedKey) -> Option<Key> {
    use NamedKey::*;
    const FUNCTION_KEYS: [NamedKey; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    (1..)
        .zip(&FUNCTION_KEYS)
        .find_map(|(number, named)| (named == key).then_some(Key::F(number)))
}

/// ⌘ is primary on macOS and Control is separate; elsewhere Control is primary.
fn menu_modifiers(event: &KeyboardEvent, platform: PlatformKind) -> Modifiers {
    let pressed = event.modifiers;
    let is_mac = platform == PlatformKind::Mac;
    Modifiers {
        primary: if is_mac {
            pressed.meta()
        } else {
            pressed.ctrl()
        },
        shift: pressed.shift(),
        alt: pressed.alt(),
        control: is_mac && pressed.ctrl(),
    }
}

/// Letters compare case-insensitively.
fn normalized(shortcut: Shortcut) -> Shortcut {
    match shortcut.key {
        Key::Char(c) => Shortcut::new(Key::Char(c.to_ascii_uppercase()), shortcut.modifiers),
        _ => shortcut,
    }
}

/// The id of the enabled command whose shortcut is `pressed`, if any.
pub(crate) fn command_for(layout: &MenuLayout, pressed: Shortcut) -> Option<String> {
    let pressed = normalized(pressed);
    layout.commands().into_iter().find_map(|item| match item {
        LayoutItem::Command {
            id,
            shortcut: Some(shortcut),
            enabled: true,
            ..
        } if normalized(*shortcut) == pressed => Some(id.clone()),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn function_keys_keep_their_number() {
        assert_eq!(function_key(&NamedKey::F1), Some(Key::F(1)));
        assert_eq!(function_key(&NamedKey::F12), Some(Key::F(12)));
        assert_eq!(function_key(&NamedKey::F13), None);
    }

    #[test]
    fn only_single_characters_are_keys() {
        assert_eq!(character_key("s"), Some(Key::Char('S')));
        assert_eq!(character_key(" "), Some(Key::Space));
        assert_eq!(character_key("ab"), None);
        assert_eq!(character_key(""), None);
    }
}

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
    let key = match &event.key {
        KeyboardKey::Character(text) => {
            let mut chars = text.chars();
            let c = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            if c == ' ' {
                Key::Space
            } else {
                Key::Char(c.to_ascii_uppercase())
            }
        }
        KeyboardKey::Named(NamedKey::Escape) => Key::Escape,
        KeyboardKey::Named(NamedKey::Enter) => Key::Return,
        KeyboardKey::Named(NamedKey::Tab) => Key::Tab,
        KeyboardKey::Named(NamedKey::Backspace | NamedKey::Delete) => Key::Delete,
        KeyboardKey::Named(named) => Key::F(function_key_number(named)?),
    };
    let m = event.modifiers;
    // ⌘ is primary on macOS and Control is separate; elsewhere Control is primary.
    let modifiers = if platform == PlatformKind::Mac {
        Modifiers {
            primary: m.meta(),
            shift: m.shift(),
            alt: m.alt(),
            control: m.ctrl(),
        }
    } else {
        Modifiers {
            primary: m.ctrl(),
            shift: m.shift(),
            alt: m.alt(),
            control: false,
        }
    };
    Some(Shortcut::new(key, modifiers))
}

fn function_key_number(key: &NamedKey) -> Option<u8> {
    use NamedKey::*;
    let n = match key {
        F1 => 1,
        F2 => 2,
        F3 => 3,
        F4 => 4,
        F5 => 5,
        F6 => 6,
        F7 => 7,
        F8 => 8,
        F9 => 9,
        F10 => 10,
        F11 => 11,
        F12 => 12,
        _ => return None,
    };
    Some(n)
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

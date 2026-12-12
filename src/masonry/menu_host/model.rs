//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! The menu a [`MenuHost`](super::MenuHost) shows: plain data, no widgets.
//!
//! The names and shapes follow the menu layout of a launcher-level menu on purpose (`MenuLayout`,
//! `LayoutMenu`, `LayoutItem`, `Shortcut`, `PlatformKind`), so a launcher that owns
//! the menu later can hand its layout over with a one-to-one conversion.

/// The desktop convention family: decides shortcut modifiers and their display.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlatformKind {
    /// macOS: ⌘ is the primary modifier.
    Mac,
    /// Windows: Ctrl is the primary modifier.
    Windows,
    /// Linux, GNOME / GTK conventions.
    Gnome,
    /// Linux, KDE conventions.
    Kde,
}

impl PlatformKind {
    /// The conventions of the platform this binary runs on.
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else if std::env::var("XDG_CURRENT_DESKTOP")
            .map(|d| d.to_ascii_uppercase().contains("KDE"))
            .unwrap_or(false)
        {
            Self::Kde
        } else {
            Self::Gnome
        }
    }
}

/// The main key of a [`Shortcut`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A character key (letters are case-insensitive).
    Char(char),
    /// A function key `F1`..`F12`.
    F(u8),
    /// Escape.
    Escape,
    /// Return / Enter.
    Return,
    /// Tab.
    Tab,
    /// Space bar.
    Space,
    /// Backspace / Delete.
    Delete,
}

/// Modifier keys of a [`Shortcut`].
///
/// `primary` is the platform's command modifier: ⌘ on macOS, Ctrl elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Modifiers {
    /// ⌘ on macOS, Ctrl elsewhere.
    pub primary: bool,
    /// Shift.
    pub shift: bool,
    /// Option on macOS, Alt elsewhere.
    pub alt: bool,
    /// Control on macOS (elsewhere Control is `primary`).
    pub control: bool,
}

/// A platform-neutral keyboard shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut {
    /// The main key.
    pub key: Key,
    /// The modifiers.
    pub modifiers: Modifiers,
}

impl Shortcut {
    /// A shortcut with explicit modifiers.
    pub const fn new(key: Key, modifiers: Modifiers) -> Self {
        Self { key, modifiers }
    }

    /// A key without modifiers (e.g. `F1`).
    pub const fn plain(key: Key) -> Self {
        Self::new(
            key,
            Modifiers {
                primary: false,
                shift: false,
                alt: false,
                control: false,
            },
        )
    }

    /// primary + `c` (⌘C on macOS, Ctrl+C elsewhere).
    pub const fn primary(c: char) -> Self {
        Self::new(
            Key::Char(c),
            Modifiers {
                primary: true,
                shift: false,
                alt: false,
                control: false,
            },
        )
    }

    /// primary + Shift + `c`.
    pub const fn primary_shift(c: char) -> Self {
        Self::new(
            Key::Char(c),
            Modifiers {
                primary: true,
                shift: true,
                alt: false,
                control: false,
            },
        )
    }

    /// Human-readable form for the menu's shortcut column
    /// (`⇧⌘Z` on macOS, `Ctrl+Shift+Z` elsewhere).
    pub fn display(&self, platform: PlatformKind) -> String {
        let mac = platform == PlatformKind::Mac;
        let key = match self.key {
            Key::Char(c) => c.to_ascii_uppercase().to_string(),
            Key::F(n) => format!("F{n}"),
            Key::Escape => "Esc".into(),
            Key::Return if mac => "↩".into(),
            Key::Return => "Enter".into(),
            Key::Tab => "Tab".into(),
            Key::Space => "Space".into(),
            Key::Delete if mac => "⌫".into(),
            Key::Delete => "Backspace".into(),
        };
        let m = self.modifiers;
        let mut s = String::new();
        if mac {
            for (on, sign) in [
                (m.control, '⌃'),
                (m.alt, '⌥'),
                (m.shift, '⇧'),
                (m.primary, '⌘'),
            ] {
                if on {
                    s.push(sign);
                }
            }
            s.push_str(&key);
        } else {
            for (on, name) in [
                (m.primary || m.control, "Ctrl+"),
                (m.shift, "Shift+"),
                (m.alt, "Alt+"),
            ] {
                if on {
                    s.push_str(name);
                }
            }
            s.push_str(&key);
        }
        s
    }
}

/// One entry of a menu.
#[derive(Clone, Debug, PartialEq)]
pub enum LayoutItem {
    /// A command, reported through its id when chosen.
    Command {
        /// Command id, handed back in [`MenuCommand`](super::MenuCommand).
        id: String,
        /// Displayed title.
        title: String,
        /// Shortcut, matched by the host and shown in the right column.
        shortcut: Option<Shortcut>,
        /// Enabled state.
        enabled: bool,
        /// Check state, if checkable.
        checked: Option<bool>,
    },
    /// A separator.
    Separator,
    /// A submenu.
    Submenu {
        /// Title.
        title: String,
        /// Items.
        items: Vec<Self>,
    },
}

impl LayoutItem {
    /// An enabled command without shortcut or check mark.
    pub fn command(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self::Command {
            id: id.into(),
            title: title.into(),
            shortcut: None,
            enabled: true,
            checked: None,
        }
    }

    /// A submenu.
    pub fn submenu(title: impl Into<String>, items: Vec<Self>) -> Self {
        Self::Submenu {
            title: title.into(),
            items,
        }
    }

    /// Sets the shortcut of a command (no effect on other items).
    #[must_use]
    pub fn shortcut(mut self, value: Shortcut) -> Self {
        if let Self::Command { shortcut, .. } = &mut self {
            *shortcut = Some(value);
        }
        self
    }

    /// Sets the enabled state of a command (no effect on other items).
    #[must_use]
    pub fn enabled(mut self, value: bool) -> Self {
        if let Self::Command { enabled, .. } = &mut self {
            *enabled = value;
        }
        self
    }

    /// Makes a command checkable with this state (no effect on other items).
    #[must_use]
    pub fn checked(mut self, value: bool) -> Self {
        if let Self::Command { checked, .. } = &mut self {
            *checked = Some(value);
        }
        self
    }
}

/// A top-level menu: a title in the bar and its items.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutMenu {
    /// Title shown in the menu bar.
    pub title: String,
    /// Items.
    pub items: Vec<LayoutItem>,
}

impl LayoutMenu {
    /// A menu with these items.
    pub fn new(title: impl Into<String>, items: Vec<LayoutItem>) -> Self {
        Self {
            title: title.into(),
            items,
        }
    }
}

/// The complete menu bar.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct MenuLayout {
    /// Top-level menus, in bar order.
    pub menus: Vec<LayoutMenu>,
}

impl MenuLayout {
    /// A bar with these menus.
    pub fn new(menus: Vec<LayoutMenu>) -> Self {
        Self { menus }
    }

    /// All commands, depth first.
    pub fn commands(&self) -> Vec<&LayoutItem> {
        fn walk<'a>(items: &'a [LayoutItem], out: &mut Vec<&'a LayoutItem>) {
            for item in items {
                match item {
                    LayoutItem::Command { .. } => out.push(item),
                    LayoutItem::Submenu { items, .. } => walk(items, out),
                    LayoutItem::Separator => {}
                }
            }
        }
        let mut out = Vec::new();
        for menu in &self.menus {
            walk(&menu.items, &mut out);
        }
        out
    }
}

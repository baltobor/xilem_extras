//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! The palette of a [`MenuHost`](super::MenuHost): one for dark, one for light mode.

use masonry::peniko::Color;
use masonry::theme;

/// The colours a menu bar and its opened menus are painted with.
///
/// Masonry has no light/dark switch of its own, so the application picks the
/// palette, usually with [`MenuColors::from_dark`], and hands a new one over
/// when the mode changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuColors {
    /// Bar background.
    pub bar: Color,
    /// Background of the title under the pointer.
    pub bar_hover: Color,
    /// Background of the title whose menu is open.
    pub bar_open: Color,
    /// Line between the bar and the content.
    pub bar_line: Color,
    /// Background of an opened menu.
    pub panel: Color,
    /// Border of an opened menu.
    pub panel_border: Color,
    /// Background of the row under the pointer.
    pub row_hover: Color,
    /// Separator lines between groups of rows.
    pub separator: Color,
    /// Titles, row text and shortcuts (also on the highlighted title and row).
    pub text: Color,
    /// Text of disabled commands.
    pub text_disabled: Color,
}

impl MenuColors {
    /// Light text on dark surfaces, in masonry's default palette.
    pub const fn dark() -> Self {
        Self {
            bar: theme::ZYNC_900,
            bar_hover: theme::ZYNC_700,
            bar_open: theme::ACCENT_COLOR,
            bar_line: theme::ZYNC_700,
            panel: theme::ZYNC_800,
            panel_border: theme::ZYNC_600,
            row_hover: theme::ACCENT_COLOR,
            separator: theme::ZYNC_700,
            text: theme::TEXT_COLOR,
            text_disabled: theme::DISABLED_TEXT_COLOR,
        }
    }

    /// Dark text on light surfaces.
    pub const fn light() -> Self {
        Self {
            bar: Color::from_rgb8(0xf4, 0xf4, 0xf5),
            bar_hover: Color::from_rgb8(0xe4, 0xe4, 0xe7),
            bar_open: Color::from_rgb8(0xc6, 0xda, 0xf8),
            bar_line: Color::from_rgb8(0xd4, 0xd4, 0xd8),
            panel: Color::from_rgb8(0xff, 0xff, 0xff),
            panel_border: Color::from_rgb8(0xd4, 0xd4, 0xd8),
            row_hover: Color::from_rgb8(0xc6, 0xda, 0xf8),
            separator: Color::from_rgb8(0xe4, 0xe4, 0xe7),
            text: Color::from_rgb8(0x18, 0x18, 0x1b),
            text_disabled: Color::from_rgb8(0xa1, 0xa1, 0xaa),
        }
    }

    /// [`dark`](Self::dark) if `dark` is true, otherwise [`light`](Self::light).
    pub const fn from_dark(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }
}

impl Default for MenuColors {
    fn default() -> Self {
        Self::dark()
    }
}

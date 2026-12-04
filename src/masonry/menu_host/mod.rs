//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! A menu bar drawn with masonry, wrapped around the application's content.
//!
//! [`MenuHost`] is an ordinary widget built only on masonry's public `Widget` and
//! `Subwindow` traits; neither masonry nor xilem knows about it:
//!
//! - The bar sits on top and takes its height from ordinary layout, so the content
//!   below is laid out as if the bar did not exist and needs no knowledge of the menu.
//! - An opened menu is a subwindow above the content, with its submenus as further
//!   panels of the same subwindow. Clicking outside closes it.
//! - Shortcuts are matched by the host: key presses the focused widget does not handle
//!   bubble up to it. As the outermost view of a xilem app it is also the window's focus
//!   fallback, so shortcuts work when no widget has focus.
//! - Choosing a command emits [`MenuCommand`] with the command id.
//! - Colours come from [`MenuColors`]: dark by default, light on request. Masonry has no
//!   light/dark switch, so the application passes the palette and a new one on change.
//!
//! The menu is plain data ([`MenuLayout`]), shaped like a launcher's menu layout so the host
//! can later be installed by a launcher instead of by the app's view tree.

mod cascade;
mod colors;
mod host;
pub mod model;
mod row;
mod shortcut;

#[cfg(test)]
mod tests;

pub use colors::MenuColors;
pub use host::{MenuCommand, MenuHost};
pub use model::{Key, LayoutItem, LayoutMenu, MenuLayout, Modifiers, PlatformKind, Shortcut};

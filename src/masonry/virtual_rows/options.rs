//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! What a container chooses about its rows.

use xilem::masonry::peniko::Color;

use super::keys::ReportedKeys;
use super::scrollbar::ScrollbarColors;

/// The settings of [`VirtualRows`](super::VirtualRows). Plain values: a change takes effect
/// with the next event or paint.
#[derive(Debug, Clone, Copy, Default)]
pub struct RowOptions {
    /// Painted behind the row under the pointer; `None` for no hover.
    pub hover_color: Option<Color>,
    /// The keys the container decides itself.
    pub reported_keys: ReportedKeys,
    /// Leaves clicks to the rows (buttons that tell icon, label and chevron apart); a press
    /// then only gives the container the keyboard focus.
    pub rows_take_clicks: bool,
    /// The colours of the built-in scrollbar.
    pub scrollbar_colors: ScrollbarColors,
}

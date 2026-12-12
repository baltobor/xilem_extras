//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! What the pointer or the keyboard did to the rows, as told to the view.

use super::keys::RowKeyAction;

/// A row was clicked or reached with the keyboard.
#[derive(Debug, Clone)]
pub struct RowPress {
    /// Position among all rows, not only the loaded ones.
    pub row_index: usize,
    /// The row that had the focus before.
    pub previous: Option<usize>,
    /// Click count (1 = single, 2 = double, 0 = keyboard).
    pub click_count: u32,
    /// Whether shift was held.
    pub shift: bool,
    /// Whether command/ctrl was held.
    pub command: bool,
}

/// What a pointer or key event on the rows came to.
#[derive(Debug, Clone)]
pub enum RowEvent {
    /// A row was selected (single click or keyboard navigation).
    Select(RowPress),
    /// A row was activated (double click or Enter).
    Activate(RowPress),
    /// A key for the container (see [`RowKey`](super::RowKey)).
    Key(RowKeyAction),
}

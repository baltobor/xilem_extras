//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! The core shared by every virtualized row container: list, sectioned list, forest, tree
//! and table.
//!
//! A widget embeds [`VirtualRows`] and adds only what is its own: the table its header and
//! columns, the list nothing. The parts behind it, one per file:
//!
//! ```text
//! VirtualRows ─┬─ RowOptions      what the container chose: colours, keys, clicks
//! (rows.rs)    ├─ RowSlots        the loaded widgets and the range protocol
//!              ├─ RowViewport     the area on screen, wheel, scrolling a row into view
//!              │   └─ RowScrollState   row heights, vertical position, range to load
//!              ├─ Scrollbar, RowHover
//!              └─ input.rs        pointer and keyboard, reported as RowEvent
//! ```
//!
//! Views reach the rows of a widget through [`RowLoader`] and [`RowControl`].
//!
//! # Range protocol
//!
//! 1. [`VirtualRows::layout`] computes the target range and returns a [`RowRangeAction`]
//!    when it differs from the active range; the widget submits it.
//! 2. The view calls [`RowLoader::will_handle_action`], adds and removes rows, and calls
//!    [`RowLoader::did_handle_action`].
//!
//! # Keys
//!
//! Up, Down, Home, End, PageUp and PageDown move the focused row; Enter activates it. The
//! other keys a container asks for ([`ReportedKeys`]) are reported as a [`RowKey`], so a
//! forest can expand and collapse and every container can jump to the row whose label
//! starts with the typed character. Keys nobody asked for stay unhandled.

mod events;
mod host;
mod hover;
mod input;
mod keys;
mod options;
mod rows;
mod scrollbar;
mod slots;
mod state;
mod viewport;

pub use events::{RowEvent, RowPress};
pub use host::{RowControl, RowHost, RowLoader};
pub use keys::{ReportedKeys, RowKey, RowKeyAction};
pub use options::RowOptions;
pub use rows::VirtualRows;
pub use scrollbar::{SCROLLBAR_WIDTH, ScrollbarColors};
pub use slots::RowRangeAction;
pub use state::{RowHeight, RowScrollState};
pub use viewport::RowViewport;

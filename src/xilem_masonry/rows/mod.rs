//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Virtualized rows: the view every list-like container is built on.
//!
//! ```text
//! list ──┐
//!        ├── RowSource ── RowsView ── ListWidget ── VirtualRows
//! forest ┘   (tree = forest with one root)
//! table ───────────── RowChildren ── TableWidget ── VirtualRows
//! ```
//!
//! A [`RowSource`] says what the rows are: how many, their keys, their labels and their
//! views. [`RowsView`] does everything else: it loads only the rows in view, tracks the
//! selection, answers the keyboard (including type-to-jump), and reports [`RowAction`]s.
//!
//! Rows are built while scrolling, so a source cannot borrow from the app state. It either
//! reads the state through a projection (`|m: &Model| &m.contacts`, as `list` and `forest`
//! do), or holds what it needs (as `tree_view` does).

mod anchor;
mod children;
mod source;
#[cfg(test)]
mod tests;
pub mod type_select;
mod view;

pub use children::RowChildren;
pub use source::{RowAction, RowCommand, RowInfo, RowSource, RowView};
pub use view::{IsSelected, RowHandler, RowsView, RowsViewState, rows};

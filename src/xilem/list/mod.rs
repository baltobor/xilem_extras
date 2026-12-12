//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! The list: virtualized rows over a slice of the model, optionally in sections.
//!
//! The list is the base of the row containers: a forest is a list over its flattened nodes,
//! a tree is a forest with one root, and a table is a list with a header. A list over a
//! node's children is therefore the "list subset" of a tree.
//!
//! ```ignore
//! list(|m: &Model| &m.contacts)
//!     .row(|contact, info| contact_row(contact, info.selected))
//!     .label_for(|contact| contact.name.clone())
//!     .selection(|m| &m.selection)
//!     .on_action(|m, action| {
//!         if let RowAction::Select(id, mods) = action {
//!             m.selection.select(id, mods);
//!         }
//!     })
//!     .build()
//! ```
//!
//! Keyboard: Up, Down, Home, End, PageUp, PageDown select; Enter activates; a letter
//! jumps to the next row starting with it (again: the one after that).

mod source;

pub use source::{List, ListSection, ListSnapshot, ListSource, ListStyle, list};

pub use crate::masonry::list::{ListWidget, ListWidgetAction};
pub use crate::xilem_masonry::rows::{
    RowAction, RowCommand, RowInfo, RowSource, RowView, RowsView, RowsViewState, rows, type_select,
};

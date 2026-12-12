//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Tree views for xilem.
//!
//! The row containers build on each other:
//!
//! 1. [`list`](crate::xilem::list::list) — virtualized rows over a slice.
//! 2. [`forest`] — a list over the flattened, visible nodes of several roots, with the
//!    tree keys (Left, Right, Space). [`tree`] is a forest with one root.
//! 3. [`tree_view`] / [`tree_forest_view`] / [`TreeView`] — the batteries-included tree:
//!    a forest whose rows are [`disclosure_row`]s with icons, selection highlight,
//!    context menu and inline renaming. Use this.
//!
//! All of them get keyboard navigation, scrolling and type-to-jump from the list.

mod disclosure_row;
mod expansion_state;
mod flatten;
mod forest;
mod tree_row;
mod tree_view_builder;
mod types;

pub use expansion_state::ExpansionState;
pub use types::{TreeAction, TreeStyle};

pub use forest::{Forest, ForestSource, NodeInfo, forest, tree};

// Canonical tree view. `tree_view` is the single-root constructor;
// `tree_forest_view` is the multi-root flavour. Both share `TreeView`
// as their builder type so every opt-in (selection, icon_for, …)
// works identically across the two.
pub use tree_view_builder::{
    DEFAULT_CHEVRON_COLOR, DEFAULT_SELECTED_BG, DEFAULT_TEXT_COLOR, HighlightFill, TreeRows,
    TreeView, tree_forest_view, tree_view,
};

// Primitives — exposed for power users building custom tree-like views.
pub use disclosure_row::{DEFAULT_CHEVRON_COL_WIDTH, DEFAULT_INDENT_PER_DEPTH, disclosure_row};
pub use flatten::{FlattenedNode, flatten_forest_with_parents, flatten_tree_with_parents, node_at};

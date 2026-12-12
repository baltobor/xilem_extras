//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! [`RowSource`]: what the rows of a container are, and what happens on them.

use std::borrow::Cow;

use xilem::AnyWidgetView;

use crate::masonry::virtual_rows::{ReportedKeys, RowKey};
use crate::xilem::traits::SelectionModifiers;

/// The view of one row.
pub type RowView<State> = Box<AnyWidgetView<State, ()>>;

/// What a row's view gets to know about the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowInfo {
    /// The row's position in the container.
    pub index: usize,
    /// Whether the row's key is selected.
    pub selected: bool,
    /// Whether the row is an odd row of a striped container.
    pub striped: bool,
    /// The section of the row, in a sectioned list.
    pub section: Option<usize>,
}

/// What happened to a row, reported to the handler with the row's key.
#[derive(Debug, Clone, PartialEq)]
pub enum RowAction<K> {
    /// Selected: by a click, the arrow keys or type-to-jump.
    Select(K, SelectionModifiers),
    /// Activated: double click or Enter.
    Activate(K),
    /// Expand or collapse (forest: Left, Right, Space).
    Toggle(K),
    /// Start editing (F2).
    Edit(K),
    /// Cancel editing (Escape).
    Cancel(K),
}

/// How a source answers a key.
#[derive(Debug, Clone, PartialEq)]
pub enum RowCommand<K> {
    /// Move the selection to this row (a forest's Left goes to the parent).
    Focus(usize),
    /// Report an action.
    Emit(RowAction<K>),
}

/// What the rows of a container are.
pub trait RowSource: Send + Sync + 'static {
    /// The app state the rows are read from.
    type State: 'static;
    /// The key identifying a row's item, e.g. for the selection.
    type Key: Clone + PartialEq + 'static;
    /// Derived from the state each time the app logic runs: a forest's flattened nodes,
    /// a sectioned list's index map.
    type Snapshot: 'static;

    /// Derives the snapshot.
    fn snapshot(&self, state: &Self::State) -> Self::Snapshot;

    /// The number of rows.
    fn len(&self, snapshot: &Self::Snapshot) -> usize;

    /// The key of a row; `None` for rows that cannot be selected (section headers).
    fn key(&self, state: &Self::State, snapshot: &Self::Snapshot, row: usize) -> Option<Self::Key>;

    /// The label type-to-jump matches against; `None` to skip the row.
    fn label<'s>(
        &'s self,
        state: &'s Self::State,
        snapshot: &'s Self::Snapshot,
        row: usize,
    ) -> Option<Cow<'s, str>>;

    /// The view of a row.
    fn row(
        &self,
        state: &Self::State,
        snapshot: &Self::Snapshot,
        info: RowInfo,
    ) -> RowView<Self::State>;

    /// Which keys the source answers: with `tree`, [`on_key`](Self::on_key); with `typed`,
    /// type-to-jump by [`label`](Self::label).
    fn reported_keys(&self) -> ReportedKeys;

    /// Answers Left, Right, Space, F2 and Escape; type-to-jump is the same for all rows.
    fn on_key(
        &self,
        _state: &Self::State,
        _snapshot: &Self::Snapshot,
        _row: usize,
        _key: RowKey,
    ) -> Option<RowCommand<Self::Key>> {
        None
    }
}

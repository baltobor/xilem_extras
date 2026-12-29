//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! The forest: a list over the flattened, visible nodes of several roots.
//!
//! The list does the rows, the selection, scrolling and the keyboard; the forest adds the
//! flattening, the node's depth and expansion for its rows, and the tree keys:
//!
//!  * Left — collapse if expanded, else move to the parent
//!  * Right — expand if collapsed, else move to the first child
//!  * Space — toggle expand/collapse
//!  * F2 — start editing; Escape — cancel it
//!
//! A tree is a forest with one root ([`tree`]).

use std::borrow::Cow;
use std::sync::Arc;

use xilem::WidgetView;
use xilem::masonry::peniko::Color;
use xilem::views::label;

use super::ExpansionState;
use super::flatten::{FlattenedNode, flatten_forest_with_parents, node_at};
use crate::masonry::virtual_rows::{ReportedKeys, RowHeight, RowKey};
use crate::xilem::traits::{SelectionState, TreeNode};
use crate::xilem_masonry::rows::{
    IsSelected, RowAction, RowCommand, RowHandler, RowInfo, RowSource, RowView, RowsView, rows,
};

type RootsFn<State, N> = dyn for<'s> Fn(&'s State) -> &'s [N] + Send + Sync;
type ExpansionFn<State, K> = dyn for<'s> Fn(&'s State) -> &'s ExpansionState<K> + Send + Sync;
type NodeRowFn<State, N> = dyn Fn(&State, &N, NodeInfo) -> RowView<State> + Send + Sync;
type LabelFn<N> = dyn Fn(&N) -> String + Send + Sync;

/// What a node's row gets to know about the node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeInfo {
    /// The row: position, selection, striping.
    pub row: RowInfo,
    /// The depth of the node (roots are 0).
    pub depth: usize,
    /// Whether the node is expanded.
    pub is_expanded: bool,
    /// Whether the node can be expanded.
    pub is_expandable: bool,
}

/// The rows of a forest.
pub struct ForestSource<State, N: TreeNode> {
    roots: Arc<RootsFn<State, N>>,
    expansion: Arc<ExpansionFn<State, N::Key>>,
    row: Arc<NodeRowFn<State, N>>,
    label: Option<Arc<LabelFn<N>>>,
}

impl<State, N> RowSource for ForestSource<State, N>
where
    State: 'static,
    N: TreeNode + 'static,
    N::Key: Clone + Sync,
{
    type State = State;
    type Key = N::Key;
    type Snapshot = Vec<FlattenedNode<N::Key>>;

    fn snapshot(&self, state: &State) -> Self::Snapshot {
        let mut flat = Vec::new();
        flatten_forest_with_parents((self.roots)(state), (self.expansion)(state), &mut flat);
        flat
    }

    fn len(&self, flat: &Self::Snapshot) -> usize {
        flat.len()
    }

    fn key(&self, _state: &State, flat: &Self::Snapshot, row: usize) -> Option<N::Key> {
        flat.get(row).map(|node| node.id.clone())
    }

    fn label<'s>(
        &'s self,
        state: &'s State,
        flat: &'s Self::Snapshot,
        row: usize,
    ) -> Option<Cow<'s, str>> {
        let node = node_at((self.roots)(state), flat, row)?;
        Some(match &self.label {
            Some(label) => Cow::Owned(label(node)),
            None => Cow::Borrowed(node.label()),
        })
    }

    fn reported_keys(&self) -> ReportedKeys {
        ReportedKeys {
            typed: true,
            tree: true,
        }
    }

    fn row(&self, state: &State, flat: &Self::Snapshot, info: RowInfo) -> RowView<State> {
        let (Some(entry), Some(node)) = (
            flat.get(info.index),
            node_at((self.roots)(state), flat, info.index),
        ) else {
            return label("").boxed();
        };
        (self.row)(
            state,
            node,
            NodeInfo {
                row: info,
                depth: entry.depth,
                is_expanded: entry.is_expanded,
                is_expandable: entry.is_expandable,
            },
        )
    }

    fn on_key(
        &self,
        _state: &State,
        flat: &Self::Snapshot,
        row: usize,
        key: RowKey,
    ) -> Option<RowCommand<N::Key>> {
        tree_key(flat, row, key)
    }
}

/// The answer of a tree to a key on `row`.
pub(super) fn tree_key<K: Clone>(
    flat: &[FlattenedNode<K>],
    row: usize,
    key: RowKey,
) -> Option<RowCommand<K>> {
    let node = flat.get(row)?;
    let emit = |action: fn(K) -> RowAction<K>| Some(RowCommand::Emit(action(node.id.clone())));
    match key {
        RowKey::Left if node.is_expanded && node.is_expandable => emit(RowAction::Toggle),
        RowKey::Left => node.parent_index.map(RowCommand::Focus),
        RowKey::Right if node.is_expandable && !node.is_expanded => emit(RowAction::Toggle),
        RowKey::Right if node.is_expandable && row + 1 < flat.len() => {
            Some(RowCommand::Focus(row + 1))
        }
        RowKey::Space if node.is_expandable => emit(RowAction::Toggle),
        RowKey::Edit => emit(RowAction::Edit),
        RowKey::Cancel => emit(RowAction::Cancel),
        _ => None,
    }
}

/// The builder of a forest; see [`forest`].
#[must_use = "a forest does nothing until .build() is called"]
pub struct Forest<State, N: TreeNode> {
    source: ForestSource<State, N>,
    row_height: RowHeight,
    hover_bg: Option<Color>,
    is_selected: Option<IsSelected<State, N::Key>>,
    handler: Option<RowHandler<State, N::Key>>,
}

/// A forest over the roots `roots` projects out of the app state, expanded as
/// `expansion` says.
///
/// Each row shows the node's label until [`Forest::row`] says what it shows.
pub fn forest<State, N>(
    roots: impl for<'s> Fn(&'s State) -> &'s [N] + Send + Sync + 'static,
    expansion: impl for<'s> Fn(&'s State) -> &'s ExpansionState<N::Key> + Send + Sync + 'static,
) -> Forest<State, N>
where
    State: 'static,
    N: TreeNode + 'static,
{
    Forest {
        source: ForestSource {
            roots: Arc::new(roots),
            expansion: Arc::new(expansion),
            row: Arc::new(|_state: &State, node: &N, _info| {
                label(node.label().to_string()).boxed()
            }),
            label: None,
        },
        row_height: RowHeight::Fixed(24.0),
        hover_bg: None,
        is_selected: None,
        handler: None,
    }
}

/// A tree: the forest of the single root `root` projects out of the app state.
pub fn tree<State, N>(
    root: impl for<'s> Fn(&'s State) -> &'s N + Send + Sync + 'static,
    expansion: impl for<'s> Fn(&'s State) -> &'s ExpansionState<N::Key> + Send + Sync + 'static,
) -> Forest<State, N>
where
    State: 'static,
    N: TreeNode + 'static,
{
    forest(move |state| std::slice::from_ref(root(state)), expansion)
}

impl<State, N> Forest<State, N>
where
    State: 'static,
    N: TreeNode + 'static,
    N::Key: Clone + Sync,
{
    /// The view of a node's row.
    pub fn row<V: WidgetView<State, ()>>(
        mut self,
        row: impl Fn(&N, NodeInfo) -> V + Send + Sync + 'static,
    ) -> Self {
        self.source.row = Arc::new(move |_state, node, info| row(node, info).boxed());
        self
    }

    /// The view of a node's row, which also reads the app state (e.g. which node is
    /// being renamed).
    pub fn row_with<V: WidgetView<State, ()>>(
        mut self,
        row: impl Fn(&State, &N, NodeInfo) -> V + Send + Sync + 'static,
    ) -> Self {
        self.source.row = Arc::new(move |state, node, info| row(state, node, info).boxed());
        self
    }

    /// The background of the row under the pointer.
    pub fn hover_bg(mut self, color: Color) -> Self {
        self.hover_bg = Some(color);
        self
    }

    /// The label type-to-jump matches (default: [`TreeNode::label`]).
    pub fn label_for(mut self, label: impl Fn(&N) -> String + Send + Sync + 'static) -> Self {
        self.source.label = Some(Arc::new(label));
        self
    }

    /// The height of every row (default 24).
    pub fn row_height(mut self, height: f64) -> Self {
        self.row_height = RowHeight::Fixed(height);
        self
    }

    /// Gives every row the height of its content, for rows that differ.
    pub fn content_sized_rows(mut self) -> Self {
        self.row_height = RowHeight::Content(24.0);
        self
    }

    /// The selection, projected out of the app state; rows get [`RowInfo::selected`].
    pub fn selection<Sel: SelectionState<N::Key> + 'static>(
        mut self,
        selection: impl for<'s> Fn(&'s State) -> &'s Sel + Send + Sync + 'static,
    ) -> Self
    where
        N::Key: Eq + std::hash::Hash,
    {
        self.is_selected = Some(Arc::new(move |state, key| {
            selection(state).is_selected(key)
        }));
        self
    }

    /// Handles selection, activation, toggling and editing keys.
    pub fn on_action(
        mut self,
        handler: impl Fn(&mut State, RowAction<N::Key>) + Send + Sync + 'static,
    ) -> Self {
        self.handler = Some(Arc::new(handler));
        self
    }

    /// The forest view.
    pub fn build(self) -> RowsView<ForestSource<State, N>> {
        let mut view = rows(self.source).row_height(self.row_height);
        if let Some(hover_bg) = self.hover_bg {
            view = view.hover_bg(hover_bg);
        }
        if let Some(is_selected) = self.is_selected {
            view = view.selected(is_selected);
        }
        if let Some(handler) = self.handler {
            view = view.on_action(handler);
        }
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xilem::traits::Keyed;

    #[derive(Clone, Debug)]
    struct Node {
        id: &'static str,
        children: Vec<Node>,
    }

    impl Keyed for Node {
        type Key = &'static str;
        fn key(&self) -> Self::Key {
            self.id
        }
    }

    impl TreeNode for Node {
        fn children(&self) -> &[Self] {
            &self.children
        }
        fn label(&self) -> &str {
            self.id
        }
    }

    struct Model {
        roots: Vec<Node>,
        expansion: ExpansionState<&'static str>,
    }

    fn n(id: &'static str, children: Vec<Node>) -> Node {
        Node { id, children }
    }

    /// `docs` (expanded) with `api` and `guide`, then the leaf `readme`.
    fn model() -> Model {
        Model {
            roots: vec![
                n("docs", vec![n("api", vec![]), n("guide", vec![])]),
                n("readme", vec![]),
            ],
            expansion: ExpansionState::with_expanded(["docs"]),
        }
    }

    fn setup() -> (Model, ForestSource<Model, Node>) {
        let source = forest(|m: &Model| &m.roots, |m| &m.expansion);
        (model(), source.source)
    }

    #[test]
    fn snapshot_lists_the_visible_nodes() {
        let (model, source) = setup();
        let flat = source.snapshot(&model);
        let keys: Vec<_> = (0..source.len(&flat))
            .filter_map(|row| source.key(&model, &flat, row))
            .collect();
        assert_eq!(keys, ["docs", "api", "guide", "readme"]);
    }

    #[test]
    fn left_collapses_an_expanded_node_and_goes_to_the_parent_otherwise() {
        let (model, source) = setup();
        let flat = source.snapshot(&model);
        assert_eq!(
            source.on_key(&model, &flat, 0, RowKey::Left),
            Some(RowCommand::Emit(RowAction::Toggle("docs")))
        );
        assert_eq!(
            source.on_key(&model, &flat, 2, RowKey::Left),
            Some(RowCommand::Focus(0))
        );
        assert_eq!(source.on_key(&model, &flat, 3, RowKey::Left), None);
    }

    #[test]
    fn right_goes_to_the_first_child_of_an_expanded_node() {
        let (model, source) = setup();
        let flat = source.snapshot(&model);
        assert_eq!(
            source.on_key(&model, &flat, 0, RowKey::Right),
            Some(RowCommand::Focus(1))
        );
        assert_eq!(source.on_key(&model, &flat, 1, RowKey::Right), None);
    }

    #[test]
    fn space_toggles_expandable_nodes_and_f2_edits() {
        let (model, source) = setup();
        let flat = source.snapshot(&model);
        assert_eq!(
            source.on_key(&model, &flat, 0, RowKey::Space),
            Some(RowCommand::Emit(RowAction::Toggle("docs")))
        );
        assert_eq!(source.on_key(&model, &flat, 1, RowKey::Space), None);
        assert_eq!(
            source.on_key(&model, &flat, 3, RowKey::Edit),
            Some(RowCommand::Emit(RowAction::Edit("readme")))
        );
    }

    #[test]
    fn labels_feed_type_to_jump() {
        let (model, source) = setup();
        let flat = source.snapshot(&model);
        let found = crate::xilem_masonry::rows::type_select::next_match(
            source.len(&flat),
            Some(1),
            'g',
            |row| source.label(&model, &flat, row),
        );
        assert_eq!(found, Some(2));
    }
}

//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Tree flattening — the single canonical traversal used by the forest.
//!
//! Walks a [`TreeNode`] tree and produces a flat list of [`FlattenedNode`]s
//! containing only the visible (expanded-into) nodes, with parent indices
//! recorded so keyboard Left-arrow navigation can jump to the parent in O(1).
//! Each entry also records its position among its siblings, so [`node_at`] finds the
//! node of a row from the roots in O(depth): the forest builds rows lazily and keeps no
//! references into the model.

use crate::xilem::traits::TreeNode;

use super::ExpansionState;

/// A flattened node in the tree with parent tracking for navigation.
#[derive(Debug, Clone)]
pub struct FlattenedNode<Id> {
    pub id: Id,
    pub depth: usize,
    pub is_expanded: bool,
    pub is_expandable: bool,
    /// Index of the parent in the flattened list (None for roots).
    pub parent_index: Option<usize>,
    /// Position among its siblings (among the roots for a root).
    pub index_in_parent: usize,
}

/// Flatten a tree into a list of visible nodes with parent tracking.
///
/// Recurses into a node's children only when the node is expanded.
pub fn flatten_tree_with_parents<N: TreeNode>(
    node: &N,
    expansion: &ExpansionState<N::Key>,
    depth: usize,
    parent_index: Option<usize>,
    result: &mut Vec<FlattenedNode<N::Key>>,
) where
    N::Key: Clone,
{
    flatten_node(node, 0, expansion, depth, parent_index, result);
}

fn flatten_node<N: TreeNode>(
    node: &N,
    index_in_parent: usize,
    expansion: &ExpansionState<N::Key>,
    depth: usize,
    parent_index: Option<usize>,
    result: &mut Vec<FlattenedNode<N::Key>>,
) where
    N::Key: Clone,
{
    let current_index = result.len();
    let id = node.key();
    let is_expanded = expansion.is_expanded(&id);
    result.push(FlattenedNode {
        id,
        depth,
        is_expanded,
        is_expandable: node.is_expandable(),
        parent_index,
        index_in_parent,
    });

    if is_expanded {
        for (index, child) in node.children().iter().enumerate() {
            flatten_node(
                child,
                index,
                expansion,
                depth + 1,
                Some(current_index),
                result,
            );
        }
    }
}

/// Flatten a forest (multiple roots) into a single list with parent tracking.
pub fn flatten_forest_with_parents<N: TreeNode>(
    roots: &[N],
    expansion: &ExpansionState<N::Key>,
    result: &mut Vec<FlattenedNode<N::Key>>,
) where
    N::Key: Clone,
{
    for (index, root) in roots.iter().enumerate() {
        flatten_node(root, index, expansion, 0, None, result);
    }
}

/// The node of row `row` of `flat`, the flattening of `roots`.
pub fn node_at<'a, N: TreeNode>(
    roots: &'a [N],
    flat: &[FlattenedNode<N::Key>],
    row: usize,
) -> Option<&'a N> {
    // The path from the root to the row, collected bottom-up through the parents.
    let mut path = Vec::with_capacity(flat.get(row)?.depth + 1);
    let mut current = Some(row);
    while let Some(index) = current {
        let entry = flat.get(index)?;
        path.push(entry.index_in_parent);
        current = entry.parent_index;
    }
    let mut siblings = roots;
    let mut node = None;
    for &index in path.iter().rev() {
        let next = siblings.get(index)?;
        siblings = next.children();
        node = Some(next);
    }
    node
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xilem::traits::Keyed;

    #[derive(Clone, Debug)]
    struct Node {
        id: String,
        children: Vec<Node>,
    }

    impl Keyed for Node {
        type Key = String;
        fn key(&self) -> Self::Key {
            self.id.clone()
        }
    }

    impl TreeNode for Node {
        fn children(&self) -> &[Self] {
            &self.children
        }
        fn label(&self) -> &str {
            &self.id
        }
    }

    fn n(id: &str, children: Vec<Node>) -> Node {
        Node {
            id: id.into(),
            children,
        }
    }

    #[test]
    fn flattens_collapsed_root_to_single_entry() {
        let tree = n("root", vec![n("a", vec![]), n("b", vec![])]);
        let expansion = ExpansionState::<String>::new();
        let mut out = Vec::new();
        flatten_tree_with_parents(&tree, &expansion, 0, None, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "root");
        assert_eq!(out[0].parent_index, None);
    }

    #[test]
    fn flattens_expanded_root_with_children() {
        let tree = n("root", vec![n("a", vec![]), n("b", vec![])]);
        let expansion = ExpansionState::with_expanded(["root".into()]);
        let mut out = Vec::new();
        flatten_tree_with_parents(&tree, &expansion, 0, None, &mut out);
        assert_eq!(out.len(), 3);
        assert_eq!(out[1].parent_index, Some(0));
        assert_eq!(out[2].parent_index, Some(0));
    }

    #[test]
    fn parent_index_threads_through_depth() {
        let tree = n("root", vec![n("a", vec![n("a1", vec![])])]);
        let expansion = ExpansionState::with_expanded(["root".into(), "a".into()]);
        let mut out = Vec::new();
        flatten_tree_with_parents(&tree, &expansion, 0, None, &mut out);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].parent_index, None);
        assert_eq!(out[1].parent_index, Some(0));
        assert_eq!(out[2].parent_index, Some(1));
    }

    #[test]
    fn node_at_resolves_rows_through_their_paths() {
        let forest = vec![
            n("r1", vec![n("a", vec![n("a1", vec![])]), n("b", vec![])]),
            n("r2", vec![n("c", vec![])]),
        ];
        let expansion = ExpansionState::with_expanded(["r1".into(), "a".into(), "r2".into()]);
        let mut out = Vec::new();
        flatten_forest_with_parents(&forest, &expansion, &mut out);
        let ids: Vec<_> = (0..out.len())
            .map(|row| node_at(&forest, &out, row).map(|node| node.id.as_str()))
            .collect();
        assert_eq!(
            ids,
            [
                Some("r1"),
                Some("a"),
                Some("a1"),
                Some("b"),
                Some("r2"),
                Some("c")
            ]
        );
        assert!(node_at(&forest, &out, out.len()).is_none());
    }
}

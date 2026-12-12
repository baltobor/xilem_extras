//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Batteries-included tree view with keyboard navigation.
//!
//! A forest (see [`forest`](super::forest())) whose rows are [`DisclosureRow`](super::DisclosureRow)s: chevron, icon,
//! label, selection highlight, context menu and inline renaming. Scrolling, keyboard and
//! type-to-jump come from the rows all list-like views share
//! ([`RowsView`](crate::xilem::list::RowsView)); only rows near the viewport become widgets.
//!
//! ```ignore
//! tree_view(&model.tree, &model.expansion)
//!     .selection(&model.selection)
//!     .icon_for(|node| Some(label(icons::FOLDER).build()))
//!     .on_action(|state, id, action| match action {
//!         TreeAction::Toggle => state.expansion.toggle(id),
//!         TreeAction::Select => state.selection.set(Some(id.clone())),
//!         _ => {}
//!     })
//!     .build()
//! ```
//!
//! The chevron is the only thing that toggles expansion — clicks on the row
//! body are routed to `TreeAction::Select`, double clicks to
//! `TreeAction::DoubleClick`, right clicks to `TreeAction::ContextMenu`.
//!
//! Keyboard navigation, always enabled:
//!  * Up / Down — move selection
//!  * Left — collapse if expanded, else move to parent
//!  * Right — expand if collapsible
//!  * Space — toggle expand/collapse on selected
//!  * Enter — `TreeAction::DoubleClick` on selected
//!  * Home / End — jump to first / last
//!  * PageUp / PageDown — page navigation (the rows in view)
//!  * F2 — `TreeAction::StartEdit` on selected
//!  * a letter — the next row whose [`TreeNode::label`] starts with it; again: the one after

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::Arc;

use masonry::properties::Padding;
use xilem::AnyWidgetView;
use xilem::masonry::peniko::Color;

use crate::masonry::virtual_rows::{ReportedKeys, RowHeight, RowKey};
use crate::xilem::menu_items::BoxedMenuEntry;
use crate::xilem::traits::{SelectionState, TreeNode};
use crate::xilem_masonry::rows::{
    RowAction, RowCommand, RowInfo, RowSource, RowView, RowsView, rows,
};

use super::ExpansionState;
use super::flatten::{FlattenedNode, flatten_forest_with_parents, node_at};
use super::forest::tree_key;
use super::tree_row::{Editing, Row, RowLook};
use super::types::{TreeAction, TreeStyle};

/// Default selection background — a warm dark gray, neutral against the
/// rest of a typical dark UI. Override with
/// [`TreeView::selected_bg`] when you want a brand-coloured highlight.
pub const DEFAULT_SELECTED_BG: Color = Color::from_rgb8(65, 62, 58);
/// Default row text color — light gray, legible against `DEFAULT_SELECTED_BG`.
pub const DEFAULT_TEXT_COLOR: Color = Color::from_rgb8(220, 218, 214);
/// Default chevron color — slightly dimmer than text.
pub const DEFAULT_CHEVRON_COLOR: Color = Color::from_rgb8(180, 178, 172);
/// Height of a row until the first rows are measured.
const ESTIMATED_ROW_HEIGHT: f64 = 24.0;

/// How wide the selection / hover highlight should be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HighlightFill {
    /// (Default.) The highlight covers only the icon + label box. The
    /// chevron column and the empty space to the right of the label stay
    /// in the parent's background color. Reads as a tighter, content-y
    /// kind of selection — often the right call for a sidebar tree where
    /// the panel itself has a meaningful fill.
    #[default]
    Item,
    /// The highlight covers the entire row width — chevron column,
    /// content, and any empty space out to the right edge of the
    /// scrollable area. Matches most
    /// macOS / GNOME file managers. Pick this when the tree is the
    /// dominant surface of its pane.
    Row,
}

#[must_use = "TreeView builders do nothing until you call .build()"]
pub struct TreeView<'a, N, State, Sel = ()>
where
    N: TreeNode + 'a,
{
    /// Roots of the rendered forest; a single-root tree (`tree_view`) is a one-element
    /// slice.
    roots: &'a [N],
    expansion: &'a ExpansionState<N::Key>,
    selection: Option<&'a Sel>,
    /// Everything the rows are built with.
    row: Row<'a, State, N>,
}

/// Start a new single-root tree-view builder.
///
/// Most file-system / outline trees have a single root (a project
/// directory, a document); use this constructor for them. For
/// multi-root structures (a section-marker outline where each section
/// is its own root, a category list with several top-level groups),
/// use [`tree_forest_view`] instead — the rest of the builder API is
/// identical.
pub fn tree_view<'a, N, State>(
    root: &'a N,
    expansion: &'a ExpansionState<N::Key>,
) -> TreeView<'a, N, State>
where
    N: TreeNode + 'a,
    State: 'static,
{
    tree_forest_view(std::slice::from_ref(root), expansion)
}

/// Start a new multi-root tree-view (forest) builder.
///
/// Each element of `roots` becomes a top-level row at depth 0. Aside
/// from accepting a slice instead of a single node, this builder is
/// identical to [`tree_view`] — every opt-in (`selection`, `icon_for`,
/// `context_menu_for`, `editing`, …) works the same way and the
/// keyboard-nav model is the same flat list semantics.
pub fn tree_forest_view<'a, N, State>(
    roots: &'a [N],
    expansion: &'a ExpansionState<N::Key>,
) -> TreeView<'a, N, State>
where
    N: TreeNode + 'a,
    State: 'static,
{
    TreeView {
        roots,
        expansion,
        selection: None,
        row: Row {
            look: RowLook {
                style: TreeStyle::new(),
                selected_bg: DEFAULT_SELECTED_BG,
                text_color: DEFAULT_TEXT_COLOR,
                chevron_color: DEFAULT_CHEVRON_COLOR,
                text_size: 11.0,
                padding: Padding::ZERO,
                highlight_fill: HighlightFill::Item,
            },
            icon_for: None,
            label_for: None,
            handler: None,
            menu_items_for: None,
            editing: None,
        },
    }
}

impl<'a, N, State, Sel> TreeView<'a, N, State, Sel>
where
    N: TreeNode + 'a,
    State: 'static,
{
    pub fn selection<NewSel>(self, selection: &'a NewSel) -> TreeView<'a, N, State, NewSel>
    where
        NewSel: SelectionState<N::Key>,
    {
        TreeView {
            roots: self.roots,
            expansion: self.expansion,
            selection: Some(selection),
            row: self.row,
        }
    }

    pub fn style(mut self, style: TreeStyle) -> Self {
        self.row.look.style = style;
        self
    }

    pub fn selected_bg(mut self, color: Color) -> Self {
        self.row.look.selected_bg = color;
        self
    }

    pub fn text_color(mut self, color: Color) -> Self {
        self.row.look.text_color = color;
        self
    }

    pub fn chevron_color(mut self, color: Color) -> Self {
        self.row.look.chevron_color = color;
        self
    }

    pub fn text_size(mut self, size: f32) -> Self {
        self.row.look.text_size = size;
        self
    }

    pub fn indent(mut self, indent: f64) -> Self {
        self.row.look.style = self.row.look.style.indent(indent);
        self
    }

    pub fn hover_bg(mut self, color: Color) -> Self {
        self.row.look.style = self.row.look.style.hover_bg(color);
        self
    }

    /// Kept for API compatibility — flex-based row sizing is content-based.
    pub fn row_height(self, _height: f64) -> Self {
        self
    }

    /// Extra padding around icon and label (none by default).
    pub fn row_padding(mut self, padding: Padding) -> Self {
        self.row.look.padding = padding;
        self
    }

    pub fn icon_for<F>(mut self, f: F) -> Self
    where
        F: Fn(&N) -> Option<Box<AnyWidgetView<State, ()>>> + Send + Sync + 'static,
    {
        self.row.icon_for = Some(Arc::new(f));
        self
    }

    pub fn label_for<F>(mut self, f: F) -> Self
    where
        F: Fn(&N) -> String + Send + Sync + 'static,
    {
        self.row.label_for = Some(Arc::new(f));
        self
    }

    pub fn on_action<F>(mut self, h: F) -> Self
    where
        F: Fn(&mut State, &N::Key, TreeAction) + Send + Sync + 'static,
    {
        self.row.handler = Some(Arc::new(h));
        self
    }

    /// Per-node context menu items. The closure receives the node and returns
    /// a `Vec<BoxedMenuEntry>`. Right-click on the row body opens the menu.
    ///
    /// Use `(item1, item2, separator(), item3).collect_entries()` to convert
    /// a tuple of menu items into the required `Vec`.
    ///
    /// Without this call, right-clicks still emit `TreeAction::ContextMenu(pos)`
    /// to your `on_action` handler, but no popup is rendered.
    pub fn context_menu_for<F>(mut self, f: F) -> Self
    where
        F: Fn(&N) -> Vec<BoxedMenuEntry<State, ()>> + Send + Sync + 'static,
    {
        self.row.menu_items_for = Some(Arc::new(f));
        self
    }

    /// Enable inline-rename for a single node.
    ///
    /// Arguments:
    /// - `editing`: which node is currently being edited, or `None`. Typically
    ///   `model.editing_id.as_ref()`.
    /// - `editing_text`: the current edit-buffer contents (needed because xilem
    ///   `text_input` is a controlled widget — it gets reset to whatever string
    ///   we hand it on each rebuild).
    /// - `on_text_changed`: keystroke callback. Update your buffer here.
    ///
    /// On Enter the row dispatches `TreeAction::CommitEdit(text)`, on Escape
    /// `TreeAction::CancelEdit`. Your `on_action` handler is responsible for
    /// clearing the editing id and applying / discarding the new text.
    pub fn editing<F>(
        mut self,
        editing: Option<&'a N::Key>,
        editing_text: &'a str,
        on_text_changed: F,
    ) -> Self
    where
        F: Fn(&mut State, String) + Send + Sync + 'static,
    {
        self.row.editing = editing.map(|node| Editing {
            node,
            text: editing_text,
            on_text_changed: Arc::new(on_text_changed),
        });
        self
    }

    /// Choose how wide the selection / hover highlight should be — full
    /// row width ([`HighlightFill::Row`], like macOS Finder) or just the icon + label box
    /// ([`HighlightFill::Item`], the default).
    ///
    /// The hover colour ([`hover_bg`](Self::hover_bg)) covers the same area.
    pub fn highlight_fill(mut self, fill: HighlightFill) -> Self {
        self.row.look.highlight_fill = fill;
        self
    }
}

impl<'a, N, State, Sel> TreeView<'a, N, State, Sel>
where
    N: TreeNode + 'a,
    N::Key: Clone + Send + Sync + 'static,
    State: 'static,
    Sel: SelectionState<N::Key> + 'a,
{
    /// Build the configured tree as a Xilem view with full keyboard navigation.
    pub fn build(self) -> RowsView<TreeRows<State, N::Key>> {
        let mut flat = Vec::new();
        flatten_forest_with_parents(self.roots, self.expansion, &mut flat);

        // The tree only borrows its nodes, so the row views of all visible nodes are made
        // here; just the rows near the viewport become widgets.
        let mut selected = HashSet::new();
        let mut items = Vec::with_capacity(flat.len());
        for (index, entry) in flat.iter().enumerate() {
            let Some(node) = node_at(self.roots, &flat, index) else {
                break;
            };
            let is_selected = self.selection.is_some_and(|sel| sel.is_selected(&entry.id));
            if is_selected {
                selected.insert(entry.id.clone());
            }
            items.push(Item {
                label: node.label().to_string(),
                view: self.row.build(node, entry, is_selected).into(),
            });
        }

        let editing = self
            .row
            .editing
            .as_ref()
            .map(|editing| editing.node.clone());
        let handler = self.row.handler;
        let mut view = rows(TreeRows { flat, items })
            .row_height(RowHeight::Content(ESTIMATED_ROW_HEIGHT))
            .rows_take_clicks()
            .on_action(Arc::new(move |state, action| {
                let Some(handler) = &handler else {
                    return;
                };
                let (id, action) = match action {
                    RowAction::Select(id, _) => (id, TreeAction::Select),
                    RowAction::Activate(id) => (id, TreeAction::DoubleClick),
                    RowAction::Toggle(id) => (id, TreeAction::Toggle),
                    RowAction::Edit(id) => (id, TreeAction::StartEdit),
                    // Escape ends the renaming, whichever row the keyboard is on.
                    RowAction::Cancel(id) => {
                        (editing.clone().unwrap_or(id), TreeAction::CancelEdit)
                    }
                };
                handler(state, &id, action);
            }));
        if self.selection.is_some() {
            view = view.selected(Arc::new(move |_, id| selected.contains(id)));
        }
        let look = &self.row.look;
        if look.highlight_fill == HighlightFill::Row && look.style.hover_bg != Color::TRANSPARENT {
            view = view.hover_bg(look.style.hover_bg);
        }
        view
    }
}

/// A visible node: its view, and the label type-to-jump matches.
struct Item<State: 'static> {
    label: String,
    view: Arc<AnyWidgetView<State, ()>>,
}

/// The rows of a [`TreeView`]: the visible nodes at the time it was built.
pub struct TreeRows<State: 'static, K> {
    flat: Vec<FlattenedNode<K>>,
    items: Vec<Item<State>>,
}

impl<State, K> RowSource for TreeRows<State, K>
where
    State: 'static,
    K: Clone + PartialEq + Send + Sync + 'static,
{
    type State = State;
    type Key = K;
    type Snapshot = ();

    fn snapshot(&self, _state: &State) {}

    fn len(&self, _snapshot: &()) -> usize {
        self.items.len()
    }

    fn key(&self, _state: &State, _snapshot: &(), row: usize) -> Option<K> {
        self.flat.get(row).map(|node| node.id.clone())
    }

    fn label<'s>(
        &'s self,
        _state: &'s State,
        _snapshot: &'s (),
        row: usize,
    ) -> Option<Cow<'s, str>> {
        self.items.get(row).map(|item| item.label.as_str().into())
    }

    fn reported_keys(&self) -> ReportedKeys {
        ReportedKeys {
            typed: true,
            tree: true,
        }
    }

    fn row(&self, _state: &State, _snapshot: &(), info: RowInfo) -> RowView<State> {
        Box::new(Arc::clone(&self.items[info.index].view))
    }

    fn on_key(
        &self,
        _state: &State,
        _snapshot: &(),
        row: usize,
        key: RowKey,
    ) -> Option<RowCommand<K>> {
        tree_key(&self.flat, row, key)
    }
}

// --- MARK: TESTS

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xilem::selection::SingleSelection;
    use crate::xilem::traits::Keyed;

    #[derive(Clone, Debug)]
    struct Node {
        id: String,
        label: String,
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
            &self.label
        }
    }

    struct AppState {
        sel: SingleSelection<String>,
        exp: ExpansionState<String>,
    }

    #[test]
    fn builder_compiles() {
        let app = AppState {
            sel: SingleSelection::new(),
            exp: ExpansionState::new(),
        };
        let root = Node {
            id: "r".into(),
            label: "Root".into(),
            children: vec![],
        };
        let _ = tree_view::<Node, AppState>(&root, &app.exp)
            .selection(&app.sel)
            .selected_bg(Color::from_rgb8(50, 70, 100))
            .text_color(Color::WHITE)
            .text_size(12.0)
            .label_for(|n: &Node| format!("[{}] {}", n.children.len(), n.label))
            .on_action(|_state: &mut AppState, _id: &String, _action| {})
            .build();
    }

    /// Confirms the multi-root constructor type-checks with the same
    /// builder methods as the single-root one.
    #[test]
    fn forest_builder_compiles() {
        let app = AppState {
            sel: SingleSelection::new(),
            exp: ExpansionState::new(),
        };
        let roots = vec![
            Node {
                id: "a".into(),
                label: "A".into(),
                children: vec![],
            },
            Node {
                id: "b".into(),
                label: "B".into(),
                children: vec![],
            },
        ];
        let _ = tree_forest_view::<Node, AppState>(&roots, &app.exp)
            .selection(&app.sel)
            .label_for(|n: &Node| n.label.clone())
            .on_action(|_state: &mut AppState, _id: &String, _action| {})
            .build();
    }
}

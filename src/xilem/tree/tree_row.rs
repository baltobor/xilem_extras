//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! The rows of [`TreeView`](super::TreeView): chevron, icon, label or rename field,
//! selection highlight, clicks and context menu.

use std::sync::Arc;

use masonry::layout::AsUnit;
use masonry::properties::Padding;
use xilem::masonry::core::PointerButton;
use xilem::masonry::peniko::Color;
use xilem::style::Style;
use xilem::views::{flex_row, label, text_input};
use xilem::{AnyWidgetView, WidgetView};

use crate::xilem::components::{RowButtonPress, row_button_with_press};
use crate::xilem::context_menu::context_menu;
use crate::xilem::menu_items::BoxedMenuEntry;
use crate::xilem::traits::{Keyed, TreeNode};

use super::disclosure_row::DisclosureRow;
use super::flatten::FlattenedNode;
use super::tree_view_builder::HighlightFill;
use super::types::{TreeAction, TreeStyle};

// Trait-object aliases used by the builder. Storing user-supplied closures
// as `Arc<dyn Fn>` keeps the public type stable across the chain of opt-in
// methods, so `build()` always sees the same `TreeView<...>` shape.
pub(super) type IconFn<N, State> =
    dyn Fn(&N) -> Option<Box<AnyWidgetView<State, ()>>> + Send + Sync;
pub(super) type LabelFn<N> = dyn Fn(&N) -> String + Send + Sync;
pub(super) type ActionFn<K, State> = dyn Fn(&mut State, &K, TreeAction) + Send + Sync;
pub(super) type MenuFn<N, State> = dyn Fn(&N) -> Vec<BoxedMenuEntry<State, ()>> + Send + Sync;
pub(super) type EditTextSetterFn<State> = dyn Fn(&mut State, String) + Send + Sync;

/// Text of a selected row: slightly brighter on the selection background — keeps
/// readability without needing a separate selected_text_color knob.
const SELECTED_TEXT_COLOR: Color = Color::from_rgb8(245, 244, 242);

/// Inline renaming: which node is edited, its text, and the keystroke callback.
pub(super) struct Editing<'a, State, K> {
    pub(super) node: &'a K,
    pub(super) text: &'a str,
    pub(super) on_text_changed: Arc<EditTextSetterFn<State>>,
}

/// How the rows look.
#[derive(Clone)]
pub(super) struct RowLook {
    pub(super) style: TreeStyle,
    pub(super) selected_bg: Color,
    pub(super) text_color: Color,
    pub(super) chevron_color: Color,
    pub(super) text_size: f32,
    pub(super) padding: Padding,
    pub(super) highlight_fill: HighlightFill,
}

/// Builds the view of a node's row.
pub(super) struct Row<'a, State, N: TreeNode> {
    pub(super) look: RowLook,
    pub(super) icon_for: Option<Arc<IconFn<N, State>>>,
    pub(super) label_for: Option<Arc<LabelFn<N>>>,
    pub(super) handler: Option<Arc<ActionFn<N::Key, State>>>,
    pub(super) menu_items_for: Option<Arc<MenuFn<N, State>>>,
    pub(super) editing: Option<Editing<'a, State, N::Key>>,
}

impl<State, N> Row<'_, State, N>
where
    State: 'static,
    N: TreeNode,
    N::Key: Sync,
{
    /// Indent + chevron (toggle button) + body: the rename field, or icon + label with
    /// clicks and the optional menu.
    pub(super) fn build(
        &self,
        node: &N,
        entry: &FlattenedNode<N::Key>,
        is_selected: bool,
    ) -> Box<AnyWidgetView<State, ()>> {
        let icon = self.icon(node);
        let body = match &self.editing {
            Some(editing) if *editing.node == entry.id => self.editor(editing, icon),
            _ => self.with_menu(node, self.body(node, icon, is_selected)),
        };
        // In `Row` highlight mode the selection background is painted on the entire row
        // (chevron + content + trailing space), in `Item` mode on the body.
        let background = if is_selected && self.look.highlight_fill == HighlightFill::Row {
            self.look.selected_bg
        } else {
            Color::TRANSPARENT
        };
        let toggle = self.dispatcher(entry.id.clone());
        DisclosureRow {
            depth: entry.depth,
            is_expandable: entry.is_expandable,
            is_expanded: entry.is_expanded,
            indent: self.look.style.indent,
            chevron_col_width: self.look.style.chevron_col_width,
            chevron_color: self.look.chevron_color,
            background,
        }
        .build(body, move |state: &mut State| {
            toggle(state, TreeAction::Toggle);
        })
    }

    /// Sends actions of the node `id` to the app's handler.
    fn dispatcher(
        &self,
        id: <N as Keyed>::Key,
    ) -> impl Fn(&mut State, TreeAction) + Send + Sync + 'static + use<State, N> {
        let handler = self.handler.clone();
        move |state, action| {
            if let Some(handler) = &handler {
                handler(state, &id, action);
            }
        }
    }

    /// The icon left of the label (an empty label without one).
    fn icon(&self, node: &N) -> Box<AnyWidgetView<State, ()>> {
        self.icon_for
            .as_ref()
            .and_then(|icon_for| icon_for(node))
            .unwrap_or_else(|| label("").text_size(self.look.text_size).boxed())
    }

    /// Icon + label in a row button. The chevron stays outside, so its clicks only toggle.
    fn body(
        &self,
        node: &N,
        icon: Box<AnyWidgetView<State, ()>>,
        is_selected: bool,
    ) -> Box<AnyWidgetView<State, ()>> {
        let look = &self.look;
        let text = match &self.label_for {
            Some(label_for) => label_for(node),
            None => node.label().to_string(),
        };
        let text_color = if is_selected {
            SELECTED_TEXT_COLOR
        } else {
            look.text_color
        };
        let text = label(text).text_size(look.text_size).color(text_color);
        let dispatch = self.dispatcher(node.key());
        let button = row_button_with_press(
            flex_row((icon, text)).gap(4.px()).padding(look.padding),
            move |state: &mut State, press: &RowButtonPress| match press.button {
                Some(PointerButton::Secondary) => {
                    dispatch(state, TreeAction::ContextMenu(press.position));
                }
                None | Some(PointerButton::Primary) if press.click_count >= 2 => {
                    dispatch(state, TreeAction::DoubleClick);
                }
                None | Some(PointerButton::Primary) => dispatch(state, TreeAction::Select),
                _ => {}
            },
        );
        match look.highlight_fill {
            HighlightFill::Item if is_selected => button.background_color(look.selected_bg).boxed(),
            HighlightFill::Item => button.hover_bg(look.style.hover_bg).boxed(),
            // The rows paint the hover over their whole width.
            HighlightFill::Row => button.boxed(),
        }
    }

    /// Wraps the body in a context_menu when the user provided per-node
    /// items. The chevron is intentionally outside this wrapper so a
    /// right-click on it doesn't open the menu (matches typical tree UX).
    fn with_menu(
        &self,
        node: &N,
        body: Box<AnyWidgetView<State, ()>>,
    ) -> Box<AnyWidgetView<State, ()>> {
        match &self.menu_items_for {
            Some(menu_items_for) => context_menu(body, menu_items_for(node)).boxed(),
            None => body,
        }
    }

    /// Inline-edit mode: a text_input replaces the label. The chevron and icon stay so the
    /// layout doesn't shift. Clicks on the input are handled by the text_input itself.
    fn editor(
        &self,
        editing: &Editing<'_, State, N::Key>,
        icon: Box<AnyWidgetView<State, ()>>,
    ) -> Box<AnyWidgetView<State, ()>> {
        let setter = Arc::clone(&editing.on_text_changed);
        let commit = self.dispatcher(editing.node.clone());
        let cancel = self.dispatcher(editing.node.clone());
        let input = text_input(editing.text.to_string(), move |state: &mut State, text| {
            setter(state, text);
        })
        .text_size(self.look.text_size)
        .on_enter(move |state, text| commit(state, TreeAction::CommitEdit(text)))
        .on_cancel(move |state, _| cancel(state, TreeAction::CancelEdit));
        flex_row((icon, input)).gap(4.px()).boxed()
    }
}

//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! The row views of a virtualized container: built when they scroll into the loaded range,
//! rebuilt with the container, torn down when they leave it.

use std::collections::HashMap;

use xilem::core::{MessageCtx, MessageResult, ViewId, ViewPathTracker};
use xilem::{ViewCtx, WidgetView};

use crate::masonry::virtual_rows::{RowLoader, RowRangeAction};

/// The view id of row `index`.
const fn view_id_for_row(index: usize) -> ViewId {
    ViewId::new(index as u64)
}

/// The row index stored in a view id.
const fn row_index_for_view_id(id: ViewId) -> usize {
    id.routing_id() as usize
}

struct Child<V, S> {
    view: V,
    state: S,
}

/// The loaded row views of a list, forest, tree or table.
pub struct RowChildren<State: 'static, V: WidgetView<State, ()>> {
    pending: Option<RowRangeAction>,
    children: HashMap<usize, Child<V, V::ViewState>>,
}

impl<State: 'static, V: WidgetView<State, ()>> Default for RowChildren<State, V> {
    fn default() -> Self {
        Self {
            pending: None,
            children: HashMap::new(),
        }
    }
}

impl<State: 'static, V: WidgetView<State, ()>> RowChildren<State, V> {
    /// Remembers a range the widget asked for; it is applied on the next rebuild.
    pub fn set_pending(&mut self, action: RowRangeAction) {
        self.pending = Some(action);
    }

    /// Applies a pending range and rebuilds every loaded row; `row` creates the view of one
    /// of the `len` rows from the app state.
    ///
    /// Rows that no longer exist keep their last view until the widget asks for the shorter
    /// range, so `row` is never called with an index past the end.
    pub fn rebuild(
        &mut self,
        ctx: &mut ViewCtx,
        element: &mut impl RowLoader,
        app_state: &mut State,
        len: usize,
        mut row: impl FnMut(&mut State, usize) -> V,
    ) {
        let Some(mut action) = self.pending.take() else {
            let existing = self.children.iter_mut().filter(|(index, _)| **index < len);
            for (&index, child) in existing {
                Self::rebuild_child(child, row(app_state, index), index, ctx, element, app_state);
            }
            return;
        };

        // The rows may have become fewer since the widget asked.
        action.target_range = action.target_range.start.min(len)..action.target_range.end.min(len);
        element.will_handle_action(&action);
        for index in action.old_range.clone() {
            if action.target_range.contains(&index) {
                continue;
            }
            if let Some(mut child) = self.children.remove(&index) {
                ctx.with_id(view_id_for_row(index), |ctx| {
                    if let Some(mut row_mut) = element.row_mut(index) {
                        child
                            .view
                            .teardown(&mut child.state, ctx, row_mut.downcast());
                    }
                });
                element.remove_row(index);
            }
        }
        for index in action.target_range.clone() {
            let view = row(app_state, index);
            if let Some(child) = self.children.get_mut(&index) {
                Self::rebuild_child(child, view, index, ctx, element, app_state);
            } else {
                ctx.with_id(view_id_for_row(index), |ctx| {
                    let (new_element, state) = view.build(ctx, app_state);
                    element.add_row(index, new_element.new_widget.erased());
                    self.children.insert(index, Child { view, state });
                });
            }
        }
        element.did_handle_action();
    }

    fn rebuild_child(
        child: &mut Child<V, V::ViewState>,
        view: V,
        index: usize,
        ctx: &mut ViewCtx,
        element: &mut impl RowLoader,
        app_state: &mut State,
    ) {
        ctx.with_id(view_id_for_row(index), |ctx| {
            if let Some(mut row_mut) = element.row_mut(index) {
                view.rebuild(
                    &child.view,
                    &mut child.state,
                    ctx,
                    row_mut.downcast(),
                    app_state,
                );
            }
        });
        child.view = view;
    }

    /// Tears down every loaded row.
    pub fn teardown(&mut self, ctx: &mut ViewCtx, element: &mut impl RowLoader) {
        for (&index, child) in &mut self.children {
            ctx.with_id(view_id_for_row(index), |ctx| {
                if let Some(mut row_mut) = element.row_mut(index) {
                    child
                        .view
                        .teardown(&mut child.state, ctx, row_mut.downcast());
                }
            });
        }
    }

    /// Routes a message addressed to a row; `None` when it is addressed to the container.
    pub fn message(
        &mut self,
        message: &mut MessageCtx,
        element: &mut impl RowLoader,
        app_state: &mut State,
    ) -> Option<MessageResult<()>> {
        let first = message.take_first()?;
        let index = row_index_for_view_id(first);
        let result = match (self.children.get_mut(&index), element.row_mut(index)) {
            (Some(child), Some(mut row_mut)) => {
                child
                    .view
                    .message(&mut child.state, message, row_mut.downcast(), app_state)
            }
            _ => {
                tracing::error!("Message sent to an unloaded row: {message:?}");
                MessageResult::Stale
            }
        };
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_id_conversion() {
        let idx = 42usize;
        let view_id = view_id_for_row(idx);
        let back = row_index_for_view_id(view_id);
        assert_eq!(idx, back);
    }
}

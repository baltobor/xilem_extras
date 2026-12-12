//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! The loaded row widgets and the range protocol with the view.

use std::collections::HashMap;
use std::ops::Range;

use xilem::masonry::core::{
    LayoutCtx, MutateCtx, NewWidget, RegisterCtx, Widget, WidgetId, WidgetMut, WidgetPod,
};
use xilem::masonry::kurbo::{Point, Size};

use super::state::{RowHeight, RowScrollState};

/// The range of rows the view should load.
#[derive(Debug, Clone, PartialEq)]
pub struct RowRangeAction {
    /// Previous active range.
    pub old_range: Range<usize>,
    /// New target range to load.
    pub target_range: Range<usize>,
}

/// The row widgets the view loaded, by row index.
#[derive(Default)]
pub(super) struct RowSlots {
    rows: HashMap<usize, WidgetPod<dyn Widget>>,
    /// Whether a range action is being handled (no new one is submitted meanwhile).
    action_pending: bool,
}

impl RowSlots {
    /// The range to submit when other rows than the loaded ones are needed.
    pub(super) fn range_action(&mut self, state: &RowScrollState) -> Option<RowRangeAction> {
        if self.action_pending {
            return None;
        }
        let target_range = state.range_to_load()?;
        self.action_pending = true;
        Some(RowRangeAction {
            old_range: state.active_range.clone(),
            target_range,
        })
    }

    // rot:allow(command_query_separation, reason = "named like the same method of masonry's VirtualScroll")
    /// Marks `action` as being handled; must come before [`add`](Self::add) and
    /// [`remove`](Self::remove).
    pub(super) fn will_handle_action(
        &mut self,
        state: &mut RowScrollState,
        action: &RowRangeAction,
    ) {
        if state.active_range != action.old_range {
            tracing::warn!(
                "Handling a RowRangeAction with the wrong range; got {:?}, expected {:?}",
                action.old_range,
                state.active_range,
            );
        }
        self.action_pending = true;
        state.active_range = action.target_range.clone();
    }

    /// Marks the pending action as handled.
    pub(super) fn did_handle_action(&mut self) {
        self.action_pending = false;
    }

    /// Adds the widget of row `index`.
    #[track_caller]
    pub(super) fn add(
        &mut self,
        ctx: &mut MutateCtx<'_>,
        state: &RowScrollState,
        index: usize,
        row: NewWidget<dyn Widget>,
    ) {
        debug_assert!(
            self.action_pending,
            "You must call `will_handle_action` before `add_row`."
        );
        debug_assert!(
            state.active_range.contains(&index),
            "`add_row` should only be called with an index requested by the controller."
        );
        ctx.children_changed();
        if self.rows.insert(index, row.to_pod()).is_some() {
            tracing::warn!("Tried to add row {index} twice");
        }
    }

    /// Removes the widget of row `index`.
    #[track_caller]
    pub(super) fn remove(&mut self, ctx: &mut MutateCtx<'_>, state: &RowScrollState, index: usize) {
        debug_assert!(
            self.action_pending,
            "You must call `will_handle_action` before `remove_row`."
        );
        debug_assert!(
            !state.active_range.contains(&index),
            "`remove_row` should only be called with an index which is not active."
        );
        if let Some(child) = self.rows.remove(&index) {
            ctx.remove_child(child);
        } else {
            tracing::error!(
                "Tried to remove row ({index}) which has already been removed or was never added."
            );
        }
    }

    /// The widget of row `index`.
    pub(super) fn get_mut<'t>(
        &'t mut self,
        ctx: &'t mut MutateCtx<'_>,
        index: usize,
    ) -> Option<WidgetMut<'t, dyn Widget>> {
        self.rows.get_mut(&index).map(|pod| ctx.get_mut(pod))
    }

    /// Measures the loaded rows when their content decides their size. Returns the width of
    /// the widest; 0 for rows of a fixed height, which are as wide as the viewport.
    pub(super) fn measure(
        &mut self,
        state: &mut RowScrollState,
        mut size_of: impl FnMut(&mut WidgetPod<dyn Widget>) -> Size,
    ) -> f64 {
        let RowHeight::Content(_) = state.height() else {
            return 0.0;
        };
        let range = state.active_range.clone();
        let sizes: Vec<Size> = range
            .clone()
            .map_while(|index| self.rows.get_mut(&index).map(&mut size_of))
            .collect();
        let heights: Vec<f64> = sizes.iter().map(|size| size.height).collect();
        state.set_measured(range.start, &heights);
        sizes.iter().map(|size| size.width).fold(0.0, f64::max)
    }

    /// Lays out the active rows, `row_width` wide, from `origin` on; stashes the others.
    pub(super) fn layout(
        &mut self,
        ctx: &mut LayoutCtx<'_>,
        state: &RowScrollState,
        origin: Point,
        row_width: f64,
    ) {
        for (&index, row) in &mut self.rows {
            if !state.active_range.contains(&index) || index >= state.item_count() {
                ctx.set_stashed(row, true);
                continue;
            }
            ctx.set_stashed(row, false);
            ctx.run_layout(row, Size::new(row_width, state.row_height(index)));
            ctx.place_child(row, origin + (0.0, state.row_y(index)));
        }
    }

    /// Registers the loaded rows.
    pub(super) fn register(&mut self, ctx: &mut RegisterCtx<'_>) {
        for row in self.rows.values_mut() {
            ctx.register_child(row);
        }
    }

    /// The ids of the loaded rows.
    pub(super) fn ids(&self) -> impl Iterator<Item = WidgetId> + '_ {
        self.rows.values().map(WidgetPod::id)
    }
}

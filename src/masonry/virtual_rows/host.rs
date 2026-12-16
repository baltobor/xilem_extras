//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Widgets built on [`VirtualRows`], seen from the view through their `WidgetMut`.
//!
//! Two small interfaces instead of one: views that load and unload rows use
//! [`RowLoader`]; views that steer the container (count, height, hover, focus) use
//! [`RowControl`].

use xilem::masonry::core::{NewWidget, Widget, WidgetMut};
use xilem::masonry::peniko::Color;

use super::{ReportedKeys, RowHeight, RowRangeAction, VirtualRows};

/// A widget built on [`VirtualRows`].
pub trait RowHost: Widget {
    /// The rows of the widget.
    fn rows(&mut self) -> &mut VirtualRows;
}

/// Loading and unloading rows, for the range protocol.
pub trait RowLoader {
    /// Marks `action` as being handled; must come before [`add_row`](Self::add_row) and
    /// [`remove_row`](Self::remove_row).
    fn will_handle_action(&mut self, action: &RowRangeAction);
    /// Marks the pending action as handled.
    fn did_handle_action(&mut self);
    /// Adds the widget of row `index` (only in the handling of a [`RowRangeAction`]).
    fn add_row(&mut self, index: usize, row: NewWidget<dyn Widget>);
    /// Removes the widget of row `index` (only in the handling of a [`RowRangeAction`]).
    fn remove_row(&mut self, index: usize);
    /// The widget of row `index`.
    fn row_mut(&mut self, index: usize) -> Option<WidgetMut<'_, dyn Widget>>;
}

/// Steering the container.
pub trait RowControl {
    /// Sets the number of rows.
    fn set_item_count(&mut self, count: usize);
    /// Switches between rows of one fixed height and rows as high as their content.
    fn set_row_height(&mut self, height: RowHeight);
    /// See [`RowOptions::hover_color`](super::RowOptions::hover_color).
    fn set_hover_color(&mut self, color: Option<Color>);
    /// See [`RowOptions::reported_keys`](super::RowOptions::reported_keys).
    fn set_reported_keys(&mut self, keys: ReportedKeys);
    /// The row the keyboard continues from; `None` until a row was clicked or reached.
    fn focused_row(&mut self) -> Option<usize>;
    /// Focuses `row` and scrolls it into view (see [`VirtualRows::focus_row`]).
    fn focus_row(&mut self, row: usize);
    /// Focuses `row` where it is (see [`VirtualRows::set_focused_row`]).
    fn set_focused_row(&mut self, row: usize);

    // Scroll anchoring. The defaults turn it off, so implementations written before it
    // existed keep compiling and behave as they did; the implementation for every
    // [`RowHost`] overrides all four.

    /// The first visible row and its top from the top of the viewport; `None` at the very
    /// top (see [`RowScrollState::anchor_row`](super::RowScrollState::anchor_row)).
    ///
    /// Defaults to `None`: no anchor, so the view never moves to keep one in place.
    fn scroll_anchor(&mut self) -> Option<(usize, f64)> {
        None
    }

    /// The top of `row` from the top of the viewport.
    ///
    /// Only asked for while [`scroll_anchor`](Self::scroll_anchor) returns an anchor;
    /// defaults to `0.0`.
    fn row_y(&mut self, _row: usize) -> f64 {
        0.0
    }

    /// Scrolls so that `row` is at `y` from the top of the viewport.
    ///
    /// Defaults to doing nothing.
    fn place_row(&mut self, _row: usize, _y: f64) {}

    /// The rows that are loaded, or the visible ones before the first load: the rows
    /// whose keys are kept to find the anchor again.
    ///
    /// Defaults to none.
    fn loaded_rows(&mut self) -> std::ops::Range<usize> {
        0..0
    }
}

impl<W: RowHost> RowLoader for WidgetMut<'_, W> {
    fn will_handle_action(&mut self, action: &RowRangeAction) {
        let rows = self.widget.rows();
        rows.slots
            .will_handle_action(&mut rows.viewport.state, action);
        self.ctx.request_layout();
    }

    fn did_handle_action(&mut self) {
        self.widget.rows().slots.did_handle_action();
    }

    #[track_caller]
    fn add_row(&mut self, index: usize, row: NewWidget<dyn Widget>) {
        let rows = self.widget.rows();
        rows.slots
            .add(&mut self.ctx, &rows.viewport.state, index, row);
    }

    #[track_caller]
    fn remove_row(&mut self, index: usize) {
        let rows = self.widget.rows();
        rows.slots
            .remove(&mut self.ctx, &rows.viewport.state, index);
    }

    fn row_mut(&mut self, index: usize) -> Option<WidgetMut<'_, dyn Widget>> {
        self.widget.rows().slots.get_mut(&mut self.ctx, index)
    }
}

impl<W: RowHost> RowControl for WidgetMut<'_, W> {
    fn set_item_count(&mut self, count: usize) {
        self.widget.rows().state_mut().set_item_count(count);
        self.ctx.request_layout();
    }

    fn set_row_height(&mut self, height: RowHeight) {
        self.widget.rows().state_mut().set_height(height);
        self.ctx.request_layout();
    }

    fn set_hover_color(&mut self, color: Option<Color>) {
        self.widget.rows().options.hover_color = color;
        self.ctx.request_render();
    }

    fn set_reported_keys(&mut self, keys: ReportedKeys) {
        self.widget.rows().options.reported_keys = keys;
    }

    fn focused_row(&mut self) -> Option<usize> {
        self.widget.rows().focused_row()
    }

    fn set_focused_row(&mut self, row: usize) {
        self.widget.rows().set_focused_row(row);
    }

    fn focus_row(&mut self, row: usize) {
        self.widget.rows().focus_row(row);
        self.ctx.request_layout();
    }

    fn scroll_anchor(&mut self) -> Option<(usize, f64)> {
        let state = self.widget.rows().state();
        state.anchor_row().map(|row| (row, state.row_y(row)))
    }

    fn row_y(&mut self, row: usize) -> f64 {
        self.widget.rows().state().row_y(row)
    }

    fn place_row(&mut self, row: usize, y: f64) {
        self.widget.rows().state_mut().place_row(row, y);
        self.ctx.request_layout();
    }

    fn loaded_rows(&mut self) -> std::ops::Range<usize> {
        let state = self.widget.rows().state();
        let count = state.item_count();
        let loaded = state.active_range.start.min(count)..state.active_range.end.min(count);
        if loaded.is_empty() {
            state.visible_range()
        } else {
            loaded
        }
    }
}

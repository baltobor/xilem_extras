//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! [`VirtualRows`]: what a widget embeds to show rows.

use xilem::masonry::core::{LayoutCtx, MeasureCtx, RegisterCtx, Widget, WidgetId, WidgetPod};
use xilem::masonry::imaging::Painter;
use xilem::masonry::kurbo::{Axis, Point, Size};
use xilem::masonry::layout::{LayoutSize, LenDef, SizeDef};

use super::hover::RowHover;
use super::options::RowOptions;
use super::scrollbar::Scrollbar;
use super::slots::{RowRangeAction, RowSlots};
use super::state::{RowHeight, RowScrollState};
use super::viewport::RowViewport;

/// The rows of a virtualized container and everything needed to scroll them.
///
/// It only connects the parts: the loaded widgets, the [`RowViewport`], the scrollbar, the
/// hover and the focus. Pointer and keyboard are in `input.rs`.
pub struct VirtualRows {
    /// How the rows look and react.
    pub options: RowOptions,
    pub(super) slots: RowSlots,
    pub(super) viewport: RowViewport,
    pub(super) scrollbar: Scrollbar,
    pub(super) hover: RowHover,
    pub(super) focused_row: Option<usize>,
}

impl VirtualRows {
    /// Rows of the given height, starting at `top`.
    pub fn new(row_height: RowHeight, top: f64) -> Self {
        Self {
            options: RowOptions::default(),
            slots: RowSlots::default(),
            viewport: RowViewport::new(row_height, top),
            scrollbar: Scrollbar::default(),
            hover: RowHover::default(),
            focused_row: None,
        }
    }

    /// Row heights, the scroll position and the loaded range.
    pub fn state(&self) -> &RowScrollState {
        &self.viewport.state
    }

    /// Like [`state`](Self::state), to change the number of rows, their height or the position.
    pub fn state_mut(&mut self) -> &mut RowScrollState {
        &mut self.viewport.state
    }

    /// Where the rows are in the widget.
    pub fn viewport(&self) -> &RowViewport {
        &self.viewport
    }

    /// Moves the start of the rows (a table's header height).
    pub fn set_top(&mut self, top: f64) {
        self.viewport.set_top(top);
    }

    // --- MARK: Focus

    /// The row the keyboard continues from; `None` until a row was clicked or reached.
    pub fn focused_row(&self) -> Option<usize> {
        self.focused_row
    }

    /// Focuses `row` and scrolls it into view, as the keyboard does; for a jump decided by
    /// the view (type-to-jump).
    pub fn focus_row(&mut self, row: usize) {
        if row < self.state().item_count() {
            self.focused_row = Some(row);
            self.viewport.reveal(row);
        }
    }

    /// Focuses `row` without scrolling: the rows moved, but the user did not.
    pub fn set_focused_row(&mut self, row: usize) {
        self.focused_row = Some(row);
    }

    // --- MARK: Layout

    /// The height of all rows, for containers that take as much room as they get.
    pub fn measure_height(&mut self, ctx: &mut MeasureCtx<'_>) -> f64 {
        self.measure(|row| natural_size(ctx, row));
        self.viewport.top() + self.state().content_height()
    }

    /// The width of the widest loaded row.
    pub fn measure_width(&mut self, ctx: &mut MeasureCtx<'_>) -> f64 {
        self.measure(|row| natural_size(ctx, row));
        self.viewport.widest
    }

    fn measure(&mut self, size_of: impl FnMut(&mut WidgetPod<dyn Widget>) -> Size) {
        self.viewport.widest = self.slots.measure(&mut self.viewport.state, size_of);
    }

    /// Lays out the loaded rows below `top`. Returns the range
    /// action to submit when the view has to load other rows.
    pub fn layout(&mut self, ctx: &mut LayoutCtx<'_>, size: Size) -> Option<RowRangeAction> {
        self.viewport.resize(size);
        self.scrollbar.set_track(size, self.viewport.top());
        self.measure(|row| {
            let natural = SizeDef::new(LenDef::MaxContent, LenDef::MaxContent);
            ctx.compute_size(row, natural, size.into())
        });
        self.viewport.settle();

        let viewport = &self.viewport;
        let action = self.slots.range_action(&viewport.state);
        // Rows neither cover the scrollbar nor take its clicks.
        ctx.set_clip_path(viewport.row_area());
        self.slots.layout(
            ctx,
            &viewport.state,
            viewport.origin(),
            viewport.row_width(),
        );
        action
    }

    // --- MARK: Paint

    /// Whether `pos` is on the scrollbar.
    pub fn scrollbar_hit_test(&self, pos: Point) -> bool {
        self.scrollbar.hit_test(self.state(), pos)
    }

    /// Paints the hover background of the row under the pointer; widgets call this before
    /// their rows paint, so the rows draw on top of it.
    pub fn paint_hover(&self, painter: &mut Painter<'_>) {
        if let Some(color) = self.options.hover_color {
            let area = self.viewport.row_area();
            self.hover.paint(painter, self.state(), area, color);
        }
    }

    /// Paints the scrollbar when the rows do not fit.
    pub fn paint_scrollbar(&self, painter: &mut Painter<'_>) {
        let colors = &self.options.scrollbar_colors;
        self.scrollbar.paint(painter, self.state(), colors);
    }

    // --- MARK: Children

    /// Registers the loaded rows.
    pub fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        self.slots.register(ctx);
    }

    /// The ids of the loaded rows.
    pub fn children_ids(&self) -> impl Iterator<Item = WidgetId> + '_ {
        self.slots.ids()
    }
}

/// The size a row takes by itself, in the measure pass.
fn natural_size(ctx: &mut MeasureCtx<'_>, row: &mut WidgetPod<dyn Widget>) -> Size {
    let mut length = |axis, cross| {
        let context = LayoutSize::maybe(Axis::cross(axis), cross);
        ctx.compute_length(row, LenDef::MaxContent, context, axis, cross)
    };
    let width = length(Axis::Horizontal, None);
    let height = length(Axis::Vertical, Some(width));
    Size::new(width.get(), height.get())
}

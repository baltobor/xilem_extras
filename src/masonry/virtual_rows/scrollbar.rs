//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! The scrollbar of virtualized rows: its track along the row area, the thumb, dragging,
//! clicks on the track, hover and painting.

use xilem::masonry::core::EventCtx;
use xilem::masonry::imaging::Painter;
use xilem::masonry::kurbo::{Point, Rect, RoundedRect, Size};
use xilem::masonry::peniko::Color;

use super::state::RowScrollState;

/// Width of the built-in scrollbar.
pub const SCROLLBAR_WIDTH: f64 = 8.0;
const SCROLLBAR_MIN_THUMB: f64 = 20.0;
const SCROLLBAR_CORNER_RADIUS: f64 = 4.0;

/// Scrollbar colours.
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarColors {
    /// Behind the thumb, over the full height.
    pub track: Color,
    /// The part that is dragged.
    pub thumb: Color,
    /// Thumb while hovered or dragged.
    pub thumb_hover: Color,
}

impl Default for ScrollbarColors {
    fn default() -> Self {
        Self {
            track: Color::from_rgba8(60, 58, 55, 100),
            thumb: Color::from_rgba8(90, 87, 82, 180),
            thumb_hover: Color::from_rgba8(110, 107, 102, 200),
        }
    }
}

/// The scrollbar's state; its track is set by every layout.
#[derive(Debug, Default)]
pub(super) struct Scrollbar {
    track: Rect,
    hovered: bool,
    dragging: bool,
    drag_start_y: f64,
    drag_start_position: f64,
}

impl Scrollbar {
    /// Places the track at the right edge of the row area, below `top`.
    pub(super) fn set_track(&mut self, size: Size, top: f64) {
        self.track = Rect::new(size.width - SCROLLBAR_WIDTH, top, size.width, size.height);
    }

    /// Whether `pos` is on the track of rows that have any.
    pub(super) fn hit_test(&self, state: &RowScrollState, pos: Point) -> bool {
        state.item_count() > 0 && self.track.contains(pos)
    }

    /// Starts dragging the thumb, or jumps to a click on the track.
    pub(super) fn press(&mut self, ctx: &mut EventCtx<'_>, state: &mut RowScrollState, pos: Point) {
        if self.thumb(state).contains(pos) {
            ctx.capture_pointer();
            self.dragging = true;
            self.drag_start_y = pos.y;
            self.drag_start_position = state.scroll_position();
        } else {
            let click_ratio = (pos.y - self.track.y0) / self.track.height();
            state.scroll_to(click_ratio * state.max_scroll_offset());
            ctx.request_layout();
        }
        ctx.set_handled();
    }

    /// Follows the pointer while dragging; `false` when not dragging.
    pub(super) fn drag(
        &mut self,
        ctx: &mut EventCtx<'_>,
        state: &mut RowScrollState,
        pos: Point,
    ) -> bool {
        if !self.dragging {
            return false;
        }
        let available_track = self.track.height() - self.thumb(state).height();
        let delta_scroll = if available_track > 0.0 {
            (pos.y - self.drag_start_y) / available_track * state.max_scroll_offset()
        } else {
            0.0
        };
        state.scroll_to(self.drag_start_position + delta_scroll);
        ctx.request_layout();
        ctx.set_handled();
        true
    }

    /// Ends a drag; whether one ended.
    pub(super) fn release(&mut self) -> bool {
        std::mem::replace(&mut self.dragging, false)
    }

    /// Sets whether the pointer is over the track; whether that changed.
    pub(super) fn set_hovered(&mut self, hovered: bool) -> bool {
        std::mem::replace(&mut self.hovered, hovered) != hovered
    }

    /// Paints track and thumb when the rows do not fit.
    pub(super) fn paint(
        &self,
        painter: &mut Painter<'_>,
        state: &RowScrollState,
        colors: &ScrollbarColors,
    ) {
        if state.content_height() <= state.viewport_height() {
            return;
        }
        let track = RoundedRect::from_rect(self.track, SCROLLBAR_CORNER_RADIUS);
        painter.fill(track, colors.track).draw();
        let thumb = RoundedRect::from_rect(self.thumb(state), SCROLLBAR_CORNER_RADIUS);
        let thumb_color = if self.dragging || self.hovered {
            colors.thumb_hover
        } else {
            colors.thumb
        };
        painter.fill(thumb, thumb_color).draw();
    }

    fn thumb(&self, state: &RowScrollState) -> Rect {
        let track = self.track;
        let thumb_size = (state.scrollbar_thumb_size() * track.height())
            .max(SCROLLBAR_MIN_THUMB)
            .min(track.height());
        let thumb_top = track.y0 + state.scrollbar_thumb_position() * (track.height() - thumb_size);
        Rect::new(track.x0, thumb_top, track.x1, thumb_top + thumb_size)
    }
}

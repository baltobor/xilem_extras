//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! The part of the rows that is on screen: the area they are laid out in, and how the wheel
//! and the keyboard move them through it.
//!
//! [`RowScrollState`] knows the heights and the vertical position; this adds everything
//! that depends on the widget: its size, the header above, the scrollbar beside, and the
//! horizontal position.

use xilem::masonry::core::ScrollDelta;
use xilem::masonry::kurbo::{Point, Rect, Size, Vec2};

use super::scrollbar::SCROLLBAR_WIDTH;
use super::state::{RowHeight, RowScrollState};

const LINE_HEIGHT_PX: f64 = 28.0;
const PAGE_HEIGHT_PX: f64 = 400.0;
/// A wheel notch on content-sized rows, the same as in masonry's portal.
const PORTAL_LINE_HEIGHT_PX: f64 = 120.0;

/// The visible part of the rows.
#[derive(Debug)]
pub struct RowViewport {
    pub(super) state: RowScrollState,
    size: Size,
    /// Where the rows start: below the header of a table, 0 for a list.
    top: f64,
    /// How far rows wider than the viewport are scrolled to the left.
    scroll_x: f64,
    /// The width of the widest loaded row; 0 for rows of a fixed height.
    pub(super) widest: f64,
    /// The row to scroll to as soon as it is laid out.
    reveal: Option<usize>,
}

impl RowViewport {
    pub(super) fn new(row_height: RowHeight, top: f64) -> Self {
        Self {
            state: RowScrollState::new(row_height),
            size: Size::ZERO,
            top,
            scroll_x: 0.0,
            widest: 0.0,
            reveal: None,
        }
    }

    /// The size the widget had in the last layout, header and scrollbar included.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Where the rows start, below the top of the widget.
    pub fn top(&self) -> f64 {
        self.top
    }

    pub(super) fn set_top(&mut self, top: f64) {
        self.top = top;
    }

    /// Whether the rows have the height of their content.
    pub fn is_content_sized(&self) -> bool {
        matches!(self.state.height(), RowHeight::Content(_))
    }

    // --- MARK: Geometry

    /// The area rows are laid out in: below `top`, left of the scrollbar.
    pub(super) fn row_area(&self) -> Rect {
        Rect::new(
            0.0,
            self.top,
            self.size.width - self.scrollbar_space(),
            self.size.height,
        )
    }

    /// The width kept free for the scrollbar. Content-sized rows only give it up when they do
    /// not fit; fixed rows always do, as a table's header is laid out for it.
    fn scrollbar_space(&self) -> f64 {
        if self.is_content_sized() && self.state.max_scroll_offset() <= 0.0 {
            0.0
        } else {
            SCROLLBAR_WIDTH
        }
    }

    /// The row at a position in the row area (not on the scrollbar).
    pub(super) fn row_at(&self, pos: Point) -> Option<usize> {
        if !self.row_area().contains(pos) {
            return None;
        }
        self.state.row_at_y(pos.y - self.top)
    }

    /// The top left corner of the first visible pixel row, moved by the horizontal scrolling.
    pub(super) fn origin(&self) -> Point {
        Point::new(-self.scroll_x, self.top)
    }

    /// The width rows are laid out with: all as wide as the widest, and at least the area.
    pub(super) fn row_width(&self) -> f64 {
        self.row_area().width().max(self.widest)
    }

    // --- MARK: Scrolling

    /// Scrolls `row` into view with the next layout that knows its height.
    pub(super) fn reveal(&mut self, row: usize) {
        self.reveal = Some(row);
    }

    /// The user scrolls: a row that was about to be revealed no longer matters.
    pub(super) fn cancel_reveal(&mut self) {
        self.reveal = None;
    }

    /// Scrolls with the wheel or the trackpad. Returns whether the rows used the movement;
    /// what they did not use belongs to a scrollable ancestor. Rows of a fixed height keep
    /// all vertical scrolling to themselves.
    pub(super) fn scroll(&mut self, delta: &ScrollDelta, scale_factor: f64) -> bool {
        // Negated to match the OS scroll direction.
        let delta = -self.scroll_distance(delta, scale_factor);
        let before = (self.scroll_x, self.state.scroll_position());
        self.scroll_x = (self.scroll_x + delta.x).clamp(0.0, self.max_scroll_x());
        self.state.scroll_by(delta.y);
        let moved = before != (self.scroll_x, self.state.scroll_position());
        let used = moved || (!self.is_content_sized() && delta.y != 0.0);
        if used {
            self.cancel_reveal();
        }
        used
    }

    /// The distance of a wheel or trackpad movement. Content-sized rows take it in logical
    /// pixels, as masonry's portal does; fixed rows in physical ones, which makes long lists
    /// and tables scroll faster on dense displays.
    fn scroll_distance(&self, delta: &ScrollDelta, scale_factor: f64) -> Vec2 {
        let (line, page, scale) = if self.is_content_sized() {
            (
                PORTAL_LINE_HEIGHT_PX,
                self.state.viewport_height(),
                scale_factor,
            )
        } else {
            (LINE_HEIGHT_PX, PAGE_HEIGHT_PX, 1.0)
        };
        match delta {
            ScrollDelta::PixelDelta(pos) => Vec2::new(pos.x, pos.y) / scale,
            ScrollDelta::LineDelta(x, y) => Vec2::new(f64::from(*x), f64::from(*y)) * line,
            ScrollDelta::PageDelta(x, y) => Vec2::new(f64::from(*x), f64::from(*y)) * page,
        }
    }

    /// How far the rows can be scrolled to the left.
    fn max_scroll_x(&self) -> f64 {
        (self.widest - self.row_area().width()).max(0.0)
    }

    // --- MARK: Layout

    /// Takes the size of the widget, before the rows are measured.
    pub(super) fn resize(&mut self, size: Size) {
        self.size = size;
        self.state
            .set_viewport_height((size.height - self.top).max(0.0));
    }

    /// Brings the position in line with the measured rows, and reveals a row if asked to.
    pub(super) fn settle(&mut self) {
        self.scroll_x = self.scroll_x.min(self.max_scroll_x());
        let Some(row) = self.reveal else {
            return;
        };
        if self.state.viewport_height() <= 0.0 {
            return;
        }
        self.state.scroll_to_row(row);
        // With an estimated height the row may still move; try again once it is measured.
        if self.state.is_measured(row) {
            self.reveal = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewport(row_height: RowHeight, rows: usize) -> RowViewport {
        let mut viewport = RowViewport::new(row_height, 20.0);
        viewport.state.set_item_count(rows);
        viewport.resize(Size::new(100.0, 120.0));
        viewport
    }

    #[test]
    fn rows_are_below_the_header_and_beside_the_scrollbar() {
        let viewport = viewport(RowHeight::Fixed(10.0), 50);
        assert_eq!(viewport.row_at(Point::new(5.0, 19.0)), None);
        assert_eq!(viewport.row_at(Point::new(5.0, 31.0)), Some(1));
        assert_eq!(viewport.row_at(Point::new(95.0, 31.0)), None);
    }

    #[test]
    fn content_sized_rows_that_fit_need_no_scrollbar() {
        let viewport = viewport(RowHeight::Content(10.0), 5);
        assert_eq!(viewport.row_area().width(), 100.0);
    }

    #[test]
    fn unused_scrolling_is_passed_on_by_content_sized_rows_only() {
        let up = ScrollDelta::LineDelta(0.0, 1.0);
        assert!(!viewport(RowHeight::Content(10.0), 50).scroll(&up, 1.0));
        assert!(viewport(RowHeight::Fixed(10.0), 50).scroll(&up, 1.0));
    }

    #[test]
    fn scrolling_by_hand_cancels_a_reveal() {
        let mut viewport = viewport(RowHeight::Fixed(10.0), 50);
        viewport.reveal(40);
        viewport.scroll(&ScrollDelta::LineDelta(0.0, -1.0), 1.0);
        viewport.settle();
        assert_eq!(viewport.state.scroll_position(), LINE_HEIGHT_PX);
    }
}

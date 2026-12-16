//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Where virtualized rows are: their heights, the scroll position and the range of rows
//! that has to be loaded.
//!
//! Rows have a fixed height (lists, tables) or the height of their content (trees). The
//! height of content-sized rows is only known while they are loaded; all others count with
//! an estimate, the mean of the rows measured first. When measuring changes the heights
//! above the viewport, the position moves along, so the rows on screen stay where they are.
//!
//! # Buffer zones
//!
//! Rows are loaded 1.5 viewports above and 2.5 below the visible ones, and reloaded only
//! when less than half a viewport of them is left. The slack saves reloads while scrolling,
//! and keeps a range from flipping back and forth when measured heights differ from the
//! estimate.

use std::ops::Range;

const BUFFER_ABOVE: f64 = 1.5;
const BUFFER_BELOW: f64 = 2.5;
const MIN_BUFFER: f64 = 0.5;

/// How high rows are: all the same, or measured one by one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RowHeight {
    /// Every row has this height.
    Fixed(f64),
    /// Every row has the height of its content; the value is the estimate until rows are
    /// measured.
    Content(f64),
}

impl RowHeight {
    fn value(self) -> f64 {
        match self {
            Self::Fixed(height) | Self::Content(height) => height.max(1.0),
        }
    }
}

/// Scroll state of virtualized rows.
#[derive(Debug, Clone)]
pub struct RowScrollState {
    height: RowHeight,
    /// Height of the rows that are not measured.
    default_height: f64,
    /// Whether `default_height` comes from measured rows.
    estimated: bool,
    /// The first measured row, and the summed heights before each measured row and after
    /// the last one.
    measured_from: usize,
    measured_sums: Vec<f64>,
    item_count: usize,
    viewport_height: f64,
    position: f64,
    /// Currently loaded row range.
    pub active_range: Range<usize>,
}

impl RowScrollState {
    /// Creates the state of no rows, at the top.
    pub fn new(height: RowHeight) -> Self {
        Self {
            height,
            default_height: height.value(),
            estimated: false,
            measured_from: 0,
            measured_sums: Vec::new(),
            item_count: 0,
            viewport_height: 0.0,
            position: 0.0,
            active_range: 0..0,
        }
    }

    /// The configured height of the rows.
    pub fn height(&self) -> RowHeight {
        self.height
    }

    /// Changes the height of the rows; the first visible row stays in place.
    pub fn set_height(&mut self, height: RowHeight) {
        if self.height == height {
            return;
        }
        self.keeping_position(|state| {
            state.height = height;
            state.default_height = height.value();
            state.estimated = false;
            state.measured_sums.clear();
        });
    }

    /// The number of rows.
    pub fn item_count(&self) -> usize {
        self.item_count
    }

    /// Sets the number of rows; the position stays within them.
    pub fn set_item_count(&mut self, count: usize) {
        self.item_count = count;
        let measured = count.saturating_sub(self.measured_from);
        if measured < self.measured_count() {
            self.measured_sums.truncate(measured + 1);
        }
        self.clamp();
    }

    /// The visible height without a table header, in logical pixels.
    pub fn viewport_height(&self) -> f64 {
        self.viewport_height
    }

    /// Takes the visible height without a table header; the scroll position stays valid.
    pub fn set_viewport_height(&mut self, height: f64) {
        self.viewport_height = height;
        self.clamp();
    }

    /// Takes the measured heights of the rows from `first` on, replacing earlier ones.
    pub fn set_measured(&mut self, first: usize, heights: &[f64]) {
        if heights.is_empty() || matches!(self.height, RowHeight::Fixed(_)) {
            return;
        }
        self.keeping_position(|state| {
            let mut sum = 0.0;
            state.measured_from = first;
            state.measured_sums.clear();
            state.measured_sums.push(sum);
            for height in heights {
                sum += height;
                state.measured_sums.push(sum);
            }
            if !state.estimated {
                state.default_height = (sum / heights.len() as f64).max(1.0);
                state.estimated = true;
            }
        });
    }

    /// Whether the height of `row` is known rather than estimated.
    pub fn is_measured(&self, row: usize) -> bool {
        matches!(self.height, RowHeight::Fixed(_)) || self.measured_range().contains(&row)
    }

    /// Runs `change`, which changes heights, and keeps the first visible row where it is.
    fn keeping_position(&mut self, change: impl FnOnce(&mut Self)) {
        let anchor = self.row_at(self.position);
        let offset = self.position - self.top_of(anchor);
        change(self);
        self.position = self.top_of(anchor) + offset;
        self.clamp();
    }

    fn clamp(&mut self) {
        self.position = self.position.clamp(0.0, self.max_scroll_offset());
    }

    fn measured_count(&self) -> usize {
        self.measured_sums.len().saturating_sub(1)
    }

    fn measured_range(&self) -> Range<usize> {
        self.measured_from..self.measured_from + self.measured_count()
    }

    /// The top of `row` in the content.
    fn top_of(&self, row: usize) -> f64 {
        let measured = self.measured_range();
        if row <= measured.start || measured.is_empty() {
            return row as f64 * self.default_height;
        }
        let inside = row.min(measured.end) - measured.start;
        let estimated = measured.start + row.saturating_sub(measured.end);
        estimated as f64 * self.default_height + self.measured_sums[inside]
    }

    /// The row at `offset` in the content, limited to the existing rows.
    fn row_at(&self, offset: f64) -> usize {
        let measured = self.measured_range();
        let row = if measured.is_empty() || offset < self.top_of(measured.start) {
            (offset.max(0.0) / self.default_height) as usize
        } else if offset < self.top_of(measured.end) {
            let inside = offset - self.top_of(measured.start);
            measured.start + self.measured_sums.partition_point(|&sum| sum <= inside) - 1
        } else {
            measured.end + ((offset - self.top_of(measured.end)) / self.default_height) as usize
        };
        row.min(self.item_count.saturating_sub(1))
    }

    /// The rows touching the content between two offsets.
    fn rows_between(&self, from: f64, to: f64) -> Range<usize> {
        if self.item_count == 0 {
            return 0..0;
        }
        self.row_at(from)..self.row_at(to) + 1
    }

    /// In logical pixels; an estimate for content-sized rows that were not laid out yet.
    pub fn row_height(&self, row: usize) -> f64 {
        self.top_of(row + 1) - self.top_of(row)
    }

    /// Total content height.
    pub fn content_height(&self) -> f64 {
        self.top_of(self.item_count)
    }

    /// Maximum scroll offset (bottom of content visible).
    pub fn max_scroll_offset(&self) -> f64 {
        (self.content_height() - self.viewport_height).max(0.0)
    }

    /// Current scroll position, from the top of the content.
    pub fn scroll_position(&self) -> f64 {
        self.position
    }

    /// The visible rows, without buffer.
    pub fn visible_range(&self) -> Range<usize> {
        self.rows_between(self.position, self.position + self.viewport_height)
    }

    /// The visible rows with `above` and `below` viewports around them.
    fn buffered_range(&self, above: f64, below: f64) -> Range<usize> {
        self.rows_between(
            self.position - self.viewport_height * above,
            self.position + self.viewport_height * (1.0 + below),
        )
    }

    /// The range to load, if the loaded one does not do any more.
    pub fn range_to_load(&self) -> Option<Range<usize>> {
        let needed = self.buffered_range(MIN_BUFFER, MIN_BUFFER);
        let loaded = &self.active_range;
        let enough = loaded.start <= needed.start
            && needed.end <= loaded.end
            && loaded.end <= self.item_count;
        (!enough).then(|| self.buffered_range(BUFFER_ABOVE, BUFFER_BELOW))
    }

    /// How many rows Page Up and Page Down move: the rows that are fully visible.
    pub fn page(&self) -> usize {
        self.visible_range().len().saturating_sub(1).max(1)
    }

    /// Scrolls by `delta`; positive scrolls down (content moves up).
    pub fn scroll_by(&mut self, delta: f64) {
        self.scroll_to(self.position + delta);
    }

    /// Scrolls to an offset in the content.
    pub fn scroll_to(&mut self, offset: f64) {
        self.position = offset;
        self.clamp();
    }

    /// Scrolls just enough to make a row fully visible.
    pub fn scroll_to_row(&mut self, row: usize) {
        if row >= self.item_count {
            return;
        }
        let top = self.top_of(row);
        let bottom = self.top_of(row + 1);
        if top < self.position {
            self.scroll_to(top);
        } else if bottom > self.position + self.viewport_height {
            // A row taller than the viewport shows its top.
            self.scroll_to((bottom - self.viewport_height).min(top));
        }
    }

    /// The first visible row, the anchor for [`place_row`](Self::place_row); `None` at the
    /// very top, where new rows above should come into view rather than push the view.
    pub fn anchor_row(&self) -> Option<usize> {
        (self.position > 0.0 && self.item_count > 0).then(|| self.row_at(self.position))
    }

    /// Scrolls so that the top of `row` is at `y` from the top of the viewport (within the
    /// content). Rows above that were added or removed then do not move the view.
    pub fn place_row(&mut self, row: usize, y: f64) {
        if row < self.item_count {
            self.scroll_to(self.top_of(row) - y);
        }
    }

    /// The top of `row`, from the top of the viewport.
    pub fn row_y(&self, row: usize) -> f64 {
        self.top_of(row) - self.position
    }

    /// The row at `y`, from the top of the viewport.
    pub fn row_at_y(&self, y: f64) -> Option<usize> {
        let offset = self.position + y;
        (offset >= 0.0 && offset < self.content_height()).then(|| self.row_at(offset))
    }

    /// Scrollbar thumb position (0.0 to 1.0).
    pub fn scrollbar_thumb_position(&self) -> f64 {
        let max = self.max_scroll_offset();
        if max <= 0.0 { 0.0 } else { self.position / max }
    }

    /// Scrollbar thumb size as fraction of the track (0.0 to 1.0).
    pub fn scrollbar_thumb_size(&self) -> f64 {
        let content = self.content_height();
        if content <= 0.0 {
            1.0
        } else {
            (self.viewport_height / content).clamp(0.05, 1.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 100 rows of 28, 10 of them visible.
    fn fixed() -> RowScrollState {
        let mut state = RowScrollState::new(RowHeight::Fixed(28.0));
        state.set_item_count(100);
        state.set_viewport_height(280.0);
        state
    }

    /// 100 rows estimated with 20, in a viewport of 100.
    fn content() -> RowScrollState {
        let mut state = RowScrollState::new(RowHeight::Content(20.0));
        state.set_item_count(100);
        state.set_viewport_height(100.0);
        state
    }

    #[test]
    fn scrolls_within_the_content() {
        let mut state = fixed();
        state.scroll_by(30.0);
        assert_eq!(state.scroll_position(), 30.0);
        state.scroll_by(-100.0);
        assert_eq!(state.scroll_position(), 0.0);
        state.scroll_by(10_000.0);
        assert_eq!(state.scroll_position(), 2800.0 - 280.0);
        assert_eq!(state.scrollbar_thumb_position(), 1.0);
        assert!((state.scrollbar_thumb_size() - 0.1).abs() < 0.01);
    }

    #[test]
    fn fewer_rows_pull_the_position_back() {
        let mut state = fixed();
        state.scroll_to(2000.0);
        state.set_item_count(20);
        assert_eq!(state.scroll_position(), 280.0);
        state.set_item_count(0);
        assert_eq!(state.scroll_position(), 0.0);
        assert_eq!(state.visible_range(), 0..0);
    }

    #[test]
    fn rows_are_placed_and_found() {
        let mut state = fixed();
        state.scroll_by(14.0);
        assert_eq!(state.row_y(0), -14.0);
        assert_eq!(state.row_y(1), 14.0);
        assert_eq!(state.row_at_y(13.0), Some(0));
        assert_eq!(state.row_at_y(14.0), Some(1));
        state.set_item_count(3);
        assert_eq!(state.row_at_y(100.0), None);
    }

    #[test]
    fn scroll_to_row_moves_as_little_as_possible() {
        let mut state = fixed();
        state.scroll_to_row(5);
        assert_eq!(state.scroll_position(), 0.0);
        state.scroll_to_row(10);
        assert_eq!(state.scroll_position(), 28.0);
        state.scroll_to_row(0);
        assert_eq!(state.scroll_position(), 0.0);
    }

    #[test]
    fn rows_are_loaded_around_the_visible_ones() {
        let mut state = fixed();
        let range = state.range_to_load().expect("nothing is loaded yet");
        assert_eq!(range.start, 0);
        assert!(range.end > 30);
        state.active_range = range;
        assert_eq!(state.range_to_load(), None);
        state.scroll_to(50.0 * 28.0);
        let range = state.range_to_load().expect("scrolled out of the range");
        assert!(range.start < 40 && range.end > 80);
    }

    #[test]
    fn measured_rows_replace_the_estimate() {
        let mut state = content();
        state.set_measured(0, &[10.0, 30.0, 50.0]);
        assert_eq!(state.row_height(1), 30.0);
        assert_eq!(state.row_y(3), 90.0);
        assert_eq!(state.row_height(7), 30.0, "the mean");
        assert_eq!(state.row_at_y(39.0), Some(1));
        assert_eq!(state.row_at_y(40.0), Some(2));
        assert_eq!(state.row_at_y(95.0), Some(3));
        assert!(state.is_measured(2) && !state.is_measured(3));
    }

    #[test]
    fn measuring_rows_above_keeps_the_visible_rows_in_place() {
        let mut state = content();
        state.set_measured(0, &[20.0; 10]);
        state.scroll_to(50.0 * 20.0 + 5.0);
        // Rows 40.. turn out twice as high as estimated.
        state.set_measured(40, &[40.0; 20]);
        assert_eq!(state.row_y(50), -5.0);
    }

    #[test]
    fn placing_a_row_keeps_its_place_on_screen() {
        let mut state = fixed();
        assert_eq!(state.anchor_row(), None, "at the top");
        state.scroll_to(20.0 * 28.0 + 10.0);
        assert_eq!(state.anchor_row(), Some(20));
        let y = state.row_y(20);
        // Three rows were inserted above: row 20 is now row 23.
        state.set_item_count(103);
        state.place_row(23, y);
        assert_eq!(state.row_y(23), -10.0);
        assert_eq!(state.scroll_position(), 23.0 * 28.0 + 10.0);
        // A row past the end is ignored; a place above the top is clamped.
        state.place_row(500, 0.0);
        assert_eq!(state.anchor_row(), Some(23));
        state.place_row(0, 50.0);
        assert_eq!(state.scroll_position(), 0.0);
    }

    /// Rows whose measured height changes which rows are needed must not make the state ask
    /// for another range again and again.
    #[test]
    fn mixed_heights_settle_on_a_range() {
        let height = |row: usize| if row.is_multiple_of(3) { 90.0 } else { 12.0 };
        for position in (0..4000).step_by(37) {
            let mut state = content();
            state.scroll_to(f64::from(position));
            let mut loads = 0;
            while let Some(range) = state.range_to_load() {
                loads += 1;
                assert!(loads < 6, "still loading at {position}");
                let heights: Vec<f64> = range.clone().map(height).collect();
                state.set_measured(range.start, &heights);
                state.active_range = range;
            }
        }
    }
}

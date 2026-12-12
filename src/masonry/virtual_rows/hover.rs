//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! The hover background of the row under the pointer.

use xilem::masonry::imaging::Painter;
use xilem::masonry::kurbo::Rect;
use xilem::masonry::peniko::Color;

use super::RowScrollState;

/// The row under the pointer, and the colour it is painted with (none: no hover).
#[derive(Debug, Default)]
pub(super) struct RowHover {
    pub(super) color: Option<Color>,
    row: Option<usize>,
}

impl RowHover {
    /// Sets the row under the pointer; whether that changed.
    pub(super) fn set_row(&mut self, row: Option<usize>) -> bool {
        std::mem::replace(&mut self.row, row) != row
    }

    /// Paints the hovered row's background inside `area`, the row area of the widget;
    /// widgets call this before their rows paint, so the rows draw on top of it.
    pub(super) fn paint(&self, painter: &mut Painter<'_>, state: &RowScrollState, area: Rect) {
        let (Some(row), Some(color)) = (self.row, self.color) else {
            return;
        };
        if !state.active_range.contains(&row) {
            return;
        }
        let y = area.y0 + state.row_y(row);
        let rect = Rect::new(
            area.x0,
            y.max(area.y0),
            area.x1,
            (y + state.row_height(row)).min(area.y1),
        );
        if rect.height() > 0.0 {
            painter.fill(rect, color).draw();
        }
    }
}

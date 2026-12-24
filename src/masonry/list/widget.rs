//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! List widget: the [`VirtualRows`] core without anything on top.
//!
//! Lists, sectioned lists, forests and trees all use this widget; what tells them apart is
//! which rows the view loads and how it answers [`RowKey`](crate::masonry::virtual_rows::RowKey)s.

use std::any::TypeId;

use tracing::{Span, trace_span};
use xilem::masonry::accesskit::{Node, Role};
use xilem::masonry::core::{
    AccessCtx, AccessEvent, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx, PaintCtx,
    PointerEvent, PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, TextEvent, Update,
    UpdateCtx, Widget, WidgetId,
};
use xilem::masonry::imaging::Painter;
use xilem::masonry::kurbo::{Axis, Point, Rect, Size};
use xilem::masonry::layout::{LenReq, Length};
use xilem::masonry::properties::Background;

use crate::masonry::virtual_rows::{RowEvent, RowHeight, RowHost, RowRangeAction, VirtualRows};

/// What the list tells its view: load other rows, or a row was used.
#[derive(Debug, Clone)]
pub enum ListWidgetAction {
    /// The view should load another range of rows.
    RangeChanged(RowRangeAction),
    /// A row was selected, activated, or a key was pressed.
    Row(RowEvent),
}

/// Virtualized list widget with keyboard navigation.
pub struct ListWidget {
    rows: VirtualRows,
}

impl ListWidget {
    /// Creates a new list widget.
    pub fn new(row_height: RowHeight) -> Self {
        Self {
            rows: VirtualRows::new(row_height, 0.0),
        }
    }

    /// The scrolling row core, to read the focus and the loaded range.
    pub fn virtual_rows(&self) -> &VirtualRows {
        &self.rows
    }

    /// The rows, mutably (e.g. to set the item count before the widget is built).
    pub fn virtual_rows_mut(&mut self) -> &mut VirtualRows {
        &mut self.rows
    }
}

impl RowHost for ListWidget {
    fn rows(&mut self) -> &mut VirtualRows {
        &mut self.rows
    }
}

impl Widget for ListWidget {
    type Action = ListWidgetAction;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if let Some(event) = self.rows.on_pointer_event(ctx, event) {
            ctx.submit_action::<ListWidgetAction>(ListWidgetAction::Row(event));
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        if let Some(event) = self.rows.on_text_event(ctx, event) {
            ctx.submit_action::<ListWidgetAction>(ListWidgetAction::Row(event));
        }
    }

    fn on_access_event(
        &mut self,
        _ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _event: &AccessEvent,
    ) {
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::HoveredChanged(_) | Update::ActiveChanged(_) = event {
            ctx.request_render();
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        self.rows.register_children(ctx);
    }

    fn property_changed(&mut self, ctx: &mut UpdateCtx<'_>, property_type: TypeId) {
        if property_type == TypeId::of::<Background>() {
            ctx.request_render();
        }
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        if self.rows.viewport().is_content_sized() {
            // As masonry's portal: no room is needed, all of the content is preferred.
            return match (len_req, axis) {
                (LenReq::FitContent(available), _) => available,
                (LenReq::MinContent, _) => Length::ZERO,
                (LenReq::MaxContent, Axis::Horizontal) => Length::px(self.rows.measure_width(ctx)),
                (LenReq::MaxContent, Axis::Vertical) => Length::px(self.rows.measure_height(ctx)),
            };
        }
        match (axis, len_req) {
            (Axis::Horizontal, LenReq::MinContent) => Length::px(200.0),
            (Axis::Horizontal, LenReq::MaxContent) => Length::px(600.0),
            (Axis::Vertical, LenReq::MinContent) => Length::px(100.0),
            (_, LenReq::FitContent(available)) => available,
            (Axis::Vertical, LenReq::MaxContent) => {
                let content_height = self.rows.state().content_height();
                Length::px(if content_height > 0.0 {
                    content_height
                } else {
                    400.0
                })
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        if let Some(action) = self.rows.layout(ctx, size) {
            ctx.submit_action::<ListWidgetAction>(ListWidgetAction::RangeChanged(action));
        }
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let rect = Rect::from_origin_size(Point::ZERO, self.rows.viewport().size());
        let bg = props.get::<Background>(ctx.property_cache());
        let brush = bg.get_peniko_brush_for_rect(rect);
        painter.fill(rect, &brush).draw();
        self.rows.paint_hover(painter);
    }

    fn post_paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        // Outside the clip, which ends where the scrollbar starts.
        self.rows.paint_scrollbar(painter);
    }

    fn get_cursor(&self, _ctx: &QueryCtx<'_>, _pos: Point) -> Option<CursorIcon> {
        Some(CursorIcon::Default)
    }

    fn accessibility_role(&self) -> Role {
        Role::List
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_vec(self.rows.children_ids().collect())
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn accepts_text_input(&self) -> bool {
        false
    }

    fn propagates_pointer_interaction(&self) -> bool {
        true
    }

    fn make_trace_span(&self, id: WidgetId) -> Span {
        trace_span!("ListWidget", id = id.trace())
    }
}

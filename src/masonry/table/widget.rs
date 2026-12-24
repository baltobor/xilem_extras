// Copyright 2026 the Xilem Authors
// SPDX-License-Identifier: Apache-2.0

//! Virtualized table widget (Masonry layer) for efficient rendering of large datasets.
//!
//! # Widget Responsibilities
//!
//! The `TableWidget` is the Masonry-level implementation that handles:
//!
//! - **Scroll State**: Tracks anchor position and offset for smooth scrolling
//! - **Range Computation**: Determines which rows should be loaded based on viewport
//! - **Event Handling**: Processes pointer events (scroll wheel, scrollbar, row clicks)
//! - **Layout**: Positions header and row widgets, clips content area
//! - **Paint**: Renders background, scrollbar; children paint themselves
//!
//! # Action Protocol
//!
//! When the visible range changes, the widget submits a `TableWidgetAction::RangeChanged`:
//!
//! 1. Widget computes target_range in layout()
//! 2. If target_range != active_range, submit RowRangeAction
//! 3. Set action_pending = true to prevent duplicate submissions
//! 4. View calls will_handle_action() with the action
//! 5. View adds/removes row widgets
//! 6. View calls did_handle_action() when done
//! 7. Widget sets action_pending = false
//!
//! # Scrollbar
//!
//! The widget includes a built-in scrollbar with:
//! - Track and thumb rendering
//! - Click-to-jump on track
//! - Drag-to-scroll on thumb
//! - Hover highlighting

use std::any::TypeId;
use std::sync::Arc;

use tracing::{Span, trace_span};
use xilem::masonry::accesskit::{Node, Role};
use xilem::masonry::core::{
    AccessCtx, AccessEvent, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx, NewWidget,
    PaintCtx, PointerButtonEvent, PointerEvent, PropertiesMut, PropertiesRef, QueryCtx,
    RegisterCtx, TextEvent, Update, UpdateCtx, Widget, WidgetId, WidgetMut, WidgetPod,
};
use xilem::masonry::imaging::Painter;
use xilem::masonry::kurbo::{Axis, Point, Rect, Size};
use xilem::masonry::layout::{LenReq, Length};
use xilem::masonry::peniko::Color;
use xilem::masonry::properties::Background;

use crate::masonry::flow_direction::FlowDirection;
use crate::masonry::table::column_layout::{self, ColumnBox, DIVIDER_HIT_AREA, DIVIDER_WIDTH};
use crate::masonry::table::resizable_header::ResizableHeader;
use crate::masonry::virtual_rows::{
    ReportedKeys, RowEvent, RowHeight, RowHost, RowOptions, RowRangeAction, SCROLLBAR_WIDTH,
    ScrollbarColors, VirtualRows,
};
use crate::xilem::table::TableStyle;

/// Action sent when a header column is clicked.
#[derive(Debug, Clone)]
pub struct TableHeaderClickAction {
    /// Column index that was clicked.
    pub column_index: usize,
    /// Column key. `Arc<str>` — cloned from the column definition, no allocation.
    pub column_key: Arc<str>,
}

/// Combined action for table events.
#[derive(Debug, Clone)]
pub enum TableWidgetAction {
    /// Range of visible rows changed.
    RangeChanged(RowRangeAction),
    /// A row was selected, activated, or a key was pressed (as in a list).
    Row(RowEvent),
    /// Header column was clicked (for sorting).
    HeaderClick(TableHeaderClickAction),
}

/// Virtualized table widget.
///
/// Manages internal scrolling and only renders visible rows.
/// Header is painted last to overlay scrolled content.
pub struct TableWidget {
    /// Header widget (fixed, doesn't scroll).
    header: WidgetPod<dyn Widget>,
    /// The rows below the header: loaded widgets, scroll state, scrollbar, keyboard. Their
    /// `top` is the header height.
    rows: VirtualRows,
    /// Style configuration.
    style: TableStyle,
    /// Column keys for header click detection.
    column_keys: Vec<Arc<str>>,
    /// Layout direction, kept in sync with the header's — used only by
    /// `divider_start` when painting the full-height highlight/permanent
    /// dividers (`column_layouts` itself already bakes direction into its
    /// `x_offset`s, since it's pushed straight from `ResizableHeader`).
    direction: FlowDirection,
    /// Divider currently hovered/dragged in the header, for the full-height
    /// highlight painted in `post_paint`. Cleared on release (drag-only
    /// visual feedback, by design).
    active_divider: Option<usize>,
    /// The header's last-broadcast column layout (see
    /// `ColumnLayoutAction`'s doc comment), pushed down via `set_columns`.
    /// `ResizableHeader` is the only place `place_columns`/
    /// `compute_rendered_widths` are ever called — this is a pure
    /// receive-and-forward for hit-testing and the full-height highlight,
    /// never an independent re-derivation.
    column_layouts: Vec<ColumnBox>,
    /// Whether to always show a full-height divider line at every column
    /// boundary, not just the actively-dragged one.
    show_column_dividers: bool,
}

impl TableWidget {
    /// Creates a new table widget with a header.
    pub fn new(
        header: NewWidget<dyn Widget>,
        style: TableStyle,
        column_keys: Vec<Arc<str>>,
    ) -> Self {
        Self::new_with_item_count(header, style, column_keys, 0)
    }

    /// Creates a new table widget with a header and initial item count.
    pub fn new_with_item_count(
        header: NewWidget<dyn Widget>,
        style: TableStyle,
        column_keys: Vec<Arc<str>>,
        item_count: usize,
    ) -> Self {
        let mut rows = VirtualRows::new(RowHeight::Fixed(style.row_height), style.header_height);
        rows.state_mut().set_item_count(item_count);
        rows.options = RowOptions {
            hover_color: Some(style.hover_bg),
            reported_keys: ReportedKeys {
                typed: true,
                tree: false,
            },
            scrollbar_colors: ScrollbarColors {
                track: Color::from_rgba8(60, 58, 55, 128),
                thumb: Color::from_rgba8(120, 118, 115, 200),
                thumb_hover: Color::from_rgba8(150, 148, 145, 255),
            },
            ..RowOptions::default()
        };

        Self {
            header: header.to_pod(),
            rows,
            style,
            column_keys,
            direction: FlowDirection::Ltr,
            show_column_dividers: false,
            active_divider: None,
            column_layouts: Vec::new(),
        }
    }

    /// The scrolling row core, to read the focus and the loaded range.
    pub fn virtual_rows(&self) -> &VirtualRows {
        &self.rows
    }

    /// Report a finite intrinsic width so a horizontal-scrolling
    /// host container (typically a `portal(...)`) can wrap the
    /// table without tripping Masonry's "measured inline length
    /// must be finite" assertion.
    ///
    /// # Why this exists at all
    ///
    /// The virtualized table widget genuinely doesn't have a fixed
    /// "natural" width — it scales to whatever budget the parent
    /// hands it via `LenReq::FitContent(available)`. That's the
    /// happy path: a parent gives a finite budget, the table fills
    /// it, internal columns share that space.
    ///
    /// But the moment a host wraps the table in a horizontal-scroll
    /// container, the parent's `LenReq::MaxContent` query starts
    /// flowing in. A horizontal-scroll container *has* infinite
    /// horizontal room conceptually, so it asks the child "how
    /// wide do you want to be at most?" — the child's answer
    /// becomes the scroll content size. Returning `f64::INFINITY`
    /// (the old behaviour) is technically the most accurate answer
    /// for an infinitely-scalable widget, but Masonry's layout
    /// pipeline treats `inf` as a programming error and emits a
    /// stream of `chosen border-box size width must be
    /// non-negative` traces while the table content disappears
    /// from the screen.
    ///
    /// # The fix
    ///
    /// When `column_layouts` has arrived (pushed down from the header's
    /// `ColumnLayoutAction` via `TableView::rebuild()`), compute the exact
    /// content width directly from it: the sum of each column's rendered
    /// width, plus divider gaps, plus the scrollbar strip (`self.size.width`
    /// always includes it). In `Overflow` mode (the only mode this matters
    /// for — see `TableStyle::resize_mode`'s doc comment) the rendered width already
    /// equals the configured width clamped to `MIN_COLUMN_WIDTH`, so this is
    /// exact, not an approximation. Before the first rebuild reaches the
    /// widget, fall back to the last laid-out `size.width`, or
    /// `DEFAULT_FALLBACK_WIDTH` if no layout has happened yet — a one-frame
    /// approximation until real widths arrive.
    fn intrinsic_max_width(&self) -> f64 {
        /// First-frame fallback when no layout has happened yet.
        /// 800 px is wider than `MinContent` (200) and matches the
        /// vertical-axis fallback (400 — vertical's own
        /// `MaxContent` value), so a host that wraps the table in
        /// a brand-new portal sees a reasonable initial content
        /// size before the first real layout settles.
        const DEFAULT_FALLBACK_WIDTH: f64 = 800.0;

        if self.column_layouts.len() == self.column_keys.len() && !self.column_layouts.is_empty() {
            let divider_space = self.column_layouts.len().saturating_sub(1) as f64 * DIVIDER_WIDTH;
            let columns_width: f64 = self.column_layouts.iter().map(|c| c.width).sum();
            columns_width + divider_space + SCROLLBAR_WIDTH
        } else if self.rows.viewport().size().width > 0.0 {
            self.rows.viewport().size().width
        } else {
            DEFAULT_FALLBACK_WIDTH
        }
    }

    /// Index and key of the column whose header is at `x`, in widget coordinates.
    fn hit_test_header_column(&self, x: f64) -> Option<(usize, Arc<str>)> {
        for (i, col) in self.column_layouts.iter().enumerate() {
            if x >= col.x_offset && x < col.x_offset + col.width {
                return Some((i, col.key.clone()));
            }
        }
        None
    }

    /// Space kept free above the rows, in logical pixels.
    pub fn set_header_height(this: &mut WidgetMut<'_, Self>, height: f64) {
        this.widget.rows.set_top(height);
        this.ctx.request_layout();
    }

    /// Sets the layout direction, used for the same-direction column layout
    /// this widget computes independently (for hit-testing and the
    /// full-height divider highlight).
    pub fn with_direction(mut self, direction: FlowDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Sets the layout direction.
    pub fn set_direction(this: &mut WidgetMut<'_, Self>, direction: FlowDirection) {
        if this.widget.direction != direction {
            this.widget.direction = direction;
            this.ctx.request_layout();
        }
    }

    /// Always shows a full-height divider line at every column boundary
    /// (the same guideline normally only shown while actively dragging a
    /// divider), instead of just the actively-dragged one.
    pub fn with_show_column_dividers(mut self, enabled: bool) -> Self {
        self.show_column_dividers = enabled;
        self
    }

    /// Sets whether every column boundary always shows its divider line.
    pub fn set_show_column_dividers(this: &mut WidgetMut<'_, Self>, enabled: bool) {
        if this.widget.show_column_dividers != enabled {
            this.widget.show_column_dividers = enabled;
            this.ctx.request_render();
        }
    }

    /// Paints one full-height divider guideline at `col`'s trailing edge.
    fn paint_divider_line(
        col: &ColumnBox,
        direction: FlowDirection,
        height: f64,
        color: Color,
        painter: &mut Painter<'_>,
    ) {
        let x = column_layout::divider_start(col, direction);
        let rect = Rect::new(x, 0.0, x + DIVIDER_WIDTH, height);
        painter.fill(rect, color).draw();
    }

    /// Sets the header's freshly-broadcast column layout (see
    /// `ColumnLayoutAction`'s doc comment) and which divider, if any, is
    /// currently being dragged — a pure receive-and-forward, this widget
    /// never computes either independently.
    pub fn set_columns(
        this: &mut WidgetMut<'_, Self>,
        columns: Vec<ColumnBox>,
        active_divider: Option<usize>,
    ) {
        if this.widget.column_layouts != columns {
            this.widget.column_layouts = columns;
            // `column_layouts` feeds `intrinsic_max_width()`, which is
            // consulted during *measure* (for the `Overflow`-mode
            // `portal(...)` host's `MaxContent` query) — masonry only
            // invalidates the measure cache on `request_layout`, not
            // `request_render`. Without this, shrinking a column never
            // shrinks the portal's reported content width (a stale,
            // too-large measurement lingers), which is exactly what let
            // the header's live column widths grow past the vertical
            // scrollbar strip during a drag, and made a shrink "snap
            // back" once something else eventually forced a re-measure.
            this.ctx.request_layout();
        }
        if this.widget.active_divider != active_divider {
            this.widget.active_divider = active_divider;
            this.ctx.request_render();
        }
    }

    /// Replaces the header widget.
    pub fn replace_header(this: &mut WidgetMut<'_, Self>, new_header: NewWidget<dyn Widget>) {
        // Remove old header
        let old_header = std::mem::replace(&mut this.widget.header, new_header.to_pod());
        this.ctx.remove_child(old_header);
        this.ctx.children_changed();
        this.ctx.request_layout();
    }

    /// Get mutable access to header.
    pub fn header_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.header)
    }

    /// Forwards the true, externally-given viewport width down to the
    /// header (see `ResizableHeader::set_viewport_width`'s doc comment
    /// for why it needs this instead of its own `size.width`) — a pure
    /// pass-through, `TableWidget` has no use for the value itself.
    pub fn set_viewport_width(this: &mut WidgetMut<'_, Self>, viewport_width: f64) {
        let mut header = Self::header_mut(this);
        ResizableHeader::set_viewport_width(&mut header.downcast(), viewport_width);
    }
}

impl RowHost for TableWidget {
    fn rows(&mut self) -> &mut VirtualRows {
        &mut self.rows
    }
}

impl Widget for TableWidget {
    type Action = TableWidgetAction;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        // Clicks in the header area are the table's own: sorting. Everything else (scrolling,
        // the scrollbar, rows) is handled by the rows.
        if let PointerEvent::Down(PointerButtonEvent { state, .. }) = event {
            let pos = ctx.local_position(state.position);
            if pos.y < self.rows.viewport().top() && !self.rows.scrollbar_hit_test(pos) {
                if let Some((column_index, column_key)) = self.hit_test_header_column(pos.x) {
                    ctx.submit_action::<Self::Action>(TableWidgetAction::HeaderClick(
                        TableHeaderClickAction {
                            column_index,
                            column_key,
                        },
                    ));
                    ctx.set_handled();
                }
                return;
            }
        }
        if let Some(event) = self.rows.on_pointer_event(ctx, event) {
            ctx.submit_action::<Self::Action>(TableWidgetAction::Row(event));
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        if let Some(event) = self.rows.on_text_event(ctx, event) {
            ctx.submit_action::<Self::Action>(TableWidgetAction::Row(event));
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
        match event {
            Update::HoveredChanged(_) | Update::ActiveChanged(_) => {
                ctx.request_render();
            }
            _ => {}
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        // Register rows first, then header last
        // This ensures header paints on top of rows
        self.rows.register_children(ctx);
        ctx.register_child(&mut self.header);
    }

    fn property_changed(&mut self, ctx: &mut UpdateCtx<'_>, property_type: TypeId) {
        if property_type == TypeId::of::<Background>() {
            ctx.request_render();
        }
    }

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        match axis {
            Axis::Horizontal => {
                // Table fills available width (columns scale to fit)
                match len_req {
                    LenReq::FitContent(available) => available,
                    LenReq::MinContent => Length::px(200.0), // Minimum reasonable table width
                    LenReq::MaxContent => Length::px(self.intrinsic_max_width()),
                }
            }
            Axis::Vertical => {
                // Table takes available height (internal scrolling)
                match len_req {
                    LenReq::FitContent(available) => available,
                    LenReq::MinContent | LenReq::MaxContent => Length::px(400.0), // Default fallback
                }
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        // The rows below the header, clipped to the row area.
        if let Some(action) = self.rows.layout(ctx, size) {
            ctx.submit_action::<Self::Action>(TableWidgetAction::RangeChanged(action));
        }

        // Clear clip path before placing header so it's not clipped
        ctx.set_clip_path(Rect::from_origin_size(Point::ZERO, size));

        // Layout header LAST (fixed at top, not clipped)
        // This ensures header paints on top of any clipped row content
        let header_size = Size::new(size.width - SCROLLBAR_WIDTH, self.rows.viewport().top());
        ctx.run_layout(&mut self.header, header_size);
        ctx.place_child(&mut self.header, Point::ORIGIN);
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        // 1. Background
        let size = self.rows.viewport().size();
        let rect = Rect::from_origin_size(Point::ZERO, size);
        {
            let cache = ctx.property_cache();
            let bg = props.get::<Background>(cache);
            let brush = bg.get_peniko_brush_for_rect(rect);
            painter.fill(rect, &brush).draw();
        }
        self.rows.paint_hover(painter);

        // 2. Paint header background (to cover any row content at top)
        let header_rect = Rect::new(
            0.0,
            0.0,
            size.width - SCROLLBAR_WIDTH,
            self.rows.viewport().top(),
        );
        painter.fill(header_rect, self.style.header_bg).draw();

        // Note: Children (header and rows) paint themselves based on their layout positions
        // The header is placed at the top (y=0) so it naturally overlays row content

        // 3. Paint scrollbar
        self.rows.paint_scrollbar(painter);
    }

    fn post_paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        // Full-height divider guideline(s): painted after children (rows
        // and header) so they aren't drawn underneath their (often opaque)
        // backgrounds. Span the whole visible table height, unlike the
        // header's own local highlight which only covers its own bounds.
        if self.show_column_dividers {
            // Permanent mode: every boundary, always — the active one (if
            // any) is already covered by this, no separate draw needed.
            let n = self.column_layouts.len();
            for (i, col) in self.column_layouts.iter().enumerate() {
                if i < n - 1 {
                    Self::paint_divider_line(
                        col,
                        self.direction,
                        self.rows.viewport().size().height,
                        self.style.divider_color,
                        painter,
                    );
                }
            }
        } else if let Some(idx) = self.active_divider
            && let Some(col) = self.column_layouts.get(idx)
        {
            Self::paint_divider_line(
                col,
                self.direction,
                self.rows.viewport().size().height,
                self.style.divider_color,
                painter,
            );
        }
    }

    fn get_cursor(&self, ctx: &QueryCtx<'_>, pos: Point) -> Option<CursorIcon> {
        let local_pos = ctx.to_local(pos);
        if self.rows.scrollbar_hit_test(local_pos) {
            return Some(CursorIcon::Default);
        }
        // Defensive correctness: keep the cursor consistent with the
        // full-height highlight during an active drag. In practice this
        // rarely matters — while dragging, the pointer is captured by
        // ResizableHeader, whose own get_cursor already returns EwResize
        // unconditionally for the whole drag regardless of pointer
        // position — but this makes TableWidget's own answer correct too
        // rather than the previous always-Default stub.
        if let Some(idx) = self.active_divider
            && let Some(col) = self.column_layouts.get(idx)
        {
            let divider_start = column_layout::divider_start(col, self.direction);
            let divider_center = divider_start + DIVIDER_WIDTH / 2.0;
            if (local_pos.x - divider_center).abs() <= DIVIDER_HIT_AREA {
                return Some(CursorIcon::EwResize);
            }
        }
        Some(CursorIcon::Default)
    }

    fn accessibility_role(&self) -> Role {
        Role::Table
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        // Rows first, header last (matching register_children order)
        let mut ids: Vec<_> = self.rows.children_ids().collect();
        ids.push(self.header.id());
        ChildrenIds::from_slice(&ids)
    }

    fn propagates_pointer_interaction(&self) -> bool {
        true
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn accepts_text_input(&self) -> bool {
        false
    }

    fn make_trace_span(&self, id: WidgetId) -> Span {
        trace_span!("TableWidget", id = id.trace())
    }
}

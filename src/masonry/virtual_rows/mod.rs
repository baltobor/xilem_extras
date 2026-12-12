//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! The core shared by every virtualized row container: list, sectioned list, forest, tree
//! and table.
//!
//! [`VirtualRows`] owns the [`RowScrollState`], the focus and the pointer and keyboard
//! handling; the loaded row widgets with the range protocol, the scrollbar, the hover and
//! the meaning of keys live in their own modules. A widget embeds it and adds only what is
//! its own: the table its header and columns, the list nothing.
//!
//! # Range protocol
//!
//! 1. [`VirtualRows::layout`] computes the target range and returns a [`RowRangeAction`]
//!    when it differs from the active range; the widget submits it.
//! 2. The view calls [`RowLoader::will_handle_action`], adds and removes rows, and calls
//!    [`RowLoader::did_handle_action`].
//!
//! # Keys
//!
//! Up, Down, Home, End, PageUp and PageDown move the focused row; Enter activates it. The
//! other keys a container asks for ([`ReportedKeys`]) are reported as a [`RowKey`], so a
//! forest can expand and collapse and every container can jump to the row whose label
//! starts with the typed character. Keys nobody asked for stay unhandled.

mod host;
mod hover;
mod keys;
mod scrollbar;
mod slots;
mod state;

use std::ops::Range;

use xilem::masonry::core::{
    EventCtx, LayoutCtx, MeasureCtx, PointerButtonEvent, PointerEvent, PointerScrollEvent,
    PointerUpdate, RegisterCtx, ScrollDelta, TextEvent, Widget, WidgetId, WidgetPod,
    keyboard::{Key, NamedKey},
};
use xilem::masonry::imaging::Painter;
use xilem::masonry::kurbo::{Axis, Point, Rect, Size, Vec2};
use xilem::masonry::layout::{LayoutSize, LenDef, SizeDef};
use xilem::masonry::peniko::Color;

pub use host::{RowControl, RowHost, RowLoader};
pub use keys::{ReportedKeys, RowKey, RowKeyAction};
pub use scrollbar::{SCROLLBAR_WIDTH, ScrollbarColors};
pub use state::{RowHeight, RowScrollState};

use hover::RowHover;
use scrollbar::Scrollbar;
use slots::RowSlots;

const LINE_HEIGHT_PX: f64 = 28.0;
const PAGE_HEIGHT_PX: f64 = 400.0;
/// A wheel notch on content-sized rows, the same as in masonry's portal.
const PORTAL_LINE_HEIGHT_PX: f64 = 120.0;

/// The range of rows the view should load.
#[derive(Debug, Clone, PartialEq)]
pub struct RowRangeAction {
    /// Previous active range.
    pub old_range: Range<usize>,
    /// New target range to load.
    pub target_range: Range<usize>,
}

/// A row was clicked or reached with the keyboard.
#[derive(Debug, Clone)]
pub struct RowPress {
    /// The row.
    pub row_index: usize,
    /// The row that had the focus before.
    pub previous: Option<usize>,
    /// Click count (1 = single, 2 = double, 0 = keyboard).
    pub click_count: u32,
    /// Whether shift was held.
    pub shift: bool,
    /// Whether command/ctrl was held.
    pub command: bool,
}

/// What a pointer or key event on the rows came to.
#[derive(Debug, Clone)]
pub enum RowEvent {
    /// A row was selected (single click or keyboard navigation).
    Select(RowPress),
    /// A row was activated (double click or Enter).
    Activate(RowPress),
    /// A key for the container (see [`RowKey`]).
    Key(RowKeyAction),
}

/// The rows of a virtualized container and everything needed to scroll them.
pub struct VirtualRows {
    slots: RowSlots,
    state: RowScrollState,
    focused_row: Option<usize>,
    scrollbar: Scrollbar,
    hover: RowHover,
    size: Size,
    /// How far content-sized rows wider than the viewport are scrolled to the left.
    scroll_x: f64,
    /// Where the rows start: below the header of a table, 0 for a list.
    top: f64,
    reported_keys: ReportedKeys,
    /// Whether the rows report clicks themselves, and the container only takes the focus.
    rows_take_clicks: bool,
    /// The row to scroll to as soon as it is laid out.
    reveal: Option<usize>,
}

impl VirtualRows {
    /// Rows of the given height, starting at `top`.
    pub fn new(row_height: RowHeight, top: f64) -> Self {
        Self {
            slots: RowSlots::default(),
            state: RowScrollState::new(row_height),
            focused_row: None,
            scrollbar: Scrollbar::default(),
            hover: RowHover::default(),
            size: Size::ZERO,
            scroll_x: 0.0,
            top,
            reported_keys: ReportedKeys::default(),
            rows_take_clicks: false,
            reveal: None,
        }
    }

    /// Sets the scrollbar colours.
    pub fn with_scrollbar_colors(mut self, colors: ScrollbarColors) -> Self {
        self.scrollbar.colors = colors;
        self
    }

    /// The scroll state.
    pub fn state(&self) -> &RowScrollState {
        &self.state
    }

    /// The scroll state, mutably.
    pub fn state_mut(&mut self) -> &mut RowScrollState {
        &mut self.state
    }

    /// The focused row.
    pub fn focused_row(&self) -> Option<usize> {
        self.focused_row
    }

    /// The size of the last layout.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Where the rows start.
    pub fn top(&self) -> f64 {
        self.top
    }

    /// Moves the start of the rows (a table's header height).
    pub fn set_top(&mut self, top: f64) {
        self.top = top;
    }

    /// Focuses `row` and scrolls it into view, as the keyboard does; for a jump decided by
    /// the view (type-to-jump).
    pub fn focus_row(&mut self, row: usize) {
        if row < self.state.item_count() {
            self.focused_row = Some(row);
            self.reveal = Some(row);
        }
    }

    /// Focuses `row` without scrolling: the rows moved, but the user did not.
    pub fn set_focused_row(&mut self, row: usize) {
        self.focused_row = Some(row);
    }

    /// Sets the keys the container decides itself.
    pub fn set_reported_keys(&mut self, keys: ReportedKeys) {
        self.reported_keys = keys;
    }

    /// Leaves clicks to the rows (buttons that tell icon, label and chevron apart); a press
    /// then only gives the container the keyboard focus.
    pub fn set_rows_take_clicks(&mut self, rows_take_clicks: bool) {
        self.rows_take_clicks = rows_take_clicks;
    }

    /// Sets the colour the row under the pointer is painted with; `None` for no hover.
    pub fn set_hover_color(&mut self, color: Option<Color>) {
        self.hover.color = color;
    }

    /// Whether `pos` is on the scrollbar.
    pub fn scrollbar_hit_test(&self, pos: Point) -> bool {
        self.scrollbar.hit_test(&self.state, pos)
    }

    /// The area rows are laid out in: below `top`, left of the scrollbar.
    fn row_area(&self) -> Rect {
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
        match self.state.height() {
            RowHeight::Content(_) if self.state.max_scroll_offset() <= 0.0 => 0.0,
            _ => SCROLLBAR_WIDTH,
        }
    }

    // --- MARK: Events

    /// Handles scrolling, the scrollbar, hover and clicks on rows.
    pub fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        event: &PointerEvent,
    ) -> Option<RowEvent> {
        match event {
            PointerEvent::Scroll(PointerScrollEvent { delta, .. }) => {
                // Negated to match the OS scroll direction.
                let delta = -self.scroll_distance(delta, ctx.scale_factor());
                let before = (self.scroll_x, self.state.scroll_position());
                self.scroll_x = (self.scroll_x + delta.x).clamp(0.0, self.max_scroll_x());
                self.state.scroll_by(delta.y);
                let moved = before != (self.scroll_x, self.state.scroll_position());
                // What does not move the rows stays unhandled, so it reaches a scrollable
                // ancestor. Fixed rows keep all vertical scrolling to themselves.
                if moved || (!self.is_content_sized() && delta.y != 0.0) {
                    self.reveal = None;
                    ctx.request_layout();
                    ctx.request_compose();
                    ctx.set_handled();
                }
                None
            }
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                let pos = ctx.local_position(state.position);
                if self.scrollbar.hit_test(&self.state, pos) {
                    self.reveal = None;
                    self.scrollbar.press(ctx, &mut self.state, pos);
                    return None;
                }
                if self.rows_take_clicks {
                    if let Some(row) = self.row_at(pos) {
                        self.focused_row = Some(row);
                    }
                    // A rename field in a row keeps the focus it took.
                    if !ctx.has_focus_target() {
                        ctx.request_focus();
                    }
                    return None;
                }
                let row_index = self.row_at(pos)?;
                ctx.request_focus();
                let previous = self.focused_row.replace(row_index);
                ctx.set_handled();
                let press = RowPress {
                    row_index,
                    previous,
                    click_count: u32::from(state.count.max(1)),
                    shift: state.modifiers.shift(),
                    command: state.modifiers.meta() || state.modifiers.ctrl(),
                };
                Some(if press.click_count >= 2 {
                    RowEvent::Activate(press)
                } else {
                    RowEvent::Select(press)
                })
            }
            PointerEvent::Move(PointerUpdate { current, .. }) => {
                let pos = ctx.local_position(current.position);
                if !self.scrollbar.drag(ctx, &mut self.state, pos) {
                    let on_scrollbar = self.scrollbar.hit_test(&self.state, pos);
                    let scrollbar_changed = self.scrollbar.set_hovered(on_scrollbar);
                    if self.hover.set_row(self.row_at(pos)) || scrollbar_changed {
                        ctx.request_render();
                    }
                }
                None
            }
            PointerEvent::Up(..) | PointerEvent::Cancel(..) => {
                if self.scrollbar.release() {
                    ctx.request_render();
                }
                None
            }
            PointerEvent::Leave(..) => {
                let scrollbar_changed = self.scrollbar.set_hovered(false);
                if self.hover.set_row(None) || scrollbar_changed {
                    ctx.request_render();
                }
                None
            }
            _ => None,
        }
    }

    /// Handles keyboard navigation; reports the keys it does not handle itself.
    pub fn on_text_event(&mut self, ctx: &mut EventCtx<'_>, event: &TextEvent) -> Option<RowEvent> {
        let TextEvent::Keyboard(key_event) = event else {
            return None;
        };
        if key_event.state.is_up() {
            return None;
        }
        if !ctx.is_focus_target() {
            // A widget in a row has the focus, such as a rename field: the keys are its own.
            return None;
        }
        let shift = key_event.modifiers.shift();
        let command = key_event.modifiers.meta() || key_event.modifiers.ctrl();
        let last = self.state.item_count().checked_sub(1)?;
        let page = self.state.page();
        let current = self.focused_row;
        let press = |row_index, click_count| RowPress {
            row_index,
            previous: current,
            click_count,
            shift,
            command,
        };

        if let Some(row_index) = keys::navigation_target(&key_event.key, current, last, page) {
            self.focus_row(row_index);
            ctx.request_layout();
            ctx.set_handled();
            return Some(RowEvent::Select(press(row_index, 0)));
        }
        if key_event.key == Key::Named(NamedKey::Enter) {
            ctx.set_handled();
            return current.map(|row_index| RowEvent::Activate(press(row_index, 2)));
        }
        let key = keys::container_key(&key_event.key, command, self.reported_keys)?;
        ctx.set_handled();
        Some(RowEvent::Key(RowKeyAction {
            row_index: current,
            key,
        }))
    }

    /// The row at a position in the row area (not on the scrollbar).
    fn row_at(&self, pos: Point) -> Option<usize> {
        if !self.row_area().contains(pos) {
            return None;
        }
        self.state.row_at_y(pos.y - self.top)
    }

    // --- MARK: Layout and paint

    /// The height of all rows, for containers that take as much room as they get.
    pub fn measure_height(&mut self, ctx: &mut MeasureCtx<'_>) -> f64 {
        self.slots
            .measure(&mut self.state, |row| measured(ctx, row));
        self.top + self.state.content_height()
    }

    /// The width of the widest loaded row.
    pub fn measure_width(&mut self, ctx: &mut MeasureCtx<'_>) -> f64 {
        self.slots
            .measure(&mut self.state, |row| measured(ctx, row));
        self.slots.widest()
    }

    /// Whether the rows have the height of their content.
    pub fn is_content_sized(&self) -> bool {
        matches!(self.state.height(), RowHeight::Content(_))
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
        (self.slots.widest() - self.row_area().width()).max(0.0)
    }

    /// Lays out the loaded rows below `top`. Returns the range
    /// action to submit when the view has to load other rows.
    pub fn layout(&mut self, ctx: &mut LayoutCtx<'_>, size: Size) -> Option<RowRangeAction> {
        self.size = size;
        self.scrollbar.set_track(size, self.top);
        self.state
            .set_viewport_height((size.height - self.top).max(0.0));
        self.slots.measure(&mut self.state, |row| {
            let natural = SizeDef::new(LenDef::MaxContent, LenDef::MaxContent);
            ctx.compute_size(row, natural, size.into())
        });
        self.scroll_x = self.scroll_x.min(self.max_scroll_x());
        if let Some(row) = self.reveal.filter(|_| self.state.viewport_height() > 0.0) {
            self.state.scroll_to_row(row);
            if self.state.is_measured(row) {
                self.reveal = None;
            }
        }
        let action = self.slots.range_action(&self.state);
        let area = self.row_area();
        // Rows neither cover the scrollbar nor take its clicks.
        ctx.set_clip_path(area);
        let origin = Point::new(-self.scroll_x, self.top);
        let width = area.width().max(self.slots.widest());
        self.slots.layout(ctx, &self.state, origin, width);
        action
    }

    /// Paints the hover background of the row under the pointer; widgets call this before
    /// their rows paint, so the rows draw on top of it.
    pub fn paint_hover(&self, painter: &mut Painter<'_>) {
        self.hover.paint(painter, &self.state, self.row_area());
    }

    /// Paints the scrollbar when the rows do not fit.
    pub fn paint_scrollbar(&self, painter: &mut Painter<'_>) {
        self.scrollbar.paint(painter, &self.state);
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

/// The natural size of a row in the measure pass.
fn measured(ctx: &mut MeasureCtx<'_>, row: &mut WidgetPod<dyn Widget>) -> Size {
    let mut length = |axis, cross| {
        let context = LayoutSize::maybe(Axis::cross(axis), cross);
        ctx.compute_length(row, LenDef::MaxContent, context, axis, cross)
    };
    let width = length(Axis::Horizontal, None);
    let height = length(Axis::Vertical, Some(width));
    Size::new(width.get(), height.get())
}

//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).
//! An opened menu: a masonry subwindow with one panel per open level (the menu, then each
//! opened submenu to the right of its row).

use super::model::{LayoutItem, PlatformKind};
use masonry::accesskit::{Node, Role};
use masonry::core::{
    AccessCtx, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
    PointerButton, PointerButtonEvent, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx,
    Subwindow, TextEvent, Widget, WidgetId, WidgetPod,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Point, Rect, Size, Stroke};
use masonry::layout::{LayoutSize, LenReq, Length, SizeDef};
use tracing::{Span, trace_span};

use super::colors::MenuColors;
use super::host::MenuHost;
use super::row::{MenuRow, RowKind};

/// Padding between a panel's border and its rows.
const PANEL_PAD: f64 = 4.;

/// One open level: the rows of a menu or submenu.
struct Panel {
    rows: Vec<WidgetPod<MenuRow>>,
    /// What each row does (the row widgets themselves are not readable during events).
    kinds: Vec<RowKind>,
    /// The row of the previous panel this submenu was opened from.
    opened_from: Option<usize>,
    /// Position and size inside the subwindow, from the last layout.
    rect: Rect,
}

impl Panel {
    fn new(
        items: &[LayoutItem],
        platform: PlatformKind,
        colors: MenuColors,
        opened_from: Option<usize>,
    ) -> Self {
        let rows: Vec<MenuRow> = items
            .iter()
            .filter_map(|item| MenuRow::new(item, platform, colors))
            .collect();
        Self {
            kinds: rows.iter().map(|row| row.kind.clone()).collect(),
            rows: rows
                .into_iter()
                .map(|row| NewWidget::new(row).to_pod())
                .collect(),
            opened_from,
            rect: Rect::ZERO,
        }
    }
}

/// The subwindow of an opened menu.
pub(crate) struct MenuCascade {
    /// The host that opened it; choices and closing go back to it.
    host: WidgetId,
    platform: PlatformKind,
    colors: MenuColors,
    /// The menu bar in window coordinates: clicks there belong to the host.
    bar: Rect,
    panels: Vec<Panel>,
}

impl MenuCascade {
    pub(crate) fn new(
        host: WidgetId,
        items: &[LayoutItem],
        platform: PlatformKind,
        colors: MenuColors,
        bar: Rect,
    ) -> Self {
        Self {
            host,
            platform,
            colors,
            bar,
            panels: vec![Panel::new(items, platform, colors, None)],
        }
    }

    /// The panel and row index of a row widget.
    fn find_row(&self, id: WidgetId) -> Option<(usize, usize)> {
        self.panels.iter().enumerate().find_map(|(p, panel)| {
            panel
                .rows
                .iter()
                .position(|row| row.id() == id)
                .map(|r| (p, r))
        })
    }

    /// Asks the host to close this menu.
    fn close(&self, ctx: &mut EventCtx<'_>) {
        ctx.mutate_later(self.host, |mut host| {
            MenuHost::close_menu(&mut host.downcast::<MenuHost>());
        });
    }

    /// Keeps panels up to `panel` and, if `row` of it is a submenu, opens that submenu.
    fn hover_row(&self, ctx: &mut EventCtx<'_>, panel: usize, row: usize) {
        let self_id = ctx.widget_id();
        let platform = self.platform;
        let colors = self.colors;
        ctx.mutate_later(self_id, move |mut this| {
            let mut this = this.downcast::<Self>();
            let cascade = &mut *this.widget;
            let already_open = cascade
                .panels
                .get(panel + 1)
                .is_some_and(|next| next.opened_from == Some(row));
            if already_open {
                return;
            }
            // Close the deeper levels.
            for closed in cascade.panels.drain(panel + 1..) {
                for row in closed.rows {
                    this.ctx.remove_child(row);
                }
            }
            let items = {
                let mut row_mut = this.ctx.get_mut(&mut this.widget.panels[panel].rows[row]);
                let submenu = match &row_mut.widget.kind {
                    RowKind::Submenu(items) => Some(items.clone()),
                    _ => None,
                };
                row_mut.widget.expanded = submenu.is_some();
                row_mut.ctx.request_paint_only();
                submenu
            };
            // Other rows of this panel are no longer expanded.
            for (index, pod) in this.widget.panels[panel].rows.iter_mut().enumerate() {
                if index != row {
                    let mut other = this.ctx.get_mut(pod);
                    if other.widget.expanded {
                        other.widget.expanded = false;
                        other.ctx.request_paint_only();
                    }
                }
            }
            if let Some(items) = items {
                this.widget
                    .panels
                    .push(Panel::new(&items, platform, colors, Some(row)));
            }
            this.ctx.children_changed();
        });
    }

    /// Whether a point in this subwindow's coordinates lies on one of the panels.
    fn on_panel(&self, local: Point) -> bool {
        self.panels.iter().any(|panel| panel.rect.contains(local))
    }

    /// Measures a panel: (width, height) of its rows plus padding.
    fn panel_size(ctx: &mut MeasureCtx<'_>, panel: &mut Panel) -> (f64, f64) {
        let mut width: f64 = 0.;
        let mut height = 0.;
        for row in &mut panel.rows {
            width = width.max(
                ctx.compute_length(
                    row,
                    LenReq::MaxContent.into(),
                    LayoutSize::NONE,
                    Axis::Horizontal,
                    None,
                )
                .get(),
            );
            height += ctx
                .compute_length(
                    row,
                    LenReq::MaxContent.into(),
                    LayoutSize::NONE,
                    Axis::Vertical,
                    None,
                )
                .get();
        }
        (width + 2. * PANEL_PAD, height + 2. * PANEL_PAD)
    }
}

impl Widget for MenuCascade {
    type Action = NoAction;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        let Some((panel, row)) = self.find_row(ctx.target()) else {
            return;
        };
        match event {
            PointerEvent::Move(..) => self.hover_row(ctx, panel, row),
            PointerEvent::Up(PointerButtonEvent {
                button: None | Some(PointerButton::Primary),
                ..
            }) => {
                if let RowKind::Command { id, enabled: true } = &self.panels[panel].kinds[row] {
                    let id = id.clone();
                    ctx.mutate_later(self.host, move |mut host| {
                        MenuHost::activate(&mut host.downcast::<MenuHost>(), id);
                    });
                }
            }
            _ => {}
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        if let TextEvent::WindowFocusChange(false) = event {
            self.close(ctx);
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for panel in &mut self.panels {
            for row in &mut panel.rows {
                ctx.register_child(row);
            }
        }
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        // Panels sit side by side; each submenu starts at the height of its row.
        let mut x = 0.;
        let mut extent: f64 = 0.;
        let mut y_of_rows: Vec<f64> = Vec::new();
        let mut panel_y = 0.;
        for index in 0..self.panels.len() {
            if let Some(from) = self.panels[index].opened_from {
                panel_y += y_of_rows.get(from).copied().unwrap_or(0.);
            }
            let (w, h) = Self::panel_size(ctx, &mut self.panels[index]);
            y_of_rows.clear();
            let mut y = PANEL_PAD;
            for row in &mut self.panels[index].rows {
                y_of_rows.push(y - PANEL_PAD);
                y += ctx
                    .compute_length(
                        row,
                        LenReq::MaxContent.into(),
                        LayoutSize::NONE,
                        Axis::Vertical,
                        None,
                    )
                    .get();
            }
            extent = match axis {
                Axis::Horizontal => x + w,
                Axis::Vertical => extent.max(panel_y + h),
            };
            x += w;
        }
        Length::px(extent)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let mut x = 0.;
        let mut previous_rows: Vec<f64> = Vec::new();
        let mut panel_y = 0.;
        for panel in &mut self.panels {
            if let Some(from) = panel.opened_from {
                panel_y += previous_rows.get(from).copied().unwrap_or(0.);
            }
            // Row sizes: all rows as wide as the widest one.
            let mut sizes = Vec::with_capacity(panel.rows.len());
            for row in &mut panel.rows {
                sizes.push(ctx.compute_size(row, SizeDef::MAX, size.into()));
            }
            let width = sizes.iter().map(|s| s.width).fold(0., f64::max);
            previous_rows.clear();
            let mut y = PANEL_PAD;
            for (row, row_size) in panel.rows.iter_mut().zip(&sizes) {
                let row_size = Size::new(width, row_size.height);
                ctx.run_layout(row, row_size);
                ctx.place_child(row, Point::new(x + PANEL_PAD, panel_y + y));
                previous_rows.push(y - PANEL_PAD);
                y += row_size.height;
            }
            panel.rect = Rect::new(
                x,
                panel_y,
                x + width + 2. * PANEL_PAD,
                panel_y + y + PANEL_PAD,
            );
            x = panel.rect.x1;
        }
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let background = self.colors.panel;
        let border = self.colors.panel_border;
        for panel in &self.panels {
            painter.fill(panel.rect, background).draw();
            painter
                .stroke(panel.rect.inset(-0.5), &Stroke::new(1.), border)
                .draw();
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Menu
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        self.panels
            .iter()
            .flat_map(|panel| panel.rows.iter().map(WidgetPod::id))
            .collect()
    }

    fn as_subwindow(&mut self) -> Option<&mut dyn Subwindow> {
        Some(self)
    }

    fn make_trace_span(&self, id: WidgetId) -> Span {
        trace_span!("MenuCascade", id = id.trace())
    }
}

impl Subwindow for MenuCascade {
    fn capture_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        let close = match event {
            // A press outside every panel closes the menu, except on the bar: the host
            // handles that (toggling or switching menus).
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                let local = ctx.local_position(state.position);
                let window = local + ctx.to_window(Point::ORIGIN).to_vec2();
                !self.on_panel(local) && !self.bar.contains(window)
            }
            PointerEvent::Cancel(..) => true,
            _ => false,
        };
        if close {
            self.close(ctx);
        }
    }
}

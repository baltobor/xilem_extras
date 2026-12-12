//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).
//! One row of an opened menu: a command, a submenu entry or a separator.

use super::colors::MenuColors;
use super::model::{LayoutItem, PlatformKind};
use masonry::accesskit::{Node, Role, Toggled};
use masonry::core::{
    AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx, PropertiesRef,
    RegisterCtx, Update, UpdateCtx, Widget, WidgetId, WidgetPod,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Line, Point, Rect, Size, Stroke};
use masonry::layout::{LayoutSize, LenReq, Length, SizeDef};
use masonry::properties::ContentColor;
use masonry::widgets::Label;
use tracing::{Span, trace_span};

/// Horizontal padding inside a row.
const PAD_X: f64 = 10.;
/// Vertical padding inside a row.
const PAD_Y: f64 = 4.;
/// Width of the check-mark column.
const CHECK_WIDTH: f64 = 18.;
/// Space between the title and the shortcut column.
const GAP: f64 = 28.;
/// Height of a separator row.
const SEPARATOR_HEIGHT: f64 = 9.;

/// What a row does when chosen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RowKind {
    /// Emits the command id.
    Command { id: String, enabled: bool },
    /// Opens a submenu with these items.
    Submenu(Vec<LayoutItem>),
    /// A line between groups.
    Separator,
}

/// A row of a menu panel.
pub(crate) struct MenuRow {
    pub(crate) kind: RowKind,
    checked: Option<bool>,
    /// The submenu of this row is open.
    pub(crate) expanded: bool,
    colors: MenuColors,
    /// Check mark, title and the right column (shortcut or submenu arrow).
    labels: Option<[WidgetPod<Label>; 3]>,
}

impl MenuRow {
    /// The row for one layout item. Always `Some` here; kept as `Option` so items a
    /// drawn menu cannot show (native-only roles) can be skipped later.
    pub(crate) fn new(
        item: &LayoutItem,
        platform: PlatformKind,
        colors: MenuColors,
    ) -> Option<Self> {
        let (kind, checked, title, right) = match item {
            LayoutItem::Command {
                id,
                title,
                shortcut,
                enabled,
                checked,
            } => (
                RowKind::Command {
                    id: id.clone(),
                    enabled: *enabled,
                },
                *checked,
                title.clone(),
                shortcut.map(|s| s.display(platform)).unwrap_or_default(),
            ),
            LayoutItem::Submenu { title, items } => (
                RowKind::Submenu(items.clone()),
                None,
                title.clone(),
                "›".to_string(),
            ),
            LayoutItem::Separator => {
                return Some(Self {
                    kind: RowKind::Separator,
                    checked: None,
                    expanded: false,
                    colors,
                    labels: None,
                });
            }
        };
        let enabled = !matches!(kind, RowKind::Command { enabled: false, .. });
        let check = if checked == Some(true) { "✓" } else { "" };
        let label = |text: String| {
            let color = if enabled {
                colors.text
            } else {
                colors.text_disabled
            };
            NewWidget::new(Label::new(text))
                .with_props(ContentColor::new(color))
                .to_pod()
        };
        Some(Self {
            kind,
            checked,
            expanded: false,
            colors,
            labels: Some([label(check.to_string()), label(title), label(right)]),
        })
    }

    /// The row reacts to the pointer (separators and disabled commands don't).
    pub(crate) fn is_enabled(&self) -> bool {
        !matches!(
            self.kind,
            RowKind::Separator | RowKind::Command { enabled: false, .. }
        )
    }

    fn label_size(ctx: &mut MeasureCtx<'_>, label: &mut WidgetPod<Label>, axis: Axis) -> f64 {
        ctx.compute_length(
            label,
            LenReq::MaxContent.into(),
            LayoutSize::NONE,
            axis,
            None,
        )
        .get()
    }
}

impl Widget for MenuRow {
    type Action = NoAction;

    fn update(
        &mut self,
        ctx: &mut UpdateCtx<'_>,
        _props: &mut masonry::core::PropertiesMut<'_>,
        event: &Update,
    ) {
        if let Update::HoveredChanged(_) = event {
            ctx.request_paint_only();
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        if let Some(labels) = &mut self.labels {
            for label in labels {
                ctx.register_child(label);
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
        let Some([_, title, right]) = &mut self.labels else {
            return match axis {
                Axis::Horizontal => Length::ZERO,
                Axis::Vertical => Length::px(SEPARATOR_HEIGHT),
            };
        };
        let length = match axis {
            Axis::Horizontal => {
                let title = Self::label_size(ctx, title, axis);
                let right = Self::label_size(ctx, right, axis);
                PAD_X + CHECK_WIDTH + title + if right > 0. { GAP + right } else { 0. } + PAD_X
            }
            Axis::Vertical => Self::label_size(ctx, title, axis) + 2. * PAD_Y,
        };
        Length::px(length)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let Some([check, title, right]) = &mut self.labels else {
            return;
        };
        let place = |ctx: &mut LayoutCtx<'_>, label: &mut WidgetPod<Label>, x: Option<f64>| {
            let label_size = ctx.compute_size(label, SizeDef::MAX, size.into());
            ctx.run_layout(label, label_size);
            // `None` aligns the label to the right edge.
            let x = x.unwrap_or(size.width - PAD_X - label_size.width);
            ctx.place_child(label, Point::new(x, (size.height - label_size.height) / 2.));
        };
        place(ctx, check, Some(PAD_X));
        place(ctx, title, Some(PAD_X + CHECK_WIDTH));
        place(ctx, right, None);
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let size = ctx.content_box().size();
        if self.kind == RowKind::Separator {
            let y = (size.height / 2.).round() + 0.5;
            let color = self.colors.separator;
            painter
                .stroke(
                    Line::new((PAD_X, y), (size.width - PAD_X, y)),
                    &Stroke::new(1.),
                    color,
                )
                .draw();
            return;
        }
        if self.is_enabled() && (ctx.is_hovered() || self.expanded) {
            let color = self.colors.row_hover;
            painter
                .fill(
                    Rect::from_origin_size(Point::ORIGIN, size).inset(-2.),
                    color,
                )
                .draw();
        }
    }

    fn accessibility_role(&self) -> Role {
        match (&self.kind, self.checked) {
            (RowKind::Separator, _) => Role::Splitter,
            (_, Some(_)) => Role::MenuItemCheckBox,
            _ => Role::MenuItem,
        }
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if let Some(checked) = self.checked {
            node.set_toggled(if checked {
                Toggled::True
            } else {
                Toggled::False
            });
        }
        if !self.is_enabled() {
            node.set_disabled();
        }
        if matches!(self.kind, RowKind::Submenu(_)) {
            node.set_expanded(self.expanded);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        self.labels.iter().flatten().map(WidgetPod::id).collect()
    }

    fn make_trace_span(&self, id: WidgetId) -> Span {
        trace_span!("MenuRow", id = id.trace())
    }
}

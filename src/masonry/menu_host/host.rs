//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).
//! The window root: menu bar on top, application content below.

use super::model::{LayoutMenu, MenuLayout, PlatformKind};
use masonry::accesskit::{Node, Role};
use masonry::core::keyboard::{Key, NamedKey};
use masonry::core::{
    AccessCtx, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PointerButton,
    PointerButtonEvent, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, SubwindowId,
    SubwindowType, TextEvent, Widget, WidgetId, WidgetMut, WidgetPod,
};
use masonry::imaging::Painter;
use masonry::kurbo::{Axis, Line, Point, Rect, Size, Stroke, Vec2};
use masonry::layout::{LayoutSize, LenReq, Length, SizeDef};
use masonry::properties::ContentColor;
use masonry::widgets::Label;
use tracing::{Span, trace_span};

use super::cascade::MenuCascade;
use super::colors::MenuColors;
use super::shortcut::{command_for, shortcut_of};

/// Horizontal padding around a menu title.
const TITLE_PAD_X: f64 = 10.;
/// Vertical padding of the bar.
const BAR_PAD_Y: f64 = 4.;

/// The action of a [`MenuHost`]: a command was chosen, by click or shortcut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuCommand(pub String);

/// The root widget of a window with a drawn menu: the bar on top, the content below.
///
/// The bar takes its height from its titles and the content gets the rest of the window,
/// so the content is laid out as if the bar did not exist. Opened menus are subwindows above
/// the content. Key presses the content does not handle reach the host and are matched
/// against the commands' shortcuts.
pub struct MenuHost {
    layout: MenuLayout,
    platform: PlatformKind,
    colors: MenuColors,
    titles: Vec<WidgetPod<Label>>,
    content: WidgetPod<dyn Widget>,
    /// Title rectangles from the last layout, in the host's coordinates.
    title_rects: Vec<Rect>,
    bar_height: f64,
    /// The open menu: its index and the subwindow showing it.
    open: Option<(usize, SubwindowId)>,
    /// The title under the pointer.
    hovered: Option<usize>,
}

impl std::fmt::Debug for MenuHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MenuHost")
            .field("menus", &self.layout.menus.len())
            .field("open", &self.open)
            .finish_non_exhaustive()
    }
}

fn titles_of(layout: &MenuLayout, colors: MenuColors) -> Vec<WidgetPod<Label>> {
    layout
        .menus
        .iter()
        .map(|menu: &LayoutMenu| {
            NewWidget::new(Label::new(menu.title.clone()))
                .with_props(ContentColor::new(colors.text))
                .to_pod()
        })
        .collect()
}

impl MenuHost {
    /// A host showing `layout` above `content`.
    pub fn new(layout: MenuLayout, content: NewWidget<impl Widget + ?Sized>) -> Self {
        Self {
            titles: titles_of(&layout, MenuColors::default()),
            layout,
            platform: PlatformKind::current(),
            colors: MenuColors::default(),
            content: content.erased().to_pod(),
            title_rects: Vec::new(),
            bar_height: 0.,
            open: None,
            hovered: None,
        }
    }

    /// Paints with `colors` instead of the default dark palette.
    pub fn with_colors(mut self, colors: MenuColors) -> Self {
        self.titles = titles_of(&self.layout, colors);
        self.colors = colors;
        self
    }

    /// Switches the palette, e.g. when the application changes between light and dark
    /// mode. An open menu is closed; the next one opens in the new colours.
    pub fn set_colors(this: &mut WidgetMut<'_, Self>, colors: MenuColors) {
        if this.widget.colors == colors {
            return;
        }
        Self::close_menu(this);
        this.widget.colors = colors;
        for index in 0..this.widget.titles.len() {
            let mut title = this.ctx.get_mut(&mut this.widget.titles[index]);
            title.insert_prop(ContentColor::new(colors.text));
        }
        this.ctx.request_paint_only();
    }

    /// The application content.
    pub fn content_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.content)
    }

    /// Shows a new menu layout. An unchanged layout does nothing; a changed one closes an
    /// open menu (its items may be gone).
    pub fn set_layout(this: &mut WidgetMut<'_, Self>, layout: MenuLayout) {
        if this.widget.layout == layout {
            return;
        }
        Self::close_menu(this);
        let titles_changed = this.widget.layout.menus.len() != layout.menus.len()
            || this
                .widget
                .layout
                .menus
                .iter()
                .zip(&layout.menus)
                .any(|(a, b)| a.title != b.title);
        this.widget.layout = layout;
        if titles_changed {
            for title in std::mem::take(&mut this.widget.titles) {
                this.ctx.remove_child(title);
            }
            this.widget.titles = titles_of(&this.widget.layout, this.widget.colors);
            this.ctx.children_changed();
        }
    }

    /// Closes the open menu, if any.
    pub(crate) fn close_menu(this: &mut WidgetMut<'_, Self>) {
        if let Some((_, subwindow)) = this.widget.open.take() {
            this.ctx.remove_subwindow(subwindow);
            this.ctx.request_paint_only();
        }
    }

    /// A command was chosen in an open menu.
    pub(crate) fn activate(this: &mut WidgetMut<'_, Self>, id: String) {
        Self::close_menu(this);
        this.ctx.submit_action::<MenuCommand>(MenuCommand(id));
    }

    fn title_at(&self, local: Point) -> Option<usize> {
        if local.y > self.bar_height {
            return None;
        }
        self.title_rects.iter().position(|r| r.contains(local))
    }

    fn open_menu(&mut self, ctx: &mut EventCtx<'_>, index: usize) {
        if let Some((_, subwindow)) = self.open.take() {
            ctx.remove_subwindow(subwindow);
        }
        let Some(menu) = self.layout.menus.get(index) else {
            return;
        };
        let title = self.title_rects[index];
        let bar = Rect::from_origin_size(
            ctx.to_window(Point::ORIGIN),
            Size::new(ctx.border_box().width(), self.bar_height),
        );
        let cascade = MenuCascade::new(
            ctx.widget_id(),
            &menu.items,
            self.platform,
            self.colors,
            bar,
        );
        let subwindow = ctx.create_subwindow(
            SubwindowType::Other,
            NewWidget::new(cascade),
            ctx.to_window(title.origin()) + Vec2::new(0., self.bar_height - title.y0),
        );
        self.open = Some((index, subwindow));
        ctx.request_paint_only();
    }

    fn close(&mut self, ctx: &mut EventCtx<'_>) {
        if let Some((_, subwindow)) = self.open.take() {
            ctx.remove_subwindow(subwindow);
            ctx.request_paint_only();
        }
    }
}

impl Widget for MenuHost {
    type Action = MenuCommand;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Move(update) => {
                let title = self.title_at(ctx.local_position(update.current.position));
                if title != self.hovered {
                    self.hovered = title;
                    ctx.request_paint_only();
                }
                // With a menu open, moving over another title switches to its menu.
                if let (Some(title), Some((open, _))) = (title, self.open)
                    && title != open
                {
                    self.open_menu(ctx, title);
                }
            }
            PointerEvent::Down(PointerButtonEvent {
                button: None | Some(PointerButton::Primary),
                state,
                ..
            }) => {
                if let Some(title) = self.title_at(ctx.local_position(state.position)) {
                    match self.open {
                        Some((open, _)) if open == title => self.close(ctx),
                        _ => self.open_menu(ctx, title),
                    }
                    ctx.set_handled();
                }
            }
            PointerEvent::Leave(..) if self.hovered.take().is_some() => {
                ctx.request_paint_only();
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
        let TextEvent::Keyboard(key) = event else {
            return;
        };
        if !key.state.is_down() {
            return;
        }
        if key.key == Key::Named(NamedKey::Escape) && self.open.is_some() {
            self.close(ctx);
            ctx.set_handled();
            return;
        }
        if let Some(pressed) = shortcut_of(key, self.platform)
            && let Some(id) = command_for(&self.layout, pressed)
        {
            self.close(ctx);
            ctx.submit_action::<MenuCommand>(MenuCommand(id));
            ctx.set_handled();
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for title in &mut self.titles {
            ctx.register_child(title);
        }
        ctx.register_child(&mut self.content);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let content = ctx
            .compute_length(
                &mut self.content,
                len_req.into(),
                LayoutSize::maybe(axis.cross(), cross_length),
                axis,
                cross_length,
            )
            .get();
        let mut bar_height: f64 = 0.;
        let mut bar_width = 0.;
        for title in &mut self.titles {
            bar_height = bar_height.max(
                ctx.compute_length(
                    title,
                    LenReq::MaxContent.into(),
                    LayoutSize::NONE,
                    Axis::Vertical,
                    None,
                )
                .get(),
            );
            bar_width += ctx
                .compute_length(
                    title,
                    LenReq::MaxContent.into(),
                    LayoutSize::NONE,
                    Axis::Horizontal,
                    None,
                )
                .get()
                + 2. * TITLE_PAD_X;
        }
        let length = match axis {
            Axis::Horizontal => content.max(bar_width),
            Axis::Vertical => content + bar_height + 2. * BAR_PAD_Y,
        };
        Length::px(length)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        // The bar: titles left to right.
        let mut sizes = Vec::with_capacity(self.titles.len());
        for title in &mut self.titles {
            sizes.push(ctx.compute_size(title, SizeDef::MAX, size.into()));
        }
        let text_height = sizes.iter().map(|s| s.height).fold(0., f64::max);
        self.bar_height = if self.titles.is_empty() {
            0.
        } else {
            text_height + 2. * BAR_PAD_Y
        };
        self.title_rects.clear();
        let mut x = 0.;
        for (title, title_size) in self.titles.iter_mut().zip(&sizes) {
            ctx.run_layout(title, *title_size);
            ctx.place_child(
                title,
                Point::new(x + TITLE_PAD_X, (self.bar_height - title_size.height) / 2.),
            );
            let width = title_size.width + 2. * TITLE_PAD_X;
            self.title_rects
                .push(Rect::new(x, 0., x + width, self.bar_height));
            x += width;
        }
        // The content: everything below the bar.
        let content_size = Size::new(size.width, (size.height - self.bar_height).max(0.));
        ctx.run_layout(&mut self.content, content_size);
        ctx.place_child(&mut self.content, Point::new(0., self.bar_height));
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        if self.titles.is_empty() {
            return;
        }
        let width = ctx.content_box().size().width;
        let bar = Rect::new(0., 0., width, self.bar_height);
        painter.fill(bar, self.colors.bar).draw();
        let highlighted = self.open.map(|(index, _)| index).or(self.hovered);
        if let Some(rect) = highlighted.and_then(|index| self.title_rects.get(index)) {
            let color = if self.open.is_some() {
                self.colors.bar_open
            } else {
                self.colors.bar_hover
            };
            painter.fill(*rect, color).draw();
        }
        let y = self.bar_height - 0.5;
        painter
            .stroke(
                Line::new((0., y), (width, y)),
                &Stroke::new(1.),
                self.colors.bar_line,
            )
            .draw();
    }

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        self.titles
            .iter()
            .map(WidgetPod::id)
            .chain(std::iter::once(self.content.id()))
            .collect()
    }

    fn make_trace_span(&self, id: WidgetId) -> Span {
        trace_span!("MenuHost", id = id.trace())
    }
}

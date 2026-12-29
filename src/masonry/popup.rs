//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Keeps the subwindow of a menu inside the window.

use xilem::masonry::core::{LayoutCtx, MeasureCtx};
use xilem::masonry::kurbo::{Axis, Point, Size};

/// The menus paint their frame this far outside of their box, and some air.
const MARGIN: f64 = 8.0;

/// Where a menu wants to open, and where it is.
pub(crate) struct Popup {
    wanted: Point,
    /// Left edge of the menu this one belongs to: without space on the right
    /// it opens on the left of that, not on top of it.
    parent_left: Option<f64>,
    placed: Point,
    window: Size,
}

impl Popup {
    /// `wanted` is the position the subwindow is created at.
    pub(crate) fn new(wanted: Point) -> Self {
        Self {
            wanted,
            parent_left: None,
            placed: wanted,
            window: Size::ZERO,
        }
    }

    pub(crate) fn beside(mut self, parent_left: f64) -> Self {
        self.parent_left = Some(parent_left);
        self
    }

    /// To be called in `measure`: masonry passes the window as context size.
    pub(crate) fn measure(&mut self, ctx: &mut MeasureCtx<'_>) {
        let window = ctx.context_size();
        if let (Some(w), Some(h)) = (
            window.length(Axis::Horizontal),
            window.length(Axis::Vertical),
        ) {
            self.window = Size::new(w.get(), h.get());
        }
    }

    /// To be called in `layout`: moves the subwindow if it has to.
    pub(crate) fn layout(&mut self, ctx: &mut LayoutCtx<'_>, size: Size) {
        let at = fit(self.wanted, size, self.window, self.parent_left);
        if at != self.placed
            && let Some(id) = ctx.subwindow_id()
        {
            self.placed = at;
            ctx.reposition_subwindow(id, at);
        }
    }
}

fn fit(wanted: Point, size: Size, window: Size, parent_left: Option<f64>) -> Point {
    if window.is_zero_area() {
        return wanted;
    }
    // Only what leaves the window moves; the start stays visible in any case.
    let shift = |at: f64, len: f64, end: f64| {
        if at + len + MARGIN <= end {
            at
        } else {
            (end - len - MARGIN).max(MARGIN).min(at)
        }
    };
    let mut x = shift(wanted.x, size.width, window.width);
    if x != wanted.x
        && let Some(left) = parent_left.map(|l| l - MARGIN - size.width)
        && left >= MARGIN
    {
        x = left;
    }
    Point::new(x, shift(wanted.y, size.height, window.height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::masonry::context_menu::ContextMenuWidget;
    use crate::masonry::menu_button::{MenuButton, MenuItemData};
    use masonry::core::{NewWidget, PointerButton, Widget};
    use masonry::kurbo::Rect;
    use masonry::layout::Length;
    use masonry::testing::TestHarness;
    use masonry::theme::default_property_set;
    use masonry::widgets::{Align, SizedBox};

    const WINDOW: Size = Size::new(400., 300.);

    #[test]
    fn a_menu_with_space_stays_where_it_is() {
        let at = Point::new(3., 20.);
        assert_eq!(fit(at, Size::new(100., 100.), WINDOW, None), at);
        assert_eq!(fit(at, Size::new(100., 100.), Size::ZERO, None), at);
    }

    #[test]
    fn a_menu_moves_away_from_the_edges() {
        let size = Size::new(100., 100.);
        let at = fit(Point::new(390., 290.), size, WINDOW, None);
        assert_eq!(at, Point::new(292., 192.));
        // too big for the window: the first entries stay visible
        let at = fit(Point::new(50., 50.), Size::new(900., 900.), WINDOW, None);
        assert_eq!(at, Point::new(MARGIN, MARGIN));
    }

    #[test]
    fn a_submenu_changes_the_side() {
        let size = Size::new(100., 50.);
        let at = Point::new(350., 40.);
        assert_eq!(fit(at, size, WINDOW, Some(200.)).x, 92.);
        // no space on the left either
        assert_eq!(fit(at, size, WINDOW, Some(60.)).x, 292.);
    }

    fn action(label: &str) -> MenuItemData {
        MenuItemData::Action {
            label: label.into(),
            checked: None,
        }
    }

    fn harness<W: Widget>(root: W) -> TestHarness<W> {
        TestHarness::create_with_size(default_property_set(), NewWidget::new(root), (400, 300))
    }

    fn subwindow<W: Widget>(harness: &mut TestHarness<W>, index: usize) -> Rect {
        let root = harness.render_root().get_subwindow_root(index);
        root.ctx().bounding_box()
    }

    fn click<W: Widget>(harness: &mut TestHarness<W>, pos: Point, button: PointerButton) {
        harness.mouse_move(pos);
        harness.mouse_button_press(Some(button));
        harness.mouse_button_release(Some(button));
    }

    fn inside(rect: Rect) -> bool {
        WINDOW.to_rect().intersect(rect) == rect
    }

    #[test]
    fn menu_and_submenu_open_inside_the_window() {
        let child = NewWidget::new(SizedBox::empty().size(Length::px(20.), Length::px(20.)));
        let long = "An entry that needs some space";
        let items = vec![
            action(long),
            MenuItemData::Submenu {
                label: "More".into(),
                children: vec![action("First"), action("Second")],
            },
        ];
        let button = NewWidget::new(MenuButton::new_with_data(child, items));
        // a button at the right edge
        let mut harness = harness(Align::right(button));
        click(&mut harness, Point::new(390., 150.), PointerButton::Primary);
        let menu = subwindow(&mut harness, 1);
        assert!(inside(menu), "the menu is at {menu:?}");

        // the last entry opens its submenu, on the left
        harness.mouse_move(Point::new(menu.center().x, menu.y1 - 10.));
        let submenu = subwindow(&mut harness, 2);
        assert!(inside(submenu), "the submenu is at {submenu:?}");
        assert!(submenu.x1 <= menu.x0, "{submenu:?} covers {menu:?}");
    }

    #[test]
    fn a_context_menu_opens_inside_the_window() {
        let child = NewWidget::new(SizedBox::empty().size(Length::px(400.), Length::px(300.)));
        let items = vec!["Rename".into(), "Duplicate".into(), "Delete".into()];
        let mut harness = harness(ContextMenuWidget::new(child, items));
        click(
            &mut harness,
            Point::new(395., 295.),
            PointerButton::Secondary,
        );
        let menu = subwindow(&mut harness, 1);
        assert!(inside(menu), "the menu is at {menu:?}");
    }
}

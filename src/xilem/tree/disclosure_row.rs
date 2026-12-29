//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! [`DisclosureRow`] — the SwiftUI-style row primitive: indent + chevron + content.
//!
//! The chevron is the only thing that toggles expansion (matches SwiftUI's
//! `DisclosureGroup` default and the user's "chevron-only toggle" requirement).
//! Whatever clicks the caller wants on the row body (select, double-click,
//! context menu) are wired via the `content` view's own handlers.
//!
//! This is pure xilem composition — no masonry widget, no type erasure.

// TODO: Does it make sense to add this in the masonry layer as well?
// TODO: Else developers who want create their GUI entirely in masonry
// TODO: would be locked out.

use masonry::layout::{AsUnit, Length};
use masonry::properties::Padding;
use xilem::AnyWidgetView;
use xilem::masonry::peniko::Color;
use xilem::style::Style;
use xilem::views::{CrossAxisAlignment, FlexExt, flex_row, label, sized_box};

use crate::xilem::components::{disclosure, row_button};

/// One unit of indentation per depth level, in pixels. Sized so each
/// level shifts a child's chevron clear of the parent's icon column —
/// chevron glyph + 4px gap is roughly 16px, so 20px gives a clearly
/// visible nesting step rather than children rendering under the
/// parent's icon.
pub const DEFAULT_INDENT_PER_DEPTH: f64 = 20.0;

/// Default fixed width of the chevron column, in pixels. Both branches
/// (expandable: chevron + row_button; leaf: transparent placeholder) are
/// wrapped in a `sized_box` of this width so a leaf at depth N aligns
/// horizontally with an expandable sibling at the same depth. Override
/// per row with [`DisclosureRow::chevron_col_width`].
pub const DEFAULT_CHEVRON_COL_WIDTH: f64 = 16.0;

/// A row with optional chevron + content, indented by depth.
///
/// ```ignore
/// DisclosureRow {
///     depth: 1,
///     is_expandable: true,
///     is_expanded,
///     ..DisclosureRow::default()
/// }
/// .build(content, |state: &mut AppState| state.toggle())
/// ```
#[derive(Debug, Clone, Copy)]
pub struct DisclosureRow {
    /// How many levels the row is nested; scales the left padding.
    pub depth: usize,
    /// With `true`, a chevron toggles the row. With `false`, its column stays empty, so leaf
    /// rows align with their expandable siblings.
    pub is_expandable: bool,
    /// Whether the chevron points down.
    pub is_expanded: bool,
    /// Left padding per level, in logical pixels.
    pub indent: f64,
    /// Width of the chevron column, taken with and without a chevron.
    pub chevron_col_width: f64,
    /// Colour of the chevron.
    pub chevron_color: Color,
    /// Painted behind chevron column and content; transparent for none. To span the full
    /// width of a panel, its `flex_col` must use [`CrossAxisAlignment::Stretch`]; otherwise
    /// the row is only as wide as its content.
    pub background: Color,
}

impl Default for DisclosureRow {
    fn default() -> Self {
        Self {
            depth: 0,
            is_expandable: false,
            is_expanded: false,
            indent: DEFAULT_INDENT_PER_DEPTH,
            chevron_col_width: DEFAULT_CHEVRON_COL_WIDTH,
            chevron_color: Color::WHITE,
            background: Color::TRANSPARENT,
        }
    }
}

impl DisclosureRow {
    /// The row around `content`. Only a click on the chevron calls `on_toggle`; clicks on
    /// the content are its own.
    ///
    /// Returns a boxed view, so rows with different content fit into one `Vec`.
    pub fn build<State: 'static>(
        self,
        content: Box<AnyWidgetView<State, ()>>,
        on_toggle: impl Fn(&mut State) + Send + Sync + 'static,
    ) -> Box<AnyWidgetView<State, ()>> {
        // The content takes the rest of the row, so its clicks reach as far
        // as the row's hover and selection are painted (HighlightFill::Row).
        let row = flex_row((self.chevron_column(on_toggle), content.flex(1.0)))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(4.px())
            .padding(Padding {
                top: Length::px(2.0),
                bottom: Length::px(2.0),
                left: Length::px(self.depth as f64 * self.indent),
                right: Length::px(4.0),
            });
        if self.background == Color::TRANSPARENT {
            Box::new(row)
        } else {
            Box::new(row.background_color(self.background))
        }
    }

    fn chevron_column<State: 'static>(
        self,
        on_toggle: impl Fn(&mut State) + Send + Sync + 'static,
    ) -> Box<AnyWidgetView<State, ()>> {
        let width = self.chevron_col_width.px();
        if !self.is_expandable {
            return Box::new(sized_box(label("")).width(width));
        }
        let chevron = disclosure(self.is_expanded)
            .color(self.chevron_color)
            .build();
        Box::new(sized_box(row_button(chevron, on_toggle)).width(width))
    }
}

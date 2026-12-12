//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

use std::f64::consts::FRAC_PI_2;

use xilem::masonry::imaging::Painter;
use xilem::masonry::kurbo::{Affine, BezPath, Stroke};
use xilem::masonry::layout::AsUnit;
use xilem::masonry::peniko::Color;
use xilem::masonry::properties::Dimensions;
use xilem::style::Style as _;
use xilem::view::{canvas, sized_box};
use xilem::{AnyWidgetView, WidgetView};

/// Default icon size, matching `xilem_material_icons::ICON_SIZE_SM` (the
/// size this component used before switching to a vector chevron).
const DEFAULT_SIZE: f32 = 16.0;

/// A disclosure indicator (chevron) for expand/collapse.
///
/// Renders as a right-pointing chevron when collapsed, and the same
/// chevron rotated 90° (pointing down) when expanded — a single vector
/// path drawn directly, not a glyph from an icon font. That avoids the
/// expand/collapse arrow depending on a font's outlines being loaded.
///
/// # Overlap with mainline
///
/// This chevron may duplicate the one in masonry: `masonry::widgets::DisclosureButton` draws
/// nearly the same arrow. The tree needs more than that widget offers today:
///
/// - the app decides whether a row is open; `DisclosureButton` flips itself on a click and
///   submits no action, so the tree would never learn about it,
/// - a Xilem view, with size and colour set by the caller.
///
/// To be negotiated if this becomes a pull request to mainline: once `DisclosureButton` reports
/// its clicks and has a view, this one can go.
#[derive(Debug, Clone)]
pub struct Disclosure {
    is_expanded: bool,
    size: f32,
    color: Option<Color>,
}

impl Disclosure {
    /// Creates a new disclosure indicator.
    pub fn new(is_expanded: bool) -> Self {
        Self {
            is_expanded,
            size: DEFAULT_SIZE,
            color: None,
        }
    }

    /// Sets the icon size.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Sets the icon color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Returns whether this disclosure is expanded.
    pub fn is_expanded(&self) -> bool {
        self.is_expanded
    }

    /// Returns the chevron's rotation for the current state: 0° pointing
    /// right (collapsed), 90° pointing down (expanded).
    pub fn rotation_degrees(&self) -> f64 {
        if self.is_expanded { 90.0 } else { 0.0 }
    }

    /// Returns the configured size.
    pub fn icon_size(&self) -> f32 {
        self.size
    }

    /// Returns the configured color, if any.
    pub fn icon_color(&self) -> Option<Color> {
        self.color
    }

    /// Builds the disclosure as a xilem view.
    pub fn build<State: 'static, Action: 'static>(self) -> Box<AnyWidgetView<State, Action>> {
        let color = self.color.unwrap_or(Color::WHITE);
        let (size, is_expanded) = (f64::from(self.size), self.is_expanded);
        // Mainline's `svg` draws a bitmap that blurs on high-density screens; strokes stay sharp.
        let arrow = canvas(move |_: &mut State, _, scene, area| {
            let mut path = BezPath::new();
            path.move_to((-0.125 * size, -0.25 * size));
            path.line_to((0.125 * size, 0.0));
            path.line_to((-0.125 * size, 0.25 * size));
            let turn = Affine::rotate(if is_expanded { FRAC_PI_2 } else { 0.0 });
            Painter::new(scene)
                .stroke(path, &Stroke::new(size / 12.0), color)
                .transform(turn.then_translate((area / 2.0).to_vec2()))
                .draw();
        });
        sized_box(arrow)
            .dims(Dimensions::fixed(size.px(), size.px()))
            .boxed()
    }
}

/// Creates a disclosure indicator.
///
/// # Arguments
///
/// * `is_expanded` - Whether the disclosure shows as expanded (down chevron)
///   or collapsed (right chevron).
pub fn disclosure(is_expanded: bool) -> Disclosure {
    Disclosure::new(is_expanded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disclosure_expanded() {
        let d = disclosure(true);
        assert!(d.is_expanded());
    }

    #[test]
    fn disclosure_collapsed() {
        let d = disclosure(false);
        assert!(!d.is_expanded());
    }

    #[test]
    fn disclosure_default_size() {
        let d = disclosure(false);
        assert_eq!(d.size, DEFAULT_SIZE);
    }

    #[test]
    fn disclosure_custom_size() {
        let d = disclosure(false).size(24.0);
        assert_eq!(d.size, 24.0);
    }

    #[test]
    fn disclosure_color() {
        let red = Color::from_rgb8(255, 0, 0);
        let d = disclosure(false).color(red);
        assert!(d.color.is_some());
    }

    #[test]
    fn disclosure_rotation_matches_expanded_state() {
        assert_eq!(disclosure(false).rotation_degrees(), 0.0);
        assert_eq!(disclosure(true).rotation_degrees(), 90.0);
    }

    #[test]
    fn disclosure_chaining() {
        let blue = Color::from_rgb8(0, 0, 255);
        let d = disclosure(true).size(20.0).color(blue);
        assert!(d.is_expanded());
        assert_eq!(d.size, 20.0);
        assert!(d.color.is_some());
    }
}

//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Small icons that stay sharp on high-density (Retina) displays.
//!
//! # Why not mainline's `svg`
//!
//! Mainline's `svg` view renders the picture into a bitmap with one pixel per *logical* pixel
//! and ignores the scale factor of the window. On a display with scale factor 2, as on every
//! current Mac, that bitmap is enlarged, and a 13 px icon gets visibly blurry.
//!
//! So these icons are drawn with `canvas`, also from mainline. It records the shapes and
//! leaves the pixels to the renderer, which knows the real resolution. Once `svg` respects
//! the scale factor, it can take over.

use xilem::WidgetView;
use xilem::masonry::imaging::record::Scene;
use xilem::masonry::layout::AsUnit;
use xilem::masonry::properties::Dimensions;
use xilem::style::Style as _;
use xilem::views::{canvas, sized_box};

/// An icon of `width` x `height` logical pixels, drawn by `draw` with the origin at its top
/// left corner.
pub fn vector_icon<State: 'static, Action: 'static>(
    width: f64,
    height: f64,
    draw: impl Fn(&mut Scene) + Send + Sync + 'static,
) -> impl WidgetView<State, Action> {
    // A canvas takes all the space it gets, so the size has to be fixed around it.
    sized_box(canvas(move |_: &mut State, _, scene, _| draw(scene)))
        .dims(Dimensions::fixed(width.px(), height.px()))
}

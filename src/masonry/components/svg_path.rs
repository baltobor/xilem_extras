//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Single-path icons as SVG trees for mainline's `svg` view and `Svg` widget.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use usvg::{Options, Tree};
use xilem::masonry::peniko::Color;

/// How many different icons (shape, height, colour, rotation) are remembered.
const MAX_REMEMBERED: usize = 256;

/// What makes two icons the same: path, height, colour.
type Key = (&'static str, u64, u32);

static TREES: LazyLock<Mutex<HashMap<Key, Arc<Tree>>>> = LazyLock::new(Mutex::default);

/// One filled path with its view box.
pub(crate) struct SvgPath {
    pub(crate) data: &'static str,
    pub(crate) view_box: (f64, f64),
}

impl SvgPath {
    /// The icon at `height` logical pixels, as wide as its view box asks for.
    ///
    /// The same request returns the same [`Arc`]: mainline's `svg` compares by pointer and
    /// draws the icon again for every new one.
    pub(crate) fn tree(&self, height: f64, color: Color) -> Arc<Tree> {
        let rgba = color.to_rgba8();
        let key = (self.data, height.to_bits(), rgba.to_u32());
        let mut trees = TREES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(tree) = trees.get(&key) {
            return tree.clone();
        }
        if trees.len() >= MAX_REMEMBERED {
            trees.clear();
        }

        let (w, h) = self.view_box;
        let xml = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{height}" viewBox="0 0 {w} {h}"><path fill="rgb({},{},{})" fill-opacity="{}" d="{}"/></svg>"#,
            height * w / h,
            rgba.r,
            rgba.g,
            rgba.b,
            f64::from(rgba.a) / 255.0,
            self.data,
        );
        let tree = Arc::new(
            Tree::from_str(&xml, &Options::default()).expect("icon height must be positive"),
        );
        trees.insert(key, tree.clone());
        tree
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICON: SvgPath = SvgPath {
        data: "M0 0H20V10H0z",
        view_box: (20.0, 10.0),
    };

    #[test]
    fn the_height_sets_the_size() {
        let size = ICON.tree(13.0, Color::WHITE).size();
        assert_eq!((size.width(), size.height()), (26.0, 13.0));
    }

    #[test]
    fn the_same_icon_is_parsed_once() {
        let first = ICON.tree(14.0, Color::WHITE);
        assert!(Arc::ptr_eq(&first, &ICON.tree(14.0, Color::WHITE)));
        assert!(!Arc::ptr_eq(&first, &ICON.tree(14.0, Color::BLACK)));
    }
}

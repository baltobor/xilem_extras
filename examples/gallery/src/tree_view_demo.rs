//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Tree view demo using the canonical `tree_view` API.
//!
//! Demonstrates: chevron-only toggle, keyboard navigation (arrow keys, space,
//! enter, F2), per-node icons via the Material Icons font, single selection.
//! Wrapped in a `portal` for scrolling.

use masonry::layout::{AsUnit, Length};
use xilem::masonry::peniko::Color;
use xilem::masonry::properties::ObjectFit;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, FlexExt, flex_col, label, svg};
use xilem::{AnyWidgetView, WidgetView};
use xilem_extras::xilem::components::{ferris_svg, rust_gear_svg};
use xilem_extras::xilem::menu_items::{BoxedMenuEntry, MenuItems, menu_item, separator};
use xilem_extras::xilem::theme::Theme;
use xilem_extras::xilem::traits::Keyed;
use xilem_extras::xilem::tree::{HighlightFill, TreeAction, TreeStyle, tree_view};
use xilem_material_icons::{FONT_FAMILY, ICON_SIZE_SM, icons};

use crate::app_model::AppModel;
use crate::mock_data::FileNode;

const FOLDER_FG: Color = Color::from_rgb8(220, 180, 80);
const RUST_FG: Color = Color::from_rgb8(247, 76, 0);

pub fn tree_view_demo(model: &mut AppModel) -> impl WidgetView<AppModel, ()> + use<'_> {
    let theme = Theme::from_dark(model.dark_mode);
    let header_fg = theme.text();
    let subtle_fg = theme.text_secondary();

    let tree = tree_view(&model.file_tree, &model.tree_expansion)
        .selection(&model.tree_selection)
        .style(TreeStyle::new().hover_bg(theme.hover_bg()).indent(18.0))
        // Selection background defaults to a warm gray. Use `.selected_bg(your_color)` to override.
        // Switch this to `HighlightFill::Item` to highlight only the
        // icon + label box instead of the whole row.
        .highlight_fill(HighlightFill::Row)
        .text_color(header_fg)
        .text_size(13.0)
        .icon_for(
            move |node: &FileNode| -> Option<Box<AnyWidgetView<AppModel, ()>>> {
                // Pick the right icon per node type. Same set as the
                // tree demo: Ferris for Cargo.toml, the Rust gear for
                // any `.rs` file, the Material folder/document glyph otherwise.
                if node.is_dir {
                    Some(Box::new(
                        label(icons::FOLDER)
                            .font(FONT_FAMILY)
                            .text_size(ICON_SIZE_SM)
                            .color(FOLDER_FG),
                    ))
                } else if node.name == "Cargo.toml" {
                    Some(Box::new(
                        svg(ferris_svg(13.0, RUST_FG)).fit(ObjectFit::None),
                    ))
                } else if node.name.ends_with(".rs") {
                    Some(Box::new(
                        svg(rust_gear_svg(13.0, RUST_FG)).fit(ObjectFit::None),
                    ))
                } else {
                    Some(Box::new(
                        label(icons::DESCRIPTION)
                            .font(FONT_FAMILY)
                            .text_size(ICON_SIZE_SM)
                            .color(header_fg),
                    ))
                }
            },
        )
        .label_for(|n: &FileNode| {
            if n.is_dir {
                format!("{} ({})", n.name, n.children.len())
            } else {
                n.name.clone()
            }
        })
        .context_menu_for(|node: &FileNode| -> Vec<BoxedMenuEntry<AppModel, ()>> {
            // Each closure captures `id` by move so the menu item knows which
            // node it is operating on without needing extra plumbing.
            let id_open = node.key();
            let id_rename = node.key();
            let id_delete = node.key();
            (
                menu_item("Open", move |m: &mut AppModel| {
                    m.tree_activated = Some(id_open.clone());
                }),
                menu_item("Rename", move |m: &mut AppModel| {
                    m.start_editing_tree_node(&id_rename);
                }),
                separator(),
                menu_item("Delete", move |m: &mut AppModel| {
                    m.delete_tree_node(&id_delete);
                }),
            )
                .collect_entries()
        })
        .editing(
            model.tree_editing.as_ref(),
            &model.tree_editing_text,
            |state: &mut AppModel, new: String| state.tree_editing_text = new,
        )
        .on_action(default_handler)
        .build();

    flex_col((
        label("Tree View — Keyboard Navigation")
            .text_size(15.0)
            .weight(xilem::FontWeight::BOLD)
            .color(header_fg),
        label(format!(
            "selection: {}    activated: {}",
            model
                .tree_selection
                .selected()
                .map(|s| s.as_str())
                .unwrap_or("(none)"),
            model
                .tree_activated
                .as_deref()
                .unwrap_or("(none)"),
        ))
        .text_size(12.0)
        .color(subtle_fg),
        label("Click chevron to toggle. Click row to select. Double-click or Enter to activate. Up/Down/Left/Right/Space/Enter for keyboard nav, a letter to jump.")
            .text_size(11.0)
            .color(subtle_fg),
        // The tree scrolls itself, and keeps the selected row in view.
        flex_col((tree.flex(1.0),))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(0.px())
            .padding(Length::px(8.0))
            .flex(1.0),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(8.px())
    .padding(Length::px(16.0))
    .background_color(theme.page_bg())
}

fn default_handler(model: &mut AppModel, id: &String, action: TreeAction) {
    match action {
        TreeAction::Toggle => model.toggle_tree_node(id),
        TreeAction::Select => model.select_tree_node(id.clone()),
        TreeAction::DoubleClick => {
            // Activate = Enter or double-click. Record it separately so the
            // demo can show that the gesture was actually processed.
            model.select_tree_node(id.clone());
            model.tree_activated = Some(id.clone());
        }
        TreeAction::StartEdit => model.start_editing_tree_node(id),
        TreeAction::CommitEdit(text) => {
            // Only commit if we actually have an active edit on this id;
            // otherwise it's a stray Enter from somewhere else.
            if model.tree_editing.as_deref() == Some(id.as_str()) {
                model.rename_tree_node(id, text);
            }
        }
        TreeAction::CancelEdit => model.cancel_editing_tree_node(),
        _ => {}
    }
}

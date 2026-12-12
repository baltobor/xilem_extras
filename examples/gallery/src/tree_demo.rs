//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Tree demo: the tree layer below `tree_view`, and a list over the selected folder.

use masonry::layout::{AsUnit, Length};
use xilem::masonry::peniko::Color;
use xilem::masonry::properties::ObjectFit;
use xilem::masonry::properties::Padding;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, FlexExt, flex_col, flex_row, label, svg};
use xilem::{AnyWidgetView, WidgetView};

use xilem_extras::xilem::components::{disclosure, ferris_svg, rust_gear_svg};
use xilem_extras::xilem::context_menu::context_menu;
use xilem_extras::xilem::list::{RowAction, list};
use xilem_extras::xilem::menu_items::{MenuItems, menu_item, separator};
use xilem_extras::xilem::theme::Theme;
use xilem_extras::xilem::traits::SelectionState;
use xilem_extras::xilem::tree::tree;
use xilem_material_icons::{FONT_FAMILY, ICON_SIZE_SM, icons};

use crate::app_model::AppModel;
use crate::mock_data::FileNode;

const FOLDER_COLOR: Color = Color::from_rgb8(220, 180, 80);
const RUST_COLOR: Color = Color::from_rgb8(247, 76, 0);

fn build_tree_row(
    node: &FileNode,
    depth: usize,
    is_expanded: bool,
    is_selected: bool,
    theme: Theme,
) -> Box<AnyWidgetView<AppModel, ()>> {
    let indent = (depth * 16) as f64;
    let row_bg = if is_selected {
        theme.active_bg()
    } else {
        Color::TRANSPARENT
    };
    let text_color = theme.text();

    if node.is_dir {
        // Directory row with chevron (vector, no font needed) and folder icon

        let folder_icon = if is_expanded {
            icons::FOLDER_OPEN
        } else {
            icons::FOLDER
        };

        flex_row((
            disclosure(is_expanded)
                .size(ICON_SIZE_SM)
                .color(text_color)
                .build(),
            label(folder_icon.to_string())
                .font(FONT_FAMILY)
                .text_size(ICON_SIZE_SM)
                .color(FOLDER_COLOR),
            label(node.name.clone()).text_size(15.0).color(text_color),
        ))
        .gap(4.px())
        .padding(Padding::left(Length::px(indent)))
        .background_color(row_bg)
        .boxed()
    } else {
        // File row (extra indent for no chevron)
        let file_indent = indent + 20.0;

        if node.name.ends_with(".rs") {
            // Rust file with gear icon (13px to match text size)
            flex_row((
                svg(rust_gear_svg(13.0, RUST_COLOR)).fit(ObjectFit::None),
                label(node.name.clone()).text_size(15.0).color(text_color),
            ))
            .gap(4.px())
            .padding(Padding::left(Length::px(file_indent)))
            .background_color(row_bg)
            .boxed()
        } else if node.name == "Cargo.toml" {
            // Cargo.toml with Ferris crab (13px to match text size)
            flex_row((
                svg(ferris_svg(13.0, RUST_COLOR)).fit(ObjectFit::None),
                label(node.name.clone()).text_size(15.0).color(text_color),
            ))
            .gap(4.px())
            .padding(Padding::left(Length::px(file_indent)))
            .background_color(row_bg)
            .boxed()
        } else {
            // Other files with document icon
            flex_row((
                label(icons::DESCRIPTION.to_string())
                    .font(FONT_FAMILY)
                    .text_size(ICON_SIZE_SM)
                    .color(text_color),
                label(node.name.clone()).text_size(15.0).color(text_color),
            ))
            .gap(4.px())
            .padding(Padding::left(Length::px(file_indent)))
            .background_color(row_bg)
            .boxed()
        }
    }
}

/// The context menu of a row; each menu item carries its own action.
fn row_menu(node_id: &str) -> impl MenuItems<AppModel, ()> + Clone + use<> {
    let item = |name: &'static str| {
        let id = node_id.to_string();
        menu_item(name, move |state: &mut AppModel| {
            state.menu_last_action = format!("{name}: {id}");
        })
    };
    (
        item("Open"),
        item("Delete"),
        separator(),
        item("Rename"),
        item("Properties"),
    )
}

pub fn tree_demo(model: &mut AppModel) -> impl WidgetView<AppModel, ()> + use<> {
    let theme = Theme::from_dark(model.dark_mode);

    // The tree layer below `tree_view`: a forest with one root, whose rows are this demo's
    // own (`build_tree_row`), each with its context menu. A double
    // click on a folder toggles it, as do Left, Right and Space.
    let tree_view = tree(|m: &AppModel| &m.file_tree, |m| &m.tree_expansion)
        .row(move |node, info| {
            let row = build_tree_row(node, info.depth, info.is_expanded, info.row.selected, theme);
            context_menu(row, row_menu(&node.path))
        })
        .hover_bg(theme.hover_bg())
        .selection(|m| &m.tree_selection)
        .on_action(|state, action| match action {
            RowAction::Toggle(id) => state.toggle_tree_node(&id),
            RowAction::Select(id, _) => state.select_tree_node(id),
            // Double click or Enter
            RowAction::Activate(id) => {
                if state.is_dir(&id) {
                    state.toggle_tree_node(&id);
                }
                state.select_tree_node(id);
            }
            // Inline editing not implemented in this demo
            RowAction::Edit(_) | RowAction::Cancel(_) => {}
        })
        .build();

    // The list subset of the tree: the children of the selected folder, as a list of its
    // own. Same list as the List page, over a slice of the tree.
    let folder_list = list(|m: &AppModel| m.selected_folder_children())
        .row(move |node: &FileNode, info| {
            let bg = if info.selected {
                theme.active_bg()
            } else {
                Color::TRANSPARENT
            };
            label(node.name.clone())
                .text_size(13.0)
                .color(theme.text())
                .padding(Length::px(4.0))
                .background_color(bg)
        })
        .label_for(|node| node.name.clone())
        .selection(|m| &m.folder_list_selection)
        .on_action(|state, action| {
            if let RowAction::Select(id, mods) = action {
                state.folder_list_selection.select(id, mods);
            }
        })
        .build();

    flex_col((
        label("Tree and List Subset")
            .text_size(15.0)
            .weight(xilem::FontWeight::BOLD)
            .color(theme.text()),
        label("tree(...) with custom rows; the right list shows the selected folder.")
            .text_size(12.0)
            .color(theme.text_secondary()),
        label("Right-click items for context menu; type a letter to jump")
            .text_size(12.0)
            .color(theme.text_secondary()),
        label(format!("Last action: {}", model.menu_last_action))
            .text_size(12.0)
            .color(theme.text_secondary()),
        flex_row((tree_view.flex(1.0), folder_list.flex(1.0)))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(12.px())
            .flex(1.0),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(8.px())
    .padding(Length::px(16.0))
    .background_color(theme.page_bg())
}

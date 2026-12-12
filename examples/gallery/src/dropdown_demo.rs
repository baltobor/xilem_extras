//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Dropdown demo: menu buttons with their dropdowns, and the dropdown select.

use masonry::layout::{AsUnit, Length};
use xilem::WidgetView;
use xilem::style::{Padding, Style};
use xilem::view::{flex_col, flex_row, label};

use xilem_extras::xilem::dropdown_select::dropdown_select;
use xilem_extras::xilem::menu_button::DEFAULT_ITEM_HEIGHT;
use xilem_extras::xilem::menu_button::menu_button;
use xilem_extras::xilem::menu_items::{group, menu_item, separator, submenu};
use xilem_extras::xilem::theme::Theme;

use crate::app_model::AppModel;

/// Font size derived from menu height.
const MENU_TEXT_SIZE: f32 = (DEFAULT_ITEM_HEIGHT * 0.43) as f32;
/// Vertical padding to achieve DEFAULT_ITEM_HEIGHT.
const MENU_PADDING_V: f64 = (DEFAULT_ITEM_HEIGHT - MENU_TEXT_SIZE as f64) / 2.0;
const MENU_PADDING_H: f64 = 8.0;

fn dropdown_label(text: &str, theme: Theme) -> impl WidgetView<AppModel> + use<'_> {
    label(text.to_string())
        .text_size(MENU_TEXT_SIZE)
        .color(theme.text())
        .padding(Padding {
            top: Length::px(MENU_PADDING_V),
            bottom: Length::px(MENU_PADDING_V),
            left: Length::px(MENU_PADDING_H),
            right: Length::px(MENU_PADDING_H),
        })
}

pub fn dropdown_demo(model: &mut AppModel) -> impl WidgetView<AppModel> + use<'_> {
    let theme = Theme::from_dark(model.dark_mode);
    // A row of menu buttons
    let menu_buttons = flex_row((
        menu_button(
            dropdown_label("File", theme),
            (
                menu_item("New", |model: &mut AppModel| {
                    model.menu_last_action = "File > New".to_string();
                }),
                menu_item("Open...", |model: &mut AppModel| {
                    model.menu_last_action = "File > Open...".to_string();
                }),
                separator(),
                menu_item("Save", |model: &mut AppModel| {
                    model.menu_last_action = "File > Save".to_string();
                }),
                menu_item("Save As...", |model: &mut AppModel| {
                    model.menu_last_action = "File > Save As...".to_string();
                }),
                separator(),
                menu_item("Exit", |model: &mut AppModel| {
                    model.menu_last_action = "File > Exit".to_string();
                }),
            ),
        ),
        menu_button(
            dropdown_label("Edit", theme),
            (
                menu_item("Undo", |model: &mut AppModel| {
                    model.menu_last_action = "Edit > Undo".to_string();
                }),
                menu_item("Redo", |model: &mut AppModel| {
                    model.menu_last_action = "Edit > Redo".to_string();
                }),
                separator(),
                menu_item("Cut", |model: &mut AppModel| {
                    model.menu_last_action = "Edit > Cut".to_string();
                }),
                menu_item("Copy", |model: &mut AppModel| {
                    model.menu_last_action = "Edit > Copy".to_string();
                }),
                menu_item("Paste", |model: &mut AppModel| {
                    model.menu_last_action = "Edit > Paste".to_string();
                }),
                separator(),
                // Submenu example (visual placeholder - click shows ">" indicator)
                submenu(
                    "Transform",
                    (
                        menu_item("Uppercase", |model: &mut AppModel| {
                            model.menu_last_action = "Edit > Transform > Uppercase".to_string();
                        }),
                        menu_item("Lowercase", |model: &mut AppModel| {
                            model.menu_last_action = "Edit > Transform > Lowercase".to_string();
                        }),
                        menu_item("Title Case", |model: &mut AppModel| {
                            model.menu_last_action = "Edit > Transform > Title Case".to_string();
                        }),
                    ),
                ),
            ),
        ),
        menu_button(
            dropdown_label("View", theme),
            (
                menu_item("Zoom In", |model: &mut AppModel| {
                    model.menu_last_action = "View > Zoom In".to_string();
                }),
                menu_item("Zoom Out", |model: &mut AppModel| {
                    model.menu_last_action = "View > Zoom Out".to_string();
                }),
                menu_item("Reset Zoom", |model: &mut AppModel| {
                    model.menu_last_action = "View > Reset Zoom".to_string();
                }),
                separator(),
                // Checkmark items
                menu_item("Dark Mode", |model: &mut AppModel| {
                    model.dark_mode = !model.dark_mode;
                    model.menu_last_action = format!("View > Dark Mode: {}", model.dark_mode);
                })
                .checked(model.dark_mode),
                menu_item("Show Toolbar", |model: &mut AppModel| {
                    model.show_toolbar = !model.show_toolbar;
                    model.menu_last_action = format!("View > Show Toolbar: {}", model.show_toolbar);
                })
                .checked(model.show_toolbar),
                separator(),
                menu_item("Full Screen", |model: &mut AppModel| {
                    model.menu_last_action = "View > Full Screen".to_string();
                }),
            ),
        ),
        // Long menu demonstrating Group for >12 items without visual nesting
        menu_button(
            dropdown_label("Refactor", theme),
            (
                group((
                    menu_item("Rename Symbol", |m: &mut AppModel| {
                        m.menu_last_action = "Refactor > Rename Symbol".into();
                    }),
                    menu_item("Extract Function", |m: &mut AppModel| {
                        m.menu_last_action = "Refactor > Extract Function".into();
                    }),
                    menu_item("Extract Variable", |m: &mut AppModel| {
                        m.menu_last_action = "Refactor > Extract Variable".into();
                    }),
                    menu_item("Extract Constant", |m: &mut AppModel| {
                        m.menu_last_action = "Refactor > Extract Constant".into();
                    }),
                    menu_item("Inline Variable", |m: &mut AppModel| {
                        m.menu_last_action = "Refactor > Inline Variable".into();
                    }),
                    menu_item("Inline Function", |m: &mut AppModel| {
                        m.menu_last_action = "Refactor > Inline Function".into();
                    }),
                    separator(),
                    menu_item("Move to Module", |m: &mut AppModel| {
                        m.menu_last_action = "Refactor > Move to Module".into();
                    }),
                    menu_item("Move to File", |m: &mut AppModel| {
                        m.menu_last_action = "Refactor > Move to File".into();
                    }),
                    menu_item("Change Visibility", |m: &mut AppModel| {
                        m.menu_last_action = "Refactor > Change Visibility".into();
                    }),
                )),
                group((
                    separator(),
                    menu_item("Convert to Struct", |m: &mut AppModel| {
                        m.menu_last_action = "Refactor > Convert to Struct".into();
                    }),
                    menu_item("Convert to Enum", |m: &mut AppModel| {
                        m.menu_last_action = "Refactor > Convert to Enum".into();
                    }),
                    menu_item("Convert fn to Method", |m: &mut AppModel| {
                        m.menu_last_action = "Refactor > Convert fn to Method".into();
                    }),
                    menu_item("Split Function", |m: &mut AppModel| {
                        m.menu_last_action = "Refactor > Split Function".into();
                    }),
                    menu_item("Remove Dead Code", |m: &mut AppModel| {
                        m.menu_last_action = "Refactor > Remove Dead Code".into();
                    }),
                )),
            ),
        ),
        menu_button(
            dropdown_label("Help", theme),
            (
                menu_item("Documentation", |model: &mut AppModel| {
                    model.menu_last_action = "Help > Documentation".to_string();
                }),
                separator(),
                menu_item("About", |model: &mut AppModel| {
                    model.menu_last_action = "Help > About".to_string();
                }),
            ),
        ),
    ))
    .gap(0.px())
    .height((DEFAULT_ITEM_HEIGHT as i32).px())
    .background_color(theme.nav_bg());

    flex_col((
        label("Dropdown Demo")
            .text_size(16.0)
            .weight(xilem::FontWeight::BOLD)
            .color(theme.text()),
        label("Click File, Edit, View, Refactor or Help to open its dropdown")
            .text_size(12.0)
            .color(theme.text_secondary()),
        // Menu buttons
        menu_buttons,
        // Dropdown Select section
        flex_col((
            label("Dropdown Select".to_string())
                .text_size(14.0)
                .weight(xilem::FontWeight::BOLD)
                .color(theme.text()),
            label("Select from a list of options:".to_string())
                .text_size(12.0)
                .color(theme.text_secondary()),
            dropdown_select(
                model.dropdown_selected_index,
                vec![
                    "Small".to_string(),
                    "Medium".to_string(),
                    "Large".to_string(),
                    "Extra Large".to_string(),
                ],
                |model: &mut AppModel, value: &str, index: usize| {
                    model.dropdown_selected_index = index;
                    model.menu_last_action = format!("Selected: {} (index {})", value, index);
                },
            ),
        ))
        .gap(8.px())
        .padding(Length::px(16.0)),
        // Status area
        flex_col((
            label("Last action:".to_string())
                .text_size(13.0)
                .color(theme.text_secondary()),
            label(model.menu_last_action.clone())
                .text_size(14.0)
                .color(theme.text()),
        ))
        .gap(4.px())
        .padding(Length::px(16.0)),
    ))
    .gap(8.px())
    .padding(Length::px(16.0))
    .background_color(theme.page_bg())
}

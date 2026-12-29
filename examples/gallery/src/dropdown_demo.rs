//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Dropdown demo: pick one value from a list. For menus see the menu bar (`menu_host`) on top of
//! the gallery.

use masonry::layout::{AsUnit, Length};
use xilem::WidgetView;
use xilem::style::Style;
use xilem::views::{flex_col, label};

use xilem_extras::xilem::dropdown_select::dropdown_select;
use xilem_extras::xilem::theme::Theme;

use crate::app_model::AppModel;

pub fn dropdown_demo(model: &mut AppModel) -> impl WidgetView<AppModel> + use<'_> {
    let theme = Theme::from_dark(model.dark_mode);

    flex_col((
        label("Dropdown Demo")
            .text_size(16.0)
            .weight(xilem::style::FontWeight::BOLD)
            .color(theme.text()),
        label("Select from a list of options")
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

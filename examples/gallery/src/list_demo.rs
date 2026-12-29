//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! List widget demo - demonstrates the virtualized list view with keyboard navigation.

use masonry::layout::{AsUnit, Length};
use xilem::WidgetView;
use xilem::masonry::peniko::Color;
use xilem::style::Style;
use xilem::views::{CrossAxisAlignment, FlexExt, button, flex_col, flex_row, label};

use xilem_extras::xilem::list::{ListStyle, RowAction, list};
use xilem_extras::xilem::theme::Theme;
use xilem_extras::xilem::traits::SelectionState;
use xilem_material_icons::{FONT_FAMILY, ICON_SIZE_SM, icons};

use crate::app_model::AppModel;

const ICON_COLOR: Color = Color::from_rgb8(100, 180, 100);

fn contact_row(
    name: String,
    email: String,
    is_selected: bool,
    is_striped: bool,
    theme: Theme,
) -> impl WidgetView<AppModel, ()> {
    let row_bg = if is_selected {
        theme.active_bg()
    } else if is_striped {
        theme.section_bg()
    } else {
        Color::TRANSPARENT
    };

    flex_row((
        label(icons::PERSON.to_string())
            .font(FONT_FAMILY)
            .text_size(ICON_SIZE_SM)
            .color(ICON_COLOR)
            .width(24.px()),
        flex_col((
            label(name).text_size(13.0).color(theme.text()),
            label(email).text_size(11.0).color(theme.text_secondary()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(2.px()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(8.px())
    .padding(Length::px(8.0))
    .background_color(row_bg)
}

pub fn list_demo(model: &mut AppModel) -> impl WidgetView<AppModel, ()> + use<'_> {
    let theme = Theme::from_dark(model.dark_mode);
    // Update selection item order for shift+click range selection
    let contact_ids: Vec<u64> = model.contacts.iter().map(|c| c.id).collect();
    model.list_selection.set_items(contact_ids);

    // Virtualized, with keyboard navigation and type-to-jump
    let list_view = list(|m: &AppModel| &m.contacts)
        .row(move |contact, info| {
            contact_row(
                contact.name.clone(),
                contact.email.clone(),
                info.selected,
                info.striped,
                theme,
            )
        })
        .label_for(|contact| contact.name.clone())
        .style(ListStyle {
            row_height: 52.0, // Account for two-line rows
            striped: true,
        })
        .hover_bg(theme.hover_bg())
        .selection(|m| &m.list_selection)
        .on_action(|state, action| {
            if let RowAction::Select(id, mods) = action {
                state.list_selection.select(id, mods);
            }
            // RowAction::Activate (double-click / Enter) could open the contact details
        })
        .build();

    flex_col((
        label("Contacts (Virtualized List)")
            .text_size(16.0)
            .weight(xilem::style::FontWeight::BOLD)
            .color(theme.text()),
        label("Arrow keys or a letter to navigate, Shift+click for range, Cmd+click to toggle")
            .text_size(12.0)
            .color(theme.text_secondary()),
        // Virtualized list (handles its own scrolling)
        list_view.flex(1.0),
        // Selection info
        flex_row((
            label(format!(
                "Selected: {} contacts",
                model.list_selection.count()
            ))
            .text_size(12.0)
            .color(theme.text_secondary()),
            button(label("Clear"), |model: &mut AppModel| {
                model.list_selection.clear();
            }),
        ))
        .gap(16.px()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(8.px())
    .padding(Length::px(16.0))
    .background_color(theme.page_bg())
}

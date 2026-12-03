//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Gallery example demonstrating xilem_extras widgets.
//!
//! The menu bar is xilem_extras' `menu_host`: drawn in the window on every platform,
//! wrapped around the gallery content.

mod app_menu_demo;
mod app_model;
mod calendar_demo;
mod chart_demo;
mod list_demo;
mod menu_demo;
mod mock_data;
mod progress_demo;
mod sectioned_list_demo;
mod stock_chart_demo;
mod table_demo;
mod tabs_demo;
mod tree_demo;
mod tree_view_demo;
mod widgets_demo;

use masonry::layout::{AsUnit, Length};
use masonry::theme::default_property_set;
use xilem::masonry::peniko::Color;
use xilem::style::Style;
use xilem::view::{CrossAxisAlignment, button, flex_col, label, split, zstack};
use xilem::{EventLoop, WidgetView, WindowView, Xilem, window};

// External event loop support
use masonry_winit::app::{AppDriver, MasonryState, MasonryUserEvent};
use xilem::winit::application::ApplicationHandler;
use xilem::winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use xilem::winit::event_loop::{ActiveEventLoop, ControlFlow};
use xilem::winit::window::WindowId as WinitWindowId;

use app_model::{AppModel, Page};
use xilem_extras::xilem::components::row_button;
use xilem_extras::xilem::menu_host::{LayoutItem, LayoutMenu, MenuLayout, Shortcut, menu_host};
use xilem_extras::xilem::sheet::sheet;
use xilem_extras::xilem::theme::Theme;

// Material Symbols font
use xilem_material_icons::FONT_DATA;

// Some styling. Demo-only fallbacks; the gallery now derives all
// colours from `xilem_extras::xilem::theme::Theme` via `model.dark_mode`. These
// constants stay for the few spots that don't yet thread the
// theme through (modal content, Linux menu bar) and are otherwise
// unused.
#[allow(dead_code)]
const TEXT_COLOR: Color = Color::from_rgb8(220, 218, 214);
#[allow(dead_code)]
const TEXT_SECONDARY: Color = Color::from_rgb8(160, 156, 150);
#[allow(dead_code)]
const BG_NAV: Color = Color::from_rgb8(45, 43, 40);
#[allow(dead_code)]
const BG_HOVER: Color = Color::from_rgb8(55, 52, 48);
#[allow(dead_code)]
const BG_ACTIVE: Color = Color::from_rgb8(65, 62, 58);

// MARK: - Menu builder

/// The gallery's menu bar: plain data, rebuilt with the model so check marks follow it.
fn gallery_menu(model: &AppModel) -> MenuLayout {
    let mut examples = Vec::new();
    for (page, id, title) in Page::MENU {
        examples.push(LayoutItem::command(id, title).checked(model.page == page));
        // Groups: lists and tables, menus, the remaining widgets.
        if matches!(page, Page::Tabs | Page::AppMenu) {
            examples.push(LayoutItem::Separator);
        }
    }
    MenuLayout::new(vec![
        LayoutMenu::new("Examples", examples),
        LayoutMenu::new(
            "Edit",
            vec![
                LayoutItem::command("undo", "Undo").shortcut(Shortcut::primary('Z')),
                LayoutItem::command("redo", "Redo").shortcut(Shortcut::primary_shift('Z')),
                LayoutItem::Separator,
                LayoutItem::command("cut", "Cut").shortcut(Shortcut::primary('X')),
                LayoutItem::command("copy", "Copy").shortcut(Shortcut::primary('C')),
                LayoutItem::command("paste", "Paste").shortcut(Shortcut::primary('V')),
            ],
        ),
        LayoutMenu::new(
            "View",
            vec![
                LayoutItem::command("dark_mode", "Dark Mode").checked(model.dark_mode),
                LayoutItem::command("show_toolbar", "Show Toolbar").checked(model.show_toolbar),
                LayoutItem::Separator,
                LayoutItem::submenu(
                    "Zoom",
                    vec![
                        LayoutItem::command("zoom_in", "Zoom In").shortcut(Shortcut::primary('=')),
                        LayoutItem::command("zoom_out", "Zoom Out").shortcut(Shortcut::primary('-')),
                        LayoutItem::command("zoom_reset", "Reset Zoom")
                            .shortcut(Shortcut::primary('0')),
                    ],
                ),
            ],
        ),
        LayoutMenu::new(
            "Help",
            vec![
                LayoutItem::command("documentation", "Documentation"),
                LayoutItem::Separator,
                LayoutItem::command("about", "About xilem_extras"),
            ],
        ),
    ])
}


fn nav_button(
    text: &str,
    page: Page,
    current: Page,
    theme: Theme,
) -> impl WidgetView<AppModel> + use<'_> {
    let is_active = page == current;
    let bg = if is_active {
        theme.active_bg()
    } else {
        theme.nav_bg()
    };

    row_button(
        label(text.to_string())
            .text_size(13.0)
            .color(theme.text())
            .padding(Length::px(8.0)),
        move |model: &mut AppModel| {
            model.page = page;
        },
    )
    .hover_bg(theme.hover_bg())
    .background_color(bg)
}

/// Modal content for sheet demo
fn modal_content() -> impl WidgetView<AppModel> {
    flex_col((
        label("Modal Overlay")
            .text_size(14.0)
            .weight(xilem::FontWeight::BOLD)
            .color(Color::BLACK),
        label("This is a modal sheet.")
            .text_size(12.0)
            .color(Color::from_rgb8(80, 80, 80)),
        label("Click backdrop or Close button to dismiss.")
            .text_size(10.0)
            .color(Color::from_rgb8(120, 120, 120)),
        button(label("Close").text_size(12.0), |model: &mut AppModel| {
            model.widgets_show_sheet = false;
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(8.0_f64.px())
}

// --- MARK: App view
fn app_logic(model: &mut AppModel) -> impl WidgetView<AppModel> + use<> {
    let current_page = model.page;
    let show_modal = model.widgets_show_sheet;
    let theme = Theme::from_dark(model.dark_mode);

    // Main content area with sidebar
    let main_content = split(
        // Navigation sidebar
        flex_col((
            label("xilem_extras")
                .text_size(14.0)
                .weight(xilem::FontWeight::BOLD)
                .color(theme.text()),
            label("Gallery")
                .text_size(12.0)
                .color(theme.text_secondary()),
            nav_button("Tree Group", Page::Tree, current_page, theme),
            nav_button("Tree View", Page::TreeView, current_page, theme),
            nav_button("List", Page::List, current_page, theme),
            nav_button("Sectioned List", Page::SectionedList, current_page, theme),
            nav_button("Table", Page::Table, current_page, theme),
            nav_button("Tabs", Page::Tabs, current_page, theme),
            nav_button("Menu", Page::Menu, current_page, theme),
            nav_button("App Menu", Page::AppMenu, current_page, theme),
            nav_button("Calendar", Page::Calendar, current_page, theme),
            nav_button("Widgets", Page::Widgets, current_page, theme),
            nav_button("Progress", Page::Progress, current_page, theme),
            nav_button("Chart", Page::Chart, current_page, theme),
            nav_button("Stock Chart", Page::StockChart, current_page, theme),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(4.px())
        .padding(Length::px(12.0))
        .background_color(theme.nav_bg()),
        // Demo content
        match model.page {
            Page::Tree => tree_demo::tree_demo(model).boxed(),
            Page::TreeView => tree_view_demo::tree_view_demo(model).boxed(),
            Page::List => list_demo::list_demo(model).boxed(),
            Page::SectionedList => sectioned_list_demo::sectioned_list_demo(model).boxed(),
            Page::Table => table_demo::table_demo(model).boxed(),
            Page::Tabs => tabs_demo::tabs_demo(model).boxed(),
            Page::Menu => menu_demo::menu_demo(model).boxed(),
            Page::AppMenu => app_menu_demo::app_menu_demo(model).boxed(),
            Page::Calendar => calendar_demo::calendar_demo(model).boxed(),
            Page::Widgets => widgets_demo::widgets_demo(model).boxed(),
            Page::Chart => chart_demo::chart_demo(model).boxed(),
            Page::StockChart => stock_chart_demo::stock_chart_demo(model).boxed(),
            Page::Progress => progress_demo::progress_demo(model).boxed(),
        },
    )
    .split_point_from_start(160.px())
    .min_lengths(120.px(), 200.px())
    .bar_thickness(1.px())
    .solid_bar(true);

    // Wrap with sheet modal if shown
    let content_with_modal = if show_modal {
        zstack((
            main_content,
            sheet(modal_content(), |model: &mut AppModel| {
                model.widgets_show_sheet = false;
            }),
        ))
        .boxed()
    } else {
        main_content.boxed()
    };

    menu_host(gallery_menu(model), content_with_modal, |model: &mut AppModel, id: &str| {
        model.handle_menu_command(id);
    })
}

// --- MARK: GalleryApp

/// Application wrapper for the external event loop
struct GalleryApp {
    masonry_state: MasonryState,
    app_driver: Box<dyn AppDriver>,
}

impl ApplicationHandler<MasonryUserEvent> for GalleryApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.masonry_state
            .handle_resumed(event_loop, &mut *self.app_driver);
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.masonry_state.handle_suspended(event_loop);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.masonry_state.handle_about_to_wait(event_loop);
        // Wake up for widget timers (e.g. animations) the same way masonry_winit's runner does.
        let wakeup = self.masonry_state.next_timer_wakeup();
        event_loop.set_control_flow(wakeup.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WinitWindowId,
        event: WindowEvent,
    ) {
        self.masonry_state.handle_window_event(
            event_loop,
            window_id,
            event,
            self.app_driver.as_mut(),
        );
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: MasonryUserEvent) {
        self.masonry_state
            .handle_user_event(event_loop, event, self.app_driver.as_mut());
    }

    fn device_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        device_id: DeviceId,
        event: DeviceEvent,
    ) {
        self.masonry_state.handle_device_event(
            event_loop,
            device_id,
            event,
            self.app_driver.as_mut(),
        );
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.masonry_state
            .handle_new_events(event_loop, cause, self.app_driver.as_mut());
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        self.masonry_state.handle_exiting(event_loop);
    }

    fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {
        self.masonry_state.handle_memory_warning(event_loop);
    }
}

/// Window logic function for Xilem::new (returns iterator of WindowView)
fn gallery_window_logic(
    model: &mut AppModel,
) -> impl Iterator<Item = WindowView<AppModel>> + use<> {
    let window_size = xilem::winit::dpi::LogicalSize::new(900.0, 600.0);
    let main_window = window(
        model.main_window_id,
        "xilem_extras Gallery",
        app_logic(model),
    )
    .with_options(move |o| {
        o.with_initial_inner_size(window_size)
            .on_close(|model: &mut AppModel| {
                model.app_running = false;
            })
    });

    std::iter::once(main_window)
}

// --- MARK: Application entry point

fn main() {
    // Build the event loop. On macOS winit keeps its default App menu (Quit, Hide).
    let event_loop = EventLoop::with_user_event()
        .build()
        .expect("Failed to build event loop");

    // Create proxy for event integration
    let proxy = event_loop.create_proxy();

    let model = AppModel::new();

    // Create xilem app using Xilem::new with window logic (like rust_conductor)
    let xilem = Xilem::new(model, gallery_window_logic).with_font(FONT_DATA.to_vec());

    // Get driver and windows from xilem
    let (driver, windows) =
        xilem.into_driver_and_windows(move |event| proxy.send_event(event).map_err(|err| err.0));

    // Create masonry state
    let masonry_state = MasonryState::new::<imaging_vello::VelloRenderer>(
        event_loop.create_proxy(),
        event_loop.owned_display_handle(),
        windows,
        default_property_set(),
    );

    // Create and run the app
    let mut app = GalleryApp {
        masonry_state,
        app_driver: Box::new(driver),
    };

    event_loop.run_app(&mut app).unwrap();
}

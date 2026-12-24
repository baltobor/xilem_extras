//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).
use super::model::{Key, LayoutItem, LayoutMenu, MenuLayout, Modifiers, PlatformKind, Shortcut};
use masonry::core::keyboard::{
    Key as KeyboardKey, KeyboardEvent, Modifiers as KeyModifiers, NamedKey,
};
use masonry::core::{NewWidget, PointerButton, TextEvent, WidgetTag};
use masonry::kurbo::{Point, Rect};
use masonry::testing::TestHarness;
use masonry::theme::default_property_set;
use masonry::widgets::SizedBox;

use super::shortcut::shortcut_of;
use super::{MenuColors, MenuCommand, MenuHost};

fn command(id: &str, title: &str, shortcut: Option<Shortcut>, enabled: bool) -> LayoutItem {
    LayoutItem::Command {
        id: id.to_string(),
        title: title.to_string(),
        shortcut,
        enabled,
        checked: None,
    }
}

fn layout() -> MenuLayout {
    MenuLayout {
        menus: vec![
            LayoutMenu {
                title: "File".to_string(),
                items: vec![
                    command("new", "New", Some(Shortcut::primary('N')), true),
                    command("delete", "Delete All", Some(Shortcut::primary('D')), false),
                    LayoutItem::Separator,
                    LayoutItem::Submenu {
                        title: "Open Recent".to_string(),
                        items: vec![command("recent:alpha", "alpha", None, true)],
                    },
                ],
            },
            LayoutMenu {
                title: "Edit".to_string(),
                items: vec![command("copy", "Copy", None, true)],
            },
        ],
    }
}

const CONTENT: WidgetTag<SizedBox> = WidgetTag::named("content");

fn harness() -> TestHarness<MenuHost> {
    let content = NewWidget::new(SizedBox::empty()).with_tag(CONTENT);
    TestHarness::create_with_size(
        default_property_set(),
        NewWidget::new(MenuHost::new(layout(), content)),
        (400, 300),
    )
}

fn content_rect(harness: &TestHarness<MenuHost>) -> Rect {
    harness.get_widget(CONTENT).ctx().bounding_box()
}

fn click(harness: &mut TestHarness<MenuHost>, pos: Point) {
    harness.mouse_move(pos);
    harness.mouse_button_press(Some(PointerButton::Primary));
    harness.mouse_button_release(Some(PointerButton::Primary));
}

fn primary() -> KeyModifiers {
    if PlatformKind::current() == PlatformKind::Mac {
        KeyModifiers::META
    } else {
        KeyModifiers::CONTROL
    }
}

fn press(harness: &mut TestHarness<MenuHost>, key: KeyboardKey, modifiers: KeyModifiers) {
    harness.process_text_event(TextEvent::Keyboard(KeyboardEvent {
        key,
        modifiers,
        ..Default::default()
    }));
}

#[test]
fn content_is_laid_out_below_the_bar() {
    let harness = harness();
    let rect = content_rect(&harness);
    assert!(
        rect.y0 > 10.,
        "the bar takes space above the content: {rect:?}"
    );
    assert_eq!(rect.width(), 400.);
    assert_eq!(
        rect.height(),
        300. - rect.y0,
        "the content gets the rest of the window"
    );
}

#[test]
fn shortcuts_activate_enabled_commands_only() {
    let mut harness = harness();
    let host = harness.root_id();
    // Shortcuts reach the host from a focused widget inside it (masonry
    // has no focus fallback any more); the host stands in for that widget.
    harness.render_root().focus_on(Some(host));

    press(&mut harness, KeyboardKey::Character("n".into()), primary());
    let action = harness.pop_action::<MenuCommand>();
    assert_eq!(action.map(|(a, _)| a), Some(MenuCommand("new".to_string())));

    press(&mut harness, KeyboardKey::Character("d".into()), primary());
    assert!(
        harness.pop_action::<MenuCommand>().is_none(),
        "disabled command"
    );
}

#[test]
fn clicking_a_title_then_a_command_activates_it() {
    let mut harness = harness();
    let bar = content_rect(&harness).y0;
    click(&mut harness, Point::new(20., bar / 2.));
    // The first row of the open menu, just below the bar.
    click(&mut harness, Point::new(40., bar + 4. + bar / 2.));
    let action = harness.pop_action::<MenuCommand>();
    assert_eq!(action.map(|(a, _)| a), Some(MenuCommand("new".to_string())));
}

#[test]
fn escape_and_outside_clicks_close_the_menu() {
    let mut harness = harness();
    let host = harness.root_id();
    harness.render_root().focus_on(Some(host));
    let bar = content_rect(&harness).y0;
    let first_row = Point::new(40., bar + 4. + bar / 2.);

    click(&mut harness, Point::new(20., bar / 2.));
    press(
        &mut harness,
        KeyboardKey::Named(NamedKey::Escape),
        KeyModifiers::empty(),
    );
    click(&mut harness, first_row);
    assert!(
        harness.pop_action::<MenuCommand>().is_none(),
        "closed by Escape"
    );

    click(&mut harness, Point::new(20., bar / 2.));
    click(&mut harness, Point::new(350., 250.));
    click(&mut harness, first_row);
    assert!(
        harness.pop_action::<MenuCommand>().is_none(),
        "closed by an outside click"
    );
}

#[test]
fn key_presses_map_to_platform_shortcuts() {
    let event = |key: &str, modifiers| KeyboardEvent {
        key: KeyboardKey::Character(key.into()),
        modifiers,
        ..Default::default()
    };
    let primary_n = Shortcut::new(
        Key::Char('N'),
        Modifiers {
            primary: true,
            ..Modifiers::default()
        },
    );
    // Control is primary on Windows and Linux, ⌘ on macOS.
    assert_eq!(
        shortcut_of(&event("n", KeyModifiers::CONTROL), PlatformKind::Windows),
        Some(primary_n)
    );
    assert_eq!(
        shortcut_of(&event("n", KeyModifiers::META), PlatformKind::Mac),
        Some(primary_n)
    );
    assert_ne!(
        shortcut_of(&event("n", KeyModifiers::CONTROL), PlatformKind::Mac),
        Some(primary_n)
    );
}

#[test]
fn hovering_a_submenu_opens_it_beside_its_row() {
    let mut harness = harness();
    let bar = content_rect(&harness).y0;
    click(&mut harness, Point::new(20., bar / 2.));
    // The open menu is the second subwindow (the first is the window content).
    let panel = harness
        .render_root()
        .get_subwindow_root(1)
        .ctx()
        .bounding_box();
    // Rows: New, Delete All, separator (9 px), Open Recent. A row is about as high as the bar.
    let row = bar;
    let recent_y = panel.y0 + 4. + 2. * row + 9. + row / 2.;
    harness.mouse_move(Point::new(panel.x0 + 40., recent_y));
    // The submenu starts at the right edge of the first panel, at the height of its row.
    click(&mut harness, Point::new(panel.x1 + 30., recent_y));
    let action = harness.pop_action::<MenuCommand>();
    assert_eq!(
        action.map(|(a, _)| a),
        Some(MenuCommand("recent:alpha".to_string()))
    );
}

#[test]
fn switching_colours_closes_an_open_menu() {
    let mut harness = harness();
    let bar = content_rect(&harness).y0;
    let first_row = Point::new(40., bar + 4. + bar / 2.);

    click(&mut harness, Point::new(20., bar / 2.));
    harness.edit_root_widget(|mut host| MenuHost::set_colors(&mut host, MenuColors::light()));
    click(&mut harness, first_row);
    assert!(
        harness.pop_action::<MenuCommand>().is_none(),
        "closed by the palette switch"
    );

    // The next menu opens normally in the new palette.
    click(&mut harness, Point::new(20., bar / 2.));
    click(&mut harness, first_row);
    let action = harness.pop_action::<MenuCommand>();
    assert_eq!(action.map(|(a, _)| a), Some(MenuCommand("new".to_string())));
}

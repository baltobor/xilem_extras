# xilem_extras

High-level widget library for [Xilem](https://github.com/linebender/xilem) providing Tree, List, Table, and Menu widgets with SwiftUI-inspired APIs.

***This crate is highly experimental and a sandbox project for me and not for productive use. The API may break anytime. Use it at your own risk. It is used to try ideas and concepts. Also AI may be used to create sketches. It's marked then in the commit message. This project is not related to xilem or the team, even though the name includes "xilem." The purpose of this playground is to explore xilem so that well-balanced and refined concepts can later be submitted as single pull requests to the original xilem repository. If you create a xilem project, please use the original xilem reposity. Participation is optional. However, please do not consider this repository an official extension of xilem. Claude Code has been used to handle the arabic language, exotic operating systems like windows and for refactoring tasks.***


## Overview

This library extends Xilem with common UI patterns for building desktop applications. It provides composable, trait-based widgets that integrate seamlessly with Xilem's reactive architecture. It is still experimental. But you can already use it to build Applications. This is no official xilem package. 
But I try to keep it up to date and compatible to Xilem.

## Design approach 

Software is usually programmed *inductively*. You start by creating a structure. You begin with the core and add elements bit by bit until the whole thing comes together. The Xilem team at Liebender does this very well. I had the idea to experiment with higher-level controls. After several attempts, however, I failed. Then it occurred to me that you can’t just build tree views or tables based on an idea alone. What struck me more was that these controls could be developed based on a real-world application—to discover, through practical experience, the application itself, and "day-to-day work," which features and parameter lists are needed. 

That’s why I decided to build this sandbox project. So the approach is *deductively*. I start at the high level and work *quick and dirty* at the beginning so that I can get into the real application very quickly. As I work with my own applications on a daily basis, I find myself needing to adapt the xilem layer for my needs. I start by working backward. Once I’ve fully understood everything, I try to dig deeper and write a foundation in Masonry. This crate works. And you can already use it to program real applications. However, *the project is primarily intended as a lab*. Feel free to use it for real applications. But let me be very clear: *this is not intended to be a final product*. Rather, it is meant to help understanding design patterns so that one can finally create a clean Rust interface for Xilem and Masonry.

## Roadmap

### Level 1 - Playground (AI can be used)

- [x] Create a reasonable amount of controls so that a useful apprication can be built
- [x] Experiment with these controls to find a useful working interface for xilem

### Level 2 - Trial and Error (AI can be used)

- [x] Move stuff around, try, optimize, refactor
- [x] Cleanup 1: Split Masonry and Xilem so that it matches the original xilem folder scheme.
- [ ] Fix bugs
- [ ] Review functionality. Make sure most functionality is done in Masonry and just called from xilem.

### Level 3 - Make it perfect (From here on only humans are allowed to write and review code! AI is forbidden)

- [ ] Review naming, traits, signatures
- [ ] Fix bugs
- [ ] Cleanup 2
- [ ] Prepare a first release bundle
- [ ] Create pull requests for each widget at the official xilem repository. 
- [ ] Delete widgets from here which have been accepted by xilem.


## Available Widgets

- **List** - Virtualized, selectable lists, optionally in sections, with keyboard navigation and type-to-jump
- **Forest / Tree** - A list over the visible nodes of one or more roots, with expand/collapse keys. For DIY rows.
- **Tree View** - The batteries-included tree: icons, selection highlight, context menu, inline renaming
- **Table View** - Sortable data grids with resizable columns and multi-column sorting, on the same rows as the list
- **Dropdown** - A button opening a menu, with separators, check marks and submenus
- **Menu Bar** - The application's menu bar with shortcuts, drawn in the window on every platform
- **Dropdown Select** - Value selection dropdowns
- **Tabs** - Tab bar with closeable tabs
- **Calendar Picker** - Pick a date.
- **Styled Widget** - Wrapped xilem widgets, which can have a style. You can switch dark and bright modes.
- **Modal Overlay** - Sometimes you need a modal sheet. It's there
- **Progress Bars** - Tinted, color gradient, monochrome. Linear or circular. Busy indicator.
- **Chart** - Simple chat to represent numeric data
- **Stock Chart** - The classic with candle stick, bar, line and a value picker crosshair.

<img width="1012" height="1135" alt="xilem_extras_widgets_bright png" src="https://github.com/user-attachments/assets/2f49f004-c130-4ef3-9996-45fdd59028f9" />
<img width="1012" height="1135" alt="xilem_extras_widgets_dark" src="https://github.com/user-attachments/assets/044218db-3a58-486a-92d4-d4b8965926ba" />



## Quick Start

```bash
just run
```

This runs the gallery with all features enabled. [Just](https://github.com/casey/just) is a command runner. Install it with:

```bash
cargo install just
```

Or directly without just:

```bash
cargo run --example gallery --features rust-logos
```

The `rust-logos` feature provides Rust file icons.

<img width="1012" height="744" alt="xilem_extras_gallery" src="https://github.com/user-attachments/assets/4eab7538-43f5-4cbd-a527-8182c0e78ddb" />


## Core Traits

The library uses trait-based design for flexibility:

```rust
// Stable identity for collections
pub trait Keyed {
    type Key: Clone + Eq + Hash + Send + 'static;
    fn key(&self) -> Self::Key;
}

// Hierarchical data
pub trait TreeNode: Keyed + Sized {
    fn children(&self) -> &[Self];
    fn is_expandable(&self) -> bool;
    fn label(&self) -> &str;
}

// Selection strategy
pub trait SelectionState<Id: Clone + Eq + Hash> {
    fn is_selected(&self, id: &Id) -> bool;
    fn select(&mut self, id: Id, modifiers: SelectionModifiers);
    fn clear(&mut self);
}
```

## Selection Types

- `SingleSelection<Id>` - One item at a time, toggle on re-click
- `MultiSelection<Id>` - Cmd/Ctrl+click toggle, Shift+click range

## Sort Descriptors

Table sorting uses Rust's iterator pattern:

```rust
let sorted = sort_order.sorted(&cyclists);
let filtered = sort_order.filter_sorted(&cyclists, |c| c.joy_level >= 8);
```

## Examples

### List, Forest, Tree

The row containers build on each other. The list is the base: it loads only the rows in
view, keeps the selection, and answers the keyboard (Up, Down, Home, End, PageUp, PageDown,
Enter, and a letter jumps to the next row starting with it; again: the one after that). A
forest is a list over the visible nodes of several roots and adds Left, Right and Space; a
tree is a forest with one root; the table is the list with a header. Rows are built while
scrolling, so they read the model through projections (`|m: &Model| &m.file_tree`).

```rust
use xilem_extras::xilem::list::RowAction;
use xilem_extras::xilem::tree::tree;

tree(|m: &Model| &m.file_tree, |m| &m.expansion)
    .row(|node, info| {
        // Build row view for each node
        flex_row((
            sized_box(disclosure(info.is_expanded).build()).width(16.px()),
            label(node.label().to_string()),
        ))
        .padding(Padding::left(Length::px(info.depth as f64 * 16.0)))
        .background_color(if info.row.selected { BG_SELECTED } else { Color::TRANSPARENT })
    })
    .selection(|m| &m.selection)
    .on_action(|m, action| match action {
        RowAction::Toggle(id) => m.expansion.toggle(&id),
        RowAction::Select(id, _) => m.selection.set(Some(id)),
        RowAction::Activate(id) => m.open_file(&id),
        _ => {}
    })
    .build()
```

`tree_view(&model.file_tree, &model.expansion)` is the same tree with ready-made rows
(chevron, icon, label, selection highlight) and opt-ins for a context menu and renaming.
It borrows its nodes, so they can also be put together for the occasion.

### Row Button with Multi-Selection

Use `row_button_with_modifiers` to capture Cmd/Ctrl+Click for multi-selection:

```rust
use xilem_extras::{row_button_with_modifiers, SelectionState, SelectionModifiers};

fn contact_row(contact: &Contact, selected: bool) -> impl WidgetView<AppModel> {
    let id = contact.id;
    let row = flex_row((
        label(contact.name.clone()),
        label(contact.email.clone()),
    ));

    row_button_with_modifiers(row, move |model: &mut AppModel, modifiers| {
        // Convert platform modifiers to SelectionModifiers
        // (Cmd on macOS, Ctrl on Windows/Linux)
        let sel_mods = SelectionModifiers::from_modifiers(modifiers);
        model.selection.select(id, sel_mods);
    })
    .hover_bg(BG_HOVER)
    .background_color(if selected { BG_SELECTED } else { Color::TRANSPARENT })
}
```

### Dropdown

Pick one value from a list:

```rust
use xilem_extras::xilem::dropdown_select::dropdown_select;

dropdown_select(
    model.size_index,
    vec!["Small".into(), "Medium".into(), "Large".into()],
    |model: &mut AppModel, _value: &str, index: usize| model.size_index = index,
)
```

A single button that opens a list of commands. For the menus of a window use the
[menu bar](#menu-bar):

```rust
use xilem_extras::xilem::menu_button::menu_button;
use xilem_extras::xilem::menu_items::{menu_item, separator};

menu_button(
    label("Actions"),
    (
        menu_item("Duplicate", |model: &mut AppModel| model.duplicate()),
        separator(),
        menu_item("Delete", |model: &mut AppModel| model.delete()),
    ),
)
```

### Context Menu

```rust
use xilem_extras::{context_menu, menu_item, separator};

context_menu(
    label("Right-click me"),
    (
        menu_item("Cut", |model: &mut AppModel| model.cut()),
        menu_item("Copy", |model| model.copy()),
        separator(),
        menu_item("Paste", |model| model.paste()),
    ),
)
```

### Menu Bar

`menu_host` wraps the app's content and draws the menu bar above it, the same on every
platform. The menu is plain data, rebuilt with the model, so check marks and disabled items
follow it. Choosing a command, or pressing its shortcut, calls the handler with its id:

```rust
use xilem_extras::xilem::menu_host::{LayoutItem, LayoutMenu, MenuLayout, Shortcut, menu_host};

let menu = MenuLayout::new(vec![
    LayoutMenu::new("File", vec![
        LayoutItem::command("new", "New").shortcut(Shortcut::primary('N')),
        LayoutItem::Separator,
        LayoutItem::command("quit", "Quit").shortcut(Shortcut::primary('Q')),
    ]),
    LayoutMenu::new("View", vec![
        LayoutItem::command("dark", "Dark Mode").checked(model.dark_mode),
        LayoutItem::submenu("Zoom", vec![
            LayoutItem::command("zoom_in", "Zoom In").shortcut(Shortcut::primary('=')),
        ]),
    ]),
]);

menu_host(menu, content, |model: &mut AppModel, id: &str| model.handle_command(id))
```

### List

```rust
use xilem_extras::xilem::list::{ListSection, RowAction, list};

list(|m: &AppModel| &m.contacts)
    .row(|contact, info| {
        // Build row view - clone data, don't borrow
        let name = contact.name.clone();
        flex_row((label(name),))
            .background_color(if info.selected { BG_SELECTED } else { Color::TRANSPARENT })
    })
    .label_for(|contact| contact.name.clone()) // type-to-jump
    .sections(vec![ListSection::new("Favorites", 0..3), ListSection::new("All", 3..n)])
    .selection(|m| &m.selection)
    .on_action(|m, action| match action {
        RowAction::Select(id, mods) => m.selection.select(id, mods),
        RowAction::Activate(id) => m.open_contact(&id),
        _ => {}
    })
    .build()
```

### Table

<img width="1012" height="744" alt="xilem_extras_gallery" src="https://github.com/user-attachments/assets/0404e161-7ef6-447d-b855-1c92d1741262" />


```rust
use xilem_extras::{table, table_cell, column, TableAction, Alignment};

table(
    &model.employees,
    &[
        column("name", "Name").flex(2.0).build(),
        column("department", "Department").flex(1.5).build(),
        column("salary", "Salary").fixed(100.0).align(Alignment::End).build(),
    ],
    &model.column_widths,
    &model.selection,
    &model.sort_order,
    // Row builder receives column widths for proper cell sizing
    |state, idx, is_selected, is_striped, widths| {
        let employee = &state.employees[idx];
        flex_row((
            // table_cell clips content to prevent overflow when columns are resized
            table_cell(label(employee.name.clone()).padding(4.0), widths[0]),
            table_cell(label(employee.department.clone()).padding(4.0), widths[1]),
            table_cell(label(format!("${:.0}", employee.salary)).padding(4.0), widths[2]),
        ))
        .background_color(if is_selected { BG_SELECTED } else { Color::TRANSPARENT })
    },
    |state, action| {
        match action {
            TableAction::Sort(col, dir) => state.sort_order = SortOrder::single(&col, dir),
            TableAction::Select(id, mods) => state.selection.select(id, mods),
            TableAction::Activate(id) => state.edit_employee(&id),
            TableAction::ColumnResized(key, width) => state.column_widths.set(&key, width),
        }
    },
)
```

The table uses the list's rows: the same keyboard navigation, and a typed letter jumps to the
next row whose cell in the sorted column (or the first column) starts with it.

## What mainline already has

Where [Xilem](https://github.com/linebender/xilem) offers the same thing, use it from there. The
counterparts here are deprecated and **will be removed in one of the next updates**:

| Deprecated here | Use from mainline |
| --- | --- |
| `synth_switch`, `SwitchWidget` | `xilem::views::switch`, `masonry::widgets::Switch` |
| `synth_radio`, `RadioWidget` | `xilem::views::radio_button`, `masonry::widgets::RadioButton` |
| `svg_icon`, `SvgIcon`, `SvgIconWidget` | `xilem::views::svg`, `masonry::widgets::Svg` |
| `DropdownSelect`, `SelectDropdown`, `SelectOptionItem` | `masonry::widgets::Selector`, `masonry::subwindows::SelectorMenu`, `masonry::widgets::SelectorItem` |

The `dropdown_select` view stays, as mainline has no Xilem view for its `Selector` yet. So does
`menu_button`: mainline has no button that opens a menu of commands.

Mainline's `svg` draws a bitmap at logical size and ignores the scale factor, so small icons are
blurry on Retina displays. For those, `vector_icon` draws with mainline's `canvas`, which stays
sharp. The chevron and the Rust logos use it.

`disclosure` may look like a duplicate of `masonry::widgets::DisclosureButton`, but that one flips
itself without telling the app and has no Xilem view yet. The tree needs both.

## Compatibility

- **Compatibility**: Xilem main branch (git)
- **Platforms**: Tested on macOS Tahoe 26.3.1

## Just Commands

```bash
just build   # Build the library
just run     # Run the widget gallery
just doc     # Generate documentation
just test    # Run tests
just lint    # Run clippy
```

## Coding Style

I try to conform to SOLID and DRY.
- DRY = Don't Repeat Yourself. Try to reuse code.
- SOLID
    - S: Single Responsibility Principle
    - O: Open Closed Principle
    - L: Liskov Substitution Principle
    - I: Interface Segregation Principle
    - D: Dependency Inversion Principle

Also code smells should be avoided:
- Avoid files containing more than 1000 lines of code. These are almost impossible to read.
- Try to keep functions brief so that they fit entirely on one screen
- Try to avoid indentation and deep nesting. To me, clean code is code that looks as though it’s been neatly aligned to the left with a ruler.
- I know that complexity plays a key role in computer science. And of course, that’s the top priority. But I also want programmers to develop a feel for the CPU. Even on a small scale, when processing small amounts of data, you can still write efficient code. I hate waste. I started learning IT on a Commodore 16. I just can’t help myself. I always feel sorry for the CPU.
- Try to write tests as if they were a document. Tests are also a form of documentation. They should therefore be readable as such.
- Avoid god objects. Objects which contain everything. Stable code is distributed. If god objects appear then probably the "Single Responsibility Principle" was violated somewhere else.
- Delete dead code. We work with git. It can be revived later.
- Avoid signatures with long parameter lists

I refer to "Refactoring. Improving the Design of Existing Code. Second Edition",  Martin Fowler,  Kent Beck, 2018.



## Author

Jacek Wisniowski

## Attribution

Built on [Xilem](https://github.com/linebender/xilem) by the Linebender team.

## Licence

This crate is licensed under the Apache License 2.0.

### Rust Logo (Optional Feature)

Rust logo SVG icons are available via the `rust-logos` feature:

```toml
[dependencies]
xilem_extras = { version = "0.0.2", features = ["rust-logos"] }
```

This provides the views `rust_logo_icon`, `rust_gear_icon`, `rust_logo_complete_icon`, and
`ferris_icon`. They take a height in logical pixels and a colour:

```rust
ferris_icon(13.0, color)
```

The Rust logo and Ferris mascot are from [rust-lang/rust-artwork](https://github.com/rust-lang/rust-artwork) 
and are licensed under [CC-BY (Creative Commons Attribution)](https://creativecommons.org/licenses/by/4.0/). 
If you enable this feature, you must comply with CC-BY requirements.

This software is provided as-is, without warranty. Use at your own risk.

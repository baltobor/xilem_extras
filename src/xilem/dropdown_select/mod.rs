//! Dropdown select — re-exports from masonry and xilem_masonry layers.

mod option_item;
#[allow(deprecated, reason = "kept until the deprecated widgets are removed")]
pub use option_item::SelectOptionItem;

#[allow(deprecated, reason = "kept until the deprecated widgets are removed")]
pub use crate::masonry::dropdown_select::{DropdownSelect, DropdownSelectAction, SelectDropdown};
pub use crate::xilem_masonry::dropdown_select::{DropdownSelectView, dropdown_select};

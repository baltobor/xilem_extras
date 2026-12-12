//! Masonry widget implementation for dropdown select.

pub mod dropdown;
pub mod widget;

#[allow(deprecated, reason = "kept until the deprecated widgets are removed")]
pub use dropdown::SelectDropdown;
#[allow(deprecated, reason = "kept until the deprecated widgets are removed")]
pub use widget::{DropdownSelect, DropdownSelectAction};

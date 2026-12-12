//! Masonry widget implementations for components.

pub mod chevron;
pub mod click_interceptor;
pub mod clipped;
pub mod group_box;
pub mod param_selector;
pub mod radio_widget;
pub mod row_button;
pub mod svg_icon;
pub mod switch_widget;

#[allow(deprecated, reason = "kept until the deprecated widgets are removed")]
pub use chevron::chevron;
pub use click_interceptor::ClickInterceptorWidget;
pub use clipped::ClippedWidget;
pub use group_box::{GroupBox, inverse_contrast_color};
pub use param_selector::{LabelAlign, ParamSelectorWidget};
#[allow(deprecated, reason = "kept until the deprecated widgets are removed")]
pub use radio_widget::{RadioToggled, RadioWidget};
pub use row_button::{RowButton, RowButtonPress};
#[allow(deprecated, reason = "kept until the deprecated widgets are removed")]
pub use svg_icon::{ScaleMode, SvgIcon, SvgIconWidget};
#[allow(deprecated, reason = "kept until the deprecated widgets are removed")]
pub use switch_widget::{SwitchToggled, SwitchWidget};

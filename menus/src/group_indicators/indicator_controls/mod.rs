use std::rc::Rc;

use iced::mouse::ScrollDelta;

use crate::group_indicators::{
    indicator_group_interaction::IndicatorGroupInteraction, toggle_control::SwitchPosition,
};

mod indicator_toggle_switch;

pub use self::indicator_toggle_switch::indicator_toggle_switch;

type AdjustByScroll<'view> = Rc<dyn Fn(ScrollDelta) -> IndicatorGroupInteraction + 'view>;

pub enum RowScroll<'view> {
    Inert,
    AdjustsValue(AdjustByScroll<'view>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndicatorPowerControl {
    Absent,
    Switch(SwitchPosition),
    StopGlyph,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndicatorPinning {
    Pinnable,
    Unpinnable,
    ForcedByConfig { setting_path: &'static str },
}

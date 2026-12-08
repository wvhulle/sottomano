use crate::group_indicators::toggle_control::SwitchPosition;

mod indicator_toggle_switch;

pub use self::indicator_toggle_switch::indicator_toggle_switch;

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

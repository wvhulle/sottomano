use std::borrow::Cow;

use sottomano_surfaces::glyph_icons::phosphor::{Phosphor, Weight};

use crate::group_indicators::{toggle_control::SwitchPresses, unit_switch::UnitSwitchFace};

pub const SUN_FOLLOW: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("Sun follow"),
    icon: Phosphor::SunHorizon(Weight::Regular),
    presses: SwitchPresses {
        turning_on: "warm the screen at sunset and cool it at sunrise again",
        turning_off: "stop shifting screen colour with the sun; keep the current temperature",
    },
};

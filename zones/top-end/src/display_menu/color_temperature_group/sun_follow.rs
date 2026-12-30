use std::{
    borrow::Cow,
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, IndicatorNode, Liveness, NodeGestures, Presence, PressStates, SectionNode,
        panel_node::PanelNode, press_states::PressOffer,
    },
    toggle_control::SwitchPresses,
    unit_switch::{ServiceReadiness, UnitSwitchFace, unit_switch_response},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    systemd_units_journal::{
        ScopedSystemdUnit, SystemdUnitScope,
        unit_active_state::{UnitActiveStateSource, UnitActivity},
    },
};
use sottomano_toml_config::Config;

use super::{ColorTemperatureGroup, ColorTemperatureIndicatorMessage, ColorTemperatureInput};

pub const SUN_FOLLOW: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("Sun follow"),
    presses: SwitchPresses {
        turning_on: "warm the screen at sunset and cool it at sunrise again",
        turning_off: "stop shifting screen colour with the sun; keep the current temperature",
    },
};

pub fn user_service(unit_name: String) -> ScopedSystemdUnit {
    ScopedSystemdUnit {
        scope: SystemdUnitScope::UserSession,
        unit_name,
    }
}

pub struct SunFollow {
    pub state: ChildState,
    pub sections: BTreeMap<SunFollowSection, SectionNode<SunFollow>>,
    pub press_states: PressStates<SunFollow, UnitActivity>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SunFollowSection {
    Service,
}

impl Default for SunFollow {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                SunFollowSection::Service,
                SectionNode::<SunFollow>::listed(
                    UnitActiveStateSource::NAME,
                    |_node, input, _config, _clock| {
                        input.readings.sun_follow.section(ServiceReadiness::Serving)
                    },
                ),
            )]),
            press_states: PressStates::<SunFollow, UnitActivity>::unit_switched(
                |_node, input| match input.readings.sun_follow.activity() {
                    Some(activity) => PressOffer::Offered(activity),
                    None => PressOffer::Unoffered,
                },
                SUN_FOLLOW.presses,
                |_node, activity, _input, _config| {
                    unit_switch_response(
                        activity,
                        ColorTemperatureIndicatorMessage::SunFollowPressed,
                    )
                },
            ),
        }
    }
}

impl Display for SunFollow {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&SUN_FOLLOW.name)
    }
}

impl Index<SunFollowSection> for SunFollow {
    type Output = SectionNode<SunFollow>;

    fn index(&self, section: SunFollowSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SunFollow {
    type ChildKey = SunFollowSection;
    type Child = SectionNode<SunFollow>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ColorTemperatureInput<'parent>;
    type Message = ColorTemperatureIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = SunFollowSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ColorTemperatureGroup> for SunFollow {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: ColorTemperatureInput<'_>, _clock: Clock) -> Presence {
        match input.readings.sun_follow.activity() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::SunHorizon(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: ColorTemperatureInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ColorTemperatureIndicatorMessage> {
        let look = match input
            .readings
            .sun_follow
            .switch_indicator(ServiceReadiness::Serving)
        {
            Some(indicator) => indicator.shown_status_look(),
            None => StatusLook::default(),
        };
        status_glyph(self.node_glyph(), look, config.theme.font.icon_size_px)
    }

    fn value<'node>(
        &'node self,
        input: ColorTemperatureInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ColorTemperatureIndicatorMessage> {
        ControlledValue::Uncontrolled(
            self.press_states
                .offered(self, input, config)
                .power_glyph()
                .view(config),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: ColorTemperatureInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, ColorTemperatureIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn subscription(
        &self,
        input: ColorTemperatureInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<ColorTemperatureIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => input
                .readings
                .sun_follow
                .subscription()
                .map(ColorTemperatureIndicatorMessage::SunFollow),
        }
    }
}

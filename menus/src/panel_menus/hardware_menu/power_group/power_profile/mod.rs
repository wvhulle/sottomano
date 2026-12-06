use sottomano_surfaces::{
    background_runtime::{background_work::own_bus_snapshot_subscription, clock::Clock},
    hover_cards::{MouseGesture, PressAction},
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::{
    SnapshotSource, battery_power_profiles::power_profiles_daemon::ProfileStatus,
};

use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorFace, IndicatorReadout, NodeIcon},
        panel_node::{
            ErasedNode, Held, Indicator, PanelNode, Press, Refresh, SharedSource, ValuePlace,
            ValueView,
        },
        slider_control::ControlMessage,
    },
    panel_menus::{
        hardware_menu::power_group::{PowerGroup, PowerInteraction, PowerMessage},
        menu_routing::PanelMenusMessage,
    },
};

mod cpu_tuning_sections;
pub(super) mod power_profile_control;
mod profile_status_sections;

use sottomano_system_readings::battery_power_profiles::cpu_tuning_platform_profile::CpuTuning;
use sottomano_toml_config::Config;

use self::{
    cpu_tuning_sections::cpu_tuning_sections, power_profile_control::PowerProfileInteraction,
};
use super::{PowerBusRequest, PowerRefreshedSource};

pub struct PowerProfile<'model> {
    pub power: &'model PowerGroup,
}

impl<'model> PanelNode<'model> for PowerProfile<'model> {
    type Message = PowerMessage;
    type Interaction = PowerInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::Named(self.power.power_profile.control.name.clone())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(self.power.power_profile.control.effective_icon())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let power = self.power;
        power
            .power_profile
            .hover_card()
            .into_iter()
            .chain(power.cpu_tuning.sections_described_by(cpu_tuning_sections))
            .map(ErasedNode::from)
            .chain([SharedSource::listed(CpuTuning::NAME, || {
                own_bus_snapshot_subscription::<CpuTuning, ()>((), |buses, ()| buses)
                    .map(PowerMessage::CpuTuningFetched)
                    .map(PanelMenusMessage::from)
            })])
            .collect()
    }
}

fn profile_control(control_message: ControlMessage) -> PowerInteraction {
    PowerInteraction::PowerProfile(PowerProfileInteraction::Control(control_message))
}

impl<'model> Indicator<'model> for PowerProfile<'model> {
    type Reading = ProfileStatus;

    fn reading(&self) -> Held<'model, ProfileStatus> {
        Held::from(&self.power.power_profile.status)
    }

    fn readout(
        &self,
        _status: &'model ProfileStatus,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        self.power
            .power_profile
            .control
            .indicator_readout(config.calendar.locale)
    }

    fn alert(
        &self,
        _status: &'model ProfileStatus,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        self.power
            .power_profile
            .control
            .alert(config.calendar.locale)
    }

    fn pressed(
        &self,
        _status: &'model ProfileStatus,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, PowerInteraction> {
        match gesture {
            MouseGesture::Scroll => self
                .power
                .power_profile
                .control
                .scroll_press(profile_control),
            MouseGesture::LeftClick | MouseGesture::MiddleClick | MouseGesture::RightClick => {
                Press::Inert
            }
        }
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.power.power_profile.control.press_actions()
    }

    fn value_view(
        &self,
        _status: &'model ProfileStatus,
        _face: &IndicatorFace,
        config: &'model Config,
        place: ValuePlace,
        _clock: Clock,
    ) -> ValueView<'model, PowerInteraction> {
        self.power
            .power_profile
            .control
            .value_view(config, place, profile_control)
    }

    fn refresh(&self, _config: &Config) -> Refresh<PowerMessage, PowerInteraction> {
        Refresh::Interaction(PowerInteraction::OnBuses(PowerBusRequest::Refresh(
            PowerRefreshedSource::Profile,
        )))
    }
}

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::network_connectivity::{
    modem_manager_mobile::MobileModems, network_manager_proxies::RadioPower,
};
use sottomano_toml_config::Config;

use super::{MobileModemsGroup, MobileModemsInteraction, MobileModemsMessage};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::NodeIcon,
    panel_node::{Held, Indicator, PanelNode, Press},
    toggle_control::SwitchPosition,
};
pub struct AllMobileRadiosSwitch {
    pub radio_power: RadioPower,
}

impl AllMobileRadiosSwitch {
    #[must_use]
    pub fn press_does(&self) -> &'static str {
        match self.radio_power {
            RadioPower::On => "turn all mobile radios off",
            RadioPower::Off => "turn all mobile radios on",
        }
    }

    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Status",
            dictionary_table([LabeledValue::new(
                "All mobile radios",
                self.radio_power.label(),
            )]),
        )]
    }
}

impl MobileModemsGroup {
    pub(super) fn any_radio_power(&self) -> RadioPower {
        let any_radio_on = self.mobile_modems.get().is_some_and(|mobile_modems| {
            mobile_modems
                .modems
                .iter()
                .any(|modem| modem.radio_power() == RadioPower::On)
        });
        if any_radio_on {
            RadioPower::On
        } else {
            RadioPower::Off
        }
    }

    pub(super) fn all_radios_hover_card(&self, radio_power: RadioPower) -> Vec<Section> {
        self.mobile_modems
            .hover_card_with(AllMobileRadiosSwitch { radio_power }.hover_card())
    }
}

pub struct AllMobileRadios<'model> {
    pub mobile_modems: &'model MobileModemsGroup,
}

impl<'model> PanelNode<'model> for AllMobileRadios<'model> {
    type Message = MobileModemsMessage;
    type Interaction = MobileModemsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("All mobile radios")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(match self.mobile_modems.any_radio_power() {
            RadioPower::On => Phosphor::CellSignalFull(Weight::Regular).into(),
            RadioPower::Off => Phosphor::CellSignalSlash(Weight::Regular).into(),
        })
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.mobile_modems
            .all_radios_hover_card(self.mobile_modems.any_radio_power())
    }
}

impl<'model> Indicator<'model> for AllMobileRadios<'model> {
    type Reading = MobileModems;

    fn reading(&self) -> Held<'model, MobileModems> {
        Held::from(&self.mobile_modems.mobile_modems)
    }

    fn alert(
        &self,
        _modems: &'model MobileModems,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            "All mobile radios",
            StatusLook::from(SwitchPosition::from(self.mobile_modems.any_radio_power())),
        )
    }

    fn pressed(
        &self,
        _modems: &'model MobileModems,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, Self::Interaction> {
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: self.mobile_modems.any_radio_power().into(),
                does: AllMobileRadiosSwitch {
                    radio_power: self.mobile_modems.any_radio_power(),
                }
                .press_does(),
                interaction: MobileModemsInteraction::ToggleAllRadios,
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}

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
use sottomano_system_readings::{
    SnapshotSource, network_connectivity::network_manager_proxies::RadioPower,
};
use sottomano_toml_config::Config;

use super::{
    WifiAdaptersGroup, WifiAdaptersInteraction, WifiAdaptersMessage, details_card_sources,
};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::NodeIcon,
        panel_node::{ErasedNode, Held, Indicator, PanelNode, Press, SharedSource},
        toggle_control::SwitchPosition,
    },
    panel_menus::network_menu::wifi_adapters_group::{Wifi, WifiDetails},
};

pub struct AllWifiRadiosSwitch {
    pub radio_power: RadioPower,
}

impl AllWifiRadiosSwitch {
    #[must_use]
    pub fn press_does(&self) -> &'static str {
        match self.radio_power {
            RadioPower::On => "turn all Wi-Fi radios off",
            RadioPower::Off => "turn all Wi-Fi radios on",
        }
    }

    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Radio power",
            dictionary_table([LabeledValue::new(
                "All Wi-Fi radios",
                self.radio_power.label(),
            )]),
        )]
    }
}

pub struct AllWifiRadios<'model> {
    pub wifi_adapters: &'model WifiAdaptersGroup,
    pub wifi: &'model Wifi,
}

impl<'model> PanelNode<'model> for AllWifiRadios<'model> {
    type Message = WifiAdaptersMessage;
    type Interaction = WifiAdaptersInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed("All Wi-Fi radios")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(match self.wifi.radio_power {
            RadioPower::On => Phosphor::WifiHigh(Weight::Regular).into(),
            RadioPower::Off => Phosphor::WifiSlash(Weight::Regular).into(),
        })
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        self.wifi_adapters
            .wifi
            .hover_card_with(
                AllWifiRadiosSwitch {
                    radio_power: self.wifi.radio_power,
                }
                .hover_card(),
            )
            .into_iter()
            .map(ErasedNode::from)
            .chain([SharedSource::listed(
                WifiDetails::NAME,
                details_card_sources,
            )])
            .collect()
    }
}

impl<'model> Indicator<'model> for AllWifiRadios<'model> {
    type Reading = Wifi;

    fn reading(&self) -> Held<'model, Wifi> {
        Held::from(&self.wifi_adapters.wifi)
    }

    fn alert(&self, _wifi: &'model Wifi, _config: &'model Config, _clock: Clock) -> IndicatorAlert {
        IndicatorAlert::new(
            "All Wi-Fi radios",
            StatusLook::from(SwitchPosition::from(self.wifi.radio_power)),
        )
    }

    fn pressed(
        &self,
        _wifi: &'model Wifi,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, Self::Interaction> {
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: self.wifi.radio_power.into(),
                does: AllWifiRadiosSwitch {
                    radio_power: self.wifi.radio_power,
                }
                .press_does(),
                interaction: WifiAdaptersInteraction::ToggleAllRadios,
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}

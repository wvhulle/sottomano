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
    SnapshotSource,
    network_connectivity::{
        network_manager_proxies::{LinkPhase, RadioPower},
        wifi_connection::{AdapterAddressing, WifiAdapter, WifiAdapterDetails},
    },
};
use sottomano_toml_config::Config;

use super::{
    WifiAdaptersGroup, WifiAdaptersInteraction, WifiAdaptersMessage, details_card_sources,
};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::NodeIcon,
        panel_node::{ErasedNode, Held, Indicator, PanelNode, Presence, Press, SharedSource},
    },
    panel_menus::network_menu::{
        interface_address_sections::link_stats_section,
        wifi_adapters_group::{Wifi, WifiDetails},
    },
};

pub struct AdapterConnectionSwitch<'view> {
    pub adapter: &'view WifiAdapter,
}

impl AdapterConnectionSwitch<'_> {
    #[must_use]
    pub fn press_does(&self) -> &'static str {
        if self.adapter.link_state == LinkPhase::Up {
            "disconnect this Wi-Fi adapter"
        } else {
            "connect this Wi-Fi adapter"
        }
    }

    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Adapter",
            dictionary_table([
                LabeledValue::new("Interface Name", self.adapter.device.as_str()),
                LabeledValue::new("Connection", self.adapter.link_state.label()),
            ]),
        )]
    }
}

pub fn adapter_radio_stats_sections(details: &WifiAdapterDetails) -> Vec<Section> {
    let AdapterAddressing::Addressed(addressing) = &details.addressing else {
        return Vec::new();
    };
    vec![link_stats_section(
        "Radio",
        "Radio Speed",
        addressing.bitrate,
        addressing.mtu,
        addressing.fault_counters,
    )]
}

pub struct AdapterConnection<'model> {
    pub wifi_adapters: &'model WifiAdaptersGroup,
    pub wifi: &'model Wifi,
    pub adapter: &'model WifiAdapter,
}

impl<'model> PanelNode<'model> for AdapterConnection<'model> {
    type Message = WifiAdaptersMessage;
    type Interaction = WifiAdaptersInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed("Connection")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(if self.adapter.link_state == LinkPhase::Up {
            Phosphor::ToggleRight(Weight::Regular).into()
        } else {
            Phosphor::ToggleLeft(Weight::Regular).into()
        })
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        self.wifi_adapters
            .wifi
            .hover_card_with(
                AdapterConnectionSwitch {
                    adapter: self.adapter,
                }
                .hover_card(),
            )
            .into_iter()
            .chain(
                self.wifi_adapters
                    .adapter_detail_sections(&self.adapter.device, adapter_radio_stats_sections),
            )
            .map(ErasedNode::from)
            .chain([SharedSource::listed(
                WifiDetails::NAME,
                details_card_sources,
            )])
            .collect()
    }
}

impl<'model> Indicator<'model> for AdapterConnection<'model> {
    type Reading = Wifi;

    fn reading(&self) -> Held<'model, Wifi> {
        Held::from(&self.wifi_adapters.wifi)
    }

    fn listed(&self, _wifi: &'model Wifi) -> Presence {
        if self.wifi.radio_power == RadioPower::On {
            Presence::Listed
        } else {
            Presence::Unlisted
        }
    }

    fn alert(&self, _wifi: &'model Wifi, _config: &'model Config, _clock: Clock) -> IndicatorAlert {
        IndicatorAlert::new("Connection", StatusLook::from(self.adapter.link_state))
    }

    fn pressed(
        &self,
        _wifi: &'model Wifi,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, Self::Interaction> {
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: self.adapter.link_state.into(),
                does: AdapterConnectionSwitch {
                    adapter: self.adapter,
                }
                .press_does(),
                interaction: WifiAdaptersInteraction::ToggleAdapter(self.adapter.device.clone()),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}

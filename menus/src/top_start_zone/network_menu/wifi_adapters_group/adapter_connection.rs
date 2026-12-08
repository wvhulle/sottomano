use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{
            Caption, Section, SectionBadge, SectionBody, SectionContent, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_wifi_adapter;
use sottomano_system_readings::network_connectivity::{
    network_manager_proxies::{LinkPhase, RadioPower},
    wifi_connection::{AdapterAddressing, WifiAdapterDetails},
};
use sottomano_toml_config::Config;

use super::wifi_adapter::WifiAdapterReadings;
use crate::{
    group_indicators::node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode, Presence,
    },
    top_start_zone::network_menu::interface_address_sections::link_stats_rows,
};

fn adapter_radio_stats_section(details: &WifiAdapterDetails) -> SectionBody {
    let AdapterAddressing::Addressed(addressing) = &details.addressing else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the adapter is disconnected".into()),
        };
    };
    SectionBody::from(dictionary_table(link_stats_rows(
        "Radio Speed",
        addressing.bitrate,
        addressing.mtu,
        addressing.fault_counters,
    )))
}

pub struct AdapterConnection {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum AdapterConnectionMessage {
    Toggle(String),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AdapterConnectionMessage {
    fn from(message: NodeStateMessage) -> Self {
        AdapterConnectionMessage::State(message)
    }
}

impl AdapterConnection {
    pub const NAME: &str = "Connection";

    pub fn presence(&self, readings: &WifiAdapterReadings) -> Presence {
        match readings.radio_power {
            RadioPower::On => Presence::Listed,
            RadioPower::Off => Presence::Unlisted,
        }
    }
}

impl PanelNode for AdapterConnection {
    type Message = AdapterConnectionMessage;
    type FromParent<'parent> = &'parent WifiAdapterReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, AdapterConnectionMessage> {
        let readings = from_parent;
        let link_state = readings.adapter.link_state;
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: match link_state {
                    LinkPhase::Up => "disconnect this Wi-Fi adapter",
                    LinkPhase::Switching | LinkPhase::Down => "connect this Wi-Fi adapter",
                }
                .into(),
                response: GestureResponse::Switches {
                    position: link_state.into(),
                    message: AdapterConnectionMessage::Toggle(readings.adapter.device.clone()),
                },
            }],
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, AdapterConnectionMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node WifiAdapterReadings,
            gestures: &NodeGestures<'node, AdapterConnectionMessage>,
        ) -> Element<'node, AdapterConnectionMessage> {
            readings
                .freshness
                .value(&readings.adapter)
                .view(config, |_| gestures.power_glyph().view(config))
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &WifiAdapterReadings,
        ) -> Element<'node, AdapterConnectionMessage> {
            let glyph = match readings.adapter.link_state {
                LinkPhase::Up => Phosphor::ToggleRight(Weight::Regular),
                LinkPhase::Switching | LinkPhase::Down => Phosphor::ToggleLeft(Weight::Regular),
            };
            status_glyph(
                glyph.into(),
                StatusLook::from(readings.adapter.link_state),
                config.theme.font.icon_size_px,
            )
        }

        let gestures = self.gestures(config, from_parent);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, from_parent))
                        .value(value_view(config, from_parent, &gestures))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![
                    icon_view(config, from_parent),
                    value_view(config, from_parent, &gestures)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent, &gestures),
        }
    }

    fn update(
        &mut self,
        message: AdapterConnectionMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<AdapterConnectionMessage> {
        match message {
            AdapterConnectionMessage::Toggle(adapter_device) => logged_failure_task(
                format!("toggle Wi-Fi adapter {adapter_device}"),
                async move { toggle_wifi_adapter(&adapter_device).await },
            )
            .into(),
            AdapterConnectionMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for AdapterConnection {
    fn name(&self) -> NodeName {
        NodeName::fixed(Self::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent;
        let sections = [
            Section {
                title: "Adapter",
                badge: SectionBadge::ShellBuilt,
                body: SectionBody::from(dictionary_table([
                    LabeledValue::new("Interface Name", readings.adapter.device.as_str()),
                    LabeledValue::new("Connection", readings.adapter.link_state.label()),
                ])),
            },
            readings.adapter_detail_section(adapter_radio_stats_section),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}

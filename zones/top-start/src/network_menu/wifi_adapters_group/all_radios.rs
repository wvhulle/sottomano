use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{
            Section, SectionBadge, SectionBody, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_wifi_radio;
use sottomano_system_readings::network_connectivity::network_manager_proxies::RadioPower;
use sottomano_toml_config::Config;

use super::wifi_adapter::WifiAdapterReadings;

pub(super) const ALL_WIFI_RADIOS_NAME: &str = "All Wi-Fi radios";

pub struct AllWifiRadios {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum AllWifiRadiosMessage {
    Toggle,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AllWifiRadiosMessage {
    fn from(message: NodeStateMessage) -> Self {
        AllWifiRadiosMessage::State(message)
    }
}

impl AllWifiRadios {}

impl PanelNode for AllWifiRadios {
    type Message = AllWifiRadiosMessage;
    type FromParent<'parent> = &'parent WifiAdapterReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, AllWifiRadiosMessage> {
        let readings = from_parent;
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: match readings.radio_power {
                    RadioPower::On => "turn all Wi-Fi radios off",
                    RadioPower::Off => "turn all Wi-Fi radios on",
                }
                .into(),
                response: GestureResponse::Switches {
                    position: readings.radio_power.into(),
                    message: AllWifiRadiosMessage::Toggle,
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
    ) -> Element<'node, AllWifiRadiosMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node WifiAdapterReadings,
            gestures: &NodeGestures<'node, AllWifiRadiosMessage>,
        ) -> Element<'node, AllWifiRadiosMessage> {
            readings
                .freshness
                .value(&readings.radio_power)
                .view(config, |_| gestures.power_glyph().view(config))
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &WifiAdapterReadings,
        ) -> Element<'node, AllWifiRadiosMessage> {
            let glyph = match readings.radio_power {
                RadioPower::On => Phosphor::WifiHigh(Weight::Regular),
                RadioPower::Off => Phosphor::WifiSlash(Weight::Regular),
            };
            status_glyph(
                glyph.into(),
                StatusLook::from(SwitchPosition::from(readings.radio_power)),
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
        message: AllWifiRadiosMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<AllWifiRadiosMessage> {
        match message {
            AllWifiRadiosMessage::Toggle => {
                logged_failure_task("toggle all Wi-Fi radios".to_owned(), toggle_wifi_radio())
                    .into()
            }
            AllWifiRadiosMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for AllWifiRadios {
    fn name(&self) -> NodeName {
        NodeName::fixed(ALL_WIFI_RADIOS_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent;
        let sections = {
            vec![Section {
                title: "Radio power",
                badge: SectionBadge::ShellBuilt,
                body: SectionBody::from(dictionary_table([LabeledValue::new(
                    ALL_WIFI_RADIOS_NAME,
                    readings.radio_power.label(),
                )])),
            }]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}

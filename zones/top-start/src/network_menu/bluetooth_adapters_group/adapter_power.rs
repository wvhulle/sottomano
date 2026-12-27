use corredo::popovers::{ControlledValue, MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState,
        NodeAction, NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_key::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_commands::network_connectivity::bluez_bluetooth_commands::toggle_adapter_power;
use sottomano_system_readings::{
    network_connectivity::bluez_bluetooth::AdapterPower,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;
use zbus::OwnedObjectPath;

use super::{adapter_radio::power_description, bluetooth_adapter::BluetoothAdapterRowFromParent};
use crate::network_menu::discovery_freshness::DiscoveryFreshness;

pub(super) const BLUETOOTH_POWER_NAME: &str = "Bluetooth power";

fn power_status_look(power: &AdapterPower) -> StatusLook {
    match power {
        AdapterPower::SwitchingOn | AdapterPower::SwitchingOff => StatusLook {
            activity: Activity::Pending,
            ..StatusLook::default()
        },
        AdapterPower::Off => StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        },
        AdapterPower::On(_) => StatusLook::default(),
    }
}

pub struct AdapterPowerControl {
    pub system_bus: BusLink<SystemBus>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum AdapterPowerMessage {
    Toggle(OwnedObjectPath),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AdapterPowerMessage {
    fn from(message: NodeStateMessage) -> Self {
        AdapterPowerMessage::State(message)
    }
}

impl PanelNode for AdapterPowerControl {
    type Message = AdapterPowerMessage;
    type FromParent<'parent> = BluetoothAdapterRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, AdapterPowerMessage> {
        let row_input = from_parent;
        let power = &row_input.adapter.power;
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: match power {
                    AdapterPower::On(_) | AdapterPower::SwitchingOn => {
                        "turn this Bluetooth adapter off"
                    }
                    AdapterPower::Off | AdapterPower::SwitchingOff => {
                        "turn this Bluetooth adapter on"
                    }
                }
                .into(),
                response: GestureResponse::Switches {
                    position: SwitchPosition::from(power),
                    message: AdapterPowerMessage::Toggle(row_input.adapter.object_path.clone()),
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
    ) -> Element<'node, AdapterPowerMessage> {
        fn value_view<'node>(
            config: &'node Config,
            row_input: BluetoothAdapterRowFromParent<'node>,
            gestures: &NodeGestures<'node, AdapterPowerMessage>,
        ) -> ControlledValue<'node, AdapterPowerMessage> {
            DiscoveryFreshness::from(row_input.discovery)
                .value(row_input.adapter)
                .controlled_view(config, |adapter| ControlledValue::Controlled {
                    reading: panel_text(&config.theme.font, power_description(&adapter.power))
                        .into(),
                    control: gestures.power_glyph().view(config),
                })
        }

        fn icon_view<'node>(
            config: &Config,
            row_input: BluetoothAdapterRowFromParent<'_>,
        ) -> Element<'node, AdapterPowerMessage> {
            status_glyph(
                Phosphor::Power(Weight::Regular).into(),
                power_status_look(&row_input.adapter.power),
                config.theme.font.icon_size_px,
            )
        }

        let gestures = self.gestures(config, from_parent);
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, from_parent))
                        .controlled_value(value_view(config, from_parent, &gestures))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![
                    icon_view(config, from_parent),
                    value_view(config, from_parent, &gestures)
                        .joined(config.theme.spacing.item_gap)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => {
                value_view(config, from_parent, &gestures).joined(config.theme.spacing.item_gap)
            }
        }
    }

    fn update(
        &mut self,
        message: AdapterPowerMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<AdapterPowerMessage> {
        match message {
            AdapterPowerMessage::Toggle(adapter) => {
                let BusLink::Connected(system_bus) = &self.system_bus else {
                    return NodeAction::None;
                };
                logged_failure_task(
                    "toggle Bluetooth adapter".to_owned(),
                    toggle_adapter_power(system_bus.clone(), adapter),
                )
                .into()
            }
            AdapterPowerMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }
}

impl CardedNode for AdapterPowerControl {
    fn name(&self) -> NodeName {
        NodeName::fixed(BLUETOOTH_POWER_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let row_input = from_parent;
        let sections = {
            vec![row_input.discovery.titled_section("Status", |_| {
                SectionBody::from(dictionary_table([
                    LabeledValue::new("Adapter", row_input.adapter.controller_name.as_str()),
                    LabeledValue::new("Power", power_description(&row_input.adapter.power)),
                ]))
            })]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}

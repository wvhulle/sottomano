use std::{borrow::Cow, net::IpAddr};

use corredo::popovers::{ControlledValue, MenuRow, MenuRowContent};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    toggle_control::SwitchPresses,
    unit_switch::{UnitSwitch, UnitSwitchFace, UnitSwitchMessage, activity_text},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_key::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    container_runtime_facts::{ContainerMemoryUse, ContainerStartTime},
    nspawn_containers::machined_nspawn_containers::{
        NspawnContainer, NspawnContainersReadoutSource,
    },
    system_protocol_clients::dbus_desktop_buses::{ScopeBus, SystemBus},
    systemd_units_journal::{ScopedSystemdUnit, SystemdUnitScope, unit_active_state::UnitActivity},
};
use sottomano_toml_config::Config;

use crate::virtualization_menu::row_power::{power_switched, unit_switch_gestures};

const CONTAINER_SWITCH_FACE: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("Container"),
    icon: Phosphor::ShippingContainer(Weight::Regular),
    presses: SwitchPresses {
        turning_on: "start the container",
        turning_off: "stop the container",
    },
};

fn preferred_address(ip_addresses: &[IpAddr]) -> Option<&IpAddr> {
    ip_addresses
        .iter()
        .find(|ip_address| ip_address.is_ipv4())
        .or_else(|| ip_addresses.first())
}

fn container_glyph() -> IconGlyph {
    Phosphor::ShippingContainer(Weight::Regular).into()
}

pub enum ServiceSwitch {
    Controlled {
        service_name: String,
        unit_switch: Box<UnitSwitch>,
    },
    Uncontrolled,
}

impl ServiceSwitch {
    pub(super) fn new(container: &NspawnContainer, system_bus: &BusLink<SystemBus>) -> Self {
        match container.controllable_service() {
            Some(service_name) => ServiceSwitch::Controlled {
                service_name: service_name.to_owned(),
                unit_switch: Box::new(UnitSwitch::new(
                    ScopedSystemdUnit {
                        scope: SystemdUnitScope::SystemWide,
                        unit_name: service_name.to_owned(),
                    },
                    CONTAINER_SWITCH_FACE,
                    system_bus.clone().into_scope(ScopeBus::SystemWide),
                )),
            },
            None => ServiceSwitch::Uncontrolled,
        }
    }
}

pub struct NspawnContainerRow {
    pub container: NspawnContainer,
    pub service_switch: ServiceSwitch,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum NspawnContainerMessage {
    Pressed,
    Switch(UnitSwitchMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for NspawnContainerMessage {
    fn from(message: NodeStateMessage) -> Self {
        NspawnContainerMessage::State(message)
    }
}

impl NspawnContainerRow {
    #[must_use]
    pub fn adopt(self, container: NspawnContainer, system_bus: &BusLink<SystemBus>) -> Self {
        let service_switch = match container.controllable_service() {
            Some(wanted) => match &self.service_switch {
                ServiceSwitch::Controlled { service_name, .. } if service_name == wanted => {
                    self.service_switch
                }
                _ => ServiceSwitch::new(&container, system_bus),
            },
            None => ServiceSwitch::new(&container, system_bus),
        };
        Self {
            container,
            service_switch,
            ..self
        }
    }

    fn shown_activity(&self) -> UnitActivity {
        match &self.service_switch {
            ServiceSwitch::Controlled { unit_switch, .. } => {
                unit_switch.activity().unwrap_or(self.container.activity)
            }
            ServiceSwitch::Uncontrolled => self.container.activity,
        }
    }

    fn look(&self) -> StatusLook {
        match self.shown_activity() {
            UnitActivity::Running => StatusLook::default(),
            UnitActivity::Starting | UnitActivity::Stopping => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
            UnitActivity::Stopped => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    fn label(&self) -> Option<String> {
        match self.shown_activity() {
            UnitActivity::Running => self
                .container
                .registered_machine()
                .and_then(|registered_machine| preferred_address(&registered_machine.ip_addresses))
                .map(ToString::to_string),
            activity => Some(activity_text(activity).to_owned()),
        }
    }

    #[must_use]
    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, NspawnContainerMessage> {
        status_glyph(
            container_glyph(),
            self.look(),
            config.theme.font.icon_size_px,
        )
    }

    #[must_use]
    pub fn value_view<'node>(
        &self,
        config: &Config,
        readout: &LatestSourceValue<NspawnContainersReadoutSource>,
    ) -> ControlledValue<'node, NspawnContainerMessage> {
        let label: Element<'node, NspawnContainerMessage> = match self.label() {
            Some(text) if !text.is_empty() => panel_text(&config.theme.font, text).into(),
            Some(_) | None => Space::new().into(),
        };
        power_switched(config, label, self.gestures(config, readout).power_glyph())
    }
}

impl PanelNode for NspawnContainerRow {
    type Message = NspawnContainerMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<NspawnContainersReadoutSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NspawnContainerMessage> {
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            container_glyph(),
                            self.look(),
                            config.theme.font.icon_size_px,
                        ))
                        .controlled_value(self.value_view(config, from_parent))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(
                    self.value_view(config, from_parent)
                        .joined(config.theme.spacing.item_gap),
                )
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self
                .value_view(config, from_parent)
                .joined(config.theme.spacing.item_gap),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, NspawnContainerMessage> {
        match &self.service_switch {
            ServiceSwitch::Controlled { unit_switch, .. } => {
                unit_switch_gestures(unit_switch, NspawnContainerMessage::Pressed)
            }
            ServiceSwitch::Uncontrolled => NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        message: NspawnContainerMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NspawnContainerMessage> {
        match (message, &mut self.service_switch) {
            (NspawnContainerMessage::State(message), service_switch) => {
                if let ServiceSwitch::Controlled { unit_switch, .. } = service_switch {
                    unit_switch.adopt_buses(&message);
                }
                self.state.update(message, parent_state)
            }
            (NspawnContainerMessage::Pressed, ServiceSwitch::Controlled { unit_switch, .. }) => {
                unit_switch
                    .press()
                    .map(NspawnContainerMessage::Switch)
                    .into()
            }
            (
                NspawnContainerMessage::Switch(switch_message),
                ServiceSwitch::Controlled { unit_switch, .. },
            ) => unit_switch
                .update(switch_message, clock)
                .map(NspawnContainerMessage::Switch)
                .into(),
            (
                NspawnContainerMessage::Pressed | NspawnContainerMessage::Switch(_),
                ServiceSwitch::Uncontrolled,
            ) => NodeAction::None,
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<NspawnContainerMessage> {
        match (&self.service_switch, self.state.liveness(parent_state)) {
            (ServiceSwitch::Uncontrolled, _) | (_, Liveness::Closed) => Subscription::none(),
            (ServiceSwitch::Controlled { unit_switch, .. }, _) => unit_switch
                .subscription()
                .map(NspawnContainerMessage::Switch),
        }
    }
}

impl CardedNode for NspawnContainerRow {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.container.machine_name.clone()))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            let mut detail_entries = vec![LabeledValue::new(
                "State",
                activity_text(self.shown_activity()),
            )];
            if !self.container.unit_name.is_empty() {
                detail_entries.push(LabeledValue::new("Unit", self.container.unit_name.clone()));
            }
            if let Some(registered_machine) = self.container.registered_machine() {
                detail_entries.extend(
                    registered_machine
                        .ip_addresses
                        .iter()
                        .map(|ip_address| LabeledValue::new("Address", ip_address.to_string())),
                );
                if let ContainerStartTime::StartedAt(started_at) = registered_machine.started_at {
                    match clock.wall.duration_since(started_at) {
                        Ok(uptime) => {
                            detail_entries
                                .push(LabeledValue::new("Uptime", ValueCell::duration(uptime)));
                        }
                        Err(clock_skew) => tracing::debug!(
                            unit = %self.container.unit_name,
                            error = %clock_skew,
                            "nspawn container start time lies ahead"
                        ),
                    }
                }
                if let ContainerMemoryUse::Measured(memory_in_use) =
                    registered_machine.memory_in_use
                {
                    detail_entries.push(LabeledValue::new("Memory use", memory_in_use.to_string()));
                }
                detail_entries.push(LabeledValue::new(
                    "Leader PID",
                    registered_machine.leader_pid.to_string(),
                ));
                if !registered_machine.root_directory.as_os_str().is_empty() {
                    detail_entries.push(LabeledValue::new(
                        "Root",
                        registered_machine.root_directory.display().to_string(),
                    ));
                }
            }
            vec![from_parent.titled_section("Container", |_| {
                SectionBody::from(dictionary_table(detail_entries))
            })]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}

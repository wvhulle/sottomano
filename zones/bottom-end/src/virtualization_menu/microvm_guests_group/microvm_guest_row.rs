use std::borrow::Cow;

use corredo::{
    popovers::{ControlledValue, MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, Liveness,
        NodeAction, NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    process_usage_cells::{approximate_memory_text, uptime_entry},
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
        value_cells::LabeledValue,
    },
    indicator_group_key::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_commands::{
    microvm_guests::press_guest_power_button, sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    container_run_state::ContainerRunState,
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    microvm_guests::{
        EnclosingUnit, MicrovmGuest, MicrovmGuestListing, MicrovmGuestListingsSource,
        MicrovmGuestsSource, MicrovmUnit, MicrovmUnitsSource,
        hypervisor_command_lines::{GuestKernelImage, HypervisorApiSocket},
        power_button_socket,
    },
    system_protocol_clients::dbus_desktop_buses::{ScopeBus, SystemBus},
    systemd_units_journal::{ScopedSystemdUnit, SystemdUnitScope, unit_active_state::UnitActivity},
};
use sottomano_toml_config::Config;

use crate::virtualization_menu::row_power::{
    power_change_task, power_switched, unit_switch_gestures,
};

const MICROVM_SWITCH_FACE: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("microvm.nix guest"),
    icon: Phosphor::Lightning(Weight::Regular),
    presses: SwitchPresses {
        turning_on: "start the microVM",
        turning_off: "stop the microVM",
    },
};

fn guest_glyph() -> IconGlyph {
    Phosphor::Lightning(Weight::Regular).into()
}

#[derive(Debug, Clone)]
pub enum ManagedGuest {
    Running(Box<MicrovmGuest>),
    NotRunning,
}

#[derive(Debug, Clone)]
pub enum MicrovmRecord {
    Unit {
        unit: MicrovmUnit,
        managed_guest: ManagedGuest,
    },
    Guest(Box<MicrovmGuest>),
    Listed(MicrovmGuestListing),
}

impl MicrovmRecord {
    #[must_use]
    pub fn name(&self) -> String {
        match self {
            MicrovmRecord::Unit { unit, .. } => unit.instance_name.clone(),
            MicrovmRecord::Guest(machine) => machine.listing.machine_name.clone(),
            MicrovmRecord::Listed(listing) => listing.machine_name.clone(),
        }
    }
}

pub enum GuestSwitch {
    Unit(Box<UnitSwitch>),
    Unswitched,
}

impl GuestSwitch {
    pub(super) fn new(record: &MicrovmRecord, system_bus: &BusLink<SystemBus>) -> Self {
        match record {
            MicrovmRecord::Unit { unit, .. } => GuestSwitch::Unit(Box::new(UnitSwitch::new(
                ScopedSystemdUnit {
                    scope: SystemdUnitScope::SystemWide,
                    unit_name: unit.unit_name.clone(),
                },
                MICROVM_SWITCH_FACE,
                system_bus.clone().into_scope(ScopeBus::SystemWide),
            ))),
            MicrovmRecord::Guest(_) | MicrovmRecord::Listed(_) => GuestSwitch::Unswitched,
        }
    }
}

fn guest_entries(machine: &MicrovmGuest, clock: Clock) -> Vec<LabeledValue> {
    let mut detail_entries = vec![
        LabeledValue::new("Hypervisor", machine.hypervisor.product_name()),
        LabeledValue::new("Memory use", approximate_memory_text(machine.memory_in_use)),
    ];
    if let GuestMemorySize::Configured(guest_memory) = machine.launch.guest_memory {
        detail_entries.push(LabeledValue::new("Guest memory", guest_memory.to_string()));
    }
    if let GuestCoreCount::Configured(guest_cores) = machine.launch.guest_cores {
        detail_entries.push(LabeledValue::new("Cores", guest_cores.to_string()));
    }
    detail_entries.extend(uptime_entry(clock, machine.started_at));
    if let EnclosingUnit::Service(unit_name) = &machine.enclosing_unit {
        detail_entries.push(LabeledValue::new("Unit", unit_name.clone()));
    }
    if let GuestKernelImage::Booted(kernel) = &machine.launch.kernel {
        detail_entries.push(LabeledValue::new("Kernel", kernel.display().to_string()));
    }
    if let HypervisorApiSocket::Listening(api_socket) = &machine.launch.api_socket {
        detail_entries.push(LabeledValue::new(
            "API socket",
            api_socket.display().to_string(),
        ));
    }
    detail_entries.push(LabeledValue::new("PID", machine.listing.pid.to_string()));
    detail_entries
}

#[derive(Clone, Copy)]
pub struct MicrovmGroupReadings<'parent> {
    pub units: &'parent LatestSourceValue<MicrovmUnitsSource>,
    pub detail: &'parent LatestSourceValue<MicrovmGuestsSource>,
    pub listings: &'parent LatestSourceValue<MicrovmGuestListingsSource>,
}

pub struct MicrovmGuestRow {
    pub record: MicrovmRecord,
    pub guest_switch: GuestSwitch,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum MicrovmGuestMessage {
    Pressed,
    Switch(UnitSwitchMessage),
    PowerRefused(GuestPowerError),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for MicrovmGuestMessage {
    fn from(message: NodeStateMessage) -> Self {
        MicrovmGuestMessage::State(message)
    }
}

impl MicrovmGuestRow {
    #[must_use]
    pub fn adopt(self, record: MicrovmRecord, system_bus: &BusLink<SystemBus>) -> Self {
        let guest_switch = match (&self.guest_switch, &record) {
            (GuestSwitch::Unit(_), MicrovmRecord::Unit { .. }) => self.guest_switch,
            _ => GuestSwitch::new(&record, system_bus),
        };
        Self {
            record,
            guest_switch,
            ..self
        }
    }

    fn unit_activity(&self) -> UnitActivity {
        match &self.guest_switch {
            GuestSwitch::Unit(unit_switch) => {
                unit_switch.activity().unwrap_or(UnitActivity::Stopped)
            }
            GuestSwitch::Unswitched => UnitActivity::Stopped,
        }
    }

    fn look(&self) -> StatusLook {
        match &self.record {
            MicrovmRecord::Unit {
                managed_guest: ManagedGuest::NotRunning,
                ..
            } => match self.unit_activity() {
                UnitActivity::Running => StatusLook::default(),
                UnitActivity::Starting | UnitActivity::Stopping => StatusLook {
                    activity: Activity::Pending,
                    ..StatusLook::default()
                },
                UnitActivity::Stopped => StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
            },
            MicrovmRecord::Listed(_) => ContainerRunState::Running.into(),
            MicrovmRecord::Unit { .. } | MicrovmRecord::Guest(_) => StatusLook::default(),
        }
    }

    fn label(&self) -> String {
        match &self.record {
            MicrovmRecord::Unit {
                managed_guest: ManagedGuest::Running(machine),
                ..
            }
            | MicrovmRecord::Guest(machine) => approximate_memory_text(machine.memory_in_use),
            MicrovmRecord::Unit {
                managed_guest: ManagedGuest::NotRunning,
                ..
            } => activity_text(self.unit_activity()).to_owned(),
            MicrovmRecord::Listed(_) => ContainerRunState::Running.label().to_owned(),
        }
    }

    #[must_use]
    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, MicrovmGuestMessage> {
        status_glyph(guest_glyph(), self.look(), config.theme.font.icon_size_px)
    }

    #[must_use]
    pub fn value_view<'node>(
        &self,
        config: &Config,
        group_readings: MicrovmGroupReadings<'_>,
    ) -> ControlledValue<'node, MicrovmGuestMessage> {
        power_switched(
            config,
            panel_text(&config.theme.font, self.label()).into(),
            self.gestures(config, group_readings).power_glyph(),
        )
    }
}

impl PanelNode for MicrovmGuestRow {
    type Message = MicrovmGuestMessage;
    type FromParent<'parent> = MicrovmGroupReadings<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, MicrovmGuestMessage> {
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            guest_glyph(),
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
    ) -> NodeGestures<'node, MicrovmGuestMessage> {
        match (&self.guest_switch, &self.record) {
            (GuestSwitch::Unit(unit_switch), _) => {
                unit_switch_gestures(unit_switch, MicrovmGuestMessage::Pressed)
            }
            (GuestSwitch::Unswitched, MicrovmRecord::Guest(machine))
                if power_button_socket(machine).is_some() =>
            {
                NodeGestures {
                    gestures: vec![NodeGesture {
                        gesture: MouseGesture::LeftClick,
                        does: Cow::Borrowed("press the guest's power button"),
                        response: GestureResponse::Stops(MicrovmGuestMessage::Pressed),
                    }],
                }
            }
            (GuestSwitch::Unswitched, _) => NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        message: MicrovmGuestMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<MicrovmGuestMessage> {
        match (message, &mut self.guest_switch) {
            (MicrovmGuestMessage::State(message), guest_switch) => {
                if let GuestSwitch::Unit(unit_switch) = guest_switch {
                    unit_switch.adopt_buses(&message);
                }
                self.state.update(message, parent_state)
            }
            (MicrovmGuestMessage::Pressed, GuestSwitch::Unit(unit_switch)) => {
                unit_switch.press().map(MicrovmGuestMessage::Switch).into()
            }
            (MicrovmGuestMessage::Switch(switch_message), GuestSwitch::Unit(unit_switch)) => {
                unit_switch
                    .update(switch_message, clock)
                    .map(MicrovmGuestMessage::Switch)
                    .into()
            }
            (MicrovmGuestMessage::Pressed, GuestSwitch::Unswitched) => {
                let MicrovmRecord::Guest(machine) = &self.record else {
                    return NodeAction::None;
                };
                let Some(api_socket) = power_button_socket(machine).cloned() else {
                    return NodeAction::None;
                };
                let hypervisor = machine.hypervisor;
                NodeAction::Run(power_change_task(
                    async move { press_guest_power_button(hypervisor, &api_socket).await },
                    MicrovmGuestMessage::PowerRefused,
                ))
            }
            (MicrovmGuestMessage::PowerRefused(refusal), _) => {
                tracing::warn!(error = %refusal, "microvm power button refused");
                NodeAction::None
            }
            (MicrovmGuestMessage::Switch(_), GuestSwitch::Unswitched) => NodeAction::None,
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<MicrovmGuestMessage> {
        match (&self.guest_switch, self.state.liveness(parent_state)) {
            (GuestSwitch::Unswitched, _) | (_, Liveness::Closed) => Subscription::none(),
            (GuestSwitch::Unit(unit_switch), _) => {
                unit_switch.subscription().map(MicrovmGuestMessage::Switch)
            }
        }
    }
}

impl CardedNode for MicrovmGuestRow {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.record.name()))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            match &self.record {
                MicrovmRecord::Unit {
                    managed_guest: ManagedGuest::Running(machine),
                    ..
                }
                | MicrovmRecord::Guest(machine) => {
                    vec![from_parent.detail.titled_section("Machine", |_| {
                        SectionBody::from(dictionary_table(guest_entries(machine, clock)))
                    })]
                }
                MicrovmRecord::Unit {
                    unit,
                    managed_guest: ManagedGuest::NotRunning,
                } => vec![from_parent.units.titled_section("Status", |_| {
                    SectionBody::from(dictionary_table([
                        LabeledValue::new("State", activity_text(self.unit_activity())),
                        LabeledValue::new("Unit", unit.unit_name.clone()),
                    ]))
                })],
                MicrovmRecord::Listed(_) => {
                    vec![from_parent.listings.titled_section("Status", |_| {
                        SectionBody::from(dictionary_table([LabeledValue::new(
                            "State",
                            ContainerRunState::Running.label(),
                        )]))
                    })]
                }
            }
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}

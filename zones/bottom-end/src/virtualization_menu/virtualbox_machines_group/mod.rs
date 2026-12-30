use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{ChildEvent, KeyedGroupMessage, NodeAction},
    process_usage_cells::{approximate_memory_text, uptime_entry},
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{latest_source_value::LatestSourceValue, value_cells::LabeledValue},
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_group_keys::VirtualizationGroupKey,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_commands::{
    sink_write_errors::GuestPowerError,
    virtualbox_machines::{press_virtualbox_power_button, virtualbox_machine_launch},
};
use sottomano_system_readings::{
    Source,
    container_run_state::ContainerRunState,
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    virtualbox_machines::{
        RegisteredVirtualBoxMachine, VirtualBoxFrontend, VirtualBoxMachine,
        VirtualBoxMachineListing, VirtualBoxMachineListings, VirtualBoxMachineListingsSource,
        VirtualBoxMachineProbe, VirtualBoxMachineProbeSource, VirtualBoxMachinesSource,
        VirtualBoxSettingsFile,
    },
};

use crate::virtualization_menu::{
    container_family_group::{
        ContainerFamily, ContainerFamilyGroup, ContainerFamilyMessage, MemberLabel, MemberReading,
    },
    guest_power::{GuestPower, GuestPowerMessage, PowerPress, PowerPressText},
    menu_routing::VirtualizationMenuMessage,
};

#[derive(Debug, Clone)]
pub struct VirtualBoxFamily;

pub type VirtualBoxMachinesGroup = ContainerFamilyGroup<VirtualBoxFamily>;
pub type VirtualBoxMachinesMessage = ContainerFamilyMessage<VirtualBoxFamily>;

#[derive(Debug, Clone)]
pub enum VirtualBoxMember {
    Running(VirtualBoxMachineListing),
    Stopped(RegisteredVirtualBoxMachine),
    Detailed(VirtualBoxMachine),
}

impl VirtualBoxMember {
    const fn run_state(&self) -> ContainerRunState {
        match self {
            VirtualBoxMember::Running(_) | VirtualBoxMember::Detailed(_) => {
                ContainerRunState::Running
            }
            VirtualBoxMember::Stopped(_) => ContainerRunState::Stopped,
        }
    }
}

fn detailed_entries(machine: &VirtualBoxMachine, clock: Clock) -> Vec<LabeledValue> {
    let mut detail_entries = vec![
        LabeledValue::new(
            "Window",
            match machine.frontend {
                VirtualBoxFrontend::Headless => "headless",
                VirtualBoxFrontend::Windowed => "own window",
            },
        ),
        LabeledValue::new("Memory use", approximate_memory_text(machine.memory_in_use)),
    ];
    if let GuestMemorySize::Configured(guest_memory) = machine.guest_memory {
        detail_entries.push(LabeledValue::new("Guest memory", guest_memory.to_string()));
    }
    if let GuestCoreCount::Configured(guest_cores) = machine.guest_cores {
        detail_entries.push(LabeledValue::new("Cores", guest_cores.to_string()));
    }
    detail_entries.extend(uptime_entry(clock, machine.started_at));
    if let VirtualBoxSettingsFile::Found(settings_file) = &machine.settings_file {
        detail_entries.push(LabeledValue::new(
            "Settings",
            settings_file.display().to_string(),
        ));
    }
    detail_entries.extend([
        LabeledValue::new("Machine", machine.listing.machine_reference.clone()),
        LabeledValue::new("PID", machine.listing.pid.to_string()),
    ]);
    detail_entries
}

impl ContainerFamily for VirtualBoxFamily {
    type Probe = VirtualBoxMachineProbeSource;
    type Listings = VirtualBoxMachineListingsSource;
    type Detail = VirtualBoxMachinesSource;
    type Member = VirtualBoxMember;
    type PowerRequest = String;

    const FAMILY: IndicatorGroupFamily = IndicatorGroupFamily::VirtualBoxMachines;
    const DETAIL_TITLE: &'static str = "Machine";
    const POWER_PRESSES: &'static [PowerPressText] = &[
        PowerPressText {
            press: PowerPress::SwitchesOff,
            does: "press the guest's power button",
        },
        PowerPressText {
            press: PowerPress::SwitchesOn,
            does: "start the machine",
        },
    ];

    fn discovered_glyph() -> IconGlyph {
        IconGlyph::SimpleIcon(SimpleIcon::VirtualBox)
    }

    fn probe_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(VirtualBoxMachineProbeSource).map(ContainerFamilyMessage::Probe)
    }

    fn listings_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(VirtualBoxMachineListingsSource).map(ContainerFamilyMessage::Listings)
    }

    fn detail_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(VirtualBoxMachinesSource).map(ContainerFamilyMessage::Detail)
    }

    fn receive_probe(
        probe: &mut LatestSourceValue<Self::Probe>,
        outcome: Result<<Self::Probe as Source>::Value, <Self::Probe as Source>::SourceError>,
        clock: Clock,
    ) {
        probe.receive(outcome, clock);
    }

    fn receive_listings(
        listings: &mut LatestSourceValue<Self::Listings>,
        outcome: Result<<Self::Listings as Source>::Value, <Self::Listings as Source>::SourceError>,
        clock: Clock,
    ) {
        listings.receive(outcome, clock);
    }

    fn receive_detail(
        detail: &mut LatestSourceValue<Self::Detail>,
        outcome: Result<<Self::Detail as Source>::Value, <Self::Detail as Source>::SourceError>,
        clock: Clock,
    ) {
        detail.receive(outcome, clock);
    }

    fn running_count(probe: &VirtualBoxMachineProbe) -> usize {
        probe.running_count
    }

    fn members(
        listings: &VirtualBoxMachineListings,
        detail: &LatestSourceValue<VirtualBoxMachinesSource>,
    ) -> Vec<VirtualBoxMember> {
        let running: Vec<VirtualBoxMember> = match detail.get() {
            Some(detail) if !detail.is_empty() => detail
                .iter()
                .cloned()
                .map(VirtualBoxMember::Detailed)
                .collect(),
            Some(_) | None => listings
                .listings
                .iter()
                .cloned()
                .map(VirtualBoxMember::Running)
                .collect(),
        };
        running
            .into_iter()
            .chain(
                listings
                    .stopped_machines
                    .iter()
                    .cloned()
                    .map(VirtualBoxMember::Stopped),
            )
            .collect()
    }

    fn member_name(member: &VirtualBoxMember) -> String {
        match member {
            VirtualBoxMember::Running(listing) => {
                format!("{} pid {}", listing.machine_name, listing.pid)
            }
            VirtualBoxMember::Detailed(machine) => {
                format!(
                    "{} pid {}",
                    machine.listing.machine_name, machine.listing.pid
                )
            }
            VirtualBoxMember::Stopped(machine) => {
                format!("{} {}", machine.machine_name, machine.machine_uuid)
            }
        }
    }

    fn member_look(member: &VirtualBoxMember) -> StatusLook {
        member.run_state().into()
    }

    fn member_label(member: &VirtualBoxMember) -> MemberLabel {
        MemberLabel::Labeled(match member {
            VirtualBoxMember::Detailed(machine) => approximate_memory_text(machine.memory_in_use),
            VirtualBoxMember::Running(_) | VirtualBoxMember::Stopped(_) => {
                member.run_state().label().to_owned()
            }
        })
    }

    fn member_reading(member: &VirtualBoxMember) -> MemberReading {
        match member {
            VirtualBoxMember::Running(_) | VirtualBoxMember::Stopped(_) => MemberReading::Listed,
            VirtualBoxMember::Detailed(_) => MemberReading::Detailed,
        }
    }

    fn member_entries(member: &VirtualBoxMember, clock: Clock) -> Vec<LabeledValue> {
        match member {
            VirtualBoxMember::Running(listing) => vec![
                LabeledValue::new("State", member.run_state().label()),
                LabeledValue::new("Machine", listing.machine_reference.clone()),
                LabeledValue::new("PID", listing.pid.to_string()),
            ],
            VirtualBoxMember::Stopped(machine) => vec![
                LabeledValue::new("State", member.run_state().label()),
                LabeledValue::new("UUID", machine.machine_uuid.clone()),
            ],
            VirtualBoxMember::Detailed(machine) => detailed_entries(machine, clock),
        }
    }

    fn member_power(member: &VirtualBoxMember) -> GuestPower<String> {
        match member {
            VirtualBoxMember::Running(listing) => {
                GuestPower::SwitchedOn(listing.machine_reference.clone())
            }
            VirtualBoxMember::Detailed(machine) => {
                GuestPower::SwitchedOn(machine.listing.machine_reference.clone())
            }
            VirtualBoxMember::Stopped(machine) => {
                GuestPower::SwitchedOff(machine.machine_uuid.clone())
            }
        }
    }

    async fn stop(machine_reference: String) -> Result<(), GuestPowerError> {
        press_virtualbox_power_button(&machine_reference).await
    }

    fn start(machine_uuid: String) -> NodeAction<ChildEvent<GuestPowerMessage>> {
        virtualbox_machine_launch(machine_uuid).into()
    }
}

impl From<KeyedGroupMessage<VirtualizationGroupKey, ContainerFamilyMessage<VirtualBoxFamily>>>
    for VirtualizationMenuMessage
{
    fn from(
        keyed: KeyedGroupMessage<VirtualizationGroupKey, ContainerFamilyMessage<VirtualBoxFamily>>,
    ) -> Self {
        VirtualizationMenuMessage::VirtualBoxMachines(keyed.message)
    }
}

impl TryFrom<VirtualizationMenuMessage> for ContainerFamilyMessage<VirtualBoxFamily> {
    type Error = VirtualizationMenuMessage;

    fn try_from(message: VirtualizationMenuMessage) -> Result<Self, VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::VirtualBoxMachines(message) => Ok(message),
            other => Err(other),
        }
    }
}

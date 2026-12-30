use std::path::PathBuf;

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    node_tree::KeyedGroupMessage,
    process_usage_cells::{approximate_memory_text, uptime_entry},
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{latest_source_value::LatestSourceValue, value_cells::LabeledValue},
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_group_keys::VirtualizationGroupKey,
};
use sottomano_system_commands::{
    sink_write_errors::GuestPowerError, vmware_machines::stop_vmware_machine,
};
use sottomano_system_readings::{
    Source,
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    vmware_machines::{
        VmwareGuestOs, VmwareMachine, VmwareMachineListing, VmwareMachineListingsSource,
        VmwareMachineProbe, VmwareMachineProbeSource, VmwareMachinesSource,
    },
};

use crate::virtualization_menu::{
    container_family_group::{
        ContainerFamily, ContainerFamilyGroup, ContainerFamilyMessage, MemberLabel, MemberReading,
    },
    guest_power::{GuestPower, PowerPress, PowerPressText},
    menu_routing::VirtualizationMenuMessage,
};

#[derive(Debug, Clone)]
pub struct VmwareFamily;

pub type VmwareMachinesGroup = ContainerFamilyGroup<VmwareFamily>;
pub type VmwareMachinesMessage = ContainerFamilyMessage<VmwareFamily>;

#[derive(Debug, Clone)]
pub enum VmwareMember {
    Listed(VmwareMachineListing),
    Detailed(VmwareMachine),
}

impl VmwareMember {
    fn listing(&self) -> &VmwareMachineListing {
        match self {
            VmwareMember::Listed(listing) => listing,
            VmwareMember::Detailed(machine) => &machine.listing,
        }
    }
}

fn detailed_entries(machine: &VmwareMachine, clock: Clock) -> Vec<LabeledValue> {
    let mut detail_entries = vec![LabeledValue::new(
        "Memory use",
        approximate_memory_text(machine.memory_in_use),
    )];
    if let VmwareGuestOs::Declared(guest_os) = &machine.guest_os {
        detail_entries.push(LabeledValue::new("Guest", guest_os.clone()));
    }
    if let GuestMemorySize::Configured(guest_memory) = machine.guest_memory {
        detail_entries.push(LabeledValue::new("Guest memory", guest_memory.to_string()));
    }
    if let GuestCoreCount::Configured(guest_cores) = machine.guest_cores {
        detail_entries.push(LabeledValue::new("Cores", guest_cores.to_string()));
    }
    detail_entries.extend(uptime_entry(clock, machine.started_at));
    detail_entries.extend([
        LabeledValue::new(
            "Configuration",
            machine.listing.configuration_file.display().to_string(),
        ),
        LabeledValue::new("PID", machine.listing.pid.to_string()),
    ]);
    detail_entries
}

impl ContainerFamily for VmwareFamily {
    type Probe = VmwareMachineProbeSource;
    type Listings = VmwareMachineListingsSource;
    type Detail = VmwareMachinesSource;
    type Member = VmwareMember;
    type PowerRequest = PathBuf;

    const FAMILY: IndicatorGroupFamily = IndicatorGroupFamily::VmwareMachines;
    const DETAIL_TITLE: &'static str = "Machine";
    const POWER_PRESSES: &'static [PowerPressText] = &[PowerPressText {
        press: PowerPress::Stops,
        does: "shut the machine down",
    }];

    fn discovered_glyph() -> IconGlyph {
        Phosphor::Desktop(Weight::Regular).into()
    }

    fn probe_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(VmwareMachineProbeSource).map(ContainerFamilyMessage::Probe)
    }

    fn listings_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(VmwareMachineListingsSource).map(ContainerFamilyMessage::Listings)
    }

    fn detail_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(VmwareMachinesSource).map(ContainerFamilyMessage::Detail)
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

    fn running_count(probe: &VmwareMachineProbe) -> usize {
        probe.running_count
    }

    fn members(
        listings: &Vec<VmwareMachineListing>,
        detail: &LatestSourceValue<VmwareMachinesSource>,
    ) -> Vec<VmwareMember> {
        match detail.get() {
            Some(detail) if !detail.is_empty() => {
                detail.iter().cloned().map(VmwareMember::Detailed).collect()
            }
            Some(_) | None => listings.iter().cloned().map(VmwareMember::Listed).collect(),
        }
    }

    fn member_name(member: &VmwareMember) -> String {
        member.listing().machine_name.clone()
    }

    fn member_label(member: &VmwareMember) -> MemberLabel {
        MemberLabel::Labeled(match member {
            VmwareMember::Listed(_) => "running".to_owned(),
            VmwareMember::Detailed(machine) => approximate_memory_text(machine.memory_in_use),
        })
    }

    fn member_reading(member: &VmwareMember) -> MemberReading {
        match member {
            VmwareMember::Listed(_) => MemberReading::Listed,
            VmwareMember::Detailed(_) => MemberReading::Detailed,
        }
    }

    fn member_entries(member: &VmwareMember, clock: Clock) -> Vec<LabeledValue> {
        match member {
            VmwareMember::Listed(listing) => vec![
                LabeledValue::new("State", "running"),
                LabeledValue::new("PID", listing.pid.to_string()),
            ],
            VmwareMember::Detailed(machine) => detailed_entries(machine, clock),
        }
    }

    fn member_power(member: &VmwareMember) -> GuestPower<PathBuf> {
        GuestPower::Stoppable(member.listing().configuration_file.clone())
    }

    async fn stop(configuration_file: PathBuf) -> Result<(), GuestPowerError> {
        stop_vmware_machine(&configuration_file).await
    }
}

impl From<KeyedGroupMessage<VirtualizationGroupKey, ContainerFamilyMessage<VmwareFamily>>>
    for VirtualizationMenuMessage
{
    fn from(
        keyed: KeyedGroupMessage<VirtualizationGroupKey, ContainerFamilyMessage<VmwareFamily>>,
    ) -> Self {
        VirtualizationMenuMessage::VmwareMachines(keyed.message)
    }
}

impl TryFrom<VirtualizationMenuMessage> for ContainerFamilyMessage<VmwareFamily> {
    type Error = VirtualizationMenuMessage;

    fn try_from(message: VirtualizationMenuMessage) -> Result<Self, VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::VmwareMachines(message) => Ok(message),
            other => Err(other),
        }
    }
}

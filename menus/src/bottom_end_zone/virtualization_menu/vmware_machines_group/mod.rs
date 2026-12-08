use std::path::PathBuf;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBadge, SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_commands::{
    sink_write_errors::GuestPowerError, vmware_machines::stop_vmware_machine,
};
use sottomano_system_readings::{
    container_family_snapshots::{FamilyDetails, FamilyListings},
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    vmware_machines::{VmwareGuestOs, VmwareMachine, VmwareMachineListing, VmwareMachineProbe},
};

use crate::{
    bottom_end_zone::virtualization_menu::{
        container_family_group::{
            ContainerFamily, ContainerFamilyGroup, ContainerFamilyMessage, MemberLabel,
        },
        row_power::{PowerHints, RowPower},
    },
    group_indicators::{
        process_usage_cells::{approximate_memory_text, uptime_entry},
        subscribed_snapshot::SubscribedSnapshot,
    },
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

fn detailed_sections(machine: &VmwareMachine, clock: Clock) -> Vec<Section> {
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
    vec![Section {
        title: "Machine",
        badge: SectionBadge::ShellBuilt,
        body: SectionBody::from(dictionary_table(detail_entries)),
    }]
}

impl ContainerFamily for VmwareFamily {
    type Probe = VmwareMachineProbe;
    type Listings = FamilyListings<VmwareMachineListing>;
    type Detail = FamilyDetails<VmwareMachine>;
    type Member = VmwareMember;
    type PowerRequest = PathBuf;

    const FAMILY: IndicatorGroupFamily = IndicatorGroupFamily::VmwareMachines;
    const GROUP_NAME: &'static str = "VMware machines";
    const POWER_HINTS: PowerHints = PowerHints {
        stopping: "shut the machine down",
        starting: "start",
    };

    fn group_glyph() -> IconGlyph {
        Phosphor::Desktop(Weight::Regular).into()
    }

    fn running_count(probe: &VmwareMachineProbe) -> usize {
        probe.running_count
    }

    fn members(
        listings: &FamilyListings<VmwareMachineListing>,
        detail: &SubscribedSnapshot<FamilyDetails<VmwareMachine>>,
    ) -> Vec<VmwareMember> {
        match detail.get() {
            Some(detail) if !detail.details.is_empty() => detail
                .details
                .iter()
                .cloned()
                .map(VmwareMember::Detailed)
                .collect(),
            Some(_) | None => listings
                .listings
                .iter()
                .cloned()
                .map(VmwareMember::Listed)
                .collect(),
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

    fn member_sections(member: &VmwareMember, clock: Clock) -> Vec<Section> {
        match member {
            VmwareMember::Listed(listing) => vec![Section {
                title: "Status",
                badge: SectionBadge::ShellBuilt,
                body: SectionBody::from(dictionary_table([
                    LabeledValue::new("State", "running"),
                    LabeledValue::new("PID", listing.pid.to_string()),
                ])),
            }],
            VmwareMember::Detailed(machine) => detailed_sections(machine, clock),
        }
    }

    fn member_power(member: &VmwareMember) -> RowPower<PathBuf> {
        RowPower::Stoppable(member.listing().configuration_file.clone())
    }

    async fn stop(configuration_file: PathBuf) -> Result<(), GuestPowerError> {
        stop_vmware_machine(&configuration_file).await
    }
}

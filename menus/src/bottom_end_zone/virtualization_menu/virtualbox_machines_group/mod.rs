use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{Section, SectionBadge, SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::IndicatorGroupFamily,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_commands::{
    sink_write_errors::GuestPowerError,
    virtualbox_machines::{press_virtualbox_power_button, start_virtualbox_machine},
};
use sottomano_system_readings::{
    container_family_snapshots::FamilyDetails,
    container_run_state::ContainerRunState,
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    virtualbox_machines::{
        RegisteredVirtualBoxMachine, VirtualBoxFrontend, VirtualBoxMachine,
        VirtualBoxMachineListing, VirtualBoxMachineListings, VirtualBoxMachineProbe,
        VirtualBoxSettingsFile,
    },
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

fn detailed_sections(machine: &VirtualBoxMachine, clock: Clock) -> Vec<Section> {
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
    vec![Section {
        title: "Machine",
        badge: SectionBadge::ShellBuilt,
        body: SectionBody::from(dictionary_table(detail_entries)),
    }]
}

impl ContainerFamily for VirtualBoxFamily {
    type Probe = VirtualBoxMachineProbe;
    type Listings = VirtualBoxMachineListings;
    type Detail = FamilyDetails<VirtualBoxMachine>;
    type Member = VirtualBoxMember;
    type PowerRequest = String;

    const FAMILY: IndicatorGroupFamily = IndicatorGroupFamily::VirtualBoxMachines;
    const GROUP_NAME: &'static str = "VirtualBox machines";
    const POWER_HINTS: PowerHints = PowerHints {
        stopping: "press the guest's power button",
        starting: "start the machine",
    };

    fn group_glyph() -> IconGlyph {
        IconGlyph::SimpleIcon(SimpleIcon::VirtualBox)
    }

    fn running_count(probe: &VirtualBoxMachineProbe) -> usize {
        probe.running_count
    }

    fn members(
        listings: &VirtualBoxMachineListings,
        detail: &SubscribedSnapshot<FamilyDetails<VirtualBoxMachine>>,
    ) -> Vec<VirtualBoxMember> {
        let running: Vec<VirtualBoxMember> = match detail.get() {
            Some(detail) if !detail.details.is_empty() => detail
                .details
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

    fn member_sections(member: &VirtualBoxMember, clock: Clock) -> Vec<Section> {
        let state_entry = LabeledValue::new("State", member.run_state().label());
        match member {
            VirtualBoxMember::Detailed(machine) => detailed_sections(machine, clock),
            VirtualBoxMember::Running(listing) => vec![Section {
                title: "Status",
                badge: SectionBadge::ShellBuilt,
                body: SectionBody::from(dictionary_table([
                    state_entry,
                    LabeledValue::new("Machine", listing.machine_reference.clone()),
                    LabeledValue::new("PID", listing.pid.to_string()),
                ])),
            }],
            VirtualBoxMember::Stopped(machine) => vec![Section {
                title: "Status",
                badge: SectionBadge::ShellBuilt,
                body: SectionBody::from(dictionary_table([
                    state_entry,
                    LabeledValue::new("UUID", machine.machine_uuid.clone()),
                ])),
            }],
        }
    }

    fn member_power(member: &VirtualBoxMember) -> RowPower<String> {
        match member {
            VirtualBoxMember::Running(listing) => {
                RowPower::SwitchedOn(listing.machine_reference.clone())
            }
            VirtualBoxMember::Detailed(machine) => {
                RowPower::SwitchedOn(machine.listing.machine_reference.clone())
            }
            VirtualBoxMember::Stopped(machine) => {
                RowPower::SwitchedOff(machine.machine_uuid.clone())
            }
        }
    }

    async fn stop(machine_reference: String) -> Result<(), GuestPowerError> {
        press_virtualbox_power_button(&machine_reference).await
    }

    async fn start(machine_uuid: String) -> Result<(), GuestPowerError> {
        start_virtualbox_machine(&machine_uuid).await
    }
}

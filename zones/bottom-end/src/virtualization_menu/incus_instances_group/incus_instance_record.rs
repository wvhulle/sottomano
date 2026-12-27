use sottomano_panel_nodes::group_indicators::process_usage_cells::approximate_memory_text;
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    container_run_state::{ContainerRunState, RunChange},
    container_runtime_facts::ContainerMemoryUse,
    incus_instances::{
        DaemonInstance, DaemonInstanceListing, DaemonInstanceListingsSource, DaemonInstancesSource,
        InstanceDaemon, InstanceImageDescription, InstanceKind,
    },
};
use sottomano_toml_config::severity::Severity;

use crate::virtualization_menu::guest_power::GuestPower;

fn kind_text(kind: InstanceKind) -> &'static str {
    match kind {
        InstanceKind::Container => "container",
        InstanceKind::VirtualMachine => "virtual machine",
    }
}

fn instance_glyph(kind: InstanceKind) -> IconGlyph {
    match kind {
        InstanceKind::Container => Phosphor::Package(Weight::Regular).into(),
        InstanceKind::VirtualMachine => Phosphor::DesktopTower(Weight::Regular).into(),
    }
}

fn daemon_instance_name(
    instance_daemon: InstanceDaemon,
    project_name: &str,
    instance_name: &str,
) -> String {
    let in_project = match project_name {
        "default" => instance_name.to_owned(),
        _ => format!("{instance_name} in {project_name}"),
    };
    match instance_daemon {
        InstanceDaemon::Incus => in_project,
        InstanceDaemon::Lxd => format!("{in_project} on LXD"),
    }
}

#[derive(Debug, Clone)]
pub enum IncusRecord {
    Detailed {
        instance_daemon: InstanceDaemon,
        instance: DaemonInstance,
        details: LatestSourceValue<DaemonInstancesSource>,
    },
    Listed {
        instance_daemon: InstanceDaemon,
        listing: DaemonInstanceListing,
        listings: LatestSourceValue<DaemonInstanceListingsSource>,
    },
    Unreadable {
        instance_daemon: InstanceDaemon,
        listings: LatestSourceValue<DaemonInstanceListingsSource>,
        failure_label: &'static str,
        failure_text: String,
    },
}

impl IncusRecord {
    pub(super) fn listing(&self) -> Option<&DaemonInstanceListing> {
        match self {
            IncusRecord::Detailed { instance, .. } => Some(&instance.listing),
            IncusRecord::Listed { listing, .. } => Some(listing),
            IncusRecord::Unreadable { .. } => None,
        }
    }

    #[must_use]
    pub fn name(&self) -> String {
        match self {
            IncusRecord::Detailed {
                instance_daemon,
                instance: DaemonInstance { listing, .. },
                ..
            }
            | IncusRecord::Listed {
                instance_daemon,
                listing,
                ..
            } => daemon_instance_name(
                *instance_daemon,
                &listing.project_name,
                &listing.instance_name,
            ),
            IncusRecord::Unreadable {
                instance_daemon, ..
            } => instance_daemon.product_name().to_owned(),
        }
    }

    pub(super) fn glyph(&self) -> IconGlyph {
        match self.listing() {
            Some(listing) => instance_glyph(listing.kind),
            None => Phosphor::Package(Weight::Regular).into(),
        }
    }

    pub(super) fn look(&self) -> StatusLook {
        match self.listing() {
            Some(listing) => listing.run_state.into(),
            None => StatusLook {
                severity: Severity::Critical,
                activity: Activity::Off,
            },
        }
    }

    pub(super) fn power(&self) -> GuestPower<RunChange> {
        match self.listing().map(|listing| listing.run_state) {
            Some(ContainerRunState::Running) => GuestPower::SwitchedOn(RunChange::Stop),
            Some(ContainerRunState::Stopped) => GuestPower::SwitchedOff(RunChange::Start),
            None => GuestPower::Unpowered,
        }
    }

    pub(super) fn label(&self) -> Option<String> {
        match self {
            IncusRecord::Detailed { instance, .. }
                if instance.listing.run_state == ContainerRunState::Running =>
            {
                instance
                    .global_addresses
                    .first()
                    .cloned()
                    .or(match instance.memory_in_use {
                        ContainerMemoryUse::Measured(memory_in_use) => {
                            Some(approximate_memory_text(memory_in_use))
                        }
                        ContainerMemoryUse::Unaccounted => None,
                    })
            }
            IncusRecord::Detailed { instance, .. } => {
                Some(instance.listing.status_text.to_lowercase())
            }
            IncusRecord::Listed { listing, .. } => Some(listing.status_text.to_lowercase()),
            IncusRecord::Unreadable { failure_label, .. } => Some((*failure_label).to_owned()),
        }
    }

    pub(super) fn entries(&self) -> Vec<LabeledValue> {
        match self {
            IncusRecord::Detailed {
                instance_daemon,
                instance,
                ..
            } => {
                let memory_entry = match instance.memory_in_use {
                    ContainerMemoryUse::Measured(memory_in_use) => vec![LabeledValue::new(
                        "Memory use",
                        approximate_memory_text(memory_in_use),
                    )],
                    ContainerMemoryUse::Unaccounted => Vec::new(),
                };
                let image_entry = match &instance.image_description {
                    InstanceImageDescription::Described(image_description) => {
                        vec![LabeledValue::new("Image", image_description.clone())]
                    }
                    InstanceImageDescription::Undescribed => Vec::new(),
                };
                listing_entries(*instance_daemon, &instance.listing)
                    .into_iter()
                    .chain(memory_entry)
                    .chain(
                        instance.global_addresses.iter().map(|global_address| {
                            LabeledValue::new("Address", global_address.clone())
                        }),
                    )
                    .chain(image_entry)
                    .collect()
            }
            IncusRecord::Listed {
                instance_daemon,
                listing,
                ..
            } => listing_entries(*instance_daemon, listing),
            IncusRecord::Unreadable {
                instance_daemon,
                failure_text,
                ..
            } => vec![
                LabeledValue::new("Problem", failure_text.clone()),
                LabeledValue::new(
                    "Socket",
                    instance_daemon.socket_path().display().to_string(),
                ),
            ],
        }
    }

    pub(super) fn titled_section(&self, title: &'static str) -> Section {
        let body = SectionBody::from(dictionary_table(self.entries()));
        match self {
            IncusRecord::Detailed { details, .. } => details.titled_section(title, |_details| body),
            IncusRecord::Listed { listings, .. } | IncusRecord::Unreadable { listings, .. } => {
                listings.titled_section(title, |_listings| body)
            }
        }
    }
}

fn listing_entries(
    instance_daemon: InstanceDaemon,
    listing: &DaemonInstanceListing,
) -> Vec<LabeledValue> {
    vec![
        LabeledValue::new("Kind", kind_text(listing.kind)),
        LabeledValue::new("Status", listing.status_text.clone()),
        LabeledValue::new("Daemon", instance_daemon.product_name()),
        LabeledValue::new("Project", listing.project_name.clone()),
    ]
}

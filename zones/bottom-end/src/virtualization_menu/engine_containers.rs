use std::{
    borrow::Cow,
    path::{Path, PathBuf},
};

use corredo::popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout};
use sottomano_panel_nodes::group_indicators::process_usage_cells::{
    approximate_memory_text, cpu_share_quantity, uptime_entry,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    shell_theme::{
        engaged_looks::glyph_looks,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_commands::container_power::ContainerEngineApi;
use sottomano_system_readings::{
    container_run_state::{ContainerRunState, RunChange},
    docker_container_engine::{
        DockerContainerListing, DockerEngineListingSource, DockerEngineReadoutSource,
    },
    podman_container_engine::{
        libpod_running_containers::{
            EngineListing, EngineListingSource, EngineReadError, RunningContainer, StoppedContainer,
        },
        systemd_service_engine_discovery::EngineOwner,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

pub use super::engine_container_row::{EngineContainerMessage, EngineContainerRow};
use super::row_power::RowPower;

const SHOWN_CONTAINER_ROWS: usize = 12;

#[derive(Debug, Clone)]
pub enum EngineContainer {
    Running(RunningContainer),
    Stopped(StoppedContainer),
    Listed(DockerContainerListing),
}

#[derive(Debug, Clone)]
pub enum UnreadableUnit {
    Named(String),
    Unnamed,
}

#[derive(Debug, Clone)]
pub enum EngineSourceValue {
    DockerReadout(LatestSourceValue<DockerEngineReadoutSource>),
    DockerListing(LatestSourceValue<DockerEngineListingSource>),
    PodmanListing(LatestSourceValue<EngineListingSource>),
}

impl EngineSourceValue {
    fn titled_section(
        &self,
        title: &'static str,
        describe: impl FnOnce() -> SectionBody,
    ) -> Section {
        match self {
            EngineSourceValue::DockerReadout(readout) => {
                readout.titled_section(title, |_| describe())
            }
            EngineSourceValue::DockerListing(listing) => {
                listing.titled_section(title, |_| describe())
            }
            EngineSourceValue::PodmanListing(listing) => {
                listing.titled_section(title, |_| describe())
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum EngineRowRecord {
    Container {
        engine_api: ContainerEngineApi,
        socket_path: PathBuf,
        owner: EngineOwner,
        container: EngineContainer,
        source: EngineSourceValue,
    },
    Unreadable {
        source: EngineSourceValue,
        socket_path: PathBuf,
        owner: EngineOwner,
        unit: UnreadableUnit,
        failure_label: &'static str,
        failure_text: String,
    },
}

#[must_use]
pub fn engine_failure_label(read_failure: &EngineReadError) -> &'static str {
    match read_failure {
        EngineReadError::SocketDenied => "no access: socket denied",
        _ => "unreadable",
    }
}

#[must_use]
pub fn engine_container_name(container_name: &str, owner: &EngineOwner) -> Cow<'static, str> {
    match owner {
        EngineOwner::YourUser => container_name.to_owned().into(),
        EngineOwner::Root => format!("{container_name} as root").into(),
        EngineOwner::ServiceUser(user_name) => format!("{container_name} as {user_name}").into(),
    }
}

pub fn listing_records(
    engine_api: ContainerEngineApi,
    socket_path: &Path,
    owner: &EngineOwner,
    listing: &EngineListing,
    source: &EngineSourceValue,
) -> Vec<EngineRowRecord> {
    let record = |container| EngineRowRecord::Container {
        engine_api,
        socket_path: socket_path.to_path_buf(),
        owner: owner.clone(),
        container,
        source: source.clone(),
    };
    listing
        .running
        .containers
        .iter()
        .cloned()
        .map(EngineContainer::Running)
        .chain(
            listing
                .stopped
                .iter()
                .cloned()
                .map(EngineContainer::Stopped),
        )
        .map(record)
        .collect()
}

impl EngineRowRecord {
    #[must_use]
    pub fn name(&self) -> String {
        match self {
            EngineRowRecord::Container {
                owner, container, ..
            } => {
                let container_name = match container {
                    EngineContainer::Running(running) => &running.container_name,
                    EngineContainer::Stopped(stopped) => &stopped.container_name,
                    EngineContainer::Listed(listed) => &listed.container_name,
                };
                engine_container_name(container_name, owner).into_owned()
            }
            EngineRowRecord::Unreadable { owner, .. } => owner.to_string(),
        }
    }

    fn run_state(container: &EngineContainer) -> ContainerRunState {
        match container {
            EngineContainer::Running(_) => ContainerRunState::Running,
            EngineContainer::Stopped(_) => ContainerRunState::Stopped,
            EngineContainer::Listed(listed) => listed.run_state,
        }
    }

    #[must_use]
    pub fn power(&self) -> RowPower<RunChange> {
        match self {
            EngineRowRecord::Container { container, .. } => match Self::run_state(container) {
                ContainerRunState::Running => RowPower::SwitchedOn(RunChange::Stop),
                ContainerRunState::Stopped => RowPower::SwitchedOff(RunChange::Start),
            },
            EngineRowRecord::Unreadable { .. } => RowPower::Unpowered,
        }
    }

    #[must_use]
    pub fn look(&self) -> StatusLook {
        match self {
            EngineRowRecord::Container { container, .. } => Self::run_state(container).into(),
            EngineRowRecord::Unreadable { .. } => StatusLook {
                severity: Severity::Critical,
                activity: Activity::Off,
            },
        }
    }

    #[must_use]
    pub fn label(&self) -> String {
        match self {
            EngineRowRecord::Container {
                container: EngineContainer::Running(running),
                ..
            } => approximate_memory_text(running.resident_memory),
            EngineRowRecord::Container { container, .. } => {
                Self::run_state(container).label().to_owned()
            }
            EngineRowRecord::Unreadable { failure_label, .. } => (*failure_label).to_owned(),
        }
    }

    #[must_use]
    pub fn sections(&self, clock: Clock) -> Vec<Section> {
        match self {
            EngineRowRecord::Container {
                owner,
                container: EngineContainer::Running(running),
                source,
                ..
            } => {
                let mut detail_entries = vec![
                    LabeledValue::new("State", ContainerRunState::Running.label()),
                    LabeledValue::new("Image", running.image.clone()),
                ];
                if let Some(cpu_share) = cpu_share_quantity(running.cpu_load) {
                    detail_entries.push(LabeledValue::new("CPU load", cpu_share));
                }
                detail_entries.push(LabeledValue::new(
                    "Memory use",
                    approximate_memory_text(running.resident_memory),
                ));
                detail_entries.extend(uptime_entry(clock, running.started_at));
                detail_entries.extend([
                    LabeledValue::new("Name", running.container_name.clone()),
                    LabeledValue::new("Engine", owner.to_string()),
                ]);
                vec![source.titled_section("Container", || {
                    SectionBody::from(dictionary_table(detail_entries))
                })]
            }
            EngineRowRecord::Container {
                owner,
                container: EngineContainer::Stopped(stopped),
                source,
                ..
            } => vec![source.titled_section("Container", || {
                SectionBody::from(dictionary_table([
                    LabeledValue::new("State", ContainerRunState::Stopped.label()),
                    LabeledValue::new("Image", stopped.image.clone()),
                    LabeledValue::new("Name", stopped.container_name.clone()),
                    LabeledValue::new("Engine", owner.to_string()),
                ]))
            })],
            EngineRowRecord::Container {
                owner,
                container: EngineContainer::Listed(listed),
                source,
                ..
            } => vec![source.titled_section("Status", || {
                SectionBody::from(dictionary_table([
                    LabeledValue::new("State", listed.run_state.label()),
                    LabeledValue::new("Engine", owner.to_string()),
                ]))
            })],
            EngineRowRecord::Unreadable {
                socket_path,
                unit,
                failure_text,
                source,
                ..
            } => {
                let unit_entry = match unit {
                    UnreadableUnit::Named(unit_name) => {
                        vec![LabeledValue::new("Unit", unit_name.clone())]
                    }
                    UnreadableUnit::Unnamed => Vec::new(),
                };
                vec![
                    source.titled_section("Error", || SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph(failure_text.clone()),
                    }),
                    source.titled_section("Engine", || {
                        SectionBody::from(dictionary_table(unit_entry.into_iter().chain([
                            LabeledValue::new("Socket", socket_path.display().to_string()),
                        ])))
                    }),
                ]
            }
        }
    }
}

#[must_use]
pub fn elided_rows_view<'node, Message: Clone + 'node>(
    config: &'node Config,
    layout: MenuRowLayout,
    rows: Vec<MenuItem<'node, Message>>,
) -> Vec<MenuItem<'node, Message>> {
    if rows.len() <= SHOWN_CONTAINER_ROWS {
        return rows;
    }
    let hidden_count = rows.len() - (SHOWN_CONTAINER_ROWS - 1);
    rows.into_iter()
        .take(SHOWN_CONTAINER_ROWS - 1)
        .chain([MenuItem::new(
            MenuRow::new(
                MenuRowContent::new(format!("{hidden_count} more")).icon(glyph_looks(
                    Phosphor::DotsThree(Weight::Regular).into(),
                    StatusLook::default(),
                    config.theme.font.icon_size_px,
                )),
            )
            .view(layout, menu_metrics(config)),
            MenuRowEmphasis::Plain,
        )])
        .collect()
}

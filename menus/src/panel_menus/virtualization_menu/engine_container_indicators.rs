use std::{borrow::Cow, path::Path};

use iced::Task;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_commands::{
    container_power::{ContainerEngineApi, start_container, stop_container},
    sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    container_run_state::{ContainerRunState, RunChange},
    podman_container_engine::{
        libpod_running_containers::{
            EngineListing, EngineReadError, RunningContainer, StoppedContainer,
        },
        systemd_service_engine_discovery::EngineOwner,
    },
};
use sottomano_toml_config::severity::Severity;

use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::IndicatorGroupExpansionMessage,
    indicator_group_interaction::IndicatorGroupInteraction,
    process_usage_cells::{approximate_memory_text, cpu_share_quantity, uptime_entry},
    toggle_control::SwitchPosition,
};

const SHOWN_CONTAINER_ROWS: usize = 12;
const START_HINT: &str = "start the container";
const STOP_HINT: &str = "stop the container";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineContainerAddress {
    pub socket_path: Cow<'static, str>,
    pub container_id: Cow<'static, str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerSwitchRequest {
    pub container: EngineContainerAddress,
    pub change: RunChange,
}

#[derive(Debug, Clone)]
pub enum EngineContainerInteraction {
    SwitchContainer(ContainerSwitchRequest),
    Expansion(IndicatorGroupExpansionMessage),
}

pub(crate) fn container_switch_task<Message: Send + 'static>(
    engine_api: ContainerEngineApi,
    request: ContainerSwitchRequest,
    refused: fn(GuestPowerError) -> Message,
) -> Task<Message> {
    Task::future(async move {
        let EngineContainerAddress {
            socket_path,
            container_id,
        } = request.container;
        let socket_path = Path::new(socket_path.as_ref());
        let switched = match request.change {
            RunChange::Start => start_container(engine_api, socket_path, &container_id).await,
            RunChange::Stop => stop_container(engine_api, socket_path, &container_id).await,
        };
        switched.err()
    })
    .and_then(move |refusal| Task::done(refused(refusal)))
}

pub(crate) fn engine_failure_label(read_failure: &EngineReadError) -> &'static str {
    match read_failure {
        EngineReadError::SocketDenied => "no access: socket denied",
        _ => "unreadable",
    }
}

pub(crate) fn engine_container_name(
    container_name: &str,
    owner: &EngineOwner,
) -> Cow<'static, str> {
    match owner {
        EngineOwner::YourUser => container_name.to_owned().into(),
        EngineOwner::Root => format!("{container_name} as root").into(),
        EngineOwner::ServiceUser(user_name) => format!("{container_name} as {user_name}").into(),
    }
}

pub(crate) struct RunningContainerIndicator<'view> {
    pub(crate) container: &'view RunningContainer,
    pub(crate) owner: &'view EngineOwner,
}

impl<'view> RunningContainerIndicator<'view> {
    pub(crate) fn indicator(self) -> GroupIndicator<'view> {
        GroupIndicator::glyph_only(
            engine_container_name(&self.container.container_name, self.owner),
            Phosphor::Package(Weight::Regular).into(),
            ContainerRunState::Running.into(),
        )
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(approximate_memory_text(self.container.resident_memory)),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |card_clock| self.hover_card(card_clock)))
    }

    pub(crate) fn hover_card(&self, clock: Clock) -> Vec<Section> {
        let container = self.container;
        let mut detail_entries = vec![
            LabeledValue::new("State", ContainerRunState::Running.label()),
            LabeledValue::new("Image", container.image.clone()),
        ];
        if let Some(cpu_share) = cpu_share_quantity(container.cpu_load) {
            detail_entries.push(LabeledValue::new("CPU load", cpu_share));
        }
        detail_entries.push(LabeledValue::new(
            "Memory use",
            approximate_memory_text(container.resident_memory),
        ));
        detail_entries.extend(uptime_entry(clock, container.started_at));
        detail_entries.extend([
            LabeledValue::new("Name", container.container_name.clone()),
            LabeledValue::new("Engine", self.owner.to_string()),
        ]);
        vec![Section::new("Container", dictionary_table(detail_entries))]
    }
}

pub(crate) struct StoppedContainerIndicator<'view> {
    pub(crate) container: &'view StoppedContainer,
    pub(crate) owner: &'view EngineOwner,
}

impl<'view> StoppedContainerIndicator<'view> {
    pub(crate) fn indicator(self) -> GroupIndicator<'view> {
        GroupIndicator::glyph_only(
            engine_container_name(&self.container.container_name, self.owner),
            Phosphor::Package(Weight::Regular).into(),
            ContainerRunState::Stopped.into(),
        )
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(ContainerRunState::Stopped.label().to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub(crate) fn hover_card(&self) -> Vec<Section> {
        let container = self.container;
        vec![Section::new(
            "Container",
            dictionary_table([
                LabeledValue::new("State", ContainerRunState::Stopped.label()),
                LabeledValue::new("Image", container.image.clone()),
                LabeledValue::new("Name", container.container_name.clone()),
                LabeledValue::new("Engine", self.owner.to_string()),
            ]),
        )]
    }
}

pub(crate) struct HiddenContainersIndicator {
    pub(crate) hidden_count: usize,
}

impl HiddenContainersIndicator {
    pub(crate) fn indicator<'indicator>(self) -> GroupIndicator<'indicator> {
        GroupIndicator::glyph_only(
            format!("{} more", self.hidden_count),
            Phosphor::DotsThree(Weight::Regular).into(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        )
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Hidden",
            dictionary_table([LabeledValue::new(
                "Not shown",
                self.hidden_count.to_string(),
            )]),
        )]
    }
}

pub(crate) struct EngineContainers<'view> {
    pub(crate) socket_path: &'view Path,
    pub(crate) owner: &'view EngineOwner,
    pub(crate) listing: &'view EngineListing,
}

impl<'view> EngineContainers<'view> {
    fn container_address(&self, container_id: &str) -> EngineContainerAddress {
        EngineContainerAddress {
            socket_path: Cow::Owned(self.socket_path.display().to_string()),
            container_id: Cow::Owned(container_id.to_owned()),
        }
    }

    pub(crate) fn running_indicators<Message: Into<IndicatorGroupInteraction>>(
        &self,
        switched: fn(ContainerSwitchRequest) -> Message,
    ) -> Vec<GroupIndicator<'view>> {
        let owner = self.owner;
        self.listing
            .running
            .containers
            .iter()
            .map(|container| {
                with_container_switch(
                    RunningContainerIndicator { container, owner }.indicator(),
                    ContainerRunState::Running,
                    self.container_address(&container.id),
                    switched,
                )
            })
            .collect()
    }

    pub(crate) fn stopped_indicators<Message: Into<IndicatorGroupInteraction>>(
        &self,
        switched: fn(ContainerSwitchRequest) -> Message,
    ) -> Vec<GroupIndicator<'view>> {
        let owner = self.owner;
        self.listing
            .stopped
            .iter()
            .map(|container| {
                with_container_switch(
                    StoppedContainerIndicator { container, owner }.indicator(),
                    ContainerRunState::Stopped,
                    self.container_address(&container.id),
                    switched,
                )
            })
            .collect()
    }
}

pub(crate) fn with_container_switch<Message: Into<IndicatorGroupInteraction>>(
    row: GroupIndicator<'_>,
    run_state: ContainerRunState,
    container: EngineContainerAddress,
    switched: fn(ContainerSwitchRequest) -> Message,
) -> GroupIndicator<'_> {
    match run_state {
        ContainerRunState::Running => row.on_switch_press(
            SwitchPosition::On,
            STOP_HINT,
            switched(ContainerSwitchRequest {
                container,
                change: RunChange::Stop,
            }),
        ),
        ContainerRunState::Stopped => row.on_switch_press(
            SwitchPosition::Off,
            START_HINT,
            switched(ContainerSwitchRequest {
                container,
                change: RunChange::Start,
            }),
        ),
    }
}

pub(crate) fn indicators_ending_in_hidden_count(
    mut rows: Vec<GroupIndicator<'_>>,
) -> Vec<GroupIndicator<'_>> {
    if rows.len() <= SHOWN_CONTAINER_ROWS {
        return rows;
    }
    let hidden_count = rows.split_off(SHOWN_CONTAINER_ROWS - 1).len();
    rows.push(HiddenContainersIndicator { hidden_count }.indicator());
    rows
}

#[cfg(test)]
mod tests {

    use super::HiddenContainersIndicator;

    #[test]
    fn the_hidden_indicator_counts_what_it_replaces() {
        let hidden = HiddenContainersIndicator { hidden_count: 4 };
        let hidden_indicator = hidden.indicator();
        assert_eq!(hidden_indicator.face.name, "4 more");
    }
}

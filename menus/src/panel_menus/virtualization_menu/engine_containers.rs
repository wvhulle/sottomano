use std::{borrow::Cow, path::Path};

use iced::Task;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::StatusLook,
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
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{ErasedIndicator, ErasedNode, Held, Indicator, PanelNode},
        process_usage_cells::{approximate_memory_text, cpu_share_quantity, uptime_entry},
    },
    panel_menus::{
        menu_routing::PanelMenusMessage, virtualization_menu::switched_container::SwitchedContainer,
    },
};

const SHOWN_CONTAINER_ROWS: usize = 12;
pub(super) const START_HINT: &str = "start the container";
pub(super) const STOP_HINT: &str = "stop the container";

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

impl RunningContainerIndicator<'_> {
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

impl StoppedContainerIndicator<'_> {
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

    pub(crate) fn running_nodes<Interaction: Into<IndicatorGroupInteraction> + Clone + 'view>(
        &self,
        switched: fn(ContainerSwitchRequest) -> Interaction,
    ) -> Vec<ErasedNode<'view>> {
        let owner = self.owner;
        self.listing
            .running
            .containers
            .iter()
            .map(|container| {
                ErasedIndicator(SwitchedContainer {
                    row: RunningContainerIndicator { container, owner },
                    run_state: ContainerRunState::Running,
                    address: self.container_address(&container.id),
                    switched,
                })
                .into()
            })
            .collect()
    }

    pub(crate) fn stopped_nodes<Interaction: Into<IndicatorGroupInteraction> + Clone + 'view>(
        &self,
        switched: fn(ContainerSwitchRequest) -> Interaction,
    ) -> Vec<ErasedNode<'view>> {
        let owner = self.owner;
        self.listing
            .stopped
            .iter()
            .map(|container| {
                ErasedIndicator(SwitchedContainer {
                    row: StoppedContainerIndicator { container, owner },
                    run_state: ContainerRunState::Stopped,
                    address: self.container_address(&container.id),
                    switched,
                })
                .into()
            })
            .collect()
    }
}

pub(crate) fn nodes_ending_in_hidden_count(mut rows: Vec<ErasedNode<'_>>) -> Vec<ErasedNode<'_>> {
    if rows.len() <= SHOWN_CONTAINER_ROWS {
        return rows;
    }
    let hidden_count = rows.split_off(SHOWN_CONTAINER_ROWS - 1).len();
    rows.push(ErasedIndicator(HiddenContainersIndicator { hidden_count }).into());
    rows
}

impl<'model> PanelNode<'model> for RunningContainerIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(engine_container_name(
            &self.container.container_name,
            self.owner,
        ))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Package(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let status_look: StatusLook = ContainerRunState::Running.into();
        status_look
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.hover_card(clock)
    }
}

impl<'model> Indicator<'model> for RunningContainerIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(approximate_memory_text(self.container.resident_memory)),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

impl<'model> PanelNode<'model> for StoppedContainerIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(engine_container_name(
            &self.container.container_name,
            self.owner,
        ))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Package(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let status_look: StatusLook = ContainerRunState::Stopped.into();
        status_look
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for StoppedContainerIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(ContainerRunState::Stopped.label().to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

impl<'model> PanelNode<'model> for HiddenContainersIndicator {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(format!("{} more", self.hidden_count)))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::DotsThree(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for HiddenContainersIndicator {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }
}

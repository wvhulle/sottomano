use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::ToastBell,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::AlertWatch, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::pci_gpu_samples::{
        GpuDiscoverySource, GpuRuntimePower, GpuRuntimePowerSource, GpuSnapshot, GpuSnapshotSource,
        PciBusId,
    },
};
use sottomano_toml_config::Config;

use super::{
    gpu_clock_speed::{GpuCoreClock, GpuCoreClockMessage},
    gpu_device_access::{GpuDevice, GpuDeviceAccess},
    gpu_load::{GpuLoad, GpuLoadFromParent},
    gpu_memory_use::{GPU_MEMORY_NAME, GpuMemoryUse, GpuMemoryUseMessage},
    gpu_power::GpuPower,
    gpu_temperature::{GPU_TEMPERATURE_NAME, GpuTemperature},
};

pub struct GpuCard {
    pub bus: PciBusId,
    pub name: NodeName,
    pub device: GpuDevice,
    pub gpu_load: GpuLoad,
    pub gpu_core_clock: GpuCoreClock,
    pub gpu_memory_use: GpuMemoryUse,
    pub gpu_temperature: GpuTemperature,
    pub gpu_power: GpuPower,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum GpuCardMessage {
    RuntimePower(Result<GpuRuntimePower, <GpuRuntimePowerSource as Source>::SourceError>),
    Snapshot(Result<GpuSnapshot, <GpuSnapshotSource as Source>::SourceError>),
    GpuLoad(NodeStateMessage),
    GpuCoreClock(GpuCoreClockMessage),
    GpuMemoryUse(GpuMemoryUseMessage),
    GpuTemperature(NodeStateMessage),
    GpuPower(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for GpuCardMessage {
    fn from(message: NodeStateMessage) -> Self {
        GpuCardMessage::State(message)
    }
}

impl GpuCard {
    #[must_use]
    pub fn new(bus: PciBusId, identity: IndicatorGroupIdentity, device: GpuDevice) -> Self {
        let state = GroupState::from(identity);
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            bus,
            name: NodeName::Named(device.model.names.preferred_name().to_owned().into()),
            device,
            gpu_load: GpuLoad {
                state: row_state(GpuSnapshotSource::NAME),
            },
            gpu_core_clock: GpuCoreClock {
                clocks: LatestSourceValue::default(),
                state: row_state("GPU clock"),
            },
            gpu_memory_use: GpuMemoryUse {
                processes: LatestSourceValue::default(),
                state: row_state(GPU_MEMORY_NAME),
            },
            gpu_temperature: GpuTemperature {
                state: IndicatorState {
                    bell: ToastBell::Present {
                        default_watch: AlertWatch::Watched,
                    },
                    ..row_state(GPU_TEMPERATURE_NAME)
                },
            },
            gpu_power: GpuPower {
                state: row_state("GPU power"),
            },
            state,
        }
    }

    pub fn snapshot_readers_live(&self) -> bool {
        [
            self.gpu_load.state.liveness(&self.state),
            self.gpu_core_clock.state.liveness(&self.state),
            self.gpu_memory_use.state.liveness(&self.state),
            self.gpu_temperature.state.liveness(&self.state),
            self.gpu_power.state.liveness(&self.state),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed)
    }

    pub fn rows_view<'node>(
        &'node self,
        discovery: &'node LatestSourceValue<GpuDiscoverySource>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, GpuCardMessage>> {
        self.placed_rows(
            discovery,
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |_row_state| true,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        discovery: &'node LatestSourceValue<GpuDiscoverySource>,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, GpuCardMessage>) -> Placed,
    ) -> Vec<Placed> {
        [
            shown(&self.gpu_load.state).then(|| {
                placed(
                    &self.gpu_load.state,
                    self.gpu_load
                        .view(
                            config,
                            clock,
                            place,
                            GpuLoadFromParent {
                                device: &self.device,
                                discovery,
                            },
                            &self.state,
                        )
                        .map(GpuCardMessage::GpuLoad),
                )
            }),
            (self.presence_of_gpu_core_clock() == Presence::Listed
                && shown(&self.gpu_core_clock.state))
            .then(|| {
                placed(
                    &self.gpu_core_clock.state,
                    self.gpu_core_clock
                        .view(config, clock, place, &self.device, &self.state)
                        .map(GpuCardMessage::GpuCoreClock),
                )
            }),
            shown(&self.gpu_memory_use.state).then(|| {
                placed(
                    &self.gpu_memory_use.state,
                    self.gpu_memory_use
                        .view(config, clock, place, &self.device, &self.state)
                        .map(GpuCardMessage::GpuMemoryUse),
                )
            }),
            (self.presence_of_gpu_temperature() == Presence::Listed
                && shown(&self.gpu_temperature.state))
            .then(|| {
                placed(
                    &self.gpu_temperature.state,
                    self.gpu_temperature
                        .view(config, clock, place, &self.device, &self.state)
                        .map(GpuCardMessage::GpuTemperature),
                )
            }),
            (self.presence_of_gpu_power() == Presence::Listed && shown(&self.gpu_power.state))
                .then(|| {
                    placed(
                        &self.gpu_power.state,
                        self.gpu_power
                            .view(config, clock, place, &self.device, &self.state)
                            .map(GpuCardMessage::GpuPower),
                    )
                }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GpuCardMessage> {
        NodeAction::Batch(vec![
            self.gpu_load
                .update(message.clone(), config, clock, &self.state)
                .map(GpuCardMessage::GpuLoad),
            self.gpu_core_clock
                .update(
                    GpuCoreClockMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(GpuCardMessage::GpuCoreClock),
            self.gpu_memory_use
                .update(
                    GpuMemoryUseMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(GpuCardMessage::GpuMemoryUse),
            self.gpu_temperature
                .update(message.clone(), config, clock, &self.state)
                .map(GpuCardMessage::GpuTemperature),
            self.gpu_power
                .update(message.clone(), config, clock, &self.state)
                .map(GpuCardMessage::GpuPower),
        ])
    }

    pub fn presence_of_gpu_core_clock(&self) -> Presence {
        let device = &self.device;
        match device.clock_label() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    pub fn presence_of_gpu_temperature(&self) -> Presence {
        let device = &self.device;
        match device.temperature_label() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    pub fn presence_of_gpu_power(&self) -> Presence {
        let device = &self.device;
        match device.power_label() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }
}

impl PanelNode for GpuCard {
    type Message = GpuCardMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<GpuDiscoverySource>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        discovery: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, GpuCardMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, GpuCardMessage> {
            IconGlyph::from(Phosphor::CubeTransparent(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name.to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(GpuLoad::value_view(config, &self.device))
                    .toggles(
                        self.state
                            .toggles(config, [self.gpu_temperature.state.bell]),
                    ),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            DrawPlacement::Handle(Engagement::default()),
                            discovery,
                            (),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        discovery,
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |row_state| row_state.effective_pin(&self.state) == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => {
                row![icon_view(config), GpuLoad::value_view(config, &self.device)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into()
            }
        }
    }

    fn update(
        &mut self,
        message: GpuCardMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<GpuCardMessage> {
        match message {
            GpuCardMessage::RuntimePower(Ok(power)) => {
                self.device.runtime_power = power;
                NodeAction::None
            }
            GpuCardMessage::RuntimePower(_) => NodeAction::None,
            GpuCardMessage::Snapshot(delivery) => {
                let GpuDeviceAccess::Readable { snapshot, .. } = &mut self.device.access else {
                    return NodeAction::None;
                };
                snapshot.receive(delivery, clock);
                let Some(temperature_label) = self.device.temperature_label() else {
                    return NodeAction::None;
                };
                self.gpu_temperature
                    .state
                    .raised(
                        &temperature_label.alert(),
                        &self.gpu_temperature.name(),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(GpuCardMessage::GpuTemperature)
            }
            GpuCardMessage::GpuLoad(message) => self
                .gpu_load
                .update(message, config, clock, &self.state)
                .map(GpuCardMessage::GpuLoad),
            GpuCardMessage::GpuCoreClock(message) => self
                .gpu_core_clock
                .update(message, config, clock, &self.state)
                .map(GpuCardMessage::GpuCoreClock),
            GpuCardMessage::GpuMemoryUse(message) => self
                .gpu_memory_use
                .update(message, config, clock, &self.state)
                .map(GpuCardMessage::GpuMemoryUse),
            GpuCardMessage::GpuTemperature(message) => self
                .gpu_temperature
                .update(message, config, clock, &self.state)
                .map(GpuCardMessage::GpuTemperature),
            GpuCardMessage::GpuPower(message) => self
                .gpu_power
                .update(message, config, clock, &self.state)
                .map(GpuCardMessage::GpuPower),
            GpuCardMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            GpuCardMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}

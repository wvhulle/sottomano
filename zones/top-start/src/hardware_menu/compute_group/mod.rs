use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        AlertDeclaration, BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness,
        NodeAction, NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
    toggle_control::ToggleControl,
};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::{AlertWatch, HoverCard},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
    cpu_memory_compute::{
        amd_l3_pmu_cache_traffic::L3CacheTraffic,
        amd_x3d_cache_preference::X3dCachePreference,
        cpu_busy_processes::CpuBusyProcesses,
        cpu_clock_frequency::CpuClock,
        cpu_core_loads::{CpuCoreLoads, CpuUsage},
        cpu_temperature::Temperature,
    },
};
use sottomano_toml_config::Config;

use self::{
    chiplet_live_state::ChipletLiveState,
    cpu_chiplet_load::CpuChipletLoad,
    cpu_clock_limits::CpuClockLimits,
    cpu_frequency::CpuFrequency,
    cpu_identity::{CpuIdentity, CpuIdentityMessage},
    cpu_load::{CpuLoad, CpuLoadMessage},
    cpu_power_draw::{CpuPowerDraw, CpuPowerDrawMessage},
    cpu_process_load::{CpuProcessLoad, CpuProcessLoadMessage},
    cpu_temperature::{CpuTemperature, CpuTemperatureMessage},
    x3d_cache_mode::{X3dCacheMode, X3dCacheModeMessage},
};

mod chiplet_clock_table;
mod chiplet_live_state;
mod core_grid_sections;
mod cpu_chiplet_load;
mod cpu_clock_limits;
mod cpu_frequency;
pub mod cpu_identity;
pub mod cpu_load;
pub mod cpu_power_draw;
pub mod cpu_process_load;
pub mod cpu_temperature;
pub mod x3d_cache_mode;

#[derive(Default)]
pub struct ComputeReadings {
    pub cpu_clock: SubscribedSnapshot<CpuClock>,
    pub cpu_temperature: SubscribedSnapshot<Temperature>,
    pub core_loads: SubscribedSnapshot<CpuCoreLoads>,
    pub cache_traffic: SubscribedSnapshot<L3CacheTraffic>,
}

impl ComputeReadings {
    fn live(&self) -> ChipletLiveState<'_> {
        ChipletLiveState {
            clock: &self.cpu_clock,
            cache_traffic: &self.cache_traffic,
        }
    }
}

pub struct ComputeGroup {
    pub readings: ComputeReadings,
    pub cpu_load: CpuLoad,
    pub cpu_process_load: CpuProcessLoad,
    pub cpu_chiplet_load: CpuChipletLoad,
    pub cpu_frequency: CpuFrequency,
    pub cpu_clock_limits: CpuClockLimits,
    pub cpu_temperature: CpuTemperature,
    pub cpu_power_draw: CpuPowerDraw,
    pub cpu_identity: CpuIdentity,
    pub x3d_cache_mode: X3dCacheMode,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum ComputeMessage {
    CpuClock(SnapshotFetch<CpuClock>),
    CpuTemperature(SnapshotFetch<Temperature>),
    CoreLoads(SnapshotFetch<CpuCoreLoads>),
    CacheTraffic(SnapshotFetch<L3CacheTraffic>),
    CpuLoad(CpuLoadMessage),
    CpuProcessLoad(CpuProcessLoadMessage),
    CpuChipletLoad(NodeStateMessage),
    CpuFrequency(NodeStateMessage),
    CpuClockLimits(NodeStateMessage),
    CpuTemperatureRow(CpuTemperatureMessage),
    CpuPowerDraw(CpuPowerDrawMessage),
    CpuIdentity(CpuIdentityMessage),
    X3dCacheMode(X3dCacheModeMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ComputeMessage {
    fn from(message: NodeStateMessage) -> Self {
        ComputeMessage::State(message)
    }
}

impl ComputeGroup {
    #[must_use]
    pub fn new() -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Compute))
        };
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            readings: ComputeReadings::default(),
            cpu_load: CpuLoad {
                usage: SubscribedSnapshot::default(),
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(CpuUsage::NAME)
                },
            },
            cpu_process_load: CpuProcessLoad {
                busy_processes: SubscribedSnapshot::default(),
                state: row_state(CpuBusyProcesses::NAME),
            },
            cpu_chiplet_load: CpuChipletLoad {
                state: row_state(CpuCoreLoads::NAME),
            },
            cpu_frequency: CpuFrequency {
                state: row_state(CpuClock::NAME),
            },
            cpu_clock_limits: CpuClockLimits {
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(cpu_clock_limits::CPU_CLOCK_LIMITS_NAME)
                },
            },
            cpu_temperature: CpuTemperature {
                core_temperatures: SubscribedSnapshot::default(),
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    default_watch: AlertWatch::Watched,
                    ..row_state(Temperature::NAME)
                },
            },
            cpu_power_draw: CpuPowerDraw {
                power: SubscribedSnapshot::default(),
                state: row_state(cpu_power_draw::CPU_POWER_DRAW_NAME),
            },
            cpu_identity: CpuIdentity {
                system_bus: BusLink::Disconnected,
                hardware: SubscribedSnapshot::default(),
                state: row_state(cpu_identity::CPU_IDENTITY_NAME),
            },
            x3d_cache_mode: X3dCacheMode {
                preference: ToggleControl::default(),
                state: row_state(X3dCachePreference::NAME),
            },
            state,
        }
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, ComputeMessage> {
        self.cpu_load
            .view(config, clock, place, (), &self.state)
            .map(ComputeMessage::CpuLoad)
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ComputeMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |_row_state| true,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, ComputeMessage>) -> Placed,
    ) -> Vec<Placed> {
        [
            shown(&self.cpu_load.state).then(|| {
                placed(
                    &self.cpu_load.state,
                    self.cpu_load
                        .view(config, clock, place, (), &self.state)
                        .map(ComputeMessage::CpuLoad),
                )
            }),
            shown(&self.cpu_process_load.state).then(|| {
                placed(
                    &self.cpu_process_load.state,
                    self.cpu_process_load
                        .view(config, clock, place, (), &self.state)
                        .map(ComputeMessage::CpuProcessLoad),
                )
            }),
            shown(&self.cpu_chiplet_load.state).then(|| {
                placed(
                    &self.cpu_chiplet_load.state,
                    self.cpu_chiplet_load
                        .view(config, clock, place, &self.readings, &self.state)
                        .map(ComputeMessage::CpuChipletLoad),
                )
            }),
            shown(&self.cpu_frequency.state).then(|| {
                placed(
                    &self.cpu_frequency.state,
                    self.cpu_frequency
                        .view(config, clock, place, &self.readings, &self.state)
                        .map(ComputeMessage::CpuFrequency),
                )
            }),
            (self.presence_of_cpu_clock_limits() == Presence::Listed
                && shown(&self.cpu_clock_limits.state))
            .then(|| {
                placed(
                    &self.cpu_clock_limits.state,
                    self.cpu_clock_limits
                        .view(config, clock, place, &self.readings, &self.state)
                        .map(ComputeMessage::CpuClockLimits),
                )
            }),
            shown(&self.cpu_temperature.state).then(|| {
                placed(
                    &self.cpu_temperature.state,
                    self.cpu_temperature
                        .view(config, clock, place, &self.readings, &self.state)
                        .map(ComputeMessage::CpuTemperatureRow),
                )
            }),
            (self.cpu_power_draw.presence() == Presence::Listed
                && shown(&self.cpu_power_draw.state))
            .then(|| {
                placed(
                    &self.cpu_power_draw.state,
                    self.cpu_power_draw
                        .view(config, clock, place, (), &self.state)
                        .map(ComputeMessage::CpuPowerDraw),
                )
            }),
            (self.cpu_identity.presence() == Presence::Listed && shown(&self.cpu_identity.state))
                .then(|| {
                    placed(
                        &self.cpu_identity.state,
                        self.cpu_identity
                            .view(config, clock, place, (), &self.state)
                            .map(ComputeMessage::CpuIdentity),
                    )
                }),
            shown(&self.x3d_cache_mode.state).then(|| {
                placed(
                    &self.x3d_cache_mode.state,
                    self.x3d_cache_mode
                        .view(config, clock, place, &self.readings, &self.state)
                        .map(ComputeMessage::X3dCacheMode),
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
    ) -> NodeAction<ComputeMessage> {
        NodeAction::Batch(vec![
            self.cpu_load
                .update(
                    CpuLoadMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ComputeMessage::CpuLoad),
            self.cpu_process_load
                .update(
                    CpuProcessLoadMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ComputeMessage::CpuProcessLoad),
            self.cpu_chiplet_load
                .update(message.clone(), config, clock, &self.state)
                .map(ComputeMessage::CpuChipletLoad),
            self.cpu_frequency
                .update(message.clone(), config, clock, &self.state)
                .map(ComputeMessage::CpuFrequency),
            self.cpu_clock_limits
                .update(message.clone(), config, clock, &self.state)
                .map(ComputeMessage::CpuClockLimits),
            self.cpu_temperature
                .update(
                    CpuTemperatureMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ComputeMessage::CpuTemperatureRow),
            self.cpu_power_draw
                .update(
                    CpuPowerDrawMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ComputeMessage::CpuPowerDraw),
            self.cpu_identity
                .update(
                    CpuIdentityMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ComputeMessage::CpuIdentity),
            self.x3d_cache_mode
                .update(
                    X3dCacheModeMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ComputeMessage::X3dCacheMode),
        ])
    }

    #[must_use]
    pub fn presence_of_cpu_clock_limits(&self) -> Presence {
        let readings = &self.readings;
        match readings.cpu_clock.get() {
            Some(cpu_clock) if cpu_clock.limited_cores() > 0 => Presence::Listed,
            Some(_) | None => Presence::Unlisted,
        }
    }
}

impl PanelNode for ComputeGroup {
    type Message = ComputeMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ComputeMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, ComputeMessage> {
            IconGlyph::from(Phosphor::Circuitry(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(
                        config,
                        clock,
                        DrawPlacement::Handle(Engagement::default()),
                    ))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            DrawPlacement::Handle(Engagement::default()),
                            (),
                            (),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |row_state| row_state.effective_pin(&self.state) == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => row![
                icon_view(config),
                self.headline_view(config, clock, placement)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: ComputeMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ComputeMessage> {
        match message {
            ComputeMessage::CpuClock(delivery) => {
                self.readings.cpu_clock.receive(delivery, clock);
                match self.readings.cpu_clock.get() {
                    Some(cpu_clock) => self
                        .cpu_clock_limits
                        .state
                        .raised(
                            self.cpu_clock_limits.limits_alert(cpu_clock),
                            &self.cpu_clock_limits.name(),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(ComputeMessage::CpuClockLimits),
                    None => NodeAction::None,
                }
            }
            ComputeMessage::CpuTemperature(delivery) => {
                self.readings.cpu_temperature.receive(delivery, clock);
                match self.readings.cpu_temperature.get() {
                    Some(temperature) => self
                        .cpu_temperature
                        .state
                        .raised(
                            self.cpu_temperature
                                .temperature_alert(temperature, config, clock),
                            &self.cpu_temperature.name(),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(ComputeMessage::CpuTemperatureRow),
                    None => NodeAction::None,
                }
            }
            ComputeMessage::CoreLoads(delivery) => {
                self.readings.core_loads.receive(delivery, clock);
                NodeAction::None
            }
            ComputeMessage::CacheTraffic(delivery) => {
                self.readings.cache_traffic.receive(delivery, clock);
                NodeAction::None
            }
            ComputeMessage::CpuLoad(message) => self
                .cpu_load
                .update(message, config, clock, &self.state)
                .map(ComputeMessage::CpuLoad),
            ComputeMessage::CpuProcessLoad(message) => self
                .cpu_process_load
                .update(message, config, clock, &self.state)
                .map(ComputeMessage::CpuProcessLoad),
            ComputeMessage::CpuChipletLoad(message) => self
                .cpu_chiplet_load
                .update(message, config, clock, &self.state)
                .map(ComputeMessage::CpuChipletLoad),
            ComputeMessage::CpuFrequency(message) => self
                .cpu_frequency
                .update(message, config, clock, &self.state)
                .map(ComputeMessage::CpuFrequency),
            ComputeMessage::CpuClockLimits(message) => self
                .cpu_clock_limits
                .update(message, config, clock, &self.state)
                .map(ComputeMessage::CpuClockLimits),
            ComputeMessage::CpuTemperatureRow(message) => self
                .cpu_temperature
                .update(message, config, clock, &self.state)
                .map(ComputeMessage::CpuTemperatureRow),
            ComputeMessage::CpuPowerDraw(message) => self
                .cpu_power_draw
                .update(message, config, clock, &self.state)
                .map(ComputeMessage::CpuPowerDraw),
            ComputeMessage::CpuIdentity(message) => self
                .cpu_identity
                .update(message, config, clock, &self.state)
                .map(ComputeMessage::CpuIdentity),
            ComputeMessage::X3dCacheMode(message) => self
                .x3d_cache_mode
                .update(message, config, clock, &self.state)
                .map(ComputeMessage::X3dCacheMode),
            ComputeMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            ComputeMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<ComputeMessage> {
        let readers_live = [
            self.cpu_chiplet_load.state.liveness(&self.state),
            self.cpu_frequency.state.liveness(&self.state),
            self.cpu_clock_limits.state.liveness(&self.state),
            self.cpu_temperature.state.liveness(&self.state),
            self.x3d_cache_mode.state.liveness(&self.state),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        let shared_readings = if readers_live {
            Subscription::batch([
                snapshot_subscription::<CpuClock>(()).map(ComputeMessage::CpuClock),
                snapshot_subscription::<Temperature>(
                    config
                        .panel_menus
                        .hardware
                        .compute
                        .temperature_sensors
                        .clone(),
                )
                .map(ComputeMessage::CpuTemperature),
                snapshot_subscription::<CpuCoreLoads>(()).map(ComputeMessage::CoreLoads),
                snapshot_subscription::<L3CacheTraffic>(()).map(ComputeMessage::CacheTraffic),
            ])
        } else {
            Subscription::none()
        };
        Subscription::batch([
            shared_readings,
            self.cpu_load
                .subscription(config, &self.state)
                .map(ComputeMessage::CpuLoad),
            self.cpu_process_load
                .subscription(config, &self.state)
                .map(ComputeMessage::CpuProcessLoad),
            self.cpu_temperature
                .subscription(config, &self.state)
                .map(ComputeMessage::CpuTemperatureRow),
            self.cpu_power_draw
                .subscription(config, &self.state)
                .map(ComputeMessage::CpuPowerDraw),
            self.cpu_identity
                .subscription(config, &self.state)
                .map(ComputeMessage::CpuIdentity),
            self.x3d_cache_mode
                .subscription(config, &self.state)
                .map(ComputeMessage::X3dCacheMode),
        ])
    }
}

impl ComputeGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Compute.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let headline_name = self.cpu_load.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.cpu_load.name() => {
                Some(self.cpu_load.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.cpu_process_load.name() => Some(
                self.cpu_process_load
                    .hover_card(config, clock, (), &self.state),
            ),
            name if *name == self.cpu_chiplet_load.name() => Some(
                self.cpu_chiplet_load
                    .hover_card(config, clock, &self.readings, &self.state),
            ),
            name if *name == self.cpu_frequency.name() => {
                Some(
                    self.cpu_frequency
                        .hover_card(config, clock, &self.readings, &self.state),
                )
            }
            name if *name == self.cpu_clock_limits.name() => Some(
                self.cpu_clock_limits
                    .hover_card(config, clock, &self.readings, &self.state),
            ),
            name if *name == self.cpu_temperature.name() => {
                Some(
                    self.cpu_temperature
                        .hover_card(config, clock, &self.readings, &self.state),
                )
            }
            name if *name == self.cpu_power_draw.name() => {
                Some(
                    self.cpu_power_draw
                        .hover_card(config, clock, (), &self.state),
                )
            }
            name if *name == self.cpu_identity.name() => {
                Some(self.cpu_identity.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.x3d_cache_mode.name() => {
                Some(
                    self.x3d_cache_mode
                        .hover_card(config, clock, &self.readings, &self.state),
                )
            }
            _ => None,
        }
    }
}

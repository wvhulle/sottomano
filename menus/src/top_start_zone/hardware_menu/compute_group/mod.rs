use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotDelivery, SnapshotSource,
    cpu_memory_compute::{
        amd_l3_pmu_cache_traffic::L3CacheTraffic,
        amd_x3d_cache_preference::X3dCachePreference,
        cpu_clock_frequency::CpuClock,
        cpu_core_loads::{CpuCoreLoads, CpuUsage},
        cpu_temperature::Temperature,
    },
};
use sottomano_toml_config::Config;

use self::{
    chiplet_live_state::ChipletLiveState,
    cpu_clock_limits::CpuClockLimits,
    cpu_frequency::CpuFrequency,
    cpu_identity::{CpuIdentity, CpuIdentityMessage},
    cpu_load::{CpuLoad, CpuLoadMessage},
    cpu_power_draw::{CpuPowerDraw, CpuPowerDrawMessage},
    cpu_temperature::{CpuTemperature, CpuTemperatureMessage},
    x3d_cache_mode::{X3dCacheMode, X3dCacheModeMessage},
};
use crate::group_indicators::{
    node_tree::{
        AlertDeclaration, BusLink, GroupState, IndicatorState, Liveness, NodeAction, NodeCard,
        NodeFeed, NodePlace, NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
    toggle_control::ToggleControl,
};

mod chiplet_clock_table;
mod chiplet_live_state;
mod core_grid_sections;
mod cpu_clock_limits;
mod cpu_frequency;
pub mod cpu_identity;
pub mod cpu_load;
pub mod cpu_power_draw;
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
            temperature: &self.cpu_temperature,
            cache_traffic: &self.cache_traffic,
        }
    }
}

#[derive(Clone, Copy)]
pub struct ComputeRowInput<'input> {
    pub readings: &'input ComputeReadings,
    pub place: NodePlace,
}

pub struct ComputeGroup {
    pub readings: ComputeReadings,
    pub cpu_load: CpuLoad,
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
    CpuClock(SnapshotDelivery<CpuClock>),
    CpuTemperature(SnapshotDelivery<Temperature>),
    CoreLoads(SnapshotDelivery<CpuCoreLoads>),
    CacheTraffic(SnapshotDelivery<L3CacheTraffic>),
    CpuLoad(CpuLoadMessage),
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
                busy_processes: SubscribedSnapshot::default(),
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(CpuUsage::NAME)
                },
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
                    default_watch: sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::AlertWatch::Watched,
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

    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Compute.title())
    }

    fn row_input(&self, place: NodePlace) -> ComputeRowInput<'_> {
        ComputeRowInput {
            readings: &self.readings,
            place,
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, ComputeMessage> {
        IconGlyph::from(Phosphor::Circuitry(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, ComputeMessage> {
        self.cpu_load
            .view(config, clock, self.row_input(place))
            .map(ComputeMessage::CpuLoad)
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ComputeMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            |_row_state| true,
            IndicatorState::menu_item,
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, ComputeMessage>) -> Placed,
    ) -> Vec<Placed> {
        [
            shown(&self.cpu_load.state).then(|| {
                placed(
                    &self.cpu_load.state,
                    self.cpu_load
                        .view(config, clock, self.row_input(place))
                        .map(ComputeMessage::CpuLoad),
                )
            }),
            shown(&self.cpu_frequency.state).then(|| {
                placed(
                    &self.cpu_frequency.state,
                    self.cpu_frequency
                        .view(config, clock, self.row_input(place))
                        .map(ComputeMessage::CpuFrequency),
                )
            }),
            (self.cpu_clock_limits.presence(&self.readings) == Presence::Listed
                && shown(&self.cpu_clock_limits.state))
            .then(|| {
                placed(
                    &self.cpu_clock_limits.state,
                    self.cpu_clock_limits
                        .view(config, clock, self.row_input(place))
                        .map(ComputeMessage::CpuClockLimits),
                )
            }),
            shown(&self.cpu_temperature.state).then(|| {
                placed(
                    &self.cpu_temperature.state,
                    self.cpu_temperature
                        .view(config, clock, self.row_input(place))
                        .map(ComputeMessage::CpuTemperatureRow),
                )
            }),
            (self.cpu_power_draw.presence() == Presence::Listed
                && shown(&self.cpu_power_draw.state))
            .then(|| {
                placed(
                    &self.cpu_power_draw.state,
                    self.cpu_power_draw
                        .view(config, clock, place)
                        .map(ComputeMessage::CpuPowerDraw),
                )
            }),
            (self.cpu_identity.presence() == Presence::Listed && shown(&self.cpu_identity.state))
                .then(|| {
                    placed(
                        &self.cpu_identity.state,
                        self.cpu_identity
                            .view(config, clock, place)
                            .map(ComputeMessage::CpuIdentity),
                    )
                }),
            shown(&self.x3d_cache_mode.state).then(|| {
                placed(
                    &self.x3d_cache_mode.state,
                    self.x3d_cache_mode
                        .view(config, clock, self.row_input(place))
                        .map(ComputeMessage::X3dCacheMode),
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config) -> NodeCard {
        let headline_name = self.cpu_load.name();
        let row = self.state.headline_row(row, &headline_name);
        let readings = &self.readings;
        match row {
            name if *name == self.cpu_load.name() => NodeCard::described(
                self.cpu_load.sections(readings),
                &self
                    .cpu_load
                    .gestures(config, self.row_input(NodePlace::PanelItem)),
            ),
            name if *name == self.cpu_frequency.name() => NodeCard::described(
                self.cpu_frequency.sections(readings),
                &self
                    .cpu_frequency
                    .gestures(config, self.row_input(NodePlace::PanelItem)),
            ),
            name if *name == self.cpu_clock_limits.name() => NodeCard::described(
                self.cpu_clock_limits.sections(readings),
                &self
                    .cpu_clock_limits
                    .gestures(config, self.row_input(NodePlace::PanelItem)),
            ),
            name if *name == self.cpu_temperature.name() => NodeCard::described(
                self.cpu_temperature.sections(readings),
                &self
                    .cpu_temperature
                    .gestures(config, self.row_input(NodePlace::PanelItem)),
            ),
            name if *name == self.cpu_power_draw.name() => NodeCard::described(
                self.cpu_power_draw.sections(),
                &self.cpu_power_draw.gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.cpu_identity.name() => NodeCard::described(
                self.cpu_identity.sections(),
                &self.cpu_identity.gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.x3d_cache_mode.name() => NodeCard::described(
                self.x3d_cache_mode.sections(readings),
                &self
                    .x3d_cache_mode
                    .gestures(config, self.row_input(NodePlace::PanelItem)),
            ),
            _ => NodeCard::default(),
        }
    }

    fn to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ComputeMessage> {
        NodeAction::Batch(vec![
            self.cpu_load
                .update(CpuLoadMessage::State(message.clone()), config, clock)
                .map(ComputeMessage::CpuLoad),
            self.cpu_frequency
                .update(message.clone(), config, clock)
                .map(ComputeMessage::CpuFrequency),
            self.cpu_clock_limits
                .update(message.clone(), config, clock)
                .map(ComputeMessage::CpuClockLimits),
            self.cpu_temperature
                .update(CpuTemperatureMessage::State(message.clone()), config, clock)
                .map(ComputeMessage::CpuTemperatureRow),
            self.cpu_power_draw
                .update(CpuPowerDrawMessage::State(message.clone()), config, clock)
                .map(ComputeMessage::CpuPowerDraw),
            self.cpu_identity
                .update(CpuIdentityMessage::State(message.clone()), config, clock)
                .map(ComputeMessage::CpuIdentity),
            self.x3d_cache_mode
                .update(X3dCacheModeMessage::State(message.clone()), config, clock)
                .map(ComputeMessage::X3dCacheMode),
        ])
    }
}

impl PanelNode for ComputeGroup {
    type Message = ComputeMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, ComputeMessage> {
        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.headline_view(config, clock, NodePlace::Handle(Default::default())))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            NodePlace::Handle(Engagement::default()),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        NodePlace::PanelItem,
                        |row_state| row_state.effective_pin() == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            NodePlace::Handle(_) => row![
                self.icon_view(config),
                self.headline_view(config, clock, place)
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
                .update(message, config, clock)
                .map(ComputeMessage::CpuLoad),
            ComputeMessage::CpuFrequency(message) => self
                .cpu_frequency
                .update(message, config, clock)
                .map(ComputeMessage::CpuFrequency),
            ComputeMessage::CpuClockLimits(message) => self
                .cpu_clock_limits
                .update(message, config, clock)
                .map(ComputeMessage::CpuClockLimits),
            ComputeMessage::CpuTemperatureRow(message) => self
                .cpu_temperature
                .update(message, config, clock)
                .map(ComputeMessage::CpuTemperatureRow),
            ComputeMessage::CpuPowerDraw(message) => self
                .cpu_power_draw
                .update(message, config, clock)
                .map(ComputeMessage::CpuPowerDraw),
            ComputeMessage::CpuIdentity(message) => self
                .cpu_identity
                .update(message, config, clock)
                .map(ComputeMessage::CpuIdentity),
            ComputeMessage::X3dCacheMode(message) => self
                .x3d_cache_mode
                .update(message, config, clock)
                .map(ComputeMessage::X3dCacheMode),
            ComputeMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![restored, self.to_rows(&message, config, clock)])
            }
            ComputeMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<ComputeMessage> {
        let readers_live = [
            self.cpu_load.state.liveness(),
            self.cpu_frequency.state.liveness(),
            self.cpu_clock_limits.state.liveness(),
            self.cpu_temperature.state.liveness(),
            self.x3d_cache_mode.state.liveness(),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        let shared_readings = if readers_live {
            Subscription::batch([
                NodeFeed::snapshot_feed::<CpuClock>((), ComputeMessage::CpuClock).subscription(),
                NodeFeed::snapshot_feed::<Temperature>(
                    config
                        .panel_menus
                        .hardware
                        .compute
                        .temperature_sensors
                        .clone(),
                    ComputeMessage::CpuTemperature,
                )
                .subscription(),
                NodeFeed::snapshot_feed::<CpuCoreLoads>((), ComputeMessage::CoreLoads)
                    .subscription(),
                NodeFeed::snapshot_feed::<L3CacheTraffic>((), ComputeMessage::CacheTraffic)
                    .subscription(),
            ])
        } else {
            Subscription::none()
        };
        Subscription::batch([
            shared_readings,
            self.cpu_load
                .subscription(config)
                .map(ComputeMessage::CpuLoad),
            self.cpu_temperature
                .subscription(config)
                .map(ComputeMessage::CpuTemperatureRow),
            self.cpu_power_draw
                .subscription(config)
                .map(ComputeMessage::CpuPowerDraw),
            self.cpu_identity
                .subscription(config)
                .map(ComputeMessage::CpuIdentity),
            self.x3d_cache_mode
                .subscription(config)
                .map(ComputeMessage::X3dCacheMode),
        ])
    }
}

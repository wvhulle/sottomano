use std::sync::Arc;

use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        AlertDeclaration, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness,
        NodeAction, NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
    },
    toggle_control::ToggleControl,
};
use sottomano_surfaces::{
    background_runtime::{background_work::polled_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::{AlertWatch, HoverCard},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::{
        amd_l3_pmu_cache_traffic::{L3CacheTraffic, L3CacheTrafficSource},
        amd_x3d_cache_preference::X3dCachePreferenceSource,
        cpu_busy_processes::CpuBusyProcessesSource,
        cpu_clock_frequency::{CpuClock, CpuClockSource},
        cpu_core_loads::{CpuCoreLoads, CpuCoreLoadsSource, CpuUsageSource},
        cpu_temperature::{CpuTemperatureSource, Temperature},
    },
    host_machine_identity::udev_hardware_identity::HostHardwareSource,
};
use sottomano_toml_config::Config;

use self::{
    chiplet_live_state::{ChipletLiveState, CoreLoadsFromParent, CpuTemperatureFromParent},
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

impl Default for ComputeGroup {
    fn default() -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Compute))
        };
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            cpu_clock: LatestSourceValue::default(),
            temperature: LatestSourceValue::default(),
            core_loads: LatestSourceValue::default(),
            cache_traffic: LatestSourceValue::default(),
            cpu_load: CpuLoad {
                usage: LatestSourceValue::default(),
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(CpuUsageSource::NAME)
                },
            },
            cpu_process_load: CpuProcessLoad {
                busy_processes: LatestSourceValue::default(),
                state: row_state(CpuBusyProcessesSource::NAME),
            },
            cpu_chiplet_load: CpuChipletLoad {
                state: row_state(CpuCoreLoadsSource::NAME),
            },
            cpu_frequency: CpuFrequency {
                state: row_state(CpuClockSource::NAME),
            },
            cpu_clock_limits: CpuClockLimits {
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(cpu_clock_limits::CPU_CLOCK_LIMITS_NAME)
                },
            },
            cpu_temperature: CpuTemperature {
                core_temperatures: LatestSourceValue::default(),
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    default_watch: AlertWatch::Watched,
                    ..row_state(CpuTemperatureSource::NAME)
                },
            },
            cpu_power_draw: CpuPowerDraw {
                power: LatestSourceValue::default(),
                state: row_state(cpu_power_draw::CPU_POWER_DRAW_NAME),
            },
            cpu_identity: CpuIdentity {
                state: row_state(cpu_identity::CPU_IDENTITY_NAME),
            },
            x3d_cache_mode: X3dCacheMode {
                preference: ToggleControl::default(),
                state: row_state(X3dCachePreferenceSource::NAME),
            },
            state,
        }
    }
}

impl ComputeGroup {
    fn live(&self) -> ChipletLiveState<'_> {
        ChipletLiveState {
            clock: &self.cpu_clock,
            cache_traffic: &self.cache_traffic,
        }
    }

    fn core_loads_input(&self) -> CoreLoadsFromParent<'_> {
        CoreLoadsFromParent {
            core_loads: &self.core_loads,
            live: self.live(),
        }
    }

    fn temperature_input(&self) -> CpuTemperatureFromParent<'_> {
        CpuTemperatureFromParent {
            temperature: &self.temperature,
            live: self.live(),
        }
    }
}

pub struct ComputeGroup {
    pub cpu_clock: LatestSourceValue<CpuClockSource>,
    pub temperature: LatestSourceValue<CpuTemperatureSource>,
    pub core_loads: LatestSourceValue<CpuCoreLoadsSource>,
    pub cache_traffic: LatestSourceValue<L3CacheTrafficSource>,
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
    CpuClock(Result<Arc<CpuClock>, <CpuClockSource as Source>::SourceError>),
    CpuTemperature(Result<Arc<Temperature>, <CpuTemperatureSource as Source>::SourceError>),
    CoreLoads(Result<Arc<CpuCoreLoads>, <CpuCoreLoadsSource as Source>::SourceError>),
    CacheTraffic(Result<Arc<L3CacheTraffic>, <L3CacheTrafficSource as Source>::SourceError>),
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
        hardware: &'node LatestSourceValue<HostHardwareSource>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ComputeMessage>> {
        self.placed_rows(
            hardware,
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |_row_state| true,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        hardware: &'node LatestSourceValue<HostHardwareSource>,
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
                        .view(config, clock, place, self.core_loads_input(), &self.state)
                        .map(ComputeMessage::CpuChipletLoad),
                )
            }),
            shown(&self.cpu_frequency.state).then(|| {
                placed(
                    &self.cpu_frequency.state,
                    self.cpu_frequency
                        .view(config, clock, place, self.core_loads_input(), &self.state)
                        .map(ComputeMessage::CpuFrequency),
                )
            }),
            (self.presence_of_cpu_clock_limits() == Presence::Listed
                && shown(&self.cpu_clock_limits.state))
            .then(|| {
                placed(
                    &self.cpu_clock_limits.state,
                    self.cpu_clock_limits
                        .view(config, clock, place, &self.cpu_clock, &self.state)
                        .map(ComputeMessage::CpuClockLimits),
                )
            }),
            shown(&self.cpu_temperature.state).then(|| {
                placed(
                    &self.cpu_temperature.state,
                    self.cpu_temperature
                        .view(config, clock, place, self.temperature_input(), &self.state)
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
            (CpuIdentity::presence(hardware) == Presence::Listed
                && shown(&self.cpu_identity.state))
            .then(|| {
                placed(
                    &self.cpu_identity.state,
                    self.cpu_identity
                        .view(config, clock, place, hardware, &self.state)
                        .map(ComputeMessage::CpuIdentity),
                )
            }),
            shown(&self.x3d_cache_mode.state).then(|| {
                placed(
                    &self.x3d_cache_mode.state,
                    self.x3d_cache_mode
                        .view(config, clock, place, &self.cpu_clock, &self.state)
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
        match self.cpu_clock.get() {
            Some(cpu_clock) if cpu_clock.limited_cores() > 0 => Presence::Listed,
            Some(_) | None => Presence::Unlisted,
        }
    }
}

impl PanelNode for ComputeGroup {
    type Message = ComputeMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent LatestSourceValue<HostHardwareSource>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        hardware: Self::ParentState<'node>,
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
                    .toggles(self.state.toggles(config)),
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
                            hardware,
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        hardware,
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
                self.cpu_clock.receive_polled(delivery, clock);
                match self.cpu_clock.get() {
                    Some(cpu_clock) => self
                        .cpu_clock_limits
                        .state
                        .raised(
                            &CpuClockLimits::limits_alert(cpu_clock),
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
                self.temperature.receive_polled(delivery, clock);
                match self.temperature.get() {
                    Some(temperature) => self
                        .cpu_temperature
                        .state
                        .raised(
                            &self
                                .cpu_temperature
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
                self.core_loads.receive_polled(delivery, clock);
                NodeAction::None
            }
            ComputeMessage::CacheTraffic(delivery) => {
                self.cache_traffic.receive_polled(delivery, clock);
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
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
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
                polled_subscription(CpuClockSource).map(ComputeMessage::CpuClock),
                polled_subscription(CpuTemperatureSource {
                    config: config
                        .panel_menus
                        .hardware
                        .compute
                        .temperature_sensors
                        .clone(),
                })
                .map(ComputeMessage::CpuTemperature),
                polled_subscription(CpuCoreLoadsSource).map(ComputeMessage::CoreLoads),
                polled_subscription(L3CacheTrafficSource).map(ComputeMessage::CacheTraffic),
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
    pub fn card(
        &self,
        hardware: &LatestSourceValue<HostHardwareSource>,
        config: &Config,
        clock: Clock,
        row: &NodeName,
    ) -> Option<HoverCard> {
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
            name if *name == self.cpu_chiplet_load.name() => {
                Some(self.cpu_chiplet_load.hover_card(
                    config,
                    clock,
                    self.core_loads_input(),
                    &self.state,
                ))
            }
            name if *name == self.cpu_frequency.name() => Some(self.cpu_frequency.hover_card(
                config,
                clock,
                self.core_loads_input(),
                &self.state,
            )),
            name if *name == self.cpu_clock_limits.name() => Some(
                self.cpu_clock_limits
                    .hover_card(config, clock, &self.cpu_clock, &self.state),
            ),
            name if *name == self.cpu_temperature.name() => Some(self.cpu_temperature.hover_card(
                config,
                clock,
                self.temperature_input(),
                &self.state,
            )),
            name if *name == self.cpu_power_draw.name() => {
                Some(
                    self.cpu_power_draw
                        .hover_card(config, clock, (), &self.state),
                )
            }
            name if *name == self.cpu_identity.name() => {
                Some(
                    self.cpu_identity
                        .hover_card(config, clock, hardware, &self.state),
                )
            }
            name if *name == self.x3d_cache_mode.name() => {
                Some(
                    self.x3d_cache_mode
                        .hover_card(config, clock, &self.cpu_clock, &self.state),
                )
            }
            _ => None,
        }
    }
}

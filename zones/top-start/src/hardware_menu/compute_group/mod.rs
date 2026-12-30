use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode, KeyedChildEvent,
    Liveness, NodeAction, NodeGestures, group_state_changed, panel_node::PanelNode,
    toasting_indicator,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::AlertWatch, latest_source_value::LatestSourceValue,
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::compute_indicators::ComputeIndicatorKey,
    menu_handles::menu_group_keys::HardwareGroupKey,
};
use sottomano_system_readings::{
    cpu_memory_compute::{
        amd_l3_pmu_cache_traffic::L3CacheTrafficSource,
        cpu_clock_frequency::{CpuClock, CpuClockSource},
        cpu_core_loads::CpuCoreLoadsSource,
        cpu_temperature::CpuTemperatureSource,
    },
    host_machine_identity::udev_hardware_identity::HostHardwareSource,
};
use sottomano_toml_config::Config;

pub use self::{
    compute_messages::{ComputeIndicatorMessage, ComputeMessage},
    compute_readings::{ComputeInput, ComputeReadings},
};
use self::{
    cpu_chiplet_load::CpuChipletLoad, cpu_clock_limits::CpuClockLimits,
    cpu_frequency::CpuFrequency, cpu_identity::CpuIdentity, cpu_load::CpuLoad,
    cpu_power_draw::CpuPowerDraw, cpu_process_load::CpuProcessLoad,
    cpu_temperature::CpuTemperature, x3d_cache_mode::X3dCacheMode,
};
use crate::hardware_menu::{HardwareInput, HardwareMenu};

mod chiplet_clock_table;
mod chiplet_live_state;
mod compute_messages;
mod compute_readings;
mod core_grid_sections;
mod cpu_chiplet_load;
mod cpu_clock_limits;
mod cpu_frequency;
mod cpu_identity;
mod cpu_load;
mod cpu_power_draw;
mod cpu_process_load;
mod cpu_temperature;
mod temperature_card_tables;
mod x3d_cache_mode;

impl Default for ComputeGroup {
    fn default() -> Self {
        let state = GroupState::default();
        let indicators = {
            let indicators: [(ComputeIndicatorKey, Box<dyn IndicatorNode<ComputeGroup>>); 9] = [
                (ComputeIndicatorKey::CpuLoad, Box::new(CpuLoad::default())),
                (
                    ComputeIndicatorKey::CpuProcessLoad,
                    Box::new(CpuProcessLoad::default()),
                ),
                (
                    ComputeIndicatorKey::CpuChipletLoad,
                    Box::new(CpuChipletLoad::default()),
                ),
                (
                    ComputeIndicatorKey::CpuFrequency,
                    Box::new(CpuFrequency::default()),
                ),
                (
                    ComputeIndicatorKey::CpuClockLimits,
                    Box::new(CpuClockLimits::default()),
                ),
                (
                    ComputeIndicatorKey::CpuTemperature,
                    toasting_indicator(AlertWatch::Watched, CpuTemperature::default()),
                ),
                (
                    ComputeIndicatorKey::CpuPowerDraw,
                    Box::new(CpuPowerDraw::default()),
                ),
                (
                    ComputeIndicatorKey::CpuIdentity,
                    Box::new(CpuIdentity::default()),
                ),
                (
                    ComputeIndicatorKey::X3dCacheMode,
                    Box::new(X3dCacheMode::default()),
                ),
            ];
            BTreeMap::from(indicators)
        };
        Self {
            readings: ComputeReadings::default(),
            indicators,
            state,
        }
    }
}

impl Index<ComputeIndicatorKey> for ComputeGroup {
    type Output = dyn IndicatorNode<ComputeGroup>;

    fn index(&self, key: ComputeIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for ComputeGroup {
    type ChildKey = ComputeIndicatorKey;
    type Child = dyn IndicatorNode<ComputeGroup>;
    type ChildMessage = ComputeIndicatorMessage;
    type ChildInput<'parent> = ComputeInput<'parent>;
    type Message = ComputeMessage;

    fn child_keys(&self) -> impl Iterator<Item = ComputeIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for ComputeGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Compute.title())
    }
}

pub struct ComputeGroup {
    pub readings: ComputeReadings,
    pub indicators: BTreeMap<ComputeIndicatorKey, Box<dyn IndicatorNode<ComputeGroup>>>,
    pub state: GroupState,
}

impl ComputeGroup {
    fn reading_changed(
        &mut self,
        group_key: &HardwareGroupKey,
        key: ComputeIndicatorKey,
        hardware: &LatestSourceValue<HostHardwareSource>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ComputeMessage> {
        let input = ComputeInput {
            readings: &self.readings,
            hardware,
            group_state: &self.state,
        };
        Self::readings_changed(
            &mut self.indicators,
            |changed_key| *changed_key == key,
            input,
            group_key,
            config,
            clock,
        )
    }
}

impl GroupNode for ComputeGroup {
    type Parent = HardwareMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: HardwareInput<'node>) -> ComputeInput<'node> {
        ComputeInput {
            readings: &self.readings,
            hardware: input.host_hardware,
            group_state: &self.state,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Circuitry(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        input: HardwareInput<'node>,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: self[ComputeIndicatorKey::CpuLoad].headline_value(
                ComputeIndicatorKey::CpuLoad,
                self.child_input(input),
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: HardwareInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[ComputeIndicatorKey::CpuLoad].hover_card(self.child_input(input), config, clock)
    }

    fn update(
        &mut self,
        group_key: &HardwareGroupKey,
        message: ComputeMessage,
        input: HardwareInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ComputeMessage> {
        match message {
            ComputeMessage::CpuClock(delivery) => {
                self.readings.cpu_clock.receive(delivery, clock);
                self.reading_changed(
                    group_key,
                    ComputeIndicatorKey::CpuClockLimits,
                    input.host_hardware,
                    config,
                    clock,
                )
            }
            ComputeMessage::CpuTemperature(delivery) => {
                self.readings.temperature.receive(delivery, clock);
                self.reading_changed(
                    group_key,
                    ComputeIndicatorKey::CpuTemperature,
                    input.host_hardware,
                    config,
                    clock,
                )
            }
            ComputeMessage::CoreLoads(delivery) => {
                self.readings.core_loads.receive(delivery, clock);
                NodeAction::None
            }
            ComputeMessage::CacheTraffic(delivery) => {
                self.readings.cache_traffic.receive(delivery, clock);
                NodeAction::None
            }
            ComputeMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            ComputeMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = ComputeInput {
                    readings: &self.readings,
                    hardware: input.host_hardware,
                    group_state: &self.state,
                };
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    input,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
        }
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.liveness_among([ComputeIndicatorKey::CpuIdentity], &self.state)
    }

    fn subscription(
        &self,
        input: HardwareInput<'_>,
        config: &Config,
    ) -> Subscription<ComputeMessage> {
        let readers = self.liveness_among(
            [
                ComputeIndicatorKey::CpuChipletLoad,
                ComputeIndicatorKey::CpuFrequency,
                ComputeIndicatorKey::CpuClockLimits,
                ComputeIndicatorKey::CpuTemperature,
                ComputeIndicatorKey::X3dCacheMode,
            ],
            &self.state,
        );
        let shared_readings = if readers == Liveness::Closed {
            Subscription::none()
        } else {
            Subscription::batch([
                source_subscription(CpuClockSource).map(ComputeMessage::CpuClock),
                source_subscription(CpuTemperatureSource {
                    config: config
                        .panel_menus
                        .hardware
                        .compute
                        .temperature_sensors
                        .clone(),
                })
                .map(ComputeMessage::CpuTemperature),
                source_subscription(CpuCoreLoadsSource).map(ComputeMessage::CoreLoads),
                source_subscription(L3CacheTrafficSource).map(ComputeMessage::CacheTraffic),
            ])
        };
        Subscription::batch([
            shared_readings,
            self.indicator_subscriptions(self.child_input(input), &self.state, config),
        ])
    }
}

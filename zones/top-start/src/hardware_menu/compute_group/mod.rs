use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEntry, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
    KeyedChildEvent, Liveness, NodeAction, NodeGestures, panel_node::PanelNode,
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
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::compute_indicators::ComputeIndicatorKey,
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
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Compute));
        let indicators = ChildNodes::default()
            .quiet(&state, ComputeIndicatorKey::CpuLoad, CpuLoad::default())
            .quiet(
                &state,
                ComputeIndicatorKey::CpuProcessLoad,
                CpuProcessLoad::default(),
            )
            .quiet(
                &state,
                ComputeIndicatorKey::CpuChipletLoad,
                CpuChipletLoad::default(),
            )
            .quiet(
                &state,
                ComputeIndicatorKey::CpuFrequency,
                CpuFrequency::default(),
            )
            .quiet(
                &state,
                ComputeIndicatorKey::CpuClockLimits,
                CpuClockLimits::default(),
            )
            .toasting(
                &state,
                ComputeIndicatorKey::CpuTemperature,
                AlertWatch::Watched,
                CpuTemperature::default(),
            )
            .quiet(
                &state,
                ComputeIndicatorKey::CpuPowerDraw,
                CpuPowerDraw::default(),
            )
            .quiet(
                &state,
                ComputeIndicatorKey::CpuIdentity,
                CpuIdentity::default(),
            )
            .quiet(
                &state,
                ComputeIndicatorKey::X3dCacheMode,
                X3dCacheMode::default(),
            );
        Self {
            readings: ComputeReadings::default(),
            indicators,
            state,
        }
    }
}

impl Index<ComputeIndicatorKey> for ComputeGroup {
    type Output = ChildEntry<ComputeGroup>;

    fn index(&self, key: ComputeIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for ComputeGroup {
    type ChildKey = ComputeIndicatorKey;
    type Child = ChildEntry<ComputeGroup>;
    type ChildMessage = ComputeIndicatorMessage;
    type ChildInput<'parent> = ComputeInput<'parent>;
    type Message = ComputeMessage;

    fn child_keys(&self) -> impl Iterator<Item = ComputeIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for ComputeGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Compute.title())
    }
}

pub struct ComputeGroup {
    pub readings: ComputeReadings,
    pub indicators: ChildNodes<ComputeGroup>,
    pub state: GroupState,
}

impl ComputeGroup {
    fn headline_view<'node>(
        &'node self,
        hardware: &'node LatestSourceValue<HostHardwareSource>,
        config: &'node Config,
        clock: Clock,
    ) -> HeadlineValue<'node, ComputeMessage> {
        self.indicators.value(
            ComputeIndicatorKey::CpuLoad,
            self.input(hardware),
            config,
            clock,
        )
    }

    fn input<'group>(
        &'group self,
        hardware: &'group LatestSourceValue<HostHardwareSource>,
    ) -> ComputeInput<'group> {
        ComputeInput {
            readings: &self.readings,
            hardware,
            group_state: &self.state,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        hardware: &'node LatestSourceValue<HostHardwareSource>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ComputeMessage>> {
        self.indicators
            .menu_rows(self.input(hardware), &self.state, config, clock, layout)
    }

    fn reading_changed(
        &mut self,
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
        self.indicators.reading_changed(key, input, config, clock)
    }
}

impl ComputeGroup {
    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        hardware: &'node LatestSourceValue<HostHardwareSource>,
    ) -> Element<'node, ComputeMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Circuitry(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: self.headline_view(hardware, config, clock),
                gestures: NodeGestures::default(),
            },
            self.input(hardware),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    pub fn update(
        &mut self,
        message: ComputeMessage,
        config: &Config,
        clock: Clock,
        hardware: &LatestSourceValue<HostHardwareSource>,
    ) -> NodeAction<ComputeMessage> {
        match message {
            ComputeMessage::CpuClock(delivery) => {
                self.readings.cpu_clock.receive(delivery, clock);
                self.reading_changed(ComputeIndicatorKey::CpuClockLimits, hardware, config, clock)
            }
            ComputeMessage::CpuTemperature(delivery) => {
                self.readings.temperature.receive(delivery, clock);
                self.reading_changed(ComputeIndicatorKey::CpuTemperature, hardware, config, clock)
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
                self.indicators.state_changed(message, &mut self.state)
            }
            ComputeMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = ComputeInput {
                    readings: &self.readings,
                    hardware,
                    group_state: &self.state,
                };
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
        }
    }

    pub fn subscription(
        &self,
        config: &Config,
        hardware: &LatestSourceValue<HostHardwareSource>,
    ) -> Subscription<ComputeMessage> {
        let readers = self.indicators.liveness_among(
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
            self.indicators
                .subscription(self.input(hardware), &self.state, config),
        ])
    }
}

impl ComputeGroup {
    #[must_use]
    pub fn card(
        &self,
        hardware: &LatestSourceValue<HostHardwareSource>,
        config: &Config,
        clock: Clock,
        row: &NodeName,
    ) -> CardOffer {
        let input = self.input(hardware);
        if row.to_string() == self.to_string() {
            self[ComputeIndicatorKey::CpuLoad].hover_card(input, config, clock)
        } else {
            self.indicators.named_card(row, input, config, clock)
        }
    }
}

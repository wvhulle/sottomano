use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    iter,
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode, KeyedChildEvent,
    ListedIndicator, Liveness, NodeAction, NodeGestures, group_state_changed,
    panel_node::PanelNode, toasting_indicator,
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
    indicator_keys::memory_indicators::MemoryIndicatorKey,
    menu_handles::menu_group_keys::HardwareGroupKey,
};
use sottomano_system_readings::{
    cpu_memory_compute::memory_module_temperatures::MemoryModuleTemperaturesSource,
    host_machine_identity::udev_hardware_identity::HostHardwareSource,
};
use sottomano_toml_config::Config;

pub use self::memory_messages::{MemoryBoardMessage, MemoryIndicatorMessage};
use self::{
    memory_growth::MemoryGrowthTrend, memory_usage::MemoryUsage, stall_pressure::StallPressure,
    swap_activity::SwapPaging,
};
use crate::hardware_menu::{
    HardwareInput, HardwareMenu,
    memory_board_group::{memory_slot::MemorySlot, module_temperature::ModuleTemperature},
};

mod discovered_memory_modules;
mod memory_growth;
mod memory_messages;
mod memory_slot;
mod memory_usage;
mod module_temperature;
mod stall_pressure;
mod swap_activity;

pub struct MemoryBoardGroup {
    pub module_temperatures: LatestSourceValue<MemoryModuleTemperaturesSource>,
    pub indicators: BTreeMap<MemoryIndicatorKey, Box<dyn IndicatorNode<MemoryBoardGroup>>>,
    pub state: GroupState,
}

#[derive(Clone, Copy)]
pub struct MemoryInput<'group> {
    pub module_temperatures: &'group LatestSourceValue<MemoryModuleTemperaturesSource>,
    pub hardware: &'group LatestSourceValue<HostHardwareSource>,
    pub group_state: &'group GroupState,
}

impl Default for MemoryBoardGroup {
    fn default() -> Self {
        let state = GroupState::default();
        let indicators = {
            let indicators: [(MemoryIndicatorKey, Box<dyn IndicatorNode<MemoryBoardGroup>>); 4] = [
                (
                    MemoryIndicatorKey::MemoryUsage,
                    toasting_indicator(AlertWatch::Watched, MemoryUsage::default()),
                ),
                (
                    MemoryIndicatorKey::MemoryGrowth,
                    toasting_indicator(AlertWatch::Unwatched, MemoryGrowthTrend::default()),
                ),
                (
                    MemoryIndicatorKey::StallPressure,
                    Box::new(StallPressure::default()),
                ),
                (
                    MemoryIndicatorKey::SwapPaging,
                    Box::new(SwapPaging::default()),
                ),
            ];
            BTreeMap::from(indicators)
        };
        Self {
            module_temperatures: LatestSourceValue::default(),
            indicators,
            state,
        }
    }
}

impl Index<MemoryIndicatorKey> for MemoryBoardGroup {
    type Output = dyn IndicatorNode<MemoryBoardGroup>;

    fn index(&self, key: MemoryIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for MemoryBoardGroup {
    type ChildKey = MemoryIndicatorKey;
    type Child = dyn IndicatorNode<MemoryBoardGroup>;
    type ChildMessage = MemoryIndicatorMessage;
    type ChildInput<'parent> = MemoryInput<'parent>;
    type Message = MemoryBoardMessage;

    fn child_keys(&self) -> impl Iterator<Item = MemoryIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for MemoryBoardGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::MemoryBoard.title())
    }
}

impl GroupNode for MemoryBoardGroup {
    type Parent = HardwareMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                MemorySlot::discovered_glyph(),
                "Each memory slot",
                MemorySlot::listed_sections(),
            ),
            ListedIndicator::discovered(
                ModuleTemperature::discovered_glyph(),
                "Each module temperature sensor",
                ModuleTemperature::listed_sections(),
            ),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: HardwareInput<'node>) -> MemoryInput<'node> {
        MemoryInput {
            module_temperatures: &self.module_temperatures,
            hardware: input.host_hardware,
            group_state: &self.state,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Database(Weight::Regular).into()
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
            value: self[MemoryIndicatorKey::MemoryUsage].headline_value(
                MemoryIndicatorKey::MemoryUsage,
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
        self[MemoryIndicatorKey::MemoryUsage].hover_card(self.child_input(input), config, clock)
    }

    fn update(
        &mut self,
        group_key: &HardwareGroupKey,
        message: MemoryBoardMessage,
        input: HardwareInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MemoryBoardMessage> {
        match message {
            MemoryBoardMessage::ModuleTemperatures(delivery) => {
                self.module_temperatures.receive(delivery, clock);
                self.reconcile_modules(group_key);
                NodeAction::None
            }
            MemoryBoardMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = MemoryInput {
                    module_temperatures: &self.module_temperatures,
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
            MemoryBoardMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn parent_reading_changed(
        &mut self,
        group_key: &HardwareGroupKey,
        input: HardwareInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<MemoryBoardMessage> {
        self.reconcile_slots(group_key, input.host_hardware);
        NodeAction::None
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.indicators
            .iter()
            .filter(|(key, _entry)| matches!(key, MemoryIndicatorKey::MemorySlot { .. }))
            .map(|(key, _entry)| self.liveness_among([key.clone()], &self.state))
            .fold(self.state.liveness(), Liveness::min)
    }

    fn subscription(
        &self,
        input: HardwareInput<'_>,
        config: &Config,
    ) -> Subscription<MemoryBoardMessage> {
        let temperature_readers = iter::once(self.state.liveness())
            .chain(
                self.indicators
                    .iter()
                    .filter(|(key, _entry)| {
                        matches!(key, MemoryIndicatorKey::ModuleTemperature { .. })
                    })
                    .map(|(key, _entry)| self.liveness_among([key.clone()], &self.state)),
            )
            .find(|liveness| *liveness != Liveness::Closed);
        let module_temperatures = match temperature_readers {
            Some(_) => source_subscription(MemoryModuleTemperaturesSource)
                .map(MemoryBoardMessage::ModuleTemperatures),
            None => Subscription::none(),
        };
        Subscription::batch([
            module_temperatures,
            self.indicator_subscriptions(self.child_input(input), &self.state, config),
        ])
    }
}

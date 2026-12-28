use std::{
    fmt::{self, Display, Formatter},
    iter,
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildNodes, GroupHeadline, GroupNode, GroupState, IndicatorNode, KeyedChildEvent,
    Liveness, NodeAction, NodeGestures, panel_node::PanelNode,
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
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    indicator_keys::memory_indicators::MemoryIndicatorKey,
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
use crate::hardware_menu::HardwareMenu;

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
    pub indicators: ChildNodes<MemoryBoardGroup>,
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
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::MemoryBoard));
        let indicators = ChildNodes::default()
            .toasting(
                &state,
                MemoryIndicatorKey::MemoryUsage,
                AlertWatch::Watched,
                MemoryUsage::default(),
            )
            .toasting(
                &state,
                MemoryIndicatorKey::MemoryGrowth,
                AlertWatch::Unwatched,
                MemoryGrowthTrend::default(),
            )
            .quiet(
                &state,
                MemoryIndicatorKey::StallPressure,
                StallPressure::default(),
            )
            .quiet(
                &state,
                MemoryIndicatorKey::SwapPaging,
                SwapPaging::default(),
            );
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
        &self.indicators[key]
    }
}

impl PanelNode for MemoryBoardGroup {
    type ChildKey = MemoryIndicatorKey;
    type Child = dyn IndicatorNode<MemoryBoardGroup>;
    type ChildMessage = MemoryIndicatorMessage;
    type ChildInput<'parent> = MemoryInput<'parent>;
    type Message = MemoryBoardMessage;

    fn child_keys(&self) -> impl Iterator<Item = MemoryIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for MemoryBoardGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::MemoryBoard.title())
    }
}

impl GroupNode for MemoryBoardGroup {
    type Parent = HardwareMenu;

    fn children(&self) -> &ChildNodes<Self> {
        &self.indicators
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(
        &'node self,
        hardware: &'node LatestSourceValue<HostHardwareSource>,
    ) -> MemoryInput<'node> {
        MemoryInput {
            module_temperatures: &self.module_temperatures,
            hardware,
            group_state: &self.state,
        }
    }

    fn headline<'node>(
        &'node self,
        input: &'node LatestSourceValue<HostHardwareSource>,
        config: &'node Config,
        clock: Clock,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: IconGlyph::from(Phosphor::Database(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
            value: self.indicators.value(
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
        input: &'node LatestSourceValue<HostHardwareSource>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[MemoryIndicatorKey::MemoryUsage].hover_card(self.child_input(input), config, clock)
    }

    fn update(
        &mut self,
        message: MemoryBoardMessage,
        hardware: &LatestSourceValue<HostHardwareSource>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MemoryBoardMessage> {
        match message {
            MemoryBoardMessage::ModuleTemperatures(delivery) => {
                self.module_temperatures.receive(delivery, clock);
                self.reconcile_modules();
                NodeAction::None
            }
            MemoryBoardMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = MemoryInput {
                    module_temperatures: &self.module_temperatures,
                    hardware,
                    group_state: &self.state,
                };
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            MemoryBoardMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    fn parent_reading_changed(
        &mut self,
        hardware: &LatestSourceValue<HostHardwareSource>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<MemoryBoardMessage> {
        self.reconcile_slots(hardware);
        NodeAction::None
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.indicators
            .entries
            .iter()
            .filter(|(key, _entry)| matches!(key, MemoryIndicatorKey::MemorySlot { .. }))
            .map(|(key, _entry)| self.indicators.liveness(key.clone(), &self.state))
            .fold(self.state.liveness(), Liveness::min)
    }

    fn subscription(
        &self,
        hardware: &LatestSourceValue<HostHardwareSource>,
        config: &Config,
    ) -> Subscription<MemoryBoardMessage> {
        let temperature_readers = iter::once(self.state.liveness())
            .chain(
                self.indicators
                    .entries
                    .iter()
                    .filter(|(key, _entry)| {
                        matches!(key, MemoryIndicatorKey::ModuleTemperature { .. })
                    })
                    .map(|(key, _entry)| self.indicators.liveness(key.clone(), &self.state)),
            )
            .find(|liveness| *liveness != Liveness::Closed);
        let module_temperatures = match temperature_readers {
            Some(_) => source_subscription(MemoryModuleTemperaturesSource)
                .map(MemoryBoardMessage::ModuleTemperatures),
            None => Subscription::none(),
        };
        Subscription::batch([
            module_temperatures,
            self.indicators
                .subscription(self.child_input(hardware), &self.state, config),
        ])
    }
}

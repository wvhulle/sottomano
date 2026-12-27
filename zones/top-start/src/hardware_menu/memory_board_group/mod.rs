use std::{
    fmt::{self, Display, Formatter},
    iter,
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEntry, ChildNodes, DrawPlacement, GroupHeadline, GroupState, KeyedChildEvent,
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
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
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
    type Output = ChildEntry<MemoryBoardGroup>;

    fn index(&self, key: MemoryIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for MemoryBoardGroup {
    type ChildKey = MemoryIndicatorKey;
    type Child = ChildEntry<MemoryBoardGroup>;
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

impl MemoryBoardGroup {
    fn input<'group>(
        &'group self,
        hardware: &'group LatestSourceValue<HostHardwareSource>,
    ) -> MemoryInput<'group> {
        MemoryInput {
            module_temperatures: &self.module_temperatures,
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
    ) -> Vec<MenuItem<'node, MemoryBoardMessage>> {
        self.indicators
            .menu_rows(self.input(hardware), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        hardware: &'node LatestSourceValue<HostHardwareSource>,
    ) -> Element<'node, MemoryBoardMessage> {
        let input = self.input(hardware);
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Database(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: self
                    .indicators
                    .value(MemoryIndicatorKey::MemoryUsage, input, config, clock),
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    pub fn update(
        &mut self,
        message: MemoryBoardMessage,
        config: &Config,
        clock: Clock,
        hardware: &LatestSourceValue<HostHardwareSource>,
    ) -> NodeAction<MemoryBoardMessage> {
        match message {
            MemoryBoardMessage::HardwareRenewed => {
                self.reconcile_slots(hardware);
                NodeAction::None
            }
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

    pub fn subscription(
        &self,
        config: &Config,
        hardware: &LatestSourceValue<HostHardwareSource>,
    ) -> Subscription<MemoryBoardMessage> {
        let temperature_readers = iter::once(self.state.liveness())
            .chain(
                self.indicators
                    .entries
                    .iter()
                    .filter(|(key, _entry)| {
                        matches!(key, MemoryIndicatorKey::ModuleTemperature { .. })
                    })
                    .map(|(_key, entry)| entry.state.liveness(&self.state)),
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
                .subscription(self.input(hardware), &self.state, config),
        ])
    }

    pub fn hardware_readers(&self) -> impl Iterator<Item = Liveness> {
        iter::once(self.state.liveness()).chain(
            self.indicators
                .entries
                .iter()
                .filter(|(key, _entry)| matches!(key, MemoryIndicatorKey::MemorySlot { .. }))
                .map(|(_key, entry)| entry.state.liveness(&self.state)),
        )
    }

    #[must_use]
    pub fn card(
        &self,
        hardware: &LatestSourceValue<HostHardwareSource>,
        config: &Config,
        clock: Clock,
        row: &NodeName,
    ) -> CardOffer {
        let headline = NodeName::Named(MemoryIndicatorKey::MemoryUsage.to_string().into());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(hardware),
            config,
            clock,
        )
    }
}

use std::{collections::BTreeMap, iter};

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
    indicator_alert::ToastBell,
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, PanelItem, PanelNode, PinState, Presence, RestoredStates,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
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
        memory_growth_trend::MemoryGrowthSource,
        memory_module_temperatures::{MemoryModuleTemperatures, MemoryModuleTemperaturesSource},
        memory_stall_pressure::MemoryStallPressureSource,
        memory_usage::MemorySource,
        swap_paging_activity::SwapActivitySource,
    },
    host_machine_identity::udev_hardware_identity::HostHardwareSource,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    memory_growth::{MemoryGrowthMessage, MemoryGrowthTrend},
    memory_row_lists::keyed_rows_update,
    memory_slot::MemorySlot,
    memory_usage::{MemoryUsage, MemoryUsageMessage},
    module_temperature::ModuleTemperature,
    stall_pressure::{StallPressure, StallPressureMessage},
    swap_activity::{SwapPaging, SwapPagingMessage},
};

pub mod memory_growth;
mod memory_row_lists;
mod memory_slot;
pub mod memory_usage;
mod module_temperature;
pub mod stall_pressure;
pub mod swap_activity;

pub struct MemoryBoardGroup {
    pub temperature_readout: LatestSourceValue<MemoryModuleTemperaturesSource>,
    pub memory_usage: MemoryUsage,
    pub memory_growth: MemoryGrowthTrend,
    pub stall_pressure: StallPressure,
    pub swap_paging: SwapPaging,
    pub memory_slots: BTreeMap<String, MemorySlot>,
    pub module_temperatures: BTreeMap<String, ModuleTemperature>,
    pub stored: RestoredStates,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum MemoryBoardMessage {
    HardwareRenewed,
    ModuleTemperatures(
        Result<MemoryModuleTemperatures, <MemoryModuleTemperaturesSource as Source>::SourceError>,
    ),
    MemoryUsage(MemoryUsageMessage),
    MemoryGrowth(MemoryGrowthMessage),
    StallPressure(StallPressureMessage),
    SwapPaging(SwapPagingMessage),
    MemorySlot(String, NodeStateMessage),
    ModuleTemperature(String, NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for MemoryBoardMessage {
    fn from(message: NodeStateMessage) -> Self {
        MemoryBoardMessage::State(message)
    }
}

fn any_live(livenesses: impl IntoIterator<Item = Liveness>) -> bool {
    livenesses
        .into_iter()
        .any(|liveness| liveness != Liveness::Closed)
}

impl Default for MemoryBoardGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::MemoryBoard,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            system_bus: BusLink::Connecting,
            temperature_readout: LatestSourceValue::default(),
            memory_usage: MemoryUsage {
                memory: LatestSourceValue::default(),
                memory_processes: LatestSourceValue::default(),
                state: IndicatorState {
                    bell: ToastBell::Present {
                        default_watch: AlertWatch::Watched,
                    },
                    ..row_state(MemorySource::NAME)
                },
            },
            memory_growth: MemoryGrowthTrend {
                growth: LatestSourceValue::default(),
                state: IndicatorState {
                    bell: ToastBell::Present {
                        default_watch: AlertWatch::Unwatched,
                    },
                    ..row_state(MemoryGrowthSource::NAME)
                },
            },
            stall_pressure: StallPressure {
                pressure: LatestSourceValue::default(),
                state: row_state(MemoryStallPressureSource::NAME),
            },
            swap_paging: SwapPaging {
                activity: LatestSourceValue::default(),
                swapped_processes: LatestSourceValue::default(),
                state: row_state(SwapActivitySource::NAME),
            },
            memory_slots: BTreeMap::new(),
            module_temperatures: BTreeMap::new(),
            stored: RestoredStates::Unrestored,
            state,
        }
    }
}

impl MemoryBoardGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        hardware: &'node LatestSourceValue<HostHardwareSource>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, MemoryBoardMessage>> {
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
        placed: impl Fn(&IndicatorState, Element<'node, MemoryBoardMessage>) -> Placed,
    ) -> Vec<Placed> {
        let fixed_rows = [
            shown(&self.memory_usage.state).then(|| {
                placed(
                    &self.memory_usage.state,
                    self.memory_usage
                        .view(config, clock, place, (), &self.state)
                        .map(MemoryBoardMessage::MemoryUsage),
                )
            }),
            shown(&self.memory_growth.state).then(|| {
                placed(
                    &self.memory_growth.state,
                    self.memory_growth
                        .view(config, clock, place, (), &self.state)
                        .map(MemoryBoardMessage::MemoryGrowth),
                )
            }),
            shown(&self.stall_pressure.state).then(|| {
                placed(
                    &self.stall_pressure.state,
                    self.stall_pressure
                        .view(config, clock, place, (), &self.state)
                        .map(MemoryBoardMessage::StallPressure),
                )
            }),
            (self.swap_paging.presence() == Presence::Listed && shown(&self.swap_paging.state))
                .then(|| {
                    placed(
                        &self.swap_paging.state,
                        self.swap_paging
                            .view(config, clock, place, (), &self.state)
                            .map(MemoryBoardMessage::SwapPaging),
                    )
                }),
        ]
        .into_iter()
        .flatten();
        let slot_rows = self
            .memory_slots
            .iter()
            .filter(|(_, row_node)| shown(&row_node.state))
            .map(|(key, slot)| {
                let slot_key = key.clone();
                placed(
                    &slot.state,
                    slot.view(config, clock, place, hardware, &self.state)
                        .map(move |message| {
                            MemoryBoardMessage::MemorySlot(slot_key.clone(), message)
                        }),
                )
            });
        let module_rows = self
            .module_temperatures
            .iter()
            .filter(|(_, row_node)| shown(&row_node.state))
            .map(|(key, module)| {
                let module_key = key.clone();
                placed(
                    &module.state,
                    module
                        .view(config, clock, place, &self.temperature_readout, &self.state)
                        .map(move |message| {
                            MemoryBoardMessage::ModuleTemperature(module_key.clone(), message)
                        }),
                )
            });
        fixed_rows.chain(slot_rows).chain(module_rows).collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MemoryBoardMessage> {
        let slot_keys: Vec<String> = self.memory_slots.keys().cloned().collect();
        let module_keys: Vec<String> = self.module_temperatures.keys().cloned().collect();
        NodeAction::Batch(vec![
            self.memory_usage
                .update(
                    MemoryUsageMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(MemoryBoardMessage::MemoryUsage),
            self.memory_growth
                .update(
                    MemoryGrowthMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(MemoryBoardMessage::MemoryGrowth),
            self.stall_pressure
                .update(
                    StallPressureMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(MemoryBoardMessage::StallPressure),
            self.swap_paging
                .update(
                    SwapPagingMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(MemoryBoardMessage::SwapPaging),
            keyed_rows_update(
                &mut self.memory_slots,
                &slot_keys,
                message,
                MemoryBoardMessage::MemorySlot,
                config,
                clock,
                &self.state,
            ),
            keyed_rows_update(
                &mut self.module_temperatures,
                &module_keys,
                message,
                MemoryBoardMessage::ModuleTemperature,
                config,
                clock,
                &self.state,
            ),
        ])
    }
}

impl PanelNode for MemoryBoardGroup {
    type Message = MemoryBoardMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent LatestSourceValue<HostHardwareSource>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        hardware: Self::ParentState<'node>,
    ) -> Element<'node, MemoryBoardMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, MemoryBoardMessage> {
            IconGlyph::from(Phosphor::Database(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.memory_usage.value_view(config, clock))
                    .toggles(self.state.toggles(
                        config,
                        [self.memory_usage.state.bell, self.memory_growth.state.bell],
                    )),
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
                self.memory_usage.value_view(config, clock)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: MemoryBoardMessage,
        config: &Config,
        clock: Clock,
        hardware: Self::ParentState<'_>,
    ) -> NodeAction<MemoryBoardMessage> {
        match message {
            MemoryBoardMessage::HardwareRenewed => {
                self.reconcile_slots(hardware);
                NodeAction::None
            }
            MemoryBoardMessage::ModuleTemperatures(delivery) => {
                self.temperature_readout.receive(delivery, clock);
                self.reconcile_modules();
                NodeAction::None
            }
            MemoryBoardMessage::MemoryUsage(message) => self
                .memory_usage
                .update(message, config, clock, &self.state)
                .map(MemoryBoardMessage::MemoryUsage),
            MemoryBoardMessage::MemoryGrowth(message) => self
                .memory_growth
                .update(message, config, clock, &self.state)
                .map(MemoryBoardMessage::MemoryGrowth),
            MemoryBoardMessage::StallPressure(message) => self
                .stall_pressure
                .update(message, config, clock, &self.state)
                .map(MemoryBoardMessage::StallPressure),
            MemoryBoardMessage::SwapPaging(message) => self
                .swap_paging
                .update(message, config, clock, &self.state)
                .map(MemoryBoardMessage::SwapPaging),
            MemoryBoardMessage::MemorySlot(key, message) => keyed_rows_update(
                &mut self.memory_slots,
                &[key],
                &message,
                MemoryBoardMessage::MemorySlot,
                config,
                clock,
                &self.state,
            ),
            MemoryBoardMessage::ModuleTemperature(key, message) => keyed_rows_update(
                &mut self.module_temperatures,
                &[key],
                &message,
                MemoryBoardMessage::ModuleTemperature,
                config,
                clock,
                &self.state,
            ),
            MemoryBoardMessage::State(NodeStateMessage::Restore(stored)) => {
                self.stored = RestoredStates::Restored(stored.clone());
                let message = NodeStateMessage::Restore(stored);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            MemoryBoardMessage::State(message) => {
                self.system_bus.adopt(&message);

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
    ) -> Subscription<MemoryBoardMessage> {
        let group_liveness = self.state.liveness();
        let module_temperatures = if any_live(
            iter::once(group_liveness).chain(
                self.module_temperatures
                    .values()
                    .map(|module| module.state.liveness(&self.state)),
            ),
        ) {
            source_subscription(MemoryModuleTemperaturesSource)
                .map(MemoryBoardMessage::ModuleTemperatures)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            module_temperatures,
            self.memory_usage
                .subscription(config, &self.state)
                .map(MemoryBoardMessage::MemoryUsage),
            self.memory_growth
                .subscription(config, &self.state)
                .map(MemoryBoardMessage::MemoryGrowth),
            self.stall_pressure
                .subscription(config, &self.state)
                .map(MemoryBoardMessage::StallPressure),
            self.swap_paging
                .subscription(config, &self.state)
                .map(MemoryBoardMessage::SwapPaging),
        ])
    }
}

impl MemoryBoardGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::MemoryBoard.title())
    }

    pub fn hardware_readers(&self) -> impl Iterator<Item = Liveness> {
        iter::once(self.state.liveness()).chain(
            self.memory_slots
                .values()
                .map(|slot| slot.state.liveness(&self.state)),
        )
    }

    #[must_use]
    pub fn card(
        &self,
        hardware: &LatestSourceValue<HostHardwareSource>,
        config: &Config,
        clock: Clock,
        row: &NodeName,
    ) -> Option<HoverCard> {
        let headline_name = self.memory_usage.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.memory_usage.name() => {
                Some(self.memory_usage.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.memory_growth.name() => {
                Some(
                    self.memory_growth
                        .hover_card(config, clock, (), &self.state),
                )
            }
            name if *name == self.stall_pressure.name() => {
                Some(
                    self.stall_pressure
                        .hover_card(config, clock, (), &self.state),
                )
            }
            name if *name == self.swap_paging.name() => {
                Some(self.swap_paging.hover_card(config, clock, (), &self.state))
            }
            name => self
                .memory_slots
                .values()
                .find(|slot| slot.name == *name)
                .map(|slot| slot.hover_card(config, clock, hardware, &self.state))
                .or_else(|| {
                    self.module_temperatures
                        .values()
                        .find(|module| module.name() == *name)
                        .map(|module| {
                            module.hover_card(config, clock, &self.temperature_readout, &self.state)
                        })
                }),
        }
    }
}

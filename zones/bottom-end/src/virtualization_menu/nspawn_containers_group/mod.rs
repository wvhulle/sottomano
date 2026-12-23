use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, CardedNode};
use sottomano_surfaces::{
    background_runtime::background_work::push_polled_subscription,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
};
use sottomano_system_readings::{
    Source, nspawn_containers::machined_nspawn_containers::NspawnContainersReadoutSource,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
pub mod nspawn_container_row;

use std::{collections::BTreeMap, mem::take};

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, Space, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupState, Liveness, NodeAction, NodeStateMessage, NodeValue, PanelItem,
    PanelNode, PinState, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::nspawn_containers::machined_nspawn_containers::{
    NspawnContainer, NspawnContainersReadout,
};
use sottomano_toml_config::Config;

pub use self::nspawn_container_row::{NspawnContainerMessage, NspawnContainerRow, ServiceSwitch};
use super::reconciled_rows::reconciled_rows;

pub struct NspawnContainersGroup {
    pub readout: LatestSourceValue<NspawnContainersReadoutSource>,
    pub containers: BTreeMap<String, NspawnContainerRow>,
    pub restored: RestoredStates,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum NspawnContainersMessage {
    Containers(
        Result<
            Arc<NspawnContainersReadout>,
            <NspawnContainersReadoutSource as Source>::SourceError,
        >,
    ),
    Container(String, NspawnContainerMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for NspawnContainersMessage {
    fn from(message: NodeStateMessage) -> Self {
        NspawnContainersMessage::State(message)
    }
}

fn nspawn_glyph() -> IconGlyph {
    Phosphor::Hexagon(Weight::Regular).into()
}

impl Default for NspawnContainersGroup {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Connecting,
            readout: LatestSourceValue::default(),
            containers: BTreeMap::new(),
            restored: RestoredStates::default(),
            state: GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::NspawnContainers,
            )),
        }
    }
}

impl NspawnContainersGroup {
    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, NspawnContainersMessage> {
        NodeValue::from(&self.readout).view(config, |_readout| Space::new().into())
    }

    fn reconcile_containers(&mut self) -> NodeAction<NspawnContainersMessage> {
        let Some(readout) = self.readout.get() else {
            return NodeAction::None;
        };
        let records = readout.containers.clone();
        let system_bus = self.system_bus.clone();
        self.containers = reconciled_rows(
            take(&mut self.containers),
            records,
            &self.state,
            &self.restored,
            |container: &NspawnContainer| container.machine_name.clone(),
            |row: NspawnContainerRow, container| row.adopt(container, &system_bus),
            |container: NspawnContainer, state| NspawnContainerRow {
                service_switch: ServiceSwitch::new(&container, &system_bus),
                container,
                state,
            },
        );
        NodeAction::None
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, NspawnContainersMessage>> {
        self.containers
            .iter()
            .map(|(name, container)| {
                container.state.menu_item(
                    container
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            &self.readout,
                            &self.state,
                        )
                        .map(move |message| {
                            NspawnContainersMessage::Container(name.clone(), message)
                        }),
                    &self.state,
                )
            })
            .collect()
    }

    fn forward_to_containers(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<NspawnContainersMessage> {
        NodeAction::Batch(
            self.containers
                .iter_mut()
                .map(|(name, container)| {
                    let name = name.clone();
                    container
                        .update(
                            NspawnContainerMessage::State(message.clone()),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(move |message| {
                            NspawnContainersMessage::Container(name.clone(), message)
                        })
                })
                .collect(),
        )
    }
}

impl PanelNode for NspawnContainersGroup {
    type Message = NspawnContainersMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NspawnContainersMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NspawnContainersMessage> {
            nspawn_glyph().view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(config))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_group: Vec<Element<'node, _>> = match self.state.pin {
                    PinState::Pinned => vec![
                        PanelItem::new(
                            row![icon_view(config), self.headline_view(config)]
                                .spacing(config.theme.spacing.item_gap)
                                .align_y(Alignment::Center)
                                .into(),
                        )
                        .group_view(&self.state, config),
                    ],
                    PinState::Unpinned => Vec::new(),
                };
                Row::with_children(
                    pinned_group.into_iter().chain(
                        self.containers
                            .iter()
                            .filter(|(_name, row)| {
                                row.state.effective_pin(&self.state) == PinState::Pinned
                            })
                            .map(|(name, row)| {
                                row.view(
                                    config,
                                    clock,
                                    DrawPlacement::PanelItem,
                                    &self.readout,
                                    &self.state,
                                )
                                .map(move |message| {
                                    NspawnContainersMessage::Container(name.clone(), message)
                                })
                            }),
                    ),
                )
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => row![icon_view(config), self.headline_view(config)]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: NspawnContainersMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NspawnContainersMessage> {
        match message {
            NspawnContainersMessage::Containers(delivery) => {
                self.readout.receive_push_polled(delivery, clock);
                self.reconcile_containers()
            }
            NspawnContainersMessage::Container(name, message) => {
                let Some(container) = self.containers.get_mut(&name) else {
                    return NodeAction::None;
                };
                container
                    .update(message, config, clock, &self.state)
                    .map(move |message| NspawnContainersMessage::Container(name.clone(), message))
            }
            NspawnContainersMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.system_bus.adopt(&message);

                self.restored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_containers(&message, config, clock),
                ])
            }
            NspawnContainersMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_containers(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<NspawnContainersMessage> {
        let listed = self.state.liveness() != Liveness::Closed
            || self
                .containers
                .values()
                .any(|container| container.state.liveness(&self.state) != Liveness::Closed);
        Subscription::batch(
            [if listed {
                self.system_bus
                    .subscription(|system_bus| {
                        push_polled_subscription(NspawnContainersReadoutSource { system_bus })
                    })
                    .map(NspawnContainersMessage::Containers)
            } else {
                Subscription::none()
            }]
            .into_iter()
            .chain(self.containers.iter().map(|(name, container)| {
                container
                    .subscription(config, &self.state)
                    .with(name.clone())
                    .map(|(name, message)| NspawnContainersMessage::Container(name, message))
            })),
        )
    }
}

impl NspawnContainersGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::NspawnContainers.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        self.containers
            .get(&row.to_string())
            .map(|container| container.hover_card(config, clock, &self.readout, &self.state))
    }
}

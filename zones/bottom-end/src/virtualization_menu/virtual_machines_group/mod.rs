use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, CardedNode};
use sottomano_surfaces::{
    background_runtime::background_work::push_polled_subscription,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
};
use sottomano_system_readings::{
    Source, qemu_virtual_machines::running_virtual_machines::VirtualMachinesReadoutSource,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
mod machine_record;
mod virtual_machine_rows;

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
use sottomano_system_readings::qemu_virtual_machines::running_virtual_machines::VirtualMachinesReadout;
use sottomano_toml_config::Config;

pub use self::{
    machine_record::MachineRecord,
    virtual_machine_rows::{VirtualMachineMessage, VirtualMachineRow},
};
use super::reconciled_rows::reconciled_rows;

pub struct VirtualMachinesGroup {
    pub readout: LatestSourceValue<VirtualMachinesReadoutSource>,
    pub machines: BTreeMap<String, VirtualMachineRow>,
    pub restored: RestoredStates,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum VirtualMachinesMessage {
    Machines(
        Result<Arc<VirtualMachinesReadout>, <VirtualMachinesReadoutSource as Source>::SourceError>,
    ),
    Machine(String, VirtualMachineMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for VirtualMachinesMessage {
    fn from(message: NodeStateMessage) -> Self {
        VirtualMachinesMessage::State(message)
    }
}

fn machines_glyph() -> IconGlyph {
    Phosphor::Browsers(Weight::Regular).into()
}

impl Default for VirtualMachinesGroup {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Connecting,
            readout: LatestSourceValue::default(),
            machines: BTreeMap::new(),
            restored: RestoredStates::default(),
            state: GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::VirtualMachines,
            )),
        }
    }
}

impl VirtualMachinesGroup {
    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, VirtualMachinesMessage> {
        NodeValue::from(&self.readout).view(config, |_readout| Space::new().into())
    }

    fn reconcile_machines(&mut self) -> NodeAction<VirtualMachinesMessage> {
        let Some(readout) = self.readout.get() else {
            return NodeAction::None;
        };
        let records: Vec<MachineRecord> = readout
            .machines
            .iter()
            .cloned()
            .map(Box::new)
            .map(MachineRecord::Running)
            .chain(
                readout
                    .inactive_domains
                    .iter()
                    .cloned()
                    .map(MachineRecord::Inactive),
            )
            .collect();
        self.machines = reconciled_rows(
            take(&mut self.machines),
            records,
            &self.state,
            &self.restored,
            MachineRecord::name,
            |kept: VirtualMachineRow, record| VirtualMachineRow { record, ..kept },
            |record, state| VirtualMachineRow { record, state },
        );
        NodeAction::None
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, VirtualMachinesMessage>> {
        self.machines
            .iter()
            .map(|(name, machine)| {
                machine.state.menu_item(
                    machine
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            &self.readout,
                            &self.state,
                        )
                        .map(move |message| VirtualMachinesMessage::Machine(name.clone(), message)),
                    &self.state,
                )
            })
            .collect()
    }

    fn forward_to_machines(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<VirtualMachinesMessage> {
        NodeAction::Batch(
            self.machines
                .iter_mut()
                .map(|(name, machine)| {
                    let name = name.clone();
                    machine
                        .update(
                            VirtualMachineMessage::State(message.clone()),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(move |message| VirtualMachinesMessage::Machine(name.clone(), message))
                })
                .collect(),
        )
    }
}

impl PanelNode for VirtualMachinesGroup {
    type Message = VirtualMachinesMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, VirtualMachinesMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, VirtualMachinesMessage> {
            machines_glyph().view(config.theme.font.icon_size_px, text_color)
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
                        self.machines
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
                                    VirtualMachinesMessage::Machine(name.clone(), message)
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
        message: VirtualMachinesMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<VirtualMachinesMessage> {
        match message {
            VirtualMachinesMessage::Machines(delivery) => {
                self.readout.receive_push_polled(delivery, clock);
                self.reconcile_machines()
            }
            VirtualMachinesMessage::Machine(name, message) => {
                let Some(machine) = self.machines.get_mut(&name) else {
                    return NodeAction::None;
                };
                machine
                    .update(message, config, clock, &self.state)
                    .map(move |message| VirtualMachinesMessage::Machine(name.clone(), message))
            }
            VirtualMachinesMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.system_bus.adopt(&message);

                self.restored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_machines(&message, config, clock),
                ])
            }
            VirtualMachinesMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_machines(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<VirtualMachinesMessage> {
        let listed = self.state.liveness() != Liveness::Closed
            || self
                .machines
                .values()
                .any(|machine| machine.state.liveness(&self.state) != Liveness::Closed);
        if listed {
            self.system_bus
                .subscription(|system_bus| {
                    push_polled_subscription(VirtualMachinesReadoutSource { system_bus })
                })
                .map(VirtualMachinesMessage::Machines)
        } else {
            Subscription::none()
        }
    }
}

impl VirtualMachinesGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::VirtualMachines.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        self.machines
            .get(&row.to_string())
            .map(|machine| machine.hover_card(config, clock, &self.readout, &self.state))
    }
}

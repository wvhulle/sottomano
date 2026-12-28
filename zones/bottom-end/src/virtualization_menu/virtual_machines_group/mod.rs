mod machine_record;
mod virtual_machine_indicator;
use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage,
    NodeValue, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::guest_indicators::GuestName,
};
use sottomano_system_readings::{
    Source,
    qemu_virtual_machines::running_virtual_machines::{
        VirtualMachinesReadout, VirtualMachinesReadoutSource,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

pub use self::{
    machine_record::MachineRecord,
    virtual_machine_indicator::{VirtualMachineIndicator, VirtualMachineMessage},
};

pub struct VirtualMachinesGroup {
    pub readout: LatestSourceValue<VirtualMachinesReadoutSource>,
    pub system_bus: BusLink<SystemBus>,
    pub indicators: ChildNodes<VirtualMachinesGroup>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum VirtualMachinesMessage {
    Machines(Result<VirtualMachinesReadout, <VirtualMachinesReadoutSource as Source>::SourceError>),
    Indicator(KeyedChildEvent<GuestName, VirtualMachineMessage>),
    State(NodeStateMessage),
}

impl Default for VirtualMachinesGroup {
    fn default() -> Self {
        Self {
            readout: LatestSourceValue::default(),
            system_bus: BusLink::Connecting,
            indicators: ChildNodes::default(),
            state: GroupState::from(IndicatorGroupKey::sole(
                IndicatorGroupFamily::VirtualMachines,
            )),
        }
    }
}

impl From<KeyedChildEvent<GuestName, VirtualMachineMessage>> for VirtualMachinesMessage {
    fn from(event: KeyedChildEvent<GuestName, VirtualMachineMessage>) -> Self {
        VirtualMachinesMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for VirtualMachinesMessage {
    fn from(message: NodeStateMessage) -> Self {
        VirtualMachinesMessage::State(message)
    }
}

impl Index<GuestName> for VirtualMachinesGroup {
    type Output = dyn IndicatorNode<VirtualMachinesGroup>;

    fn index(&self, key: GuestName) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for VirtualMachinesGroup {
    type ChildKey = GuestName;
    type Child = dyn IndicatorNode<VirtualMachinesGroup>;
    type ChildMessage = VirtualMachineMessage;
    type ChildInput<'parent> = &'parent LatestSourceValue<VirtualMachinesReadoutSource>;
    type Message = VirtualMachinesMessage;

    fn child_keys(&self) -> impl Iterator<Item = GuestName> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for VirtualMachinesGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::VirtualMachines.title())
    }
}

impl VirtualMachinesGroup {
    fn reconcile_machines(&mut self) {
        let Some(readout) = self.readout.get() else {
            return;
        };
        let machines = readout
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
            .map(|record| {
                (
                    GuestName::from(record.name()),
                    VirtualMachineIndicator::from(record),
                )
            })
            .collect();
        self.indicators.replace_quiet(&self.state, machines);
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, VirtualMachinesMessage>> {
        self.indicators
            .menu_rows(&self.readout, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, VirtualMachinesMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Browsers(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Shown(
                    NodeValue::from(&self.readout).view(config, |_reading| Space::new().into()),
                ),
                gestures: NodeGestures::default(),
            },
            &self.readout,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators
            .named_card(row, &self.readout, config, clock)
    }

    pub fn update(
        &mut self,
        message: VirtualMachinesMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<VirtualMachinesMessage> {
        match message {
            VirtualMachinesMessage::Machines(delivery) => {
                self.readout.receive(delivery, clock);
                self.reconcile_machines();
                NodeAction::None
            }
            VirtualMachinesMessage::Indicator(KeyedChildEvent { key, event }) => self
                .indicators
                .update(key, event, &self.readout, &self.state, config, clock),
            VirtualMachinesMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<VirtualMachinesMessage> {
        match self.indicators.widest_liveness(&self.state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(VirtualMachinesReadoutSource { system_bus })
                })
                .map(VirtualMachinesMessage::Machines),
        }
    }
}

use std::collections::BTreeMap;

use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, KeyedGroupMessage, ListedIndicator, group_state_changed, replace_indicators,
};
use sottomano_surfaces::{
    glyph_icons::icon_glyph::IconGlyph, menu_handles::menu_group_keys::VirtualizationGroupKey,
};

use crate::virtualization_menu::{VirtualizationMenu, menu_routing::VirtualizationMenuMessage};
mod machine_record;
mod virtual_machine_indicator;
use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, DrawPlacement, GroupHeadline, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage, NodeValue,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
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
    pub indicators: BTreeMap<GuestName, Box<dyn IndicatorNode<VirtualMachinesGroup>>>,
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
            indicators: BTreeMap::new(),
            state: GroupState::default(),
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for VirtualMachinesGroup {
    type ChildKey = GuestName;
    type Child = dyn IndicatorNode<VirtualMachinesGroup>;
    type ChildMessage = VirtualMachineMessage;
    type ChildInput<'parent> = &'parent LatestSourceValue<VirtualMachinesReadoutSource>;
    type Message = VirtualMachinesMessage;

    fn child_keys(&self) -> impl Iterator<Item = GuestName> {
        self.indicators.keys().cloned()
    }
}

impl Display for VirtualMachinesGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::VirtualMachines.title())
    }
}

impl VirtualMachinesGroup {
    fn reconcile_machines(&mut self, group_key: VirtualizationGroupKey) {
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
        replace_indicators(&mut self.indicators, machines, &group_key, &self.state);
    }
}

impl GroupNode for VirtualMachinesGroup {
    type Parent = VirtualizationMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                VirtualMachineIndicator::discovered_glyph(),
                "Each virtual machine",
                VirtualMachineIndicator::listed_sections(),
            )
            .pressed(&VirtualMachineIndicator::listed_presses())
            .pressed(&VirtualMachineIndicator::listed_window_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) -> &LatestSourceValue<VirtualMachinesReadoutSource> {
        &self.readout
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Browsers(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Shown(
                NodeValue::from(&self.readout).view(config, |_reading| Space::new().into()),
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &VirtualizationGroupKey,
        message: VirtualMachinesMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<VirtualMachinesMessage> {
        match message {
            VirtualMachinesMessage::Machines(delivery) => {
                self.readout.receive(delivery, clock);
                self.reconcile_machines(*group_key);
                NodeAction::None
            }
            VirtualMachinesMessage::Indicator(KeyedChildEvent { key, event }) => {
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    &self.readout,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            VirtualMachinesMessage::State(message) => {
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: (), _config: &Config) -> Subscription<VirtualMachinesMessage> {
        match self
            .liveness_among(self.child_keys(), &self.state)
            .min(self.state.liveness())
        {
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

impl From<KeyedGroupMessage<VirtualizationGroupKey, VirtualMachinesMessage>>
    for VirtualizationMenuMessage
{
    fn from(keyed: KeyedGroupMessage<VirtualizationGroupKey, VirtualMachinesMessage>) -> Self {
        VirtualizationMenuMessage::VirtualMachines(keyed.message)
    }
}

impl TryFrom<VirtualizationMenuMessage> for VirtualMachinesMessage {
    type Error = VirtualizationMenuMessage;

    fn try_from(message: VirtualizationMenuMessage) -> Result<Self, VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::VirtualMachines(message) => Ok(message),
            other => Err(other),
        }
    }
}

use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, KeyedGroupMessage, ListedIndicator, replace_indicators,
};
use sottomano_surfaces::menu_handles::menu_group_keys::VirtualizationGroupKey;

use crate::virtualization_menu::{VirtualizationMenu, menu_routing::VirtualizationMenuMessage};
mod limited_cgroup_indicator;
use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    mem::take,
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupHeadline, GroupState, HeadlineValue, IndicatorNode, KeyedChildEvent,
    Liveness, NodeAction, NodeGestures, NodeStateMessage, NodeValue, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    indicator_keys::guest_indicators::GuestName,
};
use sottomano_system_readings::{
    Source,
    cgroup_memory_limits::{LimitedCgroups, LimitedCgroupsSource},
};
use sottomano_toml_config::Config;

pub use self::limited_cgroup_indicator::{LimitedCgroupIndicator, WatchCgroupPressed};

pub struct CgroupMemoryLimitsGroup {
    pub readout: LatestSourceValue<LimitedCgroupsSource>,
    pub first_seen_oom_kills: BTreeMap<GuestName, u64>,
    pub indicators: BTreeMap<GuestName, Box<dyn IndicatorNode<CgroupMemoryLimitsGroup>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum CgroupMemoryLimitsMessage {
    Cgroups(Result<LimitedCgroups, <LimitedCgroupsSource as Source>::SourceError>),
    Indicator(KeyedChildEvent<GuestName, WatchCgroupPressed>),
    State(NodeStateMessage),
}

impl Default for CgroupMemoryLimitsGroup {
    fn default() -> Self {
        Self {
            readout: LatestSourceValue::default(),
            first_seen_oom_kills: BTreeMap::new(),
            indicators: BTreeMap::new(),
            state: GroupState::from(IndicatorGroupKey::sole(
                IndicatorGroupFamily::CgroupMemoryLimits,
            )),
        }
    }
}

impl From<KeyedChildEvent<GuestName, WatchCgroupPressed>> for CgroupMemoryLimitsMessage {
    fn from(event: KeyedChildEvent<GuestName, WatchCgroupPressed>) -> Self {
        CgroupMemoryLimitsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for CgroupMemoryLimitsMessage {
    fn from(message: NodeStateMessage) -> Self {
        CgroupMemoryLimitsMessage::State(message)
    }
}

impl Index<GuestName> for CgroupMemoryLimitsGroup {
    type Output = dyn IndicatorNode<CgroupMemoryLimitsGroup>;

    fn index(&self, key: GuestName) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for CgroupMemoryLimitsGroup {
    type ChildKey = GuestName;
    type Child = dyn IndicatorNode<CgroupMemoryLimitsGroup>;
    type ChildMessage = WatchCgroupPressed;
    type ChildInput<'parent> = &'parent LatestSourceValue<LimitedCgroupsSource>;
    type Message = CgroupMemoryLimitsMessage;

    fn child_keys(&self) -> impl Iterator<Item = GuestName> {
        self.indicators.keys().cloned()
    }
}

impl Display for CgroupMemoryLimitsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::CgroupMemoryLimits.title())
    }
}

impl CgroupMemoryLimitsGroup {
    fn reconcile_cgroups(&mut self) {
        let Some(readout) = self.readout.get() else {
            return;
        };
        let previous = take(&mut self.first_seen_oom_kills);
        self.first_seen_oom_kills = readout
            .cgroups
            .iter()
            .map(|cgroup| {
                let cgroup_name = GuestName::from(cgroup.unit_name.clone());
                let first_seen = previous
                    .get(&cgroup_name)
                    .copied()
                    .unwrap_or(cgroup.memory.event_counts.oom_kills);
                (cgroup_name, first_seen)
            })
            .collect();
        let cgroups = readout
            .cgroups
            .iter()
            .map(|cgroup| {
                let cgroup_name = GuestName::from(cgroup.unit_name.clone());
                let first_seen = self.first_seen_oom_kills[&cgroup_name];
                (
                    cgroup_name,
                    LimitedCgroupIndicator::limited(cgroup.clone(), first_seen),
                )
            })
            .collect();
        replace_indicators(&mut self.indicators, cgroups, &self.state);
    }
}

impl GroupNode for CgroupMemoryLimitsGroup {
    type Parent = VirtualizationMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                "Each limited cgroup",
                LimitedCgroupIndicator::listed_sections(),
            )
            .pressed(&LimitedCgroupIndicator::listed_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) -> &LatestSourceValue<LimitedCgroupsSource> {
        &self.readout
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
            icon: IconGlyph::from(Phosphor::ChartPieSlice(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Shown(
                NodeValue::from(&self.readout).view(config, |_reading| Space::new().into()),
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        message: CgroupMemoryLimitsMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<CgroupMemoryLimitsMessage> {
        match message {
            CgroupMemoryLimitsMessage::Cgroups(delivery) => {
                self.readout.receive(delivery, clock);
                self.reconcile_cgroups();
                NodeAction::None
            }
            CgroupMemoryLimitsMessage::Indicator(KeyedChildEvent { key, event }) => {
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    &self.readout,
                    &self.state,
                    config,
                    clock,
                )
            }
            CgroupMemoryLimitsMessage::State(message) => {
                Self::group_state_changed(&mut self.indicators, message, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: (),
        _config: &Config,
    ) -> Subscription<CgroupMemoryLimitsMessage> {
        match self
            .liveness_among(self.child_keys(), &self.state)
            .min(self.state.liveness())
        {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                source_subscription(LimitedCgroupsSource).map(CgroupMemoryLimitsMessage::Cgroups)
            }
        }
    }
}

impl From<KeyedGroupMessage<VirtualizationGroupKey, CgroupMemoryLimitsMessage>>
    for VirtualizationMenuMessage
{
    fn from(keyed: KeyedGroupMessage<VirtualizationGroupKey, CgroupMemoryLimitsMessage>) -> Self {
        VirtualizationMenuMessage::CgroupMemoryLimits(keyed.message)
    }
}

impl TryFrom<VirtualizationMenuMessage> for CgroupMemoryLimitsMessage {
    type Error = VirtualizationMenuMessage;

    fn try_from(message: VirtualizationMenuMessage) -> Result<Self, VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::CgroupMemoryLimits(message) => Ok(message),
            other => Err(other),
        }
    }
}

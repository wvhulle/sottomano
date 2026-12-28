mod limited_cgroup_indicator;
use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    mem::take,
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage, NodeValue,
    panel_node::PanelNode,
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
    cgroup_memory_limits::{LimitedCgroups, LimitedCgroupsSource},
};
use sottomano_toml_config::Config;

pub use self::limited_cgroup_indicator::{LimitedCgroupIndicator, WatchCgroupPressed};

pub struct CgroupMemoryLimitsGroup {
    pub readout: LatestSourceValue<LimitedCgroupsSource>,
    pub first_seen_oom_kills: BTreeMap<GuestName, u64>,
    pub indicators: ChildNodes<CgroupMemoryLimitsGroup>,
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
            indicators: ChildNodes::default(),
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
        &self.indicators[key]
    }
}

impl PanelNode for CgroupMemoryLimitsGroup {
    type ChildKey = GuestName;
    type Child = dyn IndicatorNode<CgroupMemoryLimitsGroup>;
    type ChildMessage = WatchCgroupPressed;
    type ChildInput<'parent> = &'parent LatestSourceValue<LimitedCgroupsSource>;
    type Message = CgroupMemoryLimitsMessage;

    fn child_keys(&self) -> impl Iterator<Item = GuestName> {
        self.indicators.entries.keys().cloned()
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
        self.indicators.replace_quiet(&self.state, cgroups);
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, CgroupMemoryLimitsMessage>> {
        self.indicators
            .menu_rows(&self.readout, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, CgroupMemoryLimitsMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::ChartPieSlice(Weight::Regular))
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
        message: CgroupMemoryLimitsMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<CgroupMemoryLimitsMessage> {
        match message {
            CgroupMemoryLimitsMessage::Cgroups(delivery) => {
                self.readout.receive(delivery, clock);
                self.reconcile_cgroups();
                NodeAction::None
            }
            CgroupMemoryLimitsMessage::Indicator(KeyedChildEvent { key, event }) => self
                .indicators
                .update(key, event, &self.readout, &self.state, config, clock),
            CgroupMemoryLimitsMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<CgroupMemoryLimitsMessage> {
        match self.indicators.widest_liveness(&self.state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                source_subscription(LimitedCgroupsSource).map(CgroupMemoryLimitsMessage::Cgroups)
            }
        }
    }
}

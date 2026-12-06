mod limited_cgroup_row;
use std::collections::BTreeMap;

use iced::{Element, Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::snapshot_subscription, clock::Clock, terminal_command::TerminalCommand,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    cgroup_memory_limits::{LimitedCgroup, LimitedCgroups},
    system_protocol_clients::sysfs_cgroup_memory::{MemoryBound, MemoryPressure, SwapUsage},
};
use sottomano_toml_config::{Config, severity::Severity};

use self::limited_cgroup_row::LimitedCgroupRow;
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
    group_menus::group_menu_state::GroupMenuState,
};

const STALL_WARNING_PERCENT: f64 = 10.0;
const CGTOP_PRESS_HINT: &str = "watch it in systemd-cgtop";

fn bound_text(memory_bound: MemoryBound) -> String {
    match memory_bound {
        MemoryBound::Unbounded => "none".to_owned(),
        MemoryBound::Bytes(bound_bytes) => bound_bytes.to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionOomKills {
    NoneSinceFirstSeen,
    KilledSinceFirstSeen,
}

struct LimitedCgroupIndicator<'view> {
    cgroup: &'view LimitedCgroup,
    session_oom_kills: SessionOomKills,
}

impl LimitedCgroupIndicator<'_> {
    fn detail_entries(&self) -> Vec<LabeledValue> {
        let memory = &self.cgroup.memory;
        let mut detail_entries = vec![
            LabeledValue::new("In use", memory.current.to_string()),
            LabeledValue::new("Throttled above", bound_text(memory.high)),
            LabeledValue::new("Hard cap", bound_text(memory.max)),
        ];
        if let SwapUsage::Accounted(swap_current) = memory.swap_current {
            detail_entries.push(LabeledValue::new(
                "Swap",
                match memory.swap_max {
                    MemoryBound::Unbounded => swap_current.to_string(),
                    MemoryBound::Bytes(swap_cap) => format!("{swap_current} of {swap_cap}"),
                },
            ));
        }
        if let MemoryPressure::StalledPercent(stalled_percent) =
            memory.stalled_percent_last_ten_seconds
        {
            detail_entries.push(LabeledValue::new(
                "Stalled on memory (10 s)",
                format!("{stalled_percent:.1} %"),
            ));
        }
        detail_entries.extend([
            LabeledValue::new(
                "Times throttled",
                memory.event_counts.throttled_at_high.to_string(),
            ),
            LabeledValue::new(
                "Times at hard cap",
                memory.event_counts.reached_max.to_string(),
            ),
            LabeledValue::new(
                "Processes killed",
                memory.event_counts.oom_kills.to_string(),
            ),
            LabeledValue::new("Cgroup", self.cgroup.cgroup_path.clone()),
        ]);
        detail_entries
    }
}

impl<'view> LimitedCgroupIndicator<'view> {
    fn state(&self) -> StatusLook {
        let memory = &self.cgroup.memory;
        if self.session_oom_kills == SessionOomKills::KilledSinceFirstSeen {
            StatusLook {
                severity: Severity::Critical,
                ..StatusLook::default()
            }
        } else if memory.exceeds_high()
            || matches!(
                memory.stalled_percent_last_ten_seconds,
                MemoryPressure::StalledPercent(stalled_percent) if stalled_percent > STALL_WARNING_PERCENT
            )
        {
            StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            }
        } else {
            StatusLook::default()
        }
    }

    fn usage_text(&self) -> String {
        let memory = &self.cgroup.memory;
        match memory.limit() {
            Some(limit) => format!("{} / {limit}", memory.current),
            None => format!("{}, no cap", memory.current),
        }
    }

    fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Memory",
            dictionary_table(self.detail_entries()),
        )]
    }

    fn indicator(self) -> GroupIndicator<'view> {
        GroupIndicator::glyph_only(
            self.cgroup.unit_name.clone(),
            Phosphor::Gauge(Weight::Regular).into(),
        )
        .with_status_look(self.state())
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(self.usage_text()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }
}

#[derive(Default)]
pub struct CgroupMemoryLimitsGroup {
    listing: SubscribedSnapshot<LimitedCgroups>,
    first_seen_oom_kills: BTreeMap<String, u64>,
}

#[derive(Debug)]
pub enum CgroupMemoryLimitsMessage {
    Cgroups(SnapshotDelivery<LimitedCgroups>),
}

#[derive(Debug, Clone)]
pub enum CgroupMemoryLimitsInteraction {
    OpenCgroupTop(TerminalCommand),
}

impl CgroupMemoryLimitsGroup {
    pub fn subscription(&self) -> Subscription<CgroupMemoryLimitsMessage> {
        snapshot_subscription::<LimitedCgroups>(()).map(CgroupMemoryLimitsMessage::Cgroups)
    }

    pub fn update(
        &mut self,
        message: CgroupMemoryLimitsMessage,
        clock: Clock,
    ) -> Task<CgroupMemoryLimitsMessage> {
        match message {
            CgroupMemoryLimitsMessage::Cgroups(delivery) => {
                self.listing.receive(delivery, clock);
                self.remember_first_oom_kill_counts();
                Task::none()
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: CgroupMemoryLimitsInteraction,
    ) -> Task<CgroupMemoryLimitsMessage> {
        match interaction {
            CgroupMemoryLimitsInteraction::OpenCgroupTop(cgroup_top) => cgroup_top.open(),
        }
    }

    fn remember_first_oom_kill_counts(&mut self) {
        for cgroup in self
            .listing
            .get()
            .into_iter()
            .flat_map(|listing| listing.cgroups.iter())
        {
            self.first_seen_oom_kills
                .entry(cgroup.cgroup_path.clone())
                .or_insert(cgroup.memory.event_counts.oom_kills);
        }
    }

    fn cgroup_indicator<'view>(
        &self,
        cgroup: &'view LimitedCgroup,
    ) -> LimitedCgroupIndicator<'view> {
        LimitedCgroupIndicator {
            cgroup,
            session_oom_kills: match self.first_seen_oom_kills.get(&cgroup.cgroup_path) {
                Some(first_seen) if cgroup.memory.event_counts.oom_kills > *first_seen => {
                    SessionOomKills::KilledSinceFirstSeen
                }
                _ => SessionOomKills::NoneSinceFirstSeen,
            },
        }
    }
}

impl CgroupMemoryLimitsGroup {
    fn group_rows<'view>(&'view self, config: &'view Config) -> Vec<GroupIndicator<'view>> {
        let cgroup_glyph = Phosphor::ChartPieSlice(Weight::Regular);
        let cgroup_row = move |cgroup: &'view LimitedCgroup| {
            self.cgroup_indicator(cgroup)
                .indicator()
                .with_hover_card(Box::new(move |_| {
                    self.listing
                        .hover_card_with(self.cgroup_indicator(cgroup).hover_card())
                }))
                .on_press(
                    CGTOP_PRESS_HINT,
                    CgroupMemoryLimitsInteraction::OpenCgroupTop(TerminalCommand::running(
                        config,
                        [
                            "systemd-cgtop".to_owned(),
                            "--order=memory".to_owned(),
                            cgroup.cgroup_path.clone(),
                        ],
                    )),
                )
        };
        self.listing.indicator_rows(
            |listing| listing.cgroups.iter().map(cgroup_row).collect(),
            cgroup_glyph.into(),
        )
    }
}

#[derive(Clone, Copy)]
pub struct CgroupMemoryLimitsGroupNode<'model> {
    pub cgroup_memory_limits: &'model CgroupMemoryLimitsGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> CgroupMemoryLimitsGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::CgroupMemoryLimits)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::CgroupMemoryLimits.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::CgroupMemoryLimits,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::CgroupMemoryLimits.title(),
                Phosphor::ChartPieSlice(Weight::Regular).into(),
            ),
        )
    }
}

impl<'model> PanelNode<'model> for CgroupMemoryLimitsGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let config = self.config;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        group
            .cgroup_memory_limits
            .group_rows(config)
            .into_iter()
            .map(|indicator| Box::new(LimitedCgroupRow { group, indicator }) as BoxedNode<'model>)
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

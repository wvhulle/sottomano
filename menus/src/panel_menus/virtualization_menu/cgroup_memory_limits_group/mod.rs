use std::{borrow::Cow, collections::BTreeMap, marker::PhantomData};

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::snapshot_subscription, clock::Clock, terminal_command::TerminalCommand,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    cgroup_memory_limits::{LimitedCgroup, LimitedCgroups},
    system_protocol_clients::sysfs_cgroup_memory::{MemoryBound, MemoryPressure, SwapUsage},
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{
            ErasedIndicator, ErasedNode, Held, Indicator, IndicatorGroup, PanelNode, Press, Refresh,
        },
        pressed_row::PressedRow,
        source_placeholder::SourcePlaceholder,
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::menu_routing::PanelMenusMessage,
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

impl LimitedCgroupIndicator<'_> {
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

impl<'model> PanelNode<'model> for LimitedCgroupIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(self.cgroup.unit_name.clone()))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Gauge(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let status_look: StatusLook = self.state();
        status_look
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for LimitedCgroupIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(self.usage_text()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

impl<'model> PanelNode<'model> for &'model CgroupMemoryLimitsGroup {
    type Message = CgroupMemoryLimitsMessage;
    type Interaction = CgroupMemoryLimitsInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::CgroupMemoryLimits.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ChartPieSlice(Weight::Regular).into())
    }

    fn children(&self, config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let cgroup_limits = *self;
        let Some(listing) = cgroup_limits.listing.get() else {
            return vec![
                ErasedIndicator(SourcePlaceholder {
                    snapshot: &cgroup_limits.listing,
                    glyph: Phosphor::ChartPieSlice(Weight::Regular).into(),
                    refresh: Refresh::Unrefreshable,
                    source: PhantomData,
                })
                .into(),
            ];
        };
        listing
            .cgroups
            .iter()
            .map(|cgroup| {
                ErasedIndicator(PressedRow {
                    row: cgroup_limits.cgroup_indicator(cgroup),
                    left_click: Press::Does {
                        does: CGTOP_PRESS_HINT,
                        interaction: CgroupMemoryLimitsInteraction::OpenCgroupTop(
                            TerminalCommand::running(
                                config,
                                [
                                    "systemd-cgtop".to_owned(),
                                    "--order=memory".to_owned(),
                                    cgroup.cgroup_path.clone(),
                                ],
                            ),
                        ),
                    },
                })
                .into()
            })
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model CgroupMemoryLimitsGroup {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::CgroupMemoryLimits)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::CgroupMemoryLimits.title()),
            status: StatusLook::default(),
        })
    }
}

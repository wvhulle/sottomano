use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::CardedNode;
use sottomano_surfaces::{
    background_runtime::background_work::polled_subscription,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
};
use sottomano_system_readings::{Source, cgroup_memory_limits::LimitedCgroupsSource};
mod limited_cgroup_row;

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
use sottomano_system_readings::cgroup_memory_limits::{LimitedCgroup, LimitedCgroups};
use sottomano_toml_config::Config;

pub use self::limited_cgroup_row::{LimitedCgroupMessage, LimitedCgroupRow};
use super::reconciled_rows::reconciled_rows;

pub struct CgroupMemoryLimitsGroup {
    pub readout: LatestSourceValue<LimitedCgroupsSource>,
    pub cgroups: BTreeMap<String, LimitedCgroupRow>,
    pub restored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum CgroupMemoryLimitsMessage {
    Cgroups(Result<Arc<LimitedCgroups>, <LimitedCgroupsSource as Source>::SourceError>),
    Cgroup(String, LimitedCgroupMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CgroupMemoryLimitsMessage {
    fn from(message: NodeStateMessage) -> Self {
        CgroupMemoryLimitsMessage::State(message)
    }
}

fn cgroups_glyph() -> IconGlyph {
    Phosphor::ChartPieSlice(Weight::Regular).into()
}

impl Default for CgroupMemoryLimitsGroup {
    fn default() -> Self {
        Self {
            readout: LatestSourceValue::default(),
            cgroups: BTreeMap::new(),
            restored: RestoredStates::default(),
            state: GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::CgroupMemoryLimits,
            )),
        }
    }
}

impl CgroupMemoryLimitsGroup {
    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, CgroupMemoryLimitsMessage> {
        NodeValue::from(&self.readout).view(config, |_readout| Space::new().into())
    }

    fn reconcile_cgroups(&mut self) -> NodeAction<CgroupMemoryLimitsMessage> {
        let Some(readout) = self.readout.get() else {
            return NodeAction::None;
        };
        let records = readout.cgroups.clone();
        self.cgroups = reconciled_rows(
            take(&mut self.cgroups),
            records,
            &self.state,
            &self.restored,
            |cgroup: &LimitedCgroup| cgroup.unit_name.clone(),
            |kept: LimitedCgroupRow, cgroup| LimitedCgroupRow { cgroup, ..kept },
            |cgroup: LimitedCgroup, state| LimitedCgroupRow {
                first_seen_oom_kills: cgroup.memory.event_counts.oom_kills,
                cgroup,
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
    ) -> Vec<MenuItem<'node, CgroupMemoryLimitsMessage>> {
        self.cgroups
            .iter()
            .map(|(name, cgroup)| {
                cgroup.state.menu_item(
                    cgroup
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            &self.readout,
                            &self.state,
                        )
                        .map(move |message| {
                            CgroupMemoryLimitsMessage::Cgroup(name.clone(), message)
                        }),
                    &self.state,
                )
            })
            .collect()
    }

    fn forward_to_cgroups(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<CgroupMemoryLimitsMessage> {
        NodeAction::Batch(
            self.cgroups
                .iter_mut()
                .map(|(name, cgroup)| {
                    let name = name.clone();
                    cgroup
                        .update(
                            LimitedCgroupMessage::State(message.clone()),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(move |message| {
                            CgroupMemoryLimitsMessage::Cgroup(name.clone(), message)
                        })
                })
                .collect(),
        )
    }
}

impl PanelNode for CgroupMemoryLimitsGroup {
    type Message = CgroupMemoryLimitsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CgroupMemoryLimitsMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, CgroupMemoryLimitsMessage> {
            cgroups_glyph().view(config.theme.font.icon_size_px, text_color)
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
                        self.cgroups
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
                                    CgroupMemoryLimitsMessage::Cgroup(name.clone(), message)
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
        message: CgroupMemoryLimitsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CgroupMemoryLimitsMessage> {
        match message {
            CgroupMemoryLimitsMessage::Cgroups(delivery) => {
                self.readout.receive_polled(delivery, clock);
                self.reconcile_cgroups()
            }
            CgroupMemoryLimitsMessage::Cgroup(name, message) => {
                let Some(cgroup) = self.cgroups.get_mut(&name) else {
                    return NodeAction::None;
                };
                cgroup
                    .update(message, config, clock, &self.state)
                    .map(move |message| CgroupMemoryLimitsMessage::Cgroup(name.clone(), message))
            }
            CgroupMemoryLimitsMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.restored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_cgroups(&message, config, clock),
                ])
            }
            CgroupMemoryLimitsMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_cgroups(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<CgroupMemoryLimitsMessage> {
        let listed = self.state.liveness() != Liveness::Closed
            || self
                .cgroups
                .values()
                .any(|cgroup| cgroup.state.liveness(&self.state) != Liveness::Closed);
        if listed {
            polled_subscription(LimitedCgroupsSource).map(CgroupMemoryLimitsMessage::Cgroups)
        } else {
            Subscription::none()
        }
    }
}

impl CgroupMemoryLimitsGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::CgroupMemoryLimits.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        self.cgroups
            .get(&row.to_string())
            .map(|cgroup| cgroup.hover_card(config, clock, &self.readout, &self.state))
    }
}

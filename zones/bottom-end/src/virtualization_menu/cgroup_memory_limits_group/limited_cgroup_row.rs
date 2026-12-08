use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
    NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, terminal_command::TerminalCommand},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Section, SectionBadge, SectionBody, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::StatusLook,
        themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    cgroup_memory_limits::LimitedCgroup,
    system_protocol_clients::sysfs_cgroup_memory::{MemoryBound, MemoryPressure, SwapUsage},
};
use sottomano_toml_config::{Config, severity::Severity};

const STALL_WARNING_PERCENT: f64 = 10.0;

fn bound_text(memory_bound: MemoryBound) -> String {
    match memory_bound {
        MemoryBound::Unbounded => "none".to_owned(),
        MemoryBound::Bytes(bound_bytes) => bound_bytes.to_string(),
    }
}

fn cgroup_glyph() -> IconGlyph {
    Phosphor::Gauge(Weight::Regular).into()
}

pub struct LimitedCgroupRow {
    pub cgroup: LimitedCgroup,
    pub first_seen_oom_kills: u64,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum LimitedCgroupMessage {
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for LimitedCgroupMessage {
    fn from(message: NodeStateMessage) -> Self {
        LimitedCgroupMessage::State(message)
    }
}

impl LimitedCgroupRow {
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

    fn look(&self) -> StatusLook {
        let memory = &self.cgroup.memory;
        if memory.event_counts.oom_kills > self.first_seen_oom_kills {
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

    #[must_use]
    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, LimitedCgroupMessage> {
        status_glyph(cgroup_glyph(), self.look(), config.theme.font.icon_size_px)
    }

    #[must_use]
    pub fn value_view<'node>(
        &self,
        config: &Config,
        _place: DrawPlacement,
    ) -> Element<'node, LimitedCgroupMessage> {
        panel_figures(&config.theme.font, self.usage_text()).into()
    }
}

impl PanelNode for LimitedCgroupRow {
    type Message = LimitedCgroupMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, LimitedCgroupMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, ())
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            cgroup_glyph(),
                            self.look(),
                            config.theme.font.icon_size_px,
                        ))
                        .value(self.value_view(config, placement))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, placement))
                .pressed_by(self.gestures(config, ()))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, placement),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, LimitedCgroupMessage> {
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed("watch it in systemd-cgtop"),
                response: GestureResponse::Sends(LimitedCgroupMessage::Pressed),
            }],
        }
    }

    fn update(
        &mut self,
        message: LimitedCgroupMessage,
        config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<LimitedCgroupMessage> {
        match message {
            LimitedCgroupMessage::Pressed => NodeAction::Run(
                TerminalCommand::running(
                    config,
                    [
                        "systemd-cgtop".to_owned(),
                        "--order=memory".to_owned(),
                        self.cgroup.cgroup_path.clone(),
                    ],
                )
                .open(),
            ),
            LimitedCgroupMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for LimitedCgroupRow {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.cgroup.unit_name.clone()))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            vec![Section {
                title: "Memory",
                badge: SectionBadge::ShellBuilt,
                body: SectionBody::from(dictionary_table(self.detail_entries())),
            }]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}

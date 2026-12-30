use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::Element;
use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures, PressStates,
    SectionNode,
    panel_node::PanelNode,
    press_states::{PressNode, PressOffer},
};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, terminal_command::TerminalCommand},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    shell_theme::{
        engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    cgroup_memory_limits::{LimitedCgroup, LimitedCgroupsSource},
    system_protocol_clients::sysfs_cgroup_memory::{MemoryBound, MemoryPressure, SwapUsage},
};
use sottomano_toml_config::{Config, severity::Severity};

use super::CgroupMemoryLimitsGroup;

#[derive(Debug, Clone, Copy)]
pub struct WatchCgroupPressed;

const STALL_WARNING_PERCENT: f64 = 10.0;

fn bound_text(memory_bound: MemoryBound) -> String {
    match memory_bound {
        MemoryBound::Unbounded => "none".to_owned(),
        MemoryBound::Bytes(bound_bytes) => bound_bytes.to_string(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LimitedCgroupSection {
    Memory,
}

pub struct LimitedCgroupIndicator {
    pub state: ChildState,
    pub cgroup: LimitedCgroup,
    pub first_seen_oom_kills: u64,
    pub sections: BTreeMap<LimitedCgroupSection, SectionNode<LimitedCgroupIndicator>>,
    pub press_states: PressStates<LimitedCgroupIndicator, ()>,
}

impl LimitedCgroupIndicator {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Gauge(Weight::Regular).into()
    }

    pub(crate) fn listed_sections()
    -> BTreeMap<LimitedCgroupSection, SectionNode<LimitedCgroupIndicator>> {
        BTreeMap::from([(
            LimitedCgroupSection::Memory,
            SectionNode::<LimitedCgroupIndicator>::listed(
                "Memory",
                |node, input, _config, _clock| {
                    input.titled_section("Memory", |_readout| {
                        SectionBody::from(dictionary_table(node.detail_entries()))
                    })
                },
            ),
        )])
    }

    pub(crate) fn listed_presses() -> PressStates<LimitedCgroupIndicator, ()> {
        PressStates {
            current: |_node, _input| PressOffer::Offered(()),
            presses: BTreeMap::from([(
                (),
                vec![PressNode {
                    gesture: MouseGesture::LeftClick,
                    does: "watch it in systemd-cgtop",
                    respond: |_node, (), _input, _config| {
                        GestureResponse::Sends(WatchCgroupPressed)
                    },
                }],
            )]),
        }
    }
}

impl LimitedCgroupIndicator {
    #[must_use]
    pub fn limited(cgroup: LimitedCgroup, first_seen_oom_kills: u64) -> Self {
        Self {
            state: ChildState::default(),
            cgroup,
            first_seen_oom_kills,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }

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
}

impl Display for LimitedCgroupIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.cgroup.unit_name)
    }
}

impl Index<LimitedCgroupSection> for LimitedCgroupIndicator {
    type Output = SectionNode<LimitedCgroupIndicator>;

    fn index(&self, section: LimitedCgroupSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for LimitedCgroupIndicator {
    type ChildKey = LimitedCgroupSection;
    type Child = SectionNode<LimitedCgroupIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent LatestSourceValue<LimitedCgroupsSource>;
    type Message = WatchCgroupPressed;

    fn child_keys(&self) -> impl Iterator<Item = LimitedCgroupSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<CgroupMemoryLimitsGroup> for LimitedCgroupIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        _input: &'node LatestSourceValue<LimitedCgroupsSource>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, WatchCgroupPressed> {
        status_glyph(
            self.node_glyph(),
            self.look(),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _input: &'node LatestSourceValue<LimitedCgroupsSource>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, WatchCgroupPressed> {
        ControlledValue::Uncontrolled(panel_figures(&config.theme.font, self.usage_text()).into())
    }

    fn gestures<'node>(
        &'node self,
        input: &'node LatestSourceValue<LimitedCgroupsSource>,
        config: &'node Config,
    ) -> NodeGestures<'node, WatchCgroupPressed> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn update(
        &mut self,
        _message: WatchCgroupPressed,
        _input: &LatestSourceValue<LimitedCgroupsSource>,
        config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<WatchCgroupPressed>> {
        TerminalCommand::running(
            config,
            ProgramLaunch::new(
                "systemd-cgtop",
                ["--order=memory".to_owned(), self.cgroup.cgroup_path.clone()],
            ),
        )
        .into()
    }
}

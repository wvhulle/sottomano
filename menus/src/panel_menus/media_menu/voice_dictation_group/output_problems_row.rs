use iced::{Element, Subscription};
use notulist_client::OutputProblem;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource, voice_dictation_input::notulist_dbus_output_problems::NotulistOutputProblems,
};
use sottomano_toml_config::severity::Severity;

use super::{VoiceDictationGroup, VoiceDictationSource};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh, PanelVisibility},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        media_menu::voice_dictation_group::VoiceDictationGroupNode, menu_routing::PanelMenusMessage,
    },
};

pub(crate) const NOTULIST_OUTPUT_PROBLEMS_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::Keyboard(Weight::Regular));

pub fn notulist_output_problems_indicator(output: &NotulistOutputProblems) -> GroupIndicator<'_> {
    let state = if output.problems.iter().any(OutputProblem::blocks_typing) {
        StatusLook {
            activity: Activity::Off,
            severity: Severity::Critical,
        }
    } else {
        StatusLook {
            severity: Severity::Warning,
            ..StatusLook::default()
        }
    };
    let panel_visibility = if output.problems.is_empty() {
        PanelVisibility::Hidden
    } else {
        PanelVisibility::Shown
    };
    let badge = match output.problems.len() {
        0 | 1 => ReadoutBadge::Unbadged,
        count => ReadoutBadge::Counted(count),
    };
    GroupIndicator::glyph_only(
        NotulistOutputProblems::NAME,
        Phosphor::Keyboard(Weight::Regular).into(),
    )
    .with_status_look(state)
    .with_readout(IndicatorReadout {
        label: ReadoutLabel::Unlabeled,
        gauge: ReadoutGauge::Ungauged,
        badge,
    })
    .with_panel_visibility(panel_visibility)
    .with_hover_card(Box::new(move |_| {
        notulist_output_problems_hover_card(output)
    }))
}

pub fn notulist_output_problems_hover_card(output: &NotulistOutputProblems) -> Vec<Section> {
    output.problems.iter().map(output_problem_section).collect()
}

const fn output_problem_label(problem: &OutputProblem) -> &'static str {
    match problem {
        OutputProblem::TextFieldTypingUnavailable(_) => "No input method",
        OutputProblem::AnotherInputMethodOwnsSeat => "Seat taken",
        OutputProblem::VirtualKeyboardTypingUnavailable(_) => "Virtual keyboard failed",
        OutputProblem::TranscriptDiscardedWithoutTarget => "Transcript discarded",
    }
}

fn output_problem_section(problem: &OutputProblem) -> Section {
    Section::new(
        output_problem_label(problem),
        dictionary_table([LabeledValue::new("Details", problem.to_string())]),
    )
}

impl VoiceDictationGroup {
    pub(super) fn output_problems_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.output_problems
            .indicator_rows(
                |held_snapshot| notulist_output_problems_indicator(held_snapshot).when_shown(),
                NOTULIST_OUTPUT_PROBLEMS_FALLBACK_GLYPH,
            )
            .into_iter()
            .map(|row| self.output_problems_indicator(row))
            .collect()
    }

    fn output_problems_indicator<'view>(
        &'view self,
        problems_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        problems_indicator
            .with_hover_card(Box::new(move |_| {
                self.output_problems
                    .sections_described_by(notulist_output_problems_hover_card)
            }))
            .refreshed_by(Self::refreshed_from(VoiceDictationSource::OutputProblems))
    }
}

pub struct OutputProblemsRow<'model> {
    pub group: VoiceDictationGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for OutputProblemsRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, Subscription, widget::Space};
use notulist_dictation_proxy::OutputProblem;
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, Presence,
        SectionNode, panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_keys::voice_dictation_indicators::VoiceDictationIndicatorKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    voice_dictation_input::notulist_dbus_output_problems::{
        NotulistOutputProblems, NotulistOutputProblemsSource,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{VoiceDictationGroup, VoiceDictationReadings, VoiceIndicatorMessage};

const OUTPUT_PROBLEMS_GLYPH: Phosphor = Phosphor::Keyboard(Weight::Regular);

fn problems_look(output: &NotulistOutputProblems) -> StatusLook {
    if output.problems.is_empty() {
        StatusLook::default()
    } else if output.problems.iter().any(OutputProblem::blocks_typing) {
        StatusLook {
            activity: Activity::Off,
            severity: Severity::Critical,
        }
    } else {
        StatusLook {
            severity: Severity::Warning,
            ..StatusLook::default()
        }
    }
}

fn notulist_output_problems_section(output: &NotulistOutputProblems) -> SectionBody {
    if output.problems.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no typing problems".into()),
        };
    }
    SectionBody::from(dictionary_table(output.problems.iter().map(|problem| {
        LabeledValue::new(output_problem_label(problem), problem.to_string())
    })))
}

const fn output_problem_label(problem: &OutputProblem) -> &'static str {
    match problem {
        OutputProblem::TextFieldTypingUnavailable(_) => "No input method",
        OutputProblem::AnotherInputMethodOwnsSeat => "Seat taken",
        OutputProblem::VirtualKeyboardTypingUnavailable(_) => "Virtual keyboard failed",
        OutputProblem::TranscriptDiscardedWithoutTarget => "Transcript discarded",
    }
}

pub struct OutputProblems {
    pub state: ChildState,
    pub problems: LatestSourceValue<NotulistOutputProblemsSource>,
    pub sections: BTreeMap<OutputProblemsSection, SectionNode<OutputProblems>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutputProblemsSection {
    Problems,
}

impl Default for OutputProblems {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            problems: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                OutputProblemsSection::Problems,
                SectionNode::<OutputProblems>::listed(
                    NotulistOutputProblemsSource::NAME,
                    |node, _input, _config, _clock| {
                        node.problems.section(notulist_output_problems_section)
                    },
                ),
            )]),
        }
    }
}

impl Display for OutputProblems {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        VoiceDictationIndicatorKey::OutputProblems.fmt(formatter)
    }
}

impl Index<OutputProblemsSection> for OutputProblems {
    type Output = SectionNode<OutputProblems>;

    fn index(&self, section: OutputProblemsSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for OutputProblems {
    type ChildKey = OutputProblemsSection;
    type Child = SectionNode<OutputProblems>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent VoiceDictationReadings;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = OutputProblemsSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<VoiceDictationGroup> for OutputProblems {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: &VoiceDictationReadings, _clock: Clock) -> Presence {
        match NodeValue::from(&self.problems) {
            NodeValue::Fresh(output) | NodeValue::Stale(output) if output.problems.is_empty() => {
                Presence::Unlisted
            }
            NodeValue::Fresh(_) | NodeValue::Stale(_) => Presence::Listed,
            NodeValue::Missing(cause) => cause.presence(),
        }
    }
    fn icon<'node>(
        &'node self,
        _input: &'node VoiceDictationReadings,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, VoiceIndicatorMessage> {
        let size = config.theme.font.icon_size_px;
        let glyph = IconGlyph::from(OUTPUT_PROBLEMS_GLYPH);
        let Some(output) = self.problems.get() else {
            return glyph.view(size, text_color);
        };
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(problems_look(output), clock);
        let badge = match output.problems.len() {
            0 | 1 => ReadoutBadge::Unbadged,
            count => ReadoutBadge::Counted(count),
        };
        badged(config, status_glyph(glyph, look, size), badge, look)
    }
    fn value<'node>(
        &'node self,
        _input: &'node VoiceDictationReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, VoiceIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(&self.problems).view(config, |_| Space::new().into()),
        )
    }

    fn update(
        &mut self,
        message: VoiceIndicatorMessage,
        _input: &VoiceDictationReadings,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<VoiceIndicatorMessage>> {
        let VoiceIndicatorMessage::OutputProblems(delivery) = message else {
            return NodeAction::None;
        };
        self.problems.receive(delivery, clock);
        let Some(output) = self.problems.get() else {
            return NodeAction::None;
        };
        self.state
            .indicator_mut()
            .observed(problems_look(output).severity, config, clock)
    }

    fn subscription(
        &self,
        input: &VoiceDictationReadings,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<VoiceIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => input
                .session_bus
                .subscription(|session_bus| {
                    source_subscription(NotulistOutputProblemsSource { session_bus })
                })
                .map(VoiceIndicatorMessage::OutputProblems),
        }
    }
}

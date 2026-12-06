use notulist_client::OutputProblem;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource, voice_dictation_input::notulist_dbus_output_problems::NotulistOutputProblems,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{VoiceDictationGroup, VoiceDictationSource};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge},
        panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::media_menu::voice_dictation_group::{
        VoiceDictationInteraction, VoiceDictationMessage,
    },
};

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

pub struct OutputProblems<'model> {
    pub voice: &'model VoiceDictationGroup,
}

impl<'model> PanelNode<'model> for OutputProblems<'model> {
    type Message = VoiceDictationMessage;
    type Interaction = VoiceDictationInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(NotulistOutputProblems::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Keyboard(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.voice
            .output_problems
            .sections_described_by(notulist_output_problems_hover_card)
    }
}

impl<'model> Indicator<'model> for OutputProblems<'model> {
    type Reading = NotulistOutputProblems;

    fn reading(&self) -> Held<'model, NotulistOutputProblems> {
        Held::from(&self.voice.output_problems)
    }

    fn listed(&self, output: &'model NotulistOutputProblems) -> Presence {
        if output.problems.is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    fn readout(
        &self,
        output: &'model NotulistOutputProblems,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            badge: match output.problems.len() {
                0 | 1 => ReadoutBadge::Unbadged,
                count => ReadoutBadge::Counted(count),
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        output: &'model NotulistOutputProblems,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            NotulistOutputProblems::NAME,
            if output.problems.iter().any(OutputProblem::blocks_typing) {
                StatusLook {
                    activity: Activity::Off,
                    severity: Severity::Critical,
                }
            } else {
                StatusLook {
                    severity: Severity::Warning,
                    ..StatusLook::default()
                }
            },
        )
    }

    fn refresh(
        &self,
        _config: &Config,
    ) -> Refresh<VoiceDictationMessage, VoiceDictationInteraction> {
        Refresh::Interaction(VoiceDictationGroup::refreshed_from(
            VoiceDictationSource::OutputProblems,
        ))
    }
}

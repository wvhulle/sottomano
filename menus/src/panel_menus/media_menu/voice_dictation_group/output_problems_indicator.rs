use notulist_client::OutputProblem;
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource, voice_dictation_input::notulist_dbus_output_problems::NotulistOutputProblems,
};
use sottomano_toml_config::severity::Severity;

use super::{VoiceDictationGroup, VoiceDictationSource};
use crate::group_indicators::{
    group_indicator::{GroupIndicator, PanelVisibility},
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::IndicatorListing,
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
    output
        .problems
        .iter()
        .map(output_problem_section)
        .collect::<Vec<_>>()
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
    pub(super) fn output_problems_listing(&self) -> IndicatorListing<'_> {
        self.output_problems
            .indicator_listing(
                |held_snapshot| notulist_output_problems_indicator(held_snapshot).when_shown(),
                NOTULIST_OUTPUT_PROBLEMS_FALLBACK_GLYPH,
            )
            .map_indicators(|row| self.output_problems_indicator(row))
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

#[cfg(test)]
mod tests {
    use notulist_client::{InputMethodError, VirtualKeyboardError};

    use super::*;
    use crate::group_indicators::group_indicator::PanelVisibility;

    #[test]
    fn no_problems_stay_off_the_panel() {
        let quiet = NotulistOutputProblems {
            problems: Vec::new(),
        };
        assert_eq!(
            notulist_output_problems_indicator(&quiet).panel_visibility,
            PanelVisibility::Hidden
        );
    }

    #[test]
    fn a_discarded_transcript_only_warns_but_a_missing_input_method_fails() {
        let discarded = NotulistOutputProblems {
            problems: vec![OutputProblem::TranscriptDiscardedWithoutTarget],
        };
        let blocked = NotulistOutputProblems {
            problems: vec![
                OutputProblem::TranscriptDiscardedWithoutTarget,
                OutputProblem::TextFieldTypingUnavailable(
                    InputMethodError::WaylandCompositorUnreachable,
                ),
            ],
        };
        let discarded_indicator = notulist_output_problems_indicator(&discarded);
        let blocked_indicator = notulist_output_problems_indicator(&blocked);
        assert_eq!(
            discarded_indicator.shown_status_look(),
            StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            }
        );
        assert_eq!(
            blocked_indicator.shown_status_look(),
            StatusLook {
                activity: Activity::Off,
                severity: Severity::Critical
            }
        );
        assert_eq!(
            blocked_indicator
                .shown_readout()
                .expect("a readout indicator")
                .badge,
            ReadoutBadge::Counted(2)
        );
    }

    #[test]
    fn each_problem_gets_its_own_titled_section() {
        let problems = [
            OutputProblem::AnotherInputMethodOwnsSeat,
            OutputProblem::VirtualKeyboardTypingUnavailable(
                VirtualKeyboardError::VirtualKeyboardProtocolNotOffered,
            ),
        ];
        let titles: Vec<String> = problems
            .iter()
            .map(|problem| output_problem_section(problem).title.text().to_owned())
            .collect();
        assert_eq!(
            titles,
            [
                "Seat taken".to_owned(),
                "Virtual keyboard failed".to_owned()
            ]
        );
    }
}

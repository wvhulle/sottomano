use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::{clock::Clock, terminal_command::TerminalCommand},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, SectionTitle, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_durations::duration_text,
};
use sottomano_system_readings::{
    SnapshotSource,
    systemd_units_journal::journal_previous_shutdown::{
        JobResult, LastShutdown, StopOutcome, UnitStop,
    },
};
use sottomano_toml_config::Config;

use super::{SystemdManagerGroup, SystemdManagerInteraction, SystemdManagerMessage};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Press},
};

const LAST_SHUTDOWN_GLYPH: Phosphor = Phosphor::Power(Weight::Regular);

fn unit_stop_table_row(unit_stop: &UnitStop) -> TableRecord<2> {
    let cells = match &unit_stop.outcome {
        StopOutcome::Unfinished => ["did not finish".into(), ValueCell::Blank],
        StopOutcome::Finished {
            duration,
            job_result,
            ..
        } => [
            ValueCell::duration(*duration),
            if *job_result == JobResult::Done {
                ValueCell::Blank
            } else {
                job_result.to_string().into()
            },
        ],
    };
    TableRecord::with_cells(unit_stop.unit.name(), cells).level(unit_stop.outcome.severity())
}

pub(super) fn last_shutdown_hover_card(shutdown: &LastShutdown) -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            "Slowest stops at last shutdown",
            "From the previous boot's journal: shutdown start to its last entry. Amber stops \
             crossed slow_shutdown_stop_secs or never finished.",
        ),
        headed_table(
            [
                ColumnHeading::titled("Took"),
                ColumnHeading::titled("Result").align_x(Horizontal::Left),
            ],
            shutdown.slowest_stops.iter().map(unit_stop_table_row),
        ),
    )]
}

pub struct LastShutdownNode<'model> {
    pub systemd_manager: &'model SystemdManagerGroup,
}

impl<'model> PanelNode<'model> for LastShutdownNode<'model> {
    type Message = SystemdManagerMessage;
    type Interaction = SystemdManagerInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(LastShutdown::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(LAST_SHUTDOWN_GLYPH.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.systemd_manager
            .last_shutdown
            .sections_described_by(last_shutdown_hover_card)
    }
}

impl<'model> Indicator<'model> for LastShutdownNode<'model> {
    type Reading = LastShutdown;

    fn reading(&self) -> Held<'model, LastShutdown> {
        Held::from(&self.systemd_manager.last_shutdown)
    }

    fn readout(
        &self,
        shutdown: &'model LastShutdown,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(duration_text(shutdown.duration, config.calendar.locale)),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        shutdown: &'model LastShutdown,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::of_severity(
            LastShutdown::NAME,
            shutdown
                .slowest_stops
                .iter()
                .map(|stop| stop.outcome.severity())
                .max()
                .unwrap_or_default(),
        )
    }

    fn pressed(
        &self,
        shutdown: &'model LastShutdown,
        config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, SystemdManagerInteraction> {
        match gesture {
            MouseGesture::LeftClick => Press::Does {
                does: TerminalCommand::JOURNAL_PRESS_HINT,
                interaction: SystemdManagerInteraction::OpenLog(TerminalCommand::journal(
                    config,
                    shutdown.follow_log_args(),
                )),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}

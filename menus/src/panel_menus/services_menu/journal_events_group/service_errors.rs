use std::time::SystemTime;

use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, SectionTitle, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    SnapshotSource,
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::journal_service_errors::{ServiceErrorEntry, ServiceErrors, UnitErrors},
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge},
        panel_node::{Held, Indicator, PanelNode, Presence, Press},
    },
    panel_menus::services_menu::journal_events_group::{
        JournalEventsInteraction, JournalEventsMessage, JournalScopeGroup, MESSAGE_CAP,
        TerminalCommand, shown_while_alerting,
    },
};

pub(super) const SERVICE_ERRORS_GLYPH: Phosphor = Phosphor::WarningCircle(Weight::Regular);

fn unit_errors_table_row(unit_errors: &UnitErrors) -> TableRecord<3> {
    let message: String = unit_errors
        .latest_message
        .chars()
        .take(MESSAGE_CAP)
        .collect();
    TableRecord::with_cells(
        unit_errors.unit.name(),
        [
            ValueCell::Time {
                at: unit_errors.latest.into(),
                format: LocalizedTimeFormat::TimeOfDay,
            },
            ValueCell::Hint(unit_errors.count.to_string()),
            message.into(),
        ],
    )
    .level(unit_errors.severity)
}

pub(super) fn live_service_errors(entries: &[ServiceErrorEntry], now: SystemTime) -> ServiceErrors {
    unexpired_events(entries, now).collect()
}

pub(super) fn service_errors_state(errors: &ServiceErrors) -> StatusLook {
    StatusLook {
        severity: errors
            .by_unit_oldest_first
            .iter()
            .map(|unit_errors| unit_errors.severity)
            .max()
            .unwrap_or_default(),
        ..StatusLook::default()
    }
}

pub(super) fn service_errors_panel_visibility(errors: &ServiceErrors) -> Presence {
    shown_while_alerting(
        errors
            .by_unit_oldest_first
            .iter()
            .map(|unit_errors| unit_errors.severity),
    )
}

pub(super) fn service_errors_hover_card(errors: &ServiceErrors) -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            "Service errors",
            "Journal entries at err or worse from .service units in the last hour, newest message \
             per service.",
        ),
        headed_table(
            [
                ColumnHeading::titled("Latest"),
                ColumnHeading::titled("Count"),
                ColumnHeading::titled("Message").align_x(Horizontal::Left),
            ],
            errors
                .by_unit_oldest_first
                .iter()
                .map(unit_errors_table_row),
        ),
    )]
}

pub struct ServiceErrorLog<'model> {
    pub scope_group: &'model JournalScopeGroup,
    pub now: SystemTime,
}

impl<'model> PanelNode<'model> for ServiceErrorLog<'model> {
    type Message = JournalEventsMessage;
    type Interaction = JournalEventsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(Vec::<ServiceErrorEntry>::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(SERVICE_ERRORS_GLYPH.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.scope_group
            .service_errors
            .sections_described_by(|held_entries| {
                service_errors_hover_card(&live_service_errors(held_entries, self.now))
            })
    }
}

impl<'model> Indicator<'model> for ServiceErrorLog<'model> {
    type Reading = Vec<ServiceErrorEntry>;

    fn reading(&self) -> Held<'model, Vec<ServiceErrorEntry>> {
        Held::from(&self.scope_group.service_errors)
    }

    fn listed(&self, entries: &'model Vec<ServiceErrorEntry>) -> Presence {
        service_errors_panel_visibility(&live_service_errors(entries, self.now))
    }

    fn readout(
        &self,
        entries: &'model Vec<ServiceErrorEntry>,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let occurrences = live_service_errors(entries, self.now);
        IndicatorReadout {
            badge: match occurrences.by_unit_oldest_first.len() {
                0 => ReadoutBadge::Unbadged,
                count => ReadoutBadge::Counted(count),
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        entries: &'model Vec<ServiceErrorEntry>,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            Vec::<ServiceErrorEntry>::NAME,
            service_errors_state(&live_service_errors(entries, self.now)),
        )
    }

    fn pressed(
        &self,
        entries: &'model Vec<ServiceErrorEntry>,
        config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, JournalEventsInteraction> {
        let occurrences = live_service_errors(entries, self.now);
        match gesture {
            MouseGesture::LeftClick => Press::Does {
                does: TerminalCommand::JOURNAL_PRESS_HINT,
                interaction: JournalEventsInteraction::OpenLog(TerminalCommand::journal(
                    config,
                    occurrences.follow_log_args(),
                )),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}

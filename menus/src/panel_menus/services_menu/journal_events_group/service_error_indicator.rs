use std::time::SystemTime;

use iced::alignment::Horizontal;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::{
    SnapshotSource,
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::journal_service_errors::{ServiceErrorEntry, ServiceErrors, UnitErrors},
};

use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, PanelVisibility},
        indicator_drawing::ReadoutBadge,
    },
    panel_menus::services_menu::journal_events_group::{
        JournalScopeGroup, MESSAGE_CAP, shown_while_alerting,
    },
};

pub(super) const SERVICE_ERRORS_GLYPH: Phosphor = Phosphor::WarningCircle(Weight::Regular);

impl JournalScopeGroup {
    pub(super) fn wired_service_errors_indicator<'view>(
        &'view self,
        service_errors_row: GroupIndicator<'view>,
        now: SystemTime,
    ) -> GroupIndicator<'view> {
        service_errors_row.with_hover_card(Box::new(move |_| {
            self.service_errors.sections_described_by(|held_entries| {
                service_errors_hover_card(&live_service_errors(held_entries, now))
            })
        }))
    }
}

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

pub(super) fn service_errors_state(errors: &ServiceErrors) -> IndicatorState {
    IndicatorState {
        activity: Activity::On,
        severity: errors
            .by_unit_oldest_first
            .iter()
            .map(|unit_errors| unit_errors.severity)
            .max()
            .unwrap_or_default(),
    }
}

pub(super) fn service_errors_panel_visibility(errors: &ServiceErrors) -> PanelVisibility {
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

pub(super) fn service_errors_indicator<'view>(errors: ServiceErrors) -> GroupIndicator<'view> {
    let badge = match errors.by_unit_oldest_first.len() {
        0 => ReadoutBadge::Unbadged,
        count => ReadoutBadge::Counted(count),
    };
    let panel_visibility = service_errors_panel_visibility(&errors);
    GroupIndicator::glyph_only(
        Vec::<ServiceErrorEntry>::NAME,
        SERVICE_ERRORS_GLYPH.into(),
        service_errors_state(&errors),
    )
    .with_badge(badge)
    .with_panel_visibility(panel_visibility)
    .with_hover_card(Box::new(move |_| service_errors_hover_card(&errors)))
}

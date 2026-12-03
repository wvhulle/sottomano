use std::num::NonZeroUsize;

use bytesize::ByteSize;
use chrono::Locale;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    notification_toasts::{
        ongoing_toast::{NotificationProgress, SeverityToast},
        toast_body::definition_list,
    },
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::memory_usage::{Memory, MemoryProcesses},
};
use sottomano_toml_config::severity::Severity;

use super::{MemoryBoardGroup, MemoryBoardInteraction, MemoryBoardSource};
use crate::group_indicators::{
    gauge::percent_fill,
    group_indicator::GroupIndicator,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::IndicatorListing,
};

pub(super) const MEMORY_USAGE_GLYPH: Phosphor = Phosphor::Memory(Weight::Regular);

const FULL_WARNING_PERCENT: i64 = 75;
const LISTED_PROCESSES: NonZeroUsize = NonZeroUsize::new(10).unwrap();
const FULL_CRITICAL_PERCENT: i64 = 90;

pub fn memory_processes_sections(memory_processes: &MemoryProcesses) -> Vec<Section> {
    vec![Section::new(
        "Resident memory",
        dictionary_table(memory_processes.processes.iter().map(|process| {
            LabeledValue::new(process.name.clone(), Quantity::size(process.resident))
        }))
        .truncated_to(LISTED_PROCESSES),
    )]
}

pub fn memory_indicator(memory: &Memory, locale: Locale) -> GroupIndicator<'_> {
    let state = IndicatorState {
        activity: Activity::On,
        severity: match memory.percent() {
            used if used > FULL_CRITICAL_PERCENT => Severity::Critical,
            used if used > FULL_WARNING_PERCENT => Severity::Warning,
            _ => Severity::Normal,
        },
    };
    let fill = percent_fill(memory.percent());
    let available_bytes = memory
        .total
        .as_u64()
        .checked_sub(memory.used.as_u64())
        .expect("used memory is derived as MemTotal minus MemAvailable");
    let toast_body = definition_list([
        ("Used", Quantity::size(memory.used).localized_text(locale)),
        (
            "Available",
            Quantity::size(ByteSize::b(available_bytes)).localized_text(locale),
        ),
    ]);
    GroupIndicator::glyph_only(
        Memory::NAME,
        Phosphor::Memory(Weight::Regular).into(),
        state,
    )
    .with_readout(IndicatorReadout {
        label: ReadoutLabel::Unlabeled,
        gauge: ReadoutGauge::Gauged { fill, live: fill },
        badge: ReadoutBadge::Unbadged,
    })
    .with_state_toast(
        SeverityToast::new(Severity::Critical, "RAM almost full")
            .with_body(toast_body)
            .with_progress(NotificationProgress::Measured(fill)),
    )
    .with_hover_card(Box::new(move |_| memory_hover_card(memory)))
}

pub fn memory_hover_card(memory: &Memory) -> Vec<Section> {
    vec![Section::new(
        "Usage",
        dictionary_table([
            LabeledValue::new("RAM used", Quantity::share(percent_fill(memory.percent()))),
            LabeledValue::new("Used", Quantity::size(memory.used)),
            LabeledValue::new("Total", Quantity::size(memory.total)),
        ]),
    )]
}

impl MemoryBoardGroup {
    pub(super) fn memory_usage_listing(&self, locale: Locale) -> IndicatorListing<'_> {
        self.memory
            .indicator_listing(
                |held_snapshot| vec![memory_indicator(held_snapshot, locale)],
                MEMORY_USAGE_GLYPH.into(),
            )
            .map_indicators(|row| self.memory_usage_indicator(row))
    }

    pub(super) fn memory_usage_indicator<'view>(
        &'view self,
        usage_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        usage_indicator
            .with_hover_card(Box::new(move |_| {
                let mut sections = self.memory.sections_described_by(memory_hover_card);
                sections.extend(
                    self.memory_processes
                        .sections_described_by(memory_processes_sections),
                );
                sections
            }))
            .fetching_on_hover(
                MemoryBoardInteraction::StartMemoryProcessesFetch,
                MemoryBoardInteraction::StopHoverFetches,
            )
            .refreshed_by(MemoryBoardInteraction::Refresh(MemoryBoardSource::Memory))
    }
}

#[cfg(test)]
mod tests {
    use sottomano_surfaces::shell_theme::indicator_state::{Activity, IndicatorState};

    use super::*;
    use crate::group_indicators::group_indicator::indicator_toast_severity;

    fn memory_at(used_gibibytes: u64) -> Memory {
        Memory {
            used: ByteSize::gib(used_gibibytes),
            total: ByteSize::gib(100),
        }
    }

    #[test]
    fn fullness_sets_the_state() {
        assert_eq!(
            memory_indicator(&memory_at(40), Locale::default()).shown_state(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal
            }
        );
        assert_eq!(
            memory_indicator(&memory_at(80), Locale::default()).shown_state(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Warning
            }
        );
        assert_eq!(
            memory_indicator(&memory_at(95), Locale::default()).shown_state(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Critical
            }
        );
    }

    #[test]
    fn only_a_nearly_full_ram_raises_a_toast() {
        assert_eq!(
            indicator_toast_severity(&memory_indicator(&memory_at(80), Locale::default())),
            None
        );
        assert_eq!(
            indicator_toast_severity(&memory_indicator(&memory_at(95), Locale::default())),
            Some(Severity::Critical)
        );
    }
}

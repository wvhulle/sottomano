use chrono::Locale;
use maud::html;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::{NotificationProgress, SeverityToast},
};
use sottomano_system_readings::disk_storage::mounted_filesystem_usage::InodeCount;
use sottomano_toml_config::severity::Severity;

use crate::group_indicators::{
    gauge::percent_fill,
    group_indicator::GroupIndicator,
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
};

const FREE_INODES_WARN_SHARE: f64 = 0.1;
const FREE_INODES_CRITICAL_SHARE: f64 = 0.02;

const INODES_NAME: &str = "Inodes";

#[derive(Clone, Copy)]
pub(super) struct InodeUsageIndicator {
    pub inodes: InodeCount,
}

impl InodeUsageIndicator {
    fn free_share(&self) -> f64 {
        if self.inodes.total == 0 {
            return 1.0;
        }
        self.inodes.free as f64 / self.inodes.total as f64
    }

    fn used_percent(&self) -> i64 {
        ((1.0 - self.free_share()) * 100.0).round() as i64
    }

    fn severity(&self) -> Severity {
        let free_share = self.free_share();
        if free_share < FREE_INODES_CRITICAL_SHARE {
            Severity::Critical
        } else if free_share < FREE_INODES_WARN_SHARE {
            Severity::Warning
        } else {
            Severity::Normal
        }
    }
}

impl InodeUsageIndicator {
    fn free_label(self, locale: Locale) -> String {
        format!(
            "{} free",
            Quantity::compact_count(self.inodes.free).localized_text(locale)
        )
    }

    pub(super) fn alert(self, locale: Locale) -> IndicatorAlert {
        let label = self.free_label(locale);
        IndicatorAlert::of_severity(INODES_NAME, self.severity()).with_state_toast(
            SeverityToast::new(Severity::Critical, "Running out of inodes")
                .with_body(html! { (label) })
                .with_progress(NotificationProgress::Measured(percent_fill(
                    self.used_percent(),
                ))),
        )
    }

    pub(super) fn indicator<'indicator>(self, locale: Locale) -> GroupIndicator<'indicator> {
        let fill = percent_fill(self.used_percent());
        GroupIndicator::glyph_only(INODES_NAME, Phosphor::Files(Weight::Regular).into())
            .with_alert(self.alert(locale))
            .with_readout(IndicatorReadout {
                label: ReadoutLabel::Labeled(self.free_label(locale)),
                gauge: ReadoutGauge::Gauged { fill, live: fill },
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub(super) fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Usage",
            dictionary_table([
                LabeledValue::new("Used", Quantity::share(percent_fill(self.used_percent()))),
                LabeledValue::new("Free", Quantity::count(self.inodes.free)).level(self.severity()),
                LabeledValue::new("Total", Quantity::count(self.inodes.total)),
            ]),
        )]
    }
}

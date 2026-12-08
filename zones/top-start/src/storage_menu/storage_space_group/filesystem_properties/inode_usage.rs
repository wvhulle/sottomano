use chrono::Locale;
use maud::html;
use sottomano_panel_nodes::group_indicators::{gauge::percent_fill, indicator_alert::NodeAlert};
use sottomano_surfaces::{
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::{NotificationProgress, SeverityToast},
};
use sottomano_system_readings::disk_storage::mounted_filesystem_usage::InodeCount;
use sottomano_toml_config::severity::{Crossing, Severity, SeverityLimits};
use uom::si::f64::Ratio;

const FREE_INODES_SHARE_LIMITS: SeverityLimits<f64> = SeverityLimits {
    warning: 0.1,
    critical: 0.02,
};

pub(super) const INODES_NAME: &str = "Inodes";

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
}

impl InodeUsageIndicator {
    pub(super) fn label(self, locale: Locale) -> String {
        format!(
            "{} free",
            Quantity::compact_count(self.inodes.free).localized_text(locale)
        )
    }

    pub(super) fn severity(&self) -> Severity {
        Crossing::Below.severity(&self.free_share(), &FREE_INODES_SHARE_LIMITS)
    }

    pub(super) fn alert<Message>(self, locale: Locale) -> NodeAlert<Message> {
        let label = self.label(locale);
        NodeAlert::crossing(
            Crossing::Below,
            &self.free_share(),
            &FREE_INODES_SHARE_LIMITS,
            |free_share| format!("{:.0} % free", free_share * 100.0),
        )
        .with_state_toast(
            SeverityToast::new(Severity::Critical, "Running out of inodes")
                .with_body(html! { (label) })
                .with_progress(NotificationProgress::Measured(percent_fill(
                    self.used_percent(),
                ))),
        )
    }

    pub(super) fn fill(&self) -> Ratio {
        percent_fill(self.used_percent())
    }
}

impl From<&InodeUsageIndicator> for SectionBody {
    fn from(inode_usage_indicator: &InodeUsageIndicator) -> Self {
        SectionBody::from(dictionary_table([
            LabeledValue::new(
                "Used",
                Quantity::share(percent_fill(inode_usage_indicator.used_percent())),
            ),
            LabeledValue::new("Free", Quantity::count(inode_usage_indicator.inodes.free)).level(
                Crossing::Below.severity(
                    &inode_usage_indicator.free_share(),
                    &FREE_INODES_SHARE_LIMITS,
                ),
            ),
            LabeledValue::new("Total", Quantity::count(inode_usage_indicator.inodes.total)),
        ]))
    }
}

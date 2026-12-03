use chrono::Locale;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    localized_text::localized_quantities::Quantity,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::steam_client_files::steam_content_activity::SteamContentActivity;
use sottomano_toml_config::severity::Severity;

use super::opens_downloads;
use crate::group_indicators::{group_indicator::GroupIndicator, indicator_drawing::ReadoutLabel};

pub(super) fn download_rate_indicator(
    activity: &SteamContentActivity,
    locale: Locale,
) -> GroupIndicator<'_> {
    opens_downloads(
        GroupIndicator::glyph_only(
            "Download rate",
            Phosphor::DownloadSimple(Weight::Regular).into(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        )
        .with_label(ReadoutLabel::Labeled(
            Quantity::transfer_rate(activity.download_rate).localized_text(locale),
        )),
    )
}

pub(super) fn download_queue_indicator<'activity>() -> GroupIndicator<'activity> {
    opens_downloads(GroupIndicator::glyph_only(
        "Download queue",
        Phosphor::Queue(Weight::Regular).into(),
        IndicatorState {
            activity: Activity::On,
            severity: Severity::Normal,
        },
    ))
}

use chrono::Locale;
use sottomano_surfaces::{
    glyph_icons::icon_glyph::IconGlyph,
    notification_toasts::ongoing_toast::ChangeNotice,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Ratio, ratio};

use super::{
    SliderActivity, SliderControl, SliderGauge, SliderGlyphSource, SliderLabelFormat,
    SliderLevelAnnouncing, SliderSeverityScale,
};
use crate::group_indicators::indicator_drawing::{
    IdentityOrdinal, IndicatorFace, IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge,
    ReadoutLabel,
};

impl SliderControl {
    pub(super) fn severity(&self, config: &Config) -> Severity {
        match &self.severity_scale {
            SliderSeverityScale::Limited {
                crossing,
                configured_limits,
            } => crossing.severity(
                &Ratio::new::<ratio::percent>(f64::from(
                    self.expanding_slider.synced_value.shown_value(),
                )),
                &configured_limits(config).converted(),
            ),
            SliderSeverityScale::Unrated => Severity::Normal,
        }
    }

    #[must_use]
    pub fn shown_status_look(&self, config: &Config) -> StatusLook {
        match self.slider_activity {
            SliderActivity::Active => StatusLook {
                severity: self.severity(config),
                ..StatusLook::default()
            },
            SliderActivity::Inactive => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    fn shown_label(&self, locale: Locale) -> ReadoutLabel {
        let SliderLabelFormat::Labeled(format) = self.label_format else {
            return ReadoutLabel::Unlabeled;
        };
        match format(self.expanding_slider.synced_value.shown_value(), locale) {
            Some(label) if !label.is_empty() => ReadoutLabel::Labeled(label),
            Some(_) | None => ReadoutLabel::Unlabeled,
        }
    }

    fn shown_gauge(&self) -> ReadoutGauge {
        if self.gauge == SliderGauge::Ungauged {
            return ReadoutGauge::Ungauged;
        }
        let fill = self.range_fill();
        ReadoutGauge::Gauged {
            fill,
            live: fill * Ratio::new::<ratio::ratio>(f64::from(self.peak_level)),
        }
    }

    #[must_use]
    pub fn change_notice(&self, config: &Config) -> ChangeNotice {
        let SliderLevelAnnouncing::Announcing(announcement) = &self.level_announcing else {
            return ChangeNotice::Unannounced;
        };
        match announcement.level(
            self.range_fill(),
            &self.readout_text(config.calendar.locale),
        ) {
            Some(change) => ChangeNotice::Announced {
                change,
                glyph: self
                    .effective_icon()
                    .with_weight(self.shown_status_look(config).activity.weight()),
            },
            None => ChangeNotice::Unannounced,
        }
    }

    #[must_use]
    pub fn indicator_face(&self, config: &Config) -> IndicatorFace {
        IndicatorFace {
            name: self.name.clone(),
            icon: NodeIcon::Glyph(self.effective_icon()),
            status_look: self.shown_status_look(config),
            ordinal: IdentityOrdinal::Unnumbered,
        }
    }

    #[must_use]
    pub fn indicator_readout(&self, locale: Locale) -> IndicatorReadout {
        IndicatorReadout {
            label: self.shown_label(locale),
            gauge: self.shown_gauge(),
            badge: ReadoutBadge::Unbadged,
        }
    }

    #[must_use]
    pub fn effective_icon(&self) -> IconGlyph {
        match self.glyph_source {
            SliderGlyphSource::ValueDriven(glyph) => glyph(
                self.expanding_slider.synced_value.shown_value(),
                self.slider_activity,
            )
            .into(),
            SliderGlyphSource::FixedIcon => self.icon,
        }
    }
}

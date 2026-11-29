use std::time::Duration;

use maud::html;
use sottomano_desktop_sources::desktop_notifications::{
    notification_data::{
        ExpireTimeout, NotificationBody, NotificationData, NotificationProgress, NotifyingAppName,
    },
    spec_hints::SoundRequest,
};
use sottomano_toml_config::severity::Severity;
use uom::si::f64::Ratio;

use crate::{
    glyph_icons::icon_glyph::IconGlyph, hover_cards::IndicatorKey, widgets::toast_body::ToastBody,
};

const LEVEL_TOAST_LIFETIME: Duration = Duration::from_millis(1_500);

#[derive(Debug, Clone, PartialEq)]
pub enum ChangeKind {
    LevelSet { fill: Ratio },
    Occurred { sound: SoundRequest },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnnouncedChange {
    pub summary_text: &'static str,
    pub body: ToastBody,
    pub kind: ChangeKind,
    pub change_marker: u64,
}

#[derive(Debug, Clone)]
pub struct ChangeToastRequest<Message> {
    pub indicator: IndicatorKey,
    pub glyph: IconGlyph,
    pub change: AnnouncedChange,
    pub on_body_clicked: Message,
}

impl<Message> ChangeToastRequest<Message> {
    pub fn map_message<Lifted>(
        self,
        lift: impl Fn(Message) -> Lifted,
    ) -> ChangeToastRequest<Lifted> {
        ChangeToastRequest {
            indicator: self.indicator,
            glyph: self.glyph,
            change: self.change,
            on_body_clicked: lift(self.on_body_clicked),
        }
    }

    pub fn change_since<Previous>(
        &self,
        previous: &[ChangeToastRequest<Previous>],
    ) -> ChangeSinceScan {
        if previous.iter().any(|seen| {
            seen.indicator == self.indicator
                && seen.change.change_marker != self.change.change_marker
        }) {
            ChangeSinceScan::Changed
        } else {
            ChangeSinceScan::Unchanged
        }
    }

    pub fn toast_notification_data(&self, toast_id: u32) -> NotificationData {
        let body = NotificationBody::from(&self.change.body);
        let shell_notification =
            NotificationData::shell_notification(toast_id, self.change.summary_text);
        match &self.change.kind {
            ChangeKind::LevelSet { fill } => NotificationData {
                app_name: NotifyingAppName::Unnamed,
                body,
                progress: NotificationProgress::Measured(*fill),
                severity: Severity::Low,
                sound_request: SoundRequest::Suppressed,
                expire_timeout: ExpireTimeout::After(LEVEL_TOAST_LIFETIME),
                ..shell_notification
            },
            ChangeKind::Occurred { sound } => NotificationData {
                body,
                sound_request: sound.clone(),
                ..shell_notification
            },
        }
    }
}

pub struct LevelChangeCounter {
    summary_text: &'static str,
    device_reports: DeviceReports,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeviceReports {
    Unreported,
    Reported { external_change_count: u64 },
}

impl LevelChangeCounter {
    #[must_use]
    pub fn new(summary_text: &'static str) -> Self {
        Self {
            summary_text,
            device_reports: DeviceReports::Unreported,
        }
    }

    pub fn device_reported(&mut self, change_origin: LevelChangeOrigin) {
        let external_increment = match change_origin {
            LevelChangeOrigin::OutsidePanel => 1,
            LevelChangeOrigin::FromPanel => 0,
        };
        self.device_reports = DeviceReports::Reported {
            external_change_count: match self.device_reports {
                DeviceReports::Unreported => 0,
                DeviceReports::Reported {
                    external_change_count,
                } => external_change_count + external_increment,
            },
        };
    }

    #[must_use]
    pub fn level(&self, fill: Ratio, body_text: &str) -> Option<AnnouncedChange> {
        let DeviceReports::Reported {
            external_change_count,
        } = self.device_reports
        else {
            return None;
        };
        Some(AnnouncedChange {
            summary_text: self.summary_text,
            body: ToastBody::from(html! { (body_text) }),
            kind: ChangeKind::LevelSet { fill },
            change_marker: external_change_count,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelChangeOrigin {
    OutsidePanel,
    FromPanel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeSinceScan {
    Changed,
    Unchanged,
}

#[cfg(test)]
mod tests {
    use uom::si::ratio::percent;

    use super::*;
    use crate::{
        glyph_icons::phosphor::{Phosphor, Weight},
        group_indicators::indicator_group_identity::{
            IndicatorGroupFamily, IndicatorGroupIdentity,
        },
        panel_menus::media_menu::audio_group::ControlKind,
    };

    fn count_after(reports: &[LevelChangeOrigin]) -> Option<u64> {
        let mut announcement = LevelChangeCounter::new("level");
        reports
            .iter()
            .for_each(|change_origin| announcement.device_reported(*change_origin));
        announcement
            .level(Ratio::new::<percent>(50.0), "")
            .map(|change| change.change_marker)
    }

    fn sample(kind: ControlKind, external_change_count: u64) -> ChangeToastRequest<()> {
        ChangeToastRequest {
            indicator: IndicatorKey {
                group: IndicatorGroupIdentity::sole(IndicatorGroupFamily::Audio),
                name: format!("{kind:?}").into(),
            },
            glyph: Phosphor::SpeakerHigh(Weight::Regular).into(),
            change: AnnouncedChange {
                summary_text: "Speaker",
                body: ToastBody::from(html! { "50%" }),
                kind: ChangeKind::LevelSet {
                    fill: Ratio::new::<percent>(50.0),
                },
                change_marker: external_change_count,
            },
            on_body_clicked: (),
        }
    }

    #[test]
    fn only_changes_outside_the_panel_after_the_first_report_are_counted() {
        assert_eq!(count_after(&[]), None);
        assert_eq!(count_after(&[LevelChangeOrigin::OutsidePanel]), Some(0));
        assert_eq!(
            count_after(&[
                LevelChangeOrigin::FromPanel,
                LevelChangeOrigin::OutsidePanel,
                LevelChangeOrigin::FromPanel,
                LevelChangeOrigin::OutsidePanel,
            ]),
            Some(2)
        );
    }

    #[test]
    fn a_level_is_announced_only_when_its_seen_count_changed() {
        let seen = [sample(ControlKind::Sink, 3), sample(ControlKind::Source, 1)];
        assert_eq!(
            sample(ControlKind::Sink, 3).change_since::<()>(&[]),
            ChangeSinceScan::Unchanged
        );
        assert_eq!(
            sample(ControlKind::Sink, 3).change_since(&seen),
            ChangeSinceScan::Unchanged
        );
        assert_eq!(
            sample(ControlKind::Sink, 4).change_since(&seen),
            ChangeSinceScan::Changed
        );
    }
}

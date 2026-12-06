use std::time::Duration;

use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::Section,
    indicator_group_identity::NodeName,
    localized_text::localized_durations::duration_text,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::login_session_presence::system_hibernate_delay::HibernateDelay;
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum HibernateDelayApply {
    Settled,
    Applying,
    Failed(String),
}

fn labeled_readout(label: String) -> IndicatorReadout {
    IndicatorReadout {
        label: ReadoutLabel::Labeled(label),
        gauge: ReadoutGauge::Ungauged,
        badge: ReadoutBadge::Unbadged,
    }
}

pub(super) struct HibernateDelayFace {
    readout_text: String,
    status_look: StatusLook,
}

pub(super) fn hibernate_delay_face(
    wanted_delay: Duration,
    system_delay: HibernateDelay,
    apply_progress: &HibernateDelayApply,
    locale: Locale,
) -> HibernateDelayFace {
    match (system_delay, apply_progress) {
        (_, HibernateDelayApply::Applying) => HibernateDelayFace {
            readout_text: "applying…".to_owned(),
            status_look: StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
        },
        (HibernateDelay::Configured(delay), _) if delay == wanted_delay => HibernateDelayFace {
            readout_text: duration_text(delay, locale),
            status_look: StatusLook::default(),
        },
        (HibernateDelay::Configured(delay), _) => HibernateDelayFace {
            readout_text: duration_text(delay, locale),
            status_look: StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
        },
        (HibernateDelay::BatteryEstimated, _) => HibernateDelayFace {
            readout_text: "battery estimate".to_owned(),
            status_look: StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
        },
    }
}

pub(super) struct SystemHibernateDelay<'model> {
    pub wanted_delay: Duration,
    pub system_delay: HibernateDelay,
    pub apply_progress: &'model HibernateDelayApply,
}

impl<'model> PanelNode<'model> for SystemHibernateDelay<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("System hibernate delay")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Snowflake(Weight::Regular).into())
    }
}

impl<'model> Indicator<'model> for SystemHibernateDelay<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        labeled_readout(
            hibernate_delay_face(
                self.wanted_delay,
                self.system_delay,
                self.apply_progress,
                config.calendar.locale,
            )
            .readout_text,
        )
    }

    fn alert(&self, _reading: &'model (), config: &'model Config, _clock: Clock) -> IndicatorAlert {
        IndicatorAlert::new(
            "System hibernate delay",
            hibernate_delay_face(
                self.wanted_delay,
                self.system_delay,
                self.apply_progress,
                config.calendar.locale,
            )
            .status_look,
        )
    }
}

pub(super) struct HibernateDelayFailure<'model> {
    pub failure_text: &'model str,
}

impl<'model> PanelNode<'model> for HibernateDelayFailure<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Hibernate delay not changed")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Warning(Weight::Regular).into())
    }

    fn status(&self) -> StatusLook {
        StatusLook {
            activity: Activity::Off,
            severity: Severity::Critical,
        }
    }
}

impl<'model> Indicator<'model> for HibernateDelayFailure<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        labeled_readout(self.failure_text.to_owned())
    }
}

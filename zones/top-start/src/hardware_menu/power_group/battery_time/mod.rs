use sottomano_surfaces::hover_cards::hover_card_body::{Caption, SectionBody, SectionContent};
pub mod battery_time_left;
mod sqlite_battery_charge_bins;

use std::time::{Duration, Instant};

use chrono::Locale;
use iced::Task;
use maud::html;
use sottomano_panel_nodes::group_indicators::{
    gauge::percent_text,
    indicator_alert::{NodeAlert, ToastSource},
};
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{dictionary_table, headed_table},
        keyed_record_table::TableRecord,
        value_cells::LabeledValue,
    },
    localized_text::{localized_durations::duration_text, localized_quantities::Quantity},
    notification_toasts::ongoing_toast::{OngoingToastActionButton, SeverityToast},
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::battery_power_profiles::{
    battery_time_forecast::{ChargeCurve, CurveHistory, charge_bin_index, time_until_full},
    upower_battery_state::{Battery, ChargeStatus, IdleReason},
};
use sottomano_toml_config::{
    panel_menus::hardware_menu::PowerGroupConfig,
    severity::{Crossing, Severity, SeverityLimits},
};
use uom::si::{
    f64::{Power, Ratio},
    power::watt,
    ratio::percent,
};

use crate::hardware_menu::power_group::{
    estimate_columns::{ESTIMATE_HEADINGS, Forecast, Unforecastable},
    sample_spacing::SampleSpacing,
};

const MIN_SAMPLE_W: f64 = 0.5;
const FULL_CHARGE_PERCENT: f64 = 100.0;

pub const TIME_LEFT_INDICATOR_NAME: &str = "Time left";

#[derive(Default)]
pub enum BatteryTimeIndicator {
    #[default]
    NotLoaded,
    Loading,
    Learning {
        curve: Box<ChargeCurve>,
        spacing: SampleSpacing,
    },
}

impl BatteryTimeIndicator {
    pub fn learn(&mut self, battery: &Battery, now: Instant) -> Task<Box<ChargeCurve>> {
        let BatteryTimeIndicator::Learning { curve, spacing } = self else {
            return self.start_loading(&battery.serial);
        };
        let Some(sample) = battery.charging_sample(Power::new::<watt>(MIN_SAMPLE_W)) else {
            *spacing = SampleSpacing::Interrupted;
            return Task::none();
        };
        let since_previous = spacing.sampled_now(now);
        **curve =
            curve
                .as_ref()
                .clone()
                .observe(sample.state_of_charge, sample.power, since_previous);
        Task::future(sqlite_battery_charge_bins::save(
            battery.serial.clone(),
            charge_bin_index(sample.state_of_charge),
            curve.as_ref().clone(),
        ))
        .discard()
    }

    pub fn loaded(&mut self, curve: Box<ChargeCurve>) {
        *self = BatteryTimeIndicator::Learning {
            curve,
            spacing: SampleSpacing::Interrupted,
        };
    }

    fn start_loading(&mut self, serial: &str) -> Task<Box<ChargeCurve>> {
        if matches!(self, BatteryTimeIndicator::Loading) || serial.is_empty() {
            return Task::none();
        }
        *self = BatteryTimeIndicator::Loading;
        Task::future(sqlite_battery_charge_bins::load(serial.to_string()))
    }

    pub(super) fn time_for(&self, battery: &Battery, drain: Forecast) -> Option<BatteryTime> {
        let idle = battery.idle_reason().map(|reason| IdleBattery {
            reason,
            capacity: battery.capacity,
            charge_limit: battery.charge_limit,
        });
        idle.map(BatteryTime::Idle)
            .or_else(|| self.countdown(battery, drain).map(BatteryTime::Countdown))
    }

    fn countdown(&self, battery: &Battery, drain: Forecast) -> Option<Countdown> {
        match battery.status {
            ChargeStatus::Discharging => Some(Countdown::UntilEmpty(drain)),
            ChargeStatus::Charging => Some(Countdown::UntilFull {
                charge_limit: battery.charge_limit,
                forecast: self.charge_forecast(battery),
            }),
            ChargeStatus::Full | ChargeStatus::NotCharging | ChargeStatus::Unreported => None,
        }
    }

    fn charge_forecast(&self, battery: &Battery) -> Forecast {
        let BatteryTimeIndicator::Learning { curve, .. } = self else {
            return Forecast::Unavailable(Unforecastable::LoadingHistory);
        };
        if curve.history() == CurveHistory::Empty {
            return Forecast::Unavailable(Unforecastable::NoChargeHistory);
        }
        time_until_full(battery, curve).map_or(
            Forecast::Unavailable(Unforecastable::ChargerNotKeepingUp),
            Forecast::Estimated,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Countdown {
    UntilEmpty(Forecast),
    UntilFull {
        charge_limit: Ratio,
        forecast: Forecast,
    },
}

impl Countdown {
    fn forecast(self) -> Forecast {
        match self {
            Countdown::UntilEmpty(forecast) | Countdown::UntilFull { forecast, .. } => forecast,
        }
    }
}

impl Countdown {
    fn glyph(self) -> IconGlyph {
        match self {
            Countdown::UntilEmpty(_) => Phosphor::HourglassLow(Weight::Regular).into(),
            Countdown::UntilFull { .. } => Phosphor::HourglassHigh(Weight::Regular).into(),
        }
    }

    fn section_heading(self) -> &'static str {
        match self {
            Countdown::UntilEmpty(_) => "Until empty",
            Countdown::UntilFull { .. } => "Until full",
        }
    }

    fn label(self, locale: Locale) -> String {
        let forecast_label = self.forecast().label(locale);
        match self {
            Countdown::UntilEmpty(Forecast::Estimated(_)) => format!("{forecast_label} left"),
            Countdown::UntilFull {
                charge_limit,
                forecast: Forecast::Estimated(_),
            } if charge_limit >= Ratio::new::<percent>(FULL_CHARGE_PERCENT) => {
                format!("Full in {forecast_label}")
            }
            Countdown::UntilFull {
                charge_limit,
                forecast: Forecast::Estimated(_),
            } => format!("{} in {forecast_label}", percent_text(charge_limit)),
            Countdown::UntilEmpty(Forecast::Unavailable(_))
            | Countdown::UntilFull {
                forecast: Forecast::Unavailable(_),
                ..
            } => forecast_label,
        }
    }

    fn key(self) -> String {
        match self {
            Countdown::UntilEmpty(_) => "Until empty".to_owned(),
            Countdown::UntilFull { charge_limit, .. } => {
                format!("Until {}", percent_text(charge_limit))
            }
        }
    }
}

impl From<Countdown> for TableRecord<3> {
    fn from(countdown: Countdown) -> Self {
        TableRecord::with_cells(countdown.key(), countdown.forecast().cells())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IdleBattery {
    reason: IdleReason,
    capacity: Ratio,
    charge_limit: Ratio,
}

impl IdleBattery {
    fn icon(self) -> IconGlyph {
        match self.reason {
            IdleReason::Full | IdleReason::AtLimit => Phosphor::BatteryFull(Weight::Regular).into(),
            IdleReason::Inhibited => Phosphor::PauseCircle(Weight::Regular).into(),
            IdleReason::Unexplained => Phosphor::PlugCharging(Weight::Regular).into(),
        }
    }

    fn label(self) -> &'static str {
        match self.reason {
            IdleReason::Full => "Full",
            IdleReason::AtLimit => "At limit",
            IdleReason::Inhibited => "Paused",
            IdleReason::Unexplained => "Not charging",
        }
    }

    fn explanation(self) -> &'static str {
        match self.reason {
            IdleReason::Full => "reported full by the battery",
            IdleReason::AtLimit => "held at the charge limit",
            IdleReason::Inhibited => "charging switched off (charge_behaviour)",
            IdleReason::Unexplained => "on AC, no cause reported by the battery",
        }
    }
}

impl From<&IdleBattery> for SectionBody {
    fn from(idle_battery: &IdleBattery) -> Self {
        SectionBody {
            caption: Caption::Captioned("Idle on charger".into()),
            content: SectionContent::Table(dictionary_table([
                LabeledValue::new("Status", idle_battery.explanation()),
                LabeledValue::new("Charge", Quantity::share(idle_battery.capacity)),
                LabeledValue::new("Charge limit", Quantity::share(idle_battery.charge_limit)),
            ])),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BatteryTime {
    Idle(IdleBattery),
    Countdown(Countdown),
}

impl BatteryTime {
    fn glyph(self) -> IconGlyph {
        match self {
            BatteryTime::Idle(idle) => idle.icon(),
            BatteryTime::Countdown(countdown) => countdown.glyph(),
        }
    }

    fn label_text(self, locale: Locale) -> String {
        match self {
            BatteryTime::Idle(idle) => idle.label().to_string(),
            BatteryTime::Countdown(countdown) => countdown.label(locale),
        }
    }

    fn status_look(self, time_left: SeverityLimits<Duration>) -> StatusLook {
        let severity = match self {
            BatteryTime::Countdown(Countdown::UntilEmpty(Forecast::Estimated(estimate))) => {
                Crossing::Below.severity(&estimate.time, &time_left)
            }
            BatteryTime::Idle(_) | BatteryTime::Countdown(_) => Severity::Normal,
        };
        StatusLook {
            severity,
            ..StatusLook::default()
        }
    }

    pub fn alert<Message>(
        self,
        locale: Locale,
        power_config: &PowerGroupConfig,
        action_buttons: Vec<OngoingToastActionButton<Message>>,
    ) -> NodeAlert<Message> {
        let time_left = power_config.time_left.converted();
        let look = self.status_look(time_left);
        let sounds = &power_config.sounds;
        let label = self.label_text(locale);
        let running_out_sound = match look.severity {
            Severity::Critical => &sounds.critical,
            Severity::Quiet | Severity::Normal | Severity::Good | Severity::Warning => &sounds.low,
        };
        NodeAlert::new(
            look,
            ToastSource::State {
                toast: SeverityToast::new(Severity::Warning, "Battery running out")
                    .with_body(html! { (label) })
                    .with_sound(running_out_sound)
                    .into(),
                action_buttons,
            },
        )
        .limited_by(Crossing::Below, &time_left, |remaining| {
            format!("{} left", duration_text(*remaining, locale))
        })
    }
}

impl From<&BatteryTime> for SectionBody {
    fn from(battery_time: &BatteryTime) -> Self {
        match battery_time {
            BatteryTime::Idle(idle) => SectionBody::from(idle),
            BatteryTime::Countdown(countdown) => SectionBody {
                caption: Caption::Captioned(countdown.section_heading().into()),
                content: SectionContent::Table(headed_table(ESTIMATE_HEADINGS, [*countdown])),
            },
        }
    }
}

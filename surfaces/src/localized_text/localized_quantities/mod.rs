#[expect(
    clippy::disallowed_types,
    reason = "imported for the per-thread ICU formatter caches"
)]
use std::{cell::RefCell, collections::HashMap, fmt::Debug, time::Duration};

use bytesize::ByteSize;
use chrono::Locale;
use fixed_decimal::{Decimal, FloatPrecision};
use icu_decimal::{DecimalFormatter, options::DecimalFormatterOptions};
use sottomano_system_readings::ai_usage_spend::{
    spend_money::Money,
    token_quantities::{TokenCount, TokenRate},
};
use uom::si::{
    angle::degree,
    electric_current::ampere,
    electric_potential::volt,
    energy::watt_hour,
    f64::{
        Angle, ElectricCurrent, ElectricPotential, Energy, Frequency, InformationRate, Length,
        Power, Ratio, ThermodynamicTemperature, Velocity,
    },
    frequency::{gigahertz, hertz, megahertz},
    information_rate::{byte_per_second, megabit_per_second},
    length::meter,
    power::watt,
    ratio::percent,
    thermodynamic_temperature::{degree_celsius, kelvin},
    velocity::kilometer_per_hour,
};

use crate::localized_text::{
    amount_text::{compact_count_text, spend_text},
    localized_durations::icu_locale,
};

const IEC_STEP: f64 = 1024.0;
const IEC_PREFIXES: [&str; 5] = ["", "Ki", "Mi", "Gi", "Ti"];
const METERS_PER_KILOMETER: f64 = 1000.0;
const MILLIMETERS_PER_KILOMETER: f64 = 1_000_000.0;
const SECONDS_PER_MINUTE: f64 = 60.0;
const SINGLE_DIGIT_TOKEN_RATE_LIMIT: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Quantity {
    Measured(Measurement),
    Count(i64),
    CompactCount(u64),
    InformationSize(ByteSize),
    Spend(Money),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Measurement {
    magnitude_bits: u64,
    unit: DisplayUnit,
    decimals: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisplayUnit {
    Percent,
    SignedPercent,
    DegreeCelsius,
    Kelvin,
    Watt,
    SignedWatt,
    Volt,
    Ampere,
    WattHour,
    Gigahertz,
    Megahertz,
    Hertz,
    BytesPerSecond,
    SignedBytesPerMinute,
    MegabitPerSecond,
    KilometerPerHour,
    MillimeterPerHour,
    MeterOrKilometer,
    Kilometer,
    Degree,
    TokensPerSecond,
    MegatransfersPerSecond,
    MillionsPerSecond,
    PerHour,
    PerSecond,
    Millisecond,
    GrainsPerCubicMeter,
    Unitless,
}

impl DisplayUnit {
    fn symbol(self) -> &'static str {
        match self {
            DisplayUnit::Percent | DisplayUnit::SignedPercent => "%",
            DisplayUnit::DegreeCelsius => "°C",
            DisplayUnit::Kelvin => "K",
            DisplayUnit::Watt | DisplayUnit::SignedWatt => "W",
            DisplayUnit::Volt => "V",
            DisplayUnit::Ampere => "A",
            DisplayUnit::WattHour => "Wh",
            DisplayUnit::Gigahertz => "GHz",
            DisplayUnit::Megahertz => "MHz",
            DisplayUnit::Hertz => "Hz",
            DisplayUnit::BytesPerSecond => "B/s",
            DisplayUnit::SignedBytesPerMinute => "B/min",
            DisplayUnit::MegabitPerSecond => "Mb/s",
            DisplayUnit::KilometerPerHour => "km/h",
            DisplayUnit::MillimeterPerHour => "mm/h",
            DisplayUnit::MeterOrKilometer => "m",
            DisplayUnit::Kilometer => "km",
            DisplayUnit::Degree => "°",
            DisplayUnit::TokensPerSecond => "tok/s",
            DisplayUnit::MegatransfersPerSecond => "MT/s",
            DisplayUnit::MillionsPerSecond => "M/s",
            DisplayUnit::PerHour => "/h",
            DisplayUnit::PerSecond => "/s",
            DisplayUnit::Millisecond => "ms",
            DisplayUnit::GrainsPerCubicMeter => "grains/m³",
            DisplayUnit::Unitless => "",
        }
    }
}

impl Measurement {
    fn magnitude(self) -> f64 {
        f64::from_bits(self.magnitude_bits)
    }

    fn localized_text(self, locale: Locale) -> String {
        match self.unit {
            DisplayUnit::BytesPerSecond => {
                let IecScaled { scaled, prefix } = iec_scaled(self.magnitude());
                let decimals = if prefix.is_empty() { 0 } else { self.decimals };
                format!(
                    "{} {prefix}B/s",
                    localized_decimal(scaled, decimals, locale)
                )
            }
            DisplayUnit::SignedBytesPerMinute => {
                let IecScaled { scaled, prefix } = iec_scaled(self.magnitude().abs());
                let decimals = if prefix.is_empty() { 0 } else { self.decimals };
                format!(
                    "{}{} {prefix}{}",
                    if self.magnitude() < 0.0 { '−' } else { '+' },
                    localized_decimal(scaled, decimals, locale),
                    self.unit.symbol()
                )
            }
            DisplayUnit::MeterOrKilometer if self.magnitude() >= METERS_PER_KILOMETER => format!(
                "{} {}",
                localized_decimal(self.magnitude() / METERS_PER_KILOMETER, 1, locale),
                DisplayUnit::Kilometer.symbol()
            ),
            DisplayUnit::Unitless => localized_decimal(self.magnitude(), self.decimals, locale),
            DisplayUnit::SignedPercent | DisplayUnit::SignedWatt => format!(
                "{}{} {}",
                if self.magnitude() < 0.0 { '−' } else { '+' },
                localized_decimal(self.magnitude().abs(), self.decimals, locale),
                self.unit.symbol()
            ),
            DisplayUnit::Degree | DisplayUnit::PerHour | DisplayUnit::PerSecond => format!(
                "{}{}",
                localized_decimal(self.magnitude(), self.decimals, locale),
                self.unit.symbol()
            ),
            unit => format!(
                "{} {}",
                localized_decimal(self.magnitude(), self.decimals, locale),
                unit.symbol()
            ),
        }
    }
}

impl Quantity {
    #[must_use]
    pub fn measured(magnitude: f64, unit: DisplayUnit, decimals: u8) -> Self {
        Quantity::Measured(Measurement {
            magnitude_bits: magnitude.to_bits(),
            unit,
            decimals,
        })
    }

    #[must_use]
    pub fn decimals(self, decimals: u8) -> Self {
        match self {
            Quantity::Measured(measurement) => Quantity::Measured(Measurement {
                decimals,
                ..measurement
            }),
            other => other,
        }
    }

    #[must_use]
    pub fn share(share: Ratio) -> Self {
        Self::measured(share.get::<percent>(), DisplayUnit::Percent, 0)
    }

    #[must_use]
    pub fn signed_share(change: Ratio) -> Self {
        Self::measured(change.get::<percent>(), DisplayUnit::SignedPercent, 0)
    }

    #[must_use]
    pub fn whole_percent(percentage: impl Into<f64>) -> Self {
        Self::measured(percentage.into(), DisplayUnit::Percent, 0)
    }

    #[must_use]
    pub fn temperature(temperature: ThermodynamicTemperature) -> Self {
        Self::measured(
            temperature.get::<degree_celsius>(),
            DisplayUnit::DegreeCelsius,
            0,
        )
    }

    #[must_use]
    pub fn color_temperature(temperature: ThermodynamicTemperature) -> Self {
        Self::measured(temperature.get::<kelvin>(), DisplayUnit::Kelvin, 0)
    }

    #[must_use]
    pub fn power(power: Power) -> Self {
        Self::measured(power.get::<watt>(), DisplayUnit::Watt, 1)
    }

    #[must_use]
    pub fn signed_power(power: Power) -> Self {
        Self::measured(power.get::<watt>(), DisplayUnit::SignedWatt, 1)
    }

    #[must_use]
    pub fn voltage(potential: ElectricPotential) -> Self {
        Self::measured(potential.get::<volt>(), DisplayUnit::Volt, 0)
    }

    #[must_use]
    pub fn current(current: ElectricCurrent) -> Self {
        Self::measured(current.get::<ampere>(), DisplayUnit::Ampere, 2)
    }

    #[must_use]
    pub fn energy(energy: Energy) -> Self {
        Self::measured(energy.get::<watt_hour>(), DisplayUnit::WattHour, 1)
    }

    #[must_use]
    pub fn clock_gigahertz(frequency: Frequency) -> Self {
        Self::measured(frequency.get::<gigahertz>(), DisplayUnit::Gigahertz, 2)
    }

    #[must_use]
    pub fn clock_megahertz(frequency: Frequency) -> Self {
        Self::measured(frequency.get::<megahertz>(), DisplayUnit::Megahertz, 0)
    }

    #[must_use]
    pub fn refresh_hertz(frequency: Frequency) -> Self {
        Self::measured(frequency.get::<hertz>(), DisplayUnit::Hertz, 2)
    }

    #[must_use]
    pub fn transfer_rate(rate: InformationRate) -> Self {
        Self::measured(
            rate.get::<byte_per_second>(),
            DisplayUnit::BytesPerSecond,
            1,
        )
    }

    #[must_use]
    pub fn size_change_per_minute(rate: InformationRate) -> Self {
        Self::measured(
            rate.get::<byte_per_second>() * SECONDS_PER_MINUTE,
            DisplayUnit::SignedBytesPerMinute,
            1,
        )
    }

    #[must_use]
    pub fn link_rate(rate: InformationRate) -> Self {
        Self::measured(
            rate.get::<megabit_per_second>(),
            DisplayUnit::MegabitPerSecond,
            0,
        )
    }

    #[must_use]
    pub fn round_trip(round_trip: Duration) -> Self {
        Self::measured(
            round_trip.as_secs_f64() * 1_000.0,
            DisplayUnit::Millisecond,
            0,
        )
    }

    #[must_use]
    pub fn per_second(events_per_second: f64) -> Self {
        Self::measured(events_per_second, DisplayUnit::PerSecond, 1)
    }

    #[must_use]
    pub fn wind_speed(speed: Velocity) -> Self {
        Self::measured(
            speed.get::<kilometer_per_hour>(),
            DisplayUnit::KilometerPerHour,
            0,
        )
    }

    #[must_use]
    pub fn precipitation_rate(rate: Velocity) -> Self {
        Self::measured(
            rate.get::<kilometer_per_hour>() * MILLIMETERS_PER_KILOMETER,
            DisplayUnit::MillimeterPerHour,
            1,
        )
    }

    #[must_use]
    pub fn distance(length: Length) -> Self {
        Self::measured(length.get::<meter>(), DisplayUnit::MeterOrKilometer, 0)
    }

    #[must_use]
    pub fn angle(angle: Angle) -> Self {
        Self::measured(angle.get::<degree>(), DisplayUnit::Degree, 0)
    }

    #[must_use]
    pub fn count(count: impl TryInto<i64, Error: Debug>) -> Self {
        Quantity::Count(count.try_into().expect("a displayed count fits i64"))
    }

    #[must_use]
    pub fn size(size: ByteSize) -> Self {
        Quantity::InformationSize(size)
    }

    #[must_use]
    pub fn compact_count(count: u64) -> Self {
        Quantity::CompactCount(count)
    }

    #[must_use]
    pub fn tokens(tokens: TokenCount) -> Self {
        Quantity::CompactCount(tokens.token_total)
    }

    #[must_use]
    pub fn token_rate(rate: TokenRate) -> Self {
        let tokens_per_second = rate.token_frequency.get::<hertz>();
        Self::measured(
            tokens_per_second,
            DisplayUnit::TokensPerSecond,
            u8::from(tokens_per_second < SINGLE_DIGIT_TOKEN_RATE_LIMIT),
        )
    }

    #[must_use]
    pub fn spend(money: Money) -> Self {
        Quantity::Spend(money)
    }

    #[must_use]
    pub fn localized_text(self, locale: Locale) -> String {
        match self {
            Quantity::Measured(measurement) => measurement.localized_text(locale),
            #[allow(clippy::cast_precision_loss)]
            Quantity::Count(count) => localized_decimal(count as f64, 0, locale),
            Quantity::CompactCount(count) => compact_count_text(count),
            Quantity::InformationSize(size) => {
                #[allow(clippy::cast_precision_loss)]
                let IecScaled { scaled, prefix } = iec_scaled(size.as_u64() as f64);
                let decimals = u8::from(!prefix.is_empty());
                format!("{} {prefix}B", localized_decimal(scaled, decimals, locale))
            }
            Quantity::Spend(money) => spend_text(&money),
        }
    }
}

#[derive(Clone, Copy)]
struct IecScaled {
    scaled: f64,
    prefix: &'static str,
}

fn iec_scaled(magnitude: f64) -> IecScaled {
    IEC_PREFIXES
        .iter()
        .scan(magnitude, |remaining, prefix| {
            let current = *remaining;
            *remaining /= IEC_STEP;
            Some(IecScaled {
                scaled: current,
                prefix,
            })
        })
        .take_while(|step| step.prefix.is_empty() || step.scaled >= 1.0)
        .last()
        .unwrap_or(IecScaled {
            scaled: magnitude,
            prefix: "",
        })
}

thread_local! {
    #[expect(clippy::disallowed_types, reason = "ICU formatters are expensive to build and text is formatted deep inside views; follow-up: own the caches in the model and pass them in")]
    static DECIMAL_FORMATTERS: RefCell<HashMap<Locale, DecimalFormatter>> =
        RefCell::new(HashMap::new());
}

fn new_decimal_formatter(locale: Locale) -> DecimalFormatter {
    DecimalFormatter::try_new(
        (&icu_locale(locale)).into(),
        DecimalFormatterOptions::default(),
    )
    .expect("compiled ICU data covers every locale through fallback")
}

#[must_use]
pub fn localized_decimal(magnitude: f64, decimals: u8, locale: Locale) -> String {
    let position = -i16::from(decimals);
    let Ok(mut decimal) = Decimal::try_from_f64(magnitude, FloatPrecision::RoundTrip) else {
        return magnitude.to_string();
    };
    decimal.round(position);
    decimal.absolute.pad_end(position);
    DECIMAL_FORMATTERS.with_borrow_mut(|formatters| {
        formatters
            .entry(locale)
            .or_insert_with(|| new_decimal_formatter(locale))
            .format_to_string(&decimal)
    })
}

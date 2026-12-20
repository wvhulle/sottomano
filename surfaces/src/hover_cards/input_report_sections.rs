use std::num::NonZeroUsize;

use chrono::{DateTime, Utc};
use gamepad_steer_proxy::report_timing::{DeviceClock, ReportTiming};
use sottomano_system_readings::systemd_units_journal::journal_device_kernel_errors::DeviceKernelError;
use sottomano_toml_config::severity::Severity;

use crate::{
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
};

const LISTED_KERNEL_ERRORS: NonZeroUsize = NonZeroUsize::new(5).unwrap();

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MeasuredReportTiming {
    Pending,
    Measured(ReportTiming),
}

pub struct KernelErrorListing<'errors> {
    pub kernel_errors: &'errors [&'errors DeviceKernelError],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportHealth {
    Degraded,
    Healthy,
}

impl MeasuredReportTiming {
    #[must_use]
    pub fn report_health(self) -> ReportHealth {
        match self {
            MeasuredReportTiming::Measured(timing) if timing.stalls > 0 => ReportHealth::Degraded,
            MeasuredReportTiming::Measured(_) | MeasuredReportTiming::Pending => {
                ReportHealth::Healthy
            }
        }
    }

    #[must_use]
    pub fn report_body(self) -> SectionBody {
        let entries = match self {
            MeasuredReportTiming::Pending => vec![LabeledValue::new("Reports", "measuring")],
            MeasuredReportTiming::Measured(timing) => {
                let arriving =
                    LabeledValue::new("Arriving", Quantity::refresh_hertz(timing.arrival_rate));
                let clocked = match timing.device_clock {
                    DeviceClock::Present(sent) => vec![
                        LabeledValue::new("Sent", Quantity::refresh_hertz(sent.sent_rate)),
                        arriving,
                        LabeledValue::new("Lost", Quantity::share(sent.lost_share)),
                        LabeledValue::new("Most delayed", ValueCell::duration(sent.most_delayed)),
                    ],
                    DeviceClock::Absent => vec![arriving],
                };
                let stalling = if timing.stalls > 0 {
                    Severity::Warning
                } else {
                    Severity::Normal
                };
                clocked
                    .into_iter()
                    .chain([
                        LabeledValue::new("Stalls over 20 ms", Quantity::count(timing.stalls))
                            .level(stalling),
                        LabeledValue::new("Longest gap", ValueCell::duration(timing.longest_gap))
                            .level(stalling),
                    ])
                    .collect()
            }
        };
        SectionBody::from(dictionary_table(entries))
    }
}

impl KernelErrorListing<'_> {
    #[must_use]
    pub fn body(&self) -> SectionBody {
        if self.kernel_errors.is_empty() {
            return SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph(
                    "no kernel errors in the last 10 minutes".to_owned(),
                ),
            };
        }
        {
            let listed = self.kernel_errors.iter().rev().map(|error| {
                LabeledValue::new(
                    ValueCell::RelativeMoment(DateTime::<Utc>::from(error.at)),
                    error.message.clone(),
                )
                .level(Severity::Warning)
            });
            SectionBody::from(
                dictionary_table(
                    [LabeledValue::new(
                        "Errors in the last 10 minutes",
                        Quantity::count(self.kernel_errors.len()),
                    )
                    .level(Severity::Warning)]
                    .into_iter()
                    .chain(listed),
                )
                .truncated_to(LISTED_KERNEL_ERRORS),
            )
        }
    }
}

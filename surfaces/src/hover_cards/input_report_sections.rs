use std::{num::NonZeroUsize, time::SystemTime};

use chrono::{DateTime, Utc};
use gamepad_steer_proxy::{
    link_health::{self, MeasuredReportTiming},
    report_timing::DeviceClock,
};
use sottomano_system_readings::systemd_units_journal::journal_device_kernel_errors;
use sottomano_toml_config::severity::Severity;

use crate::{
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
};

const LISTED_KERNEL_ERRORS: NonZeroUsize = NonZeroUsize::new(5).unwrap();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListedKernelError<'errors> {
    pub at: SystemTime,
    pub message: &'errors str,
}

impl<'errors> From<&'errors journal_device_kernel_errors::DeviceKernelError>
    for ListedKernelError<'errors>
{
    fn from(kernel_error: &'errors journal_device_kernel_errors::DeviceKernelError) -> Self {
        ListedKernelError {
            at: kernel_error.at,
            message: &kernel_error.message,
        }
    }
}

impl<'errors> From<&'errors link_health::DeviceKernelError> for ListedKernelError<'errors> {
    fn from(kernel_error: &'errors link_health::DeviceKernelError) -> Self {
        ListedKernelError {
            at: kernel_error.at,
            message: &kernel_error.message,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KernelErrorSpan {
    LastTenMinutes,
    SinceConnected,
}

impl KernelErrorSpan {
    const fn count_label(self) -> &'static str {
        match self {
            KernelErrorSpan::LastTenMinutes => "Errors in the last 10 minutes",
            KernelErrorSpan::SinceConnected => "Errors since it connected",
        }
    }

    const fn empty_text(self) -> &'static str {
        match self {
            KernelErrorSpan::LastTenMinutes => "no kernel errors in the last 10 minutes",
            KernelErrorSpan::SinceConnected => "no kernel errors since it connected",
        }
    }
}

pub struct KernelErrorListing<'errors> {
    pub span: KernelErrorSpan,
    pub kernel_errors: Vec<ListedKernelError<'errors>>,
}

pub struct ReportTimingListing {
    pub report_timing: MeasuredReportTiming,
}

impl ReportTimingListing {
    #[must_use]
    pub fn body(&self) -> SectionBody {
        let entries = match self.report_timing {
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
                content: SectionContent::Paragraph(self.span.empty_text().to_owned()),
            };
        }
        {
            let listed = self.kernel_errors.iter().rev().map(|error| {
                LabeledValue::new(
                    ValueCell::RelativeMoment(DateTime::<Utc>::from(error.at)),
                    error.message.to_owned(),
                )
                .level(Severity::Warning)
            });
            SectionBody::from(
                dictionary_table(
                    [LabeledValue::new(
                        self.span.count_label(),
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

use std::future::ready;

use futures::{Stream, StreamExt, stream};
use sottomano_app_integration::finished_commands;
use sottomano_toml_config::secrets::StoredSecret;

use super::{Error, LoginKind, SubscriptionCoverage, credential_paths, logged_out_kinds, logins};
use crate::{
    ai_usage_spend::{calendar_spend_forecast::SpendBudget, ccusage_cli_reports},
    backing_service_availability::{Availability, AvailabilityStreams},
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ClaudeLocalLogs {
    pub budget: SpendBudget,
    pub credentials: StoredSecret,
}

pub(super) fn local_log_samples<Sample, Failure, R>(
    logs: ClaudeLocalLogs,
    wanted_coverage: SubscriptionCoverage,
    samples: impl Fn(ClaudeLocalLogs) -> R + Send + Clone + 'static,
) -> impl Stream<Item = Result<Sample, Failure>> + Send
where
    Sample: PartialEq + Send + 'static,
    Failure: From<Error> + Send + 'static,
    R: Stream<Item = Result<Sample, Failure>> + Send,
{
    stream::once(ready(ccusage_cli_reports::ccusage_availability())).while_available(
        move || {
            let coverage_availability = move |kind: LoginKind| {
                if SubscriptionCoverage::from(kind) == wanted_coverage {
                    Availability::Available
                } else {
                    Availability::Unavailable
                }
            };
            let login_matches = stream::iter(logged_out_kinds(&logs.credentials))
                .chain(stream::iter(credential_paths(&logs.credentials)).flat_map(logins))
                .map(coverage_availability);
            let logs = logs.clone();
            let samples = samples.clone();
            login_matches.while_available(
                move || samples(logs.clone()),
                || Err(Error::NoMatchingLogin.into()),
            )
        },
        || {
            Err(Error::Ccusage(ccusage_cli_reports::Error::Command(
                finished_commands::Error::NotInstalled {
                    program: ccusage_cli_reports::PROGRAM.to_owned(),
                },
            ))
            .into())
        },
    )
}

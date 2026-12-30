use std::future::ready;

use futures::{Stream, StreamExt, TryFutureExt, stream};
use futures_rx::RxExt;
use sottomano_app_integration::finished_commands::{self};
use sottomano_toml_config::secrets::StoredSecret;

use super::{Error, credential_paths, logged_out_kinds, logins};
use crate::{
    ReadCadence, Source,
    ai_usage_spend::{
        ccusage_cli_reports::{self, Agent, TRANSCRIPT_REREAD_MINIMUM_GAP},
        claude_usage::SubscriptionCoverage,
        model_spend_ranking::ModelRanking,
    },
    backing_service_availability::Availability,
    source_loops::ChangeTriggerStreams,
};

#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeCcusageModels {
    pub subscription_coverage: SubscriptionCoverage,
    pub today: ModelRanking,
    pub week: ModelRanking,
    pub month: ModelRanking,
}

#[derive(Debug, Clone, Hash)]
pub struct ClaudeCcusageModelsSource {
    pub stored_secret: StoredSecret,
}

impl Source for ClaudeCcusageModelsSource {
    type Value = ClaudeCcusageModels;
    type SourceError = Error;

    const NAME: &'static str = "Claude Code models";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        stream::once(ready(ccusage_cli_reports::ccusage_availability())).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => {
                    Err(Error::Ccusage(ccusage_cli_reports::Error::Command(
                        finished_commands::Error::NotInstalled {
                            program: ccusage_cli_reports::PROGRAM.to_owned(),
                        },
                    )))
                }
                .map(|_: ClaudeCcusageModels| ()),
            }
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<ClaudeCcusageModels, Self::SourceError>> + Send + 'static {
        let credentials = self.stored_secret;
        let subscription_logins = stream::iter(logged_out_kinds(&credentials))
            .chain(stream::iter(credential_paths(&credentials)).flat_map(logins))
            .map(SubscriptionCoverage::from);
        subscription_logins
            .distinct_until_changed()
            .switch_map(|subscription_coverage| {
                ready(Ok(ccusage_cli_reports::transcript_changes(
                    Agent::ClaudeCode,
                )
                .paced_rereads(
                    TRANSCRIPT_REREAD_MINIMUM_GAP,
                    move || ClaudeCcusageModels::read(subscription_coverage),
                    |_| ccusage_cli_reports::next_local_midnight(),
                )))
                .try_flatten_stream()
            })
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

impl ClaudeCcusageModels {
    async fn read(subscription_coverage: SubscriptionCoverage) -> Result<Self, Error> {
        let recent = ccusage_cli_reports::recent(Agent::ClaudeCode).await?;
        Ok(ClaudeCcusageModels {
            subscription_coverage,
            today: recent.today.usage.models,
            week: recent.week.usage.models,
            month: recent.month.usage.models,
        })
    }
}

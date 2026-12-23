use std::convert::Infallible;

use futures::{FutureExt, Stream, StreamExt, stream};

use super::gated_values;
use crate::{ReadCadence, Source};

#[derive(Debug, Clone, PartialEq, Eq)]
struct SettledStage {
    stage_number: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SettledStagesSource;

impl Source for SettledStagesSource {
    type Value = SettledStage;
    type SourceError = Infallible;

    const NAME: &'static str = "settled stage";

    fn read_values(self) -> impl Stream<Item = Result<SettledStage, Infallible>> + Send + 'static {
        stream::iter([1, 2].map(|stage_number| Ok(SettledStage { stage_number }))).fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

#[tokio::test]
async fn finished_source_stream_is_not_restarted() {
    let delivered_stages: Vec<_> = gated_values(SettledStagesSource)
        .take(3)
        .collect()
        .now_or_never()
        .expect("a finished source stream ends instead of waiting or restarting");
    assert_eq!(
        delivered_stages,
        [1, 2].map(|stage_number| Ok(SettledStage { stage_number }))
    );
}

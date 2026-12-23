use std::convert::Infallible;

use futures::{
    FutureExt, StreamExt,
    stream::{self, FusedStream},
};

use super::push_loop;
use crate::{PushedSource, Source};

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
}

impl PushedSource for SettledStagesSource {
    fn pushed_values(
        self,
    ) -> impl FusedStream<Item = Result<SettledStage, Infallible>> + Send + 'static {
        stream::iter([1, 2].map(|stage_number| Ok(SettledStage { stage_number }))).fuse()
    }
}

#[tokio::test]
async fn finished_pushed_stream_is_not_restarted() {
    let delivered_stages: Vec<_> = push_loop(SettledStagesSource)
        .take(3)
        .collect()
        .now_or_never()
        .expect("a finished pushed stream ends instead of waiting or restarting");
    assert_eq!(
        delivered_stages,
        [1, 2].map(|stage_number| Ok(SettledStage { stage_number }))
    );
}

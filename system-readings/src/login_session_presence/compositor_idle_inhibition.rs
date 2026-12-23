use std::{future::ready, sync::Arc, time::Duration};

use futures::{Stream, StreamExt, TryFutureExt, TryStreamExt, stream};

use crate::{
    ReadCadence, Source, SourcePresence,
    login_session_presence::wayland_idle_notify::{
        CountedActivity, IdleEdge, IdleNotifier, IdleTrigger, InputOnly, InputOrInhibitors,
        TaggedEdge,
    },
    system_protocol_clients::wayland_protocol_errors::WaylandProtocolError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositorIdleInhibition {
    Unobserved,
    Inhibited,
    Uninhibited,
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("{protocol_error}")]
pub struct IdleInhibitionError {
    protocol_error: Arc<WaylandProtocolError>,
}

impl From<WaylandProtocolError> for IdleInhibitionError {
    fn from(protocol_error: WaylandProtocolError) -> Self {
        Self {
            protocol_error: Arc::new(protocol_error),
        }
    }
}

impl From<IdleInhibitionError> for SourcePresence {
    fn from(inhibition_error: IdleInhibitionError) -> Self {
        match *inhibition_error.protocol_error {
            WaylandProtocolError::ProtocolUnavailable { .. } => SourcePresence::Absent,
            WaylandProtocolError::Connect(_)
            | WaylandProtocolError::NoSeat
            | WaylandProtocolError::Io(_) => SourcePresence::Present,
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct CompositorIdleInhibitionSource {
    pub observed_after: Duration,
}

impl Source for CompositorIdleInhibitionSource {
    type Value = CompositorIdleInhibition;
    type SourceError = IdleInhibitionError;

    const NAME: &'static str = "Idle inhibition";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<CompositorIdleInhibition, Self::SourceError>> + Send + 'static
    {
        let observed_after = self.observed_after;
        inhibition_changes(observed_after)
            .try_flatten_stream()
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IdleCounting {
    InputOnly,
    InputOrInhibitors,
}

#[derive(Debug, Clone, Copy)]
struct ObservedIdleness {
    input_or_inhibitors: IdleEdge,
    verdict: CompositorIdleInhibition,
}

impl ObservedIdleness {
    fn apply(&mut self, tagged: TaggedEdge<IdleCounting>) {
        match tagged.tag {
            IdleCounting::InputOnly => {}
            IdleCounting::InputOrInhibitors => self.input_or_inhibitors = tagged.edge,
        }
        self.verdict = match (tagged.edge, self.input_or_inhibitors) {
            (IdleEdge::Resumed, _) => self.verdict,
            (IdleEdge::Idled, IdleEdge::Idled) => CompositorIdleInhibition::Uninhibited,
            (IdleEdge::Idled, IdleEdge::Resumed) => CompositorIdleInhibition::Inhibited,
        };
    }
}

async fn inhibition_changes(
    observed_after: Duration,
) -> Result<
    impl Stream<Item = Result<CompositorIdleInhibition, IdleInhibitionError>> + Send,
    IdleInhibitionError,
> {
    let input_only = counted_edges::<InputOnly>(observed_after, IdleCounting::InputOnly).await?;
    let input_or_inhibitors =
        counted_edges::<InputOrInhibitors>(observed_after, IdleCounting::InputOrInhibitors).await?;
    let freshly_armed = ObservedIdleness {
        input_or_inhibitors: IdleEdge::Resumed,
        verdict: CompositorIdleInhibition::Unobserved,
    };
    let verdict_changes = stream::select(input_only, input_or_inhibitors)
        .scan(freshly_armed, |observed, tagged_edge| {
            ready(Some(match tagged_edge {
                Ok(tagged) => {
                    let verdict_before = observed.verdict;
                    observed.apply(tagged);
                    tracing::debug!(
                        counting = ?tagged.tag,
                        edge = ?tagged.edge,
                        verdict = ?observed.verdict,
                        "compositor idle inhibition edge"
                    );
                    (observed.verdict != verdict_before).then_some(Ok(observed.verdict))
                }
                Err(edge_failure) => Some(Err(edge_failure)),
            }))
        })
        .filter_map(ready);
    Ok(stream::once(ready(Ok(CompositorIdleInhibition::Unobserved))).chain(verdict_changes))
}

async fn counted_edges<Counting: CountedActivity + Send + 'static>(
    observed_after: Duration,
    counting: IdleCounting,
) -> Result<
    impl Stream<Item = Result<TaggedEdge<IdleCounting>, IdleInhibitionError>> + Send,
    IdleInhibitionError,
> {
    let mut notifier = IdleNotifier::<IdleCounting, Counting>::connect().await?;
    notifier.arm(&[IdleTrigger {
        after: observed_after,
        tag: counting,
    }]);
    Ok(stream::try_unfold(notifier, async |mut notifier| {
        let edges = notifier.edges().await?;
        Ok::<_, IdleInhibitionError>(Some((edges, notifier)))
    })
    .map_ok(|edges| stream::iter(edges).map(Ok))
    .try_flatten())
}

#[cfg(test)]
mod tests {
    use super::{CompositorIdleInhibition, IdleCounting, ObservedIdleness};
    use crate::login_session_presence::wayland_idle_notify::{IdleEdge, TaggedEdge};

    fn observed_after(edges: &[TaggedEdge<IdleCounting>]) -> CompositorIdleInhibition {
        let mut observed = ObservedIdleness {
            input_or_inhibitors: IdleEdge::Resumed,
            verdict: CompositorIdleInhibition::Unobserved,
        };
        edges.iter().for_each(|tagged| observed.apply(*tagged));
        observed.verdict
    }

    const INPUT_IDLED: TaggedEdge<IdleCounting> = TaggedEdge {
        tag: IdleCounting::InputOnly,
        edge: IdleEdge::Idled,
    };
    const INPUT_RESUMED: TaggedEdge<IdleCounting> = TaggedEdge {
        tag: IdleCounting::InputOnly,
        edge: IdleEdge::Resumed,
    };
    const INHIBITABLE_IDLED: TaggedEdge<IdleCounting> = TaggedEdge {
        tag: IdleCounting::InputOrInhibitors,
        edge: IdleEdge::Idled,
    };
    const INHIBITABLE_RESUMED: TaggedEdge<IdleCounting> = TaggedEdge {
        tag: IdleCounting::InputOrInhibitors,
        edge: IdleEdge::Resumed,
    };

    #[test]
    fn input_idle_without_inhibitable_idle_is_inhibited() {
        assert_eq!(
            observed_after(&[INPUT_IDLED]),
            CompositorIdleInhibition::Inhibited
        );
    }

    #[test]
    fn verdict_survives_returning_input() {
        assert_eq!(
            observed_after(&[INPUT_IDLED, INPUT_RESUMED]),
            CompositorIdleInhibition::Inhibited
        );
    }

    #[test]
    fn both_idle_in_either_order_is_uninhibited() {
        assert_eq!(
            observed_after(&[INPUT_IDLED, INHIBITABLE_IDLED]),
            CompositorIdleInhibition::Uninhibited
        );
        assert_eq!(
            observed_after(&[INHIBITABLE_IDLED, INPUT_IDLED]),
            CompositorIdleInhibition::Uninhibited
        );
    }

    #[test]
    fn resume_order_keeps_the_idle_verdict() {
        assert_eq!(
            observed_after(&[
                INPUT_IDLED,
                INHIBITABLE_IDLED,
                INHIBITABLE_RESUMED,
                INPUT_RESUMED
            ]),
            CompositorIdleInhibition::Uninhibited
        );
    }

    #[test]
    fn active_input_before_any_idle_is_unobserved() {
        assert_eq!(observed_after(&[]), CompositorIdleInhibition::Unobserved);
    }
}

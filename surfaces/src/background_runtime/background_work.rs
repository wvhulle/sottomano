use std::{convert::identity, fmt::Display, hash::Hash};

use iced::{
    Subscription, Task,
    futures::{Stream, StreamExt, stream},
};
use sottomano_compositor_model::{
    compositor_backend::CompositorBackend,
    compositor_requests::{CompositorRequest, CompositorRequestFailure},
};
use sottomano_system_commands::desktop_windows_apps::clipboard_copy;
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource, blocking_background_work::blocking,
};

pub fn compositor_request<Routed: From<CompositorRequestFailure> + Send + 'static>(
    compositor: &impl CompositorBackend,
    request: CompositorRequest,
) -> Task<Routed> {
    let sent_request = compositor.send_request(request);
    Task::future(async move { sent_request.await.err() })
        .and_then(|failure| Task::done(Routed::from(failure)))
}

pub fn logged_compositor_request<Message: Send + 'static>(
    compositor: &impl CompositorBackend,
    request: CompositorRequest,
) -> Task<Message> {
    logged_failure_task(
        format!("compositor request {request:?}"),
        compositor.send_request(request),
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SubscribedSource<I> {
    name: &'static str,
    inputs: I,
}

pub fn snapshot_subscription<S: SnapshotSource>(
    inputs: S::StreamInputs,
) -> Subscription<SnapshotFetch<S>> {
    Subscription::run_with(
        SubscribedSource {
            name: S::NAME,
            inputs,
        },
        |subscribed| source_spanned_stream(S::NAME, S::snapshot_stream(subscribed.inputs.clone())),
    )
}

fn source_spanned_stream<Delivery>(
    source_name: &'static str,
    deliveries: impl Stream<Item = Delivery> + Send + 'static,
) -> impl Stream<Item = Delivery> + Send + 'static {
    let source_span = tracing::debug_span!("snapshot_source", source = source_name);
    let mut pinned_deliveries = Box::pin(deliveries);
    stream::poll_fn(move |context| {
        source_span.in_scope(|| pinned_deliveries.as_mut().poll_next(context))
    })
}

pub fn first_delivery<S: SnapshotSource>(inputs: S::StreamInputs) -> Task<SnapshotFetch<S>> {
    Task::run(
        source_spanned_stream(S::NAME, S::snapshot_stream(inputs)).take(1),
        identity,
    )
}

pub fn logged_failure_task<M: Send + 'static, Failure: Display>(
    action: String,
    work: impl Future<Output = Result<(), Failure>> + Send + 'static,
) -> Task<M> {
    Task::future(async move {
        if let Err(failure) = work.await {
            tracing::warn!("{action}: {failure}");
        }
    })
    .discard()
}

pub fn copy_to_clipboard<M: Send + 'static>(text: String) -> Task<M> {
    Task::future(blocking("clipboard", move || {
        if let Err(copy_failure) = clipboard_copy::write(&text) {
            tracing::warn!("clipboard: copying {} bytes: {copy_failure}", text.len());
        }
    }))
    .discard()
}

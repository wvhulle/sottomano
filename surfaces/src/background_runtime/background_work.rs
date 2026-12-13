use std::{convert::identity, fmt::Display, hash::Hash, sync::Arc};

use iced::{
    Subscription, Task,
    futures::{Stream, StreamExt, TryStreamExt, stream},
};
use sottomano_compositor_model::{
    compositor_backend::CompositorBackend,
    compositor_requests::{CompositorRequest, CompositorRequestFailure},
};
use sottomano_system_commands::desktop_windows_apps::clipboard_copy;
use sottomano_system_readings::{
    BackoffSource, PolledSource, PushPolledSource, PushedSource, ReadOnceSource,
    blocking_background_work::blocking,
    source_loops::{
        backoff_poll_loop, backoff_push_loop, backoff_push_poll_loop, poll_loop, push_loop,
        push_poll_loop, read_once_loop,
    },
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

pub fn polled_subscription<S: PolledSource>(
    inputs: S::SourceInputs,
) -> Subscription<Result<Arc<S>, S::SourceError>> {
    Subscription::run_with(
        SubscribedSource {
            name: S::NAME,
            inputs,
        },
        |subscribed| {
            source_spanned_stream(
                S::NAME,
                poll_loop::<S>(subscribed.inputs.clone()).map_ok(Arc::new),
            )
        },
    )
}

pub fn backoff_polled_subscription<S: PolledSource + BackoffSource>(
    inputs: S::SourceInputs,
) -> Subscription<Result<Arc<S>, S::SourceError>> {
    Subscription::run_with(
        SubscribedSource {
            name: S::NAME,
            inputs,
        },
        |subscribed| {
            source_spanned_stream(
                S::NAME,
                backoff_poll_loop::<S>(subscribed.inputs.clone()).map_ok(Arc::new),
            )
        },
    )
}

pub fn pushed_subscription<S: PushedSource>(
    inputs: S::SourceInputs,
) -> Subscription<Result<Arc<S>, S::SourceError>> {
    Subscription::run_with(
        SubscribedSource {
            name: S::NAME,
            inputs,
        },
        |subscribed| {
            source_spanned_stream(
                S::NAME,
                push_loop::<S>(subscribed.inputs.clone()).map_ok(Arc::new),
            )
        },
    )
}

pub fn backoff_pushed_subscription<S: PushedSource + BackoffSource>(
    inputs: S::SourceInputs,
) -> Subscription<Result<Arc<S>, S::SourceError>> {
    Subscription::run_with(
        SubscribedSource {
            name: S::NAME,
            inputs,
        },
        |subscribed| {
            source_spanned_stream(
                S::NAME,
                backoff_push_loop::<S>(subscribed.inputs.clone()).map_ok(Arc::new),
            )
        },
    )
}

pub fn push_polled_subscription<S: PushPolledSource>(
    inputs: S::SourceInputs,
) -> Subscription<Result<Arc<S>, S::SourceError>> {
    Subscription::run_with(
        SubscribedSource {
            name: S::NAME,
            inputs,
        },
        |subscribed| {
            source_spanned_stream(
                S::NAME,
                push_poll_loop::<S>(subscribed.inputs.clone()).map_ok(Arc::new),
            )
        },
    )
}

pub fn backoff_push_polled_subscription<S: PushPolledSource + BackoffSource>(
    inputs: S::SourceInputs,
) -> Subscription<Result<Arc<S>, S::SourceError>> {
    Subscription::run_with(
        SubscribedSource {
            name: S::NAME,
            inputs,
        },
        |subscribed| {
            source_spanned_stream(
                S::NAME,
                backoff_push_poll_loop::<S>(subscribed.inputs.clone()).map_ok(Arc::new),
            )
        },
    )
}

pub fn read_once_subscription<S: ReadOnceSource>(
    inputs: S::SourceInputs,
) -> Subscription<Result<Arc<S>, S::SourceError>> {
    Subscription::run_with(
        SubscribedSource {
            name: S::NAME,
            inputs,
        },
        |subscribed| {
            source_spanned_stream(
                S::NAME,
                read_once_loop::<S>(subscribed.inputs.clone()).map_ok(Arc::new),
            )
        },
    )
}

fn source_spanned_stream<SourceItem>(
    source_name: &'static str,
    source_values: impl Stream<Item = SourceItem> + Send + 'static,
) -> impl Stream<Item = SourceItem> + Send + 'static {
    let source_span = tracing::debug_span!("source", source = source_name);
    let mut pinned_values = Box::pin(source_values);
    stream::poll_fn(move |context| {
        source_span.in_scope(|| pinned_values.as_mut().poll_next(context))
    })
}

pub fn first_pushed_value<S: PushedSource>(
    inputs: S::SourceInputs,
) -> Task<Result<Arc<S>, S::SourceError>> {
    Task::run(
        source_spanned_stream(S::NAME, push_loop::<S>(inputs).map_ok(Arc::new)).take(1),
        identity,
    )
}

pub fn first_read_once_value<S: ReadOnceSource>(
    inputs: S::SourceInputs,
) -> Task<Result<Arc<S>, S::SourceError>> {
    Task::run(
        source_spanned_stream(S::NAME, read_once_loop::<S>(inputs).map_ok(Arc::new)).take(1),
        identity,
    )
}

pub fn first_polled_value<S: PolledSource>(
    inputs: S::SourceInputs,
) -> Task<Result<Arc<S>, S::SourceError>> {
    Task::run(
        source_spanned_stream(S::NAME, poll_loop::<S>(inputs).map_ok(Arc::new)).take(1),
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

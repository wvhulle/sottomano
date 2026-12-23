use std::{convert::identity, fmt::Display};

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
    Source, blocking_background_work::blocking, source_loops::gated_values,
};

pub type SourceDelivery<Carrier> =
    Result<<Carrier as Source>::Value, <Carrier as Source>::SourceError>;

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

pub fn source_subscription<S: Source>(source: S) -> Subscription<SourceDelivery<S>> {
    Subscription::run_with(source, |source| {
        source_spanned_stream(S::NAME, gated_values(source.clone()))
    })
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

pub fn first_source_value<S: Source>(source: S) -> Task<SourceDelivery<S>> {
    Task::run(
        source_spanned_stream(S::NAME, gated_values(source)).take(1),
        identity,
    )
}

pub fn logged_failure_task<M: Send + 'static, Failure: Display>(
    action: String,
    work: impl Future<Output = Result<(), Failure>> + Send + 'static,
) -> Task<M> {
    Task::future(async move {
        if let Err(failure) = work.await {
            tracing::warn!(%action, error = %failure, "background action failed");
        }
    })
    .discard()
}

pub fn copy_to_clipboard<M: Send + 'static>(text: String) -> Task<M> {
    Task::future(blocking("clipboard", move || {
        if let Err(copy_failure) = clipboard_copy::write(&text) {
            tracing::warn!(bytes = text.len(), error = %copy_failure, "clipboard: copying failed");
        }
    }))
    .discard()
}

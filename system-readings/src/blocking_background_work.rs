use std::mem::take;

use tokio::task::spawn_blocking;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("reading task panicked")]
pub struct Panicked;

pub async fn blocking_poll<T, E>(
    read: impl FnOnce() -> Result<T, E> + Send + 'static,
) -> Result<T, E>
where
    T: Send + 'static,
    E: From<Panicked> + Send + 'static,
{
    let caller_span = tracing::Span::current();
    spawn_blocking(move || caller_span.in_scope(read))
        .await
        .unwrap_or_else(|_| Err(E::from(Panicked)))
}

pub async fn blocking<T: Default + Send + 'static>(
    context: &'static str,
    work: impl FnOnce() -> T + Send + 'static,
) -> T {
    let span = tracing::debug_span!("blocking", context);
    blocking_poll(move || Ok::<T, Panicked>(span.in_scope(work)))
        .await
        .unwrap_or_else(|Panicked| {
            tracing::error!(%context, "blocking work panicked");
            T::default()
        })
}

#[derive(Default)]
pub enum PreparedOnce<Prepared> {
    #[default]
    Unprepared,
    Prepared(Prepared),
}

impl<Prepared> PreparedOnce<Prepared> {
    pub fn prepared_with(&mut self, prepare: impl FnOnce() -> Prepared) -> &mut Prepared {
        if let PreparedOnce::Unprepared = self {
            *self = PreparedOnce::Prepared(prepare());
        }
        match self {
            PreparedOnce::Prepared(prepared) => prepared,
            PreparedOnce::Unprepared => unreachable!("prepared just above"),
        }
    }
}

pub async fn blocking_poll_carrying<State, Value, Failure>(
    poll_state: &mut State,
    read: impl FnOnce(&mut State) -> Result<Value, Failure> + Send + 'static,
) -> Result<Value, Failure>
where
    State: Default + Send + 'static,
    Value: Send + 'static,
    Failure: From<Panicked> + Send + 'static,
{
    let mut carried_state = take(poll_state);
    let caller_span = tracing::Span::current();
    let carried_read = spawn_blocking(move || {
        let outcome = caller_span.in_scope(|| read(&mut carried_state));
        (carried_state, outcome)
    })
    .await;
    match carried_read {
        Ok((carried_state, outcome)) => {
            *poll_state = carried_state;
            outcome
        }
        Err(_) => Err(Failure::from(Panicked)),
    }
}

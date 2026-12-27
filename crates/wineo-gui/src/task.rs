//! The one way the app hands blocking work to the runtime's blocking pool.

use crate::language::Saying;
use iced::Task;
use tokio::task::JoinError;
use wineo_core::text::Message as CoreMessage;

/// Runs `work` on the blocking pool. `join_error` turns a panicked or
/// aborted worker into the caller's error type.
/// Unlike `blocking`, it doesn't carry a test's language, so direct
/// callers run in English under test.
pub(crate) async fn join<T, E>(
    work: impl FnOnce() -> Result<T, E> + Send + 'static,
    join_error: impl FnOnce(JoinError) -> E,
) -> Result<T, E>
where
    T: Send + 'static,
    E: Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|error| Err(join_error(error)))
}

/// `blocking` for work that can't fail itself; only a panicked or aborted
/// worker reaches the message as an error.
pub(crate) fn blocking_value<T, M>(
    work: impl FnOnce() -> T + Send + 'static,
    map: impl FnOnce(Result<T, Saying>) -> M + Send + 'static,
) -> Task<M>
where
    T: Send + 'static,
    M: Send + 'static,
{
    blocking(move || Ok(work()), map)
}

/// The join error as one of core's, for work that fails with those.
pub(crate) fn unfinished(error: JoinError) -> CoreMessage {
    CoreMessage::top_error(&error)
}

/// A task that runs `work` on the blocking pool and maps its result to a
/// message.
pub(crate) fn blocking<T, M>(
    work: impl FnOnce() -> Result<T, Saying> + Send + 'static,
    map: impl FnOnce(Result<T, Saying>) -> M + Send + 'static,
) -> Task<M>
where
    T: Send + 'static,
    M: Send + 'static,
{
    blocking_or(work, |error| Saying::top(&error), map)
}

/// `blocking` for work whose error isn't a `String`, with `join`'s
/// `join_error`.
pub(crate) fn blocking_or<T, E, M>(
    work: impl FnOnce() -> Result<T, E> + Send + 'static,
    join_error: impl FnOnce(JoinError) -> E + Send + 'static,
    map: impl FnOnce(Result<T, E>) -> M + Send + 'static,
) -> Task<M>
where
    T: Send + 'static,
    E: Send + 'static,
    M: Send + 'static,
{
    // A test's language is its thread's own, so the worker takes the one
    // the work was asked for in, as the app's single language would give it.
    #[cfg(test)]
    let work = {
        let tag = wineo_l10n::active().tag;
        move || wineo_l10n::with_language(tag, work)
    };
    Task::perform(join(work, join_error), map)
}

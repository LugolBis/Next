//! Waiting, on whatever this build runs on.
//!
//! A phone and a computer wait on Tokio's timer. A browser has none: `wasm32-unknown-unknown` has no
//! system clock behind `std::time::Instant`, so `tokio::time` would panic the moment a step slept.
//! There, waiting goes through `setTimeout`, which is what the browser actually offers. Every service
//! that waits — `wait`, `vibrate`, `retry`, `loop`, and the listener's timeout — goes through here, so
//! none of them knows which it is.

use std::future::Future;
use std::time::Duration;

/// Sleeps for `duration`.
pub async fn sleep(duration: Duration) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        tokio::time::sleep(duration).await;
    }
    #[cfg(target_arch = "wasm32")]
    {
        // The future is `!Send`, so it is awaited behind a channel a `Send` future can hold.
        let (done, wait) = futures::channel::oneshot::channel();
        wasm_bindgen_futures::spawn_local(async move {
            gloo_timers::future::sleep(duration).await;
            let _ = done.send(());
        });
        let _ = wait.await;
    }
}

/// `duration` ran out before the future was done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Elapsed;

impl std::fmt::Display for Elapsed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("le délai est écoulé")
    }
}

impl std::error::Error for Elapsed {}

/// Runs `future` with a deadline, and gives [`Elapsed`] when it is reached. Reaching it drops the
/// future, which is what cancels what it was doing.
pub async fn timeout<F>(duration: Duration, future: F) -> Result<F::Output, Elapsed>
where
    F: Future,
{
    use futures::future::{select, Either};

    let future = std::pin::pin!(future);
    let napping = std::pin::pin!(sleep(duration));
    match select(future, napping).await {
        Either::Left((value, _)) => Ok(value),
        Either::Right((_, _)) => Err(Elapsed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sleeping_takes_at_least_the_time_asked() {
        let started = std::time::Instant::now();
        sleep(Duration::from_millis(30)).await;
        assert!(started.elapsed() >= Duration::from_millis(25));
    }

    #[tokio::test]
    async fn a_future_that_finishes_in_time_keeps_its_value() {
        let value = timeout(Duration::from_secs(5), async { 7 }).await;
        assert_eq!(value, Ok(7));
    }

    #[tokio::test]
    async fn a_future_that_takes_too_long_reports_elapsed() {
        let outcome = timeout(Duration::from_millis(20), sleep(Duration::from_secs(30))).await;
        assert_eq!(outcome, Err(Elapsed));
    }

    #[tokio::test]
    async fn the_deadline_drops_the_future_it_was_given() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;

        struct Tell(Arc<AtomicBool>);
        impl Drop for Tell {
            fn drop(&mut self) {
                self.0.store(true, Ordering::SeqCst);
            }
        }

        let dropped = Arc::new(AtomicBool::new(false));
        let guard = Tell(Arc::clone(&dropped));
        let _ = timeout(Duration::from_millis(10), async move {
            let _guard = guard;
            sleep(Duration::from_secs(30)).await;
        })
        .await;
        assert!(dropped.load(Ordering::SeqCst), "the timed-out future must be dropped");
    }
}

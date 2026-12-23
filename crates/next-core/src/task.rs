//! Starting a task, on whatever this build runs on.
//!
//! A phone and a computer have Tokio's runtime. A browser has one task queue, the page's own, and
//! nothing to hand a task to a thread: `spawn_local` is the whole of it. Both are started the same way
//! here, and both give back a [`Task`] that can be awaited, which is how a new run waits for the one
//! before it to let go of the microphone.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures::channel::oneshot;

/// A task that was started. Awaiting it waits for the task to finish; dropping it does **not** stop
/// the task, exactly as a Tokio handle behaves, because stopping a run goes through its own channel.
pub struct Task {
    finished: oneshot::Receiver<()>,
}

impl Future for Task {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        // A dropped sender means the task is gone, which is "finished" as far as the caller cares.
        Pin::new(&mut self.finished).poll(context).map(|_| ())
    }
}

/// Starts `future` and returns at once.
pub fn spawn<F>(future: F) -> Task
where
    F: Future<Output = ()> + Send + 'static,
{
    let (done, finished) = oneshot::channel();
    let wrapped = async move {
        future.await;
        let _ = done.send(());
    };

    #[cfg(not(target_arch = "wasm32"))]
    {
        tokio::spawn(wrapped);
    }
    #[cfg(target_arch = "wasm32")]
    {
        wasm_bindgen_futures::spawn_local(wrapped);
    }

    Task { finished }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    use super::*;

    #[tokio::test]
    async fn awaiting_a_task_waits_for_it_to_finish() {
        let counter = Arc::new(AtomicU32::new(0));
        let task = {
            let counter = Arc::clone(&counter);
            spawn(async move {
                crate::time::sleep(std::time::Duration::from_millis(10)).await;
                counter.store(1, Ordering::SeqCst);
            })
        };
        task.await;
        assert_eq!(counter.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_task_whose_handle_is_dropped_still_runs() {
        let counter = Arc::new(AtomicU32::new(0));
        {
            let counter = Arc::clone(&counter);
            drop(spawn(async move {
                counter.store(2, Ordering::SeqCst);
            }));
        }
        crate::time::sleep(std::time::Duration::from_millis(20)).await;
        assert_eq!(counter.load(Ordering::SeqCst), 2);
    }
}

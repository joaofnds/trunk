//! Independent pieces of one answer, worked on at the same time.

use std::sync::atomic::{AtomicUsize, Ordering};

/// The most threads one answer takes, the caller's included, which leaves cores for the
/// window and for the other requests it is waiting on.
pub(crate) const MOST_THREADS: usize = 4;

/// What `work` answers for each of `items`, in their order. The caller's thread takes part,
/// so one item starts no thread.
pub(crate) fn map<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let take_items = || {
        let mut answers = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(index) else {
                return answers;
            };
            answers.push((index, work(item)));
        }
    };

    let mut answers = std::thread::scope(|scope| {
        let helpers: Vec<_> = (1..items.len().min(MOST_THREADS))
            .map(|_| scope.spawn(take_items))
            .collect();
        let mut answers = take_items();
        for helper in helpers {
            answers.extend(
                helper
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            );
        }
        answers
    });
    answers.sort_unstable_by_key(|(index, _)| *index);

    answers.into_iter().map(|(_, answer)| answer).collect()
}

#[cfg(test)]
mod tests;

//! Work on many things at once, on all the cores there are.

use std::sync::atomic::{AtomicUsize, Ordering};

/// How many cores there are. The browser build (wasm32-unknown-unknown) has no threads, so there
/// it's one.
pub(crate) fn count() -> usize {
    if cfg!(all(target_arch = "wasm32", target_os = "unknown")) {
        1
    } else {
        std::thread::available_parallelism().map_or(1, |n| n.get())
    }
}

/// What `make` gives for each of `items`, in their order. The items are spread over up to `cores`
/// threads, and each thread has a `state` of its own.
pub(crate) fn map<T: Sync, S, R: Send>(
    items: &[T],
    cores: usize,
    state: impl Fn() -> S + Sync,
    make: impl Fn(&mut S, &T) -> R + Sync,
) -> Vec<R> {
    let cores = cores.min(items.len());
    if cores < 2 {
        let mut state = state();
        return items.iter().map(|item| make(&mut state, item)).collect();
    }
    // A thread takes a few at a time, so that the one with the long ones doesn't hold up the rest.
    let few = (items.len() / (cores * 8)).max(1);
    let next = AtomicUsize::new(0);
    let work = || {
        let mut state = state();
        let mut made: Vec<(usize, Vec<R>)> = Vec::new();
        loop {
            let from = next.fetch_add(few, Ordering::Relaxed);
            let Some(rest) = items.get(from..).filter(|rest| !rest.is_empty()) else {
                return made;
            };
            let these = rest.iter().take(few).map(|item| make(&mut state, item));
            made.push((from, these.collect()));
        }
    };
    let mut made = std::thread::scope(|scope| {
        let others: Vec<_> = (1..cores).map(|_| scope.spawn(work)).collect();
        let mut made = work();
        for other in others {
            made.extend(
                other
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            );
        }
        made
    });
    made.sort_unstable_by_key(|(from, _)| *from);
    made.into_iter().flat_map(|(_, made)| made).collect()
}

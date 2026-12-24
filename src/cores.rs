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
    let next = AtomicUsize::new(0);
    let work = || {
        let mut state = state();
        let mut made = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(i) else {
                return made;
            };
            made.push((i, make(&mut state, item)));
        }
    };
    let mut made: Vec<(usize, R)> = std::thread::scope(|scope| {
        let others: Vec<_> = (1..cores).map(|_| scope.spawn(&work)).collect();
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
    made.sort_unstable_by_key(|(i, _)| *i);
    made.into_iter().map(|(_, made)| made).collect()
}

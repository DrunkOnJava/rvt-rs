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

/// Fewer bytes than this are searched sooner than threads are started for them.
const SPREAD_BYTES: usize = 1 << 20;

/// What `keep` makes of each place where `needle` starts in `bytes`, in their order. One that
/// overlaps another counts too.
pub(crate) fn find_each<T: Send>(
    bytes: &[u8],
    needle: &[u8],
    keep: impl Fn(usize) -> Option<T> + Sync,
) -> Vec<T> {
    let finder = memchr::memmem::Finder::new(needle);
    in_parts(bytes.len(), |from, until| {
        let within = &bytes[..(until + needle.len().saturating_sub(1)).min(bytes.len())];
        let mut kept = Vec::new();
        let mut at = from;
        while let Some(found) = within.get(at..).and_then(|rest| finder.find(rest)) {
            kept.extend(keep(at + found));
            at += found + 1;
        }
        kept
    })
}

/// Where `needle` is in `bytes`, in order and leaving out one that overlaps another: what
/// `memchr::memmem::find_iter` gives.
pub(crate) fn places(bytes: &[u8], needle: &[u8]) -> Vec<usize> {
    let mut places = find_each(bytes, needle, Some);
    let mut end = 0;
    places.retain(|&at| {
        let clear = at >= end;
        if clear {
            end = at + needle.len();
        }
        clear
    });
    places
}

/// What `keep` makes of each run of `byte` in `bytes` that's at least `least` long, given where
/// it starts, in their order.
pub(crate) fn runs_each<T: Send>(
    bytes: &[u8],
    byte: u8,
    least: usize,
    keep: impl Fn(usize) -> Option<T> + Sync,
) -> Vec<T> {
    let run = vec![byte; least];
    let finder = memchr::memmem::Finder::new(&run);
    let end_of = |mut at: usize| {
        while bytes.get(at) == Some(&byte) {
            at += 1;
        }
        at
    };
    in_parts(bytes.len(), |from, until| {
        let within = &bytes[..(until + least.saturating_sub(1)).min(bytes.len())];
        // One that starts before the part is another's.
        let mut at = match from.checked_sub(1) {
            Some(before) if bytes[before] == byte => end_of(from),
            _ => from,
        };
        let mut kept = Vec::new();
        while let Some(found) = within.get(at..).and_then(|rest| finder.find(rest)) {
            let start = at + found;
            kept.extend(keep(start));
            at = end_of(start).max(start + 1);
        }
        kept
    })
}

/// Fewer items than this are looked at sooner than threads are started for them.
const SPREAD_ITEMS: usize = 1 << 12;

/// What `keep` makes of each of `items`, in their order. For many items that each take little.
pub(crate) fn sift<T: Sync, R: Send>(items: &[T], keep: impl Fn(&T) -> Option<R> + Sync) -> Vec<R> {
    let cores = if items.len() < SPREAD_ITEMS {
        1
    } else {
        count()
    };
    if cores < 2 {
        return items.iter().filter_map(keep).collect();
    }
    let parts: Vec<&[T]> = items.chunks(items.len().div_ceil(cores * 8)).collect();
    let made = map(
        &parts,
        cores,
        || (),
        |(), part| part.iter().filter_map(&keep).collect::<Vec<R>>(),
    );
    made.into_iter().flatten().collect()
}

/// What `search` gives for each of the parts of `0..len`, from where to where, one after the
/// other. The threads each take some of them.
pub(crate) fn in_parts<T: Send>(
    len: usize,
    search: impl Fn(usize, usize) -> Vec<T> + Sync,
) -> Vec<T> {
    let cores = if len < SPREAD_BYTES { 1 } else { count() };
    if cores < 2 {
        return search(0, len);
    }
    let part = len.div_ceil(cores * 4);
    let starts: Vec<usize> = (0..len).step_by(part).collect();
    let made = map(
        &starts,
        cores,
        || (),
        |(), &from| search(from, (from + part).min(len)),
    );
    made.into_iter().flatten().collect()
}

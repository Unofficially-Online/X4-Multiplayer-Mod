//! What each kind of record costs the step it is done in, on every PC: one of a kind that takes long by itself stands in the
//! way of every player. `sown_rk` in the PERF_MORE row names the dearest kinds since the session began, the dearest first:
//! `kind:how many:microseconds in all:the longest@its step` (the kinds: `records`). Time only, nothing goes by it.
//! `sown_rk_news` in the PERF_NEWER row says the same of the news alone, by their codes (`news`, 1 and 2: a script hears).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, gate, os};

/// Kinds there are room for.
const KINDS: usize = 256;
/// Kinds named in the row, at most.
const NAMED: usize = 14;
/// A record that takes so many nanoseconds by itself is a slow one.
const SLOW_NS: u64 = 200_000;

/// The records of each kind.
pub(super) struct Kinds {
    /// How many.
    pub(super) many: [AtomicU64; KINDS],
    /// The nanoseconds of all.
    pub(super) all: [AtomicU64; KINDS],
    /// Those of the longest,
    pub(super) longest: [AtomicU64; KINDS],
    /// and its step.
    pub(super) at: [AtomicU64; KINDS],
    /// Slow ones, of any kind,
    pub(super) slow: AtomicU64,
    /// and their nanoseconds.
    pub(super) slow_ns: AtomicU64,
}

impl Kinds {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            many: [const { AtomicU64::new(0) }; KINDS],
            all: [const { AtomicU64::new(0) }; KINDS],
            longest: [const { AtomicU64::new(0) }; KINDS],
            at: [const { AtomicU64::new(0) }; KINDS],
            slow: AtomicU64::new(0),
            slow_ns: AtomicU64::new(0),
        }
    }

    /// One of `kind` was done in step `tick`, in `ns` nanoseconds.
    pub(super) fn count(&self, kind: u8, ns: u64, tick: u64) {
        let kind = usize::from(kind).min(KINDS - 1);
        self.many[kind].fetch_add(1, Relaxed);
        self.all[kind].fetch_add(ns, Relaxed);
        if ns > self.longest[kind].load(Relaxed) {
            self.longest[kind].store(ns, Relaxed);
            self.at[kind].store(tick, Relaxed);
        }
        if ns >= SLOW_NS {
            self.slow.fetch_add(1, Relaxed);
            self.slow_ns.fetch_add(ns, Relaxed);
        }
    }

    /// The dearest kinds, the dearest first, and how many.
    pub(super) fn dearest(&self) -> ([usize; NAMED], usize) {
        let mut named = [0; NAMED];
        let mut count = 0;
        let of = |kind: usize| self.all[kind].load(Relaxed);
        for kind in (0..KINDS).filter(|&kind| of(kind) != 0) {
            let place = named[..count].iter().position(|&other| of(kind) > of(other)).unwrap_or(count);
            if place < NAMED {
                count = (count + 1).min(NAMED);
                named[place..count].rotate_right(1);
                named[place] = kind;
            }
        }
        (named, count)
    }

    /// None any longer.
    fn clear(&self) {
        let each = [&self.many, &self.all, &self.longest, &self.at];
        each.into_iter().flatten().chain([&self.slow, &self.slow_ns]).for_each(|own| own.store(0, Relaxed));
    }
}

/// This session's.
static ALL: Kinds = Kinds::new();
/// Of the records that carry news (`records::NEWS`): each piece by its code (`news`), the last part's record alone.
static NEWS: Kinds = Kinds::new();
/// Codes of news named in the row, at most.
const NEWS_NAMED: usize = 6;

/// Another session begins.
pub(super) fn forget() {
    ALL.clear();
    NEWS.clear();
}

/// Do one record of `kind`.
#[inline]
pub(super) fn timed(kind: u8, run: impl FnOnce()) {
    clocked(&ALL, kind, run);
}

/// Hand over a piece of news whose code is `code`.
#[inline]
pub(super) fn timed_news<T>(code: u32, run: impl FnOnce() -> T) -> T {
    clocked(&NEWS, u8::try_from(code).unwrap_or(u8::MAX), run)
}

/// Do one of `kind`, and count its time in `all`.
#[inline]
fn clocked<T>(all: &Kinds, kind: u8, run: impl FnOnce() -> T) -> T {
    let since = os::now_ns();
    let done = run();
    all.count(kind, os::now_ns().saturating_sub(since), gate::tick());
    done
}

/// The part of the PERF_MORE row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rk_slow", ALL.slow.load(Relaxed));
    row.u64("sown_rk_slow_us", ALL.slow_ns.load(Relaxed) / 1_000);
    row.key("sown_rk");
    write(row, &ALL, NAMED);
}

/// The part of the PERF_NEWER row: which news the time of the kinds 32 and 33 goes into, by code.
pub(super) fn newer_fields(row: &mut Row<'_>) {
    row.key("sown_rk_news");
    write(row, &NEWS, NEWS_NAMED);
}

/// The dearest kinds of `all`, `most` at most.
pub(super) fn write(row: &mut Row<'_>, all: &Kinds, most: usize) {
    let (named, count) = all.dearest();
    for (place, &kind) in named[..count.min(most)].iter().enumerate() {
        if place != 0 {
            row.append_char(b',');
        }
        let us = |of: &[AtomicU64; KINDS]| of[kind].load(Relaxed) / 1_000;
        row.append_uint(kind as u32).append_char(b':').append_u64(all.many[kind].load(Relaxed));
        row.append_char(b':').append_u64(us(&all.all)).append_char(b':').append_u64(us(&all.longest));
        row.append_char(b'@').append_u64(all.at[kind].load(Relaxed));
    }
    if count == 0 {
        row.append_char(b'-');
    }
}

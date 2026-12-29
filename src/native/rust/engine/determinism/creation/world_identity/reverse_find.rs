//! Saved ID -> runtime ID. Before the seal a walk of the whole table; after it a sorted copy of the entries
//! (the reverse index, rebuilt when the table or its count changed) answers by binary search, with the walk's
//! answer (0 when none or several). Counters: builds, hits, walks, build time (gate.c's stats table).
use x4::crt::CBlock;
use x4::{Ordering, os};

use super::caches_read::table_address;
use super::state::{
    COUNT, EPOCH, REV_BUILD_US, REV_BUILDS, REV_HITS, REV_N, REV_WALKS, SEALED, STATE, TABLE,
};
use super::types::{CAPACITY, RevEntry};

/// What the index holds for one saved ID.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Found {
    /// No entry.
    Nothing,
    /// Exactly one entry: its runtime ID.
    One(u64),
    /// More than one entry.
    Several,
}

impl Found {
    /// The walk's answer: the runtime ID of the only entry, else 0.
    fn unique(self) -> u64 {
        if let Found::One(runtime) = self { runtime } else { 0 }
    }
}

/// Under the exclusive index lock: the sorted copy of the sealed table; false when the heap refuses (C's
/// world_identity_rev_build_locked).
pub fn build_locked() -> bool {
    let start = os::performance_counter();
    let count = COUNT.load(Ordering::SeqCst);
    let rev = if count > 0 { CBlock::<RevEntry>::allocate(count as usize) } else { None };
    if count > 0 && rev.is_none() {
        return false;
    }
    let mut n = 0usize;
    if let (Some(rev), Some(table)) = (rev, TABLE.get()) {
        rev.with_mut(|all| {
            let mut i = 0;
            while i < CAPACITY && (n as u64) < count as u64 {
                let entry = table.at(i);
                if entry.runtime != 0 {
                    all[n] = RevEntry { saved: entry.saved, runtime: entry.runtime };
                    n += 1;
                }
                i += 1;
            }
            if n != 0 {
                all[..n]
                    .sort_unstable_by(|x, y| x.saved.cmp(&y.saved).then_with(|| x.runtime.cmp(&y.runtime)));
            }
        });
    }
    if let Some(old) = STATE.rev.get() {
        old.free();
    }
    STATE.rev.set(rev);
    crate::diagnostics::mem_count::heap(&STATE.rev);
    REV_N.set(n as u32);
    STATE.rev_table.set(table_address());
    STATE.rev_count.set(count);
    STATE.rev_epoch.set(EPOCH.load(Ordering::Acquire));
    let end = os::performance_counter();
    let frequency = os::performance_frequency();
    REV_BUILDS.fetch_add(1, Ordering::SeqCst);
    let micros = if frequency != 0 { end.wrapping_sub(start).wrapping_mul(1_000_000) / frequency } else { 0 };
    REV_BUILD_US.swap(micros, Ordering::SeqCst);
    true
}

/// The index belongs to the table as it is now (C's world_identity_rev_valid).
pub fn valid() -> bool {
    STATE.rev_table.get() == table_address() && STATE.rev_count.get() == COUNT.load(Ordering::SeqCst)
}

/// Visit the sealed reverse index's sorted `(saved, runtime)` entries when valid and matching `expected` count.
pub(crate) fn visit_sorted(expected: u32, mut f: impl FnMut(&[RevEntry])) -> bool {
    let epoch = EPOCH.load(Ordering::Acquire);
    if epoch == 0 {
        return false;
    }
    STATE.rev_lock.with_shared(|| {
        if !valid() || STATE.rev_epoch.get() != epoch || REV_N.get() != expected {
            return false;
        }
        let Some(rev) = STATE.rev.get() else {
            return expected == 0;
        };
        rev.with(|all| f(&all[..expected as usize]));
        true
    })
}

/// What the index holds for `saved` (under the index lock; C's binary search of rev_find / runtime_of).
fn search(saved: u64) -> Found {
    let n = REV_N.get() as usize;
    let Some(rev) = STATE.rev.get() else {
        return Found::Nothing;
    };
    rev.with(|all| {
        let all = &all[..n];
        let lo = all.partition_point(|entry| entry.saved < saved);
        if lo >= n || all[lo].saved != saved {
            Found::Nothing
        } else if lo + 1 < n && all[lo + 1].saved == saved {
            Found::Several
        } else {
            Found::One(all[lo].runtime)
        }
    })
}

/// The runtime ID whose saved ID is `saved`, 0 when none or several (C's world_identity_reverse;
/// pilot_inputs).
pub fn reverse(saved: u64) -> u64 {
    let Some(table) = TABLE.get() else {
        return 0;
    };
    if saved == 0 {
        return 0;
    }
    if SEALED.load(Ordering::SeqCst) != 0 {
        let mut answer = STATE.rev_lock.with_shared(|| valid().then(|| search(saved).unique()));
        if answer.is_none() {
            answer =
                STATE.rev_lock.with_exclusive(|| (valid() || build_locked()).then(|| search(saved).unique()));
        }
        if let Some(runtime) = answer {
            REV_HITS.fetch_add(1, Ordering::SeqCst);
            return runtime;
        }
    }
    REV_WALKS.fetch_add(1, Ordering::SeqCst);
    let (runtime, matches) = STATE.lock.with_shared(|| {
        let mut runtime = 0u64;
        let mut matches = 0u32;
        for i in 0..CAPACITY {
            let entry = table.at(i);
            if entry.runtime != 0 && entry.saved == saved {
                runtime = entry.runtime;
                matches += 1;
            }
        }
        (runtime, matches)
    });
    if matches == 1 { runtime } else { 0 }
}

/// gate.runtime_of's form: the first entry in table order with saved ID `saved`; from the index when the ID
/// is unique there or absent, else by the walk (C's world_identity_runtime_of).
pub fn runtime_of(saved: u64) -> u64 {
    let Some(table) = TABLE.get() else {
        return 0;
    };
    if saved == 0 {
        return 0;
    }
    if SEALED.load(Ordering::SeqCst) != 0 {
        let mut found = STATE.rev_lock.with_shared(|| valid().then(|| search(saved)));
        if found.is_none() {
            found = STATE.rev_lock.with_exclusive(|| (valid() || build_locked()).then(|| search(saved)));
        }
        match found {
            Some(Found::Nothing) => {
                REV_HITS.fetch_add(1, Ordering::SeqCst);
                return 0;
            }
            Some(Found::One(runtime)) => {
                REV_HITS.fetch_add(1, Ordering::SeqCst);
                return runtime;
            }
            Some(Found::Several) | None => {}
        }
    }
    REV_WALKS.fetch_add(1, Ordering::SeqCst);
    for i in 0..CAPACITY {
        let entry = table.at(i);
        if entry.saved == saved {
            return entry.runtime;
        }
    }
    0
}

/// The most runtime IDs one search keeps: with 32 bits of check two of them are already rare.
const MATCHES: usize = 8;

/// The runtime IDs a search by the portable check met, each once. A search fills this under its table's lock; whether
/// the objects live is asked behind the lock, because X4's own lookup may wait for a thread that is just putting an
/// object into the same table.
pub(crate) struct Matches {
    /// The runtime IDs met, the first `count`.
    at: [u64; MATCHES],
    /// How many of `at` are filled.
    count: usize,
    /// More were met than `at` holds.
    more: bool,
}

impl Matches {
    /// Nothing met yet.
    pub(crate) const fn new() -> Self {
        Self { at: [0; MATCHES], count: 0, more: false }
    }

    /// One entry with the check: its runtime ID.
    pub(crate) fn note(&mut self, runtime: u64) {
        if self.at.iter().take(self.count).any(|met| *met == runtime) {
            return;
        }
        match self.at.get_mut(self.count) {
            Some(slot) => {
                *slot = runtime;
                self.count += 1;
            }
            None => self.more = true,
        }
    }

    /// The only one whose object is `living`; `Several` when two are, or when more were met than are kept.
    pub(crate) fn one_living(&self, living: impl Fn(u64) -> bool) -> Found {
        if self.more {
            return Found::Several;
        }
        let mut found = Found::Nothing;
        for &runtime in self.at.iter().take(self.count) {
            if living(runtime) {
                if found != Found::Nothing {
                    return Found::Several;
                }
                found = Found::One(runtime);
            }
        }
        found
    }
}

/// Find a unique saved runtime ID whose portable check (`lockstep::mix(saved) as u32 | 1`) equals `check` and whose
/// object is `living` here. This table never forgets, and a late joiner's was made from a newer save: a dead object with
/// the same check would make two of one on one PC only. The living objects are the same on every PC in step.
/// Fails closed (`Found::Nothing` / `Found::Several`) unless exactly one such entry matches.
pub(crate) fn find_by_portable_check(check: u32, living: impl Fn(u64) -> bool) -> Found {
    if check == 0 {
        return Found::Nothing;
    }
    let Some(table) = TABLE.get() else {
        return Found::Nothing;
    };
    let is_it = |saved: u64| saved != 0 && (x4::lockstep::mix(saved) as u32 | 1) == check;
    let sealed = if SEALED.load(Ordering::SeqCst) != 0 {
        STATE.rev_lock.with_shared(|| {
            if !valid() {
                return None;
            }
            let n = REV_N.get() as usize;
            let rev = STATE.rev.get()?;
            Some(rev.with(|all| {
                let mut met = Matches::new();
                for entry in all.iter().take(n).filter(|entry| is_it(entry.saved)) {
                    met.note(entry.runtime);
                }
                met
            }))
        })
    } else {
        None
    };
    let met = sealed.unwrap_or_else(|| {
        STATE.lock.with_shared(|| {
            let mut met = Matches::new();
            for i in 0..CAPACITY {
                let entry = table.at(i);
                if entry.runtime != 0 && is_it(entry.saved) {
                    met.note(entry.runtime);
                }
            }
            met
        })
    });
    met.one_living(living)
}

#[cfg(test)]
mod tests {
    use super::{Found, MATCHES, Matches};

    #[test]
    fn only_a_living_object_counts_and_two_living_ones_are_several() {
        let mut met = Matches::new();
        assert_eq!(met.one_living(|_| true), Found::Nothing);
        met.note(0x3056);
        met.note(0x3056);
        assert_eq!(met.one_living(|_| true), Found::One(0x3056));
        assert_eq!(met.one_living(|_| false), Found::Nothing);
        met.note(0x4056);
        assert_eq!(met.one_living(|_| true), Found::Several);
        assert_eq!(met.one_living(|runtime| runtime == 0x4056), Found::One(0x4056));
    }

    #[test]
    fn more_than_are_kept_is_several() {
        let mut met = Matches::new();
        for i in 1..=MATCHES as u64 {
            met.note(i);
        }
        assert_eq!(met.one_living(|runtime| runtime == 3), Found::One(3));
        met.note(99);
        assert_eq!(met.one_living(|runtime| runtime == 3), Found::Several);
    }
}

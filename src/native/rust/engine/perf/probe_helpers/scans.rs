//! The scans under way: each has an event of X4's that waits for its answer. Whoever comes first works a scan
//! out, a job thread or the one who needs the answer; the event is written by the thread that handles events
//! alone.
use core::sync::atomic::{
    AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::{Address, float, os, thread};

use super::parts::{EVENT_PART, Parts};
use crate::determinism::threads::area_jobs::in_job_context;

/// No scan.
const FREE: u32 = 0;
/// One thread alone has it: the one that asks, or the one that takes it away.
const TAKEN: u32 = 1;
/// Its thread never came back: the place is used no more, for that thread may still write into it.
const LOST: u32 = 2;
/// Nobody has begun it.
const ASKED: u32 = 3;
/// Somebody works it out.
const BEGUN: u32 = 4;
/// The answer is there.
const DONE: u32 = 5;
/// Turns a waiting thread makes before it lets others have the processor.
const TURNS: u32 = 1000;
/// Milliseconds a thread waits for another one's scan (one takes about 8) before it works it out itself.
const PATIENCE_MS: u64 = if cfg!(test) { 50 } else { 2000 };

/// Microseconds since `started`, a reading of Windows' counter.
fn us_since(started: i64) -> u64 {
    let ticks = os::performance_counter().wrapping_sub(started).max(0) as u64;
    ticks.wrapping_mul(1_000_000) / os::performance_frequency().max(1) as u64
}

/// What the module counts.
pub(super) struct Counts {
    /// Scans asked for.
    pub(super) asked: AtomicU64,
    /// Regions too small to be looked at.
    pub(super) small: AtomicU64,
    /// Worked out by a job thread.
    pub(super) ahead: AtomicU64,
    /// Worked out by the thread that needed the answer.
    pub(super) here: AtomicU64,
    /// Times that thread waited for a job thread that was at it.
    pub(super) waited: AtomicU64,
    /// Microseconds of these waits together: what a step still stands for its scans.
    pub(super) wait_us: AtomicU64,
    /// Scans whose thread never came back, worked out once more: the same numbers, some seconds late.
    pub(super) lost: AtomicU64,
    /// Microseconds of all scans together.
    pub(super) work_us: AtomicU64,
    /// Asked with no place free: at once, as before.
    pub(super) full: AtomicU64,
    /// Broken off: the answer stays 0. More than 0: a bug.
    pub(super) failed: AtomicU64,
    /// Events X4 gave up before anybody read them.
    pub(super) dropped: AtomicU64,
    /// Answers compared with those of the asking thread.
    pub(super) compared: AtomicU64,
    /// Of these, the ones that were not the same. More than 0: a bug.
    pub(super) apart: AtomicU64,
}

impl Counts {
    /// All 0.
    const fn new() -> Self {
        Self {
            asked: AtomicU64::new(0),
            small: AtomicU64::new(0),
            ahead: AtomicU64::new(0),
            here: AtomicU64::new(0),
            waited: AtomicU64::new(0),
            wait_us: AtomicU64::new(0),
            lost: AtomicU64::new(0),
            work_us: AtomicU64::new(0),
            full: AtomicU64::new(0),
            failed: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            compared: AtomicU64::new(0),
            apart: AtomicU64::new(0),
        }
    }
}

/// One scan.
struct Scan {
    /// FREE, TAKEN, LOST, ASKED, BEGUN or DONE.
    state: AtomicU32,
    /// X4's event, which lives as long as the scan has a place here (the event's end takes it away).
    event: AtomicUsize,
    /// X4's scan object, which X4 never gives back.
    scan: AtomicUsize,
    /// The dice of the request.
    key: AtomicU64,
    /// How the asking thread rounds.
    rounding: AtomicU32,
    /// How large the region is (a float's bits).
    volume: AtomicU32,
    /// The asking thread's own answer, when both are compared (a float's bits).
    before: AtomicU32,
    /// The answer (a float's bits).
    answer: AtomicU32,
}

impl Scan {
    /// A free place.
    const fn free() -> Self {
        Self {
            state: AtomicU32::new(FREE),
            event: AtomicUsize::new(0),
            scan: AtomicUsize::new(0),
            key: AtomicU64::new(0),
            rounding: AtomicU32::new(0),
            volume: AtomicU32::new(0),
            before: AtomicU32::new(0),
            answer: AtomicU32::new(0),
        }
    }

    /// From one state to the next; false: it was not in `from`.
    fn step(&self, from: u32, to: u32) -> bool {
        self.state.compare_exchange(from, to, AcqRel, Acquire).is_ok()
    }

    /// The scan itself, on this thread (its X4 block is `tls`), as the asking thread would have worked it
    /// out.
    fn work_out(&self, parts: &Parts, tls: Address) -> Option<u32> {
        let own = float::mxcsr();
        let scan = Address::new(self.scan.load(Relaxed));
        let volume = f32::from_bits(self.volume.load(Relaxed));
        let mut part = None;
        in_job_context(tls, self.key.load(Relaxed), || {
            float::set_mxcsr(self.rounding.load(Relaxed));
            part = Some(parts.part(scan, volume).to_bits());
        });
        float::set_mxcsr(own);
        part
    }
}

/// What became of a request.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Asked {
    /// The scan has this place, for a job thread.
    Place(usize),
    /// There is nothing to work out.
    Nothing,
    /// No place is free: nothing is done.
    Full,
}

/// How a thread got hold of a scan.
#[derive(Debug, PartialEq, Eq)]
enum Taken {
    /// Finished, or never begun.
    Done,
    /// Its thread did not come back.
    Lost,
    /// Not at all: another thread has just taken it away.
    Gone,
}

/// Room for `N` scans.
pub(super) struct Scans<const N: usize> {
    /// The scans.
    places: [Scan; N],
    /// How many places are not free.
    under_way: AtomicU32,
    /// See `Counts`.
    pub(super) counts: Counts,
}

impl<const N: usize> Scans<N> {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self { places: [const { Scan::free() }; N], under_way: AtomicU32::new(0), counts: Counts::new() }
    }

    /// The asking thread, in a job's context: the event of `scan` goes into X4's queue where it always did,
    /// its answer follows.
    pub(super) fn ask(&self, parts: &Parts, scan: Address, key: u64, compare: bool) -> Asked {
        let Some(i) = (0..N).find(|&i| self.places[i].step(FREE, TAKEN)) else {
            self.counts.full.fetch_add(1, Relaxed);
            return Asked::Full;
        };
        self.under_way.fetch_add(1, AcqRel);
        self.counts.asked.fetch_add(1, Relaxed);
        let Some(volume) = parts.volume(scan) else {
            self.counts.small.fetch_add(1, Relaxed);
            self.give_back(i);
            return Asked::Nothing;
        };
        let place = &self.places[i];
        place.scan.store(scan.value(), Relaxed);
        place.key.store(key, Relaxed);
        place.rounding.store(float::mxcsr(), Relaxed);
        place.volume.store(volume.to_bits(), Relaxed);
        if compare {
            place.before.store(parts.part(scan, volume).to_bits(), Relaxed);
        }
        let event = parts.event(scan);
        place.event.store(event.value(), Relaxed);
        if event.is_null() {
            self.give_back(i);
        } else {
            place.state.store(ASKED, Release); // before the post: it ends the event when the probe is gone
        }
        parts.post(scan, event);
        if event.is_null() { Asked::Nothing } else { Asked::Place(i) }
    }

    /// Place `i` is free again.
    fn give_back(&self, i: usize) {
        self.places[i].event.store(0, Relaxed);
        self.places[i].state.store(FREE, Release);
        self.under_way.fetch_sub(1, AcqRel);
    }

    /// Work place `i` out unless somebody has begun it.
    fn begin(&self, parts: &Parts, i: usize, tls: Address, counter: &AtomicU64) {
        let Some(place) = self.places.get(i) else { return };
        if !place.step(ASKED, BEGUN) {
            return;
        }
        let started = os::performance_counter();
        let answer = place.work_out(parts, tls);
        self.counts.work_us.fetch_add(us_since(started), Relaxed);
        if answer.is_none() {
            self.counts.failed.fetch_add(1, Relaxed);
        }
        place.answer.store(answer.unwrap_or(0), Relaxed);
        counter.fetch_add(1, Relaxed);
        place.step(BEGUN, DONE); // or it is LOST, and the number goes nowhere
    }

    /// A job thread comes to place `i`.
    pub(super) fn ahead(&self, parts: &Parts, i: usize, tls: Address) {
        self.begin(parts, i, tls, &self.counts.ahead);
    }

    /// Wait while place `i` is in `state`, but not for ever; whether it was.
    fn wait(&self, i: usize, state: u32) -> bool {
        let started = os::performance_counter();
        let most = (os::performance_frequency().max(1) as u64).saturating_mul(PATIENCE_MS) / 1000;
        let mut turns = 0u32;
        while self.places[i].state.load(Acquire) == state {
            turns = turns.saturating_add(1);
            if turns < TURNS {
                thread::yield_processor();
                continue;
            }
            if os::performance_counter().wrapping_sub(started).max(0) as u64 > most {
                break;
            }
            thread::sleep(0);
        }
        turns != 0
    }

    /// The begun or finished scan of place `i` is this thread's alone.
    fn take(&self, i: usize) -> Taken {
        let started = os::performance_counter();
        if self.wait(i, BEGUN) {
            self.counts.waited.fetch_add(1, Relaxed);
            self.counts.wait_us.fetch_add(us_since(started), Relaxed);
        }
        if self.places[i].step(BEGUN, LOST) {
            self.counts.lost.fetch_add(1, Relaxed);
            return Taken::Lost;
        }
        if self.places[i].step(DONE, TAKEN) {
            return Taken::Done;
        }
        self.wait(i, TAKEN);
        Taken::Gone
    }

    /// The event of place `i` needs it no more; a place that is LOST stays so.
    fn let_go(&self, i: usize, taken: &Taken) {
        if *taken == Taken::Lost {
            self.places[i].event.store(0, Relaxed);
            self.under_way.fetch_sub(1, AcqRel);
        } else {
            self.give_back(i);
        }
    }

    /// The place of `event`.
    fn find(&self, event: Address) -> Option<usize> {
        if self.under_way.load(Acquire) == 0 || event.is_null() {
            return None;
        }
        (0..N).find(|&i| {
            let place = &self.places[i];
            place.state.load(Acquire) >= ASKED && place.event.load(Relaxed) == event.value()
        })
    }

    /// Place `i` gets its answer, and its event the number.
    fn finish(&self, parts: &Parts, i: usize, tls: Address, compare: bool) {
        self.begin(parts, i, tls, &self.counts.here);
        let place = &self.places[i];
        let taken = self.take(i);
        let mut answer = match taken {
            Taken::Gone => return,
            Taken::Done => place.answer.load(Relaxed),
            Taken::Lost => place.work_out(parts, tls).unwrap_or(0),
        };
        if compare {
            let before = place.before.load(Relaxed);
            self.counts.compared.fetch_add(1, Relaxed);
            self.counts.apart.fetch_add(u64::from(before != answer), Relaxed);
            answer = before;
        }
        Address::new(place.event.load(Relaxed)).offset(EVENT_PART).store_plain(answer);
        self.let_go(i, &taken);
    }

    /// Somebody is about to read `event`.
    pub(super) fn read(&self, parts: &Parts, event: Address, tls: Address, compare: bool) {
        if let Some(i) = self.find(event) {
            self.finish(parts, i, tls, compare);
        }
    }

    /// `event` ends.
    pub(super) fn end(&self, event: Address) {
        let Some(i) = self.find(event) else { return };
        let taken = if self.places[i].step(ASKED, TAKEN) { Taken::Done } else { self.take(i) };
        if taken != Taken::Gone {
            self.counts.dropped.fetch_add(1, Relaxed);
            self.let_go(i, &taken);
        }
    }

    /// Every event gets its number.
    pub(super) fn finish_all(&self, parts: &Parts, tls: Address, compare: bool) {
        if self.under_way.load(Acquire) == 0 {
            return;
        }
        for i in 0..N {
            if self.places[i].state.load(Acquire) >= ASKED {
                self.finish(parts, i, tls, compare);
            }
        }
    }

    /// Scans that have no answer in their event yet.
    pub(super) fn under_way(&self) -> u32 {
        self.under_way.load(Relaxed)
    }
}

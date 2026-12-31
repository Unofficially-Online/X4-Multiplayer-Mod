//! The buffers of X4's cameras that draw the world for reflections, taken and given back under X4's own lock.
//!
//! X4 keeps such buffers in a pool. Its environment probes take theirs under the pool's lock (0xf4f170); the player's
//! two cameras take and give back without it, on the step's thread. With X4's option for these pictures at none, X4's
//! main thread throws away all buffers nobody uses, once behind each new one, under the same lock (0xf4f660). It counts
//! those in use first: a camera that takes or gives back in just that moment is left with a buffer that is gone, and X4
//! ends at the camera's next picture (one X4, step 36 of its second game). X4 alone has two such cameras a game; we
//! have two for every player.
//!
//! Here X4's two functions wait for the lock its probes take. A cure, so no switch: in from before the load, where the
//! cameras are made, to the session's end. Nothing of the simulation is read or written.
//! `PERF_ENGINE`: `envb_state` (1 in, 2 refused), `envb_took` / `envb_gave` / `envb_none` (buffers taken, given back,
//! asked for in vain: X4 has 16 of the cameras' size), `envb_met` (the main thread was in the pool), `envb_wait_ns`,
//! `envb_gave_up` (went in without the lock behind `PATIENCE_NS`: must stay 0).
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, image, os, thread};

/// The pool, the size: a buffer, or none.
type Take = extern "C" fn(usize, u32) -> usize;
/// The pool, the buffer, its size.
type Give = extern "C" fn(usize, usize, u32);
/// A jump to ours and a trampoline for each.
type Page = CodePage<4096>;
/// Room for each.
const STRIDE: u32 = 64;
/// The trampoline's place in it.
const BACK: u32 = 32;
/// The pool's lock.
const LOCK: usize = 0x48;
/// X4 draws a probe's picture under the lock: some milliseconds. Two seconds are a deadlock.
const PATIENCE_NS: u64 = 2_000_000_000;

/// `mov [rsp+8], rbx`: one whole instruction, so no thread stands inside our jump.
const TAKE_HEAD: &[u8] = &[0x48, 0x89, 0x5c, 0x24, 0x08];
/// `mov [rsp+0x18], r8d`.
const GIVE_HEAD: &[u8] = &[0x44, 0x89, 0x44, 0x24, 0x18];
/// X4's two functions.
static ENTRIES: [facts::Site; 2] = [entry(0xf4_ffd0, TAKE_HEAD), entry(0xf5_02d0, GIVE_HEAD)];

/// A function's fact.
const fn entry(rva: u32, head: &'static [u8]) -> facts::Site {
    facts::Site::new(rva, head, None, 0, SiteKind::Entry, 0)
}

/// Our jumps in X4's code.
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// The page, made once a game.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// 0 not tried, 1 ours, 2 refused.
static STATE: AtomicU32 = AtomicU32::new(0);
/// Buffers taken, given back, asked for in vain.
static MOVED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Another thread was in the pool; how long we waited for it; went in without the lock.
static MET: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// `run` with the pool's lock, for which it waits `patience` ns at most.
fn locked<R>(lock: X4Lock, patience: u64, met: &[AtomicU64; 3], run: impl FnOnce() -> R) -> R {
    let mut held = lock.try_enter();
    if !held {
        let start = os::now_ns();
        let mut waited = 0;
        while !held && waited < patience {
            thread::yield_processor();
            held = lock.try_enter();
            waited = os::now_ns().saturating_sub(start);
        }
        for (count, more) in met.iter().zip([1, waited, u64::from(!held)]) {
            count.fetch_add(more, Relaxed);
        }
    }
    let answer = run();
    if held {
        lock.leave();
    }
    answer
}

/// X4's own function `i`.
fn original(i: usize) -> Option<Address> {
    PAGE.get().and_then(|page| page.address_at(i as u32 * STRIDE + BACK))
}

/// A buffer of `size` out of `pool`.
extern "C" fn take(pool: usize, size: u32) -> usize {
    let Some(x4) = original(0).and_then(|at| at.as_c_fn::<Take>()) else { return 0 };
    let lock = X4Lock::at(Address::new(pool).offset(LOCK));
    let buffer = locked(lock, PATIENCE_NS, &MET, || x4(pool, size));
    MOVED[if buffer == 0 { 2 } else { 0 }].fetch_add(1, Relaxed);
    buffer
}

/// `buffer` back into `pool`.
extern "C" fn give(pool: usize, buffer: usize, size: u32) {
    let Some(x4) = original(1).and_then(|at| at.as_c_fn::<Give>()) else { return };
    let lock = X4Lock::at(Address::new(pool).offset(LOCK));
    locked(lock, PATIENCE_NS, &MET, || x4(pool, buffer, size));
    MOVED[1].fetch_add(1, Relaxed);
}

/// The jumps from X4's entries to the page: both reach it.
fn aim(page: Page) -> bool {
    SITES.iter().zip(&ENTRIES).zip(0u32..).all(|((site, entry), i)| {
        site.aim_entry(entry, c"env_pool", page.address_at(i * STRIDE));
        site.aimed()
    })
}

/// The page with a jump to ours and a trampoline for each.
fn prepare() -> Option<Page> {
    if !ENTRIES.iter().all(|entry| image::mapped(entry.rva)) {
        return None;
    }
    let page = Page::near(&x4::data::camera::proposed::function::RENDER, aim)?;
    let ours = [Code::of::<Take>(take), Code::of::<Give>(give)];
    let written = page.write(|writer| {
        ours.into_iter().zip(&ENTRIES).zip(0u32..).all(|((code, entry), i)| {
            let head = entry.original();
            writer.jump(i * STRIDE, code)
                && writer.trampoline(i * STRIDE + BACK, head, image::address(entry.rva).offset(head.len()))
        })
    });
    written.then_some(page)
}

/// Both ours, or both X4's again; false: one was somebody else's (or missing), the other is done.
fn swap(on: bool) -> bool {
    let Some(frozen) = patch::freeze() else { return false };
    let ok = SITES.iter().fold(true, |ok, site| {
        let done = if on { site.installed() || site.install() } else { !site.installed() || site.restore() };
        done && ok
    });
    frozen.thaw();
    ok
}

/// Before the load (UI thread), which makes the cameras.
pub(crate) fn arm() {
    if STATE.load(Relaxed) != 0 {
        return;
    }
    let page = PAGE.get().or_else(prepare);
    PAGE.set(page);
    let all = page.is_some() && swap(true);
    if !all {
        swap(false); // the one that was taken
    }
    STATE.store(if all { 1 } else { 2 }, Release);
}

/// C's `x4envb_arm` (ui_replay/install.h `uirep_arm`).
mod c_shell {
    x4::c_api_function! { [] x4envb arm() = super::arm() }
}

/// X4's heads back (the gate's stop).
pub(crate) fn restore() -> bool {
    STATE.swap(0, Relaxed) != 1 || swap(false)
}

/// Fields of the `PERF_ENGINE` row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("envb_state", STATE.load(Acquire));
    for (name, n) in ["envb_took", "envb_gave", "envb_none"].into_iter().zip(&MOVED) {
        row.u64(name, n.load(Relaxed));
    }
    for (name, n) in ["envb_met", "envb_wait_ns", "envb_gave_up"].into_iter().zip(&MET) {
        row.u64(name, n.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::sync::Barrier;

    use super::*;

    /// A lock of X4's kind, 40 bytes.
    struct Section([AtomicU64; 5]);

    impl Section {
        fn lock(&self) -> X4Lock {
            X4Lock::at(Address::new(self.0.as_ptr() as usize))
        }
    }

    /// `patience` ns before the lock another thread holds until `after` says so; what was counted.
    fn beside(patience: u64, lets_go: bool) -> [u64; 3] {
        let section = Section([const { AtomicU64::new(0) }; 5]);
        section.lock().initialize();
        let met = [const { AtomicU64::new(0) }; 3];
        let (held, done) = (Barrier::new(2), Barrier::new(2));
        std::thread::scope(|scope| {
            scope.spawn(|| {
                section.lock().enter();
                held.wait();
                if lets_go {
                    std::thread::sleep(core::time::Duration::from_millis(5));
                    section.lock().leave();
                    done.wait();
                } else {
                    done.wait();
                    section.lock().leave();
                }
            });
            held.wait();
            assert_eq!(locked(section.lock(), patience, &met, || 7), 7);
            done.wait();
        });
        met.map(|n| n.load(Relaxed))
    }

    /// Nobody in the pool: nothing is waited for, and the lock is free behind it, also inside itself.
    #[test]
    fn a_free_pool_is_entered_at_once() {
        let section = Section([const { AtomicU64::new(0) }; 5]);
        section.lock().initialize();
        let met = [const { AtomicU64::new(0) }; 3];
        // X4's probes ask for a buffer inside the lock
        section.lock().enter();
        assert_eq!(locked(section.lock(), 0, &met, || 7), 7);
        section.lock().leave();
        assert_eq!(met.map(|n| n.load(Relaxed)), [0; 3]);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                assert!(section.lock().try_enter());
                section.lock().leave();
            });
        });
    }

    /// The main thread in the pool is waited for; one that never leaves it is not waited for without end.
    #[test]
    fn a_thread_in_the_pool_is_waited_for() {
        let [met, waited, gave_up] = beside(PATIENCE_NS, true);
        assert_eq!((met, waited > 0, gave_up), (1, true, 0));
        let [met, waited, gave_up] = beside(1_000_000, false);
        assert_eq!((met, waited >= 1_000_000, gave_up), (1, true, 1));
    }

    /// One instruction each, whole in one write of 16 bytes.
    #[test]
    fn a_door_is_one_instruction() {
        for site in &ENTRIES {
            assert_eq!((site.rva % 16, site.original().len()), (0, 5));
        }
    }
}

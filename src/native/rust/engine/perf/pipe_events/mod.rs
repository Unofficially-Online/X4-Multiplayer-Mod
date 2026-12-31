//! X4MP_PIPE_EVENTS: X4's event schedule and listener lists made safe for helper threads. X4 keeps both in plain
//! process-wide structures without a lock. Threads of ours that run X4 code are "scopes": a participant of a
//! parallel section (the main thread waits at its end) or a lane helper (it runs while the main thread
//! simulates). Everything a scope posts, cancels, adds, removes or releases goes into the scope's own queue; the
//! main thread applies the queues at one fixed point, in the order of (item, sequence), after looking every
//! source and listener up again by its runtime ID. Destructors run at once under the one event lock and with the
//! MoveWorker's thread identity, since X4's own destructors skip the unregistering on any other thread.
//! 0 off (nothing patched), 1 verify (record; X4's calls run, locked), 2 on, 3 on + the freed-source sweep.
//! `X4MP_PIPE_EVENTS_DRIVE=1` (proof): every call of the main thread goes through the entry format one by one;
//! `=2`: `drive_open` / `drive_close` around the serial walk defer the main thread's calls to its end.
//! `X4MP_PIPE_EVENTS_CLIENT=k`: only client k uses the queues (two clients in sync = the queues change nothing).
//! `X4MP_PIPE_EVENTS_ASSERT=1` reports every direct call from a wrong thread (`wrong_thread`).
mod apply;
mod queue;
mod schedule;
mod sites;
mod ui_delivery;
mod wrong_thread;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::c::Opaque;
use x4::sync::{Lock, X4Lock};
use x4::{Address, Row, gate, guard, os};

use crate::determinism::attention::view_points;
use crate::determinism::physics::zone_pending;
use crate::perf::{ab, switches, walk_root};
use crate::presentation::ui::replay::ui_replay::ui_thread;

pub(crate) use sites::{as_move_worker, flush};
pub use sites::{image_test, overlaps, unpatch_copy};
#[allow(unused_imports)] // the HUD lane's join
pub(crate) use ui_delivery::on_ui_delivery;
#[allow(unused_imports)] // for the lanes that touch X4 beside a step
pub(crate) use wrong_thread::assert_main;

/// The main switch.
const SWITCH: &CStr = c"X4MP_PIPE_EVENTS";
/// The proof drive.
const DRIVE: &CStr = c"X4MP_PIPE_EVENTS_DRIVE";
/// The wrong-thread report.
const ASSERT: &CStr = c"X4MP_PIPE_EVENTS_ASSERT";
/// The one client whose queues are on (a test; unset: all).
const CLIENT: &CStr = c"X4MP_PIPE_EVENTS_CLIENT";
/// Not read yet.
const UNREAD: u32 = u32::MAX;
/// The configured mode, drive, report and client (digits), read once.
static SETTINGS: [AtomicU32; 4] = [const { AtomicU32::new(UNREAD) }; 4];
/// The sites are ours (installed once, after the first step).
static ARMED: AtomicBool = AtomicBool::new(false);
/// The install was tried.
static TRIED: AtomicBool = AtomicBool::new(false);
/// Proof drive 2 has the walk.
static DRIVEN: AtomicBool = AtomicBool::new(false);
/// The MoveWorker's thread ID, taken at each step's start (X4's frame thread runs that).
static MAIN: AtomicU32 = AtomicU32::new(0);
/// Installs refused.
static REFUSED: AtomicU64 = AtomicU64::new(0);

/// `ACTIVE` bit: a parallel section is open.
const SECTION: u32 = 1;
/// `ACTIVE` bit of the first lane.
const FIRST_LANE: u32 = 1 << 1;
/// `ACTIVE` bit: another module's helper job (picture pool, old UI guard) wants the lock.
const OTHERS: u32 = 1 << 8;
/// Who runs beside the main thread now. Zero: every hook goes straight to X4.
static ACTIVE: AtomicU32 = AtomicU32::new(0);
/// X4's path pass runs beside the main thread: X4's pending commands wait for its end (`pass_out`).
static PASS_OUT: AtomicBool = AtomicBool::new(false);
/// Passes let out, flushes of the main thread held meanwhile, passes still out at the next step's start.
static PASS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// CRITICAL_SECTION.OwningThread.
const OWNING_THREAD: usize = 0x10;
/// The one recursive event lock.
static LOCK: Lock = Lock::new();

/// A helper that overlaps the main thread's step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)] // lanes named in the plan; each has its own customer
pub(crate) enum Lane {
    /// X4's UI move.
    Hud,
    /// Our own checks.
    Checks,
    /// Free.
    Spare,
}

impl Lane {
    /// All lanes, in slot order.
    #[cfg(test)]
    const ALL: [Self; 3] = [Self::Hud, Self::Checks, Self::Spare];

    /// Its bit in `ACTIVE`.
    const fn bit(self) -> u32 {
        FIRST_LANE << self as u32
    }

    /// Its queue.
    const fn slot(self) -> usize {
        queue::PARTICIPANTS + self as usize
    }
}

/// One digit of the environment (anything else: 0), at most `most`.
fn parse(len: u32, first: u8, most: u8) -> u32 {
    if len == 1 && (b'1'..=b'0' + most).contains(&first) { u32::from(first - b'0') } else { 0 }
}

/// The digit of setting `i`, read once.
fn setting(i: usize, name: &CStr, most: u8) -> u32 {
    let value = SETTINGS[i].load(Relaxed);
    if value != UNREAD {
        return value;
    }
    let mut text = [0u8; 4];
    let parsed = parse(switches::setting(name, &mut text), text[0], most);
    SETTINGS[i].store(parsed, Relaxed);
    parsed
}

/// 0 off, 1 verify, 2 on, 3 on + sweep.
pub(crate) fn mode() -> u32 {
    let client = setting(3, CLIENT, 8);
    if client != 0 && client != view_points::local_slot_now().max(1) { 0 } else { setting(0, SWITCH, 3) }
}

/// 0 off, 1 call by call, 2 the serial walk deferred.
pub(crate) fn drive() -> u32 {
    if mode() >= 2 { setting(1, DRIVE, 2) } else { 0 }
}

/// The wrong-thread report is wanted.
fn asserting() -> bool {
    setting(2, ASSERT, 1) != 0
}

/// Any part of this module is configured.
pub(crate) fn requested() -> bool {
    setting(0, SWITCH, 3) != 0 || asserting()
}

/// The sites are ours: other modules must not install on these entries and use `lock()` instead of their own.
pub(crate) fn owns() -> bool {
    ARMED.load(Acquire)
}

/// Install the sites once a step has run (main thread, nothing of ours in flight). True when they are ours.
pub(crate) fn ensure() -> bool {
    if ARMED.load(Acquire) {
        return true;
    }
    if !requested() || gate::tick() == 0 || TRIED.swap(true, AcqRel) {
        return false;
    }
    LOCK.init();
    if sites::install() {
        ARMED.store(true, Release);
        return true;
    }
    REFUSED.fetch_add(1, Relaxed);
    false
}

/// The queues are asked for and the install was refused, or a call of a section left the walk's order.
pub(crate) fn refused() -> bool {
    mode() >= 2 && (REFUSED.load(Relaxed) != 0 && !ARMED.load(Acquire) || queue::strayed())
}

/// The queues may be used in this step.
fn ready() -> bool {
    mode() != 0 && ab::on(ab::Change::PipeEvents) && ensure()
}

/// The start of a gated step, on X4's frame thread; the MoveWorker waits.
pub(crate) fn step_begin(tick: u64) {
    MAIN.store(ui_thread::move_thread(), Relaxed);
    if PASS_OUT.load(Acquire) {
        // The join ended in a fault. X4's commands must not wait for ever.
        PASS[2].fetch_add(1, Relaxed);
        pass_out(false);
    }
    if !requested() || !ensure() {
        return;
    }
    if drive() == 2 && !DRIVEN.load(Relaxed) {
        DRIVEN.store(walk_root::set_walker(Some(drive_walk)), Relaxed);
    }
    if mode() == 3 {
        schedule::sweep();
    }
    if (mode() == 1 || mode() == 3) && tick.is_multiple_of(60) {
        schedule::audit();
    }
}

/// Every site back (the gate's stop; no scope is open). False when one stayed.
pub(crate) fn restore() -> bool {
    ACTIVE.store(0, Release);
    PASS_OUT.store(false, Release);
    if !sites::restore() {
        return false;
    }
    ARMED.store(false, Release);
    TRIED.store(false, Release);
    DRIVEN.store(false, Relaxed);
    queue::forget_strayed();
    true
}

/// Main thread: X4's path pass is let out beside the frame (`true`, before its first thread starts), or its results are
/// all in place (`false`, after the join has put its own commands in order). Its threads hand commands to X4's queue as
/// they come, and every post of the main thread empties that queue: how many of them it finds would be a race. So the
/// main thread's flushes are held while the pass is out. The queue is emptied here before it and after it: at two fixed
/// places, whatever this PC's menus post in between. An event the main thread posts meanwhile goes in at once, in
/// front of the pass's. False: the flush is not ours (nothing is held); do not let the pass out.
pub(crate) fn pass_out(on: bool) -> bool {
    if !zone_pending::flush_is_ours() {
        PASS_OUT.store(false, Release);
        return false;
    }
    if on {
        if !PASS_OUT.load(Acquire) {
            sites::flush_now();
            PASS_OUT.store(true, Release);
            PASS[0].fetch_add(1, Relaxed);
        }
    } else if PASS_OUT.swap(false, AcqRel) {
        sites::flush_now();
    }
    true
}

/// A flush of X4's command queue waits for the path pass: only the main thread's, others have their own rules.
fn pass_holds() -> bool {
    let held = PASS_OUT.load(Acquire) && on_main();
    if held {
        PASS[1].fetch_add(1, Relaxed);
    }
    held
}

/// The one event lock, for a lane's own serialized X4 calls inside a scope (recursive; take no second lock in it).
/// Initialized once `section_open` or `arm` answered true.
#[allow(dead_code)] // the movement lane's sites use it
pub(crate) fn lock() -> &'static Lock {
    &LOCK
}

/// This thread is inside the event lock (only the owner can read its own number there).
#[allow(dead_code)] // the movement lane's order wait
pub(crate) fn lock_held() -> bool {
    let lock = Address::new(core::ptr::from_ref(&LOCK) as usize);
    lock.offset(OWNING_THREAD).load_plain::<usize>() == os::thread_id() as usize
}

/// Someone runs beside the main thread.
fn contended() -> bool {
    ACTIVE.load(Acquire) != 0
}

/// `body` under the event lock while anybody runs beside the main thread, else plain.
pub(crate) fn locked<T: Copy + Default>(body: impl FnOnce() -> T) -> T {
    if contended() { LOCK.with(body) } else { body() }
}

/// `wait` (for a helper to end) without the event lock, however often this thread holds it: a post on the main thread
/// may need the helper's end while its wrapper holds the lock, and the helper may need the lock to get there.
pub(crate) fn unlocked(wait: impl FnOnce()) {
    without(&LOCK, wait);
}

/// `wait` with `lock` left as often as this thread holds it, and entered as often afterwards, also when `wait` runs work
/// of its own (a menu move nobody had begun) and that ends in a fault: the wrappers around it leave the lock again.
fn without(lock: &'static Lock, wait: impl FnOnce()) {
    let lock = X4Lock::at(Address::new(core::ptr::from_ref(lock) as usize));
    let mut held = 0;
    while lock.leave_if_owned() {
        held += 1;
    }
    if held == 0 {
        return wait();
    }
    guard::finally(wait, || {
        for _ in 0..held {
            lock.enter();
        }
    });
}

/// Another module's helper job is in flight (its posts take the lock and are not queued).
pub(crate) fn others(on: bool) {
    if on {
        ACTIVE.fetch_or(OTHERS, AcqRel);
    } else {
        ACTIVE.fetch_and(!OTHERS, AcqRel);
    }
}

/// `body` as `events_lock::guarded` runs it: locked while a job is in flight; whether the lock was taken.
pub(crate) fn guarded<T: Copy + Default>(body: impl FnOnce() -> T) -> (T, bool) {
    let taken = contended();
    (locked(body), taken)
}

/// Main thread, before the first job of a parallel section is queued. False: stay serial.
#[allow(dead_code)] // the movement lane's walk
pub(crate) fn section_open() -> bool {
    if !ready() || ACTIVE.load(Acquire) & SECTION != 0 || queue::mine().is_some() {
        return false;
    }
    // X4 empties its command queue at the first post of a walk; do it before anybody runs beside us.
    sites::flush_now();
    queue::open_section();
    ACTIVE.fetch_or(SECTION, AcqRel);
    true
}

/// A thread (the main thread too) that takes work of the open section.
#[allow(dead_code)] // the movement lane's walk
pub(crate) fn participant<R: Default>(body: impl FnOnce() -> R) -> R {
    if ACTIVE.load(Acquire) & SECTION == 0 || queue::mine().is_some() {
        return body();
    }
    let Some(slot) = queue::claim(os::thread_id()) else { return body() };
    queue::enter(slot);
    guard::finally(body, || {
        queue::leave();
        queue::release(slot);
    })
}

/// The participant starts work item `index`: its place in the serial walk. A thread takes rising indices.
#[allow(dead_code)] // the movement lane's walk
pub(crate) fn item(index: usize) {
    queue::item(index);
}

/// Main thread, after the last participant has left: merge the queues by (item, sequence) and apply them. `is_common`: every
/// PC has this section, so it goes into the digest two PCs compare (not that of a sector one PC moves alone).
#[allow(dead_code)] // the movement lane's walk
pub(crate) fn section_close(is_common: bool) {
    if ACTIVE.load(Acquire) & SECTION == 0 {
        return;
    }
    ACTIVE.fetch_and(!SECTION, AcqRel);
    let count = queue::merge(0..queue::PARTICIPANTS, is_common);
    apply::run(count, true);
    queue::clear(0..queue::PARTICIPANTS);
}

/// Main thread, before the lane's helper is woken. False: run the body serially.
#[allow(dead_code)] // the HUD lane's helper
pub(crate) fn arm(lane: Lane) -> bool {
    if !ready() {
        return false;
    }
    ACTIVE.fetch_or(lane.bit(), AcqRel);
    true
}

/// On the helper: `body` with the lane's queue. Without a matching `arm` it runs plain.
#[allow(dead_code)] // the HUD lane's helper
pub(crate) fn helper<R: Default>(lane: Lane, body: impl FnOnce() -> R) -> R {
    if ACTIVE.load(Acquire) & lane.bit() == 0 || queue::mine().is_some() {
        return body();
    }
    queue::enter(lane.slot());
    guard::finally(body, queue::leave)
}

/// What the calling thread has queued so far (a lane's helper; 0 on a thread that queues nothing).
pub(crate) fn waiting() -> usize {
    queue::waiting()
}

/// Main thread, at the fixed step where the finished helper is joined: apply the lane's queue in call order.
/// The number of entries.
#[allow(dead_code)] // the HUD lane's helper
pub(crate) fn apply(lane: Lane) -> usize {
    if ACTIVE.fetch_and(!lane.bit(), AcqRel) & lane.bit() == 0 {
        return 0;
    }
    let slot = lane.slot();
    let count = queue::merge(slot..slot + 1, false);
    apply::run(count, false);
    queue::clear(slot..slot + 1);
    count
}

/// Proof drive 2, main thread: the serial walk begins; its calls wait for `drive_close`.
fn drive_open() -> bool {
    if drive() != 2 || !section_open() {
        return false;
    }
    match queue::claim(os::thread_id()) {
        Some(slot) => {
            queue::enter(slot);
            true
        }
        None => {
            section_close(true);
            false
        }
    }
}

/// Proof drive 2, main thread: the serial walk is over.
fn drive_close() {
    if let Some(slot) = queue::mine() {
        queue::leave();
        queue::release(slot);
        section_close(true);
    }
}

/// Proof drive 2: X4's own serial walk as a section with one participant.
fn drive_walk(galaxy: Opaque, walk: walk_root::Move) {
    let deferred = drive_open();
    guard::finally(
        || walk(galaxy),
        || {
            if deferred {
                drive_close();
            }
        },
    );
}

/// The running digest of every merged section since the start: equal on both PCs = the same calls in one order.
#[allow(dead_code)] // the movement lane's two-game check
pub(crate) fn digest() -> u64 {
    queue::digest()
}

/// The UI lane's helper is out.
fn ui_out() -> bool {
    ACTIVE.load(Acquire) & Lane::Hud.bit() != 0
}

/// The caller is X4's MoveWorker, also while a lane has changed the gate's frame-thread word (whatever the switch is).
pub(crate) fn on_main() -> bool {
    match MAIN.load(Relaxed) {
        0 => ui_thread::on_move_thread(),
        main => main == os::thread_id(),
    }
}

/// The module's counters (PERF_ENGINE row).
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("pev_mode", mode());
    row.uint("pev_drive", drive());
    row.uint("pev_sites", sites::installed());
    row.u64("pev_refused", REFUSED.load(Relaxed));
    queue::fields(row);
    apply::fields(row);
    sites::fields(row);
    schedule::fields(row);
    for (name, count) in ["pev_pass_out", "pev_pass_held", "pev_pass_left"].iter().zip(&PASS) {
        row.u64(name, count.load(Relaxed));
    }
    ui_delivery::fields(row);
    if asserting() {
        wrong_thread::fields(row);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    /// One digit inside the range is a mode; everything else is off.
    #[test]
    fn settings_parse() {
        assert_eq!(parse(0, 0, 3), 0);
        assert_eq!(parse(1, b'0', 3), 0);
        assert_eq!(parse(1, b'3', 3), 3);
        assert_eq!(parse(1, b'4', 3), 0);
        assert_eq!(parse(2, b'2', 3), 0);
    }

    /// Another thread gets the lock during the wait, however deep the waiting thread holds it; afterwards it is held
    /// as deep as before. A lock nobody holds is not entered.
    #[test]
    fn a_wait_lets_go_of_the_lock() {
        static TEST: Lock = Lock::new();
        TEST.init();
        let held = || {
            let at = Address::new(core::ptr::from_ref(&TEST) as usize);
            at.offset(OWNING_THREAD).load_plain::<usize>() == os::thread_id() as usize
        };
        TEST.plain(|| {
            TEST.plain(|| {
                without(&TEST, || {
                    assert!(!held());
                    std::thread::spawn(|| TEST.plain(|| ())).join().expect("the helper ends");
                });
                assert!(held());
            });
            assert!(held());
        });
        assert!(!held());
        without(&TEST, || assert!(!held()));
        assert!(!held());
    }

    /// Section, lanes and the other modules' bit never overlap; each lane has its own queue behind the participants.
    #[test]
    fn bits_and_slots_are_disjoint() {
        let mut seen = SECTION | OTHERS;
        for lane in Lane::ALL {
            assert_eq!(seen & lane.bit(), 0);
            seen |= lane.bit();
            assert!(lane.slot() >= queue::PARTICIPANTS && lane.slot() < queue::SLOTS);
        }
    }
}

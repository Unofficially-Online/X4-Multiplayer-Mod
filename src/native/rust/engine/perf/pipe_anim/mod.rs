//! Station "ANIMATION" of the assembly line (`X4MP_PIPE_ANIM`, default `2`): X4's character animation (VBI slot 8, all
//! bodies: advance the motions, build the skeletons) leaves the MoveWorker and runs on the line's helper
//! (`pipe_line::line`) from the end of slot 10 on, beside the next step.
//! `1` = verify: X4's own update in its slot, our split of it compared, and the state it left compared again at the next
//! step's first door (a difference: something changed it without a door). `2` = on.
//!
//! What the simulation has of it: whether a motion still runs, its two times, the place of a bone (a body that its
//! animation moves), the body's own place; and it starts and stops motions. Each of these first asks X4's character
//! manager for the body (vtable slot 15, `character_play`'s entry): that is the DOOR. The first one in a step waits for the
//! update, so the simulation finds what X4's own order gives it, on every client, however late the helper is. The
//! drain of dead components is the last fence behind it.
//!
//! X4's update reads the global game time, which the next step moves: the step's time is taken in slot 8, the helper gets
//! the difference. The library calls nothing of X4's but the two update callbacks of the manager (read 23 Dec).
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::c::Opaque;
use x4::data::{character_base_class, timer_base};
use x4::hook::Code;
use x4::sync::X4Lock;
use x4::{Address, Row, gate, image, os, patch};

use super::pipe_line::line::{self, Why};
use super::step_parts::{self, Part};
use super::{ab, switches};
use crate::presentation::render::character_play;
use crate::presentation::ui::replay::ui_replay::ui_thread;

/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// X4's update in its slot, compared.
const VERIFY: u32 = 1;
/// The update on the line.
const ON: u32 = 2;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);

/// X4's SCharacterBaseClass::Move, slot 1 of the manager's vtable.
const MOVE: u32 = 0x129_f370;
/// Its entry in the vtable.
const ENTRY: u32 = character_base_class::global::VTABLE.rva + 8;
/// The animation library's update of every actor (its actor manager, seconds).
const UPDATE: u32 = 0x159_3020;
/// The library's root.
const LIBRARY: u32 = 0x325_6d80;
/// X4's lock around all of the library.
const LOCK: u32 = 0x31b_f958;
/// The game time every thread copies from; `timer_base`'s lock guards it.
const GAME_TIME: u32 = 0x6b6_0e38;
/// The root's actor manager.
const ACTORS: usize = 0x40;
/// The manager's time of the last update (double; -1 none).
const LAST: usize = 0xb8;
/// A word its update clears.
const CLEARED: usize = 0xc4;
/// An actor's list of running motions.
const MOTIONS: usize = 0x228;
/// A motion's elapsed time (float).
const ELAPSED: usize = 0x44;
/// A motion's flags: bit 12 over.
const FLAGS: usize = 0xc4;

/// X4's update of the manager.
type Move = extern "C" fn(Opaque);
/// The library's.
type Update = extern "C" fn(Opaque, f32);

/// 0 not tried, 1 the entry is ours, 2 it is not.
static STATE: AtomicU32 = AtomicU32::new(0);
/// The step whose update was handed over, or in verify the step whose state `SUM` is.
static STEP: AtomicU64 = AtomicU64::new(0);
/// Updates on the line.
static HANDED: AtomicU64 = AtomicU64::new(0);
/// Updates in their slot.
static HERE: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static HERE_NS: AtomicU64 = AtomicU64::new(0);
/// The door has been asked in this session: proof that the hook X4 calls (`character_play`'s C or Rust form) has it.
/// Without that proof the update stays in its slot.
static SEEN: AtomicBool = AtomicBool::new(false);
/// Steps without the door (`character_play` has not taken slot 15, or nobody has passed it yet).
static NO_DOOR: AtomicU64 = AtomicU64::new(0);
/// Verify: the state behind the update.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Verify: questions in the step that kept the state (the drawing), and of other threads: neither compares.
static SAME_STEP: AtomicU64 = AtomicU64::new(0);
/// See `SAME_STEP`.
static OTHERS: AtomicU64 = AtomicU64::new(0);
/// Verify: comparisons.
static CHECKS: AtomicU64 = AtomicU64::new(0);
/// Verify: differences (must stay 0).
static DIFFER: AtomicU64 = AtomicU64::new(0);

/// `X4MP_PIPE_ANIM`'s value: one digit, 1 or 2; anything else is off.
fn parse(length: u32, first: u8) -> u32 {
    match (length, first) {
        (1, b'1') => VERIFY,
        (1, b'2') => ON,
        _ => 0,
    }
}

/// The switch, read once.
fn mode() -> u32 {
    let known = MODE.load(Acquire);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 4];
    let read = parse(switches::setting(c"X4MP_PIPE_ANIM", &mut text), text[0]);
    MODE.store(read, Release);
    read
}

/// The station is asked for.
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// Our function as an address.
fn ours() -> Address {
    Code::of::<Move>(anim_move).address()
}

/// Frame thread, a step begins: the entry becomes ours at the session's first.
pub(crate) fn step_begin() {
    if !requested() || STATE.load(Relaxed) != 0 {
        return;
    }
    let known = [MOVE, ENTRY, UPDATE, LIBRARY, LOCK, GAME_TIME].into_iter().all(image::mapped);
    let taken = known && patch::swap_entry(image::address(ENTRY), image::address(MOVE), ours());
    STATE.store(if taken { 1 } else { 2 }, Relaxed);
}

/// X4's entry back; false when it is not ours any more.
pub(crate) fn restore() -> bool {
    STEP.store(0, Relaxed);
    SEEN.store(false, Relaxed);
    STATE.swap(0, Relaxed) != 1 || patch::swap_entry(image::address(ENTRY), ours(), image::address(MOVE))
}

/// The pointer at `at`.
fn follow(at: Address) -> Address {
    Address::new(at.load_plain::<usize>())
}

/// X4's lock around the library.
fn lock() -> X4Lock {
    X4Lock::at(image::address(LOCK))
}

/// The library's actor manager; NULL before the library starts.
fn actors() -> Address {
    let root = follow(image::address(LIBRARY));
    if root.is_null() { root } else { follow(root.offset(ACTORS)) }
}

/// The update itself: `argument` holds the seconds (a float's bits). Any thread, once a step.
fn part(argument: Address) {
    let seconds = f32::from_bits(argument.value() as u32);
    lock().with(|| {
        let actors = actors();
        if let (false, Some(update)) = (actors.is_null(), image::address(UPDATE).as_c_fn::<Update>()) {
            update(Opaque::of_value(actors.value()), seconds);
        }
    });
}

/// X4's rule for the time since the last update.
fn since(last: f64, now: f64) -> f32 {
    if last <= -0.9999 { 0.0 } else { (now - last) as f32 }
}

/// The game time as X4's update reads it.
fn game_time() -> f64 {
    X4Lock::at(image::address(timer_base::global::LOCK.rva))
        .with(|| image::address(GAME_TIME).load_plain::<f64>())
}

/// Slot 8 (MoveWorker).
extern "C" fn anim_move(object: Opaque) {
    let start = os::now_ns();
    let manager = Address::new(object.value());
    let door = character_play::lookup_ours() && SEEN.load(Relaxed);
    NO_DOOR.fetch_add(u64::from(!door), Relaxed);
    if mode() == ON && door && gate::active() && ab::on(ab::Change::PipeAnim) {
        line::join(Why::Next);
        let now = game_time();
        let seconds = lock().with(|| {
            let seconds = since(manager.offset(LAST).load_plain::<f64>(), now);
            manager.offset(LAST).store_plain(now);
            manager.offset(CLEARED).store_plain(0_u32);
            seconds
        });
        let argument = Address::new(seconds.to_bits() as usize);
        STEP.store(gate::tick(), Release);
        if line::hand(part, argument) {
            HANDED.fetch_add(1, Relaxed);
            step_parts::add(Part::Animation, os::now_ns().saturating_sub(start));
            return;
        }
        part(argument);
    } else {
        line::join(Why::Next);
        x4_move(object, manager, door);
    }
    let ns = os::now_ns().saturating_sub(start);
    HERE.fetch_add(1, Relaxed);
    HERE_NS.fetch_add(ns, Relaxed);
    step_parts::add(Part::Animation, ns);
}

/// X4's update; in verify with the time the split writes compared (the word it clears then counts the bodies: X4's own
/// callback) and the state kept for the next step's first door.
fn x4_move(object: Opaque, manager: Address, door: bool) {
    let Some(x4) = image::address(MOVE).as_c_fn::<Move>() else { return };
    if mode() != VERIFY || !gate::active() {
        return x4(object);
    }
    let now = game_time();
    x4(object);
    checked(manager.offset(LAST).load_plain::<f64>().to_bits() == now.to_bits());
    if door {
        SUM.store(sum(), Relaxed);
        STEP.store(gate::tick(), Release);
    }
}

/// One comparison.
fn checked(same: bool) {
    CHECKS.fetch_add(1, Relaxed);
    DIFFER.fetch_add(u64::from(!same), Relaxed);
}

/// Every running motion's elapsed time and flags, in no order (a body made meanwhile has none).
fn sum() -> u64 {
    lock().with(|| {
        let actors = actors();
        if actors.is_null() {
            return 0;
        }
        let mut all = 0_u64;
        for actor in list(actors) {
            let motions = follow(actor.offset(MOTIONS));
            if motions.is_null() {
                continue;
            }
            for motion in list(motions.offset(8)) {
                let elapsed = u64::from(motion.offset(ELAPSED).load_plain::<u32>());
                let flags = u64::from(motion.offset(FLAGS).load_plain::<u16>());
                all = all.wrapping_add(mixed(elapsed << 16 | flags));
            }
        }
        all
    })
}

/// The library's array at `at`: its first entry's address, then the count.
fn list(at: Address) -> impl Iterator<Item = Address> {
    let first = follow(at);
    let count = at.offset(8).load_plain::<u32>() as usize;
    (0..count).map(move |n| follow(first.offset(8 * n))).filter(|entry| !entry.is_null())
}

/// `word` spread over all bits (splitmix64's end).
fn mixed(word: u64) -> u64 {
    let word = (word ^ (word >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let word = (word ^ (word >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    word ^ (word >> 31)
}

/// Ahead of every question the character manager is asked for a body (its slot 15; any thread).
#[inline]
pub(crate) fn door() {
    if !SEEN.load(Relaxed) {
        SEEN.store(true, Relaxed);
    }
    if STEP.load(Acquire) != 0 {
        through();
    }
}

/// C's `x4panim_door` (core/gate/hud_thread.h): `character_play` and `render_foot` are built as C by default.
mod to_c {
    x4::c_api_function! {
        [] x4panim door() = super::door()
    }
}

/// `door` with an update handed over or a state kept. In the step that handed it over the drawing goes through: X4's
/// slot 10 shows the bodies as they are, a step old.
#[cold]
fn through() {
    if line::runs_here() {
        return; // the update asks for its own bodies, on the helper or on the thread that ran it at a door
    }
    let step = STEP.load(Acquire);
    let this_step = step == gate::tick();
    let done = || STEP.compare_exchange(step, 0, AcqRel, Relaxed).is_ok(); // a late thread never clears the next one
    if mode() == VERIFY {
        if this_step {
            SAME_STEP.fetch_add(1, Relaxed);
        } else if !ui_thread::on_move_thread() {
            OTHERS.fetch_add(1, Relaxed);
        } else if done() {
            checked(sum() == SUM.load(Relaxed));
        }
    } else if !this_step || line::out() {
        line::join(Why::Door);
        done();
    }
}

/// The `PERF_ENGINE` row's fields.
pub(crate) fn fields(row: &mut Row<'_>) {
    let counters = [
        ("panim_out", &HANDED),
        ("panim_here", &HERE),
        ("panim_here_ns", &HERE_NS),
        ("panim_no_door", &NO_DOOR),
        ("panim_same_step", &SAME_STEP),
        ("panim_others", &OTHERS),
        ("panim_checks", &CHECKS),
        ("panim_differ", &DIFFER),
    ];
    row.u64("panim", u64::from(mode()));
    row.u64("panim_state", u64::from(STATE.load(Relaxed)));
    for (name, counter) in counters {
        row.u64(name, counter.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One digit, 1 or 2.
    #[test]
    fn the_switch() {
        assert_eq!((parse(0, 0), parse(1, b'0'), parse(1, b'3'), parse(2, b'2')), (0, 0, 0, 0));
        assert_eq!((parse(1, b'1'), parse(1, b'2')), (VERIFY, ON));
    }

    /// X4's rule: no time passes at the first update; the seconds travel as a float's bits.
    #[test]
    fn the_seconds() {
        assert_eq!(since(-1.0, 100.0), 0.0);
        assert_eq!(since(100.0, 100.025), 0.025_f32);
        let there = Address::new(0.025_f32.to_bits() as usize);
        assert_eq!(f32::from_bits(there.value() as u32), 0.025);
    }

    /// The sum does not depend on the order and sees a single bit.
    #[test]
    fn the_sum() {
        let all = |words: &[u64]| words.iter().fold(0_u64, |all, word| all.wrapping_add(mixed(*word)));
        assert_eq!(all(&[1 << 16, 2 << 16]), all(&[2 << 16, 1 << 16]));
        assert_ne!(all(&[1 << 16, 2 << 16]), all(&[1 << 16, 2 << 16 | 1]));
    }
}

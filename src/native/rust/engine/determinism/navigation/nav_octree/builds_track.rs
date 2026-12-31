//! Pair a worker pop and build across the join, keeping the active request in this thread's C context.
use x4::c::flag;
use x4::{AtomicU32, Cell, Ordering, net, os, thread};

use super::types::{Context, DEADLINE, NOOP, REQUESTED, SHOWN_ROWS, SYNC, Shown};
use super::{apart_track, c_api as c, records_apply, requests_read, visibility_apply};

/// The requested key the builder thread is building, or holds after X4 refused the build. Zero once its object is
/// invalidated (under the octree lock).
static BUILDING: Cell<u64> = Cell::new(0);

/// Tests: how many milliseconds the builder thread sleeps before each request it takes, so that it takes them in another
/// order than another PC's thread does. No octree may differ for it.
const TEST_DELAY: &core::ffi::CStr = c"X4MP_OCTREE_TEST_DELAY";
/// Tests: 1 works every octree out as before `models_track` and the simulation's places, on every PC of the test alike:
/// the game that shows what they are for.
const TEST_OLD: &core::ffi::CStr = c"X4MP_OCTREE_TEST_OLD";
/// A test switch that is not read yet.
const UNREAD: u32 = u32::MAX;
/// The thread whose build is of a request that was dropped, zero without one. One thread builds beside the main one,
/// whose builds are never dropped.
static UNWANTED_BY: AtomicU32 = AtomicU32::new(0);
/// Requests dropped after the thread took them: nothing built. Under the octree lock.
static UNWANTED: Cell<u64> = Cell::new(0);
/// `TEST_DELAY` as read.
static DELAY: AtomicU32 = AtomicU32::new(UNREAD);
/// `TEST_OLD` as read.
static OLD: AtomicU32 = AtomicU32::new(UNREAD);

/// A test switch's number, 0 without it. The environment is read once.
fn test_number(name: &core::ffi::CStr, known: &AtomicU32) -> u32 {
    let number = known.load(Ordering::Acquire);
    if number != UNREAD {
        return number;
    }
    let mut text = [0u8; 16];
    let length = net::environment_variable(name, &mut text) as usize;
    let text = text.get(..length).and_then(|text| core::str::from_utf8(text).ok());
    let number = text.and_then(|text| text.trim().parse().ok()).unwrap_or(0).min(UNREAD - 1);
    known.store(number, Ordering::Release);
    number
}

/// Sleep as `TEST_DELAY` says.
fn test_delay() {
    let delay = test_number(TEST_DELAY, &DELAY);
    if delay != 0 {
        thread::sleep(delay);
    }
}

/// The builder thread's sleep in this test game, 0 without one; None before the thread took its first request.
pub fn delay_used() -> Option<u32> {
    Some(DELAY.load(Ordering::Acquire)).filter(|&delay| delay != UNREAD)
}

/// This test game works its octrees out the old way.
pub fn old_way() -> bool {
    test_number(TEST_OLD, &OLD) != 0
}

/// The key of the build in progress, or refused and tried again, whose result its record will take.
pub fn building() -> u64 {
    BUILDING.get()
}

/// The next request of an invalidated object needs a build of its own.
pub fn invalidate(id: u64) {
    if BUILDING.get() >> 1 == id {
        BUILDING.set(0);
    }
}

/// No build is in progress or held (arming, the end of a build, or the next request taken).
pub fn building_clear() {
    BUILDING.set(0);
}

/// This thread's build is of a request that was dropped (`visibility_apply::unwanted`): it ends without an octree.
pub fn drop_build() {
    UNWANTED_BY.store(os::thread_id(), Ordering::Release);
}

/// This thread's build was dropped.
pub fn build_dropped() -> bool {
    UNWANTED_BY.load(Ordering::Acquire) == os::thread_id()
}

/// Requests dropped after the thread took them.
pub fn unwanted() -> u64 {
    UNWANTED.get()
}

/// A new session counts from zero.
pub fn unwanted_clear() {
    UNWANTED.set(0);
}

/// The builder thread is through with a dropped request: X4's loop takes the next one. Under the octree lock.
fn unwanted_end() -> u8 {
    c::set_busy(0);
    building_clear();
    c::set_held(0);
    c::set_deferred(0);
    c::context.modify(|ctx| ctx.valid = 0);
    UNWANTED_BY.store(0, Ordering::Release);
    UNWANTED.set(UNWANTED.get() + 1);
    1
}

/// Take a request under the same lock as the join. A miss never reads the flag.
pub fn pop(original: impl FnOnce() -> u64, popped_flag: impl FnOnce() -> u8) -> u64 {
    if c::lock_ready() == 0 {
        return original();
    }
    test_delay();
    c::locked(|| {
        let id = original();
        building_clear();
        if id == 0 {
            c::set_held(0);
        } else {
            c::set_held(1);
            c::set_deferred(0);
            c::add_pop();
            c::context.modify(|ctx| ctx.pop_serial = c::serial());
            c::set_held_id(id);
            c::set_held_flag(u32::from(popped_flag() & 1));
            records_apply::bloom_mark(id);
        }
        id
    })
}

/// Wait through a closed synchronous join, then remember the record as it stood at build entry. None: nothing to build,
/// the request was dropped.
fn start(key: u64) -> Option<i32> {
    if c::mode() == SYNC && c::closed() != 0 {
        c::add_waited();
        while c::closed() != 0 {
            c::leave();
            if let Some(event) = c::open_event() {
                event.wait(x4::thread::WAIT_FOREVER);
            }
            c::enter();
        }
    }
    c::set_busy(1);
    let joined = c::joining();
    if c::mode() >= DEADLINE {
        let record = records_apply::find(key);
        BUILDING.set(if record.is_some_and(|r| r.get().state == REQUESTED) { key } else { 0 });
        let pop_serial = c::context.get().pop_serial;
        c::context.set(Context {
            key,
            generation: record.map_or(0, |r| r.get().generation),
            serial: pop_serial,
            pop_serial,
            has: flag(record.is_some()),
            valid: 1,
            ..Context::default()
        });
        if visibility_apply::unwanted(key) {
            unwanted_end();
            return None;
        }
    }
    Some(joined)
}

/// A successful build that found an existing root can complete without creating an octree.
fn finish_record(key: u64, micros: u64) {
    let Some(slot) = records_apply::find(key) else {
        return;
    };
    let ctx = c::context.get();
    let mut record = slot.get();
    if ctx.has == 0 || record.generation != ctx.generation {
        return;
    }
    record.micros = micros;
    if ctx.built == 0 && record.state == REQUESTED {
        record.state = NOOP;
        record.octree = ctx.existing;
    }
    slot.set(record);
}

/// Outside the deadline modes the builder immediately reports a successful build.
fn report(id: u64, flag: u32, joined: i32, micros: u64) {
    let index = c::next_row().wrapping_sub(1) as u64 % SHOWN_ROWS;
    let row = Shown {
        tick: c::frame(),
        id,
        micros,
        flag: flag as u8,
        joined: joined as u8,
        snapshot: c::tls_snapshot() as u8,
        ..Shown::default()
    };
    c::entry(&c::shown_ring, index as usize).set(row);
}

/// Record the successful build under the lock, then choose the current mode's publication path.
fn complete(key: u64, id: u64, flag: u32, joined: i32, micros: u64) {
    c::set_held(0);
    c::set_deferred(0);
    c::add_build();
    c::add_build_us(micros);
    if micros > c::max_build_us() {
        c::set_max_build_us(micros);
    }
    if joined != 0 {
        c::add_join_build();
    } else {
        c::add_free_build();
    }
    if c::mode() >= DEADLINE {
        finish_record(key, micros);
        apart_track::ready(key);
    } else {
        report(id, flag, joined, micros);
    }
}

/// Time only the native build. A deferral keeps the popped request for the next attempt, and its mark: X4 is not asked
/// for that octree a second time meanwhile.
pub fn build(id: u64, flag: u32, original: impl FnOnce() -> u8) -> u8 {
    if c::lock_ready() == 0 {
        return original();
    }
    let key = id.wrapping_mul(2) | u64::from(flag & 1);
    let Some(joined) = c::locked(|| start(key)) else {
        return 1;
    };
    let from = os::performance_counter();
    let result = original();
    let to = os::performance_counter();
    let micros = requests_read::micros(from, to, os::performance_frequency());
    c::locked(|| {
        if build_dropped() {
            return unwanted_end(); // while it was worked out: X4 got no octree and answers 0
        }
        c::set_busy(0);
        if result != 0 {
            building_clear();
            complete(key, id, flag, joined, micros);
        } else {
            c::set_deferred(1);
            c::add_deferral();
        }
        c::context.modify(|ctx| ctx.valid = 0);
        result
    })
}

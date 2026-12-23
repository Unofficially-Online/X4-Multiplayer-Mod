//! Pair a worker pop and build across the join, keeping the active request in this thread's C context.
use x4::c::flag;
use x4::os;

use super::types::{Context, DEADLINE, NOOP, REQUESTED, SHOWN_ROWS, SYNC, Shown};
use super::{c_api as c, records_apply, requests_read};

/// Take a request under the same lock as the join. A miss never reads the flag.
pub fn pop(original: impl FnOnce() -> u64, popped_flag: impl FnOnce() -> u8) -> u64 {
    if c::lock_ready() == 0 {
        return original();
    }
    c::locked(|| {
        let id = original();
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

/// Wait through a closed synchronous join, then remember the record as it stood at build entry.
fn start(key: u64) -> i32 {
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
    }
    joined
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
    } else {
        report(id, flag, joined, micros);
    }
}

/// Time only the native build. A deferral keeps the popped request for the next attempt.
pub fn build(id: u64, flag: u32, original: impl FnOnce() -> u8) -> u8 {
    if c::lock_ready() == 0 {
        return original();
    }
    let key = id.wrapping_mul(2) | u64::from(flag & 1);
    let joined = c::locked(|| start(key));
    let from = os::performance_counter();
    let result = original();
    let to = os::performance_counter();
    let micros = requests_read::micros(from, to, os::performance_frequency());
    c::locked(|| {
        c::set_busy(0);
        if result != 0 {
            complete(key, id, flag, joined, micros);
        } else {
            c::set_deferred(1);
            c::add_deferral();
        }
        c::context.modify(|ctx| ctx.valid = 0);
    });
    result
}

//! A capture's open, the full capture and the spread census (C: world_capture_shield_time, world_capture_open,
//! world_hash_capture_with, world_hash_capture, world_spread_step). The rows themselves are hashed into the
//! roots by roots_hash.rs (C: world_capture_run, world_capture_close, world_capture_discard).
use x4::data::universe_id;
use x4::{image, os};

use super::c_api::{
    FindFn, created_capture_rows, find_live_select, shield_canonical, shield_time_set, x4_find,
};
use super::index_build::build_open;
use super::items_read::{created_ready, items_ready};
use super::nav_pins_verify::pins_verify;
use super::objects_find::view_anchor_read;
use super::records_write::join;
use super::roots_hash::{close, discard, run};
use super::rows_skip;
use super::state::{STATE, stage};
use super::statics_write::reset;
use super::tables_open::init;
use crate::perf::pipe_checks::census;

/// With canonical shields, the shield clock of this tick from X4's thread block; false when it does not read
/// or is not finite. A part beside the frame thread has the clock the frame thread read for it.
pub fn shield_time() -> bool {
    if !shield_canonical() || census::clock_held() {
        return true;
    }
    stage(c"shield_time");
    let block = x4::tls::x4_block();
    if block.is_null() {
        return false;
    }
    match x4::c::Reader::GATE.read::<f64>(block.offset(x4::data::thread_block::proposed::GAME_TIME)) {
        Some(now) => {
            shield_time_set(now);
            now.is_finite()
        }
        None => false,
    }
}

/// Open a capture at `tick`: checks, the table on first use, the created rows taken up, the counters zeroed.
pub fn open(tick: u64, schema: u32, find: FindFn, spread: bool) -> bool {
    join();
    discard();
    STATE.hooks.find_raw.set(find);
    find_live_select();
    stage(c"schema");
    if (schema != 1 && schema != 2) || (STATE.census.scans.get() != 0 && schema != STATE.census.schema.get())
    {
        return false;
    }
    reset(tick);
    let listed = STATE.statics.tick_count.get();
    // The per-item observers and WORLD_STATIC rows describe one tick: no spread with them.
    if spread && (listed != 0 || STATE.hooks.member_note.get().is_some()) {
        stage(c"spread_observers");
        return false;
    }
    STATE.census.schema.set(schema);
    if !shield_time() {
        return false;
    }
    stage(c"nav_layout_pins");
    if schema == 2 && !pins_verify() {
        return false;
    }
    stage(c"initialization");
    if !items_ready() && !init() {
        return false;
    }
    let map = image::load_global(&universe_id::global::MAP);
    if map.is_null()
        || STATE.census.failures.get() != 0
        || (STATE.census.scans.get() != 0 && tick <= STATE.census.tick.get())
    {
        return false;
    }
    view_anchor_read();
    if created_ready() {
        stage(c"created_rows");
        if !created_capture_rows(map) {
            return false;
        }
    }
    let total = STATE.census.count.get().wrapping_add(STATE.census.created_count.get());
    STATE.capture.total.set(total);
    STATE.capture.next.set(0);
    STATE.capture.watch.set(0);
    STATE.capture.last_tick.set(tick);
    let census = &STATE.census;
    census.changes.set(0);
    census.alive.set(0);
    census.class_unknown.set(0);
    census.motion_unknown.set(0);
    census.parent_unknown.set(0);
    if schema == 2 {
        build_open(total);
    }
    STATE.capture.is_open.set(1);
    true
}

/// A whole capture at one tick through `find`; an open spread cycle is dropped (C: world_hash_capture_with).
pub fn capture_with(tick: u64, schema: u32, find: FindFn) -> bool {
    if STATE.capture.is_open.get() != 0 {
        STATE.spread.cancels.set(STATE.spread.cancels.get() + 1);
    }
    let ok = open(tick, schema, find, false) && run(tick, STATE.capture.total.get()) && close(tick);
    if !ok {
        discard();
    }
    ok
}

/// A whole capture through X4's own find (C: world_hash_capture).
pub fn capture(tick: u64, schema: u32) -> bool {
    capture_with(tick, schema, x4_find())
}

/// Microseconds between two performance counter readings (0 without a frequency).
fn elapsed_us(start: i64, stop: i64, frequency: i64) -> u64 {
    if frequency != 0 { (stop.wrapping_sub(start).wrapping_mul(1_000_000) / frequency) as u64 } else { 0 }
}

/// Whether the spread cycle [first, publish] of `schema` is open.
pub fn spread_open(first: u64, publish: u64, schema: u32) -> bool {
    let spread = &STATE.spread;
    STATE.capture.is_open.get() != 0
        && spread.first.get() == first
        && spread.publish.get() == publish
        && schema == STATE.census.schema.get()
}

/// A part in the middle of the open cycle, beside the frame thread (`perf::pipe_checks::census`).
pub fn spread_part(tick: u64, first: u64, publish: u64, schema: u32) -> bool {
    let mut published = false;
    spread_step(tick, first, publish, false, schema, x4_find(), &mut published) && !published
}

/// One part of a spread cycle [first, publish]: the cycle opens at `first`, each tick reads its share of the
/// rows, the last part (or `finish`) publishes; `published` says whether it did (C: world_spread_step).
#[allow(clippy::too_many_arguments)]
pub fn spread_step(
    tick: u64,
    first: u64,
    publish: u64,
    finish: bool,
    schema: u32,
    find: FindFn,
    published: &mut bool,
) -> bool {
    *published = false;
    let start = os::performance_counter();
    stage(c"spread_cycle");
    if first < 2 || publish < first || tick < first || tick > publish {
        return false;
    }
    let spread = &STATE.spread;
    if tick == first {
        if STATE.capture.is_open.get() != 0 {
            spread.cancels.set(spread.cancels.get() + 1);
        }
        if !open(tick, schema, find, true) {
            discard();
            return false;
        }
        spread.first.set(first);
        spread.publish.set(publish);
        spread.sum_us.set(0);
    } else if !spread_open(first, publish, schema) {
        return false;
    }
    let total = u64::from(STATE.capture.total.get());
    let span = publish - first + 1;
    let end = if finish || tick == publish {
        total as u32
    } else {
        (total.wrapping_mul(tick - first + 1) / span) as u32
    };
    // Cut 2 (rows_skip, X4MP_SPREAD_SKIP, read as a cycle opens): this part's mode; a full capture reads with OFF.
    let skip = &rows_skip::SKIP;
    let setting = if tick == first { rows_skip::setting() } else { skip.setting.get() };
    skip.setting.set(setting);
    let mode = rows_skip::part_mode(setting, tick, first, spread.cycles.get());
    skip.part.set(mode);
    skip.timing.set(setting != rows_skip::OFF);
    let rows = u64::from(end.saturating_sub(STATE.capture.next.get()));
    let ran = run(tick, end);
    skip.part.set(rows_skip::OFF);
    skip.timing.set(false);
    if !ran {
        discard();
        return false;
    }
    if u64::from(end) == total {
        if !close(tick) {
            return false;
        }
        *published = true;
        spread.cycles.set(spread.cycles.get() + 1);
        if tick != publish {
            spread.early.set(spread.early.get() + 1);
        }
    }
    let stop = os::performance_counter();
    let us = elapsed_us(start, stop, os::performance_frequency());
    rows_skip::part_add(mode, rows, us);
    spread.parts.set(spread.parts.get() + 1);
    spread.part_us.set(us);
    if us > spread.part_max_us.get() {
        spread.part_max_us.set(us);
    }
    spread.sum_us.set(spread.sum_us.get().wrapping_add(us));
    if *published {
        spread.cycle_us.set(spread.sum_us.get());
        if spread.sum_us.get() > spread.cycle_max_us.get() {
            spread.cycle_max_us.set(spread.sum_us.get());
        }
    }
    true
}

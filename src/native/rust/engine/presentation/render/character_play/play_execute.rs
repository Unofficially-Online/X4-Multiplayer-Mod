//! Decide, load and key a manager play. Failed preparations still forward the original arguments.
use x4::c::Word;
use x4::guard::{self, Flow};
use x4::os;

use super::c_api::{self as c, Loader, PlayCall};
use super::state::{bump, fail, live, on_worker, publish, sync};
use super::types::{ABSENT, PLAY_DOMAIN, PlayRow, RESIDENT, VIEW_NONE};
use super::{activation_track as asker, assets_load, plays_count};

/// Count each key in order before potentially loading it. Only motion is kept when near is enabled.
fn prepare(row: &mut PlayRow, loader: &Loader, timeout: u32) -> Option<()> {
    for (i, key) in [row.character, row.motion].into_iter().enumerate() {
        let Some(state) = assets_load::residency(loader, key) else {
            fail(c"asset_entry");
            return None;
        };
        row.before[i] = state;
        match state {
            RESIDENT => bump(&c::resident),
            ABSENT => bump(&c::absent),
            _ => bump(&c::invalid),
        }
        if state == ABSENT && sync() && c::noload.get() == 0 {
            let keep = i == 1 || c::near.get() == 0;
            let (got, us) = assets_load::load(loader, key, timeout, keep);
            row.load_us = row.load_us.wrapping_add(us);
            row.loaded[i] = if got == Some(true) { 1 } else { 2 };
            if got.is_none() {
                // The load the gate stops for keeps its row too: who asked and for which file.
                row.result = 3;
                publish(row);
                return None;
            }
        }
    }
    Some(())
}

/// Capture the exit word even on an exception and preserve the original call's last error.
fn call_keyed(call: &PlayCall, word: Word<u64>, row: &mut PlayRow, keyed: bool) -> u64 {
    row.caller = word.get();
    if keyed {
        let ordinal = plays_count::caller(row.caller);
        row.seed = c::seed(PLAY_DOMAIN, row.tick, row.caller, 0, u64::from(ordinal), 0);
        bump(&c::keyed);
    }
    guard::finally_flow(
        || {
            if keyed {
                word.set(row.seed);
            }
            Flow::Done(call.original())
        },
        |abnormal| {
            let error = os::last_error();
            row.exit = word.get();
            if keyed {
                word.set(row.caller);
            }
            if abnormal {
                fail(c"exception");
            }
            os::set_last_error(error);
        },
    )
}

/// Record the low-byte decision, then update the animation clock before measuring the draws.
fn finish(call: &PlayCall, row: &mut PlayRow, result: u64, keyed: bool) {
    row.result = result as u8;
    if row.result == 0 {
        bump(&c::declined);
    }
    let count = c::inside_move() != 0 || c::scope() == VIEW_NONE;
    call.played(row.result != 0, count);
    row.draws = c::steps(if keyed { row.seed } else { row.caller }, row.exit);
    if row.draws == u32::MAX {
        bump(&c::uncounted);
    } else {
        c::draws.set(c::draws.get().wrapping_add(u64::from(row.draws)));
    }
    publish(row);
}

/// Far plays consume a frame ordinal without claiming a pair or caller ordinal.
fn decline(call: &PlayCall, row: &mut PlayRow) -> u64 {
    row.ordinal = c::frame_calls.get() as u32;
    row.result = 4;
    bump(&c::calls);
    bump(&c::frame_calls);
    bump(&c::near_masked_plays);
    bump(&c::declined);
    call.played(false, true);
    publish(row);
    0
}

/// Check the live gate before requiring either the random word or a loader.
pub fn execute(call: PlayCall, word: Option<Word<u64>>, timeout: u32) -> u64 {
    if !live() {
        if on_worker() {
            bump(&c::native);
        } else {
            c::count_foreign();
        }
        return call.original();
    }
    let Some(word) = word else {
        fail(c"word");
        return call.original();
    };
    plays_count::begin_frame();
    let mut row = PlayRow {
        tick: c::issued(),
        character: call.character,
        motion: call.motion,
        mode: c::mode.get() as u8,
        level: asker::level() as i8,
        npc: asker::identity(),
        ..PlayRow::default()
    };
    if sync() && asker::far(i32::from(row.level)) {
        return decline(&call, &mut row);
    }
    row.ordinal = c::frame_calls.get() as u32;
    row.pair = plays_count::pair(row.character, row.motion);
    bump(&c::calls);
    bump(&c::frame_calls);
    if prepare(&mut row, &call.loader(), timeout).is_none() {
        return call.original();
    }
    let keyed = sync();
    let result = call_keyed(&call, word, &mut row, keyed);
    finish(&call, &mut row, result, keyed);
    result
}

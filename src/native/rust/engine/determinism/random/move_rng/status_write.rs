//! The MOVE_RNG status row and the two row texts (C's mrng_status, mrng_row_text, bclk_row_text).
use x4::{Ordering, Row};

use super::sites::MOVE_SITES;
use super::state::STATE;
use super::types::{CLOCK_ROWS, MOVE_ROWS, SITES, ask};

/// The ask names of the clock rows, by `which`.
const ASK_NAMES: [&str; 5] = ["active", "remaining", "elapsed", "play_remaining", "play_elapsed"];

/// One Move row by absolute index; 0 when there is none (C's mrng_row_text).
pub fn move_row_write(index: u64, row: &mut Row<'_>) -> i32 {
    let moves = &STATE.moves;
    let cursor = moves.row_cursor.load(Ordering::SeqCst);
    let Some(ring) = moves.ring.get() else {
        return 0;
    };
    if index as i64 >= cursor {
        return 0;
    }
    if cursor > MOVE_ROWS as i64 && index < (cursor - MOVE_ROWS as i64) as u64 {
        row.u64("index", index);
        row.text("evicted", "1");
    } else {
        let r = ring.at((index % MOVE_ROWS as u64) as usize);
        row.u64("index", index);
        row.u64("tick", r.tick);
        row.text(
            "class",
            if (r.site as usize) < SITES { MOVE_SITES[r.site as usize].name } else { "player" },
        );
        row.hex64("id", r.id);
        row.hex64("parent", r.parent);
        row.uint("draws", r.draws);
    }
    row.end()
}

/// One clock row by absolute index; 0 when there is none (C's bclk_row_text).
pub fn clock_row_write(index: u64, row: &mut Row<'_>) -> i32 {
    let clock = &STATE.clock;
    let cursor = clock.cursor.load(Ordering::SeqCst);
    let Some(ring) = clock.ring.get() else {
        return 0;
    };
    if index as i64 >= cursor {
        return 0;
    }
    if cursor > CLOCK_ROWS as i64 && index < (cursor - CLOCK_ROWS as i64) as u64 {
        row.u64("index", index);
        row.text("evicted", "1");
    } else {
        let r = ring.at((index % CLOCK_ROWS as u64) as usize);
        row.u64("index", index);
        row.u64("tick", r.tick);
        row.hex64("id", r.id);
        if r.which == ask::ACTIVE {
            row.text("ask", "active");
            row.hex_digits("motion", r.motion, 8);
            row.u64("value", r.value);
        } else {
            row.text("ask", ASK_NAMES[if r.which < 5 { r.which as usize } else { 0 }]);
            row.hex_digits("motion", r.motion, 8);
            row.fixed("value", f64::from_bits(r.value), 4);
            row.hex64("bits", r.value);
        }
    }
    row.end()
}

/// Three counters as `a/b/c`.
fn triple(row: &mut Row<'_>, key: &str, a: i64, b: i64, c: i64) {
    row.key(key);
    row.append_i64(a);
    row.append_text("/");
    row.append_i64(b);
    row.append_text("/");
    row.append_i64(c);
}

/// The MOVE_RNG status row (C's mrng_status).
pub fn status_write(row: &mut Row<'_>) {
    let moves = &STATE.moves;
    let clock = &STATE.clock;
    let load = |counter: &x4::AtomicI64| counter.load(Ordering::SeqCst);
    row.int("installed", moves.installed.get());
    for (kind, name) in ["npc", "leak", "player"].into_iter().enumerate() {
        triple(row, name, load(&moves.calls[kind]), load(&moves.drew[kind]), load(&moves.draws[kind]));
    }
    row.i64("unkeyed", load(&moves.unkeyed));
    row.i64("foreign", load(&moves.foreign));
    row.i64("unknown", load(&moves.unknown));
    row.int("restored", moves.restored.get());
    row.ctext("stage", moves.stage.get());
    row.i64("failures", load(&moves.failures));
    row.key("clock");
    row.append_int(i32::from(clock.installed.get() != 0 && clock.clock_on.load(Ordering::SeqCst) != 0));
    row.append_text("/");
    row.append_i64(load(&clock.plays));
    row.append_text("/");
    row.append_i64(load(&clock.noted));
    row.append_text("/");
    row.append_i64(load(&clock.answers));
    row.key("outside");
    row.append_i64(load(&clock.outside));
    row.append_text("/");
    row.append_i64(load(&clock.ambiguous));
    row.key("observed");
    row.append_int(clock.observe_on.load(Ordering::SeqCst));
    row.append_text("/");
    row.append_i64(load(&clock.observed));
    row.append_text("/");
    row.append_i64(load(&clock.refined));
    row.key("runtime");
    row.append_i64(load(&clock.runtime_plays));
    row.append_text("/");
    row.append_i64(load(&clock.rekeyed));
    row.key("pending");
    row.append_i64(load(&clock.pending_taken));
    row.append_text("/");
    row.append_i64(load(&clock.pending_expired));
    row.key("carried");
    row.append_int(clock.carried_left.get());
    row.append_text("/");
    row.append_i64(load(&clock.carried_taken));
    row.key("load");
    row.append_int(clock.load_mode.load(Ordering::SeqCst));
    row.append_text("/");
    row.append_i64(load(&clock.load_notes));
    row.append_text("/");
    row.append_i64(load(&clock.load_applied));
    row.append_text("/");
    row.append_i64(load(&clock.load_boot));
    row.append_text("/");
    row.append_hex64(clock.load_digest.get());
    row.append_text("/");
    row.append_hex64(clock.load_x4_digest.get());
    row.key("length");
    row.append_int(i32::from(clock.length_x4.get().is_some()));
    row.append_text("/");
    row.append_i64(load(&clock.length_taken));
    row.i64("moved_before", load(&clock.length_moved));
}

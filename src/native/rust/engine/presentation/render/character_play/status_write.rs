//! The compact per-play trace and the session counters in the order read by the Lua diagnostics.
use x4::Row;

use super::c_api as c;
use super::types::{OBSERVE, PlayRow, RING, SCOPES, SYNC};

/// Emit two state letters in character, motion order.
fn codes(row: &mut Row, name: &str, alphabet: &[u8; 3], values: [u8; 2]) {
    row.key(name);
    for value in values {
        row.append_char(alphabet[usize::from(value % 3)]);
    }
}

/// The six stack addresses are always printed, including trailing zeros.
fn trace(row: &mut Row, r: PlayRow) {
    row.u64("tick", r.tick);
    row.text("mode", if i32::from(r.mode) == SYNC { "sync" } else { "observe" });
    row.uint("ordinal", r.ordinal);
    row.uint("pair", r.pair);
    row.hex64("character", r.character);
    row.hex64("motion", r.motion);
    codes(row, "before", b"ari", r.before);
    codes(row, "loaded", b"-lu", r.loaded);
    row.uint("load_us", r.load_us);
    row.uint("result", u32::from(r.result));
    row.hex64("caller", r.caller);
    row.hex64("seed", r.seed);
    row.hex64("exit", r.exit);
    row.i64("draws", if r.draws == u32::MAX { -1 } else { i64::from(r.draws) });
    row.int("level", i32::from(r.level));
    row.uint("scope", u32::from(r.scope));
    row.key("from");
    for (i, frame) in r.from.into_iter().enumerate() {
        if i != 0 {
            row.append_text(",");
        }
        row.append_hex(frame);
    }
    row.hex64("npc", r.npc);
}

/// A future index has no row. A past index before the ring gets an eviction marker.
pub fn detail(row: &mut Row, index: u64, count: i64) -> i32 {
    if index as i64 >= count {
        return 0;
    }
    row.u64("index", index);
    if count > RING as i64 && index < count as u64 - RING {
        row.text("evicted", "1");
    } else {
        trace(row, c::get_row(index % RING));
    }
    row.end()
}

/// Thirteen decimal u64s and twelve commas always fit in the original 280-byte buffer.
pub fn levels(out: &mut [u8; 280], read: extern "C" fn(u32) -> u64) -> &[u8] {
    let mut list = Row::begin(out);
    for i in 0..13 {
        if i != 0 {
            list.append_text(",");
        }
        list.append_u64(read(i));
    }
    let length = list.len();
    &out[..length]
}

/// The summary reads the volatile counters directly, unlike the interlocked row query.
fn counts(row: &mut Row) {
    row.u64("frame", c::issued());
    row.u64("calls", c::calls.get());
    row.u64("frame_calls", if c::tick.get() == c::issued() { c::frame_calls.get() } else { 0 });
    row.u64("native", c::native.get());
    row.i64("foreign", c::foreign.get());
    row.u64("resident", c::resident.get());
    row.u64("absent", c::absent.get());
    row.u64("invalid", c::invalid.get());
    row.u64("loads", c::loads.get());
    row.u64("unloaded", c::unloaded.get());
    row.u64("load_us", c::load_us.get());
    row.u64("max_load_us", c::load_max_us.get());
    row.u64("keyed", c::keyed.get());
    row.u64("declined", c::declined.get());
    row.u64("draws", c::draws.get());
    row.u64("uncounted", c::uncounted.get());
    row.u64("overflow", c::overflow.get());
    row.i64("rows", c::rows.get());
    row.int("restored", c::restored.get());
    row.ctext("stage", c::stage());
    row.i64("failures", c::failures.get());
}

/// Keep the different separators for lookup, keep and activation fields.
fn settings(row: &mut Row) {
    row.key("lookup").append_int(c::lookup_installed.get());
    row.append_text("/").append_i64(c::lookup_absent.get());
    row.append_text("/").append_i64(c::lookup_loaded.get());
    row.u64("late", c::lookup_late.get());
    row.key("keep").append_int(c::keep_on.get());
    row.append_text(":").append_uint(c::keep_count.get());
    row.append_text(":").append_u64(c::keep_touches.get());
    row.append_text(":").append_u64(c::keep_dropped.get());
    row.key("noload").append_uint(c::noload_count.get());
    row.append_text(":").append_uint(c::noload_resident.get());
    row.key("near").append_int(c::near.get());
    row.append_text(":").append_u64(c::near_masked_lookups.get());
    row.append_text(":").append_u64(c::near_masked_plays.get());
    row.key("activate").append_int(c::activate_installed.get());
    row.append_text(":").append_u64(c::activations.get());
    row.append_text(":").append_int(c::near_activation.get());
}

/// The per-level lists intentionally repeat the names of the earlier scalar counts.
pub fn summary(row: &mut Row, absent: &[u8], resident: &[u8]) {
    let name = match c::mode.get() {
        SYNC => "sync",
        OBSERVE => "observe",
        _ => "off",
    };
    row.text("mode", name);
    row.int("installed", c::installed.get());
    counts(row);
    settings(row);
    row.chars("absent", absent);
    row.chars("resident", resident);
    row.key("absent_scope");
    for i in 0..SCOPES {
        if i != 0 {
            row.append_text(",");
        }
        row.append_u64(c::scope_absent(i));
    }
    row.key("view").append_int(c::view_pass.get());
    row.append_text(":").append_u64(c::view_passed.get());
    row.key("apart").append_int(c::apart.get());
    row.append_text(":").append_u64(c::overlay_calls.get());
    row.append_text("/").append_u64(c::overlay_drew.get());
    row.append_text(":").append_u64(c::idle_calls.get());
}

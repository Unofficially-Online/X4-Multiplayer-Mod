//! Comparison counters, clock conversion and the existing status and entry formats.
use ::x4::Row;
use ::x4::float::to_u64_c;

use super::c_api;

/// Stack comparisons in the order used by the diagnostic suffixes.
pub const TESTS: u32 = 4;
/// Number of entries in the permanent table, including inactive entries.
pub const ENTRIES: u32 = 1024;

/// Count an answer and record the first mismatch only after winning the flag.
pub fn note(test: u32, longer: i32, old: u32, new: u32, tick: u64) {
    if test >= TESTS {
        return;
    }
    c_api::add_compared(test);
    if longer != 0 {
        c_api::add_longer(test);
    }
    if old != new {
        c_api::add_differ(test);
        if c_api::claim_first(test) == 0 {
            c_api::save_tick(test, tick);
            c_api::save_old(test, old);
            c_api::save_new(test, new);
        }
    }
}

/// Convert the processor time of all walks using the measured counter rate after one millisecond.
fn walk_us() -> u64 {
    if c_api::clock_state() != 2 {
        return 0;
    }
    let now = c_api::counter();
    let frequency = c_api::frequency();
    let ticks = c_api::cycles().wrapping_sub(c_api::first_cycles());
    let us = if frequency > 0 {
        now.wrapping_sub(c_api::first_counter()) as f64 * 1000000.0 / frequency as f64
    } else {
        0.0
    };
    if us < 1000.0 || ticks == 0 {
        return 0;
    }
    to_u64_c(c_api::walk_cycles() as f64 * us / ticks as f64)
}

/// Count crossings even on inactive entries. Only the count of entries filters on registration.
pub fn status(row: &mut Row<'_>) {
    // Flush per-thread unwind counter shards into the C counters before snapshotting.
    let _ = c_api::counter();
    let (mut crossed, mut odd, mut added) = (0i64, 0i64, 0u32);
    let mut i = 0;
    while (i as i32) < c_api::entry_count() {
        crossed = crossed.wrapping_add(c_api::crossed(i));
        odd = odd.wrapping_add(c_api::odd(i));
        added += u32::from(c_api::added(i) != 0);
        i += 1;
    }
    row.uint("entries", added);
    row.i64("captures", c_api::captures());
    row.i64("crossed", crossed);
    row.i64("odd", odd);
    row.i64("faults", c_api::faults());
    row.i64("frameless", c_api::frameless_count());
    row.ctext("why", c_api::why());
    row.int("fast", c_api::mode());
    row.i64("hits", c_api::hits());
    row.i64("misses", c_api::misses());
    row.i64("learned", c_api::learned());
    row.i64("verified", c_api::verified());
    row.i64("fast_failures", c_api::failures());
    row.u64("walk_us", walk_us());
    if c_api::comparing() != 0 {
        for test in 0..TESTS {
            if !row.fits() {
                break;
            }
            row.append_text(" ").append_ctext(c_api::test_name(test)).append_text("=");
            row.append_i64(c_api::compared(test)).append_text("/");
            row.append_i64(c_api::longer(test)).append_text("/");
            row.append_i64(c_api::differ(test));
        }
    }
}

/// A signed image offset in the same spelling as the audit and entry rows.
pub fn relative(row: &mut Row<'_>, delta: i64) {
    row.append_text(if delta < 0 { "image-" } else { "image+" }).append_hex_u64(delta.unsigned_abs());
}

/// The alternate hex form has a prefix only for nonzero values.
pub fn hex(row: &mut Row<'_>, key: &str, value: u64) {
    row.key(key);
    if value != 0 {
        row.append_text("0x");
    }
    row.append_hex_u64(value);
}

/// Format a single registration, then its optional first difference.
pub fn entry(i: u32, row: &mut Row<'_>) {
    if i as i32 >= c_api::entry_count() || i >= ENTRIES {
        return;
    }
    let image = c_api::entry_image(i);
    let offset = if image != 0 && c_api::entry_begin(i) != 0 {
        c_api::entry_begin(i).wrapping_sub(image) as i64
    } else {
        0
    };
    row.uint("index", i);
    let name = c_api::entry_name(i);
    if name.is_null() {
        row.text("name", "-");
    } else {
        row.ctext("name", name);
    }
    row.int("added", c_api::added(i)).key("at");
    relative(row, offset);
    hex(row, "size", u64::from(c_api::extent(i)));
    hex(row, "site", u64::from(c_api::site(i)));
    hex(row, "function", u64::from(c_api::function(i)));
    row.i64("crossed", c_api::crossed(i));
    row.i64("odd", c_api::odd(i)).key("info");
    let mut k = 0;
    while c_api::has_info(i) != 0 && k < c_api::info_size(i) && row.has_room(3) {
        row.append_hex_digits(u32::from(c_api::info_byte(i, k)), 2);
        k += 1;
    }
    if c_api::comparing() != 0 && i < TESTS && c_api::first_set(i) != 0 {
        row.append_text(" first_differ_").append_ctext(c_api::test_name(i)).append_text("=");
        row.append_u64(c_api::first_tick(i)).append_text(":");
        row.append_hex(c_api::first_old(i)).append_text(">").append_hex(c_api::first_new(i));
    }
}

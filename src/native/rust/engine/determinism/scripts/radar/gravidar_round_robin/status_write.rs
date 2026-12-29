//! The schedule status and the optional row of sectors without saved identities.
use x4::Row;

use super::c_api as c;

/// Preserve field order and both versions of the priority index.
pub fn status(row: &mut Row<'_>) {
    row.int("armed", c::armed());
    row.uint("mask", c::schedule_mask.get());
    row.u64("binds", c::binds.get());
    row.u64("boot_checks", c::boot_checks.get());
    row.u64("boot_busy", c::boot_busy.get());
    row.u64("boot_writes", c::boot_writes.get());
    row.u64("boot_prior", c::boot_prior.get());
    row.int("zeroed", c::zeroed.get());
    row.int("latched", c::latched.get());
    row.int("admitted", c::admitted.get());
    row.u64("boot_cursor", c::boot_cursor.get());
    row.u64("boot_count", c::boot_count.get());
    row.u64("samples", c::samples.get());
    row.u64("at", c::sample_tick.get());
    row.u64("cursor", c::schedule_cursor.get());
    row.u64("count", c::schedule_count.get());
    row.u64("irregular", c::irregular.get());
    row.hex64("hash", c::hash.get());
    row.int("held", c::held.get());
    row.int("released", c::released.get());
    row.u64("hold_phase", c::hold_phase.get());
    row.u64("hold_enabled", c::hold_enabled.get());
    row.u64("orders", c::orders.get());
    row.u64("order_restores", c::order_restores.get());
    row.int("permuted", c::permuted.get());
    row.uint("order_count", c::order_count.get());
    row.uint("left_out", c::left.get());
    row.u64("left_passes", c::left_passes.get());
    row.u64("order_moved", c::order_moved.get());
    row.u64("order_fallback", c::order_fallback.get());
    row.u64("order_unmapped", c::order_unmapped.get());
    row.u64("order_collisions", c::order_collisions.get());
    row.hex64("order_hash", c::order_hash.get());
    row.key("priority");
    row.append_u64(c::priority_native.get());
    row.append_text("/");
    row.append_u64(c::priority_portable.get());
    row.int("restored", c::restored.get());
    row.ctext("stage", c::stage());
    row.i64("failures", c::failures());
}

/// Leave the output untouched when no lookup required a fallback.
pub fn notes_due() -> bool {
    c::order_fallback.get() != 0 || c::order_unmapped.get() != 0
}

/// Skip the leading space in the first note, or display a dash when no note was recorded.
pub fn fallbacks(row: &mut Row<'_>) {
    row.u64("fallback", c::order_fallback.get());
    row.u64("unmapped", c::order_unmapped.get());
    row.u64("collisions", c::order_collisions.get());
    row.ctext("entries", c::notes());
}

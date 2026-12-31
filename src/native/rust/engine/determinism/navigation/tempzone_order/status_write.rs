//! The tempzone_order_status row (C's tz_status): the slot, the requests, live and the record.
use core::fmt::Write;

use x4::{AtomicI64, Ordering, Row};

use super::c_api::record_waits;
use super::state::STATE;
use super::types::{MODE_OBSERVE, MODE_ORDER, UNSYNCED_FRAMES};

/// An interlocked counter's value.
fn now(counter: &AtomicI64) -> i64 {
    counter.load(Ordering::SeqCst)
}

/// The first unsynced request's image return addresses as C's "%x" list, "-" when none.
struct Stack {
    /// The text (C's `char stack[TZ_UNSYNCED_FRAMES * 9 + 1]`, without its NUL).
    bytes: [u8; UNSYNCED_FRAMES * 9],
    /// Bytes used.
    used: usize,
}

impl Write for Stack {
    /// Appends `text` whole, or nothing when it does not fit (C's snprintf check).
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let end = self.used + text.len();
        if end > self.bytes.len() {
            return Err(core::fmt::Error);
        }
        self.bytes[self.used..end].copy_from_slice(text.as_bytes());
        self.used = end;
        Ok(())
    }
}

/// The stack text: every frame "%x", comma-separated, as long as it fits.
fn stack_text() -> Stack {
    let mut stack = Stack { bytes: [0; UNSYNCED_FRAMES * 9], used: 0 };
    let depth = (STATE.record.unsynced_depth.get() as usize).min(UNSYNCED_FRAMES);
    if depth == 0 {
        stack.bytes[0] = b'-';
        stack.used = 1;
    }
    for i in 0..depth {
        let mark = stack.used;
        let separator = if i == 0 { "" } else { "," };
        if write!(stack, "{separator}{:x}", STATE.record.unsynced_stack.at(i)).is_err() {
            stack.used = mark;
            break;
        }
    }
    stack
}

/// mode installed passes .. live_early, then record, rec_*, unsynced_at, rec_timeout, timeout_at, rec_waits
/// and rec_wait_max_us, in C's order; false when a half does not fit.
pub fn status_write(row: &mut Row<'_>) -> bool {
    let (arm, asks, slot, live, record) = (&STATE.arm, &STATE.asks, &STATE.slot, &STATE.live, &STATE.record);
    let mode = arm.mode.get();
    let name = match mode {
        MODE_ORDER => "order",
        MODE_OBSERVE => "observe",
        _ => "off",
    };
    row.text("mode", name);
    row.int("installed", arm.installed.raw());
    row.u64("passes", slot.passes.get());
    row.u64("blocks", slot.blocks.get());
    row.u64("open", slot.opens.get());
    row.u64("cleared", slot.cleared.get());
    row.u64("granted", slot.granted.get());
    row.u64("stored", slot.stored.get());
    row.u64("found", slot.found.get());
    row.u64("waits", slot.waits.get());
    row.u64("overflow", slot.overflow.get());
    row.u64("gone", slot.gone.get());
    row.u64("requests", slot.requests.get());
    row.u64("max", slot.max.get());
    row.i64("finds", now(&asks.finds));
    row.i64("misses", now(&asks.misses));
    row.i64("creates", now(&asks.creates));
    row.i64("unblocked", now(&asks.unblocked));
    row.i64("other_creates", now(&asks.other_creates));
    row.i64("other_made", now(&asks.other_made));
    row.i64("other_in_pass", now(&asks.other_in_pass));
    row.i64("outside", now(&asks.outside));
    row.u64("drew", slot.drew.get());
    row.u64("unmapped", slot.unmapped.get());
    row.i64("rows", now(&asks.rows));
    row.int("restored", arm.restored.raw());
    row.ctext("stage", arm.stage.get());
    row.i64("failures", now(&asks.failures));
    row.i64("other_same", now(&STATE.pending.other_same));
    row.i64("pending_evicted", now(&STATE.pending.evicted));
    row.int("live", live.on.get());
    row.u64("live_checks", live.checks.get());
    row.u64("live_covered", live.covered.get());
    row.u64("live_kinds", live.kinds.get());
    row.u64("live_early", live.early.get());
    row.int("near", STATE.near.on.get());
    row.i64("near_asks", now(&STATE.near.asks));
    if !row.fits() {
        return false;
    }
    let (waits, wait_max_us) = record_waits();
    let stack = stack_text();
    row.int("record", record.on.get());
    row.i64("rec_live", now(&record.live));
    row.i64("rec_kinds", now(&record.kinds));
    row.uint("rec_held", record.held.get());
    row.uint("rec_max", record.max.get());
    row.i64("rec_dropped", now(&record.dropped));
    row.i64("rec_sweeps", now(&record.sweeps));
    row.i64("rec_unsynced", now(&record.unsynced));
    row.key("unsynced_at");
    row.append_u64(record.unsynced_tick.get());
    row.append_text(":");
    row.append_chars(&stack.bytes[..stack.used]);
    row.i64("rec_timeout", now(&record.timeout));
    row.u64("timeout_at", record.timeout_tick.get());
    row.i64("rec_waits", waits);
    row.i64("rec_wait_max_us", wait_max_us);
    row.i64("rec_named", now(&record.named));
    row.i64("rec_nameless", now(&record.nameless));
    row.i64("rec_owned", now(&record.owned));
    row.fits()
}

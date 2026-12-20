//! Client-local proof of work of the background stage and the picture preparation: BG-STAGE, BG-FRAME and PIC-PREP
//! (the perf line's BG-PATH / BG-RADAR kinds are not carried). Never world state. The rows are one status line
//! (gate.path_parallel_status('background'), tools/dev/native_gate_probe.lua's BACKGROUND rows): per item its mode,
//! units, time and the block clock per slot, then the item's own fields.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;

/// One item's totals; a phase change updates the mode, never the totals.
pub(crate) struct Counter {
    /// The item's name in the row (its PERFROW name on the perf line, lower case, '-' as '_').
    id: &'static str,
    /// 0 off, 1 active, 2 comparison or observation.
    mode: AtomicU32,
    /// Units completed, as specified for this item.
    acted: AtomicU64,
    /// Measured scope time in nanoseconds.
    spent: AtomicU64,
    /// Block timing per slot (0 off, 1 on, 2 check): operations represented.
    block_n: [AtomicU64; 3],
    /// Block timing per slot: elapsed nanoseconds.
    block_ns: [AtomicU64; 3],
}

impl Counter {
    /// An unarmed counter, including for items absent from a run.
    const fn new(id: &'static str) -> Self {
        Self {
            id,
            mode: AtomicU32::new(0),
            acted: AtomicU64::new(0),
            spent: AtomicU64::new(0),
            block_n: [const { AtomicU64::new(0) }; 3],
            block_ns: [const { AtomicU64::new(0) }; 3],
        }
    }

    /// Account one timed operation of `ns` in the given slot (0 off, 1 on, 2 check), `weight` operations.
    pub(crate) fn block_add(&self, slot: u32, ns: u64, weight: u64) {
        let i = (slot as usize).min(2);
        self.block_n[i].fetch_add(weight, Relaxed);
        self.block_ns[i].fetch_add(ns.saturating_mul(weight), Relaxed);
        if slot != 0 {
            self.spent.fetch_add(ns.saturating_mul(weight), Relaxed);
        }
    }

    /// 0 off, 1 active, 2 comparison or observation.
    pub(crate) fn mode(&self, value: u32) {
        self.mode.store(value, Relaxed);
    }

    /// Add work at the actual branch, even if the phase changed as a helper was finishing.
    pub(crate) fn add(&self, count: u64, ns: u64) {
        if count != 0 {
            self.acted.fetch_add(count, Relaxed);
        }
        if ns != 0 {
            self.spent.fetch_add(ns, Relaxed);
        }
    }

    /// The item's common fields, each key prefixed by its name: mode, acted, ns and the used block slots.
    fn fields(&self, row: &mut Row<'_>) {
        row.key_join(self.id, "_mode").append_uint(self.mode.load(Relaxed));
        row.key_join(self.id, "_acted").append_u64(self.acted.load(Relaxed));
        row.key_join(self.id, "_ns").append_u64(self.spent.load(Relaxed));
        if self.block_n.iter().any(|n| n.load(Relaxed) != 0) {
            for (i, slot) in ["_blk_off", "_blk_on", "_blk_chk"].into_iter().enumerate() {
                row.key_join(self.id, slot).append_u64(self.block_n[i].load(Relaxed));
                row.append_text("/").append_u64(self.block_ns[i].load(Relaxed));
            }
        }
    }
}

/// The background stage as one block per step.
pub(crate) static BG_STAGE: Counter = Counter::new("bg_stage");
/// The stage's picture packet.
pub(crate) static BG_FRAME: Counter = Counter::new("bg_frame");
/// The picture preparation on the step thread.
pub(crate) static PIC_PREP: Counter = Counter::new("pic_prep");

/// Minimum spare bytes required before appending another optional section to the `BACKGROUND` row.
const OPTIONAL_ROOM_GUARD: usize = 64;

/// Append an optional telemetry section only when it fits whole within the row buffer (never cuts).
fn append_whole(row: &mut Row<'_>, min_room: usize, emit: impl FnOnce(&mut Row<'_>)) {
    if !row.has_room(min_room) {
        return;
    }
    let mark = row.mark();
    emit(row);
    let _ = row.keep_whole_or_clear(mark, 0);
}

/// The status line: the stage's rows, then PIC-PREP with guarded optional sections (never cuts at 2048 B).
pub(crate) fn write(row: &mut Row<'_>) {
    super::background::fields(row);
    for counter in [&BG_STAGE, &BG_FRAME, &PIC_PREP] {
        counter.fields(row);
        if core::ptr::eq(counter, &BG_STAGE) {
            super::background::stage_fields(row);
        } else if core::ptr::eq(counter, &BG_FRAME) {
            super::background::frame_fields(row);
        }
    }
    append_whole(row, OPTIONAL_ROOM_GUARD, super::picture::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, crate::presentation::ui::replay::ui_replay::ui_thread::fields);
    if super::pres_hooks::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::pres_hooks::fields);
    }
    if super::m2_bypasses::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::m2_bypasses::fields);
    }
    if super::m3_bypasses::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::m3_bypasses::fields);
    }
    if super::oos_stride::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::oos_stride::fields);
    }
    if super::bubble_remerge::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::bubble_remerge::fields);
    }
    // Active perf_engine modules (0 bytes when switches are off); each module self-guards its own room.
    x4::perf_hooks::write_rows(row);
    if super::own_ui::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::own_ui::fields);
    }
    // Only once X4MP_BANK_PAR was read (its first BuildCache pass): before that the line is as before.
    append_whole(row, OPTIONAL_ROOM_GUARD, super::bank_writer::fields);
}

/// Compact dedicated `PERF_W2` status row emitting Wave-2 bypass, `pres_hooks`, and `perf_engine` counters.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn write_wave2(row: &mut Row<'_>) {
    row.text("w2", "on");
    if super::pres_hooks::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::pres_hooks::fields);
    }
    if super::m2_bypasses::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::m2_bypasses::fields);
    }
    if super::m3_bypasses::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::m3_bypasses::fields);
    }
    if super::oos_stride::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::oos_stride::fields);
    }
    if super::bubble_remerge::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::bubble_remerge::fields);
    }
    x4::perf_hooks::write_rows(row);
}

#[cfg(test)]
mod tests {
    use x4::Row;

    use super::{OPTIONAL_ROOM_GUARD, append_whole, write, write_wave2};

    /// Verify `append_whole` rolls back any overflowing section so `STATUS_ROW_CUT` never fires.
    #[test]
    fn append_whole_never_cuts_row() {
        let mut buf = [0u8; 128];
        let mut row = Row::begin(&mut buf);
        row.text("bg", "on");
        let before = row.len();
        append_whole(&mut row, OPTIONAL_ROOM_GUARD, |r| {
            for i in 0..24u64 {
                r.u64("overflow_field", i);
            }
        });
        assert!(row.fits());
        assert_eq!(row.len(), before);
        assert_eq!(row.finish(), before);
    }

    /// Verify `rows::write` always fits cleanly inside the 2048-byte `BACKGROUND` status buffer.
    #[test]
    fn background_row_fits_within_2048_bytes() {
        let mut buf = [0u8; 2048];
        let mut row = Row::begin(&mut buf);
        write(&mut row);
        assert!(row.fits());
        assert!(row.len() < buf.len());
    }

    /// Verify `rows::write_wave2` emits a compact `w2=on` row that never cuts inside 2048 bytes.
    #[test]
    fn wave2_row_fits_within_2048_bytes() {
        let mut buf = [0u8; 2048];
        let mut row = Row::begin(&mut buf);
        write_wave2(&mut row);
        assert!(row.fits());
        assert!(row.len() < buf.len());
    }
}

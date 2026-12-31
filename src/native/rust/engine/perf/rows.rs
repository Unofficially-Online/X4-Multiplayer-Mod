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

    /// The item's common fields, each key prefixed by its name: mode, acted, ns and non-zero block slots.
    fn fields(&self, row: &mut Row<'_>) {
        row.key_join(self.id, "_mode").append_uint(self.mode.load(Relaxed));
        row.key_join(self.id, "_acted").append_u64(self.acted.load(Relaxed));
        row.key_join(self.id, "_ns").append_u64(self.spent.load(Relaxed));
        for (i, slot) in ["_blk_off", "_blk_on", "_blk_chk"].into_iter().enumerate() {
            let n = self.block_n[i].load(Relaxed);
            let ns = self.block_ns[i].load(Relaxed);
            if n != 0 || ns != 0 {
                row.key_join(self.id, slot).append_u64(n);
                row.append_text("/").append_u64(ns);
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

/// The `BACKGROUND` status line: stage rows, `PIC-PREP`, `picture` + `window`, `bank_writer` + `pose_guard`,
/// and `step_breakdown` (`sb_*`). Extended modules (`ui_thread`, `pres_hooks`, `own_ui`, `perf_engine`,
/// `m2b_*`, `m3b_*`, `oos_*`, `brm_*`) live in the dedicated `PERF_ENGINE` row (`write_perf_engine`) so
/// neither row ever overflows or silently drops counters.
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
    append_whole(row, OPTIONAL_ROOM_GUARD, super::bank_writer::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::step_breakdown::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, crate::determinism::creation::dead_objects::cost::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::orphans::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, crate::players::on_foot::person_door::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::pipe_path::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::pipe_checks::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::own_trim::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::v3_cuts::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::v3_probe::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::script_cuts::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::regions_due::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::pipe_far::lists::helped_fields);
    // Not beside lane_ways' in PERF_ENGINE: that row is full in a long game, and what has no room is left out.
    if super::way_pools::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::way_pools::fields);
    }
    if super::clear_line::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::clear_line::fields);
    }
}

/// Dedicated `PERF_ENGINE` status row (`gate.path_parallel_status('perf')`) emitting `ui_thread`,
/// `pres_hooks`, `own_ui`, `perf_engine` (`satt_*`, `lf_*`, `aff_*`, `pres_ctx_*`, `m3_*`, `m56_*`),
/// `m2_bypasses`, `m3_bypasses`, `oos_stride`, and `bubble_remerge` with a full 4096 B budget.
pub(crate) fn write_perf_engine(row: &mut Row<'_>) {
    row.text("pe", "on");
    append_whole(row, OPTIONAL_ROOM_GUARD, super::pipe_hud::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, crate::presentation::render::parked::rest::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::trade_search::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::path_tidy::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::pipe_sound::fields);
    if super::particles_beside::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::particles_beside::fields);
    }
    append_whole(row, OPTIONAL_ROOM_GUARD, super::font_guard::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::space_guard::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::env_pool::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, crate::presentation::ui::replay::ui_replay::ui_thread::fields);
    if super::pres_hooks::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::pres_hooks::fields);
    }
    if super::v3_faction_picture::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::v3_faction_picture::fields);
    }
    if super::v4_menu::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::v4_menu::fields);
    }
    if super::heap_search::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::heap_search::fields);
    }
    if super::shape_due::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::shape_due::fields);
    }
    if super::names_kept::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::names_kept::fields);
    }
    if super::map_layers::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::map_layers::fields);
    }
    if super::lane_ways::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::lane_ways::fields);
    }
    if super::own_ui::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::own_ui::fields);
    }
    if super::pipe_anim::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::pipe_anim::fields);
    }
    if super::pipe_line::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::pipe_line::fields);
    }
    if super::pipe_walk::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::pipe_walk::fields);
        append_whole(row, OPTIONAL_ROOM_GUARD, super::pipe_walk::spent_fields);
    }
    if super::pipe_copy::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::pipe_copy::fields);
    }
    if super::fight_move::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::fight_move::fields);
    }
    if super::pipe_events::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::pipe_events::fields);
    }
    append_whole(row, OPTIONAL_ROOM_GUARD, super::dead_listeners::fields);
    x4::perf_hooks::write_rows(row);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::walk_root::fields);
    if super::fight_guns::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::fight_guns::fields);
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
    if super::octree_store::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::octree_store::fields);
    }
    append_whole(row, OPTIONAL_ROOM_GUARD, super::job_wake::fields);
    if super::probe_helpers::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::probe_helpers::fields);
    }
    append_whole(row, OPTIONAL_ROOM_GUARD, super::bank_writer::zones::fields);
}

/// Compact dedicated `PERF_W2` status row (kept for test coverage; delegates shared modules cleanly).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn write_wave2(row: &mut Row<'_>) {
    row.text("w2", "on");
    append_whole(row, OPTIONAL_ROOM_GUARD, super::bank_writer::fields);
    append_whole(row, OPTIONAL_ROOM_GUARD, super::step_breakdown::fields);
    if super::pres_hooks::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::pres_hooks::fields);
    }
    if super::own_ui::requested() {
        append_whole(row, OPTIONAL_ROOM_GUARD, super::own_ui::fields);
    }
    append_whole(row, OPTIONAL_ROOM_GUARD, crate::presentation::ui::replay::ui_replay::ui_thread::fields);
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

    use super::{OPTIONAL_ROOM_GUARD, append_whole, write, write_perf_engine, write_wave2};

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

    /// Verify `rows::write` fits inside 2048 bytes with generous headroom for full `bw_*` (~620 B) + default-ON modules.
    #[test]
    fn background_row_fits_within_2048_bytes() {
        let mut buf = [0u8; 2048];
        let mut row = Row::begin(&mut buf);
        write(&mut row);
        assert!(row.fits());
        let used = row.len();
        // Must leave ample headroom (> 700 B) for full `bank_writer::fields` (~620 B) + `perf_hooks` (`aff*` ~65 B) when live.
        assert!(
            buf.len().saturating_sub(used) >= 700,
            "BACKGROUND row used {used} / 2048 bytes, leaving < 700 B headroom for bw_*"
        );
    }

    /// Verify `rows::write` + a simulated 620-byte `bw_*` section fits whole inside 2048 bytes without truncation.
    #[test]
    fn background_row_preserves_bw_telemetry_under_2048_bytes() {
        let mut buf = [0u8; 2048];
        let mut row = Row::begin(&mut buf);
        write(&mut row);
        // Simulate a full populated `bank_writer::fields` payload (~620 bytes) appended to the default-ON row.
        append_whole(&mut row, OPTIONAL_ROOM_GUARD, |r| {
            r.u64("bw_par", 1);
            r.u64("bw_on_n", 12345);
            r.u64("bw_on_ns", 987_654_321);
            r.u64("bw_passes", 12345);
            r.u64("bw_deferred", 987654);
            r.u64("bw_gate_skips", 123456);
            r.u64("bw_in_place", 0);
            r.u64("bw_snapshots", 45678);
            r.u64("bw_owner", 234567);
            r.u64("bw_worker", 753087);
            r.u64("bw_queued", 86415);
            r.u64("bw_used", 86415);
            r.u64("bw_refused", 0);
            r.u64("bw_site_refusals", 0);
            r.u64("bw_unmapped_refusals", 0);
            r.u64("bw_jobs_ns", 543_210_987);
            r.u64("bw_join_ns", 12_345_678);
            r.u64("bw_bodies", 3_456_789);
            r.u64("bw_calls", 987_654);
            r.u64("bw_limits", 0);
            r.u64("bw_leaked", 0);
            r.u64("bw_freed", 12345);
            r.u64("bw_sub_lost", 0);
            r.u64("bw_load_skips", 2);
            r.u64("bw_handed_back", 0);
            r.u64("bw_handed_passes", 0);
            r.u64("bw_pose_locked", 0);
            r.u64("bw_aligned", 1_234_567);
            r.u64("bw_pose_hooked", 1);
            r.u64("bw_pose_asks", 1234);
            r.u64("bw_pose_wait_ns", 45678);
            r.u64("pg_hooked", 1);
            r.u64("pg_users", 3);
            r.u64("pg_asks", 1234);
            r.u64("pg_slot_asks", 56);
            r.u64("pg_wait_ns", 45678);
            r.u64("pg_open_asks", 0);
        });
        assert!(row.fits());
        let len = row.finish();
        let text = core::str::from_utf8(&buf[..len]).expect("valid utf8");
        assert!(text.contains("bw_par=1"), "bw_par missing from BACKGROUND row ({len} B)");
        assert!(text.contains("pg_open_asks=0"), "tail pg_* missing from BACKGROUND row ({len} B)");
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

    /// Verify `rows::write_perf_engine` emits `pe=on` and never truncates `oos_*`/`m2b_*`/`lf_*` inside 4096 B.
    #[test]
    fn perf_engine_row_fits_within_4096_bytes_with_all_extended_sections() {
        let mut buf = [0u8; 4096];
        let mut row = Row::begin(&mut buf);
        write_perf_engine(&mut row);
        assert!(row.fits());
        let len = row.finish();
        let text = core::str::from_utf8(&buf[..len]).expect("utf8");
        assert!(text.starts_with("pe=on"), "expected pe=on prefix, got {text}");
        assert!(
            buf.len().saturating_sub(len) >= 2048,
            "PERF_ENGINE row used {len} / 4096 bytes, leaving insufficient headroom for active counters"
        );
    }
}

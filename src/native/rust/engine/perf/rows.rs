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

/// Bytes kept free behind the parts: 28 for the field that counts those left out, the rest for the row's name and step
/// before them, for X4's log cuts the whole line. (MEASURED, s81b-long: the last number of 125 rows of 242 was cut in two.)
const LEFT_OUT_ROOM: usize = 72;

/// The parts of a row, each whole or not at all, and how many had no room: a reader that misses a field sees why.
struct Parts<'row, 'out> {
    /// The row they go into.
    row: &'row mut Row<'out>,
    /// How many had no room so far.
    left_out: u32,
}

impl Parts<'_, '_> {
    /// One more part.
    fn add(&mut self, emit: impl FnOnce(&mut Row<'_>)) {
        let mark = self.row.mark();
        let fits = self.row.has_room(OPTIONAL_ROOM_GUARD) && {
            emit(self.row);
            self.row.keep_whole_or_clear(mark, LEFT_OUT_ROOM)
        };
        self.left_out += u32::from(!fits);
    }
}

/// The `PERF_ENGINE` status row (`gate.path_parallel_status('perf')`). In a game whose sectors have owners it is the
/// owners' alone, for their counters fill it: such a game is judged by them. The other modules are then in `PERF_MODULES`.
pub(crate) fn write_perf_engine(row: &mut Row<'_>) {
    row.text("pe", "on");
    let mut parts = Parts { row, left_out: 0 };
    if super::sector_owner::requested() {
        parts.add(super::sector_owner::clock::fields);
        parts.add(super::sector_owner::fields);
        parts.add(super::sector_owner::told_fields);
        parts.add(super::sector_owner::thing_fields);
        parts.add(super::sector_owner::berth_fields);
        parts.add(super::sector_owner::events::kinds);
    } else {
        modules(&mut parts);
        parts.add(super::sector_owner::by_sector::fields); // else in `PERF_YOUNG`
        parts.add(super::sector_owner::by_scene::fields);
    }
    let Parts { row, left_out } = parts;
    row.uint("pe_left_out", left_out);
}

/// The `PERF_REST` status row (`gate.path_parallel_status('rest')`): in a game whose sectors have owners the counters of
/// theirs that came when `PERF_ENGINE` was full. Empty in every other game.
pub(crate) fn write_perf_rest(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("pr", "on");
    let mut parts = Parts { row, left_out: 0 };
    parts.add(super::sector_owner::job_ship_fields);
    parts.add(super::sector_owner::galaxy_fields);
    parts.add(super::sector_owner::deeds::fields);
    parts.add(super::sector_owner::all_job_fields);
    parts.add(super::sector_owner::asked::fields);
    let Parts { row, left_out } = parts;
    row.uint("pr_left_out", left_out);
}

/// The `PERF_MODULES` status row (`gate.path_parallel_status('modules')`): the modules `PERF_ENGINE` has no room for in a
/// game whose sectors have owners. They stood behind the owners' in `PERF_REST` until 0556, and from step 900 on that row
/// was full (MEASURED): the ways' and the probes' counters were left out of it. Empty in every other game.
pub(crate) fn write_perf_modules(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("pq", "on");
    let mut parts = Parts { row, left_out: 0 };
    modules(&mut parts);
    let Parts { row, left_out } = parts;
    row.uint("pq_left_out", left_out);
}

/// The `PERF_MORE` status row (`gate.path_parallel_status('more')`): the owners' newer counters, for which `PERF_REST` has
/// no room: X4's log cuts a line at 8,191 letters, and a part that has no room is left out whole. Empty in every other game.
pub(crate) fn write_perf_more(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("pm", "on");
    let mut parts = Parts { row, left_out: 0 };
    parts.add(super::sector_owner::more_fields);
    parts.add(super::sector_owner::kinds::fields);
    let Parts { row, left_out } = parts;
    row.uint("pm_left_out", left_out);
}

/// The `PERF_NEWER` status row (`gate.path_parallel_status('newer')`): the owners' counters since `PERF_MORE` is nearly full;
/// new ones go here. A part is whole or left out, and `more_fields` is one part: with these in it a long game's row would
/// have lost them all. Empty in every other game.
pub(crate) fn write_perf_newer(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("pw", "on");
    let mut parts = Parts { row, left_out: 0 };
    parts.add(super::sector_owner::newer_fields);
    if super::fight_move::owned::requested() {
        parts.add(super::fight_move::owned::fields);
    }
    // On by default since `PERF_REST` is full: there it would put others out.
    parts.add(super::trade_search::fields);
    let Parts { row, left_out } = parts;
    row.uint("pw_left_out", left_out);
}

/// The `PERF_LAST` status row (`gate.path_parallel_status('last')`): the second half of the owners' newest counters, and
/// what scripts heard and looked at, for which `PERF_ENGINE` had no room in most rows. Empty in every other game.
pub(crate) fn write_perf_last(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("pl", "on");
    let mut parts = Parts { row, left_out: 0 };
    parts.add(super::sector_owner::last_fields);
    parts.add(super::sector_owner::events::fields);
    parts.add(super::sector_owner::looks::fields);
    parts.add(super::sector_owner::news::fields);
    let Parts { row, left_out } = parts;
    row.uint("pl_left_out", left_out);
}

/// The `PERF_NEAR` status row (`gate.path_parallel_status('near')`): the owners' counters of what stands or flies near a
/// player, and what scripts heard and looked at by kinds. Nearly full: new ones go into `PERF_FRESH`.
/// Empty in every other game.
pub(crate) fn write_perf_near(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("pn", "on");
    let mut parts = Parts { row, left_out: 0 };
    parts.add(super::sector_owner::place_fields);
    // These two had no room in `PERF_ENGINE` after a thousand steps of a long game.
    parts.add(super::sector_owner::looks::kinds);
    parts.add(super::sector_owner::news::kinds);
    let Parts { row, left_out } = parts;
    row.uint("pn_left_out", left_out);
}

/// The `PERF_HANDS` status row (`gate.path_parallel_status('hands')`): the owners' counters of what players do, sit in and
/// learn. Nearly full: new ones go into `PERF_FRESH`. Empty in every other game.
pub(crate) fn write_perf_hands(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("ph", "on");
    let mut parts = Parts { row, left_out: 0 };
    parts.add(super::sector_owner::player_fields);
    let Parts { row, left_out } = parts;
    row.uint("ph_left_out", left_out);
}

/// The `PERF_LATEST` status row (`gate.path_parallel_status('latest')`): the owners' newer counters, whatever they are about.
/// Nearly full: new ones go into `PERF_FRESH`. Empty in every other game.
pub(crate) fn write_perf_latest(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("pt", "on");
    let mut parts = Parts { row, left_out: 0 };
    parts.add(super::sector_owner::latest_fields);
    let Parts { row, left_out } = parts;
    row.uint("pt_left_out", left_out);
}

/// The `PERF_NEWEST` status row (`gate.path_parallel_status('newest')`): the owners' newer counters, whatever they are about.
/// Nearly full: new ones go into `PERF_FRESH`. Empty in every other game.
pub(crate) fn write_perf_newest(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("px", "on");
    let mut parts = Parts { row, left_out: 0 };
    parts.add(super::sector_owner::newest_fields);
    let Parts { row, left_out } = parts;
    row.uint("px_left_out", left_out);
}

/// The `PERF_YOUNG` status row (`gate.path_parallel_status('young')`): the owners' newer counters, whatever they are about.
/// Nearly full: new ones go into `PERF_FRESH`. Empty in every other game.
pub(crate) fn write_perf_young(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("py", "on");
    let mut parts = Parts { row, left_out: 0 };
    parts.add(super::sector_owner::young_fields);
    parts.add(super::sector_owner::by_sector::fields); // both only with X4MP_BY_SECTOR=1
    parts.add(super::sector_owner::by_scene::fields);
    let Parts { row, left_out } = parts;
    row.uint("py_left_out", left_out);
}

/// The `PERF_FRESH` status row (`gate.path_parallel_status('fresh')`): the owners' newer counters, whatever they are about.
/// New ones go into `PERF_SINCE`. Empty in every other game.
pub(crate) fn write_perf_fresh(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("pz", "on");
    let mut parts = Parts { row, left_out: 0 };
    parts.add(super::sector_owner::fresh_fields);
    parts.add(crate::determinism::creation::world_created::rows_fields);
    let Parts { row, left_out } = parts;
    row.uint("pz_left_out", left_out);
}

/// The `PERF_SINCE` status row (`gate.path_parallel_status('since')`): the owners' newer counters, whatever they are about.
/// Behind them the guns' (`fg_`, `fb_`), for which `PERF_REST` has no room. New ones go into `PERF_NEXT`. Empty in every other
/// game.
pub(crate) fn write_perf_since(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("pv", "on");
    let mut parts = Parts { row, left_out: 0 };
    parts.add(super::sector_owner::since_fields);
    if super::fight_guns::requested() {
        parts.add(super::fight_guns::fields);
    }
    let Parts { row, left_out } = parts;
    row.uint("pv_left_out", left_out);
}

/// The `PERF_NEXT` status row (`gate.path_parallel_status('next')`): the owners' newest counters, whatever they are about. New
/// ones come here. Empty in every other game.
pub(crate) fn write_perf_next(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("pj", "on");
    let mut parts = Parts { row, left_out: 0 };
    parts.add(super::sector_owner::next_fields);
    let Parts { row, left_out } = parts;
    row.uint("pj_left_out", left_out);
}

/// The `PERF_NOW` status row (`gate.path_parallel_status('now')`): the owners' counters before those. New ones go into
/// `PERF_NEXT`. Empty in every other game.
pub(crate) fn write_perf_now(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("pk", "on");
    let mut parts = Parts { row, left_out: 0 };
    parts.add(super::sector_owner::now_fields);
    parts.add(super::pipe_path::update_marks::fields);
    let Parts { row, left_out } = parts;
    row.uint("pk_left_out", left_out);
}

/// The `PERF_UNLIKE` status row (`gate.path_parallel_status('unlike')`): the owners' counters of what is found otherwise on
/// another PC and put right. Nearly full: new ones go into `PERF_FRESH`. Empty in every other game.
pub(crate) fn write_perf_unlike(row: &mut Row<'_>) {
    if !super::sector_owner::requested() {
        return;
    }
    row.text("pu", "on");
    let mut parts = Parts { row, left_out: 0 };
    parts.add(super::sector_owner::unlike_fields);
    let Parts { row, left_out } = parts;
    row.uint("pu_left_out", left_out);
}

/// Every module but the sectors' owners.
fn modules(parts: &mut Parts<'_, '_>) {
    // First: the row is full in a game with sharing, and whoever comes late is left out of it.
    if super::fight_move::requested() {
        parts.add(super::fight_move::fields);
    }
    parts.add(super::pipe_hud::fields);
    parts.add(super::part_lists::fields);
    if !super::sector_owner::requested() {
        parts.add(super::trade_search::fields); // else in `PERF_NEWER`
    }
    parts.add(super::safe_place::fields);
    parts.add(super::path_tidy::fields);
    parts.add(super::v3_events::fields);
    parts.add(super::v3_events::seen_fields);
    parts.add(super::v3_events::touches::fields);
    if super::helpers::requested() {
        parts.add(super::helpers::fields);
    }
    parts.add(super::pipe_sound::fields);
    if super::particles_beside::requested() {
        parts.add(super::particles_beside::fields);
    }
    parts.add(super::traffic_early::fields);
    parts.add(crate::determinism::flight::spline_phase::beside::fields);
    parts.add(crate::determinism::navigation::path_transforms::places_kept::fields);
    parts.add(super::font_guard::fields);
    parts.add(super::space_guard::fields);
    parts.add(super::env_pool::fields);
    parts.add(crate::presentation::render::parked::rest::fields);
    parts.add(crate::presentation::ui::replay::ui_replay::ui_thread::fields);
    if super::pres_hooks::requested() {
        parts.add(super::pres_hooks::fields);
    }
    if super::v3_faction_picture::requested() {
        parts.add(super::v3_faction_picture::fields);
    }
    if super::v4_menu::requested() {
        parts.add(super::v4_menu::fields);
    }
    if super::ui_render_fast::requested() {
        parts.add(super::ui_render_fast::fields);
    }
    if super::heap_search::requested() {
        parts.add(super::heap_search::fields);
    }
    if super::cam_cull::requested() {
        parts.add(super::cam_cull::fields);
    }
    if super::particles_early::requested() {
        parts.add(super::particles_early::fields);
    }
    if super::step_gap::requested() {
        parts.add(super::step_gap::fields);
    }
    if super::shape_due::requested() {
        parts.add(super::shape_due::fields);
    }
    if super::names_kept::requested() {
        parts.add(super::names_kept::fields);
    }
    if super::map_layers::requested() {
        parts.add(super::map_layers::fields);
    }
    if super::lane_ways::requested() {
        parts.add(super::lane_ways::fields);
        parts.add(super::way_pools::fields);
        parts.add(super::clear_line::fields);
    }
    if super::own_ui::requested() {
        parts.add(super::own_ui::fields);
    }
    if super::pipe_anim::requested() {
        parts.add(super::pipe_anim::fields);
    }
    if super::pipe_line::requested() {
        parts.add(super::pipe_line::fields);
    }
    if super::pipe_walk::requested() {
        parts.add(super::pipe_walk::fields);
        parts.add(super::pipe_walk::spent_fields);
    }
    if super::pipe_copy::requested() {
        parts.add(super::pipe_copy::fields);
    }
    if super::map_profile::requested() {
        parts.add(super::map_profile::fields);
    }
    if super::battle_avoid::requested() {
        parts.add(super::battle_avoid::fields);
    }
    if super::pipe_events::requested() {
        parts.add(super::pipe_events::fields);
    }
    parts.add(super::dead_listeners::fields);
    parts.left_out += x4::perf_hooks::write_rows(parts.row);
    parts.add(super::walk_root::fields);
    if super::fight_guns::requested() && !super::sector_owner::requested() {
        parts.add(super::fight_guns::fields);
    }
    if super::m2_bypasses::requested() {
        parts.add(super::m2_bypasses::fields);
    }
    if super::m3_bypasses::requested() {
        parts.add(super::m3_bypasses::fields);
    }
    if super::oos_stride::requested() {
        parts.add(super::oos_stride::fields);
    }
    if super::bubble_remerge::requested() {
        parts.add(super::bubble_remerge::fields);
    }
    if super::octree_store::requested() {
        parts.add(super::octree_store::fields);
    }
    parts.add(super::job_wake::fields);
    parts.add(super::bank_writer::zones::fields);
    if super::probe_helpers::requested() {
        parts.add(super::probe_helpers::fields);
    }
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
    extern crate std;

    use std::format;

    use x4::Row;

    use super::{OPTIONAL_ROOM_GUARD, Parts, append_whole, write, write_perf_engine, write_wave2};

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

    /// A part without room is left out whole, the next one still comes, and there is always room to say so.
    #[test]
    fn what_is_left_out_is_counted() {
        for size in 100..400 {
            let mut buf = [0u8; 400];
            let mut row = Row::begin(&mut buf[..size]);
            row.text("pe", "on");
            let mut parts = Parts { row: &mut row, left_out: 0 };
            parts.add(|r| {
                r.uint("first", 1);
            });
            parts.add(|r| {
                for i in 0..20u64 {
                    r.u64("long_one", i);
                }
            });
            parts.add(|r| {
                r.uint("last", 3);
            });
            let left_out = parts.left_out;
            row.uint("pe_left_out", left_out);
            assert!(row.fits(), "{size}");
            let length = row.finish();
            let text = core::str::from_utf8(&buf[..length]).expect("text");
            assert!(
                text.starts_with("pe=on first=1 ") && text.ends_with(&format!(" pe_left_out={left_out}")),
                "{text}"
            );
            assert_eq!(
                left_out,
                u32::from(!text.contains("long_one=19")) + u32::from(!text.contains("last=3")),
                "{text}"
            );
            assert!(text.contains("long_one=0 ") == text.contains("long_one=19"), "{text}");
        }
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

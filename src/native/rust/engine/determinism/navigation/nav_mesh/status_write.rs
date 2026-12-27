//! The mesh probe's status in display order. The caller holds the worker lock throughout.
use x4::Row;

use super::c_api as c;
use super::types::{ARRIVED, ASYNC, FORCED, OBSERVE, SYNC};

/// Use the fallback names even if a status dump observes an unknown mode or gate.
fn builds(row: &mut Row<'_>) {
    let mode = match c::mode.get() {
        ASYNC => "async",
        SYNC => "sync",
        OBSERVE => "observe",
        _ => "off",
    };
    row.text("mode", mode);
    row.int("installed", c::installed.get());
    row.u64("frame", c::issued());
    row.u64("generated", c::generated.get());
    row.u64("regenerated", c::regenerated.get());
    row.u64("join_builds", c::join_builds.get());
    row.u64("free_builds", c::free_builds.get());
    row.u64("waited", c::waited.get());
    let gate = match c::gate.get() {
        ARRIVED => "arrived",
        FORCED => "forced",
        _ => "wait",
    };
    row.text("gate", gate);
    row.u64("gated", c::gated.get());
    row.u64("pre_gate", c::pre_gate.get());
    row.u64("deferrals", c::deferrals.get());
    row.u64("held_deferred", c::held_deferred.get());
    row.int("held", c::held.get());
    row.int("closed", c::closed.get());
}

/// Join timing, thread-local state and the receipt shared with admission.
fn joins(row: &mut Row<'_>) {
    row.u64("joins", c::joins.get());
    row.u64("join_passes", c::join_passes.get());
    row.u64("join_us", c::join_us.get());
    row.u64("max_join_us", c::max_join_us.get());
    row.u64("build_us", c::build_us.get());
    row.u64("max_build_us", c::max_build_us.get());
    row.u64("last_pending", c::last_pending.get());
    row.u64("max_pending", c::max_pending.get());
    row.u64("tls_set", c::tls_set.get());
    row.u64("tls_inits", c::tls_inits.get());
    row.u64("tls_missing", c::tls_missing.get());
    row.key("receipt").append_u64(c::receipt_builds.get()).append_text("/").append_hex64(c::receipt.get());
    row.u64("unkeyed", c::unkeyed.get());
    row.u64("gone", c::gone.get());
    row.u64("ended", c::ended.get());
    row.u64("slots_quiet", c::slots_quiet.get());
    row.u64("released", c::released.get());
    row.i64("rows", c::rows());
    row.int("restored", c::restored.get());
}

/// Group consecutive counters into one colon-separated field.
fn group(row: &mut Row<'_>, key: &str, first: u64, rest: &[u64]) {
    row.u64(key, first);
    for &value in rest {
        row.append_text(":").append_u64(value);
    }
}

/// The names follow the worker state enum in state.h.
fn background(row: &mut Row<'_>) {
    let names = [
        "native",
        "run",
        "parked",
        "take_wait",
        "build_wait",
        "deferred",
        "snapshot",
        "background",
        "release_wait",
        "releasing",
    ];
    row.text("thread", names.get(c::thread_state.get() as usize).unwrap_or(&"?"));
    group(row, "async", c::async_builds.get(), &[c::async_inline.get()]);
    row.u64("release", if c::active.get() != 0 { c::release_tick.get() } else { 0 });
    group(row, "stalls", c::stalls.get(), &[c::stall_us.get(), c::max_stall_us.get()]);
    group(row, "gather_us", c::gather_total_us.get(), &[c::max_gather_us.get()]);
    group(row, "merged", c::merges.get(), &[c::merged.get()]);
    group(row, "tiles", c::tiles_swapped.get(), &[c::tiles_dropped.get(), c::tiles_failed.get()]);
    row.u64("max_k", c::max_k.get());
    row.u64("wait_us", c::wait_us.get());
    row.u64("flushed", c::flushed.get());
    row.int("window", c::win_on.get());
    row.append_text(":").append_u64(c::win_from.get());
    row.append_text(":").append_u64(c::win_until.get());
    row.u64("resets", c::resets.get());
}

/// The nine model parameters precede the hash, which also covers pose and release mode.
fn model(row: &mut Row<'_>) {
    let m = c::model.get();
    row.uint("model", m.base_us);
    for v in [m.geom_us, m.tile_us, m.safety_pct, m.kmin, m.kmax, m.sync_us, m.coalesce, m.pair_us] {
        row.append_text(":").append_uint(v);
    }
    row.append_text("/").append_hex_digits(super::model_read::hash(), 8);
    row.text("pose", if c::pose_sim.get() != 0 { "sim" } else { "stock" });
    row.append_text(":").append_u64(c::gathers.get());
    row.append_text(":").append_u64(c::gathers_native.get());
    row.append_text(":").append_u64(c::pose_links.get());
    row.append_text(":").append_u64(c::pose_parts.get());
    row.append_text(":").append_u64(c::pose_failed.get());
    row.int("watch", c::watch_on.get());
    row.append_text(":").append_i64(c::request_rows());
    row.append_text(":").append_i64(c::geometry_rows());
}

/// Agreement, injected delay and the last known failure.
fn agreement(row: &mut Row<'_>) {
    row.text("release_mode", if c::agreed.get() != 0 { "agreed" } else { "model" });
    group(row, "agreed", c::agreements.get(), &[c::agree_wait.get(), c::agree_max_wait.get()]);
    row.u64("waiting", c::ag_take.get());
    row.u64("capped", c::agree_capped.get());
    row.u64("flushed_agreed", c::agree_flushed.get());
    row.u64("unheard", c::agree_unheard.get());
    row.u64("admissions", c::agree_admissions.get());
    row.u64("reports", c::agree_reports.get());
    row.hex("silent", c::agree_silent.get());
    row.int("slow", c::slow_ms()).append_text(":").append_u64(c::slowed.get());
    row.ctext("stage", c::stage());
    row.i64("failures", c::failures());
}

/// Emit the fields even when a short output buffer is already full.
pub fn write(row: &mut Row<'_>) {
    builds(row);
    joins(row);
    background(row);
    model(row);
    agreement(row);
}

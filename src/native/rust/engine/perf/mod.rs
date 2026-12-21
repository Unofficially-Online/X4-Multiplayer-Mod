//! Performance work of the perf lanes (RESHAPE\PERF-GOAL.md): new Rust modules that reach X4 through existing seams.
//! A module of this folder is `pub mod <name>;` below, its files in `<name>/` (docs/NATIVE-RUST.md).
//! Standalone 60 Hz modules live in the sibling `perf_engine` crate (reached through `x4::perf_hooks`).

// Modules (one line each, sorted).
pub(crate) mod background;
pub(crate) mod bank_writer;
pub(crate) mod bubble_remerge;
pub(crate) mod m2_bypasses;
pub(crate) mod m3_bypasses;
pub(crate) mod oos_stride;
pub(crate) mod own_ui;
pub mod picture;
pub(crate) mod pose_guard;
pub(crate) mod pres_hooks;
pub(crate) mod rows;
pub(crate) mod step_breakdown;
pub(crate) mod switches;

/// Advance per-step performance bypasses (`m2_bypasses`, `m3_bypasses`, `oos_stride`, `bubble_remerge`)
/// on the frame thread at the start of every gated simulation step once `boot_phase == 3`.
pub(crate) fn step_begin(tick: u64) {
    if tick == 0 || x4::gate::boot_phase() != 3 {
        return;
    }
    step_breakdown::begin_step(tick);
    if m2_bypasses::requested() {
        let _ = m2_bypasses::ensure_installed();
    }
    if m3_bypasses::requested() {
        let _ = m3_bypasses::ensure_installed();
        m3_bypasses::on_step(tick);
    }
    if oos_stride::requested() {
        let _ = oos_stride::ensure_installed();
        oos_stride::on_step(tick);
    }
    if bubble_remerge::requested() {
        let _ = bubble_remerge::ensure_installed();
        bubble_remerge::on_step(
            tick,
            x4::perf_hooks::satt_is_split(),
            x4::perf_hooks::satt_merges_this_tick(),
        );
    }
}

/// Put back the sites the perf modules own at the gate's stop; false when any site stays armed.
pub(crate) fn restore() -> bool {
    let mut ok = pose_guard::restore();
    ok &= own_ui::restore();
    ok &= m2_bypasses::restore();
    ok &= m3_bypasses::restore();
    ok &= oos_stride::restore();
    ok &= bubble_remerge::restore();
    ok &= pres_hooks::restore();
    ok &= x4::perf_hooks::restore_all();
    ok
}

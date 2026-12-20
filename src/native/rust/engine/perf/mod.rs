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
pub(crate) mod switches;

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

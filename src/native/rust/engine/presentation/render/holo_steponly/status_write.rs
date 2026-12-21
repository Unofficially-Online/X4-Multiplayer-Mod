//! The HOLO_STEPONLY row: "installed= mode= stage= failures= untracked= map_kept= floor=" then per behaviour kind
//! "k<i>_vt= k<i>_drawn= k<i>_skipped= k<i>_us=" (us: microseconds inside X4's preparation, the sum).
use core::sync::atomic::Ordering::Relaxed;

use x4::Row;

use super::state::STATE;

/// Row keys per kind (four kinds).
const KEYS: [[&str; 4]; 4] = [
    ["k0_vt", "k0_drawn", "k0_skipped", "k0_us"],
    ["k1_vt", "k1_drawn", "k1_skipped", "k1_us"],
    ["k2_vt", "k2_drawn", "k2_skipped", "k2_us"],
    ["k3_vt", "k3_drawn", "k3_skipped", "k3_us"],
];

/// The row.
pub fn status(row: &mut Row<'_>) {
    row.int("installed", STATE.installed.load(Relaxed));
    row.uint("mode", STATE.mode.load(Relaxed));
    row.ctext("stage", STATE.stage.get());
    row.u64("failures", STATE.failures.load(Relaxed));
    row.u64("untracked", STATE.untracked.load(Relaxed));
    row.u64("map_kept", STATE.map_kept.load(Relaxed));
    row.u64("floor", STATE.floor.load(Relaxed));
    row.u64("stride", STATE.hud_stride.load(Relaxed));
    row.u64("mstride", STATE.map_stride_now.load(Relaxed));
    let per_us = (STATE.per_ms.load(Relaxed) / 1000).max(1) as u64;
    for (kind, keys) in STATE.kinds.iter().zip(KEYS.iter()) {
        let vt = kind.vt.load(Relaxed);
        if vt == 0 {
            continue;
        }
        row.uint(keys[0], vt);
        row.u64(keys[1], kind.drawn.load(Relaxed));
        row.u64(keys[2], kind.skipped.load(Relaxed));
        row.u64(keys[3], kind.ticks.load(Relaxed) / per_us);
    }
}

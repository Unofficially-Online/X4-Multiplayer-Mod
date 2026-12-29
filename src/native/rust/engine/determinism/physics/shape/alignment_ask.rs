//! What the physics step's early way out (`X4MP_SHAPE_DUE`, `perf/shape_due.rs`) asks of the alignment of the bodies'
//! due times (region_camera/shape.h, rc_shape_update): does it align at all, was its table forgotten, does it know
//! this holder, is the object on a lift.
use x4::Address;

use super::c_api;

/// A key of nobody ("SHAPEDUE"): it lies in the table until the table is forgotten.
const NOBODY: u64 = 0x5348_4150_4544_5545;

/// The table was forgotten since the last question (a join, a new install), or it is full.
pub(crate) fn table_is_new() -> bool {
    c_api::align_first_c(NOBODY) != 0
}

/// Each holder's first refresh is aligned.
pub(crate) fn aligns() -> bool {
    c_api::align_count_c() >= 0
}

/// The table has this holder: asked right after X4's own update of it, whose stub puts it there. False: its object
/// has no key, or the stub is not in X4's code yet. It only looks: a key put in here would be one the stub takes for
/// aligned, and the body would keep the due time its own PC gave it.
pub(crate) fn aligned(runtime: u64, owner: Address, holder: Address) -> bool {
    let key = c_api::align_key_c(runtime, owner, holder);
    key != 0 && c_api::align_known_c(key) != 0
}

/// A lift carries the object: it is refreshed whatever its time.
pub(crate) fn on_a_lift(owner: Address, runtime: u64) -> bool {
    c_api::align_lift_c(owner, runtime) != 0
}

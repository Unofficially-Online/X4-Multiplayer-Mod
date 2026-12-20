//! The X4 facts `perf/own_ui` needs (pose size and test RVA check).
#[cfg(test)]
use x4::data::player_controller::proposed::function::GET_TRANSFORM;

/// Number of 32-bit floats GetTransform writes through its out pointer (highest store at float 14).
pub(super) const POSE_FLOATS: usize = 16;

/// Its 9.00 RVA.
#[cfg(test)]
pub(super) fn rva() -> u32 {
    GET_TRANSFORM.rva
}

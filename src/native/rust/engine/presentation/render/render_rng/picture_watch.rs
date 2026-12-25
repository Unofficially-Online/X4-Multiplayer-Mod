//! The debug-register watch over the picture (`pilot_present/census.h`): whether it is on for this thread, and off and on
//! again around a part of the picture whose reads do not count (`X4MP_V3_FACTION_PICTURE=1`: a map scene).
use super::c_api;

/// The calling thread draws a watched picture now.
pub(crate) fn picture_watched() -> bool {
    c_api::watched() != 0
}

/// The watch off (`false`) or on again for the rest of the picture.
pub(crate) fn picture_watch(on: bool) {
    c_api::watch(i32::from(on));
}

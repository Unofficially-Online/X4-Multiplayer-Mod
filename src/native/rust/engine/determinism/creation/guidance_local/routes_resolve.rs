//! The two rules, read for a stack the runtime IDs' site table calls shared.
use x4::{Address, CText, Ordering};

use super::c_api;
use super::state::STATE;
use super::types::{MODULE_PREFIX, RULE_MD, RULE_NONE, RULE_ROUTE};
use x4::data::guidance;

/// The prefix with its NUL, as C's strncmp reads the module text.
const MODULE_TEXT: &core::ffi::CStr = c"Guidance.";

/// Whether the script RNG frame `frame` is an MD scope of a static cue of the Guidance script (C's glocal_named).
fn named(frame: Address) -> bool {
    c_api::frame_kind(frame) == c_api::FRAME_KIND_MD
        && c_api::frame_name_starts(frame, CText::of(MODULE_TEXT), MODULE_PREFIX.len()) != 0
}

/// The Guidance script runs on this thread: a frame of one of its cues is open. Counts nothing.
pub fn is_script_open() -> bool {
    let is_frame = |frame: &Address| !frame.is_null();
    STATE.on.load(Ordering::SeqCst) != 0
        && x4::os::thread_id() == c_api::ui_thread()
        && core::iter::successors(Some(c_api::current_frame()).filter(is_frame), |frame| {
            Some(c_api::frame_parent(*frame)).filter(is_frame)
        })
        .any(named)
}

/// The rule that routes an allocation with these X4 return addresses (C's glocal_route_of): RULE_ROUTE, RULE_MD
/// or RULE_NONE.
pub fn route_of(frames: &[u32]) -> u32 {
    if STATE.on.load(Ordering::SeqCst) == 0 {
        return RULE_NONE;
    }
    for &frame in frames {
        if frame == guidance::proposed::ROUTE_RETURN {
            STATE.route.fetch_add(1, Ordering::SeqCst);
            return RULE_ROUTE;
        }
    }
    if x4::os::thread_id() != c_api::ui_thread() {
        return RULE_NONE;
    }
    let mut unnamed = false;
    let mut frame = c_api::current_frame();
    while !frame.is_null() {
        if named(frame) {
            STATE.md.fetch_add(1, Ordering::SeqCst);
            return RULE_MD;
        }
        // A frame of the same cue as its owner carries no name of its own; any other MD frame should.
        if c_api::frame_kind(frame) == c_api::FRAME_KIND_MD
            && c_api::frame_name_empty(frame) != 0
            && c_api::frame_state(frame) != c_api::FRAME_STATE_SAME
        {
            unnamed = true;
        }
        frame = c_api::frame_parent(frame);
    }
    if unnamed {
        STATE.unnamed.fetch_add(1, Ordering::SeqCst);
    }
    RULE_NONE
}

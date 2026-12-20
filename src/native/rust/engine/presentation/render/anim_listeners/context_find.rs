//! Who is asking: whether a sequence with waiting listeners is sampled by what a client draws (the render pass, a
//! camera event, or a cache build on the stack). A player's own code is not held: a presentation scope, the UI's
//! Move, a view call and the dispatch of a presentation ID carry a player's actions.
use super::c_api::{self, Frames};
use super::cache_find::under_cache;
use super::state::{SCOPES, STATE};
use super::types::FRAMES;

/// The scope flags' quick answer: no cache build here.
const QUICK_NONE: u32 = 1;
/// The scope flags' quick answer: unknown, compare with the walk.
const QUICK_COMPARE: u32 = 2;
/// The scope flags' quick answer: a cache build is active here.
const QUICK_ACTIVE: u32 = 3;
/// The scope flags' quick answer: unknown, compare with the walk and its flags.
const QUICK_COMPARE_FLAGS: u32 = 4;

/// The render or camera scope, SCOPES for a cache build, else 0 (the simulation's, or not armed)
/// (C: animl_local_context).
pub fn local_context() -> u32 {
    if STATE.installed.get() == 0 {
        return 0;
    }
    let scope = c_api::view_scope();
    if scope == c_api::SCOPE_RENDER || scope == c_api::SCOPE_CAMERA {
        return scope;
    }
    if scope != c_api::SCOPE_NONE || STATE.cache_rule.get() == 0 {
        return 0;
    }
    if crate::perf::bank_writer::in_walk() {
        return SCOPES as u32;
    }
    let quick = if STATE.capture_test.get().is_some() { 0 } else { c_api::scope_flags_quick() };
    if quick == QUICK_NONE {
        return 0;
    }
    if quick == QUICK_ACTIVE {
        return SCOPES as u32; // a cache build is active here ('active')
    }
    let mut frames = [0usize; FRAMES];
    let got = match STATE.capture_test.get() {
        Some(test) => c_api::capture_of_test(test, &mut frames),
        None => c_api::capture_unwind(&mut frames),
    };
    let under = under_cache(&Frames::Ours(&frames[..got]));
    if quick == QUICK_COMPARE || quick == QUICK_COMPARE_FLAGS {
        c_api::scope_flags_compare(u32::from(under), u32::from(quick == QUICK_COMPARE_FLAGS));
    }
    if under { SCOPES as u32 } else { 0 }
}

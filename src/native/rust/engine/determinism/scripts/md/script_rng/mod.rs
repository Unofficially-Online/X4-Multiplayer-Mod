//! Script RNG: every AI script and MD cue entry draws from its own keyed stream, the same on every PC. A scope
//! saves the thread's word and sets it to lockstep_seed(domain + source, tick, owner, stream, ordinal, detail);
//! leaving puts it back. Owners are saved or created IDs (AI) or the key of the static cue's path (MD). Arming,
//! restore and the status row stay in md/script_rng_hooks.h. C: determinism/scripts/md/script_rng.h (with
//! cue_identity.h and random/rng_steps.h); card RESHAPE/inventory/port/cards/determinism-scripts-md-script_rng.md.
mod c_api;
mod cues_resolve;
mod keys_compute;
mod lua_export;
mod memory_read;
mod owners_resolve;
mod row_write;
mod scope_restore;
mod scope_set;
mod self_time_count;
mod state;
mod tallies_count;
mod types;

use x4::Address;
use x4::c::c_char;

/// The cue whose actions run on this thread and the step they began in, None outside one.
pub(crate) fn open_cue() -> Option<(Address, u64)> {
    let frame = c_api::frame(c_api::current_frame())?;
    let cue = Address::new(frame.id.local.get());
    (frame.id.kind.get() == types::KIND_MD && !cue.is_null()).then(|| (cue, frame.tick.get()))
}

/// The key of whose script or cue runs on this thread, and its name; None outside one.
pub(crate) fn running() -> Option<(u64, [c_char; types::NAME_BYTES])> {
    name_running();
    let frame = c_api::frame(c_api::current_frame())?;
    Some((frame.id.owner.get(), frame.id.name.get()))
}

/// The script that runs on this thread gets its name back when its frame was opened without one (part DICE of
/// X4MP_SCRIPT_CUTS). Whoever reads the running frame's name asks this first.
pub(crate) fn name_running() {
    if let Some(frame) = c_api::frame(c_api::current_frame())
        && frame.id.kind.get() == types::KIND_AI
        && frame.id.name.at(0) == 0
        && x4::gate::on_frame_thread()
    {
        owners_resolve::fill_ai_name(&frame.id);
    }
}

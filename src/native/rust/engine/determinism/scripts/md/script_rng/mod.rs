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

/// The cue whose actions run on this thread and the step they began in, None outside one.
pub(crate) fn open_cue() -> Option<(Address, u64)> {
    let frame = c_api::frame(c_api::current_frame())?;
    let cue = Address::new(frame.id.local.get());
    (frame.id.kind.get() == types::KIND_MD && !cue.is_null()).then(|| (cue, frame.tick.get()))
}

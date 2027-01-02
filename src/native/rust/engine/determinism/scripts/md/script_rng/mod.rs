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
use x4::c::{Opaque, c_char};

/// A scope's owner `owner` stands for somebody without a name on every PC.
pub(crate) const fn has_no_name(owner: u64) -> bool {
    owner == types::UNMAPPED_OWNER || owner == types::UNMAPPED_APART
}

/// This thread's open scopes, the running one first.
fn open_scopes() -> impl Iterator<Item = &'static types::Frame> {
    core::iter::successors(c_api::frame(c_api::current_frame()), |frame| c_api::frame(frame.parent.get()))
}

/// Whose script runs.
pub(crate) enum Running {
    /// The mission script at this address.
    Mission(usize),
    /// The script with this context, of a ship or a station.
    Ship(usize),
}

/// The script that runs on this thread, the innermost one.
pub(crate) fn running() -> Option<Running> {
    open_scopes().find_map(|frame| match frame.id.kind.get() {
        types::KIND_AI => Some(Running::Ship(frame.id.local.get())),
        types::KIND_MD => Some(Running::Mission(frame.id.local.get())),
        _ => None,
    })
}

/// The scope `scope`: the portable key of whose script runs in it (0: it has none), and what its dice begin with.
pub(crate) fn scope_dice(scope: usize) -> Option<[u64; 2]> {
    let frame = c_api::frame(Opaque::of_value(scope))?;
    Some([frame.id.owner.get(), frame.key.get()])
}

/// How many scripts are open on this thread, one in the other: `running` and what called it.
pub(crate) fn scripts_open() -> usize {
    open_scopes().filter(|frame| matches!(frame.id.kind.get(), types::KIND_AI | types::KIND_MD)).count()
}

/// The key of the path of the mission script at `cue`, the same on every PC; None when it has none.
pub(crate) fn cue_path(cue: usize) -> Option<u64> {
    let id = types::Identity::of_local(cue);
    (cues_resolve::resolve_cue(&id) == types::WHY_OK).then(|| id.owner.get())
}

/// The script `context` of a ship or a station, named the same on every PC: its entity's portable key (0: it has none) and
/// the hash of its name. None: it is no such script.
pub(crate) fn ship_script(context: usize) -> Option<[u64; 2]> {
    let id = types::Identity::of_local(context);
    let known = matches!(owners_resolve::resolve_ai(&id), types::WHY_OK | types::WHY_UNMAPPED);
    known.then(|| [id.owner.get(), id.script.get()])
}

/// The name of the ship's or station's script that runs on this thread, as many letters as have room; zeros: none does.
pub(crate) fn running_name<const ROOM: usize>() -> [u8; ROOM] {
    let mut text = [0; types::AI_NAME_TEXT];
    if let Some(Running::Ship(context)) = running() {
        c_api::ai_script_named(Address::new(context), &mut text);
    }
    core::array::from_fn(|i| text.get(i).map_or(0, |&letter| letter as u8))
}

/// The AI script contexts of this thread's open scopes, the running one first.
pub(crate) fn open_ai_contexts() -> impl Iterator<Item = usize> {
    open_scopes().filter(|frame| frame.id.kind.get() == types::KIND_AI).map(|frame| frame.id.local.get())
}

/// The ship's or station's script that runs on this thread: the number of its name, how X4 came to it (`SOURCE_*`), and the
/// action it goes on at, or what it heard.
pub(crate) fn open_ai_action() -> Option<[u64; 3]> {
    let frame = open_scopes().find(|frame| frame.id.kind.get() == types::KIND_AI)?;
    Some([frame.id.script.get(), frame.source.get().into(), frame.id.detail.get()])
}

/// This thread's open scopes of ships' and stations' scripts, the running one first: the scope as `sector_owner` hears of it,
/// the script's context and the hash of its name.
pub(crate) fn open_ai_scopes() -> impl Iterator<Item = (usize, usize, u64)> {
    let ships = open_scopes().filter(|frame| frame.id.kind.get() == types::KIND_AI);
    ships.map(|frame| (core::ptr::from_ref(frame).addr(), frame.id.local.get(), frame.id.script.get()))
}

/// The cue whose actions run on this thread and the step they began in, None outside one.
pub(crate) fn open_cue() -> Option<(Address, u64)> {
    let frame = c_api::frame(c_api::current_frame())?;
    let cue = Address::new(frame.id.local.get());
    (frame.id.kind.get() == types::KIND_MD && !cue.is_null()).then(|| (cue, frame.tick.get()))
}

/// The key of whose script or cue runs on this thread, and its name; None outside one.
pub(crate) fn running_as() -> Option<(u64, [c_char; types::NAME_BYTES])> {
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

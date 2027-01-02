//! X4MP_DEAD_OBJECTS (default `2`, `perf::stations`): whoever is dead and off the world is nobody to a script, on every
//! PC alike.
//!
//! X4 finds an object by its number as long as anybody holds it, dead or not: the number goes with the last holder
//! (0x3d2e70). A ship that was shot dead is off the world in the same step on every PC, but an explosion, a message or a
//! page of one PC can hold what is left of it for minutes. A script asks by number. For an object that is gone X4 answers
//! 'is it a ship' with no, for a dead one that somebody holds with yes. So the hunter of a small ship that had been shot
//! ended its flight on the PC that still held it, and flew on for six steps on the other one: the game had parted.
//!
//! X4 marks a killed object and all in it as dead, tells the scripts of it while it still hangs in the world, and then
//! takes it off its parent and its parts off it, all in one go (0x3e5730, 0x3d25b0). An event that X4 posted before that
//! is heard after it, in the same step or the next one, and scripts ask whom it names: X4 finds the dead one then, for
//! something of X4's still holds it. So from the step of its death on every PC holds each dead object for a few steps
//! itself (`found_for`, `death`, `shells`): so long it is found on all of them, whoever else holds it.
//!
//! After that it is nobody (`is_gone`) on every PC, whoever holds it: found by nobody who asks for a script (`doors`),
//! and named by no event a script hears (`told`): what X4 answers where the last holder has let go. The same for two
//! lists of X4's own from which an entry goes when its ship is found no more: the wares a container keeps aside, after
//! which it makes its trade offers anew, and the places a zone keeps free.
//!
//! WHOEVER DIES BY A RECORD (`sector_owner::remains`) is held on every PC from the record's step on, one step before X4
//! kills it, and let go on all of them in one step: so long the scripts find it on every PC, and it is gone after that.
//!
//! A STORY'S ACTOR dies with the ship that a script ends, and the story has them speak on, 7 s or an hour later: its cue
//! holds its actors. So an actor whom a cue holds is found on every PC until the cue lets go (`is_held_actor`).
//!
//! X4's register, and everybody else who asks it, stay X4's. The first form of this (0296s3 to 0296s5) took the number
//! itself out of the register for all, and ended X4: some of X4's events do not ask whether they found whom they name.
//!
//! The value: 0 X4's way; 1 X4's way, and counted what would have been different; 2 to 9 on, and found for so many
//! steps, the one of the death counted. The same on every PC; one that cannot put it in ends the session
//! (`stations::refused`). For tests: `trial`.
//! History: docs/native/history/dead_objects.md
mod below;
pub(crate) mod cost;
mod death;
mod doors;
mod shells;
#[cfg(test)]
mod shells_tests;
#[cfg(test)]
mod tests;
mod told;
mod trial;
mod words;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{component, computer, npc, universe_id};
use x4::{Address, Row, gate, image, registry};

use crate::perf::switches;

use shells::Shells;
pub(super) use shells::{is_shared, mixed};

/// The switch.
const SWITCH: &CStr = c"X4MP_DEAD_OBJECTS";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// Who is gone is nobody, from this value on: it says for how many steps a dead object is found.
const ON: u32 = 2;
/// `component::LIFECYCLE` of a dead object.
const DEAD_MARK: u8 = 2;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0: not tried in this session; 1: X4's calls are ours; 2: refused, or something was changed since; 3: not wanted.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The step that runs.
static NOW: AtomicU64 = AtomicU64::new(0);
/// Who died.
static DEAD: Shells = Shells::new();
/// How often somebody asked for a dead actor whom a cue holds, and found them: each PC's own.
static ACTORS: AtomicU64 = AtomicU64::new(0);

/// The switch's value for its text; unset (no build of ours: the native Linux X4) is X4's way.
fn read(text: &[u8]) -> u32 {
    match text {
        [digit @ b'1'..=b'9'] => (digit - b'0').into(),
        _ => 0,
    }
}

/// The switch.
fn mode() -> u32 {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let value = read(text.get(..length).unwrap_or(&[]));
    SWITCHED.store(value, Relaxed);
    value
}

/// Who is gone is nobody; else it is counted only.
fn is_on() -> bool {
    mode() >= ON
}

/// For how many steps everybody finds a dead object, the step of its death counted.
fn found_for() -> u64 {
    mode().max(ON).into()
}

/// `object` is an actor whom a cue holds: X4 counts them up when a cue takes them (0x112ecd0) and down when it lets go
/// (0x112ef50), in the same step on every PC. The count alone does not say it: X4 counts a cached traffic ship and a
/// field's rock up as well, and those may differ between PCs. An actor is one of the two kinds of X4's `NonPlayer`,
/// whose tables `actors` names; it is asked for somebody who is held alone.
fn is_held_actor(object: Address, actors: impl FnOnce() -> [Address; 2]) -> bool {
    // (the count is in X4's base class, in the same eight bytes as `LIFECYCLE`: whatever X4's register holds has it)
    object.offset(component::HOLD_COUNT).load_plain::<i32>() != 0
        && actors().contains(&object.load_plain::<Address>())
}

/// The tables of X4's two classes of actors.
fn actors() -> [Address; 2] {
    [npc::global::VTABLE.rva, computer::global::VTABLE.rva].map(image::address)
}

/// `object`, which X4 found, is nobody: dead, off the world, and that for `found_for` steps, and no cue's actor. The
/// same answer on every PC in every moment of a step, whoever holds the object.
fn is_gone(object: Address) -> bool {
    is_gone_but(object, actors)
}

/// See `is_gone` and, for `actors`, `is_held_actor`: a unit test has no X4 to ask for them.
fn is_gone_but(object: Address, actors: impl FnOnce() -> [Address; 2]) -> bool {
    if !is_off(object) {
        return false;
    }
    if is_held_actor(object, actors) {
        ACTORS.fetch_add(1, Relaxed);
        return false;
    }
    let (id, now) = (shells::id_of(object), NOW.load(Relaxed));
    trial::asked(id, now);
    is_over(id, now)
}

/// `object` is dead and off the world.
fn is_off(object: Address) -> bool {
    object.offset(component::LIFECYCLE).load_plain::<u8>() == DEAD_MARK
        && object.offset(component::PARENT.offset).load_plain::<usize>() == 0
}

/// The time for which everybody still finds the dead one with this runtime ID is over in step `now`.
fn is_over(id: u64, now: u64) -> bool {
    !DEAD.is_fresh(id, now, found_for()) && !registry::is_kept(id)
}

/// What `is_gone` says, for whoever lays the worlds of two PCs side by side (`sector_owner::orders`): no script asks, so nothing is
/// counted.
pub(crate) fn is_nobody(object: Address) -> bool {
    is_off(object) && !is_held_actor(object, actors) && is_over(shells::id_of(object), NOW.load(Relaxed))
}

/// For how many steps this PC holds a dead object: as long as everybody does, or longer in a test.
fn held() -> u64 {
    trial::held().max(if is_on() { found_for() } else { 0 })
}

/// X4's register.
fn map() -> Address {
    image::load_global(&universe_id::global::MAP)
}

/// All of X4's calls that this needs become ours; false: one did not.
fn take() -> bool {
    DEAD.forget();
    ACTORS.store(0, Relaxed);
    doors::forget();
    told::forget();
    cost::forget();
    death::take() && (mode() == 0 || doors::take()) && trial::take()
}

/// They still are.
fn is_ours(tick: u64) -> bool {
    death::is_ours() && (mode() == 0 || doors::is_ours(tick))
}

/// Step `tick` begins (frame thread), before anything of it runs.
pub(crate) fn step_begin(tick: u64) {
    NOW.store(tick, Relaxed);
    match ARMED.load(Relaxed) {
        0 => {
            let is_wanted = trial::is_wanted() || mode() != 0;
            ARMED.store(if is_wanted { 2 - u32::from(take()) } else { 3 }, Relaxed);
        }
        1 if !is_ours(tick) => ARMED.store(2, Relaxed),
        1 => {
            trial::step_begin(tick);
            cost::step_begin();
            DEAD.let_go(tick, held());
        }
        _ => {}
    }
}

/// X4 has killed `object` with all below it and is about to take it apart.
fn died(object: Address) {
    if ARMED.load(Relaxed) != 1 || !gate::active() || gate::boot_phase() != 3 {
        return;
    }
    if gate::on_frame_thread() {
        let class = image::rva900_of(object.load_plain::<Address>()) as u64;
        DEAD.died(object, class, NOW.load(Relaxed), held());
    } else {
        DEAD.miss();
    }
}

/// Every PC that plays, right before a save for somebody who joins: the save has nobody who is dead, so whoever joins finds
/// none of them, and from here on nobody does.
pub(crate) fn somebody_joins() {
    DEAD.none_is_fresh();
}

/// A script's event handler (a cue, an AI script or its call stack) is about to act on the event it was told.
pub(crate) fn event_told(handler: Address) {
    if ARMED.load(Relaxed) == 1 && mode() != 0 {
        let from = cost::begins();
        told::tell(handler, |id| doors::named(map(), id));
        cost::ends(cost::OF_AN_EVENT, from);
    }
}

/// This PC could not take the doors, or lost one: its scripts would find the dead by its own holders.
pub(crate) fn refused() -> bool {
    is_on() && ARMED.load(Relaxed) == 2
}

/// At the gate's stop: X4's calls as they were, and nobody is held by us.
pub(crate) fn restore() -> bool {
    if !matches!(ARMED.swap(0, Relaxed), 1 | 2) {
        return true;
    }
    DEAD.let_all_go();
    trial::put_back() & doors::put_back() & death::put_back()
}

/// The fields at the end of the row NUMBER_STORE.
pub(crate) fn fields(row: &mut Row<'_>) {
    let armed = ARMED.load(Relaxed);
    if !matches!(armed, 1 | 2) {
        return;
    }
    row.uint("dead_mode", mode()).uint("dead_armed", armed);
    if mode() != 0 {
        doors::fields(row);
        told::fields(row);
        row.u64("dead_actors", ACTORS.load(Relaxed));
    }
    trial::fields(row);
    DEAD.fields(row);
}

//! HOW NEAR A PLAYER IS TO WHAT GOES OUT OF A SECTOR WITH AN OWNER INTO ONE THAT IS EVERYBODY'S. X4 raises its event
//! (`event_object_changed_attention`) where the level it has of a thing changes. In the old sector that was each PC's own
//! (`attention`): of a ship beside its owner's player the owner had 7 and the others 5, and in the new sector all have 5. So X4
//! raised the event on the owner's PC alone, in a sector where nobody holds it back any more, and a script that waits for it
//! went on there and on no other PC (READING, share-audit and the LEAD, 26 Dec; hl03-near, step 3,081, parted by the same
//! event inside a sector).
//! What scripts knew is what was told, and that is the same everywhere. So of a ship that crosses, and of all it carries, nobody
//! hears X4's own event (`is_silent`) until X4 has looked at all of it once more on every PC, in the next step; behind that step
//! each PC raises told -> new by itself (`go`), where they differ, for the scripts alone: X4's radar and picture have heard
//! X4's own.
//! That look has a second use: X4 plans the next one from the last one, and in the old sector each PC had looked at another
//! time. Without it the level would have changed in another step on each PC also later, in everybody's sector.
//! Not covered: that the rooms of a thing aboard go is heard by no script (`sown_cv_rooms`). A mission that has put somebody into
//! such a room takes him out at that word; here he goes with the room, on every PC alike (READING: npc_instantiation and those that
//! place people; nearly all of them do so on stations, which do not cross).
//! In gate23-cf one thing was told on one PC alone, from the steps 6,277 to 6,319 on (`sown_cv_sum` unlike, `sown_cv_raised` 111 |
//! 112, `sown_cv_heard` alike). INFERENCE: a room in no world, as in three50-far (`attention`, `sown_at_nowhere`); that game's
//! logs do not name it.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, event_source, script_event_handler};
use x4::facts::Function;
use x4::{Address, Cell, Row, gate, image, lockstep, registry};

use super::ahead::now;
use super::attention::{chain, here, kind_of, level_of, look_next, runtime_of};
use super::events::{self, count};
use super::{Decides, decides, handed_near, just_open, leave, local, pilot, rooms_anew, travel};

/// X4's words for how near a player is, and that a thing's rooms go. That a bay lets go of a ship comes of other causes, too,
/// and those are the same on every PC here.
pub(super) const SILENT: [u32; 2] = [0x4ed, 0x5d2];
/// X4's number of the event for those who listen (its GetType, 0x6b60f0).
const CHANGED: i32 = 0x46;
/// Where a listener is told of it, in its table of functions.
const HEARS: usize = 242 * size_of::<usize>();
/// What stands there for a script: a mission's or a person's,
const BY_SCRIPT: Function = Function::new(0xcb_2220, 0, c"", c"script.on_changed_attention");
/// and one that a person's script has called.
const BY_CALLED: Function = Function::new(0x106_2e30, 0, c"", c"ai_call.on_changed_attention");
/// In an entry of a source's listeners: the first one, the place behind the last one.
const LISTENERS: usize = 8;
/// X4's level above which rooms are kept.
const ROOMS: i32 = 9;
/// Ships that cross in two steps, and things told of too late (`told_late`), at most,
const SHIPS: usize = 1 << 9;
/// things whose level was told, on them,
const THINGS: usize = 1 << 10;
/// events raised in one step,
const EVENTS: usize = 1 << 8;
/// scripts that listen to one thing,
const SCRIPTS: usize = 64;
/// and how deep a ship is looked through: a room, a post, who sits there, what they hold.
const DEPTH: usize = 6;

/// X4's look for those who listen to a source: the source, the event's number, whether it makes a place for them.
type EntryFn = extern "C" fn(Address, i32, u8) -> Address;
/// X4's look whether one still listens: the source, who listens, the event's number.
type ListensFn = extern "C" fn(Address, Address, i32) -> u8;
/// See `HEARS`: who listens, the source, when, the level before, the level now.
type HearsFn = extern "C" fn(Address, Address, f64, i32, i32);

/// Something that crossed: its runtime ID, the level scripts know, the step.
pub(super) type Known = (u64, i32, u64);

/// The ships that cross,
static CROSSING: [Cell<Known>; SHIPS] = [const { Cell::new((0, 0, 0)) }; SHIPS];
/// how many;
static SHIPS_USED: AtomicUsize = AtomicUsize::new(0);
/// what was told of them and on them,
static KNOWN: [Cell<Known>; THINGS] = [const { Cell::new((0, 0, 0)) }; THINGS];
/// and how many.
static USED: AtomicUsize = AtomicUsize::new(0);
/// What is raised now, in the order of the keys: the key, the runtime ID, the level before, the level now.
static RAISED: [Cell<(u64, u64, i32, i32)>; EVENTS] = [const { Cell::new((0, 0, 0, 0)) }; EVENTS];

/// Ships that crossed: the same on every PC,
static CROSSED: AtomicU64 = AtomicU64::new(0);
/// and one number made of all that was told on them, with the level each has now: the same, too, or one PC was told of something
/// the others were not, or X4 has another level of something in a sector that is everybody's.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Events every PC raised by itself: the same on every PC, as `SUM` is.
static OURS: AtomicU64 = AtomicU64::new(0);
/// Scripts that heard them: the same on every PC, or a script parted.
static HEARD: AtomicU64 = AtomicU64::new(0);
/// Those whose rooms go with that, of which no script hears: the same on every PC.
static ROOMS_GO: AtomicU64 = AtomicU64::new(0);
/// Ships that went on into a sector with an owner before X4 had looked: the same on every PC.
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// There was no room: the same on every PC, must be none.
static FULL: AtomicU64 = AtomicU64::new(0);
/// X4's own events nobody heard: each PC's own number. Without this they had been heard here alone.
pub(super) static SILENCED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&SHIPS_USED, &USED].into_iter().for_each(|own| own.store(0, Relaxed));
    for own in [&CROSSED, &SUM, &OURS, &HEARD, &ROOMS_GO, &AGAIN, &FULL, &SILENCED] {
        own.store(0, Relaxed);
    }
}

/// `own` goes behind the `used` ones of `all`.
pub(super) fn add(all: &[Cell<Known>], used: &AtomicUsize, own: Known) {
    let at = used.load(Relaxed);
    match all.get(at) {
        Some(place) => {
            place.set(own);
            used.store(at + 1, Relaxed);
        }
        None => count(&FULL),
    }
}

/// Every PC in the same step: the ship at `ship` goes into a sector that is everybody's, and scripts know `level` of it.
pub(super) fn crosses(ship: Address, level: i32) {
    count(&CROSSED);
    let runtime = runtime_of(ship);
    // One that crosses twice has the level it had before the first time.
    if !all(&CROSSING, &SHIPS_USED).any(|own| own.0 == runtime) {
        add(&CROSSING, &SHIPS_USED, (runtime, level, gate::tick()));
        takes(runtime, level);
    }
}

/// See `crosses`: the thing `runtime` goes along, and scripts know `level` of it.
pub(super) fn takes(runtime: u64, level: i32) {
    if level_known(runtime).is_none() {
        add(&KNOWN, &USED, (runtime, level, gate::tick()));
    }
    if let Some((own, now)) = registry::find(runtime).zip(now()) {
        look_next(own, now);
    }
}

/// Every PC in the same step: the ship at `ship` goes on into a sector with an owner, who tells its level from now on.
pub(super) fn goes_on(ship: Address) {
    let runtime = runtime_of(ship);
    if all(&CROSSING, &SHIPS_USED).any(|own| own.0 == runtime) {
        count(&AGAIN);
        keep(&CROSSING, &SHIPS_USED, |own| own.0 != runtime);
    }
}

/// Every PC in the same step: the owner's word of the thing at `own` comes when it is in everybody's sector already. The event
/// that goes with it is heard, too, so this is what scripts know. Kept whatever X4 has here, which may be another level on each
/// PC until it has looked: `note` leaves out what is the same by then.
pub(super) fn told_late(own: Address, level: i32) {
    let known = (runtime_of(own), level, gate::tick());
    if let Some(at) = all(&KNOWN, &USED).position(|own| own.0 == known.0) {
        KNOWN[at].set(known);
    } else {
        add(&KNOWN, &USED, known);
        add(&CROSSING, &SHIPS_USED, known);
    }
}

/// Something crossed or a sector opened, and X4 has not looked yet: whoever gets the game as it is now would not know of it. The
/// same on every PC.
pub(super) fn is_any() -> bool {
    USED.load(Relaxed) != 0 || SHIPS_USED.load(Relaxed) != 0 || just_open::is_any()
}

/// What scripts know of how near somebody is to the thing at `own`, when it crossed or is on a ship that did and X4 has not
/// looked yet: until then X4 may have another level on each PC. None: X4's is the same everywhere.
pub(super) fn known_of(own: Address) -> Option<i32> {
    let known = |at: Address| level_known(runtime_of(at));
    let has_crossed = USED.load(Relaxed) != 0 && chain(own).any(|at| known(at).is_some());
    has_crossed.then(|| level_of(chain(own).map(|at| (known(at), kind_of(at)))).0)
}

/// Those of `list` in use.
fn all<'a>(list: &'a [Cell<Known>], used: &AtomicUsize) -> impl Iterator<Item = Known> + 'a {
    list[..used.load(Relaxed).min(list.len())].iter().map(Cell::get)
}

/// Only those `stays` names stay in `list`, in their order.
pub(super) fn keep(list: &[Cell<Known>], used: &AtomicUsize, stays: impl Fn(Known) -> bool) {
    let mut left = 0;
    for at in 0..used.load(Relaxed) {
        let own = list[at].get();
        if stays(own) {
            list[left].set(own);
            left += 1;
        }
    }
    used.store(left, Relaxed);
}

/// The level scripts know of the thing `runtime`, that crossed or was on a ship that did.
fn level_known(runtime: u64) -> Option<i32> {
    all(&KNOWN, &USED).find(|own| own.0 == runtime).map(|own| own.1)
}

/// The event in the script `handler` is X4's own about a thing that crosses, or was in a sector that opens (`just_open`), and
/// nobody hears it.
pub(super) fn is_silent(handler: Address) -> bool {
    let is_opening = just_open::is_any() || handed_near::is_any();
    let is_crossing = SHIPS_USED.load(Relaxed) != 0;
    if !is_crossing && !is_opening {
        return false;
    }
    let keyword = handler.offset(script_event_handler::EVENT_ID).read::<u32>();
    if !keyword.is_some_and(|keyword| SILENT.contains(&keyword)) {
        return false;
    }
    let is_one = |own: Address| all(&CROSSING, &SHIPS_USED).any(|ship| ship.0 == runtime_of(own));
    let Some((_, own)) = events::about(handler) else { return false };
    if is_crossing && chain(own).any(is_one) {
        return true;
    }
    if is_opening && keyword != Some(SILENT[0]) {
        just_open::notes_rooms(own);
        return false;
    }
    is_opening && just_open::holds(own)
}

/// Every PC after step `tick`: X4 has looked at what crossed before it, and scripts hear of it now.
pub(super) fn go(tick: u64) {
    let is_due = |own: &Known| own.2 < tick;
    if USED.load(Relaxed) == 0 {
        return;
    }
    all(&KNOWN, &USED).filter(is_due).for_each(|own| rooms_anew::go(own.0));
    let mut used = 0;
    for ship in all(&CROSSING, &SHIPS_USED).filter(is_due) {
        let own = registry::find(ship.0).map(Address::of);
        let is_everybodys = |own: &Address| decides(local::sector_key(own.value())) == Decides::Everyone;
        if let Some(own) = own.filter(is_everybodys) {
            pilot::below(own, DEPTH, &mut |thing| note(thing, &mut used));
        }
    }
    // Before anything is raised: what comes of it is heard as ever.
    keep(&CROSSING, &SHIPS_USED, |own| !is_due(&own));
    keep(&KNOWN, &USED, |own| !is_due(&own));
    let mut raised = [(0, 0, 0, 0); EVENTS];
    let raised = &mut raised[..used];
    raised.iter_mut().zip(&RAISED).for_each(|(to, from)| *to = from.get());
    raised.sort_unstable();
    if used == 0 {
        return;
    }
    travel::between_steps(|| {
        for run in raised.chunk_by(|one, next| one.0 == next.0) {
            let (_, runtime, before, level) = run[0];
            if let Some(own) = registry::find(runtime).map(Address::of) {
                count(&OURS);
                HEARD.fetch_add(raise(own, before, level), Relaxed);
            }
        }
    });
}

/// The `thing` on a ship that crossed: is its level another one than scripts know, it goes behind the `used` ones of `RAISED`.
fn note(thing: Address, used: &mut usize) {
    let runtime = runtime_of(thing);
    let Some(key) = leave::key_of(runtime) else { return };
    let level = here(thing);
    let is_told = level_known(runtime).is_some();
    if !is_told && !has_scripts(thing) {
        return;
    }
    let (before, _) = level_of(chain(thing).map(|at| (level_known(runtime_of(at)), kind_of(at))));
    if is_told {
        SUM.fetch_add(mark(gate::tick(), key, before, level), Relaxed);
    }
    if before == level {
        return;
    }
    ROOMS_GO.fetch_add((before >= ROOMS && level < ROOMS).into(), Relaxed);
    match RAISED.get(*used) {
        Some(place) => {
            place.set((key, runtime, before, level));
            *used += 1;
        }
        None => count(&FULL),
    }
}

/// One number made of the step, the thing with the key `key`, the level scripts knew and the one it has.
pub(super) fn mark(tick: u64, key: u64, before: i32, level: i32) -> u64 {
    lockstep::seed(0, tick, key, before as u64, level as u64, 0)
}

/// Those who listen to `own` for the event of the kind `event`: their list in X4.
pub(super) fn listeners(own: Address, event: i32) -> impl Iterator<Item = Address> {
    let entry = event_source::function::GET_LISTENERS_FOR_TYPE.as_c_fn::<EntryFn>()(own, event, 0);
    let ends = if entry.is_null() { [0; 2] } else { entry.offset(LISTENERS).load_plain::<[usize; 2]>() };
    let many = ends[1].saturating_sub(ends[0]) / size_of::<usize>();
    (0..many).map(move |at| Address::new(ends[0]).offset(at * size_of::<usize>()).load_plain::<Address>())
}

/// How the script `listener` is told; None: it is none.
fn hears(listener: Address) -> Option<HearsFn> {
    let place = listener.load_plain::<Address>().offset(HEARS).load_plain::<usize>();
    let of = |own: &Function| image::address(own.rva).value() == place;
    [&BY_SCRIPT, &BY_CALLED].into_iter().find(|own| of(own)).map(Function::as_c_fn::<HearsFn>)
}

/// A script listens to `own` for its level.
pub(super) fn has_scripts(own: Address) -> bool {
    is_heard_by_scripts(own, CHANGED)
}

/// A script listens to `own` for the event of the kind `event`.
pub(super) fn is_heard_by_scripts(own: Address, event: i32) -> bool {
    let list = own.offset(event_source::LISTENERS).load_plain::<usize>();
    list != 0 && listeners(own, event).any(|listener| hears(listener).is_some())
}

/// The scripts that listen to `own` hear that its level was `before` and is `level`, one after the other, as X4 does it: one of
/// them may end another. How many heard it.
pub(super) fn raise(own: Address, before: i32, level: i32) -> u64 {
    let Some(now) = now() else { return 0 };
    let mut heard = 0;
    let mut scripts = [Address::NULL; SCRIPTS];
    let mut many = 0;
    for listener in listeners(own, CHANGED).filter(|&listener| hears(listener).is_some()) {
        match scripts.get_mut(many) {
            Some(place) => {
                *place = listener;
                many += 1;
            }
            None => count(&FULL),
        }
    }
    let listens = event_source::function::IS_LISTENER_REGISTERED.as_c_fn::<ListensFn>();
    for &listener in &scripts[..many] {
        if listens(own, listener, CHANGED) != 0
            && let Some(hears) = hears(listener)
        {
            hears(listener, own, now, before, level);
            heard += 1;
        }
    }
    heard
}

/// The part of the `PERF_NEWER` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_cv_crossed", CROSSED.load(Relaxed));
    row.hex_u64("sown_cv_sum", SUM.load(Relaxed));
    row.u64("sown_cv_raised", OURS.load(Relaxed));
    row.u64("sown_cv_heard", HEARD.load(Relaxed));
    row.u64("sown_cv_rooms", ROOMS_GO.load(Relaxed));
    row.u64("sown_cv_again", AGAIN.load(Relaxed));
    row.u64("sown_cv_full", FULL.load(Relaxed));
    row.u64("sown_cv_silenced", SILENCED.load(Relaxed));
}

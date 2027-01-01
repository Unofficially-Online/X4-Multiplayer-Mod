//! HOW NEAR A PLAYER IS TO WHAT IS IN A SECTOR THAT OPENS, until X4 has looked. While the sector had an owner X4 had a level of
//! each thing there by itself on each PC (`attention`), and scripts knew what the owner told. In the step behind the opening X4
//! looks at all of it anew on every PC, and raises its event where the level changes: on the PC alone that had another one.
//! MEASURED (r49b-0546f, world 2, both logs): a sector opened in 1,188; player 1's PC, its owner, had the ship 12d7a6 at 9 since
//! 1,175, player 2's at 8. In 1,189 X4 gave it 9 there, the only change of a level one PC had alone; the scripts of its crew heard
//! of it on that PC only, 26 times against 12, and took other shared numbers in 1,189 to 1,192.
//! A pilot goes by it as well. X4's attack order of a drone ends where the level of its ship rises to 7 (visible), and an order
//! has one part for ships somebody sees and another one for the rest, which X4 chooses by the level itself (0x10664a0). The
//! pilots of the sector began behind the opening, ahead of the look. MEASURED (r52-drones2-lacks, 1,746 to 1,748): two fighting drones
//! begin their attack anew, on one PC they go on with it and on the other they fly home. INFERENCE: by this event.
//!
//! So, on every PC alike, until X4 has looked, which is in the next step:
//! - scripts that ask get what was told, as before the opening (`attention::seen`);
//! - nobody hears X4's own event about a thing that was in the sector (`holds`). Behind the look each PC raises told -> new by
//!   itself where they differ (`go`), for missions and people, as for a ship that crosses (`crossed`);
//! - no pilot begins (`is_unseen`): one step later than before, the same on every PC, with the level all have then.
//!
//! A DRONE or whatever else has a number of one PC's own has nothing told of it: its event is held and none is raised. Its pilot
//! has not begun by then, so nothing waits for it.
//! Not covered: X4's word that the rooms of a thing go, and that a bay lets go of a ship (0x5d2). What a bay lets go of is the
//! same on every PC, and a script must hear of it. `sown_yl_rooms` counts what was heard of such things in that step: unlike on two
//! PCs says that rooms went on one alone.
//! Nor what X4's engine itself does by the level in the step of the look.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::class_id;
use x4::{Address, Cell, Row, gate, os, registry};

use super::attention::{self, Kind, NEARBY, chain, here, kind_of, runtime_of};
use super::events::count;
use super::pieces::us_since;
use super::plan::NAMED_MAX;
use super::{
    agents, crossed, first_steps, handed_near, leave, local, pilot, rooms_anew, steered, travel, undocked,
};

/// Events raised in one step at most.
const EVENTS: usize = 1 << 11;
/// How deep a ship or a station is looked through: a room, a post, who sits there, what they hold.
const DEPTH: usize = 6;

/// What is raised: the key, the runtime ID, the level before, the level now.
type Raised = (u64, u64, i32, i32);

/// The sectors that opened and the step each did so in, until X4 has looked,
static OPEN: [Cell<(u64, u64)>; NAMED_MAX] = [const { Cell::new((0, 0)) }; NAMED_MAX];
/// and how many.
static USED: AtomicUsize = AtomicUsize::new(0);
/// What is raised now.
static RAISED: [Cell<Raised>; EVENTS] = [const { Cell::new((0, 0, 0, 0)) }; EVENTS];

/// Sectors that opened: the same on every PC, as all of these are:
static OPENED: AtomicU64 = AtomicU64::new(0);
/// things in them scripts were told of;
static THINGS: AtomicU64 = AtomicU64::new(0);
/// one number made of what was told of each and the level it has behind the look. Unlike: X4 has another level of something on
/// one PC in a sector that is everybody's;
static SUM: AtomicU64 = AtomicU64::new(0);
/// events every PC raised by itself,
static OURS: AtomicU64 = AtomicU64::new(0);
/// scripts that heard them;
static HEARD: AtomicU64 = AtomicU64::new(0);
/// pilots and others who waited for the look;
static LATER: AtomicU64 = AtomicU64::new(0);
/// sectors that had an owner again before it;
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// there was no room, must be none.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Things that had another level on this PC than was told when their sector opened: each PC's own number, as these are, too:
static UNLIKE: AtomicU64 = AtomicU64::new(0);
/// X4's own events nobody heard,
static HELD: AtomicU64 = AtomicU64::new(0);
/// those of them about a ship of the smallest class, as a drone is,
static DRONES: AtomicU64 = AtomicU64::new(0);
/// X4's word that rooms go or a bay lets go of a ship, which was heard,
static ROOMS: AtomicU64 = AtomicU64::new(0);
/// and how long the longest step took in which scripts heard of the look.
static LONGEST_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    USED.store(0, Relaxed);
    let own = [&UNLIKE, &HELD, &DRONES, &ROOMS, &LONGEST_US];
    for number in [&OPENED, &THINGS, &SUM, &OURS, &HEARD, &LATER, &AGAIN, &FULL].into_iter().chain(own) {
        number.store(0, Relaxed);
    }
}

/// The sectors X4 has yet to look at.
fn all() -> impl Iterator<Item = (u64, u64)> {
    OPEN[..USED.load(Relaxed).min(OPEN.len())].iter().map(Cell::get)
}

/// X4 has yet to look at some sector. The same on every PC.
pub(super) fn is_any() -> bool {
    USED.load(Relaxed) != 0
}

/// The sector `sector` opened, and X4 has yet to look at what is in it. The same on every PC.
pub(super) fn is_unseen(sector: u64) -> bool {
    is_any() && all().any(|own| own.0 == sector)
}

/// Every PC in the same step: the sector `sector` is nobody's again. What was told of its things stays until X4 has looked. False:
/// there is no room, and it goes at once.
pub(super) fn opens(sector: u64) -> bool {
    if is_unseen(sector) {
        return true;
    }
    let used = USED.load(Relaxed);
    let Some(place) = OPEN.get(used) else {
        count(&FULL);
        return false;
    };
    place.set((sector, gate::tick()));
    USED.store(used + 1, Relaxed);
    count(&OPENED);
    steered::shows(gate::tick());
    first_steps::opens(sector, gate::tick());
    undocked::opens(sector);
    for (runtime, told) in attention::told_in(sector) {
        THINGS.fetch_add(1, Relaxed);
        let is_unlike = registry::find(runtime).is_some_and(|own| here(Address::of(own)) != told);
        UNLIKE.fetch_add(is_unlike.into(), Relaxed);
    }
    true
}

/// Every PC in the same step: the sector `sector` has an owner again.
pub(super) fn closes(sector: u64) {
    if is_unseen(sector) {
        count(&AGAIN);
        stay(|own| own.0 != sector);
    }
}

/// Only those `stays` names stay in the list, in their order.
fn stay(stays: impl Fn((u64, u64)) -> bool) {
    let left = kept(&OPEN[..USED.load(Relaxed).min(OPEN.len())], stays);
    USED.store(left, Relaxed);
}

/// See `stay`: how many are left of `list`.
pub(super) fn kept(list: &[Cell<(u64, u64)>], stays: impl Fn((u64, u64)) -> bool) -> usize {
    let mut left = 0;
    for own in list.iter().map(Cell::get) {
        if stays(own) {
            list[left].set(own);
            left += 1;
        }
    }
    left
}

/// What scripts know of how near somebody is to the thing at `own`, which was in a sector that X4 has yet to look at.
pub(super) fn known_of(own: Address) -> Option<i32> {
    let runtime = runtime_of(own);
    is_any().then(|| all().find_map(|open| attention::of(runtime, open.0)))?
}

/// X4's own event, that a player is nearer to the thing at `own` or farther from it, is heard by nobody: the thing was in a sector
/// that opened, and X4 looks now. Whoever came in since is none of those, and their event is the same on every PC.
pub(super) fn holds(own: Address) -> bool {
    let Some(sector) = unseen_with(own) else { return false };
    let Some(outer) = chain(own).find(|&at| kind_of(at) == Kind::Outer) else { return false };
    let runtime = runtime_of(outer);
    let is_held = is_held(attention::of(runtime, sector).is_some(), leave::key_of(runtime).is_some());
    if is_held {
        count(&HELD);
        let is_small = own.component().and_then(|own| own.is_class(class_id::proposed::SHIP_XS as i32));
        DRONES.fetch_add((is_small == Some(true)).into(), Relaxed);
    }
    is_held
}

/// See `holds`: what a thing is in `is_told` of, or it has no key all PCs know (`has_key`).
pub(super) const fn is_held(is_told: bool, has_key: bool) -> bool {
    is_told || !has_key
}

/// The sector the thing at `own` is in, when X4 has yet to look at it, or when it opens just now.
fn unseen_with(own: Address) -> Option<u64> {
    let sector = (is_any() || handed_near::is_any()).then(|| local::sector_key(own.value()));
    sector.filter(|&sector| is_unseen(sector) || handed_near::is_opening(sector))
}

/// X4's word that the rooms of the thing at `own` go or that its bay lets go of a ship: heard as ever, and counted.
pub(super) fn notes_rooms(own: Address) {
    ROOMS.fetch_add(unseen_with(own).is_some().into(), Relaxed);
}

/// Whoever is to begin in the sector `sector` waits for X4's look.
pub(super) fn waits(sector: u64) -> bool {
    let is_so = is_unseen(sector);
    LATER.fetch_add(is_so.into(), Relaxed);
    is_so
}

/// Every PC after step `tick`, ahead of those who begin: X4 has looked at the sectors that opened before it, and scripts hear of
/// it now.
pub(super) fn go(tick: u64) {
    if !all().any(|own| own.1 < tick) {
        return;
    }
    let from = os::performance_counter();
    tells(tick);
    LONGEST_US.fetch_max(us_since(from), Relaxed);
}

/// See `go`.
fn tells(tick: u64) {
    // Of all first: a ship in a dock is looked through with the station, too.
    for (sector, _) in all().filter(|own| own.1 < tick) {
        attention::told_in(sector).for_each(|(runtime, _)| rooms_anew::go(runtime));
    }
    let mut used = 0;
    for (sector, _) in all().filter(|own| own.1 < tick) {
        for (runtime, told) in attention::told_in(sector) {
            let Some(own) = registry::find(runtime).map(Address::of) else { continue };
            if local::sector_key(own.value()) != sector {
                continue;
            }
            let level = here(own);
            let key = leave::key_by_all(runtime).unwrap_or(0);
            SUM.fetch_add(crossed::mark(tick, key, told, level), Relaxed);
            let is_through = looks_through(told, level, attention::is_space(own));
            pilot::below(own, if is_through { DEPTH } else { 0 }, &mut |thing| {
                note(thing, sector, &mut used)
            });
        }
    }
    // Before anything is raised: what comes of it is heard as ever.
    for (sector, _) in all().filter(|own| own.1 < tick) {
        attention::lets_go(sector);
        travel::between_steps(|| agents::evens(sector, true)); // behind the look X4 has everybody in its crowds who is near
    }
    stay(|own| own.1 >= tick);
    if used == 0 {
        return;
    }
    let raised = slice_mut(RAISED[..used].as_ptr().cast::<Raised>().cast_mut(), used);
    raised.sort_unstable();
    travel::between_steps(|| {
        let mut last = 0;
        for (_, runtime, before, level) in RAISED[..used].iter().map(Cell::get) {
            // A ship in a dock is looked at with the station, too.
            let own = registry::find(runtime).filter(|_| runtime != last).map(Address::of);
            last = runtime;
            if let Some(own) = own {
                count(&OURS);
                HEARD.fetch_add(crossed::raise(own, before, level), Relaxed);
            }
        }
    });
}

/// What is in a thing is looked at, too: its level is another one than was `told`, or somebody is or was near its rooms. Never
/// what is in a zone or a sector (`is_space`): that has its own places in the list.
pub(super) const fn looks_through(told: i32, level: i32, is_space: bool) -> bool {
    !is_space && (told != level || level >= NEARBY)
}

/// The `thing` in the sector `sector`: scripts wait for its level, and it is another one than they know, so it goes behind the
/// `used` ones of `RAISED`.
fn note(thing: Address, sector: u64, used: &mut usize) {
    if !crossed::has_scripts(thing) {
        return;
    }
    let runtime = runtime_of(thing);
    let Some(key) = leave::key_of(runtime) else { return };
    let level = here(thing);
    let before = attention::told_of(thing, sector);
    if before == level {
        return;
    }
    match RAISED.get(*used) {
        Some(place) => {
            place.set((key, runtime, before, level));
            *used += 1;
        }
        None => count(&FULL),
    }
}

/// The part of the `PERF_NEWEST` row. The first eight are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_yl_opened", OPENED.load(Relaxed));
    row.u64("sown_yl_things", THINGS.load(Relaxed));
    row.hex_u64("sown_yl_sum", SUM.load(Relaxed));
    row.u64("sown_yl_raised", OURS.load(Relaxed));
    row.u64("sown_yl_heard", HEARD.load(Relaxed));
    row.u64("sown_yl_later", LATER.load(Relaxed));
    row.u64("sown_yl_again", AGAIN.load(Relaxed));
    row.u64("sown_yl_full", FULL.load(Relaxed));
    row.u64("sown_yl_unlike", UNLIKE.load(Relaxed));
    row.u64("sown_yl_held", HELD.load(Relaxed));
    row.u64("sown_yl_drones", DRONES.load(Relaxed));
    row.u64("sown_yl_rooms", ROOMS.load(Relaxed));
    row.u64("sown_yl_us", LONGEST_US.load(Relaxed));
}

//! WHERE SOMETHING NEW STANDS that every PC puts into a sector with an owner: in the same zone on every PC.
//! A mission's script has a station begun, a ship, a crate or an asteroid made; X4 builds a station of the galaxy's first ones
//! again; a player reserves a plot. Every PC does that in the same step at the same place (`safe`). Then X4 asks which zone lies
//! there. A zone of the map or one with a station in it comes from the save or stood before, but the many it makes for ships come
//! and go by the ships near, and in a sector with an owner each PC has others. X4 takes the nearest whose room reaches there.
//! MEASURED (near16-long, 0516b, step 24,301): a faction began a station. On PC 1 it stood in the ships' zone 172eb, on PC 2 in
//! 1723b. A zone with a station is one of the fixed ones to X4 (READING), so from that step on `find_zone` gave every script the
//! one on PC 1 and the other on PC 2: a faction drew the zone of its next ship from that list, and 95 steps later looked at
//! another one, until the owner's next turn, 110 steps behind, put the station right.
//! Now such a thing stands in a fixed zone, if one reaches there, of several in the nearest. If there is none X4 makes a new
//! one on every PC, as it does where nothing lies, and that has the same name everywhere, made of the step, the sector and the
//! place. Its number is each PC's own as before (`safe::own_zone`), so nothing all PCs count is taken. What is put down there soon
//! after that comes into it, too: X4 keeps an empty one for a minute.
//! What stood in it may fly away on its owner's PC, where the zone goes then, and stands still in it on the others. So where
//! the sector's last turn is taken in it goes there as well, if its owner has not told it (`is_left`, `zones::end_strays`):
//! else the look would find it on one PC alone, and one more is a longer meeting. One made a moment before stays on every
//! PC, for what is to stand in it is still on its way (`is_new`).
//! A ship's zone also hid a fixed one that was farther away, on the PC that had it: X4 ranks a ships' zone in which a station
//! stands no higher than the others. Then a script that asks for a safe place, or a move over the border, heard of none there. Now
//! `safe::find_for` looks for the fixed ones itself (`standing`).
//!
//! `sown_nz_asked`: how often that was; `_stood` of them in a fixed zone, `_again` in one made shortly before, `_made` in a new
//! one; `_sum`, one number made of the zones. All these are the same on every PC, and `_made` above 0 says it was needed.
//! `_hidden` and `_left` are each PC's own: a ship's zone lay before the fixed one, and one its owner had no longer. Goal 0:
//! `_unnamed`, a new zone that got no name.
//! Not covered: a station that is gone on the owner's PC and still stands on the others, until his next turn; X4's warp, which
//! a record does; room a ship reserves (`commands`); and a zone the script of an owned sector has made in another one.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, sector, zone};
use x4::{Address, Row, gate, lockstep, registry};

use super::ahead::now;
use super::commands::runs;
use super::events::count;
use super::lasts::Lasts;
use super::safe::{self, FindFn, Way};
use super::{Decides, decides, hangs, leave, local, moves, share, zones};
use crate::determinism::creation::world_created;
use crate::determinism::navigation::tempzone_local;

/// The calls of X4 (9.00) that make a zone where it has just found none for something new, each behind the one that looks for
/// it (`trade::sites`): the actions that make a factory, an object, a ship, a station, a lockbox, a leak or a waiting ship of a
/// job, or ask for a zone at a place, the two for the galaxy's first ones, and a player's plot.
const MAKERS: [u32; 11] = [
    0xb9_ec1b, 0xb9_feda, 0xba_1fba, 0xba_35b2, 0xba_9205, 0xba_a978, 0xbc_29a1, 0xbe_3d06, 0x5d_2b13,
    0x5d_3031, 0x1d_a6ef,
];
/// So many seconds something put down behind another one can come into its new zone. X4 keeps an empty one for 60, on every PC.
const LATELY: f64 = 40.0;
/// So many steps X4 needs at most to put into a new zone what it was made for: events of the next step do it.
const ON_ITS_WAY: u64 = 8;
/// Our seed for their names.
const DOMAIN: u64 = 0x5a4f_4e45_464f_5241;

/// Things put down,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// those in a fixed zone,
static STOOD: AtomicU64 = AtomicU64::new(0);
/// those in one made shortly before,
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// and those for which one was made.
static MADE: AtomicU64 = AtomicU64::new(0);
/// Made of the zones.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Times a ship's zone lay before a fixed one here.
static HIDDEN: AtomicU64 = AtomicU64::new(0);
/// New ones without a name.
static UNNAMED: AtomicU64 = AtomicU64::new(0);
/// Times one was still here that its owner had no longer.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// The last new ones: the step, the runtime ID here, and X4's time as bits.
static NEW: Lasts<3, 256> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &STOOD, &AGAIN, &MADE, &SUM, &HIDDEN, &UNNAMED, &LEFT]
        .iter()
        .for_each(|own| own.store(0, Relaxed));
    NEW.clear();
}

/// Every PC right before a save for somebody who joins (`joiners`): he knows of none made until now, so nothing comes into one of
/// them any more, on no PC. No sector has an owner then.
pub(super) fn evens_out() {
    NEW.clear();
}

/// What runs now is done by every PC, and the sector at `sector` has an owner.
fn is_everybodys(sector: usize) -> bool {
    safe::is_ours()
        && !leave::is_as_is()
        && safe::way(runs(), decides(local::sector_key(sector))) == Way::Common
        && !tempzone_local::is_interface()
}

/// X4 looks for the zone at the place `at` of the sector `space`, where something new is to stand.
pub(super) extern "C" fn on_find(space: usize, to: Address, at: usize) -> usize {
    if is_everybodys(space) {
        return find(space, to, at);
    }
    sector::function::FIND_ZONE_AT.as_c_fn::<FindFn>()(space, to, at)
}

/// The zone every PC has at the place `at` of the sector `space`, which goes to `to`; null: X4 makes one.
pub(super) fn find(space: usize, to: Address, at: usize) -> usize {
    let answer = safe::find_for(Way::Common, space, to, at);
    count(&ASKED);
    let fixed = to.load_plain::<Address>();
    if !fixed.is_null() {
        count(&STOOD);
        add(space, name_of(fixed).unwrap_or(0));
    } else if let Some(own) = lately(Address::new(space), at) {
        count(&AGAIN);
        add(space, name_of(own).unwrap_or(0));
        to.store_plain::<Address>(own);
    }
    answer
}

/// One zone more in the sum.
fn add(sector: usize, name: u64) {
    SUM.fetch_add(lockstep::seed(DOMAIN, gate::tick(), local::sector_key(sector), name, 0, 0), Relaxed);
}

/// The fixed zone that reaches the place `at` of the sector `space`, of several the nearest. For `safe::find_for`, when X4 has
/// found one it made for ships.
pub(super) fn standing(space: usize, at: usize) -> Option<Address> {
    let sector = Address::new(space);
    let own = nearest(moves::fixed_zones(sector), sector, at);
    HIDDEN.fetch_add(own.is_some().into(), Relaxed);
    own
}

/// One made for something put down shortly before that reaches there.
fn lately(sector: Address, at: usize) -> Option<Address> {
    let now = now()?;
    let zones = NEW.all().filter(|&[_, _, since]| is_lately(f64::from_bits(since), now));
    let zones = zones.filter_map(|[_, own, _]| registry::find(own));
    nearest(
        zones.map(Address::of).filter(|&own| hangs::parent_of(own) == sector && !zones::is_no_more(own)),
        sector,
        at,
    )
}

/// A zone made at X4's time `since` is there on every PC at `now`, whatever has become of what was put into it.
pub(super) fn is_lately(since: f64, now: f64) -> bool {
    now < since + LATELY
}

/// The zone with this PC's runtime ID `runtime` was made in one of the last steps for what is not in it yet.
pub(super) fn is_new(runtime: u64) -> bool {
    NEW.all().any(|[step, own, _]| own == runtime && gate::tick() < step + ON_ITS_WAY)
}

/// The zone at `own` was made here for something new in `sector`, and the PC that works that out has told all it has there, but
/// not this one: it has it no longer.
pub(super) fn is_left(own: Address, sector: u64) -> bool {
    let runtime = runtime_of(own);
    let is_left = decides(sector) == Decides::Elsewhere
        && NEW.all().any(|[_, made, _]| made == runtime)
        && !is_new(runtime)
        && !zones::is_his(own, sector);
    LEFT.fetch_add(is_left.into(), Relaxed);
    is_left
}

/// Of `zones`, those in `sector` that have a name and reach the place `at`: the nearest.
fn nearest(zones: impl Iterator<Item = Address>, sector: Address, at: usize) -> Option<Address> {
    let reaches = zone::proposed::function::CONTAINS_POSITION.as_c_fn::<ReachesFn>();
    let near = zones.filter(|&own| reaches(own, at) != 0);
    let known = near.filter_map(|own| Some((own, name_of(own)?, share::place_in(own, sector)?)));
    moves::nearest(known, Address::new(at).load_plain::<[f32; 3]>())
}

/// X4's question whether a zone reaches a place of its sector.
type ReachesFn = extern "C" fn(Address, usize) -> u8;

/// The runtime ID of the object at `own`.
fn runtime_of(own: Address) -> u64 {
    own.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The name of the zone at `own` on every PC, whichever list its number is from.
fn name_of(own: Address) -> Option<u64> {
    leave::key_by_all(runtime_of(own))
}

/// X4 has made a zone at the place `at` of the sector `sector`, for the call that goes on at `next`; `to` is where it put that.
pub(crate) fn made(next: usize, sector: usize, to: usize, at: usize) {
    if !super::requested() || !safe::makes(&MAKERS, next) || !is_everybodys(sector) {
        return;
    }
    let own = Address::new(to).load_plain::<Address>();
    if own.is_null() {
        return;
    }
    let place = Address::new(at).load_plain::<[f32; 3]>();
    let name = name_at(gate::tick(), local::sector_key(sector), place);
    let runtime = runtime_of(own);
    count(&MADE);
    add(sector, name);
    if world_created::adopt(runtime, name) {
        NEW.add([gate::tick(), runtime, now().unwrap_or(0.0).to_bits()]);
    } else {
        count(&UNNAMED);
    }
}

/// The name of the zone made in the step `tick` at `place` of the sector with the key `sector`.
pub(super) fn name_at(tick: u64, sector: u64, place: [f32; 3]) -> u64 {
    // Zero has two signs, which are one place.
    let [x, y, z] = place.map(|part| u64::from((part + 0.0).to_bits()));
    world_created::make_id(tick, lockstep::seed(DOMAIN, sector, x << 32 | y, z, 0, 0), 0, 0)
}

/// The part of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_nz_asked", ASKED.load(Relaxed));
    row.u64("sown_nz_stood", STOOD.load(Relaxed));
    row.u64("sown_nz_again", AGAIN.load(Relaxed));
    row.u64("sown_nz_made", MADE.load(Relaxed));
    row.hex_u64("sown_nz_sum", SUM.load(Relaxed));
    row.u64("sown_nz_hidden", HIDDEN.load(Relaxed));
    row.u64("sown_nz_left", LEFT.load(Relaxed));
    row.u64("sown_nz_unnamed", UNNAMED.load(Relaxed));
}

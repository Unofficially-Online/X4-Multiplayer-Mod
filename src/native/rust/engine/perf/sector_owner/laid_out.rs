//! What a ship lays out with a script of its own and what stays there: a laser tower, a mine, a satellite, a probe, a beacon.
//! In an owned sector that script runs on the owner's PC alone, so there alone the thing was, and the ship had one less.
//! Now the action is one of the general door's (`doings`): the owner tells the ship and what it lays out, and in the step of
//! the record every PC has X4 lay it out.
//! The script finds nothing in its next lines, as when the ship had none left. For a laser tower they say what it is to do:
//! its order, without which it shoots at nobody. So in the record's step the owner gives it that order, as the script would
//! have, and the others hear of it when they hear of the orders of all ships there.
//! X4 says no when the ship has none in store or flies on a highway, and without a name takes the best the ship has. On the
//! other PCs the stores and the place are those of the last turn (MEASURED, q68-first: a trader fled, and at step 2,307 the
//! other PC's copy still lay in a highway: no tower there, one ship less, and the worlds parted). So the owner asks both
//! when its script does, and tells the very thing; in the record's step no PC says no: a ship without the thing gets
//! one first, and what a ship in a highway lays out comes into the next zone of the map. How it floats on from there the
//! owner tells with its next turn.
//!
//! IT COMES OUT AT THE SAME PLACE ON EVERY PC. X4 takes the ship's own place in that moment, and a ship of an owned sector is
//! at another place on each PC. MEASURED in s89-save: 25 of 79 things came out 19 m to 66 km apart. X4's missions to leave a
//! satellite at a place, to cover a sector and to find resources ask in the same step where it is, or three seconds later: they
//! would have counted it on one PC and not on the next, when a player's own ship far away had laid it out. So the owner tells
//! first how its ship flies when its script asks (`records::LAYS`), and every PC, the owner too, has X4 lay the thing out from
//! there, into the same zone (`from_the_told`). It lies some steps' way behind the owner's ship. A player who lets the own
//! ship lay something out in a menu does so on every PC at once: by the rule `near` from where that ship was told last
//! (`flown`), on their own screen a few steps' way behind it, and from the store as it was told last (`supplied`).
//! `sown_la_place_sum` is made of where each came out, `sown_la_told` counts the ships told: equal on every PC.
//! `sown_la_last` names the last four: the step, the ship, what the thing hangs on, and a number of where there.
//!
//! WHERE THERE IS ROOM BESIDE THE SHIP. A thing for which the ship has no bay comes out where nothing stands in the way, 3 m from
//! all, and X4 looks at every ship in that zone and in those next to it, and at the places kept there for somebody (READING of
//! 0x41a2b0 and 0x835b80). In a sector with an owner each PC has these elsewhere. MEASURED (s2-0552h-21-far, 1,467, and
//! s2-0552h-10-gate-away, 1,472): the one thing without a bay laid out in the 60 steps in which `sown_la_place_sum` parted was
//! a mine, and it hung in the same zone on both PCs. So there only the ship itself is in the way, as it was told, and behind
//! that what stands still on every PC (`safe::filter`): `on_room`. The mine may lie in another ship's way then, as one does that a
//! ship flies up to later.
//! `sown_la_rooms`: places found so, the same on every PC. `sown_la_crowded`, each PC's own: those X4 would have put more than a
//! metre from there, by what this PC has around the ship. Each may have been another place on another PC.
//!
//! SO DOES THE DRONE WITH WHICH A SHIP CALLS FOR HELP. X4 lets it out through a bay, and puts that of a ship without one, a
//! fighter, right into the zone, with the ship's own place and speed (READING of 0x4eb870). MEASURED (s4-0557b-28-starts,
//! 17,756): such a drone, 80455cddc2b6e913, had another place and another speed on each PC (`sown_tv_made_sum` apart from there
//! on), the only one of 203 new ships. Of the 26 such drones there two hung in the sector itself and on no other thing: this
//! one, and one in 13,760 that was alike; three steps before that a ship under fire had crossed a border, and so stood at one
//! place on every PC (that it was that one's ship is INFERENCE). So its ship is told first, too, and it comes out from there:
//! `calls`.
//! `sown_la_calls` counts the ships that called so: the same on every PC. A station calls from where it stands.
//!
//! What a ship hangs on in its owner's zones of the moment is told in its sector, and X4 climbs from a ship by what that hangs
//! on (READING): so the ship hangs on what it was told in while its place in the next zone of the map is worked out.
//! `sown_la_untold`: of the ship nothing was told, or what it hangs on is gone here, and X4 took its place on each PC. 0 is
//! expected.
//! Not covered: the first seconds it floats, when one PC has the sector near a player and X4 gives it the ship's speed there;
//! a ship that lays something out while it is aboard of another one, which flies.
//! A laser tower is made in the ship's store and comes up through a small bay. X4 has it do so at once where that bay is
//! free, else it waits below; and a new object's name is made of what it hangs on. What the tower before it left at the bay
//! went on at the owner alone (MEASURED, s77-new, second world, step 2,794: the third tower of one ship hung on the bay on
//! one PC and on the store on the other, and had two names from then on). So every PC clears the bay first (`berths`).
//! `sown_la_moved` counts, on each PC, the ships that hung elsewhere for that moment.
//! A free bay is not enough: where a player sees the ship, X4 plays the bay's picture first, and the tower waits in the store
//! for it, some fifty steps; elsewhere it is in the bay at once (READING of 0x417a40). MEASURED in near32-shots (0532): the
//! tower of step 6,977 hung in the store on its owner's PC, which showed the bay from 6,978 on, and in the bay on the other.
//! It had two names, a mission's script heard of it on one PC alone, and the game parted in 7,049. The picture stays. What
//! comes up from a ship is named by that ship, not by the place in it (`launched_from`). `sown_la_by_ship` counts them,
//! alike on every PC; `sown_la_waits` those that waited in a store here. Scripts from outside are told it is in the middle of
//! its ship until the owner's next record (`told::made`).
//! Not covered: a script may let its tower shoot
//! at somebody its faction is not at war with, as that of a fleeing ship does: such a tower waits until it is shot at.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component, thread_state, zone};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, registry, tls};

use super::commands::{Runs, runs};
use super::events::count;
use super::gives::key_at;
use super::lasts::Lasts;
use super::orders::Called;
use super::records::{self, Numbers};
use super::safe::{self, SafeFn};
use super::told::{self, Flight};
use super::values::Fresh;
use super::{
    Decides, berths, books, built, decides, dies_docked, doings, flown, leave, local, lone, moves, pilot,
    share, stores, supplied,
};
use crate::determinism::creation::runtime_ids::routes_resolve::is_own;

/// X4 lays something out: the ship, where to put what was made, its kind, the time of the game. Null: nothing was made.
pub(super) type MakeFn = extern "C" fn(Address, Address, Address, f64) -> Address;
/// X4 gives a ship an order: the ship, the order's name, its parameters, the script's frame, which place, whether at once,
/// whether it stays, the name of the action for the log.
type GiveFn = extern "C" fn(Address, *const Called, Address, usize, u32, u8, u8, *const u8) -> Address;

/// See `MakeFn`: a laser tower, a mine, a beacon, a probe, a satellite. X4's action calls each at one place, where
/// `trade::sites` stands.
pub(super) const MAKERS: [u32; 5] = [0x4e_b0f0, 0x4e_9ba0, 0x4e_a370, 0x4e_aa30, 0x4e_94f0];
/// The laser tower among them.
const TOWER: usize = 0;
/// See `GiveFn`, with the SHA-256 of its first 16 bytes, the same on 9.00 and 634655.
pub(super) const GIVE: (u32, &CStr) =
    (0x46_3610, c"679f81a5cd4e93d7f2a96b04b2160b6e4688bffa36359bf5cb7373f33311dd3a");

/// X4 looks in a ship's store for the best thing of a sort: the ship, the sort. Null: it has none.
type ChooseFn = extern "C" fn(Address, u32) -> Address;
/// See `ChooseFn`, as `GIVE`.
pub(super) const CHOOSE: (u32, &CStr) =
    (0x4d_7e20, c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780");
/// X4's numbers of the five actions, in the order of `MAKERS`' actions, and the sort each looks for.
pub(super) const SORTS: [(u32, u32); 5] = [(0x7cb, 1), (0x7cc, 2), (0x7cd, 8), (0x7ce, 0x10), (0x7cf, 4)];
/// Objects from a ship up to its zone, at most.
const PARENTS: usize = 16;

/// The order X4's scripts give a laser tower,
const GUARDS: &[u8] = b"Lasertower";
/// as what it does without another one.
const DEFAULT: u32 = 3;
/// The action that gives orders.
const ACTION: &CStr = c"create_order";

/// Things laid out on every PC, by a record or because all of them run the script: the same on every PC.
static MADE: AtomicU64 = AtomicU64::new(0);
/// X4 made nothing. None is expected.
static NONE: AtomicU64 = AtomicU64::new(0);
/// Scripts of this PC's sectors that asked when the ship had none, or was on a highway or in no zone.
static IDLE: AtomicU64 = AtomicU64::new(0);
/// Ships that had none in store here when the record came, and got one.
static FILLED: AtomicU64 = AtomicU64::new(0);
/// Those that lay in a highway here, or in no zone.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// Made of all these: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Towers this PC gave their order.
static ORDERED: AtomicU64 = AtomicU64::new(0);
/// Towers X4 did not give it. None is expected.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// Ships that got their name from the one they come up from (`launched_from`),
static BY_SHIP: AtomicU64 = AtomicU64::new(0);
/// and laser towers that waited in their ship's store here when they were made.
static WAITS: AtomicU64 = AtomicU64::new(0);

/// Ships that called for help from where they were told to be: the same on every PC.
static CALLS: AtomicU64 = AtomicU64::new(0);
/// Ships of a record that said how they fly: the same on every PC.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Ships of an owned sector that laid something out while nothing was told of them, or not where they are. None is expected.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// Made of where each thing came out: the same on every PC.
static PLACES: AtomicU64 = AtomicU64::new(0);
/// The last of those, see the head.
static LAST: Lasts<4, 4> = Lasts::new();

/// The ship that lays something out now where every PC has it as told, 0: none.
static LAYING: Cell<usize> = Cell::new(0);
/// Places found by what every PC has: the same on every PC,
static ROOMS: AtomicU64 = AtomicU64::new(0);
/// and those X4 would have put elsewhere here.
static CROWDED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&SUM, &CALLS, &TOLD, &UNTOLD, &PLACES, &ROOMS, &CROWDED]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
    LAST.clear();
}

/// The owner, before it tells that its ship with the key `ship` lays something out: how that one flies now. False: there was
/// no room, or nobody else would know where it is.
pub(super) fn tell(ship: u64) -> bool {
    let numbers = leave::here(ship).and_then(|own| flown::write(own, gate::tick()));
    numbers.is_some_and(|numbers| records::tell(records::LAYS, &numbers))
}

/// Every PC in the same step: the ship of the record flies so, for this and for all scripts from outside.
pub(super) fn go(_: u32, _: u8, numbers: &Numbers) {
    let [key, parent, sector, ..] = *numbers;
    count(&TOLD);
    let is_there = |own: &Address| pilot::is_ship(*own) && local::sector_key(own.value()) == sector;
    let own = leave::here(key).filter(is_there).filter(|_| decides(sector) != Decides::Everyone);
    if let Some(own) = own {
        told::flies(own, sector, Flight { parent: leave::runtime_of(parent), ..flown::flight_in(numbers) });
    }
}

/// X4's map without anything in it: its first is itself.
#[repr(C, align(16))]
pub(super) struct Nothing(pub(super) [u64; 8]);

impl Nothing {
    /// Where a map keeps its first.
    pub(super) const FIRST: usize = 4;

    /// Empty; `at` tells where X4 finds it.
    pub(super) fn new() -> Self {
        Self([0; 8])
    }

    /// Where it stands from now on.
    pub(super) fn at(&mut self) -> Address {
        let own = Address::new(self.0.as_mut_ptr().expose_provenance());
        self.0[Self::FIRST] = own.value() as u64;
        own
    }
}

/// The sort of thing X4's action `number` lays out; None: it does something else.
pub(super) fn sort_of(number: u32) -> Option<u32> {
    SORTS.iter().find(|own| own.0 == number).map(|&(_, sort)| sort)
}

/// The owner's script has `ship` lay out `asked`, or the best of the sort `sort` it has. What that is; None: X4 would do
/// nothing.
pub(super) fn choose(ship: Address, sort: u32, asked: Option<Address>) -> Option<Address> {
    let best =
        || image::address(CHOOSE.0).as_c_fn::<ChooseFn>().expect("laid_out: X4's own function")(ship, sort);
    let thing = asked.unwrap_or_else(best);
    let is_there = !thing.is_null() && stores::has(ship, thing) && !is_nowhere(ship);
    if !is_there {
        count(&IDLE);
    }
    is_there.then_some(thing)
}

/// `own` is of X4's class `class`.
pub(super) fn is(own: Address, class: i32) -> bool {
    own.component().and_then(|own| own.is_class(class)) == Some(true)
}

/// `own` is a zone or a highway.
pub(super) fn is_space(own: Address) -> bool {
    is(own, zone::CLASS_ID)
}

/// `space` is a highway, which X4 has as a kind of zone.
pub(super) fn is_highway(space: Address) -> bool {
    is(space, class_id::proposed::HIGHWAY as i32)
}

/// `ship` hangs in no zone, or in a highway: X4 lays nothing out there.
pub(super) fn is_nowhere(ship: Address) -> bool {
    !has_zone(parent_of(ship).load_plain::<Address>())
}

/// `ship` hangs in a highway, or in the scene X4 shows its tunnel with.
pub(super) fn is_in_highway(ship: Address) -> bool {
    highway_of(ship).is_some()
}

/// The highway `ship` hangs in, or in the scene of which it does.
pub(super) fn highway_of(ship: Address) -> Option<Address> {
    let space = space_from(parent_of(ship).load_plain::<Address>());
    (!space.is_null() && is_highway(space)).then_some(space)
}

/// `at` is a zone, but no highway, or lies in one.
fn has_zone(at: Address) -> bool {
    let space = space_from(at);
    !space.is_null() && is_space(space) && !is_highway(space)
}

/// The first zone or highway from `at` up; it is NULL, or neither of the two, when there is none.
fn space_from(mut at: Address) -> Address {
    for _ in 0..PARENTS {
        if at.is_null() || is_space(at) {
            break;
        }
        at = parent_of(at).load_plain::<Address>();
    }
    at
}

/// Where `own` says what it hangs on.
fn parent_of(own: Address) -> Address {
    own.offset(component::PARENT.offset)
}

/// Every PC, in the record's step: `ship` has the `thing` and hangs where X4 lays things out while `make` runs.
fn as_told(ship: Address, thing: Address, make: impl FnOnce() -> Address) -> Address {
    if stores::fill(ship, thing) {
        count(&FILLED);
    }
    from_the_told(ship, make)
}

/// `ship` hangs on `space` while `run` runs.
fn hung<R: Default>(ship: Address, space: Address, run: impl FnOnce() -> R) -> R {
    let (hangs, before) = (parent_of(ship), parent_of(ship).load_plain::<Address>());
    if space == before {
        return run();
    }
    count(&MOVED);
    crate::perf::pipe_path::before_lock(); // a pass at work reads what ships hang on
    hangs.store_plain::<Address>(space);
    guard::finally(run, || hangs.store_plain::<Address>(before))
}

/// The zone of the map next to `ship`, and how the ship flies in there: X4 climbs from a ship by what it hangs on, so it hangs
/// on what its place is told in.
fn into_a_zone(ship: Address) -> Option<(Address, Flight)> {
    let zone = moves::next_to(ship)?;
    Some((zone, flown::flight_in_space(ship, zone)?))
}

/// Every PC in the same step: X4 lays something out of `ship` by `make`. In a sector with an owner it comes out where that ship
/// was told last, and into the zone it was told to be in; if nobody else knows that one, into the next zone of the map.
pub(super) fn from_the_told<R: Default>(ship: Address, make: impl FnOnce() -> R) -> R {
    comes_out(ship, doings::is_doing(), make)
}

/// Every PC, in the step of its record: `who`, a ship or a station, calls for help with a drone of the kind `drone`, by `make`.
pub(super) fn calls(who: Address, drone: Option<Address>, make: impl FnOnce()) {
    let out = || {
        // It comes up through a bay as a laser tower does, and has its name from what it hangs on.
        drone.into_iter().for_each(|drone| berths::clear_bays(who, drone));
        make();
    };
    if !pilot::is_ship(who) {
        return out();
    }
    count(&CALLS);
    comes_out(who, true, out);
}

/// See `from_the_told`; `is_script`: a script's ship does it, and no player's click.
fn comes_out<R: Default>(ship: Address, is_script: bool, make: impl FnOnce() -> R) -> R {
    let key = local::sector_key(ship.value());
    let has_owner = decides(key) != Decides::Everyone;
    let space = |flight: &Flight| registry::find(flight.parent).map(Address::of);
    // If what it was told to hang on is gone here, it goes as for a ship nothing was told of: a thing at another place is
    // better than one that is missing on one PC.
    let known = has_owner.then(|| told::known(ship, key)).flatten().filter(|told| space(told).is_some());
    if has_owner && known.is_none() {
        count(&UNTOLD);
    }
    let by_all = if known.is_some() { ship.value() } else { 0 };
    let here = || Some(ship).filter(|&own| is_script && is_nowhere(own)).and_then(told::flight_of);
    let Some((flight, on)) = known.or_else(here).and_then(|own| Some((own, space(&own)?))) else {
        return make();
    };
    LAYING.set(by_all);
    let lays = || {
        hung(ship, on, || {
            // A player on a highway gets X4's own no; a script's ship was in none when its owner asked.
            if has_zone(on) || !is_script && Some(on) != local::sector_of(ship.value()) {
                return make();
            }
            let Some((zone, flight)) = into_a_zone(ship) else { return make() };
            told::stands_in(ship, flight, || hung(ship, zone, make))
        })
    };
    guard::finally(|| told::stands_in(ship, flight, lays), || LAYING.set(0))
}

/// A box of X4's: how large something is, and where it lies.
const BOX: usize = 0x70;

/// X4's list of the boxes that are in the way: the first one, the end of the last, the end of the room; and that room.
#[repr(C, align(16))]
pub(super) struct Boxes {
    /// X4's list, and nothing.
    pub(super) list: [usize; 4],
    /// X4 puts one here for the object handed in with it. A list without room X4 would make longer itself.
    room: [u8; 2 * BOX],
}

impl Boxes {
    /// Empty.
    pub(super) const fn new() -> Self {
        Self { list: [0; 4], room: [0; 2 * BOX] }
    }

    /// What X4 is handed: this list, without a box, and the `object` whose box is to be in it. It looks at nothing else then.
    pub(super) fn of(&mut self, object: usize) -> [usize; 2] {
        let first = self.room.as_mut_ptr().expose_provenance();
        self.list = [first, first, first + self.room.len(), 0];
        [self.list.as_mut_ptr().expose_provenance(), object]
    }
}

/// Where something lies, as X4 has it: the place, then three rows of how it is turned.
#[repr(C, align(16))]
struct Place([f32; 16]);

impl Place {
    /// Where it stands.
    fn at(&mut self) -> usize {
        self.0.as_mut_ptr().expose_provenance()
    }

    /// Where the thing lies.
    fn place(&self) -> [f32; 3] {
        [self.0[0], self.0[1], self.0[2]]
    }
}

/// X4 looks for room beside a ship for what comes out of it: see the head.
#[allow(clippy::too_many_arguments)]
pub(super) extern "C" fn on_room(
    space: usize,
    to: usize,
    boxes: usize,
    at: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
    j: usize,
    k: usize,
    kept: usize,
    but: usize,
    what: usize,
    l: usize,
    m: usize,
    n: usize,
) -> usize {
    let ask = zone::proposed::function::GET_SAFE_POS.as_c_fn::<SafeFn>();
    let as_x4 =
        |to: usize| ask(space, to, boxes, at, a, b, c, d, e, f, g, h, i, j, k, kept, but, what, l, m, n);
    let ship = LAYING.get();
    if ship == 0 || !gate::on_frame_thread() {
        return as_x4(to);
    }
    let word = tls::x4_block().offset(thread_state::RNG_STATE);
    let before = word.load_plain::<u64>();
    let mut alone = Place([0.0; 16]);
    as_x4(alone.at());
    word.store_plain::<u64>(before);
    let (mut list, mut beside) = (Boxes::new(), Place([0.0; 16]));
    let mut handed = list.of(ship);
    let handed = handed.as_mut_ptr().expose_provenance();
    // By the live ship, which flies as it was told now, not by X4's picture of it.
    ask(space, beside.at(), handed, at, a, b, c, d, e, f, g, h, i, j, k, 0, 0, 0, 0, m, n);
    let mut from = Place(Address::new(at).load_plain::<[f32; 16]>());
    from.0[..4].copy_from_slice(&beside.0[..4]);
    let answer = ask(space, to, 0, from.at(), a, b, c, d, e, f, g, h, i, j, k, 0, 0, safe::filter(), l, m, n);
    count(&ROOMS);
    if share::distance(alone.place(), Address::new(to).load_plain::<[f32; 3]>()) > 1.0 {
        count(&CROWDED);
    }
    answer
}

/// A script has `ship` lay out something of the kind `thing`, with `MAKERS[KIND]`.
pub(super) extern "C" fn on_make<const KIND: usize>(
    ship: Address,
    to: Address,
    thing: Address,
    now: f64,
) -> Address {
    let make = image::address(MAKERS[KIND]).as_c_fn::<MakeFn>().expect("laid_out: X4's own function");
    let make = || {
        if KIND == TOWER && doings::is_doing() && !thing.is_null() {
            berths::clear_bays(ship, thing); // here the ship is somewhere, and so is who has to leave
        }
        make(ship, to, thing, now)
    };
    if !super::requested() || !doings::is_doing() && runs() != Runs::Everyone {
        return make(); // only this PC has the ship
    }
    let to = if doings::is_doing() { as_told(ship, thing, make) } else { from_the_told(ship, make) };
    let made = to.load_plain::<Address>();
    note(ship, made, KIND);
    note_place(ship, made);
    if !made.is_null() {
        supplied::took(ship, thing);
    }
    if KIND == TOWER && doings::is_doing() && !made.is_null() {
        order(ship, made);
    }
    to
}

/// The dock of a ship that `own` hangs in, a bay or a store, and that ship.
pub(super) fn dock_of_a_ship(own: Address) -> Option<(Address, Address)> {
    let dock = parent_of(own).read::<Address>().filter(|&dock| !dock.is_null() && berths::is_dock(dock))?;
    Some((dock, built::station_of(dock))).filter(|&(_, ship)| !ship.is_null() && pilot::is_ship(ship))
}

/// The runtime ID of the ship that names the object at `object`, which X4 made in this step with the runtime ID `runtime`, in
/// the place of what it hangs on: it is a ship itself, every PC made it, and it is to come up from that other one. None: what
/// it hangs on names it.
pub(crate) fn launched_from(object: usize, runtime: u64) -> Option<u64> {
    let ship = comes_up_from(Address::new(object), runtime)?;
    count(&BY_SHIP);
    Some(ship)
}

/// See `launched_from`; nothing is counted.
fn comes_up_from(own: Address, runtime: u64) -> Option<u64> {
    if !super::requested() || is_own(runtime) || !pilot::is_ship(own) {
        return None;
    }
    let (_, ship) = dock_of_a_ship(own)?;
    Some(ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// The runtime ID of the ship that the live `own` with the runtime ID `runtime` is to come up from, if that is a laser tower
/// every PC has just made.
pub(super) fn tower_from(own: Address, runtime: u64) -> Option<u64> {
    comes_up_from(own, runtime).filter(|_| lone::is_tower(own))
}

/// Every PC had `ship` lay out `made`, with `MAKERS[kind]`.
fn note(ship: Address, made: Address, kind: usize) {
    count(if made.is_null() { &NONE } else { &MADE });
    if !made.is_null() && dock_of_a_ship(made).is_some_and(|(dock, _)| books::is_store(dock)) {
        count(&WAITS);
    }
    // A new one has no key yet, and which place in the ship it hangs in is each PC's own.
    let made = if made.is_null() { 0 } else { key_at(made).unwrap_or(1) };
    SUM.store(built::more(SUM.load(Relaxed), key_at(ship).unwrap_or(0), kind as u64, made), Relaxed);
}

/// `made` has come out of `ship`: where it hangs, and where there. One that is to come up from its ship has no place outside yet.
fn note_place(ship: Address, made: Address) {
    let on = if made.is_null() { made } else { parent_of(made).load_plain::<Address>() };
    if on.is_null() || berths::is_dock(on) {
        return;
    }
    let Some(place) = share::place_in(made, on) else { return };
    let hangs = key_at(on).unwrap_or(0);
    let own = place.iter().fold(hangs, |own, at| lockstep::mix(own ^ u64::from(at.to_bits())));
    PLACES.store(lockstep::mix(PLACES.load(Relaxed) ^ own), Relaxed);
    LAST.add([gate::tick(), key_at(ship).unwrap_or(0), hangs, own & 0xff_ffff]);
}

/// A player's click of a launch, on every PC in the same step: `call`, X4's own function, for the ship with the runtime ID
/// `ship`.
fn click(ship: u64, call: impl FnOnce() -> u64) -> u64 {
    let find = || registry::find(ship).map(Address::of).filter(|&own| pilot::is_ship(own));
    match super::requested().then(find).flatten() {
        Some(own) => supplied::from_the_told(own, || from_the_told(own, call)),
        None => call(),
    }
}

/// The new laser tower `tower` of `ship` gets its order, where the script that laid it out runs.
fn order(ship: Address, tower: Address) {
    let whose = decides(local::sector_key(ship.value()));
    if whose == Decides::Elsewhere {
        return;
    }
    let give = || {
        let give = image::address(GIVE.0).as_c_fn::<GiveFn>().expect("laid_out: X4's own function");
        let (called, mut without) = (Called::of(GUARDS), Nothing::new());
        let mut frame = Fresh::new(); // X4 only asks it for its name, for a line in its log
        let order =
            give(tower, called.at(), without.at(), frame.at().value(), DEFAULT, 0, 0, ACTION.as_ptr().cast());
        count(if order.is_null() { &REFUSED } else { &ORDERED });
    };
    if whose == Decides::Everyone {
        return give();
    }
    dies_docked::laid(ship);
    // The order's number is one of this PC's own, as every order's of a ship in its sectors.
    local::by_some(give);
}

/// The part of the row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_la_made", &MADE),
        ("sown_la_none", &NONE),
        ("sown_la_idle", &IDLE),
        ("sown_la_filled", &FILLED),
        ("sown_la_moved", &MOVED),
        ("sown_la_ordered", &ORDERED),
        ("sown_la_refused", &REFUSED),
        ("sown_la_by_ship", &BY_SHIP),
        ("sown_la_waits", &WAITS),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_la_sum", SUM.load(Relaxed));
}

/// The part of `PERF_FRESH`: where things came out.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_la_told", TOLD.load(Relaxed));
    row.u64("sown_la_untold", UNTOLD.load(Relaxed));
    row.hex_u64("sown_la_place_sum", PLACES.load(Relaxed));
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    LAST.field(row, "sown_la_last");
    row.u64("sown_la_rooms", ROOMS.load(Relaxed));
    row.u64("sown_la_crowded", CROWDED.load(Relaxed));
    row.u64("sown_la_calls", CALLS.load(Relaxed));
}

/// What C calls (presentation/ui/replay/ui_replay/calls.h).
mod c_api {
    use x4::c::slice;

    /// X4's function with a click's eight arguments.
    type CallFn = extern "C" fn(u64, u64, u64, u64, u64, u64, u64, u64) -> u64;

    x4::c_api_function! { [] x4sown lays(call: CallFn, arguments: *const u64) -> u64 = {
        let &[a, b, c, d, e, f, g, h] = slice(arguments, 8).first_chunk::<8>().expect("laid_out: a click's arguments");
        super::click(a, || call(a, b, c, d, e, f, g, h))
    } }
}

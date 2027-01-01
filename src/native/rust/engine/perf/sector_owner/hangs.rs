//! What a ship of an owned sector hangs on, for a script from outside: its zone, the dock it stands on, what holds it.
//! On the owner's PC the ship flies on from zone to zone, lands and starts; for all others it hangs where it was told last.
//! A script that flies to such a ship asks for its zone, so its own ship went elsewhere on one PC (MEASURED, 2,100 steps:
//! 1,150 such questions, and one in twenty ships asked for its place had another zone by then).
//!
//! X4 answers all these questions by climbing from the ship's parent. So it gets a stand-in for the ship, which hangs on
//! what was told, and climbs from there. The stand-in is the ship in all else.
//! How far a ship is from something X4 works out the same way: its place in what it hangs on, then link by link up from
//! there; a place it is given it even takes for one in there. What was told is the ship's place in what it was told to hang
//! on. So a ship that had come into another zone since was elsewhere on its owner's PC than on all others (MEASURED: three
//! such answers in 5,180 steps of q77-first and 3,680 of p78-apart1, all to the script that sends a faction's patrols,
//! which looks for the nearest enemy; the games stayed in step).
//! The station, the module, and the ship or station a ship is in were not among the questions at first. A ship lands and starts
//! in other steps on its owner's PC than on the others (MEASURED, words-0503-near, 3,440 ships asked: eleven had another
//! `station`, `module`, `controllable` and `defensible` on the two PCs; read from each PC's own X4). Told so they are the same
//! (words-0506-near, 3,792 ships, in step to its end); the `room` of sixteen was not, for it was not among them yet.
//! `sown_hg_places` counts these looks, the same on every PC.
//! X4 makes zones for ships and takes them away once they are empty. That is another step on each PC: on the owner's the
//! ship flies on, on the others it goes where X4's pathing pass takes it (MEASURED, s58-long, step 1,149: a scout hung on
//! a zone that was gone on one PC, and a faction's script had it arrive there alone). So on every PC X4's own count of
//! who holds a zone keeps it, while X4 looks whether it may go; `sown_tv_gone` counts what went all the same.
//! `sown_hg_sum` is made of every such look of the scripts that run on every PC: equal on all PCs, or this does not do
//! what it says. `sown_hg_untold` counts those at a ship nothing was told of, which hangs where it does here. The log of a
//! test (check=true) has the looks of each step, a line for each property: `=2` and the property's three digits, with the
//! ships and what they hung on.
//! X4's own words for the player (`player.zone`, `player.station`) go by the same way: `player_spaces`.
//! Not covered: somebody aboard who is asked for a dock, and a ship X4 made since, which only the owner has; how far it is
//! from hull to hull, or from something else to such a ship, and what a search by distance finds: `sown_tv_moved` counts.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::script_property_number::proposed as property;
use x4::data::{component, kill_check_event, zone};
use x4::{Address, Row, gate, image, lockstep, registry};

use super::events::count;
use super::{
    Decides, asks, decides, empties, leave, local, on_ropes, open_zones, pilot, told, turns, values, zones,
};

/// `distanceto`: how far the ship is from a thing or a place.
const FAR: u32 = 0x131;
/// `station`: the first one on the way up from the parent (0x12f520),
pub(super) const STATION: u32 = 0x4d0;
/// `module`: the same for a station's module (0xd36110),
const MODULE: u32 = 0x3a3;
/// `controllable` (0x493a30),
pub(super) const CONTROLLABLE: u32 = 0xe2;
/// `defensible` (0x328290)
pub(super) const DEFENSIBLE: u32 = 0x11c;
/// and `ship` (0x4815a0). A ship in a ship's dock has the outer one for these three.
pub(super) const SHIP: u32 = 0x4a1;
/// `room`: the one the dock is in that the ship stands on. It may be a part of a ship.
pub(super) const ROOM: u32 = 0x473;
/// The questions X4 answers by climbing from the parent.
const ANSWERED: [u32; 13] = [
    FAR,
    STATION,
    MODULE,
    ROOM,
    CONTROLLABLE,
    DEFENSIBLE,
    SHIP,
    property::CONTAINER,
    property::DOCK,
    property::HAS_CONTEXT,
    property::OBJECT,
    property::PARENT,
    property::ZONE,
];
/// Those whose answer is beyond every ship on the way: none of these is a part of a ship.
const BEYOND_SHIPS: [u32; 3] = [property::ZONE, STATION, MODULE];
/// Things between a ship and what it is in, at most.
const LINKS: usize = 16;
/// The kind of a look's line in the log of a test, above the property's number.
const LINE: u32 = 0x2000;
/// Ships in ships, at most.
const SHIPS: usize = 4;

/// Looks of scripts all PCs run,
static ALL: AtomicU64 = AtomicU64::new(0);
/// and one number made of them in order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those at a ship nothing was told of.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// Looks that got something else than what the ship hangs on here.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Looks for a station, a module, a room, or what flies or is flown around a ship: alike on every PC.
static PLACES: AtomicU64 = AtomicU64::new(0);
/// Zones that stayed because a ship hangs on them for the scripts from outside.
static STAYED: AtomicU64 = AtomicU64::new(0);
/// The zone that stays while X4 looks whether it may go, by its runtime ID; 0: none.
static HELD: AtomicU64 = AtomicU64::new(0);

/// What the object at `object` hangs on.
pub(super) fn parent_of(object: Address) -> Address {
    object.offset(component::PARENT.offset).load_plain::<Address>()
}

/// The ship at `object`, or the next one it is in.
pub(super) fn ship_over(object: Address) -> Option<Address> {
    let up = |at: &Address| Some(parent_of(*at)).filter(|up| !up.is_null());
    let all = core::iter::successors(Some(object).filter(|own| !own.is_null()), up);
    all.take(LINKS).find(|&own| pilot::is_ship(own))
}

/// The same for a look from outside: what is left of a ship that was told is that ship (`told::is_left`).
pub(super) fn told_over(object: Address) -> Option<Address> {
    Some(object).filter(|&own| !own.is_null() && told::is_left(own)).or_else(|| ship_over(object))
}

/// What `ship` hangs on by `parent`, or on the way to its zone (`is_far`) the last ship it is in; `over`: the ship something
/// is in.
pub(super) fn climb<T: Copy>(
    ship: T,
    is_far: bool,
    parent: impl Fn(T) -> T,
    over: impl Fn(T) -> Option<T>,
) -> T {
    let mut own = parent(ship);
    for _ in 0..SHIPS {
        let Some(next) = Some(own).filter(|_| is_far).and_then(&over) else { break };
        own = parent(next);
    }
    own
}

/// X4 answers the question for the property `number` by what a ship hangs on.
pub(super) fn covers(number: u32) -> bool {
    ANSWERED.contains(&number)
}

/// What `number` asks for is no part of a ship, so whoever is in one has what the outermost ship hangs on.
pub(super) fn is_beyond_ships(number: u32) -> bool {
    BEYOND_SHIPS.contains(&number)
}

/// A script asks for the property `number` of the object at `object`. The one X4 answers from.
pub(super) fn seen(object: usize, number: u32) -> usize {
    if !covers(number) || !told::is_outside() {
        return object;
    }
    let sector = local::sector_key(object);
    let there = decides(sector);
    let asked = Address::new(object);
    let is_far = is_beyond_ships(number);
    let ship = match there {
        Decides::Everyone => None,
        _ if is_far => told_over(asked),
        _ => Some(asked).filter(|&own| told::is_or_was_ship(own)),
    };
    let Some(ship) = ship else {
        return object;
    };
    let told = |own| told::hung_on(own, sector).unwrap_or_else(|| parent_of(own));
    let up = climb(ship, is_far, told, ship_over);
    // What this PC alone has on a rope is no told thing for the others: nothing is noted of it.
    if told::is_common() && !on_ropes::is_waiting(runtime_of(ship)) {
        let key = |own: Address| if own.is_null() { 0 } else { leave::key_of(runtime_of(own)).unwrap_or(0) };
        let sum = SUM.load(Relaxed);
        SUM.store(lockstep::seed(sum, gate::tick(), key(ship), key(up), u64::from(number), 0), Relaxed);
        count(&ALL);
        let is_place = [STATION, MODULE, CONTROLLABLE, DEFENSIBLE, SHIP, ROOM].contains(&number);
        PLACES.fetch_add(u64::from(is_place), Relaxed);
        UNTOLD.fetch_add(u64::from(told::parent_told(ship, sector).is_none()), Relaxed);
        if asks::wanted() {
            asks::answered(0, ship.value(), LINE | number, key(up));
        }
    }
    if up == parent_of(ship) {
        return object;
    }
    count(&OTHERWISE);
    told::hang(ship, up)
}

/// A search of a script from outside asks what the object at `object` hangs on. The one X4 answers from, when it is a ship
/// that something was told of. Nothing is noted as in `seen`: each PC comes to the ships in another order there.
pub(super) fn in_search(object: usize) -> Option<usize> {
    let sector = local::sector_key(object);
    let ship = Address::new(object);
    if decides(sector) == Decides::Everyone || !told::is_or_was_ship(ship) {
        return None;
    }
    let up = told::hung_on(ship, sector)?;
    Some(if up == parent_of(ship) { object } else { told::hang(ship, up) })
}

/// The runtime ID of the object at `object`.
pub(super) fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// X4 delivers `event` of `source` from now on: when it looks whether an empty zone may go, one that a ship still hangs on
/// for the scripts from outside stays, one another PC still has (`zones`), and in a sector that nobody owns those `empties`
/// names.
pub(super) fn begins(event: usize, source: usize) {
    let table = image::address(kill_check_event::global::VTABLE.rva).value();
    if source == 0 || Address::new(event).read::<usize>() != Some(table) {
        return;
    }
    let own = Address::new(source);
    let is_zone = own.component().and_then(|own| own.is_class(zone::CLASS_ZONE as i32)) == Some(true);
    let sector = local::sector_key(source);
    let there = decides(sector);
    let is_hung_on = there != Decides::Everyone && is_zone && told::is_hung_on(runtime_of(own));
    let stays = match there {
        _ if !is_zone => false,
        _ if zones::goes(own) => true, // X4 takes it away already
        Decides::Everyone => super::requested() && empties::look(own),
        // Between a turn's reading and its end none goes: nobody would be told. Nor one the others have by a record, nor one
        // a script waits for the end of.
        Decides::Here => {
            is_hung_on || turns::is_still(sector) || open_zones::stays(own) || zones::is_awaited(own)
        }
        Decides::Elsewhere => is_hung_on || zones::stays(own, sector),
    };
    if stays {
        over();
        values::keep_zone(own, true);
        HELD.store(runtime_of(own), Relaxed);
        STAYED.fetch_add(u64::from(is_hung_on), Relaxed);
    }
}

/// The delivery is over.
pub(super) fn over() {
    let held = HELD.swap(0, Relaxed);
    if let Some(own) = Some(held).filter(|&own| own != 0).and_then(registry::find) {
        values::keep_zone(Address::of(own), false);
    }
}

/// Another session begins.
pub(super) fn forget() {
    HELD.store(0, Relaxed);
    ALL.store(0, Relaxed);
    SUM.store(0, Relaxed);
    UNTOLD.store(0, Relaxed);
    PLACES.store(0, Relaxed);
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in
        [("sown_hg_all", &ALL), ("sown_hg_otherwise", &OTHERWISE), ("sown_hg_stayed", &STAYED)]
    {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_hg_sum", SUM.load(Relaxed));
}

/// The part of `PERF_MORE`.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_hg_untold", UNTOLD.load(Relaxed));
    row.u64("sown_hg_places", PLACES.load(Relaxed));
}

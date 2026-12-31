//! What a far ship is ordered to do, for X4's mission scripts: the kind of the order it is at, that of its order by
//! default, and the number a script can keep of such an order.
//!
//! A kind goes in a record as its place in `NAMES`: those X4's scripts compare with (READING of all of them). Any other
//! kind, a mod's too, is the last one of the list, which nobody compares with.
//!
//! An order has a number in X4, and a script that keeps an order keeps that. The orders of a ship in an owned sector have
//! other numbers on each PC. So the script gets one that is made of the ship's key and stands for `the order this ship is at`,
//! or for the one by default, whichever that is when somebody looks: X4 finds no order by it (its lowest 18 bits, the place
//! in X4's table, are nothing), and where X4's scripts change or call off an order `hauls::lookup` finds the ship's own.
//! The key of a ship that was made since the start is longer than the room there is: of that the number has the hash without
//! the step it was made in, and `ship` knows the rest of those a script got last. One it does not know (a number kept over a
//! join) is looked for among all ships, so every PC finds the same one. `sown_ha_sought` counts that; it is each PC's own.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{ai_order, component};
use x4::{Address, Cell, registry};

use super::events::count;
use super::{errands, leave, pilot};
use crate::determinism::creation::world_created::{CREATED_BIT, HASH_MASK};

/// The kinds that are told apart. The last one stands for all others.
pub(super) const NAMES: [&[u8]; 34] = [
    b"Attack",
    b"DeployToStation",
    b"DockAndWait",
    b"DockAt",
    b"Escort",
    b"Explore",
    b"ExploreUpdate",
    b"Flee",
    b"MiningCollect",
    b"MiningPlayer",
    b"MiningRoutine",
    b"MiningRoutine_Advanced",
    b"MiningRoutine_Basic",
    b"MiningRoutine_Expert",
    b"MoveDie",
    b"MoveGeneric",
    b"MoveWait",
    b"Patrol",
    b"Plunder",
    b"ProtectPosition",
    b"Recon",
    b"RescueShip",
    b"SalvageDeliver",
    b"SingleBuy",
    b"SingleSell",
    b"SingleTrade",
    b"TacticalOrder",
    b"TradePerform",
    b"TradeRoutine",
    b"TradeRoutine_Advanced",
    b"TradeRoutine_Basic",
    b"Wait",
    b"WaitForSignal",
    b"MoveToObject",
];
/// No order.
pub(super) const NONE: u8 = 0;
/// The number of the last kind; the first has 1.
pub(super) const LAST: u8 = NAMES.len() as u8;

/// Where X4 has these kinds; 0: it has none by this name.
static KINDS: [AtomicUsize; NAMES.len()] = [const { AtomicUsize::new(0) }; NAMES.len()];

/// Look for X4's kinds of orders anew.
pub(super) fn find() {
    for (to, name) in KINDS.iter().zip(NAMES) {
        to.store(errands::kind_named(name).value(), Relaxed);
    }
}

/// The number of the kind of `order`.
pub(super) fn number_of(order: Option<Address>) -> u8 {
    let Some(order) = order else { return NONE };
    let kind = order.offset(ai_order::proposed::DEFINITION).load_plain::<usize>();
    let at = KINDS.iter().position(|own| kind != 0 && own.load(Relaxed) == kind);
    at.map_or(LAST, |at| at as u8 + 1)
}

/// X4's kind with this number; 0: there is none.
pub(super) fn kind(number: u8) -> usize {
    let at = usize::from(number).checked_sub(1);
    at.and_then(|at| KINDS.get(at)).map_or(0, |own| own.load(Relaxed))
}

/// The highest bits of a number that stands for a ship's order,
const MARK: u64 = 0xa << 60;
/// the one that says it is the order by default,
const BY_DEFAULT: u64 = 1 << 59;
/// and where the ship's name begins in it: under it lies the place in X4's table.
const NAME_AT: u32 = 18;
/// In a name: the ship was made since the start. The bits under it are the hash of its key then, or the whole key.
const MADE: u64 = 1 << 40;
/// Names of ships that were made since the start, of which the keys are known here.
const KNOWN: usize = 1 << 10;

const _: () = assert!(HASH_MASK == MADE - 1 && MADE << NAME_AT < BY_DEFAULT);

/// The name in such a number of the ship with this key; None: it has no key, or there is no room for it.
pub(super) fn name_of(key: u64) -> Option<u64> {
    if key & CREATED_BIT != 0 {
        return Some(MADE | key & HASH_MASK);
    }
    Some(key).filter(|&key| key != 0 && key < MADE)
}

/// The number that stands for the order the ship with this name is at, or for that `by_default`.
pub(super) fn standing_for(name: u64, by_default: bool) -> u64 {
    MARK | u64::from(by_default) * BY_DEFAULT | name << NAME_AT
}

/// The name of the ship `number` stands for, and whether it means the order by default; None: it is an order's own number.
pub(super) fn stands_for(number: u64) -> Option<(u64, bool)> {
    let name = (number & !(MARK | BY_DEFAULT)) >> NAME_AT;
    let by_default = number & BY_DEFAULT != 0;
    let is_it = name != 0 && name < 2 * MADE && number == standing_for(name, by_default);
    is_it.then_some((name, by_default))
}

/// The names scripts got or asked for last, each with the key it was made of; 0: no ship has it.
static KEYS: [Cell<(u64, u64)>; KNOWN] = [const { Cell::new((0, 0)) }; KNOWN];
/// Names that were looked for among all ships.
pub(super) static SOUGHT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEYS.iter().for_each(|own| own.set((0, 0)));
    SOUGHT.store(0, Relaxed);
}

/// The number a script gets for an order of the ship with this key (`standing_for`); 0, which X4 takes for no order: it can
/// have none.
pub(super) fn give(key: u64, by_default: bool) -> u64 {
    let Some(name) = name_of(key) else { return 0 };
    KEYS[name as usize % KNOWN].set((name, key));
    standing_for(name, by_default)
}

/// This PC's ship with the name `name`.
pub(super) fn ship(name: u64) -> Option<Address> {
    if name < MADE {
        return leave::here(name);
    }
    let place = &KEYS[name as usize % KNOWN];
    if place.get().0 != name {
        place.set((name, sought(name)));
    }
    leave::here(place.get().1)
}

/// The key of the live ship with the name `name`; 0: there is none.
fn sought(name: u64) -> u64 {
    count(&SOUGHT);
    let mut found = 0;
    let Some(map) = registry::map() else { return found };
    registry::each_live(map, |object| {
        let own = Address::of(object);
        if pilot::is_ship(own) {
            let runtime = own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
            found = leave::key_by_all(runtime).filter(|&key| name_of(key) == Some(name)).unwrap_or(found);
        }
    });
    found
}

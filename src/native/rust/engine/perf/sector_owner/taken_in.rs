//! Somebody in a suit comes aboard. When the crew of a player's ship leaves it under fire, or a player sends a ship for
//! somebody who floats in space, the suit docks and its script puts who is in it into the crew. (The ship's own script does
//! that for a suit that found no way into a dock.) The suit is gone in the next line. In an owned sector that script runs on
//! the owner's PC alone, and nothing told it: only there had the ship one more aboard, for good. MEASURED: it did not happen
//! in 14 games; a player can make it happen at any time.
//!
//! So the owner tells it (`records`): the ship or the station, and who it is, by the seed of face and name, the macro, the
//! work and the skills, all of it read from the person as X4 does. X4 leaves it out then, and in the record's step every PC,
//! the owner too, takes that one aboard by X4's own function. Neither the suit nor the person has to be there any longer.
//!
//! X4's scripts of ships use that action for one more thing: the marine who has claimed a found ship goes back into its crew.
//! That script goes on with whom it gets, so it can not wait for a record; such a sector is everybody's by then (`found`).
//! `sown_ti_alone` counts where X4 did it on this PC alone, for that or because the ship or the person is this PC's own.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::controllable::proposed::PERSON_BYTES;
use x4::data::controllable::proposed::function::ADD_PERSON;
use x4::data::{class_id, component, npc_roles, value};
use x4::{Address, Row, image, registry};

use super::commands::Runs;
use super::doings::ActFn;
use super::events::count;
use super::gives::seen;
use super::records::{self, Numbers};
use super::trade::sites::{Site, original};
use super::wanted::{as_its, who, x4s};
use super::wishes::Asks;
use super::{built, leave, stores};

/// X4 takes a person aboard: the ship or station, the person, whether the room there does not matter. Null: no room.
type AddFn = extern "C" fn(Address, Address, u8) -> Address;

/// See `AddFn`, with the SHA-256 of its first 16 bytes; `trade::sites` looks at them.
pub(super) const CALLED: [(u32, &CStr); 1] =
    [(ADD_PERSON.rva, c"b3ed749f7ba9f66e476e9df728321e31245c7cd587119a4137fa658092fff1bb")];

/// Where the action says who gets the person,
const TO: usize = 0x28;
/// who it is,
const WHO: usize = 0x48;
/// as what,
const ROLE: usize = 0x78;
/// whether the room there does not matter,
const ANYWAY: usize = 0x88;
/// and in which variable the script wants to have the person; type 0: in none.
const NAME: usize = 0x98;
/// A value's type: a role of the crew.
const TYPE_ROLE: u32 = 0x4c;
/// Where a role has its mark.
const MARK: usize = 0x16c;

/// In a person: the seed of face and name,
const SEED: usize = 0x4d0;
/// what they work as, with the skills behind it,
const WORK: usize = 0x3d0;
/// and when they arrive: 0, they are here.
const ARRIVES: usize = 0x3d8;
/// A mark of the work X4 leaves out when somebody comes aboard. In a record it says that the room there does not matter.
const LEFT_OUT: u64 = 8;

/// What scripts ask for.
static ASKS: Asks = Asks::new();
/// X4 did it on this PC alone.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Everybody taken aboard, on which ship: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    ASKS.apart.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    ASKS.forget();
    SUM.store(0, Relaxed);
}

/// A script puts somebody into the crew of a ship or a station.
pub(super) extern "C" fn on_person(own: Address, state: usize, frame: usize) {
    match who() {
        Runs::Elsewhere => return,
        Runs::Here => {
            if let Some(told) = told(own, frame) {
                return ASKS.ask(records::TAKEN_IN, Some(told));
            }
            count(&ALONE);
        }
        Runs::Everyone => {}
    }
    original::<ActFn>(Site::TakenIn)(own, state, frame);
}

/// What the record of the action `own` says; None: X4 has to do it at once.
fn told(own: Address, frame: usize) -> Option<[u64; 4]> {
    if own.offset(NAME).load_plain::<u32>() != 0 {
        return None;
    }
    let thing = |kind: u32, held: u64| Some(held).filter(|_| kind == value::TYPE_COMPONENT);
    let to = seen(own.offset(TO), frame, |kind, held| thing(kind, held).and_then(leave::key_told))?;
    let person = seen(own.offset(WHO), frame, thing).and_then(registry::find)?;
    if person.is_class(class_id::proposed::NPC as i32) != Some(true) {
        return None;
    }
    let person = Address::of(person);
    if person.offset(ARRIVES).load_plain::<u64>() != 0 {
        return None;
    }
    let role = seen(own.offset(ROLE), frame, |kind, held| (kind == TYPE_ROLE && held != 0).then_some(held));
    let mark = role.map_or(0, |role| Address::new(role as usize).offset(MARK).load_plain::<u32>());
    let all = image::load_global(&npc_roles::proposed::global::INSTANCE);
    let all = all.offset(npc_roles::proposed::ALL).load_plain::<u32>();
    let is_anyway = seen(own.offset(ANYWAY), frame, |kind, held| kind != 0 && held != 0);
    let work = as_role(person.offset(WORK).load_plain::<u64>(), mark, all);
    let kind = stores::name_of(person.offset(component::MACRO).load_plain::<Address>())?;
    let seed = person.offset(SEED).load_plain::<u64>();
    Some([to, seed, kind, work & !LEFT_OUT | if is_anyway { LEFT_OUT } else { 0 }])
}

/// The work and skills `work` with the role of the mark `mark` in place of the one it has; `all`: the marks of all roles. A
/// mark that is none of them changes nothing, as in X4.
pub(super) fn as_role(work: u64, mark: u32, all: u32) -> u64 {
    if mark & all == 0 { work } else { work & !u64::from(all) | u64::from(mark) }
}

/// Somebody aboard, as X4 lays them out in the list of a ship or a station.
#[repr(C)]
struct Person {
    /// The macro.
    kind: Address,
    /// See `SEED`,
    seed: u64,
    /// `WORK`
    work: u64,
    /// and `ARRIVES`.
    arrives: u64,
}

const _: () = assert!(size_of::<Person>() == PERSON_BYTES as usize);

/// Every PC, in the record's step: that one comes aboard.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    ASKS.go(slot, kind, numbers, |&[to, seed, kind, work, ..]| {
        let Some((ship, kind)) = leave::here(to).zip(stores::macro_of(kind)) else {
            return false;
        };
        let person = Person { kind, seed, work: work & !LEFT_OUT, arrives: 0 };
        let at = Address::new(core::ptr::from_ref(&person).expose_provenance());
        let is_anyway = u8::from(work & LEFT_OUT != 0);
        let mut is_there = false;
        as_its(ship, || is_there = !x4s::<AddFn>(ADD_PERSON.rva)(ship, at, is_anyway).is_null());
        SUM.store(built::more(SUM.load(Relaxed), to, seed, work ^ u64::from(is_there)), Relaxed);
        is_there
    });
}

/// The part of the `PERF_UNLIKE` row. `sown_ti_done`, `_void` and `_sum` are the same on every PC, `_unsent` and `_apart` 0.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_ti_done", &ASKS.done),
        ("sown_ti_void", &ASKS.void),
        ("sown_ti_told", &ASKS.told),
        ("sown_ti_alone", &ALONE),
        ("sown_ti_unsent", &ASKS.unsent),
        ("sown_ti_apart", &ASKS.apart),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex64("sown_ti_sum", SUM.load(Relaxed));
}

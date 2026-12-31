//! The crew a ship is ordered with. A yard's script hands the people of a build over: when a new ship is finished, and
//! before one that is there is fitted out. X4 lets go who is to leave the ship, gives those who stay their new work, and
//! takes the new ones from the people who live in the yard, by dice. In an owned sector that script runs on the owner's PC
//! alone: only there had the ship its crew.
//!
//! So the owner tells the ship and the build (`records`). In the record's step every PC, the owner too, has X4 do all of
//! it, with the record's own random word. The build is there on every PC and says the same everywhere; X4 keeps a finished
//! one for two seconds more, some steps longer than a record is on its way. When it is gone, it is gone on every PC, and
//! counts as void.
//!
//! A build's people come once. A yard's script hands them over again each time it finds the slot it wants for a ship about
//! to begin another build, which in an owned sector takes some steps: X4 would take new people for each time.
//!
//! A player who has a ship of theirs fitted out at another's yard gets the money back for people the yard did not have. The
//! script asks for that sum in the same breath and takes it off what the player still owes; in an owned sector it hears of
//! nothing. So the record says that the script asks, and in the record's step every PC gives it back, by the script's own
//! rule: only when there is still room aboard.
//!
//! Not covered: people a script takes from one ship to another, whose scripts go on with who came.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::controllable::proposed::function::DEFAULTS_OF_MACRO;
use x4::data::controllable::proposed::{PEOPLE, PERSON_BYTES};
use x4::data::std::proposed::function::FREE;
use x4::{Address, Row, registry};

use super::commands::Runs;
use super::events::count;
use super::gives::key_at;
use super::records::{self, Numbers};
use super::wanted::{as_its, who, x4s};
use super::wishes::Asks;
use super::{built, doings, lacks, leave, numbers};

/// X4 hands the people of a build over: the ship, the task's number, where those go who found no room or were not to be
/// had, those who could not leave, and those who came. Each of the three may be missing.
pub(super) type CrewFn = extern "C" fn(Address, u64, Address, Address, Address);
/// What X4 knows of all ships of a macro.
type DefaultsFn = extern "C" fn(Address) -> Address;
/// Memory of X4's is given back.
type FreeFn = extern "C" fn(Address);

/// See `CrewFn`. X4's scripts call it at one place, where `trade::sites` stands.
pub(super) const CREW: u32 = 0x45_8180;
/// See `DefaultsFn` and `FreeFn`, with the SHA-256 of their first 16 bytes; `trade::sites` looks at them.
pub(super) const CALLED: [(u32, &CStr); 2] = [
    (DEFAULTS_OF_MACRO.rva, c"0d3b6ebcddbf4e7f253db52bef0537c042cc4bcc9183713a04e02b798b646730"),
    (FREE.rva, c"536a553359834d1855190f21b6c2180ba29a3709e95303a8471bbee4f9ef2d67"),
];

/// A person aboard: the seed that makes its face and its name,
const SEED: usize = 8;
/// then its work with other marks, and its skills.
const WORK: usize = 0x10;

/// In a ship: its macro,
const MACRO: usize = 0x60;
/// and in what X4 knows of that: for how many people there is room.
const ROOM: usize = 0xbc0;
/// In a build task: the yard, by its runtime ID,
const YARD: usize = 0x18;
/// and the faction the build is for.
const BUYER: usize = 0x38;
/// Bytes of an entry of a list of people: some of one kind, or somebody by name;
const ENTRY: usize = 0x28;
/// how many, 0: somebody by name;
const MANY: usize = 0x10;
/// and what each of them costs.
const PRICE: usize = 0x20;
/// A list larger than this begins behind the address its memory was given out at, which stands right before it.
const LARGE: usize = 0xfff;

/// What scripts ask for.
static ASKS: Asks = Asks::new();
/// The builds whose people were handed over last, by their numbers.
static HAD: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();
/// A script wants to know who did not come, to give the money back.
static UNPAID: AtomicU64 = AtomicU64::new(0);
/// The money given back for them: the same on every PC.
static BACK: AtomicU64 = AtomicU64::new(0);
/// Crews handed over on every PC, by a record or because all of them run the script: the same on every PC.
static HANDED: AtomicU64 = AtomicU64::new(0);
/// Everybody who was aboard after it, each time: the same on every PC.
static ABOARD: AtomicU64 = AtomicU64::new(0);
/// Those people, and the money: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    ASKS.apart.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    ASKS.forget();
    HAD.clear();
    BACK.store(0, Relaxed);
    SUM.store(0, Relaxed);
}

/// A script hands the people of the build `task` to `ship`.
pub(super) extern "C" fn on_crew(ship: Address, task: u64, out: Address, stay: Address, come: Address) {
    match who() {
        Runs::Elsewhere => {}
        Runs::Here => {
            if HAD.has(task, 0) {
                return count(&ASKS.late);
            }
            let key = key_at(ship).filter(|_| !numbers::is_own(task));
            let is_asked = !out.is_null();
            ASKS.ask(records::CREW, key.map(|key| [key, task, u64::from(is_asked), 0]));
            if key.is_some() {
                UNPAID.fetch_add(u64::from(is_asked), Relaxed);
                return;
            }
            // Only this PC has the ship or the build: X4 does it, as it always did.
            x4s::<CrewFn>(CREW)(ship, task, out, stay, come);
        }
        Runs::Everyone => {
            x4s::<CrewFn>(CREW)(ship, task, out, stay, come);
            note(ship);
        }
    }
}

/// Every PC, in the record's step: the people of the build come aboard.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    ASKS.go(slot, kind, numbers, |&[key, task, is_asked, ..]| {
        let Some((ship, build)) = leave::here(key).zip(built::task_of(task)) else {
            return false;
        };
        HAD.add(task, 0);
        let mut missing = Missing::new();
        let out = if is_asked != 0 { missing.at() } else { Address::NULL };
        as_its(ship, || x4s::<CrewFn>(CREW)(ship, task, out, Address::NULL, Address::NULL));
        note(ship);
        let money = missing.price();
        drop(missing);
        if money != 0 && has_room(ship) {
            give_back(build, money, key ^ task);
        }
        true
    });
}

/// The people who did not come, as X4 lists them: from, to, the end of its memory, and the marks its scripts' actions give
/// such a list.
#[repr(C)]
struct Missing([u64; 3], [u32; 2]);

impl Missing {
    /// Nobody.
    fn new() -> Self {
        Self([0; 3], [0x1_0000, 0x101])
    }

    /// The list, for X4.
    fn at(&mut self) -> Address {
        Address::new(core::ptr::from_mut(self).expose_provenance())
    }

    /// What they would have cost together.
    fn price(&mut self) -> u64 {
        price(self.at().load_plain::<[usize; 2]>())
    }
}

impl Drop for Missing {
    fn drop(&mut self) {
        let [first, _, end] = self.at().load_plain::<[usize; 3]>();
        if first != 0 {
            let at = Address::new(first);
            let is_large = end - first > LARGE;
            let given = if is_large { Address::new(first - 8).load_plain::<Address>() } else { at };
            x4s::<FreeFn>(FREE.rva)(given);
        }
    }
}

/// What the people in X4's list from `first` to `end` cost together, as X4's scripts are told.
pub(super) fn price([first, end]: [usize; 2]) -> u64 {
    (first..end).step_by(ENTRY).map(Address::new).fold(0, |all, own| {
        let many = own.offset(MANY).load_plain::<u32>().max(1);
        all.wrapping_add(own.offset(PRICE).load_plain::<u64>().wrapping_mul(many.into()))
    })
}

/// There is room for somebody more aboard the live `ship`: so it was the yard that had nobody.
fn has_room(ship: Address) -> bool {
    let known = x4s::<DefaultsFn>(DEFAULTS_OF_MACRO.rva)(ship.offset(MACRO).load_plain::<Address>());
    known.offset(ROOM).load_plain::<u64>() > aboard(ship.offset(PEOPLE)).count() as u64
}

/// Every PC: the yard of `build` gives the faction it is for `money` back; `what` makes the random word.
fn give_back(build: Address, money: u64, what: u64) {
    let buyer = build.offset(BUYER).load_plain::<Address>();
    let yard = registry::find(build.offset(YARD).load_plain::<u64>()).map(Address::of);
    if let Some(yard) = yard.filter(|_| !buyer.is_null()) {
        doings::gives(yard, buyer, money, what);
        BACK.fetch_add(money, Relaxed);
        SUM.store(built::more(SUM.load(Relaxed), what, money, 1), Relaxed);
    }
}

/// Every PC handed `ship` its people: note all who are aboard.
fn note(ship: Address) {
    count(&HANDED);
    let mut sum = built::more(SUM.load(Relaxed), key_at(ship).unwrap_or(0), 0, 0);
    for (seed, work) in aboard(ship.offset(PEOPLE)) {
        count(&ABOARD);
        sum = built::more(sum, seed, work, 0);
    }
    SUM.store(sum, Relaxed);
}

/// The people in X4's list at `list`: the seed of each, then its work and skills.
pub(super) fn aboard(list: Address) -> impl Iterator<Item = (u64, u64)> {
    let [first, end] = list.load_plain::<[usize; 2]>();
    (first..end).step_by(PERSON_BYTES as usize).map(|at| {
        let own = Address::new(at);
        (own.offset(SEED).load_plain::<u64>(), own.offset(WORK).load_plain::<u64>())
    })
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_pp_told", &ASKS.told),
        ("sown_pp_late", &ASKS.late),
        ("sown_pp_strangers", &ASKS.strangers),
        ("sown_pp_unsent", &ASKS.unsent),
        ("sown_pp_unpaid", &UNPAID),
        ("sown_pp_back", &BACK),
        ("sown_pp_done", &ASKS.done),
        ("sown_pp_void", &ASKS.void),
        ("sown_pp_handed", &HANDED),
        ("sown_pp_aboard", &ABOARD),
        ("sown_pp_apart", &ASKS.apart),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_pp_sum", SUM.load(Relaxed));
}

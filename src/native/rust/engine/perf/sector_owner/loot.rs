//! What a ship picks up. In the moment a ship touches a crate, or its script collects it, X4 gives what goes into pockets
//! to the one at its wheel and the crate's money to the faction of the ship. In a sector with an owner that is on the
//! owner's PC alone. The crate itself comes with the owner's turn; pockets and accounts lie in no
//! sector, and nobody told them. A player's far ship pays into that player's account so, and what is paid with it next
//! parts the worlds. (By the rule `far` the sectors around a player have no owner: what the ship they fly takes is
//! booked on every PC alike. By `near` or `all` it would be like the others.)
//!
//! What goes into the hold is told by `trade::stowed`.
//!
//! So X4 only says what would go into the pockets, a question it has itself, and goes on as if it lay there: the crate is
//! emptied and gone. The owner tells who, the ware and how many, or whose ship and how much money (`records`), and in the
//! record's step every PC, the owner too, has X4 put it there. The money a script gives a player for what a drone brought
//! goes the same way; wares it hands over: `doings`.
//!
//! A ship's copy that touches a crate takes nothing (`sown_lo_copies`). Its end was the owner's to tell, so the crate stayed
//! (`leave::hold_death`), but emptied, and marked as taken: once the sector was everybody's no ship could have it on that PC
//! any more, and on the others one could (READING, 0x3ce170 and 0x3cde40).
//!
//! Crates of ammunition, shields, data and blueprints: `crates_whole`. Not covered: the chests a player opens on foot
//! (0x84b190).
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::value;
use x4::{Address, Cell, Row, gate, guard, image, mem};

use super::commands::Runs;
use super::doings::{self, Told};
use super::events::count;
use super::gives::key_at;
use super::records::{self, Numbers};
use super::trade::sites::{Site, original};
use super::wanted::{as_its, who, x4s};
use super::{Decides, built, crates_whole, decides, drops, lacks, leave, local, trade, values};

/// X4 empties a crate into the ship that touches or collects it: the crate, the ship.
pub(super) type TakeFn = extern "C" fn(Address, Address);
/// X4 puts wares into somebody's pockets: who, the list of those it put there, the wares, whether it tells the player,
/// whether it only says which it would. That list.
pub(super) type PutFn = extern "C" fn(Address, Address, Address, u8, u8) -> Address;
/// X4 pays a faction: whom, how much, what for, and two objects it names in its books.
pub(super) type PayFn = extern "C" fn(Address, u64, u32, usize, usize);
/// The faction of an object.
type FactionFn = extern "C" fn(Address) -> Address;

/// See `PutFn`: where it stands in the table of whoever has pockets.
pub(super) const PUT: usize = 0x1cb8;
/// See `FactionFn`: the same.
const FACTION: usize = 0x1610;
/// See `PayFn`.
pub(super) const PAY: u32 = 0x9d_c550;
/// The SHA-256 of its first 16 bytes, the same on 9.00 and 634655.
const PAY_IS: &CStr = c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780";
/// The money in a crate.
const MONEY: usize = 0x450;

/// What a record gives: wares for the pockets. Every other number is money, and X4's word for what it is.
const WARES: u64 = 0;
/// X4's word for money out of a crate.
const FROM_CRATE: u32 = 0xd;
/// Records that stay free for the ships and the sectors themselves.
pub(super) const SPARE: usize = 256;

/// Whose is what the crate gives that a ship takes now, `Everyone` when none is taken.
pub(super) static TAKER: Cell<Decides> = Cell::new(Decides::Everyone);
/// What this PC has done.
static DID: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();

/// Records this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// No room among the records, or no name for the ware: nobody gets it.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Somebody only this PC has took it: it went X4's way.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Crates a ship's copy touched here while another PC decides.
static COPIES: AtomicU64 = AtomicU64::new(0);
/// Records of wares done, the same on every PC;
static PUTS: AtomicU64 = AtomicU64::new(0);
/// of money, the same;
static PAID: AtomicU64 = AtomicU64::new(0);
/// of somebody who was gone.
static VOID: AtomicU64 = AtomicU64::new(0);
/// Another PC could not do what this one did. More than 0: the PCs are apart.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Made of every record done: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    MISSING.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    TAKER.set(Decides::Everyone);
    MISSING.store(0, Relaxed);
    DID.clear();
    SUM.store(0, Relaxed);
}

/// X4's functions are the known ones.
pub(super) fn prepared() -> bool {
    image::mapped(PAY) && mem::hash_ok_at(image::address(PAY).as_c().cast_const(), 16, PAY_IS)
}

/// X4's function at `at` in the table of `object`.
pub(super) fn of_its_kind<F: x4::facts::CFn>(object: Address, at: usize) -> F {
    let own = object.load_plain::<Address>().offset(at).load_plain::<Address>();
    own.as_c_fn::<F>().expect("loot: a function of the object's kind")
}

/// Whose is what `ship` takes now. No script need run: a ship takes what it flies into.
pub(super) fn taker(ship: Address) -> Decides {
    let is_told =
        super::requested() && !leave::is_everybodys() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if !is_told {
        Decides::Everyone
    } else if leave::is_again() {
        Decides::Elsewhere
    } else {
        decides(local::sector_key(ship.value()))
    }
}

/// The ship that takes is a copy: another PC decides, and this one does not do its work after it either (`is_again`).
pub(super) fn is_a_copys(taker: Decides, is_again: bool) -> bool {
    taker == Decides::Elsewhere && !is_again
}

/// A copy touched a crate, and takes nothing.
pub(super) fn note_copy() {
    count(&COPIES);
}

/// See `TakeFn`.
pub(super) extern "C" fn on_take(picked: Address, ship: Address) {
    let own = || original::<TakeFn>(Site::Taken)(picked, ship);
    let (taker, key) = (taker(ship), key_at(ship));
    if taker == Decides::Everyone {
        return own();
    }
    if is_a_copys(taker, leave::is_again()) {
        return note_copy();
    }
    let Some(key) = key else {
        count(&STRANGERS);
        return own();
    };
    let money = picked.offset(MONEY).load_plain::<u64>();
    let faction = of_its_kind::<FactionFn>(ship, FACTION)(ship);
    if money != 0 && !faction.is_null() {
        // X4 pays nothing then, and leaves nothing in the crate either.
        picked.offset(MONEY).store_plain::<u64>(0);
        if taker == Decides::Here {
            tell(key, values::name_hash(faction), money, u64::from(FROM_CRATE));
        }
    }
    TAKER.set(taker);
    guard::finally(own, || TAKER.set(Decides::Everyone));
}

/// See `PutFn`, where a crate gives its wares.
pub(super) extern "C" fn on_put(
    who: Address,
    to: Address,
    wares: Address,
    tells: u8,
    only_says: u8,
) -> Address {
    let put = of_its_kind::<PutFn>(who, PUT);
    let taker = TAKER.get();
    if taker == Decides::Everyone || only_says != 0 {
        return put(who, to, wares, tells, only_says);
    }
    let Some(key) = key_at(who) else {
        count(&STRANGERS);
        return put(who, to, wares, tells, only_says);
    };
    let to = put(who, to, wares, tells, 1);
    if taker == Decides::Here {
        for (ware, amount) in drops::amounts(to) {
            tell(key, values::name_hash(ware), u64::from(amount), WARES);
        }
    }
    to
}

/// See `PayFn`, where a script gives a player money.
pub(super) extern "C" fn on_pay(faction: Address, money: u64, what: u32, by: usize, more: usize) {
    let who = who();
    if who == Runs::Elsewhere {
        return;
    }
    if who == Runs::Here {
        if let Some(key) = trade::script().and_then(key_at) {
            return tell(key, values::name_hash(faction), money, u64::from(what));
        }
        count(&STRANGERS);
    }
    x4s::<PayFn>(PAY)(faction, money, what, by, more);
}

/// The numbers of a record: `amount` of the ware or for the faction `name`, told in step `tick`; `what`: see `WARES`.
pub(super) const fn numbers(whose: u64, name: u64, amount: u64, what: u64, tick: u64) -> Numbers {
    [whose, name, amount, what, 0, 0, 0, tick]
}

/// Tell it to every PC.
fn tell(whose: u64, name: Option<u64>, amount: u64, what: u64) {
    let is_told = name.is_some_and(|name| {
        let numbers = numbers(whose, name, amount, what, gate::tick());
        records::free() > SPARE && records::tell(records::LOOT, &numbers)
    });
    count(if is_told { &TOLD } else { &UNSENT });
}

/// Every PC, in the record's step: the wares go into the pockets, the money to the faction.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    let whose = lacks::object(&DID, (slot, kind, numbers), [&VOID, &MISSING]);
    let [key, name, amount, what, ..] = *numbers;
    if what == crates_whole::WHOLE {
        let is_done = lacks::is_lacking(numbers) || crates_whole::go(whose, numbers);
        if !is_done && whose.is_some() {
            // The ship is here and the crate is not. Who told the record says so too: no turn takes a blueprint back from the others.
            DID.lets_go(lacks::what(slot, numbers), numbers[lacks::STEP]);
            if crates_whole::must_tell(numbers) {
                lacks::tell(kind, (slot, numbers), false);
            }
        }
        return;
    }
    let Some(whose) = whose else { return };
    let is_wares = what == WARES;
    let kind = if is_wares { value::SCRIPT_VALUE_TYPE_WARE } else { value::proposed::TYPE_FACTION };
    let Some(own) = doings::here(Told { kind, held: name }) else {
        return count(&VOID);
    };
    let own = Address::new(own as usize);
    SUM.store(built::more(SUM.load(Relaxed), key ^ name, amount, what), Relaxed);
    as_its(whose, || {
        if is_wares {
            let (mut wares, mut done) = (drops::One::new(), drops::One::new());
            let wares = wares.fill(own, amount as u32);
            of_its_kind::<PutFn>(whose, PUT)(whose, done.at(), wares, 0, 0);
        } else {
            x4s::<PayFn>(PAY)(own, amount, what as u32, 0, 0);
        }
    });
    count(if is_wares { &PUTS } else { &PAID });
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_lo_copies", COPIES.load(Relaxed));
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_lo_told", &TOLD),
        ("sown_lo_unsent", &UNSENT),
        ("sown_lo_strangers", &STRANGERS),
        ("sown_lo_put", &PUTS),
        ("sown_lo_paid", &PAID),
        ("sown_lo_void", &VOID),
        ("sown_lo_missing", &MISSING),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_lo_sum", SUM.load(Relaxed));
}

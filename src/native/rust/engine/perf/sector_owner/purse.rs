//! What a player's trader pays with. When a script or a click gives a ship of a player's company an order to buy, X4 opens an
//! account for the ship and fills it in the same call, from its commander's or the company's: what all its orders need, less
//! what it has. When a deal is over, what is too much goes back, and with the last one the account is closed. In a sector
//! with an owner that was at the script's line on the owner's PC, and some steps later on the others, each of which went by
//! its own list of the ship's orders. So a company's money was not the same on every PC for that long, and perhaps for good
//! (READING: no trader of a player's had bought anything in a game with owners).
//!
//! So X4 opens, fills and closes no such account by itself there. The sector's owner works out how much, as X4 does, but
//! from what the ship will have when all it has told is done. It tells the ship, who pays, how much, and whose ship it is;
//! in the record's step every PC, the owner too, moves the money. The ship has the account from then on, and not before:
//! whatever it is paid in between goes the same way everywhere. Nobody's list of orders is asked but the owner's.
//!
//! Until then the owner's scripts read what the ship will have (`promised`): right before the goods move, a trader buys no
//! more than it can pay, and one that lies at the seller already comes to that point before the record does. X4 looks for
//! itself, too, when such a script cuts a deal down to what can be paid, and when it asks whether the goods may move
//! (`on_look`): a ship whose account was open already, from an order to sell, had nothing there and called its deal off.
//!
//! An account may have less by then than the owner saw: its player bought something meanwhile. X4 moves what there is, and
//! that is the same on every PC, too (`sown_mo_short`). A ship that is somebody else's by then gets nothing and gives
//! nothing (`hands`).
//!
//! X4 writes into a player's books, and tells the stories about it, for the one company that is the player's at that moment.
//! So a record says which player's scope was open (nearly always none), and the money moves in the same one.
//!
//! Rows: `sown_mo_done`, `_opened`, `_closed`, `_paid`, `_back` (cents), `_short`, `_void`, `_unscoped` and `sown_mo_sum`,
//! which is made of what each ship has behind each record, are the same on every PC, and `_missing` is 0. Each PC's own:
//! `sown_mo_told`, `_promised`, how often a script was given what was only told, and `_strangers`, ships or payers only this
//! PC has.
//! Not covered: when the last goods come while the ship is handed over, its account stays open until its next deal is over,
//! on every PC.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{ai_order, container, controllable, object};
use x4::{Address, Cell, Row, gate, guard};

use super::commands::Runs;
use super::events::count;
use super::gives::key_at;
use super::records::{self, Numbers};
use super::wanted::{who, x4s};
use super::{Decides, built, decides, hands, lacks, leave, local, trade};
use crate::players::factions::faction_present;
use crate::players::missions::mission_owners;

/// X4 opens an account of a ship's own, unless it has one.
pub(super) type OpenFn = extern "C" fn(Address) -> u64;
/// What the orders of a ship need, or what it has: in cents.
pub(super) type SumFn = extern "C" fn(Address) -> i64;
/// Whose account fills that of a ship: the ship, where to write its commander or that one's, whether the ship's own counts.
type PayerFn = extern "C" fn(Address, Address, u8) -> Address;
/// Money goes from one's account to another's: from, how much, to, what for, the trade's number.
type MoveFn = extern "C" fn(Address, i64, Address, u32, u64) -> i64;
/// The same with a faction's: the ship, how much, the faction, what for, the other side of the trade, its number.
type BooksFn = extern "C" fn(Address, i64, Address, u32, Address, u64) -> i64;
/// A ship's own account is closed: the ship, and who gets what is in it (nobody: it is gone).
pub(super) type CloseFn = extern "C" fn(Address, Address) -> i64;
/// A deal of a ship is over: the ship, whether its commander has nothing to do with it.
pub(super) type SettleFn = extern "C" fn(Address, u8);
/// The account a handle stands for.
type AccountFn = extern "C" fn(Address) -> Address;

/// See `OpenFn`.
pub(super) const OPEN: u32 = 0x3f_8720;
/// See `SumFn`: what the orders need,
pub(super) const NEED: u32 = 0x41_2130;
/// and what is there.
pub(super) const HAS: u32 = 0x17_3c50;
/// See `PayerFn`.
const PAYER: u32 = 0x3f_8540;
/// See `MoveFn`.
const MOVE: u32 = 0x3f_8210;
/// See `BooksFn`: out of the faction's,
const TAKE: u32 = 0x3f_8430;
/// and into it.
const GIVE: u32 = 0x3f_8320;
/// See `CloseFn`: for a commander or nobody,
pub(super) const CLOSE: u32 = 0x3f_88e0;
/// and for a faction.
pub(super) const CLOSE_FOR: u32 = 0x3f_8a00;
/// See `SettleFn`.
pub(super) const SETTLE: u32 = 0x41_2300;
/// See `AccountFn`.
const ACCOUNT: u32 = 0x31_78a0;
/// See `SumFn`: what a faction has.
const COMPANY_HAS: u32 = 0x9d_c520;
/// The entries of those that are called here, each with the SHA-256 of its first 16 bytes, equal on both builds.
pub(super) const CALLED: [(u32, &CStr); 11] = [
    (OPEN, c"718040815f4141d53e2ae2cd59c57332bca2160b8ecef5a43135e477f8470587"),
    (NEED, c"efe934deef3814f76e46ab7f0036b3d473af3a580984ddebdc47ba9578cd13ae"),
    (PAYER, c"6434ee91cb039a2007f1b288525ac257b7d769a9c3d11c710494468b520158db"),
    (MOVE, c"ffe68da49c4c225ed58bd0e74b360e05270b0cd717da087392503a46d241b445"),
    (TAKE, c"cae51e5d3a7eed12df385fb3aaa9556a3170ec9f7392df4e3781d120b606ba61"),
    (GIVE, c"cae51e5d3a7eed12df385fb3aaa9556a3170ec9f7392df4e3781d120b606ba61"),
    (CLOSE, c"f46ce3912c7060908ce6e847f013aa9b92481bf876482c2bdea4359eeb6c700b"),
    (CLOSE_FOR, c"0e1da398051ec8eb4478bb40b3ed1713c4e64c2e3d484a4c9eedec83411a22d0"),
    (SETTLE, c"2be86dd526194d2eefca3eebbd23e8a684ff306a09bf23ea0b7a6ec7c15b82b9"),
    (ACCOUNT, c"87f48308e4706a427b84f2d778d57be528ad057e84ddb22201261b14c6e1def7"),
    (COMPANY_HAS, c"ac138cde0d8642059e4e65721378f61c07e7da53f37a3bd008d25e457e8ad9a3"),
];

/// What a record says is done, one bit each: the ship gets an account of its own, unless it has one;
pub(super) const OPENS: u64 = 1;
/// it is paid so much;
pub(super) const PAYS: u64 = 2;
/// it gives so much back;
pub(super) const BACK: u64 = 4;
/// its account is closed, and whoever filled it gets what is in it,
pub(super) const CLOSES: u64 = 8;
/// or nobody does, for the ship is no player's.
pub(super) const FOR_NOBODY: u64 = 0x10;
/// Above these: the player whose scope was open; 0: none.
const SCOPE_AT: u32 = 8;
/// Which number of a record is who pays or is paid: 0: the company.
const PAYER_AT: usize = 1;
/// X4's words for money for an order, and for what is too much of it.
const FOR_ORDER: u32 = 0x15;
const TOO_MUCH: u32 = 0x16;
/// X4's number for the property `money`,
pub(super) const MONEY: u32 = 0x3ac;
/// and the type of its value.
const CENTS: u64 = 2;
/// What hides the numbers of an account, with its own address.
const HIDES: u64 = 0x7fff_ffff;
/// In an account: how much is there, and the least and the most a player wants there. X4 fills one that has such bounds by
/// itself, and never closes it.
const IN_ACCOUNT: [usize; 3] = [0x10, 0x18, 0x20];

/// X4 makes an order now, and is to open and move nothing,
static HELD: AtomicBool = AtomicBool::new(false);
/// and would have done this (`OPENS`, `PAYS`).
static WOULD: Cell<u64> = Cell::new(0);
/// What this PC has done.
static DID: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();

/// Records this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// See `promised`.
static PROMISED: AtomicU64 = AtomicU64::new(0);
/// Only this PC has the ship, or who pays.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Records done, the same on every PC;
static DONE: AtomicU64 = AtomicU64::new(0);
/// accounts they opened,
static OPENED: AtomicU64 = AtomicU64::new(0);
/// and closed;
static CLOSED: AtomicU64 = AtomicU64::new(0);
/// what they paid ships,
static PAID: AtomicU64 = AtomicU64::new(0);
/// and what ships gave back;
static RETURNED: AtomicU64 = AtomicU64::new(0);
/// those that moved less than they say;
static SHORT: AtomicU64 = AtomicU64::new(0);
/// those of a ship that was gone.
static VOID: AtomicU64 = AtomicU64::new(0);
/// Records whose player's scope did not open or close, as when that player is gone: the same on every PC.
static UNSCOPED: AtomicU64 = AtomicU64::new(0);
/// Another PC could not do what this one did. More than 0: the PCs are apart.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Made of what each ship had behind each record: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    MISSING.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    HELD.store(false, Relaxed);
    DID.clear();
    [&DONE, &OPENED, &CLOSED, &PAID, &RETURNED, &SHORT, &VOID, &UNSCOPED, &MISSING, &SUM]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// Of the live container `ship`: the account of its own; None: it goes by its company's.
fn own_account(ship: Address) -> Option<Address> {
    let is_own = ship.offset(container::OWNS_ACCOUNT).load_plain::<u8>() != 0;
    let find = || x4s::<AccountFn>(ACCOUNT)(ship.offset(container::ACCOUNT));
    is_own.then(find).filter(|own| !own.is_null())
}

/// The three numbers of the live `account`.
pub(super) fn numbers_in(account: Address) -> [i64; 3] {
    let hides = account.value() as u64 ^ HIDES;
    IN_ACCOUNT.map(|at| (account.offset(at).load_plain::<u64>() ^ hides).cast_signed())
}

/// What the ship has in an account of its own when the record with these numbers is done, after `now`. None: it has none.
pub(super) fn behind(now: Option<i64>, numbers: &Numbers) -> Option<i64> {
    let [_, _, amount, what, ..] = *numbers;
    if what & CLOSES != 0 {
        return None;
    }
    let now = if what & OPENS != 0 { now.or(Some(0)) } else { now };
    let amount = amount.cast_signed();
    now.map(|has| match (what & PAYS != 0, what & BACK != 0) {
        (true, _) => has.saturating_add(amount),
        (_, true) => has.saturating_sub(amount),
        _ => has,
    })
}

/// The same for the live `ship` with the key `key` and all this PC has told and nobody has done yet.
fn will_have(ship: Address, key: u64) -> Option<i64> {
    let mut has = own_account(ship).map(|own| numbers_in(own)[0]);
    records::each_told(records::PURSE, |numbers| {
        if numbers[0] == key {
            has = behind(has, numbers);
        }
    });
    has
}

/// The key of whoever fills the account of `ship` beside its company; 0: nobody does.
fn payer(ship: Address) -> u64 {
    let mut own = 0usize;
    x4s::<PayerFn>(PAYER)(ship, Address::new((&raw mut own).expose_provenance()), 0);
    let payer = Address::new(own);
    if payer.is_null() {
        return 0;
    }
    key_at(payer).unwrap_or_else(|| {
        count(&STRANGERS);
        0
    })
}

/// `ship` lies in a sector with an owner: nobody moves its money without a word.
pub(super) fn is_told(ship: Address) -> bool {
    is_work() && decides(local::sector_key(ship.value())) != Decides::Everyone
}

/// Sectors have owners here, and X4 is at work on them.
fn is_work() -> bool {
    super::requested() && gate::active() && gate::on_frame_thread() && gate::boot_phase() == 3
}

/// This PC speaks for `ship` (`is_told`).
pub(super) fn is_ours(ship: Address) -> bool {
    decides(local::sector_key(ship.value())) == Decides::Here
}

/// X4 makes an order by `make`, and its ship gets no account and no money; or it ends one, and nothing goes back. What `make`
/// answers, and what X4 would have done for the order. A trade that ends while an order is made is the one X4 could not make
/// it for, or that of an order long dead: `pays` evens out what the ship has, or its next deal's end does.
pub(super) fn held<R: Default>(make: impl FnOnce() -> R) -> (R, u64) {
    HELD.store(true, Relaxed);
    WOULD.set(0);
    let made = guard::finally(make, || HELD.store(false, Relaxed));
    (made, WOULD.get())
}

/// See `held`: X4 is held back from doing `what`.
fn is_held(what: u64) -> bool {
    let is_held = HELD.load(Relaxed) && gate::on_frame_thread();
    if is_held {
        WOULD.set(WOULD.get() | what);
    }
    is_held
}

/// See `OpenFn`, where X4 makes an order.
pub(super) extern "C" fn on_open(ship: Address) -> u64 {
    if is_held(OPENS) { 0 } else { x4s::<OpenFn>(OPEN)(ship) }
}

/// See `SumFn`, right behind that: how much the orders need. X4 moves what that is more than the ship has: nothing, when
/// both are 0.
pub(super) extern "C" fn on_need(ship: Address) -> i64 {
    if is_held(PAYS) { 0 } else { x4s::<SumFn>(NEED)(ship) }
}

/// See `on_need`: what the ship has.
pub(super) extern "C" fn on_has(ship: Address) -> i64 {
    if is_held(PAYS) { 0 } else { x4s::<SumFn>(HAS)(ship) }
}

/// The owner: X4 `would` have done this for the newest order of `ship`, about the trade all PCs call `name`. `by_company`:
/// its commander does not pay.
pub(super) fn pays(ship: Address, name: u64, would: u64, by_company: bool) {
    let Some(key) = key_at(ship) else {
        return count(&STRANGERS);
    };
    let has = will_have(ship, key);
    let opens = if has.is_none() { would & OPENS } else { 0 };
    if would & PAYS == 0 {
        if opens != 0 {
            tell(ship, [key, 0, 0, opens, name]);
        }
        return;
    }
    let lacks = x4s::<SumFn>(NEED)(ship) - has.unwrap_or(0);
    if lacks == 0 && opens == 0 {
        return;
    }
    let from = if by_company { 0 } else { payer(ship) };
    let way = if lacks < 0 { BACK } else { PAYS };
    tell(ship, [key, from, lacks.unsigned_abs(), opens | way, name]);
}

/// See `SettleFn`, where X4 ends a trade. Not where the end is `held`: who does that asks for it behind the end (`settles`),
/// when the ship's list of orders is whole again.
pub(super) extern "C" fn on_settle(ship: Address, by_company: u8) {
    if !(HELD.load(Relaxed) && gate::on_frame_thread()) {
        settles(ship, by_company != 0);
    }
}

/// A deal of `ship` is over on every PC in this step, or a script of its sector's has ended it. In a sector with an owner
/// that one tells what goes back; elsewhere X4 moves it, as every PC does.
pub(super) fn settles(ship: Address, by_company: bool) {
    if !is_told(ship) {
        x4s::<SettleFn>(SETTLE)(ship, by_company.into());
    } else if is_ours(ship) {
        gives_back(ship, by_company);
    }
}

/// The owner: a deal of `ship` is over, and its order no longer in the queue. What the ship has too much goes back, or all of
/// it with its last deal. To be asked twice about the same changes nothing.
fn gives_back(ship: Address, by_company: bool) {
    let Some(key) = key_at(ship) else {
        return count(&STRANGERS);
    };
    let Some(has) = will_have(ship, key) else {
        return;
    };
    if own_account(ship).is_some_and(|own| numbers_in(own)[1..].iter().any(|&bound| bound > 0)) {
        return;
    }
    let is_players = is_a_players(ship);
    let [first, end] = ship.offset(controllable::ORDERS).load_plain::<[usize; 2]>();
    let trades = (first..end)
        .step_by(size_of::<usize>())
        .map(|at| Address::new(at).load_plain::<Address>())
        .any(|order| order.offset(ai_order::proposed::TRADE).load_plain::<u64>() != 0);
    if !trades {
        let to = payer(ship);
        let nobody = if to == 0 && !is_players { FOR_NOBODY } else { 0 };
        return tell(ship, [key, to, 0, CLOSES | nobody, 0]);
    }
    let over = has - x4s::<SumFn>(NEED)(ship);
    if over > 0 && is_players {
        let to = if by_company { 0 } else { payer(ship) };
        tell(ship, [key, to, over.unsigned_abs(), BACK, 0]);
    }
}

/// See `CloseFn`, where a script does away with an account its ship no longer needs, for its faction,
pub(super) extern "C" fn on_close_for(ship: Address, company: Address) -> i64 {
    if closes(ship) { 0 } else { x4s::<CloseFn>(CLOSE_FOR)(ship, company) }
}

/// or for nobody.
pub(super) extern "C" fn on_close(ship: Address, to: Address) -> i64 {
    if closes(ship) { 0 } else { x4s::<CloseFn>(CLOSE)(ship, to) }
}

/// Both. True: X4 is not to do it.
fn closes(ship: Address) -> bool {
    let who = who();
    if who == Runs::Here
        && let Some(key) = key_at(ship)
        && will_have(ship, key).is_some()
    {
        let nobody = if is_a_players(ship) { 0 } else { FOR_NOBODY };
        tell(ship, [key, 0, 0, CLOSES | nobody, 0]);
    }
    who != Runs::Everyone
}

/// `ship` is one of the players'.
fn is_a_players(ship: Address) -> bool {
    faction_present::is_a_players(x4::c::Opaque::of_value(ship.value()))
}

/// A script of a sector of this PC's asks how much money the thing at `object` has: X4's value for that. None: X4 knows.
pub(super) fn promised(object: usize) -> Option<[u64; 2]> {
    ahead(Address::new(object)).map(|has| [CENTS, has.cast_unsigned()])
}

/// See `SumFn`, where X4 looks for a script whether who pays for a deal, `payer`, can.
pub(super) extern "C" fn on_look(payer: Address) -> i64 {
    ahead(payer).unwrap_or_else(|| x4s::<SumFn>(HAS)(payer))
}

/// What `ship` will have when all is done that was told of its account, or its company, when it will have none. None: no
/// script of a sector of this PC's asks, or nothing of it is on its way.
fn ahead(ship: Address) -> Option<i64> {
    trade::script()?;
    let key = key_at(ship)?;
    // Whatever it is that is asked: only of a ship something was told.
    let mut is_waiting = false;
    records::each_told(records::PURSE, |numbers| is_waiting |= numbers[0] == key);
    if !is_waiting {
        return None;
    }
    count(&PROMISED);
    let of_company = || {
        let company = ship.offset(object::TRUE_OWNER).load_plain::<Address>();
        if company.is_null() { 0 } else { x4s::<SumFn>(COMPANY_HAS)(company) }
    };
    Some(will_have(ship, key).unwrap_or_else(of_company))
}

/// The numbers of a record: the ship, who pays or is paid, how much, what is done, the trade's name; whose the ship is, and
/// the step.
pub(super) const fn numbers(own: [u64; 5], whose: u64, tick: u64) -> Numbers {
    let [ship, payer, amount, what, name] = own;
    [ship, payer, amount, what, name, whose, 0, tick]
}

/// Tell it to every PC, with the scope of this moment.
fn tell(ship: Address, mut own: [u64; 5]) {
    own[3] |= u64::from(mission_owners::open_scope()) << SCOPE_AT;
    if records::tell(records::PURSE, &numbers(own, hands::whose(ship), gate::tick())) {
        count(&TOLD);
    }
}

/// Every PC, in the record's step.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    let Some(ship) = lacks::object(&DID, (slot, kind, numbers), [&VOID, &MISSING]) else {
        return;
    };
    let [key, _, amount, what, _, whose, ..] = *numbers;
    if hands::has_changed(hands::Takes::Money, key, ship, whose) {
        return;
    }
    let slot = (what >> SCOPE_AT) as u32;
    let in_scope = |run: &dyn Fn()| {
        if slot != 0 && mission_owners::as_player(slot, run).is_none() {
            count(&UNSCOPED);
        }
    };
    let [before, after] = once(in_scope, || moves(ship, numbers));
    let moved = after.unwrap_or(0).abs_diff(before.unwrap_or(0));
    SHORT.fetch_add(u64::from(moved != amount), Relaxed);
    let counter = if what & BACK != 0 { &RETURNED } else { &PAID };
    counter.fetch_add(moved, Relaxed);
    if what & CLOSES != 0 && after.is_some() {
        RETURNED.fetch_add(after.unwrap_or(0).unsigned_abs(), Relaxed);
        count(&CLOSED);
    }
    let left = own_account(ship).map_or(u64::MAX, |own| numbers_in(own)[0].cast_unsigned());
    SUM.store(built::more(SUM.load(Relaxed), key ^ gate::tick(), what, left), Relaxed);
    count(&DONE);
}

/// `run` inside what `open` opens, or as it is when that does not run it, as for a player who is gone; once in any case.
pub(super) fn once<R>(open: impl FnOnce(&dyn Fn()), run: impl Fn() -> R) -> R {
    let result = core::cell::Cell::new(None);
    open(&|| result.set(Some(run())));
    result.take().unwrap_or_else(run)
}

/// Do what the record `numbers` says to `ship`: what it had in an account of its own before, and behind what was paid.
fn moves(ship: Address, numbers: &Numbers) -> [Option<i64>; 2] {
    let [_, _, amount, what, name, ..] = *numbers;
    let company = ship.offset(object::TRUE_OWNER).load_plain::<Address>();
    // One that is gone by now pays nothing: the company does.
    let payer = Some(numbers[PAYER_AT]).filter(|&payer| payer != 0).and_then(leave::here);
    let has = || own_account(ship).map(|own| numbers_in(own)[0]);
    let before = has();
    if what & OPENS != 0 && before.is_none() {
        x4s::<OpenFn>(OPEN)(ship);
        count(&OPENED);
    }
    let money = amount.cast_signed();
    // One that has none any more is paid by its company for each deal, as X4 does it.
    if what & PAYS != 0 && has().is_some() {
        let (number, other) = trade::other_side(name, ship);
        match payer {
            Some(payer) => x4s::<MoveFn>(MOVE)(payer, money, ship, FOR_ORDER, number),
            None => x4s::<BooksFn>(TAKE)(ship, money, company, FOR_ORDER, other, number),
        };
    } else if what & BACK != 0 && before.is_some() {
        match payer {
            Some(payer) => x4s::<MoveFn>(MOVE)(ship, money, payer, TOO_MUCH, 0),
            None => x4s::<BooksFn>(GIVE)(ship, money, company, TOO_MUCH, Address::NULL, 0),
        };
    }
    let after = has();
    if what & CLOSES != 0 && after.is_some() {
        match payer {
            Some(payer) => x4s::<CloseFn>(CLOSE)(ship, payer),
            None if what & FOR_NOBODY != 0 => x4s::<CloseFn>(CLOSE)(ship, Address::NULL),
            None => x4s::<CloseFn>(CLOSE_FOR)(ship, company),
        };
    }
    [before, after]
}

/// The part of the `PERF_NEWER` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_mo_told", &TOLD),
        ("sown_mo_promised", &PROMISED),
        ("sown_mo_strangers", &STRANGERS),
        ("sown_mo_done", &DONE),
        ("sown_mo_opened", &OPENED),
        ("sown_mo_closed", &CLOSED),
        ("sown_mo_paid", &PAID),
        ("sown_mo_back", &RETURNED),
        ("sown_mo_short", &SHORT),
        ("sown_mo_void", &VOID),
        ("sown_mo_unscoped", &UNSCOPED),
        ("sown_mo_missing", &MISSING),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_mo_sum", SUM.load(Relaxed));
}

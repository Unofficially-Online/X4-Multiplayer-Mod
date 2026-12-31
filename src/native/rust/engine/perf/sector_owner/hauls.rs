//! Whether a far ship is free for another run. When a station or a sector lacks something, the economy script of X4's
//! factions looks for a freighter of the faction near it and takes the first that has no trade before it, or, close by, one
//! that has only to sell what it carries. Every PC runs that script. A ship in an owned sector trades on its owner's PC
//! alone; on the others its orders are those from before the sector had an owner. MEASURED in q88-first, step 5,357: a ship
//! had ended its trade on its owner's PC and had one on the other, so each PC took another freighter, and the games parted.
//!
//! So the owner tells of each ship that something made (a job, a mission) how many trades it has before it (`Hauls`): when
//! the sector gets an owner, for then the world is the same everywhere, and with each record about the sector if it is
//! otherwise since. That script gets what was told, on the owner's PC too, one turn old at most. The factions still get
//! freighters out of owned sectors. A ship nobody has told of yet has more than one trade for it: it is left where it is.
//!
//! X4 makes a list of the orders of a ship that are about a trade; the script counts it, and of a single one it asks who
//! sells. So X4 gets a stand-in of an order that has no number: whatever it is asked is nothing, and a trade that nobody
//! sells in is one the script takes a ship from.
//!
//! With it goes what the ship is ordered to do: the kind of the order it is at, that of its order by default
//! (`order_kinds`), and whether what it does now has come to a point from which nobody may take it away: it is just docking,
//! or in a gate. Every PC runs X4's missions and stories, and they ask that of ships all over the galaxy: which fleet of
//! warships is the target, whether a ship already flees, whether one can be brought to a player (READING: 28 scripts). A
//! script at work that asks for `.order` or `.defaultorder` gets a stand-in of that kind and with that state, on every PC
//! the same. A ship that is made in an owned sector is told as every PC has just made it (`made`): its owner's first record
//! can be a thousand steps away.
//!
//! What such an order says of itself (`.order.$primarytarget`) is nothing, on every PC: so a barter does not see that a ship
//! is still about to dock for it, and does not call that off. An order by default does say it, also while the ship is at it:
//! every PC gave the ship that order, so this PC's own is asked, when it is of the kind that was told (READING: X4's own
//! ship scripts change it only for drones and wing men).
//!
//! A script that keeps such an order, or changes it or calls it off, has the number that stands for it (`order_kinds`): then
//! each PC changes the one its own copy of the ship has, as before, and that of the owner is the one that counts.
//!
//! `sown_ha_asked` and `sown_ha_sum` are made of every answer those scripts get, `sown_ha_met` counts those about a kind, and
//! `sown_ha_told` what was told: equal on every PC, or this does not do what it says. `sown_ha_otherwise`: answers X4 would
//! have given otherwise on this PC. `sown_ha_found`: orders changed or called off by such a number. An answer about a ship
//! nobody has told of is this PC's own; it is in the sum, too, so that would show. A script only this PC runs gets the same
//! answers, and so does the test's log when it asks once more, but neither is counted (`is_counted`).
//! Not covered: `.orders`, the whole queue, and `.nextorder`, which are what this PC has (`sown_os` names who asks); an event
//! of an order that ends, for a script that waits for it by such a number (one of X4's, a decoy's, after a mended save); other
//! mission scripts that ask for the trades of a far ship. Of X4's own only two ask, at the player's ship and the tug of a
//! wreck they click at.
use core::ops::Range;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::order_registry::proposed::function::LOOKUP;
use x4::data::{ai_order, component, controllable, order};
use x4::{Address, Cell, Row, gate, image, lockstep, registry};

use super::events::count;
use super::struck::{Kept, Told};
use super::values::Reader;
use super::{Decides, answers, claims, decides, errands, leave, local, order_kinds, orders, told, trade};

/// X4's number for `tradeorders`, a ship's orders that are about a trade.
pub(super) const ASKED: u32 = 0x518;
/// The scripts of X4's factions: how the names of all their parts begin. The one that asks stands in the file
/// `factionlogic_economy`, but runs as a part of `FactionLogic`, which takes it in (MEASURED).
const SCRIPTS: &[u8] = b"FactionLogic";
/// Ships of all sectors with an owner, at most,
const SHIPS: usize = told::SHIPS;
/// and those of one sector in one record; the others wait for the next one.
const READ_MAX: usize = 1 << 12;
/// What a record says of one: its key and how it stands.
const TOLD_BYTES: usize = size_of::<u64>() + STAND_BYTES;
/// How it stands.
const STAND_BYTES: usize = 3;

/// The trades a ship has before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Hauls {
    /// None.
    Free,
    /// One, and it sells what it carries, or nobody sells.
    Sells,
    /// One that buys, or several.
    More,
}

impl Hauls {
    /// Of a ship whose orders are about the trades `deals`, 0: about none; `sells`: it sells in that one.
    pub(super) fn of(deals: impl Iterator<Item = u64>, sells: impl FnOnce(u64) -> bool) -> Self {
        let mut deals = deals.filter(|&deal| deal != 0);
        match (deals.next(), deals.next()) {
            (None, _) => Self::Free,
            (Some(deal), None) if sells(deal) => Self::Sells,
            _ => Self::More,
        }
    }
}

/// How a ship stands for those scripts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stand {
    /// Its trades.
    pub(super) hauls: Hauls,
    /// Nobody may take it from what it does now.
    pub(super) is_critical: bool,
    /// It has nothing before it but its order by default, and is at that.
    pub(super) is_default: bool,
    /// The kind of the order it is at (`order_kinds`),
    pub(super) does: u8,
    /// and of its order by default.
    pub(super) by_default: u8,
}

impl Told for Stand {
    /// Nobody takes a ship nobody has told of.
    const NONE: Self = Self {
        hauls: Hauls::More,
        is_critical: true,
        is_default: false,
        does: order_kinds::NONE,
        by_default: order_kinds::NONE,
    };
}

impl Stand {
    /// As a record has it.
    pub(super) fn bytes(self) -> [u8; STAND_BYTES] {
        let first = self.hauls as u8 | u8::from(self.is_critical) << 2 | u8::from(self.is_default) << 3;
        [first, self.does, self.by_default]
    }

    /// From there.
    pub(super) fn from([first, does, by_default]: [u8; STAND_BYTES]) -> Option<Self> {
        let hauls =
            [Hauls::Free, Hauls::Sells, Hauls::More].into_iter().find(|&own| own as u8 == first & 3)?;
        let is_default = first & 8 != 0;
        let is_one = first < 16 && does.max(by_default) <= order_kinds::LAST;
        let own = Self { hauls, is_critical: first & 4 != 0, is_default, does, by_default };
        (is_one && (!is_default || does == by_default)).then_some(own)
    }

    /// As one number.
    fn number(self) -> u64 {
        self.bytes().iter().rev().fold(0, |all, &own| all << 8 | u64::from(own))
    }
}

/// What everybody was told.
static KEPT: Kept<Stand, SHIPS> = Kept::new();
/// Ships of the sector its owner reads that stand otherwise than told, by their runtime IDs, for its record,
static READ: [Cell<(u64, Stand)>; READ_MAX] = [const { Cell::new((0, Stand::NONE)) }; READ_MAX];
/// and how many.
pub(super) static READ_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Answers those scripts got: the same on every PC,
static ALL: AtomicU64 = AtomicU64::new(0);
/// those of ships that are free,
static FREE: AtomicU64 = AtomicU64::new(0);
/// those about the kind of an order,
static MET: AtomicU64 = AtomicU64::new(0);
/// and one number made of them all in order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Answers about ships nobody had told of.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// Orders a script changed or called off by a number that stands for them.
static FOUND: AtomicU64 = AtomicU64::new(0);
/// Answers this PC would have given otherwise.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Ships told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Those told that are not there.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// There was no room for a ship. More than 0: another answer on each PC.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Ships only this PC has a number for.
static NAMELESS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEPT.clear();
    READ_COUNT.store(0, Relaxed);
    order_kinds::forget();
    [&ALL, &FREE, &MET, &SUM, &UNTOLD, &FOUND, &OTHERWISE, &TOLD, &MISSING, &FULL, &NAMELESS]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// The mission script `name` is a part of those that get what was told.
pub(super) fn is_asker(name: &[u8]) -> bool {
    name.starts_with(SCRIPTS)
}

/// The runtime ID of the ship at `ship`.
fn runtime_of(ship: Address) -> u64 {
    ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The object with this runtime ID is not there any longer.
fn is_gone(runtime: u64) -> bool {
    registry::find(runtime).is_none()
}

/// How the live `ship` stands on this PC. No faction may take one that nothing made (a job, a mission).
fn here(ship: Address) -> Stand {
    let source = ship.offset(claims::SOURCE).load_plain::<Address>();
    let about = |order: Address| order.offset(ai_order::proposed::TRADE).load_plain::<u64>();
    let deals = orders::queue(ship).filter(|own| !own.is_null()).map(about);
    let hauls = || Hauls::of(deals, |deal| trade::sells(deal, runtime_of(ship)));
    let (now, always) = (orders::at_work(ship), orders::default_of(ship));
    Stand {
        hauls: if source.is_null() { Hauls::More } else { hauls() },
        is_critical: now.is_some_and(orders::is_critical),
        is_default: now.is_some() && now == always,
        does: order_kinds::number_of(now),
        by_default: order_kinds::number_of(always),
    }
}

/// Every PC: the ship `runtime` in the sector `sector` stands so for everybody.
fn keep(runtime: u64, sector: u64, stand: Stand) {
    if !KEPT.tell((runtime, sector, stand), is_gone) {
        count(&FULL);
    }
}

/// The owner begins to read a sector.
pub(super) fn begin_read() {
    READ_COUNT.store(0, Relaxed);
}

/// The owner of the sector `sector`, right after a step: it has read its live ship `ship` for the others.
pub(super) fn read(sector: u64, ship: Address, runtime: u64) {
    let stand = here(ship);
    if KEPT.told(runtime, sector) == Some(stand) {
        return;
    }
    let at = READ_COUNT.load(Relaxed);
    let Some(place) = READ.get(at) else {
        return; // the next record has it: it is still otherwise than told
    };
    place.set((runtime, stand));
    READ_COUNT.store(at + 1, Relaxed);
}

/// The owner: of what it has read those in these places, into `room` for a record; the bytes, None: no room.
pub(super) fn write(read: Range<usize>, room: &mut [u8]) -> Option<usize> {
    let named = READ.get(read)?.iter().map(Cell::get).filter_map(|(runtime, stand)| {
        let key = leave::key_told(runtime);
        if key.is_none() {
            count(&NAMELESS);
        }
        key.map(|key| (key, stand))
    });
    pack(room, named)
}

/// Write `ships`, each its key and how it stands, into `room`, their count first; the bytes, None: no room.
pub(super) fn pack(room: &mut [u8], ships: impl Iterator<Item = (u64, Stand)>) -> Option<usize> {
    let (number, rest) = room.split_first_chunk_mut()?;
    let mut places = rest.chunks_exact_mut(TOLD_BYTES);
    let mut told = 0u32;
    for (key, stand) in ships {
        let (to_key, to_stand) = places.next()?.split_first_chunk_mut()?;
        *to_key = key.to_le_bytes();
        to_stand.copy_from_slice(&stand.bytes());
        told += 1;
    }
    *number = told.to_le_bytes();
    Some(number.len() + told as usize * TOLD_BYTES)
}

/// What `pack` wrote at the beginning of `bytes`, without the count, and what comes behind it; None: it is cut short.
pub(super) fn split(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut from = Reader(bytes);
    let count = from.word()? as usize;
    Some((from.bytes(count.checked_mul(TOLD_BYTES)?)?, from.0))
}

/// The ships in what `split` found: the key of each and how it stands.
pub(super) fn unpack(told: &[u8]) -> impl Iterator<Item = (u64, Stand)> + '_ {
    told.chunks_exact(TOLD_BYTES).filter_map(|own| {
        let mut from = Reader(own);
        Some((from.long()?, Stand::from(*from.0.first_chunk()?)?))
    })
}

/// Every PC, the owner too: its record of the sector `sector`, which has an owner, is done here and says `told` (`split`). A
/// ship that has left the sector since took along what was told before.
pub(super) fn tell(sector: u64, told: &[u8]) {
    for (key, stand) in unpack(told) {
        count(&TOLD);
        match leave::here(key).filter(|own| local::sector_key(own.value()) == sector) {
            Some(own) => keep(runtime_of(own), sector, stand),
            None => count(&MISSING),
        }
    }
}

/// Every PC in the same step: from now on somebody decides for the sector `sector`, or nobody does.
pub(super) fn begins(sector: u64) {
    order_kinds::find();
    KEPT.forget(sector);
}

/// Every PC in the same step: the live `ship`, with this runtime ID, is in the sector `sector` with an owner, and its orders
/// are the same everywhere now.
pub(super) fn begin(ship: Address, runtime: u64, sector: u64) {
    keep(runtime, sector, here(ship));
}

/// Every PC in the same step: the ship with this runtime ID in the sector `sector` was just made, or its yard has done a stage
/// of it. If nobody has told of it, it is told as it is here, for it is the same everywhere yet. None: it is not, for one PC
/// had it before the others; it has no order for anybody until its owner tells one.
pub(super) fn made(runtime: u64, sector: u64, ship: Option<Address>) {
    if decides(sector) != Decides::Everyone && KEPT.told(runtime, sector).is_none() {
        keep(runtime, sector, ship.map_or(Stand::NONE, here));
    }
}

/// Every PC in the same step: the ship `ship`, with this runtime ID, goes from the sector `before` into the sector `sector`.
/// Out of a sector with an owner it takes along what was told there.
pub(super) fn enters(ship: Address, runtime: u64, [before, sector]: [u64; 2]) {
    let stand = match decides(before) {
        Decides::Everyone => Some(here(ship)),
        _ => KEPT.told(runtime, before),
    };
    KEPT.left(runtime);
    if let Some(stand) = stand.filter(|_| decides(sector) != Decides::Everyone) {
        keep(runtime, sector, stand);
    }
}

/// Words of X4's order: it makes one with 0x78 bytes.
const ORDER: usize = 0x78 / 8;
/// Words of a ship's list of orders in X4, up to what it does without one.
const QUEUE: usize = (controllable::DEFAULT_ORDER + 8 - controllable::ORDERS) / 8;
/// The word of the list that says which order is at work,
const NOW: usize = (controllable::CURRENT_ORDER_INDEX - controllable::ORDERS) / 8;
/// and that with the order by default.
const BY_DEFAULT: usize = QUEUE - 1;
/// The longest list a stand-in needs: the script tells none, one and more apart.
const MOST: usize = 2;
/// An order X4 does not take for the one at work,
const RESTS: u64 = 0;
/// one that is ready to run,
const READY: u64 = 4;
/// or at a point from which nobody may take it away.
const CRITICAL: u64 = order::proposed::STATE_CRITICAL as u64;

/// The words of an order that stands in for one.
type Words = [u64; ORDER];
/// The stand-in in a list,
static STAND_IN: Cell<Words> = Cell::new([0; ORDER]);
/// where the list has it,
static PLACES: Cell<[usize; MOST]> = Cell::new([0; MOST]);
/// the stand-in for the order by default,
static ALWAYS: Cell<Words> = Cell::new([0; ORDER]);
/// and the list.
static LIST: Cell<[usize; QUEUE]> = Cell::new([0; QUEUE]);
/// The stand-in for an order a script has kept.
static HELD: Cell<Words> = Cell::new([0; ORDER]);

/// An order with these words at these places.
fn order(words: &[(usize, u64)]) -> Words {
    let mut order = [0; ORDER];
    order[0] = image::address(ai_order::global::VTABLE.rva).value() as u64;
    for &(at, word) in words {
        order[at / 8] = word;
    }
    order
}

/// A list of `count` orders like `own`, and the order by default `always`, as X4 reads that of a ship.
fn list(count: usize, own: Words, always: Option<Words>) -> usize {
    STAND_IN.set(own);
    PLACES.set([STAND_IN.as_ptr().expose_provenance(); MOST]);
    let first = PLACES.as_ptr().expose_provenance();
    let end = first + count.min(MOST) * size_of::<usize>();
    let mut own = [0; QUEUE];
    own[..3].copy_from_slice(&[first, end, end]);
    own[NOW] = 0;
    if let Some(always) = always {
        ALWAYS.set(always);
        own[BY_DEFAULT] = ALWAYS.as_ptr().expose_provenance();
    }
    LIST.set(own);
    LIST.as_ptr().expose_provenance()
}

/// The order the ship at `ship` is at, or that `by_default`, as `stand` has it. None: it has none.
fn stand_in(ship: Address, stand: Stand, by_default: bool) -> Option<Words> {
    let number = if by_default { stand.by_default } else { stand.does };
    let kind = order_kinds::kind(number);
    if kind == 0 {
        return None; // X4 looks into the kind for an order's name
    }
    let state = match stand.is_critical {
        _ if by_default && !stand.is_default => RESTS,
        true => CRITICAL,
        false => READY,
    };
    // This PC's own order by default says what it is about, when it is of that kind.
    let is_it = |own: &Address| by_default && order_kinds::number_of(Some(*own)) == number;
    let own = orders::default_of(ship).filter(is_it);
    let about = own.map_or(0, |own| own.offset(ai_order::proposed::PARAMETERS).load_plain::<u64>());
    let runtime = runtime_of(ship);
    let key = leave::key_by_all(runtime).unwrap_or(0);
    Some(order(&[
        (ai_order::ID, order_kinds::give(key, by_default)),
        (ai_order::proposed::DEFINITION, kind as u64),
        (ai_order::proposed::SHIP, runtime),
        (ai_order::STATE, state),
        (ai_order::proposed::PARAMETERS, about),
    ]))
}

/// The owner of the sector the ship at `ship` is in; 0: every PC works it out, or there is no ship.
pub(super) fn owned_sector(ship: usize) -> u64 {
    let sector = if ship == 0 { 0 } else { local::sector_key(ship) };
    if sector == 0 || decides(sector) == Decides::Everyone { 0 } else { sector }
}

/// One of those scripts asks how the ship at `ship`, in the sector `sector` with an owner, stands: as it was told.
fn asked(ship: Address, sector: u64) -> Stand {
    let runtime = runtime_of(ship);
    let told = KEPT.told(runtime, sector);
    let stand = told.unwrap_or(Stand::NONE);
    if is_counted() {
        UNTOLD.fetch_add(u64::from(told.is_none()), Relaxed);
        OTHERWISE.fetch_add(u64::from(here(ship) != stand), Relaxed);
        note(runtime, stand);
    }
    stand
}

/// Every PC runs the script that asks now, and it is the script that asks.
fn is_counted() -> bool {
    told::is_common() && !answers::asking()
}

/// One of those scripts got `stand` for the ship with this runtime ID.
fn note(runtime: u64, stand: Stand) {
    count(&ALL);
    let key = leave::key_by_all(runtime).unwrap_or(0);
    let sum = lockstep::seed(SUM.load(Relaxed), gate::tick(), key, stand.number(), 0, 0);
    SUM.store(sum, Relaxed);
}

/// A script asks for the orders of the ship at `ship` that are about a trade: where X4 reads its list.
pub(super) extern "C" fn queue(ship: usize) -> usize {
    let sector = owned_sector(ship);
    if sector == 0 || !errands::asks(is_asker) {
        return ship + controllable::ORDERS;
    }
    let hauls = asked(Address::new(ship), sector).hauls;
    FREE.fetch_add(u64::from(hauls == Hauls::Free && is_counted()), Relaxed);
    list(hauls as usize, order(&[(ai_order::proposed::TRADE, 1)]), None) // X4 lists those that are about some trade
}

/// How the ship at `ship` stands for a mission script that asks for its order; None: it asks this PC's own, for the ship is
/// in everybody's sector, or nobody has told of it.
fn for_mission(ship: Address) -> Option<Stand> {
    let sector = owned_sector(ship.value());
    if sector == 0 || !errands::asks(|_| true) {
        return None;
    }
    MET.fetch_add(is_counted().into(), Relaxed);
    let runtime = runtime_of(ship);
    if KEPT.told(runtime, sector).is_none() {
        if is_counted() {
            count(&UNTOLD);
            note(runtime, here(ship));
        }
        return None;
    }
    Some(asked(ship, sector))
}

/// A script asks for the order the ship at `ship` is at, or for the one by default: where X4 reads its list.
pub(super) extern "C" fn at(ship: usize) -> usize {
    let own = Address::new(ship);
    let Some(stand) = for_mission(own) else { return ship + controllable::ORDERS };
    // X4 takes the order by default when the list is empty and that one is at work.
    let now = if stand.is_default { None } else { stand_in(own, stand, false) };
    list(usize::from(now.is_some()), now.unwrap_or_default(), stand_in(own, stand, true))
}

/// The ship `number` stands for, and whether it means the order by default. None: it is an order's own number, or the ship is
/// not there.
fn meant(number: u64) -> Option<(Address, bool)> {
    let (name, by_default) = order_kinds::stands_for(number)?;
    order_kinds::ship(name).map(|ship| (ship, by_default))
}

/// The order this PC's copy of the ship is at, or that `by_default`.
fn own(ship: Address, by_default: bool) -> Option<Address> {
    if by_default { orders::default_of(ship) } else { orders::at_work(ship) }
}

/// A script asks what the order with the number `number` is like: where X4 finds it, when the number stands for one. None: it
/// is an order's own, or there is no order.
pub(super) fn kept(number: u64) -> Option<usize> {
    let (ship, by_default) = meant(number)?;
    let Some(stand) = for_mission(ship) else { return own(ship, by_default).map(Address::value) };
    HELD.set(stand_in(ship, stand, by_default)?);
    Some(HELD.as_ptr().expose_provenance())
}

/// (X4's table, the number, what it is asked for as): who has the number.
type LookupFn = extern "C" fn(usize, u64, u32) -> Address;

/// A script changes the order with the number `number`, or calls it off: the order. For a number that stands for one that is
/// the one this PC's copy of the ship has.
pub(super) extern "C" fn lookup(table: usize, number: u64, wanted: u32) -> Address {
    let Some((ship, by_default)) = meant(number) else {
        return LOOKUP.as_c_fn::<LookupFn>()(table, number, wanted);
    };
    FOUND.fetch_add(is_counted().into(), Relaxed);
    own(ship, by_default).unwrap_or(Address::NULL)
}

/// The part of the `PERF_MORE` row. The first eight are the same on every PC, and `sown_ha_nameless` and `_full` are 0.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ha_asked", ALL.load(Relaxed));
    row.hex64("sown_ha_sum", SUM.load(Relaxed));
    for (name, value) in [
        ("sown_ha_free", &FREE),
        ("sown_ha_met", &MET),
        ("sown_ha_untold", &UNTOLD),
        ("sown_ha_told", &TOLD),
        ("sown_ha_missing", &MISSING),
        ("sown_ha_found", &FOUND),
        ("sown_ha_otherwise", &OTHERWISE),
        ("sown_ha_nameless", &NAMELESS),
        ("sown_ha_full", &FULL),
        ("sown_ha_sought", &order_kinds::SOUGHT),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}

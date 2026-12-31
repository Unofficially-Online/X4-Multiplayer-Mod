//! What a mission script at work sees of the orders of a ship in an owned sector. They are its owner's: no turn tells
//! them, so the other PCs have those from before the sector had an owner. In a condition a mission script gets none, on any
//! PC (`asked`). One script looks through them at work: that of a mod's builders (`SCRIPT`). Every other minute it looks
//! which ship is to set up which station, gives it guards or takes them away, and whether a guard has an order that
//! leads it off. MEASURED in s69-long, step 2,080: one of twelve answers was another on each PC. Without any orders no
//! builder in an owned sector would have guards.
//!
//! So the owner tells the orders with these names (`NAMES`), with its record of the sector and only when a ship has others
//! than told (`told`), and that script gets those, on the owner's PC too: as if the ship had no others. They are known when
//! the sector gets its owner, and come along with a ship that enters it.
//! An order the owner's scripts gave is nowhere on the other PCs. So X4 gets a stand-in with what was told: the number,
//! what kind of order it is, and the station it is about; everything else it is asked for is nothing. It asks for a ship's
//! list of orders in two places, and in one for what the order with a number is like. All three lead here. Two more, where it
//! asks for the orders that are about a trade and for the one by default, lead to `hauls`, which answers all other scripts at
//! the place for `.order`, too, and finds the order at the three places where X4 calls one off, changes it or sets its state.
//!
//! A SHIP'S SCRIPT that every PC runs asks for a whole queue, too. A leader looks there whether one of its wing men has an
//! order to fetch what it lacks (`Resupply`, `Equip`, `Repair`), and tells it to when there is none. Each PC looked into its
//! own copy of the queue. MEASURED in near14-meet, step 5,316: a wing man in one PC's sector had three orders there and one
//! on the other PC. None was of these kinds that time; one that is would have the wing man told on one PC alone (READING).
//! So of the kinds in `NAMES` such a script gets what was told, and behind it the other orders as this PC has them. All of
//! X4's scripts that look through a queue were read: with the others they do nothing but call them off, and the one that is
//! called off at the owner is the one that counts. How many there are may differ from PC to PC, as in a test's rows of what
//! scripts ask; `sown_er_sum` says whether what counts was alike.
//!
//! `sown_er_sum` is made of what was told in every list those scripts get: equal on all PCs, or this does not do what it says.
//! EACH LIST COUNTS ONCE A STEP (`Once`), however often a script looks at it: X4's loops through a queue ask for it anew for
//! each order in it, and how many orders of other kinds there are is each PC's own. MEASURED (hl53f-loop, police118-0555f,
//! lone54f-zones, loop3-0552f): in 21 steps with a look at such queues the scripts of both PCs looked at the same ships in the
//! same order, in 9 of them in another number of looks, and the sum was apart from then on though nothing was. `sown_er_asks` are
//! all looks: each PC's own.
//! Not covered: other mission scripts at work, which get what this PC has (`sown_os`); and an order the script calls off:
//! that is done on its owner's PC, and where the others have no such order nothing happens.
use core::ops::Range;
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::order_registry::proposed::function::LOOKUP;
use x4::data::{ai_director, ai_order, component, controllable, value};
use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site, Stub};
use x4::{Address, Cell, Row, gate, image, registry};

use super::events::count;
use super::orders::{self, Called};
use super::values::{self, Reader};
use super::{Decides, decides, hauls, leave, local, looks, moves, told};
use crate::determinism::scripts::md::script_rng::{self, Running};

/// The script: how the names of all its parts begin.
const SCRIPT: &[u8] = b"ATF_Builders.";
/// The orders it looks for: to set up a station,
const NAMES: [&[u8]; 5] = [
    b"DeployToStation",
    // and those that lead a guard away.
    b"RestockSubordinates",
    b"Repair",
    b"Resupply",
    b"Equip",
];
/// X4's name of what the first one is about.
const STATION: &[u8] = b"station";
/// Such orders of one ship told at most.
const MOST: usize = 4;
/// Ships with such orders in all sectors with an owner, at most.
const SHIPS: usize = 512;

/// One order, as it is told.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Errand {
    /// Its number on its owner's PC; 0: there is none.
    pub(super) number: u64,
    /// The portable key of the station it is about; 0: none.
    pub(super) station: u64,
    /// Which of `NAMES` it is.
    pub(super) name: u32,
}

/// Those of one ship in the order X4 lists them in; behind them there is none.
pub(super) type Errands = [Errand; MOST];
/// It has none.
pub(super) const NONE: Errands = [Errand { number: 0, station: 0, name: 0 }; MOST];
/// What a record says of one order: its number, its station and its name,
const ORDER_BYTES: usize = 2 * size_of::<u64>() + size_of::<u32>();
/// and of one ship: its key and its orders.
const TOLD_BYTES: usize = size_of::<u64>() + MOST * ORDER_BYTES;

/// One ship that has some.
#[derive(Clone, Copy)]
struct Own {
    /// Its runtime ID,
    ship: u64,
    /// the key of the sector it was told in,
    sector: u64,
    /// and what was told.
    all: Errands,
}

/// The ships that have some, on the frame thread.
pub(super) struct Kept<const N: usize> {
    /// The first `used` are in use.
    ships: [Cell<Own>; N],
    /// See `ships`.
    used: AtomicUsize,
}

impl<const N: usize> Kept<N> {
    /// No ship.
    pub(super) const fn new() -> Self {
        Self {
            ships: [const { Cell::new(Own { ship: 0, sector: 0, all: NONE }) }; N],
            used: AtomicUsize::new(0),
        }
    }

    /// Those in use.
    fn each(&self) -> impl Iterator<Item = Own> + '_ {
        self.ships[..self.used.load(Relaxed)].iter().map(Cell::get)
    }

    /// Only the ships `stays` says yes to.
    pub(super) fn retain(&self, stays: impl Fn(u64, u64) -> bool) {
        let mut left = 0;
        for own in self.ships[..self.used.load(Relaxed)].iter().map(Cell::get) {
            if stays(own.ship, own.sector) {
                self.ships[left].set(own);
                left += 1;
            }
        }
        self.used.store(left, Relaxed);
    }

    /// The ship `ship`, in the sector `sector`, has `all` from now on. Without room those that are gone make some. False:
    /// there is none.
    pub(super) fn tell(&self, ship: u64, sector: u64, all: Errands, is_gone: impl Fn(u64) -> bool) -> bool {
        self.retain(|own, _| own != ship);
        if all == NONE {
            return true;
        }
        if self.used.load(Relaxed) == N {
            self.retain(|own, _| !is_gone(own));
        }
        let used = self.used.load(Relaxed);
        let Some(free) = self.ships.get(used) else { return false };
        free.set(Own { ship, sector, all });
        self.used.store(used + 1, Relaxed);
        true
    }

    /// What the ship `ship` has, if it was told in the sector `sector`.
    pub(super) fn of(&self, ship: u64, sector: u64) -> Errands {
        self.each().find(|own| own.ship == ship && own.sector == sector).map_or(NONE, |own| own.all)
    }

    /// The order with the number `number`.
    pub(super) fn named(&self, number: u64) -> Option<Errand> {
        self.each().flat_map(|own| own.all).find(|own| own.number == number && number != 0)
    }
}

/// See `Kept`.
static KEPT: Kept<SHIPS> = Kept::new();
/// Ships of the sector its owner reads that have others than told, by their keys, for its record,
static READ: [Cell<(u64, Errands)>; SHIPS] = [const { Cell::new((0, NONE)) }; SHIPS];
/// and how many.
pub(super) static READ_COUNT: AtomicUsize = AtomicUsize::new(0);

/// The lists scripts got in one step, the first `N` of them.
pub(super) struct Once<const N: usize> {
    /// The step.
    step: AtomicU64,
    /// How many.
    used: AtomicUsize,
    /// Each one's own number (`more`).
    lists: [AtomicU64; N],
}

impl<const N: usize> Once<N> {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self { step: AtomicU64::new(0), used: AtomicUsize::new(0), lists: [const { AtomicU64::new(0) }; N] }
    }

    /// The list with the number `list`, which a script gets in step `tick`, is a new one in it. Without room it is.
    pub(super) fn is_first(&self, tick: u64, list: u64) -> bool {
        if self.step.swap(tick, Relaxed) != tick {
            self.used.store(0, Relaxed);
        }
        let used = self.used.load(Relaxed);
        if self.lists[..used].iter().any(|own| own.load(Relaxed) == list) {
            return false;
        }
        if let Some(free) = self.lists.get(used) {
            free.store(list, Relaxed);
            self.used.store(used + 1, Relaxed);
        }
        true
    }

    /// Another session begins.
    fn clear(&self) {
        self.used.store(0, Relaxed);
    }
}

/// Those of this step.
static ONCE: Once<256> = Once::new();
/// Looks of a script at such a list: each PC's own number.
static ASKS: AtomicU64 = AtomicU64::new(0);
/// Lists that script got, each once a step,
static ALL: AtomicU64 = AtomicU64::new(0);
/// those of them that were not empty,
static SOME: AtomicU64 = AtomicU64::new(0);
/// and one number made of them all in order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Lists a ship's script got, each once a step: the same on every PC.
static BY_SHIPS: AtomicU64 = AtomicU64::new(0);
/// Times one of them asked for what an order is like that was told.
static LOOKS: AtomicU64 = AtomicU64::new(0);
/// Times somebody told a ship's orders.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// There was no room for a ship. More than 0: another answer on each PC.
static FULL: AtomicU64 = AtomicU64::new(0);

/// X4's lookup of a kind of order: its scripts, the name. NULL: there is none.
type KindFn = extern "C" fn(Address, *const Called) -> Address;
/// It.
const KIND: Function = Function::new(0x106_d170, 0, c"", c"ai_director.order_kind");
/// The parameters of a kind of order in X4: where the first is and where they end,
const PARAMETERS: usize = 0xb0;
/// and bytes of one, which begins with its name.
const PARAMETER: usize = 0x110;
/// Parameters of a stand-in, at most.
const VALUES: usize = 64;

/// X4's kinds of the orders in `NAMES`; 0: it has none by this name.
static KINDS: [AtomicUsize; NAMES.len()] = [const { AtomicUsize::new(0) }; NAMES.len()];

/// X4's kind of the orders with the name `name`; NULL: there is none.
pub(super) fn kind_named(name: &[u8]) -> Address {
    let scripts = image::load_global(&ai_director::global::INSTANCE);
    if scripts.is_null() {
        return Address::NULL;
    }
    KIND.as_c_fn::<KindFn>()(scripts, Called::of(name).at())
}

/// Look for X4's kinds of orders anew.
fn find_kinds() {
    for (to, name) in KINDS.iter().zip(NAMES) {
        to.store(kind_named(name).value(), Relaxed);
    }
}

/// The parameters of orders of the kind at `kind`, and which of them is the station; None: none is.
fn station_at(kind: Address) -> (usize, Option<usize>) {
    let [first, end] = kind.offset(PARAMETERS).load_plain::<[usize; 2]>();
    let count = end.wrapping_sub(first) / PARAMETER;
    let is_it = |i: &usize| {
        values::letters(Address::new(first + i * PARAMETER), 0).is_some_and(|own| own.bytes() == STATION)
    };
    (count, (0..count).find(is_it))
}

/// The key of the station the order `order` of the kind `kind` is about; 0: none, or one nobody else has.
fn station_of(order: Address, kind: Address) -> u64 {
    let [first, end] = orders::parameters(order);
    let at = station_at(kind).1.map(|i| first + i * values::VALUE).filter(|&at| at < end);
    let own = at.map(Address::new).filter(|own| own.load_plain::<u32>() == value::TYPE_COMPONENT);
    own.and_then(|own| leave::key_of(own.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>()))
        .unwrap_or(0)
}

/// The orders of `ship` on this PC in the order X4 lists them in: the one it is at first.
fn in_turn(ship: Address) -> impl Iterator<Item = Address> {
    let now = ship.offset(controllable::CURRENT_ORDER_INDEX).load_plain::<usize>();
    let all = orders::queue(ship).skip(now).chain(orders::queue(ship).take(now));
    all.filter(|own| !own.is_null())
}

/// Which of `NAMES` the order `order` is of the kind of, and that kind; None: of none.
fn name_of(order: Address) -> Option<(usize, usize)> {
    let kind = order.offset(ai_order::proposed::DEFINITION).load_plain::<usize>();
    let name = KINDS.iter().position(|own| kind != 0 && own.load(Relaxed) == kind);
    name.map(|name| (name, kind))
}

/// The orders of `ship` on this PC that are told, in their turn.
fn here(ship: Address) -> Errands {
    let mut all = NONE;
    let named = in_turn(ship).filter(|own| !orders::is_ending(*own)).filter_map(|order| {
        let (name, kind) = name_of(order)?;
        let station = if name == 0 { station_of(order, Address::new(kind)) } else { 0 };
        Some(Errand { number: order.offset(ai_order::ID).load_plain::<u64>(), station, name: name as u32 })
    });
    all.iter_mut().zip(named).for_each(|(to, own)| *to = own);
    all
}

/// The owner begins to read a sector.
pub(super) fn begin_read() {
    READ_COUNT.store(0, Relaxed);
}

/// The owner of the sector `sector`, right after a step: it has read its ship `ship`, with this runtime ID, for the others.
pub(super) fn read(sector: u64, ship: Address, runtime: u64) {
    let all = here(ship);
    if KEPT.of(runtime, sector) == all {
        return;
    }
    let Some(key) = leave::key_of(runtime) else {
        return; // only this PC has it
    };
    let at = READ_COUNT.load(Relaxed);
    let Some(place) = READ.get(at) else {
        return; // the next record has it: it is still otherwise than told
    };
    place.set((key, all));
    READ_COUNT.store(at + 1, Relaxed);
}

/// Write `ships`, their count first, into `room`; the bytes, None: no room.
pub(super) fn pack(room: &mut [u8], ships: impl Iterator<Item = (u64, Errands)>) -> Option<usize> {
    let (number, rest) = room.split_first_chunk_mut()?;
    let mut places = rest.chunks_exact_mut(TOLD_BYTES);
    let mut told = 0u32;
    for (key, all) in ships {
        let (to_key, to_orders) = places.next()?.split_first_chunk_mut()?;
        *to_key = key.to_le_bytes();
        for (to, own) in to_orders.chunks_exact_mut(ORDER_BYTES).zip(all) {
            let (to_number, to) = to.split_first_chunk_mut()?;
            let (to_station, to) = to.split_first_chunk_mut()?;
            *to_number = own.number.to_le_bytes();
            *to_station = own.station.to_le_bytes();
            *to.first_chunk_mut()? = own.name.to_le_bytes();
        }
        told += 1;
    }
    *number = told.to_le_bytes();
    Some(number.len() + told as usize * TOLD_BYTES)
}

/// The owner: of what it has read those in these places, into `room` for a record; the bytes, None: no room.
pub(super) fn write(read: Range<usize>, room: &mut [u8]) -> Option<usize> {
    pack(room, READ.get(read)?.iter().map(Cell::get))
}

/// What `pack` wrote at the beginning of `bytes`, without the count, and what comes behind it; None: it is cut short.
pub(super) fn split(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut from = Reader(bytes);
    let count = from.word()? as usize;
    Some((from.bytes(count.checked_mul(TOLD_BYTES)?)?, from.0))
}

/// The ships in what `split` found.
pub(super) fn unpack(told: &[u8]) -> impl Iterator<Item = (u64, Errands)> + '_ {
    told.chunks_exact(TOLD_BYTES).filter_map(|own| {
        let mut from = Reader(own);
        let key = from.long()?;
        let mut all = NONE;
        for to in &mut all {
            *to = Errand { number: from.long()?, station: from.long()?, name: from.word()? };
        }
        Some((key, all))
    })
}

/// The object with this runtime ID is not there any longer.
fn is_gone(runtime: u64) -> bool {
    registry::find(runtime).is_none()
}

/// Every PC: the ship with this runtime ID, in the sector `sector` with an owner, has `all` for that script.
fn keep(runtime: u64, sector: u64, all: Errands) {
    if !KEPT.tell(runtime, sector, all, is_gone) {
        count(&FULL);
    }
}

/// Every PC, the owner too: its record of the sector `sector` is done here, and says `told` (`split`). A ship that has left
/// the sector since was told anew when it did.
pub(super) fn tell(sector: u64, told: &[u8]) {
    for (key, all) in unpack(told) {
        let runtime = leave::runtime_of(key);
        let ship = registry::find(runtime).map(Address::of);
        if ship.is_some_and(|own| local::sector_key(own.value()) == sector) {
            keep(runtime, sector, all);
            count(&TOLD);
        }
    }
}

/// Every PC in the same step: from now on somebody decides for the sector `sector`, or nobody does; what was told in it is
/// old.
pub(super) fn forget_in(sector: u64) {
    find_kinds();
    KEPT.retain(|_, own| own != sector);
}

/// Every PC in the same step: the ship `ship`, with this runtime ID, is in the sector `sector` with an owner, and its orders
/// are the same everywhere now.
pub(super) fn begin(ship: Address, runtime: u64, sector: u64) {
    keep(runtime, sector, here(ship));
}

/// Every PC in the same step: the ship `ship`, with this runtime ID, goes from the sector `before` into the sector `sector`.
/// Out of a sector with an owner it takes along what was told there, until its new owner tells more.
pub(super) fn enters(ship: Address, runtime: u64, [before, sector]: [u64; 2]) {
    let all = match (decides(sector), decides(before)) {
        (Decides::Everyone, _) => NONE,
        (_, Decides::Everyone) => here(ship),
        _ => KEPT.of(runtime, before),
    };
    keep(runtime, sector, all);
}

/// Words of X4's order: it makes one with 0x78 bytes.
const ORDER: usize = 0x78 / 8;
/// Words of a ship's list of orders in X4, up to what it does without one.
const QUEUE: usize = (controllable::DEFAULT_ORDER + 8 - controllable::ORDERS) / 8;
/// The word of the list that says which order is at work.
const NOW: usize = (controllable::CURRENT_ORDER_INDEX - controllable::ORDERS) / 8;
/// An order is ready to run.
const READY: u64 = 4;

/// An order as X4 is asked about it.
#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct StandIn {
    /// Its parameters: all of them nothing but the station.
    values: [[u64; 2]; VALUES],
    /// Where they begin, where they end, and where their room does.
    vector: [usize; 3],
    /// It.
    order: [u64; ORDER],
}

impl StandIn {
    /// Nothing.
    const NOTHING: Self = Self { values: [[0; 2]; VALUES], vector: [0; 3], order: [0; ORDER] };
}

/// The longest list a script gets.
const LONGEST: usize = 64;
/// The stand-ins of a list,
static LISTED: [Cell<StandIn>; MOST] = [const { Cell::new(StandIn::NOTHING) }; MOST];
/// where they are, and behind them the orders of this PC's own,
static PLACES: Cell<[usize; LONGEST]> = Cell::new([0; LONGEST]);
/// and the list.
static LIST: Cell<[usize; QUEUE]> = Cell::new([0; QUEUE]);
/// The stand-in of an order that is asked for by its number.
static NAMED: Cell<StandIn> = Cell::new(StandIn::NOTHING);

/// Make `to` the order `errand`; where X4 reads it.
fn dress(to: &Cell<StandIn>, errand: Errand) -> usize {
    let at = to.as_ptr().expose_provenance();
    let mut own = StandIn::NOTHING;
    let kind = KINDS.get(errand.name as usize).map_or(0, |kind| kind.load(Relaxed));
    let station = leave::runtime_of(errand.station);
    let (count, place) = if kind == 0 { (0, None) } else { station_at(Address::new(kind)) };
    if let Some(value) = place.and_then(|i| own.values.get_mut(i)).filter(|_| station != 0) {
        *value = [value::TYPE_COMPONENT.into(), station];
    }
    let values = at + core::mem::offset_of!(StandIn, values);
    let end = values + count.min(VALUES) * values::VALUE;
    own.vector = [values, end, end];
    own.order[0] = image::address(ai_order::global::VTABLE.rva).value() as u64;
    own.order[ai_order::ID / 8] = errand.number;
    own.order[ai_order::proposed::DEFINITION / 8] = kind as u64;
    own.order[ai_order::STATE / 8] = READY;
    own.order[ai_order::proposed::PARAMETERS / 8] = (at + core::mem::offset_of!(StandIn, vector)) as u64;
    to.set(own);
    at + core::mem::offset_of!(StandIn, order)
}

/// A list of the orders `all`, and behind them those at `others`, as X4 reads that of a ship.
fn list(all: Errands, others: impl Iterator<Item = usize>) -> usize {
    let mut places = [0; LONGEST];
    let told = all.iter().filter(|own| own.number != 0).zip(&LISTED);
    let every = told.map(|(&errand, stand_in)| dress(stand_in, errand)).chain(others);
    let count = every.zip(&mut places).fold(0, |count, (at, to)| {
        *to = at;
        count + 1
    });
    PLACES.set(places);
    let first = PLACES.as_ptr().expose_provenance();
    let end = first + count * size_of::<usize>();
    let mut own = [0; QUEUE];
    own[..3].copy_from_slice(&[first, end, end]);
    own[NOW] = 0;
    LIST.set(own);
    LIST.as_ptr().expose_provenance()
}

/// A mission script asks now, `is_it` says yes to its name, and what was told is what counts.
pub(super) fn asks(is_it: impl FnOnce(&[u8]) -> bool) -> bool {
    let running = || gate::on_frame_thread().then(script_rng::running).flatten();
    told::is_on()
        && matches!(running(), Some(Running::Mission(script))
            if is_it(&looks::name_of(Address::new(script))))
}

/// The script that asks now is the one that gets what was told.
fn is_asked() -> bool {
    asks(is_of_builders)
}

/// A ship's script that every PC runs asks now, and what was told is what counts.
fn is_a_ships() -> bool {
    told::is_on()
        && gate::on_frame_thread()
        && told::is_common()
        && matches!(script_rng::running(), Some(Running::Ship(_)))
}

/// The mission script `name` is a part of that one.
pub(super) fn is_of_builders(name: &[u8]) -> bool {
    name.starts_with(SCRIPT)
}

/// `sum` with one list more: the ship `key` has `all`.
pub(super) fn more(sum: u64, key: u64, all: &Errands) -> u64 {
    all.iter().fold(moves::more(sum, key), |sum, own| {
        moves::more(moves::more(moves::more(sum, own.number), own.station), own.name.into())
    })
}

/// A script gets the list of the ship `key` with `all` in it; `is_ships`: a ship's one.
fn note(key: u64, all: &Errands, is_ships: bool) {
    count(&ASKS);
    if !ONCE.is_first(gate::tick(), more(is_ships.into(), key, all)) {
        return;
    }
    BY_SHIPS.fetch_add(is_ships.into(), Relaxed);
    count(&ALL);
    SOME.fetch_add(u64::from(*all != NONE), Relaxed);
    SUM.store(more(SUM.load(Relaxed), key, all), Relaxed);
}

/// A script asks for the orders of the ship at `ship`: where X4 reads its list.
extern "C" fn queue(ship: usize) -> usize {
    let real = ship + controllable::ORDERS;
    let sector = if ship == 0 { 0 } else { local::sector_key(ship) };
    if sector == 0 || decides(sector) == Decides::Everyone {
        return real;
    }
    let is_ships = is_a_ships();
    if !is_ships && !is_asked() {
        return real;
    }
    let runtime = Address::new(ship).offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let all = KEPT.of(runtime, sector);
    note(leave::key_by_all(runtime).unwrap_or(0), &all, is_ships);
    let others = in_turn(Address::new(ship)).filter(|own| is_ships && name_of(*own).is_none());
    list(all, others.map(Address::value))
}

/// A script asks for the order the ship at `ship` is at: where X4 reads its list.
extern "C" fn at_work(ship: usize) -> usize {
    if hauls::owned_sector(ship) != 0 && is_asked() { queue(ship) } else { hauls::at(ship) }
}

/// (order, 0x10: it is asked for by its number, the property, where the answer goes); 0: it has none.
type AskFn = extern "C" fn(usize, u32, usize, usize) -> u8;
/// X4's function that says what an order is like.
const ASK: Function = Function::new(0x107_9620, 0, c"", c"ai_order.property");
/// See `AskFn`.
const BY_NUMBER: u32 = 0x10;
/// (number, the property, where the answer goes): X4's look for the order, then `ASK`.
type PropertyFn = extern "C" fn(u64, usize, usize) -> u8;

/// A script asks what the order with the number `number` is like.
extern "C" fn property(number: u64, property: usize, out: usize) -> u8 {
    if let Some(order) = gate::on_frame_thread().then(|| hauls::kept(number)).flatten() {
        return ASK.as_c_fn::<AskFn>()(order, BY_NUMBER, property, out);
    }
    let told = || KEPT.named(number).filter(|_| is_a_ships() || is_asked());
    if let Some(errand) = gate::on_frame_thread().then(told).flatten() {
        count(&LOOKS);
        return ASK.as_c_fn::<AskFn>()(dress(&NAMED, errand), BY_NUMBER, property, out);
    }
    match X4S_OWN.get() {
        Some(own) => own(number, property, out),
        None => 0, // never: it is there before our place is
    }
}

/// X4's function that says where a ship's list of orders is.
const LIST_OF: u32 = 0xf_1090;
/// `mov [rsp+8], rbx`: what the function `PropertyFn` begins with.
const HEAD: [u8; 5] = [0x48, 0x89, 0x5c, 0x24, 0x08];
/// Our places in X4.
const PLACES_IN_X4: usize = 8;
/// X4's calls of it for `.orders`, `.order`, `.tradeorders` and `.defaultorder`; where the actions that call an order off,
/// change it and set its state look it up; and the beginning of that function.
static FACTS: [facts::Site; PLACES_IN_X4] = [
    facts::Site::new(0xcf_8c65, &[], None, LIST_OF, SiteKind::Call, 0),
    facts::Site::new(0xcf_8b87, &[], None, LIST_OF, SiteKind::Call, 0),
    facts::Site::new(0xcf_8e0f, &[], None, LIST_OF, SiteKind::Call, 0),
    facts::Site::new(0xcf_8c1b, &[], None, LIST_OF, SiteKind::Call, 0),
    facts::Site::new(0xbb_6e38, &[], None, LOOKUP.rva, SiteKind::Call, 0),
    facts::Site::new(0xbb_766d, &[], None, LOOKUP.rva, SiteKind::Call, 0),
    facts::Site::new(0xbb_7129, &[], None, LOOKUP.rva, SiteKind::Call, 0),
    facts::Site::new(0xce_36b0, &HEAD, None, 0, SiteKind::Entry, 0),
];
/// The first of the three calls that look an order up,
const LOOKUPS: usize = 4;
/// and the entry.
const ENTRY: usize = 7;
/// Our places there.
static SITES: [Site; PLACES_IN_X4] = [const { Site::new() }; PLACES_IN_X4];
/// The ways from the calls: one for each of the first four, one for the lookups.
static STUBS: [Cell<Option<Stub<4096>>>; LOOKUPS + 1] = [const { Cell::new(None) }; LOOKUPS + 1];
/// The page with the way from the entry to `property`, and X4's own function behind it.
static PAGE: Cell<Option<CodePage<4096>>> = Cell::new(None);
/// Where that begins in the page.
const OWN: u32 = 64;
/// X4's own function.
static X4S_OWN: Cell<Option<PropertyFn>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// The places are ours.
const OURS: u32 = 1;
/// One could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// What each of `STUBS` leads to.
fn ways() -> [Code; LOOKUPS + 1] {
    type ListFn = extern "C" fn(usize) -> usize;
    [
        Code::of(queue as ListFn),
        Code::of(at_work as ListFn),
        Code::of(hauls::queue as ListFn),
        Code::of(hauls::at as ListFn),
        Code::of(hauls::lookup as extern "C" fn(usize, u64, u32) -> Address),
    ]
}

/// The way `stub` to `code` is written, and the calls at `places` reach it.
fn aim_calls(stub: &Cell<Option<Stub<4096>>>, code: Code, places: Range<usize>) -> bool {
    let calls = || SITES[places.clone()].iter().zip(&FACTS[places.clone()]);
    calls().for_each(|(site, fact)| site.aim_call(fact, c"sector_owner_errands", None));
    let reach = |code: Code| calls().all(|(site, _)| site.reaches(code));
    let near = || Stub::near(&FACTS[places.start], code, reach);
    let Some(own) = stub.get().or_else(near) else { return false };
    stub.set(Some(own));
    calls().for_each(|(site, fact)| site.aim_call(fact, c"sector_owner_errands", Some(own.code())));
    true
}

/// Our ways are written, and all places reach them.
fn aim() -> bool {
    let is_aimed = |(i, (stub, code)): (usize, (&Cell<Option<Stub<4096>>>, Code))| {
        aim_calls(stub, code, i..if i == LOOKUPS { ENTRY } else { i + 1 })
    };
    if !STUBS.iter().zip(ways()).enumerate().all(is_aimed) {
        return false;
    }
    let (entry, fact) = (&SITES[ENTRY], &FACTS[ENTRY]);
    let aim_entry = |page: CodePage<4096>| {
        entry.aim_entry(fact, c"sector_owner_errands", page.address_at(0));
        entry.aimed()
    };
    let Some(page) = PAGE.get().or_else(|| CodePage::near(fact, aim_entry)) else { return false };
    PAGE.set(Some(page));
    let resume = image::address(fact.rva).offset(HEAD.len());
    let written =
        page.write(|to| to.jump(0, Code::of(property as PropertyFn)) && to.trampoline(OWN, &HEAD, resume));
    X4S_OWN.set(page.address_at(OWN).and_then(|own| own.as_c_fn::<PropertyFn>()));
    written && X4S_OWN.get().is_some() && aim_entry(page)
}

/// The places are ours.
fn install() -> bool {
    if ![KIND.rva, ASK.rva, LIST_OF, LOOKUP.rva].into_iter().all(image::mapped) || !aim() {
        return false;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let all = patch::Set::all_or_none(&SITES).install();
    frozen.thaw();
    all
}

/// At the start of a step, on the frame thread: the places are ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    if STATE.swap(X4S, Relaxed) != OURS {
        return true;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let all = patch::Set::all_or_none(&SITES).restore();
    frozen.thaw();
    all
}

/// The script gets what was told.
pub(super) fn is_ours() -> bool {
    STATE.load(Relaxed) == OURS && told::is_on()
}

/// That script sees the orders this PC has, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// Another session begins.
pub(super) fn forget() {
    KEPT.retain(|_, _| false);
    READ_COUNT.store(0, Relaxed);
    ONCE.clear();
    let all = [&ALL, &SOME, &SUM, &BY_SHIPS, &LOOKS, &TOLD, &FULL, &ASKS];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_MORE` row. All but the last are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_er_state", STATE.load(Relaxed));
    row.u64("sown_er_all", ALL.load(Relaxed));
    row.u64("sown_er_some", SOME.load(Relaxed));
    row.hex_u64("sown_er_sum", SUM.load(Relaxed));
    row.u64("sown_er_by_ships", BY_SHIPS.load(Relaxed));
    row.u64("sown_er_looks", LOOKS.load(Relaxed));
    row.u64("sown_er_ships", KEPT.used.load(Relaxed) as u64);
    row.u64("sown_er_told", TOLD.load(Relaxed));
    row.u64("sown_er_full", FULL.load(Relaxed));
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_er_asks", ASKS.load(Relaxed));
}

//! What the trade door reads and calls in X4: a trade (an offer, a promised deal or a running one), the wares, a ship's
//! orders, a sector's fields.
use x4::data::{
    class_id, component, controllable, memory, order_registry, production_spawn_source, std_string, ware_db,
    x4_map, x4_tree_node,
};
use x4::{Address, guard, image, registry, tls};

use crate::perf::sector_owner::{leave, purse};

/// The trade's own number, the one X4's registry finds it by.
const NUMBER: usize = 0x8;
/// Who sells and who buys, by runtime ID; an offer and a promised deal have one of them, a running deal both.
const PARTIES: [usize; 2] = [0x10, 0x18];
/// The ship of a promised deal, by runtime ID.
const PARTNER: usize = 0x20;
/// The ware, hidden by the trade's own address; it hides the numbers behind it.
const WARE: usize = 0x28;
/// The price of one piece.
const PRICE: usize = 0x30;
/// How much is to be moved.
const AMOUNT: usize = 0x40;
/// How much the offer was about.
const DESIRED: usize = 0x44;
/// How much has come.
const COME: usize = 0x48;
/// The marks.
const MARKS: usize = 0x54;
/// What only some trades have beside this: people,
const PEOPLE: usize = 0x58;
/// and an object of the trade's own that says where the ware comes from.
const SOURCE: usize = 0x68;
/// X4's copy of such an object, in its table.
const COPY: usize = 0x30;
/// `MARKS`: X4 does not book this deal at the station.
pub(super) const NOT_BOOKED: u32 = 0x100;
/// `MARKS`: the ware is carried as equipment (two ways); a script sets them just before the transfer.
const CARRIED: u32 = 0x30;
/// `MARKS`: a tug sells the wreck it tows: that goes into a module of the station (`melts`), and nothing out of the tug's
/// holds or into the station's. X4 sets them where the module takes the wreck in, just before the transfer.
pub(super) const WRECK: u32 = 0x2_0005;
/// The marks that are set just before a transfer: its record has them.
pub(super) const AT_START: u32 = CARRIED | WRECK;
/// `MARKS`: the trade's end is on its way as an event.
const ENDING: u32 = 0x4_0000;
/// `MARKS`: between two ships.
const SHIPS: u32 = 0x80;
/// `MARKS`: paid in another way; X4 asks for this bit alone when it looks at the ship's money.
const PAID: u32 = 0x1000;

/// Bytes of a trade.
const BYTES: usize = 0x78;
/// Their alignment, as X4 asks for it.
const ALIGNMENT: u32 = 0x10;
/// The number under which X4's registry of orders and trades knows a trade.
const FIND_TRADE: u32 = 2;
/// What hides an amount: this much of the hidden ware.
const HIDES: u32 = 0x7fff_ffff;

/// The text that names a ware.
const WARE_NAME: usize = 0x10;
/// Letters of a ware's name read, at most.
const LETTERS: usize = 96;
/// Levels of X4's tree of wares, at most.
const LEVELS: usize = 64;

/// How far a deal has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::perf::sector_owner) enum Course {
    /// The goods have not begun to move.
    Promised,
    /// They move, or X4 is about to take the deal away.
    UnderWay,
    /// They are where they were to go, or there is no such deal any longer.
    Done,
}

/// Bytes from a ship or a station to the numbers of its deals that are under way: first, end.
const UNDER_WAY: usize = 0x968;
/// Deals of one that are under way, at most.
const UNDER_WAY_MAX: usize = 4096;

/// The trade an order is about.
const ORDER_TRADE: usize = 0x60;
/// Orders looked at in one queue, at most.
const ORDERS: usize = 128;

/// A sector's fields of ore, gas and scrap: a vector of pointers.
const FIELDS: usize = 0x3f8;
/// Fields of one sector, at most.
const FIELDS_MAX: usize = 4096;
/// The sector of a field (X4's ResourceArea). A field is no component: where those keep what they are in, it has its turn.
const FIELD_SECTOR: usize = 0x38;
/// What is left in a field.
const FIELD_LEFT: usize = 0x80;
/// What kind of field it is, and there the ware.
const FIELD_KIND: [usize; 2] = [0x30, 0x20];
/// When a station's offers are renewed next, in game time.
const RENEW_AT: usize = 0x928;
/// The offers of a station, those X4 makes and those scripts make: two vectors of the trades' numbers (`Trade::find`).
const OFFERS: [usize; 2] = [0x8f8, 0x910];
/// Offers in one of them, at most.
const OFFERS_MAX: usize = 4096;
/// The game time of a thread's block.
const GAME_TIME: usize = 0x300;
/// Parents looked at from an object upwards, at most.
const PARENTS: usize = 16;

/// X4's look into the registry: the registry, the number, the kind.
type FindFn = extern "C" fn(Address, u64, u32) -> Address;
/// X4's allocator: the bytes, three that stay 0, the alignment.
type AllocateFn = extern "C" fn(usize, u64, u64, u64, u32) -> Address;
/// X4's trade constructor: memory, seller, buyer, ware, price, amount, desired, left (-1: the amount), where the
/// ware comes from, the offer it comes from, who may not take it.
type ConstructFn = extern "C" fn(
    Address,
    Address,
    Address,
    Address,
    u64,
    u32,
    u32,
    u32,
    Address,
    Address,
    Address,
) -> Address;
/// X4's copy of where a ware comes from.
type CopyFn = extern "C" fn(Address) -> Address;
/// X4's destructor, slot 0; 1: with its memory.
type DestroyFn = extern "C" fn(Address, u32) -> Address;
/// X4's filling of an object's holds: object, ware, amount, the reason for the log, only asked, only the room, price.
type FillFn = extern "C" fn(Address, Address, u32, u32, u8, u8, u64) -> u64;
/// X4 takes the order about a trade out of a queue: the queue, the trade's number.
type DropOrderFn = extern "C" fn(Address, u64);

/// The entries of these functions (9.00), each with the SHA-256 of its first 16 bytes, equal on both builds.
pub(super) const CALLED: [(u32, &core::ffi::CStr); 3] = [
    (CONSTRUCT, c"26f38d1758996109b1581a9340d5e75d73a2e72c07245b107df0e2bcfcbd2b46"),
    (FILL, c"d57b567e42664a72f0042fc5775b4277485303ebbdf3e7e6b9eb9e07225dd59a"),
    (DROP_ORDER, c"86f1742a4dc26a03c4e066caad6a88e0bcc9aea2dd532511247e681d77662339"),
];
/// See `ConstructFn`.
const CONSTRUCT: u32 = 0x88_ff90;
/// See `FillFn`.
const FILL: u32 = 0x3f_cbd0;
/// See `DropOrderFn`.
const DROP_ORDER: u32 = 0x108_08e0;
/// The reason X4 writes into its log for wares taken from a field.
const COLLECTED: u32 = 0xd;
/// Seconds a record is on its way, at most.
const TOLD_WITHIN: f64 = 60.0;

/// X4's function at the 9.00 address `rva`.
fn function<F: x4::facts::CFn>(rva: u32) -> F {
    image::address(rva).as_c_fn::<F>().expect("trade: one of X4's functions")
}

/// The word at `at` in the live object `of`.
fn word(of: Address, at: usize) -> u64 {
    of.offset(at).load_plain::<u64>()
}

/// The half word at `at` in the live object `of`.
fn half(of: Address, at: usize) -> u32 {
    of.offset(at).load_plain::<u32>()
}

/// A live trade of X4's.
#[derive(Clone, Copy)]
pub(super) struct Trade(Address);

/// What a trade is about, in a form every PC can read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Terms {
    /// The keys of who sells and who buys, 0: nobody yet.
    pub(super) parties: [u64; 2],
    /// The ware's key.
    pub(super) ware: u64,
    /// The price of one piece.
    pub(super) price: u64,
    /// How much is to be moved.
    pub(super) amount: u32,
    /// How much the offer was about.
    pub(super) desired: u32,
    /// The marks.
    pub(super) marks: u32,
    /// Where the ware comes from.
    pub(super) source: Source,
}

/// Where the ware of a trade comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Source {
    /// X4 does not say.
    Unsaid,
    /// A station makes or needs it: nearly every trade.
    Production,
    /// Anything else X4 knows; it is not told.
    Other,
}

impl Source {
    /// The source at `of`, an object of a trade's own.
    fn read(of: Address) -> Self {
        if of.is_null() {
            Self::Unsaid
        } else if of.read::<Address>() == Some(production()) {
            Self::Production
        } else {
            Self::Other
        }
    }

    /// An object that says so, for a trade to own; null when there is none to say.
    fn make(self) -> Address {
        let copy = production().offset(COPY).read::<Address>().and_then(Address::as_c_fn::<CopyFn>);
        // The object is its table and no more, so X4 copies it from one of ours.
        let own = [production()];
        copy.filter(|_| self == Self::Production)
            .map_or(Address::NULL, |copy| copy(Address::new(own.as_ptr() as usize)))
    }
}

/// The table of X4's objects that say `Source::Production`.
fn production() -> Address {
    image::address(production_spawn_source::proposed::global::VTABLE.rva)
}

impl Trade {
    /// The trade with the number `number` in this PC's registry.
    pub(super) fn find(number: u64) -> Option<Self> {
        let all = image::load_global(&order_registry::global::INSTANCE);
        if number == 0 || all.is_null() {
            return None;
        }
        let find = order_registry::proposed::function::LOOKUP.as_c_fn::<FindFn>();
        Some(find(all, number, FIND_TRADE)).filter(|trade| !trade.is_null()).map(Self)
    }

    /// Its number.
    pub(super) fn number(self) -> u64 {
        word(self.0, NUMBER)
    }

    /// What it is about; None when somebody in it has no key, or it has no ware, or there is no trade.
    pub(super) fn terms(self) -> Option<Terms> {
        self.0.read::<[u64; BYTES / 8]>()?;
        let [seller, buyer] = PARTIES.map(|at| word(self.0, at));
        let key = |runtime: u64| if runtime == 0 { Some(0) } else { leave::key_of(runtime) };
        let hidden = word(self.0, WARE);
        let ware = Address::new(hidden as usize ^ self.0.value());
        let hides = hidden as u32 & HIDES;
        Some(Terms {
            parties: [key(seller)?, key(buyer)?],
            ware: ware_key(ware)?,
            price: word(self.0, PRICE) ^ hidden,
            amount: half(self.0, AMOUNT) ^ hides,
            desired: half(self.0, DESIRED) ^ hides,
            marks: self.marks(),
            source: Source::read(Address::new(word(self.0, SOURCE) as usize)),
        })
    }

    /// Make a trade with these terms in this PC's world. None when a party or the ware is not here.
    pub(super) fn make(terms: &Terms) -> Option<Self> {
        let ware = ware_of(terms.ware)?;
        let mut parties = [Address::NULL; 2];
        for (party, key) in parties.iter_mut().zip(terms.parties).filter(|&(_, key)| key != 0) {
            *party = object(key)?;
        }
        let memory = memory::function::ALLOCATE.as_c_fn::<AllocateFn>()(BYTES, 0, 0, 0, ALIGNMENT);
        if memory.is_null() {
            return None;
        }
        // Nobody is kept from taking it: an empty list, which X4 looks into, and no more.
        let nobody = [0u64; 4];
        let kept_from = [nobody.as_ptr() as u64, 0];
        let made = Self(function::<ConstructFn>(CONSTRUCT)(
            memory,
            parties[0],
            parties[1],
            ware,
            terms.price,
            terms.amount,
            terms.desired,
            u32::MAX,
            terms.source.make(),
            Address::NULL,
            Address::new(kept_from.as_ptr() as usize),
        ));
        made.set_marks(terms.marks);
        Some(made)
    }

    /// Take it away with its memory.
    pub(super) fn destroy(self) {
        if let Some(destroy) = self
            .0
            .read::<Address>()
            .and_then(Address::read::<Address>)
            .and_then(Address::as_c_fn::<DestroyFn>)
        {
            destroy(self.0, 1);
        }
    }

    /// Its marks.
    pub(super) fn marks(self) -> u32 {
        half(self.0, MARKS)
    }

    /// The live trade at `deal`.
    pub(super) const fn at(deal: Address) -> Self {
        Self(deal)
    }

    /// How much is to be moved.
    pub(super) fn amount(self) -> u32 {
        half(self.0, AMOUNT) ^ word(self.0, WARE) as u32 & HIDES
    }

    /// Set that, as X4's own actions do.
    pub(super) fn set_amount(self, amount: u32) {
        let hidden = word(self.0, WARE) as u32 & HIDES ^ amount;
        self.0.offset(AMOUNT).store_plain::<u32>(hidden);
    }

    /// Both sides are ships.
    pub(super) fn is_between_ships(self) -> bool {
        self.marks() & SHIPS != 0
    }

    /// Set its marks.
    pub(super) fn set_marks(self, marks: u32) {
        self.0.offset(MARKS).store_plain::<u32>(marks);
    }

    /// It holds something the terms do not say.
    pub(super) fn has_more(self) -> bool {
        word(self.0, PEOPLE) != 0
            || Source::read(Address::new(word(self.0, SOURCE) as usize)) == Source::Other
    }

    /// The runtime ID of its ship; 0: none.
    pub(super) fn partner(self) -> u64 {
        word(self.0, PARTNER)
    }

    /// Set its ship.
    pub(super) fn set_partner(self, runtime: u64) {
        self.0.offset(PARTNER).store_plain::<u64>(runtime);
    }

    /// Both sides are there: the transfer has begun.
    pub(super) fn runs(self) -> bool {
        PARTIES.iter().all(|&at| word(self.0, at) != 0)
    }

    /// How far it has come. X4 asks the same when the order about a deal ends (0x411e10): one in the list of either side is
    /// under way, and it calls that off. Two ships that exchange wares are both there from the start: that says nothing.
    pub(super) fn course(self) -> Course {
        let marks = self.marks();
        if !self.runs() || marks & SHIPS != 0 {
            return Course::Promised;
        }
        let number = self.number();
        let mut sides = PARTIES.iter().filter_map(|&at| registry::find(word(self.0, at))).map(Address::of);
        if marks & ENDING != 0 || sides.any(|side| is_under_way(side, number)) {
            Course::UnderWay
        } else {
            Course::Done
        }
    }

    /// Its goods have come, and X4 is about to take it away.
    pub(super) fn is_ending(self) -> bool {
        self.marks() & ENDING != 0
    }

    /// How much is still to come and how much has come. What a mission script reads as delivered is the second.
    pub(super) fn amounts(self) -> [u32; 2] {
        let hides = word(self.0, WARE) as u32 & HIDES;
        [AMOUNT, COME].map(|at| half(self.0, at) ^ hides)
    }

    /// The runtime ID of who sells in it; 0: nobody.
    pub(super) fn seller(self) -> u64 {
        word(self.0, PARTIES[0])
    }

    /// The two in it, as far as they are here.
    pub(super) fn sides(self) -> [Option<Address>; 2] {
        PARTIES.map(|at| registry::find(word(self.0, at)).map(Address::of))
    }

    /// Who beside the live `own` is in it, and is here.
    pub(super) fn other_than(self, own: Address) -> Option<Address> {
        let own = runtime(own);
        let mut others = PARTIES.iter().map(|&at| word(self.0, at)).filter(|&party| party != own);
        others.find_map(registry::find).map(Address::of)
    }

    /// X4 looks what its ship has too much in money when it is over; None: not for this one. Whether the ship's commander has
    /// nothing to do with that.
    pub(super) fn settles(self) -> Option<bool> {
        (self.marks() & SHIPS == 0).then(|| self.marks() & PAID != 0)
    }

    /// Who of the two in it is still here.
    pub(super) fn left(self) -> Option<Address> {
        let mut parties = PARTIES.iter().map(|&at| word(self.0, at)).filter(|&party| party != 0);
        parties.find_map(registry::find).map(Address::of)
    }

    /// The event that ends it came at `container`, but the order about it still stands: what X4 does then, whoever
    /// has that order.
    pub(super) fn stays(self, container: Address) {
        self.set_marks(self.marks() & !ENDING);
        if let Some((other, by_company)) = self.other_than(container).zip(self.settles()) {
            purse::on_settle(other, by_company.into());
        }
    }
}

/// The runtime ID of the live object `of`; 0 for none.
pub(super) fn runtime(of: Address) -> u64 {
    if of.is_null() { 0 } else { word(of, component::RUNTIME_ID.offset) }
}

/// The key of the live object `of`; None: it has none, or only this PC has it.
pub(super) fn key(of: Address) -> Option<u64> {
    leave::key_of(runtime(of))
}

/// This PC's object with the key `key`.
pub(super) fn object(key: u64) -> Option<Address> {
    Some(leave::runtime_of(key)).filter(|&runtime| runtime != 0).and_then(registry::find).map(Address::of)
}

/// The hash X4 finds a ware by, of its name `letters`.
pub(super) fn name_key(letters: &[u8]) -> u64 {
    letters.iter().fold(0x811c_9dc5, |key: u64, &letter| {
        key.wrapping_mul(0x100_0193) ^ i64::from(letter.cast_signed()).cast_unsigned()
    })
}

/// The key of the ware at `ware`: the hash of its name, the same on every PC.
pub(in crate::perf::sector_owner) fn ware_key(ware: Address) -> Option<u64> {
    let text = Some(ware).filter(|ware| !ware.is_null())?.offset(WARE_NAME);
    let [length, room] = text.offset(std_string::SIZE).read::<[usize; 2]>()?;
    let text =
        if room > std_string::proposed::INLINE_CAPACITY as usize { text.read::<Address>()? } else { text };
    let mut letters = [0u8; LETTERS];
    let letters = letters.get_mut(..length)?;
    text.read_into(letters).then(|| name_key(letters))
}

/// The head of X4's tree of wares.
fn wares() -> Option<Address> {
    Some(image::load_global(&ware_db::global::DATABASE))
        .filter(|all| !all.is_null())
        .map(|all| all.offset(ware_db::DATABASE_MAP))
}

/// This PC's ware with the key `key`.
pub(in crate::perf::sector_owner) fn ware_of(key: u64) -> Option<Address> {
    let mut at = wares()?.offset(x4_map::proposed::ROOT).read::<Address>()?;
    for _ in 0..LEVELS {
        if at.is_null() {
            return None;
        }
        let own = at.offset(x4_tree_node::KEY).read::<u64>()?;
        if own == key {
            return at.offset(x4_tree_node::VALUE).read::<Address>().filter(|ware| !ware.is_null());
        }
        let side = if own < key { x4_tree_node::RIGHT } else { x4_tree_node::LEFT };
        at = at.offset(side).read::<Address>()?;
    }
    None
}

/// How many offers `station` has, and four short numbers in one, from the top: made of its holds, of the wares it offers,
/// of their amounts and of their prices, in any order. Where two PCs differ, it says in what.
pub(super) fn offers(station: Address) -> (u32, u64) {
    let terms = |number| Trade::find(number)?.terms();
    let nothing = (0, u64::from(super::holds::cargo(station) as u16) << 48);
    OFFERS.iter().fold(nothing, |(offers, mark), &at| {
        let own = sum(station.offset(at), terms);
        (offers + own.0, short_sums(mark, own.1))
    })
}

/// Each offer the live `station` has now, those X4 makes and those scripts make.
pub(super) fn each_offer(station: Address, mut each: impl FnMut(&Terms)) {
    for at in OFFERS {
        let [first, end] = station.offset(at).read::<[usize; 2]>().unwrap_or([0; 2]);
        (first..end)
            .step_by(size_of::<u64>())
            .take(OFFERS_MAX)
            .filter_map(|at| Trade::find(Address::new(at).read::<u64>()?)?.terms())
            .for_each(|own| each(&own));
    }
}

/// Four short numbers in one, each with its own one in `more` added.
pub(super) fn short_sums(all: u64, more: u64) -> u64 {
    let short = |at: u32| u64::from((all >> at) as u16).wrapping_add(u64::from((more >> at) as u16)) & 0xffff;
    [0, 16, 32, 48].iter().fold(0, |sums, &at| sums | short(at) << at)
}

/// How many of the trades in the vector of numbers at `list` have `terms`, and the three lower short numbers of `offers`.
pub(super) fn sum(list: Address, terms: impl Fn(u64) -> Option<Terms>) -> (u32, u64) {
    let [first, end] = list.read::<[usize; 2]>().unwrap_or([0; 2]);
    (first..end)
        .step_by(size_of::<u64>())
        .take(OFFERS_MAX)
        .filter_map(|at| terms(Address::new(at).read::<u64>()?))
        .fold((0, 0), |(offers, mark), own| {
            let buys = u64::from(own.parties[0] == 0);
            let amounts = u64::from(own.amount) << 32 | u64::from(own.desired);
            let of = |what: u64| u64::from(x4::lockstep::seed(buys, own.ware, what, 0, 0, 0) as u16);
            (offers + 1, short_sums(mark, of(0) << 32 | of(amounts) << 16 | of(own.price)))
        })
}

/// The game time of the frame thread; None: X4 has none yet.
pub(super) fn now() -> Option<f64> {
    let block = tls::x4_block();
    (!block.is_null()).then(|| block.offset(GAME_TIME).load_plain::<f64>())
}

/// `amount` of `ware`, taken from a field at the owner's game time `at`, into the holds of `ship`. X4 writes it into its log
/// under that time, and nothing else in there looks at the time. How much went in.
pub(super) fn collect(ship: Address, ware: Address, amount: u32, at: f64) -> u64 {
    let fill = || function::<FillFn>(FILL)(ship, ware, amount, COLLECTED, 0, 0, 0);
    let Some(now) = now() else { return fill() };
    let time = tls::x4_block().offset(GAME_TIME);
    time.store_plain(told_time(at, now));
    guard::finally(fill, || time.store_plain(now))
}

/// The time `at` another PC told, or `now` if that can not be: it is later, or longer ago than any record is on its way.
pub(super) fn told_time(at: f64, now: f64) -> f64 {
    if (now - TOLD_WITHIN..=now).contains(&at) { at } else { now }
}

/// The queue of `owner` has an order about the trade `number`.
pub(super) fn has_order(owner: Address, number: u64) -> bool {
    let [first, end] = owner.offset(controllable::ORDERS).read::<[usize; 2]>().unwrap_or([0; 2]);
    (first..end).step_by(size_of::<usize>()).take(ORDERS).any(|at| {
        Address::new(at)
            .read::<Address>()
            .and_then(|order| order.offset(ORDER_TRADE).read::<u64>())
            .is_some_and(|own| own == number)
    })
}

/// The number of the trade the live order `order` is about.
pub(super) fn trade_of(order: Address) -> u64 {
    word(order, ORDER_TRADE)
}

/// The goods of the trade `number` move, and `side` has it in its list.
pub(super) fn is_under_way(side: Address, number: u64) -> bool {
    let [first, end] = side.offset(UNDER_WAY).read::<[usize; 2]>().unwrap_or([0; 2]);
    (first..end)
        .step_by(size_of::<u64>())
        .take(UNDER_WAY_MAX)
        .any(|at| Address::new(at).read::<u64>() == Some(number))
}

/// Take the order about the trade `number` out of the queue of `owner`; X4 ends the trade with it.
pub(super) fn drop_order(owner: Address, number: u64) {
    function::<DropOrderFn>(DROP_ORDER)(owner.offset(controllable::ORDERS), number);
}

/// X4 would renew the offers of `station` now without being forced to.
pub(super) fn due(station: Address) -> bool {
    let at = station.offset(RENEW_AT).load_plain::<f64>();
    // Below 0: at once, as X4 writes it.
    at <= -0.9999 || now().is_some_and(|now| now >= at)
}

/// `object` or the first above it that `is`.
fn up(object: Address, is: impl Fn(Address) -> bool) -> Option<Address> {
    let mut at = object;
    for _ in 0..PARENTS {
        if at.is_null() {
            return None;
        }
        if is(at) {
            return Some(at);
        }
        at = at.offset(component::PARENT.offset).read::<Address>()?;
    }
    None
}

/// The ship `object` is, or is in.
pub(in crate::perf::sector_owner) fn ship_of(object: Address) -> Option<Address> {
    up(object, |at| {
        at.component().and_then(|own| own.is_class(class_id::proposed::SHIP as i32)) == Some(true)
    })
}

/// The sector of `field`.
pub(super) fn sector_of(field: Address) -> Option<Address> {
    sector_in(field, image::address(x4::data::sector::global::VTABLE.rva))
}

/// The same, where a sector's table of functions is `sector`.
pub(super) fn sector_in(field: Address, sector: Address) -> Option<Address> {
    field.offset(FIELD_SECTOR).read::<Address>().filter(|at| at.read::<Address>() == Some(sector))
}

/// The fields of `sector`, in X4's order.
fn fields(sector: Address) -> impl Iterator<Item = Address> {
    let [first, end] = sector.offset(FIELDS).read::<[usize; 2]>().unwrap_or([0; 2]);
    (first..end)
        .step_by(size_of::<usize>())
        .take(FIELDS_MAX)
        .map(|at| Address::new(at).read::<Address>().unwrap_or_default())
}

/// Which of the fields of `sector` is `field`.
pub(super) fn field_index(sector: Address, field: Address) -> Option<usize> {
    fields(sector).position(|own| own == field)
}

/// The `index`-th field of `sector`.
pub(super) fn field_at(sector: Address, index: usize) -> Option<Address> {
    fields(sector).nth(index).filter(|field| !field.is_null())
}

/// How much is left in `field`.
pub(super) fn left_in(field: Address) -> u64 {
    word(field, FIELD_LEFT)
}

/// The ware of `field`.
pub(super) fn ware_in(field: Address) -> Option<Address> {
    let [kind, ware] = FIELD_KIND;
    field.offset(kind).read::<Address>()?.offset(ware).read::<Address>().filter(|ware| !ware.is_null())
}

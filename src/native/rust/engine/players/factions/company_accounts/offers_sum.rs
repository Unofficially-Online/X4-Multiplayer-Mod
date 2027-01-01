//! What the players' own stations offer, need and lack, in sums (the COMPANY_ACCOUNTS row, every 60 steps). A menu that
//! asks on one PC can leave another price or another need in a station there, and nobody sees it until a trader of the
//! player's own chooses otherwise, hours later. The sums are the same on every PC as long as the stations are.
//!
//! Read only. No X4 function that brings a station up to date is called: it would make what we look at. X4 is asked for
//! two things that change nothing: how many lists it keeps for a faction, and the trade with a number.
//! Building sites are no stations here: X4 lists them elsewhere.
//!
//! What a trader's own search takes for lacking stands in two places (READING, 0x426a20 and 0x764680): at the station
//! itself, and in the queues of its production modules. A station that only waits for wares has the second kind alone.
use x4::data::{component, component_children, container, order_registry, trade, universe, ware_map};
use x4::{Address, Cell, Component, Row, image, pin_ok, registry};

use crate::determinism::creation::world_identity;
use crate::players::factions::faction_present::slot_faction;
use crate::players::factions::players_property::wares;

/// Players, at most.
const PLAYERS: usize = 8;
/// Factions gone through, at most; X4 has some 60 with those of the players.
const FACTIONS: usize = 1024;
/// Stations looked at, at most.
const STATIONS: usize = 256;
/// Stations named in the row, at most; the sums hold all.
const NAMED: usize = 32;
/// Room in the row for one named station.
const NAMED_BYTES: usize = 72;
/// Offers of one station, and wares in one list, at most.
const ENTRIES: usize = 4096;

/// [Universe]: the galaxy.
const GALAXY: usize = 0x228;
/// [galaxy]: the lists of what is in it, by faction; null while there are none.
const LISTS: usize = 0xb8;
/// In them the vector of lists.
const LIST_VECTOR: usize = 8;
/// The bytes of one list: a vector of objects, two words, the faction's next list.
const LIST_SIZE: usize = 0x30;
/// The faction's next list.
const NEXT_LIST: usize = 0x18;
/// [faction]: its number (4 bytes).
const FACTION_NUMBER: usize = 0x230;
/// The galaxy's virtual function that says how many lists a faction has.
const LISTS_OF_FACTION: usize = 0x1400;
/// A faction's stations: this one of its lists.
const STATION_LIST: usize = 1;
/// [object]: its number of this run (8 bytes).
const RUNTIME: usize = 8;
/// X4's class number of a station.
const STATION: i32 = 0x62;
/// [container]: two vectors of its offers' numbers, to sell and to buy.
const OFFERS: [usize; 2] = [0x8f8, 0x910];
/// [container]: what it lacks: three lists of wares, each with the second since when. X4 adds new ones to the second
/// and prices by the second and the first.
const LACKS: usize = 0xaa8;
/// Its lists.
const LACK_LISTS: usize = 3;
/// [trade]: the amount for a trader of the station's own faction (4 bytes, hidden like the other one). What the station
/// can pay cuts the other one only.
const OWN_AMOUNT: usize = 0x50;
/// [container]: what its people add to its modules' work, 0 to 1 (4 bytes), and the second from which that may fall (8
/// bytes). It moves without X4 making the needs anew, and prices and amounts are worked out from both.
const SHARE: usize = 0xa48;
/// See `SHARE`.
const SHARE_UNTIL: usize = 0xa28;
/// X4's class number of a module that makes wares.
const PRODUCTION: i32 = 0x4f;
/// The first of a station's lists of children in which X4 looks for its modules.
const MODULE_LISTS: usize = 8;
/// Lists of children, at most.
const CHILD_LISTS: usize = 256;
/// [module]: the vector of what it is to make.
const QUEUE: usize = 0x3d8;
/// The bytes of one entry of it.
const QUEUE_ENTRY: usize = 0x60;
/// [entry]: three lists of the wares it waits for, each with the second since when.
const QUEUE_LACKS: usize = 0x40;
/// Wares a list holds in itself.
const INLINE: usize = 2;
/// The part of a ware's hidden address that hides its amount.
const HIDES: u32 = 0x7fff_ffff;
/// The number under which X4's registry of orders and trades knows a trade.
const FIND_TRADE: u32 = 2;

/// X4's look into the registry: the registry, the number, the kind.
type FindFn = extern "C" fn(Address, u64, u32) -> Address;
/// The galaxy's answer: how many lists.
type CountFn = extern "C" fn(Address) -> i32;

/// The sums, in the row's order: prices, amounts, needs, lacks with their seconds (the modules' too), when the offers are
/// next made anew.
const SUMS: usize = 5;
/// The offers' prices.
const PRICES: usize = 0;
/// The offers' amounts.
const AMOUNTS: usize = 1;
/// What the production needs.
const NEEDS: usize = 2;
/// What is lacking, and since when.
const LACKING: usize = 3;
/// When the offers are next made anew.
const DUE: usize = 4;

/// One station.
#[derive(Clone, Copy)]
struct Station {
    /// Its key, the same on every PC.
    key: u64,
    /// Buying offers, selling offers, 1: its needs are worked out.
    counts: [u32; 3],
    /// See `SUMS`.
    sums: [u64; SUMS],
    /// The bits of what its people add; a rounded number would hide a small difference.
    share: u32,
    /// The bits of the second from which that may fall.
    until: u64,
}

impl Station {
    /// Nothing known.
    const NEW: Self = Self { key: 0, counts: [0; 3], sums: [0; SUMS], share: 0, until: 0 };

    /// `value` of `what` into a sum; the order in which they come does not matter.
    fn add(&mut self, sum: usize, what: u64, value: u64) {
        self.sums[sum] = self.sums[sum].wrapping_add(mix(mix(what) ^ value));
    }
}

/// The stations of the last look, on the thread that writes the status rows.
static SEEN: Cell<[Station; STATIONS]> = Cell::new([Station::NEW; STATIONS]);

/// Spreads a number over all 64 bits.
pub(super) const fn mix(value: u64) -> u64 {
    let value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// The low 16 bits of a sum folded together: enough to see that two PCs differ.
const fn short(sum: u64) -> u32 {
    ((sum ^ (sum >> 16) ^ (sum >> 32) ^ (sum >> 48)) & 0xffff) as u32
}

/// The words of the vector at `at`, `ENTRIES` at most.
fn words(at: Address) -> impl Iterator<Item = u64> {
    let [first, end] = at.read::<[usize; 2]>().unwrap_or([0; 2]);
    (first..end).step_by(size_of::<u64>()).take(ENTRIES).map_while(|at| Address::new(at).read::<u64>())
}

/// The wares of the list at `list` with their numbers; none for null.
fn listed(list: Address) -> impl Iterator<Item = (u32, u32)> {
    let word = |at: usize| list.offset(at).read::<usize>().filter(|_| !list.is_null()).unwrap_or(0);
    let count = word(ware_map::proposed::COUNT).min(ENTRIES);
    let inline = word(ware_map::proposed::CAPACITY) == INLINE;
    let first = if inline { list } else { Address::new(word(0)) };
    let entries = (0..count).map(move |i| first.offset(i * ware_map::proposed::ENTRY_SIZE as usize));
    entries.filter_map(|at| {
        let [hidden, number] = at.read::<[u64; 2]>()?;
        let ware = wares::key_of(Address::new(hidden as usize ^ at.value()))?;
        Some((ware, number as u32 ^ hidden as u32 & HIDES))
    })
}

/// The trade at `at` as an offer of `station`.
fn add_offer(station: &mut Station, at: Address) -> Option<()> {
    let [seller, _] = at.offset(trade::PARTIES).read::<[u64; 2]>()?;
    // the ware, and behind it the price, hidden by the same word
    let [hidden, price] = at.offset(trade::proposed::WARE).read::<[u64; 2]>()?;
    let amount = |place: usize| at.offset(place).read::<u32>().map(|it| it ^ hidden as u32 & HIDES);
    let [others, own] = [amount(trade::proposed::AMOUNT)?, amount(OWN_AMOUNT)?];
    let ware = wares::key_of(Address::new(hidden as usize ^ at.value()))?;
    let sells = seller != 0;
    let what = u64::from(ware) << 1 | u64::from(sells);
    station.counts[usize::from(sells)] += 1;
    station.add(PRICES, what, price ^ hidden);
    station.add(AMOUNTS, what, u64::from(own) << 32 | u64::from(others));
    Some(())
}

/// X4's living object of class `class` at `at`, by the number it carries.
fn known(at: u64, class: i32) -> Option<Component> {
    let runtime = Address::new(at as usize).offset(RUNTIME).read::<u64>()?;
    registry::find(runtime).filter(|it| it.is_class(class) == Some(true))
}

/// The modules of `object` that make wares, as X4 goes through them; not those that are still being made.
fn makers(object: Address, mut each: impl FnMut(Component)) {
    let size = component_children::proposed::BLOCK_SIZE as usize;
    let Some(table) = object.offset(component::CHILDREN).read::<Address>().filter(|at| !at.is_null()) else {
        return;
    };
    let lists = table.offset(component_children::proposed::BLOCKS_BEGIN.offset);
    let [first, end] = lists.read::<[usize; 2]>().unwrap_or([0; 2]);
    for list in (first..end).step_by(size).take(CHILD_LISTS).skip(MODULE_LISTS) {
        for module in words(Address::new(list)).filter_map(|at| known(at, PRODUCTION)) {
            if Address::of(module).offset(component::CREATION_MODE).read::<u32>() == Some(0) {
                each(module);
            }
        }
    }
}

/// What the queue of `module` waits for, under the module's `key`.
fn add_queue(station: &mut Station, module: Address, key: u64) {
    let [first, end] = module.offset(QUEUE).read::<[usize; 2]>().unwrap_or([0; 2]);
    for entry in (first..end).step_by(QUEUE_ENTRY).take(ENTRIES) {
        let lists = Address::new(entry).offset(QUEUE_LACKS).read::<[Address; LACK_LISTS]>();
        add_lacks(station, lists, mix(key));
    }
}

/// The wares of `lists` with the second since when each is lacking; `whose` tells the modules' from the station's own.
fn add_lacks(station: &mut Station, lists: Option<[Address; LACK_LISTS]>, whose: u64) {
    for (which, list) in (0..).zip(lists.unwrap_or([Address::NULL; LACK_LISTS])) {
        listed(list).for_each(|(ware, since)| {
            station.add(LACKING, whose ^ (u64::from(ware) << 2 | which), since.into());
        });
    }
}

/// What `object` has, with the trades `find` knows by their numbers.
fn look(object: Address, key: u64, find: impl Fn(u64) -> Address) -> Station {
    let mut station = Station { key, ..Station::NEW };
    for number in OFFERS.into_iter().flat_map(|at| words(object.offset(at))) {
        let trade = find(number);
        if !trade.is_null() {
            let _: Option<()> = add_offer(&mut station, trade);
        }
    }
    if object.offset(container::NEEDS_CURRENT).read::<u8>().is_some_and(|current| current != 0) {
        station.counts[2] = 1;
        for (which, at) in (0..).zip([container::NEEDS, container::NEEDS_SECOND]) {
            let list = object.offset(at).read::<Address>().unwrap_or(Address::NULL);
            listed(list)
                .for_each(|(ware, needs)| station.add(NEEDS, u64::from(ware) << 1 | which, needs.into()));
        }
    }
    let lacks = object.offset(LACKS).read::<Address>().filter(|at| !at.is_null());
    add_lacks(&mut station, lacks.and_then(Address::read::<[Address; LACK_LISTS]>), 0);
    makers(object, |module| {
        let key = module.runtime_id().map_or(0, world_identity::portable_key);
        add_queue(&mut station, Address::of(module), key);
    });
    station.share = object.offset(SHARE).read::<u32>().unwrap_or(0);
    station.until = object.offset(SHARE_UNTIL).read::<u64>().unwrap_or(0);
    let due = object.offset(container::NEXT_TRADE_UPDATE).read::<u64>().unwrap_or(0);
    station.add(DUE, 0, due);
    station
}

/// Where X4 keeps the galaxy, null without one.
pub(super) fn galaxy() -> Address {
    let universe =
        if image::base().is_null() { Address::NULL } else { image::load_global(&universe::global::INSTANCE) };
    if universe.is_null() {
        return Address::NULL;
    }
    universe.offset(GALAXY).read::<Address>().unwrap_or(Address::NULL)
}

/// What X4 lists as `galaxy`'s stations of the faction with X4's number `number`, as its own GetAllFactionStations goes
/// through them; `station` makes sure that one is still there. None behind the last faction.
pub(super) fn stations(galaxy: Address, number: usize, mut each: impl FnMut(u64)) -> Option<()> {
    let lists = galaxy.offset(LISTS).read::<Address>().filter(|at| !at.is_null())?.offset(LIST_VECTOR);
    let [first, end] = lists.read::<[usize; 2]>()?;
    let table = galaxy.read::<Address>()?;
    let count = table.offset(LISTS_OF_FACTION).read::<Address>()?.as_c_fn::<CountFn>()?;
    let own = usize::try_from(count(galaxy)).ok()?.checked_mul(number)?.checked_add(STATION_LIST)?;
    if own >= end.checked_sub(first)? / LIST_SIZE {
        return None;
    }
    let mut list = Address::new(first + own * LIST_SIZE);
    // the chain ends in null; no longer than there are lists
    for _ in 0..(end - first) / LIST_SIZE {
        if list.is_null() {
            break;
        }
        words(list).for_each(&mut each);
        list = list.offset(NEXT_LIST).read::<Address>()?;
    }
    Some(())
}

/// The living station at `at`.
pub(super) fn station(at: u64) -> Option<Component> {
    known(at, STATION)
}

/// The stations of all factions, one after the other.
pub(crate) fn each_station(mut each: impl FnMut(Address)) {
    let galaxy = galaxy();
    if galaxy.is_null() {
        return;
    }
    let mut number = 0;
    while number < FACTIONS
        && stations(galaxy, number, |at| {
            if let Some(object) = station(at) {
                each(Address::of(object));
            }
        })
        .is_some()
    {
        number += 1;
    }
}

/// The players' companies, each once.
pub(super) fn companies() -> impl Iterator<Item = Address> {
    let own: [Address; PLAYERS] = core::array::from_fn(|at| slot_faction(at as u32 + 1));
    let is_new = move |at: usize| !own[at].is_null() && !own[..at].contains(&own[at]);
    (0..PLAYERS).filter(move |&at| is_new(at)).map(move |at| own[at])
}

/// All stations of the players into `seen`, by their keys; how many there are.
fn read(seen: &mut [Station]) -> usize {
    let lookup = &order_registry::proposed::function::LOOKUP;
    if image::base().is_null() || !pin_ok(lookup) {
        return 0;
    }
    let trades = image::load_global(&order_registry::global::INSTANCE);
    let galaxy = galaxy();
    if trades.is_null() || galaxy.is_null() {
        return 0;
    }
    let find = lookup.as_c_fn::<FindFn>();
    let mut count = 0;
    for company in companies() {
        let number =
            company.offset(FACTION_NUMBER).read::<i32>().and_then(|number| usize::try_from(number).ok());
        let Some(number) = number else { continue };
        let _: Option<()> = stations(galaxy, number, |at| {
            let Some(object) = station(at) else { return };
            let key = object.runtime_id().map_or(0, world_identity::portable_key);
            if let Some(to) = seen.get_mut(count) {
                *to = look(Address::of(object), key, |number| find(trades, number, FIND_TRADE));
            }
            count += 1;
        });
    }
    let known = count.min(seen.len());
    seen[..known].sort_unstable_by_key(|station| station.key);
    count
}

/// `count` stations, of which `seen` holds what there was room for, as the row's fields.
fn write(row: &mut Row<'_>, count: usize, seen: &[Station]) {
    let total = |at: usize| seen.iter().map(|station| station.counts[at]).sum::<u32>();
    row.key("offers").append_uint(count as u32);
    for at in 0..3 {
        row.append_text(":").append_uint(total(at));
    }
    row.key("offer_sums");
    for sum in 0..SUMS {
        let all =
            seen.iter().fold(0u64, |all, station| all.wrapping_add(mix(station.key ^ station.sums[sum])));
        row.append_text(if sum == 0 { "" } else { ":" }).append_hex64(all);
    }
    let people = seen.iter().fold(0u64, |all, station| {
        all.wrapping_add(mix(station.key ^ mix(mix(station.share.into()) ^ station.until)))
    });
    row.append_text(":").append_hex64(people);
    row.key("own");
    for station in seen.iter().take(NAMED) {
        if !row.has_room(NAMED_BYTES) {
            break;
        }
        row.append_hex_u64(station.key);
        for sum in station.sums {
            row.append_text(":").append_hex_digits(short(sum), 4);
        }
        row.append_text(":").append_hex_digits(station.share, 8);
        row.append_text(":").append_hex64(station.until);
        row.append_text(";");
    }
}

/// The row's fields: `offers=` stations:buying:selling offers:stations whose needs are worked out; `offer_sums=`
/// prices:amounts:needs:lacks:next renewal:people over all; `own=` the first five of each station behind its key, then
/// the bits of what its people add (4 bytes) and of the second from which that may fall (8). Nothing without a station.
pub fn fields(row: &mut Row<'_>) {
    SEEN.with_mut(|seen| {
        let count = read(seen);
        if count != 0 {
            write(row, count, &seen[..count.min(STATIONS)]);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list of numbers with its two entries in itself, as X4 hides them; the wares are `wares`' addresses.
    fn list(list: &mut [u64; 6], wares: [usize; 2], numbers: [u32; 2]) {
        for i in 0..2 {
            let at = core::ptr::from_ref(&list[i * 2]) as usize;
            let hidden = (wares[i] ^ at) as u64;
            list[i * 2] = hidden;
            list[i * 2 + 1] = u64::from(hidden as u32 & HIDES ^ numbers[i]);
        }
        list[4] = INLINE as u64;
        list[5] = 2;
    }

    /// A ware with an ID short enough to stand in the text itself.
    fn ware(id: &[u8]) -> [u64; 8] {
        let mut ware = [0u64; 8];
        let mut text = [0u8; 8];
        text[..id.len()].copy_from_slice(id);
        ware[2] = u64::from_le_bytes(text);
        ware[4] = id.len() as u64;
        ware[5] = 15;
        ware
    }

    /// Where something of a test lies.
    fn at<T>(of: &T) -> usize {
        core::ptr::from_ref(of) as usize
    }

    /// The wares of a list come out with their numbers, and a list that is not there is empty.
    #[test]
    fn a_list_is_read() {
        let [one, two] = [ware(b"ore"), ware(b"ice")];
        let mut own = [0; 6];
        list(&mut own, [at(&one), at(&two)], [7, 3601]);
        let mut read = listed(Address::new(at(&own)));
        assert_eq!(read.next(), wares::key_of(Address::new(at(&one))).map(|key| (key, 7)));
        assert_eq!(read.next(), wares::key_of(Address::new(at(&two))).map(|key| (key, 3601)));
        assert_eq!(read.next(), None);
        assert_eq!(listed(Address::NULL).count(), 0);
    }

    /// A ware that is lacking shows, and in which of the three lists it stands shows too.
    #[test]
    fn every_list_of_the_lacks_counts() {
        let [one, two] = [ware(b"ore"), ware(b"ice")];
        let mut own = [0; 6];
        list(&mut own, [at(&one), at(&two)], [7, 3601]);
        let sums = |which: Option<usize>| {
            let mut lists = [0usize; LACK_LISTS];
            if let Some(which) = which {
                lists[which] = at(&own);
            }
            let mut object = [0usize; LACKS / size_of::<usize>() + 1];
            object[LACKS / size_of::<usize>()] = at(&lists);
            look(Address::new(at(&object)), 1, |_| Address::NULL).sums
        };
        let none = sums(None);
        let each: [_; LACK_LISTS] = core::array::from_fn(|which| sums(Some(which)));
        assert!(each.iter().all(|sums| sums[LACKING] != none[LACKING] && sums[NEEDS] == none[NEEDS]));
        assert!(each[0][LACKING] != each[1][LACKING] && each[1][LACKING] != each[2][LACKING]);
    }

    /// What a module's queue waits for shows in the lacks, and under another module it is another number.
    #[test]
    fn the_queue_of_a_module_counts() {
        let one = ware(b"ore");
        let mut own = [0; 6];
        list(&mut own, [at(&one), at(&one)], [7, 3601]);
        let mut entries = [[0usize; QUEUE_ENTRY / size_of::<usize>()]; 2];
        entries[1][QUEUE_LACKS / size_of::<usize>() + 1] = at(&own);
        let mut module = [0usize; QUEUE / size_of::<usize>() + 2];
        let sums = |module: &[usize], key| {
            let mut station = Station::NEW;
            add_queue(&mut station, Address::new(module.as_ptr() as usize), key);
            station.sums
        };
        assert_eq!(sums(&module, 1), [0; SUMS]);
        module[QUEUE / size_of::<usize>()] = at(&entries);
        module[QUEUE / size_of::<usize>() + 1] = at(&entries) + size_of_val(&entries);
        let [first, second] = [sums(&module, 1), sums(&module, 2)];
        assert!(first[LACKING] != 0 && first[LACKING] != second[LACKING]);
        assert_eq!([first[PRICES], first[AMOUNTS], first[NEEDS], first[DUE]], [0; 4]);
    }

    /// What a station's people add is read with the second from which it may fall.
    #[test]
    fn the_people_are_read() {
        let mut object = [0u64; LACKS / size_of::<u64>() + 1];
        object[SHARE / size_of::<u64>()] = u64::from(0.375f32.to_bits());
        object[SHARE_UNTIL / size_of::<u64>()] = 4805.5f64.to_bits();
        let station = look(Address::new(at(&object)), 1, |_| Address::NULL);
        assert_eq!((f32::from_bits(station.share), f64::from_bits(station.until)), (0.375, 4805.5));
    }

    /// An offer of `ware`: seller, price in cents, the amounts for others and for its own.
    fn offer(of: &mut [u64; 11], ware: usize, seller: u64, price: u64, amounts: [u32; 2]) {
        let hidden = (ware ^ at(of)) as u64;
        of[2] = seller;
        of[5] = hidden;
        of[6] = hidden ^ price;
        of[8] = u64::from(hidden as u32 & HIDES ^ amounts[0]);
        of[10] = u64::from(hidden as u32 & HIDES ^ amounts[1]);
    }

    /// The order of the offers does not matter; another price shows in the prices alone, another amount, for others or
    /// for its own, in the amounts alone, and an offer to sell is not one to buy.
    #[test]
    fn a_difference_shows_where_it_is() {
        let [ore, ice] = [ware(b"ore"), ware(b"ice")];
        let sums = |offers: [(usize, u64, u64, [u32; 2]); 2]| {
            let mut station = Station::NEW;
            for (ware, seller, price, amounts) in offers {
                let mut one = [0; 11];
                offer(&mut one, ware, seller, price, amounts);
                assert_eq!(add_offer(&mut station, Address::new(at(&one))), Some(()));
            }
            (station.counts, station.sums)
        };
        let [first, second] = [(at(&ore), 0, 5000, [10, 10]), (at(&ice), 1, 700, [20, 20])];
        let (counts, both) = sums([first, second]);
        assert_eq!(counts, [1, 1, 0]);
        assert_eq!(sums([second, first]).1, both);
        let (_, dearer) = sums([(first.0, 0, 5001, [10, 10]), second]);
        assert!(dearer[PRICES] != both[PRICES] && dearer[AMOUNTS] == both[AMOUNTS]);
        for amounts in [[11, 10], [10, 11]] {
            let (_, more) = sums([(first.0, 0, 5000, amounts), second]);
            assert!(more[PRICES] == both[PRICES] && more[AMOUNTS] != both[AMOUNTS]);
        }
        assert!(sums([(first.0, 1, 5000, [10, 10]), second]).1[PRICES] != both[PRICES]);
    }

    /// The row names each station with its five sums and its people.
    #[test]
    fn the_row_names_the_stations() {
        let mut out = [0u8; 2048];
        let mut row = Row::begin(&mut out);
        let sums = [1, 2, 3, 4, 0x1_0000];
        let one = Station { key: 0xb11e4, counts: [2, 1, 1], sums, share: 0x3ec0_0000, until: 0xf };
        write(&mut row, 1, &[one]);
        let length = row.len();
        let text = core::str::from_utf8(&out[..length]).unwrap_or("");
        assert!(text.contains("offers=1:2:1:1"), "{text}");
        assert!(text.ends_with("own=b11e4:0001:0002:0003:0004:0001:3ec00000:000000000000000f;"), "{text}");
    }
}

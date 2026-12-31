//! X4MP_OFFER_ORDER (default `1`, `stations`): what a station needs alike is looked for in the same order on every PC.
//!
//! A station's trader puts the station's offers into a script table, each with how much it is needed, and goes through
//! `$table.keys.sorted`. X4 lists the keys as they stand in the table's tree and then sorts them by their values, so
//! two offers of equal need stay as the tree had them: by the offers' numbers. X4 hands those numbers out from one
//! store, a freed one goes to the end of its queue, and the queue is not the same on every PC for good: a menu that
//! made offers on one PC, or a client that joined later, moves it. Hours later two equal needs then stand the other way
//! round on one PC, and its trader buys another ware. A miner of a station and a ship that fetches supplies go through
//! their offers in the same way.
//!
//! Here a list of nothing but offers is put in order before X4 sorts it, by what all PCs know of them (`Rank`): the
//! station, whether it buys, the ware, the price, the amounts. The table itself stays as X4 made it: an offer can end
//! while it is a key there, and a tree whose order hangs on it would lose its own entries.
//!
//! Where sectors have owners, lists of objects go the same way (`objects`).
//!
//! 0: X4's own order, only counted; 1: ours. The same value on every client. A client that cannot put it in ends the
//! session (`stations::refused`).
//! History: docs/native/history/offer_order.md
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::{order_registry, trade};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, gate, image, lockstep, os, pin_ok};

use crate::determinism::creation::world_identity;
use crate::perf::sector_owner;
use crate::perf::switches;
use crate::players::factions::players_property::wares;

mod objects;

/// The switch.
const SWITCH: &CStr = c"X4MP_OFFER_ORDER";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The switch not set: nothing of this is put in.
const UNSET: u32 = 2;

/// X4's sort of a table's keys by their values: the first key, behind the last, how many, the table's tree.
type Sort = extern "C" fn(usize, usize, usize, usize);
/// X4's look into the store of offers: the store, the number, the kind.
type Find = extern "C" fn(Address, u64, u32) -> Address;

/// Where that sort stands.
const SORT: u32 = 0x00d3_cdf0;
/// Its call for `$table.keys.sorted`; every other call is the sort's own.
static SORTS: facts::Site = facts::Site::new(0x00ca_79c8, &[], None, SORT, SiteKind::Call, 0);
/// That call, ours.
static CALL: Call = Call::new(&SORTS);
/// Our jump's bytes.
const PAGE: usize = 4096;

/// The type of a script value that is an offer or a deal; its payload is the number.
const OFFER: i32 = 0xb;
/// The kind under which the store knows both.
const FIND_TRADE: u32 = 2;
/// [trade]: the amount for a trader of the station's own faction (4 bytes, hidden like the other one).
const OWN_AMOUNT: usize = 0x50;
/// The part of a ware's hidden address that hides an amount.
const HIDES: u32 = 0x7fff_ffff;

/// [tree]: its first node.
const FIRST: usize = 0x20;
/// [node]: the one above.
const ABOVE: usize = 0;
/// [node]: the one before it below.
const LEFT: usize = 8;
/// [node]: the one behind it below.
const RIGHT: usize = 0x10;
/// [node]: the key.
const KEY: usize = 0x20;
/// [node]: the value.
const VALUE: usize = 0x30;
/// Steps up or down in a tree, at most.
const DEPTH: usize = 128;

/// Offers whose places are looked at closely; a longer list is put in order all the same.
const ROOM: usize = 256;

/// A script value as X4 keeps it.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Value {
    /// Its type.
    kind: i32,
    /// Nothing.
    pad: u32,
    /// What it is.
    payload: u64,
}

x4::plain_struct!(Value { kind, pad, payload });

/// What decides the place of an offer, one after the other.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Rank {
    /// X4 no longer knows it: behind all others.
    is_gone: bool,
    /// Whose offer it is, by the key all PCs share; 0 for one without.
    station: u64,
    /// It buys.
    buys: bool,
    /// The ware's key.
    ware: u32,
    /// Its price.
    price: u64,
    /// The amounts: for its own faction, for others.
    amounts: [u32; 2],
}

impl Rank {
    /// An offer that X4 no longer knows.
    const GONE: Self = Self { is_gone: true, station: 0, buys: false, ware: 0, price: 0, amounts: [0; 2] };

    /// All of it in one number.
    fn sum(&self) -> u64 {
        let [own, others] = self.amounts;
        let words = [
            u64::from(self.is_gone) << 1 | u64::from(self.buys),
            self.station,
            self.ware.into(),
            self.price,
            u64::from(own) << 32 | u64::from(others),
        ];
        words.into_iter().fold(0, |sum, word| lockstep::mix(sum ^ word))
    }
}

/// One key of a list that is looked at closely.
#[derive(Clone, Copy)]
struct Entry {
    /// How much it is needed: the bits of X4's value.
    need: Value,
    /// Its place among equals.
    rank: Rank,
    /// Its number.
    number: u64,
}

impl Entry {
    /// No key.
    const NONE: Self = Self { need: Value { kind: 0, pad: 0, payload: 0 }, rank: Rank::GONE, number: 0 };
}

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);

/// One call of X4's that goes to us.
struct Call {
    /// Where it stands.
    fact: &'static facts::Site,
    /// The call, patched.
    site: Site,
    /// The jump it goes through (kept across sessions).
    stub: Cell<Option<Stub<PAGE>>>,
}

impl Call {
    /// The call `fact`, not taken yet.
    const fn new(fact: &'static facts::Site) -> Self {
        Self { fact, site: Site::new(), stub: Cell::new(None) }
    }

    /// It goes to `code` from now on, for `owner`; false: it could not be taken.
    fn take(&'static self, owner: &'static CStr, code: Code) -> bool {
        if self.site.installed() {
            return true;
        }
        self.site.aim_call(self.fact, owner, None);
        let stub = self.stub.get().or_else(|| Stub::near(self.fact, code, |start| self.site.reaches(start)));
        let Some(stub) = stub else { return false };
        self.stub.set(Some(stub));
        self.site.aim_call(self.fact, owner, Some(stub.code()));
        self.site.reaches(stub.code()) && self.site.install()
    }

    /// It still goes to us.
    fn owned(&self) -> bool {
        self.site.owned()
    }

    /// X4's call as it was; false: it did not go back.
    fn put_back(&self) -> bool {
        !self.site.installed() || self.site.restore()
    }
}

/// What the sorts in a step showed.
struct Counts {
    /// Lists of two or more offers.
    lists: AtomicU64,
    /// The offers in them.
    keys: AtomicU64,
    /// Pairs of equal need that differ in something all PCs know.
    ties: AtomicU64,
    /// Pairs of equal need that are alike in everything all PCs know: the number decided.
    even: AtomicU64,
    /// Offers that X4 no longer knew.
    gone: AtomicU64,
    /// Offers of a station without a shared key.
    nameless: AtomicU64,
    /// Lists too long to be looked at closely, or other than their table.
    over: AtomicU64,
    /// Every list in the order the script got, in one number.
    sum: AtomicU64,
    /// The same lists in the order the offers' numbers here would have given them.
    x4: AtomicU64,
    /// The longest list.
    most: AtomicU64,
    /// The nanoseconds our part took, together, and the longest.
    took: [AtomicU64; 2],
    /// The last list with a tie: the step, the station, the first two wares of equal need.
    last: Cell<[u64; 4]>,
}

impl Counts {
    /// Nothing yet.
    const fn new() -> Self {
        Self {
            lists: AtomicU64::new(0),
            keys: AtomicU64::new(0),
            ties: AtomicU64::new(0),
            even: AtomicU64::new(0),
            gone: AtomicU64::new(0),
            nameless: AtomicU64::new(0),
            over: AtomicU64::new(0),
            sum: AtomicU64::new(0),
            x4: AtomicU64::new(0),
            most: AtomicU64::new(0),
            took: [const { AtomicU64::new(0) }; 2],
            last: Cell::new([0; 4]),
        }
    }

    /// Nothing again.
    fn forget(&self) {
        let counts = [
            &self.lists,
            &self.keys,
            &self.ties,
            &self.even,
            &self.gone,
            &self.nameless,
            &self.over,
            &self.sum,
            &self.x4,
            &self.most,
        ];
        for count in counts.into_iter().chain(&self.took) {
            count.store(0, Relaxed);
        }
        self.last.set([0; 4]);
    }
}

/// Those of this session: of the lists every PC makes, and of those the scripts of owned sectors make on one PC alone.
static COUNTS: [Counts; 2] = [const { Counts::new() }; 2];

/// The switch: 0, 1, or `UNSET` (no build of ours: the native Linux X4).
fn requested() -> u32 {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let value = match text.get(..length) {
        Some(b"0") => 0,
        Some(b"1") => 1,
        _ => UNSET,
    };
    SWITCHED.store(value, Relaxed);
    value
}

/// A step begins (frame thread): the call is ours before its first script, and still ours later.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 if requested() != UNSET => {
            let is_taken = arm();
            if !is_taken {
                let _ = put_back();
            }
            ARMED.store(if is_taken { 1 } else { 2 }, Relaxed);
        }
        1 if !(CALL.owned() && objects::owned()) => ARMED.store(2, Relaxed),
        _ => {}
    }
}

/// This client could not take the call, or lost it: the others go on with our order.
pub(crate) fn refused() -> bool {
    requested() == 1 && ARMED.load(Relaxed) == 2
}

/// The calls ours, or false.
fn arm() -> bool {
    if !pin_ok(&order_registry::proposed::function::LOOKUP) {
        return false;
    }
    CALL.take(c"offer_order", Code::of(sort as Sort)) && objects::arm()
}

/// X4's calls as they were; false: one did not go back.
fn put_back() -> bool {
    CALL.put_back() & objects::put_back()
}

/// At the gate's stop; the counts begin anew with the next session.
pub(crate) fn restore() -> bool {
    let is_back = ARMED.swap(0, Relaxed) == 0 || put_back();
    COUNTS.iter().for_each(Counts::forget);
    objects::forget();
    is_back
}

/// The trade at `at`, its station's key from `key_of`; one that cannot be read counts as gone.
fn rank(at: Address, key_of: impl Fn(u64) -> u64) -> Rank {
    let read = || {
        let [seller, buyer] = at.offset(trade::PARTIES).read::<[u64; 2]>()?;
        // the ware, and behind it the price, hidden by the same word
        let [hidden, price] = at.offset(trade::proposed::WARE).read::<[u64; 2]>()?;
        let amount = |place: usize| at.offset(place).read::<u32>().map(|it| it ^ hidden as u32 & HIDES);
        let buys = seller == 0;
        Some(Rank {
            is_gone: false,
            station: key_of(if buys { buyer } else { seller }),
            buys,
            ware: wares::key_of(Address::new(hidden as usize ^ at.value()))?,
            price: price ^ hidden,
            amounts: [amount(OWN_AMOUNT)?, amount(trade::proposed::AMOUNT)?],
        })
    };
    if at.is_null() { Rank::GONE } else { read().unwrap_or(Rank::GONE) }
}

/// The offer with number `number`.
fn rank_of(number: u64) -> Rank {
    let trades = image::load_global(&order_registry::global::INSTANCE);
    if trades.is_null() {
        return Rank::GONE;
    }
    let find = order_registry::proposed::function::LOOKUP.as_c_fn::<Find>();
    rank(find(trades, number, FIND_TRADE), world_identity::portable_key)
}

/// The node behind `node` in its tree, as X4 goes through it.
fn behind(node: Address) -> Address {
    let next = |node: Address, at: usize| node.offset(at).load_plain::<Address>();
    let mut at = next(node, RIGHT);
    if at.is_null() {
        let mut below = node;
        at = next(node, ABOVE);
        for _ in 0..DEPTH {
            if next(at, LEFT) == below {
                break;
            }
            below = at;
            at = next(at, ABOVE);
        }
        return at;
    }
    for _ in 0..DEPTH {
        let left = next(at, LEFT);
        if left.is_null() {
            break;
        }
        at = left;
    }
    at
}

/// The keys of `tree` in the order X4 listed them in `keys`, each with its value and its rank; false: they are others.
fn look(keys: &[Value], tree: Address, rank_of: impl Fn(u64) -> Rank, entries: &mut [Entry]) -> bool {
    let mut node = tree.offset(FIRST).load_plain::<Address>();
    for (key, entry) in keys.iter().zip(entries) {
        if node == tree || node.offset(KEY).load_plain::<Value>().payload != key.payload {
            return false;
        }
        let need = node.offset(VALUE).load_plain::<Value>();
        // what stands between the type and the payload is what was there before
        *entry = Entry { need: Value { pad: 0, ..need }, rank: rank_of(key.payload), number: key.payload };
        node = behind(node);
    }
    true
}

/// Two offers of equal need: their station, their wares.
type Tie = [u64; 3];

/// Counts the pairs of equal need in `entries`, which it sorts by need and rank: the first that all PCs can part, how
/// many they are, and how many are alike in everything all PCs know.
fn ties(entries: &mut [Entry]) -> (u64, u64, Option<Tie>) {
    entries.sort_unstable_by_key(|entry| (entry.need, entry.rank, entry.number));
    let (mut count, mut even, mut first) = (0, 0, None);
    for pair in entries.windows(2) {
        let [one, next] = [pair[0], pair[1]];
        if one.need != next.need {
            continue;
        }
        if one.rank == next.rank {
            even += 1;
            continue;
        }
        count += 1;
        first = first.or(Some([one.rank.station, one.rank.ware.into(), next.rank.ware.into()]));
    }
    (count, even, first)
}

/// `sum` and behind it the ranks of `entries` as X4 would list them without us: by need, then by number.
fn as_x4_would(sum: u64, entries: &mut [Entry]) -> u64 {
    entries.sort_unstable_by_key(|entry| (entry.need, entry.number));
    entries.iter().fold(sum, |sum, entry| lockstep::mix(sum ^ entry.rank.sum()))
}

/// The list of `length` keys at `begin`.
fn list<'a>(begin: usize, length: usize) -> &'a mut [Value] {
    slice_mut(Address::new(begin).as_c().cast::<Value>(), length)
}

/// The frame thread works on a step.
fn is_in_step() -> bool {
    gate::active() && gate::boot_phase() == 3 && gate::tick() != 0 && gate::on_frame_thread()
}

/// What runs now runs on every PC: no work of a sector with an owner.
fn is_everybodys() -> bool {
    !sector_owner::requested() || !sector_owner::local::is_ones_own()
}

/// In the place of X4's call: offers go into our order, then X4's sort, which leaves equals as they stand.
extern "C" fn sort(begin: usize, end: usize, count: usize, tree: usize) {
    let length = end.saturating_sub(begin) / size_of::<Value>();
    let x4s = || {
        if let Some(x4s) = image::address(SORT).as_c_fn::<Sort>() {
            x4s(begin, end, count, tree);
        }
    };
    if length > 1 && list(begin, length).iter().all(|key| key.kind == OFFER) {
        sort_offers(|| list(begin, length), Address::new(tree), x4s);
    } else {
        objects::sorts(list(begin, length));
        x4s();
    }
}

/// The offers of `tree`, listed at `keys`, in our order, then by `x4s`; in a step they are counted.
fn sort_offers<'a>(keys: impl Fn() -> &'a mut [Value], tree: Address, x4s: impl Fn()) {
    let is_in_step = is_in_step();
    let began = os::now_ns();
    let mut entries = [Entry::NONE; ROOM];
    let known = entries.get_mut(..keys().len()).filter(|_| is_in_step);
    let mut known = known.and_then(|entries| look(keys(), tree, rank_of, entries).then_some(entries));
    if requested() == 1 {
        let keys = keys();
        if let Some(entries) = &mut known {
            entries.sort_unstable_by_key(|entry| (entry.rank, entry.number));
            for (key, entry) in keys.iter_mut().zip(entries.iter()) {
                key.payload = entry.number;
            }
        } else {
            keys.sort_unstable_by_key(|key| (rank_of(key.payload), key.payload));
        }
    }
    let sorts = os::now_ns();
    x4s(); // it moves the keys about: they are read anew behind it
    let sorted = os::now_ns();
    if is_in_step {
        let counts = &COUNTS[usize::from(!is_everybodys())];
        note(counts, keys(), known);
        let took = (sorts - began) + (os::now_ns() - sorted);
        counts.took[0].fetch_add(took, Relaxed);
        counts.took[1].fetch_max(took, Relaxed);
    }
}

/// Counts a list in `c` as the script gets it; `entries` its offers, when it was looked at closely.
fn note(c: &Counts, keys: &[Value], entries: Option<&mut [Entry]>) {
    c.lists.fetch_add(1, Relaxed);
    c.keys.fetch_add(keys.len() as u64, Relaxed);
    c.most.fetch_max(keys.len() as u64, Relaxed);
    let Some(entries) = entries else {
        c.over.fetch_add(1, Relaxed);
        return;
    };
    let rank =
        |number: u64| entries.iter().find(|entry| entry.number == number).map_or(Rank::GONE, |it| it.rank);
    let sum = keys.iter().fold(c.sum.load(Relaxed), |sum, key| lockstep::mix(sum ^ rank(key.payload).sum()));
    c.sum.store(sum, Relaxed);
    let count = |is: fn(&Entry) -> bool| entries.iter().filter(|entry| is(entry)).count() as u64;
    c.gone.fetch_add(count(|entry| entry.rank.is_gone), Relaxed);
    c.nameless.fetch_add(count(|entry| !entry.rank.is_gone && entry.rank.station == 0), Relaxed);
    let (pairs, even, first) = ties(entries);
    c.ties.fetch_add(pairs, Relaxed);
    c.even.fetch_add(even, Relaxed);
    if let Some([station, one, next]) = first {
        c.last.set([gate::tick(), station, one, next]);
    }
    c.x4.store(as_x4_would(c.x4.load(Relaxed), entries), Relaxed);
}

/// The status row's fields. `oo_armed` 1 ours, 2 refused; `oo_on` 1 our order, 0 X4's. Of the lists every PC makes,
/// alike: `oo_lists`, the offers in them (`oo_keys`), the pairs of equal need (`oo_ties`), the offers X4 no longer knew
/// (`oo_gone`), all lists as the scripts got them (`oo_sum`), the last with a tie as step:station:ware:ware
/// (`oo_last`). `oo_x4` is the same lists by the numbers of this PC: unlike with a like `oo_sum` = here two PCs would
/// have parted without us. A PC's own: pairs only the number could part (`oo_even`), offers of a station without a
/// shared key, lists too long, the longest, what a list cost in nanoseconds (mean:longest). Where sectors have owners,
/// the lists of their scripts, which only one PC makes, stand apart (`oo_own`, as lists:pairs of equal
/// need:nanoseconds:longest), and lists of objects are counted, too (`objects::fields`).
pub(crate) fn fields(row: &mut Row<'_>) {
    if requested() == UNSET {
        return;
    }
    let [c, own] = &COUNTS;
    row.uint("oo_armed", ARMED.load(Relaxed)).uint("oo_on", requested());
    for (name, count) in [
        ("oo_lists", &c.lists),
        ("oo_keys", &c.keys),
        ("oo_ties", &c.ties),
        ("oo_gone", &c.gone),
        ("oo_even", &c.even),
        ("oo_nameless", &c.nameless),
        ("oo_over", &c.over),
        ("oo_most", &c.most),
    ] {
        row.u64(name, count.load(Relaxed));
    }
    row.hex64("oo_sum", c.sum.load(Relaxed));
    row.hex64("oo_x4", c.x4.load(Relaxed));
    let took = |of: &Counts| {
        let [all, longest] = [0, 1].map(|at: usize| of.took[at].load(Relaxed));
        [all / of.lists.load(Relaxed).max(1), longest]
    };
    let [mean, longest] = took(c);
    row.u64("oo_ns", mean).append_text(":").append_u64(longest);
    let [step, station, one, next] = c.last.get();
    row.u64("oo_last", step);
    for word in [station, one, next] {
        row.append_text(":");
        row.append_hex64(word);
    }
    if sector_owner::requested() {
        row.u64("oo_own", own.lists.load(Relaxed));
        let [mean, longest] = took(own);
        for count in [own.ties.load(Relaxed), mean, longest] {
            row.append_text(":").append_u64(count);
        }
        objects::fields(row);
    }
}

#[cfg(test)]
mod tests;

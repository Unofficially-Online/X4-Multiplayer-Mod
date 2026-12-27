//! What a search for an offer to trade found, and who was passed over by which test (the COMPANY_ACCOUNTS row).
//!
//! X4's script action that looks for offers (FindTradeOfferAction) hands two lists of filters to one function, at two
//! places, for buying and for selling. Both calls come to `collect` here. For a ship of a player's company the two lists
//! are asked by `search_ask`, which notes each no; everybody else's searches go to X4 as they are. X4 asks the same
//! filters in the same order either way, so nothing in the world changes.
//!
//! A diagnosis, no cure: when it cannot be put in, the row says so and the session goes on.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, gate, image, registry};

use super::c_api::owner_of;
use super::offers_sum::{companies, mix};
use super::search_ask::{self, Answers, OFFERS, STATIONS};
use crate::determinism::creation::world_identity;

/// X4's search through a space: the space, where the offers go, the offers' filters, the stations' filters, and six more
/// that are handed on as they are.
type Collect = extern "C" fn(usize, usize, usize, usize, u64, u64, u64, u64, u64, u64);
/// It.
const COLLECT: u32 = 0x007f_31b0;
/// Its two calls in the script action.
static CALLS: [facts::Site; 2] = [
    facts::Site::new(0x00b8_fd22, &[], None, COLLECT, SiteKind::Call, 0),
    facts::Site::new(0x00b9_0009, &[], None, COLLECT, SiteKind::Call, 0),
];
/// Our jumps' bytes.
const PAGE: usize = 4096;
/// Searches kept, at most.
const KEPT: usize = 32;
/// Offers of one search looked at, at most.
const FOUND: usize = 4096;
/// Room the searches take in the row, at most.
const ROOM: usize = 1600;
/// Room for a search, and for each no in it.
const SEARCH_BYTES: usize = 88;
/// See `SEARCH_BYTES`.
const NO_BYTES: usize = 40;

/// Places in `COUNTS`: the players' own searches, those a row has named, everybody's.
const OWN: usize = 0;
/// See `OWN`.
const NAMED: usize = 1;
/// See `OWN`.
const EVERYBODY: usize = 2;

/// One search.
#[derive(Clone, Copy)]
struct Search {
    /// The step.
    tick: u64,
    /// The trader's key.
    trader: u64,
    /// How many offers it found.
    found: u32,
    /// Over their stations.
    sum: u64,
    /// The stations' tests, the offers' tests.
    told: [Answers; 2],
}

/// 0: not tried in this session; 1: in; 2: X4's code is not what we know, or was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The calls, patched.
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// Their jump (kept across sessions).
static STUBS: [Cell<Option<Stub<PAGE>>>; 2] = [const { Cell::new(None) }; 2];
/// The last searches, number n at `n % KEPT`.
static SEARCHES: Cell<[Option<Search>; KEPT]> = Cell::new([None; KEPT]);
/// How many there were, how many of them a row has named, and everybody's.
static COUNTS: Cell<[u64; 3]> = Cell::new([0; 3]);
/// All searches so far in one number, the same on every PC.
static ALL: Cell<u64> = Cell::new(0);

/// The step runs, on its own thread.
fn in_step() -> bool {
    gate::active() && gate::boot_phase() == 3 && gate::tick() != 0 && gate::on_frame_thread()
}

/// The key of the trader of the search, when that belongs to a player's company.
fn players_trader(offers: usize) -> Option<u64> {
    let runtime = search_ask::trader(offers)?;
    let owner = owner_of(Address::of(registry::find(runtime)?));
    companies().any(|own| own == owner).then(|| world_identity::portable_key(runtime))
}

/// The offers in the list at `out`: how many, and a sum over their stations.
fn found(out: usize) -> (u32, u64) {
    let [first, end] = Address::new(out).read::<[usize; 2]>().unwrap_or([0; 2]);
    let offers = (first..end).step_by(size_of::<usize>()).take(FOUND);
    offers.fold((0, 0), |(count, sum), at| {
        let maker = Address::new(at).read::<Address>().and_then(search_ask::maker);
        (count + 1, u64::wrapping_add(sum, mix(maker.map_or(0, world_identity::portable_key))))
    })
}

impl Search {
    /// All of it in one number.
    fn number(&self) -> u64 {
        let told = self.told.iter().flat_map(|told| &told.said[..told.count]);
        let noes = told.flat_map(|no| [no.class.into(), no.times.into(), no.sum]);
        let (passed, stations) = self.told[OFFERS].passed;
        [self.tick, self.trader, self.found.into(), self.sum, passed.into(), stations]
            .into_iter()
            .chain(noes)
            .fold(0, |all, it| mix(all ^ it))
    }
}

/// In the place of X4's two calls.
extern "C" fn collect(
    space: usize,
    out: usize,
    offers: usize,
    stations: usize,
    a: u64,
    b: u64,
    c: u64,
    d: u64,
    e: u64,
    f: u64,
) {
    let Some(x4s) = image::address(COLLECT).as_c_fn::<Collect>() else { return };
    let trader = if in_step() {
        COUNTS.set_at(EVERYBODY, COUNTS.at(EVERYBODY) + 1);
        players_trader(offers)
    } else {
        None
    };
    let lists = trader.and_then(|_| {
        Some([search_ask::stand_in(STATIONS, stations)?, search_ask::stand_in(OFFERS, offers)?])
    });
    let (Some(trader), Some(lists)) = (trader, lists) else {
        return x4s(space, out, offers, stations, a, b, c, d, e, f);
    };
    let [stations, offers] = lists.each_ref().map(|list| core::ptr::from_ref(list) as usize);
    search_ask::begin();
    x4s(space, out, offers, stations, a, b, c, d, e, f);
    let (count, sum) = found(out);
    let search = Search { tick: gate::tick(), trader, found: count, sum, told: search_ask::told() };
    let all = COUNTS.at(OWN);
    SEARCHES.set_at(all as usize % KEPT, Some(search));
    COUNTS.set_at(OWN, all + 1);
    ALL.set(mix(ALL.get() ^ search.number()));
}

/// X4's call number `n` comes to `collect` through a jump of ours.
fn call(n: usize) -> bool {
    let (site, fact) = (&SITES[n], &CALLS[n]);
    if site.installed() {
        return true;
    }
    site.aim_call(fact, c"offer_search", None);
    let code = Code::of(collect as Collect);
    let stub = STUBS[n].get().or_else(|| Stub::near(fact, code, |start| site.reaches(start)));
    let Some(stub) = stub else { return false };
    STUBS[n].set(Some(stub));
    site.aim_call(fact, c"offer_search", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// X4's two calls as they were; false: one did not go back.
fn put_back() -> bool {
    SITES.iter().fold(true, |back, site| (!site.installed() || site.restore()) && back)
}

/// A step begins (frame thread).
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 => {
            COUNTS.set([0; 3]);
            ALL.set(0);
            let taken = call(0) && call(1);
            if !taken {
                let _ = put_back();
            }
            ARMED.store(if taken { 1 } else { 2 }, Relaxed);
        }
        1 if !SITES.iter().all(Site::owned) => ARMED.store(2, Relaxed),
        _ => {}
    }
}

/// At the gate's stop.
pub(crate) fn restore() -> bool {
    ARMED.swap(0, Relaxed) == 0 || put_back()
}

/// One search as text.
fn write(row: &mut Row<'_>, search: &Search) {
    row.append_u64(search.tick).append_text(":").append_hex_u64(search.trader);
    row.append_text(":").append_uint(search.found).append_text(":").append_hex64(search.sum);
    let (passed, stations) = search.told[OFFERS].passed;
    row.append_text(":").append_uint(passed).append_text(":").append_hex64(stations);
    for (told, sign) in search.told.iter().zip(["/", "+"]) {
        for no in &told.said[..told.count] {
            row.append_text(sign).append_hex(no.class).append_text(":").append_uint(no.times);
            row.append_text(":").append_hex64(no.sum);
        }
    }
    row.append_text(";");
}

/// The row's fields: `search=` 1 in, 2 not : searches of the players' own traders so far : everybody's : the
/// own ones in one number;
/// `searches=` those since the last row, the newest first, as many as there is room for: step:trader:offers found:their
/// stations:offers our list let pass:their stations (more than found: X4's own last tests said no), then for each filter
/// that said no `/` (to a station) or `+` (to an offer) class:how often:stations. The same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    let [all, named, everybody] = COUNTS.get();
    row.key("search").append_uint(ARMED.load(Relaxed)).append_text(":").append_u64(all);
    row.append_text(":").append_u64(everybody).append_text(":").append_hex64(ALL.get());
    row.key("searches");
    let mut room = ROOM;
    for n in (named..all).rev().take(KEPT) {
        let Some(search) = SEARCHES.at(n as usize % KEPT) else { break };
        let bytes = SEARCH_BYTES + NO_BYTES * search.told.iter().map(|told| told.count).sum::<usize>();
        if bytes > room || !row.has_room(bytes) {
            break;
        }
        room -= bytes;
        write(row, &search);
    }
    COUNTS.set_at(NAMED, all);
}

//! Company vision (own companies): each company sees by its own assets. A player company's asset is a radar source
//! (X4's source test at the owner update, through our call); after a source's radar update its contacts get the
//! company's "seen at tick" stamp (radar thread; the same contents on every PC); an object entering live view is
//! known to the companies that see it (SIMULATION-AFFECTING: the main thread's event pass); the live-view test
//! answers by the local company's stamps only on the UI thread inside a presentation frame, outside any simulation
//! scope (presentation only); there X4's snapshot of a station counts, too, only when that company knows the station
//! (`pictured`). Coop: no asset of a pool faction, no stamp of a company 2+, X4's answers.
//! Neither table is in a save: a player who joins gets them by `vision_even`.
use x4::c::Opaque;
use x4::data::{class_id, component, faction, object};
use x4::lockstep::mix;
use x4::{Address, AtomicI64, AtomicU8, AtomicU32, AtomicU64, Cell, Ordering};

use super::answers_resolve::{pool_faction, true_player};
use super::c_api;
use super::state::STATE;
use super::tree_read::word;
use super::types::*;
use crate::perf::v3_faction_picture::{Asked, asked};

/// The objects some company's source saw: runtime IDs, 0 an empty place (radar threads write).
static SEEN_IDS: [AtomicU64; SEEN_SLOTS] = [const { AtomicU64::new(0) }; SEEN_SLOTS];
/// Per seen object and company: the tick it was last seen plus one, 0 never.
static SEEN_TICKS: [AtomicU32; SEEN_SLOTS * COMPANIES] =
    [const { AtomicU32::new(0) }; SEEN_SLOTS * COMPANIES];
/// Per seen object a bit for each company that takes it for a new one when it sees it next (`look_anew`).
static SEEN_ANEW: [AtomicU8; SEEN_SLOTS] = [const { AtomicU8::new(0) }; SEEN_SLOTS];
/// Per seen object a bit for each company from 2 on that had it in sight when it was asked last (`out_of_sight`).
static SEEN_HELD: [AtomicU8; SEEN_SLOTS] = [const { AtomicU8::new(0) }; SEEN_SLOTS];
/// The assets that are a company's radar source: runtime IDs, 0 an empty place (the owner update writes).
static SOURCE_IDS: [AtomicU64; SOURCE_SLOTS] = [const { AtomicU64::new(0) }; SOURCE_SLOTS];
/// The company of each source, 0 none (no longer a source).
static SOURCE_COMPANY: [AtomicU8; SOURCE_SLOTS] = [const { AtomicU8::new(0) }; SOURCE_SLOTS];
/// Through this step no owner update notes a source (a join: `vision_even`); 0: each does.
static HELD_TO: AtomicU64 = AtomicU64::new(0);
/// How many it would have noted in that time, and the first one's runtime ID.
static HELD: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Company k's faction as its assets' owner update met it (k - 1; company 1 is the simulation's player faction).
static COMPANY_FACTION: [AtomicU64; COMPANIES] = [const { AtomicU64::new(0) }; COMPANIES];
/// Source registrations per company (k - 1; interlocked; the status row).
pub static SOURCES: [AtomicI64; COMPANIES] = [const { AtomicI64::new(0) }; COMPANIES];
/// Objects first seen per company (k - 1; interlocked; the status row).
pub static SEEN: [AtomicI64; COMPANIES] = [const { AtomicI64::new(0) }; COMPANIES];
/// Live-view discoveries credited per company (k - 1; interlocked; the status row).
pub static CREDITED: [AtomicI64; COMPANIES] = [const { AtomicI64::new(0) }; COMPANIES];
/// Owner updates that made an asset known to its own company, per company (k - 1; interlocked; the status row).
pub static OWN_KNOWN: [AtomicI64; COMPANIES] = [const { AtomicI64::new(0) }; COMPANIES];
/// Capacity of the pending first-seen `SetKnown` batch drained on the main thread each step: a join tells all that every
/// company sees at once.
const PENDING_MAX: usize = 1 << 14;
/// Runtime IDs of objects first seen by some company's radar, awaiting main-thread `SetKnown`.
static PENDING_IDS: [AtomicU64; PENDING_MAX] = [const { AtomicU64::new(0) }; PENDING_MAX];
/// Company index (1..=COMPANIES) paired with each entry in `PENDING_IDS`.
static PENDING_COMPANIES: [AtomicU8; PENDING_MAX] = [const { AtomicU8::new(0) }; PENDING_MAX];
/// Number of populated slots in `PENDING_IDS` / `PENDING_COMPANIES`.
static PENDING_LEN: AtomicU32 = AtomicU32::new(0);
/// Main-thread sort buffer used by `drain_known` to process pending `(id, company)` pairs in deterministic order.
static DRAIN_SCRATCH: Cell<[(u64, u8); PENDING_MAX]> = Cell::new([(0, 0); PENDING_MAX]);

/// Company vision is installed and on (fpres_vision_all; view points ask it).
pub fn on() -> bool {
    STATE.vision_on.is_set() && STATE.armed.is_set() && STATE.discover_on.is_set()
}

/// A component's runtime ID, 0 unreadable.
fn runtime_id(object: Opaque) -> u64 {
    Address::new(object.value()).offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0)
}

/// The place of `id` in `ids` (Fibonacci hashing, linear probing), inserted when `insert`; None absent or full.
fn place(ids: &[AtomicU64], id: u64, insert: bool) -> Option<usize> {
    let mask = ids.len() - 1;
    let shift = 64 - ids.len().trailing_zeros();
    let mut i = (id.wrapping_mul(HASH_MUL) >> shift) as usize & mask;
    for _ in 0..PROBE_LIMIT {
        let here = ids[i].load(Ordering::Acquire);
        if here == id {
            return Some(i);
        }
        if here == 0 {
            if !insert {
                return None;
            }
            match ids[i].compare_exchange(0, id, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => return Some(i),
                Err(other) if other == id => return Some(i),
                Err(_) => {}
            }
        }
        i = (i + 1) & mask;
    }
    if insert {
        STATE.vision_full.fetch_add(1, Ordering::SeqCst);
    }
    None
}

/// The number after x4lan_player in a pool faction's id, 0 none.
fn pool_number(owner: Address) -> usize {
    let size = usize::try_from(word(owner.offset(faction::proposed::NAME_SIZE))).unwrap_or(0);
    let mut k = 0usize;
    for i in POOL_PREFIX.len()..size.min(SHORT_TEXT as usize) {
        let b = owner.offset(faction::proposed::ID + i).load_plain::<u8>();
        if !b.is_ascii_digit() {
            return 0;
        }
        k = k * 10 + usize::from(b - b'0');
    }
    k
}

/// The company of an owner faction: 1 the simulation's player faction, k x4lan_player<k>, 0 none. Inside the
/// scope the open slot's own faction carries the id "player" (the exchange swapped the ids): that slot's.
pub fn company_of(owner: Address) -> usize {
    if owner.is_null() {
        return 0;
    }
    if owner.value() == true_player().value() {
        return 1;
    }
    if c_api::open() != 0 && owner.value() == STATE.own.get().value() {
        let k = STATE.slot_last.get() as usize;
        return if (2..=COMPANIES).contains(&k) { k } else { 0 };
    }
    if !pool_faction(owner) {
        return 0;
    }
    let k = pool_number(owner);
    if (2..=COMPANIES).contains(&k) { k } else { 0 }
}

/// The tick now as a stamp (plus one; never 0).
fn stamp_now() -> u32 {
    (c_api::tick() as u32).wrapping_add(1).max(1)
}

/// Company `company` saw the object at place `j` within the last FRESH_SECONDS.
fn fresh(j: usize, company: usize) -> bool {
    fresh_at(j, company, stamp_now(), c_api::tick_hz())
}

/// The same at the stamp `now`, with `hz` steps a second.
fn fresh_at(j: usize, company: usize, now: u32, hz: u32) -> bool {
    let t = SEEN_TICKS[j * COMPANIES + company - 1].load(Ordering::Acquire);
    t != 0 && now.wrapping_sub(t) <= FRESH_SECONDS * hz.max(1)
}

/// X4's source test at the owner update, through our call: X4's answer, or with company vision on a player
/// company's asset; the asset's company kept for its radar's stamps (fpres_source; SIMULATION-AFFECTING).
pub fn source(object: Opaque) -> u8 {
    let x4 = c_api::source_call(object);
    if !on() || object.is_null() {
        return x4;
    }
    let last = HELD_TO.load(Ordering::Acquire);
    let is_held = last != 0 && c_api::tick() <= last;
    let note = if is_held { count_source } else { note_source };
    let company = note(object, runtime_id(object), x4);
    if company > 1 && STATE.own_known.is_set() {
        own_known(object, company);
    }
    x4 | u8::from(company > 1)
}

/// Company `company`'s asset known to its own company at its owner update (SIMULATION-AFFECTING). X4 does that right
/// behind the source test, but for the player faction alone (the object, its zone, sector and cluster): a ship that
/// player 2..N's company bought or was given had no name on his pages ("Unknown Ship") until some radar saw it.
fn own_known(object: Opaque, company: usize) {
    let owner = c_api::owner_of(object);
    let at = Address::new(object.value());
    if let Some(test) = STATE.set_known_test.get() {
        c_api::set_known_by_test(test, at, owner);
    } else {
        c_api::set_known(Address::new(at.load_plain::<usize>()), at, owner);
    }
    OWN_KNOWN[company - 1].fetch_add(1, Ordering::SeqCst);
    super::discover_apply::discover(object);
}

/// The company `object` (its runtime ID `id`) is a radar source of, 0 none: counted, not noted (`hold_to`).
fn count_source(object: Opaque, id: u64, x4: u8) -> usize {
    let company = company_from(c_api::owner_of(object), x4);
    if company != 0 && HELD[0].fetch_add(1, Ordering::AcqRel) == 0 {
        HELD[1].store(id, Ordering::Release);
    }
    company
}

/// No owner update notes a source from now on through step `last`; 0: each does.
pub(super) fn hold_to(last: u64) {
    HELD.iter().for_each(|own| own.store(0, Ordering::Release));
    HELD_TO.store(last, Ordering::Release);
}

/// The last step without, how many sources were not noted, and the first one's runtime ID.
pub(super) fn held() -> [u64; 3] {
    [&HELD_TO, &HELD[0], &HELD[1]].map(|own| own.load(Ordering::Acquire))
}

/// The company whose radar source something of `owner`'s is, 0 none. `x4`: X4's source test.
fn company_from(owner: Address, x4: u8) -> usize {
    let company = company_of(owner);
    if company == 0 && x4 != 0 { 1 } else { company }
}

/// The company `object` (its runtime ID `id`) is a radar source of from now on, noted; 0 none. `x4`: X4's source test.
fn note_source(object: Opaque, id: u64, x4: u8) -> usize {
    let owner = c_api::owner_of(object);
    let company = company_from(owner, x4);
    if company > 1 {
        COMPANY_FACTION[company - 1].store(owner.value() as u64, Ordering::Release);
    }
    if id != 0
        && let Some(s) = place(&SOURCE_IDS, id, company != 0)
    {
        SOURCE_COMPANY[s].store(u8::try_from(company).unwrap_or(0), Ordering::Release);
        if company != 0 {
            SOURCES[company - 1].fetch_add(1, Ordering::SeqCst);
        }
    }
    company
}

/// The object of runtime ID `id` has a radar, as X4 has it now: noted as at its owner update; true: a company's.
pub(super) fn tell_source(id: u64) -> bool {
    let object = Opaque::of_value(c_api::component_by_id(id).value());
    !object.is_null() && note_source(object, id, c_api::source_call(object)) != 0
}

/// X4's owner test in Zone and Sector slot 129 (an object entered), X4's answer kept; a company 2..N asset makes its
/// zone, sector and cluster known to its own company, as X4 does for player 1 (fpres_space; SIMULATION-AFFECTING).
pub fn space(object: Opaque) -> u8 {
    let x4 = c_api::source_call(object);
    if x4 == 0 && on() && !object.is_null() {
        super::discover_apply::discover(object);
    }
    x4
}

/// Queue a first-seen `(id, company)` pair for deterministic main-thread `SetKnown` draining.
fn enqueue_known(id: u64, company: u8) {
    let mut cur = PENDING_LEN.load(Ordering::Acquire);
    loop {
        let idx = cur as usize;
        if idx >= PENDING_MAX {
            STATE.known_full.fetch_add(1, Ordering::SeqCst);
            return;
        }
        match PENDING_LEN.compare_exchange_weak(cur, cur + 1, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => {
                PENDING_IDS[idx].store(id, Ordering::Relaxed);
                PENDING_COMPANIES[idx].store(company, Ordering::Release);
                return;
            }
            Err(next) => cur = next,
        }
    }
}

/// Faction address for `company` (1 = `player`, 2..=COMPANIES = recorded pool faction); NULL when absent.
fn company_faction(company: usize, player: Address) -> Address {
    if company == 1 {
        player
    } else if (2..=COMPANIES).contains(&company) {
        Address::new(COMPANY_FACTION[company - 1].load(Ordering::Acquire) as usize)
    } else {
        Address::NULL
    }
}

/// Record `contacts` as seen at stamp `now` by `observer`'s company, queueing first-seen `(id, company)` pairs
/// for deterministic main-thread `SetKnown` draining.
pub(super) fn stamp_at(observer: u64, contacts: Address, count: usize, now: u32) {
    if !on() || observer == 0 || contacts.is_null() {
        return;
    }
    let Some(s) = place(&SOURCE_IDS, observer, false) else {
        return;
    };
    let company = usize::from(SOURCE_COMPANY[s].load(Ordering::Acquire));
    if company == 0 || company > COMPANIES {
        return;
    }
    for i in 0..count {
        let id = contacts.offset(i * 8).load_plain::<u64>();
        if id == 0 {
            continue;
        }
        let Some(j) = place(&SEEN_IDS, id, true) else {
            continue;
        };
        let is_first = SEEN_TICKS[j * COMPANIES + company - 1].swap(now, Ordering::AcqRel) == 0;
        let bit = held_bit(company);
        if SEEN_HELD[j].load(Ordering::Acquire) & bit != bit {
            SEEN_HELD[j].fetch_or(bit, Ordering::AcqRel);
        }
        if is_first {
            SEEN[company - 1].fetch_add(1, Ordering::SeqCst);
        }
        if is_anew(j, company) || is_first {
            enqueue_known(id, company as u8);
        }
    }
}

/// The bit of `company` in `SEEN_HELD`; 0 for company 1, whose things out of sight are X4's own affair.
fn held_bit(company: usize) -> u8 {
    if company > 1 { 1u8 << (company - 1) } else { 0 }
}

/// What has left the sight of a company from 2 on since this was asked last: `left` gets its runtime ID and the company, in no
/// order. No radar of theirs has reported it for `FRESH_SECONDS`.
pub fn out_of_sight(left: impl FnMut(u64, u32)) {
    out_of_sight_at(stamp_now(), c_api::tick_hz(), left);
}

/// The same at the stamp `now`, with `hz` steps a second.
fn out_of_sight_at(now: u32, hz: u32, mut left: impl FnMut(u64, u32)) {
    for (j, held) in SEEN_HELD.iter().enumerate() {
        let held_now = held.load(Ordering::Acquire);
        if held_now == 0 {
            continue;
        }
        for company in 2..=COMPANIES {
            let bit = held_bit(company);
            if held_now & bit != 0 && !fresh_at(j, company, now, hz) {
                held.fetch_and(!bit, Ordering::AcqRel);
                left(SEEN_IDS[j].load(Ordering::Acquire), company as u32);
            }
        }
    }
}

/// Company `company` sees the object at place `j` for the first time since `look_anew`.
fn is_anew(j: usize, company: usize) -> bool {
    let bit = 1u8 << (company - 1);
    SEEN_ANEW[j].load(Ordering::Acquire) & bit != 0
        && SEEN_ANEW[j].fetch_and(!bit, Ordering::AcqRel) & bit != 0
}

/// Whoever sees the object `id` next sees it for the first time: it becomes known to them again, which changes nothing
/// where it is. Every PC in the same step, for what lay in a sector only one of them worked out (perf/sector_owner/known).
pub fn look_anew_at(id: u64) {
    if let Some(j) = place(&SEEN_IDS, id, false) {
        SEEN_ANEW[j].store(u8::MAX, Ordering::Release);
    }
}

/// The same for all seen objects that `is_one` names by their runtime IDs.
pub fn look_anew(is_one: impl Fn(u64) -> bool) {
    for (seen, anew) in SEEN_IDS.iter().zip(&SEEN_ANEW) {
        let id = seen.load(Ordering::Acquire);
        if id != 0 && is_one(id) {
            anew.store(u8::MAX, Ordering::Release);
        }
    }
}

/// After a source's radar update: each of its contacts seen now by the source's company (fpres_vision_stamp;
/// gravidar's unit apply, radar thread).
pub fn stamp(observer: u64, contacts: Address, count: usize) {
    if !on() || observer == 0 || contacts.is_null() {
        return;
    }
    stamp_at(observer, contacts, count, stamp_now());
}

/// Drain all pending first-seen `(id, company)` pairs on the main thread in deterministic sorted `(id, company)`
/// order and call `SetKnown(at, faction, 1)` for each live component (SIMULATION-AFFECTING: main thread when
/// gravidar is idle). In coop (`!own_companies()`), discards pending entries without altering X4's behavior.
fn drain_known_with(player: Address) {
    let count = PENDING_LEN.swap(0, Ordering::AcqRel) as usize;
    if count == 0 {
        return;
    }
    let n = count.min(PENDING_MAX);
    if !on() || !own_companies() {
        for i in 0..n {
            PENDING_COMPANIES[i].store(0, Ordering::Relaxed);
            PENDING_IDS[i].store(0, Ordering::Relaxed);
        }
        return;
    }
    DRAIN_SCRATCH.with_mut(|batch| {
        let mut len = 0usize;
        for i in 0..n {
            let company = PENDING_COMPANIES[i].swap(0, Ordering::Acquire);
            let id = PENDING_IDS[i].swap(0, Ordering::Relaxed);
            if id != 0 && (1..=COMPANIES).contains(&(company as usize)) {
                batch[len] = (id, company);
                len += 1;
            }
        }
        if len == 0 {
            return;
        }
        batch[..len].sort_unstable();
        for &(id, company) in &batch[..len] {
            let c = usize::from(company);
            let faction = company_faction(c, player);
            if faction.is_null() {
                continue;
            }
            let at = c_api::component_by_id(id);
            if at.is_null() {
                continue;
            }
            c_api::set_known_flag(at, faction, 1);
            CREDITED[c - 1].fetch_add(1, Ordering::SeqCst);
        }
    });
}

/// Main-thread drain of first-seen radar contacts awaiting `SetKnown` (called from `scope_apply::tick`).
pub fn drain_known() {
    if PENDING_LEN.load(Ordering::Acquire) == 0 {
        return;
    }
    let player = Address::new(true_player().value());
    drain_known_with(player);
}

/// Deterministic bitmask of companies (`1 << company`, `1..=COMPANIES`) that have a live radar source in
/// `object`'s sector (or cluster for an object above sectors), using `spaces` to resolve each object's
/// `(sector, cluster)`. Reads only simulation tables (`SOURCE_IDS` / `SOURCE_COMPANY`), never the UI-thread
/// `COVER_*` cache.
fn covered_sim_mask_with(object: Address, spaces: impl Fn(Address) -> (Address, Address)) -> u32 {
    let (sector, cluster) = spaces(object);
    let space = if sector.is_null() { cluster } else { sector };
    if space.is_null() {
        return 0;
    }
    let mut active = 1u32 << 1;
    for company in 2..=COMPANIES {
        if COMPANY_FACTION[company - 1].load(Ordering::Acquire) != 0 {
            active |= 1u32 << company;
        }
    }
    let mut mask = 0u32;
    for s in 0..SOURCE_SLOTS {
        let id = SOURCE_IDS[s].load(Ordering::Acquire);
        if id == 0 {
            continue;
        }
        let company = usize::from(SOURCE_COMPANY[s].load(Ordering::Acquire));
        if company == 0 || company > COMPANIES {
            continue;
        }
        let bit = 1u32 << company;
        if (mask & bit) != 0 {
            continue;
        }
        let asset = c_api::component_by_id(id);
        if asset.is_null() {
            continue;
        }
        let (asset_sector, asset_cluster) = spaces(asset);
        if (!asset_sector.is_null() && asset_sector == space)
            || (!asset_cluster.is_null() && asset_cluster == space)
        {
            mask |= bit;
            if mask == active {
                break;
            }
        }
    }
    mask
}

/// Credit `SetKnown` to every company covering `at` via deterministic `SOURCE_IDS` / `SOURCE_COMPANY`
/// (fallback for passive satellites/nav beacons without `ActiveGravidarUnit`); returns true if any company was
/// credited.
fn credit_covered_sim_with(
    at: Address,
    player: Address,
    flag: u8,
    spaces: impl Fn(Address) -> (Address, Address),
) -> bool {
    let mask = covered_sim_mask_with(at, spaces);
    if mask == 0 {
        return false;
    }
    let mut any = false;
    for company in 1..=COMPANIES {
        if (mask & (1u32 << company)) != 0 {
            let to = company_faction(company, player);
            if !to.is_null() {
                c_api::set_known_flag(at, to, flag);
                CREDITED[company - 1].fetch_add(1, Ordering::SeqCst);
                any = true;
            }
        }
    }
    any
}

/// Credit `SetKnown` using X4's live `spaces_of` walk over `SOURCE_IDS` / `SOURCE_COMPANY`.
fn credit_covered_sim(at: Address, player: Address, flag: u8) -> bool {
    credit_covered_sim_with(at, player, flag, spaces_of)
}

/// X4's SetKnown at the live-view entry: with company vision, known to each company seeing it now ("player"
/// only for company 1), falling back to deterministic sector/cluster source coverage for passive satellites and
/// nav beacons; else X4's call (fpres_credit; SIMULATION-AFFECTING: main thread's event pass).
pub fn credit(object: Opaque, faction_at: Opaque, flag: u8) {
    let at = Address::new(object.value());
    let player = true_player();
    if on() && !at.is_null() && !player.is_null() && faction_at.value() == player.value() {
        let player_addr = Address::new(player.value());
        let mut any = false;
        if let Some(j) = place(&SEEN_IDS, runtime_id(object), false) {
            for company in 1..=COMPANIES {
                let to = company_faction(company, player_addr);
                if !to.is_null() && fresh(j, company) {
                    c_api::set_known_flag(at, to, flag);
                    CREDITED[company - 1].fetch_add(1, Ordering::SeqCst);
                    any = true;
                }
            }
        }
        if !any && own_companies() {
            any = credit_covered_sim(at, player_addr, flag);
        }
        if any {
            return;
        }
        if own_companies() {
            // own companies: a find no company's radar sees or covers is nobody's (never player 1's alone)
            STATE.credited_nobody.fetch_add(1, Ordering::SeqCst);
            return;
        }
    }
    c_api::set_known_flag(at, Address::new(faction_at.value()), flag);
}

/// Own companies: some company 2..N asset has met the owner update (coop: none).
fn own_companies() -> bool {
    COMPANY_FACTION.iter().any(|f| f.load(Ordering::Acquire) != 0)
}

/// The sector and cluster `object` is in or is (NULL each when none), walking up from the object itself.
fn spaces_of(object: Address) -> (Address, Address) {
    let (mut sector, mut a) = (Address::NULL, object);
    for _ in 0..DISCOVER_DEPTH {
        let Some(vtable) = a.read::<usize>().filter(|&v| v != 0).map(Address::new) else {
            break;
        };
        if sector.is_null() && c_api::is_class(vtable, a, component::CLASS_SECTOR) != 0 {
            sector = a;
        } else if c_api::is_class(vtable, a, class_id::proposed::CLUSTER) != 0 {
            return (sector, a);
        }
        match a.offset(component::PARENT.offset).read::<u64>() {
            Some(next) if next != 0 => a = Address::new(next as usize),
            _ => break,
        }
    }
    (sector, Address::NULL)
}

/// The live test's cache (UI thread): the company and tick it holds, the sectors and clusters its sources are in.
static COVER_KEY: AtomicU64 = AtomicU64::new(0);
/// How many entries of `COVER_SPACES` the cache holds.
static COVER_COUNT: AtomicU32 = AtomicU32::new(0);
/// The cached sectors and clusters (addresses) where the company's sources are.
static COVER_SPACES: [AtomicU64; COVER_MAX] = [const { AtomicU64::new(0) }; COVER_MAX];
/// The ship the asking player is in (UI thread): the company and tick it holds for, and its address, 0 none.
static ABOARD: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// The spaces where `company` has a live radar source now: rebuilt once per tick (each source by X4's own lookup
/// of its runtime ID, so a destroyed asset counts nowhere).
fn cover(company: usize) -> usize {
    let key = (u64::from(stamp_now()) << 8) | company as u64;
    if COVER_KEY.load(Ordering::Relaxed) == key {
        return COVER_COUNT.load(Ordering::Relaxed) as usize;
    }
    let mut n = 0usize;
    let mut add = |space: Address| {
        let v = space.value() as u64;
        if v != 0 && n < COVER_MAX && !COVER_SPACES[..n].iter().any(|s| s.load(Ordering::Relaxed) == v) {
            COVER_SPACES[n].store(v, Ordering::Relaxed);
            n += 1;
        }
    };
    for s in 0..SOURCE_SLOTS {
        let id = SOURCE_IDS[s].load(Ordering::Acquire);
        if id == 0 || usize::from(SOURCE_COMPANY[s].load(Ordering::Acquire)) != company {
            continue;
        }
        let asset = c_api::component_by_id(id);
        if asset.is_null() {
            continue;
        }
        let (sector, cluster) = spaces_of(asset);
        add(sector);
        add(cluster);
    }
    COVER_COUNT.store(n as u32, Ordering::Relaxed);
    COVER_KEY.store(key, Ordering::Relaxed);
    n
}

/// A radar of `company` reached `object`, or what it is part of (a station, a carrier), within the last FRESH_SECONDS.
/// None: no stamp can say it (a sector, a cluster, what is in no sector; or the table was full once).
fn reached(company: usize, object: Address) -> Option<bool> {
    // Each radar of X4's with a range lists what it reaches at each of its updates, and `stamp_at` keeps that.
    let mut a = object;
    for _ in 0..DISCOVER_DEPTH {
        let vtable = a.read::<usize>().filter(|&v| v != 0).map(Address::new)?;
        if c_api::is_class(vtable, a, component::CLASS_SECTOR) != 0
            || c_api::is_class(vtable, a, class_id::proposed::CLUSTER) != 0
        {
            let stamps_tell = a != object && STATE.vision_full.load(Ordering::Relaxed) == 0;
            return stamps_tell.then_some(false);
        }
        let id = runtime_id(Opaque::of_value(a.value()));
        if place(&SEEN_IDS, id, false).is_some_and(|j| fresh(j, company)) {
            return Some(true);
        }
        let next = a.offset(component::PARENT.offset).read::<u64>().filter(|&next| next != 0)?;
        a = Address::new(next as usize);
    }
    None
}

/// The player who asks for `company`'s frame, NULL none (or not to be read).
fn asking_player(company: usize) -> Address {
    #[cfg(not(test))]
    {
        c_api::slot_player(company as u32)
    }
    #[cfg(test)]
    {
        let _ = company;
        Address::NULL
    }
}

/// The ship the player of `company`'s frame is in, 0 none (UI thread): looked up once a tick.
fn ship_around(company: usize) -> u64 {
    let key = (u64::from(stamp_now()) << 8) | company as u64;
    if ABOARD[0].load(Ordering::Relaxed) == key {
        return ABOARD[1].load(Ordering::Relaxed);
    }
    let (mut ship, mut a) = (0, asking_player(company));
    for _ in 0..DISCOVER_DEPTH {
        let Some(vtable) = a.read::<usize>().filter(|&v| v != 0).map(Address::new) else {
            break;
        };
        if c_api::is_class(vtable, a, component::proposed::CLASS_OCCUPIABLE_SHIP) != 0 {
            ship = a.value() as u64;
            break;
        }
        a = Address::new(a.offset(component::PARENT.offset).read::<u64>().unwrap_or(0) as usize);
    }
    ABOARD[1].store(ship, Ordering::Relaxed);
    ABOARD[0].store(key, Ordering::Relaxed);
    ship
}

/// The object with runtime ID `id` is itself a radar source of `company` (its own, or one X4 lends its player).
fn is_source_of(company: usize, id: u64) -> bool {
    let company_at = |s: usize| usize::from(SOURCE_COMPANY[s].load(Ordering::Acquire));
    place(&SOURCE_IDS, id, false).is_some_and(|s| company_at(s) == company)
}

/// A source of `company` is in the object's sector (an object above the sectors: its cluster; above that: any).
/// Asked for what `reached` can not tell.
fn covered(company: usize, object: Opaque) -> bool {
    let n = cover(company);
    let (sector, cluster) = spaces_of(Address::new(object.value()));
    let space = if sector.is_null() { cluster } else { sector };
    if space.is_null() {
        return n != 0;
    }
    COVER_SPACES[..n].iter().any(|s| s.load(Ordering::Relaxed) == space.value() as u64)
}

/// True when any canonical/non-presentation scope is active or off the UI thread, so `fpres_live` must fall
/// through to X4's shared live view rather than filtering per local company.
fn view_blocked_by_scope() -> bool {
    #[cfg(not(test))]
    {
        c_api::sim_slot() != 0
            || c_api::probe_frame() != 0
            || c_api::replaying() != 0
            || c_api::trade_scope_open() != 0
            || c_api::mission_faction_open() != 0
            || c_api::faction_view_open() != 0
            || c_api::stock_scope_slot() != 0
            || x4::os::thread_id() != c_api::ui_thread()
    }
    #[cfg(test)]
    {
        tests::test_view_blocked_by_scope()
    }
}

/// The local company of a presentation frame: its slot, 0 none (outside a frame, off the UI thread, in a
/// simulation/probe/replay/faction/stock scope, or not own companies).
fn view_company() -> usize {
    let slot = STATE.view_slot.get() as usize;
    if slot == 0 || slot > COMPANIES || view_blocked_by_scope() {
        return 0;
    }
    let own = if slot == 1 {
        own_companies()
    } else {
        // An open scope is the slot's own faction in place (ids swapped); else ask the slot's faction's id.
        c_api::open() != 0 || pool_faction(c_api::slot_faction(slot as u32))
    };
    if own { slot } else { 0 }
}

/// The live-view test (fpres_live; presentation only): own companies' frames: live = the local company's
/// assets, what its sources reached now, and what X4 sees that is part of such a thing; elsewhere X4's shared answer.
pub fn live(object: Opaque) -> u8 {
    asked(Asked::Live);
    let company = if on() && !object.is_null() { view_company() } else { 0 };
    if company == 0 {
        STATE.view_shared.fetch_add(1, Ordering::SeqCst);
        return c_api::live_call(object);
    }
    STATE.view_company.fetch_add(1, Ordering::SeqCst);
    if company_of(c_api::owner_of(object)) == company {
        return 1;
    }
    // X4's own three without a radar: the player's things (above), the ship the player is in, a radar lent to it.
    let id = runtime_id(object);
    let is_reached = place(&SEEN_IDS, id, false).is_some_and(|j| fresh(j, company));
    if is_reached || object.value() as u64 == ship_around(company) {
        return 1;
    }
    if c_api::live_call(object) == 0 {
        return 0;
    }
    // X4's shared answer is every company's: what no radar of ours reaches is another company's sight, also in a
    // sector where something of ours is.
    // A radar never lists itself.
    let is_ours = is_source_of(company, id)
        || reached(company, Address::new(object.value())).unwrap_or_else(|| covered(company, object));
    STATE.view_other.fetch_add(i64::from(!is_ours), Ordering::SeqCst);
    u8::from(is_ours)
}

/// X4's player faction now, NULL unknown.
fn company_now() -> Address {
    #[cfg(not(test))]
    {
        super::player_faction()
    }
    #[cfg(test)]
    {
        tests::test_company_now()
    }
}

/// A frame of this PC's player in which X4's player faction is their own company, on this thread too: player 1's is that
/// outside every scope, a later player's while their scope is open. Names are built for that company then.
fn is_own_view() -> bool {
    let company = view_company();
    company == 1 || (company != 0 && c_api::open() != 0)
}

/// X4's player faction knows `thing`: the question by which X4 builds its name, or "Unknown Station".
fn is_named(thing: Address) -> bool {
    asked(Asked::Known);
    let set = Opaque::of_value(thing.offset(object::proposed::KNOWN_TO).value());
    let company = company_now();
    company.is_null()
        || c_api::known_call(c_api::known_original(), set, Opaque::of_value(company.value())) != 0
}

/// X4's "has a snapshot" of a station (fpres_pictured; presentation only): in a company's own view one counts only when
/// that company knows the station; elsewhere, X4's own work above all, X4's answer.
pub fn pictured(station: Opaque) -> u8 {
    // X4's map draws a station with a snapshot before it asks for the live view. X4 keeps one for everybody, made as the
    // station leaves the sight of any company's radar; to a player alone it is always of a station they know.
    let x4 = c_api::pictured_call(station);
    if x4 == 0 || !on() || !is_own_view() || is_named(Address::new(station.value())) {
        return x4;
    }
    STATE.view_unnamed.fetch_add(1, Ordering::SeqCst);
    if STATE.pictures.get() == PICTURES_COUNTED { x4 } else { 0 }
}

/// With company vision on, the "either" rule of "known to" is off: explored spaces stay per company so
/// sectors do not leak onto another company's map; when company vision is off, shared knowledge stays on.
pub fn either_allowed(_set: Opaque) -> bool {
    !on()
}

/// Counter `company` (1..COMPANIES) of a per-company table, 0 outside (the C tests).
pub fn counter(table: &[AtomicI64; COMPANIES], company: u32) -> i64 {
    let k = company as usize;
    if (1..=COMPANIES).contains(&k) { table[k - 1].load(Ordering::SeqCst) } else { 0 }
}

/// One number for both tables, in whatever order they were filled: which asset is whose source, and when each company
/// last saw what (alike on every PC).
pub(super) fn sum() -> u64 {
    let sources = SOURCE_IDS.iter().zip(&SOURCE_COMPANY).filter_map(|(id, company)| {
        let (id, company) = (id.load(Ordering::Acquire), company.load(Ordering::Acquire));
        (id != 0 && company != 0).then(|| mix(id ^ (u64::from(company) << 56)))
    });
    let seen = SEEN_IDS.iter().zip(SEEN_TICKS.chunks_exact(COMPANIES)).filter_map(|(id, ticks)| {
        let id = id.load(Ordering::Acquire);
        let of = |sum: u64, tick: &AtomicU32| mix(sum ^ u64::from(tick.load(Ordering::Acquire)));
        (id != 0).then(|| ticks.iter().fold(mix(!id), of))
    });
    sources.chain(seen).fold(0, u64::wrapping_add)
}

/// How many finds wait to be made known.
pub(super) fn pending() -> u32 {
    PENDING_LEN.load(Ordering::Acquire)
}

/// Clear only the pending first-seen `SetKnown` queue (session teardown without wiping status counters).
pub fn clear_pending() {
    PENDING_LEN.store(0, Ordering::SeqCst);
    for t in &PENDING_IDS {
        t.store(0, Ordering::SeqCst);
    }
    for t in &PENDING_COMPANIES {
        t.store(0, Ordering::SeqCst);
    }
}

/// The tables emptied (a new session's arming; a join, vision_even; tests).
pub fn clear() {
    for t in SEEN_IDS.iter().chain(SOURCE_IDS.iter()).chain(COMPANY_FACTION.iter()) {
        t.store(0, Ordering::SeqCst);
    }
    for t in &SEEN_TICKS {
        t.store(0, Ordering::SeqCst);
    }
    for t in SOURCE_COMPANY.iter().chain(SEEN_ANEW.iter()).chain(SEEN_HELD.iter()) {
        t.store(0, Ordering::SeqCst);
    }
    for t in SOURCES.iter().chain(SEEN.iter()).chain(CREDITED.iter()).chain(OWN_KNOWN.iter()) {
        t.store(0, Ordering::SeqCst);
    }
    STATE.credited_nobody.store(0, Ordering::SeqCst);
    clear_pending();
    hold_to(0);
    COVER_KEY.store(0, Ordering::SeqCst);
    ABOARD[0].store(0, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    extern crate std;

    use core::ffi::c_void;

    use x4::c::{Opaque, c_int};
    use x4::data::{class_id, component, object};
    use x4::sync::SrwLock;
    use x4::{Address, Cell, Ordering};

    use super::{
        COMPANY_FACTION, CREDITED, PENDING_LEN, SEEN, SOURCE_COMPANY, SOURCE_IDS, clear, clear_pending,
        credit_covered_sim_with, drain_known_with, either_allowed, live, look_anew, look_anew_at, on,
        out_of_sight_at, pending, pictured, place, stamp_at, sum, view_company,
    };
    use crate::players::factions::faction_present::state::STATE;
    use crate::players::factions::faction_present::types::{PICTURES_COUNTED, PICTURES_KNOWN};

    /// Synthetic canonical-scope flags read by `view_blocked_by_scope()` in Rust unit tests.
    #[derive(Clone, Copy)]
    struct TestViewScopes {
        sim_slot: u32,
        probe_frame: i32,
        replaying: i32,
        trade_scope_open: i32,
        mission_faction_open: i32,
        faction_view_open: i32,
        stock_scope_slot: i32,
        on_ui_thread: bool,
    }

    impl Default for TestViewScopes {
        fn default() -> Self {
            Self {
                sim_slot: 0,
                probe_frame: 0,
                replaying: 0,
                trade_scope_open: 0,
                mission_faction_open: 0,
                faction_view_open: 0,
                stock_scope_slot: 0,
                on_ui_thread: true,
            }
        }
    }

    /// Scope state installed by unit tests for `view_blocked_by_scope()`.
    static TEST_VIEW_SCOPES: Cell<TestViewScopes> = Cell::new(TestViewScopes {
        sim_slot: 0,
        probe_frame: 0,
        replaying: 0,
        trade_scope_open: 0,
        mission_faction_open: 0,
        faction_view_open: 0,
        stock_scope_slot: 0,
        on_ui_thread: true,
    });

    /// Unit-test stand-in mirroring the exact production predicate in `view_blocked_by_scope()`.
    pub(super) fn test_view_blocked_by_scope() -> bool {
        let s = TEST_VIEW_SCOPES.get();
        s.sim_slot != 0
            || s.probe_frame != 0
            || s.replaying != 0
            || s.trade_scope_open != 0
            || s.mission_faction_open != 0
            || s.faction_view_open != 0
            || s.stock_scope_slot != 0
            || !s.on_ui_thread
    }

    /// X4's player faction of the unit tests.
    static TEST_COMPANY: Cell<usize> = Cell::new(0);

    /// Unit-test stand-in of `company_now()`.
    pub(super) fn test_company_now() -> Address {
        Address::new(TEST_COMPANY.get())
    }

    /// X4's answer whether a station has a snapshot.
    static SNAPSHOT: Cell<u8> = Cell::new(0);

    /// Test "has a snapshot" of a station.
    extern "C" fn test_pictured(_station: *mut c_void) -> u8 {
        SNAPSHOT.get()
    }

    /// The set `test_known` is asked for and the one faction in it.
    static KNOWS: Cell<(usize, usize)> = Cell::new((0, 0));
    /// Count of `test_known` calls.
    static KNOWN_ASKED: Cell<usize> = Cell::new(0);

    /// Test "known to" of one set and one faction.
    extern "C" fn test_known(set: *mut c_void, faction: *mut c_void) -> u8 {
        KNOWN_ASKED.set(KNOWN_ASKED.get() + 1);
        u8::from((set as usize, faction as usize) == KNOWS.get())
    }

    /// Count of synthetic `test_live` calls.
    static LIVE_CALLS: Cell<usize> = Cell::new(0);

    /// Test `fpres_live` trampoline answering 1 and counting calls.
    extern "C" fn test_live(_object: *mut c_void) -> u8 {
        LIVE_CALLS.set(LIVE_CALLS.get() + 1);
        1
    }

    /// Serialize tests that touch the shared vision statics.
    static TEST_LOCK: SrwLock = SrwLock::new();

    /// Maximum recorded `SetKnown` calls in a test case.
    const LOG_MAX: usize = 16;

    /// Recorded `(object, faction)` pairs from `test_set_known`.
    static KNOWN_LOG: Cell<[(usize, usize); LOG_MAX]> = Cell::new([(0, 0); LOG_MAX]);
    /// Count of recorded `test_set_known` calls.
    static KNOWN_LEN: Cell<usize> = Cell::new(0);

    /// Synthetic component table for `test_component_by_id`: `(id, address)`.
    static COMP_MAP: Cell<[(u64, usize); 8]> = Cell::new([(0, 0); 8]);

    /// Test `SetKnown` callback recording `(object, faction)` calls.
    extern "C" fn test_set_known(object: *mut c_void, faction: *mut c_void) {
        let i = KNOWN_LEN.get();
        if i < LOG_MAX {
            KNOWN_LOG.with_mut(|log| log[i] = (object as usize, faction as usize));
        }
        KNOWN_LEN.set(i + 1);
    }

    /// Test `component_by_id` callback resolving synthetic IDs from `COMP_MAP`.
    extern "C" fn test_component_by_id(id: u64) -> *mut u8 {
        let mut out = 0usize;
        COMP_MAP.with_mut(|map| {
            for &(k, addr) in map.iter() {
                if k != 0 && k == id {
                    out = addr;
                    break;
                }
            }
        });
        out as *mut u8
    }

    /// Synthetic sector/cluster addresses recognized by `test_is_class`.
    static SECTORS: Cell<[usize; 4]> = Cell::new([0; 4]);
    /// Synthetic cluster address recognized by `test_is_class`.
    static CLUSTER: Cell<usize> = Cell::new(0);

    /// Test `IsClass` vtable slot answering sector/cluster membership.
    extern "C" fn test_is_class(space: *mut c_void, class: c_int) -> u8 {
        let addr = space as usize;
        if class == component::CLASS_SECTOR as c_int {
            let mut matched = false;
            SECTORS.with_mut(|s| matched = s.contains(&addr));
            return u8::from(matched);
        }
        if class == class_id::proposed::CLUSTER as c_int {
            return u8::from(addr != 0 && addr == CLUSTER.get());
        }
        0
    }

    /// Fake component object layout large enough for vtable (`+0`) and parent (`component::PARENT`).
    #[repr(C, align(16))]
    struct FakeComp {
        /// Vtable pointer at offset 0.
        vtable: usize,
        /// Padding bytes up to `component::PARENT`.
        pad: [u8; component::PARENT.offset - 8],
        /// Parent pointer at `component::PARENT`.
        parent: u64,
    }

    impl FakeComp {
        /// Construct a fake component with the given vtable and parent addresses.
        fn new(vtable: usize, parent: usize) -> Self {
            Self { vtable, pad: [0; component::PARENT.offset - 8], parent: parent as u64 }
        }
    }

    /// Check that the "either" fallback closes completely when company vision is active and reopens when off.
    #[test]
    fn either_allowed_disabled_when_company_vision_on() {
        TEST_LOCK.with_exclusive(|| {
            let was_vision = STATE.vision_on.is_set();
            let was_armed = STATE.armed.is_set();
            let was_discover = STATE.discover_on.is_set();

            STATE.vision_on.set(false);
            STATE.armed.set(true);
            STATE.discover_on.set(true);
            assert!(!on());
            assert!(either_allowed(Opaque::NULL));

            STATE.vision_on.set(true);
            assert!(on());
            assert!(!either_allowed(Opaque::NULL));

            STATE.discover_on.set(false);
            assert!(!on());
            assert!(either_allowed(Opaque::NULL));

            STATE.vision_on.set(was_vision);
            STATE.armed.set(was_armed);
            STATE.discover_on.set(was_discover);
        });
    }

    /// First-seen radar contacts are queued by `stamp`, drained in deterministic sorted `(id, company)` order
    /// by `drain_known_with`, never re-queued on repeat scans, and cleared cleanly by `clear_pending`.
    #[test]
    fn first_seen_stamp_drains_deterministically_per_company() {
        TEST_LOCK.with_exclusive(|| {
            let was_vision = STATE.vision_on.is_set();
            let was_armed = STATE.armed.is_set();
            let was_discover = STATE.discover_on.is_set();
            let was_set_known = STATE.set_known_test.get();
            let was_comp = STATE.component_test.get();

            STATE.armed.set(true);
            STATE.discover_on.set(true);
            STATE.vision_on.set(true);
            STATE.set_known_test.set(Some(test_set_known));
            STATE.component_test.set(Some(test_component_by_id));
            clear();
            KNOWN_LEN.set(0);

            let player1 = Address::new(0x1001_0000);
            let player2 = Address::new(0x1002_0000);
            COMPANY_FACTION[1].store(player2.value() as u64, Ordering::SeqCst);

            // Register source 10 (company 1) and source 20 (company 2).
            let s1 = place(&SOURCE_IDS, 10, true).expect("source 1");
            SOURCE_COMPANY[s1].store(1, Ordering::SeqCst);
            let s2 = place(&SOURCE_IDS, 20, true).expect("source 2");
            SOURCE_COMPANY[s2].store(2, Ordering::SeqCst);

            // Map synthetic object IDs 300, 100, 200 (999 intentionally missing / destroyed).
            let obj_a = 0x2001_0000usize;
            let obj_b = 0x2002_0000usize;
            let obj_c = 0x2003_0000usize;
            COMP_MAP.set([(100, obj_a), (200, obj_b), (300, obj_c), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0)]);

            // Stamp in unsorted order across two companies, plus a repeat and a destroyed ID.
            let c2_contacts: [u64; 3] = [300, 100, 999];
            let c1_contacts: [u64; 2] = [200, 100];
            stamp_at(20, Address::new(c2_contacts.as_ptr() as usize), c2_contacts.len(), 101);
            stamp_at(10, Address::new(c1_contacts.as_ptr() as usize), c1_contacts.len(), 101);
            // Repeat scan must NOT enqueue duplicates.
            stamp_at(20, Address::new(c2_contacts.as_ptr() as usize), c2_contacts.len(), 102);
            assert_eq!(PENDING_LEN.load(Ordering::SeqCst), 5);

            drain_known_with(player1);
            assert_eq!(PENDING_LEN.load(Ordering::SeqCst), 0);
            // Expect sorted by (id, company): (100, 1), (100, 2), (200, 1), (300, 2); 999 skipped.
            assert_eq!(KNOWN_LEN.get(), 4);
            KNOWN_LOG.with_mut(|log| {
                assert_eq!(log[0], (obj_a, player1.value()));
                assert_eq!(log[1], (obj_a, player2.value()));
                assert_eq!(log[2], (obj_b, player1.value()));
                assert_eq!(log[3], (obj_c, player2.value()));
            });
            assert_eq!(CREDITED[0].load(Ordering::SeqCst), 2);
            assert_eq!(CREDITED[1].load(Ordering::SeqCst), 2);

            // Second drain is a no-op.
            drain_known_with(player1);
            assert_eq!(KNOWN_LEN.get(), 4);

            // What is to be looked at anew is new to each company once more, and only once.
            look_anew_at(100);
            look_anew(|id| id == 300);
            look_anew_at(777); // nobody has seen it
            for now in [103, 104] {
                stamp_at(20, Address::new(c2_contacts.as_ptr() as usize), c2_contacts.len(), now);
                stamp_at(10, Address::new(c1_contacts.as_ptr() as usize), c1_contacts.len(), now);
                assert_eq!(PENDING_LEN.load(Ordering::SeqCst), 3);
            }
            assert_eq!(SEEN[1].load(Ordering::SeqCst), 3, "they are counted as seen once");
            clear_pending();

            // clear_pending drops queued items without touching counters.
            let more: [u64; 1] = [400];
            stamp_at(20, Address::new(more.as_ptr() as usize), 1, 103);
            assert_eq!(PENDING_LEN.load(Ordering::SeqCst), 1);
            clear_pending();
            assert_eq!(PENDING_LEN.load(Ordering::SeqCst), 0);
            assert_eq!(CREDITED[1].load(Ordering::SeqCst), 2);

            clear();
            COMP_MAP.set([(0, 0); 8]);
            STATE.set_known_test.set(was_set_known);
            STATE.component_test.set(was_comp);
            STATE.vision_on.set(was_vision);
            STATE.armed.set(was_armed);
            STATE.discover_on.set(was_discover);
        });
    }

    /// Behind a join's step the tables hold what the radars see and nothing else, whatever they held before: the PC that
    /// has played for long and the one that has just loaded have the same, and both make the same known.
    #[test]
    fn a_join_tells_the_tables_from_the_radars_alone() {
        TEST_LOCK.with_exclusive(|| {
            let was_vision = STATE.vision_on.is_set();
            let was_armed = STATE.armed.is_set();
            let was_discover = STATE.discover_on.is_set();
            STATE.armed.set(true);
            STATE.discover_on.set(true);
            STATE.vision_on.set(true);

            let note = |id: u64, company: u8, sees: &[u64], now: u32| {
                let s = place(&SOURCE_IDS, id, true).expect("source");
                SOURCE_COMPANY[s].store(company, Ordering::SeqCst);
                stamp_at(id, Address::new(sees.as_ptr() as usize), sees.len(), now);
            };
            let tell = |order: [usize; 2]| {
                let radars: [(u64, u8, &[u64]); 2] = [(10, 1, &[200, 300]), (20, 2, &[100, 300])];
                clear();
                for (id, company, sees) in order.map(|i| radars[i]) {
                    note(id, company, sees, 3196);
                }
                (sum(), pending())
            };

            // It has played: a radar that is gone, a thing out of sight, another last look at the rest.
            clear();
            note(10, 1, &[200, 400], 3180);
            note(20, 2, &[100, 300], 3190);
            note(30, 2, &[500], 900);
            let played = (sum(), pending());
            let there = tell([0, 1]);
            // It has just loaded, and one radar alone has told of itself since.
            clear();
            note(20, 2, &[300], 3196);
            let loaded = sum();
            let joined = tell([1, 0]);

            assert_eq!(there, joined);
            assert_eq!(there.1, 4);
            assert_ne!(played.0, loaded);
            assert_ne!(played, there);
            assert_ne!(loaded, there.0);
            assert_ne!(sum(), 0);

            clear();
            assert_eq!((sum(), pending()), (0, 0));
            STATE.vision_on.set(was_vision);
            STATE.armed.set(was_armed);
            STATE.discover_on.set(was_discover);
        });
    }

    /// What a company's radars no longer report has left its sight once, three seconds later, and that company's alone; player
    /// 1's company is X4's own affair. What comes back into sight can leave it again.
    #[test]
    fn what_leaves_the_sight_of_a_company_is_said_once() {
        TEST_LOCK.with_exclusive(|| {
            let was = [&STATE.vision_on, &STATE.armed, &STATE.discover_on].map(|own| own.is_set());
            [&STATE.vision_on, &STATE.armed, &STATE.discover_on].iter().for_each(|own| own.set(true));
            clear();
            for (id, company) in [(10, 1), (20, 2), (30, 3)] {
                let s = place(&SOURCE_IDS, id, true).expect("source");
                SOURCE_COMPANY[s].store(company, Ordering::SeqCst);
            }
            let sees = |id: u64, what: &[u64], now: u32| {
                stamp_at(id, Address::new(what.as_ptr() as usize), what.len(), now);
            };
            let left = |now: u32| {
                let mut all = std::vec::Vec::new();
                out_of_sight_at(now, 20, |id, company| all.push((id, company)));
                all.sort_unstable();
                all
            };
            sees(10, &[100, 200], 1_000);
            sees(20, &[100, 300], 1_000);
            sees(30, &[300], 1_030);
            assert!(left(1_060).is_empty(), "all are in sight");
            assert_eq!(left(1_061), [(100, 2), (300, 2)]);
            assert!(left(1_061).is_empty(), "it is said once");
            assert_eq!(left(1_091), [(300, 3)]);
            sees(20, &[300], 1_100);
            assert!(left(1_160).is_empty());
            assert_eq!(left(1_200), [(300, 2)]);
            sees(20, &[300], 1_300);
            clear();
            assert!(left(9_000).is_empty(), "another session has seen nothing");
            let states = [&STATE.vision_on, &STATE.armed, &STATE.discover_on];
            states.iter().zip(was).for_each(|(own, was)| own.set(was));
        });
    }

    /// Passive satellite fallback (`credit_covered_sim`) reveals a station ONLY to companies with a live radar
    /// source in that sector — preserving strict company vision privacy between Company 1 and Company 2.
    #[test]
    fn passive_satellite_fallback_respects_company_privacy() {
        TEST_LOCK.with_exclusive(|| {
            let was_vision = STATE.vision_on.is_set();
            let was_armed = STATE.armed.is_set();
            let was_discover = STATE.discover_on.is_set();
            let was_set_known = STATE.set_known_test.get();
            let was_comp = STATE.component_test.get();

            STATE.armed.set(true);
            STATE.discover_on.set(true);
            STATE.vision_on.set(true);
            STATE.set_known_test.set(Some(test_set_known));
            STATE.component_test.set(Some(test_component_by_id));
            clear();
            KNOWN_LEN.set(0);

            let mut vtable = [0usize; component::slot::IS_CLASS.0 as usize + 1];
            vtable[component::slot::IS_CLASS.0 as usize] = test_is_class as *const () as usize;
            let vt = vtable.as_ptr() as usize;

            let cluster = FakeComp::new(vt, 0);
            let cluster_addr = (&raw const cluster) as usize;
            let sector_a = FakeComp::new(vt, cluster_addr);
            let sector_b = FakeComp::new(vt, cluster_addr);
            let sector_c = FakeComp::new(vt, cluster_addr);
            let sec_a_addr = (&raw const sector_a) as usize;
            let sec_b_addr = (&raw const sector_b) as usize;
            let sec_c_addr = (&raw const sector_c) as usize;
            CLUSTER.set(cluster_addr);
            SECTORS.set([sec_a_addr, sec_b_addr, sec_c_addr, 0]);

            // Company 1's passive satellite in Sector A; Company 2's passive satellite in Sector B.
            let sat_c1 = FakeComp::new(vt, sec_a_addr);
            let sat_c2 = FakeComp::new(vt, sec_b_addr);
            let station_a = FakeComp::new(vt, sec_a_addr);
            let station_b = FakeComp::new(vt, sec_b_addr);
            let station_c = FakeComp::new(vt, sec_c_addr);

            let player1 = Address::new(0x3001_0000);
            let player2 = Address::new(0x3002_0000);
            COMPANY_FACTION[1].store(player2.value() as u64, Ordering::SeqCst);

            let s1 = place(&SOURCE_IDS, 501, true).expect("sat 1");
            SOURCE_COMPANY[s1].store(1, Ordering::SeqCst);
            let s2 = place(&SOURCE_IDS, 502, true).expect("sat 2");
            SOURCE_COMPANY[s2].store(2, Ordering::SeqCst);
            COMP_MAP.set([
                (501, (&raw const sat_c1) as usize),
                (502, (&raw const sat_c2) as usize),
                (0, 0),
                (0, 0),
                (0, 0),
                (0, 0),
                (0, 0),
                (0, 0),
            ]);

            // Plain-load `spaces` walker matching `spaces_of` without invoking `cstubs::x4c_read`.
            let test_spaces = |object: Address| -> (Address, Address) {
                let (mut sector, mut a) = (Address::NULL, object);
                for _ in 0..8 {
                    let vtable_raw = a.load_plain::<usize>();
                    if vtable_raw == 0 {
                        break;
                    }
                    let vtable = Address::new(vtable_raw);
                    if sector.is_null() && super::c_api::is_class(vtable, a, component::CLASS_SECTOR) != 0 {
                        sector = a;
                    } else if super::c_api::is_class(vtable, a, class_id::proposed::CLUSTER) != 0 {
                        return (sector, a);
                    }
                    let next = a.offset(component::PARENT.offset).load_plain::<u64>();
                    if next == 0 {
                        break;
                    }
                    a = Address::new(next as usize);
                }
                (sector, Address::NULL)
            };

            // Station in Sector A: revealed ONLY to Company 1 (NOT Company 2).
            let st_a_addr = Address::new((&raw const station_a) as usize);
            assert!(credit_covered_sim_with(st_a_addr, player1, 1, test_spaces));
            assert_eq!(KNOWN_LEN.get(), 1);
            KNOWN_LOG.with_mut(|log| assert_eq!(log[0], (st_a_addr.value(), player1.value())));

            // Station in Sector B: revealed ONLY to Company 2 (NOT Company 1).
            let st_b_addr = Address::new((&raw const station_b) as usize);
            assert!(credit_covered_sim_with(st_b_addr, player1, 1, test_spaces));
            assert_eq!(KNOWN_LEN.get(), 2);
            KNOWN_LOG.with_mut(|log| assert_eq!(log[1], (st_b_addr.value(), player2.value())));

            // Station in uncovered Sector C: revealed to NOBODY.
            let st_c_addr = Address::new((&raw const station_c) as usize);
            assert!(!credit_covered_sim_with(st_c_addr, player1, 1, test_spaces));
            assert_eq!(KNOWN_LEN.get(), 2);

            clear();
            COMP_MAP.set([(0, 0); 8]);
            SECTORS.set([0; 4]);
            CLUSTER.set(0);
            STATE.set_known_test.set(was_set_known);
            STATE.component_test.set(was_comp);
            STATE.vision_on.set(was_vision);
            STATE.armed.set(was_armed);
            STATE.discover_on.set(was_discover);
        });
    }

    /// X4's one snapshot of a station counts in a company's own view when that company knows the station. Without a
    /// snapshot nobody is asked. X4's own work, one company for all and the switch's 0 have X4's answer.
    #[test]
    fn a_snapshot_counts_for_a_company_that_knows_the_station() {
        const STATION: usize = 0x5000_0000;
        const OURS: usize = 0x4001_0000;
        const THEIRS: usize = 0x4002_0000;
        TEST_LOCK.with_exclusive(|| {
            let was = [&STATE.vision_on, &STATE.armed, &STATE.discover_on].map(|own| own.is_set());
            let was_tests = (STATE.pictured_test.get(), STATE.known_test.get());
            let was_view = (STATE.view_slot.get(), STATE.pictures.get(), TEST_VIEW_SCOPES.get());
            [&STATE.vision_on, &STATE.armed, &STATE.discover_on].iter().for_each(|own| own.set(true));
            STATE.pictured_test.set(Some(test_pictured));
            STATE.known_test.set(Some(test_known));
            STATE.view_slot.set(1);
            STATE.pictures.set(PICTURES_KNOWN);
            TEST_VIEW_SCOPES.set(TestViewScopes::default());
            TEST_COMPANY.set(OURS);
            clear();
            COMPANY_FACTION[1].store(THEIRS as u64, Ordering::SeqCst);

            // X4's answer, and the one company that knows the station: our answer, and how many were counted.
            let asks = |x4: u8, company: usize| {
                SNAPSHOT.set(x4);
                KNOWS.set((STATION + object::proposed::KNOWN_TO, company));
                let before = STATE.view_unnamed.load(Ordering::SeqCst);
                let answer = pictured(Opaque::of_value(STATION));
                (answer, STATE.view_unnamed.load(Ordering::SeqCst) - before)
            };
            assert_eq!(asks(1, OURS), (1, 0), "it has its name");
            assert_eq!(asks(1, THEIRS), (0, 1), "another company alone knows it");
            assert_eq!(asks(1, 0), (0, 1), "nobody knows it");
            let asked = KNOWN_ASKED.get();
            assert_eq!(asks(0, THEIRS), (0, 0));
            assert_eq!(KNOWN_ASKED.get(), asked, "without a snapshot nobody is asked");
            STATE.pictures.set(PICTURES_COUNTED);
            assert_eq!(asks(1, THEIRS), (1, 1), "the red game counts alone");
            STATE.pictures.set(PICTURES_KNOWN);

            for scopes in [
                TestViewScopes { sim_slot: 2, ..TestViewScopes::default() },
                TestViewScopes { probe_frame: 1, ..TestViewScopes::default() },
                TestViewScopes { replaying: 1, ..TestViewScopes::default() },
                TestViewScopes { mission_faction_open: 1, ..TestViewScopes::default() },
                TestViewScopes { on_ui_thread: false, ..TestViewScopes::default() },
            ] {
                TEST_VIEW_SCOPES.set(scopes);
                assert_eq!(asks(1, THEIRS), (1, 0), "a step's work has X4's answer");
            }
            TEST_VIEW_SCOPES.set(TestViewScopes::default());
            STATE.view_slot.set(0);
            assert_eq!(asks(1, THEIRS), (1, 0), "nobody looks");
            STATE.view_slot.set(1);
            assert_eq!(asks(1, THEIRS), (0, 1));
            clear();
            assert_eq!(asks(1, THEIRS), (1, 0), "one company for all");

            TEST_COMPANY.set(0);
            STATE.view_slot.set(was_view.0);
            STATE.pictures.set(was_view.1);
            TEST_VIEW_SCOPES.set(was_view.2);
            STATE.pictured_test.set(was_tests.0);
            STATE.known_test.set(was_tests.1);
            let states = [&STATE.vision_on, &STATE.armed, &STATE.discover_on];
            states.iter().zip(was).for_each(|(own, was)| own.set(was));
        });
    }

    /// `live()` falls through to shared `live_call` whenever a canonical/probe/replay/trade/faction/stock scope
    /// is active (or off the UI thread), even when `STATE.view_slot == 1` in Split Companies mode.
    #[test]
    fn live_falls_through_to_shared_during_canonical_scopes() {
        TEST_LOCK.with_exclusive(|| {
            let was_vision = STATE.vision_on.is_set();
            let was_armed = STATE.armed.is_set();
            let was_discover = STATE.discover_on.is_set();
            let was_view_slot = STATE.view_slot.get();
            let was_live_test = STATE.live_test.get();
            let was_scopes = TEST_VIEW_SCOPES.get();

            STATE.armed.set(true);
            STATE.discover_on.set(true);
            STATE.vision_on.set(true);
            STATE.live_test.set(Some(test_live));
            clear();
            COMPANY_FACTION[1].store(0x4002_0000, Ordering::SeqCst);
            STATE.view_slot.set(1);

            // Presentation baseline on UI thread with no canonical scope: company 1 view is active.
            TEST_VIEW_SCOPES.set(TestViewScopes::default());
            assert_eq!(view_company(), 1);

            let obj = Opaque::of_value(0x5000_1234);
            let cases: [(&str, TestViewScopes); 8] = [
                ("probe_frame", TestViewScopes { probe_frame: 1, ..TestViewScopes::default() }),
                ("replaying", TestViewScopes { replaying: 1, ..TestViewScopes::default() }),
                ("trade_scope_open", TestViewScopes { trade_scope_open: 1, ..TestViewScopes::default() }),
                (
                    "mission_faction_open",
                    TestViewScopes { mission_faction_open: 1, ..TestViewScopes::default() },
                ),
                ("faction_view_open", TestViewScopes { faction_view_open: 1, ..TestViewScopes::default() }),
                ("stock_scope_slot", TestViewScopes { stock_scope_slot: 1, ..TestViewScopes::default() }),
                ("sim_slot", TestViewScopes { sim_slot: 2, ..TestViewScopes::default() }),
                ("off_ui_thread", TestViewScopes { on_ui_thread: false, ..TestViewScopes::default() }),
            ];

            for (name, scopes) in cases {
                TEST_VIEW_SCOPES.set(scopes);
                let shared_before = STATE.view_shared.load(Ordering::SeqCst);
                let company_before = STATE.view_company.load(Ordering::SeqCst);
                let calls_before = LIVE_CALLS.get();

                assert_eq!(view_company(), 0, "{name} must disable per-company view");
                assert_eq!(live(obj), 1, "{name} must fall through to shared live_call");
                assert_eq!(STATE.view_shared.load(Ordering::SeqCst), shared_before + 1, "{name} view_shared");
                assert_eq!(STATE.view_company.load(Ordering::SeqCst), company_before, "{name} view_company");
                assert_eq!(LIVE_CALLS.get(), calls_before + 1, "{name} live_call count");
            }

            // Leaving all canonical scopes restores Company 1 presentation view.
            TEST_VIEW_SCOPES.set(TestViewScopes::default());
            assert_eq!(view_company(), 1);

            clear();
            TEST_VIEW_SCOPES.set(was_scopes);
            STATE.live_test.set(was_live_test);
            STATE.view_slot.set(was_view_slot);
            STATE.vision_on.set(was_vision);
            STATE.armed.set(was_armed);
            STATE.discover_on.set(was_discover);
        });
    }
}

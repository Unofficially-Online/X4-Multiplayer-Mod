//! Company vision (own companies): each company sees by its own assets. A player company's asset is a radar source
//! (X4's source test at the owner update, through our call); after a source's radar update its contacts get the
//! company's "seen at tick" stamp (radar thread; the same contents on every PC); an object entering live view is
//! known to the companies that see it (SIMULATION-AFFECTING: the main thread's event pass); the live-view test
//! answers by the local company's stamps only on the UI thread inside a presentation frame, outside any simulation
//! scope (presentation only). Coop: no asset of a pool faction, no stamp of a company 2+, X4's answers.
use x4::c::Opaque;
use x4::data::{class_id, component, faction};
use x4::{Address, AtomicI64, AtomicU8, AtomicU32, AtomicU64, Ordering};

use super::answers_resolve::{pool_faction, true_player};
use super::c_api;
use super::state::STATE;
use super::tree_read::word;
use super::types::*;

/// The objects some company's source saw: runtime IDs, 0 an empty place (radar threads write).
static SEEN_IDS: [AtomicU64; SEEN_SLOTS] = [const { AtomicU64::new(0) }; SEEN_SLOTS];
/// Per seen object and company: the tick it was last seen plus one, 0 never.
static SEEN_TICKS: [AtomicU32; SEEN_SLOTS * COMPANIES] =
    [const { AtomicU32::new(0) }; SEEN_SLOTS * COMPANIES];
/// The assets that are a company's radar source: runtime IDs, 0 an empty place (the owner update writes).
static SOURCE_IDS: [AtomicU64; SOURCE_SLOTS] = [const { AtomicU64::new(0) }; SOURCE_SLOTS];
/// The company of each source, 0 none (no longer a source).
static SOURCE_COMPANY: [AtomicU8; SOURCE_SLOTS] = [const { AtomicU8::new(0) }; SOURCE_SLOTS];
/// Company k's faction as its assets' owner update met it (k - 1; company 1 is the simulation's player faction).
static COMPANY_FACTION: [AtomicU64; COMPANIES] = [const { AtomicU64::new(0) }; COMPANIES];
/// Source registrations per company (k - 1; interlocked; the status row).
pub static SOURCES: [AtomicI64; COMPANIES] = [const { AtomicI64::new(0) }; COMPANIES];
/// Objects first seen per company (k - 1; interlocked; the status row).
pub static SEEN: [AtomicI64; COMPANIES] = [const { AtomicI64::new(0) }; COMPANIES];
/// Live-view discoveries credited per company (k - 1; interlocked; the status row).
pub static CREDITED: [AtomicI64; COMPANIES] = [const { AtomicI64::new(0) }; COMPANIES];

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
    let t = SEEN_TICKS[j * COMPANIES + company - 1].load(Ordering::Acquire);
    t != 0 && stamp_now().wrapping_sub(t) <= FRESH_SECONDS * c_api::tick_hz().max(1)
}

/// X4's source test at the owner update, through our call: X4's answer, or with company vision on a player
/// company's asset; the asset's company kept for its radar's stamps (fpres_source; SIMULATION-AFFECTING).
pub fn source(object: Opaque) -> u8 {
    let x4 = c_api::source_call(object);
    if !on() || object.is_null() {
        return x4;
    }
    let owner = c_api::owner_of(object);
    let mut company = company_of(owner);
    if company == 0 && x4 != 0 {
        company = 1;
    }
    if company > 1 {
        COMPANY_FACTION[company - 1].store(owner.value() as u64, Ordering::Release);
    }
    let id = runtime_id(object);
    if id != 0
        && let Some(s) = place(&SOURCE_IDS, id, company != 0)
    {
        SOURCE_COMPANY[s].store(u8::try_from(company).unwrap_or(0), Ordering::Release);
        if company != 0 {
            SOURCES[company - 1].fetch_add(1, Ordering::SeqCst);
        }
    }
    x4 | u8::from(company > 1)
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

/// After a source's radar update: each of its contacts seen now by the source's company (fpres_vision_stamp;
/// gravidar's unit apply, radar thread).
pub fn stamp(observer: u64, contacts: Address, count: usize) {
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
    let now = stamp_now();
    for i in 0..count {
        let id = contacts.offset(i * 8).load_plain::<u64>();
        if id == 0 {
            continue;
        }
        if let Some(j) = place(&SEEN_IDS, id, true)
            && SEEN_TICKS[j * COMPANIES + company - 1].swap(now, Ordering::AcqRel) == 0
        {
            SEEN[company - 1].fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// X4's SetKnown at the live-view entry: with company vision, known to each company seeing it now ("player"
/// only for company 1); else X4's call (fpres_credit; SIMULATION-AFFECTING: main thread's event pass).
pub fn credit(object: Opaque, faction_at: Opaque, flag: u8) {
    let at = Address::new(object.value());
    let player = true_player();
    if on() && !at.is_null() && !player.is_null() && faction_at.value() == player.value() {
        let mut any = false;
        if let Some(j) = place(&SEEN_IDS, runtime_id(object), false) {
            for company in 1..=COMPANIES {
                let to = if company == 1 {
                    faction_at.value()
                } else {
                    COMPANY_FACTION[company - 1].load(Ordering::Acquire) as usize
                };
                if to != 0 && fresh(j, company) {
                    c_api::set_known_flag(at, Address::new(to), flag);
                    CREDITED[company - 1].fetch_add(1, Ordering::SeqCst);
                    any = true;
                }
            }
        }
        if any || own_companies() {
            return; // own companies: a find no company's radar reported is nobody's (never player 1's alone)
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

/// A source of `company` is in the object's sector (an object above the sectors: its cluster; above that: any).
/// The first rule of radar coverage: the same sector, not yet the radar's range.
fn covered(company: usize, object: Opaque) -> bool {
    let n = cover(company);
    let (sector, cluster) = spaces_of(Address::new(object.value()));
    let space = if sector.is_null() { cluster } else { sector };
    if space.is_null() {
        return n != 0;
    }
    COVER_SPACES[..n].iter().any(|s| s.load(Ordering::Relaxed) == space.value() as u64)
}

/// The local company of a presentation frame: its slot, 0 none (outside a frame, off the UI thread, in a
/// simulation scope, or not own companies).
fn view_company() -> usize {
    let slot = STATE.view_slot.get() as usize;
    if slot == 0 || slot > COMPANIES || c_api::sim_slot() != 0 || x4::os::thread_id() != c_api::ui_thread() {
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
/// assets, what its sources saw now, or what X4 sees where it has a source; elsewhere X4's shared answer.
pub fn live(object: Opaque) -> u8 {
    let company = if on() && !object.is_null() { view_company() } else { 0 };
    if company == 0 {
        STATE.view_shared.fetch_add(1, Ordering::SeqCst);
        return c_api::live_call(object);
    }
    STATE.view_company.fetch_add(1, Ordering::SeqCst);
    if company_of(c_api::owner_of(object)) == company {
        return 1;
    }
    if place(&SEEN_IDS, runtime_id(object), false).is_some_and(|j| fresh(j, company)) {
        return 1;
    }
    // No stamp of ours: live only where X4's radars see it AND an asset of ours is in its sector; never X4's
    // shared answer alone (every company's radar sets it).
    u8::from(c_api::live_call(object) != 0 && covered(company, object))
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

/// The tables emptied (a new session's arming; tests).
pub fn clear() {
    for t in SEEN_IDS.iter().chain(SOURCE_IDS.iter()).chain(COMPANY_FACTION.iter()) {
        t.store(0, Ordering::SeqCst);
    }
    for t in &SEEN_TICKS {
        t.store(0, Ordering::SeqCst);
    }
    for t in &SOURCE_COMPANY {
        t.store(0, Ordering::SeqCst);
    }
    for t in SOURCES.iter().chain(SEEN.iter()).chain(CREDITED.iter()) {
        t.store(0, Ordering::SeqCst);
    }
    COVER_KEY.store(0, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use x4::c::Opaque;

    use super::{either_allowed, on};
    use crate::players::factions::faction_present::state::STATE;

    /// Check that the "either" fallback closes completely when company vision is active and reopens when off.
    #[test]
    fn either_allowed_disabled_when_company_vision_on() {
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
    }
}

//! The scope around Generate (C's spawn_rng_begin and spawn_rng_end): the thread's word set from the caller's
//! explicit generator state ('key') for the call and put back after, also when Generate unwinds; one ring row per
//! closed scope.
use x4::data::{mass_traffic, resource_area};
use x4::{Address, Ordering, gate, lockstep};

use super::c_api;
use super::state::STATE;
use super::types::{
    CallRow, DOMAIN, KEY, MT_DOMAIN, MT_NET_ZONE_OFF, MT_ORD_SLOTS, MT_ZONE_RID_OFF, PHASE_ADMITTED,
    RESAREA_DEF_MAX_YIELD_OFF, RESAREA_DOMAIN, RING, SECTOR_AREAS_BEGIN_OFF, SECTOR_AREAS_END_OFF,
    SECTOR_RID_OFF, Scope,
};
use core::sync::atomic::AtomicI32;

/// One slot in the lock-free per-(step, zone_key) ordinal table for `MakeRealShip`.
struct MtOrdSlot {
    /// 1 while a thread reads or writes the slot.
    lock: AtomicI32,
    /// The step it counts for.
    tick: x4::Cell<u64>,
    /// The zone's portable key.
    zone: x4::Cell<u64>,
    /// The zone's calls in that step so far.
    count: x4::Cell<u64>,
    /// 0: never taken.
    used: x4::Cell<u8>,
}

impl MtOrdSlot {
    /// A slot nobody has taken.
    const fn new() -> Self {
        Self {
            lock: AtomicI32::new(0),
            tick: x4::Cell::new(0),
            zone: x4::Cell::new(0),
            count: x4::Cell::new(0),
            used: x4::Cell::new(0),
        }
    }
}

/// The table: one slot a zone and step.
static MT_ORD_TABLE: [MtOrdSlot; MT_ORD_SLOTS] = [const { MtOrdSlot::new() }; MT_ORD_SLOTS];

/// Clear the per-(step, zone_key) ordinal table at arming or test reset.
pub fn mt_ord_reset() {
    for slot in &MT_ORD_TABLE {
        while slot.lock.compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed).is_err() {}
        slot.used.set(0);
        slot.tick.set(0);
        slot.zone.set(0);
        slot.count.set(0);
        slot.lock.store(0, Ordering::Release);
    }
}

/// Thread-safe per-(tick, zone_key) ordinal allocator for `U::MassTraffic::MakeRealShip`.
/// Each zone executes serially on one worker thread while distinct zones may run concurrently.
pub fn mt_zone_ordinal(tick: u64, zone_key: u64) -> u64 {
    let start =
        (lockstep::mix(zone_key ^ tick.wrapping_mul(0x9e37_79b9_7f4a_7c15)) as usize) & (MT_ORD_SLOTS - 1);
    for probe in 0..MT_ORD_SLOTS {
        let slot = &MT_ORD_TABLE[(start + probe) & (MT_ORD_SLOTS - 1)];
        while slot.lock.compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed).is_err() {}
        if slot.used.get() != 0 && slot.tick.get() == tick && slot.zone.get() == zone_key {
            let ord = slot.count.get();
            slot.count.set(ord.wrapping_add(1));
            slot.lock.store(0, Ordering::Release);
            return ord;
        }
        if slot.used.get() == 0 || slot.tick.get() != tick {
            slot.used.set(1);
            slot.tick.set(tick);
            slot.zone.set(zone_key);
            slot.count.set(1);
            slot.lock.store(0, Ordering::Release);
            return 0;
        }
        slot.lock.store(0, Ordering::Release);
    }
    0
}

/// Deterministic TLS RNG seed for one `U::MassTraffic::MakeRealShip` call in `(tick, zone_key, ordinal)`.
#[inline]
pub fn mt_seed(tick: u64, zone_key: u64, ordinal: u64) -> u64 {
    lockstep::seed(MT_DOMAIN, tick, zone_key, ordinal, 0, 0)
}

/// Opens a scope for the explicit state at `state_pointer`; the scope (zeroed when it does not apply) and whether
/// it applies.
pub fn begin(state_pointer: usize) -> (bool, Scope) {
    let mut scope = Scope::ZERO;
    if STATE.active.load(Ordering::SeqCst) == 0 {
        return (false, scope);
    }
    STATE.calls.fetch_add(1, Ordering::SeqCst);
    if gate::boot_phase() < PHASE_ADMITTED {
        STATE.boot_calls.fetch_add(1, Ordering::SeqCst);
    }
    if state_pointer == 0 {
        STATE.null.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    }
    let word = c_api::thread_word();
    let Some(state) = c_api::read_word(Address::new(state_pointer)) else {
        STATE.unreadable.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let Some(word) = word else {
        STATE.failures.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    scope.word = c_api::word_address(word);
    scope.saved = word.get();
    scope.state = state;
    scope.key = lockstep::seed(DOMAIN, state, 0, 0, 0, 0);
    scope.at = state_pointer;
    scope.tick = gate::tick();
    scope.phase = gate::boot_phase() as u32;
    scope.ui = u32::from(gate::on_frame_thread());
    if STATE.mode.get() == KEY {
        word.set(scope.key);
        STATE.keyed.fetch_add(1, Ordering::SeqCst);
    }
    scope.entry = word.get();
    scope.active = 1;
    (true, scope)
}

/// Opens a deterministic per-call, per-zone RNG scope for `U::MassTraffic::MakeRealShip` (`0x8bfb40`);
/// returns `(applies, scope)`.
pub fn begin_mt(network: usize, site_rva: usize) -> (bool, Scope) {
    let mut scope = Scope::ZERO;
    if STATE.active.load(Ordering::SeqCst) == 0 {
        return (false, scope);
    }
    STATE.calls.fetch_add(1, Ordering::SeqCst);
    STATE.mt_calls.fetch_add(1, Ordering::SeqCst);
    if gate::boot_phase() < PHASE_ADMITTED {
        STATE.boot_calls.fetch_add(1, Ordering::SeqCst);
    }
    if network == 0 {
        STATE.null.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    }
    let Some(zone_ptr_addr) = network.checked_add(MT_NET_ZONE_OFF) else {
        STATE.unreadable.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let Some(zone_raw) = c_api::read_word(Address::new(zone_ptr_addr)) else {
        STATE.unreadable.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let zone = zone_raw as usize;
    if zone == 0 {
        STATE.null.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    }
    let Some(rid_addr) = zone.checked_add(MT_ZONE_RID_OFF) else {
        STATE.unreadable.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let Some(zone_rid) = c_api::read_word(Address::new(rid_addr)) else {
        STATE.unreadable.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let Some(word) = c_api::thread_word() else {
        STATE.failures.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let portable = if zone_rid != 0 { c_api::world_identity_key(zone_rid) } else { 0 };
    let zone_key = if portable != 0 { portable } else { zone_rid };
    let tick = gate::tick();
    let ordinal = mt_zone_ordinal(tick, zone_key);
    scope.word = c_api::word_address(word);
    scope.saved = word.get();
    scope.state = zone_key;
    scope.key = mt_seed(tick, zone_key, ordinal);
    scope.at = network;
    scope.tick = tick;
    scope.phase = gate::boot_phase() as u32;
    scope.ui = u32::from(gate::on_frame_thread());
    scope.site = if site_rva != 0 {
        site_rva as u64
    } else {
        u64::from(mass_traffic::proposed::function::MAKE_REAL_SHIP.rva)
    };
    if STATE.mode.get() == KEY {
        word.set(scope.key);
        STATE.keyed.fetch_add(1, Ordering::SeqCst);
    }
    scope.entry = word.get();
    scope.active = 1;
    (true, scope)
}

/// Resource area index in a sector from its `[begin, end)` pointer vector (8-byte pointers).
#[inline]
pub fn resarea_area_idx(areas_begin: u64, areas_end: u64) -> u64 {
    if areas_end >= areas_begin { (areas_end - areas_begin) >> 3 } else { 0 }
}

/// Deterministic TLS RNG seed for `U::ResourceArea::ResourceArea` when `randomize_yield != 0`.
#[inline]
pub fn resarea_seed(sector_key: u64, area_idx: u64, max_yield: u64) -> u64 {
    lockstep::seed(RESAREA_DOMAIN, sector_key, area_idx, max_yield, 0, 0)
}

/// Opens a scope for `U::ResourceArea::ResourceArea` when `randomize_yield != 0`; returns `(applies, scope)`.
pub fn begin_resarea(yield_def: usize, sector: usize, randomize_yield: u8) -> (bool, Scope) {
    let mut scope = Scope::ZERO;
    if randomize_yield == 0 || STATE.active.load(Ordering::SeqCst) == 0 {
        return (false, scope);
    }
    STATE.calls.fetch_add(1, Ordering::SeqCst);
    STATE.resarea_calls.fetch_add(1, Ordering::SeqCst);
    if gate::boot_phase() < PHASE_ADMITTED {
        STATE.boot_calls.fetch_add(1, Ordering::SeqCst);
    }
    if yield_def == 0 || sector == 0 {
        STATE.null.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    }
    let Some(max_yield_addr) = yield_def.checked_add(RESAREA_DEF_MAX_YIELD_OFF) else {
        STATE.unreadable.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let Some(rid_addr) = sector.checked_add(SECTOR_RID_OFF) else {
        STATE.unreadable.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let Some(begin_addr) = sector.checked_add(SECTOR_AREAS_BEGIN_OFF) else {
        STATE.unreadable.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let Some(end_addr) = sector.checked_add(SECTOR_AREAS_END_OFF) else {
        STATE.unreadable.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let Some(max_yield) = c_api::read_word(Address::new(max_yield_addr)) else {
        STATE.unreadable.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let Some(sector_rid) = c_api::read_word(Address::new(rid_addr)) else {
        STATE.unreadable.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let Some(areas_begin) = c_api::read_word(Address::new(begin_addr)) else {
        STATE.unreadable.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let Some(areas_end) = c_api::read_word(Address::new(end_addr)) else {
        STATE.unreadable.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let Some(word) = c_api::thread_word() else {
        STATE.failures.fetch_add(1, Ordering::SeqCst);
        return (false, scope);
    };
    let portable = if sector_rid != 0 { c_api::world_identity_key(sector_rid) } else { 0 };
    let sector_key = if portable != 0 { portable } else { sector_rid };
    let area_idx = resarea_area_idx(areas_begin, areas_end);
    scope.word = c_api::word_address(word);
    scope.saved = word.get();
    scope.state = sector_key;
    scope.key = resarea_seed(sector_key, area_idx, max_yield);
    scope.at = sector;
    scope.tick = gate::tick();
    scope.phase = gate::boot_phase() as u32;
    scope.ui = u32::from(gate::on_frame_thread());
    scope.site = u64::from(resource_area::proposed::function::CONSTRUCT.rva);
    if STATE.mode.get() == KEY {
        word.set(scope.key);
        STATE.keyed.fetch_add(1, Ordering::SeqCst);
    }
    scope.entry = word.get();
    scope.active = 1;
    (true, scope)
}

/// Closes an open scope: the caller's word back ('key'), an unwind counted, one ring row.
pub fn end(scope: &mut Scope, normal: bool) {
    if scope.active == 0 {
        return;
    }
    let word = c_api::word_at(scope.word);
    let exit = word.get();
    if STATE.mode.get() == KEY {
        word.set(scope.saved);
    }
    if !normal {
        STATE.failures.fetch_add(1, Ordering::SeqCst);
    }
    let index = STATE.cursor.fetch_add(1, Ordering::SeqCst);
    let row = CallRow {
        tick: scope.tick,
        state: scope.state,
        key: scope.key,
        caller: scope.saved,
        entry: scope.entry,
        exit,
        draws: c_api::steps(scope.entry, exit),
        phase: scope.phase,
        ui: scope.ui,
        normal: u32::from(normal),
        mode: STATE.mode.get() as u32,
        pad: 0,
        site: scope.site,
        chain: scope.chain,
        at: scope.at,
    };
    STATE.ring.set_at((index as u64 % RING as u64) as usize, row);
    scope.active = 0;
}

#[cfg(test)]
mod tests {
    use x4::lockstep;

    use super::{mt_ord_reset, mt_seed, mt_zone_ordinal, resarea_area_idx, resarea_seed};
    use crate::determinism::random::spawn_rng::types::{DOMAIN, MT_DOMAIN, RESAREA_DOMAIN};

    /// Vector span computes `(end - begin) >> 3` and returns 0 when inverted.
    #[test]
    fn resarea_area_idx_handles_valid_and_inverted_ranges() {
        assert_eq!(resarea_area_idx(0x1000, 0x1000), 0);
        assert_eq!(resarea_area_idx(0x1000, 0x1008), 1);
        assert_eq!(resarea_area_idx(0x1000, 0x1040), 8);
        assert_eq!(resarea_area_idx(0x2000, 0x1000), 0);
    }

    /// ResourceArea yield seeds are deterministic, sensitive to all key inputs, and domain-separated.
    #[test]
    fn resarea_seed_is_deterministic_and_domain_separated() {
        let s1 = resarea_seed(0x8000_0012_000a_1a62, 3, 1_500_000);
        let s2 = resarea_seed(0x8000_0012_000a_1a62, 3, 1_500_000);
        assert_eq!(s1, s2);
        assert_eq!(s1, lockstep::seed(RESAREA_DOMAIN, 0x8000_0012_000a_1a62, 3, 1_500_000, 0, 0));
        assert_ne!(s1, resarea_seed(0x8000_0012_000a_1a62, 4, 1_500_000));
        assert_ne!(s1, resarea_seed(0x8000_0012_000a_1a63, 3, 1_500_000));
        assert_ne!(s1, resarea_seed(0x8000_0012_000a_1a62, 3, 1_500_001));
        assert_ne!(RESAREA_DOMAIN, DOMAIN);
        assert_ne!(resarea_seed(0x42, 0, 0), lockstep::seed(DOMAIN, 0x42, 0, 0, 0, 0));
    }

    /// MakeRealShip per-(step, zone) ordinals are independent across zones and reset on new ticks.
    #[test]
    fn mt_zone_ordinal_is_order_independent_across_zones_and_resets_per_tick() {
        mt_ord_reset();
        let z1 = 0x8000_0000_0003_eeb3;
        let z2 = 0x8000_0000_0002_1628;
        assert_eq!(mt_zone_ordinal(60554, z1), 0);
        assert_eq!(mt_zone_ordinal(60554, z2), 0);
        assert_eq!(mt_zone_ordinal(60554, z1), 1);
        assert_eq!(mt_zone_ordinal(60554, z2), 1);
        assert_eq!(mt_zone_ordinal(60555, z1), 0);
        let s0 = mt_seed(60554, z1, 0);
        let s1 = mt_seed(60554, z1, 1);
        assert_ne!(s0, s1);
        assert_ne!(s0, mt_seed(60554, z2, 0));
        assert_ne!(s0, mt_seed(60555, z1, 0));
        assert_ne!(MT_DOMAIN, DOMAIN);
        assert_ne!(MT_DOMAIN, RESAREA_DOMAIN);
    }
}

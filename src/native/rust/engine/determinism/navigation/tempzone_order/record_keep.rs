//! The region record (native_gate_tempzone_record). A create=1 request of code off the MoveWorker and the
//! main thread (the region pass's cell generation) is answered from the simulation, never from the published
//! view. In the synced region pass: 1. the live zone at the cell centre (FindZoneAt), 2. else the zone the
//! region made for this cell that is not in its sector yet, 3. else a new zone from X4's creator, recorded. A
//! request outside the synced pass, or whose park was not seen in time, takes the old way and is counted
//! (rec_unsynced=, rec_timeout=) and rowed. A request without a sector ID or position, a creator without a
//! zone, or a full record fails closed (stage record_*). The record is an open-addressed table (linear
//! probing, no tombstones) under a spin lock; it holds a reference to each zone.
use core::ffi::{CStr, c_void};

use x4::{Address, CText, Ordering};

use super::c_api::{
    issued, lockstep_mix, note_zone, pass_thread, record_active, record_create, record_owned, record_ready,
    record_stack, record_synced, release_ref, site_of, zone_at,
};
use super::rows_write::observe_row;
use super::state::STATE;
use super::types::{
    FindFn, MODE_ORDER, RECORD_CAP, RECORD_LIMIT, ROW_OTHER, ROW_TIMEOUT, ROW_UNSYNCED, Record,
    UNSYNCED_FRAMES,
};
use super::zones_check::{active_view, addref, bump, destroyed, live_sector, zone_kind_ok};
use crate::perf::sector_owner::safe::own_zone;

/// The zones one sweep round takes out under the lock (their references released after it).
const SWEEP_ROUND: usize = 64;

/// A copy of 16-byte aligned words, as X4's callers pass a vector.
#[repr(C, align(16))]
struct Aligned<const N: usize>([u32; N]);

/// Takes the spin lock (C's tz_record_enter).
pub fn enter() {
    while STATE.record.lock.compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst).is_err() {}
}

/// Frees the spin lock (C's tz_record_leave).
pub fn leave() {
    STATE.record.lock.swap(0, Ordering::SeqCst);
}

/// The park's state at a request: 1 synced, 0 not, 2 the park not seen in time (the tests' stand-in first).
fn synced() -> i32 {
    match STATE.tests.synced.get() {
        Some(test) => test(),
        None => record_synced(),
    }
}

/// A closed failure: the stage names it, failures= counts it.
fn fail(why: &'static CStr) {
    STATE.arm.stage.set(CText::of(why));
    bump(&STATE.asks.failures);
}

/// The first slot of (sector, position)'s probe.
fn home(sector: u64, position: &[u32; 3]) -> usize {
    let mut h = lockstep_mix(sector ^ u64::from_be_bytes(*b"X4LTZREC"));
    h = lockstep_mix(h ^ ((u64::from(position[0]) << 32) | u64::from(position[1])));
    h = lockstep_mix(h ^ u64::from(position[2]));
    (h & (RECORD_CAP as u64 - 1)) as usize
}

/// Under the lock: the slot of (sector, position) and true, or the empty slot that ends its probe and false;
/// None: full.
pub fn slot(entries: &[Record], sector: u64, position: &[u32; 3]) -> Option<(usize, bool)> {
    let mut i = home(sector, position);
    for _ in 0..RECORD_CAP {
        let r = &entries[i];
        if r.zone == 0 {
            return Some((i, false));
        }
        if r.sector == sector && r.position == *position {
            return Some((i, true));
        }
        i = (i + 1) & (RECORD_CAP - 1);
    }
    None
}

/// Under the lock: the entry at `i` out, the ones after it shifted back; its zone (the record's reference) is
/// returned for a release outside the lock.
pub fn remove_at(entries: &mut [Record], mut i: usize) -> i64 {
    let gone = entries[i].zone;
    let mut j = i;
    loop {
        j = (j + 1) & (RECORD_CAP - 1);
        if entries[j].zone == 0 {
            break;
        }
        let k = home(entries[j].sector, &entries[j].position);
        let stays = if i <= j { i < k && k <= j } else { i < k || k <= j };
        if stays {
            continue;
        }
        entries[i] = entries[j];
        i = j;
    }
    entries[i] = Record::EMPTY;
    let held = STATE.record.held.get();
    if held != 0 {
        STATE.record.held.set(held - 1);
    }
    gone
}

/// The record's zone of (sector, position) with a reference for the caller, 0 when none. synced: an entry
/// whose zone is in its sector or destroyed leaves the record (the live index answers for it now).
fn take(sector: u64, position: &[u32; 3], sector_object: Address, synced: bool) -> i64 {
    let mut zone = 0;
    let mut gone = 0;
    enter();
    STATE.record.entries.with_mut(|entries| {
        if let Some((i, true)) = slot(entries, sector, position) {
            let z = Address::new(entries[i].zone as usize);
            if destroyed(z) || (synced && live_sector(z) == sector_object) {
                if !destroyed(z) {
                    let owned = entries[i].owned != 0 || record_owned(sector, entries[i].zone);
                    bump(if owned { &STATE.record.owned } else { &STATE.record.nameless });
                }
                gone = remove_at(entries, i);
                bump(&STATE.record.dropped);
            } else {
                addref(z);
                zone = entries[i].zone;
            }
        }
    });
    leave();
    if gone != 0 {
        release_ref(&mut gone);
    }
    zone
}

/// A zone the region made, with a reference of the record's own (a known cell's older zone is released: the
/// newest wins); false: no room (the caller fails closed).
pub fn add(sector: u64, position: &[u32; 3], zone: i64) -> bool {
    let mut ok = true;
    let mut gone = 0;
    enter();
    STATE.record.entries.with_mut(|entries| {
        let at = slot(entries, sector, position);
        let found = matches!(at, Some((_, true)));
        if let Some((i, true)) = at {
            gone = entries[i].zone;
            entries[i].zone = 0;
        }
        let Some((i, _)) = at.filter(|_| found || STATE.record.held.get() < RECORD_LIMIT) else {
            ok = false;
            return;
        };
        addref(Address::new(zone as usize));
        entries[i].sector = sector;
        entries[i].position = *position;
        entries[i].owned = 0;
        entries[i].zone = zone;
        if !found {
            let held = STATE.record.held.get() + 1;
            STATE.record.held.set(held);
            if held > STATE.record.max.get() {
                STATE.record.max.set(held);
            }
        }
    });
    leave();
    if gone != 0 {
        release_ref(&mut gone);
    }
    ok
}

/// The zones of one sweep that joined their sector, given their created identities by sector and place: the region
/// thread made them, so their creation was noted off the MoveWorker and named nobody (world_created.h). Without a name
/// a join package can not say which zone a ship stands in.
fn name(joined: &mut [Record]) {
    joined.sort_unstable_by_key(|r| (r.sector, r.position));
    for r in joined {
        if r.owned != 0 {
            bump(&STATE.record.owned);
        } else if note_zone(Address::new(r.zone as usize)) {
            bump(&STATE.record.named);
        } else {
            bump(&STATE.record.nameless);
        }
    }
}

/// A zone whose sector has an owner while it is in the record gets no name, on any PC. Its owner finds it in its
/// sector a step after its making, the others only when the sector no longer stands still: two steps would be two
/// names. But one the owner alone has made, near its player, has a name: else nobody is told of it, nor of who flies into it.
fn mark() {
    enter();
    STATE.record.entries.with_mut(|entries| {
        for r in entries.iter_mut().filter(|r| r.zone != 0 && r.owned == 0) {
            r.owned = u32::from(record_owned(r.sector, r.zone));
        }
    });
    leave();
}

/// MoveWorker before every pathing pass, and at the stop with all: the zones in their sector (the live index
/// answers for them, and it holds them) or destroyed leave the record with its reference (dropped= counts them
/// unless all).
pub fn sweep(all: bool) {
    if STATE.record.held.get() == 0 {
        return;
    }
    bump(&STATE.record.sweeps);
    if !all {
        mark();
    }
    let mut joined = 0;
    loop {
        let mut gone = [0i64; SWEEP_ROUND];
        let mut n = 0;
        enter();
        STATE.record.entries.with_mut(|entries| {
            let mut i = 0;
            while i < RECORD_CAP && n < SWEEP_ROUND {
                let z = Address::new(entries[i].zone as usize);
                if !z.is_null() && (all || destroyed(z) || !live_sector(z).is_null()) {
                    if !all && !destroyed(z) && joined < RECORD_CAP {
                        STATE.record.joined.set_at(joined, entries[i]);
                        joined += 1;
                    }
                    gone[n] = remove_at(entries, i); // the next entry may have moved into i: look at i again
                    n += 1;
                    if !all {
                        bump(&STATE.record.dropped);
                    }
                    continue;
                }
                i += 1;
            }
        });
        leave();
        for zone in &mut gone[..n] {
            release_ref(zone);
        }
        if n < SWEEP_ROUND {
            break;
        }
    }
    STATE.record.joined.with_mut(|all| name(&mut all[..joined]));
}

/// Every zone out with its reference (the stop, a new arm).
pub fn clear() {
    sweep(true);
}

/// The record off, its counters and the first unsynced request's stack zero.
pub fn reset() {
    let record = &STATE.record;
    record.on.set(0);
    record.held.set(0);
    record.max.set(0);
    record.live.store(0, Ordering::SeqCst);
    record.kinds.store(0, Ordering::SeqCst);
    record.dropped.store(0, Ordering::SeqCst);
    record.unsynced.store(0, Ordering::SeqCst);
    record.sweeps.store(0, Ordering::SeqCst);
    record.timeout.store(0, Ordering::SeqCst);
    record.named.store(0, Ordering::SeqCst);
    record.nameless.store(0, Ordering::SeqCst);
    record.owned.store(0, Ordering::SeqCst);
    record.unsynced_depth.set(0);
    record.unsynced_tick.set(0);
    record.timeout_tick.set(0);
    record.unsynced_stack.store([0; UNSYNCED_FRAMES]);
}

/// Step 1: the live zone at the position, of a kind the stock lookup takes, in this sector; no reference.
fn live_zone(sector: Address, position: Address) -> i64 {
    let Some(find) = zone_at() else {
        fail(c"record_zone_at");
        return 0;
    };
    let mut at = Aligned([0u32; 4]);
    position.read_slice(&mut at.0);
    let mut found = 0i64;
    find(sector.as_c().cast(), &mut found, at.0.as_ptr().cast());
    if found == 0 {
        return 0;
    }
    let zone = Address::new(found as usize);
    if live_sector(zone) != sector || !zone_kind_ok(zone) {
        bump(&STATE.record.kinds);
        return 0;
    }
    found
}

/// Step 3: FUN_140785db0's create: the position with the identity rotation; the creator's zone. In a sector with an owner
/// the zone is this PC's alone (`own_zone`): X4's creator here is not the one that function hooks (tempzone_local).
fn make(sector: Address, position: Address) -> i64 {
    let one = 1.0f32.to_bits();
    let mut transform = Aligned([0, 0, 0, 0, one, 0, 0, 0, 0, one, 0, 0, 0, 0, one, 0]);
    position.read_slice(&mut transform.0[..4]);
    let mut made = 0i64;
    if let Some(create) = STATE.tests.create.get().or_else(record_create) {
        own_zone(sector.value(), || {
            create(sector.as_c().cast(), &mut made, transform.0.as_ptr().cast());
        });
    }
    made
}

/// The old way outside the synced pass: an earlier such request's recorded zone, else X4's lookup (a new zone
/// recorded); counted (rec_timeout= / rec_unsynced=, the first one's tick and stack) and rowed.
fn run_unsynced(ask: &Ask, original: Original, timeout: bool) -> *mut i64 {
    let kind = if timeout { ROW_TIMEOUT } else { ROW_UNSYNCED };
    if timeout {
        bump(&STATE.record.timeout);
        STATE.record.timeout_tick.set(issued());
    } else if bump(&STATE.record.unsynced) == 1 {
        STATE.record.unsynced_tick.set(issued());
        let depth = STATE.record.unsynced_stack.with_mut(record_stack);
        STATE.record.unsynced_depth.set(depth);
    }
    let held = take(ask.runtime, &ask.at, ask.sector, false);
    if held != 0 {
        ask.out.store_plain(held);
        bump(&STATE.pending.other_same);
        observe_row(kind, ask.sector, ask.position, ask.site, held, ask.thread);
        return ask.out.as_c().cast();
    }
    let result = core::ptr::with_exposed_provenance_mut(own_zone(ask.sector.value(), || {
        original(ask.sector.as_c().cast(), ask.out.as_c().cast(), ask.position.as_c().cast(), 1)
            .expose_provenance()
    }));
    let zone = ask.out.read::<i64>().unwrap_or(0);
    if zone != 0 && !active_view(Address::new(zone as usize)) {
        bump(&STATE.asks.other_made);
        if ask.thread == pass_thread() {
            bump(&STATE.asks.other_in_pass);
        }
        if !add(ask.runtime, &ask.at, zone) {
            fail(c"record_full");
        }
    }
    observe_row(kind, ask.sector, ask.position, ask.site, zone, ask.thread);
    result
}

/// FUN_140785db0 through the thunk (C's tz_find_fn, never NULL here).
pub type Original = extern "C" fn(*mut c_void, *mut i64, *const c_void, u8) -> *mut i64;

/// One request: the sector, its runtime ID, the cell centre's bits, the caller's return slot, the site and
/// the thread class.
struct Ask {
    /// The sector.
    sector: Address,
    /// Its runtime ID.
    runtime: u64,
    /// The position as asked.
    position: Address,
    /// The cell centre's bits.
    at: [u32; 3],
    /// The caller's return slot.
    out: Address,
    /// The request site.
    site: u32,
    /// The thread class.
    thread: u32,
}

/// A create=1 request of other code with the record on ('order'); `out` is the caller's empty return slot.
pub fn run(
    original: FindFn,
    ret: usize,
    sector: Address,
    out: Address,
    position: Address,
    thread: u32,
) -> *mut i64 {
    let original = original.expect("tz_record_run original");
    let site = site_of(ret);
    bump(&STATE.asks.other_creates);
    let runtime = if sector.is_null() { None } else { sector.offset(8).read::<u64>() };
    let mut at = [0u32; 3];
    let keyed = match runtime {
        Some(runtime) if runtime != 0 && !out.is_null() => position.read_slice(&mut at),
        _ => false,
    };
    if !keyed {
        fail(c"record_key");
        return original(sector.as_c().cast(), out.as_c().cast(), position.as_c().cast(), 1);
    }
    let ask = Ask { sector, runtime: runtime.unwrap_or(0), position, at, out, site, thread };
    let state = synced();
    if state != 1 {
        return run_unsynced(&ask, original, state == 2);
    }
    // 1. the simulation's zone at the cell centre
    let live = live_zone(sector, position);
    if live != 0 {
        addref(Address::new(live as usize)); // the reference the stock lookup gives (0x785d89..0x785d95)
        out.store_plain(live);
        bump(&STATE.record.live);
        return out.as_c().cast();
    }
    // 2. the zone the region made for this cell, not in its sector yet
    let held = take(ask.runtime, &at, sector, true);
    if held != 0 {
        out.store_plain(held);
        bump(&STATE.pending.other_same);
        return out.as_c().cast();
    }
    // 3. a new zone, recorded
    let made = make(sector, position);
    out.store_plain(made);
    if made == 0 {
        fail(c"record_create");
        return out.as_c().cast();
    }
    bump(&STATE.asks.other_made);
    if thread == pass_thread() {
        bump(&STATE.asks.other_in_pass);
    }
    observe_row(ROW_OTHER, sector, position, site, made, thread);
    if !add(ask.runtime, &at, made) {
        fail(c"record_full");
    }
    out.as_c().cast()
}

/// native_gate_tempzone_record: after the 'order' arm, same thread, before the first admitted frame, with
/// FindZoneAt and the creator pinned. 1 armed (a rerun: the active flag); 0 refused (the stage says why).
pub fn arm() -> i32 {
    if STATE.record.on.get() != 0 {
        return record_active() as i32;
    }
    if record_active() == 0 || issued() != 0 || !x4::gate::on_frame_thread() {
        STATE.arm.stage.set(CText::of(c"record_late"));
        return 0;
    }
    if STATE.arm.installed.raw() == 0 || STATE.arm.mode.get() != MODE_ORDER {
        STATE.arm.stage.set(CText::of(c"record_needs_order"));
        return 0;
    }
    if !record_ready() || (STATE.tests.create.get().is_none() && record_create().is_none()) {
        STATE.arm.stage.set(CText::of(c"record_pins"));
        return 0;
    }
    clear();
    reset();
    STATE.record.on.set(1);
    1
}

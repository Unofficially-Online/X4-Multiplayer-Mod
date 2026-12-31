//! At a join, refresh steering and spline avoidance contacts from the same poses on every client.
//! Walk the pathing manager once for each report and separately for writes, even beyond the sample cap.
//! SJOB: the session's published steering path jobs released after T (or a save with one pending declined).
use core::ffi::CStr;

use x4::c::{CVar, c_char};
use x4::data::{spline_flight_control_model as spline, steering_flight_control_model as steer};
use x4::sync::X4Lock;
use x4::{Address, image};

use super::agent_state::{AGENT_MODEL, SPLINE_VTABLE};
use super::c_api as c;
use super::path_capture::{self as path, AGENT_OWNER, PATH_BATCH, PATH_PENDING};
use super::shapes_flight::{PATH_LIST_MAX, STEER_VTABLE};
use super::x4_needs::{MODEL_OWNER, PATH_LINK};

/// Radar publication time in a steering model.
pub const STEER_TIME: usize = steer::OBSTACLES_TIME;
/// Cached contacts in a steering model.
pub const STEER_CONTACTS: usize = steer::OBSTACLES;
/// Radar publication time in a spline model.
pub const SPLINE_TIME: usize = spline::proposed::OBSTACLES_TIME;
/// Cached contacts in a spline model.
pub const SPLINE_CONTACTS: usize = spline::OBSTACLES_VECTOR;
/// Size of one cache entry including padding.
pub const CONTACT: usize = x4::data::avoidance_contact::proposed::SIZE as usize;
/// Largest vector the diagnostic will read.
pub const CONTACTS_MAX: usize = 4096;
/// Number of models the shared row buffer can hold.
pub const ITEMS: u32 = 512;
/// FNV-1a offset basis, including for an empty vector.
const BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// A steering model's pending async path job (C's JOIN_SJOB_AT).
pub const SJOB_AT: usize = steer::PATH_JOB;
/// A path job's published word, not 0 once the frame's drain computed it (C's JOIN_SJOB_DONE).
pub const SJOB_DONE: usize = 0x58;
/// The steering step whose instructions name the release list's lock, the list and the release (C's
/// JOIN_SJOB_STEP).
pub const SJOB_STEP: u32 = steer::function::STEP.rva;
/// walk's `forget` bit: the cache times to -1 (AVDC).
const FORGET_TIMES: i32 = 1;
/// walk's `forget` bit: the published steering jobs released (SJOB release).
const FORGET_JOBS: i32 = 2;
/// walk's `forget` bit: the pending steering jobs counted into join_sjob_pending (SJOB busy).
const COUNT_JOBS: i32 = 4;

/// The step's release: (list, list head, &model+0x388).
type ReleaseFn = extern "C" fn(Address, usize, Address) -> Address;

/// SJOB's sites: the step's lea of the lock (+0x8ef), lea of the list (+0x915) and call of the release (+0x91c),
/// or a test's stand-ins; None when the bytes are not those (C's join_sjob_sites).
pub fn sjob_sites() -> Option<(Address, Address, Address)> {
    let (mut lock, mut list, mut release) = (Address::NULL, Address::NULL, Address::NULL);
    if c::sjob_test_sites_c(&mut lock, &mut list, &mut release) != 0 {
        return Some((lock, list, release));
    }
    let reader = c::reader();
    let step = image::address(SJOB_STEP);
    let a = reader.read::<[u8; 7]>(step.offset(0x8ef))?;
    let b = reader.read::<[u8; 7]>(step.offset(0x915))?;
    let call = reader.read::<[u8; 5]>(step.offset(0x91c))?;
    if a[0] != 0x48 || a[1] != 0x8d || (a[2] & 0xc7) != 0x05 || b[0] != 0x48 || b[1] != 0x8d || b[2] != 0x0d {
        return None;
    }
    if call[0] != 0xe8 {
        return None;
    }
    let target = |at: usize, end: usize, disp: [u8; 4]| {
        step.offset(at + end).offset(i32::from_le_bytes(disp) as isize as usize)
    };
    let disp = |bytes: &[u8]| -> [u8; 4] { bytes.try_into().expect("4 displacement bytes") };
    Some((
        target(0x8ef, 7, disp(&a[3..7])),
        target(0x915, 7, disp(&b[3..7])),
        target(0x91c, 5, disp(&call[1..5])),
    ))
}

/// SJOB release: a steering model's published job handed to the step's release list, +0x388 cleared; an
/// unpublished one left and counted (C's join_sjob_drop).
fn sjob_drop(model: Address) {
    let reader = c::reader();
    let slot = model.offset(SJOB_AT);
    let Some(job) = reader.read::<usize>(slot).filter(|&job| job != 0) else { return };
    if reader.read::<u32>(Address::new(job).offset(SJOB_DONE)).is_none_or(|done| done == 0) {
        bump(&c::sjob_running);
        return;
    }
    let Some((lock, list, release)) = sjob_sites() else {
        bump(&c::sjob_refused);
        return;
    };
    X4Lock::at(lock).plain(|| match reader.read::<usize>(list).filter(|&head| head != 0) {
        Some(head) => {
            let release = release.as_c_fn::<ReleaseFn>().expect("the step's release");
            release(list, head, slot);
            slot.store_plain::<usize>(0);
            bump(&c::sjob_dropped);
        }
        None => bump(&c::sjob_refused),
    });
}

/// One more of a C counter.
fn bump(counter: &CVar<u64>) {
    counter.set(counter.get().wrapping_add(1));
}

/// Fold bytes into the contact digest in their original order.
fn fnv(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Replace the runtime ID with the portable key. Skip padding after the flags and the radius.
fn contact_hash(hash: u64, key: u64, entry: &[u8; CONTACT]) -> u64 {
    let hash = fnv(hash, &key.to_le_bytes());
    fnv(fnv(hash, &entry[8..10]), &entry[0x10..0x74])
}

/// Accept only whole entries in ascending bounds. Capacity does not participate in the digest.
fn count(begin: usize, end: usize) -> Option<u32> {
    let bytes = end.checked_sub(begin)?;
    (bytes.is_multiple_of(CONTACT) && bytes / CONTACT <= CONTACTS_MAX).then_some((bytes / CONTACT) as u32)
}

/// Unmapped contacts retain the runtime ID with bit 62 set. A zero contact also has this marker.
fn named(id: u64) -> u64 {
    let key = if id == 0 { None } else { c::keyed(id) };
    key.unwrap_or(id | (1 << 62))
}

/// Missing owners have key zero, distinct from a contact without a portable key.
fn owner_key(agent: Address) -> u64 {
    let reader = c::reader();
    reader
        .read::<Address>(agent.offset(AGENT_OWNER))
        .filter(|owner| !owner.is_null())
        .and_then(|owner| reader.read::<u64>(owner.offset(8)))
        .filter(|&id| id != 0)
        .map_or(0, named)
}

/// An invalid vector has count UINT_MAX. An unreadable contact contributes one question mark. Each read contact's
/// key and entry also go to the dock rows' notes (C's join_avdc_contact_note).
fn contacts(at: Address) -> (u32, u64) {
    let reader = c::reader();
    let Some([begin, end, _]) = reader.read::<[usize; 3]>(at) else {
        return (u32::MAX, BASIS);
    };
    let Some(n) = count(begin, end) else {
        return (u32::MAX, BASIS);
    };
    let mut hash = BASIS;
    for i in 0..n {
        let entry = Address::new(begin).offset(i as usize * CONTACT);
        if let Some(bytes) = reader.read::<[u8; CONTACT]>(entry) {
            let id = u64::from_le_bytes(bytes[..8].try_into().expect("contact ID"));
            let key = named(id);
            hash = contact_hash(hash, key, &bytes);
            c::avdc_contact_note_c(i, key, bytes.as_ptr());
        } else {
            hash = fnv(hash, b"?");
        }
    }
    (n, hash)
}

/// Where the steering or spline model of `agent` keeps when the radar had looked that its contacts are of, and the contacts. None:
/// it is flown by another model, or by none.
fn cache_of(agent: Address) -> Option<[Address; 2]> {
    let reader = c::reader();
    let model = reader.read::<Address>(agent.offset(AGENT_MODEL)).filter(|at| !at.is_null())?;
    let vt = reader.read::<usize>(model).filter(|&vt| vt >= image::base() as usize)?;
    let cache = match image::rva900_of(Address::new(vt)) as u32 {
        STEER_VTABLE => [STEER_TIME, STEER_CONTACTS],
        SPLINE_VTABLE => [SPLINE_TIME, SPLINE_CONTACTS],
        _ => return None,
    };
    Some(cache.map(|at| model.offset(at)))
}

/// How many contacts the steering or spline model of `agent` has cached and one hash of them, as in the rows here. None: see
/// `cache_of`.
pub fn contacts_of(agent: Address) -> Option<(u32, u64)> {
    cache_of(agent).map(|[_, vector]| contacts(vector))
}

/// The bits of the time the radar had looked that these contacts are of. None: see `cache_of`.
pub fn looked_of(agent: Address) -> Option<u64> {
    cache_of(agent).and_then(|[time, _]| c::reader().read::<u64>(time))
}

/// `each` gets the runtime ID and the whole entry of each of these contacts, in X4's order.
pub fn each_contact(agent: Address, mut each: impl FnMut(u64, &[u8; CONTACT])) {
    let reader = c::reader();
    let vector = cache_of(agent).and_then(|[_, vector]| reader.read::<[usize; 3]>(vector));
    let Some((begin, n)) = vector.and_then(|[begin, end, _]| Some((begin, count(begin, end)?))) else {
        return;
    };
    for i in 0..n as usize {
        if let Some(bytes) = reader.read::<[u8; CONTACT]>(Address::new(begin + i * CONTACT)) {
            each(u64::from_le_bytes(bytes[..8].try_into().expect("contact ID")), &bytes);
        }
    }
}

/// Accumulate a bounded diagnostic sample independently of what the walk must change.
struct Walk {
    /// Nonzero when invalidating cache times.
    forget: i32,
    /// None for a write-only walk, otherwise the number of items already stored.
    items: Option<u32>,
}

impl Walk {
    /// Accept only a steering or spline model linked back to this agent.
    fn model(&mut self, agent: Address) -> Option<()> {
        let reader = c::reader();
        if agent.is_null() {
            return None;
        }
        let model = reader.read::<Address>(agent.offset(AGENT_MODEL)).filter(|at| !at.is_null())?;
        let vt = reader.read::<usize>(model)?;
        if vt < image::base() as usize || reader.read::<Address>(model.offset(MODEL_OWNER))? != agent {
            return None;
        }
        let kind = image::rva900_of(Address::new(vt)) as u32;
        let (time, vector) = match kind {
            STEER_VTABLE => (STEER_TIME, STEER_CONTACTS),
            SPLINE_VTABLE => (SPLINE_TIME, SPLINE_CONTACTS),
            _ => return None,
        };
        let steering = kind == STEER_VTABLE;
        let at = model.offset(time);
        if let Some(i) = self.items.filter(|&i| i < ITEMS) {
            let key = owner_key(agent);
            let stamp = reader.read::<u64>(at).unwrap_or(u64::MAX);
            let (n, hash) = contacts(model.offset(vector));
            c::avdc_store_c(i, key, stamp, hash, n, kind);
            if steering {
                // JOIN_AVDC_DOCK / _CONT: a docking steering model's row (avoidance.h, both builds)
                c::avdc_dock_sample_c(model, key, n);
            }
            self.items = Some(i + 1);
        }
        if self.forget & FORGET_TIMES != 0 && c::poke(at, &(-1.0f64).to_le_bytes()) != 0 {
            c::avdc_forgot.set(c::avdc_forgot.get().wrapping_add(1));
        }
        if self.forget & FORGET_JOBS != 0 && steering && c::sjob_on.get() == 2 {
            sjob_drop(model);
        }
        if self.forget & COUNT_JOBS != 0
            && steering
            && reader.read::<usize>(model.offset(SJOB_AT)).is_some_and(|job| job != 0)
        {
            c::sjob_pending.set(c::sjob_pending.get().wrapping_add(1));
        }
        Some(())
    }

    /// Stop at a broken link or the declared count, then continue with the next list.
    fn list(&mut self, sentinel: usize, count: u64) -> u32 {
        if sentinel == 0 || count > u64::from(PATH_LIST_MAX) {
            return 0;
        }
        let reader = c::reader();
        let Some(mut node) = reader.read::<usize>(Address::new(sentinel).offset(PATH_LINK)) else {
            return 0;
        };
        let mut models = 0;
        for _ in 0..count {
            if node == 0 || node == sentinel {
                break;
            }
            let at = Address::new(node);
            let slot = at.offset(x4::data::pathing_batch_node::proposed::AGENT.offset);
            let Some(agent) = reader.read::<Address>(slot) else {
                break;
            };
            let Some(next) = reader.read::<usize>(at.offset(PATH_LINK)) else {
                break;
            };
            models += u32::from(self.model(agent).is_some());
            node = next;
        }
        models
    }

    /// The two batch vectors precede the pending agents in the report.
    fn manager(&mut self, manager: Address) -> u32 {
        let mut models = 0u32;
        for v in 0..2 {
            let Some((begin, batches)) = path::vector(manager, v) else {
                continue;
            };
            for b in 0..batches {
                let at = begin.wrapping_add(b as usize * PATH_BATCH);
                if let Some((sentinel, count)) = path::batch_members(at) {
                    models = models.wrapping_add(self.list(sentinel, count));
                }
            }
        }
        let reader = c::reader();
        let pending = manager.offset(PATH_PENDING);
        if let Some(count) = reader.read::<u64>(pending)
            && let Some(sentinel) = reader.read::<usize>(pending.offset(8))
        {
            models = models.wrapping_add(self.list(sentinel, count));
        }
        models
    }
}

/// Count every supported model. A caller requesting rows also gets the bounded item count.
pub fn walk(forget: i32, nitems: Option<&mut u32>) -> u32 {
    let manager = path::manager();
    let mut walk = Walk { forget, items: nitems.as_ref().map(|_| 0) };
    if nitems.is_some() {
        c::avdc_docks_clear_c();
    }
    let models = if manager.is_null() { 0 } else { walk.manager(manager) };
    if let Some(out) = nitems {
        *out = walk.items.unwrap_or(0);
    }
    models
}

/// Sort and print through the shared C formatter so equal keys keep the same order in both builds.
fn snapshot(tick: u64, phase: &CStr) {
    snapshot_named(tick, phase.as_ptr());
}

/// As snapshot, with C's phase text.
fn snapshot_named(tick: u64, phase: *const c_char) {
    let mut items = 0;
    let models = walk(0, Some(&mut items));
    c::avdc_report_c(tick, phase, items, models);
}

/// At T the session reports first, then forgets the times (AVDC) and releases the published steering jobs
/// (SJOB release). At T+1 it only reports, and arms the rows after T+2. Discard a missed boundary.
pub fn boundary(completed: u64) {
    let at = c::avdc_at.get();
    if at == 0 {
        return;
    }
    if completed == at {
        snapshot(completed, c"t");
        let what = if c::avdc_on.get() != 0 { FORGET_TIMES } else { 0 }
            | if c::sjob_on.get() == 2 { FORGET_JOBS } else { 0 };
        if what != 0 {
            c::avdc_models_seen.set(u64::from(walk(what, None)));
        }
    } else if completed == at.wrapping_add(1) {
        snapshot(completed, c"t1");
        c::avdc_t2.set(at.wrapping_add(2));
        c::avdc_at.set(0);
    } else if completed > at.wrapping_add(1) {
        c::avdc_at.set(0);
    }
}

/// A session client after T+2: the rows once more.
pub fn t2_rows(completed: u64) {
    let t2 = c::avdc_t2.get();
    if t2 == 0 || completed != t2 {
        if t2 != 0 && completed > t2 {
            c::avdc_t2.set(0);
        }
        return;
    }
    snapshot(completed, c"t2");
    c::avdc_t2.set(0);
}

/// SJOB busy: the steering models with a pending path job now (the capture's test at T).
pub fn sjob_count() -> u32 {
    c::sjob_pending.set(0);
    walk(COUNT_JOBS, None);
    c::sjob_pending.get()
}

/// The joiner reports after invalidating the load's times, after STEER and SPLM have been restored.
pub fn admit(tick: u64) {
    if c::avdc_on.get() != 0 {
        c::avdc_models_seen.set(u64::from(walk(1, None)));
    }
    snapshot(tick, c"a");
}

/// Report the joiner's first two replayed steps (phases t1, t2) without changing its fresh cache.
pub fn joiner_t1(completed: u64, phase: *const c_char) {
    snapshot_named(completed, phase);
}

/// The contact digest reads the portable id and the entry bytes, never the padding.
#[test]
fn contact_digest_uses_the_portable_id_and_ignores_padding() {
    let mut entry = [0u8; CONTACT];
    entry[8] = 1;
    for (i, byte) in entry.iter_mut().enumerate().take(0x74).skip(0x10) {
        *byte = i as u8;
    }
    let hash = contact_hash(BASIS, 0x107001, &entry);
    assert_eq!(hash, 0x1f41_4472_0871_2099);
    entry[0] = 1;
    entry[10] = 2;
    entry[0x74] = 3;
    assert_eq!(contact_hash(BASIS, 0x107001, &entry), hash);
    assert_ne!(contact_hash(BASIS, 0x107002, &entry), hash);
    entry[0x20] ^= 1;
    assert_ne!(contact_hash(BASIS, 0x107001, &entry), hash);
}

/// A contact range must be ordered, whole entries and within the maximum count.
#[test]
fn contact_bounds_reject_reversed_partial_and_oversized_vectors() {
    assert_eq!(count(16, 16), Some(0));
    assert_eq!(count(16, 0), None);
    assert_eq!(count(0, CONTACT + 1), None);
    assert_eq!(count(0, CONTACT * CONTACTS_MAX), Some(4096));
    assert_eq!(count(0, CONTACT * (CONTACTS_MAX + 1)), None);
}

//! Published component views and the radar worker at the saver's tick boundary.

use x4::data::{component, gravidar, sector};
use x4::image;
use x4::{Address, Row};

use super::super::radar_capture::{self, GRAV_SECTOR_VT, VIEW_POSE, VIEW_SLOTS};
use super::super::radar_units;
use super::super::records::{
    GRAVS_CURSOR, GRAVS_LISTED, GRAVS_SECTOR, GRAVS_SEEN, GRAVS_UNMAPPED, GravsRecord, VIEWF_INFLIGHT,
    ViewfRecord, ViewmRecord, ViewpRecord,
};
use super::super::views_weapons::{VIEW_ATTENTION, VIEW_FLAGS};
use super::super::x4_needs::GRAV_BUCKETS;
use super::super::zone_tables::ZONE_VTABLE;
use super::{Tables, add, c_api, object_at, resolve};

/// Where a view block's published motion starts: the velocity +0x50 and the angular velocity +0x60 (C's
/// JOIN_VIEWM_AT).
pub const VIEWM_AT: usize = 0x50;
/// The motion's bytes (C's JOIN_VIEWM_BYTES).
pub const VIEWM_BYTES: usize = 0x20;
/// A motion of zeros (C's static zero block).
const STILL: [u8; VIEWM_BYTES] = [0; VIEWM_BYTES];

/// Settled poses sort by portable ID, with no duplicate removal.
pub fn viewp_order(a: &ViewpRecord, b: &ViewpRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// Look up every object, including unkeyed entries, and put the published view first.
fn views(t: Tables, i: u32, current: u32) -> Option<(u64, [Address; 2])> {
    let (runtime, portable) = t.id(i);
    let o = c_api::object(runtime);
    if o.is_null() || portable == 0 {
        return None;
    }
    let stride = component::VIEW_CACHE_STRIDE;
    let slots = [current, current ^ 1].map(|v| o.offset(VIEW_SLOTS + v as usize * stride));
    Some((portable, slots))
}

/// Both pointer reads precede either null test.
fn poses(slots: [Address; 2]) -> Option<[Address; 2]> {
    let reader = c_api::reader();
    Some([reader.read(slots[0].offset(VIEW_POSE))?, reader.read(slots[1].offset(VIEW_POSE))?])
}

/// Equal, readable published poses. Preserve the bytes, including float representations.
fn settled([a, b]: [Address; 2]) -> Option<[u8; 64]> {
    if a.is_null() || b.is_null() {
        return None;
    }
    let reader = c_api::reader();
    let pose = reader.read::<[u8; 64]>(a)?;
    (pose == reader.read::<[u8; 64]>(b)?).then_some(pose)
}

/// A published pose is carried only under a zone parent in the current view.
fn zone_pose(slots: [Address; 2]) -> Option<[u8; 64]> {
    let parent = object_at(slots[0])?;
    if c_api::reader().read::<Address>(parent)? != image::address(ZONE_VTABLE) {
        return None;
    }
    settled(poses(slots)?)
}

/// Capture settled poses and leave the original prefix unsorted on allocation failure.
pub fn capture_viewp(t: Tables) {
    let current = radar_capture::view_index();
    let mut cap = 0;
    for i in 0..t.id_count() {
        let Some((portable, slots)) = views(t, i, current) else { continue };
        let Some(pose) = zone_pose(slots) else { continue };
        if !t.push_viewp(&mut cap, &ViewpRecord { portable, pose }) {
            return;
        }
    }
    t.sort_viewp();
}

/// VIEWM records sort by portable ID.
pub fn viewm_order(a: &ViewmRecord, b: &ViewmRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// An object's motion block of view `v` (the block its view slot's pose pointer names); None without one (C's
/// join_viewm_block).
fn motion_block(object: Address, v: u32) -> Option<Address> {
    if object.is_null() {
        return None;
    }
    object_at(object.offset(VIEW_SLOTS + v as usize * component::VIEW_CACHE_STRIDE + VIEW_POSE))
        .map(|pose| pose.offset(VIEWM_AT))
}

/// VIEWM's saver: every keyed component whose two view blocks hold a motion that is not all zero, the current
/// view's first; nothing while the switch is off. Leaves the original prefix unsorted on allocation failure.
pub fn capture_viewm(t: Tables) {
    if c_api::viewm_on.get() == 0 {
        return;
    }
    let current = radar_capture::view_index();
    let mut cap = 0;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        let object = if portable == 0 { Address::NULL } else { c_api::object(runtime) };
        if object.is_null() {
            continue;
        }
        let mut r = ViewmRecord { portable, motion: [STILL; 2] };
        let mut any = false;
        for (rel, motion) in r.motion.iter_mut().enumerate() {
            let Some(m) = motion_block(object, current ^ rel as u32) else { continue };
            if c_api::reader().read_into(m, motion) && *motion != STILL {
                any = true;
            }
        }
        if !any {
            continue;
        }
        if !t.push_viewm(&mut cap, &r) {
            return;
        }
    }
    t.sort_viewm();
}

/// One view's motion written where it differs, counted (C's join_viewm_put).
fn put_motion(m: Option<Address>, want: &[u8; VIEWM_BYTES]) {
    let mut own = STILL;
    let Some(m) = m.filter(|&m| c_api::reader().read_into(m, &mut own)) else {
        add(&c_api::viewm_missing);
        return;
    };
    if own == *want {
        add(&c_api::viewm_equal);
    } else if c_api::poke(m, want) != 0 {
        add(&c_api::viewm_written);
    } else {
        add(&c_api::viewm_missing);
    }
}

/// VIEWM at the admission (after VIEWP): each record's motion into its views (the current one first), zeros where
/// the session had no record (only when the package has VIEWM); poses stay GRAVP's and VIEWP's. Row JOIN_VIEWM.
pub fn admit_viewm(s: Tables, mine: Tables) {
    for counter in [&c_api::viewm_written, &c_api::viewm_equal, &c_api::viewm_zeroed, &c_api::viewm_missing] {
        counter.set(0);
    }
    let records = s.viewm();
    if c_api::viewm_on.get() != 0 && !records.is_empty() {
        let current = radar_capture::view_index();
        for r in records {
            let object = resolve(mine, r.portable);
            if object.is_null() {
                add(&c_api::viewm_missing);
                continue;
            }
            for (rel, want) in r.motion.iter().enumerate() {
                put_motion(motion_block(object, current ^ rel as u32), want);
            }
        }
        for i in 0..mine.id_count() {
            // the session's zero motion where it has no record
            let (runtime, portable) = mine.id(i);
            if portable == 0 || records.binary_search_by_key(&portable, |r| r.portable).is_ok() {
                continue;
            }
            let object = c_api::object(runtime);
            for v in 0..2 {
                let Some(m) = motion_block(object, v) else { continue };
                let mut own = STILL;
                if c_api::reader().read_into(m, &mut own) && own != STILL && c_api::poke(m, &STILL) != 0 {
                    add(&c_api::viewm_zeroed);
                }
            }
        }
    }
    let mut out = [0; 256];
    let mut row = Row::begin(&mut out);
    row.append_text("[X4LAN] NATIVE_GATE JOIN_VIEWM on=")
        .append_int(c_api::viewm_on.get())
        .append_text(" records=")
        .append_uint(records.len() as u32)
        .append_text(" written=")
        .append_u64(c_api::viewm_written.get())
        .append_text(" equal=")
        .append_u64(c_api::viewm_equal.get())
        .append_text(" zeroed=")
        .append_u64(c_api::viewm_zeroed.get())
        .append_text(" missing=")
        .append_u64(c_api::viewm_missing.get());
    let n = row.append_text("\r\n").finish();
    c_api::admission_note(&out[..n]);
}

/// An unreadable pointer pair proves nothing. Unreadable bytes behind two live pointers count as motion.
fn pose_differs(slots: [Address; 2]) -> bool {
    let Some([a, b]) = poses(slots) else { return false };
    if a.is_null() || b.is_null() {
        return a.is_null() != b.is_null();
    }
    settled([a, b]).is_none()
}

/// Read the two flag words before the two attention words. Check poses only when both pairs agree.
fn flags(portable: u64, slots: [Address; 2]) -> Option<ViewfRecord> {
    let reader = c_api::reader();
    let pair = |offset| -> Option<[u32; 2]> {
        Some([reader.read(slots[0].offset(offset))?, reader.read(slots[1].offset(offset))?])
    };
    let flags = pair(VIEW_FLAGS)?;
    let mut attention = pair(VIEW_ATTENTION)?;
    if flags[0] != flags[1] || attention[0] != attention[1] || pose_differs(slots) {
        attention[1] |= VIEWF_INFLIGHT;
    }
    Some(ViewfRecord { portable, flags, attention })
}

/// Publish the two views in current, alternate order even for components outside a zone.
pub fn capture_viewf(t: Tables) {
    let current = radar_capture::view_index();
    let mut cap = 0;
    for i in 0..t.id_count() {
        let Some((portable, slots)) = views(t, i, current) else { continue };
        let Some(record) = flags(portable, slots) else { continue };
        if !t.push_viewf(&mut cap, &record) {
            return;
        }
    }
    t.sort_viewf();
}

/// Walk each tree under its own lock, releasing it even when the walk fails.
fn capture_units(t: Tables, worker: Address) {
    let stride = gravidar::proposed::BUCKET_LOCK_STRIDE;
    for b in 0..GRAV_BUCKETS {
        let lock = worker.offset(gravidar::BUCKET_LOCKS + (b * stride) as usize);
        let tree = worker.offset(gravidar::BUCKET_TREES + (b * gravidar::BUCKET_TREE_STRIDE) as usize);
        c_api::grav_lock(lock, true);
        let ok = radar_units::grav_tree(t, tree);
        c_api::grav_lock(lock, false);
        if !ok {
            c_api::count_grav_fault();
            break;
        }
    }
}

/// An unreadable, null or unkeyed source keeps its place in the vector.
fn source_key(slot: Address) -> u64 {
    let Some(o) = object_at(slot) else { return 0 };
    match c_api::reader().read::<u64>(o.offset(component::RUNTIME_ID.offset)) {
        Some(id) if id != 0 => c_api::portable_key(id),
        _ => 0,
    }
}

/// A bad vector skips just that list. A failed append stops the entire capture.
fn capture_sources(t: Tables, worker: Address, cap: &mut u32) -> bool {
    let vectors = [gravidar::PENDING_ACTIVE_SOURCES, gravidar::PENDING_REMOVED_SOURCES];
    for (kind, offset) in vectors.into_iter().enumerate() {
        let Some((begin, count)) = radar_capture::grav_vector(worker.offset(offset)) else {
            c_api::count_grav_fault();
            continue;
        };
        for index in 0..count as u32 {
            let portable = source_key(Address::new(begin).offset(index as usize * 8));
            let flags = if portable == 0 { GRAVS_UNMAPPED } else { 0 };
            let r = GravsRecord { portable, value: 0, kind: kind as u32, index, flags, reserved: 0 };
            if !t.push_gravs(cap, &r) {
                c_api::count_grav_fault();
                return false;
            }
        }
    }
    true
}

/// Only field sectors have a deadline. A failed class or field read simply skips the entry.
fn field_sector(entry: Address) -> Option<Address> {
    let sector = object_at(entry)?;
    let reader = c_api::reader();
    if reader.read::<Address>(sector)? != image::address(GRAV_SECTOR_VT) {
        return None;
    }
    (reader.read::<u8>(sector.offset(sector::HAS_GRAVIDAR_FIELD))? != 0).then_some(sector)
}

/// A field sector whose deadline or runtime ID cannot be read counts as a fault.
fn deadline(o: Address, index: u32) -> Option<GravsRecord> {
    let reader = c_api::reader();
    let mut value = reader.read(o.offset(sector::RADAR_FACTOR_DUE))?;
    let id = reader.read(o.offset(component::RUNTIME_ID.offset))?;
    let portable = if id == 0 { 0 } else { c_api::portable_key(id) };
    let mut flags = 0;
    if portable == 0 {
        flags |= GRAVS_UNMAPPED;
        value = 0;
    }
    if radar_units::gdl_seen(id) {
        flags |= GRAVS_SEEN;
    }
    Some(GravsRecord { portable, value, kind: GRAVS_SECTOR, index, flags, reserved: 0 })
}

/// Keep original sector indices. A bad span or full table still allows cursor capture and sorting.
fn capture_sectors(t: Tables, worker: Address, cap: &mut u32) -> Option<()> {
    let at = worker.offset(gravidar::SECTOR_LIST);
    let [begin, end] = c_api::reader().read::<[usize; 2]>(at)?;
    let stride = gravidar::SECTOR_ENTRY_SIZE as usize;
    let span = end.checked_sub(begin)?;
    if span % stride != 0 || span / stride > 65_536 {
        return None;
    }
    for (i, entry) in (begin..end).step_by(stride).enumerate() {
        let Some(o) = field_sector(Address::new(entry)) else { continue };
        let Some(r) = deadline(o, i as u32) else {
            c_api::count_grav_fault();
            continue;
        };
        if !t.push_gravs(cap, &r) {
            return None;
        }
    }
    Some(())
}

/// Drop whole runs of duplicate owners and retain contacts only for the remaining units.
fn filter_units(t: Tables) {
    let (units, contacts) = t.sorted_radar();
    let (mut i, mut keep) = (0, 0);
    while i < units.len() {
        let mut end = i + 1;
        while end < units.len() && units[end].portable == units[i].portable {
            end += 1;
        }
        if end == i + 1 {
            units[keep] = units[i];
            keep += 1;
        } else {
            c_api::dropped_units((end - i) as u32);
        }
        i = end;
    }
    if keep == units.len() {
        return;
    }
    let mut n = 0;
    for i in 0..contacts.len() {
        if units[..keep].binary_search_by_key(&contacts[i].portable, |r| r.portable).is_ok() {
            contacts[n] = contacts[i];
            n += 1;
        }
    }
    t.set_radar_counts(keep as u32, n as u32);
}

/// Capture radar units, sources, deadlines and next cursor before neighbours, poses and queued scans.
pub fn capture_grav(t: Tables) {
    let worker = radar_capture::grav_worker();
    c_api::reset_radar();
    if worker.is_null() {
        c_api::count_grav_fault();
        return;
    }
    capture_units(t, worker);
    let mut cap = 0;
    if !capture_sources(t, worker, &mut cap) {
        return;
    }
    if capture_sectors(t, worker, &mut cap).is_none() {
        c_api::count_grav_fault();
    }
    if let Some((index, value)) = c_api::next_cursor() {
        let r = GravsRecord { portable: 0, value, kind: GRAVS_CURSOR, index, flags: 0, reserved: 0 };
        // Behind it the sectors of its round: the joiner's load may list one more.
        let listed = c_api::round_keys().zip(0..).map(|(portable, index)| GravsRecord {
            portable,
            value: 0,
            kind: GRAVS_LISTED,
            index,
            flags: 0,
            reserved: 0,
        });
        if !core::iter::once(r).chain(listed).all(|r| t.push_gravs(&mut cap, &r)) {
            c_api::count_grav_fault();
        }
    }
    filter_units(t);
    radar_units::capture_gravn(t, worker);
    radar_capture::capture_gravp(t);
    radar_units::capture_gravq(t, worker);
}

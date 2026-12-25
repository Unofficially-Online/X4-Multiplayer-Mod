//! The radar's saver parts (session/join/join_world/radar.h): the Gravidar worker, GRAV's and GRAVC's orders, a
//! contact vector and one unit's contact list into GRAVC, the current view's index, and GRAVP (the published poses
//! of the radar's objects and their ancestors below the sector). Every X4 read goes through the join's reader.
//! Kept C, reached by import: the test worker and the lock / lookup pointers, the contact ID buffer join_grav_ids
//! (the admission and join_watch read it by name), the GRAVP object list, every counter and capacity.
use x4::Address;
use x4::c::*;
use x4::image;

use super::c_api::{self, Tables};
use super::records::*;
use super::shapes_census::gravp_order;
use super::solver_capture::PARENT;

/// The Gravidar worker's global (C's JOIN_GRAV_WORKER).
pub const GRAV_WORKER: u32 = x4::data::gravidar::global::INSTANCE.rva;
/// The Gravidar worker's vtable (C's JOIN_GRAV_WORKER_VT).
pub const GRAV_WORKER_VT: u32 = x4::data::gravidar::global::VTABLE.rva;
/// The most contacts one vector may hold (C's JOIN_GRAV_CONTACTS_MAX).
pub const GRAV_CONTACTS_MAX: u64 = 65_536;
/// U::Sector's vtable: the walk up a unit's owners stops there (C's JOIN_GRAV_SECTOR_VT).
pub const GRAV_SECTOR_VT: u32 = x4::data::sector::global::VTABLE.rva;
/// GRAVC: a destroyed contact the joiner keeps for the next scan to remove (C's JOIN_GRAVC_DEAD).
pub const GRAVC_DEAD: u32 = 2;
/// g_ComponentViewCacheIndex: the view the main thread reads (C's JOIN_VIEW_INDEX).
pub const VIEW_INDEX: u32 = x4::data::component::global::VIEW_CACHE_INDEX.rva;
/// The component view cache: one block per view (C's JOIN_VIEW_SLOTS) ...
pub const VIEW_SLOTS: usize = 0xe0;
/// ... its pose pointer at +0x28 (C's JOIN_VIEW_POSE).
pub const VIEW_POSE: usize = 0x28;
/// The stride from one view's block to the next.
const VIEW_STRIDE: usize = 0x80;
/// The depth of a unit's owners GRAVP notes at most.
const NOTE_DEPTH: u32 = 8;

/// The Gravidar worker (a test's synthetic one when set), NULL when absent or of another vtable (C's
/// join_grav_worker).
pub fn grav_worker() -> Address {
    let reader = c_api::reader();
    let mut worker = c_api::grav_worker_test();
    if worker == 0 {
        match reader.read::<usize>(image::address(GRAV_WORKER)) {
            Some(w) => worker = w,
            None => return Address::NULL,
        }
    }
    let want = image::address(GRAV_WORKER_VT).value();
    let ok = worker != 0 && reader.read::<usize>(Address::new(worker)) == Some(want);
    if ok { Address::new(worker) } else { Address::NULL }
}

/// GRAV's order: by portable ID (C's join_grav_cmp).
pub fn grav_order(a: &GravRecord, b: &GravRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// GRAVC's order: by portable ID, list, index (C's join_gravc_cmp).
pub fn gravc_order(a: &GravcRecord, b: &GravcRecord) -> i32 {
    (a.portable, a.list, a.index).cmp(&(b.portable, b.list, b.index)) as i32
}

/// A vector {begin, end, capacity} of 8-byte entries: (begin, count), None when unreadable or implausible (C's
/// join_grav_vector).
pub fn grav_vector(at: Address) -> Option<(usize, u64)> {
    let mut bytes = [0u8; 24];
    if !c_api::reader().read_into(at, &mut bytes) {
        return None;
    }
    let word = |k: usize| usize::from_le_bytes(bytes[8 * k..8 * k + 8].try_into().unwrap_or_default());
    let v = [word(0), word(1), word(2)];
    let bad = v[1] < v[0]
        || v[2] < v[1]
        || (v[1] - v[0]) & 7 != 0
        || (v[2] - v[0]) & 7 != 0
        || (v[0] == 0 && (v[1] != 0 || v[2] != 0))
        || (v[1] - v[0]) / 8 > GRAV_CONTACTS_MAX as usize;
    if bad { None } else { Some((v[0], ((v[1] - v[0]) / 8) as u64)) }
}

/// One list of a unit into GRAVC (the session's order) and its count in `r`. False: unreadable (counted, the
/// record keeps what was read) (C's join_grav_list).
pub fn grav_list(t: Tables, r: &mut GravRecord, list: u32, at: Address) -> bool {
    if at.is_null() {
        return true;
    }
    let Some((begin, n)) = grav_vector(at) else {
        return false;
    };
    let ids_at = c_api::grav_ids();
    let bytes = slice_mut(ids_at.cast::<u8>(), n as usize * 8);
    if n != 0 && !c_api::reader().read_into(Address::new(begin), bytes) {
        return false;
    }
    let ids = slice(ids_at.cast_const(), n as usize);
    for (i, &id) in ids.iter().enumerate() {
        let index = i as u32;
        let mut c = GravcRecord { portable: r.portable, list, index, contact: 0, flags: 0, reserved: 0 };
        let dead = id != 0 && c_api::object(id).is_null();
        c.contact = if id != 0 && !dead { c_api::portable_key(id) } else { 0 };
        if dead {
            c.contact = id;
            c.flags = GRAVC_DEAD;
            c_api::count_grav_dead();
        } else if c.contact == 0 {
            c.flags = GRAVC_UNMAPPED;
        }
        if !t.push_gravc(&c) {
            return false;
        }
    }
    r.count[list as usize] = n as u32;
    true
}

/// The view the main thread reads, 0 when unreadable or out of range (C's join_view_index).
pub fn view_index() -> u32 {
    c_api::reader().read::<u32>(image::address(VIEW_INDEX)).filter(|&v| v < 2).unwrap_or(0)
}

/// GRAVP: the noted objects (deduplicated) with both views' poses relative to the current view, sorted by C's qsort
/// and one per (portable ID, rel); the object list freed (C's join_capture_gravp).
pub fn capture_gravp(t: Tables) {
    let reader = c_api::reader();
    let cur = view_index();
    let objects = c_api::gravp_objects();
    if objects.len() > 1 {
        objects.sort_unstable();
    }
    c_api::gravp_capacity_reset();
    'objects: for i in 0..objects.len() {
        if i != 0 && objects[i] == objects[i - 1] {
            continue;
        }
        let link = Address::new(objects[i]);
        let key = match reader.read::<u64>(link.offset(8)) {
            Some(runtime) if runtime != 0 => c_api::portable_key(runtime),
            _ => 0,
        };
        if key == 0 {
            c_api::count_grav_unmapped();
            continue;
        }
        for rel in 0..2u32 {
            let mut r = GravpRecord { portable: key, rel, flags: 0, pose: [0; 0x40] };
            let slot = VIEW_SLOTS + (cur ^ rel) as usize * VIEW_STRIDE + VIEW_POSE;
            let Some(pose) = reader.read::<usize>(link.offset(slot)) else {
                c_api::count_grav_fault();
                continue;
            };
            if pose != 0 {
                if !reader.read_into(Address::new(pose), &mut r.pose) {
                    c_api::count_grav_fault();
                    continue;
                }
                r.flags = GRAVP_PRESENT;
            }
            if !t.push_gravp(&r) {
                c_api::count_grav_fault();
                continue 'objects;
            }
        }
    }
    c_api::gravp_objects_drop();
    if t.gravp_mut().is_empty() {
        return;
    }
    t.sort_gravp();
    let gravp = t.gravp_mut();
    let (mut k, mut i) = (0usize, 0usize);
    while i < gravp.len() {
        if k == 0 || gravp_order(&gravp[k - 1], &gravp[i]) != 0 {
            gravp[k] = gravp[i];
            k += 1;
        }
        i += 1;
    }
    t.set_gravp_count(k as u32);
}

/// A unit's owner and its ancestors below the sector into the list GRAVP walks (C's join_gravp_note).
pub fn gravp_note(object: Address) {
    let reader = c_api::reader();
    let sector = image::address(GRAV_SECTOR_VT).value();
    let mut object = object;
    for _ in 0..NOTE_DEPTH {
        if object.is_null() {
            return;
        }
        match reader.read::<usize>(object) {
            Some(vtable) if vtable != sector => {}
            _ => return,
        }
        if !c_api::gravp_note_push(object) {
            return;
        }
        match reader.read::<usize>(object.offset(PARENT)) {
            Some(parent) => object = Address::new(parent),
            None => return,
        }
    }
}

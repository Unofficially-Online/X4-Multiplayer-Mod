//! Restore the radar while the worker is idle. Unit lookup, contact writes, neighbour repair and posting
//! have separate locks. The later package versions also carry the views and state used by the next scan.
use x4::data::{active_gravidar_unit as active, component, gravidar, gravidar_unit as unit, sector};
use x4::global::Global;
use x4::{Address, image};

use super::super::c_api::{self as api, Tables};
use super::super::capture::views_grav;
use super::super::flight_read::flight_vector;
use super::super::health_read::read_in_place;
use super::super::poses_restore::{SPEC_ONE_SHOT, settled_build, view_parent_set};
use super::super::radar_capture::{
    GRAV_CONTACTS_MAX, GRAV_SECTOR_VT, GRAVC_DEAD, VIEW_POSE, VIEW_SLOTS, grav_worker, view_index,
};
use super::super::radar_units::{
    GRAVN_GROUP, GRAVQ_EVENT_VT, GRAVQ_LIST, GRAVQ_OTHER, READY, READY_LOCK, gravn_groups, gravn_key,
};
use super::super::records::*;
use super::super::shapes_census::GRAV_PASSIVE_VT;
use super::super::views_weapons::{
    self as views, ATTK_AIM, ATTK_BARREL, ATTK_EVASION, ATTK_NOTICED, ATTK_TARGET, ATTK_TIMES, EVADE_AT,
    EVADE_VALUE, GUN_AIMING, GUN_AIMS, GUN_BARREL, GUN_TURNS, LIVEF_FLAGS, NAVC_CACHE, NOTICED_CLEANED,
    NOTICED_KEY, NOTICED_ROOT, NOTICED_UNTIL, SHOOT_AIM, SHOOT_CFLAGS, SHOOT_LASTSHOT, SHOOT_TOL,
    SHOOT_WFLAGS, SPEC_MAX, SpecEntry,
};
use super::super::x4_needs::*;
use super::{add, runtime_of, world_row};

/// Maximum number of joiner-only groups retained per sector.
pub const EXTRA_MAX: usize = 256;
/// Maximum list length for saving extra groups and comparing unordered neighbours.
const NEIGHBOURS: usize = 64;
/// The joiner-only groups' saved neighbour lists (the admission's scratch, main thread).
static EXTRA_NEIGHBOURS: Global<[[u64; NEIGHBOURS]; EXTRA_MAX]> = Global::new([[0; NEIGHBOURS]; EXTRA_MAX]);
/// The length of each saved neighbour list.
static EXTRA_COUNTS: Global<[u32; EXTRA_MAX]> = Global::new([0; EXTRA_MAX]);
/// The group index of each saved list.
static EXTRA_INDICES: Global<[u64; EXTRA_MAX]> = Global::new([0; EXTRA_MAX]);

/// A vector write can fail at the header or allocation, before making any stores.
enum VectorError {
    /// Malformed or unreadable header.
    Header,
    /// The engine could not supply a larger buffer.
    Memory,
}

/// Write the first n words of the radar scratch. Report whether the vector needed a new allocation.
fn put(at: Address, n: usize, changed: &mut bool) -> Result<bool, VectorError> {
    let (mut v, mut have, mut room) = ([0usize; 3], 0, 0);
    if !flight_vector(at, size_of::<u64>(), &mut v, &mut have, &mut room) {
        return Err(VectorError::Header);
    }
    let bytes = n * size_of::<u64>();
    let grew = n as u64 > room;
    let begin = if grew {
        let buffer = api::radar_alloc_c(bytes);
        if buffer.is_null() {
            return Err(VectorError::Memory);
        }
        *changed |= api::poke(at, &buffer.value().to_le_bytes()) != 0;
        *changed |= api::poke(at.offset(RADAR_CAPACITY), &buffer.offset(bytes).value().to_le_bytes()) != 0;
        buffer
    } else {
        Address::new(v[0])
    };
    if n != 0 {
        *changed |= api::poke_radar_ids(begin, n);
    }
    *changed |= api::poke(at.offset(RADAR_SECOND_WORD), &begin.offset(bytes).value().to_le_bytes()) != 0;
    Ok(grew)
}

/// The scheduler can be absent, willing to take the cursor, or unable to verify its frame and list.
fn set_cursor(cursor: u64, count: u64, listed: u32) -> Option<bool> {
    let w = api::radar_worker_c();
    if api::radar_armed_c() == 0 || api::radar_admitted_c() == 0 || w.is_null() || api::radar_slot_c() == 0 {
        return None;
    }
    if api::radar_leave_out_c(listed) == 0 {
        return Some(false);
    }
    let lock = w.offset(READY_LOCK);
    let (mut now, mut n) = (0, 0);
    api::radar_enter_c(lock);
    let ok = api::ready_byte(w.offset(READY)) == 1
        && api::radar_frame_ok_c() != 0
        && api::radar_read_slot_c(&mut now) != 0
        && api::radar_list_c(w, &mut n) != 0
        && n == count
        && cursor < count;
    if ok {
        api::radar_set_slot_c(cursor);
    }
    api::radar_leave_c(lock);
    if ok {
        api::radar_cursor_c(cursor);
        api::radar_count_set_c(count);
        api::radar_pending_clear_c();
        api::radar_latched_c(i32::from(cursor != 0));
    }
    Some(ok)
}

/// Map a live contact to a local object. Keep a dead runtime ID only while it still names no object here.
fn contact_id(mine: Tables, c: GravcRecord) -> Option<u64> {
    if c.flags & GRAVC_DEAD != 0 {
        if api::grav_dead_on.get() == 0 || !api::object(c.contact).is_null() {
            return None;
        }
        api::grav_dead_c();
        return Some(c.contact);
    }
    if c.contact == 0 {
        return None;
    }
    let id = runtime_of(mine, c.contact);
    (id != 0 && !api::object(id).is_null()).then_some(id)
}

/// Update the four lists in turn, leaving earlier writes in place on failure.
fn contacts(s: Tables, mine: Tables, unit: Address, r: &GravRecord, mut at: u32, changed: &mut bool) -> bool {
    let lists =
        [active::CONTACTS, active::ADDED_CONTACTS, active::SECOND_CONTACTS, active::ADDED_SECONDARY_CONTACTS];
    for (i, count) in r.count.into_iter().enumerate() {
        let field = unit.offset(lists[i]);
        let list = if i < 2 { field } else { api::reader().read::<Address>(field).unwrap_or(Address::NULL) };
        let mut n = 0;
        for _ in 0..count {
            let c = s.radar_contact(at);
            at = at.wrapping_add(1);
            if let Some(id) = contact_id(mine, c) {
                n += 1;
                api::radar_output(n)[n - 1] = id;
            } else {
                api::grav_unmapped_c();
            }
        }
        if list.is_null() {
            if n != 0 {
                return false;
            }
            continue;
        }
        api::sort_radar_ids(api::radar_output(n));
        let Ok(grew) = put(list, n, changed) else {
            return false;
        };
        api::grav_contacts_c(n as u64);
        if grew {
            api::grav_buffers_c();
        }
    }
    true
}

/// Restore carried words and translate the viewer separately. A missing viewer leaves the local one intact.
fn write_unit(unit: Address, r: &GravRecord, mine: Tables) -> bool {
    let mut changed = false;
    for (start, end) in
        [(unit::STATE, unit::VIEW_STATES), (unit::VIEW_STATES, unit::WORD), (unit::WORD, active::CONTACTS)]
    {
        changed |= api::poke(unit.offset(start), &r.unit[start..end]) != 0;
    }
    let mut key = [0; size_of::<u64>()];
    key.copy_from_slice(&r.unit[unit::VIEWER..unit::VIEWER + size_of::<u64>()]);
    let key = u64::from_le_bytes(key);
    if key != 0 {
        let viewer = runtime_of(mine, key);
        if viewer != 0 {
            changed |= api::poke(unit.offset(unit::VIEWER), &viewer.to_le_bytes()) != 0;
        }
    }
    changed
}

/// Look up under the bucket lock, then let X4 take its own lock to create a missing passive unit.
fn find_unit(w: Address, object: Address, runtime: u64, kind: u32) -> Address {
    let bucket = runtime as usize & (gravidar::UNIT_BUCKETS as usize - 1);
    let lock = w.offset(gravidar::BUCKET_LOCKS + bucket * RADAR_LOCK_STRIDE);
    api::grav_lock(lock, true);
    let mut unit = api::radar_lookup_c(w, runtime);
    api::grav_lock(lock, false);
    if unit.is_null() && kind == GRAV_PASSIVE_VT {
        unit = api::radar_passive_c(w, object);
        if !unit.is_null() {
            api::grav_created_c();
        }
    }
    unit
}

/// Report the session key and why this unit could not be restored.
fn unit_row(rows: &mut u32, side: &str, id: u64, why: &str) {
    world_row(rows, |row| {
        row.append_text("grav side=")
            .append_text(side)
            .append_text(" id=")
            .append_hex64(id)
            .append_text(" why=")
            .append_text(why);
    });
}

/// Check the unit class before locking. A failed list marks the whole unit bad even after earlier fixes.
fn admit_unit(s: Tables, mine: Tables, w: Address, r: &GravRecord, at: u32, rows: &mut u32) {
    if r.flags & GRAV_UNCARRIED != 0 {
        api::grav_shape_c();
        unit_row(rows, "session", r.portable, "uncarried");
        return;
    }
    let runtime = runtime_of(mine, r.portable);
    let object = api::object(runtime);
    if object.is_null() {
        api::grav_missing_c();
        unit_row(rows, "session", r.portable, "missing");
        return;
    }
    let unit = find_unit(w, object, runtime, r.kind);
    if unit.is_null() {
        api::grav_missing_c();
        unit_row(rows, "joiner", r.portable, "no_unit");
        return;
    }
    let mut vt = 0usize;
    if !read_in_place(api::reader(), unit, &mut vt) || vt != image::address(r.kind).value() {
        api::grav_kind_c();
        world_row(rows, |row| {
            let actual = if vt >= image::base() as usize { image::rva900_of(Address::new(vt)) } else { 0 };
            row.append_text("grav side=joiner id=")
                .append_hex64(r.portable)
                .append_text(" why=kind kind=")
                .append_hex(r.kind)
                .append_text("/")
                .append_hex_u64(actual as u64);
        });
        return;
    }
    let lock = unit.offset(unit::LOCK);
    api::grav_lock(lock, true);
    let mut changed = write_unit(unit, r, mine);
    let mut ok = true;
    if r.flags & GRAV_ACTIVE != 0 {
        let times = &r.unit[active::LAST_SCAN_TIME..RADAR_TIMES_END];
        changed |= api::poke(unit.offset(active::LAST_SCAN_TIME), times) != 0;
        ok = contacts(s, mine, unit, r, at, &mut changed);
    }
    api::grav_lock(lock, false);
    if !ok {
        api::grav_shape_c();
        unit_row(rows, "joiner", r.portable, "list");
        return;
    }
    api::grav_applied_c();
    if changed {
        api::grav_fixed_c();
    }
}

/// Both active-source vectors use local object addresses in session order, including duplicates.
fn sources(s: Tables, mine: Tables, w: Address, rows: &mut u32) {
    let vectors = [gravidar::PENDING_ACTIVE_SOURCES, gravidar::PENDING_REMOVED_SOURCES];
    for (kind, field) in vectors.into_iter().enumerate() {
        let mut n = 0;
        for r in s.radar_sources().iter().filter(|r| r.kind == kind as u32) {
            let object =
                if r.portable != 0 { api::object(runtime_of(mine, r.portable)) } else { Address::NULL };
            if object.is_null() {
                api::gravs_missing_c();
                continue;
            }
            n += 1;
            api::radar_output(n)[n - 1] = object.value() as u64;
            if n == GRAV_CONTACTS_MAX as usize {
                break;
            }
        }
        if put(w.offset(field), n, &mut false).is_ok() {
            api::gravs_lists_c();
        } else {
            api::grav_shape_c();
            world_row(rows, |row| {
                row.append_text("gravs side=joiner kind=").append_uint(kind as u32).append_text(" why=list");
            });
        }
    }
}

/// Restore sector deadlines before marking sectors seen in the first-Move table.
fn deadlines(s: Tables, mine: Tables, rows: &mut u32) {
    for r in s.radar_sources().iter().filter(|r| r.kind == GRAVS_SECTOR && r.portable != 0) {
        let runtime = runtime_of(mine, r.portable);
        let sector = api::object(runtime);
        let why = if sector.is_null()
            || api::reader().read::<usize>(sector) != Some(image::address(GRAV_SECTOR_VT).value())
        {
            api::gravs_missing_c();
            "missing"
        } else {
            api::poke(sector.offset(sector::RADAR_FACTOR_DUE), &r.value.to_le_bytes());
            if r.flags & GRAVS_SEEN == 0 || !api::gdl_armed() || api::first_move_c(runtime) >= 0 {
                api::gravs_sectors_c();
                continue;
            }
            api::grav_shape_c();
            "gdl_full"
        };
        world_row(rows, |row| {
            row.append_text("gravs side=joiner sector=")
                .append_hex64(r.portable)
                .append_text(" why=")
                .append_text(why);
        });
    }
}

/// The sectors of the session's round, by key, into the radar's output scratch: how many.
fn listed(s: Tables) -> u32 {
    let mut n = 0;
    for r in s.radar_sources().iter().filter(|r| r.kind == GRAVS_LISTED).take(GRAV_CONTACTS_MAX as usize) {
        n += 1;
        api::radar_output(n)[n - 1] = r.portable;
    }
    n as u32
}

/// Keep status 2 for a missing record or an unarmed scheduler. A refused cursor contributes a shape error.
fn cursors(s: Tables, rows: &mut u32) {
    api::gravs_cursor_c(2);
    for r in s.radar_sources().iter().filter(|r| r.kind == GRAVS_CURSOR) {
        match set_cursor(r.value, u64::from(r.index), listed(s)) {
            Some(true) => api::gravs_cursor_c(1),
            None => api::gravs_cursor_c(2),
            Some(false) => {
                api::gravs_cursor_c(3);
                api::grav_shape_c();
                world_row(rows, |row| {
                    row.append_text("gravs side=joiner why=cursor value=")
                        .append_u64(r.value)
                        .append_text(" count=")
                        .append_uint(r.index)
                        .append_text(" joiner_count=")
                        .append_u64(api::radar_count_c());
                });
            }
        }
    }
}

/// The first contiguous run of this sector or zone in the sorted package.
fn group_run(records: &[GravnRecord], key: u64, field: fn(&GravnRecord) -> u64) -> &[GravnRecord] {
    let first = records.iter().take_while(|r| field(r) < key).count();
    let rest = &records[first..];
    &rest[..rest.iter().take_while(|r| field(r) == key).count()]
}

/// Get a group's portable key. A successful read of a null zone still yields a key of zero.
fn zone_key(group: Address) -> Option<u64> {
    api::reader().read::<Address>(group).map(gravn_key)
}

/// Save the original neighbours of joiner-only groups before changing any of this sector's vectors. A zone without a
/// key is one of them: the session has it too, without a record (a region cell's zone).
fn save_extras(begin: Address, count: usize, sector: &[GravnRecord]) -> usize {
    let mut saved = 0;
    let mut index = 0;
    while api::gravn_extra_on.get() != 0 && index < count && saved < EXTRA_MAX {
        let i = index;
        index += 1;
        let group = begin.offset(i * GRAVN_GROUP);
        let Some(zone) = api::reader().read::<Address>(group).filter(|zone| !zone.is_null()) else {
            continue;
        };
        let key = gravn_key(zone);
        if key != 0 && !group_run(sector, key, |r| r.zone).is_empty() {
            continue;
        }
        let Some([start, end, _]) = api::reader().read::<[usize; 3]>(group.offset(RADAR_NEIGHBOURS)) else {
            continue;
        };
        let span = end.wrapping_sub(start);
        let n = span / size_of::<u64>();
        if end < start || span % size_of::<u64>() != 0 || n > NEIGHBOURS {
            continue;
        }
        EXTRA_COUNTS.set_at(saved, n as u32);
        let at = Address::new(start);
        if !EXTRA_NEIGHBOURS.with_mut(|lists| api::read_radar_ids(at, &mut lists[saved][..n])) {
            continue;
        }
        EXTRA_INDICES.set_at(saved, i as u64);
        saved += 1;
    }
    saved
}

/// Translate every carried neighbour to the first matching local group, preserving repeated keys.
fn translate_neighbours(begin: Address, count: usize, zone: &[GravnRecord]) -> usize {
    let mut n = 0;
    for r in zone.iter().filter(|r| r.flags & GRAVN_NONE == 0) {
        let found = (0..count).find(|&j| zone_key(begin.offset(j * GRAVN_GROUP)) == Some(r.neighbour));
        if let Some(j) = found {
            n += 1;
            api::radar_output(n)[n - 1] = j as u64;
        } else {
            api::gravn_unfound_c();
        }
    }
    n
}

/// Keep the reverse edge for each extra group that lists this one, once and only while there is room.
fn keep_extras(index: usize, saved: usize, mut n: usize) -> usize {
    for i in 0..saved {
        let count = EXTRA_COUNTS.at(i) as usize;
        let extra = EXTRA_INDICES.at(i);
        let list = EXTRA_NEIGHBOURS.at(i);
        for &other in list[..count].iter() {
            if other == index as u64 && !api::radar_output(n).contains(&extra) && n < NEIGHBOURS {
                n += 1;
                api::radar_output(n)[n - 1] = extra;
                add(&api::gravn_kept);
            }
        }
    }
    n
}

/// The original comparison divides the span by eight even if a partial word trails the list.
fn same_neighbours(at: Address, n: usize) -> bool {
    let Some([start, end, _]) = api::reader().read::<[usize; 3]>(at) else {
        return false;
    };
    if end < start || (end - start) / size_of::<u64>() != n || n > NEIGHBOURS {
        return false;
    }
    let mut own = [0u64; NEIGHBOURS];
    if !api::read_radar_ids(Address::new(start), &mut own[..n]) {
        return false;
    }
    api::sort_radar_ids(&mut own[..n]);
    own[..n] == *api::radar_output(n)
}

/// Restore one sector in joiner group order. A different order of the same neighbours needs no rewrite.
fn sector_groups(entry: usize, records: &[GravnRecord], rows: &mut u32) {
    let (mut sector, mut base, mut count) = (Address::NULL, 0, 0);
    if !gravn_groups(entry, &mut sector, &mut base, &mut count) {
        return;
    }
    let key = gravn_key(sector);
    if key == 0 || count > GRAV_CONTACTS_MAX {
        return;
    }
    let records = group_run(records, key, |r| r.sector);
    if records.is_empty() {
        return;
    }
    let (begin, count) = (Address::new(base), count as usize);
    let saved = save_extras(begin, count, records);
    for i in 0..count {
        let group = begin.offset(i * GRAVN_GROUP);
        let Some(zone) = zone_key(group).filter(|&k| k != 0) else {
            continue;
        };
        let matches = group_run(records, zone, |r| r.zone);
        if matches.is_empty() {
            api::gravn_missing_c();
            world_row(rows, |row| {
                row.append_text("gravn side=joiner sector=")
                    .append_hex64(key)
                    .append_text(" zone=")
                    .append_hex64(zone)
                    .append_text(" why=extra");
            });
            continue;
        }
        let n = keep_extras(i, saved, translate_neighbours(begin, count, matches));
        api::sort_radar_ids(api::radar_output(n));
        let at = group.offset(RADAR_NEIGHBOURS);
        let same = same_neighbours(at, n);
        api::gravn_groups_c();
        if same {
            continue;
        }
        if put(at, n, &mut false).is_ok() {
            api::gravn_fixed_c();
        } else {
            api::grav_shape_c();
            world_row(rows, |row| {
                row.append_text("gravn side=joiner zone=").append_hex64(zone).append_text(" why=list");
            });
        }
    }
}

/// Walk whole sector entries while the worker's sector list is locked.
fn neighbours(s: Tables, w: Address, rows: &mut u32) {
    let lock = w.offset(gravidar::SECTOR_LIST_LOCK);
    api::grav_lock(lock, true);
    let stride = gravidar::SECTOR_ENTRY_SIZE as usize;
    if let Some([begin, end]) = api::reader().read::<[usize; 2]>(w.offset(gravidar::SECTOR_LIST))
        && end >= begin
        && (end - begin) % stride == 0
    {
        for entry in (begin..end).step_by(stride) {
            sector_groups(entry, s.radar_neighbours(), rows);
        }
    }
    api::grav_lock(lock, false);
}

/// The address of one of the component's published pose pointers.
fn pose_slot(object: Address, view: u32) -> Address {
    object.offset(VIEW_SLOTS + view as usize * component::VIEW_CACHE_STRIDE + VIEW_POSE)
}

/// Version 13 applies each zone-held object's pose independently to both views.
fn settled_views(s: Tables, mine: Tables) {
    for r in s.viewp() {
        let object = api::object(runtime_of(mine, r.portable));
        if object.is_null() {
            api::viewp_missing_c();
            continue;
        }
        for view in 0..2 {
            let pose = api::reader().read::<Address>(pose_slot(object, view));
            let Some(pose) = pose.filter(|p| !p.is_null()) else {
                api::viewp_missing_c();
                continue;
            };
            let mut own = [0; POSE_BYTES];
            if !api::reader().read_into(pose, &mut own) {
                api::viewp_missing_c();
            } else if own == r.pose {
                api::viewp_equal_c();
            } else if api::poke(pose, &r.pose) != 0 {
                api::viewp_written_c();
            }
        }
    }
}

/// Correct save rounding unconditionally. A more distant time requires the separate switch.
fn last_shot(weapon: Address, own: u64, want: u64) {
    let at = weapon.offset(SHOOT_LASTSHOT);
    match views::shoot_time_kind(own, want) {
        1 => {
            if api::poke(at, &want.to_le_bytes()) != 0 {
                api::shoot_time_c();
            }
        }
        2 => {
            api::shoot_far_c();
            if api::shoot_far_on.get() != 0 && api::poke(at, &want.to_le_bytes()) != 0 {
                add(&api::shoot_far_written);
            }
        }
        _ => {}
    }
}

/// Attempt each field independently, even after the first change.
fn write_controller(weapon: Address, ctl: Address, r: &ShootRecord) -> bool {
    let mut changed = api::poke(weapon.offset(SHOOT_WFLAGS), &r.wflags);
    changed |= api::poke(ctl.offset(SHOOT_AIM), &r.aim);
    changed |= api::poke(ctl.offset(SHOOT_CFLAGS), &r.cflags);
    changed |= api::poke(ctl.offset(SHOOT_TOL), &r.tol.to_le_bytes());
    for (offset, value) in api::shoot_ctl_off().into_iter().zip(r.ctl) {
        changed |= api::poke(ctl.offset(offset as usize), &value.to_le_bytes());
    }
    changed != 0
}

/// Carry shot state even without a controller. Remember missing controllers for the late probes.
fn shots(s: Tables, mine: Tables) {
    for r in s.radar_shots() {
        let runtime = runtime_of(mine, r.portable);
        let weapon = api::object(runtime);
        let (mut own, mut ctl) = (ShootRecord::default(), Address::NULL);
        if weapon.is_null() || !views::shoot_read(weapon, &mut own, &mut ctl) {
            api::shoot_missing_c();
            continue;
        }
        last_shot(weapon, own.lastshot, r.lastshot);
        if r.has_ctl == 0 {
            continue;
        }
        if ctl.is_null() {
            api::shoot_missing_c();
            api::shoot_late_push_c(runtime, r.ctl_vt);
            continue;
        }
        if own.ctl_vt != r.ctl_vt {
            api::shoot_class_c();
            continue;
        }
        own.portable = r.portable;
        own.lastshot = r.lastshot;
        if api::same_shot(&own, r) || !write_controller(weapon, ctl, r) {
            api::shoot_equal_c();
        } else {
            api::shoot_written_c();
        }
    }
}

/// Restore the controller's transform and velocity together.
fn navigation(s: Tables, mine: Tables) {
    for r in s.radar_caches() {
        let controller = views::navc_controller(api::object(runtime_of(mine, r.portable)));
        if controller.is_null() {
            api::navc_missing_c();
        } else if api::poke(controller.offset(NAVC_CACHE), &r.cache) != 0 {
            api::navc_written_c();
        } else {
            api::navc_equal_c();
        }
    }
}

/// Compare every record with the first entry of the right kind in the original local snapshot.
fn write_specs(records: &[SpecRecord], entries: &[SpecEntry], base: Address) {
    let mut used = [false; SPEC_MAX];
    for r in records {
        let Some(index) = entries.iter().position(|e| e.kind == r.kind) else {
            api::spec_missing_c();
            continue;
        };
        used[index] = true;
        let entry = entries[index];
        if entry.flags != r.flags || entry.klass != r.klass || entry.interval != r.interval {
            api::spec_conflict_c();
        }
        let want = SpecEntry {
            kind: r.kind,
            flags: r.flags,
            klass: r.klass,
            trunc: r.trunc,
            interval: r.interval,
            last: r.last,
        };
        if api::poke_spec(base.offset(index * size_of::<SpecEntry>()), &want) {
            api::spec_written_c();
        } else {
            api::spec_equal_c();
        }
    }
    for &seen in &used[..entries.len()] {
        if !seen {
            api::spec_extra_c();
        }
    }
}

/// Only add entries without random phase, excluding the one-shot kind. A single reread follows all adds.
fn specifications(s: Tables, mine: Tables) {
    for records in s.spec().chunk_by(|a, b| a.portable == b.portable) {
        let object = api::object(runtime_of(mine, records[0].portable));
        let mut entries = [SpecEntry::default(); SPEC_MAX];
        let mut at = Address::NULL;
        let mut n = views::spec_read(object, &mut entries, &mut at);
        if n >= 0 && api::spec_engine_c(object) != 0 {
            let mut added = false;
            for r in records {
                if entries[..n as usize].iter().any(|e| e.kind == r.kind)
                    || r.interval != 0
                    || r.kind == SPEC_ONE_SHOT
                {
                    continue;
                }
                api::spec_add_c(object, r);
                api::spec_added_c();
                added = true;
            }
            if added {
                n = views::spec_read(object, &mut entries, &mut at);
            }
        }
        write_specs(records, &entries[..n.max(0) as usize], at);
    }
}

/// Apply the published masks to the live word, with clear winning over set.
fn live_flags(s: Tables, mine: Tables) {
    for r in s.radar_flags() {
        let object = api::object(runtime_of(mine, r.portable));
        let (mut fresh, mut live) = (0, 0);
        if !views::livef_read(object, &mut fresh, &mut live) {
            api::livef_missing_c();
            continue;
        }
        let want = (live | r.set) & !r.clear;
        if want == live {
            api::livef_equal_c();
        } else if api::poke(object.offset(LIVEF_FLAGS), &want.to_le_bytes()) != 0 {
            api::livef_written_c();
        }
    }
}

/// The session's evasion onto the ship: a load starts it over, and the guns' aim at a ship under fire is then
/// off by another distance here than at every other player.
fn evasion(object: Address, r: &AttkRecord) {
    let mut own = AttkRecord::default();
    if !views::evade_read(object, &mut own) {
        api::attk_missing_c();
        return;
    }
    let value = r.times[1] as u32;
    let at = api::poke(object.offset(EVADE_AT), &r.times[0].to_le_bytes()) != 0;
    if (api::poke(object.offset(EVADE_VALUE), &value.to_le_bytes()) != 0) | at {
        api::attk_written_c();
    } else {
        api::attk_equal_c();
    }
}

/// The session's choice into the joiner's gun: the target its controller chose last, with a reference as X4 takes
/// one, or its aim point.
fn gun_choice(weapon: Address, r: &AttkRecord, mine: Tables) {
    let mut own = AttkRecord::default();
    let choice = views::gun_read(weapon, &mut own).filter(|_| own.pad == r.pad);
    if r.pad == ATTK_AIM {
        match choice {
            None => add(&api::gun_aim_missing),
            Some(gun) => {
                let low = api::poke(gun.slot, &r.times[0].to_le_bytes());
                let high = api::poke(gun.slot.offset(size_of::<u64>()), &r.times[1].to_le_bytes());
                if low | high != 0 {
                    add(&api::gun_aim);
                }
            }
        }
        return;
    }
    let target = if r.attacker == 0 { Address::NULL } else { api::object(runtime_of(mine, r.attacker)) };
    match choice {
        Some(gun) if r.attacker == 0 || !target.is_null() => {
            if view_parent_set(gun.slot, target) {
                add(&api::gun_target);
            }
        }
        _ => add(&api::gun_target_missing),
    }
}

/// The joiner's own lists of who shot at a player lately start over: a time that is past counts as no entry (X4
/// takes such nodes out itself).
fn forget_shooters(mine: Tables) {
    for i in 0..mine.id_count() {
        views::each_noticed(api::object(mine.id(i).0), |node| {
            api::poke(node.offset(NOTICED_UNTIL), &(-1.0f64).to_le_bytes());
            true
        });
    }
}

/// A shooter of the session's list into the same player's here.
fn shooter(r: &AttkRecord, mine: Tables) {
    let reader = api::reader();
    let runtime = runtime_of(mine, r.portable);
    let map = views::noticed_map(api::object(runtime_of(mine, r.attacker))).filter(|_| runtime != 0);
    let Some((map, mut node)) =
        map.and_then(|map| Some((map, reader.read::<Address>(map.offset(NOTICED_ROOT))?)))
    else {
        add(&api::noticed_missing);
        return;
    };
    let mut key = 0;
    for _ in 0..64 {
        let at = if node.is_null() { None } else { reader.read::<u64>(node.offset(NOTICED_KEY)) };
        let Some(at) = at else { break };
        key = at;
        if key == runtime {
            break;
        }
        let Some(next) = reader.read::<Address>(node.offset(if runtime < key { 8 } else { 0x10 })) else {
            add(&api::noticed_missing);
            return;
        };
        node = next;
    }
    if !node.is_null() && key == runtime {
        api::poke(node.offset(NOTICED_UNTIL), &r.times[0].to_le_bytes());
    } else {
        api::noticed_add(map, runtime, r.times[0]);
    }
    // A player on foot whose list was never cleaned loses it at its next Move (0x7113e0): past counts as cleaned.
    let cleaned = map.offset(NOTICED_CLEANED);
    if reader.read::<f64>(cleaned).is_some_and(|time| time < 0.0) {
        api::poke(cleaned, &0.0f64.to_le_bytes());
    }
    add(&api::noticed_written);
}

/// A gun here goes on from these barrels, says that it aims only if it has not yet, and turns its joints back if the
/// session's does (C's join_barrel_put).
fn put_barrels(weapon: Address, [last, next, does]: [u64; 3]) {
    api::poke(weapon.offset(GUN_BARREL), &last.to_le_bytes());
    api::poke(weapon.offset(GUN_BARREL + size_of::<u64>()), &next.to_le_bytes());
    api::poke(weapon.offset(GUN_AIMING), &[u8::from(does & GUN_AIMS != 0)]);
    if let Some(at) = views::gun_in_place(weapon) {
        api::poke(at, &[u8::from(does & GUN_TURNS == 0)]);
    }
}

/// The joiner's guns start over: a row is there only for a gun that has fired, aims or turns back (C's join_barrel_forget).
fn forget_barrels(mine: Tables) {
    for i in 0..mine.id_count() {
        let weapon = api::object(mine.id(i).0);
        if views::barrel_read(weapon, &mut AttkRecord::default()) {
            put_barrels(weapon, [0; 3]);
        }
    }
}

/// A single record can have both a corrected time and a time beyond the rounding tolerance.
fn attacks(s: Tables, mine: Tables) {
    for r in s.radar_attacks() {
        if r.pad == ATTK_NOTICED {
            shooter(r, mine);
            continue;
        }
        let object = api::object(runtime_of(mine, r.portable));
        if r.pad == ATTK_EVASION {
            evasion(object, r);
            continue;
        }
        if r.pad == ATTK_TARGET || r.pad == ATTK_AIM {
            gun_choice(object, r, mine);
            continue;
        }
        if r.pad == ATTK_BARREL {
            if views::barrel_read(object, &mut AttkRecord::default()) {
                put_barrels(object, r.times);
                add(&api::barrel_written);
            } else {
                add(&api::barrel_missing);
            }
            continue;
        }
        let mut own = AttkRecord::default();
        if !views::attk_read(object, &mut own) {
            api::attk_missing_c();
            continue;
        }
        if own.attacker != r.attacker || own.method != r.method {
            api::attk_conflict_c();
            continue;
        }
        let (mut changed, mut beyond) = (false, false);
        for (k, (&current, want)) in own.times.iter().zip(r.times).enumerate() {
            if current == want {
                continue;
            }
            if !views::save_rounded(current, want) {
                beyond = true;
                continue;
            }
            changed |= api::poke(object.offset(ATTK_TIMES + size_of::<u64>() * k), &want.to_le_bytes()) != 0;
        }
        if beyond {
            api::attk_far_c();
        }
        if changed {
            api::attk_written_c();
        } else if !beyond {
            api::attk_equal_c();
        }
    }
}

/// Restore the published views relative to this process's current view, after the version 13 passes.
fn published_views(s: Tables, mine: Tables) {
    let current = view_index();
    for r in s.gravp() {
        let object = api::object(runtime_of(mine, r.portable));
        if object.is_null() {
            api::gravp_missing_c();
            continue;
        }
        let Some(pose) = api::reader().read::<Address>(pose_slot(object, current ^ r.rel)) else {
            api::gravp_missing_c();
            continue;
        };
        if r.flags & GRAVP_PRESENT == 0 {
            if !pose.is_null() {
                api::gravp_extra_c();
            }
            continue;
        }
        if pose.is_null() {
            api::gravp_absent_c();
            continue;
        }
        let mut own = [0; POSE_BYTES];
        if api::reader().read_into(pose, &mut own) && own == r.pose {
            api::gravp_equal_c();
        } else if api::poke(pose, &r.pose) != 0 {
            api::gravp_fixed_c();
        }
    }
}

/// The queue header is readable only while the ready byte says the worker is idle.
fn queue_header(w: Address) -> Option<(Address, u64)> {
    if api::ready_byte(w.offset(READY)) != 1 {
        return None;
    }
    let list = w.offset(GRAVQ_LIST);
    let sentinel = api::reader().read::<Address>(list).filter(|s| !s.is_null())?;
    let size = api::reader().read::<u64>(list.offset(RADAR_SECOND_WORD))?;
    Some((sentinel, size))
}

/// Allocate the event first. The engine retains that allocation even if there is no memory for the node.
fn post_scan(sentinel: Address, runtime: u64, time: u64) -> bool {
    let event = api::radar_alloc_c(SCAN_EVENT_BYTES);
    if event.is_null() {
        return false;
    }
    let node = api::radar_alloc_c(SCAN_POST_BYTES);
    if node.is_null() {
        return false;
    }
    event.store_plain([image::address(GRAVQ_EVENT_VT).value() as u64, 0, 0]);
    let back = sentinel.offset(RADAR_SECOND_WORD);
    let tail = back.load_plain::<Address>();
    node.store_plain([0u8; SCAN_POST_BYTES]);
    node.store_plain([
        sentinel.value() as u64,
        tail.value() as u64,
        SCAN_POST_KIND,
        runtime,
        event.value() as u64,
        time,
    ]);
    back.store_plain(node);
    tail.store_plain(node);
    true
}

/// Append in session order. Publish the new size even after a partial run or an allocation failure.
fn append_posts(s: Tables, mine: Tables, w: Address, rows: &mut u32) {
    let Some((sentinel, mut size)) = queue_header(w) else {
        api::gravq_busy_c();
        world_row(rows, |row| {
            row.append_text("gravq side=joiner why=busy");
        });
        return;
    };
    api::gravq_had_c(size);
    for r in s.radar_posts() {
        if r.flags & GRAVQ_OTHER != 0 {
            api::gravq_other_c();
            continue;
        }
        let runtime = runtime_of(mine, r.portable);
        if runtime == 0 || api::object(runtime).is_null() {
            api::gravq_unmapped_c();
            continue;
        }
        if !post_scan(sentinel, runtime, r.time) {
            api::gravq_alloc_c();
            break;
        }
        size = size.wrapping_add(1);
        api::gravq_posted_c();
    }
    w.offset(GRAVQ_LIST + RADAR_SECOND_WORD).store_plain(size);
}

/// Restore the radar and its version 12 and 13 extensions. The caller handles strict refusal.
pub fn admit(s: Tables, mine: Tables) -> i32 {
    let mut rows = 0;
    let w = grav_worker();
    if w.is_null() {
        if s.has_radar() {
            api::grav_shape_c();
            world_row(&mut rows, |row| {
                row.append_text("grav side=joiner why=worker");
            });
        }
        return 1;
    }
    let mut at = 0u32;
    for r in s.radar_units() {
        let start = at;
        at = r.count.into_iter().fold(at, u32::wrapping_add);
        admit_unit(s, mine, w, r, start, &mut rows);
    }
    sources(s, mine, w, &mut rows);
    deadlines(s, mine, &mut rows);
    cursors(s, &mut rows);
    api::gravn_kept.set(0);
    if s.version() >= 12 && s.gravn_count() != 0 {
        neighbours(s, w, &mut rows);
    }
    if s.version() >= 13 {
        settled_build(s, mine);
        settled_views(s, mine);
        views_grav::admit_viewm(s, mine); // VIEWM: the published motion beside those poses
    }
    api::shoot_far_written.set(0);
    for count in [
        &api::gun_target,
        &api::gun_target_missing,
        &api::gun_aim,
        &api::gun_aim_missing,
        &api::noticed_written,
        &api::noticed_missing,
        &api::barrel_written,
        &api::barrel_missing,
    ] {
        count.set(0);
    }
    if s.version() >= 13 {
        forget_shooters(mine);
        forget_barrels(mine);
        shots(s, mine);
        s.admit_radar_jobs();
        navigation(s, mine);
        specifications(s, mine);
        live_flags(s, mine);
        attacks(s, mine);
    }
    if s.version() >= 12 && s.has_published_poses() {
        published_views(s, mine);
    }
    if s.version() >= 12 && s.has_radar_posts() {
        let lock = w.offset(READY_LOCK);
        api::gravq_cs(lock, true);
        append_posts(s, mine, w, &mut rows);
        api::gravq_cs(lock, false);
    }
    1
}

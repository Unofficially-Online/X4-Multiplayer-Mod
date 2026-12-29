//! Region fields' spawned objects, processing times and cached resource needs.
//! Keep the two field scratch arrays in C and update each reference before linking its list node.

use x4::Address;
use x4::data::{component, game_parameters};
use x4::image;

use super::super::poses_restore::{REF_COUNT, REF_STATE};
use super::super::x4_needs::*;
use super::records::{FobjRecord, NeedRecord, PmodRecord};
use super::{Tables, add, c_api, object_at, resolve, source};

/// X4's allocation entry also used by the animation listeners.
pub fn allocate(n: usize) -> Address {
    type Allocate = extern "C" fn(usize, usize, usize, usize, u32) -> Address;
    let allocate: Allocate = x4::data::memory::function::ALLOCATE.as_c_fn();
    allocate(n, 0, 0, 0, FOBJ_ALIGN)
}

/// A region's field vector after checking its class, span and element count.
pub fn fields(region: Address) -> Option<[usize; 2]> {
    let test = c_api::fobj_region_vt.get();
    let want = if test != 0 { test } else { image::address(RGN_VTABLE).value() };
    let reader = c_api::reader();
    if region.is_null() || reader.read::<usize>(region)? != want {
        return None;
    }
    let span = reader.read::<[usize; 2]>(region.offset(FOBJ_FIELDS))?;
    let bytes = span[1].checked_sub(span[0])?;
    (bytes % 8 == 0 && bytes / 8 <= 4096).then_some(span)
}

/// Walk a field's list into the existing C scratch buffer and require a return to its sentinel.
fn field_list(field: Address) -> Option<(Address, u32)> {
    if field.is_null() {
        return None;
    }
    let reader = c_api::reader();
    let sentinel = object_at(field.offset(FOBJ_LIST))?;
    let mut node: Address = reader.read(sentinel)?;
    let mut n = 0;
    while !node.is_null() && node != sentinel {
        if n >= FOBJ_MAX {
            return None;
        }
        let obj = reader.read(node.offset(FOBJ_OBJECT))?;
        c_api::set_field_object(n, obj);
        n += 1;
        node = reader.read(node)?;
    }
    (node == sentinel).then_some((sentinel, n))
}

/// Field objects sort by region, field and position, retaining every captured place.
pub fn fobj_order(a: &FobjRecord, b: &FobjRecord) -> i32 {
    (a.region, a.field, a.index).cmp(&(b.region, b.field, b.index)) as i32
}

/// An object without a readable, nonzero runtime ID keeps its place as an unmapped entry.
fn object_key(o: Address) -> u64 {
    if o.is_null() {
        return 0;
    }
    match c_api::reader().read::<u64>(o.offset(component::RUNTIME_ID.offset)) {
        Some(rt) if rt != 0 => c_api::portable_key(rt),
        _ => 0,
    }
}

/// Append one place of a list; an object without a portable key keeps it.
fn push_object(t: Tables, cap: &mut u32, region: u64, field: u32, index: u32, object: u64) -> bool {
    let flags = if object == 0 { FOBJ_UNMAPPED } else { 0 };
    t.push_fobj(cap, &FobjRecord { region, object, field, index, flags, reserved: 0 })
}

/// The region's waiting list in order, without the IDs whose object is gone. False when memory ran out.
fn capture_waiting(t: Tables, cap: &mut u32, portable: u64, region: Address) -> bool {
    let reader = c_api::reader();
    let Some([begin, end]) = reader.read::<[usize; 2]>(region.offset(FOBJ_WAITING_IDS)) else {
        return true;
    };
    let bytes = end.wrapping_sub(begin);
    if end < begin || bytes % 8 != 0 || bytes / 8 > FOBJ_MAX as usize {
        return true;
    }
    let mut index = 0;
    for q in (begin..end).step_by(8) {
        let object = reader.read::<u64>(Address::new(q)).map_or(Address::NULL, c_api::object);
        if object.is_null() {
            continue;
        }
        if !push_object(t, cap, portable, FOBJ_WAITING, index, object_key(object)) {
            return false;
        }
        index += 1;
    }
    true
}

/// Capture each readable field in list order and sort only after all appends succeed.
pub fn capture_fobj(t: Tables) {
    let mut cap = 0;
    for i in 0..t.id_count() {
        let o = source(t, i);
        if o.is_null() {
            continue;
        }
        let Some([begin, end]) = fields(o) else {
            continue;
        };
        for (field, q) in (begin..end).step_by(8).enumerate() {
            let Some((_, n)) = object_at(Address::new(q)).and_then(field_list) else {
                continue;
            };
            for index in 0..n {
                let object = object_key(c_api::field_object(index));
                if !push_object(t, &mut cap, t.id(i).1, field as u32, index, object) {
                    return;
                }
            }
        }
        if !capture_waiting(t, &mut cap, t.id(i).1, o) {
            return;
        }
    }
    t.finish_fobj();
}

/// Use the session's first nonzero matching runtime ID when the joiner's table lacks the region.
pub fn region(s: Tables, mine: Tables, portable: u64) -> Address {
    let mut runtime = c_api::runtime_of(mine, portable);
    if runtime == 0 {
        for k in 0..s.id_count() {
            let (id, key) = s.id(k);
            if key == portable && id != 0 {
                runtime = id;
                break;
            }
        }
    }
    if runtime == 0 { Address::NULL } else { c_api::object(runtime) }
}

/// Resolve the group's bounded prefix before inspecting the current order or taking a reference.
fn wanted(mine: Tables, group: &[FobjRecord]) -> Option<u32> {
    let mut count = 0;
    for entry in group.iter().take(FOBJ_MAX as usize) {
        if entry.flags & FOBJ_UNMAPPED != 0 {
            return None;
        }
        let o = resolve(mine, entry.object);
        if o.is_null() {
            return None;
        }
        c_api::set_wanted_object(count, o);
        count += 1;
    }
    Some(count)
}

/// Append as many nodes as the allocator and the sentinel's back link permit.
fn insert_objects(field: Address, sentinel: Address, n: u32) {
    let back = sentinel.offset(FOBJ_PREV);
    let size = field.offset(FOBJ_SIZE);
    for k in 0..n {
        let node = c_api::fobj_alloc(FOBJ_NODE);
        if node.is_null() {
            break;
        }
        let Some(last) = object_at(back) else {
            break;
        };
        node.store_plain(sentinel);
        node.offset(FOBJ_PREV).store_plain(last);
        node.offset(FOBJ_OBJECT).store_plain(c_api::wanted_object(k));
        c_api::wanted_object(k).offset(REF_STATE).compare_exchange_i32(1, 2);
        c_api::wanted_object(k).offset(REF_COUNT).increment_i32();
        last.store_plain(node);
        back.store_plain(node);
        size.store_plain(size.load_plain::<u64>().wrapping_add(1));
        add(&c_api::fobj_inserted);
    }
}

/// A region's waiting list takes the wanted objects by the runtime IDs they have here.
fn restore_waiting(region: Address, n: u32) -> Option<()> {
    let reader = c_api::reader();
    let at = region.offset(FOBJ_WAITING_IDS);
    let [mut begin, _, mut room] = reader.read::<[usize; 3]>(at)?;
    let bytes = 8 * n as usize;
    if bytes > room.checked_sub(begin)? {
        if begin != 0 {
            add(&c_api::fobj_conflict);
            return Some(());
        }
        begin = c_api::flight_alloc(bytes).value();
        if begin == 0 {
            return None;
        }
        room = begin + bytes;
    }
    let mut changed = 0;
    for k in 0..n {
        let id: u64 = reader.read(c_api::wanted_object(k).offset(component::RUNTIME_ID.offset))?;
        changed |= c_api::poke(Address::new(begin + 8 * k as usize), &id.to_le_bytes());
    }
    for (k, word) in [begin, begin + bytes, room].into_iter().enumerate() {
        changed |= c_api::poke(at.offset(8 * k), &word.to_le_bytes());
    }
    add(if changed != 0 { &c_api::fobj_written } else { &c_api::fobj_equal });
    Some(())
}

/// Compare a populated list or restore an empty one. Even a partial insertion counts as one write.
fn restore_field(s: Tables, mine: Tables, group: &[FobjRecord]) -> Option<()> {
    let first = group[0];
    let region = region(s, mine, first.region);
    let [begin, end] = fields(region)?;
    if first.field == FOBJ_WAITING {
        return restore_waiting(region, wanted(mine, group)?);
    }
    let slot = begin.wrapping_add(8 * first.field as usize);
    if slot >= end {
        return None;
    }
    let field = c_api::reader().read(Address::new(slot))?;
    let (sentinel, n) = field_list(field)?;
    let m = wanted(mine, group)?;
    if n != 0 {
        if n == m && (0..n).all(|i| c_api::field_object(i) == c_api::wanted_object(i)) {
            add(&c_api::fobj_equal);
        } else {
            add(&c_api::fobj_conflict);
        }
    } else if c_api::reader().read::<u64>(field.offset(FOBJ_SIZE)) != Some(0) {
        add(&c_api::fobj_conflict);
    } else {
        insert_objects(field, sentinel, m);
        add(&c_api::fobj_written);
    }
    Some(())
}

/// Reconcile each region and field group once.
pub fn admit_fobj(s: Tables, mine: Tables) {
    let counts = [&c_api::fobj_inserted, &c_api::fobj_conflict, &c_api::fobj_missing];
    for count in counts.into_iter().chain([&c_api::fobj_equal, &c_api::fobj_written, &c_api::fobj_groups]) {
        count.set(0);
    }
    if c_api::fobj_on.get() == 0 {
        return;
    }
    for group in s.fobj().chunk_by(|a, b| a.region == b.region && a.field == b.field) {
        add(&c_api::fobj_groups);
        if restore_field(s, mine, group).is_none() {
            add(&c_api::fobj_missing);
        }
    }
}

/// Processing times sort by module.
pub fn pmod_order(a: &PmodRecord, b: &PmodRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// Match a processing module against the replacement or game vtable after reading its class.
fn processing(o: Address) -> bool {
    if o.is_null() {
        return false;
    }
    let Some(vt) = c_api::reader().read::<usize>(o) else {
        return false;
    };
    let test = c_api::pmod_vt.get();
    vt == if test != 0 { test } else { image::address(PMOD_VTABLE).value() }
}

/// The due time and the time the processing state began, as two separate reads.
fn times(o: Address) -> Option<(u64, u64)> {
    let reader = c_api::reader();
    Some((reader.read(o.offset(PMOD_NEXT))?, reader.read(o.offset(PMOD_SINCE))?))
}

/// Keep both processing times once per module.
pub fn capture_pmod(t: Tables) {
    let mut cap = 0;
    for i in 0..t.id_count() {
        let o = source(t, i);
        if !processing(o) {
            continue;
        }
        let portable = t.id(i).1;
        let Some((next, since)) = times(o) else {
            continue;
        };
        if !t.push_pmod(&mut cap, &PmodRecord { portable, next, since }) {
            return;
        }
    }
    t.finish_pmod();
}

/// When either time differs restore both, due time first.
pub fn admit_pmod(s: Tables, mine: Tables) {
    for counter in [&c_api::pmod_missing, &c_api::pmod_equal, &c_api::pmod_written] {
        counter.set(0);
    }
    if c_api::pmod_on.get() == 0 {
        return;
    }
    for r in s.pmod() {
        let o = resolve(mine, r.portable);
        let Some(have) = processing(o).then(|| times(o)).flatten() else {
            add(&c_api::pmod_missing);
            continue;
        };
        if have == (r.next, r.since) {
            add(&c_api::pmod_equal);
        } else {
            o.offset(PMOD_NEXT).store_plain(r.next);
            o.offset(PMOD_SINCE).store_plain(r.since);
            add(&c_api::pmod_written);
        }
    }
}

/// Ask X4 to fill the resource needs using the current horizon from its parameters.
pub fn fill(o: Address) {
    let Some(params) = object_at(image::address(game_parameters::global::INSTANCE.rva)) else {
        return;
    };
    let at = params.offset(game_parameters::proposed::NEEDS_HORIZON);
    let Some(horizon) = c_api::reader().read::<f64>(at) else {
        return;
    };
    type Fill = extern "C" fn(Address, f64, u8, i32);
    let fill: Fill = x4::data::container::proposed::function::FILL_RESOURCE_NEEDS.as_c_fn();
    fill(o, horizon, 1, 0);
}

/// Identify containers by the inherited time setter, publishing the kind before the final slot read.
pub fn container(o: Address, kind: &mut u32) -> bool {
    *kind = 0;
    if o.is_null() {
        return false;
    }
    let reader = c_api::reader();
    let Some(vt) = reader.read::<usize>(o) else {
        return false;
    };
    let test = c_api::need_vt.get();
    if test != 0 {
        *kind = 1;
        return vt == test;
    }
    let vt = c_api::canonical_vtable(vt);
    let end = image::address(x4::data::image::rva::END).value();
    let slot = 8 * NEED_SLOT as usize;
    if vt < c_api::image_start() || vt >= end.wrapping_sub(slot + 8) {
        return false;
    }
    let class = Address::new(vt);
    *kind = image::rva900_of(class) as u32;
    reader.read::<Address>(class.offset(slot)) == Some(image::address(NEED_SLOT_FN))
}

/// Hash the inline or external ware ID with FNV-1a, reserving zero for a failed read.
pub fn ware_key(ware: Address) -> u64 {
    if ware.is_null() {
        return 0;
    }
    let reader = c_api::reader();
    let Some([first, second, len, cap]) = reader.read::<[usize; 4]>(ware.offset(x4::data::ware::ID)) else {
        return 0;
    };
    let mut text = [0u8; 64];
    if len == 0 || len > text.len() || cap < len {
        return 0;
    }
    if cap < 16 {
        text[..8].copy_from_slice(&first.to_ne_bytes());
        text[8..16].copy_from_slice(&second.to_ne_bytes());
    } else if !reader.read_into(Address::new(first), &mut text[..len]) {
        return 0;
    }
    let mut h = 14_695_981_039_346_656_037u64;
    for &byte in &text[..len] {
        h = (h ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
    }
    h.max(1)
}

/// A null map has no entries. A capacity of two stores them inline.
fn entries(map: Address) -> Option<(Address, usize)> {
    if map.is_null() {
        return Some((Address::NULL, 0));
    }
    let reader = c_api::reader();
    let cap: usize = reader.read(map.offset(NEED_CAP))?;
    let len: usize = reader.read(map.offset(NEED_COUNT))?;
    if cap < 2 || len > cap || len > NEED_MAX {
        return None;
    }
    let base = if cap == 2 { map } else { object_at(map)? };
    Some((base, len))
}

/// Decode one ware and amount. If the name is unreadable both outputs still receive the decoded result.
pub fn read_entry(at: Address, ware: &mut u64, amount: &mut i32) -> bool {
    let reader = c_api::reader();
    let Some(encoded) = reader.read::<usize>(at) else {
        return false;
    };
    let Some(value) = reader.read::<u32>(at.offset(NEED_AMOUNT)) else {
        return false;
    };
    *ware = ware_key(Address::new(at.value() ^ encoded));
    *amount = ((encoded as u32 & NEED_MASK) ^ value) as i32;
    *ware != 0
}

/// The head precedes the two maps, with each map ordered by ware.
pub fn need_order(a: &NeedRecord, b: &NeedRecord) -> i32 {
    (a.portable, a.which, a.ware).cmp(&(b.portable, b.which, b.ware)) as i32
}

/// Read the validity byte followed by the two map pointers.
fn needs(o: Address) -> Option<(u8, [Address; 2])> {
    let reader = c_api::reader();
    let valid = reader.read(o.offset(NEED_VALID))?;
    let a = reader.read(o.offset(NEED_MAP))?;
    let b = reader.read(o.offset(NEED_MAP2))?;
    Some((valid, [a, b]))
}

/// A failed append stops the capture. A failed read rolls back just this container.
enum CaptureError {
    /// A package append could not grow the table.
    Full,
    /// A map header, entry or ware ID failed validation.
    Unreadable,
}

/// Append the two maps after the container's head, retaining the original read order.
fn save_maps(t: Tables, i: u32, maps: [Address; 2], cap: &mut u32) -> Result<(), CaptureError> {
    for (m, map) in maps.into_iter().enumerate() {
        let (base, n) = entries(map).ok_or(CaptureError::Unreadable)?;
        for e in 0..n {
            let portable = t.id(i).1;
            let mut r = NeedRecord { portable, ware: 0, amount: 0, which: (m + 1) as u8, flags: 0, pad: 0 };
            if !read_entry(base.offset(NEED_ENTRY * e), &mut r.ware, &mut r.amount) {
                return Err(CaptureError::Unreadable);
            }
            if !t.push_need(cap, &r) {
                return Err(CaptureError::Full);
            }
        }
    }
    Ok(())
}

/// Capture a complete head and both maps for each container with cached needs.
pub fn capture_need(t: Tables) {
    let mut cap = 0;
    for i in 0..t.id_count() {
        let o = source(t, i);
        let mut kind = 0;
        if !container(o, &mut kind) {
            continue;
        }
        let Some((valid, maps)) = needs(o) else {
            continue;
        };
        let flags =
            u8::from(valid != 0) | (u8::from(!maps[0].is_null()) << 1) | (u8::from(!maps[1].is_null()) << 2);
        if flags == 0 {
            continue;
        }
        let first = t.need_count();
        let portable = t.id(i).1;
        let head = NeedRecord { portable, ware: u64::from(kind), amount: 0, which: 0, flags, pad: 0 };
        if !t.push_need(&mut cap, &head) {
            return;
        }
        match save_maps(t, i, maps, &mut cap) {
            Ok(()) => {}
            Err(CaptureError::Full) => return,
            Err(CaptureError::Unreadable) => t.truncate_need(first),
        }
    }
    t.finish_need();
}

/// Match the local wares in their own order. The write pass rereads the encoding word for each change.
fn compare_map(map: Address, had: bool, records: &[NeedRecord], write: bool) -> Option<usize> {
    if had == map.is_null() {
        return None;
    }
    let (base, n) = entries(map)?;
    if n != records.len() {
        return None;
    }
    let mut differ = 0;
    for i in 0..n {
        let at = base.offset(NEED_ENTRY * i);
        let (mut ware, mut amount) = (0, 0);
        if !read_entry(at, &mut ware, &mut amount) {
            return None;
        }
        let r = records.iter().find(|r| r.ware == ware)?;
        if r.amount != amount {
            differ += 1;
            if write {
                let mask = at.load_plain::<u32>() & NEED_MASK;
                at.offset(NEED_AMOUNT).store_plain(mask ^ r.amount as u32);
            }
        }
    }
    Some(differ)
}

/// Check both maps even if the first fails. The second pass may partially write, as in the C admission.
fn restore_needs(mine: Tables, group: &[NeedRecord]) -> Option<()> {
    let head = group[0];
    let rest = &group[1..];
    let split = rest.iter().take_while(|r| r.which == 1).count();
    let (first, second) = rest.split_at(split);
    add(&c_api::need_seen);
    let o = resolve(mine, head.portable);
    let mut kind = 0;
    if head.which != 0 || !container(o, &mut kind) || kind != head.ware as u32 {
        return None;
    }
    let (mut valid, mut maps) = needs(o)?;
    let had_first = head.flags & 2 != 0;
    let had_second = head.flags & 4 != 0;
    if had_first && maps[0].is_null() {
        c_api::fill_needs(o);
        add(&c_api::need_filled);
        (valid, maps) = needs(o)?;
    }
    let a = compare_map(maps[0], had_first, first, false);
    let b = compare_map(maps[1], had_second, second, false);
    let want = head.flags & 1;
    let change_valid = (valid != 0) != (want != 0);
    if a.is_none() || b.is_none() {
        add(&c_api::need_apart);
    } else if a == Some(0) && b == Some(0) && !change_valid {
        add(&c_api::need_equal);
    } else {
        compare_map(maps[0], had_first, first, true);
        compare_map(maps[1], had_second, second, true);
        if change_valid {
            o.offset(NEED_VALID).store_plain(want);
        }
        add(&c_api::need_patched);
    }
    Some(())
}

/// Rebuild missing cached needs on demand, then reconcile the two maps of each container.
pub fn admit_need(s: Tables, mine: Tables) {
    let counts = [&c_api::need_missing, &c_api::need_apart, &c_api::need_patched];
    for count in counts.into_iter().chain([&c_api::need_equal, &c_api::need_filled, &c_api::need_seen]) {
        count.set(0);
    }
    if c_api::need_on.get() == 0 {
        return;
    }
    for group in s.need().chunk_by(|a, b| a.portable == b.portable) {
        if restore_needs(mine, group).is_none() {
            add(&c_api::need_missing);
        }
    }
}

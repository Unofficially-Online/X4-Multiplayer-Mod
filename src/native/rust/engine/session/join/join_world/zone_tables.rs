//! The join's savers of the zones' space reservations and of the zone reference table (session/join/
//! join_world/capture/zone_tables.h, RESV and ZREF). RESV: Zone::GetSafePos adds every reservation's stored
//! box; the joiner's load imported each with a zeroed box, refilled from its own state a few ulps apart. The
//! capture takes every zone's reservation tree by the zone's and the owner's portable IDs and the index (the
//! box raw, the expiry); the admission writes the session's where they differ. ZREF: a temporary zone's kill
//! check keeps an empty zone while the table holds a count for it or a recent time; no save holds the table.
//! The capture takes every entry of a zone with a session key (count, time); the admission makes an entry the
//! joiner lacks with X4's own call, then gives each the session's time, and the session's count when that is
//! the higher one (a count is never lowered). Every X4 read goes through the join's reader. Kept C, reached
//! by import: the switches, every counter (the JOIN status row reads them by name), the table's test
//! header, the lock and the add (tests replace both; the natives behind them call X4), join_poke,
//! join_object.
use x4::Address;
use x4::c::*;
use crate::win_ffi::c_long;
use x4::image;

use super::c_api::{self, Tables};
use super::nav_capture;
use super::records::*;

/// The zone's class (U::Zone, C's JOIN_ZONE_VTABLE).
pub const ZONE_VTABLE: u32 = 0x2b6_6080;
/// The zone's reservation tree: its header.
pub const RESV_TREE: usize = 0x3b0;
/// The tree's first node in order.
pub const RESV_BEGIN: usize = 0x3d0;
/// The tree's node count.
pub const RESV_COUNT: usize = 0x3d8;
/// A node's owner (a runtime ID).
pub const RESV_OWNER: usize = 0x20;
/// A node's index.
pub const RESV_INDEX: usize = 0x28;
/// A node's box (RESV_BOX_BYTES).
pub const RESV_BOX: usize = 0x30;
/// A node's expiry (a double).
pub const RESV_EXPIRY: usize = 0xa0;
/// The most nodes a zone's tree is walked for.
pub const RESV_MAX: u64 = 100_000;
/// The zone reference table's header.
pub const ZREF_HEAD: u32 = 0x2f5_e400;
/// The table's first entry in order (in the header).
pub const ZREF_BEGIN: usize = 0x20;
/// The table's entry count (in the header).
pub const ZREF_SIZE: usize = 0x28;
/// An entry's key: the zone's runtime ID.
pub const ZREF_KEY: usize = 0x20;
/// An entry's count (a 32-bit signed).
pub const ZREF_COUNT: usize = 0x28;
/// An entry's time (a double).
pub const ZREF_TIME: usize = 0x30;
/// The most entries the table is walked for.
pub const ZREF_MAX: u64 = 1_000_000;
/// The deepest descent of a tree step.
const DEPTH: u32 = 128;

/// `counter` one higher.
fn add(counter: &CVar<u64>) {
    counter.set(counter.get().wrapping_add(1));
}

/// The pointer at `at`; None on a read failure.
fn pointer(at: Address) -> Option<Address> {
    c_api::reader().read::<usize>(at).map(Address::new)
}

/// `o` is a zone: its class read through the reader (C's join_resv_zone).
pub fn resv_zone(o: Address) -> bool {
    !o.is_null() && c_api::reader().read::<usize>(o) == Some(image::address(ZONE_VTABLE).value())
}

/// The in-order successor in an X4 tree, as X4's own walk takes it (right +0x10, left +8, parent +0); None
/// on a read failure or a descent deeper than DEPTH (C's join_resv_next, NULL).
fn successor(node: Address) -> Option<Address> {
    let right = pointer(node.offset(0x10))?;
    if !right.is_null() {
        let mut r = right;
        for _ in 0..DEPTH {
            let left = pointer(r.offset(8))?;
            if left.is_null() {
                return Some(r);
            }
            r = left;
        }
        return None;
    }
    let mut q = node;
    for _ in 0..DEPTH {
        let p = pointer(q).filter(|p| !p.is_null())?;
        if pointer(p.offset(8))? == q {
            return Some(p);
        }
        q = p;
    }
    None
}

/// Each node of the tree with header `header` in order (first at `first_at`, count at `count_at`, at most
/// `max`; empty at once when `empty_ends`); `visit` false stops. The node count, -1 on a broken walk.
fn walk(
    header: Address,
    first_at: Address,
    count_at: Address,
    max: u64,
    empty_ends: bool,
    visit: &mut dyn FnMut(Address) -> bool,
) -> c_long {
    let reader = c_api::reader();
    let Some(mut node) = pointer(first_at) else {
        return -1;
    };
    let Some(count) = reader.read::<u64>(count_at) else {
        return -1;
    };
    if count > max {
        return -1;
    }
    if empty_ends && count == 0 {
        return 0;
    }
    let mut seen: u64 = 0;
    while !node.is_null() && node != header {
        if seen >= count {
            return -1;
        }
        seen += 1;
        if !visit(node) {
            return seen as c_long;
        }
        node = successor(node).unwrap_or(Address::NULL);
    }
    if node == header && seen == count { seen as c_long } else { -1 }
}

/// Each node of a zone's reservation tree in order (C's join_resv_walk; a NULL visit there is one that
/// always goes on).
pub fn resv_walk(zone: Address, visit: &mut dyn FnMut(Address) -> bool) -> c_long {
    walk(zone.offset(RESV_TREE), zone.offset(RESV_BEGIN), zone.offset(RESV_COUNT), RESV_MAX, false, visit)
}

/// The reservation at `node` of the zone `zone` (a portable ID); None when a read fails or the owner has no
/// portable key (C's join_resv_capture_visit's record).
fn resv_read(node: Address, zone: u64) -> Option<ResvRecord> {
    let reader = c_api::reader();
    let mut r = ResvRecord { zone: 0, owner: 0, index: 0, space: [0; RESV_BOX_BYTES], expiry: 0.0 };
    let owner = reader.read::<u64>(node.offset(RESV_OWNER))?;
    r.index = reader.read::<u64>(node.offset(RESV_INDEX))?;
    if !reader.read_into(node.offset(RESV_BOX), &mut r.space) {
        return None;
    }
    r.expiry = f64::from_bits(reader.read::<u64>(node.offset(RESV_EXPIRY))?);
    r.zone = zone;
    r.owner = c_api::portable_key(owner);
    (r.owner != 0).then_some(r)
}

/// RESV records' order: by zone, owner, index (C's join_resv_cmp).
pub fn resv_order(a: &ResvRecord, b: &ResvRecord) -> i32 {
    (a.zone, a.owner, a.index).cmp(&(b.zone, b.owner, b.index)) as i32
}

/// RESV: every zone's reservation tree of t's identities, sorted by C's qsort and kept once per (zone, owner,
/// index); a full table ends the capture unsorted (C's join_capture_resv).
pub fn capture_resv(t: Tables) {
    let mut cap = 0u32;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        if portable == 0 {
            continue;
        }
        let o = c_api::object(runtime);
        if !resv_zone(o) {
            continue;
        }
        let mut failed = false;
        resv_walk(o, &mut |node| match resv_read(node, portable) {
            None => true,
            Some(r) => {
                failed = !t.push_resv(&mut cap, &r);
                !failed
            }
        });
        if failed {
            return;
        }
    }
    if t.resv_count() > 1 {
        t.sort_resv();
    }
    let records = t.resv_mut();
    let (mut k, mut i) = (0usize, 0usize);
    while i < records.len() {
        if k == 0 || resv_order(&records[k - 1], &records[i]) != 0 {
            records[k] = records[i];
            k += 1;
        }
        i += 1;
    }
    t.set_resv_count(k as u32);
}

/// The RESV admission: box and expiry written into the joiner's node of the same zone, owner and index
/// where they differ; unmatched joiner nodes counted as extra (C's join_admit_resv).
pub fn admit_resv(s: Tables, mine: Tables) {
    for counter in [&c_api::resv_written, &c_api::resv_equal, &c_api::resv_missing, &c_api::resv_extra] {
        counter.set(0);
    }
    if c_api::resv_on.get() == 0 {
        return;
    }
    let reader = c_api::reader();
    let (mut matched, mut nodes) = (0u64, 0u64);
    for r in s.resv() {
        let zone = c_api::object(c_api::runtime_of(mine, r.zone));
        let owner = c_api::runtime_of(mine, r.owner);
        let mut hit = Address::NULL;
        if owner != 0 && resv_zone(zone) {
            resv_walk(zone, &mut |node| {
                let Some(o) = reader.read::<u64>(node.offset(RESV_OWNER)) else {
                    return true;
                };
                let Some(index) = reader.read::<u64>(node.offset(RESV_INDEX)) else {
                    return true;
                };
                if o == owner && index == r.index {
                    hit = node;
                    return false;
                }
                true
            });
        }
        if hit.is_null() {
            add(&c_api::resv_missing);
            continue;
        }
        matched += 1;
        let changed = c_api::poke(hit.offset(RESV_BOX), &r.space)
            | c_api::poke(hit.offset(RESV_EXPIRY), &r.expiry.to_bits().to_le_bytes());
        add(if changed != 0 { &c_api::resv_written } else { &c_api::resv_equal });
    }
    for i in 0..mine.id_count() {
        let (runtime, portable) = mine.id(i);
        let o = if portable != 0 { c_api::object(runtime) } else { Address::NULL };
        if !resv_zone(o) {
            continue;
        }
        let n = resv_walk(o, &mut |_| true);
        if n > 0 {
            nodes += n as u64;
        }
    }
    c_api::resv_extra.set(nodes.saturating_sub(matched));
}

/// The zone reference table's header: the tests' when set, else X4's (C's join_zref_head).
fn zref_head() -> Address {
    let test = c_api::zref_head_test();
    if test.is_null() { image::address(ZREF_HEAD) } else { test }
}

/// Each entry of the zone reference table in order; the lock is the caller's (C's join_zref_walk).
pub fn zref_walk(visit: &mut dyn FnMut(Address) -> bool) -> c_long {
    let header = zref_head();
    walk(header, header.offset(ZREF_BEGIN), header.offset(ZREF_SIZE), ZREF_MAX, true, visit)
}

/// The entry of a zone's runtime ID, found as X4 finds it (the lowest key not below it, then equal); NULL
/// when it has none (C's join_zref_find).
pub fn zref_find(runtime: u64) -> Address {
    let header = zref_head();
    let reader = c_api::reader();
    if runtime == 0 {
        return Address::NULL;
    }
    let Some(mut at) = pointer(header.offset(8)) else {
        return Address::NULL;
    };
    let mut best = header;
    let mut d = 0u32;
    while !at.is_null() && d < DEPTH {
        let Some(key) = reader.read::<u64>(at.offset(ZREF_KEY)) else {
            return Address::NULL;
        };
        let side = if key < runtime {
            0x10
        } else {
            best = at;
            8
        };
        let Some(next) = pointer(at.offset(side)) else {
            return Address::NULL;
        };
        at = next;
        d += 1;
    }
    if best != header && reader.read::<u64>(best.offset(ZREF_KEY)) == Some(runtime) {
        best
    } else {
        Address::NULL
    }
}

/// The table entry at `node`; None when a read fails or the zone has no session key (C's
/// join_zref_capture_visit's record).
fn zref_read(node: Address) -> Option<ZrefRecord> {
    let reader = c_api::reader();
    let runtime = reader.read::<u64>(node.offset(ZREF_KEY))?;
    let count = reader.read::<i32>(node.offset(ZREF_COUNT))?;
    let time = f64::from_bits(reader.read::<u64>(node.offset(ZREF_TIME))?);
    let zone = nav_capture::nav_key(runtime);
    (zone != 0).then_some(ZrefRecord { zone, count, pad: 0, time })
}

/// ZREF records' order: by zone (C's join_zref_cmp).
pub fn zref_order(a: &ZrefRecord, b: &ZrefRecord) -> i32 {
    a.zone.cmp(&b.zone) as i32
}

/// ZREF: every entry of a zone with a session key under X4's lock, sorted by C's qsort and kept once per zone
/// (C's join_capture_zref).
pub fn capture_zref(t: Tables) {
    let mut cap = 0u32;
    c_api::zref_lock(true);
    zref_walk(&mut |node| match zref_read(node) {
        None => true,
        Some(r) => t.push_zref(&mut cap, &r),
    });
    c_api::zref_lock(false);
    if t.zref_count() > 1 {
        t.sort_zref();
    }
    let records = t.zref_mut();
    let (mut k, mut i) = (0usize, 0usize);
    while i < records.len() {
        if k == 0 || records[k - 1].zone != records[i].zone {
            records[k] = records[i];
            k += 1;
        }
        i += 1;
    }
    t.set_zref_count(k as u32);
}

/// The ZREF admission under X4's lock: an entry per record (made by X4's call if missing), the session's
/// time and the higher count; the joiner's other entries stay and count as extra (C's join_admit_zref).
pub fn admit_zref(s: Tables, mine: Tables) {
    let counters = [&c_api::zref_written, &c_api::zref_equal, &c_api::zref_made];
    let others = [&c_api::zref_missing, &c_api::zref_extra, &c_api::zref_higher];
    for counter in counters.into_iter().chain(others) {
        counter.set(0);
    }
    let n = s.zref_count();
    if c_api::zref_on.get() == 0 || n == 0 {
        return;
    }
    let Some(mut buffer) = c_api::U64s::new(n) else {
        return;
    };
    let kept = buffer.entries();
    let mut nkept = 0usize;
    let reader = c_api::reader();
    c_api::zref_lock(true);
    for r in s.zref() {
        let runtime = c_api::runtime_of(mine, r.zone);
        let zone = c_api::object(runtime);
        if zone.is_null() {
            add(&c_api::zref_missing);
            continue;
        }
        let mut node = zref_find(runtime);
        let mut count = r.count;
        if node.is_null() {
            c_api::zref_add(zone);
            node = zref_find(runtime);
            if node.is_null() {
                add(&c_api::zref_missing);
                continue;
            }
            add(&c_api::zref_made);
        } else if let Some(own) = reader.read::<i32>(node.offset(ZREF_COUNT)).filter(|&own| own > count) {
            count = own;
            add(&c_api::zref_higher);
        }
        let changed = c_api::poke(node.offset(ZREF_COUNT), &count.to_le_bytes())
            | c_api::poke(node.offset(ZREF_TIME), &r.time.to_bits().to_le_bytes());
        add(if changed != 0 { &c_api::zref_written } else { &c_api::zref_equal });
        kept[nkept] = runtime;
        nkept += 1;
    }
    let kept = &mut kept[..nkept];
    kept.sort_unstable();
    zref_walk(&mut |node| {
        let runtime = reader.read::<u64>(node.offset(ZREF_KEY));
        if runtime.is_some_and(|runtime| kept.binary_search(&runtime).is_err()) {
            add(&c_api::zref_extra);
        }
        true
    });
    c_api::zref_lock(false);
}

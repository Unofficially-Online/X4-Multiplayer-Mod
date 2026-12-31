//! The join's savers of the NPCs' connections and of the pending warps' destinations (session/join/
//! join_world/capture/listeners_1.h, CONN and WARP). CONN: a pilot walks to its post unless its connection to
//! the ship's control post is connected; the joiner's load leaves a waiting ship's pairs unconnected. The
//! capture takes every NPC connection with a partner, and each partner's own partner, by owner and ID; the
//! admission sets a joiner connection's partner where it is null and the record's partner resolves. WARP: the
//! save writes a warp's destination as a position and an angle, so the joiner's rebuilt rotation was an ulp
//! off. The capture takes the destination transform of every pending WarpEvent of a keyed source with its
//! place among that source's warps; the admission writes the session's into the joiner's event at the same
//! place (first the warps the boot event hold keeps, then those still in the source's tree). A connection whose ID
//! is one PC's own (with sectors that have owners: all made in play) goes by its place at its owner. Every X4 read
//! goes through the join's reader. Kept C, reached by import: the switches and every counter (the JOIN status
//! row reads them by name), the boot event hold's warps (session/join), the event queue's header,
//! join_poke, join_object.
use crate::win_ffi::c_long;
use x4::Address;
use x4::c::*;
use x4::image;

use super::c_api::{self, Tables};
use super::events_capture;
use super::records::*;
use super::x4_needs::*;
use crate::determinism::creation::runtime_ids::routes_resolve;
use crate::determinism::creation::world_created::reads_guard;

/// The most events of one source's tree walked.
const WARP_EVENTS: u64 = 4096;
/// The most queue nodes the capture walks.
const WARP_SOURCES: u64 = 200_000;
/// The most warps of one source captured.
const WARP_PLACES: u32 = 64;

/// `counter` one higher.
fn add(counter: &CVar<u64>) {
    counter.set(counter.get().wrapping_add(1));
}

/// The pointer at `at`; None on a read failure.
fn pointer(at: Address) -> Option<Address> {
    c_api::reader().read::<usize>(at).map(Address::new)
}

/// A non-null pointer at `at`; None on a read failure or a null.
fn object_at(at: Address) -> Option<Address> {
    pointer(at).filter(|p| !p.is_null())
}

/// `o` is of the class at `rva`, its class read through the reader.
fn of_class(o: Address, rva: u32) -> bool {
    !o.is_null() && c_api::reader().read::<usize>(o) == Some(image::address(rva).value())
}

/// `c` is a U::Connection (C's join_conn_is).
pub fn conn_is(c: Address) -> bool {
    of_class(c, CONN_VTABLE)
}

/// `o` is a U::NPC (C's join_conn_npc).
pub fn conn_npc(o: Address) -> bool {
    of_class(o, CONN_NPC_VTABLE)
}

/// Each U::Connection of a component, bucket by bucket along each ring; `visit` false stops (C's
/// join_conn_walk). The count, or -1 on a broken container.
pub fn conn_walk(component: Address, visit: &mut dyn FnMut(Address) -> bool) -> c_long {
    conn_walk_places(component, &mut |conn, _| visit(conn))
}

/// In the name of a connection that goes by its place: no ID has this bit.
const BY_PLACE: u64 = 1 << 63;

/// The name of the connection `conn` at `place` (`conn_walk_places`). What X4 made it of is in it, too: when a save has one tie
/// less than the ring had, the next one is not taken for it.
fn place_name(conn: Address, place: u64) -> u64 {
    let made_of = object_at(conn.offset(CONN_TEMPLATE)).map_or(0, reads_guard::record_name);
    BY_PLACE | (made_of ^ made_of >> 32) << 39 >> 1 | place
}

/// `conn_walk`, and `visit` gets each connection's place, too: the bucket above bit 32, then the number in the ring from 1 on.
fn conn_walk_places(component: Address, visit: &mut dyn FnMut(Address, u64) -> bool) -> c_long {
    let reader = c_api::reader();
    if component.is_null() {
        return -1;
    }
    let Some(c) = pointer(component.offset(CONN_CONTAINER)) else {
        return -1;
    };
    if c.is_null() {
        return 0;
    }
    let Some(b) = pointer(c) else {
        return -1;
    };
    let Some(e) = pointer(c.offset(8)) else {
        return -1;
    };
    if b.is_null() || e < b {
        return -1;
    }
    let span = e.value() - b.value();
    if span % CONN_BUCKET != 0 || span / CONN_BUCKET > CONN_BUCKETS {
        return -1;
    }
    let mut seen: c_long = 0;
    let mut k = b;
    while k < e {
        let Some(head) = pointer(k) else {
            return -1;
        };
        let Some(size) = reader.read::<u64>(k.offset(8)) else {
            return -1;
        };
        if size > CONN_LIST_MAX {
            return -1;
        }
        if size != 0 {
            if head.is_null() {
                return -1;
            }
            let Some(mut node) = pointer(head) else {
                return -1;
            };
            let mut n = 0u64;
            while !node.is_null() && node != head {
                let conn = node.offset(CONN_NODE);
                n += 1;
                if n > size || !conn_is(conn) {
                    return -1;
                }
                seen += 1;
                if !visit(conn, ((k.value() - b.value()) as u64 / CONN_BUCKET as u64) << 32 | n) {
                    return seen;
                }
                let Some(next) = pointer(node) else {
                    return -1;
                };
                node = next;
            }
            if node != head || n != size {
                return -1;
            }
        }
        k = k.offset(CONN_BUCKET);
    }
    seen
}

/// The name the connection `conn` of the component `owner` goes by in a record: its ID (`id`), where every PC gave it that
/// one. With sectors that have owners each PC gives ties numbers of its own list, and the joiner's load gives them others
/// again: then it is its place at its owner, which is the same everywhere.
fn conn_name(conn: Address, owner: Address, id: u64) -> u64 {
    if !routes_resolve::is_own(id) {
        return id;
    }
    let mut name = 0;
    conn_walk_places(owner, &mut |own, place| {
        name = if own == conn { place_name(conn, place) } else { 0 };
        own != conn
    });
    name
}

/// A connection's owner as a portable ID (0: none) and its ID (C's join_conn_key; the ID only matters with
/// an owner). The ID: see `conn_name`.
fn conn_key(conn: Address) -> (u64, u64) {
    let reader = c_api::reader();
    if !conn_is(conn) {
        return (0, 0);
    }
    let Some(id) = reader.read::<u64>(conn.offset(CONN_ID)) else {
        return (0, 0);
    };
    let Some(owner) = object_at(conn.offset(CONN_OWNER)) else {
        return (0, id);
    };
    match reader.read::<u64>(owner.offset(8)) {
        Some(runtime) if runtime != 0 => (c_api::portable_key(runtime), conn_name(conn, owner, id)),
        _ => (0, id),
    }
}

/// The record of a connection with a partner, pushed on t; false on a full table (C's join_conn_record).
fn conn_record(t: Tables, cap: &mut u32, conn: Address) -> bool {
    let Some(peer) = object_at(conn.offset(CONN_PEER)) else {
        return true;
    };
    let (owner, id) = conn_key(conn);
    let (peer_owner, peer_id) = conn_key(peer);
    if owner == 0 || id == 0 || peer_owner == 0 || peer_id == 0 {
        return true;
    }
    t.push_conn(cap, &ConnRecord { owner, id, peer_owner, peer_id })
}

/// CONN records' order: by owner, then ID (C's join_conn_cmp).
pub fn conn_order(a: &ConnRecord, b: &ConnRecord) -> i32 {
    (a.owner, a.id).cmp(&(b.owner, b.id)) as i32
}

/// CONN: every connection with a partner of t's NPCs, and each partner's own partner, sorted by C's qsort and
/// kept once per (owner, ID); a full table ends the capture unsorted (C's join_capture_conn).
pub fn capture_conn(t: Tables) {
    let mut cap = 0u32;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        if portable == 0 {
            continue;
        }
        let o = c_api::object(runtime);
        if !conn_npc(o) {
            continue;
        }
        let mut failed = false;
        conn_walk(o, &mut |conn| {
            if !conn_record(t, &mut cap, conn) {
                failed = true;
                return false;
            }
            let peer = object_at(conn.offset(CONN_PEER));
            if peer.is_some_and(|peer| !conn_record(t, &mut cap, peer)) {
                failed = true;
                return false;
            }
            true
        });
        if failed {
            return;
        }
    }
    if t.conn_count() > 1 {
        t.sort_conn();
    }
    let records = t.conn_mut();
    let (mut k, mut i) = (0usize, 0usize);
    while i < records.len() {
        if k == 0 || conn_order(&records[k - 1], &records[i]) != 0 {
            records[k] = records[i];
            k += 1;
        }
        i += 1;
    }
    t.set_conn_count(k as u32);
}

/// The joiner's connection with the ID or the place `id` (`conn_name`) of the object with portable ID `owner`; NULL when
/// none (C's join_conn_find).
fn conn_find(mine: Tables, owner: u64, id: u64) -> Address {
    let reader = c_api::reader();
    let runtime = c_api::runtime_of(mine, owner);
    let o = if runtime != 0 { c_api::object(runtime) } else { Address::NULL };
    let mut hit = Address::NULL;
    if !o.is_null() {
        conn_walk_places(o, &mut |conn, place| {
            let is_it = if id & BY_PLACE == 0 {
                reader.read::<u64>(conn.offset(CONN_ID)) == Some(id)
            } else {
                place_name(conn, place) == id
            };
            if is_it {
                hit = conn;
                return false;
            }
            true
        });
    }
    hit
}

/// The CONN admission: a joiner connection's null partner set to the record's where both resolve, another
/// partner a conflict; joiner NPC connections still without one counted as left (C's join_admit_conn).
pub fn admit_conn(s: Tables, mine: Tables) {
    let counters = [&c_api::conn_written, &c_api::conn_equal, &c_api::conn_missing];
    for counter in counters.into_iter().chain([&c_api::conn_conflict, &c_api::conn_left]) {
        counter.set(0);
    }
    if c_api::conn_on.get() == 0 {
        return;
    }
    for r in s.conn() {
        let a = conn_find(mine, r.owner, r.id);
        let b = if a.is_null() { Address::NULL } else { conn_find(mine, r.peer_owner, r.peer_id) };
        let now = if a.is_null() || b.is_null() { None } else { pointer(a.offset(CONN_PEER)) };
        let Some(now) = now else {
            add(&c_api::conn_missing);
            continue;
        };
        if now == b {
            add(&c_api::conn_equal);
        } else if !now.is_null() {
            add(&c_api::conn_conflict);
        } else if c_api::poke(a.offset(CONN_PEER), &b.value().to_le_bytes()) != 0 {
            add(&c_api::conn_written);
        } else {
            add(&c_api::conn_equal);
        }
    }
    for i in 0..mine.id_count() {
        let (runtime, portable) = mine.id(i);
        let o = if portable != 0 { c_api::object(runtime) } else { Address::NULL };
        if conn_npc(o) {
            conn_walk(o, &mut |conn| {
                if pointer(conn.offset(CONN_PEER)) == Some(Address::NULL) {
                    add(&c_api::conn_left);
                }
                true
            });
        }
    }
}

/// WARP records' order: by portable ID, then place (C's join_warp_cmp).
pub fn warp_order(a: &WarpRecord, b: &WarpRecord) -> i32 {
    (a.portable, a.index).cmp(&(b.portable, b.index)) as i32
}

/// A source's pending WarpEvent at `place` along its event tree, its due time into `time` (0 when unread);
/// NULL past the last; their count into `n` (C's join_warp_event).
pub fn warp_event(
    source: Address,
    place: u32,
    mut n: Option<&mut u32>,
    mut time: Option<&mut u64>,
) -> Address {
    let reader = c_api::reader();
    if let Some(n) = n.as_deref_mut() {
        *n = 0;
    }
    if source.is_null() {
        return Address::NULL;
    }
    let Some(q) = object_at(source.offset(0x20)) else {
        return Address::NULL;
    };
    let Some(count) = reader.read::<u64>(q.offset(0x28)) else {
        return Address::NULL;
    };
    let Some(mut e) = pointer(q.offset(0x20)) else {
        return Address::NULL;
    };
    let (mut hit, mut seen) = (Address::NULL, 0u32);
    let mut k = 0u64;
    while k < count && k < WARP_EVENTS && !e.is_null() {
        let Some(ev) = object_at(e.offset(0x28)) else {
            break;
        };
        let Some(class) = reader.read::<usize>(ev) else {
            break;
        };
        if class == image::address(WARP_VTABLE).value() {
            if seen == place && hit.is_null() {
                hit = ev;
                if let Some(time) = time.as_deref_mut() {
                    *time = reader.read::<u64>(e.offset(0x20)).unwrap_or(0);
                }
            }
            seen = seen.wrapping_add(1);
        }
        k += 1;
        e = events_capture::evq_next(e);
    }
    if let Some(n) = n {
        *n = seen;
    }
    hit
}

/// The warps of the source of queue node `node` pushed on t; false on a full table.
fn capture_source(t: Tables, cap: &mut u32, node: Address) -> bool {
    let reader = c_api::reader();
    let Some(src) = object_at(node.offset(0x28)) else {
        return true;
    };
    let key = match reader.read::<u64>(src.offset(8)) {
        Some(runtime) if runtime != 0 => c_api::portable_key(runtime),
        _ => 0,
    };
    if key == 0 {
        return true;
    }
    let mut n = 0u32;
    warp_event(src, u32::MAX, Some(&mut n), None);
    for k in 0..n.min(WARP_PLACES) {
        let mut r = WarpRecord { portable: 0, time: 0, index: 0, flags: 0, xform: [0; WARP_XFORM_BYTES] };
        let ev = warp_event(src, k, None, Some(&mut r.time));
        if ev.is_null() {
            continue;
        }
        let Some(xf) = object_at(ev.offset(WARP_XFORM)) else {
            continue;
        };
        if !reader.read_into(xf, &mut r.xform) {
            continue;
        }
        r.portable = key;
        r.index = k;
        if !t.push_warp(cap, &r) {
            return false;
        }
    }
    true
}

/// WARP: every pending warp of each keyed source in X4's event queue, sorted by C's qsort and kept once per
/// (portable, place); a full table ends the capture unsorted (C's join_capture_warp).
pub fn capture_warp(t: Tables) {
    let reader = c_api::reader();
    let mut cap = 0u32;
    let Some(count) = reader.read::<u64>(c_api::evq_at(events_capture::EVQ_COUNT)).filter(|&c| c != 0) else {
        return;
    };
    let Some(mut node) = pointer(c_api::evq_at(events_capture::EVQ_LEFT)) else {
        return;
    };
    let mut i = 0u64;
    while i < count && i < WARP_SOURCES && !node.is_null() {
        if !capture_source(t, &mut cap, node) {
            return;
        }
        i += 1;
        node = events_capture::evq_next(node);
    }
    if t.warp_count() > 1 {
        t.sort_warp();
    }
    let records = t.warp_mut();
    let (mut k, mut i) = (0usize, 0usize);
    while i < records.len() {
        if k == 0 || warp_order(&records[k - 1], &records[i]) != 0 {
            records[k] = records[i];
            k += 1;
        }
        i += 1;
    }
    t.set_warp_count(k as u32);
}

/// The WARP admission: each transform written into the joiner's event at the same place (the boot hold's
/// warps first, then the tree) where it differs; warps past a source's last are extra (C's join_admit_warp).
pub fn admit_warp(s: Tables, mine: Tables) {
    let counters = [&c_api::warp_written, &c_api::warp_equal, &c_api::warp_missing, &c_api::warp_extra];
    for counter in counters {
        counter.set(0);
    }
    if c_api::warp_on.get() == 0 {
        return;
    }
    let reader = c_api::reader();
    let records = s.warp();
    for (i, r) in records.iter().enumerate() {
        let o = c_api::object(c_api::runtime_of(mine, r.portable));
        let (mut n, mut held, mut tree) = (0u32, 0u32, 0u32);
        let mut ev = Address::NULL;
        if !o.is_null() {
            c_api::bootev_warp(o, u32::MAX, Some(&mut held));
            warp_event(o, u32::MAX, Some(&mut tree), None);
            n = held.wrapping_add(tree);
            ev = if r.index < held {
                c_api::bootev_warp(o, r.index, None)
            } else {
                warp_event(o, r.index - held, None, None)
            };
        }
        let last = i + 1 == records.len() || records[i + 1].portable != r.portable;
        if !o.is_null() && last && n > r.index.wrapping_add(1) {
            let extra = c_api::warp_extra.get();
            c_api::warp_extra.set(extra.wrapping_add(u64::from(n - r.index.wrapping_add(1))));
        }
        let xf = if ev.is_null() { None } else { object_at(ev.offset(WARP_XFORM)) };
        let mut now = [0u8; WARP_XFORM_BYTES];
        let Some(xf) = xf.filter(|&xf| reader.read_into(xf, &mut now)) else {
            add(&c_api::warp_missing);
            continue;
        };
        if now == r.xform {
            add(&c_api::warp_equal);
        } else if c_api::poke(xf, &r.xform) != 0 {
            add(&c_api::warp_written);
        } else {
            add(&c_api::warp_equal);
        }
    }
}

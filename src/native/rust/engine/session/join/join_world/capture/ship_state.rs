//! Shield recharge groups, ship words and the reference counts left by a load.
//! A docked child's group can first appear several ticks after admission.

use core::cmp::Ordering;

use x4::Address;
use x4::data::shield_group::proposed as group;
use x4::image;

use super::super::events_capture;
use super::super::objects_reset;
use super::super::poses_restore::REF_COUNT;
use super::super::views_weapons::VIEWF_STATION_VT;
use super::super::x4_needs::{SHGR_LIST, SHGR_SOURCE_VT};
use super::records::{SHPW_WORDS, ShgrRecord, ShgrWait, ShpwRecord};
use super::{Tables, add, c_api, economy_apply, object_at, resolve};

/// Ticks to wait after the first retry.
pub const SHGR_WAIT: u64 = 216_000;
/// The child key is already a runtime ID.
pub const SHGR_RUNTIME: u32 = 1;
/// Above the flags, one byte: the number the session's X4 gave the group's name. No other PC's need be the same.
pub const SHGR_NUMBER: u32 = 8;
/// The flags of a record.
const FLAGS: u32 = (1 << SHGR_NUMBER) - 1;
/// Capacity of the shared retry queue.
pub const SHGR_PENDING: u32 = 4096;
/// STNW: the float a container's first update re-initialises while it is negative; a load leaves it at -1 (C's
/// JOIN_STNW_FLOAT).
pub const STNW_FLOAT: usize = 0xa14;
/// The SHPW word holding that float in its high half, +0xa10 (C's JOIN_SHPW_TRAFFIC).
pub const SHPW_TRAFFIC: usize = 2;
/// STNW's kind and mask bit of a station (C's JOIN_STNW_STATION).
pub const STNW_STATION: u32 = 1;
/// STNW's kind and mask bit of a ship (C's JOIN_STNW_SHIP).
pub const STNW_SHIP: u32 = 2;

/// A container's nonempty, bounded list of group pointers.
fn groups(o: Address) -> Option<impl Iterator<Item = Address>> {
    if o.is_null() {
        return None;
    }
    let [begin, end] = c_api::reader().read::<[usize; 2]>(o.offset(SHGR_LIST))?;
    let bytes = end.checked_sub(begin)?;
    if bytes == 0 || bytes % 8 != 0 || bytes / 8 > 4096 {
        return None;
    }
    Some((begin..end).step_by(8).map(Address::new))
}

/// Read the child and the name's number before validating the recharge source embedded in the group.
fn identify(slot: Address) -> Option<(Address, u64, u32)> {
    let g = object_at(slot)?;
    let reader = c_api::reader();
    let child = reader.read(g.offset(group::CHILD))?;
    let number = reader.read(g.offset(group::KEY))?;
    let source = reader.read::<Address>(g.offset(group::RECHARGE_SOURCE))?;
    (source == image::address(SHGR_SOURCE_VT)).then_some((g, child, number))
}

/// The first group of the child with this runtime ID whose name has this key; `pad` is the record's.
fn find_group(o: Address, child: u64, key: u32, pad: u32) -> Option<Address> {
    let is_it = |(_, id, number): &(Address, u64, u32)| *id == child && c_api::shgr_key(*number) == Some(key);
    let (g, _, number) = groups(o)?.filter_map(identify).find(is_it)?;
    if number << SHGR_NUMBER != pad & !FLAGS {
        c_api::shgr_unlike();
    }
    Some(g)
}

/// Read the value and its change time separately and in order.
fn charge(g: Address) -> Option<(f64, f64)> {
    let reader = c_api::reader();
    Some((reader.read(g.offset(group::VALUE))?, reader.read(g.offset(group::CHANGED_TIME))?))
}

/// Use the runtime ID for a child that has no portable identity yet.
fn capture_group(container: u64, slot: Address) -> Option<ShgrRecord> {
    let (g, runtime, number) = identify(slot)?;
    let portable = c_api::portable_key(runtime);
    let (ship, flag) = if portable != 0 { (portable, 0) } else { (runtime, SHGR_RUNTIME) };
    if ship == 0 {
        return None;
    }
    let (value, changed) = charge(g)?;
    let Some(key) = c_api::shgr_key(number) else {
        c_api::shgr_unread();
        return None;
    };
    Some(ShgrRecord { container, ship, key, pad: flag | number << SHGR_NUMBER, value, changed })
}

/// Container, child and the key of the group's name, independent of how the child was identified.
pub fn shgr_order(a: &ShgrRecord, b: &ShgrRecord) -> i32 {
    (a.container, a.ship, a.key).cmp(&(b.container, b.ship, b.key)) as i32
}

/// Include containers under construction by using the resource cache's vtable test.
pub fn capture_shgr(t: Tables) {
    let mut cap = 0;
    for i in 0..t.id_count() {
        let (runtime, container) = t.id(i);
        if container == 0 {
            continue;
        }
        let o = c_api::object(runtime);
        let mut kind = 0;
        if !economy_apply::container(o, &mut kind) {
            continue;
        }
        let Some(slots) = groups(o) else { continue };
        for r in slots.filter_map(|slot| capture_group(container, slot)) {
            if !t.push_shgr(&mut cap, &r) {
                return;
            }
        }
    }
    t.finish_shgr();
}

/// Keep both runtime IDs even if the container lookup failed this time.
fn defer(container: u64, child: u64, r: &ShgrRecord) {
    let n = c_api::shgr_nwait.get();
    if child != 0 && container != 0 && n < SHGR_PENDING {
        c_api::shgr_nwait.set(n + 1);
        c_api::set_pending_group(
            n,
            ShgrWait { container, child, key: r.key, pad: r.pad, value: r.value, changed: r.changed },
        );
    }
}

/// Apply both fields to existing groups and queue missing groups for later tick boundaries.
pub fn admit_shgr(s: Tables, mine: Tables) {
    for counter in [
        &c_api::shgr_expired,
        &c_api::shgr_late_left,
        &c_api::shgr_late_written,
        &c_api::shgr_missing,
        &c_api::shgr_equal,
        &c_api::shgr_written,
    ] {
        counter.set(0);
    }
    c_api::shgr_nwait.set(0);
    c_api::shgr_wait_until.set(0);
    if c_api::shgr_on.get() == 0 {
        return;
    }
    for r in s.shgr() {
        let container = c_api::runtime_of(mine, r.container);
        let o = c_api::object(container);
        let child = if r.pad & SHGR_RUNTIME != 0 { r.ship } else { c_api::runtime_of(mine, r.ship) };
        let hit = if child != 0 { find_group(o, child, r.key, r.pad) } else { None };
        let Some(g) = hit else {
            defer(container, child, r);
            add(&c_api::shgr_missing);
            continue;
        };
        let value = c_api::poke(g.offset(group::VALUE), &r.value.to_ne_bytes());
        let time = c_api::poke(g.offset(group::CHANGED_TIME), &r.changed.to_ne_bytes());
        add(if value | time != 0 { &c_api::shgr_written } else { &c_api::shgr_equal });
    }
}

/// Retry up to and including the deadline. Only untouched groups may take a late value.
pub fn shgr_late(completed: u64) {
    let count = c_api::shgr_nwait.get();
    if count == 0 {
        return;
    }
    if c_api::shgr_wait_until.get() == 0 {
        c_api::shgr_wait_until.set(completed.wrapping_add(SHGR_WAIT));
    }
    let mut keep = 0;
    for i in 0..count {
        let w = c_api::pending_group(i);
        let Some(g) = find_group(c_api::object(w.container), w.child, w.key, w.pad) else {
            if completed < c_api::shgr_wait_until.get() {
                c_api::set_pending_group(keep, w);
                keep += 1;
            } else {
                add(&c_api::shgr_expired);
            }
            continue;
        };
        if charge(g) == Some((0.0, 0.0)) {
            g.offset(group::VALUE).store_plain(w.value);
            g.offset(group::CHANGED_TIME).store_plain(w.changed);
            add(&c_api::shgr_late_written);
        } else {
            add(&c_api::shgr_late_left);
        }
    }
    c_api::shgr_nwait.set(keep);
    if keep == 0 {
        c_api::shgr_wait_until.set(0);
    }
}

/// Match the ship classes XS through XL against C's table in its original order.
fn is_ship(o: Address) -> bool {
    if o.is_null() {
        return false;
    }
    let Some(vt) = c_api::reader().read::<usize>(o) else { return false };
    vt >= c_api::image_start() && (0..5).any(|i| vt == image::address(c_api::ship_vtable(i)).value())
}

/// A ship (one of SHPW's classes), a station, else 0 (C's join_stnw_kind).
pub fn stnw_kind(o: Address) -> u32 {
    if is_ship(o) {
        return STNW_SHIP;
    }
    if o.is_null() {
        return 0;
    }
    match c_api::reader().read::<usize>(o) {
        Some(vt) if vt == image::address(VIEWF_STATION_VT).value() => STNW_STATION,
        _ => 0,
    }
}

/// Ship words are keyed by portable ID alone.
pub fn shpw_order(a: &ShpwRecord, b: &ShpwRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// Discard a ship at the first unreadable word; a station's record holds the traffic word alone (STNW).
fn ship_words(o: Address, kind: u32) -> Option<[u64; SHPW_WORDS]> {
    let mut words = [0; SHPW_WORDS];
    for (k, word) in words.iter_mut().enumerate() {
        if kind == STNW_SHIP || k == SHPW_TRAFFIC {
            *word = c_api::reader().read(o.offset(c_api::ship_offset(k)))?;
        }
    }
    Some(words)
}

/// Capture every complete ship record, and every station's traffic word (STNW), even when the admissions are
/// disabled.
pub fn capture_shpw(t: Tables) {
    let mut cap = 0;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        if portable == 0 {
            continue;
        }
        let o = c_api::object(runtime);
        let kind = stnw_kind(o);
        if kind == 0 {
            continue;
        }
        let Some(word) = ship_words(o, kind) else { continue };
        if !t.push_shpw(&mut cap, &ShpwRecord { portable, word }) {
            return;
        }
    }
    t.finish_shpw();
}

/// Restore every selected word and count each changed ship only once.
pub fn admit_shpw(s: Tables, mine: Tables) {
    for counter in [&c_api::shpw_missing, &c_api::shpw_equal, &c_api::shpw_written] {
        counter.set(0);
    }
    if c_api::shpw_on.get() == 0 {
        return;
    }
    for r in s.shpw() {
        let o = resolve(mine, r.portable);
        let kind = stnw_kind(o);
        if kind == STNW_STATION {
            continue; // STNW's
        }
        if kind != STNW_SHIP {
            add(&c_api::shpw_missing);
            continue;
        }
        let mut changed = 0;
        for (k, word) in r.word.iter().enumerate() {
            if c_api::shpw_mask.get() >> k & 1 != 0 {
                changed |= c_api::poke(o.offset(c_api::ship_offset(k)), &word.to_ne_bytes());
            }
        }
        add(if changed != 0 { &c_api::shpw_written } else { &c_api::shpw_equal });
    }
}

/// STNW at the admission: the session's float +0xa14 (4 bytes, the traffic level beside it untouched) on the
/// stations (mask bit 1) and ships (bit 2) where it differs; a ship whose whole qword SHPW writes is SHPW's.
pub fn admit_stnw(s: Tables, mine: Tables) {
    for counter in [&c_api::stnw_written, &c_api::stnw_equal, &c_api::stnw_missing] {
        counter.set(0);
    }
    let mask = c_api::stnw_mask.get();
    if mask == 0 {
        return;
    }
    for r in s.shpw() {
        let o = resolve(mine, r.portable);
        let kind = stnw_kind(o);
        let want = (r.word[SHPW_TRAFFIC] >> 32) as u32;
        if kind == 0 {
            add(&c_api::stnw_missing);
            continue;
        }
        if mask & kind == 0 {
            continue;
        }
        if kind == STNW_SHIP && c_api::shpw_on.get() != 0 && c_api::shpw_mask.get() >> SHPW_TRAFFIC & 1 != 0 {
            continue; // SHPW writes the qword
        }
        let written = c_api::poke(o.offset(STNW_FLOAT), &want.to_ne_bytes()) != 0;
        add(if written { &c_api::stnw_written } else { &c_api::stnw_equal });
    }
}

/// RCNT tries every matching ID until an object resolves, including duplicate portable keys.
fn counted_object(mine: Tables, portable: u64) -> Option<(Address, u32)> {
    for i in 0..mine.id_count() {
        let (runtime, key) = mine.id(i);
        if key != portable {
            continue;
        }
        let o = c_api::object(runtime);
        if !o.is_null() {
            if !objects_reset::rcnt_type(o) {
                return None;
            }
            let at = o.offset(REF_COUNT);
            return Some((o, c_api::reader().read(at)?));
        }
    }
    None
}

/// An event source's tree of waiting events (C's JOIN_RCNT_QUEUE).
const RCNT_QUEUE: usize = 0x20;
/// The most events EVQT reads of one source (C's JOIN_RCNT_QUEUED_MAX).
const RCNT_QUEUED_MAX: u64 = 4096;
/// An event's handle on its source, the source's +0x38 with the count at +8 (C's JOIN_RCNT_EVENT_HOLDS).
const RCNT_EVENT_HOLDS: usize = 0x10;

/// The waiting events that hold a reference on this object here: its queue's, by their handles (a stand-in the
/// holds left there has none), and every kept boot event's. None when the queue does not read or is longer than
/// EVQT walks.
fn waiting_events(o: Address) -> Option<u32> {
    let reader = c_api::reader();
    let mut holding = 0;
    let queue = Address::new(reader.read::<usize>(o.offset(RCNT_QUEUE))?);
    if !queue.is_null() {
        let queued = reader.read::<u64>(queue.offset(0x28))?;
        let mut node = Address::new(reader.read::<usize>(queue.offset(0x20))?);
        if queued > RCNT_QUEUED_MAX {
            return None;
        }
        for _ in 0..queued {
            if node.is_null() {
                return None;
            }
            let event = reader.read::<usize>(node.offset(0x28)).filter(|&event| event != 0)?;
            let holds = reader.read::<usize>(Address::new(event).offset(RCNT_EVENT_HOLDS))?;
            holding += u32::from(holds == o.offset(REF_COUNT - 8).value());
            node = events_capture::evq_next(node);
        }
    }
    // nothing is due before the game's time began: every kept event with a first reference here
    Some(holding + c_api::kept_refs(o, -1.0))
}

/// The events the session had waiting at this object; a payload record belongs to another source's event.
fn session_waiting(s: Tables, portable: u64) -> u32 {
    let events = s.evqt();
    let first = events.partition_point(|r| r.portable < portable);
    events[first..].iter().take_while(|r| r.portable == portable).filter(|r| r.flags == 0).count() as u32
}

/// Compare the counts, without the references of the waiting events on either side: a load posts some of its own.
/// Nothing is written: a count belongs to one PC, and one lowered under a holder of this PC's own deletes the
/// object when that holder lets go (C33).
pub fn admit_rcnt(s: Tables, mine: Tables) {
    for counter in [
        &c_api::rcnt_missing,
        &c_api::rcnt_kept,
        &c_api::rcnt_equal,
        &c_api::rcnt_higher,
        &c_api::rcnt_held_refs,
        &c_api::rcnt_held_objects,
        &c_api::rcnt_event_refs,
        &c_api::rcnt_event_objects,
        &c_api::rcnt_event_alone,
    ] {
        counter.set(0);
    }
    if c_api::rcnt_on.get() == 0 {
        return;
    }
    let now = f64::from_bits(s.game());
    for r in s.rcnt() {
        let Some((o, own)) = counted_object(mine, r.portable) else {
            add(&c_api::rcnt_missing);
            continue;
        };
        let held = c_api::kept_refs(o, now);
        if held != 0 {
            add(&c_api::rcnt_held_objects);
            c_api::rcnt_held_refs.set(c_api::rcnt_held_refs.get().wrapping_add(u64::from(held)));
        }
        let waiting = waiting_events(o).unwrap_or(u32::MAX);
        let theirs = session_waiting(s, r.portable);
        let (Some(own), Some(want)) = (own.checked_sub(waiting), r.count.checked_sub(theirs)) else {
            add(&c_api::rcnt_kept); // the events alone hold more, or the queue is not known
            continue;
        };
        if waiting > theirs {
            add(&c_api::rcnt_event_objects);
            c_api::rcnt_event_refs
                .set(c_api::rcnt_event_refs.get().wrapping_add(u64::from(waiting - theirs)));
        }
        if want == 0 {
            add(&c_api::rcnt_event_alone);
        }
        // never written: what is more here is a holder of this PC's own, or a reference no part gave back
        add(match own.cmp(&want) {
            Ordering::Equal => &c_api::rcnt_equal,
            Ordering::Greater => &c_api::rcnt_higher,
            Ordering::Less => &c_api::rcnt_kept,
        });
    }
}

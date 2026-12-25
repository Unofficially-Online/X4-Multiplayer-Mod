//! Which events the session had due at T, by the package's EVQT records (sorted by portable key): a source's class,
//! and the NPC created events by their NPC (PAYLOAD records). The repost, ATTN set and SPLM ask.
use x4::data::npc_created_event;
use x4::{Address, image};

use super::c_api::{self, owner_key, reader};
use super::events_hold::DUE_SLACK;
use super::records::{EVQT_PAYLOAD, EVQT_RUNTIME, EvqtRecord};

/// The first EVQT record whose portable key is not below `value` (C's binary search, lo + (hi - lo) / 2).
fn first_at(records: &[EvqtRecord], value: u64) -> usize {
    let (mut lo, mut hi) = (0u32, records.len() as u32);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if records[mid as usize].portable < value {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo as usize
}

/// The EVQT records of portable key `value`.
fn records_of(value: u64) -> impl Iterator<Item = &'static EvqtRecord> {
    let records = c_api::rx_evqt();
    records[first_at(records, value)..].iter().take_while(move |r| r.portable == value)
}

/// C's join_evqt_source_due: whether an event of the source `value` (its portable ID; with `runtime` the session's
/// runtime ID) of `class` (None: any but the rebuilt ones) was due at `now` on the session; PAYLOAD records apart.
fn source_due(value: u64, runtime: bool, class: Option<u32>, now: f64) -> bool {
    // a portable ID and a runtime ID of two objects can be the same number: the record's flag must agree
    records_of(value).any(|r| {
        class.map_or_else(|| !c_api::evqt_rebuilt(r.cls), |c| r.cls == c)
            && r.flags & EVQT_PAYLOAD == 0
            && (r.flags & EVQT_RUNTIME != 0) == runtime
            && f64::from_bits(r.time) <= now + DUE_SLACK
    })
}

/// C's join_evqt_session_due: whether the session's EVQT names the source `portable` with the class `class` due at
/// `now`.
pub fn session_due(portable: u64, class: u32, now: f64) -> bool {
    source_due(portable, false, Some(class), now)
}

/// The same for a source without a portable ID, by the session's runtime ID `saved`; never a class the admission
/// rebuilds from the same records (that event would be there twice).
pub fn runtime_due(saved: u64, class: u32, now: f64) -> bool {
    !c_api::evqt_rebuilt(class) && source_due(saved, true, Some(class), now)
}

/// C's join_evqt_runtime_dues: how many due events the session names by a runtime ID and the repost has to bring back.
pub fn runtime_dues(now: f64) -> u32 {
    let due = |r: &&EvqtRecord| {
        r.flags & EVQT_RUNTIME != 0
            && r.flags & EVQT_PAYLOAD == 0
            && f64::from_bits(r.time) <= now + DUE_SLACK
            && !c_api::evqt_rebuilt(r.cls)
    };
    c_api::rx_evqt().iter().filter(due).count() as u32
}

/// C's join_evqt_runtime_named: whether the session names the runtime ID `saved` in any event due at `now`.
pub fn runtime_named(saved: u64, now: f64) -> bool {
    saved != 0 && source_due(saved, true, None, now)
}

/// Whether `record` is a PAYLOAD record of an NPC created event due at `now`.
fn npc_payload_due(record: &EvqtRecord, now: f64) -> bool {
    record.flags & EVQT_PAYLOAD != 0
        && record.cls == npc_created_event::global::VTABLE.rva
        && f64::from_bits(record.time) <= now + DUE_SLACK
}

/// C's join_evqt_payload_due: whether the session had an NPC created event due at `now` for the NPC `value`, its
/// portable key or (`runtime`) its runtime ID; false for 0.
fn payload_due(value: u64, runtime: bool, now: f64) -> bool {
    if value == 0 {
        return false;
    }
    records_of(value).any(|r| {
        r.flags & EVQT_PAYLOAD != 0
            && (r.flags & EVQT_RUNTIME != 0) == runtime
            && r.cls == npc_created_event::global::VTABLE.rva
            && f64::from_bits(r.time) <= now + DUE_SLACK
    })
}

/// C's join_npc_payloads: the NPC created events the session had due at `now` (0: a saver without PAYLOAD records;
/// the hold then posts them again as before).
pub fn npc_payloads(now: f64) -> u32 {
    c_api::rx_evqt().iter().filter(|r| npc_payload_due(r, now)).count() as u32
}

/// C's join_npc_event_is: whether `event` is an NPC created event (its vtable X4's class).
pub fn npc_event_is(event: Address) -> bool {
    if event.is_null() {
        return false;
    }
    let Some(vtable) = reader().read::<Address>(event) else {
        return false;
    };
    vtable.value() >= image::base() as usize
        && image::rva900_of(vtable) == npc_created_event::global::VTABLE.rva as usize
}

/// C's join_npc_event_session: whether the session had the NPC created `event` due at `now`, by its NPC's portable
/// key or its runtime ID.
pub fn npc_event_session(event: Address, now: f64) -> bool {
    if event.is_null() {
        return false;
    }
    let npc = reader().read::<u64>(event.offset(npc_created_event::NPC)).unwrap_or(0);
    if npc == 0 {
        return false;
    }
    let mut klass: u32 = 0;
    payload_due(owner_key(npc, &mut klass), false, now) || payload_due(npc, true, now)
}

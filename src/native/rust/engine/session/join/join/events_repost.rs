//! The kept boot events posted again after the admission: the session filter (an event goes back only when the
//! session's EVQT names its source and class due at T), the joiner's NPC created events of the load dropped, and
//! the load's first reference on each source given back once the repost holds its own.
use x4::data::{component, component_handle, event};
use x4::{Address, image};

use super::c_api::{self, owner_key, reader};
use super::dues_find;
use super::imports_observe::named_saved;
use super::state::STATE;

/// C's join_bootev_session_keep: whether the session's EVQT names `source` with the event's class due at `now`, by its
/// portable key or (a shot, an effect) the session's runtime ID; false for no event, a bad vtable, no source.
pub fn session_keep(source: Address, event: Address, now: f64) -> bool {
    let read = reader();
    if event.is_null() {
        return false;
    }
    let Some(vtable) = read.read::<Address>(event).filter(|v| !v.is_null()) else {
        return false;
    };
    let runtime = if source.is_null() {
        0
    } else {
        read.read::<u64>(source.offset(component::RUNTIME_ID.offset)).unwrap_or(0)
    };
    let mut klass: u32 = 0;
    let portable = if runtime != 0 { owner_key(runtime, &mut klass) } else { 0 };
    let class = image::rva900_of(vtable) as u32;
    if portable != 0 {
        return dues_find::session_due(portable, class, now);
    }
    let saved = named_saved(runtime);
    saved != 0 && dues_find::runtime_due(saved, class, now)
}

/// C's join_bootev_first_reference: the source's handle the event holds (its first reference), to give back after
/// the repost; None for no event, no handle or a source being destroyed.
pub fn first_reference(event: Address) -> Option<Address> {
    let read = reader();
    if event.is_null() {
        return None;
    }
    let held = read.read::<Address>(event.offset(event::CONTEXT)).filter(|h| !h.is_null())?;
    let state = read.read::<u32>(held.offset(component_handle::proposed::STATE))?;
    (state != component_handle::proposed::STATE_DESTROYING).then_some(held)
}

/// C's join_rcnt_kept_refs (RCNT's question): how many kept boot events hold a first reference on `object` that
/// the session's count does not contain (those whose class the session had not due for it at T).
pub fn kept_references(object: Address, now: f64) -> u32 {
    let mut n: u32 = 0;
    let mut i: u32 = 0;
    while i < c_api::kept_count() {
        let item = c_api::kept_item(i);
        i += 1;
        if item.source != object {
            continue;
        }
        let Some(held) = first_reference(item.event) else {
            continue;
        };
        let own_count =
            held.offset(component_handle::proposed::COUNT) == object.offset(component::REFERENCE_COUNT);
        if own_count && !session_keep(object, item.event, now) {
            n = n.wrapping_add(1);
        }
    }
    n
}

/// C's join_bootev_repost: after the admission every kept event back to its source at its time (the pass of T+1
/// delivers them), but the dropped ones destroyed unheard; the kept list freed.
pub fn repost() {
    let now = f64::from_bits(c_api::rx_game_bits());
    STATE.bootev_session_dropped.set(0);
    STATE.bootev_released.set(0);
    STATE.npc_dropped.set(0);
    c_api::named_begin(dues_find::runtime_dues(now));
    let npc_payloads = if STATE.mute_load_npcs_on.get() != 0 { dues_find::npc_payloads(now) } else { 0 };
    let mut i: u32 = 0;
    while i < c_api::kept_count() {
        let item = c_api::kept_item(i);
        i += 1;
        if npc_payloads != 0
            && dues_find::npc_event_is(item.event)
            && !dues_find::npc_event_session(item.event, now)
        {
            c_api::event_destroy(item.event);
            STATE.npc_dropped.set(STATE.npc_dropped.get().wrapping_add(1));
            continue; // a load's own NPC created event
        }
        if STATE.bootev_session_on.get() != 0 && !session_keep(item.source, item.event, now) {
            c_api::event_destroy(item.event);
            STATE.bootev_session_dropped.set(STATE.bootev_session_dropped.get().wrapping_add(1));
            continue;
        }
        if STATE.bootev_session_on.get() != 0 {
            let runtime = reader().read::<u64>(item.source.offset(component::RUNTIME_ID.offset));
            if runtime.is_some_and(|id| named_saved(id) != 0) {
                c_api::named_back_bump();
            }
        }
        let held = first_reference(item.event);
        c_api::event_post(item.source, item.event, item.time);
        c_api::reposted_bump();
        if let Some(handle) = held {
            // the repost holds its own reference now
            handle.offset(component_handle::proposed::COUNT).decrement_i32();
            STATE.bootev_released.set(STATE.bootev_released.get().wrapping_add(1));
        }
    }
    c_api::kept_clear();
}

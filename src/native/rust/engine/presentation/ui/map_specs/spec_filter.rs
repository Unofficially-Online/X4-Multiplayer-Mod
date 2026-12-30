//! One AddCacheSpecification call: a view-kind call from a client-local scope is refused (block) or counted
//! (observe); what this client's map asked for is kept for map_fresh, which refreshes it on every client.
use core::sync::atomic::Ordering;

use x4::Address;
use x4::data::component;

use super::c_api;
use super::lives;
use super::state::STATE;
use super::types::{MODE_OBSERVE, MODE_OFF, WANT_RECENT_TICKS, WANTS};
use crate::determinism::scripts::radar::target_asks::orders;

/// A component's class among the two the map asks for: sector, highway, else 0 (C: mspec_class).
pub fn class(object: Address) -> u32 {
    if let Some(test) = STATE.class_test.get() {
        return c_api::class_of_test(test, object);
    }
    if c_api::is_class(object, component::CLASS_SECTOR) {
        component::CLASS_SECTOR
    } else if c_api::is_class(object, component::proposed::CLASS_HIGHWAY) {
        component::proposed::CLASS_HIGHWAY
    } else {
        0
    }
}

/// A refused ask: counted by class; a sector's or a highway's runtime ID kept with the tick, the oldest place
/// taken unless every place is recent (C: mspec_note).
pub fn note(object: Address, flags: u32, truncation: u32) {
    let class = if !object.is_null()
        && flags == component::proposed::CACHE_SPEC_FLAGS_PARENT_AND_POSE
        && truncation == x4::data::class_id::proposed::OBJECT
    {
        class(object)
    } else {
        0
    };
    let counter = if class == component::CLASS_SECTOR {
        &STATE.asked_sector
    } else if class == component::proposed::CLASS_HIGHWAY {
        &STATE.asked_highway
    } else {
        &STATE.asked_other
    };
    counter.fetch_add(1, Ordering::SeqCst);
    if class == 0 {
        return;
    }
    let runtime = match object.component().and_then(|found| found.get(component::RUNTIME_ID)) {
        Some(runtime) if runtime != 0 => runtime,
        _ => return,
    };
    let mut oldest = &STATE.wants[0];
    for want in &STATE.wants[..WANTS] {
        if want.runtime.get() == runtime {
            want.tick.set(x4::gate::tick());
            return;
        }
        if want.tick.get() < oldest.tick.get() || (want.runtime.get() == 0 && oldest.runtime.get() != 0) {
            oldest = want;
        }
    }
    if oldest.runtime.get() != 0 && oldest.tick.get().wrapping_add(WANT_RECENT_TICKS) >= x4::gate::tick() {
        STATE.wants_full.fetch_add(1, Ordering::SeqCst);
        return; // every place is recent
    }
    oldest.runtime.set(runtime);
    oldest.tick.set(x4::gate::tick());
}

/// Whether the call runs X4's function (the simulation's, another kind, or observe); only a view-kind call asks
/// for the scope (a stack walk) (C: mspec_decide).
pub fn decide(kind: u32) -> bool {
    STATE.calls.fetch_add(1, Ordering::SeqCst);
    let mode = STATE.mode.get();
    if mode == MODE_OFF || kind != component::proposed::CACHE_SPEC_KIND_VIEW {
        return true;
    }
    STATE.views.fetch_add(1, Ordering::SeqCst);
    let scope = match STATE.scope_test.get() {
        Some(test) => test(),
        None => c_api::view_scope(),
    };
    if scope == c_api::SCOPE_NONE || scope as usize >= super::state::SCOPES {
        return true;
    }
    STATE.local.fetch_add(1, Ordering::SeqCst);
    STATE.scope[scope as usize].fetch_add(1, Ordering::SeqCst);
    STATE.last.store(((x4::gate::tick() << 8) | u64::from(scope)) as i64, Ordering::SeqCst);
    if STATE.mode.get() == MODE_OBSERVE {
        return true;
    }
    STATE.refused.fetch_add(1, Ordering::SeqCst);
    false
}

/// AddCacheSpecification's entry (X4 jumps here, any thread): refused, or X4's own (C: mspec_add).
pub fn add(object: Address, kind: u32, flags: Address, truncation: u32, interval: f64) {
    let flags_value = if flags.is_null() { 0 } else { flags.load_plain::<u32>() };
    if !decide(kind) {
        note(object, flags_value, truncation);
        return;
    }
    let original = STATE.original_test.get().unwrap_or_else(c_api::trampoline);
    crate::presentation::render::cache_prefetch::cache_verify::adding(object);
    orders::ordered(object, kind, flags_value, c_api::view_scope);
    lives::asking(object, kind, flags_value, interval);
    c_api::call_original(original, object, kind, flags, truncation, interval);
}

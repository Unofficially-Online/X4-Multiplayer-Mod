//! Which list an allocation takes: the presentation scope, a view call, the site table (ui over view), guidance
//! local, a UI element's or a local object's attention change (in the load too), a joiner's physics bodies; and which
//! list a slot belongs to.
use x4::c::Opaque;
use x4::data::{component, destructible, ui_element};
use x4::{Address, Ordering};

use super::c_api;
use super::state::STATE;
use super::types::{
    AssignFn, BLOCK_SHIFT, BODY_PENDING, JOIN_BLOCK, LOCAL_UI_BLOCK, LOCAL_VIEW_BLOCK, LocalList,
    ROUTE_SHARED, ROUTE_UI, ROUTE_VIEW, SLOT_MASK, STACK,
};
use crate::presentation::ui::replay::ui_replay::ui_scope::{self, Fence};

/// SetAttention's return from its handler call: the frame whose rsi is the component.
const SETATT_HANDLER_RETURN: u32 = component::proposed::SET_ATTENTION_HANDLER_RETURN;
/// The physics bodies' maker's first CreateBody return.
const BODY_RETURN_FIRST: u32 = destructible::proposed::CREATE_BODIES_FIRST_RETURN;
/// The physics bodies' maker's second CreateBody return.
const BODY_RETURN_SECOND: u32 = destructible::proposed::CREATE_BODIES_SECOND_RETURN;

/// Number of exact direct-call view sites in `SITES` (for O(1)-guarded load-phase checks without copying `SITES`).
const VIEW_CALL_COUNT: usize = {
    let mut n = 0;
    let mut i = 0;
    while i < super::sites::SITE_COUNT {
        let s = super::sites::SITES[i];
        if s.target != 0 && s.lo == s.hi && s.route as u32 == ROUTE_VIEW {
            n += 1;
        }
        i += 1;
    }
    n
};

/// Exact direct-call view site RVAs extracted from `SITES` at compile time.
const VIEW_CALL_RVAS: [u32; VIEW_CALL_COUNT] = {
    let mut out = [0u32; VIEW_CALL_COUNT];
    let mut i = 0;
    let mut k = 0;
    while i < super::sites::SITE_COUNT {
        let s = super::sites::SITES[i];
        if s.target != 0 && s.lo == s.hi && s.route as u32 == ROUTE_VIEW {
            out[k] = s.lo;
            k += 1;
        }
        i += 1;
    }
    out
};

/// Inclusive `(min, max)` RVA bounds of `VIEW_CALL_RVAS` for a fast two-compare load-phase guard.
const VIEW_CALL_RANGE: (u32, u32) = {
    let mut lo = u32::MAX;
    let mut hi = 0u32;
    let mut i = 0;
    while i < VIEW_CALL_COUNT {
        let v = VIEW_CALL_RVAS[i];
        if v < lo {
            lo = v;
        }
        if v > hi {
            hi = v;
        }
        i += 1;
    }
    (lo, hi)
};

/// Open or close a call this client makes alone for its own view, on this thread (C's rid_scope).
pub fn scope(open: bool) {
    STATE.scope_thread.store(if open { x4::os::thread_id() } else { 0 }, Ordering::SeqCst);
}

/// The block of a 1-based slot.
fn block_of(slot: u32) -> u32 {
    (slot - 1) >> BLOCK_SHIFT
}

/// The local list a slot belongs to: the joiner's load list, the ui or the view list; None for a shared slot
/// (C's rid_local_of).
pub fn local_of(slot: u32) -> Option<&'static LocalList> {
    if slot == 0 {
        return None;
    }
    let block = block_of(slot);
    if c_api::join_ids_built() != 0 && block == JOIN_BLOCK {
        return Some(c_api::join_list());
    }
    if STATE.local_built.get() == 0 {
        return None;
    }
    if block == LOCAL_UI_BLOCK {
        Some(&STATE.local[ROUTE_UI as usize])
    } else if block == LOCAL_VIEW_BLOCK {
        Some(&STATE.local[ROUTE_VIEW as usize])
    } else {
        None
    }
}

/// native_gate_runtime_ids_ui_elements: an allocation under SetAttention's handler whose object is a UI element
/// (or owns a local ID) takes that object's list (C's rid_ui_element_route); 0 for none.
pub fn ui_element_route(frames: &[u32]) -> u32 {
    if STATE.ui_elements_on.get() == 0 {
        return 0;
    }
    if !frames.contains(&SETATT_HANDLER_RETURN) {
        return 0;
    }
    let finder = STATE.setatt_object.get().expect("rid_setatt_object");
    let object = Address::new(finder().value());
    let vtable = if object.is_null() { None } else { object.read::<usize>() };
    let Some(vtable) = vtable else {
        STATE.ui_element_misses.fetch_add(1, Ordering::SeqCst);
        return 0;
    };
    // The same for any object whose own ID is a local one: the owner's list is the route.
    let mut route =
        if vtable == x4::image::address(ui_element::global::VTABLE.rva).value() { ROUTE_UI } else { 0 };
    if route == 0 {
        let id = object.offset(component::RUNTIME_ID.offset).read::<u64>();
        if let Some(id) = id.filter(|&id| id as u32 & SLOT_MASK != 0) {
            let block = block_of(id as u32 & SLOT_MASK);
            route = if block == LOCAL_UI_BLOCK {
                ROUTE_UI
            } else if block == LOCAL_VIEW_BLOCK {
                ROUTE_VIEW
            } else {
                0
            };
        }
    }
    // Split-attention isolation: while disjoint high-attention bubbles are active, any SetAttention
    // allocation for an object inside a player's split-owned sector takes the view local list so
    // high/low attention transitions never shift the shared lockstep AutoIDMap FIFO.
    if route == 0 && crate::perf::bubble_remerge::split_routing_active() && in_split_player_sector(object) {
        route = ROUTE_VIEW;
    }
    if route != 0 {
        STATE.ui_element_allocs.fetch_add(1, Ordering::SeqCst);
    }
    route
}

/// Return `true` when `object` (or an ancestor within 10 `component::PARENT` hops) is a latched player `U::Sector`.
fn in_split_player_sector(object: Address) -> bool {
    if !x4::image::mapped(x4::data::sector::global::VTABLE.rva) {
        return false;
    }
    let sector_vt = x4::image::address(x4::data::sector::global::VTABLE.rva).value();
    let mut cur = object;
    for _ in 0..10 {
        if cur.is_null() {
            return false;
        }
        if cur.read::<usize>() == Some(sector_vt) {
            return cur
                .offset(component::RUNTIME_ID.offset)
                .read::<u64>()
                .is_some_and(crate::determinism::attention::view_points::is_player_sector_rid);
        }
        let Some(parent) = cur.offset(component::PARENT.offset).read::<usize>() else {
            return false;
        };
        if parent == 0 {
            return false;
        }
        cur = Address::new(parent);
    }
    false
}

/// Name `object` a joiner's object whose bodies take the view list (C's rid_body_add); false when full.
pub fn body_add(object: Opaque) -> bool {
    let pending = &STATE.body_pending;
    for k in 0..BODY_PENDING {
        if pending.at(k) == object {
            return true;
        }
    }
    for k in 0..BODY_PENDING {
        if pending.at(k).is_null() {
            STATE.body_mask[k].swap(0, Ordering::SeqCst);
            pending.set_at(k, object);
            STATE.body_pending_n.fetch_add(1, Ordering::SeqCst);
            return true;
        }
    }
    false
}

/// Forget every pending body owner (C's rid_body_clear).
pub fn body_clear() {
    for k in 0..BODY_PENDING {
        STATE.body_pending.set_at(k, Opaque::NULL);
        STATE.body_mask[k].swap(0, Ordering::SeqCst);
    }
    STATE.body_pending_n.swap(0, Ordering::SeqCst);
}

/// native_gate_join_body_make: a body made under one of the maker's returns for a pending object takes the view
/// list, each of its two bodies once (C's rid_body_route); 0 for none.
pub fn body_route(frames: &[u32]) -> u32 {
    if STATE.body_pending_n.load(Ordering::SeqCst) == 0 {
        return 0;
    }
    for &frame in frames {
        if frame != BODY_RETURN_FIRST && frame != BODY_RETURN_SECOND {
            continue;
        }
        let owner = STATE.body_owner.get().expect("rid_body_owner")(frame);
        let bit = if frame == BODY_RETURN_FIRST { 1 } else { 2 };
        if owner.is_null() {
            STATE.body_misses.fetch_add(1, Ordering::SeqCst);
            return 0;
        }
        for k in 0..BODY_PENDING {
            if STATE.body_pending.at(k) != owner {
                continue;
            }
            let before = STATE.body_mask[k].fetch_or(bit, Ordering::SeqCst);
            if before & bit != 0 {
                return 0; // that record once: a body made again later is the session's too
            }
            if (before | bit) == 3 {
                STATE.body_pending.set_at(k, Opaque::NULL);
                STATE.body_pending_n.fetch_sub(1, Ordering::SeqCst);
            }
            STATE.body_routed.fetch_add(1, Ordering::SeqCst);
            return ROUTE_VIEW;
        }
        return 0;
    }
    0
}

/// The site table's route of a stack: UI over any other, else the last other found (C's rid_site_route).
pub fn site_route(frames: &[u32], probe: bool) -> u32 {
    // Only the Move body is replaced. UI constructors and all other sites still count inside the probe.
    ui_scope::decide(
        Fence::Ids,
        || scan_sites(frames, probe),
        |inside| {
            if inside && !probe {
                ui_scope::local_ids();
                ROUTE_UI
            } else {
                scan_sites(frames, true)
            }
        },
    )
}

/// Original site lookup. A probe excludes the UI Move body, never the other UI or view callers.
fn scan_sites(frames: &[u32], probe: bool) -> u32 {
    let mut route = ROUTE_SHARED;
    for &frame in frames {
        for site in &super::sites::SITES {
            if frame < site.lo || frame > site.hi || (site.ui_move != 0 && probe) {
                continue;
            }
            if u32::from(site.route) == ROUTE_UI {
                return ROUTE_UI;
            }
            route = u32::from(site.route);
        }
    }
    route
}

/// native_gate_unwind_compare: the site table's route on RtlCaptureStackBackTrace's walk beside the gate's
/// (C's rid_compare_route).
pub fn compare_route(frames: &[u32]) {
    let mut old = [0u32; STACK];
    let m = x4::stack::unwind_rvas(0, &mut old);
    let probe = STATE.probe_frame.load(Ordering::SeqCst) != 0;
    c_api::compare_note(i32::from(frames.len() > m), scan_sites(&old[..m], probe), scan_sites(frames, probe));
}

/// An exact view CALL site identifies a load's local allocation. Range sites do not suffice.
#[cfg(test)]
fn view_call(frame: u32, lo: u32, hi: u32, target: u32, route: u32) -> bool {
    target != 0 && lo == frame && hi == frame && route == ROUTE_VIEW
}

/// In the load, accept a view allocation under a known effect or a single direct call.
fn load_view(frames: &[u32]) -> bool {
    if c_api::rid_load_effect_depth() != 0 && scan_sites(frames, false) == ROUTE_VIEW {
        return true;
    }
    if action_view(frames) {
        return true;
    }
    let &[caller] = frames else { return false };
    caller >= VIEW_CALL_RANGE.0 && caller <= VIEW_CALL_RANGE.1 && VIEW_CALL_RVAS.contains(&caller)
}

/// In the load, an action container asked from a view body (a client's own message manager, its mission objective
/// scanner) takes the view's list, as it does in play; asked by anything else it stays shared.
fn action_view(frames: &[u32]) -> bool {
    use super::x4_needs::ACTION_ID;

    frames.len() > 1 && frames[0] == ACTION_ID && in_view_site(frames)
}

/// Whether a frame lies in one of the table's view sites. A UI site further out does not decide it.
fn in_view_site(frames: &[u32]) -> bool {
    // The walk is the whole stack (STACK), and the load and its messages run under the UI's own calls (P4 on the
    // owner's save: the scan's UI answer kept the container shared).
    frames
        .iter()
        .any(|&f| super::sites::SITES.iter().any(|s| u32::from(s.route) == ROUTE_VIEW && f >= s.lo && f <= s.hi))
}

/// In the load, what an object's attention change makes (the stack passes SetAttention's handler) takes that object's
/// list, as in play: a UI element's the ui list, a view object's the view list; anything else stays shared.
fn load_attention(frames: &[u32]) -> u32 {
    // The load and play differed here: a view object's parts made before the seal on one PC and after it
    // on the other took shared IDs on the first PC alone (rqB1, a resync's step-1 split: the joiner two
    // shared IDs ahead).
    if frames.len() < 2 {
        return ROUTE_SHARED;
    }
    match ui_element_route(frames) {
        0 => ROUTE_SHARED,
        own => own,
    }
}

/// Highways and AI also allocate junctions. Only the map and the course search make local ones.
fn own_route(frames: &[u32]) -> bool {
    use super::x4_needs::{COURSE_RETURN, JUNCTION, ROUTE_HI, ROUTE_LO};

    let Some((&JUNCTION, callers)) = frames.split_first() else { return false };
    callers.iter().any(|&f| f == COURSE_RETURN || (ROUTE_LO..=ROUTE_HI).contains(&f))
}

/// Match the full return chain to exclude shared components made by the same allocator.
fn load_element(frames: &[u32]) -> bool {
    frames.starts_with(&super::x4_needs::DISPLAY_PATH)
}

/// The list an allocation with these X4 return addresses takes (C's rid_route_of).
pub fn route_of(frames: &[u32]) -> u32 {
    if STATE.local_on.load(Ordering::Acquire) == 0 {
        return ROUTE_SHARED;
    }
    if STATE.sealed.get() == 0 {
        if load_view(frames) {
            return ROUTE_VIEW;
        }
        if own_route(frames) || load_element(frames) {
            return ROUTE_UI;
        }
        return load_attention(frames);
    }
    if c_api::pres_open() != 0 && x4::os::thread_id() == c_api::ui_thread() {
        return ROUTE_UI;
    }
    // A presentation id this client dispatched (camera, menus, map): its own, presenting or not.
    if c_api::uirep_dispatch_depth() > 0 && x4::os::thread_id() == c_api::ui_thread() {
        return ROUTE_UI;
    }
    // C reads the volatile twice.
    if STATE.scope_thread.load(Ordering::SeqCst) != 0
        && STATE.scope_thread.load(Ordering::SeqCst) == x4::os::thread_id()
    {
        return ROUTE_UI;
    }
    let probe = STATE.probe_frame.load(Ordering::SeqCst) != 0;
    let route = site_route(frames, probe);
    if route == ROUTE_UI {
        return ROUTE_UI;
    }
    // What the table calls shared but this client's guidance alone asked for (guidance local).
    if route == ROUTE_SHARED && c_api::guidance_route_of(frames) != 0 {
        return ROUTE_UI;
    }
    if route == ROUTE_SHARED {
        let own = ui_element_route(frames);
        if own != 0 {
            return own;
        }
    }
    if route == ROUTE_SHARED {
        let own = body_route(frames);
        if own != 0 {
            return own;
        }
    }
    route
}

/// X4's AssignNewID: the created hook's original through its thunk slot, or the tests' stand-in (C's
/// rid_assign_original).
pub fn assign_original() -> AssignFn {
    if let Some(native) = STATE.assign_native.get() {
        return native;
    }
    c_api::CREATED_SLOT.original::<AssignFn>().expect("the created hook's thunk slot")
}

/// Load-time display and view routing.
#[cfg(test)]
mod tests {
    use super::*;

    /// The map's endpoints and the course call qualify only underneath a Junction constructor.
    #[test]
    fn load_route_boundaries() {
        use super::super::x4_needs::{COURSE_RETURN, JUNCTION, ROUTE_HI, ROUTE_LO};

        assert!(own_route(&[JUNCTION, ROUTE_LO]));
        assert!(own_route(&[JUNCTION, ROUTE_HI]));
        assert!(own_route(&[JUNCTION, 0, COURSE_RETURN]));
        assert!(!own_route(&[JUNCTION, ROUTE_HI + 1]));
        assert!(!own_route(&[JUNCTION, ROUTE_LO - 1]));
        assert!(!own_route(&[JUNCTION + 1, COURSE_RETURN]));
        assert!(!own_route(&[JUNCTION]));
    }

    /// Both the constructor and the factory are required. Extra callers are immaterial.
    #[test]
    fn load_display_path() {
        use super::super::x4_needs::DISPLAY_PATH;

        let mut stack = DISPLAY_PATH.to_vec();
        stack.push(0);
        assert!(load_element(&stack));
        assert!(!load_element(&stack[..5]));
        for i in 0..DISPLAY_PATH.len() {
            stack[i] += 1;
            assert!(!load_element(&stack));
            stack[i] -= 1;
        }
    }

    /// A load's action container: the view's list only when the walk passes a view body (the message manager's
    /// point-of-interest listener: the host's stack of a step-1 split); a lone caller or a simulation ask stays shared.
    #[test]
    fn load_action_container_from_a_view_body() {
        use super::super::x4_needs::ACTION_ID;

        let listener = [ACTION_ID, 0x7c7f9e, 0x7da1c1, 0xadaf22, 0x99c5b0, 0x99a4ed, 0xa38ead, 0xa38525];
        assert!(action_view(&listener));
        // P4's host-only load row (the mission objective scanner under CreateSource), with a UI site further out
        // (the UI's Move body): still the view's.
        let scanner =
            [ACTION_ID, 0x7c7f9e, 0x7da1c1, 0xad9aab, 0xad9f68, 0xae944a, 0xb0e938, 0x13a3596, 0xb3bb00];
        assert_eq!(scan_sites(&scanner, false), ROUTE_UI);
        assert!(action_view(&scanner));
        assert!(!action_view(&[ACTION_ID, 0x7c7f9e, 0x7da1c1, 0x99c5b0, 0xb3bb00]));
        assert!(!action_view(&[ACTION_ID]));
        assert!(!action_view(&[ACTION_ID, 0x7c7f9e, 0x7da1c1, 0x99c5b0, 0x99a4ed]));
        assert!(!action_view(&[ACTION_ID + 1, 0x7c7f9e, 0x7da1c1, 0xadaf22]));
    }

    /// A load allocation with a lone frame never asks the attention rule (no walk, no SetAttention frame).
    #[test]
    fn load_attention_needs_a_walk() {
        assert_eq!(load_attention(&[]), ROUTE_SHARED);
        assert_eq!(load_attention(&[super::super::x4_needs::ATTENTION_PART]), ROUTE_SHARED);
    }

    /// An interval, an unpinned return or a UI target stays on the shared list.
    #[test]
    fn direct_view_only() {
        assert!(view_call(15, 15, 15, 1, ROUTE_VIEW));
        assert!(!view_call(15, 15, 16, 1, ROUTE_VIEW));
        assert!(!view_call(15, 15, 15, 0, ROUTE_VIEW));
        assert!(!view_call(15, 15, 15, 1, ROUTE_UI));
        assert!(!view_call(14, 15, 15, 1, ROUTE_VIEW));
    }
}

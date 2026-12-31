//! Which list an allocation takes: the presentation scope, a view call, the site table (ui over view), guidance
//! local, a UI element's or a local object's attention change (in the load too), a joiner's physics bodies; and which
//! list a slot belongs to.
use x4::c::Opaque;
use x4::data::{component, destructible, exec_state, holo_map, md_cue, ui_element};
use x4::{Address, AtomicU32, AtomicU64, Ordering, gate};

use super::c_api;
use super::sites::{ASSIGN, SITE_COUNT, SITES};
use super::state::STATE;
use super::types::{
    AssignFn, BLOCK_SHIFT, BODY_PENDING, JOIN_BLOCK, LOCAL_UI_BLOCK, LOCAL_VIEW_BLOCK, LocalList,
    ROUTE_SHARED, ROUTE_UI, ROUTE_VIEW, SLOT_MASK, STACK, SiteRow,
};
use crate::determinism::attention::view_points::c_api as view;
use crate::perf::sector_owner::local::BESIDE_KINDS;
use crate::presentation::ui::replay::ui_replay::ui_scope::{self, Fence};

/// Compact site metadata parallel to `SORTED_LO` for cache-friendly binary search without copying
/// `STATE.sites` (1,040 bytes) on every `AssignNewID` call.
#[derive(Clone, Copy)]
struct SiteMeta {
    /// Inclusive end RVA of the site.
    hi: u32,
    /// Running maximum of `hi` across `0..=i` so backward scan terminates in O(1) even if intervals overlap.
    prefix_max_hi: u32,
    /// Route (`ROUTE_UI` or `ROUTE_VIEW`).
    route: u8,
    /// Non-zero for `ui_controller::MOVE`, excluded when `probe` is true.
    ui_move: u8,
}

/// Compile-time sorted site table `(SORTED_LO, SORTED_META)` ordered by `(lo, hi)` ascending.
const SORTED_INDEX: ([u32; SITE_COUNT], [SiteMeta; SITE_COUNT]) = {
    let mut rows: [SiteRow; SITE_COUNT] = SITES;
    let mut i = 1;
    while i < SITE_COUNT {
        let key = rows[i];
        let mut j = i;
        while j > 0 && (rows[j - 1].lo > key.lo || (rows[j - 1].lo == key.lo && rows[j - 1].hi > key.hi)) {
            rows[j] = rows[j - 1];
            j -= 1;
        }
        rows[j] = key;
        i += 1;
    }
    let mut los = [0u32; SITE_COUNT];
    let mut metas = [SiteMeta { hi: 0, prefix_max_hi: 0, route: 0, ui_move: 0 }; SITE_COUNT];
    let mut max_hi = 0u32;
    let mut k = 0;
    while k < SITE_COUNT {
        if rows[k].hi > max_hi {
            max_hi = rows[k].hi;
        }
        los[k] = rows[k].lo;
        metas[k] = SiteMeta {
            hi: rows[k].hi,
            prefix_max_hi: max_hi,
            route: rows[k].route,
            ui_move: rows[k].ui_move,
        };
        k += 1;
    }
    (los, metas)
};

/// Sorted inclusive start RVAs of all routed sites (260 bytes — 5 cache lines).
const SORTED_LO: [u32; SITE_COUNT] = SORTED_INDEX.0;
/// Parallel end/prefix-max/route metadata for each sorted site.
const SORTED_META: [SiteMeta; SITE_COUNT] = SORTED_INDEX.1;
/// Lowest start RVA across all sites.
const SITE_MIN_LO: u32 = SORTED_LO[0];
/// Highest end RVA across all sites.
const SITE_MAX_HI: u32 = SORTED_META[SITE_COUNT - 1].prefix_max_hi;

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

/// The return addresses of the direct calls to AssignNewID whose number is the UI's own: the listeners the UI's scripts
/// register (Lua::NotifyOn*), the cockpit's animation listeners, the start menu.
const UI_CALLS: ([u32; SITE_COUNT], usize) = {
    let mut out = [0u32; SITE_COUNT];
    let mut n = 0;
    let mut i = 0;
    while i < SITE_COUNT {
        let s = SITES[i];
        if s.target == ASSIGN.rva && s.lo == s.hi && s.route as u32 == ROUTE_UI {
            out[n] = s.lo;
            n += 1;
        }
        i += 1;
    }
    (out, n)
};

/// Open or close a call this client makes alone for its own view, on this thread (C's rid_scope).
pub fn scope(open: bool) {
    STATE.scope_thread.store(if open { x4::os::thread_id() } else { 0 }, Ordering::SeqCst);
}

/// The block of a 1-based slot.
pub fn block_of(slot: u32) -> u32 {
    (slot - 1) >> BLOCK_SHIFT
}

/// This runtime ID is from one of the lists this PC has for itself: no other PC has made that object.
pub fn is_own(runtime: u64) -> bool {
    let slot = runtime as u32 & SLOT_MASK;
    slot != 0 && matches!(block_of(slot), LOCAL_UI_BLOCK | LOCAL_VIEW_BLOCK)
}

/// The slots of the view list whose object is there for the looks alone (`is_for_looks`), a bit for each.
static LOOKS: [AtomicU64; (1 << BLOCK_SHIFT) / u64::BITS as usize] =
    [const { AtomicU64::new(0) }; (1 << BLOCK_SHIFT) / u64::BITS as usize];

/// Where `LOOKS` has the slot of `runtime`: the word and the bit. None: it is not of the view list.
fn looks_place(runtime: u64) -> Option<(&'static AtomicU64, u64)> {
    let slot = runtime as u32 & SLOT_MASK;
    let at = slot.checked_sub(1).filter(|_| block_of(slot) == LOCAL_VIEW_BLOCK)? & ((1 << BLOCK_SHIFT) - 1);
    LOOKS.get((at / u64::BITS) as usize).map(|word| (word, 1 << (at % u64::BITS)))
}

/// Of some threads, by their numbers: the thread, and the runtime ID the thing got that X4 began to make on it last.
static BEGUN: [(AtomicU32, AtomicU64); 4096] = [const { (AtomicU32::new(0), AtomicU64::new(0)) }; 4096];

/// The place in `BEGUN` for the thread that asks, and its number.
fn begun_here() -> (&'static (AtomicU32, AtomicU64), u32) {
    let thread = x4::os::thread_id();
    let own = thread as usize;
    (&BEGUN[(own ^ own >> 2) % BEGUN.len()], thread) // Windows counts threads in fours, Linux one by one: each has its own
}

/// X4 begins to make a thing: it is the maker of all things that has got the runtime ID `runtime`, not a part of one.
pub fn note_begun(frames: &[u32], runtime: u64) {
    use component::proposed::rva::{CONSTRUCTOR_ASSIGN_RETURN, CONSTRUCTOR_SECOND_ASSIGN_RETURN};

    if matches!(frames.first(), Some(&(CONSTRUCTOR_ASSIGN_RETURN | CONSTRUCTOR_SECOND_ASSIGN_RETURN))) {
        let ((by, begun), thread) = begun_here();
        by.store(thread, Ordering::Relaxed);
        begun.store(runtime, Ordering::Relaxed);
    }
}

/// Whether the thing X4 began to make last on this thread has a runtime ID of this PC's own: no other PC makes it in this
/// step. `None`: another thread has taken this one's place, nothing was begun here, or it has no runtime ID.
pub fn makes_own() -> Option<bool> {
    let ((by, begun), thread) = begun_here();
    let runtime = begun.load(Ordering::Relaxed);
    (by.load(Ordering::Relaxed) == thread && runtime != 0).then(|| is_own(runtime))
}

/// The object that has just got the runtime ID `runtime` is there for the looks alone, or it is not (`is_so`).
pub fn note_looks(runtime: u64, is_so: bool) {
    if let Some((word, bit)) = looks_place(runtime) {
        if is_so {
            word.fetch_or(bit, Ordering::Relaxed);
        } else {
            word.fetch_and(!bit, Ordering::Relaxed);
        }
    }
}

/// The object with the runtime ID `runtime` is there for the looks alone.
pub fn was_for_looks(runtime: u64) -> bool {
    looks_place(runtime).is_some_and(|(word, bit)| word.load(Ordering::Relaxed) & bit != 0)
}

/// The local list a slot belongs to: the joiner's load list, the ui or the view list; None for a shared slot
/// (C's rid_local_of).
pub fn local_of(slot: u32) -> Option<&'static LocalList> {
    if slot == 0 {
        return None;
    }
    let block = block_of(slot);
    if block == JOIN_BLOCK && c_api::join_ids_built() != 0 {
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
    if crate::perf::sector_owner::is_near() && is_by_sign_maker(frames) {
        return ROUTE_VIEW;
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
    // Where owners change by the rule `near`, all of them do, wherever the object lies: a super highway is in no sector,
    // and when two players have met, the place they are in still has its owner, and that PC sees another level earlier.
    // But not what a script makes that hears of it: see `is_by_attention`.
    if route == 0 {
        let is_views = if crate::perf::sector_owner::is_near() {
            let is_engines = is_by_attention(frames);
            if !is_engines {
                crate::perf::sector_owner::made_by_script();
            }
            is_engines
        } else {
            crate::perf::bubble_remerge::split_routing_active() && in_split_player_sector(object)
        };
        if is_views {
            route = ROUTE_VIEW;
        }
    }
    if route != 0 {
        STATE.ui_element_allocs.fetch_add(1, Ordering::SeqCst);
    }
    route
}

/// X4's makers of what stands at a station somebody is near to (9.00): the signs, the mist. When somebody comes near they are called
/// under SetAttention, but also when a station changes its owner, when a galaxy is made, and by `sector_owner::signs`.
const SIGN_MAKERS: [core::ops::Range<u32>; 2] = [0x7f_9bc0..0x7f_a4a0, 0x7f_a5c0..0x7f_a880];

/// One of `SIGN_MAKERS` asks for this number.
fn is_by_sign_maker(frames: &[u32]) -> bool {
    frames.iter().any(|frame| SIGN_MAKERS.iter().any(|maker| maker.contains(frame)))
}

/// X4's functions that run a script's actions (9.00).
const SCRIPT_RUNNERS: [x4::facts::Function; 3] =
    [exec_state::function::RUN, exec_state::function::RUN_RANGE, exec_state::proposed::pin::STEP_WHOLE];

/// A script does this, or a mission script gets the instance that is to hear of something.
fn is_script(frame: u32) -> bool {
    frame == md_cue::proposed::CREATE_INSTANCE_HANDLER_RETURN
        || SCRIPT_RUNNERS.iter().any(|runner| (runner.rva..=runner.rva + runner.size).contains(&frame))
}

/// By the rule `near`: X4's engine makes this because an object's attention changes, and not a script that hears of it. By
/// that rule every PC runs the missions' scripts with what the owner told (`sector_owner::attention`), and what they make
/// is the world's. MEASURED (share89-near, step 4, before any sector had an owner): both PCs ran npc_instantiation's
/// PlaceItemTrader eight times, one took the numbers from its own list and the other from the shared one, and they parted
/// in step 5. Why only one of them had the attention on its stack is not known (it may be cut off at `STACK`): with the
/// script looked for first that says nothing any more.
fn is_by_attention(frames: &[u32]) -> bool {
    let nearest = frames.iter().find(|&&frame| frame == SETATT_HANDLER_RETURN || is_script(frame));
    nearest == Some(&SETATT_HANDLER_RETURN)
}

/// The camera of a scene asks for this number, for the double of somebody who calls their player (`sector_owner::call_persons`).
fn is_double_of_a_scene(frames: &[u32]) -> bool {
    frames.contains(&super::x4_needs::DOUBLE_OF_A_SCENE)
}

/// By the rule `near`: X4 makes this for an object somebody came near to, the signs at a station and at a highway. Each PC
/// has those it saw, made in the step in which it did. So they get no portable ID, which would be another on each PC: a
/// sector's turn and the look at one that is handed over would find things that the others lack. Nor does who is seen in a call.
pub fn is_for_looks(route: u32, frames: &[u32]) -> bool {
    route == ROUTE_VIEW
        && crate::perf::sector_owner::is_near()
        && (is_by_attention(frames) || is_by_sign_maker(frames) || is_double_of_a_scene(frames))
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
    if STATE.body_pending_n.load(Ordering::Acquire) == 0 {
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

/// This thread is inside X4's UI move, as its entry counts it (C's rid_ui_move_here). The HUD part (`perf::pipe_hud`)
/// runs the probe's step inside the entry but before X4's function: there no return address says so.
fn in_ui_move() -> bool {
    view::ui_move_depth() > 0 && gate::on_frame_thread()
}

/// The site table's route of a stack: UI over any other, else the last other found (C's rid_site_route). Inside the UI
/// move and outside the probe's frame it is the UI's, whether X4's function is on the stack or not.
pub fn site_route(frames: &[u32], probe: bool) -> u32 {
    // Only the Move body is replaced. UI constructors and all other sites still count inside the probe.
    ui_scope::decide(
        Fence::Ids,
        || if !probe && in_ui_move() { ROUTE_UI } else { scan_sites(frames, probe) },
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

/// Binary-search `SORTED_LO` for the first index whose `lo > frame`.
#[inline(always)]
fn upper_bound_lo(frame: u32) -> usize {
    let mut lo = 0usize;
    let mut hi = SITE_COUNT;
    while lo < hi {
        let mid = (lo + hi) >> 1;
        if SORTED_LO[mid] <= frame {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Original site lookup, accelerated via compile-time sorted interval index + `[SITE_MIN_LO, SITE_MAX_HI]`
/// rejection. A probe excludes the UI Move body, never the other UI or view callers.
fn scan_sites(frames: &[u32], probe: bool) -> u32 {
    let mut route = ROUTE_SHARED;
    for &frame in frames {
        if !(SITE_MIN_LO..=SITE_MAX_HI).contains(&frame) {
            continue;
        }
        let mut i = upper_bound_lo(frame);
        while i > 0 {
            i -= 1;
            let meta = SORTED_META[i];
            if meta.prefix_max_hi < frame {
                break;
            }
            if frame <= meta.hi && !(meta.ui_move != 0 && probe) {
                if u32::from(meta.route) == ROUTE_UI {
                    return ROUTE_UI;
                }
                route = u32::from(meta.route);
            }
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

/// In the load, what the UI's own code registers by a direct call takes the UI's list, as in play. How often it does so
/// before the seal is a matter of that PC alone: one player's UI set two of its parts up a second time inside the load,
/// their X4 gave out five shared numbers more, and the continued game parted at its first step.
fn load_ui_call(frames: &[u32]) -> bool {
    let (calls, n) = &UI_CALLS;
    let own = frames
        .first()
        .is_some_and(|caller| (SITE_MIN_LO..=SITE_MAX_HI).contains(caller) && calls[..*n].contains(caller));
    if own {
        STATE.load_ui_calls.fetch_add(1, Ordering::SeqCst);
    }
    own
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
    for &frame in frames {
        if !(SITE_MIN_LO..=SITE_MAX_HI).contains(&frame) {
            continue;
        }
        let mut i = upper_bound_lo(frame);
        while i > 0 {
            i -= 1;
            let meta = SORTED_META[i];
            if meta.prefix_max_hi < frame {
                break;
            }
            if u32::from(meta.route) == ROUTE_VIEW && frame <= meta.hi {
                return true;
            }
        }
    }
    false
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

/// A search for a way joins its ends to the highways near them. X4 takes these junctions away again when the search is
/// over. Who searches, and whether an end needs one, may be another on each PC once sectors have an owner: a move to a
/// ship there looks at where it is on this PC (MEASURED, s65-fly, step 1,928, and m65q-host, 2,080: the next shared ID was
/// the only thing in the world that was not the same). A junction that lives on, on a highway, is made elsewhere.
fn search_junction(frames: &[u32]) -> bool {
    use super::x4_needs::{JUNCTION, SEARCH_JUNCTION};

    frames.starts_with(&[JUNCTION, SEARCH_JUNCTION])
}

/// What joins two things. X4 makes one, or none, by the state of the bay a ship leaves, and that of a ship in an owned
/// sector is another on each PC between two turns.
fn connection(frames: &[u32]) -> bool {
    frames.first() == Some(&super::x4_needs::CONNECTION)
}

/// What X4 makes beside the things of the world, and no script can name: a half of what ties two things together (`Some(0)`),
/// what waits for an animation to be over (`Some(1)`), a shape of physics (`Some(2)`), or a sensor (`Some(3)`). X4 makes them,
/// or not, by what is laid out on this PC. Somebody with a body is tied to the place they set out for; without one the walk is
/// over at once, and there is no tie (MEASURED, near96-first, step 1,559: two shared numbers on the owner's PC alone, and
/// nothing else in the world was unlike). A thing has a body, and that a shape, where its attention on this PC asks for one,
/// and X4 makes it behind the frame, when no sector moves (MEASURED, near98-meet, step 785: one shape more on player 1's PC,
/// and one shared number). By the same change of attention a machine that takes wrecks apart gets its sensor, and a mine or
/// what can blow up gets one (READING: 0x5769f0, 0x64e3c0, 0x5230d0; no game has shown it).
/// What moves a ship (`Some(4)`) is made when somebody asks for it first. In an owned sector that is the ship's own Move, on
/// the owner's PC alone, and a script that every PC runs may ask later, when the others have none yet (READING: 0x6e0160). A
/// zone's traffic has a listener (`Some(5)`) from when X4 lays it out.
/// A thing with parts that move has a unit for each (`Some(6)`) from when it is laid out on this PC and is not hidden. X4 lays
/// it out when somebody comes near, or when it is shown for the first time (READING: 0x754770). MEASURED, docks32-three, step
/// 1,549, the hand-over of a sector: goods came, a store showed one tank more, and two PCs made its 24 units with shared
/// numbers. The sector's owner made none (INFERENCE: it had that tank laid out from before), and the next shared number was the
/// only thing that was unlike. Nearly all units had this PC's own numbers before: those made by a change of attention.
/// A SCRIPT'S GROUP (`Some(7)`) is no thing either: it holds things, and a script knows it by the name it keeps it under. X4 makes
/// it when the first thing joins and nobody keeps one there yet (0xd0e4f0). Who keeps it may have had an owner before, and then
/// one PC has it from that time and the others do not. MEASURED, volley2-0592: in step 1,593 every PC made the same twelve police
/// ships, but PC 1 four groups and PC 2 six, and the game parted by two shared numbers. In 1,065 PC 1 alone had made three police
/// ships in one of these zones. READING: each such ship joins a group that an officer of its station keeps in mind.
/// Nothing goes by a group's number: X4 finds it by its address, writes it as the things it holds and gives it another one in
/// each load, a hand-over tells it by its things, and so does a join (READING: 0xc9b390, 0xcbf470, `groups`, `listener_groups.h`).
fn beside_the_world(frames: &[u32]) -> Option<usize> {
    use super::x4_needs::{GROUPS, LISTENERS, MOVERS, SENSORS, SHAPES, TIES, UNITS, WAITERS};

    let place = frames.first()?;
    let kinds: [&[u32]; BESIDE_KINDS] =
        [&TIES, &WAITERS, &SHAPES, &SENSORS, &MOVERS, &LISTENERS, &UNITS, &GROUPS];
    kinds.iter().position(|places| places.contains(place))
}

/// Match the full return chain to exclude shared components made by the same allocator.
fn load_element(frames: &[u32]) -> bool {
    frames.starts_with(&super::x4_needs::DISPLAY_PATH)
}

/// In the load, a map of space made for this PC's display (the cockpit's radar, a menu's map) takes the
/// UI's list, as in play. A player who has switched the radar off has none: with one shared number less in
/// his load than in the other's, the two parted at their first step, and every Resync did it again. What a
/// save brings has the other constructor, on every PC alike: it stays shared.
fn load_map(frames: &[u32]) -> bool {
    use super::x4_needs::LOAD_STACK;

    let maker = &holo_map::proposed::function::HOLOMAP_CONSTRUCT_SECOND;
    let Some((&LOAD_STACK, callers)) = frames.split_first() else { return false };
    let own = callers.iter().any(|f| (maker.rva..maker.rva + maker.size).contains(f));
    if own {
        STATE.load_maps.fetch_add(1, Ordering::SeqCst);
    }
    own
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
        if load_ui_call(frames) || own_route(frames) || load_element(frames) || load_map(frames) {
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
    let scope_thread = STATE.scope_thread.load(Ordering::Acquire);
    if scope_thread != 0 && scope_thread == x4::os::thread_id() {
        return ROUTE_UI;
    }
    let probe = STATE.probe_frame.load(Ordering::Acquire) != 0;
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
    if route == ROUTE_SHARED && crate::perf::sector_owner::local::id_here() {
        return ROUTE_VIEW;
    }
    if route == ROUTE_SHARED && search_junction(frames) && crate::perf::sector_owner::requested() {
        return ROUTE_VIEW;
    }
    if route == ROUTE_SHARED && connection(frames) && crate::perf::sector_owner::local::joins_by_record() {
        return ROUTE_VIEW;
    }
    if route == ROUTE_SHARED
        && is_double_of_a_scene(frames)
        && crate::perf::sector_owner::call_persons::has_own_number()
    {
        return ROUTE_VIEW;
    }
    if route == ROUTE_SHARED
        && let Some(kind) = beside_the_world(frames)
        && crate::perf::sector_owner::local::is_beside_the_world(kind)
    {
        return ROUTE_VIEW;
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

/// `site_route`'s table lookup alone, for the unit tests: what it asks of the UI move's depth is C's, and a unit test has
/// no C (tests/test_runtime_ids.h holds that rule).
#[cfg(test)]
pub(super) fn table_route(frames: &[u32]) -> u32 {
    scan_sites(frames, false)
}

/// Load-time display and view routing.
#[cfg(test)]
mod tests {
    use super::*;

    /// What is there for the looks is known by its number until another object has that; a number of another list never is.
    #[test]
    fn what_is_for_the_looks_is_known() {
        let first = u64::from(LOCAL_VIEW_BLOCK << BLOCK_SHIFT) + 1;
        let last = first + (1 << BLOCK_SHIFT) - 1;
        for own in [first, last] {
            assert!(!was_for_looks(own));
            note_looks(own, true);
            assert!(was_for_looks(own) && !was_for_looks(own ^ 3));
            note_looks(own, false);
            assert!(!was_for_looks(own));
        }
        for other in [0, 1, first - 1, last + 1] {
            note_looks(other, true);
            assert!(!was_for_looks(other));
        }
    }

    /// Signs and mist are known by X4's functions that make them, whoever calls these; the two that take them away stand between
    /// them and behind them.
    #[test]
    fn signs_are_known_by_their_maker() {
        for maker in [0x7f_9bc5, 0x7f_a49f, 0x7f_a5c5, 0x7f_a87f] {
            assert!(is_by_sign_maker(&[0x68_9d60, maker, 0x9e_bfea]), "{maker:#x}");
        }
        for other in [0x7f_9bbf, 0x7f_a4a0, 0x7f_a5bf, 0x7f_a880] {
            assert!(!is_by_sign_maker(&[0x68_9d60, other]), "{other:#x}");
        }
        assert!(!is_by_sign_maker(&[]));
    }

    /// Who is seen in a call is known by the place in X4 that makes them: the stack is the one of the game that parted by it
    /// (b1-0570-trade3, step 5,197). The same makers under the galaxy's own asker make a thing of the world.
    #[test]
    fn the_double_of_a_caller_is_known() {
        let made = [0x3d_2431, 0x74_29dc, 0x55_1d82, 0x6b_b632, 0x8e_20cd, 0x13_4c37];
        assert!(is_double_of_a_scene(&[&made[..], &[0x94_b579, 0x10d_6e18, 0x10e_28ae]].concat()));
        assert!(!is_double_of_a_scene(&[&made[..], &[0x6c_8a68, 0xbe_d64e]].concat()));
        assert!(!is_double_of_a_scene(&[]));
    }

    /// What a script makes is not for the looks, though somebody coming near called it; what X4 makes for a thing that script
    /// brings near is. The first stack is from the game with sharing and loading, which parted by it.
    #[test]
    fn a_script_makes_the_worlds() {
        let cue = md_cue::proposed::CREATE_INSTANCE_HANDLER_RETURN;
        let signalled = [0xca_ab18, cue, 0x111_c477, 0x111_e50a, 0xb5_8ca9, 0x111_e6ef];
        let heard = [0xca_ab18, cue, 0x111_c477, 0x9c_1045, 0xc9_d5c8, 0x99_c5b0, 0x99_a4ed];
        let (single, in_range) = ([0x3d_2431, 0xb5_8b40], [0x3d_2431, 0xb5_8e16]);
        let made = [0x3d_2431, SETATT_HANDLER_RETURN];
        for by_script in [&signalled[..], &heard[..], &single[..], &in_range[..]] {
            assert!(!is_by_attention(by_script));
            assert!(!is_by_attention(&[by_script, &made[..]].concat()));
            assert!(is_by_attention(&[&made[..], by_script].concat()));
        }
        assert!(is_by_attention(&[0x116_922d, 0x99_c5b0, SETATT_HANDLER_RETURN]), "an engine's own listener");
        assert!(!is_by_attention(&[]));
    }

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

    /// The two lists' blocks are a PC's own; the generation above the slot says nothing.
    #[test]
    fn numbers_of_this_pc_alone() {
        let of = |block: u32| 7 << 32 | u64::from((block << BLOCK_SHIFT) + 5);
        assert!(is_own(of(LOCAL_UI_BLOCK)) && is_own(of(LOCAL_VIEW_BLOCK)));
        assert!(!is_own(of(0)) && !is_own(of(LOCAL_VIEW_BLOCK - 1)) && !is_own(of(JOIN_BLOCK)));
        assert!(!is_own(0));
    }

    /// Only the search's own junction, not one a highway keeps, and not something else the search makes.
    #[test]
    fn a_junction_of_a_search() {
        use super::super::x4_needs::{JUNCTION, SEARCH_JUNCTION};

        assert!(search_junction(&[JUNCTION, SEARCH_JUNCTION]));
        assert!(search_junction(&[JUNCTION, SEARCH_JUNCTION, 0x5c_7d57, 0x5c_8435]));
        assert!(!search_junction(&[JUNCTION]));
        assert!(!search_junction(&[JUNCTION, SEARCH_JUNCTION + 1]));
        assert!(!search_junction(&[JUNCTION, 0, SEARCH_JUNCTION]));
        assert!(!search_junction(&[SEARCH_JUNCTION, JUNCTION]));
        assert!(!search_junction(&[]));
    }

    /// What X4 makes on this thread is this PC's own by the number of the thing itself, whatever its parts got since.
    #[test]
    fn a_thing_that_is_begun() {
        let of = |block: u32| u64::from((block << BLOCK_SHIFT) + 5);
        note_begun(&[0x3d_2431, SETATT_HANDLER_RETURN], of(LOCAL_VIEW_BLOCK));
        assert_eq!(makes_own(), Some(true));
        note_begun(&[super::super::x4_needs::CONNECTION, 0x3d_8919], of(0)); // a tie of it
        assert_eq!(makes_own(), Some(true));
        note_begun(&[0x3d_1dd1], of(0));
        assert_eq!(makes_own(), Some(false));
        note_begun(&[0xc_0039, 0xb_8601], of(LOCAL_VIEW_BLOCK)); // its body
        note_begun(&[], of(LOCAL_VIEW_BLOCK));
        assert_eq!(makes_own(), Some(false));
        note_begun(&[0x3d_1dd1], 0);
        assert_eq!(makes_own(), None, "a thing without a number says nothing");
    }

    /// The number of what joins two things, whoever asks for it; not that of a thing that is made.
    #[test]
    fn a_connection() {
        use super::super::x4_needs::{CONNECTION, LOAD_STACK};

        // s70-new, step 1,905: a ship sets a laser tower out, on one PC through a bay
        assert!(connection(&[CONNECTION, 0x3d_8919, 0x53_d5a7, 0x41_7c83, 0x7d_0aa9, 0x41_9cf4, 0x4e_b222]));
        assert!(!connection(&[LOAD_STACK, CONNECTION]) && !connection(&[]));
    }

    /// Ties, waiters, shapes, sensors, movers, listeners and groups, whoever asks for them; no thing, no cue and no junction.
    #[test]
    fn what_is_beside_the_world() {
        use super::super::x4_needs::{CONNECTION, JUNCTION, LOAD_STACK};

        // near96-first, step 1,559: a story sends somebody off, near player 1 alone
        assert_eq!(beside_the_world(&[CONNECTION, 0xbf_f6f5, 0xb5_8ca9]), Some(0));
        assert_eq!(beside_the_world(&[0xbf_f82f, 0xb5_8ca9]), Some(0));
        assert_eq!(beside_the_world(&[CONNECTION, 0x3d_8882, 0x6b_ead1]), Some(0)); // somebody is put into a room
        assert_eq!(beside_the_world(&[0xbd_0385, 0xb5_8ca9]), Some(1));
        // near98-meet, step 785: a thing's body, made behind the frame
        assert_eq!(beside_the_world(&[0xc_0039, 0xb_8601, 0x51_b85f, 0x84_1060, 0x83_ed8a]), Some(2));
        // a machine that takes wrecks apart, when a player comes near; what an explosion hurts
        assert_eq!(beside_the_world(&[0x87_9c88, 0x57_9090, 0x57_69f0]), Some(3));
        assert_eq!(beside_the_world(&[0x87_9c88, 0x87_b88d, 0x52_325e, 0x51_abab]), Some(3));
        // a ship's order asks for what moves it; a zone lays out its traffic
        assert_eq!(beside_the_world(&[0xea_4a77, 0x6e_02c9, 0x6e_1918, 0x109_fc7c]), Some(4));
        assert_eq!(beside_the_world(&[0x82_ff74, 0x82_d5db, 0x5f_51c8]), Some(5));
        // docks32-three, step 1,549: a store shows one tank more
        assert_eq!(beside_the_world(&[0x116_922d, 0x115_e3bc, 0x116_4552, 0x75_529d, 0x75_4fff]), Some(6));
        // volley2-0592, step 1,593: a police ship joins its station's others; a script asks for a group by itself
        assert_eq!(beside_the_world(&[0xc9_b0d9, 0xd0_e59b, 0xbe_7b73, 0xb5_8e16]), Some(7));
        assert_eq!(beside_the_world(&[0xc9_b0d9, 0xbe_7660, 0xb5_8e16]), Some(7));
        for thing in [LOAD_STACK, JUNCTION, 0xca_ab18, 0xcb_fc5b, 0x3d_2431, 0x3d_1dd1] {
            assert_eq!(beside_the_world(&[thing, CONNECTION, 0xbd_0385]), None, "{thing:#x}");
        }
        assert_eq!(beside_the_world(&[]), None);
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

    /// The two widgets' five listeners (the session that parted at its first step), the cockpit's and the start menu's
    /// are the UI's in the load too. Their neighbours, the constructors' calls and the view's are not taken for one.
    #[test]
    fn load_ui_calls_are_the_uis() {
        for caller in [0xb0ffb8, 0xb10168, 0xb0f3d8, 0xb104c8, 0xb1feab, 0x116e158, 0xac472d] {
            assert!(load_ui_call(&[caller]), "{caller:#x}");
            assert!(load_ui_call(&[caller, 0xb3bb00]), "{caller:#x} with its callers");
            assert!(!load_ui_call(&[caller + 1]) && !load_ui_call(&[0xb3bb00, caller]), "{caller:#x}");
        }
        assert_eq!(UI_CALLS.1, 32);
        assert!(
            ![&[][..], &[0x80d42e], &[0xaddb73], &[0xaf0fc0], &[0xb3bb00]].iter().any(|f| load_ui_call(f))
        );
    }

    /// The cockpit radar's map (the session of a player with the radar off, which parted at step 1) is the
    /// UI's in the load too; a save's own map, a neighbour of the constructor and a stack that does not begin
    /// at a component are not.
    #[test]
    fn load_maps_are_the_displays() {
        use super::super::x4_needs::LOAD_STACK;

        let radar = [LOAD_STACK, 0x7429dc, 0x779302, 0xe189e2, 0x8e1eb9, 0x7bbb94, 0x77317d, 0xb0ad7f];
        let maps = STATE.load_maps.load(Ordering::SeqCst);
        assert!(load_map(&radar) && load_map(&radar[..4]));
        assert!(STATE.load_maps.load(Ordering::SeqCst) >= maps + 2);
        assert!(!load_map(&radar[..3]) && !load_map(&radar[1..]) && !load_map(&[]));
        assert!(!load_map(&[LOAD_STACK, 0x7426ec, 0x7791d2, 0xe186d2, 0x8e4e6a]), "a save's own map");
        for frame in [0xe189cf, 0xe18c12] {
            assert!(!load_map(&[LOAD_STACK, frame]), "{frame:#x} is outside the constructor");
        }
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

    /// Prove binary-searched `scan_sites` and `in_view_site` match the original linear `SITES` scan
    /// bit-for-bit across every site boundary (`lo-1`, `lo`, mid, `hi`, `hi+1`), `probe` flag, and combined stacks.
    #[test]
    fn sorted_site_lookup_matches_linear_scan_exhaustively() {
        /// Original linear site scanner for equivalence verification.
        fn linear_scan(frames: &[u32], probe: bool) -> u32 {
            let mut route = ROUTE_SHARED;
            for &frame in frames {
                for site in &SITES {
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

        /// Original linear view-site check for equivalence verification.
        fn linear_in_view(frames: &[u32]) -> bool {
            frames
                .iter()
                .any(|&f| SITES.iter().any(|s| u32::from(s.route) == ROUTE_VIEW && f >= s.lo && f <= s.hi))
        }

        for site in &SITES {
            let mid = site.lo + ((site.hi - site.lo) >> 1);
            let candidates = [site.lo.saturating_sub(1), site.lo, mid, site.hi, site.hi.saturating_add(1)];
            for &f in &candidates {
                for probe in [false, true] {
                    assert_eq!(
                        scan_sites(&[f], probe),
                        linear_scan(&[f], probe),
                        "single frame {f:#x} probe={probe}"
                    );
                    assert_eq!(
                        scan_sites(&[0x100, f, 0xffff_ff00], probe),
                        linear_scan(&[0x100, f, 0xffff_ff00], probe),
                        "wrapped frame {f:#x} probe={probe}",
                    );
                }
                assert_eq!(in_view_site(&[f]), linear_in_view(&[f]), "in_view_site {f:#x}");
            }
        }
        // Mixed stacks combining a VIEW site and a UI site (including ui_move).
        let ui_move_site = SITES.iter().find(|s| s.ui_move != 0).expect("ui_move site");
        let view_site = SITES.iter().find(|s| u32::from(s.route) == ROUTE_VIEW).expect("view site");
        for probe in [false, true] {
            let stack = [view_site.lo, ui_move_site.lo];
            assert_eq!(scan_sites(&stack, probe), linear_scan(&stack, probe));
        }
    }
}

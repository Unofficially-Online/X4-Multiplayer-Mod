//! The slot scope: slot k's player block and X4's universe player swapped in at the entry, and back at the
//! exit with every byte checked; the failure names (a leave's why named with the check that failed). The
//! scope's state (the failed leave's check and IDs, the named whys' table, the walking bank's arming and
//! hash, the scope hash, the canonical global part) stays C (scope_state.h, c_shared.h: the status row, the
//! hooks, the lifecycle and the tests read it by name).
use core::ffi::c_void;

use x4::data::{component, player, universe};
use x4::image;
use x4::{Address, CText};

use super::c_api::{self, PslotSlot};
use super::pilot_post;
use super::scope_store;
use super::types::PLAYER_SLOTS;

/// The named whys kept for the session (C's PSLOT_LEAVE_NAMES).
const LEAVE_NAMES: u32 = 24;
/// The bytes of one named why's text, its NUL included (C's char text[64]).
const LEAVE_NAME_BYTES: usize = 64;
/// The suffix that names a why with the failed leave's check.
const LEAVE_SUFFIX: &[u8] = b"_leave";
/// Words of P_k's controlled-object vector the exit compares (begin, end, capacity).
const VECTOR_WORDS: usize = 3;
/// A runtime ID's place in an X4 object (the parent's and the seat's IDs of a failed parent check).
const RUNTIME_ID: usize = 8;

/// The checks a leave can fail, as the status row and the named whys show them.
const SCOPE: CText = CText::of(c"scope");
/// The universe's player is not P_k.
const SINGLETON: CText = CText::of(c"singleton");
/// P_k's parent is not its seat's room (or the room it walked to).
const PARENT: CText = CText::of(c"parent");
/// P_k's controlled-object vector is not its seat's.
const VECTOR: CText = CText::of(c"vector");
/// X4 is inside a call the scope cannot leave.
const REENTRY: CText = CText::of(c"reentry");
/// The store's length does not match the scope's regions.
const STORE: CText = CText::of(c"store");
/// The walking bank did not come back.
const BANK: CText = CText::of(c"bank");
/// The canonical bytes did not come back unchanged.
const HASH: CText = CText::of(c"hash");

/// X4's universe from pilot native's base (C's read_local of X4B(pnat_base, VPL_UNIVERSE)); None when it
/// cannot be read or is none.
pub(super) fn universe_object() -> Option<Address> {
    image::address_in(c_api::native_base(), universe::global::INSTANCE.rva)
        .read::<Address>()
        .filter(|world| !world.is_null())
}

/// The universe's player word.
pub(super) fn singleton(world: Address) -> Address {
    world.offset(universe::PLAYER.offset)
}

/// The universe's player is the canonical one (C's read of universe + VPS_SINGLETON == pslot_p1).
fn canonical_now(world: Address) -> bool {
    singleton(world).read::<Address>().is_some_and(|now| !now.is_null() && now == c_api::canonical_player())
}

/// Slot k's record, None outside 2..N.
fn slot_of(k: u32) -> Option<*const PslotSlot> {
    (2..=PLAYER_SLOTS).contains(&k).then(|| c_api::slot_record(k).cast_const())
}

/// The runtime ID at an X4 object as C's read_local reads it into a zeroed word (bytes it could not read stay
/// as far as the copy got).
fn runtime_id_of(object: Address) -> u64 {
    let mut bytes = [0u8; 8];
    let _ = object.offset(RUNTIME_ID).read_into(&mut bytes);
    u64::from_le_bytes(bytes)
}

/// `why` named with the failed leave's check when it ends in "_leave" ("drive_leave:parent"), else `why`
/// (C's pslot_leave_named). The named texts are kept for the session in C's table; when it is full, `why`.
pub fn leave_named(why: CText) -> CText {
    let last = c_api::leave_last();
    let Some(text) = why.bytes() else {
        return why;
    };
    if last.is_null() || !text.ends_with(LEAVE_SUFFIX) {
        return why;
    }
    for i in 0..LEAVE_NAMES {
        let named = c_api::leave_name_why(i);
        if named == why && c_api::leave_name_check(i) == last {
            return name_text(i);
        }
        if !named.is_null() {
            continue;
        }
        write_name(c_api::leave_name_text(i), text, last.bytes().unwrap_or_default());
        c_api::leave_name_set(i, why, last);
        return name_text(i);
    }
    why
}

/// Named why i's text as a C string (it lives in C's table for the session).
fn name_text(i: u32) -> CText {
    CText::from_c(c_api::leave_name_text(i).as_c().cast_const().cast())
}

/// "<why>:<check>" into a named why's text, cut to its bytes with the NUL as C's snprintf.
fn write_name(out: Address, why: &[u8], check: &[u8]) {
    let parts = why.iter().chain(b":").chain(check);
    let mut n = 0;
    for &byte in parts.take(LEAVE_NAME_BYTES - 1) {
        out.offset(n).store_plain(byte);
        n += 1;
    }
    out.offset(n).store_plain(0u8);
}

/// The first why kept (the stage stays), the slots failed, pilot native told (C's pslot_async: a failure
/// inside X4's frame).
pub fn async_fail(why: CText) {
    let why = leave_named(why);
    if c_api::why().is(c"-") {
        c_api::why_set(why);
    }
    c_api::failed_set();
    c_api::native_async_fail(why);
}

/// The slots failed: the stage "failed", the first why kept; 0 for the caller's return (C's pslot_fail).
pub fn fail(why: CText) -> i32 {
    let why = leave_named(why);
    c_api::stage_set(CText::of(c"failed"));
    if c_api::why().is(c"-") {
        c_api::why_set(why);
    }
    c_api::failed_set();
    0
}

/// The canonical controller only while it is X4's live one (X4 deletes it at an eject, a stand-up): NULL
/// otherwise, counted as gone.
fn live_canonical_controller() -> Address {
    let canonical = c_api::native_canonical_controller();
    if canonical.is_null() {
        return canonical;
    }
    if c_api::native_controller_set() == 0 || c_api::native_controller(c_api::controller_key()) != canonical {
        c_api::canonical_gone_add();
        return Address::NULL;
    }
    canonical
}

/// Into slot k's scope (C's pslot_enter): slot k's block and walking bank swapped in, P_k as the universe's
/// player, the pilot post, active mission and research entered, the routes live; false when refused.
pub fn enter(k: u32) -> bool {
    // Refused (counted) when slot k has no block, a scope or a presentation is open, off the frame thread,
    // X4 is inside a call, or the universe's player is not the canonical one.
    let Some(s) = slot_of(k) else {
        return false;
    };
    let player = c_api::record_player(s);
    let refused = player.is_null()
        || c_api::record_length(s) == 0
        || c_api::scope_slot() != 0
        || c_api::presentation_open() != 0
        || !scope_store::frame_thread()
        || c_api::reentry_clear() == 0;
    let world = if refused { None } else { universe_object().filter(|&world| canonical_now(world)) };
    let Some(world) = world else {
        c_api::record_refused_add(s);
        return false;
    };
    let canonical = live_canonical_controller();
    let global = !canonical.is_null() && scope_store::global_part(canonical.as_c().cast::<c_void>());
    c_api::g1_set(u8::from(global));
    c_api::scope_hash_set(scope_store::hash());
    if scope_store::exchange(c_api::record_store(s), c_api::record_length(s)) < 0 {
        c_api::record_refused_add(s);
        return false;
    }
    if c_api::foot_armed() != 0 {
        c_api::bank_hash_set(c_api::foot_bank_hash_live());
        c_api::foot_bank_exchange(k);
    }
    singleton(world).store_plain(player);
    c_api::scope_slot_set(k);
    c_api::in_scope_set(1);
    pilot_post::enter(k, s); // ship k's pilot post answers P_k inside the scope
    c_api::mission_active_enter(k, 0); // slot k's active mission (players/missions/mission_owners.h)
    c_api::research_slot_enter(k); // a slot of X4's player faction reads and adds to the one shared list
    if !c_api::record_controller(s).is_null() {
        scope_store::set_routes(s, true);
    }
    c_api::record_scopes_add(s);
    true
}

/// Out of slot k's scope (C's pslot_leave): the answers taken, everything entered left, the canonical player,
/// block and walking bank back; false when a check of the exit failed (the first one named).
pub fn leave(k: u32) -> bool {
    // The checks: the universe's player was P_k, P_k's parent and vector are its seat's, X4 is not inside a
    // call, the store matched, the bank and the canonical bytes came back unchanged. A failed parent check
    // notes both runtime IDs and asks pilot_teleport whether X4 took P_k.
    if !(2..=PLAYER_SLOTS).contains(&k) || c_api::scope_slot() != k || !scope_store::frame_thread() {
        c_api::leave_last_set(SCOPE);
        c_api::leave_fails_add();
        return false;
    }
    let s = c_api::slot_record(k).cast_const();
    let player = c_api::record_player(s);
    let mut bad: Option<CText> = None;
    let mut fail_with = |check: CText| {
        bad.get_or_insert(check);
    };
    let world = universe_object();
    let singleton_ok = world.is_some_and(|w| singleton(w).read::<Address>() == Some(player));
    if !singleton_ok {
        fail_with(SINGLETON);
    }
    let parent = player.offset(component::PARENT.offset).load_plain::<Address>();
    let objects = player.offset(player::CONTROLLED_OBJECTS);
    let vector: [Address; VECTOR_WORDS] =
        core::array::from_fn(|i| objects.offset(i * size_of::<Address>()).load_plain::<Address>());
    let at = c_api::record_at(s);
    if parent != at {
        fail_with(PARENT);
        let parent_id = if parent.is_null() { 0 } else { runtime_id_of(parent) };
        let at_id = if at.is_null() { 0 } else { runtime_id_of(at) };
        c_api::leave_ids_set(parent_id, at_id);
    }
    let held_index = if c_api::record_ship(s).is_null() { 0 } else { c_api::record_post(s) + 1 };
    let held = c_api::record_vector(s, held_index);
    if vector[0] != c_api::record_vector(s, 0) || vector[1] != held {
        fail_with(VECTOR);
    }
    if c_api::reentry_clear() == 0 {
        fail_with(REENTRY);
    }
    let controller = c_api::record_controller(s);
    if !controller.is_null() {
        let controller = controller.as_c().cast::<c_void>();
        c_api::record_authority_set(s, u8::from(scope_store::global_part(controller)));
        c_api::record_auth_parts_set(s, scope_store::global_parts(controller));
        scope_store::take_answers(s);
        scope_store::set_routes(s, false);
    }
    pilot_post::leave(k, s);
    c_api::mission_active_leave(k, 1);
    c_api::research_slot_leave(k);
    if let Some(world) = world {
        singleton(world).store_plain(c_api::canonical_player());
    }
    if scope_store::exchange(c_api::record_store(s), c_api::record_length(s)) < 0 {
        fail_with(STORE);
    }
    if c_api::foot_armed() != 0 {
        c_api::foot_bank_exchange(k); // the canonical walking bank back
        if c_api::foot_bank_hash_live() != c_api::bank_hash() {
            fail_with(BANK);
        }
    }
    c_api::scope_slot_set(0);
    c_api::in_scope_set(0);
    if scope_store::hash() != c_api::scope_hash() {
        fail_with(HASH); // the canonical bytes came back unchanged
    }
    c_api::leave_last_set(bad.unwrap_or_default());
    let Some(bad) = bad else {
        return true;
    };
    c_api::leave_fails_add();
    c_api::leave_slot_set(k);
    if bad == PARENT && c_api::moved_note_set() != 0 {
        c_api::moved_note(k); // X4 connected P_k? named there (stop 222)
    }
    false
}

/// pslot_enter's conditions without entering (C's pslot_can_enter: pilot_foot_body asks it from inside X4's
/// KillRecursive).
pub fn can_enter(k: u32) -> bool {
    let Some(s) = slot_of(k) else {
        return false;
    };
    !c_api::record_player(s).is_null()
        && c_api::record_length(s) != 0
        && c_api::scope_slot() == 0
        && c_api::presentation_open() == 0
        && scope_store::frame_thread()
        && !c_api::native_base().is_null()
        && c_api::reentry_clear() != 0
        && universe_object().is_some_and(canonical_now)
}

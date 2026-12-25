//! What the C unit sees of pilot attack while C code still reads it (tools/dev/rust_shell.py): the answers the
//! kept C part's stubs call (by these C names), the status pilot_fire appends; the neighbours' C it reads and
//! calls (pilot_slots, pilot_fire, pilot_death, mission_owners' faction scope, ui_trade, faction_present, the
//! shared C parts' hooks); X4's functions as C's typed pointers.
use core::ffi::c_void;

use x4::c::*;
use x4::{Address, CText, data};

use super::posts_apply::Post;
use super::state::STATE;
use super::types::{STOP_REASON, TREE_DEPTH};
use super::{attacker_resolve, boost_resolve, claim_apply, controller_find, owner_resolve, posts_apply};
use super::{relations_apply, status_write};

/// Slots 1..N (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30).
pub const PLAYER_SLOTS: usize = 8;
/// Guns the fire lease holds per slot (pilot_fire's PFIRE_GUNS).
pub const PILOT_GUNS: usize = 16;

/// The universe player (tests' patk_singleton_test).
pub type SingletonFn = extern "C" fn() -> *mut u8;
/// In place of slot k's scope and forward (tests' patk_told_test): slot, event, time.
pub type ToldFn = extern "C" fn(c_uint, *mut u8, f64);
/// add_faction_relation(faction, other, value, reason) (C's patk_rel_add_fn).
pub type RelAddFn = extern "C" fn(*mut c_void, *mut c_void, f32, c_int) -> u64;
/// set_faction_relation(faction, other, value, reason, flag) (C's patk_rel_set_fn).
pub type RelSetFn = extern "C" fn(*mut c_void, *mut c_void, f32, c_int, u8) -> u64;
/// Slot k's own faction (tests' patk_slot_faction_test).
pub type ClaimFactionFn = extern "C" fn(c_uint) -> *mut c_void;
/// The player's controls-something vfunc (player, 0).
pub type ControlsFn = extern "C" fn(*mut c_void, u8) -> u8;
/// A shoot controller's is-a-player's vfunc.
pub type ManualFn = extern "C" fn(*mut c_void) -> u8;
/// EventSource::PostEvent(source, event, time, immediate).
pub type PostFn = extern "C" fn(*mut c_void, *mut c_void, f64, u8);
/// The ship's Claim(pilot, faction) (C's patk_claim_fn).
pub type ClaimFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> u64;

/// A C pointer as an address.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// An address as C's `void *`.
fn void(address: Address) -> *mut c_void {
    address.as_c().cast::<c_void>()
}

/// The player's controls-something vfunc called (player, flag).
pub fn call_controls(controls: ControlsFn, player: Address, flag: u8) -> u8 {
    controls(void(player), flag)
}

/// X4's IsClass entry called on an object.
pub fn call_is_class(is_class: x4::call::IsClassByte, object: Address, class: c_int) -> u8 {
    is_class(void(object), class)
}

/// The tests' universe player.
pub fn call_singleton(test: SingletonFn) -> Address {
    at(test())
}

/// A controller's is-a-player's vfunc called.
pub fn call_manual(is_player: ManualFn, controller: Address) -> u8 {
    is_player(void(controller))
}

/// The tests' telling in place of slot k's scope and forward.
pub fn call_told(told: ToldFn, slot: c_uint, event: Address, time: f64) {
    told(slot, event.as_c(), time);
}

/// X4's PostEvent with the post's arguments (C calls it unchecked at its address).
pub fn call_x4_post(post: &Post) {
    let x4_post: PostFn = data::event_source::function::POST_EVENT.as_c_fn();
    x4_post(void(post.source), void(post.event), post.time, post.immediate);
}

/// The relation add: the tests' stand-in or X4's add_faction_relation.
pub fn call_rel_add(faction: Address, other: Address, value: f32, reason: c_int) -> u64 {
    let add = STATE
        .tests
        .rel_add
        .get()
        .unwrap_or_else(|| data::faction::proposed::function::ADD_RELATION.as_c_fn());
    add(void(faction), void(other), value, reason)
}

/// The relation set: the tests' stand-in or X4's set_faction_relation.
pub fn call_rel_set(faction: Address, other: Address, value: f32, reason: c_int, flag: u8) -> u64 {
    let set = STATE
        .tests
        .rel_set
        .get()
        .unwrap_or_else(|| data::faction::proposed::function::SET_RELATION.as_c_fn());
    set(void(faction), void(other), value, reason, flag)
}

/// Slot k's own faction: the tests' stand-in or ui_trade's.
pub fn slot_faction(slot: c_uint) -> Address {
    match STATE.tests.slot_faction.get() {
        Some(test) => at(test(slot)),
        None => slot_faction_c(slot),
    }
}

/// The ship's Claim through its vtable (plain loads of the vtable and the entry, as C's; a NULL entry: expect).
pub fn call_claim(ship: Address, pilot: Address, faction: Address) -> u64 {
    let vtable = ship.load_plain::<Address>();
    let entry = vtable.offset(data::ship::slot::CLAIM_VSLOT.offset()).load_plain::<Address>();
    let claim = entry.as_c_fn::<ClaimFn>().expect("the ship's Claim");
    claim(void(ship), void(pilot), void(faction))
}

x4::c_api! {
    module "players/slots/pilot_attack" prefix x4patk;
    state {
        patk_installed: c_int = STATE.installed;
        patk_done: c_int = STATE.done;
        patk_restored: c_int = STATE.restored;
        patk_pins_checked: c_int = STATE.pins_checked;
        patk_page: Address = STATE.page;
        patk_own: Volatile<i64> = STATE.counts.own;
        patk_group: Volatile<i64> = STATE.counts.group;
        patk_slot: [Volatile<i64>; 9] = STATE.counts.slot;
        patk_told: Volatile<i64> = STATE.counts.told;
        patk_unscoped: Volatile<i64> = STATE.counts.unscoped;
        patk_owner_posts: Volatile<i64> = STATE.counts.owner_posts;
        patk_failures: Volatile<i64> = STATE.counts.failures;
        patk_boost: [Volatile<i64>; 9] = STATE.counts.boost;
        patk_stray: Volatile<i64> = STATE.counts.stray;
        patk_owner_calls: Volatile<i64> = STATE.counts.owner_calls;
        patk_owner_last: Volatile<i64> = STATE.counts.owner_last;
        patk_company: [Volatile<i64>; 9] = STATE.counts.company;
        patk_fleet_posts: Volatile<i64> = STATE.counts.fleet_posts;
        patk_faction: Volatile<i64> = STATE.counts.faction;
        patk_relations: [Volatile<i64>; 9] = STATE.counts.relations;
        patk_claims: [Volatile<i64>; 9] = STATE.counts.claims;
        patk_stage: CText = STATE.stage;
        patk_singleton_test: Option<extern "C" fn() -> *mut u8> = STATE.tests.singleton;
        patk_told_test: Option<extern "C" fn(c_uint, *mut u8, f64)> = STATE.tests.told;
        patk_rel_add_test: Option<extern "C" fn(*mut c_void, *mut c_void, f32, c_int) -> u64> = STATE.tests.rel_add;
        patk_rel_set_test: Option<extern "C" fn(*mut c_void, *mut c_void, f32, c_int, u8) -> u64> = STATE.tests.rel_set;
        patk_slot_faction_test: Option<extern "C" fn(c_uint) -> *mut c_void> = STATE.tests.slot_faction;
    }
    functions {
        fn patk_controlled(player: *mut u8) -> *mut u8 = controller_find::controlled(at(player)).as_c();
        fn patk_slot_of_ship(ship: *const u8) -> c_uint = controller_find::slot_of_ship(at(ship));
        fn patk_attacker(shooter: *mut u8, controlled: *mut u8, player: *mut u8) -> *mut u8 =
            attacker_resolve::attacker(at(shooter), at(controlled), at(player)).as_c();
        fn patk_post(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(&Post { source: at(source), event: at(event), time, immediate });
        fn patk_owner_answer(object: *mut c_void) -> *mut c_void = void(owner_resolve::owner_answer(at(object)));
        fn patk_owner_post(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::owner_post(&Post { source: at(source), event: at(event), time, immediate });
        fn patk_manual(weapon: *mut u8, attacker: *mut u8) -> u8 = boost_resolve::manual(at(weapon), at(attacker));
        fn patk_rel_add(faction: *mut c_void, other: *mut c_void, value: f32, reason: c_int) -> u64 =
            relations_apply::rel_add(at(faction), at(other), value, reason);
        fn patk_rel_set(faction: *mut c_void, other: *mut c_void, value: f32, reason: c_int, flag: u8) -> u64 =
            relations_apply::rel_set(at(faction), at(other), value, reason, flag);
        fn patk_claim(ship: *mut c_void, pilot: *mut c_void, faction: *mut c_void) -> u64 =
            claim_apply::claim(at(ship), at(pilot), at(faction));
        fn patk_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    imports {
        fn p1() -> Address = "pslot_p1";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn slot_leave(k: c_uint) -> c_int = "pslot_leave(k)";
        fn slot_count() -> c_uint = "pilot_slot_count";
        fn slot_object(i: c_uint) -> Address = "(unsigned char *)pilot_slots[i].object";
        fn fire_leased(i: c_uint) -> c_int = "pfire_slots[i].leased != 0";
        fn fire_gun_count(i: c_uint) -> c_uint = "(unsigned)pfire_slots[i].count";
        fn gun_object(i: c_uint, g: c_uint) -> Address = "(unsigned char *)pfire_slots[i].guns[g].object";
        fn gun_controller(i: c_uint, g: c_uint) -> Address = "(unsigned char *)pfire_slots[i].guns[g].controller";
        fn fire_is_mindless(controller: Address) -> c_int = "pfire_is(controller, PFIRE_MINDLESS_VTABLE) != 0";
        fn faction_enter(k: c_uint) -> c_int = "mpp_faction_enter(k)";
        fn faction_leave(k: c_uint) = "mpp_faction_leave(k)";
        fn faction_open() -> c_uint = "mpp_faction_open";
        fn faction_saved() -> Address = "(unsigned char *)mpp_faction_saved";
        fn faction_put() -> Address = "(unsigned char *)mpp_faction_put";
        fn forward(k: c_uint, event: Address, now: f64) = "pvehk_forward(k, event, now)";
        fn owner_slot() -> c_uint = "patk_owner_slot";
        fn set_owner_slot(k: c_uint) = "(void)(patk_owner_slot = k)";
        fn true_owner(object: Address) -> Address = "(unsigned char *)(patk_owner_test ? patk_owner_test(object) : uitrade_owner(object))";
        fn faction_cell() -> Address = "(unsigned char *)(patk_cell_test ? patk_cell_test() : uitrade_player_faction())";
        fn true_player() -> Address = "(unsigned char *)(patk_true_cell_test ? *patk_true_cell_test() : fpres_true_player())";
        fn slot_faction_c(k: c_uint) -> Address = "(unsigned char *)uitrade_slot_faction(k)";
        fn ship_given(k: c_uint, ship: Address) -> c_int = "uitrade_ship_given(k, ship)";
    }
    constants {
        PATK_STOP_REASON = STOP_REASON;
        PATK_DEPTH = TREE_DEPTH;
        PILOT_SLOTS = PLAYER_SLOTS;
        PFIRE_GUNS = PILOT_GUNS;
        PATK_CONTROLLING = data::player::slot::CONTROLS_VSLOT.offset();
        PATK_IS_CLASS = data::component::slot::IS_CLASS.offset();
        PATK_CLASS_CONTROLLED = data::controllable::proposed::CLASS_CONTROLLABLE;
        PATK_WEAPON_CONTROLLER = data::weapon::SHOOT_CONTROLLER;
        PATK_CONTROLLER_PLAYERS = data::shoot_controller::proposed::slot::IS_PLAYER.offset();
        PATK_POST = data::event_source::function::POST_EVENT.rva;
        PATK_REL_ADD = data::faction::proposed::function::ADD_RELATION.rva;
        PATK_REL_SET = data::faction::proposed::function::SET_RELATION.rva;
        PATK_CLAIM_SLOT = data::ship::slot::CLAIM_VSLOT.offset();
        VPL_UNIVERSE = data::universe::global::INSTANCE.rva;
        VPS_SINGLETON = data::universe::PLAYER.offset;
    }
    c_includes {
        "players/slots/pilot_attack/c_shared_relations.h";
        "players/slots/pilot_attack/c_kept.h";
    }
}

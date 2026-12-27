//! What the C unit sees of foot doors while C code still reads it (tools/dev/rust_shell.py), its calls into X4
//! through the state's function pointers (C tests set fakes), and its C neighbours: pilot_native's image base and
//! clock, pilot_slots' near page and slots, pilot_foot_slots' walking controllers, the transporter part's transforms,
//! pilot_foot_body's installed flag and counters.
use core::ptr;

use x4::c::*;
use x4::data::{entity, player, trigger};
use x4::facts::Function;
use x4::hook::Code;
use x4::patch::CodePage;
use x4::{Address, image};

use super::state::STATE;
use super::types::{BOX_FLOATS, HEAD_BYTES, Kept, LAST_SLOT, Matrix, PAGE_BYTES, STUB, TRAMPOLINE};
use super::{cylinder_resolve, door_locks, doors_install, presence_resolve};

/// X4's presence test: (unused, entity, component, trigger) -> its bool in the low byte (pfdoor_present_fn).
pub type PresentFn = extern "C" fn(*mut void, *mut void, *mut void, *mut void) -> u64;
/// X4's room of an entity: (entity, &out, 1) -> where the answer lies (pfdoor_room_fn).
pub type RoomFn = extern "C" fn(*mut void, *mut *mut void, u8) -> *mut *mut void;
/// X4's trigger filter: (entity, trigger + 0x20) -> 1 accepted (pfdoor_filter_fn).
pub type FilterFn = extern "C" fn(*mut void, *mut void) -> u8;
/// Who walks in slot k: its player, else null (pfdoor_walker_of).
pub type WalkerFn = extern "C" fn(c_uint) -> Address;
/// X4's test for a slot's player at a trigger: 1 there (pfdoor_slot_at).
pub type SlotAtFn = extern "C" fn(Address, Opaque, Opaque) -> c_int;

/// C's hash_ok(X4P(rva), size, sha) on a pinned function.
pub fn pin_holds(pin: &Function) -> bool {
    x4::mem::hash_ok_at(image::p(pin.rva), pin.size, pin.sha())
}

/// pilot_slots' near page (pslot_page), None when there is none.
pub fn slots_code_page() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::from_c(slots_page().as_c())
}

/// The wrapper the entry's jump reaches: the hook under its C name.
pub fn present_code() -> Code {
    Code::of::<PresentFn>(c_functions::pfdoor_present)
}

/// The presence test's first instruction as X4 has it (pfdoor_head).
pub fn entry_head() -> [u8; HEAD_BYTES] {
    core::array::from_fn(|i| head_byte(i as c_uint))
}

/// X4's own answer through the trampoline, or a C test's (pfdoor_native, called unchecked as C).
pub fn native(unused: Opaque, entity: Opaque, component: Opaque, trigger_at: Opaque) -> u64 {
    let call = STATE.native.get().expect("pfdoor_native");
    call(
        unused.value() as *mut void,
        entity.value() as *mut void,
        component.value() as *mut void,
        trigger_at.value() as *mut void,
    )
}

/// Who walks in slot k (pfdoor_walker_of, called unchecked as C).
pub fn walker_of(k: c_uint) -> Address {
    STATE.walker_of.get().expect("pfdoor_walker_of")(k)
}

/// X4's test for a slot's player at a trigger (pfdoor_slot_at, called unchecked as C).
pub fn slot_at(player: Address, component: Opaque, trigger_at: Opaque) -> c_int {
    STATE.slot_at.get().expect("pfdoor_slot_at")(player, component, trigger_at)
}

/// X4's room an entity stands in: C's `pfdoor_room(entity, &out, 1)` with out starting null.
pub fn room_of(entity: Address) -> Address {
    let mut out: *mut void = ptr::null_mut();
    STATE.room.get().expect("pfdoor_room")(entity.as_c().cast(), &mut out, 1);
    Address::new(out as usize)
}

/// X4's trigger filter on the entity with the trigger's filter argument (pfdoor_filter).
pub fn filter_accepts(entity: Address, argument: Address) -> u8 {
    STATE.filter.get().expect("pfdoor_filter")(entity.as_c().cast(), argument.as_c().cast())
}

/// X4's room function is set (pfdoor_room != NULL).
pub fn room_set() -> c_int {
    flag(STATE.room.get().is_some())
}

/// X4's filter function is set (pfdoor_filter != NULL).
pub fn filter_set() -> c_int {
    flag(STATE.filter.get().is_some())
}

/// The transporter part's identity transform into `m` (pftr_identity).
pub fn identity(m: &mut Matrix) {
    identity_into(m.m.as_mut_ptr());
}

/// X4's transform of the player relative to the component at `now` into `m` (pftr_relative, flag 0).
pub fn relative(player: Address, m: &mut Matrix, now: f64, component: Opaque) {
    relative_into(player, m.m.as_mut_ptr(), now, component);
}

/// How far outside the cylinder the player stands, accepting the C test's arrays.
fn excess_at(place: *const f32, trigger_box: *const f32) -> f32 {
    let place = refer(place.cast::<[f32; 3]>()).expect("pfdoor_excess place");
    let floats = refer(trigger_box.cast::<[f32; BOX_FLOATS]>()).expect("pfdoor_excess box");
    cylinder_resolve::excess(place, floats)
}

/// pfdoor_in_cylinder on C's arrays (tests).
fn in_cylinder_at(place: *const f32, trigger_box: *const f32) -> bool {
    let place = refer(place.cast::<[f32; 3]>()).expect("pfdoor_in_cylinder place");
    let floats = refer(trigger_box.cast::<[f32; BOX_FLOATS]>()).expect("pfdoor_in_cylinder box");
    cylinder_resolve::in_cylinder(place, floats)
}

x4::c_api! {
    module "players/on_foot/pilot_foot_doors" prefix x4pfdoor;
    state {
        pfdoor_native: Option<extern "C" fn(*mut void, *mut void, *mut void, *mut void) -> u64> = STATE.native;
        pfdoor_patched: [u8; 5] = STATE.patched;
        pfdoor_last: Kept = STATE.last;
        pfdoor_walker_of: Option<extern "C" fn(c_uint) -> Address> = STATE.walker_of;
        pfdoor_room: Option<extern "C" fn(*mut void, *mut *mut void, u8) -> *mut *mut void> = STATE.room;
        pfdoor_filter: Option<extern "C" fn(*mut void, *mut void) -> u8> = STATE.filter;
        pfdoor_slot_at: Option<extern "C" fn(Address, Opaque, Opaque) -> c_int> = STATE.slot_at;
    }
    functions {
        #[hook] fn pfdoor_present(unused: *mut void, entity: *mut void, component: *mut void, trigger_at: *mut void)
            -> u64 = presence_resolve::present(
                Opaque::of_value(unused as usize), Opaque::of_value(entity as usize), Opaque::of_value(component as usize), Opaque::of_value(trigger_at as usize));
        fn pfdoor_in_cylinder(place: *const f32, trigger_box: *const f32) -> c_int =
            flag(in_cylinder_at(place, trigger_box));
        fn pfdoor_excess(place: *const f32, trigger_box: *const f32) -> f32 = excess_at(place, trigger_box);
        fn pfwhy_replace(valid: c_int, previous: u64, window: u64, best: f32, distance: f32) -> c_int =
            flag(cylinder_resolve::replace(valid != 0, previous, window, best, distance));
        #[hook] fn pflock_refresh(player: *mut void) = door_locks::refresh(Address::new(player as usize));
        fn pfdoor_install(on: c_int) = doors_install::install(on != 0);
        fn pfentry_walk(k: c_uint, player: Address, room: *mut void, now: f64) -> c_int =
            door_locks::entry_walk(k, player, Address::new(room as usize), now);
    }
    imports {
        fn pnat_base() -> Address = "pnat_base";
        fn slots_page() -> Address = "pslot_page";
        fn slots_page_alloc() -> Address = "(pslot_page = pslot_alloc_page())";
        fn head_byte(i: c_uint) -> u8 = "pfdoor_head[i]";
        fn refresh_locks(player: Address) = "pflock_native(player)";
        fn canonical() -> Address = "pflock_installed ? pflock_truth_of() : NULL";
        fn lock_table() = "AcquireSRWLockExclusive(&pflock_lock)";
        fn release_table() = "ReleaseSRWLockExclusive(&pflock_lock)";
        fn count_lock_update() = "(void)InterlockedIncrement64(&pflock_updates)";
        fn count_lock_fault() = "(void)InterlockedIncrement64(&pflock_faults)";
        fn count_changes(n: i64) = "(void)InterlockedExchangeAdd64(&pflock_changed, n)";
        fn memory_rest(player: Address) -> c_uint = "uics_memory_rest(player)";
        fn install_locks(on: c_int) = "pflock_install(on)";
        fn install_nobody(on: c_int) = "pfnobody_install(on)";
        fn install_place(on: c_int) = "pfplace_install(on)";
        fn installed() -> c_int = "pfdoor_installed";
        fn set_installed(on: c_int) = "(void)(pfdoor_installed = on)";
        fn transport_installed() -> c_int = "pftr_installed";
        fn relative_set() -> c_int = "pftr_relative != NULL";
        fn identity_into(m: *mut f32) = "pftr_identity(m)";
        fn relative_into(player: Address, m: *mut f32, now: f64, component: Opaque) =
            "pftr_relative(player, m, now, component, 0)";
        fn time_set() -> c_int = "pnat_fn.time != NULL";
        fn time_now(now: &mut f64) -> c_int = "pnat_fn.time(now)";
        fn walking_fpc(k: c_uint) -> c_int = "pfslot_walking_fpc(k) != NULL";
        fn slot_walking(k: c_uint) -> c_int = "pfslots[k].walking";
        fn slot_dead(k: c_uint) -> c_int = "pilot_slots[k - 1].dead";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn issued() -> u64 = "stats.issued";
        fn count_asks() = "(void)InterlockedIncrement64(&pfdoor_asks)";
        // the booth doors held closed during a carry (pilot_foot_transport's pftr_door_held)
        fn door_held(component: Opaque, trigger_at: Opaque) -> c_int = "pftr_door_held(component, trigger_at)";
        fn count_door_hit() = "(void)InterlockedIncrement64(&pftr_door_hits)";
        fn count_door_closing() = "(void)InterlockedIncrement64(&pftr_door_closing)";
        fn count_slot_asks() = "(void)InterlockedIncrement64(&pfdoor_slot_asks)";
        fn count_opened() = "(void)InterlockedIncrement64(&pfdoor_opened)";
        fn count_other_room() = "(void)InterlockedIncrement64(&pfdoor_other_room)";
        fn count_far() = "(void)InterlockedIncrement64(&pfdoor_far)";
        fn why_reset() = "pfwhy_reset()";
        fn first_player() -> Address = "pslot_p1";
        fn why_own(player: Address, component: Opaque, trigger_at: Opaque, answer: c_int) =
            "pfwhy_own_of(player, component, trigger_at, answer)";
        fn why_guest(player: Address, component: Opaque, mine: Address, theirs: Address, answer: c_int, distance: f32) =
            "pfwhy_guest(player, component, mine, theirs, answer, distance)";
        // X4LS_DOOR_TRACE (c_kept_why.h)
        fn entry_on() -> c_int = "pfentry_on";
        fn entry_arm() = "pfentry_arm()";
        fn entry_yes(trigger_at: Opaque) = "pfentry_yes(trigger_at)";
        fn entry_sample(k: c_uint, player: Address) = "pfentry_sample(k, player)";
        fn entry_record(k: c_uint, player: Address, room: Address, now: f64, component: Address, record: Address) =
            "pfentry_record(k, player, room, now, component, record)";
        fn first_walking() -> c_int = "pfoot_state == PFOOT_WALKING";
        fn counters_clear() =
            "(void)(pfdoor_asks = pfdoor_slot_asks = pfdoor_opened = pfdoor_other_room = pfdoor_far = 0)";
    }
    constants {
        PFLOCK_MEMORY = door_locks::MEMORY;
        PFLOCK_NODES = door_locks::NODES;
        PFLOCK_RECORDS = door_locks::RECORDS;
        PFLOCK_TABLE = door_locks::CAPACITY;
        PILOT_SLOTS = LAST_SLOT;
        PVIEW_PAGE = PAGE_BYTES;
        PFDOOR_PRESENT = player::proposed::pin::TRIGGER_ENTITY_PRESENT.rva;
        PFDOOR_PRESENT_SIZE = player::proposed::pin::TRIGGER_ENTITY_PRESENT.size;
        PFDOOR_PASS = player::proposed::function::UPDATE_TRIGGERS.rva;
        PFDOOR_PASS_SIZE = player::proposed::function::UPDATE_TRIGGERS.size;
        PFDOOR_ROOM = entity::proposed::pin::WALKABLE_ROOM.rva;
        PFDOOR_ROOM_SIZE = entity::proposed::pin::WALKABLE_ROOM.size;
        PFDOOR_FILTER = trigger::proposed::function::FILTER_ACCEPTS.rva;
        PFDOOR_FILTER_SIZE = trigger::proposed::function::FILTER_ACCEPTS.size;
        PFDOOR_STUB = STUB;
        PFDOOR_TRAMPOLINE = TRAMPOLINE;
    }
    layouts {
        type pfdoor_kept = Kept { component: component, trigger: trigger, tick: tick, present: present, valid: valid };
    }
    c_includes {
        "players/on_foot/pilot_foot_doors/c_kept_lock.h";
        "players/on_foot/pilot_foot_doors/c_kept_nobody.h";
        "players/on_foot/pilot_foot_doors/c_kept_place.h";
        "players/on_foot/pilot_foot_doors/c_kept_why.h";
    }
}

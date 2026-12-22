//! The gate owns the tables and counters. C callers receive the same live entries they would get from C.
use x4::c::{Opaque, Word, c_int, c_uint, flag, get, refer};
use crate::win_ffi::c_long;
use x4::data::{bullet, zone};
use x4::{Address, gate};

use super::super::weapon::entries_install::{self, Entries};
use super::super::weapon::types::SLOTS;
use super::types::{CAPACITY, Cadence, EVENTS, Event, Identity};
use super::{events_write, identities_find, lua_export, move_apply, x4_needs};

/// X4's Zone creation and Bullet Move targets in installation order.
fn original(index: usize) -> Address {
    if index == 0 { zone::proposed::function::CREATE_BULLET.entry() } else { bullet::function::MOVE.entry() }
}

/// Both C and Rust compare the address of the same C wrapper.
fn wrapper(index: usize) -> Address {
    if index == 0 { create_wrapper() } else { move_wrapper() }
}

/// The two entries are installed only after both parent weapon entries.
const ENTRIES: Entries = Entries {
    installed: &INSTALLED,
    restored: &RESTORED,
    sites: [
        zone::proposed::site::VTABLE_CREATE_BULLET_SLOT.rva,
        bullet::proposed::site::VTABLE_MOVE_SLOT.rva,
    ],
    original,
    wrapper,
};

/// Require both weapon hooks before checking the pins and taking either entry.
fn install(seed: i32) -> bool {
    if gate::boot_mode() == 0 || weapon_installed_c() != 3 || entries_install::conflict() {
        return false;
    }
    if !x4_needs::pins_ok() || !ENTRIES.install() {
        return false;
    }
    SEEDED.set(seed);
    true
}

/// A live identity, possibly a test's stack record.
#[derive(Clone, Copy)]
pub struct Track(*mut Identity);

impl Track {
    /// Access the current fields without keeping a reference over Move.
    pub fn fields(&self) -> &Identity {
        refer(self.0).expect("bullet identity")
    }
}

/// A row whose address stays valid across a nested Move.
#[derive(Clone, Copy)]
pub struct Record(*mut Event);

impl Record {
    /// Resolve the event again for each sample.
    pub fn fields(&self) -> &Event {
        refer(self.0).expect("bullet event")
    }

    /// Clear the entire record, including its tail padding.
    pub fn clear(self) {
        clear_event(self.0);
    }
}

/// The parent weapon's live record is needed only when registration succeeds.
#[derive(Clone, Copy)]
pub struct Parent(*mut Gun);

impl Parent {
    /// Count the accepted spawn on the enclosing gun.
    pub fn next_spawn(self) -> u64 {
        next_spawn_c(self.0)
    }
}

/// Address of the identity in a probed slot.
pub fn track(index: usize) -> Track {
    Track(REGISTRY.as_ptr().cast::<Identity>().wrapping_add(index))
}

/// Address of a counted event or the next writable event.
pub fn record(index: u32) -> Record {
    Record(EVENTS_TABLE.as_ptr().cast::<Event>().wrapping_add(index as usize))
}

/// X4's Zone creation method with the original out pointer and return pointer.
type Create = extern "C" fn(Opaque, *mut Opaque, usize, usize) -> *mut Opaque;

/// Call X4 first and record a nonempty result only in the frame's simulation phase.
fn create(zone: Opaque, out: *mut Opaque, kind: usize, flags: usize) -> *mut Opaque {
    let create = zone::proposed::function::CREATE_BULLET.as_c_fn::<Create>();
    let result = create(zone, out, kind, flags);
    if entries_install::in_frame() && !result.is_null() && !get(result).is_null() {
        let gun = context();
        if gun.is_null() {
            count_outside();
        } else if !identities_find::register(get(result), Parent(gun), context_actor(), context_slot()) {
            count_failure();
        }
    }
    result
}

x4::c_api! {
    module "determinism/physics/bullet" prefix x4bmove;
    functions {
        fn bullet_seed(tick: u64, actor: c_uint, slot: c_uint, spawn: u64, call: u64) -> u64 =
            move_apply::seed(tick, actor, slot, spawn, call);
        fn bullet_find(object: Opaque, insert: c_int) -> *mut Identity =
            identities_find::find(object, insert != 0).map_or(core::ptr::null_mut(), |s| s.0);
        fn bullet_record(s: *mut Identity, created: c_uint) -> *mut Event =
            events_write::append(Track(s), created).map_or(core::ptr::null_mut(), |e| e.0);
        fn bullet_register(object: Opaque, weapon: *mut Gun, actor: c_uint, slot: c_uint) -> c_int =
            flag(identities_find::register(object, Parent(weapon), actor, slot));
        fn bullet_create(zone: Opaque, out: *mut Opaque, kind: usize, flags: usize) -> *mut Opaque =
            create(zone, out, kind, flags);
        fn bullet_execute(original: Option<extern "C" fn(Opaque)>, s: *mut Identity, e: *mut Event,
            rng: *mut u64, object: Opaque) = move_apply::execute(
                original, Track(s), (!e.is_null()).then_some(Record(e)), Word::from_c(rng), object);
        fn bullet_move(object: Opaque) = move_apply::apply(object);
        fn bullet_original(i: c_uint) -> Opaque = Opaque::of_value(original(i as usize).value());
        fn bullet_wrapper(i: c_uint) -> Opaque = Opaque::of_value(wrapper(i as usize).value());
        fn bullet_swap(i: c_uint, expected: Opaque, value: Opaque) -> c_int =
            flag(ENTRIES.swap(i as usize, Address::new(expected.value()), Address::new(value.value())));
        fn bullet_owned() -> c_int = flag(ENTRIES.owned());
        fn bullet_restore() = ENTRIES.restore();
        fn bullet_install(seed: c_int) -> c_int = flag(install(seed));
    }
    lua {
        lua_bullet = lua_export::event;
        lua_bullet_clear = lua_export::clear;
    }
    imports {
        fn weapon_installed_c() -> c_int = "weapon_installed";
        fn create_wrapper() -> Address = "(unsigned char *)bullet_create";
        fn move_wrapper() -> Address = "(unsigned char *)bullet_move";
        fn context() -> *mut Gun = "weapon_context";
        fn context_actor() -> c_uint = "weapon_context_actor";
        fn context_slot() -> c_uint = "weapon_context_slot";
        fn next_spawn_c(gun: *mut Gun) -> u64 = "++gun->spawns";
        fn actor_ship(actor: c_uint) -> c_int = "actor_is_ship(actor)";
        fn play_mode() -> c_int = "gate_play_mode";
        fn clear_event(event: *mut Event) = "memset(event, 0, sizeof(*event))";
        fn count_drop() = "++bullet_dropped";
        fn count_created() = "++bullet_created";
        fn count_unsupported() = "++bullet_unsupported";
        fn count_outside() = "++bullet_outside";
        fn count_failure() = "++bullet_failures";
        fn count_unwind() = "InterlockedIncrement64((volatile LONG64 *)&bullet_failures)";
        fn on_hold() -> c_long = "InterlockedCompareExchange(&bullet_hold, 0, 0)";
        fn count_held() = "InterlockedIncrement64(&bullet_held)";
        fn count_unknown() = "++bullet_unknown";
        fn count_call() = "++bullet_calls";
        fn note(object: Opaque) = "rshot_note(object)";
        fn cadence_enter(object: Opaque, sample: &mut Cadence) = "bullet_cadence_enter(object, sample)";
        fn cadence_leave(object: Opaque, sample: &Cadence, other: c_uint) =
            "bullet_cadence_leave(object, sample, other)";
        fn actor_seed_c(domain: u64, tick: u64, actor: c_uint, slot: c_uint, spawn: u64, call: u64) -> u64 =
            "actor_seed(domain, tick, actor, slot, spawn, call)";
    }
    c_vars {
        REGISTRY: [Identity; 16384] = "bullet_registry";
        EVENTS_TABLE: [Event; 2048] = "bullet_events";
        EVENT_COUNT: c_uint = "bullet_event_count";
        INSTALLED: c_int = "bullet_installed";
        RESTORED: c_int = "bullet_restored";
        SEEDED: c_int = "bullet_seeded";
    }
    constants {
        BULLET_CAP = CAPACITY;
        BULLET_EVENTS = EVENTS;
        BULLET_CREATE = zone::proposed::function::CREATE_BULLET.rva;
        BULLET_MOVE = bullet::function::MOVE.rva;
        X4_RVA_BULLET_VTABLE = bullet::global::VTABLE.rva;
        WEAPON_SLOTS = SLOTS;
    }
    layouts {
        type bullet_identity = Identity {
            object: object, id: id, spawn: spawn, tick: tick, calls: calls, actor: actor, slot: slot,
        };
        type bullet_event = Event {
            tick: tick, spawn: spawn, call: call, before: before, after: after,
            check_before: check_before, check_after: check_after, actor: actor, slot: slot,
            created: created, hits_before: hits_before, hits_after: hits_after,
        };
        type bullet_cadence_sample = Cadence { now: now, next: next, last: last, valid: valid };
    }
    opaque {
        type weapon_sample = Gun;
    }
}

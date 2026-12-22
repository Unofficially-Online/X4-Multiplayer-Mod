//! Fixture entry points, the gate's C-owned state and the callbacks shared with admission and tests.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use core::ffi::CStr;

use x4::c::void as c_void;
use x4::c::*;
use crate::win_ffi::c_ulong;
use x4::{Address, CText, Row, mem};

use super::types::{self, ACTORS};
use super::{actors_verify, binding_set, flight_set, lua_export, manifest_decode, preparation_apply};

/// The map and lookup supplied by the gate or a test.
#[derive(Clone, Copy)]
pub struct Finder {
    /// Optional lookup, checked only when verifying an object.
    find: Option<extern "C" fn(Opaque, u64, c_uint) -> Opaque>,
    /// The registry for this particular capture.
    map: Opaque,
}

impl Finder {
    /// Pair a live registry with its lookup entry.
    pub fn live(entry: Address, map: Address) -> Self {
        Self { find: entry.as_c_fn(), map: Opaque::of_value(map.value()) }
    }

    /// Bind and capture require the map before visiting any objects.
    pub fn has_map(self) -> bool {
        !self.map.is_null()
    }

    /// The object check needs both parts of the pair.
    pub fn available(self) -> bool {
        self.find.is_some() && self.has_map()
    }

    /// Lookup using the fixture's component category.
    pub fn object(self, runtime: u64) -> Address {
        Address::new(self.find.expect("snapshot lookup")(self.map, runtime, 4).value())
    }
}

/// Keep the boot diagnostic's stage as a stable string owned by this module.
pub fn stage(label: &'static CStr) {
    set_stage(CText::of(label));
}

/// Read a pointer into its original diagnostic field, preserving partial writes on failure.
pub fn read_pointer(at: Address, out: &mut Address) -> bool {
    mem::read_into(at.as_c(), out)
}

/// The boundary diagnostic row shared with the gate.
pub fn check_row() -> Row<'static> {
    Row::begin_c(check.as_ptr().cast(), 224)
}

/// Copy the previous diagnostic before prefixing a refused joiner's views.
pub fn copy_check() -> [u8; 224] {
    check.get().map(|byte| byte as u8)
}

/// Reset the boundary check after successful registration.
pub fn clear_check() {
    check_row().append_text("-");
}

/// Validate the supplied length before reading any manifest bytes.
fn manifest(text: *const c_char, length: usize) -> bool {
    !text.is_null()
        && length == manifest_decode::BYTES
        && manifest_decode::arm(slice(text.cast::<u8>(), length))
}

/// The first observed sample is copied by value until a call has been counted.
fn observe(actor: u32, sample: *const c_void) {
    if configured.get() != 0 && (1..=ACTORS as u32).contains(&actor) {
        let i = actor as usize - 1;
        if nav_calls(i) == 0 {
            copy_sample(i, sample);
        }
    }
}

/// Clear the output pointer before the view check and publish the slots only for navigation.
fn actor_view(index: u32, find: Finder, out: *mut Address) -> u32 {
    assert!(!out.is_null(), "snapshot actor slots");
    put(out, Address::NULL);
    let view = actors_verify::view(index as usize, find);
    if view.kind == types::NAV {
        put(out, view.slots);
    }
    view.kind
}

/// Zero all twelve bytes before checking the fixture, preserving individual writes through callbacks.
fn session_views(out: *mut u8, find: Finder) -> bool {
    assert!(!out.is_null(), "snapshot session views");
    put(out.cast::<[u8; ACTORS]>(), [0; ACTORS]);
    binding_set::capture(find, |i, kind| put(out.wrapping_add(i), kind))
}

/// Validate the existing spline in place without registering another flight model.
pub fn spline(model: Address, agent: Address) -> bool {
    let mut state = [0u32; 4];
    spline_state(model, agent, state.as_mut_ptr()) != 0
}

/// The agent owns the once-only parameter call and its native callback signature.
pub fn initialize(entry: Address, index: usize, controller: Address, destination: Address) -> bool {
    params_once(entry.as_c_fn(), index as u32 + 1, controller, destination) != 0
}

x4::c_api! {
    module "session/snapshot_fixture" prefix x4snapfixture;
    functions {
        fn snapshot_manifest(text: *const c_char, length: usize) -> c_int = flag(manifest(text, length));
        fn snapshot_import_capture(object: Opaque, runtime: u64, saved: u64) =
            manifest_decode::capture(Address::new(object.value()), runtime, saved);
        fn snapshot_view_name(view: c_uint) -> CText = binding_set::name(view);
        fn snapshot_actor_view(index: c_uint, find: Option<extern "C" fn(Opaque, u64, c_uint) -> Opaque>,
            map: Opaque, slots_out: *mut Address) -> c_uint =
            actor_view(index, Finder { find, map }, slots_out);
        fn snapshot_session_views(out: *mut u8, find: Option<extern "C" fn(Opaque, u64, c_uint) -> Opaque>,
            map: Opaque) -> c_int = flag(session_views(out, Finder { find, map }));
        fn snapshot_bind(find: Option<extern "C" fn(Opaque, u64, c_uint) -> Opaque>, map: Opaque) -> c_int =
            flag(binding_set::bind(Finder { find, map }));
        fn snapshot_flight_register(actor: c_uint, slots: Address) -> c_int =
            flag(flight_set::register(actor, slots, 1));
        fn snapshot_joiner_prepare(find: Option<extern "C" fn(Opaque, u64, c_uint) -> Opaque>, map: Opaque) -> c_int =
            flag(preparation_apply::run(Finder { find, map }, true));
        fn snapshot_prepare() -> c_int = flag(preparation_apply::prepare());
        fn snapshot_nav_observe(actor: c_uint, sample: *const c_void) = observe(actor, sample);
        fn snapshot_enroll(actor: c_uint, runtime: u64) -> c_int = flag(manifest_decode::enroll(actor, runtime));
    }
    lua {
        lua_snapshot_fixture = lua_export::fixture;
        lua_snapshot_actor = lua_export::actor;
        lua_snapshot_enroll = lua_export::enroll;
    }
    imports {
        fn active() -> c_int = "stats.active";
        fn issued() -> u64 = "stats.issued";
        fn boot_mode() -> c_int = "boot_mode";
        fn phase() -> c_int = "boot_phase";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn main_thread() -> c_ulong = "main_thread";
        fn accept_ui() -> c_int = "accept_ui()";
        fn identity_installed() -> c_int = "world_identity_installed";
        fn path_installed() -> c_int = "path_installed";
        fn path_options() -> c_uint = "path_options";
        fn image_base() -> Address = "image";
        fn agent_installed() -> c_int = "agent_installed";
        fn flight_installed() -> c_int = "flight_installed";
        fn params_enabled() -> c_int = "params_enabled";
        fn initial_radar() -> c_int = "gravidar_initial";
        fn base_tick() -> u64 = "join_tick_base()";
        fn join_view(i: c_uint) -> c_uint = "snapshot_join_view(i)";
        fn view_name(view: c_uint) -> CText = "snapshot_view_names[view]";
        fn saved(i: usize) -> u64 = "snapshot_actors[i].saved";
        fn set_saved(i: usize, value: u64) = "(snapshot_actors[i].saved = value)";
        fn runtime(i: usize) -> u64 = "snapshot_actors[i].runtime";
        fn set_runtime(i: usize, value: u64) = "(snapshot_actors[i].runtime = value)";
        fn object(i: usize) -> Address = "snapshot_actors[i].object";
        fn set_object(i: usize, value: Address) = "(snapshot_actors[i].object = value)";
        fn imports_for(i: usize) -> c_uint = "snapshot_actors[i].imports";
        fn set_imports(i: usize, value: c_uint) = "(snapshot_actors[i].imports = value)";
        fn is_enrolled(i: usize) -> c_uint = "snapshot_actors[i].enrolled";
        fn set_enrolled(i: usize) = "(snapshot_actors[i].enrolled = 1)";
        fn dead(i: usize) -> u8 = "snapshot_dead[i]";
        fn set_dead(i: usize, value: u8) = "(snapshot_dead[i] = value)";
        fn set_view(i: usize, value: u8) = "(snapshot_bound_views[i] = value)";
        fn set_stage(value: CText) = "(snapshot_prepare_stage = value)";
        fn set_object_check(value: CText) = "(snapshot_object_check = value)";
        fn object_check() -> CText = "snapshot_object_check";
        fn object_failed() -> c_int = "strncmp(snapshot_check, \"check=object\", 12) == 0";
        fn failure() = "InterlockedIncrement64(&snapshot_failures)";
        fn lookup(runtime: u64) -> u64 = "world_identity_lookup(runtime)";
        fn bound_banks() -> c_int = "world_banks_read(&snapshot_bound_banks)";
        fn prepared_banks() -> c_int = "world_banks_read(&snapshot_prepared_banks)";
        fn sample_time(time: Address) = "read_local(time, &snapshot_attempt_time, 8)";
        fn component(i: usize) -> Address = "actor_components[i]";
        fn set_component(i: usize, ship: Address) = "(actor_components[i] = ship)";
        fn registered_id(i: usize) -> u64 = "actor_ids[i]";
        fn set_id(i: usize, runtime: u64) = "(actor_ids[i] = runtime)";
        fn set_agent(i: usize, agent: Address) = "(agent_samples[i].agent = agent)";
        fn set_flight_agent(i: usize, agent: Address) = "(flight_samples[i].agent = agent)";
        fn clear_model(i: usize) = "(flight_samples[i].model = NULL)";
        fn set_kind(i: usize, value: CText) = "(snapshot_flight_kinds[i] = value)";
        fn kind(i: usize) -> CText = "snapshot_flight_kinds[i]";
        fn spline_state(model: Address, agent: Address, out: *mut u32) -> c_int = "spline_state(model, agent, out)";
        fn register_flight(actor: c_uint, slots: Address, init: c_int) -> c_int = "flight_register_with(actor, slots, init)";
        fn radar_wait(task: Address, ms: c_uint) -> c_int = "gravidar_wait(task, ms)";
        fn register_radar(actor: c_uint) -> c_int = "gravidar_register(actor)";
        fn join_radar(actor: c_uint) -> c_int = "gravidar_register_with(actor, 1)";
        fn agent_matches(i: c_uint, agent: Address) -> c_int = "agent_identity(i, agent)";
        fn keep(actor: c_uint) -> c_int = "params_keep(actor)";
        fn params_once(original: Option<extern "C" fn(Opaque, Opaque, u8)>, actor: c_uint,
            controller: Address, destination: Address) -> c_int =
            "params_once(original, actor, controller, destination)";
        fn copy_sample(i: usize, sample: *const c_void) =
            "(snapshot_actors[i].first_nav = *(const nav_sample *)sample)";
        fn nav_calls(i: usize) -> u64 = "snapshot_actors[i].first_nav.calls";
        fn nav_tick(i: usize) -> u64 = "snapshot_actors[i].first_nav.tick";
        fn nav_initialized(i: usize) -> c_uint = "snapshot_actors[i].first_nav.initialized";
        fn nav_time(i: usize) -> u64 = "snapshot_actors[i].first_nav.time";
        fn deadline_before(i: usize) -> u64 = "snapshot_actors[i].first_nav.deadline_before";
        fn deadline_after(i: usize) -> u64 = "snapshot_actors[i].first_nav.deadline_after";
        fn rng_before(i: usize) -> u64 = "snapshot_actors[i].first_nav.rng_before";
        fn rng_after(i: usize) -> u64 = "snapshot_actors[i].first_nav.rng_after";
    }
    c_vars {
        lock: SRWLOCK = "snapshot_lock";
        check: [c_char; 224] = "snapshot_check";
        configured: c_uint = "snapshot_configured";
        bound: c_uint = "snapshot_bound";
        prepared: c_uint = "snapshot_prepared";
        enrolled: c_uint = "snapshot_enrolled";
        bound_tick: u64 = "snapshot_bound_tick";
        prepared_tick: u64 = "snapshot_prepared_tick";
        failures: Volatile<i64> = "snapshot_failures";
        joiner_dead: c_uint = "snapshot_joiner_dead";
        attempt_tick: u64 = "snapshot_attempt_tick";
        attempt_actor: c_uint = "snapshot_attempt_actor";
        attempt_ui: c_uint = "snapshot_attempt_ui";
        attempt_main: c_uint = "snapshot_attempt_main";
        attempt_view: c_uint = "snapshot_attempt_view";
        attempt_model: c_uint = "snapshot_attempt_model";
    }
    constants {
        SNAPSHOT_VIEW_UNSET = types::UNSET;
        SNAPSHOT_VIEW_NAV = types::NAV;
        SNAPSHOT_VIEW_DRIFT = types::DRIFT;
        SNAPSHOT_VIEW_BARE = types::BARE;
        SNAPSHOT_VIEW_OTHER = types::OTHER;
        SNAPSHOT_VIEW_LOST = types::LOST;
        SNAPSHOT_VIEWS = types::VIEWS;
    }
}

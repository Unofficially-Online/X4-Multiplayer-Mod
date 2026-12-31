//! What the C unit sees of view scenes while C code still reads it (region_camera, the tests), its calls into
//! X4 (through the tests' replacements when set) and what it asks of its C neighbours (tools/dev/rust_shell.py).
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use core::ffi::c_void;

use crate::win_ffi::c_long;
use x4::c::*;
use x4::data::{
    character_virtual, first_person_controller, highway, movement_controller, physics, physics_scene, zone,
};
use x4::hook::Code;
use x4::{Address, CText};

use super::state::STATE;
use super::types::*;
use super::{
    anchors_set, character_set, lua_export, scene_resolve, scenes_arm, slots_install, status_write,
    steps_apply, stub_write, table_latch,
};

/// view_points' VIEW_MAX: one view point per pilot slot (compared with C at start).
pub const VIEW_POINTS_MAX: usize = 8;
/// The table's new scenes C, D, E...
pub const TABLE_SCENES: usize = 15;
/// determinism/physics/contact.h's VSC_EXTRA: all new scenes (compared with C at start).
pub const EXTRA_SCENES: usize = TABLE_SCENES + crate::perf::sector_owner::rides::RIDES;
/// players/input's PILOT_SLOTS (compared with C at start).
pub const PILOT_SLOTS: u32 = 8;
/// C's array lengths by their C names.
const VIEW_MAX: usize = VIEW_POINTS_MAX;
/// C's VSC_ENTRIES.
const VSC_ENTRIES: usize = ENTRIES;
/// C's VSC_ASK_ROWS.
const VSC_ASK_ROWS: usize = ASK_ROWS;
/// The character behind the wrapper's holder ([wrapper]+8 in C's walk.h; a fact owed in port_attention.facts).
pub const CHARACTER_HOLDER_CHARACTER: usize = 8;

/// X4's scene constructor (self, &name, 0, three sizes) -> the scene (C's vsc_ctor_fn).
pub type SceneCreate = extern "C" fn(Opaque, Opaque, u64, u32, u32, u32) -> Opaque;
/// X4's scene anchor call (scene, &zone, rebase) (C's vsc_anchor_fn).
pub type SceneAnchor = extern "C" fn(Opaque, *mut Opaque, u8);
/// Our slot-943 answers' signature.
type Answer = extern "C" fn(Opaque) -> Opaque;

/// The stub's head: mov rbx,[rsi+0x270] (the character's wrapper); test rbx,rbx; jz A; mov rbx,[rbx+8] (its
/// scene); test rbx,rbx; jnz back; A: mov rbx, imm64 (A's global follows).
pub const FRAME_STUB_HEAD: [u8; 23] = [
    0x48, 0x8b, 0x9e, 0x70, 0x02, 0x00, 0x00, 0x48, 0x85, 0xdb, 0x74, 0x09, 0x48, 0x8b, 0x5b, 0x08, 0x48,
    0x85, 0xdb, 0x75, 0x0d, 0x48, 0xbb,
];
/// The stub's tail: mov rbx,[rbx]; back: jmp [rip+0] (the resume address follows).
pub const FRAME_STUB_LOAD: [u8; 9] = [0x48, 0x8b, 0x1b, 0xff, 0x25, 0, 0, 0, 0];

x4::c_api! {
    module "determinism/attention/view_scenes" prefix x4vsc;
    state {
        vsc_ctor_native: Option<extern "C" fn(Opaque, Opaque, u64, u32, u32, u32) -> Opaque> = STATE.create_override;
        vsc_anchor_native: Option<extern "C" fn(Opaque, *mut Opaque, u8)> = STATE.anchor_override;
        vsc_step_native: Option<extern "C" fn(Opaque, f64)> = STATE.step_override;
        vsc_zone_native: Option<extern "C" fn(Opaque) -> Opaque> = STATE.zone_override;
        vsc_highway_native: Option<extern "C" fn(Opaque) -> Opaque> = STATE.highway_override;
        vsc_entries: [Entry; VSC_ENTRIES] = STATE.entries;
        vsc_active: Volatile<c_long> = STATE.active;
        vsc_armed: c_int = STATE.armed;
        vsc_created: c_int = STATE.created;
        vsc_installed: c_int = STATE.installed;
        vsc_steps: u64 = STATE.steps;
        vsc_moves: u64 = STATE.moves;
        vsc_rebases: u64 = STATE.rebases;
        vsc_assigns: u64 = STATE.assigns;
        vsc_releases: u64 = STATE.releases;
        vsc_early: u64 = STATE.early;
        vsc_blocked_ticks: u64 = STATE.blocked_ticks;
        vsc_follows: u64 = STATE.follows;
        vsc_pre: u64 = STATE.pre;
        vsc_grown: u64 = STATE.grown;
        vsc_returns: u64 = STATE.returns;
        vsc_synced: u64 = STATE.synced;
        vsc_sync_found: u64 = STATE.sync_found;
        vsc_spare_on: c_int = STATE.spare_on;
        vsc_a: Entry = STATE.a;
        vsc_pins: u64 = STATE.pins;
        vsc_unpins: u64 = STATE.unpins;
        vsc_lazy: u64 = STATE.lazy;
        vsc_keeps: u64 = STATE.keeps;
        vsc_anchor_skips: u64 = STATE.anchor_skips;
        vsc_scoped_home: u64 = STATE.scoped_home;
        vsc_scoped_other: u64 = STATE.scoped_other;
        vsc_anchor_latch: c_int = STATE.anchor_latch;
        vsc_anchor_camera: u64 = STATE.anchor_camera;
        vsc_anchor_home: u64 = STATE.anchor_home;
        vsc_table_camera: u64 = STATE.table_camera;
        vsc_table_camera_tick: u64 = STATE.table_camera_tick;
        vsc_arrival_on: c_int = STATE.arrival_on;
        vsc_arrival_room: *mut c_void = STATE.arrival_room;
        vsc_arrival_view: c_uint = STATE.arrival_view;
        vsc_arrivals: u64 = STATE.arrivals;
        vsc_arrival_made: u64 = STATE.arrival_made;
        vsc_a_keep_on: c_int = STATE.a_keep_on;
        vsc_a_keeps: u64 = STATE.a_keeps;
        vsc_pins_latch: u64 = STATE.pins_latch;
        vsc_pins_ask: u64 = STATE.pins_ask;
        vsc_anchor_ask: u64 = STATE.anchor_ask;
        vsc_lazy_b: u64 = STATE.lazy_b;
        vsc_lazy_none: u64 = STATE.lazy_none;
        vsc_fpc_moved: Volatile<i64> = STATE.fpc_moved;
        vsc_fpc_inner: Volatile<i64> = STATE.fpc_inner;
        vsc_fpc_none: Volatile<i64> = STATE.fpc_none;
        vsc_view_entry: [c_int; VIEW_MAX] = STATE.view_entry;
        vsc_view_id: [u64; VIEW_MAX] = STATE.view_id;
        vsc_blocked_now: c_uint = STATE.blocked_now;
        vsc_asks: [Ask; VSC_ASK_ROWS] = STATE.asks;
        vsc_ask_count: c_uint = STATE.ask_count;
        vsc_ask_read: c_uint = STATE.ask_read;
    }
    functions {
        fn vsc_view_forget() = table_latch::views_forget();
        fn vsc_extra_count() -> c_uint = scenes_arm::extra_count();
        fn vsc_create() -> c_int = flag(scenes_arm::scenes_arm());
        fn vsc_grow() -> c_uint = scenes_arm::grown_place();
        fn vsc_free(entry: *const Entry, tick: u64) -> c_int =
            table_latch::entry_free(refer(entry).expect("vsc_free entry"), tick);
        fn vsc_home_sector(home: Opaque) -> Opaque = opaque(table_latch::home_sector(Address::new(home.value())));
        fn vsc_latch_home(tick: u64, home: Opaque) = table_latch::table_latch(tick, Address::new(home.value()));
        fn vsc_latch(tick: u64) = table_latch::latch(tick);
        fn vsc_anchor(entry: *mut Entry) = anchors_set::anchor_set(refer(entry).expect("vsc_anchor entry"));
        fn vsc_anchors() = anchors_set::anchors_set();
        fn vsc_frame(tick: u64) -> c_int = flag(table_latch::frame_latch(tick));
        fn vsc_refresh_hold() -> c_int = flag(anchors_set::refresh_hold());
        fn vsc_before_refresh(tick: u64) = anchors_set::before_refresh(tick);
        #[hook] fn vsc_anchor_call(scene: Opaque, zone: *mut Opaque, rebase: u8) =
            anchors_set::anchor_call(Address::new(scene.value()), Word::from_c(zone.cast::<Address>()), rebase);
        fn vsc_a_keeps_sector(sector: Opaque) -> c_int =
            flag(scene_resolve::a_keeps_sector(Address::new(sector.value())));
        fn vsc_scene_of(zone: Opaque) -> Opaque = opaque(scene_resolve::scene_of(Address::new(zone.value())));
        #[hook] fn vsc_zone_scene(zone: Opaque) -> Opaque =
            opaque(scene_resolve::scene_resolve(scene_resolve::Asker::Zone, Address::new(zone.value())));
        #[hook] fn vsc_highway_scene(zone: Opaque) -> Opaque =
            opaque(scene_resolve::scene_resolve(scene_resolve::Asker::Highway, Address::new(zone.value())));
        fn vsc_fpc_rescene(fpc: Address) = character_set::character_set(fpc);
        fn vsc_fpc_rescene_at(fpc: Address, destination: Address) = character_set::character_set_at(fpc, destination);
        fn vsc_arrival_note(slot: c_uint, room: Opaque) = character_set::arrival_note(slot, Address::new(room.value()));
        fn vsc_fpc_frame_stub_bytes(p: Address, resume: *const c_void) -> c_uint =
            stub_write::frame_stub_write(slice_mut(p.as_c(), FRAME_STUB_BYTES), resume as u64) as c_uint;
        #[hook] fn vsc_step(scene: Opaque, time: f64) = steps_apply::steps_apply(Address::new(scene.value()), time);
        fn vsc_slots_native() -> c_int = flag(slots_install::slots_native());
        fn vsc_install() -> c_int = flag(slots_install::slots_install());
        fn vsc_owned() -> c_int = flag(slots_install::slots_owned());
        fn vsc_remove() -> c_int = flag(slots_install::slots_restore());
        fn vsc_ask_text(out: *mut c_char, capacity: usize) -> c_int =
            status_write::asks_write(text_out(out, capacity)) as c_int;
        fn vsc_status(out: *mut c_char, capacity: usize) = {
            let mut row = x4::Row::begin_c(out, capacity);
            status_write::status_write(&mut row);
        };
    }
    lua {
        lua_view_scenes_anchor = lua_export::view_scenes_anchor;
        lua_view_scenes_arrival = lua_export::view_scenes_arrival;
    }
    imports {
        fn view_count() -> c_uint = "view_count";
        fn view_point(index: c_uint) -> Address = "x4_component_pointer(view_points[index])";
        fn view_id(index: c_uint) -> u64 = "view_ids[index]";
        fn view_slot(index: c_uint) -> u8 = "view_slots[index]";
        fn view_refresh_holds() -> u64 = "view_refresh_holds";
        fn ancestor(object: Address, klass: c_int) -> Address = "rc_ancestor(object, klass)";
        fn view_sector() -> Address = "rc_view_sector58";
        fn region_camera_fail(why: CText) = "rc_fail(why)";
        fn world_gone() -> c_int = "rc_world_gone()";
        fn anchor_call_count() = "InterlockedIncrement64(&rc_stub_calls[RC_VIEW_ANCHOR_CALL])";
        fn step_call_count() = "InterlockedIncrement64(&rc_stub_calls[RC_VIEW_STEP_CALL])";
        fn allocate(size: usize) -> Address = "rid_allocate(size)";
        fn pilot_slot_count() -> c_uint = "pilot_slot_count";
        fn join_tick_base() -> u64 = "join_tick_base()";
        fn presentation_open() -> c_long = "InterlockedCompareExchange(&pres_open, 0, 0)";
        fn issued_tick() -> u64 = "stats.issued";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn slot_player(slot: c_uint) -> Address = "pslots[slot].player";
        fn script_cue() -> CText = "script_rng_current && script_rng_current->id.name[0] ? script_rng_current->id.name : NULL";
        fn accept_ui() -> c_int = "accept_ui()";
        fn extra_scene(index: c_uint) -> Address = "vsc_extra[index]";
        fn extra_scene_set(index: c_uint, scene: Address) = "(vsc_extra[index] = scene)";
        fn zone_hold(zone: Address) = "vsc_zone_hold(zone)";
        fn zone_release(zone: Address) -> c_long = "vsc_zone_release(zone)";
        fn ask_frames_into(rva: *mut u32) -> c_uint = "vsc_ask_frames(rva)";
    }
    constants {
        VIEW_MAX = VIEW_POINTS_MAX;
        VSC_EXTRA = EXTRA_SCENES;
        PILOT_SLOTS = PILOT_SLOTS;
        VSC_ENTRIES = ENTRIES;
        VSC_GRACE = GRACE_TICKS;
        VSC_BODIES = BODY_CAPACITY;
        VSC_ASK_ROWS = ASK_ROWS;
        VSC_ASK_FRAMES = ASK_FRAMES;
        VSC_SCENE_A = physics_scene::global::MAIN.rva;
        VSC_SCENE_B = physics_scene::global::CUTSCENE.rva;
        VSC_ZONE = zone::proposed::function::GET_PHYSICS_SCENE.rva;
        VSC_ZONE_SLOT = zone::proposed::site::GET_PHYSICS_SCENE_SLOT_SITE.rva;
        VSC_HIGHWAY = highway::proposed::function::GET_PHYSICS_SCENE.rva;
        VSC_HIGHWAY_SLOT = highway::proposed::site::GET_PHYSICS_SCENE_SLOT_SITE.rva;
        VSC_CTOR = physics::proposed::function::SCENE_CREATE.rva;
        VSC_ANCHOR = physics::proposed::function::SCENE_ANCHOR.rva;
        VSC_STEP = physics_scene::function::STEP.rva;
        VSC_FPC_OWNER = movement_controller::OWNER;
        VSC_FPC_MADE = first_person_controller::proposed::CHARACTER_MADE;
        VSC_FPC_CHARACTER = first_person_controller::proposed::CHARACTER;
        VSC_CV_SYSTEM = character_virtual::SYSTEM;
        VSC_CV_INNER = character_virtual::INNER_BODY_ID;
        VSC_SCENE_SYSTEM = physics_scene::proposed::SYSTEM;
    }
    layouts {
        type vsc_entry_t = Entry { scene: scene, sector: sector, point: point, released: released, left: left,
            view: view };
        type vsc_name_t = SceneName { text: text, size: size, capacity: capacity };
        type vsc_ask = Ask { tick: tick, zone: zone, sector: sector, own: own, scope: scope, home: home, frames: frames, native: native, cue: cue, rva: rva };
    }
}

/// An address as C's `void *`.
fn opaque(address: Address) -> Opaque {
    Opaque::of_value(address.value())
}

/// The caller's text buffer; C writes its first byte even for a zero capacity, so NULL faults here as there.
fn text_out<'a>(out: *mut c_char, capacity: usize) -> &'a mut [u8] {
    assert!(!out.is_null(), "vsc_ask_text out");
    slice_mut(out.cast::<u8>(), capacity)
}

/// Our two slot-943 answers as the vtable entries hold them: (Zone's, Highway's).
pub fn answer_codes() -> (u64, u64) {
    let zone = Code::of::<Answer>(c_functions::vsc_zone_scene).address().value() as u64;
    let highway = Code::of::<Answer>(c_functions::vsc_highway_scene).address().value() as u64;
    (zone, highway)
}

/// The ask row's X4 frames (the kept C capture): how many were kept.
pub fn ask_frames(rva: &mut [u32; ASK_FRAMES]) -> u32 {
    ask_frames_into(rva.as_mut_ptr())
}

/// X4's scene constructor (or the test's) on `place` with `name` and the three sizes (C's vsc_new_scene call).
pub fn scene_create(place: Address, name: &SceneName, zero: u64, a: u32, b: u32, c: u32) -> Address {
    let create =
        STATE.create_override.get().unwrap_or_else(|| physics::proposed::function::SCENE_CREATE.as_c_fn());
    let name = Opaque::of_value(core::ptr::from_ref(name) as usize);
    Address::new(create(opaque(place), name, zero, a, b, c).value())
}

/// The scene anchor function: the test's or X4's.
fn anchor_function() -> SceneAnchor {
    STATE.anchor_override.get().unwrap_or_else(|| physics::proposed::function::SCENE_ANCHOR.as_c_fn())
}

/// X4's anchor call with our own zone word (C's `void *held = zone; native(scene, &held, rebase)`).
pub fn scene_anchor(scene: Address, held: &mut Address, rebase: u8) {
    let mut word = opaque(*held);
    anchor_function()(opaque(scene), &mut word, rebase);
    *held = Address::new(word.value());
}

/// X4's anchor call passed through with X4's own zone word (C's `native(scene, zone, rebase)`).
pub fn scene_anchor_through(scene: Address, zone: Option<Word<Address>>, rebase: u8) {
    let word = zone.map_or(core::ptr::null_mut(), |word| word.as_ptr().cast::<Opaque>());
    anchor_function()(opaque(scene), word, rebase);
}

/// X4's step of one scene (or the test's).
pub fn scene_step(scene: Address, time: f64) {
    let step = STATE.step_override.get().unwrap_or_else(|| physics_scene::function::STEP.as_c_fn());
    step(opaque(scene), time);
}

/// X4's own Zone answer for `zone` (or the test's).
pub fn zone_scene_native(zone: Address) -> Address {
    let native =
        STATE.zone_override.get().unwrap_or_else(|| zone::proposed::function::GET_PHYSICS_SCENE.as_c_fn());
    Address::new(native(opaque(zone)).value())
}

/// X4's own Highway answer for `zone` (or the test's).
pub fn highway_scene_native(zone: Address) -> Address {
    let native = STATE
        .highway_override
        .get()
        .unwrap_or_else(|| highway::proposed::function::GET_PHYSICS_SCENE.as_c_fn());
    Address::new(native(opaque(zone)).value())
}

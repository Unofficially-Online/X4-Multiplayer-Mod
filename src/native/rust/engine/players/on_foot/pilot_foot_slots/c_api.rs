//! What the C unit sees of foot slots while C code still reads it (tools/dev/rust_shell.py), the module's calls into
//! X4 through its state's function tables (C tests fill them with fakes), and its neighbours' C.
use core::ptr;

use x4::c::*;
use x4::data;
use x4::{Address, CText, Row};

use super::state::STATE;
use super::types::{
    CHAIR_DOMAIN, ChairSlot, FootSlot, LAST_SLOT, Pose, RECEIPT_DOMAIN, SEAT_ABOARD, SEAT_CLICK, SEAT_TOLD,
    TOLD_ABOARD, TextView,
};
use super::{
    bank_apply, chair_apply, docks_resolve, fail_async, lua_export, pass_apply, pins_verify, posts_apply,
    questions_resolve, receipt_compute, reseat_apply, seats_find, ships_resolve, sit_apply, slots_arm,
    stand_apply, status_write, update_apply,
};

/// A test's answer in place of the ship's docked question (pfslot_ship_docked_test).
pub type ShipDockedTestFn = extern "C" fn(*const u8) -> c_int;
/// A test's dock in place of X4's dock answer (pfslot_dock_test).
pub type DockTestFn = extern "C" fn(*mut u8) -> *mut u8;
/// A test's answer whether one faction owns both ships (pfslot_owner_test).
pub type OwnerTestFn = extern "C" fn(*mut u8, *mut u8) -> c_int;
/// IsClass as the module calls it through a vtable entry: (object, class id) -> byte.
type ClassTestFn = extern "C" fn(*mut void, c_int) -> u8;
/// A movement controller's next controller in its chain: (controller) -> next.
type NextControllerFn = extern "C" fn(*mut void) -> *mut u8;
/// A ship's take or release of its controls: (ship).
type ShipCallFn = extern "C" fn(*mut void);
/// X4's dock answer of a ship: (ship, &dock) -> anything.
type DockedFn = extern "C" fn(*mut void, *mut *mut void) -> *mut void;

/// The action kind of a stock record's event (pilot_stock's PSTK_ACTION; the Rust name differs, FAQ S30).
pub const ACTION_KIND: c_uint = 0;
/// The pin rva of X4's control-position-to-connection-type function (a leaf without .pdata: pinned, not a function).
const CONNECTION_TYPE: u32 = data::control_position::proposed::pin::CONNECTION_TYPE.rva;
/// The IsClass slot's byte offset X4's sit-down asks a chair target (PCHAIR_TARGET_SLOT).
const TARGET_SLOT_OFFSET: usize = data::component::slot::IS_CLASS.offset();
/// The bank's size in bytes as C names it (PFOOT_BANK_SIZE).
const BANK_SIZE: u32 = data::walking_bank::proposed::SIZE;
/// The receipt's start under C's name for the constants' compare (PFSLOT_DOMAIN).
const RECEIPT_START: u64 = RECEIPT_DOMAIN;
/// The chair digest's start under C's name for the constants' compare (PCHAIR_DOMAIN).
const CHAIR_START: u64 = CHAIR_DOMAIN;

/// C's pfslot_fns: X4's functions the module calls, as C declares them (filled at arming from the image; C tests
/// fill fakes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// May the player stand up (0x716d80).
    pub may_stand: Option<extern "C" fn(*mut void) -> u8>,
    /// The player's FirstPersonController unless the singleton has one (0x70eee0).
    pub make_fpc: Option<extern "C" fn(*mut void)>,
    /// The FPC's walking update (0xd7f8d0).
    pub update: Option<extern "C" fn(*mut void)>,
    /// The FPC's pose at a time (0xd81ec0; its first update when not ready).
    pub pose: Option<extern "C" fn(*mut void, *mut f32, f64, u8)>,
    /// X4's direct stand-up placement (0x717c30).
    pub place: Option<extern "C" fn(*mut void, *mut void, u8)>,
    /// Control position -> connection type (0x8d3f60).
    pub conn_type: Option<extern "C" fn(c_int) -> c_int>,
    /// The ship's stand-up connection (0x455f90).
    pub ship_conn: Option<extern "C" fn(*mut void, *mut void, c_int) -> u8>,
    /// The room's stand-up connection (0x771430).
    pub dock_conn: Option<extern "C" fn(*mut void, *mut void, c_int) -> u8>,
    /// X4's placement at a tagged connection (0x7176f0).
    pub place_tagged: Option<extern "C" fn(*mut void, *mut void, *mut void, u8)>,
    /// The ship's connection record (0x455f20).
    pub ship_record: Option<extern "C" fn(*mut void, c_int) -> *mut void>,
    /// The room's connection record (0x7713c0).
    pub dock_record: Option<extern "C" fn(*mut void, c_int) -> *mut void>,
    /// A tag in a record's tags (0xcb170).
    pub tag_has: Option<extern "C" fn(*mut void, *const c_int) -> u8>,
    /// The seat's UI anchor pose (0x75d110), optional (the seed).
    pub seat_pose: Option<extern "C" fn(*mut void, *mut f32, *mut void, *const c_int) -> u8>,
}

impl Functions {
    /// No functions (before arming).
    pub const NONE: Self = Self {
        may_stand: None,
        make_fpc: None,
        update: None,
        pose: None,
        place: None,
        conn_type: None,
        ship_conn: None,
        dock_conn: None,
        place_tagged: None,
        ship_record: None,
        dock_record: None,
        tag_has: None,
        seat_pose: None,
    };

    /// The running image's functions (pfslot_use_image).
    pub fn from_image() -> Self {
        Self {
            may_stand: Some(data::player::proposed::function::MAY_STAND_UP.as_c_fn()),
            make_fpc: Some(data::player::proposed::function::MAKE_FPC_70EEE0.as_c_fn()),
            update: Some(data::first_person_controller::proposed::function::UPDATE.as_c_fn()),
            pose: Some(
                data::first_person_controller::function::POSE_AT_TIME_ON_CAMERA_BASE_OR_WALKING_WITH_BOB_AND_FLOOR
                    .as_c_fn(),
            ),
            place: Some(data::player::proposed::function::PLACE_AT_CONNECTION_717C30.as_c_fn()),
            conn_type: Address::new(x4::image::p(CONNECTION_TYPE) as usize).as_c_fn(),
            ship_conn: Some(data::ship::proposed::function::STAND_UP_CONNECTION.as_c_fn()),
            dock_conn: Some(data::room::proposed::function::WALKABLE_STAND_UP_CONNECTION.as_c_fn()),
            place_tagged: Some(data::player::proposed::function::PLACE_AT_TAGGED_CONNECTION.as_c_fn()),
            ship_record: Some(data::ship::proposed::function::CONNECTION_RECORD.as_c_fn()),
            dock_record: Some(data::room::proposed::function::WALKABLE_CONNECTION_RECORD.as_c_fn()),
            tag_has: Some(data::tags::proposed::function::HAS_CB170.as_c_fn()),
            seat_pose: Some(data::component::proposed::function::SEAT_UI_ANCHOR_75D110.as_c_fn()),
        }
    }

    /// Every function arming needs is there (pfslot_arm_using's check, in C's order; the seat pose is optional).
    pub fn complete(&self) -> bool {
        self.may_stand.is_some()
            && self.make_fpc.is_some()
            && self.update.is_some()
            && self.pose.is_some()
            && self.place.is_some()
            && self.conn_type.is_some()
            && self.ship_conn.is_some()
            && self.dock_conn.is_some()
            && self.place_tagged.is_some()
            && self.ship_record.is_some()
            && self.dock_record.is_some()
            && self.tag_has.is_some()
    }
}

/// C's pchair_fns: X4's functions the pilot chair calls (filled at its arming; C tests fill fakes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ChairFunctions {
    /// SMem::Allocate(size, -, -, -, alignment).
    pub allocate: Option<extern "C" fn(usize, usize, usize, usize, c_uint) -> *mut void>,
    /// TriggerAnimationEvent's constructor (event, trigger, name, instant, instant).
    pub event: Option<extern "C" fn(*mut void, c_int, *mut void, u8, u8) -> *mut void>,
    /// EventSource::PostEvent(source, event, time, immediate).
    pub post: Option<extern "C" fn(*mut void, *mut void, f64, u8)>,
    /// A macro's character properties.
    pub character: Option<extern "C" fn(*mut void) -> *mut u8>,
    /// A trigger's id by its name {text, length}; 0 none.
    pub trigger_id: Option<extern "C" fn(usize, *const void) -> c_int>,
}

impl ChairFunctions {
    /// No functions (before arming).
    pub const NONE: Self =
        Self { allocate: None, event: None, post: None, character: None, trigger_id: None };

    /// The running image's functions (pchair_use_image).
    pub fn from_image() -> Self {
        Self {
            allocate: Some(data::memory::function::ALLOCATE.as_c_fn()),
            event: Some(data::trigger_animation_event::proposed::function::CONSTRUCT.as_c_fn()),
            post: Some(data::event_source::function::POST_EVENT.as_c_fn()),
            character: Some(data::character::proposed::function::PROPERTIES.as_c_fn()),
            trigger_id: Some(data::animation::proposed::function::TRIGGER_ID_3148D0.as_c_fn()),
        }
    }

    /// Every function is there (pchair_arm_using's check, in C's order).
    pub fn complete(&self) -> bool {
        self.allocate.is_some()
            && self.event.is_some()
            && self.post.is_some()
            && self.character.is_some()
            && self.trigger_id.is_some()
    }
}

// ---- X4's functions through the tables (called unchecked, as C calls them) ----

/// The pfslot_fn table now.
fn functions() -> Functions {
    STATE.functions.get()
}

/// The pchair_fn table now.
fn chair_functions() -> ChairFunctions {
    STATE.chair_functions.get()
}

/// X4's answer whether the player may stand up (pfslot_fn.may_stand).
pub fn may_stand(player_object: Address) -> u8 {
    functions().may_stand.expect("pfslot_fn.may_stand")(player_object.as_c().cast())
}

/// X4 makes the player's FirstPersonController (pfslot_fn.make_fpc).
pub fn make_fpc(player_object: Address) {
    functions().make_fpc.expect("pfslot_fn.make_fpc")(player_object.as_c().cast());
}

/// X4's walking update of an FPC (pfslot_fn.update).
pub fn update(fpc: Address) {
    functions().update.expect("pfslot_fn.update")(fpc.as_c().cast());
}

/// X4's pose of an FPC at `now` into `pose` (pfslot_fn.pose).
pub fn pose_at(fpc: Address, pose: &mut Pose, now: f64, first: u8) {
    functions().pose.expect("pfslot_fn.pose")(fpc.as_c().cast(), pose.floats.as_mut_ptr(), now, first);
}

/// X4's direct placement of the player at `target` (pfslot_fn.place).
pub fn place(player_object: Address, target: Address, flag: u8) {
    functions().place.expect("pfslot_fn.place")(player_object.as_c().cast(), target.as_c().cast(), flag);
}

/// X4's connection type of a control position (pfslot_fn.conn_type).
pub fn connection_type(position: c_int) -> c_int {
    functions().conn_type.expect("pfslot_fn.conn_type")(position)
}

/// X4's stand-up connection of a ship into `out` (pfslot_fn.ship_conn).
pub fn ship_connection(ship: Address, out: &mut [Address; 2], kind: c_int) -> u8 {
    functions().ship_conn.expect("pfslot_fn.ship_conn")(ship.as_c().cast(), out.as_mut_ptr().cast(), kind)
}

/// X4's stand-up connection of a room into `out` (pfslot_fn.dock_conn).
pub fn dock_connection(dock: Address, out: &mut [Address; 2], kind: c_int) -> u8 {
    functions().dock_conn.expect("pfslot_fn.dock_conn")(dock.as_c().cast(), out.as_mut_ptr().cast(), kind)
}

/// X4's placement at a tagged connection (pfslot_fn.place_tagged).
pub fn place_tagged(player_object: Address, target: Address, name: Address, flag: u8) {
    let place_tagged = functions().place_tagged.expect("pfslot_fn.place_tagged");
    place_tagged(player_object.as_c().cast(), target.as_c().cast(), name.as_c().cast(), flag);
}

/// X4's connection record of a ship (pfslot_fn.ship_record).
pub fn ship_record(ship: Address, kind: c_int) -> Address {
    Address::new(functions().ship_record.expect("pfslot_fn.ship_record")(ship.as_c().cast(), kind) as usize)
}

/// X4's connection record of a room (pfslot_fn.dock_record).
pub fn dock_record(dock: Address, kind: c_int) -> Address {
    Address::new(functions().dock_record.expect("pfslot_fn.dock_record")(dock.as_c().cast(), kind) as usize)
}

/// X4's answer whether `tags` hold `tag` (pfslot_fn.tag_has).
pub fn tag_has(tags: Address, tag: &c_int) -> u8 {
    functions().tag_has.expect("pfslot_fn.tag_has")(tags.as_c().cast(), ptr::from_ref(tag))
}

/// The seat pose function is there (the seed's check).
pub fn has_seat_pose() -> bool {
    functions().seat_pose.is_some()
}

/// X4's UI anchor pose of a seat into `base` (pfslot_fn.seat_pose).
pub fn seat_pose(target: Address, base: &mut Pose, relative: Address, position: &c_int) -> u8 {
    let seat_pose = functions().seat_pose.expect("pfslot_fn.seat_pose");
    seat_pose(target.as_c().cast(), base.floats.as_mut_ptr(), relative.as_c().cast(), ptr::from_ref(position))
}

/// X4's allocation of `size` bytes at `alignment` (pchair_fn.allocate).
pub fn allocate(size: usize, alignment: c_uint) -> Address {
    Address::new(chair_functions().allocate.expect("pchair_fn.allocate")(size, 0, 0, 0, alignment) as usize)
}

/// X4's TriggerAnimationEvent constructor at `event` (pchair_fn.event).
pub fn event_construct(event: Address, trigger: c_int, name: Address, instant: u8, again: u8) {
    let construct = chair_functions().event.expect("pchair_fn.event");
    construct(event.as_c().cast(), trigger, name.as_c().cast(), instant, again);
}

/// X4's PostEvent of `event` to `source` at `time` (pchair_fn.post).
pub fn post_event(source: Address, event: Address, time: f64, immediate: u8) {
    chair_functions().post.expect("pchair_fn.post")(
        source.as_c().cast(),
        event.as_c().cast(),
        time,
        immediate,
    );
}

/// X4's character properties of a macro (pchair_fn.character).
pub fn character_properties(macro_object: Address) -> Address {
    Address::new(
        chair_functions().character.expect("pchair_fn.character")(macro_object.as_c().cast()) as usize
    )
}

/// X4's trigger id of a name (pchair_fn.trigger_id).
pub fn trigger_id(length: usize, view: &TextView) -> c_int {
    chair_functions().trigger_id.expect("pchair_fn.trigger_id")(length, ptr::from_ref(view).cast())
}

// ---- X4's functions through vtables and addresses ----

/// The class test through `vtable`'s entry at byte `slot_offset`, its byte answer nonzero (a plain load of the
/// entry and the call, as C makes them).
pub fn class_test(vtable: Address, slot_offset: usize, object: Address, class: c_int) -> bool {
    let entry = vtable.offset(slot_offset).load_plain::<Address>();
    let call = entry.as_c_fn::<ClassTestFn>().expect("IsClass vtable entry");
    call(object.as_c().cast(), class) != 0
}

/// A movement controller's next controller through its vtable (a plain load of the entry, then the call).
pub fn controller_next(vtable: Address, controller: Address) -> Address {
    let slot = data::movement_controller::slot::NEXT.offset();
    let entry = vtable.offset(slot).load_plain::<Address>();
    let call = entry.as_c_fn::<NextControllerFn>().expect("movement controller next");
    Address::new(call(controller.as_c().cast()) as usize)
}

/// A ship's take or release at that function's address (read from its vtable), called on the ship.
pub fn call_with_ship(function: Address, ship: Address) {
    let call = function.as_c_fn::<ShipCallFn>().expect("ship take or release");
    call(ship.as_c().cast());
}

/// X4's dock answer of a ship into `dock` (pilot_death's PVEHK_DOCKED at pilot_native's base).
pub fn docked_answer(ship: Address, dock: &mut Address) {
    let call = docked_entry().as_c_fn::<DockedFn>().expect("PVEHK_DOCKED");
    call(ship.as_c().cast(), ptr::from_mut(dock).cast());
}

// ---- Tests' stand-ins ----

/// The test's docked answer (the caller checked it is set).
pub fn ship_docked_test(ship: Address) -> c_int {
    STATE.ship_docked_test.get().expect("pfslot_ship_docked_test")(ship.as_c().cast_const())
}

/// The test's dock (the caller checked it is set).
pub fn dock_test(ship: Address) -> Address {
    Address::new(STATE.dock_test.get().expect("pfslot_dock_test")(ship.as_c()) as usize)
}

/// The test's owner answer (the caller checked it is set).
pub fn owner_test(ship: Address, seat_ship: Address) -> c_int {
    STATE.owner_test.get().expect("pfslot_owner_test")(ship.as_c(), seat_ship.as_c())
}

/// region_camera's rc_read_original over a copy of image bytes: its patches undone in `copy` (1 when done).
pub fn region_camera_original(rva: u32, copy: &mut [u8]) -> c_int {
    rc_read_original_c(rva, copy.as_mut_ptr(), copy.len() as c_uint)
}

// ---- C shapes of the exports ----

/// pfslot_seat_lookup's body over the slot's player and the caller's out pair (c_kept.h passes `s->player`).
fn seat_lookup_c(player_object: *mut u8, out: *mut *mut void) -> *mut u8 {
    let out: &mut [Address] = x4::ffi::slice_mut(out.cast::<Address>(), 2);
    let out: &mut [Address; 2] = out.try_into().expect("pfslot_seat_lookup out");
    seats_find::seat_lookup(Address::new(player_object as usize), out).as_c()
}

/// pfslot_seat_lookup_at's body over canonical `(parent, position)`, out pair, and optional ship_out.
fn seat_lookup_at_c(
    parent: *mut u8,
    position: c_int,
    out: *mut *mut void,
    ship_out: *mut *mut void,
) -> *mut u8 {
    let out: &mut [Address] = x4::ffi::slice_mut(out.cast::<Address>(), 2);
    let out: &mut [Address; 2] = out.try_into().expect("pfslot_seat_lookup_at out");
    let mut ship = Address::NULL;
    let record = seats_find::seat_lookup_at(
        Address::new(parent as usize),
        position,
        out,
        if ship_out.is_null() { None } else { Some(&mut ship) },
    );
    if !ship_out.is_null() {
        x4::ffi::put(ship_out, ship.as_c().cast::<void>());
    }
    record.as_c()
}

/// pfslot_stand's C shape: `*placed` written on success when the caller passes one.
fn stand_c(k: c_uint, now: f64, place: c_int, placed: *mut c_int) -> c_int {
    let mut answer = super::placement_apply::Placed::Nowhere;
    let ok = stand_apply::stand(k, now, place != 0, &mut answer);
    if ok && !placed.is_null() {
        x4::ffi::put(placed, answer as c_int);
    }
    flag(ok)
}

/// pfslot_sit_term's C shape: the term's text, NULL none.
fn sit_term_c(k: c_uint, ship: *mut u8) -> CText {
    match ships_resolve::sit_term(k, Address::new(ship as usize)) {
        Some(term) => CText::of(term),
        None => CText::NULL,
    }
}

/// phelm_status over the row's room (pilot_helm's part of the status).
pub fn helm_status(room: &mut [u8]) -> c_int {
    phelm_status(room.as_mut_ptr().cast::<c_char>(), room.len())
}

/// pfslot_frame_text's C shape: one snprintf per slot.
fn frame_text_c(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    receipt_compute::frame_text(&mut row, capacity)
}

/// A pointer argument as an Address.
fn at(pointer: *const u8) -> Address {
    Address::new(pointer as usize)
}

x4::c_api! {
    module "players/on_foot/pilot_foot_slots" prefix x4pfslot;
    state {
        pfslot_fn: Functions = STATE.functions;
        pfslots: [FootSlot; 9] = STATE.slots;
        pfslot_failed: c_int = STATE.failed;
        pfslot_pins_checked: c_int = STATE.pins_checked;
        pfslot_hook_installed: c_int = STATE.hook_installed;
        pfslot_site_patched: [u8; 5] = STATE.site_patched;
        pfslot_update_tick: u64 = STATE.update_tick;
        pfslot_stage: CText = STATE.stage;
        pfslot_hook_calls: Volatile<i64> = STATE.hook_calls;
        pfslot_late: Volatile<i64> = STATE.late;
        pfslot_getups_claimed: Volatile<i64> = STATE.getups_claimed;
        pfslot_dying_skips: Volatile<i64> = STATE.dying_skips;
        pfslot_early: Volatile<i64> = STATE.early;
        pfslot_giveback_drops: Volatile<i64> = STATE.giveback_drops;
        pfslot_dock_takes: Volatile<i64> = STATE.dock_takes;
        pfslot_dock_sits: Volatile<i64> = STATE.dock_sits;
        pfslot_dock_getups: Volatile<i64> = STATE.dock_getups;
        pfslot_dock_inside: Volatile<i64> = STATE.dock_inside;
        pfslot_ship_docked_test: Option<extern "C" fn(*const u8) -> c_int> = STATE.ship_docked_test;
        pfslot_dock_test: Option<extern "C" fn(*mut u8) -> *mut u8> = STATE.dock_test;
        pfslot_dock_leftovers: Volatile<i64> = STATE.dock_leftovers;
        pfslot_pilot_position_test: c_int = STATE.pilot_position_test;
        pfslot_owner_test: Option<extern "C" fn(*mut u8, *mut u8) -> c_int> = STATE.owner_test;
        pfslot_reseats: Volatile<i64> = STATE.reseats;
        pfslot_foreign: Volatile<i64> = STATE.foreign;
        pfslot_carrier_seats: Volatile<i64> = STATE.carrier_seats;
        pfslot_post_sits: Volatile<i64> = STATE.post_sits;
        pfslot_post_getups: Volatile<i64> = STATE.post_getups;
        pfslot_aboard_sits: Volatile<i64> = STATE.aboard_sits;
        pfslot_seeded: Volatile<i64> = STATE.seeded;
        pfslot_unseeded: Volatile<i64> = STATE.unseeded;
        pfslot_seed_on: c_int = STATE.seed_on;
        pfslot_settled: Volatile<i64> = STATE.settled;
        pfslot_settle_on: c_int = STATE.settle_on;
        pfslot_walk_keys: Volatile<i64> = STATE.walk_keys;
        pfslot_seat_clicks: Volatile<i64> = STATE.seat_clicks;
        pchair_fn: ChairFunctions = STATE.chair_functions;
        pchairs: [ChairSlot; 9] = STATE.chairs;
        pchair_armed: c_int = STATE.chair_armed;
        pchair_pins_checked: c_int = STATE.chair_pins_checked;
        pchair_hold: c_int = STATE.chair_hold;
        pchair_digest: u64 = STATE.chair_digest;
        pchair_stage: CText = STATE.chair_stage;
        pchair_why: CText = STATE.chair_why;
    }
    functions {
        fn pfslot_pins() -> c_int = flag(pins_verify::slot_pins());
        fn pchair_pins() -> c_int = flag(pins_verify::chair_pins());
        fn pfslot_async(why: CText) = fail_async(why);
        fn pfslot_bank_exchange(k: c_uint) = bank_apply::exchange(k);
        fn pfslot_bank_hash_live() -> u64 = receipt_compute::bank_hash_live();
        fn pfslot_fpc_of(player: Address) -> Address = seats_find::fpc_of(player);
        fn pfslot_ancestor(component: Address, cls: c_int) -> Address =
            seats_find::ancestor(component, cls).unwrap_or(Address::NULL);
        fn pfslot_is(component: *mut void, cls: c_int, slot: c_uint) -> c_int = flag(seats_find::is_of(Address::new(component as usize), cls, slot as usize / 8 * 8));
        fn pfslot_seat_lookup_player(player: *mut u8, out: *mut *mut void) -> *mut u8 = seat_lookup_c(player, out);
        fn pfslot_seat_lookup_at(parent: *mut u8, position: c_int, out: *mut *mut void, ship_out: *mut *mut void) -> *mut u8 = seat_lookup_at_c(parent, position, out, ship_out);
        fn pfslot_chair(k: c_uint, instant: u8) -> c_int = flag(chair_apply::post(k, instant));
        fn pfslot_chair_seat(k: c_uint) = chair_apply::seat(k);
        fn pfslot_chair_stands(player: *mut u8) -> u64 = chair_apply::stands(at(player)).unwrap_or(0);
        fn pfslot_chair_kind(config: *mut u8) -> c_int = chair_apply::kind(at(config)).unwrap_or(0);
        fn pfslot_chair_turns(on: *mut u8, name: *mut u8, kind: c_int, is_active: c_int) -> c_int = flag(chair_apply::turns(at(on), at(name), kind, is_active != 0));
        fn pfslot_ship_inside(ship: *const u8) -> c_int = flag(docks_resolve::ship_inside(at(ship)));
        fn pfslot_ship_docked(ship: *mut u8) -> c_int = docks_resolve::ship_docked(at(ship));
        fn pfslot_seat_docked(ship: *mut u8) -> c_int = docks_resolve::seat_docked(at(ship));
        fn pfslot_ship_of(c: *mut u8) -> *mut u8 = ships_resolve::ship_of(at(c)).as_c();
        fn pfslot_ship_aboard(k: c_uint) -> *mut u8 = ships_resolve::ship_aboard(k).as_c();
        fn pfslot_carrier(k: c_uint) -> *mut u8 = ships_resolve::carrier(k).as_c();
        fn pfslot_ship_at(k: c_uint, probe: c_int) -> *mut u8 = ships_resolve::ship_at(k, probe != 0).as_c();
        fn pfslot_ship_here(k: c_uint) -> *mut u8 = ships_resolve::ship_here(k).as_c();
        fn pfslot_at_controls(j: c_uint, ship: *mut u8) -> c_int = flag(ships_resolve::at_controls(j, at(ship)));
        fn pfslot_p1_place() -> *mut u8 = ships_resolve::p1_place().as_c();
        fn pfslot_sit_term(k: c_uint, ship: *mut u8) -> CText = sit_term_c(k, ship);
        fn pfslot_may_sit(k: c_uint, ship: *mut u8) -> c_int = flag(ships_resolve::may_sit(k, at(ship)));
        fn pfslot_reseat(k: c_uint) -> c_int = flag(reseat_apply::reseat(k));
        fn pfslot_may_post(k: c_uint, ship: *mut u8) -> c_int = ships_resolve::may_post(k, at(ship));
        fn pfslot_sit_post_aboard(k: c_uint, position: c_int, ship: *mut u8) -> c_int = flag(posts_apply::sit_post_aboard(k, position, at(ship)));
        fn pfslot_sit_down(k: c_uint) -> c_int = flag(sit_apply::sit_down_at(k, 0, 0));
        fn pfslot_sit_down_at(k: c_uint, position: c_int, told: c_int) -> c_int = flag(sit_apply::sit_down_at(k, position, told));
        fn pfslot_undocked() -> c_int = flag(sit_apply::undocked());
        fn pfslot_seed_arm() -> c_int = flag(slots_arm::seed_arm());
        fn pfslot_seed_player(player: *mut u8, seat_at: *mut u8, fpc: *mut u8) = stand_apply::seed(at(player), at(seat_at), at(fpc));
        fn pfslot_settle_arm() -> c_int = flag(slots_arm::settle_arm());
        fn pfslot_settle(fpc: *mut u8) = stand_apply::settle(at(fpc));
        fn pfslot_stand(k: c_uint, now: f64, place: c_int, placed: *mut c_int) -> c_int = stand_c(k, now, place, placed);
        fn pfslot_get_up(k: c_uint, now: f64, value: u32) -> c_int = flag(stand_apply::get_up(k, now, value));
        fn pfslot_lose(k: c_uint) = stand_apply::lose(k);
        #[hook] fn pfslot_update(fpc: *mut void) = update_apply::update(Address::new(fpc as usize));
        fn pfslot_any_walking() -> c_int = flag(questions_resolve::any_walking());
        fn pfslot_canon_seated() -> c_int = flag(questions_resolve::canon_seated());
        fn pfslot_own_walking() -> c_int = flag(questions_resolve::own_walking());
        fn pfslot_claim_ok(k: c_uint) -> c_int = flag(questions_resolve::claim_ok(k));
        fn pfslot_getup_due(tick: u64) -> c_int = flag(questions_resolve::getup_due(tick));
        fn pfslot_walking_fpc(k: c_uint) -> *mut u8 = questions_resolve::walking_fpc(k).as_c();
        fn pfslot_check(k: c_uint) -> c_int = flag(pass_apply::check(k));
        fn pfslot_pass(tick: u64) -> c_int = flag(pass_apply::pass(tick));
        fn pfslot_frame() = receipt_compute::frame();
        fn pfslot_frame_text(out: *mut c_char, capacity: usize) -> c_int = frame_text_c(out, capacity);
        fn pfslot_restore() = pass_apply::restore();
        fn pfslot_arm_using() -> c_int = flag(slots_arm::arm_using());
        fn pchair_arm_using() -> c_int = flag(slots_arm::chair_arm_using());
        fn pfslot_status(out: *mut c_char, capacity: usize) -> c_int = status_write::status(&mut Row::continue_c(out, capacity));
        fn pchair_status(out: *mut c_char, capacity: usize) -> c_int = status_write::chair_status(&mut Row::continue_c(out, capacity));
    }
    lua {
        lua_pilot_foot_slots = lua_export::pilot_foot_slots;
        lua_pilot_chair = lua_export::pilot_chair;
        lua_pilot_foot_seed = lua_export::pilot_foot_seed;
        lua_pilot_foot_settle = lua_export::pilot_foot_settle;
        lua_pilot_foot_floor = lua_export::pilot_foot_floor;
        lua_pilot_foot_walking = lua_export::pilot_foot_walking;
    }
    imports {
        fn image_base() -> Address = "pnat_base";
        fn armed() -> c_int = "pfslot_armed";
        fn set_armed(on: c_int) = "(void)(pfslot_armed = on)";
        fn why() -> CText = "pfslot_why";
        fn set_why(why: CText) = "(void)(pfslot_why = why)";
        fn leave_named(why: CText) -> CText = "pslot_leave_named(why)";
        fn async_fail(why: CText) = "pnat_async_fail(why)";
        fn set_foot_failed() = "(void)(pfoot_failed = 1)";
        fn set_foot_why(why: CText) = "(void)(pfoot_why = why)";
        fn foot_armed() -> c_int = "pfoot_armed";
        fn foot_walking() -> c_int = "pfoot_state == PFOOT_WALKING";
        fn foot_stands() -> c_int = "pfoot_stands()";
        fn foot_ship_docks(ship: Address) -> c_int = "pfoot_ship_docks(ship)";
        fn foot_ship_undocks(ship: Address) -> c_int = "pfoot_ship_undocks(ship)";
        fn chair_failed() -> c_int = "pchair_failed";
        fn chair_clock() -> Address = "(unsigned char *)pchair_clock()";
        fn set_chair_failed(on: c_int) = "(void)(pchair_failed = on)";
        fn arm_refuse(why: CText) -> c_int = "pstk_arm_refuse(why)";
        fn arm_why() -> CText = "pstk_arm_why";
        fn arm_why_pins(rva: c_uint) = "(void)snprintf(pstk_arm_why, sizeof(pstk_arm_why), \"pins_foot_slots:%x\", rva)";
        fn arm_why_chair_pins(rva: c_uint) = "(void)snprintf(pstk_arm_why, sizeof(pstk_arm_why), \"pins_chair:%x\", rva)";
        fn pin_failed_rva() -> c_uint = "pin_failed_rva";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn fpc_view_hash(rva: c_uint, size: c_uint, sha: CText) -> c_int = "fpcb_pin_hash(image, rva, size, sha)";
        fn rc_read_original_c(rva: c_uint, copy: *mut u8, size: c_uint) -> c_int = "rc_read_original(rva, copy, size)";
        fn issued() -> u64 = "stats.issued";
        fn ui_thread() -> c_uint = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
        fn time_now(out: &mut f64) -> c_int = "pnat_fn.time(out)";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn capturing() -> c_int = "pstk_capturing";
        fn frame_tick(k: c_uint) -> u64 = "pstk_slot_frames[k - 1].tick";
        fn frame_count(k: c_uint) -> c_uint = "pstk_slot_frames[k - 1].r.count";
        fn frame_event_kind(k: c_uint, i: c_uint) -> c_uint = "pstk_slot_frames[k - 1].r.events[i].kind";
        fn frame_event_id(k: c_uint, i: c_uint) -> c_uint = "pstk_slot_frames[k - 1].r.events[i].id";
        fn frame_event_value(k: c_uint, i: c_uint) -> u32 = "pstk_slot_frames[k - 1].r.events[i].value";
        fn slots_armed() -> c_int = "pslot_armed";
        fn slot_mask() -> c_uint = "pslot_mask";
        fn p1_player() -> Address = "pslot_p1";
        fn frame_thread() -> c_int = "pslot_frame_thread()";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_ship(k: c_uint) -> Address = "pslots[k].ship";
        fn slot_at(k: c_uint) -> Address = "pslot_at(&pslots[k])";
        fn slot_controller(k: c_uint) -> Address = "pslots[k].controller";
        fn set_slot_controller(k: c_uint, controller: Address) = "(void)(pslots[k].controller = controller)";
        fn slot_seated(k: c_uint) -> c_int = "pslots[k].seated";
        fn slot_walking(k: c_uint) -> c_int = "pslots[k].walking";
        fn set_slot_walking(k: c_uint, on: c_int) = "(void)(pslots[k].walking = on)";
        fn slot_docked(k: c_uint) -> c_int = "pslots[k].docked";
        fn set_slot_docked(k: c_uint, on: c_int) = "(void)(pslots[k].docked = on)";
        fn slot_dock_checked(k: c_uint) -> c_int = "pslots[k].dock_checked";
        fn set_slot_dock_checked(k: c_uint, on: c_int) = "(void)(pslots[k].dock_checked = on)";
        fn slot_at_post(k: c_uint) -> c_int = "pslots[k].at_post";
        fn set_slot_at_post(k: c_uint, position: c_int) = "(void)(pslots[k].at_post = position)";
        fn slot_aboard(k: c_uint) -> Address = "pslots[k].aboard";
        fn set_slot_aboard(k: c_uint, ship: Address) = "(void)(pslots[k].aboard = ship)";
        fn slot_vtable_copy(k: c_uint) -> Address = "(unsigned char *)&pslots[k].vt.slots[0]";
        fn slot_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn slot_leave(k: c_uint) -> c_int = "pslot_leave(k)";
        fn slot_release(k: c_uint) -> c_int = "pslot_release(k)";
        fn seat_vector(k: c_uint) = "pslot_seat_vector(&pslots[k])";
        fn clear_seat_vector(k: c_uint) =
            "(void)(pslot_vector_on && pslots[k].post < PSLOT_VEC_MAX - 1 ? (pslots[k].vector[pslots[k].post] = NULL) : NULL)";
        fn slot_set_routes(k: c_uint) = "pslot_set_routes(&pslots[k], 1)";
        fn slot_ship_dying(k: c_uint) -> c_int = "pslot_ship_dying(&pslots[k])";
        fn local_ship() -> Address = "pnat_ship";
        fn local_controller() -> Address = "pnat_controller";
        fn player_controller_class() -> c_int = "PSLOT_CONTROLLER_CLASS";
        fn ship_held(ship: Address) -> c_int = "pslot_controller_has(ship, PSLOT_CONTROLLER_CLASS, NULL)";
        fn ship_holds(ship: Address, controller: Address) -> c_int = "pslot_controller_has(ship, 0, controller)";
        fn docked_seats() -> i64 = "pslot_docked_seats";
        fn set_seat_untaken(on: c_int) = "(void)(pslot_seat_untaken = on)";
        fn take_function() -> Address = "(unsigned char *)(void *)pslot_fn.take";
        fn release_function() -> Address = "(unsigned char *)(void *)pslot_fn.release";
        fn take_entry(vtable: Address) -> Address = "(unsigned char *)((void **)(void *)vtable + PSLOT_TAKE)";
        fn release_entry(vtable: Address) -> Address = "(unsigned char *)((void **)(void *)vtable + PSLOT_RELEASE)";
        fn controller_vtable() -> Address = "X4B(pnat_base, PSLOT_VTABLE)";
        fn pilot_position_at() -> Address = "X4B(pnat_base, PSLOT_PILOT_POSITION)";
        fn take_input_at() -> Address = "X4B(pnat_base, PSLOT_TAKE_INPUT)";
        fn take_flight_flag(object: Address) -> Address = "object + PSLOT_TAKE_FLIGHT_FLAG";
        fn count_take_flag() = "(void)InterlockedIncrement64(&pslot_take_flags)";
        fn own_flight() -> u8 = "*PNAT_U8(PNAT_FLIGHT)";
        fn canonical_controller() -> Address = "(unsigned char *)pnat_fn.controller(X4B(pnat_base, PNAT_CONTROLLER_KEY))";
        fn own_release_begin() = "(void)++pslot_own_release";
        fn own_release_end() = "(void)--pslot_own_release";
        fn ship_room(ship: Address) -> Address = "ship + PSLOT_ROOM";
        fn room_class() -> c_int = "PSLOT_ROOM_CLASS";
        fn slot_count() -> c_uint = "pilot_slot_count";

        fn pilot_dead(j: c_uint) -> c_uint = "pilot_slots[j - 1].dead";
        fn pilot_start() -> u64 = "pilot_start";
        fn pilot_stop() -> u64 = "pilot_stop";
        fn suppress_lead() -> u64 = "PILOT_SUPPRESS_LEAD";
        fn start_on_foot(k: c_uint) -> c_int = "pstart[k].kind == PSTART_FOOT";
        fn death_armed() -> c_int = "pdeath_armed";
        fn seat_as(k: c_uint, runtime: u64, standing: c_int) -> c_int = "pvehk_seat_as(k, runtime, \"seat\", standing)";
        fn vehicle_changed(k: c_uint, object: u64, room: u64) = "pvehk_changed(k, object, room)";
        fn vehicle_control(k: c_uint, started: c_int) = "pvehk_control(k, started)";
        fn poll_on() -> c_int = "pvehk_poll_on";
        fn docked_entry() -> Address = "X4B(pnat_base, PVEHK_DOCKED)";
        fn docked_pin_ok() -> c_int = "hash_ok(X4B(pnat_base, PVEHK_DOCKED), PVEHK_DOCKED_SIZE, PVEHK_DOCKED_SHA)";
        fn rva_at_base(pointer: Address) -> u64 = "(unsigned long long)(X4RB(pnat_base, pointer))";
        fn body_up_id(c: Address, class: c_int) -> u64 = "pfbody_up_id(c, class)";
        fn body_release(k: c_uint) -> c_int = "pfbody_release_slot(k)";
        fn body_walk_home(k: c_uint) = "pfbody_walk_home(k, 1)";
        fn site_install() -> c_int = "pres_site_install(PFSLOT_CALL_SITE, PFSLOT_FPC_UPDATE, PFSLOT_STUB, (void *)pfslot_update, pfslot_site_patched)";
        fn site_uninstall() -> c_int = "pres_site_uninstall(PFSLOT_CALL_SITE, PFSLOT_FPC_UPDATE, pfslot_site_patched)";
        fn present_open() -> c_int = "(int)InterlockedCompareExchange(&pres_open, 0, 0)";
        fn present_parent_saved() -> Address = "pres_parent_saved";
        fn under(component: Address, ship: Address) -> c_int = "uics_under(component, ship)";
        fn trade_owner(object: Address) -> Address = "(unsigned char *)uitrade_owner(object)";
        fn slot_faction(k: c_uint) -> Address = "(unsigned char *)uitrade_slot_faction(k)";
        fn ship_given(k: c_uint, ship: Address) -> c_int = "uitrade_ship_given(k, ship)";
        fn company_named(faction: Address) -> c_int =
            "fpres_named(faction, \"player\") || fpres_pool_faction(faction)";
        fn own_companies() -> c_int = "uibuild_factions";
        fn player_faction_now() -> Address = "(unsigned char *)*uitrade_player_faction()";
        fn death_event(kind: CText, k: c_uint) = "pdeath_event(kind, k)";
        fn helm_sit(k: c_uint, told: c_int) -> c_int = "phelm_sit(k, told)";
        fn helm_stand(k: c_uint) = "phelm_stand(k)";
        fn helm_failed() -> c_int = "phelm_failed";
        fn helm_armed() -> c_int = "phelm_armed";
        fn phelm_status(out: *mut c_char, capacity: usize) -> c_int = "phelm_status(out, capacity)";
        fn rescene(fpc: Address) = "vsc_fpc_rescene(fpc)";
        fn blocks_stand(slot: c_uint) -> c_int = "cvo_blocks_stand(slot)";
    }
    constants {
        PILOT_SLOTS = LAST_SLOT;
        PSTK_ACTION = ACTION_KIND;
        PFOOT_GET_UP = data::input::proposed::ACTION_GET_UP;
        PFOOT_SEAT_CLICK = SEAT_CLICK;
        PFOOT_SEAT_TOLD = SEAT_TOLD;
        PFOOT_SEAT_ABOARD = SEAT_ABOARD;
        PFOOT_TOLD_ABOARD = TOLD_ABOARD;
        PFOOT_BANK = data::walking_bank::global::INSTANCE.rva;
        PFOOT_BANK_SIZE = BANK_SIZE;
        PFOOT_COUNTER = data::walking_bank::global::SEAT_COUNT.rva;
        PFOOT_FP_REQUESTED = data::walking_bank::global::CONTEXTS_REQUESTED.rva;
        PFOOT_ACTIVE = data::walking_bank::global::FIRST_PERSON.rva;
        PFOOT_PLAYER_FLAG = data::player::proposed::FIRST_PERSON_CONTROLS;
        PFBODY_LIFECYCLE = data::component::LIFECYCLE;
        PFSLOT_MAY_STAND = data::player::proposed::function::MAY_STAND_UP.rva;
        PFSLOT_FPC_MAKE = data::player::proposed::function::MAKE_FPC_70EEE0.rva;
        PFSLOT_FPC_UPDATE = data::first_person_controller::proposed::function::UPDATE.rva;
        PFSLOT_FPC_POSE = data::first_person_controller::function::POSE_AT_TIME_ON_CAMERA_BASE_OR_WALKING_WITH_BOB_AND_FLOOR.rva;
        PFSLOT_PLACE = data::player::proposed::function::PLACE_AT_CONNECTION_717C30.rva;
        PFSLOT_CONN_TYPE = CONNECTION_TYPE;
        PFSLOT_SHIP_CONN = data::ship::proposed::function::STAND_UP_CONNECTION.rva;
        PFSLOT_DOCK_CONN = data::room::proposed::function::WALKABLE_STAND_UP_CONNECTION.rva;
        PFSLOT_PLACE_TAGGED = data::player::proposed::function::PLACE_AT_TAGGED_CONNECTION.rva;
        PFSLOT_SHIP_RECORD = data::ship::proposed::function::CONNECTION_RECORD.rva;
        PFSLOT_DOCK_RECORD = data::room::proposed::function::WALKABLE_CONNECTION_RECORD.rva;
        PFSLOT_TAG_HAS = data::tags::proposed::function::HAS_CB170.rva;
        PFSLOT_GETUP_TAG = data::tags::global::TAG_GET_UP.rva;
        PFSLOT_RECORD_TAGS = data::connection_record::proposed::TAGS;
        PFSLOT_RECORD_NAME = data::connection_record::proposed::NAME;
        PFSLOT_CALL_SITE = data::universe::proposed::site::FRAME_UPDATE_FPC_CALL_9FE604.rva;
        PFSLOT_POSITION_NONE = data::player::global::CONTROL_POSITION_NONE.rva;
        PFSLOT_CONVERSATION = data::conversation_manager::global::INSTANCE.rva;
        PFSLOT_POSITION = data::player::CONTROL_POSITION;
        PFSLOT_FPC_READY = data::first_person_controller::READY;
        PFSLOT_FPC_SEAT = data::first_person_controller::SEATED;
        PFSLOT_FPC_CLASS = data::first_person_controller::proposed::CLASS_FIRST_PERSON_CONTROLLER;
        PFSLOT_SHIP_CLASS = data::component::proposed::CLASS_SHIP;
        PFSLOT_DOCK_CLASS = data::class_id::proposed::ROOM;
        PFSLOT_TARGET_CLASS = data::class_id::proposed::POSITIONAL;
        PFSLOT_CONN_NONE = data::control_position::proposed::CONNECTION_TYPE_NONE;
        PFSLOT_DOMAIN = RECEIPT_START;
        PFSLOT_SEAT_POSE = data::component::proposed::function::SEAT_UI_ANCHOR_75D110.rva;
        PFSLOT_FPC_BASE = data::first_person_controller::BASE_POSE;
        PFSLOT_FPC_OWN = data::movement_controller::POSE;
        PCHAIR_ALLOCATE = data::memory::function::ALLOCATE.rva;
        PCHAIR_EVENT = data::trigger_animation_event::proposed::function::CONSTRUCT.rva;
        PCHAIR_POST = data::event_source::function::POST_EVENT.rva;
        PCHAIR_CHARACTER = data::character::proposed::function::PROPERTIES.rva;
        PCHAIR_TRIGGER_ID = data::animation::proposed::function::TRIGGER_ID_3148D0.rva;
        PCHAIR_EVENT_SIZE = data::trigger_animation_event::proposed::SIZE;
        PCHAIR_MACRO = data::component::MACRO;
        PCHAIR_CONFIG = data::character::proposed::CHAIR_CONFIG;
        PCHAIR_CONFIG_NAME = data::chair_config::proposed::NAME;
        PCHAIR_CONFIG_DEFAULT = data::animation::proposed::TRIGGER_CHAIRCONFIG_DEFAULT;
        PCHAIR_ACTIVATE = data::animation::proposed::TRIGGER_ACTIVATE_CHAIR;
        PCHAIR_TARGET_SLOT = TARGET_SLOT_OFFSET;
        PCHAIR_DOMAIN = CHAIR_START;
    }
    layouts {
        type pfslot_fns = Functions { may_stand: may_stand, make_fpc: make_fpc, update: update, pose: pose, place: place, conn_type: conn_type, ship_conn: ship_conn, dock_conn: dock_conn, place_tagged: place_tagged, ship_record: ship_record, dock_record: dock_record, tag_has: tag_has, seat_pose: seat_pose };
        type pfslot_slot = FootSlot { bank: bank, fpc: fpc, walking: walking, stood_tick: stood_tick, frame_hash: frame_hash, frame_bank: frame_bank, frame_pose: frame_pose, frame_state: frame_state, getups: getups, kept: kept, stood: stood, sat: sat, ignored: ignored, updates: updates, placed: placed, unplaced: unplaced, lost: lost, tagged: tagged, reseat: reseat, reseat_id: reseat_id };
        type pchair_fns = ChairFunctions { allocate: allocate, event: event, post: post, character: character, trigger_id: trigger_id };
        type pchair_slot = ChairSlot { posted: posted, untagged: untagged, skipped: skipped, instant: instant, seats: seats, config: config };
    }
    c_includes {
        "players/on_foot/pilot_foot_slots/forward.h";
        "players/on_foot/pilot_foot_slots/c_kept.h";
    }
}

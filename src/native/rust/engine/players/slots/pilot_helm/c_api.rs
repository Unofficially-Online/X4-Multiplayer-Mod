//! What the C unit sees of pilot helm while C code still reads it (tools/dev/rust_shell.py), and the module's
//! calls into X4 through C's function table phelm_fn (C tests fill it with fakes).
use core::ptr;

use x4::c::*;
use x4::{Address, CText};

use super::state::STATE;
use super::types::{DIGEST_DOMAIN, Due, HelmSlot, InlineText, PointerText, STOP_REASON, Seat, Signal};
use super::{helm_arm, lua_export, pins_verify, seats_resolve, signals_write, status_write};
use x4::data;

/// Slots 1..N (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30); players 2..N are the module's.
pub const PLAYER_SLOTS: usize = 8;

/// C's phelm_fns: X4's functions the module calls, as C declares them (filled at arming from the image; C tests
/// fill fakes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// The ship's control position occupant: (ship, &out, connection type) -> the entity in that seat.
    pub occupant: Option<extern "C" fn(*mut void, *mut *mut void, c_int) -> *mut *mut void>,
    /// The room's control position occupant: the same for a room's seat.
    pub room_occupant: Option<extern "C" fn(*mut void, *mut *mut void, c_int) -> *mut *mut void>,
    /// The ship's aipilot entity: (ship, &out) -> the aipilot post's entity.
    pub aipilot: Option<extern "C" fn(*mut void, *mut *mut void) -> *mut *mut void>,
    /// HasAipilotAtWork: (ship) -> an aipilot control entity at work.
    pub at_work: Option<extern "C" fn(*mut void) -> u8>,
    /// HasControlEntityAtOtherPost: (ship) -> a control entity at the other post.
    pub other_post: Option<extern "C" fn(*mut void) -> u8>,
    /// The script parameters' FindValue: (table, &category, &name) -> where the parameter's value lies.
    pub param: Option<extern "C" fn(*mut void, *const void, *const void) -> *mut *mut void>,
    /// The script value's AllocateCopy: (out, value) -> a copy of a script value.
    pub value: Option<extern "C" fn(*mut *mut void, *const void) -> *mut *mut void>,
    /// ObjectSignalledEvent's constructor (event, &param, &param2, &param3).
    pub signal: Option<extern "C" fn(*mut void, *mut *mut void, *mut *mut void, *mut *mut void) -> *mut void>,
    /// SMem::Allocate(size, -, -, -, alignment).
    pub allocate: Option<extern "C" fn(usize, usize, usize, usize, c_uint) -> *mut void>,
    /// EventSource::PostEvent(target, event, time, deliver if due).
    pub post: Option<extern "C" fn(*mut void, *mut void, f64, u8)>,
}

impl Functions {
    /// No functions (before arming).
    pub const NONE: Self = Self {
        occupant: None,
        room_occupant: None,
        aipilot: None,
        at_work: None,
        other_post: None,
        param: None,
        value: None,
        signal: None,
        allocate: None,
        post: None,
    };

    /// The running image's functions (phelm_use_image).
    pub fn from_image() -> Self {
        Self {
            occupant: Some(data::ship::proposed::function::CONTROL_POSITION_OCCUPANT.as_c_fn()),
            room_occupant: Some(data::room::proposed::function::CONTROL_POSITION_OCCUPANT.as_c_fn()),
            aipilot: Some(data::ship::proposed::function::AIPILOT_ENTITY.as_c_fn()),
            at_work: Some(data::ship::proposed::function::HAS_AIPILOT_AT_WORK.as_c_fn()),
            other_post: Some(data::ship::proposed::function::HAS_CONTROL_ENTITY_AT_OTHER_POST.as_c_fn()),
            param: Some(data::script_parameters::proposed::function::FIND_VALUE.as_c_fn()),
            value: Some(data::script_value::proposed::function::ALLOCATE_COPY.as_c_fn()),
            signal: Some(data::object_signalled_event::function::CONSTRUCT.as_c_fn()),
            allocate: Some(data::memory::function::ALLOCATE.as_c_fn()),
            post: Some(data::event_source::function::POST_EVENT.as_c_fn()),
        }
    }

    /// Every function is there (phelm_arm_using's check, in C's order).
    pub fn complete(&self) -> bool {
        self.occupant.is_some()
            && self.room_occupant.is_some()
            && self.aipilot.is_some()
            && self.at_work.is_some()
            && self.other_post.is_some()
            && self.param.is_some()
            && self.value.is_some()
            && self.signal.is_some()
            && self.allocate.is_some()
            && self.post.is_some()
    }
}

/// X4's occupant of `ship`'s seat of connection type `kind`, into `out` (phelm_fn.occupant).
pub fn occupant(ship: Address, out: &mut Address, kind: c_int) {
    let occupant = STATE.functions.get().occupant.expect("phelm_fn.occupant");
    occupant(ship.as_c().cast(), ptr::from_mut(out).cast(), kind);
}

/// X4's occupant of `room`'s seat of connection type `kind`, into `out` (phelm_fn.room_occupant).
pub fn room_occupant(room: Address, out: &mut Address, kind: c_int) {
    let room_occupant = STATE.functions.get().room_occupant.expect("phelm_fn.room_occupant");
    room_occupant(room.as_c().cast(), ptr::from_mut(out).cast(), kind);
}

/// X4's aipilot post's entity of `ship`, into `out` (phelm_fn.aipilot).
pub fn aipilot(ship: Address, out: &mut Address) {
    let aipilot = STATE.functions.get().aipilot.expect("phelm_fn.aipilot");
    aipilot(ship.as_c().cast(), ptr::from_mut(out).cast());
}

/// X4's answer whether an aipilot control entity of `ship` is at work (phelm_fn.at_work).
pub fn at_work(ship: Address) -> u8 {
    let at_work = STATE.functions.get().at_work.expect("phelm_fn.at_work");
    at_work(ship.as_c().cast())
}

/// X4's answer whether a control entity of `ship` sits at the other post (phelm_fn.other_post).
pub fn other_post(ship: Address) -> u8 {
    let other_post = STATE.functions.get().other_post.expect("phelm_fn.other_post");
    other_post(ship.as_c().cast())
}

/// X4's lookup of a script parameter in `table`: where its value lies, NULL none (phelm_fn.param).
pub fn parameter_find(table: Address, category: &InlineText, name: &PointerText) -> Address {
    let param = STATE.functions.get().param.expect("phelm_fn.param");
    let found = param(table.as_c().cast(), ptr::from_ref(category).cast(), ptr::from_ref(name).cast());
    Address::new(found as usize)
}

/// X4's copy of the script value `value` into `out` (phelm_fn.value).
pub fn value_copy(out: &mut Address, value: Address) {
    let copy = STATE.functions.get().value.expect("phelm_fn.value");
    copy(ptr::from_mut(out).cast(), value.as_c().cast_const().cast());
}

/// X4's constructor of an ObjectSignalledEvent at `event` with three parameters (phelm_fn.signal).
pub fn signal_construct(event: Address, first: &mut Address, second: &mut Address, third: &mut Address) {
    let signal = STATE.functions.get().signal.expect("phelm_fn.signal");
    signal(
        event.as_c().cast(),
        ptr::from_mut(first).cast(),
        ptr::from_mut(second).cast(),
        ptr::from_mut(third).cast(),
    );
}

/// X4's allocation of `size` bytes at `alignment` (phelm_fn.allocate).
pub fn allocate(size: usize, alignment: u32) -> Address {
    let allocate = STATE.functions.get().allocate.expect("phelm_fn.allocate");
    Address::new(allocate(size, 0, 0, 0, alignment) as usize)
}

/// X4's PostEvent of `event` to `target` at `time`, delivered at once when due (phelm_fn.post).
pub fn post_event(target: Address, event: Address, time: f64, deliver_if_due: bool) {
    let post = STATE.functions.get().post.expect("phelm_fn.post");
    post(target.as_c().cast(), event.as_c().cast(), time, u8::from(deliver_if_due));
}

x4::c_api! {
    module "players/slots/pilot_helm" prefix x4phelm;
    state {
        phelm_fn: Functions = STATE.functions;
        phelms: [HelmSlot; 9] = STATE.slots;
        phelm_pins_checked: c_int = STATE.pins_checked;
        phelm_hold: c_int = STATE.hold;
        phelm_digest: u64 = STATE.digest;
        phelm_told: Volatile<i64> = STATE.told;
        phelm_apart: Volatile<i64> = STATE.apart;
        phelm_stage: CText = STATE.stage;
        phelm_why: CText = STATE.why;
    }
    functions {
        fn phelm_flush(k: c_uint) -> c_int = flag(signals_write::flush(k));
        fn phelm_seat(k: c_uint) = seats_resolve::seat(k);
        fn phelm_sit(k: c_uint, told: c_int) -> c_int = flag(seats_resolve::sit(k, Seat(told)));
        fn phelm_ask(ship: *mut u8, room: *mut u8) -> c_int = seats_resolve::ask(Address::new(ship as usize), Address::new(room as usize)).value();
        fn phelm_stand(k: c_uint) = seats_resolve::stand(k);
        fn phelm_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn phelm_pins() -> c_int = flag(pins_verify::pins());
        fn phelm_arm_using() -> c_int = flag(helm_arm::arm_using());
    }
    lua {
        lua_pilot_helm = lua_export::pilot_helm;
    }
    imports {
        fn armed() -> c_int = "phelm_armed";
        fn set_armed(on: c_int) = "(void)(phelm_armed = on)";
        fn board() -> c_int = "phelm_board";
        fn set_board(on: c_int) = "(void)(phelm_board = on)";
        fn failed() -> c_int = "phelm_failed";
        fn set_failed(on: c_int) = "(void)(phelm_failed = on)";
        fn async_fail(why: CText) = "pnat_async_fail(why)";
        fn arm_refuse(why: CText) -> c_int = "pstk_arm_refuse(why)";
        fn arm_why() -> CText = "pstk_arm_why";
        fn arm_why_pins(rva: c_uint) = "(void)snprintf(pstk_arm_why, sizeof(pstk_arm_why), \"pins_helm:%x\", rva)";
        fn pin_failed_rva() -> c_uint = "pin_failed_rva";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn slot_ship(k: c_uint) -> Address = "pslots[k].ship";
        fn slot_room(k: c_uint) -> Address = "pslots[k].room";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_mask() -> c_uint = "pslot_mask";
        fn foot_armed() -> c_int = "pfslot_armed";
        fn time_now(out: &mut f64) -> c_int = "pnat_fn.time(out)";
        fn image_base() -> Address = "pnat_base";
        fn issued() -> u64 = "stats.issued";
        fn ui_thread() -> c_uint = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
    }
    constants {
        PILOT_SLOTS = PLAYER_SLOTS;
        PHELM_STOP_REASON = STOP_REASON;
        PHELM_DOMAIN = DIGEST_DOMAIN;
        PHELM_LEAVE = Signal::LEAVE.value();
        PHELM_RETURN = Signal::RETURN.value();
        PHELM_FREE = Seat::FREE.value();
        PHELM_TAKEN = Seat::TAKEN.value();
        PHELM_REFUSES = Seat::REFUSES.value();
        PHELM_OCCUPANT = data::ship::proposed::function::CONTROL_POSITION_OCCUPANT.rva;
        PHELM_ROOM_OCCUPANT = data::room::proposed::function::CONTROL_POSITION_OCCUPANT.rva;
        PHELM_AIPILOT = data::ship::proposed::function::AIPILOT_ENTITY.rva;
        PHELM_AT_WORK = data::ship::proposed::function::HAS_AIPILOT_AT_WORK.rva;
        PHELM_OTHER_POST = data::ship::proposed::function::HAS_CONTROL_ENTITY_AT_OTHER_POST.rva;
        PHELM_PARAM = data::script_parameters::proposed::function::FIND_VALUE.rva;
        PHELM_VALUE = data::script_value::proposed::function::ALLOCATE_COPY.rva;
        PHELM_SIGNAL = data::object_signalled_event::function::CONSTRUCT.rva;
        PHELM_ALLOCATE = data::memory::function::ALLOCATE.rva;
        PHELM_POST = data::event_source::function::POST_EVENT.rva;
        PHELM_CLICK = data::control_position_action::proposed::function::EXECUTE.rva;
        PHELM_STAND = data::player::proposed::function::SIGNAL_PILOT_RETURN_TO_CHAIR.rva;
        PHELM_CONFIG = data::game_parameters::global::INSTANCE.rva;
        PHELM_PARAMS = data::game_parameters::proposed::SCRIPT_PARAMETERS;
        PHELM_EVENT_SIZE = data::object_signalled_event::proposed::SIZE;
        PHELM_PILOT_TYPE = data::control_position::proposed::CONNECTION_TYPE_PILOT;
        PHELM_ROOM_CLASS = data::class_id::proposed::ROOM;
        PHELM_NPC_CLASS = data::class_id::proposed::NPC;
        PHELM_SHIP_CLASS = data::class_id::proposed::SHIP;
        PHELM_ORDERS = data::controllable::ORDERS;
        PHELM_ORDER_NOW = data::controllable::CURRENT_ORDER_INDEX;
        PHELM_ORDER_CRITICAL = data::order::proposed::STATE_CRITICAL;
    }
    layouts {
        type phelm_fns = Functions { occupant: occupant, room_occupant: room_occupant, aipilot: aipilot, at_work: at_work, other_post: other_post, param: param, value: value, signal: signal, allocate: allocate, post: post };
        type phelm_due_entry = Due { npc: npc, id: id, kind: kind };
        type phelm_slot = HelmSlot { left: left, returned: returned, waited: waited, refused: refused, kept: kept, held: held, due: due, dues: dues };
    }
}

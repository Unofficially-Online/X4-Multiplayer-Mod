//! What the C unit sees of ship bodies while C code still reads it (tests, core/gate.c), what it asks of view
//! points' C names, and the module's calls into X4 through C's table sbody_fn (C tests fill it with fakes).
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::{component, pos_rot, ship, thread_state};
use x4::hook::Code;
use x4::patch::CodePage;
use x4::{Address, CText, tls};

use super::state::STATE;
use super::types::*;
use super::{lua_export, near_resolve, sites_install, status_write, stubs_write};

/// C's SBODY_PAGE (array lengths below are C's names).
const SBODY_PAGE: usize = PAGE_BYTES;
/// view_points' VIEW_MAX: the view point slots (compared with C at start).
pub const VIEW_MAX: u32 = 8;
/// view_points' VIEW_PLAYERS: view points are the players' (compared with C at start).
pub const VIEW_PLAYERS: c_int = 1;

/// The rule's signature as the stubs call it: the ship in, yes (1) or no (0) out.
type NearHook = extern "C" fn(*mut u8) -> u8;

/// C's sbody_fns: X4's GetTransformRelativeTo, the 250 km constant, the rotation rows template and the thread's
/// game time (filled by the pins from the image; C tests fill fakes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// GetTransformRelativeTo(component, inout PosRot, time, space, 0).
    pub gtr: Option<extern "C" fn(*mut void, *mut f32, f64, *mut void, u8)>,
    /// (250 km) squared.
    pub range: *const f32,
    /// The three rotation rows slot 876 starts its PosRots from.
    pub rows: *const f32,
    /// The thread's game time, NULL when the thread has none.
    pub now: Option<extern "C" fn() -> *mut f64>,
}

impl Functions {
    /// Nothing filled (before the pins).
    pub const NONE: Self = Self { gtr: None, range: core::ptr::null(), rows: core::ptr::null(), now: None };

    /// The running image's functions and data (sbody_pins' assignments).
    pub fn from_image() -> Self {
        Self {
            gtr: Some(component::function::TRANSFORM_RELATIVE_TO.as_c_fn()),
            range: ship::proposed::pin::BODIES_RANGE_SQUARED.address().cast_const().cast(),
            rows: pos_rot::proposed::pin::POSROT_IDENTITY_ROWS.address().cast_const().cast(),
            now: Some(now_native),
        }
    }
}

/// The thread's game time (TLS slot 0's block + GAME_TIME), NULL before X4 set the thread up (its INITIALIZED byte)
/// (sbody_now_native).
extern "C" fn now_native() -> *mut f64 {
    let block = tls::x4_block();
    if block.is_null() || block.offset(thread_state::INITIALIZED).load_plain::<u8>() == 0 {
        return core::ptr::null_mut();
    }
    block.offset(thread_state::GAME_TIME).as_c().cast()
}

/// GetTransformRelativeTo is there (C's `!sbody_fn.gtr` check).
pub fn transform_known() -> bool {
    STATE.functions.get().gtr.is_some()
}

/// The thread's game time word (sbody_fn.now()); None when the thread has none.
pub fn game_time() -> Option<Word<f64>> {
    let now = STATE.functions.get().now.expect("sbody_fn.now");
    Word::from_c(now())
}

/// X4's GetTransformRelativeTo of `point` seen from `space` at `time`, into the PosRot `m` (sbody_fn.gtr).
pub fn transform_relative(point: Address, m: &mut [f32; 16], time: f64, space: Address) {
    let gtr = STATE.functions.get().gtr.expect("sbody_fn.gtr");
    gtr(point.as_c().cast(), m.as_mut_ptr(), time, space.as_c().cast(), 0);
}

/// The three rotation rows of the template (C's memcpy of 0x30 bytes from sbody_fn.rows).
pub fn rotation_rows() -> [f32; 12] {
    let rows = refer_slice(STATE.functions.get().rows, 12);
    rows.try_into().expect("sbody_fn.rows")
}

/// (250 km) squared, read where C reads `*sbody_fn.range`.
pub fn range_squared() -> f32 {
    *refer(STATE.functions.get().range).expect("sbody_fn.range")
}

/// The rule under its C name: what the stubs call.
pub fn rule_code() -> Code {
    Code::of::<NearHook>(c_functions::sbody_near)
}

/// The image the stubs jump back into (C's `image`).
pub fn image_base() -> Address {
    Address::new(x4::image::base() as usize)
}

/// view_points' multi-block compare-and-swap of X4's code at a 9.00 RVA (view_cas_bytes; kept C: the core has
/// no multi-block form yet, CORE-REQUESTS.md "ship_bodies").
pub fn code_swap(rva: u32, expected: &[u8], value: &[u8]) -> bool {
    assert_eq!(expected.len(), value.len(), "code_swap lengths");
    code_cas(rva, expected.as_ptr(), value.as_ptr(), expected.len() as c_uint) != 0
}

/// A stub write into C's buffer (the tests' page): both stubs at their offsets.
fn stubs_into(page: *mut u8, base: *const u8) {
    let page = x4::ffi::slice_mut(page, SBODY_PAGE);
    stubs_write::stubs_write(page, Address::new(base as usize));
}

x4::c_api! {
    module "determinism/attention/ship_bodies" prefix x4sbody;
    state {
        sbody_armed: c_int = STATE.armed;
        sbody_installed: c_int = STATE.installed;
        sbody_why: CText = STATE.why;
        sbody_check_why: CText = STATE.check_why;
        sbody_page: *mut u8 = STATE.page;
        sbody_asks: Volatile<i64> = STATE.asks;
        sbody_near_count: Volatile<i64> = STATE.near;
        sbody_self: Volatile<i64> = STATE.own_ship;
        sbody_no_time: Volatile<i64> = STATE.no_time;
        sbody_fn: Functions = STATE.functions;
    }
    functions {
        #[hook] fn sbody_near(ship: *mut u8) -> u8 = u8::from(near_resolve::ship_near(Address::new(ship as usize)));
        fn sbody_install() -> c_int = flag(sites_install::install());
        fn sbody_uninstall() = sites_install::uninstall();
        fn sbody_check() -> c_int = flag(sites_install::check());
        fn sbody_write_stubs(page: *mut u8, base: *const u8) = stubs_into(page, base);
        fn sbody_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status_write);
    }
    lua {
        lua_ship_bodies = lua_export::ship_bodies;
        lua_ship_bodies_status = lua_export::ship_bodies_status;
    }
    imports {
        fn view_mode() -> c_int = "view_mode";
        fn view_active() -> c_long = "InterlockedCompareExchange(&view_active, 0, 0)";
        fn view_count() -> c_uint = "view_count";
        fn view_point(index: c_uint) -> Address = "(unsigned char *)x4_component_pointer(view_points[index])";
        fn view_id(index: c_uint) -> u64 = "view_ids[index]";
        fn code_cas(rva: c_uint, expected: *const u8, value: *const u8, n: c_uint) -> c_int =
            "view_cas_bytes(rva, expected, value, n)";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn accept_ui() -> c_int = "accept_ui()";
    }
    constants {
        SBODY_STOP_REASON = STOP_REASON;
        SBODY_FN = ship::proposed::function::WANTS_BODIES.rva;
        SBODY_FN_SIZE = ship::proposed::function::WANTS_BODIES.size;
        SBODY_GTR = component::function::TRANSFORM_RELATIVE_TO.rva;
        SBODY_RANGE = ship::proposed::pin::BODIES_RANGE_SQUARED.rva;
        SBODY_TEMPLATE = pos_rot::proposed::pin::POSROT_IDENTITY_ROWS.rva;
        SBODY_ZONE_SITE = ship::proposed::site::WANTS_BODIES_PLAYER_IN_ANCHOR_ZONE_SITE.rva;
        SBODY_FAR_SITE = ship::proposed::site::WANTS_BODIES_PLAYER_FAR_SITE.rva;
        SBODY_FALSE = ship::proposed::site::WANTS_BODIES_ANSWER_NO.rva;
        SBODY_TRUE = ship::proposed::site::WANTS_BODIES_ANSWER_YES.rva;
        SBODY_ZONE_GOON = ship::proposed::site::WANTS_BODIES_SECOND_TEST.rva;
        SBODY_PAGE = PAGE_BYTES;
        SBODY_STUB_FAR = FAR_STUB_OFFSET;
        VIEW_MAX = VIEW_MAX;
        VIEW_PLAYERS = VIEW_PLAYERS;
    }
    layouts {
        type sbody_fns = Functions { gtr: gtr, range: range, rows: rows, now: now };
    }
}

/// A page C hands over is our CodePage type (layout check for `sbody_page`).
const _: () = assert!(size_of::<Option<CodePage<PAGE_BYTES>>>() == size_of::<*mut u8>());

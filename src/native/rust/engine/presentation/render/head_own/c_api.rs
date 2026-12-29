//! What the C unit sees of head own while C code still reads it (tools/dev/rust_shell.py), and the module's C
//! neighbours: pilot_native's image base, pilot_slots' near page, slots and scopes, the universe pointer (C-owned in
//! c_shared.h), the walk camera and present scopes, the status registry.
use core::ffi::c_void;

use crate::win_ffi::c_long;
use x4::c::*;
use x4::data::{
    camera, camera_controller, camera_movement_controller as link_class,
    cockpit_head_camera_movement_controller as head, navigation_controller, player_controller, positional,
    universe,
};
use x4::facts::Function;
use x4::hook::Code;
use x4::patch::CodePage;
use x4::{Address, CText, image, tls};

use super::speed_blur;
use super::state::STATE;
use super::teleport_view;
use super::types::{
    DROP_STUB, LINKS, MAKE_STUB, MAKE_TRAMPOLINE, MODE_OBSERVE, MODE_OFF, MODE_ON, PAGE_BYTES, PATCH_BYTES,
    PIN_VIEW_BYTES, TELE_OFF,
};
use super::{
    camera_owner, heads_filter, hooks_install, hooks_restore, lua_export, owners_resolve, pins_verify,
    status_write,
};

/// The Lua status method's buffer (`char out[2048]`).
pub const STATUS_BYTES: usize = 2048;

/// X4's head maker as the hook replaces it (hown_make_fn): (controller).
pub type MakeHead = extern "C" fn(*mut c_void);
/// X4's camera unlink (hown_unlink_fn): (camera, link) -> the next link.
pub type Unlink = extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;

/// Tests' word in place of the thread's (hown_word_test).
pub type WordTest = extern "C" fn() -> *mut u64;

/// The thread's X4 random word: the tests' when set; None without one.
pub fn thread_word() -> Option<Word<u64>> {
    match STATE.word_test.get() {
        Some(test) => Word::from_c(test()),
        None => Word::at(tls::random_word_address()),
    }
}

/// pilot_native's base of X4's image (or a C test's stand-in).
pub fn image_base() -> Address {
    pnat_base()
}

/// A page within rel32 of X4's code from pilot_slots (pslot_alloc_page), None when there is none.
pub fn page_alloc() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::from_c(alloc_page().as_c())
}

/// C's hash_ok(X4B(base, pin's RVA), pin's size, pin's SHA).
pub fn pin_holds_in(base: Address, pin: &'static Function) -> bool {
    x4::mem::hash_ok_at(image::address_in(base, pin.rva).as_c(), pin.size, pin.sha())
}

/// The pinned function's first `size` bytes as X4 has them: a copy of the image with X4's five bytes `head` over
/// our jump, hashed (hown_pin_view's copy; size <= PIN_VIEW_BYTES).
pub fn hash_with_head(base: Address, rva: u32, size: u32, sha: CText, head: &[u8; PATCH_BYTES]) -> c_int {
    let mut copy = [0u8; PIN_VIEW_BYTES];
    let size = size as usize;
    copy[..size].copy_from_slice(refer_slice(image::address_in(base, rva).as_c().cast_const(), size));
    copy[..PATCH_BYTES].copy_from_slice(head);
    hash_bytes(copy.as_ptr(), size as u32, sha)
}

/// The head maker's first instruction as X4 has it (hown_make_head, the C tests' copy: mov [rsp+8],rbx).
pub fn make_head() -> [u8; PATCH_BYTES] {
    core::array::from_fn(|i| make_head_byte(i as c_uint))
}

/// The head drop's first five bytes as X4 has them (hown_drop_head: sub rsp,0x28 and the load's first byte).
pub fn drop_head() -> [u8; PATCH_BYTES] {
    core::array::from_fn(|i| drop_head_byte(i as c_uint))
}

/// The maker hook under its C name: the code the page's stub jumps to.
pub fn make_hook_code() -> Code {
    Code::of::<extern "C" fn(*mut c_void)>(c_functions::hown_make)
}

/// The drop hook under its C name: the code the page's stub jumps to.
pub fn drop_hook_code() -> Code {
    Code::of::<extern "C" fn()>(c_functions::hown_drop)
}

/// X4's head maker at `trampoline` (the page's copy of its first instruction, then on).
pub fn make_head_at(trampoline: Address) -> Option<MakeHead> {
    trampoline.as_c_fn::<MakeHead>()
}

/// X4's camera unlink at `entry`.
pub fn unlink_at(entry: Address) -> Option<Unlink> {
    entry.as_c_fn::<Unlink>()
}

/// X4's head maker through the state's function (the trampoline, or a test's), called unchecked as C does.
pub fn make_original(controller: Address) {
    let make = STATE.make_original.get().expect("hown_make_original");
    make(controller.as_c().cast::<c_void>());
}

/// X4's camera unlink through the state's function (X4's, or a test's): `link` off `camera`, called unchecked.
pub fn unlink(camera_at: Address, link: Address) {
    let unlink = STATE.unlink.get().expect("hown_unlink");
    unlink(camera_at.as_c().cast::<c_void>(), link.as_c().cast::<c_void>());
}

/// The universe now: `*hown_universe`, NULL when the pointer is not set (C's `hown_universe ? *hown_universe :
/// NULL`).
pub fn universe_now() -> Address {
    universe_read()
}

/// hown_universe aimed at X4's universe global (or what arming computes from a test's base).
pub fn universe_global_set(global: Address) {
    universe_set(global.as_c().cast::<c_void>());
}

/// The Lua status method's text: `out[0] = 0`, the row when the UI is accepted, srow_done; the length kept.
pub fn status_done(out: &mut [u8; STATUS_BYTES]) -> usize {
    out[0] = 0;
    let pointer = out.as_mut_ptr().cast::<c_char>();
    let answer = if accept_ui() != 0 { status_row(pointer, STATUS_BYTES) } else { 0 };
    let n = srow_done(CText::of(c"head_own_status"), pointer, STATUS_BYTES, answer);
    usize::try_from(n).unwrap_or(0)
}

/// The HEAD_OWN row into `out`: the head links first (a foreign one counted), then the row (hown_status).
fn status_row(out: *mut c_char, capacity: usize) -> c_int {
    let heads = status_write::heads_counted();
    row(out, capacity, |r| status_write::status(r, &heads))
}

x4::c_api! {
    module "presentation/render/head_own" prefix x4hown;
    state {
        hown_installed: c_int = STATE.installed;
        hown_mode: c_int = STATE.mode;
        hown_why: CText = STATE.why;
        hown_judge_installed: c_int = STATE.judge_installed;
        hown_judge_why: CText = STATE.judge_why;
        hown_blur_installed: c_int = STATE.blur_installed;
        hown_blur_why: CText = STATE.blur_why;
        hown_asked: Volatile<i64> = STATE.asked;
        hown_made: Volatile<i64> = STATE.made;
        hown_skipped: Volatile<i64> = STATE.skipped;
        hown_dropped: Volatile<i64> = STATE.dropped;
        hown_kept: Volatile<i64> = STATE.kept;
        hown_plain: Volatile<i64> = STATE.plain;
        hown_foreign: Volatile<i64> = STATE.foreign;
        hown_swept: Volatile<i64> = STATE.swept;
        hown_dice: Volatile<i64> = STATE.dice;
        hown_sweeps: Volatile<i64> = STATE.sweeps;
        hown_links: Volatile<i64> = STATE.links;
        hown_cut: Volatile<i64> = STATE.cut;
        hown_dead: Volatile<i64> = STATE.dead;
        hown_posed: Volatile<i64> = STATE.posed;
        hown_gone: Volatile<i64> = STATE.gone;
        hown_word_test: Option<extern "C" fn() -> *mut u64> = STATE.word_test;
        hown_make_original: Option<extern "C" fn(*mut c_void)> = STATE.make_original;
        hown_unlink: Option<extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void> = STATE.unlink;
        hown_head_vtable: usize = STATE.head_vtable;
        hown_own_test: c_uint = STATE.own_test;
        hown_controller_vtable: usize = STATE.controller_vtable;
    }
    functions {
        fn hown_arm(mode: c_int) -> c_int = flag(hooks_install::arm(mode));
        fn hown_intact() -> c_int = flag(pins_verify::intact());
        fn hown_judge_refresh() = camera_owner::refresh();
        fn hown_judge_site(out: *mut u8, rel: i32) =
            x4::ffi::slice_mut(out, camera_owner::SITE_BYTES).copy_from_slice(&camera_owner::site(i64::from(rel)));
        fn hown_frame() = camera_owner::frame();
        fn hown_sweep() = heads_filter::sweep();
        fn hown_pose_guard(link: *mut c_void) = heads_filter::pose_guard(Address::new(link as usize));
        fn hown_restore() = hooks_restore::restore();
        fn hown_status(out: *mut c_char, capacity: usize) -> c_int = status_row(out, capacity);
        fn hown_pin_view(base: *const u8, rva: c_uint, size: c_uint, sha: *const c_char, ok: *mut c_int) -> c_int = {
            match pins_verify::pin_view(Address::new(base as usize), rva, size, CText::from_c(sha)) {
                Some(seen) => {
                    assert!(!ok.is_null(), "hown_pin_view ok");
                    put(ok, seen);
                    1
                }
                None => 0,
            }
        };
        fn hown_slot_of(controller: *const c_void) -> c_uint =
            owners_resolve::slot_of(Address::new(controller as usize));
        #[hook] fn hown_make(controller: *mut c_void) = heads_filter::make(Address::new(controller as usize));
        #[hook] fn hown_drop() = heads_filter::drop();
    }
    lua {
        lua_head_own = lua_export::head_own;
        lua_head_own_status = lua_export::head_own_status;
    }
    imports {
        fn pnat_base() -> Address = "pnat_base";
        fn alloc_page() -> Address = "pslot_alloc_page()";
        fn stats_issued() -> u64 = "stats.issued";
        fn make_head_byte(i: c_uint) -> u8 = "hown_make_head[i]";
        fn drop_head_byte(i: c_uint) -> u8 = "hown_drop_head[i]";
        fn hash_bytes(copy: *const u8, size: c_uint, sha: CText) -> c_int = "hash_ok(copy, size, sha)";
        fn universe_read() -> Address = "(hown_universe ? *hown_universe : NULL)";
        fn universe_set(global: *mut c_void) = "(void)(hown_universe = global)";
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn ui_thread() -> u32 = "ui_thread";
        fn judge_owner(player: Address) = "(void)(hown_judge.own = player)";
        fn judge_clear() = "(void)(hown_judge.skipped = hown_judge.kept = 0)";
        fn judge_skipped() -> i64 = "hown_judge.skipped";
        fn judge_kept() -> i64 = "hown_judge.kept";
        fn judge_head_byte(i: c_uint) -> u8 = "hown_judge_head[i]";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn judge_pins() -> c_int = "hown_judge_pins()";
        fn judge_target() -> c_int = "hown_judge_target()";
        fn judge_bytes(out: *mut u8) -> c_uint = "hown_judge_write(out, &hown_judge)";
        fn tele_clear() = "(void)memset((void *)&hown_tele, 0, sizeof(hown_tele))";
        fn ext_skipped() -> i64 = "hown_tele.ext_skipped";
        fn ext_kept() -> i64 = "hown_tele.ext_kept";
        fn ext_bytes(k: c_uint, out: *mut u8) -> c_uint =
            "hown_ext_write(out, k, &hown_judge, &hown_tele.ext_skipped)";
        fn stream_skipped() -> i64 = "hown_tele.stream_skipped";
        fn stream_kept() -> i64 = "hown_tele.stream_kept";
        fn stream_bytes(out: *mut u8) -> c_uint =
            "hown_stream_write(out, &hown_judge, &hown_tele.stream_skipped)";
        fn activate_skipped() -> i64 = "hown_tele.activate_skipped";
        fn activate_kept() -> i64 = "hown_tele.activate_kept";
        fn activate_bytes(out: *mut u8) -> c_uint =
            "hown_stream_write(out, &hown_judge, &hown_tele.activate_skipped)";
        fn tele_skipped() -> i64 = "hown_tele.skipped";
        fn tele_kept() -> i64 = "hown_tele.kept";
        fn own_view_press(id: c_uint) -> c_int = "pstk_local_press(PSTK_ACTION, id, 0)";
        fn tele_pins() -> c_int = "hown_tele_pins(pnat_base)";
        fn tele_target() -> c_int = "hown_tele_target(pnat_base)";
        fn tele_original(i: c_uint, out: *mut u8) = "hown_tele_original(i, out)";
        fn tele_bytes(out: *mut u8) -> c_uint =
            "hown_tele_write(out, &hown_judge, &hown_tele, X4B(pnat_base, HOWN_JUDGE_RESET))";
        fn blur_owner(player: Address) = "(void)(hown_blur.own = player)";
        fn blur_clear() = "(void)(hown_blur.skipped = hown_blur.kept = 0)";
        fn blur_skipped() -> i64 = "hown_blur.skipped";
        fn blur_kept() -> i64 = "hown_blur.kept";
        fn blur_head_byte(i: c_uint) -> u8 = "hown_blur_head[i]";
        fn blur_pins() -> c_int = "hown_blur_image_ok(pnat_base)";
        fn blur_bytes(out: *mut u8) -> c_uint =
            "hown_blur_write(out, &hown_blur, X4B(pnat_base, HOWN_BLUR_PAST))";
        fn blur_value() -> Address = "(void *)hown_blur_global";
        fn blur_value_set(addr: Address) = "(void)(hown_blur_global = (const float *)addr)";
        fn slot_count() -> c_uint = "pilot_slot_count";
        fn canonical_ship() -> Address = "pilot_slots[0].object";
        fn slot_of_controller(controller: Address) -> c_uint = "pslot_of(controller)";
        fn at_helm(k: c_uint, ship: Address) -> c_int = "pslot_at_helm(k, ship)";
        fn canonical_player() -> Address = "pslot_p1";
        fn stock_vtable(vtable: usize) -> usize = "pslot_canonical_vtable(vtable)";
        fn ending_controller() -> Address = "pslot_ending";
        fn ending_thread() -> u32 = "pslot_ending_thread";
        fn present_open() -> c_long = "InterlockedCompareExchange(&pres_open, 0, 0)";
        fn walk_camera_open() -> c_int = "pwcam_open";
        fn walk_camera_saved() -> Address = "pwcam_saved";
        fn srow_done(name: CText, out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "srow_done(name, out, capacity, n)";
        fn accept_ui() -> c_int = "accept_ui()";
    }
    constants {
        HOWN_MAKE = pins_verify::MAKE_ENTRY;
        HOWN_MAKE_PIN = player_controller::proposed::pin::MAKE_COCKPIT_HEAD_START.size;
        HOWN_DROP = pins_verify::DROP_ENTRY;
        HOWN_DROP_SIZE = player_controller::proposed::pin::REMOVE_HEAD_LINK.size;
        HOWN_UNLINK = camera::proposed::function::UNLINK_CONTROLLER.rva;
        HOWN_UNLINK_SIZE = camera::proposed::function::UNLINK_CONTROLLER.size;
        HOWN_CAMERA = universe::proposed::PLAYER_CAMERA;
        HOWN_CHAIN = camera::MOVEMENT_CONTROLLER;
        HOWN_OWNER = head::PLAYER_CONTROLLER;
        HOWN_CONTROLLER_STATE = navigation_controller::STATE_SLOTS;
        HOWN_CONTROLLER_VTABLE = player_controller::global::VTABLE.rva;
        HOWN_ISA_SLOT = camera_controller::proposed::slot::IS_OF_CLASS.0;
        HOWN_NEXT_SLOT = camera_controller::proposed::slot::NEXT.0;
        HOWN_HEAD_CLASS = camera_controller::proposed::CLASS_COCKPIT_HEAD;
        HOWN_LINKS = LINKS;
        HOWN_SHIP_CONTROLLER = positional::MOVEMENT_CONTROLLER;
        HOWN_MAKE_STUB = MAKE_STUB;
        HOWN_MAKE_TRAMPOLINE = MAKE_TRAMPOLINE;
        HOWN_DROP_STUB = DROP_STUB;
        HOWN_JUDGE_SITE = camera_owner::SITE;
        HOWN_JUDGE_SITE_SIZE = camera_owner::SITE_BYTES;
        HOWN_JUDGE_CALL = camera_owner::RESET_CALL;
        HOWN_JUDGE_AFTER = camera_owner::AFTER;
        HOWN_JUDGE_STUB = camera_owner::STUB;
        HOWN_JUDGE_STUB_SIZE = camera_owner::STUB_BYTES;
        PILOT_SLOTS = camera_owner::LAST_SLOT;
        HOWN_OFF = MODE_OFF;
        HOWN_ON = MODE_ON;
        HOWN_OBSERVE = MODE_OBSERVE;
        PWCAM_NEXT = link_class::proposed::NEXT;
        PWCAM_HEAD_VTABLE = head::global::VTABLE.rva;
        VPL_UNIVERSE = universe::global::INSTANCE.rva;
        PVIEW_PAGE = PAGE_BYTES;
        HOWN_BLUR_SITE = speed_blur::SITE;
        HOWN_BLUR_SITE_SIZE = speed_blur::SITE_BYTES;
        HOWN_BLUR_GLOBAL = speed_blur::GLOBAL;
        HOWN_BLUR_STUB = speed_blur::STUB;
        HOWN_BLUR_STUB_SIZE = speed_blur::STUB_BYTES;
        HOWN_TELE_SITE = teleport_view::SITE;
        HOWN_STAND_SITE = teleport_view::STAND_SITE;
        HOWN_EXT_SITE = teleport_view::EXT_SITE;
        HOWN_WATCH_SITE = teleport_view::WATCH_SITE;
        HOWN_TELE_CALLS = teleport_view::CALLS;
        HOWN_EXT_LOADS = teleport_view::EXT_LOADS;
        HOWN_EXT_STUB = teleport_view::EXT_STUB;
        HOWN_EXT_STUB_STEP = teleport_view::EXT_STUB_STEP;
        HOWN_EXT_STUB_SIZE = teleport_view::EXT_STUB_BYTES;
        HOWN_STREAM_SITE = teleport_view::STREAM_SITE;
        HOWN_STREAM_STUB = teleport_view::STREAM_STUB;
        HOWN_STREAM_STUB_SIZE = teleport_view::STREAM_STUB_BYTES;
        HOWN_ACTIVATE_SITE = teleport_view::ACTIVATE_SITE;
        HOWN_ACTIVATE_STUB = teleport_view::ACTIVATE_STUB;
        HOWN_TELE_SITES = teleport_view::SITES;
        HOWN_TELE_OFF = TELE_OFF;
        HOWN_TELE_SITE_SIZE = teleport_view::SITE_BYTES;
        HOWN_TELE_STUB = teleport_view::STUB;
        HOWN_TELE_STUB_SIZE = teleport_view::STUB_BYTES;
    }
}

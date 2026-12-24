//! What the C unit sees of FPC base while C code still reads it (tools/dev/rust_shell.py), and the module's C
//! neighbours: pilot_native's image base, the slots (pilot_slots, pilot_inputs, pilot_foot_slots, pilot_present's
//! saved place and RNG hold), the seat's own target (c_shared.h), the UI camera's part (c_kept.h), head_own's pin
//! view, the status registry.
use core::ffi::c_void;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::{component, first_person_controller as fpc_class, player, positional, universe};
use x4::facts::Function;
use x4::hook::Code;
use x4::patch::CodePage;
use x4::{Address, CText, image};

use super::state::STATE;
use super::types::{MODE_OBSERVE, MODE_OFF, MODE_ON, PAGE_BYTES, Pose, STUB, TRAMPOLINE};
use super::{bases_write, hook_install, hook_restore, lua_export, pins_verify, status_write};

/// The Lua status method's buffer (`char out[512]`).
pub const STATUS_BYTES: usize = 512;
/// The session's player slots (PILOT_SLOTS).
pub const PILOT_SLOTS: u32 = 8;
/// pilot_slots' offset of a ship's cockpit room (PSLOT_ROOM).
pub const PSLOT_ROOM: usize = 0x410;
/// X4's first instruction of the base copy: `sub rsp,0x28`.
pub const SUB_RSP: [u8; 4] = [0x48, 0x83, 0xec, 0x28];
/// `mov rax,[rax]`: the universe's pointer from its global.
pub const LOAD_RAX: [u8; 3] = [0x48, 0x8b, 0x00];

/// X4's base copy as the hook replaces it (fpcb_fn): (first-person controller).
pub type CopyBase = extern "C" fn(*mut c_void);
/// X4's seat anchor (fpcb_seat_fn): (component, out pose, relative to, &control position) -> found.
pub type SeatAnchor = extern "C" fn(*mut c_void, *mut f32, *mut c_void, *const c_int) -> u8;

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

/// C's hash_ok(X4B(base, rva), size, sha).
pub fn hash_in(base: Address, rva: u32, size: u32, sha: CText) -> c_int {
    flag(hash_text(image::address_in(base, rva), size, sha) != 0)
}

/// Hash a copied byte slice against `sha` (used by `camera_guard::unmask_bytes` pin view).
pub fn hash_buffer(bytes: &[u8], sha: CText) -> c_int {
    flag(hash_text(Address::new(bytes.as_ptr() as usize), bytes.len() as u32, sha) != 0)
}

/// The base copy's first `size` bytes as X4 has them: a copy of the image with X4's five bytes over our jump,
/// hashed (fpcb_pin_hash's copy; size <= the pinned size).
pub fn hash_with_head(base: Address, rva: u32, size: u32, sha: CText) -> c_int {
    let mut copy = [0u8; 0xfd];
    let size = size as usize;
    copy[..size].copy_from_slice(refer_slice(image::address_in(base, rva).as_c().cast_const(), size));
    copy[..5].copy_from_slice(&head::<5>());
    hash_bytes(copy.as_ptr(), size as u32, sha)
}

/// The entry's first N bytes as X4 has them (fpcb_head, the C tests' copy).
pub fn head<const N: usize>() -> [u8; N] {
    core::array::from_fn(|i| head_byte(i as c_uint))
}

/// `mov rax, imm64` of `value` (pview_mov_rax's bytes).
pub fn mov_rax(value: Address) -> [u8; 10] {
    let mut bytes = [0u8; 10];
    bytes[0] = 0x48;
    bytes[1] = 0xb8;
    bytes[2..].copy_from_slice(&(value.value() as u64).to_le_bytes());
    bytes
}

/// X4's seat anchor through the state's function (set at arming, or a test's): its answer (the guard is the
/// caller's).
pub fn seat_anchor(component: Address, base: &mut Pose, parent: Address, position: &c_int) -> u8 {
    let seat = STATE.seat.get().expect("fpcb_seat");
    seat(
        component.as_c().cast::<c_void>(),
        base.0.as_mut_ptr(),
        parent.as_c().cast::<c_void>(),
        core::ptr::from_ref(position),
    )
}

/// The copy hook under its C name: the code the page's stub jumps to.
pub fn copy_hook_code() -> Code {
    Code::of::<extern "C" fn(Address)>(c_functions::fpcb_copy)
}

/// X4's base copy: a C test's stand-in, else the trampoline.
fn original() -> CopyBase {
    STATE.original_test.get().unwrap_or_else(|| {
        let page = STATE.page.get().expect("fpcb_page");
        page.address_at(TRAMPOLINE).and_then(Address::as_c_fn::<CopyBase>).expect("fpcb_page trampoline")
    })
}

/// The Lua status method's text: `out[0] = 0`, the row when the UI is accepted, srow_done; the length kept.
pub fn status_done(out: &mut [u8; STATUS_BYTES]) -> usize {
    out[0] = 0;
    let pointer = out.as_mut_ptr().cast::<c_char>();
    let answer = if accept_ui() != 0 { row(pointer, STATUS_BYTES, status_write::status) } else { 0 };
    let n = srow_done(CText::of(c"fpc_base_status"), pointer, STATUS_BYTES, answer);
    usize::try_from(n).unwrap_or(0)
}

x4::c_api! {
    module "players/camera/fpc_base" prefix x4fpcb;
    state {
        fpcb_installed: c_int = STATE.installed;
        fpcb_mode: c_int = STATE.mode;
        fpcb_why: CText = STATE.why;
        fpcb_calls: Volatile<i64> = STATE.calls;
        fpcb_p1: Volatile<i64> = STATE.p1;
        fpcb_seated: Volatile<i64> = STATE.seated;
        fpcb_original: Volatile<i64> = STATE.original;
        fpcb_slots: Volatile<i64> = STATE.slots;
        fpcb_slot_seated: Volatile<i64> = STATE.slot_seated;
        fpcb_slot_target: Volatile<i64> = STATE.slot_target;
        fpcb_kept: Volatile<i64> = STATE.kept;
        fpcb_seat: Option<extern "C" fn(*mut c_void, *mut f32, *mut c_void, *const c_int) -> u8> = STATE.seat;
        fpcb_original_test: Option<extern "C" fn(*mut c_void)> = STATE.original_test;
    }
    functions {
        fn fpcb_arm(mode: c_int) -> c_int = flag(hook_install::arm(mode));
        #[hook] fn fpcb_copy(fpc: Address) = {
            if bases_write::copy_needed(fpc) {
                original()(fpc.as_c().cast::<c_void>());
            }
        };
        fn fpcb_intact() -> c_int = flag(pins_verify::intact());
        fn fpcb_restore() = hook_restore::restore();
        fn fpcb_pin_hash(base: *const u8, rva: c_uint, size: c_uint, sha: *const c_char) -> c_int =
            pins_verify::pin_hash(Address::new(base as usize), rva, size, CText::from_c(sha));
        fn fpcb_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_fpc_base = lua_export::fpc_base;
        lua_fpc_base_status = lua_export::fpc_base_status;
    }
    imports {
        fn pnat_base() -> Address = "pnat_base";
        fn alloc_page() -> Address = "pslot_alloc_page()";
        fn stats_issued() -> u64 = "stats.issued";
        fn head_byte(i: c_uint) -> u8 = "fpcb_head[i]";
        fn hash_text(at: Address, size: c_uint, sha: CText) -> c_int = "hash_ok(at, size, sha)";
        fn hash_bytes(copy: *const u8, size: c_uint, sha: CText) -> c_int = "hash_ok(copy, size, sha)";
        fn own_pin_view(base: Address, rva: c_uint, size: c_uint, sha: CText, seen: &mut c_int) -> c_int =
            "hown_pin_view(base, rva, size, sha, seen)";
        fn present_open() -> c_long = "InterlockedCompareExchange(&pres_open, 0, 0)";
        fn present_parent_saved() -> Address = "pres_parent_saved";
        fn present_position_saved() -> c_int = "pres_position_saved";
        fn rng_hold(word: &mut u64) -> Opaque = "pres_rng_hold(word)";
        fn rng_back(rng: Opaque, word: u64) = "pres_rng_back(rng, word)";
        fn canonical_player() -> Address = "pslot_p1";
        fn canonical_ship() -> Address = "pilot_slots[0].object";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_ship(k: c_uint) -> Address = "pslots[k].ship";
        fn slot_room(k: c_uint) -> Address = "pslots[k].room";
        fn slot_seated(k: c_uint) -> c_int = "pslots[k].seated";
        fn slot_walking(k: c_uint) -> c_int = "pslots[k].walking";
        fn foot_fpc(k: c_uint) -> Address = "pfslots[k].fpc";
        fn seat_target_set() -> c_int = "fpcb_target_of != NULL";
        fn seat_target_call(k: c_uint) -> Address = "fpcb_target_of(&pslots[k])";
        fn p1_lookup_set() -> c_int = "fpcb_p1_lookup_of != NULL";
        fn p1_lookup_call(parent: Address, position: c_int, ship_out: *mut *mut c_void) -> Address =
            "fpcb_p1_lookup_of(parent, position, ship_out)";
        fn at_seat_set(seated: c_int) = "(void)InterlockedExchange(&fpcb_at_seat, seated)";
        fn ui_arm() = "fpcb_ui_arm()";
        fn ui_restore() = "fpcb_ui_restore()";
        fn ui_installed() -> c_int = "fpcb_ui_installed";
        fn ui_kept() -> i64 = "fpcb_ui_kept";
        fn ui_now() -> i64 = "fpcb_ui_now";
        fn ui_max() -> i64 = "fpcb_ui_max";
        fn srow_done(name: CText, out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "srow_done(name, out, capacity, n)";
        fn accept_ui() -> c_int = "accept_ui()";
    }
    constants {
        FPCB_FN = pins_verify::COPY_ENTRY;
        FPCB_SIZE = fpc_class::proposed::pin::COPY_CAMERA_BASE.size;
        FPCB_RESUME = fpc_class::proposed::COPY_CAMERA_BASE_RESUME;
        FPCB_SEAT = component::proposed::pin::SEAT_UI_ANCHOR.rva;
        FPCB_SEAT_SIZE = component::proposed::pin::SEAT_UI_ANCHOR.size;
        FPCB_MOVEMENT = positional::MOVEMENT_CONTROLLER;
        FPCB_BASE = fpc_class::BASE_POSE;
        FPCB_PARENT = component::PARENT.offset;
        FPCB_POSITION = player::CONTROL_POSITION;
        FPCB_STUB = STUB;
        FPCB_TRAMPOLINE = TRAMPOLINE;
        FPCB_OFF = MODE_OFF;
        FPCB_ON = MODE_ON;
        FPCB_OBSERVE = MODE_OBSERVE;
        PSLOT_ROOM = PSLOT_ROOM;
        PILOT_SLOTS = PILOT_SLOTS;
        PVIEW_PAGE = PAGE_BYTES;
        VPL_UNIVERSE = universe::global::INSTANCE.rva;
    }
    c_includes {
        // Kept C part: the UI camera's head and shake links (vtable slot swaps; hooks that need their return
        // address; CORE-REQUESTS.md "fpc_base").
        "players/camera/fpc_base/c_kept.h";
    }
}

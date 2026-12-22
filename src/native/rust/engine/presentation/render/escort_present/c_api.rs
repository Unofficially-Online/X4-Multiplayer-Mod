//! What the C unit sees of escort present while C code still reads it (tools/dev/rust_shell.py), and the module's
//! C neighbours: pilot_native's image base, pilot_slots' near page, the CRT's decimal parse, the status registry.
use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::{component, universe_map_behavior as map};
use x4::facts::Function;
use x4::patch::CodePage;
use x4::{Address, CText, image};

use super::state::STATE;
use super::types::{MAP_SITES, MAP_STUB, MAX_ESCORTS, PAGE_BYTES, PATCH_BYTES, REL_STUB, REL_TRAMPOLINE};
use super::{escorts_set, hooks_restore, lua_export, owners_resolve, pins_verify, status_write};

/// The opcode of `call rel32`, which X4's calling sites hold.
pub const CALL_OPCODE: u8 = 0xe8;
/// The Lua status method's buffer (`char out[160]`).
const STATUS_BYTES: usize = 160;

/// pilot_native's base of X4's image (or a C test's stand-in): where every RVA of this module is read and written.
pub fn image_base() -> Address {
    pnat_base()
}

/// A page within rel32 of X4's code from pilot_slots (pslot_alloc_page), None when there is none.
pub fn page_alloc() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::from_c(alloc_page().as_c())
}

/// C's hash_ok(X4B(base, pin's RVA), pin's size, pin's SHA): the pinned bytes in the image at `base`.
pub fn pin_holds_in(base: Address, pin: &'static Function) -> bool {
    x4::mem::hash_ok_at(image::address_in(base, pin.rva).as_c(), pin.size, pin.sha())
}

/// The "own property" test's first instruction as X4 has it (esc_rel_head, the C tests' copy: mov [rsp+0x20],rbx).
pub fn rel_entry_bytes() -> [u8; PATCH_BYTES] {
    core::array::from_fn(|i| rel_head_byte(i as c_uint))
}

/// strtoull(text + at, &end, 10) on Lua's NUL-ended string `text`: the value and the offset where it stopped.
pub fn decimal_at(text: &[u8], at: usize) -> (u64, usize) {
    let start = CText::from_c(text.as_ptr().wrapping_add(at).cast::<c_char>());
    let mut end = start;
    let value = decimal_parse(start, &mut end);
    (value, at + (end.as_ptr() as usize - start.as_ptr() as usize))
}

/// The Lua status method's text: `out[0] = 0`, the row, srow_done; the length kept, 0 when none.
pub fn status_done(out: &mut [u8; STATUS_BYTES]) -> usize {
    out[0] = 0;
    let pointer = out.as_mut_ptr().cast::<c_char>();
    let answer = row(pointer, STATUS_BYTES, status_write::status);
    let n = srow_done(CText::of(c"escort_present_status"), pointer, STATUS_BYTES, answer);
    usize::try_from(n).unwrap_or(0)
}

x4::c_api! {
    module "presentation/render/escort_present" prefix x4esc;
    state {
        esc_count: Volatile<c_long> = STATE.count;
        esc_rel_hits: Volatile<i64> = STATE.rel_hits;
        esc_map_hits: Volatile<i64> = STATE.map_hits;
        esc_sets: Volatile<i64> = STATE.sets;
        esc_why: CText = STATE.why;
        esc_rel_test: Option<extern "C" fn(Address) -> u8> = STATE.rel_test;
        esc_owned_test: Option<extern "C" fn(Address) -> u8> = STATE.owned_test;
    }
    functions {
        fn esc_pins() -> c_int = flag(pins_verify::pins());
        fn esc_restore() = hooks_restore::restore();
        fn esc_set(ids: *const u64, n: c_uint) -> c_int = {
            if n as usize > MAX_ESCORTS { 0 } else { flag(escorts_set::set(refer_slice(ids, n as usize))) }
        };
        fn esc_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn esc_rel_own(component: Address) -> u8 = owners_resolve::rel_own(component);
        fn esc_map_own(component: Address) -> u8 = owners_resolve::map_own(component);
    }
    lua {
        lua_escort_present = lua_export::escort_present;
        lua_escort_present_set = lua_export::escort_present_set;
        lua_escort_present_status = lua_export::escort_present_status;
    }
    imports {
        fn pnat_base() -> Address = "pnat_base";
        fn alloc_page() -> Address = "pslot_alloc_page()";
        fn rel_head_byte(i: c_uint) -> u8 = "esc_rel_head[i]";
        fn decimal_parse(text: CText, end: &mut CText) -> u64 = "strtoull(text, (char **)end, 10)";
        fn srow_done(name: CText, out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "srow_done(name, out, capacity, n)";
        fn accept_ui() -> c_int = "accept_ui()";
    }
    constants {
        ESC_REL = component::proposed::function::IS_OWN_PROPERTY_FOR_UI.rva;
        ESC_REL_SIZE = component::proposed::pin::IS_OWN_PROPERTY_FOR_UI_WHOLE.size;
        ESC_MAP = map::proposed::function::ICON_COLOUR.rva;
        ESC_MAP_SIZE = map::proposed::pin::ICON_COLOUR_WHOLE.size;
        ESC_OWNED = component::proposed::function::IS_PLAYER_PROPERTY.rva;
        ESC_SITES = MAP_SITES;
        ESC_REL_STUB = REL_STUB;
        ESC_REL_TRAMPOLINE = REL_TRAMPOLINE;
        ESC_MAP_STUB = MAP_STUB;
        ESC_MAX = MAX_ESCORTS;
        PVIEW_PAGE = PAGE_BYTES;
    }
}

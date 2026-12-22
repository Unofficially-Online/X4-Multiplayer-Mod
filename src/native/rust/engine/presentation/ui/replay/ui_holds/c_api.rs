//! What the C unit sees of the UI holds module while C code still reads it (tools/dev/rust_shell.py), and what it
//! asks of C: the three pins (kept C until their facts are pinned), pilot_slots' near page, pilot_present's site
//! install, the gate's thread and step.
use core::ffi::{c_int, c_uint};

use x4::c::*;
use crate::win_ffi::c_long;
use x4::hook::Code;
use x4::{Address, Component, Row, data};

use super::state::STATE;
use super::types::{Held, NATIVE};
use super::{holds_arm, holds_count, holds_filter, lua_export, sites_restore, status_write};

/// The add site's stub on pilot_slots' near page, far behind the others (UIH_STUB_ADD).
pub const STUB_ADD: u32 = 0xf00;
/// The drop site's stub on the same page (UIH_STUB_DROP).
pub const STUB_DROP: u32 = 0xf20;

/// pres_site_install of `site` (a call of `target`) onto the stub at `stub` calling `wrapper`; the site's bytes as
/// ours go into uih_patched[`which`].
pub fn site_install(site: u32, target: u32, stub: u32, wrapper: Code, which: usize) -> bool {
    let patched = patched_at(which);
    site_install_raw(site, target, stub, wrapper.address(), patched) != 0
}

/// pres_site_uninstall of `site` with the bytes kept in uih_patched[`which`].
pub fn site_uninstall(site: u32, target: u32, which: usize) -> bool {
    site_uninstall_raw(site, target, patched_at(which)) != 0
}

/// uih_patched[`which`]'s five bytes as C's `unsigned char *`.
fn patched_at(which: usize) -> *mut u8 {
    field_pointer::<[[u8; 5]; 2], _>(&STATE.patched).cast::<u8>().wrapping_add(5 * which)
}

/// X4's `void *` component as a handle (NULL: None).
pub fn component_of(component: Opaque) -> Option<Component> {
    Address::new(component.value()).component()
}

/// A handle as X4's `void *` (None: NULL).
pub fn opaque_of(component: Option<Component>) -> Opaque {
    Opaque::of_value(component.map_or(0, |component| component.address().value()))
}

/// The status row in a C buffer.
fn status(out: *mut core::ffi::c_char, capacity: usize) -> c_int {
    status_write::write_status(&mut Row::begin_c(out, capacity))
}

x4::c_api! {
    module "presentation/ui/replay/ui_holds" prefix x4uih;
    state {
        uih_native_keep: Option<extern "C" fn(Opaque, u8) -> u64> = STATE.native_keep;
        uih_installed: c_int = STATE.installed;
        uih_on: Volatile<c_long> = STATE.on;
        uih_held: [Held; 256] = STATE.held;
        uih_adds: Volatile<i64> = STATE.adds;
        uih_drops: Volatile<i64> = STATE.drops;
        uih_passed_adds: Volatile<i64> = STATE.passed_adds;
        uih_passed_drops: Volatile<i64> = STATE.passed_drops;
    }
    functions {
        fn uih_arm() -> c_int = flag(holds_arm::arm());
        fn uih_restore() = sites_restore::restore();
        fn uih_keep(component: Opaque, on: u8) -> u64 = holds_filter::filter_keep(component_of(component), on);
        fn uih_note_native(component: Opaque, count: c_uint) = holds_count::count_taken(component_of(component), count);
        fn uih_status(out: *mut core::ffi::c_char, capacity: usize) -> c_int = status(out, capacity);
    }
    lua {
        lua_ui_holds = lua_export::ui_holds;
        lua_ui_holds_status = lua_export::ui_holds_status;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn ui_thread() -> c_uint = "ui_thread";
        fn issued() -> u64 = "(uint64_t)stats.issued";
        fn image_base() -> Address = "pnat_base";
        fn pins_hold() -> c_int = "(hash_ok(X4P(UIH_KEEP), UIH_KEEP_SIZE, UIH_KEEP_SHA) && hash_ok(X4P(UIH_ADD), UIH_ADD_SIZE, UIH_ADD_SHA) && hash_ok(X4P(UIH_DROP), UIH_DROP_SIZE, UIH_DROP_SHA))";
        fn slots_page_ready() -> c_int = "(pslot_page || (pslot_page = pslot_alloc_page()) != NULL)";
        fn site_install_raw(site: c_uint, target: c_uint, stub: c_uint, wrapper: Address, patched: *mut u8) -> c_int = "pres_site_install(site, target, stub, (void *)wrapper, patched)";
        fn site_uninstall_raw(site: c_uint, target: c_uint, patched: *mut u8) -> c_int = "pres_site_uninstall(site, target, patched)";
    }
    constants {
        UIH_NATIVE = NATIVE;
        UIH_STUB_ADD = STUB_ADD;
        UIH_STUB_DROP = STUB_DROP;
        UIH_KEEP = data::component::proposed::function::HOLD_TEMPORARY.rva;
        UIH_ADD = data::universe::proposed::function::UI_HOLD_ADD.rva;
        UIH_DROP = data::universe::proposed::function::UI_HOLD_DROP.rva;
        UIH_SITE_ADD = data::universe::proposed::site::UI_HOLD_ADD_KEEP_CALL_SITE.rva;
        UIH_SITE_DROP = data::universe::proposed::site::UI_HOLD_DROP_KEEP_CALL_SITE.rva;
        UIH_MAP = data::universe::proposed::UI_HELD_COMPONENTS;
        VPL_UNIVERSE = data::universe::global::INSTANCE.rva;
    }
    layouts {
        type uih_held_t = Held { component: component, count: count };
    }
}

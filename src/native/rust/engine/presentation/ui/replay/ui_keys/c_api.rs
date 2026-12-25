//! What the C unit sees of the UI keys while C code still reads it (tools/dev/rust_shell.py).
use core::ffi::c_int;

use x4::Address;
use x4::c::{Volatile, flag};

use super::{focus_latch, keys_read, lua_export as methods, state::STATE};

x4::c_api! {
    module "presentation/ui/replay/ui_keys" prefix x4uikeys;
    state {
        ui_key_override: Option<extern "C" fn(c_int) -> i16> = STATE.key_override;
        ui_key_foreground_override: c_int = STATE.foreground_override;
        ui_focus_was: c_int = STATE.focus_was;
        ui_focus_refreshes: Volatile<i64> = STATE.focus_refreshes;
        ui_focus_reset_test: Option<extern "C" fn()> = STATE.focus_reset_test;
    }
    functions {
        fn ui_key_foreground() -> c_int = flag(keys_read::foreground());
        fn ui_key_state(vk: c_int) -> c_int = keys_read::key_state(vk);
        fn ui_focus_note(front: c_int) = focus_latch::note(front != 0);
    }
    lua {
        lua_ui_key = methods::ui_key;
        lua_ui_key_map = methods::ui_key_map;
        lua_ui_char_key = methods::ui_char_key;
        lua_ui_foreground = methods::ui_foreground;
    }
    imports {
        fn pnat_base() -> Address = "(unsigned char *)pnat_base";
        fn steer_reset_ready() -> c_int = "(pnat_fn.steer_reset != NULL)";
        fn steer_reset(input: Address) = "pnat_fn.steer_reset((void *)input, 0)";
        // X4's text mode is on (pilot_stock/c_kept_dispatch_run.h).
        fn text_mode() -> c_int = "pstk_text_mode()";
    }
    constants {
        PNAT_INPUT = x4::data::input::global::MANAGER.rva;
    }
}

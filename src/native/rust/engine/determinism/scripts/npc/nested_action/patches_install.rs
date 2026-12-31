//! ExecState_Run's action call in and out: the 16-byte word around the call becomes `call rel32` to the thunk slot
//! and a nop (one 16-byte compare-and-swap, C's kept nested_action_swap), X4's word back at the stop; and the
//! dispatch X4 reaches through the slot: the NPC trigger's action context around the NPC action observer when the
//! diagnostics ask (C's nested_action_chain, nested_action_run, nested_action_install, nested_action_restore).
use x4::c::Opaque;
use x4::data::exec_state;
use x4::{image, os, patch, pin_ok};

use super::c_api;
use super::types::{
    ACTION_THUNK, CALL_AT, CALL_BYTES, NOP, OPTION_NPC_DIAG, PHASE_RUNNING, TriggerScope, WORD_BYTES,
};
use crate::perf::sector_owner::{deeds, dice};

/// X4's call of an action `node` of `exec` (C's nested_action_run, reached through thunk slot 1024): X4's own
/// Execute from the node's vtable, through the NPC action observer.
pub fn action_dispatch(node: Opaque, exec: Opaque, frame: Opaque) {
    deeds::begins(node);
    dice::one_action(|| action_run(node, exec, frame));
}

/// X4's action itself, see `action_dispatch`.
fn action_run(node: Opaque, exec: Opaque, frame: Opaque) {
    let original = c_api::execute_of(node);
    if c_api::stats_active() != 0
        && c_api::boot_phase() == PHASE_RUNNING
        && os::thread_id() == c_api::ui_thread()
        && c_api::boot_options() & OPTION_NPC_DIAG != 0
    {
        let context = TriggerScope(x4::Cell::new([0; 72]));
        c_api::trigger_action_begin(&context, node, exec);
        c_api::npc_action_observe(original, node, exec, frame);
        c_api::trigger_action_end(&context);
    } else {
        c_api::npc_action_observe(original, node, exec, frame);
    }
}

/// X4's word back when ours is installed: 1 when it is (or nothing was installed), 0 when the word held neither
/// (C's nested_action_restore).
pub fn restore() -> bool {
    if c_api::installed() == 0 {
        return true;
    }
    let restored = c_api::swap_back();
    c_api::set_restored(restored);
    if restored {
        c_api::set_installed(0);
    }
    restored
}

/// The call aimed at the thunk slot when the CPU has a 16-byte CAS, the NPC layout and ExecState_Run's bytes are
/// pinned and the slot is ready and in reach (C's nested_action_install).
pub fn install() -> bool {
    if !os::cpu_has_cmpxchg16b() || !c_api::layout_pinned() || !pin_ok(&exec_state::function::RUN) {
        return false;
    }
    let word = image::address(exec_state::proposed::site::RUN_ACTION_CALL_SITE.rva);
    // C's `thunk + 1024` (no page yet: out of reach).
    let Some(code) = ACTION_THUNK.code() else { return false };
    let distance = patch::rel32(word.offset(CALL_AT), code.address());
    if i32::try_from(distance).is_err() {
        return false;
    }
    if !ACTION_THUNK.ready() {
        return false;
    }
    let original = word.load_plain::<[u8; WORD_BYTES]>();
    let mut patched = original;
    patched[CALL_AT..CALL_AT + CALL_BYTES].copy_from_slice(&patch::call_bytes(distance));
    patched[CALL_AT + CALL_BYTES] = NOP;
    c_api::set_original(original);
    c_api::set_patched(patched);
    if !c_api::swap_in() {
        return false;
    }
    c_api::set_installed(1);
    true
}

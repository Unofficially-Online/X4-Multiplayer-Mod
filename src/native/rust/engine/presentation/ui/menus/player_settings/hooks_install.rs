//! The hooks in: the stubs written on the near page, their unwind entries, then each entry's jump by one 16-byte
//! compare-and-swap; all of them or none. The pass keeps them in every tick.
use x4::patch::{self, UnwindOp};
use x4::register::Register;

use super::c_api;
use super::hooks_restore::{fail, uninstall};
use super::hooks_verify::{Entry, entry_of, hook_rva, intact};
use super::state::STATE;
use super::stubs_encode::{avail_tramp, stub};
use super::tables_write::refresh;
use super::types::{
    AVAIL_TRAMP_AT, HOOK_AVAIL_THEMES, HOOK_CLOTHING, HOOK_ILLEGAL, HOOK_PAINT, HOOK_REPAINT, HOOKS, STUB,
};

/// A whole reader's stub: push r9, r10, r11, sub rsp 0x80.
const WHOLE: [UnwindOp; 4] = [
    UnwindOp::push(2, Register::R9),
    UnwindOp::push(4, Register::R10),
    UnwindOp::push(6, Register::R11),
    UnwindOp::alloc(13, 0x80),
];
/// The clothing choice's stub: push rcx, rdx, r8, r9, sub rsp 0x28.
const CHOICE: [UnwindOp; 5] = [
    UnwindOp::push(1, Register::Rcx),
    UnwindOp::push(2, Register::Rdx),
    UnwindOp::push(4, Register::R8),
    UnwindOp::push(6, Register::R9),
    UnwindOp::alloc(10, 0x28),
];
/// A getter's argument stub: push rcx, rdx, r8, r9, sub rsp 0x68.
const ARGUMENT: [UnwindOp; 5] = [
    UnwindOp::push(1, Register::Rcx),
    UnwindOp::push(2, Register::Rdx),
    UnwindOp::push(4, Register::R8),
    UnwindOp::push(6, Register::R9),
    UnwindOp::alloc(10, 0x68),
];

/// The stubs' unwind entries: each stub is jumped to from its function's first byte (the caller's return address
/// on top) and calls us from the page; its pushes and stack allocation are registered (pss_unwind).
pub fn unwind() -> bool {
    (0..HOOKS).all(|hook| {
        let ops: &[UnwindOp] = if hook == HOOK_PAINT
            || hook == HOOK_ILLEGAL
            || hook == HOOK_REPAINT
            || hook == HOOK_AVAIL_THEMES
        {
            &WHOLE
        } else if hook == HOOK_CLOTHING {
            &CHOICE
        } else {
            &ARGUMENT
        };
        let begin = c_api::page_offset(STUB * hook);
        patch::add_unwind(c_api::image_base(), c"player_settings", begin, STUB, hook_rva(hook), ops)
    })
}

/// The stubs, their unwind entries, then the entries' jumps; all of them or none (pss_install).
pub fn install() -> bool {
    if STATE.page.get().is_null() {
        STATE.page.set(c_api::alloc_page());
    }
    let Some(page) = c_api::page() else {
        return false;
    };
    if (0..HOOKS).any(|hook| entry_of(hook) != Entry::X4) {
        return false;
    }
    let written = page.write(|code| {
        let mut ok = true;
        for hook in 0..HOOKS {
            ok &= code.copy(STUB * hook, &stub(hook));
            let site = x4::image::address_in(c_api::image_base(), hook_rva(hook));
            let rel = patch::rel32(site, c_api::page_offset(STUB * hook));
            STATE.patched.set_at(hook as usize, patch::jump_bytes(rel));
        }
        ok &= code.copy(AVAIL_TRAMP_AT, &avail_tramp());
        ok
    });
    if !written || !unwind() {
        return false;
    }
    STATE.restored.set(0);
    STATE.installed.set(1);
    for hook in 0..HOOKS {
        let patched = STATE.patched.at(hook as usize);
        if !patch::swap_block(c_api::image_base(), hook_rva(hook), &c_api::hook_original(hook), &patched) {
            uninstall();
            return false;
        }
        STATE.done.set(STATE.done.get() | 1 << hook);
    }
    true
}

/// The faction family's pass, every tick on the frame thread between frames: false stops, with uifac_why =
/// pss_why (pss_pass). A scope left open, the stop tick, the install, the check, then the slots' factions.
pub fn pass(tick: u64) -> bool {
    if STATE.armed.get() == 0 {
        return true;
    }
    if STATE.swap.depth.get() != 0 {
        super::scopes_restore::unwind_all();
        return fail(c"player_settings_scope_open");
    }
    if tick > c_api::pilot_stop() {
        if STATE.installed.get() != 0 {
            uninstall();
            if STATE.restored.get() == 0 {
                return fail(c"player_settings_restore");
            }
            STATE.stage.set(x4::CText::of(c"stopped"));
        }
        c_api::set_present_hook(0);
        return true;
    }
    if STATE.installed.get() == 0 {
        if !install() {
            return fail(c"player_settings_install");
        }
        STATE.stage.set(x4::CText::of(c"live"));
    } else if !intact() {
        return fail(c"player_settings_hook_lost");
    }
    refresh();
    true
}

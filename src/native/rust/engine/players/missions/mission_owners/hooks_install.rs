//! The hooks: a page near the image with the jump to the constructor's hook and X4's two root-instance calls
//! re-pointed at it; then the MD scheduler's three kinds that ran in no frame (a cue's delayed actions, a pending
//! state, a forced cue) made frames: kinds 3 and 4 by re-pointing their calls, kind 2 by a stub at the branch
//! that leads to its call. Armed on the frame thread (MD runs there, so no call is inside a site now); a build
//! that differs keeps X4's calls.
use x4::data::{cue, md_scheduler};
use x4::facts::{Function, Site};
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, CText, image, pin_ok};

use super::active_apply;
use super::c_api::{self, image_base};
use super::faction_apply;
use super::frames_resolve;
use super::hold_apply;
use super::hooks_restore;
use super::pay_apply;
use super::roots_latch::{CreateFn, create_hook};
use super::state::{STATE, count};
use super::types::{
    CALL_OPCODE, CREATE_NO_PARENT, CREATE_SITES, CREATE_STUB_ROOM, FACTION_CONST_ARGUMENT,
    FACTION_CONST_SITE, FACTION_CONST_STUB, FACTION_CONST_TARGET, FACTION_EXPR_BACK, FACTION_EXPR_BYTES,
    FACTION_EXPR_ORIGINAL, FACTION_EXPR_SITE, FACTION_EXPR_STUB, FACTION_EXPR_STUB_BYTES,
    FACTION_EXPR_STUB_ROOM, FACTION_VALUE_TAG, PAGE_BYTES, REACH_MARGIN, REMOVE_NOTIFY_ARGUMENT,
    REMOVE_NOTIFY_SITE, REMOVE_NOTIFY_STUB, REMOVE_NOTIFY_TARGET, SCHED_BRANCH, SCHED_BRANCH_STUB_BYTES,
    SCHED_BRANCH_STUB_ROOM, SCHED_CALL_STUB_ROOM, SCHED_CUE_ARGUMENT, SCHED_SITES, SCHED_STUBS, SITE_BYTES,
};

/// `U::Mission::NotifyRemoved(mission, kind, text, is_active)`.
type RemoveNotifyFn = extern "C" fn(Address, u32, Address, u8);

/// Suppress foreign mission completion/failure/aborted HUD banners on clients that do not own the mission.
extern "C" fn remove_notify_hook(mission: Address, kind: u32, text: Address, is_active: u8) {
    if !active_apply::remove_notify_keep(mission) {
        count(&STATE.counts.remove_notify_held);
        return;
    }
    let native: RemoveNotifyFn =
        image::address(REMOVE_NOTIFY_TARGET).as_c_fn().expect("U::Mission::NotifyRemoved");
    native(mission, kind, text, is_active);
}

/// `Scripts::Value::Copy(out, src)`.
type ValueCopyFn = extern "C" fn(Address, Address);
/// Expression literal faction-pointer resolver.
type FactionLiteralFn = extern "C" fn(usize) -> usize;

/// Rewrite a constant-folded `faction.player` literal pushed inside `Scripts::Expression_Evaluate`.
extern "C" fn faction_literal_hook(value: usize) -> usize {
    faction_apply::faction_literal(value)
}

/// Wrap `Scripts::Value_Evaluate`'s constant copy (`Value::Copy`) to substitute `faction.player` in split-company
/// slot 2..N mission scopes.
extern "C" fn faction_const_copy_hook(out: Address, src: Address) {
    let native: ValueCopyFn = image::address(FACTION_CONST_TARGET).as_c_fn().expect("Value::Copy");
    native(out, src);
    if !out.is_null() && out.load_plain::<u32>() == FACTION_VALUE_TAG {
        let current = out.offset(8).load_plain::<usize>();
        let resolved = faction_apply::faction_literal(current);
        if resolved != current {
            out.offset(8).store_plain(resolved);
        }
    }
}

/// Encoded stub for `Scripts::Expression_Evaluate`'s literal push (`0xc97e26`): fast inline tag test (`0x49`),
/// only calling `faction_literal_hook` for faction-typed literals.
fn faction_expr_stub_bytes() -> [u8; FACTION_EXPR_STUB_BYTES] {
    let back = image::address(FACTION_EXPR_BACK).value() as u64;
    let hook = Code::of::<FactionLiteralFn>(faction_literal_hook).address().value() as u64;
    let mut stub = [0u8; FACTION_EXPR_STUB_BYTES];
    // mov eax, [rdi]; mov [r14], eax; mov rcx, [rdi+8]; cmp eax, 0x49; je +0x12
    stub[..14].copy_from_slice(&[
        0x8b,
        0x07,
        0x41,
        0x89,
        0x06,
        0x48,
        0x8b,
        0x4f,
        0x08,
        0x83,
        0xf8,
        FACTION_VALUE_TAG as u8,
        0x74,
        0x12,
    ]);
    // fast path: mov [r14+8], rcx; jmp back
    stub[14..18].copy_from_slice(&[0x49, 0x89, 0x4e, 0x08]);
    stub[18..32].copy_from_slice(&absolute_jump(back));
    // slow path (tag == 0x49): mov rax, hook; call rax; mov [r14+8], rax; mov eax, 0x49; jmp back
    stub[32..34].copy_from_slice(&[0x48, 0xb8]);
    stub[34..42].copy_from_slice(&hook.to_le_bytes());
    stub[42..44].copy_from_slice(&[0xff, 0xd0]);
    stub[44..48].copy_from_slice(&[0x49, 0x89, 0x46, 0x08]);
    stub[48..53].copy_from_slice(&[0xb8, FACTION_VALUE_TAG as u8, 0x00, 0x00, 0x00]);
    stub[53..67].copy_from_slice(&absolute_jump(back));
    stub
}

/// Optional install of the constant-folded `faction.player` hooks (`Expression_Evaluate` + `Value_Evaluate`)
/// on `mpp_page`.
fn faction_literal_install() {
    let Some(page) = c_api::page() else {
        return;
    };
    if STATE.faction_expr_installed.get() == 0 && image::bytes_are(FACTION_EXPR_SITE, &FACTION_EXPR_ORIGINAL)
    {
        let stub = faction_expr_stub_bytes();
        let ok = page.write(|code| {
            code.fill_int3(FACTION_EXPR_STUB, FACTION_EXPR_STUB_ROOM) && code.copy(FACTION_EXPR_STUB, &stub)
        }) && patch::add_unwind(
            image_base(),
            c"mission_owners faction_expr",
            STATE.page.get().offset(FACTION_EXPR_STUB as usize),
            FACTION_EXPR_STUB_ROOM,
            FACTION_EXPR_SITE,
            &[],
        );
        if ok {
            let at = image::address(FACTION_EXPR_SITE);
            let to = page.address_at(FACTION_EXPR_STUB).expect("faction_expr stub");
            let jmp = patch::jump_bytes(patch::rel32(at, to));
            let mut patched = [0x90u8; FACTION_EXPR_BYTES];
            patched[..SITE_BYTES].copy_from_slice(&jmp);
            STATE.faction_expr_original.set(FACTION_EXPR_ORIGINAL);
            STATE.faction_expr_patched.set(patched);
            if patch::write_code(at, &patched) {
                STATE.faction_expr_installed.set(1);
            }
        }
    }
    if STATE.faction_const_installed.get() == 0 {
        let at = image::address(FACTION_CONST_SITE);
        let mut bytes = [0u8; SITE_BYTES];
        let mut before_bytes = [0u8; 3];
        if at.read_into(&mut bytes)
            && bytes[0] == CALL_OPCODE
            && before(at, 3).read_into(&mut before_bytes)
            && before_bytes == FACTION_CONST_ARGUMENT
        {
            let rel = i32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
            if image::rel(FACTION_CONST_SITE + SITE_BYTES as u32, rel) == FACTION_CONST_TARGET {
                let hook = Code::of::<ValueCopyFn>(faction_const_copy_hook);
                if page.write(|code| {
                    code.fill_int3(FACTION_CONST_STUB, SCHED_CALL_STUB_ROOM)
                        && code.jump(FACTION_CONST_STUB, hook)
                }) {
                    let to = page.address_at(FACTION_CONST_STUB).expect("faction_const stub");
                    let patched = patch::call_bytes(patch::rel32(at, to));
                    STATE.faction_const_original.set(bytes);
                    STATE.faction_const_patched.set(patched);
                    if patch::write_code(at, &patched) {
                        STATE.faction_const_installed.set(1);
                    }
                }
            }
        }
    }
}

/// Optional install of the `MissionManager::RemoveMission` HUD notification filter on `mpp_page`.
fn remove_notify_install() {
    if STATE.remove_notify_installed.get() != 0 {
        return;
    }
    let Some(page) = c_api::page() else {
        return;
    };
    let at = image::address(REMOVE_NOTIFY_SITE);
    let mut bytes = [0u8; SITE_BYTES];
    let mut before_bytes = [0u8; 3];
    if !at.read_into(&mut bytes)
        || bytes[0] != CALL_OPCODE
        || !before(at, 3).read_into(&mut before_bytes)
        || before_bytes != REMOVE_NOTIFY_ARGUMENT
    {
        return;
    }
    let rel = i32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
    if image::rel(REMOVE_NOTIFY_SITE + SITE_BYTES as u32, rel) != REMOVE_NOTIFY_TARGET {
        return;
    }
    let hook = Code::of::<RemoveNotifyFn>(remove_notify_hook);
    if !page.write(|code| {
        code.fill_int3(REMOVE_NOTIFY_STUB, SCHED_CALL_STUB_ROOM) && code.jump(REMOVE_NOTIFY_STUB, hook)
    }) {
        return;
    }
    let to = page.address_at(REMOVE_NOTIFY_STUB).expect("remove_notify stub");
    let patched = patch::call_bytes(patch::rel32(at, to));
    STATE.remove_notify_original.set(bytes);
    STATE.remove_notify_patched.set(patched);
    if patch::write_code(at, &patched) {
        STATE.remove_notify_installed.set(1);
    }
}

/// A scheduler routine's prototype (the cue).
type CueFn = extern "C" fn(Address);

/// X4's two calls that make root instances (no parent), the hook's sites.
const CREATE_CALLS: [&Site; CREATE_SITES] =
    [&cue::site::CHECK_CONDITIONS_CREATE_ROOT, &cue::site::FORCE_CREATE_ROOT];
/// The scheduler's sites: kind 2's branch, kind 3's call (a pending state), kind 4's call (a forced cue).
const SCHED_CALLS: [&Site; SCHED_SITES] = [
    &md_scheduler::proposed::site::UPDATE_KIND2_BRANCH,
    &md_scheduler::site::UPDATE_APPLY_PENDING_STATE_CALL,
    &md_scheduler::site::UPDATE_FORCE_CALL,
];
/// X4's routine each kind calls: the cue's delayed actions, its pending state, its forced run.
const SCHED_ROUTINES: [&Function; SCHED_SITES] =
    [&cue::function::RUN_ACTIONS, &cue::function::APPLY_PENDING_STATE, &cue::function::FORCE];

/// `n` bytes before `at` (C's pointer minus n).
fn before(at: Address, n: usize) -> Address {
    at.offset(n.wrapping_neg())
}

/// `jmp [rip+0]; dq to` (C's pview_abs_jump bytes).
fn absolute_jump(to: u64) -> [u8; 14] {
    let mut bytes = [0xff, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    bytes[6..].copy_from_slice(&to.to_le_bytes());
    bytes
}

/// X4's call of kind i as a frame of the cue; the cue may be gone after the call: the code alone says what to
/// leave (mpp_sched_run).
fn sched_run(i: usize, cue_at: Address) {
    if i == 0 && hold_apply::back(2, cue_at) {
        return; // behind a load, its player does not sit yet: the next step
    }
    STATE.counts.sched_calls[i].fetch_add(1, x4::Ordering::SeqCst);
    let code = frames_resolve::frame_enter(cue_at);
    SCHED_ROUTINES[i].as_c_fn::<CueFn>()(cue_at);
    frames_resolve::frame_leave(code);
}

/// Kind 2's hook: a cue's delayed actions (mpp_sched_actions).
extern "C" fn sched_actions(cue_at: Address) {
    sched_run(0, cue_at);
}

/// Kind 3's hook: a cue's pending state (mpp_sched_state).
extern "C" fn sched_state(cue_at: Address) {
    sched_run(1, cue_at);
}

/// Kind 4's hook: a forced cue (mpp_sched_force).
extern "C" fn sched_force(cue_at: Address) {
    sched_run(2, cue_at);
}

/// The call at `site` as X4 has it: `call rel32` to `target`, after the argument bytes `argument` found
/// `back` bytes before the call (read_local reads).
fn call_is(site: &Site, argument: &[u8], back: usize, target: u32) -> bool {
    let at = image::address(site.rva);
    let mut bytes = [0u8; SITE_BYTES];
    let mut found = [0u8; 9];
    if !at.read_into(&mut bytes) || bytes[0] != CALL_OPCODE || !before(at, back).read_into(&mut found[..back])
    {
        return false;
    }
    if found[..argument.len()] != *argument {
        return false;
    }
    let rel = i32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
    image::rel(site.rva + SITE_BYTES as u32, rel) == target
}

/// The constructor's head, and the two calls as X4 has them, each after the argument "no parent"
/// (mpp_create_pins).
pub fn create_pins() -> bool {
    pin_ok(&cue::function::CREATE_INSTANCE)
        && CREATE_CALLS
            .iter()
            .all(|site| call_is(site, &CREATE_NO_PARENT, 9, cue::function::CREATE_INSTANCE.rva))
}

/// The dispatch block as X4 has it, the branch, and each call as `mov rcx,rsi; call <its routine>`
/// (mpp_sched_pins).
fn sched_pins() -> bool {
    if !pin_ok(&md_scheduler::proposed::pin::UPDATE_DISPATCH)
        || !image::bytes_are(SCHED_CALLS[0].rva, &SCHED_BRANCH)
    {
        return false;
    }
    (1..SCHED_SITES).all(|i| call_is(SCHED_CALLS[i], &SCHED_CUE_ARGUMENT, 3, SCHED_CALLS[i].target))
}

/// A page near the constructor within reach of a rel32 (C's search: 64 KiB steps, below first).
fn find_page() -> Option<CodePage<PAGE_BYTES>> {
    let anchor = cue::function::CREATE_INSTANCE.entry().value() as i64;
    CodePage::<PAGE_BYTES>::near(&cue::function::CREATE_INSTANCE, |page| {
        let start = page.address_at(0).map_or(0, |at| at.value() as i64);
        let d = start.wrapping_sub(anchor);
        d > i64::from(i32::MIN) + REACH_MARGIN && d < i64::from(i32::MAX) - REACH_MARGIN
    })
}

/// Our bytes and X4's at each site, as written (C's memcpy of X4's 5 bytes, then `op rel32` to `to`).
fn site_bytes(site: &Site, opcode_call: bool, to: Address) -> ([u8; SITE_BYTES], [u8; SITE_BYTES]) {
    let original = image::bytes_in::<SITE_BYTES>(image_base(), site.rva);
    let rel = patch::rel32(image::address(site.rva), to);
    let patched = if opcode_call { patch::call_bytes(rel) } else { patch::jump_bytes(rel) };
    (original, patched)
}

/// The page with the jump to the constructor's hook, and the two calls re-pointed; false and why
/// (mpp_hook_install).
pub fn hook_install() -> bool {
    let installed = STATE.site_installed.get();
    if installed[0] != 0 && installed[1] != 0 {
        return true;
    }
    if !x4::gate::on_frame_thread() {
        STATE.hook_why.set(CText::of(c"thread"));
        return false;
    }
    if !create_pins() {
        STATE.hook_why.set(CText::of(c"pins"));
        return false;
    }
    if c_api::page().is_none() {
        let Some(found) = find_page() else {
            STATE.hook_why.set(CText::of(c"page"));
            return false;
        };
        c_api::set_page(found);
    }
    let page = c_api::page().expect("mpp_page");
    let hook = Code::of::<CreateFn>(create_hook);
    if !page.write(|code| code.fill_int3(0, CREATE_STUB_ROOM) && code.jump(0, hook)) {
        STATE.hook_why.set(CText::of(c"page_protect"));
        return false;
    }
    let to = page.address_at(0).expect("the page's start");
    for (i, site) in CREATE_CALLS.iter().enumerate() {
        let (original, patched) = site_bytes(site, true, to);
        STATE.site_original.set_at(i, original);
        STATE.site_patched.set_at(i, patched);
    }
    for (i, site) in CREATE_CALLS.iter().enumerate() {
        if !patch::write_code(image::address(site.rva), &STATE.site_patched.at(i)) {
            hooks_restore::hook_uninstall();
            STATE.hook_why.set(CText::of(c"site_write"));
            return false;
        }
        STATE.site_installed.set_at(i, 1);
    }
    remove_notify_install();
    faction_literal_install();
    pay_apply::install();
    true
}

/// Kind 2's stub: kind 2 calls the hook, then the loop; any other kind does X4's next test and goes back
/// (mpp_sched_branch_stub's bytes).
pub fn branch_stub_bytes() -> [u8; SCHED_BRANCH_STUB_BYTES] {
    let hook = Code::of::<CueFn>(sched_actions).address().value() as u64;
    let mut stub = [0u8; SCHED_BRANCH_STUB_BYTES];
    // jne +0x1e; mov rcx, rsi; mov rax, <hook>; call rax; nop (a jmp right behind the call reads as a function's end
    // in Wine's unwinder: x4/unwind.h)
    stub[..7].copy_from_slice(&[0x75, 0x1e, 0x48, 0x8b, 0xce, 0x48, 0xb8]);
    stub[7..15].copy_from_slice(&hook.to_le_bytes());
    stub[15..18].copy_from_slice(&[0xff, 0xd0, 0x90]);
    stub[18..32]
        .copy_from_slice(&absolute_jump(image::address(md_scheduler::proposed::UPDATE_LOOP).value() as u64));
    // sub ecx, 1 (X4's next test), then back
    stub[32..35].copy_from_slice(&[0x83, 0xe9, 0x01]);
    stub[35..49].copy_from_slice(&absolute_jump(
        image::address(md_scheduler::proposed::UPDATE_KIND2_BRANCH_BACK).value() as u64,
    ));
    stub
}

/// Kind 2's stub calls in the scheduler's frame, so it needs an unwind entry; the other two only jump
/// (mpp_sched_unwind).
pub fn sched_unwind() -> bool {
    patch::add_unwind(
        image_base(),
        c"mission_owners schedule",
        STATE.page.get().offset(SCHED_STUBS as usize),
        SCHED_BRANCH_STUB_ROOM,
        SCHED_CALLS[0].rva,
        &[],
    )
}

/// The page offset of kind i's stub: kind 2's at SCHED_STUBS, then 32 bytes for each call after its 64.
fn sched_stub_offset(i: usize) -> u32 {
    SCHED_STUBS + if i != 0 { SCHED_CALL_STUB_ROOM + SCHED_CALL_STUB_ROOM * i as u32 } else { 0 }
}

/// Install the scheduler's three calls, all or none; how many are in (mpp_sched_arm).
pub fn sched_arm() -> i32 {
    if STATE.sched_installed.at(0) != 0 {
        return SCHED_SITES as i32;
    }
    let Some(page) = c_api::page() else {
        return 0;
    };
    if c_api::armed() == 0 || !x4::gate::on_frame_thread() || !sched_pins() {
        return 0;
    }
    let stub = branch_stub_bytes();
    let written = page.write(|code| {
        code.fill_int3(SCHED_STUBS, SCHED_BRANCH_STUB_ROOM + SCHED_CALL_STUB_ROOM * 2)
            && code.copy(SCHED_STUBS, &stub)
            && code.jump(sched_stub_offset(1), Code::of::<CueFn>(sched_state))
            && code.jump(sched_stub_offset(2), Code::of::<CueFn>(sched_force))
    });
    if !written || !sched_unwind() {
        return 0;
    }
    for (i, site) in SCHED_CALLS.iter().enumerate() {
        let to = page.address_at(sched_stub_offset(i)).expect("a stub on the page");
        let (original, patched) = site_bytes(site, i != 0, to);
        STATE.sched_original.set_at(i, original);
        STATE.sched_patched.set_at(i, patched);
    }
    for (i, site) in SCHED_CALLS.iter().enumerate() {
        if !patch::write_code(image::address(site.rva), &STATE.sched_patched.at(i)) {
            hooks_restore::sched_uninstall();
            return 0;
        }
        STATE.sched_installed.set_at(i, 1);
    }
    SCHED_SITES as i32
}

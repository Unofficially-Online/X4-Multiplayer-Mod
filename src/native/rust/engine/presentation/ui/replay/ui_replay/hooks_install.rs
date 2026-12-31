//! The replay's code page and its jumps into X4 (C's ui_replay/install.h, first half): the page near the image, a
//! stride per hook (X4's first bytes, the jump back behind them, the jump to the hook's wrapper) and per soft target
//! site (the call of the site's block), the site strides' unwind entries, and the five-byte jumps into the strides:
//! install, check, take back.
use x4::patch::{self, CodePage};
use x4::{Address, image};

use super::c_api;
use super::state::{Patch, STATE};
use super::types::{HOOKS, PAGE_BYTES, SITES, STRIDE, STUB, family, hook, site};

/// `jmp [rip+0]` before an absolute jump's 8-byte target (C's pview_abs_jump).
const JUMP_HEAD: [u8; 6] = [0xff, 0x25, 0, 0, 0, 0];
/// `mov rax, imm64` before its 8-byte value (C's pview_mov_rax).
const MOV_RAX: [u8; 2] = [0x48, 0xb8];
/// `int3`: what fills a stride's unused bytes.
const INT3: u8 = 0xcc;
/// `jmp rel32`: the entry and site patches.
const JMP_REL32: u8 = 0xe9;
/// The patch's bytes at an entry or a site.
const PATCH_BYTES: usize = 5;
/// The clear block's head again in its stride: mov rbx,rax; test rax,rax; jne over the 14-byte jump that follows.
const CLEAR_HEAD: [u8; 8] = [0x48, 0x8b, 0xd8, 0x48, 0x85, 0xc0, 0x75, 0x0e];
/// `mov rcx,rbx`: the component, the block's first argument.
const MOV_RCX_RBX: [u8; 3] = [0x48, 0x89, 0xd9];
/// `mov rdx,r13`: the element, the set block's second argument.
const MOV_RDX_R13: [u8; 3] = [0x4c, 0x89, 0xea];
/// The label's block: again: cmp esi,1000; jb test; sub esi,1000; jmp again; test: cmp esi,24; ja over the 14-byte jump
/// that follows (the point's number without its company's thousands, then X4's own test).
const LABEL_NUMBER: [u8; 21] = [
    0x81, 0xfe, 0xe8, 0x03, 0x00, 0x00, 0x72, 0x08, 0x81, 0xee, 0xe8, 0x03, 0x00, 0x00, 0xeb, 0xf0, 0x83, 0xfe,
    0x18, 0x77, 0x0e,
];
/// `call rax; nop`: a jmp right behind the call reads as a function's end in Wine's unwinder (x4/unwind.h).
const CALL_RAX: [u8; 3] = [0xff, 0xd0, 0x90];
/// A stride's bytes.
const STRIDE_BYTES: usize = STRIDE as usize;
/// How far from the image's middle the page is searched (C's 0x70000000).
const SEARCH_SPAN: usize = 0x7000_0000;
/// The room a stride keeps inside a rel32's reach (C's 0x10000).
const REACH_MARGIN: i64 = 0x1_0000;
/// The unwind entries' name (C's "ui_replay target").
const UNWIND_NAME: &core::ffi::CStr = c"ui_replay target";

/// One stride's bytes as C writes them on the page: `int3` over all of it, then the pieces.
struct StrideBytes {
    /// The stride.
    bytes: [u8; STRIDE_BYTES],
    /// Where the next piece goes.
    at: usize,
}

impl StrideBytes {
    /// A stride of `int3` (C's memset 0xcc).
    fn new() -> Self {
        Self { bytes: [INT3; STRIDE_BYTES], at: 0 }
    }

    /// `piece` at the current place (C's memcpy and its `n +=`).
    fn put(&mut self, piece: &[u8]) {
        self.bytes[self.at..self.at + piece.len()].copy_from_slice(piece);
        self.at += piece.len();
    }

    /// `jmp [rip+0]; dq to` at the current place (C's pview_abs_jump).
    fn jump(&mut self, to: Address) {
        self.put(&JUMP_HEAD);
        self.put(&(to.value() as u64).to_le_bytes());
    }

    /// `mov rax, value` at the current place (C's pview_mov_rax).
    fn mov_rax(&mut self, value: Address) {
        self.put(&MOV_RAX);
        self.put(&(value.value() as u64).to_le_bytes());
    }
}

/// Whether hook `i` is installed: ui_compslot's two performs while it wants them, the others when their family is
/// armed (none = always; C's uirep_hook_used).
pub fn hook_used(i: u32) -> bool {
    if i == hook::CS_SINGLE || i == hook::CS_MULTI {
        return c_api::compslot_hooks_wanted();
    }
    let wanted = c_api::hook_family(i);
    wanted == 0 || c_api::families() & wanted != 0
}

/// The page's address (0 without one; C's uirep_page).
fn page_start() -> usize {
    STATE.install.page.get().map_or(0, |page| page.address_at(0).expect("page start").value())
}

/// Hook `i`'s stride (C's uirep_stride: the page plus the stride, whatever the page).
pub fn stride(i: u32) -> Address {
    Address::new(page_start().wrapping_add(STRIDE_BYTES * i as usize))
}

/// Whether site `i` is patched: its family is armed, the queue's for the label, else the soft target's (C's uirep_site_used).
fn site_used(i: u32) -> bool {
    let wanted = if i == site::POINT_LABEL { family::QUEUE } else { family::TARGET };
    c_api::families() & wanted != 0
}

/// Site `i`'s stride, behind the hooks' (C's uirep_site_stride).
pub fn site_stride(i: u32) -> Address {
    stride(HOOKS + i)
}

/// A page near the image that every stride reaches from the code between the two reach RVAs (C's uirep_alloc_page:
/// a new page on every call; None when none).
pub fn page_alloc() -> Option<CodePage<PAGE_BYTES>> {
    let base = c_api::pnat_base();
    CodePage::<PAGE_BYTES>::near_in(base, c_api::page_near_rva(), SEARCH_SPAN, |page| {
        let start = page.address_at(0).expect("page start").value() as i64;
        let low = start.wrapping_sub(image::address_in(base, c_api::reach_low_rva()).value() as i64);
        let high = start.wrapping_sub(image::address_in(base, c_api::reach_high_rva()).value() as i64);
        let inside =
            |d: i64| d > i64::from(i32::MIN) + REACH_MARGIN && d < i64::from(i32::MAX) - REACH_MARGIN;
        inside(low) && inside(high)
    })
}

// The frame is X4's, aligned, with its shadow space; rbx, r13 and rdi (zero) survive the block's call.
/// Site `i`'s stride and its length: the clear block's head and jump to the stock error path, `mov rcx,rbx`, the set
/// block's `mov rdx,r13`, the call of the block's function, the jump back behind the site; the label's own
/// block (C's uirep_write_site).
pub fn site_bytes(i: u32) -> ([u8; STRIDE_BYTES], u32) {
    let base = c_api::pnat_base();
    let call = if i == site::TARGET_SET { c_api::target_set_code() } else { c_api::target_clear_code() };
    let mut stride = StrideBytes::new();
    if i == site::POINT_LABEL {
        stride.put(&LABEL_NUMBER);
        stride.jump(image::address_in(base, c_api::site_resume(i)));
        stride.jump(image::address_in(base, c_api::label_numbered_rva()));
        return (stride.bytes, stride.at as u32);
    }
    if i == site::TARGET_CLEAR {
        stride.put(&CLEAR_HEAD);
        stride.jump(image::address_in(base, c_api::clear_error_rva()));
    }
    stride.put(&MOV_RCX_RBX);
    if i == site::TARGET_SET {
        stride.put(&MOV_RDX_R13);
    }
    stride.mov_rax(call);
    stride.put(&CALL_RAX);
    stride.jump(image::address_in(base, c_api::site_resume(i)));
    (stride.bytes, stride.at as u32)
}

/// Hook `i`'s stride: X4's first bytes (as they run there), the jump back behind them, and at the stub the jump to the hook's wrapper
/// (C's uirep_write_hook).
fn hook_bytes(i: u32) -> [u8; STRIDE_BYTES] {
    let prefix = c_api::hook_prefix(i) as usize;
    let back = image::address_in(c_api::pnat_base(), c_api::hook_rva(i)).offset(prefix);
    let mut stride = StrideBytes::new();
    let (copy, length) = c_api::hook_copy(i);
    stride.put(&copy[..length]);
    stride.jump(back);
    stride.at = STUB as usize;
    stride.jump(c_api::hook_wrapper(i));
    stride.bytes
}

/// The site strides' unwind entries: each runs in its site's frame (jumped to) and moves no stack to its call (C's
/// uirep_unwind).
fn unwind() -> bool {
    (0..SITES).all(|i| {
        patch::add_unwind(c_api::pnat_base(), UNWIND_NAME, site_stride(i), STRIDE, c_api::site_rva(i), &[])
    })
}

/// Five bytes at `rva` from `expected` to `value` by one compare-and-swap of their 16-byte block (C's uirep_write:
/// pview_cas).
fn write(rva: u32, expected: &[u8], value: &Patch) -> bool {
    patch::swap_block(c_api::pnat_base(), rva, &expected[..PATCH_BYTES], value)
}

/// The site holds `bytes` now (C's memcmp of five bytes at X4B(pnat_base, rva)).
fn holds(rva: u32, bytes: &[u8]) -> bool {
    image::bytes_are_in(c_api::pnat_base(), rva, &bytes[..PATCH_BYTES])
}

/// `jmp rel32` from the five bytes at `rva` to `to` (the displacement cut to 32 bits, as C's).
fn jump_patch(rva: u32, to: Address) -> Patch {
    let end = image::address_in(c_api::pnat_base(), rva).offset(PATCH_BYTES);
    let rel = (to.value() as i64).wrapping_sub(end.value() as i64) as i32;
    let d = rel.to_le_bytes();
    [JMP_REL32, d[0], d[1], d[2], d[3]]
}

/// X4's bytes back wherever our jump still is, sites first, last to first; restored when every used entry (and
/// site) holds X4's bytes again, then not installed (C's uirep_uninstall).
pub fn uninstall() {
    super::ui_thread::restore();
    super::handoff::restore();
    super::step_driver::reset();
    super::ui_scope::restore();
    let have_page = STATE.install.page.get().is_some();
    let patched = STATE.install.patched.get();
    let site_patched = STATE.install.site_patched.get();
    for i in (0..SITES).rev() {
        let rva = c_api::site_rva(i);
        if !site_used(i) || !have_page || !holds(rva, &site_patched[i as usize]) {
            continue;
        }
        let bytes = c_api::site_bytes(i);
        write(rva, &site_patched[i as usize], &bytes);
    }
    for i in (0..HOOKS).rev() {
        let rva = c_api::hook_rva(i);
        if !hook_used(i) || !have_page || !holds(rva, &patched[i as usize]) {
            continue;
        }
        let mut bytes = [0u8; PATCH_BYTES];
        bytes.copy_from_slice(&c_api::hook_bytes(i)[..PATCH_BYTES]);
        write(rva, &patched[i as usize], &bytes);
    }
    let mut clean = true;
    for i in 0..HOOKS {
        if hook_used(i) && have_page && !holds(c_api::hook_rva(i), &c_api::hook_bytes(i)) {
            clean = false;
        }
    }
    for i in 0..SITES {
        if site_used(i) && have_page && !holds(c_api::site_rva(i), &c_api::site_bytes(i)) {
            clean = false;
        }
    }
    STATE.restored.set(i32::from(clean));
    if clean {
        STATE.installed.set(0);
    }
}

/// X4's functions the replay calls default to the strides (X4's first bytes, then X4's code), unless a test set
/// them (C's `if (!uirep_fn.x) uirep_fn.x = stride`).
fn functions_default() {
    if !c_api::fn_ui_move_known() {
        c_api::set_fn_ui_move(stride(hook::UI));
    }
    if !c_api::fn_start_known() {
        c_api::set_fn_start(stride(hook::START));
    }
    if !c_api::fn_stop_known() {
        c_api::set_fn_stop(stride(hook::STOP));
    }
    for i in hook::CLEAR..HOOKS {
        if !c_api::fn_forward_known(i) {
            c_api::set_fn_forward(i, stride(i)); // guards and calls
        }
    }
}

/// Check X4's bytes, write the page (found once) and its unwind entries, then jump each used entry (and site) into
/// its stride; a refused jump takes every jump back (C's uirep_install). True when installed.
pub fn install() -> bool {
    if STATE.installed.get() != 0 {
        return true;
    }
    for i in 0..HOOKS {
        let prefix = c_api::hook_prefix(i) as usize;
        if hook_used(i)
            && !image::bytes_are_in(c_api::pnat_base(), c_api::hook_rva(i), &c_api::hook_bytes(i)[..prefix])
        {
            return false;
        }
    }
    if (0..SITES).any(|i| site_used(i) && !holds(c_api::site_rva(i), &c_api::site_bytes(i))) {
        return false;
    }
    let page = match STATE.install.page.get() {
        Some(page) => page,
        None => match page_alloc() {
            Some(page) => {
                STATE.install.page.set(Some(page));
                page
            }
            None => return false,
        },
    };
    let written = page.write(|code| {
        let hooks_ok = (0..HOOKS).all(|i| code.copy(STRIDE * i, &hook_bytes(i)));
        hooks_ok && (0..SITES).all(|i| code.copy(STRIDE * (HOOKS + i), &site_bytes(i).0))
    });
    if !written || !unwind() {
        return false;
    }
    functions_default();
    let mut patched = STATE.install.patched.get();
    for i in 0..HOOKS {
        patched[i as usize] = jump_patch(c_api::hook_rva(i), stride(i).offset(STUB as usize));
    }
    STATE.install.patched.set(patched);
    let mut site_patched = STATE.install.site_patched.get();
    for i in 0..SITES {
        site_patched[i as usize] = jump_patch(c_api::site_rva(i), site_stride(i));
    }
    STATE.install.site_patched.set(site_patched);
    STATE.restored.set(0);
    STATE.installed.set(1);
    for i in 0..HOOKS {
        if hook_used(i) && !write(c_api::hook_rva(i), &c_api::hook_bytes(i), &patched[i as usize]) {
            uninstall();
            STATE.installed.set(0);
            return false;
        }
    }
    for i in 0..SITES {
        if site_used(i) && !write(c_api::site_rva(i), &c_api::site_bytes(i), &site_patched[i as usize]) {
            uninstall();
            STATE.installed.set(0);
            return false;
        }
    }
    super::ui_scope::install(c_api::ui_thread());
    super::handoff::install();
    super::ui_thread::install();
    c_api::codes_installed();
    true
}

/// Installed, and every used entry (and site, with the target family) still jumps into its stride (C's
/// uirep_intact).
pub fn intact() -> bool {
    if STATE.installed.get() == 0 || STATE.install.page.get().is_none() {
        return false;
    }
    let patched = STATE.install.patched.get();
    if (0..HOOKS).any(|i| hook_used(i) && !holds(c_api::hook_rva(i), &patched[i as usize])) {
        return false;
    }
    let site_patched = STATE.install.site_patched.get();
    (0..SITES).all(|i| !site_used(i) || holds(c_api::site_rva(i), &site_patched[i as usize]))
}

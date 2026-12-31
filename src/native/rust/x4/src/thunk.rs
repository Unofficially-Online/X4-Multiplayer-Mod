//! Thunks: the gate's shared thunk page, and register thunks for sites in the middle of X4's code.
//!
//! The thunk page (x4/thunk_page.h, filled once at the gate's start by x4/thunk_emit.h's recipe table) holds a slot
//! per hooked X4 entry: a jump to our code, or X4's copied prologue with a jump back into X4 (the "original" our
//! hook calls) and, for a pair, a dispatch jump to our hook. The table stays C; it names a Rust hook by the C name
//! its c_api export has. A module reaches its slot as `thunk::Slot::at(offset)`: `ready()` before it aims X4's
//! entry at `dispatch()` (or `code()`), `prepare_unwind()` for a slot whose prologue moves the stack, and
//! `original::<F>()` to call X4's function through the copied prologue.
//!
//! `register_thunk!(name, hook)` makes a naked function that saves every volatile register (rax, rcx, rdx, r8-r11,
//! xmm0-xmm5) into a `Registers` record on the stack, calls `hook(&mut Registers)` with the ABI's alignment and
//! shadow space, loads the (possibly changed) record back and returns. A patched `call rel32` at the site reaches
//! it through a stub near X4's code (`patch::Stub`, aimed at `Code::of::<unsafe extern "C" fn()>(name)`). Where a
//! site is a real call of a known signature (most of the gate's hooks), no thunk is needed: an `extern "C" fn` is
//! the target. `register_thunk!(name, hook, when = FLAG)` asks a static `AtomicBool` first and returns at once while it
//! is false: for an entry X4 comes by all the time (`patch::CodeWriter::call_first`). An `extern "C"` hook at an entry
//! is right only where X4's callers keep nothing in the volatile registers; its compiler does so round small leaf
//! functions (0x34e430: ten callers trust r11). Thunks that must jump back into X4 mid-function (no `ret`) or steal bytes stay hand-written per
//! site, in this crate, beside their test.
mod emit;
mod page;
pub(crate) mod registration;
pub mod types;

use core::ffi::c_int;
use core::ptr::NonNull;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::hook::{Code, Target};

/// The thunk page's size (x4/thunk_page.h THUNK_PAGE_SIZE; x4/tests/test_x4_patch.c compares).
pub const PAGE_SIZE: u32 = 4096;

// The C side (src/native/engine/x4/rust_bridge.h, "Patch sites (B4)"): x4/thunk_page.h, thunk_emit.h and
// thunk_unwind.h's own functions.
unsafe extern "C" {
    fn x4c_thunk_page() -> *mut u8;
    fn x4c_thunk_slot_ready(offset: u32) -> c_int;
    fn x4c_thunk_unwind_prepare(offset: u32) -> c_int;
    fn x4c_thunk_dispatch(offset: u32) -> u32;
    fn x4c_thunk_trampoline(offset: u32) -> c_int;
}

/// A slot of the gate's thunk page, by its offset in the page (the recipe table's first column).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Slot {
    offset: u32,
}

impl Slot {
    /// The slot at `offset`; in a `const` an offset outside the page does not compile.
    pub const fn at(offset: u32) -> Self {
        assert!(offset < PAGE_SIZE, "a thunk slot lies inside the page");
        Self { offset }
    }

    /// The slot holds what its recipe emits and the page is ours and execute-read (thunk_slot_ready): checked by
    /// every installer before it aims X4 at the slot.
    pub fn ready(self) -> bool {
        // SAFETY: the C check reads our own page through ReadProcessMemory.
        unsafe { x4c_thunk_slot_ready(self.offset) != 0 }
    }

    /// Register the slot's unwind entry (thunk_unwind_prepare), before X4's entry is aimed at it; false for a slot
    /// without an unwind recipe.
    pub fn prepare_unwind(self) -> bool {
        // SAFETY: the C function checks the slot and registers our own page's entry under its lock.
        unsafe { x4c_thunk_unwind_prepare(self.offset) != 0 }
    }

    /// The slot's first byte: a jump slot's jump to our code, a trampoline's copied prologue. None before the
    /// page exists.
    pub fn code(self) -> Option<Code> {
        // SAFETY: a plain getter of the gate's page pointer.
        let page = NonNull::new(unsafe { x4c_thunk_page() })?;
        // SAFETY: the offset lies inside the page (Slot::at), so the address is non-null.
        Some(Code::at(unsafe { NonNull::new_unchecked(page.as_ptr().add(self.offset as usize)) }.cast()))
    }

    /// A pair's dispatch jump to our hook: where X4's entry jumps. None for another kind or before the page
    /// exists.
    pub fn dispatch(self) -> Option<Code> {
        // SAFETY: a lookup in the C recipe table.
        let dispatch = unsafe { x4c_thunk_dispatch(self.offset) };
        if dispatch == 0 {
            return None;
        }
        Some(self.code()?.offset(dispatch as usize))
    }

    /// X4's function through the slot's copied prologue and jump back: what our hook calls as "the original".
    /// `F` must be the `extern "C" fn` type of the X4 function at the recipe's entry (as `call::function`). None
    /// for a slot that holds no copied prologue, or before the page exists.
    pub fn original<F: Target>(self) -> Option<F> {
        // SAFETY: a lookup in the C recipe table.
        if unsafe { x4c_thunk_trampoline(self.offset) } == 0 {
            return None;
        }
        let code = self.code()?;
        // SAFETY: the recipe copies the prologue of X4's function at its entry and jumps back into it, so the
        // slot is that function; F is its signature (the caller's contract, as for call::function).
        Some(unsafe { F::at(code) })
    }
}

/// The volatile registers at the site, as the thunk saved them.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct Registers {
    pub rax: u64,
    pub rcx: u64,
    pub rdx: u64,
    pub r8: u64,
    pub r9: u64,
    pub r10: u64,
    pub r11: u64,
    pub pad: u64,
    pub xmm: [[u64; 2]; 6],
}

/// A naked thunk `$name` that calls `$hook: extern "C" fn(&mut Registers)` with the site's volatile registers.
#[macro_export]
macro_rules! register_thunk {
    ($name:ident, $hook:path) => {
        $crate::register_thunk!(@emit $name, $hook, [], []);
    };
    ($name:ident, $hook:path, when = $flag:path) => {
        $crate::register_thunk!(
            @emit $name, $hook,
            ["cmp byte ptr [rip + {flag}], 0", "jne 2f", "ret", "2:",],
            [flag = sym $flag,]
        );
    };
    (@emit $name:ident, $hook:path, [$($head:tt,)*], [$($operand:tt)*]) => {
        /// # Safety
        /// Only X4's patched site calls it, with the registers as that site has them.
        #[unsafe(naked)]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name() {
            core::arch::naked_asm!(
                $($head,)*
                // 0xa0 = 8 GPR slots (0x40) + 6 xmm (0x60); +0x28 shadow/alignment: at entry rsp = 8 mod 16.
                "sub rsp, 0xc8",
                "mov [rsp+0x28], rax",
                "mov [rsp+0x30], rcx",
                "mov [rsp+0x38], rdx",
                "mov [rsp+0x40], r8",
                "mov [rsp+0x48], r9",
                "mov [rsp+0x50], r10",
                "mov [rsp+0x58], r11",
                "movdqu [rsp+0x68], xmm0",
                "movdqu [rsp+0x78], xmm1",
                "movdqu [rsp+0x88], xmm2",
                "movdqu [rsp+0x98], xmm3",
                "movdqu [rsp+0xa8], xmm4",
                "movdqu [rsp+0xb8], xmm5",
                "lea rcx, [rsp+0x28]",
                "call {hook}",
                "mov rax, [rsp+0x28]",
                "mov rcx, [rsp+0x30]",
                "mov rdx, [rsp+0x38]",
                "mov r8, [rsp+0x40]",
                "mov r9, [rsp+0x48]",
                "mov r10, [rsp+0x50]",
                "mov r11, [rsp+0x58]",
                "movdqu xmm0, [rsp+0x68]",
                "movdqu xmm1, [rsp+0x78]",
                "movdqu xmm2, [rsp+0x88]",
                "movdqu xmm3, [rsp+0x98]",
                "movdqu xmm4, [rsp+0xa8]",
                "movdqu xmm5, [rsp+0xb8]",
                "add rsp, 0xc8",
                "ret",
                hook = sym $hook,
                $($operand)*
            )
        }
    };
}

/// A naked entry `$name` for X4's 6-byte `call [rax+slot]` rewritten to a 5-byte `call` of it (through a jump on
/// a near page): the return skips X4's leftover 6th byte; `$query: extern "C" fn(object) -> c_int` is asked with
/// X4's object (rcx), X4's argument registers kept around it; 0 makes X4's own virtual call (`jmp [[rcx]+slot]`,
/// rcx..r9 as X4 had them), nonzero answers `al = 1` here (C's pfbody_kill_entry; `slot` is a `facts::Slot`).
/// Entered as X4 calls (rsp 8 mod 16). Its code is `Code::of::<unsafe extern "C" fn()>($name)`.
#[macro_export]
macro_rules! virtual_call_shim {
    ($vis:vis $name:ident, query = $query:path, slot = $slot:expr) => {
        /// # Safety
        /// Only X4's rewritten call site calls it, with X4's object in rcx.
        #[unsafe(naked)]
        $vis unsafe extern "C" fn $name() {
            core::arch::naked_asm!(
                "inc qword ptr [rsp]",
                "push rcx",
                "push rdx",
                "push r8",
                "push r9",
                "sub rsp, 0x28",
                "call {query}",
                "add rsp, 0x28",
                "pop r9",
                "pop r8",
                "pop rdx",
                "pop rcx",
                "test eax, eax",
                "jnz 2f",
                "mov rax, qword ptr [rcx]",
                "jmp qword ptr [rax + {slot}]",
                "2:",
                "mov al, 1",
                "ret",
                query = sym $query,
                slot = const $crate::facts::Slot::offset($slot),
            )
        }
    };
}

/// The demonstration hook the gate test calls through `x4_thunk_demo`: rax = 2*rcx + rdx, xmm0 low = xmm1 low.
pub extern "C" fn demo_hook(registers: &mut Registers) {
    registers.rax = registers.rcx.wrapping_mul(2).wrapping_add(registers.rdx);
    registers.xmm[0][0] = registers.xmm[1][0];
}

register_thunk!(x4_thunk_demo_entry, demo_hook);

/// The second demonstration's flag and the calls of its hook.
#[unsafe(no_mangle)]
pub static x4_thunk_demo_when: AtomicBool = AtomicBool::new(false);
#[unsafe(no_mangle)]
pub static x4_thunk_demo_calls: AtomicU32 = AtomicU32::new(0);

/// It leaves nothing in the volatile registers as it was, as any hook may.
extern "C" fn demo_first(_: &mut Registers) {
    x4_thunk_demo_calls.fetch_add(1, Ordering::Relaxed);
    // SAFETY: only volatile registers change, each named as clobbered.
    unsafe {
        core::arch::asm!(
            "xor ecx, ecx", "xor edx, edx", "xor r8d, r8d", "xor r9d, r9d", "xor r10d, r10d", "xor r11d, r11d",
            "pxor xmm0, xmm0", "pxor xmm1, xmm1", "pxor xmm2, xmm2", "pxor xmm3, xmm3", "pxor xmm4, xmm4",
            "pxor xmm5, xmm5",
            out("rcx") _, out("rdx") _, out("r8") _, out("r9") _, out("r10") _, out("r11") _, out("xmm0") _,
            out("xmm1") _, out("xmm2") _, out("xmm3") _, out("xmm4") _, out("xmm5") _,
            options(nomem, nostack),
        );
    }
}

register_thunk!(x4_thunk_demo_first, demo_first, when = x4_thunk_demo_when);

//! The function wall's machine part (engine `perf/pipe_copy`): X4's functions the UI's Lua calls (its exports through
//! LuaJIT's FFI, its registered Lua C functions) reached through 16-byte stubs of ours. A stub puts its number in eax
//! and jumps to one common entry, which saves the call's registers in a `Call`, asks the engine's decision and then
//! either jumps on to the function the decision names, every argument register as it came and no frame of ours on the
//! stack, or returns the answer the decision left in the `Call`.
use core::sync::atomic::{AtomicUsize, Ordering};

use crate::address::Address;
use crate::hook::Code;

/// Bytes of one stub: `mov eax, number; jmp head`.
pub const STUB: usize = 16;
/// Where the stubs start in their region; the head (`jmp [rip+0]; dq common entry`) lies at 0.
pub const STUBS_AT: usize = 64;
/// Stack arguments (the fifth and later) a `Call` can hand on.
pub const STACK_ARGS: usize = 8;
/// Where the caller's fifth argument lies above a `Call`: the record's end, one spare word, the return address, the
/// caller's shadow space.
const STACK_ARGS_ABOVE: usize = 0xb0;

/// One call as it reached a stub (its volatile argument registers) and its answer. The field offsets are the common
/// entry's and `run`'s.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Call {
    /// rcx, rdx, r8, r9.
    pub ints: [u64; 4],
    /// xmm0..xmm3.
    pub floats: [[u64; 2]; 4],
    /// The answer in rax.
    pub rax: u64,
    /// The stub's number.
    pub number: u64,
    /// The answer in xmm0.
    pub xmm0: [u64; 2],
}

const _: () = assert!(size_of::<Call>() == 0x80);

impl Call {
    /// Where the caller's stack arguments of a call at a stub start (only for the record the common entry made).
    pub fn stack_at(&self) -> Address {
        Address::new(core::ptr::from_ref(self) as usize + STACK_ARGS_ABOVE)
    }
}

/// The engine's decision: the function to go on to, or NULL when the call holds the answer.
pub type Decide = fn(&mut Call) -> Address;

/// The decision in use (a `Decide` as a number), 0 before `decide_with`.
static DECIDE: AtomicUsize = AtomicUsize::new(0);

/// Set the decision; before the first stub is reachable.
pub fn decide_with(decide: Decide) {
    DECIDE.store(decide as usize, Ordering::Release);
}

/// The common entry's call: the decision's answer as a code address.
#[cfg(windows)]
extern "C" fn x4_wall_ask(call: *mut Call) -> usize {
    let decide = DECIDE.load(Ordering::Acquire);
    // SAFETY: only `decide_with` stores there, a `Decide`; the stubs are written after it.
    let decide = unsafe { core::mem::transmute::<usize, Decide>(decide) };
    // SAFETY: the common entry passes the record in its own frame, alive and unshared during the call.
    decide(unsafe { &mut *call }).value()
}

// The common entry: rsp = 8 mod 16 (the caller's return address on top), eax = the stub's number. Frame 0xa8: shadow
// space 0x20, then the `Call` at rsp+0x20.
#[cfg(windows)]
core::arch::global_asm!(
    ".text",
    ".globl x4_wall_common",
    ".p2align 4",
    ".seh_proc x4_wall_common",
    "x4_wall_common:",
    "sub rsp, 0xa8",
    ".seh_stackalloc 0xa8",
    ".seh_endprologue",
    "mov [rsp+0x20], rcx",
    "mov [rsp+0x28], rdx",
    "mov [rsp+0x30], r8",
    "mov [rsp+0x38], r9",
    "movdqu [rsp+0x40], xmm0",
    "movdqu [rsp+0x50], xmm1",
    "movdqu [rsp+0x60], xmm2",
    "movdqu [rsp+0x70], xmm3",
    "mov eax, eax",
    "mov [rsp+0x88], rax",
    "lea rcx, [rsp+0x20]",
    "call {ask}",
    "test rax, rax",
    "jz 2f",
    "mov r11, rax",
    "mov rcx, [rsp+0x20]",
    "mov rdx, [rsp+0x28]",
    "mov r8, [rsp+0x30]",
    "mov r9, [rsp+0x38]",
    "movdqu xmm0, [rsp+0x40]",
    "movdqu xmm1, [rsp+0x50]",
    "movdqu xmm2, [rsp+0x60]",
    "movdqu xmm3, [rsp+0x70]",
    "add rsp, 0xa8",
    "jmp r11",
    "2:",
    "mov rax, [rsp+0x80]",
    "movdqu xmm0, [rsp+0x90]",
    "add rsp, 0xa8",
    "ret",
    ".seh_endproc",
    ".globl x4_wall_run",
    ".p2align 4",
    ".seh_proc x4_wall_run",
    "x4_wall_run:",
    "push rbx",
    ".seh_pushreg rbx",
    "sub rsp, 0x70",
    ".seh_stackalloc 0x70",
    ".seh_endprologue",
    "mov rbx, rcx",
    "mov r11, rdx",
    "mov rax, [r8]",
    "mov [rsp+0x20], rax",
    "mov rax, [r8+0x08]",
    "mov [rsp+0x28], rax",
    "mov rax, [r8+0x10]",
    "mov [rsp+0x30], rax",
    "mov rax, [r8+0x18]",
    "mov [rsp+0x38], rax",
    "mov rax, [r8+0x20]",
    "mov [rsp+0x40], rax",
    "mov rax, [r8+0x28]",
    "mov [rsp+0x48], rax",
    "mov rax, [r8+0x30]",
    "mov [rsp+0x50], rax",
    "mov rax, [r8+0x38]",
    "mov [rsp+0x58], rax",
    "movdqu xmm0, [rbx+0x20]",
    "movdqu xmm1, [rbx+0x30]",
    "movdqu xmm2, [rbx+0x40]",
    "movdqu xmm3, [rbx+0x50]",
    "mov rcx, [rbx]",
    "mov rdx, [rbx+0x08]",
    "mov r8, [rbx+0x10]",
    "mov r9, [rbx+0x18]",
    "call r11",
    "mov [rbx+0x60], rax",
    "movdqu [rbx+0x70], xmm0",
    "add rsp, 0x70",
    "pop rbx",
    "ret",
    ".seh_endproc",
    ask = sym x4_wall_ask,
);

#[cfg(windows)]
unsafe extern "C" {
    fn x4_wall_common();
    fn x4_wall_run(call: *mut Call, target: usize, stack: *const [u64; STACK_ARGS]);
}

/// The common entry the head jumps to; None where the wall is not built (Linux).
pub fn common() -> Option<Code> {
    #[cfg(windows)]
    return Some(Code::of::<unsafe extern "C" fn()>(x4_wall_common));
    #[cfg(not(windows))]
    None
}

/// Call the function at `target` with the registers in `call` and `stack` as its fifth and later arguments; rax and
/// xmm0 land in `call`. False when the wall is not built or `target` is NULL.
pub fn run(call: &mut Call, target: Address, stack: &[u64; STACK_ARGS]) -> bool {
    #[cfg(windows)]
    if !target.is_null() {
        // SAFETY: `target` is an X4 function a stub stands for, called with the argument registers and stack words of
        // a call X4's own Lua made to it (the engine's contract); the record and the words live on our side.
        unsafe { x4_wall_run(call, target.value(), stack) };
        return true;
    }
    #[cfg(not(windows))]
    let _ = (call, target, stack);
    false
}

/// The stub of `number` in a region that starts at `region`: `mov eax, number; jmp region`.
pub fn stub(number: u32) -> [u8; STUB] {
    let mut bytes = [0xccu8; STUB];
    bytes[0] = 0xb8;
    bytes[1..5].copy_from_slice(&number.to_le_bytes());
    bytes[5] = 0xe9;
    let end = STUBS_AT + number as usize * STUB + 10;
    bytes[6..10].copy_from_slice(&(-(end as i64) as i32).to_le_bytes());
    bytes
}

/// Offset of stub `number` in its region.
pub const fn stub_at(number: u32) -> usize {
    STUBS_AT + number as usize * STUB
}

/// Swap one 32-bit export table entry from `expected` to `value` (the entry made writable, one interlocked exchange,
/// its protection put back); whether it held `expected`.
pub fn swap_export(entry: Address, expected: u32, value: u32) -> bool {
    let Some(old) = crate::patch::protect_code(entry, 4, crate::os::PAGE_READWRITE) else {
        return false;
    };
    let held = entry.compare_exchange_i32(expected as i32, value as i32) == expected as i32;
    let _ = crate::patch::protect_code(entry, 4, old);
    held
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Six integer arguments, the last two on the stack.
    extern "C" fn six(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64) -> u64 {
        a + 10 * b + 100 * c + 1000 * d + 10_000 * e + 100_000 * f
    }

    /// A float among integers.
    extern "C" fn mixed(a: u64, b: f64, c: u32) -> f64 {
        a as f64 + b + f64::from(c)
    }

    #[test]
    fn run_hands_on_registers_stack_and_answers() {
        let mut call = Call { ints: [1, 2, 3, 4], ..Call::default() };
        let mut stack = [0u64; STACK_ARGS];
        stack[..2].copy_from_slice(&[5, 6]);
        assert!(run(&mut call, Address::new(six as *const () as usize), &stack));
        assert_eq!(call.rax, 654_321);
        let mut call = Call { ints: [1, 0, 3, 0], ..Call::default() };
        call.floats[1][0] = 0.5f64.to_bits();
        assert!(run(&mut call, Address::new(mixed as *const () as usize), &stack));
        assert_eq!(f64::from_bits(call.xmm0[0]), 4.5);
        assert!(!run(&mut call, Address::NULL, &stack));
    }

    #[test]
    fn a_stub_names_its_number_and_jumps_to_the_head() {
        let bytes = stub(3);
        assert_eq!(bytes[..5], [0xb8, 3, 0, 0, 0]);
        let rel = i32::from_le_bytes(bytes[6..10].try_into().unwrap());
        assert_eq!(stub_at(3) as i64 + 10 + i64::from(rel), 0);
    }
}

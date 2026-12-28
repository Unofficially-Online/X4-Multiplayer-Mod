//! Writes into X4's code outside the patch registry, as the near-page modules' C makes them: the 16-byte block
//! compare-and-swap (`swap_block`, C's pview_cas) and the plain protected write (`write_code`), with the bytes of
//! the rel32 call and jump that go there. Neither joins the list of installed sites (C's never did, so every
//! fingerprint sees what it saw before).
use crate::address::Address;
use crate::image;
use crate::os::{self, FlushInstructionCache, GetCurrentProcess};

/// The bytes of `call rel32` / `jmp rel32`.
pub(crate) const REL32_INSTRUCTION: usize = 5;
/// The aligned block one compare-and-swap writes.
const BLOCK: u32 = 16;
/// `nop`, what fills a site past its jump.
const NOP: u8 = 0x90;

/// The rel32 an instruction of 5 bytes at `site` needs to reach `to` (C's `to - (site + 5)`, not cut to 32 bits:
/// a module range-checks it as its C does).
#[inline]
pub fn rel32(site: Address, to: Address) -> i64 {
    (to.value() as i64).wrapping_sub((site.value() as i64).wrapping_add(REL32_INSTRUCTION as i64))
}

/// The bytes of `call rel32` (`e8` and the displacement cut to 32 bits as C's `(int32_t)` cast).
#[inline]
pub fn call_bytes(rel: i64) -> [u8; 5] {
    let d = (rel as i32).to_le_bytes();
    [0xe8, d[0], d[1], d[2], d[3]]
}

/// The bytes of `jmp rel32` (`e9` and the displacement cut to 32 bits as C's `(int32_t)` cast).
#[inline]
pub fn jump_bytes(rel: i64) -> [u8; 5] {
    let d = (rel as i32).to_le_bytes();
    [0xe9, d[0], d[1], d[2], d[3]]
}

/// A whole site's patched bytes: `jmp rel32`, then `nop` to the end of `out` (C's `patched[0] = 0xe9; rel;
/// memset(patched + 5, 0x90, size - 5)`); false (nothing written) when `out` is shorter than the jump.
#[inline]
pub fn write_jump(out: &mut [u8], rel: i64) -> bool {
    if out.len() < REL32_INSTRUCTION {
        return false;
    }
    out[..REL32_INSTRUCTION].copy_from_slice(&jump_bytes(rel));
    out[REL32_INSTRUCTION..].fill(NOP);
    true
}

/// C's pview_cas: at the 9.00 RVA `rva` of the image at `base` (the image, or a C test's stand-in), swap
/// `expected` for `value` in ONE 16-byte compare-and-swap (`lock cmpxchg16b`) of the aligned block holding them in
/// the running build (its blocks are not always 9.00's).
/// Refused (false, nothing changed) when the slices differ in length, when the bytes leave the block, when the
/// block's protection cannot be raised, or when the block does not hold `expected` there. The block's protection
/// goes back and its instruction cache is flushed after every attempt that raised it, as in C.
pub fn swap_block(base: Address, rva: u32, expected: &[u8], value: &[u8]) -> bool {
    // More than a block never passes C's same-block check; refused first so no length is cut to 32 bits.
    if expected.len() != value.len() || expected.len() > BLOCK as usize {
        return false;
    }
    let n = expected.len() as u32;
    let rva = image::rva(rva) as u32;
    let at = (rva & (BLOCK - 1)) as usize;
    // C's same-block check on the RVA, with C's unsigned wrapping (n = 0 at a block's start is refused).
    if (rva.wrapping_add(n).wrapping_sub(1) & !(BLOCK - 1)) != (rva & !(BLOCK - 1)) {
        return false;
    }
    let block = base.offset((rva & !(BLOCK - 1)) as usize).as_c();
    let mut old = 0u32;
    // SAFETY: the gate's one code_protect (it checks its range and answers failure); the block is X4's code or the
    // C test's stand-in, as for C's pview_cas.
    if unsafe { super::x4c_code_protect(block, BLOCK as usize, os::PAGE_EXECUTE_READWRITE, &mut old) } == 0 {
        return false;
    }
    // SAFETY: the block is mapped and now writable (C's contract: an aligned 16-byte block of the image); the
    // plain read is C's memcpy, the swap C's `__sync_val_compare_and_swap` on `unsigned __int128`.
    let ok = unsafe {
        let current = block.cast::<[u8; 16]>().read_volatile();
        if current[at..at + expected.len()] == *expected {
            let mut desired = current;
            desired[at..at + value.len()].copy_from_slice(value);
            compare_exchange_16(block, current, desired) == current
        } else {
            false
        }
    };
    let mut ignored = 0u32;
    // SAFETY: the protection the block had, back (C ignores the answer); then C's flush of the block.
    unsafe {
        super::x4c_code_protect(block, BLOCK as usize, old, &mut ignored);
        FlushInstructionCache(GetCurrentProcess(), block.cast_const().cast(), BLOCK as usize);
    }
    ok
}

/// C's view_cas_bytes / x4_code_compare_and_swap(rva900, expected, value, n) (x4/patch.h, through the bridge):
/// `value` in place of `expected` at the 9.00 RVA by a compare-and-swap of each aligned 16-byte block the bytes
/// touch, the blocks already written put back when a later one fails; whether all were written. Refused (false,
/// nothing written) when the slices differ in length (C has one n).
pub fn cas_bytes(rva900: u32, expected: &[u8], value: &[u8]) -> bool {
    if expected.len() != value.len() {
        return false;
    }
    // SAFETY: the C library function reads both buffers for n bytes and checks the image itself.
    unsafe { super::x4c_code_cas(rva900, expected.as_ptr(), value.as_ptr(), expected.len() as u32) != 0 }
}

/// A word of X4's code swapped as the modules' own C sequence does it with VirtualProtect, which in the gate's unit
/// is the gate's code_protect (x4/code_protect.h's macro; a test program without core/gate.c: Windows' own):
/// pilot_foot's look site and runtime_ids' Remove entry (u64), find_order's call displacement (u32),
/// cutscene_ready's site (u16), swarm_seed's prefix byte (u8). VirtualProtect(at, size, PAGE_EXECUTE_READWRITE)
/// (refused: false, nothing changed); ONE interlocked compare-and-swap of `value` for `expected` (`lock cmpxchg`, at
/// any alignment as C's InterlockedCompareExchange64 / InterlockedCompareExchange / 16 / _InterlockedCompareExchange8);
/// the old protection back (its answer ignored, as C); FlushInstructionCache(at, size); whether the word held
/// `expected` (C's `actual == expected`).
pub fn swap_code<T: CodeWord>(at: Address, expected: T, value: T) -> bool {
    swap_code_flushing(at, expected, value, at, size_of::<T>())
}

/// `swap_code` whose flush covers the given instruction instead of the word alone: find_order's swap of an
/// `e8 rel32` call's displacement (u32 at site + 1) flushes the whole 5-byte call at `site`, as C's
/// FlushInstructionCache(site, 5) after InterlockedCompareExchange on site + 1. The caller's checks come first (C's
/// "the displacement stays inside one 64-byte line").
pub fn swap_code_flushing<T: CodeWord>(
    at: Address,
    expected: T,
    value: T,
    flush: Address,
    flush_size: usize,
) -> bool {
    let p = at.as_c();
    let size = size_of::<T>();
    let Some(old) = protect_code(at, size, os::PAGE_EXECUTE_READWRITE) else {
        return false;
    };
    // SAFETY: the word is mapped (the protection change accepted it) and now writable: C's interlocked access there.
    let actual = unsafe { T::compare_exchange(p, expected, value) };
    // The protection the word had, back (C ignores the answer); then C's flush of the word.
    let _ = protect_code(at, size, old);
    flush_code(flush, flush_size);
    actual == expected
}

/// An entry of one of X4's vtables (or another pointer X4 calls through) swapped as script_rng_slot_swap, vsc_swap,
/// mdp_slot_swap, fpcb_ui_swap and pnat_swap8(.., 1) do it (their VirtualProtect = the gate's code_protect, as for
/// swap_code): VirtualProtect(entry, 8, PAGE_READWRITE) (refused: false,
/// nothing changed); ONE InterlockedCompareExchangePointer of `value` for `expected`; the old protection back (its
/// answer ignored); no flush (data, not code); whether the entry held `expected`. pnat_swap8 refuses an entry that
/// is not 8-aligned before anything: its callers check `entry` first.
pub fn swap_entry(entry: Address, expected: Address, value: Address) -> bool {
    let p = entry.as_c();
    let Some(old) = protect_code(entry, 8, os::PAGE_READWRITE) else {
        return false;
    };
    // SAFETY: the entry is mapped (the protection change accepted it) and now writable: C's interlocked access there.
    let actual = unsafe { u64::compare_exchange(p, expected.value() as u64, value.value() as u64) };
    // The protection the entry had, back (C ignores the answer).
    let _ = protect_code(entry, 8, old);
    actual == expected.value() as u64
}

/// pnat_swap8(entry, expected, value, 0): the entry is already writable (a page of ours, or one the caller
/// unprotected); refused (false, nothing done) when it is not 8-aligned; ONE InterlockedCompareExchangePointer;
/// whether the entry held `expected`. A write fault faults as C's.
pub fn swap_entry_unprotected(entry: Address, expected: Address, value: Address) -> bool {
    if entry.value() & 7 != 0 {
        return false;
    }
    // SAFETY: the caller's contract above (C's: the entry is writable); x64 cmpxchg on an aligned qword.
    let actual =
        unsafe { u64::compare_exchange(entry.as_c(), expected.value() as u64, value.value() as u64) };
    actual == expected.value() as u64
}

/// The widths `swap_code` swaps, each with its `lock cmpxchg` (x64 accepts any alignment, as for C's calls).
pub trait CodeWord: Copy + PartialEq + sealed::Sealed {
    /// `lock cmpxchg [at], value` with `expected` in the accumulator: the word `at` held.
    ///
    /// # Safety
    /// `at` is mapped and writable for `size_of::<Self>()` bytes.
    unsafe fn compare_exchange(at: *mut u8, expected: Self, value: Self) -> Self;
}

mod sealed {
    /// Only the widths below.
    pub trait Sealed {}
    impl Sealed for u8 {}
    impl Sealed for u16 {}
    impl Sealed for u32 {}
    impl Sealed for u64 {}
}

impl CodeWord for u8 {
    #[inline]
    unsafe fn compare_exchange(at: *mut u8, expected: u8, value: u8) -> u8 {
        let mut actual = expected;
        // SAFETY: the caller's contract.
        unsafe {
            core::arch::asm!("lock cmpxchg byte ptr [{at}], {value}", at = in(reg) at, value = in(reg_byte) value,
                inout("al") actual, options(nostack));
        }
        actual
    }
}

impl CodeWord for u16 {
    #[inline]
    unsafe fn compare_exchange(at: *mut u8, expected: u16, value: u16) -> u16 {
        let mut actual = expected;
        // SAFETY: the caller's contract.
        unsafe {
            core::arch::asm!("lock cmpxchg word ptr [{at}], {value:x}", at = in(reg) at, value = in(reg) value,
                inout("ax") actual, options(nostack));
        }
        actual
    }
}

impl CodeWord for u32 {
    #[inline]
    unsafe fn compare_exchange(at: *mut u8, expected: u32, value: u32) -> u32 {
        let mut actual = expected;
        // SAFETY: the caller's contract.
        unsafe {
            core::arch::asm!("lock cmpxchg dword ptr [{at}], {value:e}", at = in(reg) at, value = in(reg) value,
                inout("eax") actual, options(nostack));
        }
        actual
    }
}

impl CodeWord for u64 {
    #[inline]
    unsafe fn compare_exchange(at: *mut u8, expected: u64, value: u64) -> u64 {
        let mut actual = expected;
        // SAFETY: the caller's contract.
        unsafe {
            core::arch::asm!("lock cmpxchg qword ptr [{at}], {value}", at = in(reg) at, value = in(reg) value,
                inout("rax") actual, options(nostack));
        }
        actual
    }
}

/// C's bare `__sync_val_compare_and_swap` on an `unsigned __int128` of X4's code, for the modules that make their
/// own protect / swap / flush sequence (`protect_code`, `flush_code`): `value` in place of `expected` when the
/// 16 bytes at `at` still hold `expected`; the bytes found there (= expected when it swapped). None, nothing done,
/// when `at` is not 16-aligned (C's instruction would fault there; no C caller passes one). The block must be
/// writable now, as in C (a write fault faults as C's).
pub fn cas_block(at: Address, expected: [u8; 16], value: [u8; 16]) -> Option<[u8; 16]> {
    if !at.value().is_multiple_of(BLOCK as usize) {
        return None;
    }
    // SAFETY: aligned (checked); mapped and writable is the C module's contract at this call, as for its CAS.
    Some(unsafe { compare_exchange_16(at.as_c(), expected, value) })
}

/// C's VirtualProtect of X4's code (the gate's one code_protect): `size` bytes at `at` to `protect` (`PAGE_*`
/// below); the old protection, None when refused.
pub fn protect_code(at: Address, size: usize, protect: u32) -> Option<u32> {
    let mut old = 0u32;
    // SAFETY: the gate's one code_protect checks its range and answers failure.
    (unsafe { super::x4c_code_protect(at.as_c(), size, protect, &mut old) } != 0).then_some(old)
}

/// C's FlushInstructionCache(GetCurrentProcess(), at, size).
pub fn flush_code(at: Address, size: usize) {
    // SAFETY: a flush of any range is harmless; Windows checks it.
    unsafe { FlushInstructionCache(GetCurrentProcess(), at.as_c().cast_const().cast(), size) };
}

/// PAGE_READWRITE, for `protect_code`.
pub const PAGE_READWRITE: u32 = os::PAGE_READWRITE;
/// PAGE_EXECUTE_READ, for `protect_code`.
pub const PAGE_EXECUTE_READ: u32 = os::PAGE_EXECUTE_READ;
/// PAGE_EXECUTE_READWRITE, for `protect_code`.
pub const PAGE_EXECUTE_READWRITE: u32 = os::PAGE_EXECUTE_READWRITE;

/// `lock cmpxchg16b [block]`: `desired` in place of `current` when the block still holds `current`; the bytes the
/// block held (= current when it swapped). The block's register is pinned (rdi): a `reg` operand may be given rbx,
/// which the sequence swaps out before the CAS (the Linux build did so: a general protection fault, 1f923b0fe).
///
/// # Safety
/// `block` is 16-aligned, mapped and writable.
#[inline]
unsafe fn compare_exchange_16(block: *mut u8, current: [u8; 16], desired: [u8; 16]) -> [u8; 16] {
    let current = u128::from_le_bytes(current);
    let desired = u128::from_le_bytes(desired);
    let (mut low, mut high) = (current as u64, (current >> 64) as u64);
    // SAFETY: the caller's contract; rbx (reserved by LLVM) is swapped in through a scratch register and restored;
    // the block's register is fixed (rdi), so it is never rbx.
    unsafe {
        core::arch::asm!(
            "xchg {new_low}, rbx",
            "lock cmpxchg16b xmmword ptr [rdi]",
            "mov rbx, {new_low}",
            in("rdi") block,
            new_low = inout(reg) desired as u64 => _,
            inout("rax") low,
            inout("rdx") high,
            in("rcx") (desired >> 64) as u64,
            options(nostack),
        );
    }
    (u128::from(high) << 64 | u128::from(low)).to_le_bytes()
}

/// The plain protected write of X4 code the C makes outside pview_cas (mission_owners' sites): code_protect(at,
/// len, PAGE_EXECUTE_READWRITE) (refused: false, nothing written); copy `bytes`; the old protection back (its answer
/// ignored, as C); FlushInstructionCache(at, len); true.
pub fn write_code(at: Address, bytes: &[u8]) -> bool {
    let p = at.as_c();
    let mut old = 0u32;
    // SAFETY: the gate's one code_protect checks its range and answers failure.
    if unsafe { super::x4c_code_protect(p, bytes.len(), os::PAGE_EXECUTE_READWRITE, &mut old) } == 0 {
        return false;
    }
    let mut ignored = 0u32;
    // SAFETY: the range is mapped and now writable (C's contract: X4's code or a C test's stand-in there); C's
    // memcpy, its protection back and its flush.
    unsafe {
        core::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        super::x4c_code_protect(p, bytes.len(), old, &mut ignored);
        FlushInstructionCache(GetCurrentProcess(), p.cast_const().cast(), bytes.len());
    }
    true
}

/// texture_find's switch of a site (txf_switch, every other thread frozen and none inside the site):
/// code_protect(at, len, PAGE_EXECUTE_READWRITE) (refused: false, nothing written); copy `bytes`; then C's `ok =
/// VirtualProtect(at, len, old, &ignored) && FlushInstructionCache(..)`: true only when the old protection came
/// back and the flush answered (no flush when the protection change back was refused).
pub fn write_code_checked(at: Address, bytes: &[u8]) -> bool {
    let Some(old) = protect_code(at, bytes.len(), os::PAGE_EXECUTE_READWRITE) else {
        return false;
    };
    // SAFETY: the range is mapped and now writable (C's contract: X4's code or a C test's stand-in there).
    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), at.as_c(), bytes.len()) };
    if protect_code(at, bytes.len(), old).is_none() {
        return false;
    }
    // SAFETY: a flush of any range is harmless; Windows checks it.
    unsafe { FlushInstructionCache(GetCurrentProcess(), at.as_c().cast_const().cast(), bytes.len()) != 0 }
}

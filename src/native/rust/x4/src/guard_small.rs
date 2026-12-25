//! Small guarded reads of X4 memory without a call into C: 1 to 64 bytes by plain loads whose faults the guard's
//! vectored handler (`guard`) takes, as it takes the fault of `guard::copy`'s one instruction. A load costs about
//! a nanosecond; the way through read_local (a call into C, a `__try`, a copy through a function pointer, memcpy
//! and the original-byte view) costs many times that, for the same bytes.
//!
//! Off until `x4_guard_direct_set` (X4MP_PIPE_CHECKS, core/gate/owned_turns.h). Never for the image's code range:
//! there the gate's read shows patched code as X4's original bytes. Mode 1 reads both ways, uses the gate's read
//! and counts what differs (another thread's store between the two reads differs too).
use core::arch::naked_asm;
use core::ffi::{c_int, c_void};
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

/// The most bytes one small read takes.
pub(crate) const MOST: usize = 64;

/// 0 off, 1 both and compared, 2 on.
static MODE: AtomicU32 = AtomicU32::new(0);
/// The mode the gate set (`live` turns `MODE` off and on between two steps).
static SET: AtomicU32 = AtomicU32::new(0);
/// 0 while a comparison in one game has every part of X4MP_PIPE_CHECKS off.
static LIVE: AtomicU32 = AtomicU32::new(1);
/// The start of the image's code range (the original-byte view's span).
static CODE: AtomicUsize = AtomicUsize::new(0);
/// Its bytes.
static CODE_SPAN: AtomicUsize = AtomicUsize::new(0);
/// Mode 1: reads made both ways.
static COMPARED: AtomicU64 = AtomicU64::new(0);
/// Mode 1: reads whose answers or bytes differed.
static DIFFER: AtomicU64 = AtomicU64::new(0);
/// Small reads that faulted (freed memory).
static FAULTS: AtomicU64 = AtomicU64::new(0);

/// One load of `$bytes` bytes from `source` into `dest`: 1, or 0 when it faulted (nothing written then). The load is
/// the labelled first instruction; `failed` below is where its fault continues.
macro_rules! load {
    ($name:ident, $label:literal, $windows:literal, $linux:literal, $store_windows:literal, $store_linux:literal) => {
        #[cfg(windows)]
        #[unsafe(naked)]
        unsafe extern "C" fn $name(dest: *mut u8, source: *const u8) -> u32 {
            naked_asm!(
                concat!(".globl ", $label),
                concat!($label, ":"),
                $windows,
                $store_windows,
                "mov eax, 1",
                "ret",
            )
        }
        #[cfg(not(windows))]
        #[unsafe(naked)]
        unsafe extern "C" fn $name(dest: *mut u8, source: *const u8) -> u32 {
            naked_asm!(
                concat!(".globl ", $label),
                concat!($label, ":"),
                $linux,
                $store_linux,
                "mov eax, 1",
                "ret",
            )
        }
    };
}
load!(
    load1,
    "x4_guard_load1",
    "movzx eax, byte ptr [rdx]",
    "movzx eax, byte ptr [rsi]",
    "mov [rcx], al",
    "mov [rdi], al"
);
load!(
    load2,
    "x4_guard_load2",
    "movzx eax, word ptr [rdx]",
    "movzx eax, word ptr [rsi]",
    "mov [rcx], ax",
    "mov [rdi], ax"
);
load!(load4, "x4_guard_load4", "mov eax, [rdx]", "mov eax, [rsi]", "mov [rcx], eax", "mov [rdi], eax");
load!(load8, "x4_guard_load8", "mov rax, [rdx]", "mov rax, [rsi]", "mov [rcx], rax", "mov [rdi], rax");
load!(
    load16,
    "x4_guard_load16",
    "movups xmm0, [rdx]",
    "movups xmm0, [rsi]",
    "movups [rcx], xmm0",
    "movups [rdi], xmm0"
);

/// Where a faulted load goes on: the answer 0 to the load's caller (the loads touch no stack and no saved register).
#[unsafe(naked)]
unsafe extern "C" fn failed() -> u32 {
    naked_asm!(".globl x4_guard_load_failed", "x4_guard_load_failed:", "xor eax, eax", "ret")
}

unsafe extern "C" {
    static x4_guard_load1: u8;
    static x4_guard_load2: u8;
    static x4_guard_load4: u8;
    static x4_guard_load8: u8;
    static x4_guard_load16: u8;
    static x4_guard_load_failed: u8;
}

/// Whether a fault at `address` is one of the small loads' (the crash note leaves those to the guard).
pub fn owns_fault(address: usize) -> bool {
    [
        (&raw const x4_guard_load8) as usize,
        (&raw const x4_guard_load4) as usize,
        (&raw const x4_guard_load16) as usize,
        (&raw const x4_guard_load1) as usize,
        (&raw const x4_guard_load2) as usize,
    ]
    .contains(&address)
}

/// The address a fault at `rip` continues at, when `rip` is one of the loads.
pub(crate) fn recovery(rip: u64) -> Option<u64> {
    owns_fault(rip as usize).then(|| {
        FAULTS.fetch_add(1, Relaxed);
        (&raw const x4_guard_load_failed) as u64
    })
}

/// `n` bytes (1..=MOST) at `source` into `dest`; false when one faulted (`dest` then partly written).
///
/// # Safety
/// `dest` is writable for `n` bytes; the guard's handler is installed (`x4_guard_direct_set` did).
#[inline(always)]
pub(crate) unsafe fn copy(dest: *mut u8, source: *const u8, n: usize) -> bool {
    // SAFETY: every load and store stays inside [0, n) of both; a fault reading the source answers 0.
    unsafe {
        match n {
            8 => load8(dest, source) != 0,
            4 => load4(dest, source) != 0,
            1 => load1(dest, source) != 0,
            2 => load2(dest, source) != 0,
            16 => load16(dest, source) != 0,
            3 => load2(dest, source) != 0 && load1(dest.add(2), source.wrapping_add(2)) != 0,
            5..8 => load4(dest, source) != 0 && load4(dest.add(n - 4), source.wrapping_add(n - 4)) != 0,
            9..16 => load8(dest, source) != 0 && load8(dest.add(n - 8), source.wrapping_add(n - 8)) != 0,
            _ => {
                let mut at = 0;
                while at + 16 < n {
                    if load16(dest.add(at), source.wrapping_add(at)) == 0 {
                        return false;
                    }
                    at += 16;
                }
                load16(dest.add(n - 16), source.wrapping_add(n - 16)) != 0
            }
        }
    }
}

/// Whether a read of `n` bytes at `source` may go direct: 0 no, else the mode.
#[inline(always)]
pub(crate) fn mode_for(source: *const u8, n: usize) -> u32 {
    let mode = MODE.load(Relaxed);
    if mode == 0 || n == 0 || n > MOST || source.is_null() {
        return 0;
    }
    // Outside the code range on both sides: [source, source + n) and [CODE, CODE + CODE_SPAN) do not meet.
    let from = CODE.load(Relaxed);
    let past = (source as usize).wrapping_sub(from) >= CODE_SPAN.load(Relaxed);
    if past && (source as usize >= from || from - source as usize >= n) { mode } else { 0 }
}

/// Mode 1: the direct read of `n` bytes against the gate's: `None` it faulted, else its bytes.
#[cold]
pub(crate) fn compare(source: *const u8, n: usize, gate_read: Option<&[u8]>) {
    let mut own = [0u8; MOST];
    // SAFETY: own holds MOST bytes, and mode_for allowed n of them.
    let read = unsafe { copy(own.as_mut_ptr(), source, n) }.then(|| &own[..n]);
    COMPARED.fetch_add(1, Relaxed);
    if read != gate_read {
        DIFFER.fetch_add(1, Relaxed);
    }
}

/// Reads compared, those that differed (mode 1) and the small loads that faulted.
pub fn counts() -> (u64, u64, u64) {
    (COMPARED.load(Relaxed), DIFFER.load(Relaxed), FAULTS.load(Relaxed))
}

/// The gate's switch: `mode` with the image's code range [low, high). The mode in force (0 when the guard's handler
/// could not be installed).
#[unsafe(no_mangle)]
pub extern "C" fn x4_guard_direct_set(mode: u32, low: usize, high: usize) -> u32 {
    SET.store(0, Relaxed);
    MODE.store(0, Relaxed);
    if mode == 0 || high <= low || !crate::guard::ready() {
        return 0;
    }
    CODE.store(low, Relaxed);
    CODE_SPAN.store(high - low, Relaxed);
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
    SET.store(mode.min(2), Relaxed);
    MODE.store(mode.min(2), Relaxed);
    mode.min(2)
}

/// Off or on again between two steps (a comparison in one game); nothing where the gate set no mode.
pub fn live(on: bool) {
    LIVE.store(u32::from(on), Relaxed);
    MODE.store(if on { SET.load(Relaxed) } else { 0 }, Relaxed);
}

/// 0 while a comparison in one game has X4MP_PIPE_CHECKS off (`live`), for the C gate's part.
#[unsafe(no_mangle)]
pub extern "C" fn x4_pipe_checks_live() -> u32 {
    LIVE.load(Relaxed)
}

/// The C gate's small reads: 1 read, 0 a byte faulted, -1 not one for this way (the caller's own read then).
#[unsafe(no_mangle)]
pub extern "C" fn x4_guard_direct(dest: *mut c_void, source: *const c_void, n: usize) -> c_int {
    if mode_for(source.cast(), n) != 2 {
        return -1;
    }
    // SAFETY: C passes a buffer of n bytes; mode_for allowed the read.
    c_int::from(unsafe { copy(dest.cast(), source.cast(), n) })
}

/// The gate test's entry: `failed` is only ever reached through its label.
#[unsafe(no_mangle)]
pub extern "C" fn x4_guard_small_failed_answer() -> u32 {
    // SAFETY: the function only sets its answer and returns.
    unsafe { failed() }
}

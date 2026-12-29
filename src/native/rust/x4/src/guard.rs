//! Faults: C's `__try` for Rust (catch, finally, raise), and a guarded copy without SEH.
//!
//! `catch(filter, || body)` is `__try { body } __except (filter) { ... }`: the body runs inside one C `__try` in the
//! C unit (x4c_try), the filter runs in the first pass exactly as a C filter, a fault skips the rest of the body.
//! Rust frames inside the body are popped by the Windows unwinder without running anything (as C frames without
//! `__try`): nothing in a body may rely on `Drop`. `finally(body, cleanup)` is `__try/__finally`.
//!
//! The guarded copy:
//!
//! The copy is one `rep movsb` in a naked function whose fault point and recovery point are fixed labels. A
//! vectored exception handler, registered once and LAST (so every other handler sees the fault first, exactly as
//! they see a fault inside C's __try), recognises an access violation or guard-page fault whose RIP is that one
//! instruction, moves RIP to the recovery label and continues: the copy returns 0. Nothing unwinds, no thread
//! state is kept: the faulting instruction's address alone says the fault is ours. Any other fault is not ours.
//!
//! The gate's modules read X4 memory through `mem::read` (the C gate's read_local: it also counts, honours the
//! fast-read switch and shows patched code as X4's bytes). This copy is the primitive a Rust-only reader would use
//! instead of `__try`; its cost per read and per fault is measured by the gate tests (test_x4_rust.c).
use core::arch::naked_asm;
use core::ffi::{c_int, c_void};
#[cfg(windows)]
use core::sync::atomic::{AtomicU8, Ordering};

use crate::bridge;
use crate::os::AddVectoredExceptionHandler;

#[cfg(windows)]
const EXCEPTION_ACCESS_VIOLATION: u32 = 0xc000_0005;
#[cfg(windows)]
const EXCEPTION_GUARD_PAGE: u32 = 0x8000_0001;
#[cfg(windows)]
const EXCEPTION_CONTINUE_EXECUTION: i32 = -1;
#[cfg(windows)]
const EXCEPTION_CONTINUE_SEARCH: i32 = 0;
/// CONTEXT.Rip (x64).
const CONTEXT_RIP: usize = 0xf8;

/// Copy `n` bytes from `source` to `dest`; 1, or 0 when a byte of `source` faulted (dest then partly written).
/// Uses register moves for hot 1/4/8/16/32-byte reads (avoiding `rep movsb` startup latency) and falls back to
/// `rep movsb` for all other lengths.
///
/// # Safety
/// `dest` must be writable for `n` bytes (our own buffer). `source` may be anything.
#[cfg(windows)]
#[unsafe(naked)]
pub unsafe extern "C" fn copy_raw(dest: *mut u8, source: *const u8, n: usize) -> u32 {
    naked_asm!(
        "cmp r8, 8",
        "je 2f",
        "cmp r8, 16",
        "je 3f",
        "cmp r8, 4",
        "je 4f",
        "cmp r8, 1",
        "je 5f",
        "cmp r8, 32",
        "je 6f",
        // rdi and rsi are callee-saved in the Windows x64 ABI: kept in r9/r10 (volatile) around `rep movsb`.
        "mov r9, rdi",
        "mov r10, rsi",
        "mov rdi, rcx",
        "mov rsi, rdx",
        "mov rcx, r8",
        ".globl x4_guard_fault_point",
        "x4_guard_fault_point:",
        "rep movsb",
        "mov rdi, r9",
        "mov rsi, r10",
        "mov eax, 1",
        "ret",
        ".globl x4_guard_recovery_point",
        "x4_guard_recovery_point:",
        "mov rdi, r9",
        "mov rsi, r10",
        "xor eax, eax",
        "ret",
        ".globl x4_guard_fast_start",
        "x4_guard_fast_start:",
        "2:",
        "mov rax, qword ptr [rdx]",
        "mov qword ptr [rcx], rax",
        "mov eax, 1",
        "ret",
        "3:",
        "mov rax, qword ptr [rdx]",
        "mov qword ptr [rcx], rax",
        "mov rax, qword ptr [rdx + 8]",
        "mov qword ptr [rcx + 8], rax",
        "mov eax, 1",
        "ret",
        "4:",
        "mov eax, dword ptr [rdx]",
        "mov dword ptr [rcx], eax",
        "mov eax, 1",
        "ret",
        "5:",
        "mov al, byte ptr [rdx]",
        "mov byte ptr [rcx], al",
        "mov eax, 1",
        "ret",
        "6:",
        "movups xmm0, xmmword ptr [rdx]",
        "movups xmmword ptr [rcx], xmm0",
        "movups xmm1, xmmword ptr [rdx + 16]",
        "movups xmmword ptr [rcx + 16], xmm1",
        "mov eax, 1",
        "ret",
        ".globl x4_guard_fast_end",
        "x4_guard_fast_end:",
        ".globl x4_guard_fast_recovery",
        "x4_guard_fast_recovery:",
        "xor eax, eax",
        "ret",
    )
}

/// Access-violation-only guarded copy (C's `sample_copy_guarded`): guard pages continue exception search.
///
/// # Safety
/// `dest` must be writable for `n` bytes (our own buffer). `source` may be anything.
#[cfg(windows)]
#[unsafe(naked)]
pub unsafe extern "C" fn sample_copy_raw(dest: *mut u8, source: *const u8, n: usize) -> u32 {
    naked_asm!(
        "cmp r8, 8",
        "je 2f",
        "cmp r8, 16",
        "je 3f",
        "cmp r8, 4",
        "je 4f",
        "cmp r8, 1",
        "je 5f",
        "cmp r8, 32",
        "je 6f",
        "mov r9, rdi",
        "mov r10, rsi",
        "mov rdi, rcx",
        "mov rsi, rdx",
        "mov rcx, r8",
        ".globl x4_guard_sample_fault_point",
        "x4_guard_sample_fault_point:",
        "rep movsb",
        "mov rdi, r9",
        "mov rsi, r10",
        "mov eax, 1",
        "ret",
        ".globl x4_guard_sample_recovery_point",
        "x4_guard_sample_recovery_point:",
        "mov rdi, r9",
        "mov rsi, r10",
        "xor eax, eax",
        "ret",
        ".globl x4_guard_sample_fast_start",
        "x4_guard_sample_fast_start:",
        "2:",
        "mov rax, qword ptr [rdx]",
        "mov qword ptr [rcx], rax",
        "mov eax, 1",
        "ret",
        "3:",
        "mov rax, qword ptr [rdx]",
        "mov qword ptr [rcx], rax",
        "mov rax, qword ptr [rdx + 8]",
        "mov qword ptr [rcx + 8], rax",
        "mov eax, 1",
        "ret",
        "4:",
        "mov eax, dword ptr [rdx]",
        "mov dword ptr [rcx], eax",
        "mov eax, 1",
        "ret",
        "5:",
        "mov al, byte ptr [rdx]",
        "mov byte ptr [rcx], al",
        "mov eax, 1",
        "ret",
        "6:",
        "movups xmm0, xmmword ptr [rdx]",
        "movups xmmword ptr [rcx], xmm0",
        "movups xmm1, xmmword ptr [rdx + 16]",
        "movups xmmword ptr [rcx + 16], xmm1",
        "mov eax, 1",
        "ret",
        ".globl x4_guard_sample_fast_end",
        "x4_guard_sample_fast_end:",
        ".globl x4_guard_sample_fast_recovery",
        "x4_guard_sample_fast_recovery:",
        "xor eax, eax",
        "ret",
    )
}

/// Copy `n` bytes from `source` to `dest` (System V registers: dest rdi, source rsi, n rdx); 1, or 0 when a byte of
/// `source` faulted (the recovery point, for the signal handler of the image layer).
///
/// # Safety
/// As the Windows form.
#[cfg(not(windows))]
#[unsafe(naked)]
pub unsafe extern "C" fn copy_raw(dest: *mut u8, source: *const u8, n: usize) -> u32 {
    naked_asm!(
        "mov rcx, rdx",
        ".globl x4_guard_fault_point",
        "x4_guard_fault_point:",
        "rep movsb",
        "mov eax, 1",
        "ret",
        ".globl x4_guard_recovery_point",
        "x4_guard_recovery_point:",
        "xor eax, eax",
        "ret",
    )
}

unsafe extern "C" {
    static x4_guard_fault_point: u8;
    static x4_guard_recovery_point: u8;
    #[cfg(windows)]
    static x4_guard_fast_start: u8;
    #[cfg(windows)]
    static x4_guard_fast_end: u8;
    #[cfg(windows)]
    static x4_guard_fast_recovery: u8;
    #[cfg(windows)]
    static x4_guard_sample_fault_point: u8;
    #[cfg(windows)]
    static x4_guard_sample_recovery_point: u8;
    #[cfg(windows)]
    static x4_guard_sample_fast_start: u8;
    #[cfg(windows)]
    static x4_guard_sample_fast_end: u8;
    #[cfg(windows)]
    static x4_guard_sample_fast_recovery: u8;
}

/// Whether a fault at `address` is one of the guarded copies' own reads (the crash note leaves those to the guard).
#[cfg(windows)]
pub fn owns_fault(address: usize) -> bool {
    let fast = (&raw const x4_guard_fast_start) as usize..(&raw const x4_guard_fast_end) as usize;
    let sample =
        (&raw const x4_guard_sample_fast_start) as usize..(&raw const x4_guard_sample_fast_end) as usize;
    fast.contains(&address)
        || sample.contains(&address)
        || address == (&raw const x4_guard_fault_point) as usize
        || address == (&raw const x4_guard_sample_fault_point) as usize
}

/// Whether a fault at `address` is the guarded copy's own read.
#[cfg(not(windows))]
pub fn owns_fault(address: usize) -> bool {
    address == (&raw const x4_guard_fault_point) as usize
}

#[cfg(windows)]
#[repr(C)]
struct ExceptionPointers {
    record: *const u32,
    context: *mut u8,
}

#[cfg(windows)]
extern "system" fn handler(info: *mut ExceptionPointers) -> i32 {
    // SAFETY: Windows passes valid EXCEPTION_POINTERS; the code is the record's first field, RIP is at 0xf8.
    unsafe {
        let code = *(*info).record;
        if code != EXCEPTION_ACCESS_VIOLATION && code != EXCEPTION_GUARD_PAGE {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        let rip = (*info).context.add(CONTEXT_RIP).cast::<u64>();
        if let Some(on) = crate::guard_small::recovery(*rip) {
            *rip = on;
            return EXCEPTION_CONTINUE_EXECUTION;
        }
        let pc = *rip;
        if pc >= (&raw const x4_guard_fast_start) as u64 && pc < (&raw const x4_guard_fast_end) as u64 {
            *rip = (&raw const x4_guard_fast_recovery) as u64;
            return EXCEPTION_CONTINUE_EXECUTION;
        }
        if pc == (&raw const x4_guard_fault_point) as u64 {
            *rip = (&raw const x4_guard_recovery_point) as u64;
            return EXCEPTION_CONTINUE_EXECUTION;
        }
        if code == EXCEPTION_ACCESS_VIOLATION {
            if pc >= (&raw const x4_guard_sample_fast_start) as u64
                && pc < (&raw const x4_guard_sample_fast_end) as u64
            {
                *rip = (&raw const x4_guard_sample_fast_recovery) as u64;
                return EXCEPTION_CONTINUE_EXECUTION;
            }
            if pc == (&raw const x4_guard_sample_fault_point) as u64 {
                *rip = (&raw const x4_guard_sample_recovery_point) as u64;
                return EXCEPTION_CONTINUE_EXECUTION;
            }
        }
    }
    EXCEPTION_CONTINUE_SEARCH
}

#[cfg(windows)]
static INSTALLED: AtomicU8 = AtomicU8::new(0);

#[cfg(windows)]
fn install() -> bool {
    if INSTALLED.load(Ordering::Acquire) == 2 {
        return true;
    }
    if INSTALLED.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        // SAFETY: registering a handler function that lives for the process (this DLL is never unloaded while armed).
        let added = unsafe { AddVectoredExceptionHandler(0, handler as *const c_void) };
        INSTALLED.store(if added.is_null() { 0 } else { 2 }, Ordering::Release);
        return !added.is_null();
    }
    while INSTALLED.load(Ordering::Acquire) == 1 {
        core::hint::spin_loop();
    }
    INSTALLED.load(Ordering::Acquire) == 2
}

#[cfg(not(windows))]
mod linux_signal {
    use core::cell::UnsafeCell;
    use core::ffi::{c_int, c_void};
    use core::sync::atomic::{AtomicU8, Ordering};

    use crate::platform::libc::{self, SigAction};

    struct PriorAction(UnsafeCell<SigAction>);
    // SAFETY: written once during install() while STATE == 1 before publishing STATE == 2 with Release.
    unsafe impl Sync for PriorAction {}

    static STATE: AtomicU8 = AtomicU8::new(0);
    static OLD_SIGSEGV: PriorAction = PriorAction(UnsafeCell::new(SigAction::ZERO));
    static OLD_SIGBUS: PriorAction = PriorAction(UnsafeCell::new(SigAction::ZERO));

    extern "C" fn handler(signal: c_int, info: *mut c_void, ucontext: *mut c_void) {
        if !ucontext.is_null() {
            // SAFETY: kernel delivers a valid x86-64 ucontext_t; gregs[REG_RIP] is at byte offset 168.
            unsafe {
                let rip = ucontext.cast::<u8>().add(libc::UC_MCONTEXT_RIP).cast::<u64>();
                if *rip == (&raw const super::x4_guard_fault_point) as u64 {
                    *rip = (&raw const super::x4_guard_recovery_point) as u64;
                    return;
                }
                if let Some(on) = crate::guard_small::recovery(*rip) {
                    *rip = on;
                    return;
                }
            }
        }
        // Not our `rep movsb` fault point: chain to the prior handler (if any) or restore SIG_DFL.
        let prior = if signal == libc::SIGSEGV { &OLD_SIGSEGV } else { &OLD_SIGBUS };
        // SAFETY: prior was initialized before sigaction installed this handler.
        let old = unsafe { *prior.0.get() };
        if old.handler != libc::SIG_DFL && old.handler != libc::SIG_IGN {
            if old.flags & libc::SA_SIGINFO != 0 {
                // SAFETY: prior handler was registered with SA_SIGINFO.
                let next: extern "C" fn(c_int, *mut c_void, *mut c_void) =
                    unsafe { core::mem::transmute(old.handler) };
                next(signal, info, ucontext);
            } else {
                // SAFETY: prior handler was a classic 1-argument signal handler.
                let next: extern "C" fn(c_int) = unsafe { core::mem::transmute(old.handler) };
                next(signal);
            }
            return;
        }
        let mut dfl = SigAction::ZERO;
        dfl.handler = libc::SIG_DFL;
        // SAFETY: restoring default signal action and re-raising the unhandled fault.
        unsafe {
            libc::sigaction(signal, &dfl, core::ptr::null_mut());
            libc::raise(signal);
        }
    }

    pub(super) fn install() -> bool {
        if STATE.load(Ordering::Acquire) == 2 {
            return true;
        }
        if STATE.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            let mut action = SigAction::ZERO;
            action.handler = handler as *const () as usize;
            action.flags = libc::SA_SIGINFO | libc::SA_NODEFER;
            // SAFETY: installing a static process-lifetime SA_SIGINFO handler for SIGSEGV and SIGBUS.
            let ok = unsafe {
                libc::sigaction(libc::SIGSEGV, &action, OLD_SIGSEGV.0.get()) == 0
                    && libc::sigaction(libc::SIGBUS, &action, OLD_SIGBUS.0.get()) == 0
            };
            STATE.store(if ok { 2 } else { 0 }, Ordering::Release);
            return ok;
        }
        while STATE.load(Ordering::Acquire) == 1 {
            core::hint::spin_loop();
        }
        STATE.load(Ordering::Acquire) == 2
    }
}

/// The handler is there: guarded copies and small loads may run.
pub(crate) fn ready() -> bool {
    #[cfg(windows)]
    {
        install()
    }
    #[cfg(not(windows))]
    {
        linux_signal::install()
    }
}

/// The bytes at `source` into `dest`; false when any byte of the source was unreadable (null source: false).
#[inline]
pub fn copy(dest: &mut [u8], source: *const u8) -> bool {
    if source.is_null() {
        return false;
    }
    if crate::guard_small::mode_for(source, dest.len()) == 2 {
        // SAFETY: dest is a live slice; mode_for allowed the read.
        return unsafe { crate::guard_small::copy(dest.as_mut_ptr(), source, dest.len()) };
    }
    #[cfg(not(windows))]
    {
        if linux_signal::install() {
            // SAFETY: dest is a live mutable slice; any fault at `x4_guard_fault_point` redirects to recovery.
            return unsafe { copy_raw(dest.as_mut_ptr(), source, dest.len()) != 0 };
        }
        // Fallback if sigaction registration failed: kernel checked copy via process_vm_readv.
        let (dest_pointer, length) = (dest.as_mut_ptr(), dest.len());
        // SAFETY: dest is a live mutable slice; the kernel reads the source and reports an unmapped byte.
        unsafe {
            crate::platform::win32::ReadProcessMemory(
                core::ptr::null_mut(),
                source,
                dest_pointer,
                length,
                core::ptr::null_mut(),
            ) != 0
        }
    }
    #[cfg(windows)]
    {
        if !install() {
            return false;
        }
        // SAFETY: dest is a live mutable slice; the source is guarded by the handler above.
        unsafe { copy_raw(dest.as_mut_ptr(), source, dest.len()) != 0 }
    }
}

/// The gate test's entry: the guarded copy (1 copied, 0 a byte faulted).
#[unsafe(no_mangle)]
pub extern "C" fn x4_guard_copy(dest: *mut u8, source: *const u8, n: usize) -> core::ffi::c_int {
    copy(crate::ffi::slice_mut(dest, n), source) as core::ffi::c_int
}

/// Access-violation-only guarded copy for C's `sample_copy_guarded` (guard pages continue exception search).
#[cfg(windows)]
#[unsafe(no_mangle)]
pub extern "C" fn x4_guard_sample_copy(dest: *mut u8, source: *const u8, n: usize) -> core::ffi::c_int {
    if source.is_null() || !install() {
        return 0;
    }
    // SAFETY: dest is a live mutable buffer of `n` bytes; access violations redirect to sample recovery.
    unsafe { (sample_copy_raw(dest, source, n) != 0) as core::ffi::c_int }
}

/// The gate test's benchmark: `count` guarded 8-byte reads of `source` (Rust copy); the sum read.
#[unsafe(no_mangle)]
pub extern "C" fn x4_guard_bench(source: *const u8, count: u64) -> u64 {
    let mut sum = 0u64;
    for _ in 0..count {
        let mut word = [0u8; 8];
        if copy(&mut word, core::hint::black_box(source)) {
            sum = sum.wrapping_add(u64::from_le_bytes(word));
        }
    }
    sum
}

/// The gate test's benchmark: `count` 8-byte reads of `source` through the gate's read (mem::read, the bridge).
#[unsafe(no_mangle)]
pub extern "C" fn x4_mem_bench(source: *const u8, count: u64) -> u64 {
    let mut sum = 0u64;
    for _ in 0..count {
        if let Some(word) = crate::mem::read::<u64>(core::hint::black_box(source)) {
            sum = sum.wrapping_add(word);
        }
    }
    sum
}

// ---- C's __try for Rust ----

/// The C shell's guard record (x4c_guard in x4/rust_bridge.h).
#[repr(C)]
pub struct CGuard {
    kind: c_int,
    code: u32,
    custom: Option<extern "C" fn(*mut c_void, *mut c_void) -> i32>,
    custom_context: *mut c_void,
    caught_code: u32,
    caught_address: *mut c_void,
}

/// What a guard's filter answers (C's EXCEPTION_EXECUTE_HANDLER or EXCEPTION_CONTINUE_SEARCH).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// Take the exception: the body ends here, the guard answers Err.
    Handle,
    /// Not ours: the search goes on to outer handlers.
    Search,
}

/// The exception a custom filter looks at (C's EXCEPTION_POINTERS), read only.
pub struct ExceptionInfo(*mut c_void);

#[repr(C)]
struct Pointers {
    record: *const Record,
    context: *const u8,
}

#[repr(C)]
struct Record {
    code: u32,
    flags: u32,
    next: *const Record,
    address: *mut c_void,
    count: u32,
    parameters: [usize; 15],
}

/// CONTEXT.Rsp (x64).
const CONTEXT_RSP: usize = 0x98;

impl ExceptionInfo {
    /// The EXCEPTION_POINTERS C hands over (a module's filter exported to C, called by a test with a synthetic
    /// record); None for NULL.
    pub fn from_c<T>(pointers: *const T) -> Option<ExceptionInfo> {
        if pointers.is_null() { None } else { Some(ExceptionInfo(pointers.cast_mut().cast())) }
    }

    /// The pointers' ExceptionRecord is not NULL (C's `p->ExceptionRecord` check).
    pub fn has_record(&self) -> bool {
        !self.pointers().record.is_null()
    }

    /// The pointers' ContextRecord is not NULL (C's `p->ContextRecord` check).
    pub fn has_context(&self) -> bool {
        !self.pointers().context.is_null()
    }

    fn pointers(&self) -> &Pointers {
        // SAFETY: Windows passes valid EXCEPTION_POINTERS to a filter for the length of the filter call.
        unsafe { &*self.0.cast::<Pointers>() }
    }

    fn record(&self) -> &Record {
        // SAFETY: as above; the record lives as long as the pointers.
        unsafe { &*self.pointers().record }
    }

    /// The exception code (GetExceptionCode()).
    pub fn code(&self) -> u32 {
        self.record().code
    }

    /// Where it happened (ExceptionRecord->ExceptionAddress).
    pub fn address(&self) -> crate::Address {
        crate::Address::new(self.record().address as usize)
    }

    /// ExceptionRecord->NumberParameters.
    pub fn parameter_count(&self) -> u32 {
        self.record().count
    }

    /// ExceptionRecord->ExceptionInformation[i] (0 past the count; an access violation's 0 = read/write/execute,
    /// 1 = the address).
    pub fn parameter(&self, i: usize) -> usize {
        if i < self.record().count as usize && i < 15 { self.record().parameters[i] } else { 0 }
    }

    /// ContextRecord->Rip.
    pub fn rip(&self) -> u64 {
        // SAFETY: the CONTEXT record of a filter call is a full x64 CONTEXT; Rip is at 0xf8.
        unsafe { self.pointers().context.add(CONTEXT_RIP).cast::<u64>().read_unaligned() }
    }

    /// ContextRecord->Rsp.
    pub fn rsp(&self) -> u64 {
        // SAFETY: as rip; Rsp is at 0x98.
        unsafe { self.pointers().context.add(CONTEXT_RSP).cast::<u64>().read_unaligned() }
    }

    /// A general register of the ContextRecord (C's `c->Rcx` and the like).
    pub fn register(&self, register: crate::Register) -> u64 {
        // SAFETY: as rip; the integer registers are at 0x78 + 8 n in machine order.
        unsafe { self.pointers().context.add(context_register(register)).cast::<u64>().read_unaligned() }
    }

    /// A walk of the stack from the fault (C's `CONTEXT walk = *c`).
    pub fn frames(&self) -> FrameWalk {
        let mut walk = FrameWalk { context: [0; CONTEXT_SIZE] };
        // SAFETY: the ContextRecord of a filter call is a full x64 CONTEXT (CONTEXT_SIZE bytes).
        unsafe {
            core::ptr::copy_nonoverlapping(self.pointers().context, walk.context.as_mut_ptr(), CONTEXT_SIZE)
        };
        walk
    }
}

/// sizeof(CONTEXT) on x64.
const CONTEXT_SIZE: usize = 0x4d0;
/// CONTEXT.Rax; each next general register 8 bytes on, in machine order.
const CONTEXT_RAX: usize = 0x78;
/// UNW_FLAG_NHANDLER.
const UNW_FLAG_NHANDLER: u32 = 0;

/// The CONTEXT offset of a general register.
const fn context_register(register: crate::Register) -> usize {
    CONTEXT_RAX + 8 * register.number() as usize
}

/// A stack walk: a CONTEXT (16-aligned, as Windows wants it) unwound frame by frame by the image's unwind tables
/// (the C modules' RtlLookupFunctionEntry + RtlVirtualUnwind loop).
#[derive(Clone)]
#[repr(C, align(16))]
pub struct FrameWalk {
    context: [u8; CONTEXT_SIZE],
}

impl FrameWalk {
    /// The caller's own registers now (C's RtlCaptureContext in the calling function): always inlined, so the
    /// walk starts in the caller's frame, which stays live while it walks.
    #[inline(always)]
    pub fn here() -> FrameWalk {
        let mut walk = FrameWalk { context: [0; CONTEXT_SIZE] };
        // SAFETY: a CONTEXT-sized, 16-aligned buffer of ours.
        unsafe { crate::os::RtlCaptureContext(walk.context.as_mut_ptr().cast()) };
        walk
    }

    /// A u64 of the CONTEXT.
    fn get(&self, offset: usize) -> u64 {
        u64::from_le_bytes(self.context[offset..offset + 8].try_into().unwrap_or([0; 8]))
    }

    /// Set a u64 of the CONTEXT.
    fn put(&mut self, offset: usize, value: u64) {
        self.context[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }

    /// The frame's Rip (0 when the walk ran out).
    #[inline]
    pub fn rip(&self) -> u64 {
        self.get(CONTEXT_RIP)
    }

    /// The frame's Rsp.
    #[inline]
    pub fn rsp(&self) -> u64 {
        self.get(CONTEXT_RSP)
    }

    /// A general register as the unwind left it for this frame (C's `c.Rdi` after RtlVirtualUnwind).
    #[inline]
    pub fn register(&self, register: crate::Register) -> u64 {
        self.get(context_register(register))
    }

    /// Restore one nonvolatile register or Rsp as a cached stack walk would.
    pub(crate) fn set_register(&mut self, register: crate::Register, value: u64) {
        self.put(context_register(register), value);
    }

    /// The aligned Windows register buffer while RtlVirtualUnwind updates this frame.
    pub(crate) fn context_mut(&mut self) -> crate::Ptr {
        self.context.as_mut_ptr().cast()
    }

    /// A walk from a CONTEXT another thread's registers filled (thread::Context::frames).
    pub(crate) fn from_context(context: &[u8; CONTEXT_SIZE]) -> FrameWalk {
        FrameWalk { context: *context }
    }

    /// A walk from a C `CONTEXT` C hands over by pointer (C's `CONTEXT walk = *context`): its CONTEXT_SIZE bytes
    /// copied by a guarded read; None when any of them is unreadable (where C's copy would fault).
    pub fn from_c(context: crate::Address) -> Option<FrameWalk> {
        let mut walk = FrameWalk { context: [0; CONTEXT_SIZE] };
        context.read_into(&mut walk.context).then_some(walk)
    }

    /// Go on from another place (C's `c.Rip = resume` before walking on).
    #[inline]
    pub fn set_rip(&mut self, rip: u64) {
        self.put(CONTEXT_RIP, rip);
    }

    /// One frame up, by the unwind table at Rip; false (the walk unchanged) when Rip has none (C's `break` of the
    /// table-only walks).
    pub fn step_by_table(&mut self) -> bool {
        self.step_by_table_at(self.rip())
    }

    /// As step_by_table, but the unwind table looked up at `lookup` (a return address's call: C's
    /// `RtlLookupFunctionEntry(pc - 1, ..)` for every frame above the first) while the unwind runs at Rip.
    pub fn step_by_table_at(&mut self, lookup: u64) -> bool {
        let mut module = 0u64;
        let rip = self.rip();
        // SAFETY: Windows' own lookup of a code address; null when there is no table.
        let function =
            unsafe { crate::os::RtlLookupFunctionEntry(lookup, &mut module, core::ptr::null_mut()) };
        if function.is_null() {
            return false;
        }
        let (mut handler, mut frame) = (core::ptr::null_mut(), 0u64);
        // SAFETY: the entry just found for this Rip and our 16-aligned CONTEXT, as the C loop calls it.
        unsafe {
            crate::os::RtlVirtualUnwind(
                UNW_FLAG_NHANDLER,
                module,
                rip,
                function,
                self.context.as_mut_ptr().cast(),
                &mut handler,
                &mut frame,
                core::ptr::null_mut(),
            )
        };
        true
    }

    /// One frame up as pres_fault_describe and rid_frame_at walk: by the unwind table at Rip, else a leaf (the
    /// return address read at Rsp through the gate's guarded read, Rsp + 8); false when that read fails.
    pub fn step(&mut self) -> bool {
        self.step_at(self.rip())
    }

    /// As step, with the unwind table looked up at `lookup` (step_by_table_at): step_watch's walk of another
    /// thread, which looks a return address up at `pc - 1`.
    pub fn step_at(&mut self, lookup: u64) -> bool {
        if self.step_by_table_at(lookup) {
            return true;
        }
        let rsp = self.rsp();
        let Some(back) = crate::Address::new(rsp as usize).read::<u64>() else {
            return false;
        };
        self.put(CONTEXT_RIP, back);
        self.put(CONTEXT_RSP, rsp.wrapping_add(8));
        true
    }
}

/// An exception filter or vectored handler of a module (C's `LONG WINAPI f(EXCEPTION_POINTERS *)`: an
/// LPTOP_LEVEL_EXCEPTION_FILTER or a PVECTORED_EXCEPTION_HANDLER), made by `x4::exception_handler!`. A state field
/// `Option<Handler>` is C's LPTOP_LEVEL_EXCEPTION_FILTER; two are equal when they are the same function (C's
/// `now == crash_note_filter`).
#[repr(transparent)]
#[derive(Clone, Copy, Debug)]
pub struct Handler(extern "system" fn(*mut c_void) -> i32);

impl PartialEq for Handler {
    fn eq(&self, other: &Handler) -> bool {
        self.0 as usize == other.0 as usize
    }
}
impl Eq for Handler {}

impl Handler {
    /// The entry `exception_handler!` defined, as a handler to install or compare.
    pub const fn new(entry: extern "system" fn(*mut c_void) -> i32) -> Handler {
        Handler(entry)
    }

    /// Call it with the exception in hand (C's `crash_note_previous(info)`; None = C's NULL): its answer.
    pub fn call(self, info: Option<&ExceptionInfo>) -> i32 {
        (self.0)(info.map_or(core::ptr::null_mut(), |info| info.0))
    }
}

/// C's `SetUnhandledExceptionFilter(filter)` (None = NULL): the last-chance filter before it (None for NULL).
pub fn set_unhandled_filter(filter: Option<Handler>) -> Option<Handler> {
    // SAFETY: a nullable function pointer of Windows' filter type (Handler is a transparent extern "system" fn).
    unsafe { crate::os::SetUnhandledExceptionFilter(filter) }
}

/// A vectored handler's registration (C's PVOID from AddVectoredExceptionHandler); a state field
/// `Option<Vectored>` is C's `PVOID`.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Vectored(core::ptr::NonNull<c_void>);

// SAFETY: a transparent non-null pointer, so its Option is C's PVOID with None as NULL.
unsafe impl crate::c::SameLayout<*mut c_void> for Option<Vectored> {}

/// C's `AddVectoredExceptionHandler(first ? 1 : 0, handler)`: its registration, None when Windows refused.
pub fn add_vectored(first: bool, handler: Handler) -> Option<Vectored> {
    // SAFETY: a handler function that lives for the process (a module's static function).
    let added = unsafe { AddVectoredExceptionHandler(u32::from(first), handler.0 as *const c_void) };
    core::ptr::NonNull::new(added).map(Vectored)
}

/// C's `RemoveVectoredExceptionHandler(handle)`: true when Windows removed the registration.
pub fn remove_vectored(handle: Vectored) -> bool {
    // SAFETY: a handle previously returned by AddVectoredExceptionHandler.
    unsafe { crate::os::RemoveVectoredExceptionHandler(handle.0.as_ptr()) != 0 }
}

/// The exception a C filter would see at the caller (crash_note's EXIT_NOTE line): C's `RtlCaptureContext(&c)`, an
/// EXCEPTION_RECORD zeroed but for ExceptionAddress = c.Rip, and `EXCEPTION_POINTERS info = {&r, &c}`; `body` gets
/// it as a filter gets its own. Always inlined, so the context is the caller's.
#[inline(always)]
pub fn with_exception_here<R>(body: impl FnOnce(&ExceptionInfo) -> R) -> R {
    let walk = FrameWalk::here();
    let record = Record {
        code: 0,
        flags: 0,
        next: core::ptr::null(),
        address: walk.rip() as *mut c_void,
        count: 0,
        parameters: [0; 15],
    };
    let pointers = Pointers { record: &record, context: walk.context.as_ptr() };
    body(&ExceptionInfo((&raw const pointers).cast_mut().cast()))
}

/// Define a module's exception filter or vectored handler for Windows:
/// `x4::exception_handler!(fn crash_note_filter_entry = filter);` makes
/// `extern "system" fn crash_note_filter_entry(EXCEPTION_POINTERS *) -> LONG` that answers
/// `filter(Option<&ExceptionInfo>) -> i32` (None for C's NULL pointers); install it as
/// `Handler::new(crash_note_filter_entry)`.
#[macro_export]
macro_rules! exception_handler {
    ($(#[$meta:meta])* $vis:vis fn $name:ident = $body:path) => {
        $(#[$meta])*
        $vis extern "system" fn $name(info: *mut core::ffi::c_void) -> i32 {
            $body($crate::guard::ExceptionInfo::from_c(info).as_ref())
        }
    };
}

/// Which exceptions a guard takes (the C `__except` filters of the gate's modules).
#[derive(Clone, Copy)]
pub enum Filter {
    /// `GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION`
    AccessViolation,
    /// an access violation or a guard-page fault
    AccessOrGuardPage,
    /// `EXCEPTION_EXECUTE_HANDLER`: every exception
    Any,
    /// one code (our own raised codes 0xe04...)
    Code(u32),
    /// a filter function of the module (it may record the exception for a status row)
    Custom(fn(&ExceptionInfo) -> Verdict),
}

/// The exception a guard took.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fault {
    /// Its code (EXCEPTION_ACCESS_VIOLATION, or one of ours).
    pub code: u32,
    /// Where it happened.
    pub address: crate::Address,
}

/// The custom filter's way from C back to the Rust function.
extern "C" fn custom_filter(info: *mut c_void, context: *mut c_void) -> i32 {
    // SAFETY: context is the fn pointer `catch` stored, alive for the guarded call.
    let filter = unsafe { *context.cast::<fn(&ExceptionInfo) -> Verdict>() };
    match filter(&ExceptionInfo(info)) {
        Verdict::Handle => 1,
        Verdict::Search => 0,
    }
}

/// C's `__try { body } __except (filter) { ... }`: Ok with the body's value, or Err with the exception the filter
/// took (the rest of the body did not run).
pub fn catch<R, F: FnOnce() -> R>(filter: Filter, body: F) -> Result<R, Fault> {
    struct Call<F, R> {
        body: Option<F>,
        result: Option<R>,
    }
    extern "C" fn trampoline<F: FnOnce() -> R, R>(context: *mut c_void) {
        // SAFETY: context is the &mut Call passed below, live for the whole C call.
        let call = unsafe { &mut *context.cast::<Call<F, R>>() };
        if let Some(body) = call.body.take() {
            call.result = Some(body());
        }
    }
    let mut custom_fn: fn(&ExceptionInfo) -> Verdict = |_| Verdict::Search;
    let (kind, code) = match filter {
        Filter::AccessViolation => (0, 0),
        Filter::AccessOrGuardPage => (1, 0),
        Filter::Any => (2, 0),
        Filter::Code(code) => (3, code),
        Filter::Custom(f) => {
            custom_fn = f;
            (4, 0)
        }
    };
    let mut guard = CGuard {
        kind,
        code,
        custom: Some(custom_filter),
        custom_context: (&raw mut custom_fn).cast(),
        caught_code: 0,
        caught_address: core::ptr::null_mut(),
    };
    let mut call = Call { body: Some(body), result: None };
    // SAFETY: the C shell runs trampoline(&mut call) inside __try with the guard's filter; both records outlive it.
    let returned = unsafe { bridge::x4c_try(&mut guard, trampoline::<F, R>, (&raw mut call).cast()) } != 0;
    match (returned, call.result) {
        (true, Some(result)) => Ok(result),
        _ => Err(Fault {
            code: guard.caught_code,
            address: crate::Address::new(guard.caught_address as usize),
        }),
    }
}

/// C's `__try { body } __finally { cleanup }`: `cleanup` runs after the body, also when an exception unwinds
/// through it (then the exception goes on; nothing after this call runs).
pub fn finally<R: Default, F: FnOnce() -> R, C: FnOnce()>(body: F, cleanup: C) -> R {
    struct Call<F, C, R> {
        body: Option<F>,
        cleanup: Option<C>,
        result: R,
    }
    extern "C" fn run_body<F: FnOnce() -> R, C: FnOnce(), R>(context: *mut c_void) {
        // SAFETY: context is the &mut Call passed below, live for the whole C call.
        let call = unsafe { &mut *context.cast::<Call<F, C, R>>() };
        if let Some(body) = call.body.take() {
            call.result = body();
        }
    }
    extern "C" fn run_cleanup<F: FnOnce() -> R, C: FnOnce(), R>(context: *mut c_void) {
        // SAFETY: as run_body.
        let call = unsafe { &mut *context.cast::<Call<F, C, R>>() };
        if let Some(cleanup) = call.cleanup.take() {
            cleanup();
        }
    }
    let mut call = Call { body: Some(body), cleanup: Some(cleanup), result: R::default() };
    // SAFETY: the C shell runs run_body inside __try and run_cleanup in __finally; `call` outlives both.
    unsafe {
        bridge::x4c_try_finally(run_body::<F, C, R>, run_cleanup::<F, C, R>, (&raw mut call).cast());
    }
    call.result
}

/// C's `RaiseException(code, 0, 0, NULL)`: our own exception, for a guard with `Filter::Code(code)` above us.
pub fn raise(code: u32) {
    // SAFETY: a plain Windows call; the exception unwinds to the guard that takes it.
    unsafe { crate::os::RaiseException(code, 0, 0, core::ptr::null()) }
}

/// C's `RaiseException(code, flags, n, arguments)`.
pub fn raise_with(code: u32, flags: u32, arguments: &[usize]) {
    // SAFETY: as raise; Windows copies the arguments.
    unsafe { crate::os::RaiseException(code, flags, arguments.len() as u32, arguments.as_ptr()) }
}

/// The gate test's entry: catch(filter kind, a body that faults at `address` (0: none) or raises `code`).
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_catch(kind: c_int, code: u32, address: usize, raise_code: u32) -> u64 {
    let filter = match kind {
        0 => Filter::AccessViolation,
        1 => Filter::AccessOrGuardPage,
        2 => Filter::Any,
        3 => Filter::Code(code),
        _ => Filter::Custom(|info| {
            if info.code() == 0xc000_0005 && info.parameter(0) == 0 {
                Verdict::Handle
            } else {
                Verdict::Search
            }
        }),
    };
    let result = catch(filter, || {
        if raise_code != 0 {
            raise(raise_code);
        }
        if address != 0 {
            // A read of a bad address in our own code (the case a guard exists for).
            let value = core::hint::black_box(address as *const u64);
            // SAFETY: deliberately faulting read under the guard (the test's purpose).
            return unsafe { value.read_volatile() };
        }
        7
    });
    match result {
        Ok(value) => value,
        Err(fault) => 0xdead_0000_0000_0000 | u64::from(fault.code),
    }
}

/// The gate test's entry: finally(a body that raises `raise_code` (0: none) and answers 5, a cleanup that sets
/// `*cleaned`).
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_finally(raise_code: u32, cleaned: *mut c_int) -> c_int {
    finally(
        || {
            if raise_code != 0 {
                raise(raise_code);
            }
            5
        },
        || crate::ffi::put(cleaned, 1),
    )
}

// ---- __finally with AbnormalTermination(), and raw copies inside a guard ----

/// How a `finally_flow` body ended, as C's __try block ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flow<R> {
    /// It ran to its end (AbnormalTermination() is false).
    Done(R),
    /// It left by C's `return`, `goto` or `break` out of the __try (AbnormalTermination() is true).
    Leave(R),
}

/// C's `__try { body } __finally { cleanup(AbnormalTermination()) }`: `abnormal` is true when the body left early
/// (`Flow::Leave`) or an exception unwound through it (then the exception goes on; nothing after this call runs).
pub fn finally_flow<R: Default, F: FnOnce() -> Flow<R>, C: FnOnce(bool)>(body: F, cleanup: C) -> R {
    struct Call<F, C, R> {
        body: Option<F>,
        cleanup: Option<C>,
        result: R,
        left: bool,
    }
    extern "C" fn run_body<F: FnOnce() -> Flow<R>, C: FnOnce(bool), R>(context: *mut c_void) {
        // SAFETY: context is the &mut Call passed below, live for the whole C call.
        let call = unsafe { &mut *context.cast::<Call<F, C, R>>() };
        if let Some(body) = call.body.take() {
            match body() {
                Flow::Done(result) => call.result = result,
                Flow::Leave(result) => {
                    call.result = result;
                    call.left = true;
                }
            }
        }
    }
    extern "C" fn run_cleanup<F: FnOnce() -> Flow<R>, C: FnOnce(bool), R>(
        context: *mut c_void,
        unwound: c_int,
    ) {
        // SAFETY: as run_body.
        let call = unsafe { &mut *context.cast::<Call<F, C, R>>() };
        if let Some(cleanup) = call.cleanup.take() {
            cleanup(unwound != 0 || call.left);
        }
    }
    let mut call = Call { body: Some(body), cleanup: Some(cleanup), result: R::default(), left: false };
    // SAFETY: the C shell runs run_body inside __try and run_cleanup(AbnormalTermination()) in __finally.
    unsafe {
        bridge::x4c_try_finally_flow(run_body::<F, C, R>, run_cleanup::<F, C, R>, (&raw mut call).cast());
    }
    call.result
}

/// Inside `catch_scope`: unguarded reads of X4 memory, as C's code inside a `__try` reads without read_local. A
/// fault ends the guarded body exactly as it ends C's __try block. The scope cannot leave its closure.
pub struct Scope {
    _private: (),
}

impl Scope {
    /// Copy `dest.len()` bytes from `source` with a plain copy (C's memcpy inside the __try).
    pub fn copy(&self, dest: &mut [u8], source: crate::Address) {
        // SAFETY: a fault in this copy is caught by the enclosing catch_scope's C __try (the only place a Scope
        // exists); dest is a live slice of ours.
        unsafe {
            core::ptr::copy_nonoverlapping(
                core::hint::black_box(source.as_c().cast_const()),
                dest.as_mut_ptr(),
                dest.len(),
            )
        }
    }

    /// A plain load of a value at `source` (C's `*(T *)p` inside the __try).
    pub fn read<T: crate::mem::Plain>(&self, source: crate::Address) -> T {
        // SAFETY: as copy; any bytes are a valid T (Plain).
        unsafe { crate::mem::load_volatile(source.as_c().cast::<T>()) }
    }
}

/// C's `__try { memcpy(dest, source, n); } __except (access violation)`: the same answer as
/// `catch_scope(Filter::AccessViolation, |scope| scope.copy(dest, source)).is_ok()` in one C call (no closure, no
/// fault record), for hot paths whose C guards a plain copy. True when copied.
#[inline]
pub fn catch_copy(dest: &mut [u8], source: crate::Address) -> bool {
    crate::bridge::copy_guarded(dest, source)
}

/// C's `__try { body with plain reads } __except (filter) { ... }`: `catch` whose body gets a `Scope` for plain reads
/// of X4 memory (a fault there is taken by `filter`).
pub fn catch_scope<R, F: FnOnce(&Scope) -> R>(filter: Filter, body: F) -> Result<R, Fault> {
    let scope = Scope { _private: () };
    catch(filter, || body(&scope))
}

/// The gate test's entry: catch_scope(access violation) copying 8 bytes from `source`; the bytes or a fault marker.
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_catch_scope(source: usize) -> u64 {
    match catch_scope(Filter::AccessViolation, |scope| {
        let mut bytes = [0u8; 8];
        scope.copy(&mut bytes, crate::Address::new(source));
        u64::from_le_bytes(bytes)
    }) {
        Ok(value) => value,
        Err(fault) => 0xdead_0000_0000_0000 | u64::from(fault.code),
    }
}

/// The gate test's entry: finally_flow whose body raises `raise_code` (0: none) or leaves early (`leave`), the
/// cleanup storing AbnormalTermination() into `*abnormal`.
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_finally_flow(raise_code: u32, leave: c_int, abnormal: *mut c_int) -> c_int {
    finally_flow(
        || {
            if raise_code != 0 {
                raise(raise_code);
            }
            if leave != 0 { Flow::Leave(3) } else { Flow::Done(5) }
        },
        |was_abnormal| crate::ffi::put(abnormal, c_int::from(was_abnormal)),
    )
}

//! The gate's locks: a Windows CRITICAL_SECTION (recursive), shared with C by name.
//!
//! A section held while X4's code runs below us must be left even when an SEH exception unwinds through (C's
//! __try/__finally). Rust has no SEH; `Lock::with` runs the body inside the C core's one-line __try/__finally
//! shell (x4c_call_locked), so the lock is released exactly as in C.
use core::cell::UnsafeCell;
#[cfg(windows)]
use core::ffi::c_int;
use core::ffi::c_void;

#[cfg(windows)]
use crate::bridge;
use crate::os::{
    EnterCriticalSection, InitializeCriticalSection, LeaveCriticalSection, TryEnterCriticalSection,
};

/// A CRITICAL_SECTION's 40 bytes, 16-aligned (see Global) (C declares it `extern CRITICAL_SECTION name;`).
#[repr(C, align(16))]
pub struct Lock(UnsafeCell<[u8; 40]>);

// SAFETY: a CRITICAL_SECTION is made to be shared between threads; Windows serializes access.
unsafe impl Sync for Lock {}

impl Lock {
    /// Zeroed, not initialized (C's static CRITICAL_SECTION).
    pub const fn new() -> Self {
        Self(UnsafeCell::new([0; 40]))
    }

    fn raw(&self) -> *mut c_void {
        self.0.get().cast()
    }

    /// InitializeCriticalSection (once, before any use).
    pub fn init(&self) {
        // SAFETY: our own 40-byte, 8-aligned storage.
        unsafe { InitializeCriticalSection(self.raw()) }
    }

    /// Enter and leave around `body`; the leave also runs when an SEH exception unwinds through `body`.
    pub fn with<R: Copy + Default, F: FnOnce() -> R>(&self, body: F) -> R {
        call_locked(self.raw(), body)
    }

    /// Enter and leave around `body` without the SEH shell (for bodies that never run X4's code).
    pub fn plain<R>(&self, body: impl FnOnce() -> R) -> R {
        // SAFETY: an initialized section (the module initializes it before arming).
        unsafe { EnterCriticalSection(self.raw()) };
        let result = body();
        // SAFETY: as above, entered just now by this thread.
        unsafe { LeaveCriticalSection(self.raw()) };
        result
    }
}

impl Default for Lock {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(windows)]
unsafe extern "system" {
    pub(crate) fn AcquireSRWLockExclusive(lock: *mut c_void);
    pub(crate) fn ReleaseSRWLockExclusive(lock: *mut c_void);
    fn AcquireSRWLockShared(lock: *mut c_void);
    fn ReleaseSRWLockShared(lock: *mut c_void);
}
#[cfg(not(windows))]
pub(crate) use crate::platform::win32::{AcquireSRWLockExclusive, ReleaseSRWLockExclusive};
#[cfg(not(windows))]
use crate::platform::win32::{AcquireSRWLockShared, ReleaseSRWLockShared};

/// A Windows SRWLOCK of our own (C's `static SRWLOCK lock = SRWLOCK_INIT;`), 16-aligned (see Global); C sees it as an
/// SRWLOCK through the module's c_api.rs. Not recursive. Nothing is left on an unwind, as C's plain
/// Acquire/Release pairs leave nothing either.
#[repr(C, align(16))]
pub struct SrwLock(UnsafeCell<usize>);

// SAFETY: an SRWLOCK is made to be shared between threads; Windows serializes access.
unsafe impl Sync for SrwLock {}

impl SrwLock {
    /// SRWLOCK_INIT.
    pub const fn new() -> Self {
        Self(UnsafeCell::new(0))
    }

    fn raw(&self) -> *mut c_void {
        self.0.get().cast()
    }

    /// AcquireSRWLockExclusive, `body`, ReleaseSRWLockExclusive.
    pub fn with_exclusive<R>(&self, body: impl FnOnce() -> R) -> R {
        // SAFETY: our own initialized SRWLOCK.
        unsafe { AcquireSRWLockExclusive(self.raw()) };
        let result = body();
        // SAFETY: acquired just now by this thread.
        unsafe { ReleaseSRWLockExclusive(self.raw()) };
        result
    }

    /// As `with_exclusive`, with `last` behind `body`, and both `last` and the release also run when a fault goes through
    /// `body` (C's __try / __finally): for a lock held round code of X4's whose faults somebody further out catches.
    pub fn with_exclusive_finally<R: Default>(&self, body: impl FnOnce() -> R, last: impl FnOnce()) -> R {
        // SAFETY: our own initialized SRWLOCK.
        unsafe { AcquireSRWLockExclusive(self.raw()) };
        crate::guard::finally(body, || {
            last();
            // SAFETY: acquired above by this thread, which unwinds or returns here.
            unsafe { ReleaseSRWLockExclusive(self.raw()) };
        })
    }

    /// AcquireSRWLockShared, `body`, ReleaseSRWLockShared.
    pub fn with_shared<R>(&self, body: impl FnOnce() -> R) -> R {
        // SAFETY: our own initialized SRWLOCK.
        unsafe { AcquireSRWLockShared(self.raw()) };
        let result = body();
        // SAFETY: acquired just now by this thread.
        unsafe { ReleaseSRWLockShared(self.raw()) };
        result
    }

    /// The address C sees (`SRWLOCK *`).
    pub fn as_ptr(&self) -> *mut c_void {
        self.raw()
    }
}

impl Default for SrwLock {
    fn default() -> Self {
        Self::new()
    }
}

/// A neighbour's SRWLOCK that C owns (C's `static SRWLOCK created_lock`), reached in place through a c_api
/// `c_vars` entry (`created_lock: SRWLOCK = "created_lock";`) and taken as the C module takes it. Not recursive;
/// nothing is left on an unwind, as C's plain Acquire/Release pairs leave nothing either.
impl crate::c::CVar<crate::c::SRWLOCK> {
    /// AcquireSRWLockExclusive, `body`, ReleaseSRWLockExclusive on C's lock.
    pub fn with_exclusive<R>(&self, body: impl FnOnce() -> R) -> R {
        let lock = self.as_ptr().cast::<c_void>();
        // SAFETY: the address of C's static SRWLOCK (the shell's _Static_assert checks the type), live for the
        // process, initialised by C (SRWLOCK_INIT or zero).
        unsafe { AcquireSRWLockExclusive(lock) };
        let result = body();
        // SAFETY: acquired just now by this thread.
        unsafe { ReleaseSRWLockExclusive(lock) };
        result
    }

    /// AcquireSRWLockShared, `body`, ReleaseSRWLockShared on C's lock.
    pub fn with_shared<R>(&self, body: impl FnOnce() -> R) -> R {
        let lock = self.as_ptr().cast::<c_void>();
        // SAFETY: as with_exclusive.
        unsafe { AcquireSRWLockShared(lock) };
        let result = body();
        // SAFETY: acquired just now by this thread.
        unsafe { ReleaseSRWLockShared(lock) };
        result
    }
}

/// One of X4's own CRITICAL_SECTIONs (a lock inside an X4 object or global), entered as the gate's C enters it.
#[derive(Clone, Copy, Debug)]
pub struct X4Lock(crate::address::Address);

impl X4Lock {
    /// The CRITICAL_SECTION at `address` in X4's memory.
    pub fn at(address: crate::address::Address) -> Self {
        Self(address)
    }

    /// EnterCriticalSection, `body`, LeaveCriticalSection (C's plain pair: nothing is left on an unwind).
    pub fn plain<R>(self, body: impl FnOnce() -> R) -> R {
        // SAFETY: X4's own initialized CRITICAL_SECTION, as the C module's EnterCriticalSection call assumes.
        unsafe { EnterCriticalSection(self.0.as_c().cast()) };
        let result = body();
        // SAFETY: entered just now by this thread.
        unsafe { LeaveCriticalSection(self.0.as_c().cast()) };
        result
    }

    /// As `plain`, and the section is left also when an SEH exception unwinds through `body` (C's
    /// __try/__finally around the pair).
    pub fn with<R: Copy + Default, F: FnOnce() -> R>(self, body: F) -> R {
        call_locked(self.0.as_c().cast(), body)
    }

    /// C's `InitializeCriticalSection(section)` on memory of ours that X4 then uses as its lock (gravidar_shadow's
    /// record handed to X4 by address): the 40 bytes at the address must be writable and not yet a live section.
    pub fn initialize(self) {
        // SAFETY: the caller's writable memory of CRITICAL_SECTION size (40 bytes), not a section in use, as C's
        // call on the same bytes assumes.
        unsafe { InitializeCriticalSection(self.0.as_c().cast()) };
    }

    /// EnterCriticalSection alone (C's enter in one call, left by `leave` in a later one, as gravidar's hold).
    pub fn enter(self) {
        // SAFETY: X4's own initialized CRITICAL_SECTION, as the C module's EnterCriticalSection call assumes.
        unsafe { EnterCriticalSection(self.0.as_c().cast()) };
    }

    /// LeaveCriticalSection alone, of a section this thread entered by `enter` or `try_enter`.
    pub fn leave(self) {
        // SAFETY: as enter; the caller entered it (C's own rule for its pair).
        unsafe { LeaveCriticalSection(self.0.as_c().cast()) };
    }

    /// C's `TryEnterCriticalSection(section)`: true when this thread now holds it (leave it with `leave`).
    pub fn try_enter(self) -> bool {
        // SAFETY: as enter.
        unsafe { TryEnterCriticalSection(self.0.as_c().cast()) != 0 }
    }

    /// After a fault skipped X4's own LeaveCriticalSection: leave the section when this thread owns it (C's plain
    /// read of `OwningThread == (HANDLE)GetCurrentThreadId()`, then LeaveCriticalSection); whether it left.
    pub fn leave_if_owned(self) -> bool {
        let owner = self.0.offset(OWNING_THREAD).load_plain::<usize>();
        if owner != crate::os::thread_id() as usize {
            return false;
        }
        // SAFETY: X4's own initialized CRITICAL_SECTION that this thread owns (checked just now), as C's call.
        unsafe { LeaveCriticalSection(self.0.as_c().cast()) };
        true
    }
}

/// CRITICAL_SECTION.OwningThread (x64).
const OWNING_THREAD: usize = 0x10;

/// Enter `section`, run `body` inside the C core's __try/__finally shell (x4c_call_locked), leave on every exit.
#[cfg(windows)]
fn call_locked<R: Copy + Default, F: FnOnce() -> R>(section: *mut c_void, body: F) -> R {
    struct Call<F, R> {
        body: Option<F>,
        result: R,
    }
    extern "C" fn trampoline<F: FnOnce() -> R, R>(context: *mut c_void) -> c_int {
        // SAFETY: context is the &mut Call passed below, live for the whole C call.
        let call = unsafe { &mut *context.cast::<Call<F, R>>() };
        if let Some(body) = call.body.take() {
            call.result = body();
        }
        0
    }
    let mut call = Call { body: Some(body), result: R::default() };
    // SAFETY: the C shell enters the section, calls trampoline(&mut call) inside __try, leaves in __finally.
    unsafe {
        bridge::x4c_call_locked(section, trampoline::<F, R>, (&raw mut call).cast());
    }
    call.result
}

/// Enter `section`, run `body` under the POSIX fault-guard `finally`, and leave on every exit.
#[cfg(not(windows))]
fn call_locked<R: Copy + Default, F: FnOnce() -> R>(section: *mut c_void, body: F) -> R {
    // SAFETY: `section` is an initialized 40-byte futex CRITICAL_SECTION from `platform::win32`.
    unsafe { EnterCriticalSection(section) };
    crate::guard::finally(body, || {
        // SAFETY: entered just above by this thread.
        unsafe { LeaveCriticalSection(section) };
    })
}

// SAFETY: a Lock is the CRITICAL_SECTION's 40 bytes at offset 0 inside an UnsafeCell (C enters it by pointer).
unsafe impl crate::c::CField<crate::c::CRITICAL_SECTION> for Lock {
    fn c_pointer(&self) -> *mut crate::c::CRITICAL_SECTION {
        self.0.get().cast()
    }
}

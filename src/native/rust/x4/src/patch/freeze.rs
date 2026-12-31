//! The thread freezer: every other thread of the process suspended while this one rewrites X4's code (or a
//! thread's MXCSR), then all resumed. C's pmath_freeze / pmath_thaw (determinism/float/portable_math.h), call for
//! call: the page-protection lock (x4/code_protect.h, through the bridge) is taken before the first suspend and
//! left after the last resume, so no suspended thread holds it; NtGetNextThread passes repeat until one finds no
//! thread not yet suspended (16 passes at most); no heap between freeze and thaw.
use core::cell::UnsafeCell;
use core::ffi::c_void;
#[cfg(windows)]
use core::sync::atomic::AtomicUsize;
use core::sync::atomic::{AtomicU64, Ordering};

#[cfg(windows)]
use crate::bridge;
use crate::thread::Handle;

/// The most threads one freeze suspends (C's PMATH_MAX_THREADS); one more and the freeze gives up.
pub const MAX_THREADS: usize = 4096;
/// The passes over the process's threads before the freeze gives up.
const PASSES: usize = 16;
/// NtGetNextThread's rights: suspend and resume, get and set the context, query information.
#[cfg(windows)]
const RIGHTS: u32 = 0x2 | 0x8 | 0x10 | 0x40;

/// NtGetNextThread (ntdll, looked up by name once, as C caches it).
#[cfg(windows)]
type NextFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, u32, u32, *mut *mut c_void) -> i32;

#[cfg(windows)]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const core::ffi::c_char) -> *mut c_void;
    fn GetThreadId(thread: *mut c_void) -> u32;
}

/// The suspended threads' handles and ids (C's pmath_frozen / pmath_frozen_ids / pmath_frozen_count).
struct Table {
    handles: [*mut c_void; MAX_THREADS],
    ids: [u32; MAX_THREADS],
    count: usize,
}

/// The one table of the process, used only by the thread that holds the freeze lock.
struct Shelf(UnsafeCell<Table>);

// SAFETY: the table is read and written only while the calling thread holds the exclusive freeze lock
// (Windows: x4c_cprot_enter/leave SRWLOCK; Linux: linux_freeze::LOCK futex mutex).
unsafe impl Sync for Shelf {}

static TABLE: Shelf = Shelf(UnsafeCell::new(Table {
    handles: [core::ptr::null_mut(); MAX_THREADS],
    ids: [0; MAX_THREADS],
    count: 0,
}));

/// NtGetNextThread once found (0 = not looked up or missing: C looks again on the next freeze).
#[cfg(windows)]
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// The table, for the lock holder only.
#[allow(clippy::mut_from_ref)]
fn table() -> &'static mut Table {
    // SAFETY: called only while this thread holds the freeze lock (freeze, Frozen's methods, thaw), and
    // never while another reference from this function is alive (each use is one short statement or loop).
    unsafe { &mut *TABLE.0.get() }
}

/// Freezes so far, those that gave up too, and the nanoseconds from their first suspend to their last resume.
static STOPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// See `STOPS`. Hooks go in once: a count that grows in every step of a running game is a try made again and again, and
/// each one stops the whole game.
pub fn stops() -> [u64; 2] {
    STOPS.each_ref().map(|own| own.load(Ordering::Relaxed))
}

/// Every other thread of the process suspended, the freeze lock held: the freeze. Thawed by `thaw` or
/// when dropped. Not nested (one table, as C's).
pub struct Frozen {
    /// When it began (`os::now_ns`).
    since: u64,
}

impl Frozen {
    /// It begins now.
    fn begin() -> Self {
        Self { since: crate::os::now_ns() }
    }
}

/// C's pmath_freeze: Some(the freeze) with every other thread suspended; None with nothing suspended and the lock
/// not held (NtGetNextThread missing, more than MAX_THREADS threads, or 16 passes that kept finding new threads).
#[cfg(windows)]
pub fn freeze() -> Option<Frozen> {
    let next = next_thread()?;
    // SAFETY: the C library's lock pair (reentrant per thread), left in thaw.
    unsafe { bridge::x4c_cprot_enter() };
    let frozen = Frozen::begin();
    let me = crate::os::thread_id();
    table().count = 0;
    for _ in 0..PASSES {
        match frozen.pass(next, me) {
            Some(0) => return Some(frozen),
            Some(_) => {}
            None => return None, // frozen drops: thaw
        }
    }
    None
}

/// NtGetNextThread from ntdll, looked up until found (C's static `next`).
#[cfg(windows)]
fn next_thread() -> Option<NextFn> {
    let mut at = NEXT.load(Ordering::Relaxed);
    if at == 0 {
        let ntdll: [u16; 10] = [110, 116, 100, 108, 108, 46, 100, 108, 108, 0]; // L"ntdll.dll"
        // SAFETY: NUL-terminated names that live for the calls; GetProcAddress fails on a null module.
        at =
            unsafe { GetProcAddress(GetModuleHandleW(ntdll.as_ptr()), c"NtGetNextThread".as_ptr()) } as usize;
        NEXT.store(at, Ordering::Relaxed);
    }
    // SAFETY: a nonzero value is NtGetNextThread's address, with the signature ntdll exports it with.
    (at != 0).then(|| unsafe { core::mem::transmute::<usize, NextFn>(at) })
}

#[cfg(not(windows))]
mod linux_freeze {
    use core::ffi::{c_int, c_void};
    use core::sync::atomic::{AtomicU8, AtomicU32, Ordering};

    use super::{Frozen, MAX_THREADS, PASSES, table};
    use crate::platform::libc::{self, SigAction};

    /// Exclusive futex mutex protecting TABLE and the freeze epoch (0 unlocked, 1 locked, 2 contended).
    static LOCK: AtomicU32 = AtomicU32::new(0);
    /// Handler installation state (0 uninstalled, 1 installing, 2 installed).
    static HANDLER_STATE: AtomicU8 = AtomicU8::new(0);
    /// Freeze epoch: odd while frozen, even while thawed.
    static ACTIVE_GEN: AtomicU32 = AtomicU32::new(0);
    /// Threads currently inside `signal_handler` (used to drain all handlers before releasing the lock).
    static IN_HANDLER: AtomicU32 = AtomicU32::new(0);
    /// Count of threads acknowledged as parked for the current freeze epoch.
    static FROZEN_ACK: AtomicU32 = AtomicU32::new(0);

    fn lock() {
        if LOCK.compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed).is_ok() {
            return;
        }
        while LOCK.swap(2, Ordering::Acquire) != 0 {
            libc::futex_wait(LOCK.as_ptr(), 2, None);
        }
    }

    fn unlock() {
        if LOCK.swap(0, Ordering::Release) == 2 {
            libc::futex_wake(LOCK.as_ptr());
        }
    }

    /// Async-signal-safe SIGUSR2 handler: parks the signalled peer thread on `ACTIVE_GEN` via futex until thaw.
    extern "C" fn signal_handler(_sig: c_int, _info: *mut c_void, _ucontext: *mut c_void) {
        IN_HANDLER.fetch_add(1, Ordering::SeqCst);
        let epoch = ACTIVE_GEN.load(Ordering::SeqCst);
        if epoch & 1 != 0 {
            FROZEN_ACK.fetch_add(1, Ordering::SeqCst);
            libc::futex_wake(FROZEN_ACK.as_ptr());
            while ACTIVE_GEN.load(Ordering::SeqCst) == epoch {
                libc::futex_wait(ACTIVE_GEN.as_ptr(), epoch, None);
            }
        }
        if IN_HANDLER.fetch_sub(1, Ordering::SeqCst) == 1 {
            libc::futex_wake(IN_HANDLER.as_ptr());
        }
    }

    fn install_handler() -> bool {
        if HANDLER_STATE.load(Ordering::Acquire) == 2 {
            return true;
        }
        if HANDLER_STATE.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            let mut act = SigAction::ZERO;
            act.handler = signal_handler as *const () as usize;
            act.flags = libc::SA_SIGINFO | libc::SA_RESTART;
            // SAFETY: installing a static async-signal-safe SIGUSR2 handler for process-wide thread freezing.
            let ok = unsafe { libc::sigaction(libc::SIGUSR2, &act, core::ptr::null_mut()) == 0 };
            HANDLER_STATE.store(if ok { 2 } else { 0 }, Ordering::Release);
            return ok;
        }
        while HANDLER_STATE.load(Ordering::Acquire) == 1 {
            core::hint::spin_loop();
        }
        HANDLER_STATE.load(Ordering::Acquire) == 2
    }

    fn parse_tid(bytes: &[u8]) -> u32 {
        let mut value = 0u64;
        let mut saw = false;
        for &b in bytes {
            if b == 0 {
                break;
            }
            if !b.is_ascii_digit() {
                return 0;
            }
            saw = true;
            value = value.saturating_mul(10).saturating_add(u64::from(b - b'0'));
        }
        if saw && value <= u64::from(u32::MAX) { value as u32 } else { 0 }
    }

    /// Wait for `FROZEN_ACK` to reach `want`, returning `Ok(true)` if parked, `Ok(false)` if thread exited,
    /// or `Err(())` if timed out (e.g. thread masks SIGUSR2).
    fn wait_ack(pid: c_int, tid: u32, want: u32) -> Result<bool, ()> {
        for _ in 0..200 {
            let seen = FROZEN_ACK.load(Ordering::SeqCst);
            if seen >= want {
                return Ok(true);
            }
            // Check if the thread exited before receiving the signal.
            if libc::tgkill(pid, tid, 0) != 0 && libc::errno() == libc::ESRCH {
                return Ok(false);
            }
            libc::futex_wait(FROZEN_ACK.as_ptr(), seen, Some(1_000_000)); // 1 ms
        }
        if FROZEN_ACK.load(Ordering::SeqCst) >= want { Ok(true) } else { Err(()) }
    }

    /// One zero-heap pass over `/proc/self/task`: signal each un-frozen sibling thread with SIGUSR2.
    fn pass(frozen: &Frozen, pid: c_int, me: u32) -> Option<usize> {
        // SAFETY: read-only directory open on /proc/self/task with O_CLOEXEC.
        let fd = unsafe {
            libc::open(c"/proc/self/task".as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC)
        };
        if fd < 0 {
            return None;
        }
        let mut buffer = [0u64; 512];
        let mut added = 0usize;
        let mut failed = false;
        loop {
            // SAFETY: stack buffer passed to Linux getdents64 syscall.
            let got =
                unsafe { libc::syscall(libc::SYS_GETDENTS64, fd, buffer.as_mut_ptr(), size_of_val(&buffer)) };
            if got <= 0 {
                break;
            }
            // SAFETY: `got` bytes were written into `buffer` by getdents64.
            let bytes = unsafe { core::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), got as usize) };
            let mut at = 0usize;
            while at + 19 < bytes.len() {
                let record = u16::from_le_bytes([bytes[at + 16], bytes[at + 17]]) as usize;
                let tid = parse_tid(&bytes[at + 19..]);
                at += record.max(1);
                if tid == 0 || tid == me || frozen.has(tid) {
                    continue;
                }
                if table().count >= MAX_THREADS {
                    failed = true;
                    break;
                }
                let want = FROZEN_ACK.load(Ordering::SeqCst).wrapping_add(1);
                if libc::tgkill(pid, tid, libc::SIGUSR2) != 0 {
                    if libc::errno() == libc::ESRCH {
                        continue; // thread already exited
                    }
                    failed = true;
                    break;
                }
                match wait_ack(pid, tid, want) {
                    Ok(true) => {
                        let t = table();
                        t.handles[t.count] = core::ptr::null_mut();
                        t.ids[t.count] = tid;
                        t.count += 1;
                        added += 1;
                    }
                    Ok(false) => continue, // exited mid-signal
                    Err(()) => {
                        failed = true;
                        break;
                    }
                }
            }
            if failed {
                break;
            }
        }
        // SAFETY: closing the directory fd opened above.
        unsafe { libc::close(fd) };
        if failed { None } else { Some(added) }
    }

    pub(super) fn freeze() -> Option<Frozen> {
        if !install_handler() {
            return None;
        }
        lock();
        // Ensure any previous thaw has completely drained its handlers.
        loop {
            let active = IN_HANDLER.load(Ordering::SeqCst);
            if active == 0 {
                break;
            }
            libc::futex_wait(IN_HANDLER.as_ptr(), active, Some(5_000_000));
        }
        FROZEN_ACK.store(0, Ordering::SeqCst);
        // Move epoch to odd (= frozen).
        let current = ACTIVE_GEN.load(Ordering::SeqCst);
        let frozen_epoch = (current & !1).wrapping_add(1);
        ACTIVE_GEN.store(frozen_epoch, Ordering::SeqCst);
        table().count = 0;

        let frozen = Frozen::begin();
        // SAFETY: getpid has no preconditions.
        let pid = unsafe { libc::getpid() };
        let me = libc::gettid();
        for _ in 0..PASSES {
            match pass(&frozen, pid, me) {
                Some(0) => return Some(frozen),
                Some(_) => {}
                None => return None, // frozen drops and runs thaw()
            }
        }
        None
    }

    pub(super) fn thaw() {
        // Advance epoch to even (= thawed) and wake all parked peer threads.
        let current = ACTIVE_GEN.load(Ordering::SeqCst);
        if current & 1 != 0 {
            ACTIVE_GEN.store(current.wrapping_add(1), Ordering::SeqCst);
            libc::futex_wake(ACTIVE_GEN.as_ptr());
        }
        loop {
            let active = IN_HANDLER.load(Ordering::SeqCst);
            if active == 0 {
                break;
            }
            libc::futex_wait(IN_HANDLER.as_ptr(), active, Some(5_000_000));
        }
        table().count = 0;
        unlock();
    }
}

/// POSIX Linux freeze: parks every sibling thread via `/proc/self/task` + `tgkill(SIGUSR2)` + futex.
#[cfg(not(windows))]
pub fn freeze() -> Option<Frozen> {
    linux_freeze::freeze()
}

impl Frozen {
    /// One pass over the process's threads: suspend each one not yet suspended; the number added, or None when
    /// the table is full (C closes the cursor and thaws; here the caller's drop thaws).
    #[cfg(windows)]
    fn pass(&self, next: NextFn, me: u32) -> Option<usize> {
        let (mut cursor, mut kept, mut added) = (core::ptr::null_mut::<c_void>(), false, 0usize);
        let mut found = core::ptr::null_mut::<c_void>();
        // SAFETY: NtGetNextThread over our own process from the cursor (null = the first) with an out-handle.
        while unsafe { next(crate::os::GetCurrentProcess(), cursor, RIGHTS, 0, 0, &mut found) } >= 0 {
            if !cursor.is_null() && !kept {
                close(cursor);
            }
            cursor = found;
            kept = false;
            // SAFETY: the handle NtGetNextThread just opened.
            let id = unsafe { GetThreadId(found) };
            if id == 0 || id == me || self.has(id) {
                continue;
            }
            if table().count >= MAX_THREADS {
                close(cursor);
                return None;
            }
            let Some(thread) = Handle::from_raw(found) else { continue };
            if thread.suspend() == u32::MAX {
                continue; // exiting
            }
            let t = table();
            t.handles[t.count] = found;
            t.ids[t.count] = id;
            t.count += 1;
            kept = true;
            added += 1;
        }
        if !cursor.is_null() && !kept {
            close(cursor);
        }
        Some(added)
    }

    /// The number of suspended threads (C's pmath_frozen_count; the caller keeps any maximum it reports).
    pub fn count(&self) -> usize {
        table().count
    }

    /// Thread `id` is one of the suspended (C's pmath_is_frozen).
    pub fn has(&self, id: u32) -> bool {
        let t = table();
        t.ids[..t.count].contains(&id)
    }

    /// The suspended threads in C's order: (handle, thread id), for GetThreadContext / SetThreadContext.
    pub fn threads(&self) -> impl Iterator<Item = (Handle, u32)> + '_ {
        (0..self.count()).filter_map(|i| {
            let t = table();
            Handle::from_raw(t.handles[i]).map(|h| (h, t.ids[i]))
        })
    }

    /// C's pmath_thaw: every suspended thread resumed and its handle closed, in C's order, then the lock left.
    pub fn thaw(self) {}
}

impl Drop for Frozen {
    /// The thaw.
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            let t = table();
            for i in 0..t.count {
                if let Some(thread) = Handle::from_raw(t.handles[i]) {
                    thread.resume();
                    thread.close();
                }
            }
            t.count = 0;
            // SAFETY: the lock entered in freeze by this thread.
            unsafe { bridge::x4c_cprot_leave() };
        }
        #[cfg(not(windows))]
        {
            linux_freeze::thaw();
        }
        STOPS[0].fetch_add(1, Ordering::Relaxed);
        STOPS[1].fetch_add(crate::os::now_ns().saturating_sub(self.since), Ordering::Relaxed);
    }
}

/// CloseHandle on a raw handle of the walk.
#[cfg(windows)]
fn close(raw: *mut c_void) {
    if let Some(handle) = Handle::from_raw(raw) {
        handle.close();
    }
}

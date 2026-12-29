//! The Win32 calls of the core, on Linux: same names, same arguments, Windows' answers (see platform/mod.rs).
//!
//! Handles are `Object`s from the C heap (pseudo handles: -1 the process, -2 the calling thread). Waits sleep on
//! one futex word that every signal bumps. The last error is errno: each call that fails stores its Windows code.
#![allow(
    non_snake_case,
    dead_code,
    unsafe_op_in_unsafe_fn,
    clippy::undocumented_unsafe_blocks,
    clippy::missing_safety_doc
)]

use super::libc::{self as c, Timespec, clock_ns, futex_wait, futex_wake, gettid, set_errno};
use super::sha256::Sha256;
use crate::Address;
use crate::thread::Entry;
use core::ffi::{c_char, c_int, c_void};
use core::ptr::{null, null_mut};
use core::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering::SeqCst};

const ERROR_FILE_NOT_FOUND: u32 = 2;
const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_INVALID_HANDLE: u32 = 6;
const ERROR_FILE_EXISTS: u32 = 80;
const ERROR_INVALID_PARAMETER: u32 = 87;
const ERROR_CALL_NOT_IMPLEMENTED: u32 = 120;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const ERROR_ALREADY_EXISTS: u32 = 183;
const WAIT_TIMEOUT: u32 = 0x102;
const WAIT_FAILED: u32 = u32::MAX;
const STILL_ACTIVE: u32 = 259;
const PSEUDO_PROCESS: usize = usize::MAX;
const PSEUDO_THREAD: usize = usize::MAX - 1;
const INVALID_HANDLE: *mut c_void = usize::MAX as *mut c_void;
const START_SUSPENDED: u32 = 4;
/// 100 ns intervals from 1601-01-01 to 1970-01-01.
const FILETIME_UNIX: u64 = 116_444_736_000_000_000;

fn fail<T>(code: u32, value: T) -> T {
    set_errno(code as c_int);
    value
}

fn windows_error(errno: c_int) -> u32 {
    match errno {
        c::ENOENT => ERROR_FILE_NOT_FOUND,
        c::EACCES => ERROR_ACCESS_DENIED,
        c::EEXIST => ERROR_FILE_EXISTS,
        _ => 0x2000_0000 | errno as u32,
    }
}

// ---- handles ----

const KIND_THREAD: u32 = 1;
const KIND_EVENT: u32 = 2;
const KIND_SEMAPHORE: u32 = 3;
const KIND_TIMER: u32 = 4;
const KIND_FILE: u32 = 5;
const KIND_PROCESS: u32 = 6;
const KIND_THREAD_REF: u32 = 7;
const KIND_SNAPSHOT: u32 = 8;

#[repr(C)]
struct Object {
    kind: u32,
    refs: AtomicU32,
    /// Event: 1 signalled; semaphore: the count; thread: 1 when it has returned.
    state: AtomicU32,
    manual: u32,
    maximum: i32,
    fd: i32,
    tid: AtomicU32,
    suspended: AtomicU32,
    /// Timer: CLOCK_MONOTONIC nanoseconds it fires at, 0 when not set.
    due: AtomicU64,
    entry: Option<Entry>,
    argument: Address,
    exit: AtomicU32,
    pid: i32,
    /// Snapshot: thread ids (C heap), their count and the next one Thread32Next gives.
    list: *mut u32,
    count: usize,
    cursor: usize,
}

unsafe fn new_object(kind: u32) -> *mut Object {
    let object = c::calloc(1, size_of::<Object>()) as *mut Object;
    if object.is_null() {
        return null_mut();
    }
    object.write(Object {
        kind,
        refs: AtomicU32::new(1),
        state: AtomicU32::new(0),
        manual: 0,
        maximum: 0,
        fd: -1,
        tid: AtomicU32::new(0),
        suspended: AtomicU32::new(0),
        due: AtomicU64::new(0),
        entry: None,
        argument: Address::new(0),
        exit: AtomicU32::new(0),
        pid: 0,
        list: null_mut(),
        count: 0,
        cursor: 0,
    });
    object
}

unsafe fn object<'a>(handle: *mut c_void) -> Option<&'a Object> {
    let value = handle as usize;
    if value == 0 || value >= PSEUDO_THREAD {
        return None;
    }
    Some(&*(handle as *const Object))
}

unsafe fn release(object: *mut Object) {
    if (*object).refs.fetch_sub(1, SeqCst) == 1 {
        if !(*object).list.is_null() {
            c::free((*object).list.cast());
        }
        c::free(object.cast());
    }
}

static SIGNALS: AtomicU32 = AtomicU32::new(0);
static WAITERS: AtomicU32 = AtomicU32::new(0);

fn signal_all() {
    SIGNALS.fetch_add(1, SeqCst);
    if WAITERS.load(SeqCst) != 0 {
        futex_wake(SIGNALS.as_ptr());
    }
}

fn process_alive(pid: i32) -> bool {
    unsafe { c::kill(pid, 0) == 0 || c::errno() == 1 }
}

/// Take the handle's signal (an auto-reset event or timer, a semaphore count) when it is signalled.
unsafe fn try_take(handle: *mut c_void, now: u64) -> bool {
    let Some(object) = object(handle) else {
        return false;
    };
    match object.kind {
        KIND_THREAD => object.state.load(SeqCst) != 0,
        KIND_PROCESS => !process_alive(object.pid),
        KIND_EVENT if object.manual != 0 => object.state.load(SeqCst) != 0,
        KIND_EVENT => object.state.compare_exchange(1, 0, SeqCst, SeqCst).is_ok(),
        KIND_SEMAPHORE => {
            let mut count = object.state.load(SeqCst);
            while count != 0 {
                match object.state.compare_exchange(count, count - 1, SeqCst, SeqCst) {
                    Ok(_) => return true,
                    Err(now) => count = now,
                }
            }
            false
        }
        KIND_TIMER => {
            let due = object.due.load(SeqCst);
            if due == 0 || now < due {
                return false;
            }
            object.manual != 0 || object.due.compare_exchange(due, 0, SeqCst, SeqCst).is_ok()
        }
        _ => false,
    }
}

unsafe fn wait(handles: &[*mut c_void], all: bool, milliseconds: u32) -> u32 {
    let start = clock_ns(c::CLOCK_MONOTONIC);
    let deadline = (milliseconds != u32::MAX).then(|| start + u64::from(milliseconds) * 1_000_000);
    loop {
        let seen = SIGNALS.load(SeqCst);
        let now = clock_ns(c::CLOCK_MONOTONIC);
        if all {
            if handles.iter().all(|&h| try_take(h, now)) {
                return 0;
            }
        } else if let Some(index) = handles.iter().position(|&h| try_take(h, now)) {
            return index as u32;
        }
        let mut until = deadline;
        for &handle in handles {
            if let Some(object) = object(handle) {
                let due = object.due.load(SeqCst);
                if object.kind == KIND_TIMER && due != 0 {
                    until = Some(until.map_or(due, |u| u.min(due)));
                }
                if object.kind == KIND_PROCESS {
                    until = Some(until.map_or(now + 50_000_000, |u| u.min(now + 50_000_000)));
                }
            }
        }
        if let Some(limit) = deadline
            && now >= limit
        {
            return WAIT_TIMEOUT;
        }
        WAITERS.fetch_add(1, SeqCst);
        futex_wait(SIGNALS.as_ptr(), seen, until.map(|u| u.saturating_sub(now).max(1)));
        WAITERS.fetch_sub(1, SeqCst);
    }
}

pub(crate) unsafe extern "C" fn CloseHandle(handle: *mut c_void) -> i32 {
    let value = handle as usize;
    if value >= PSEUDO_THREAD {
        return 1;
    }
    if value == 0 {
        return fail(ERROR_INVALID_HANDLE, 0);
    }
    let object = handle as *mut Object;
    if (*object).kind == KIND_FILE && (*object).fd >= 0 {
        c::close((*object).fd);
    }
    release(object);
    1
}

pub(crate) unsafe extern "C" fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32 {
    if object(handle).is_none() {
        return fail(ERROR_INVALID_HANDLE, WAIT_FAILED);
    }
    wait(&[handle], false, milliseconds)
}

pub(crate) unsafe extern "C" fn WaitForMultipleObjects<H>(
    count: u32,
    handles: *const H,
    all: i32,
    ms: u32,
) -> u32 {
    if count == 0 || count > 64 || size_of::<H>() != size_of::<usize>() {
        return fail(ERROR_INVALID_PARAMETER, WAIT_FAILED);
    }
    let handles = core::slice::from_raw_parts(handles as *const *mut c_void, count as usize);
    wait(handles, all != 0, ms)
}

// ---- threads ----

extern "C" fn thread_start(argument: *mut c_void) -> *mut c_void {
    let object = argument as *mut Object;
    unsafe {
        let this = &*object;
        this.tid.store(gettid(), SeqCst);
        futex_wake(this.tid.as_ptr());
        loop {
            let suspended = this.suspended.load(SeqCst);
            if suspended == 0 {
                break;
            }
            futex_wait(this.suspended.as_ptr(), suspended, None);
        }
        let code = this.entry.map_or(0, |entry| entry(this.argument));
        this.exit.store(code, SeqCst);
        this.state.store(1, SeqCst);
        signal_all();
        release(object);
    }
    null_mut()
}

pub(crate) unsafe extern "C" fn CreateThread(
    _attributes: *mut c_void,
    stack: usize,
    entry: Entry,
    argument: Address,
    flags: u32,
    id: *mut u32,
) -> *mut c_void {
    let object = new_object(KIND_THREAD);
    if object.is_null() {
        return fail(8, null_mut());
    }
    (*object).refs.store(2, SeqCst);
    (*object).entry = Some(entry);
    (*object).argument = argument;
    (*object).suspended.store(u32::from(flags & START_SUSPENDED != 0), SeqCst);
    let mut attributes = [0u64; 7];
    c::pthread_attr_init(&mut attributes);
    if stack != 0 {
        c::pthread_attr_setstacksize(&mut attributes, stack.max(256 * 1024).next_multiple_of(4096));
    }
    let mut thread = 0u64;
    let failed = c::pthread_create(&mut thread, &attributes, thread_start, object.cast());
    c::pthread_attr_destroy(&mut attributes);
    if failed != 0 {
        c::free(object.cast());
        return fail(8, null_mut());
    }
    c::pthread_detach(thread);
    while (*object).tid.load(SeqCst) == 0 {
        futex_wait((*object).tid.as_ptr(), 0, None);
    }
    if !id.is_null() {
        *id = (*object).tid.load(SeqCst);
    }
    object.cast()
}

pub(crate) unsafe extern "C" fn ResumeThread(handle: *mut c_void) -> u32 {
    match object(handle) {
        Some(object) if object.kind == KIND_THREAD => {
            let previous = object.suspended.load(SeqCst);
            if previous != 0 {
                object.suspended.fetch_sub(1, SeqCst);
                futex_wake(object.suspended.as_ptr());
            }
            previous
        }
        _ => fail(ERROR_CALL_NOT_IMPLEMENTED, u32::MAX),
    }
}

/// Suspending a running thread has no Linux form yet: refused (the freeze that needs it stops).
pub(crate) unsafe extern "C" fn SuspendThread(_handle: *mut c_void) -> u32 {
    fail(ERROR_CALL_NOT_IMPLEMENTED, u32::MAX)
}

pub(crate) unsafe extern "C" fn GetThreadContext(_thread: *mut c_void, _context: *mut c_void) -> i32 {
    fail(ERROR_CALL_NOT_IMPLEMENTED, 0)
}

pub(crate) unsafe extern "C" fn SetThreadContext(_thread: *mut c_void, _context: *const c_void) -> i32 {
    fail(ERROR_CALL_NOT_IMPLEMENTED, 0)
}

pub(crate) unsafe extern "C" fn SetThreadPriority(_handle: *mut c_void, _priority: i32) -> i32 {
    1
}

pub(crate) unsafe extern "C" fn SetThreadIdealProcessor(_thread: *mut c_void, _number: u32) -> u32 {
    0
}

pub(crate) unsafe extern "C" fn GetCurrentThread() -> *mut c_void {
    PSEUDO_THREAD as *mut c_void
}

pub(crate) unsafe extern "C" fn GetCurrentThreadId() -> u32 {
    gettid()
}

pub(crate) unsafe extern "C" fn GetThreadId(handle: *mut c_void) -> u32 {
    if handle as usize == PSEUDO_THREAD {
        return gettid();
    }
    object(handle).map_or_else(|| fail(ERROR_INVALID_HANDLE, 0), |object| object.tid.load(SeqCst))
}

pub(crate) unsafe extern "C" fn OpenThread(_access: u32, _inherit: i32, id: u32) -> *mut c_void {
    let object = new_object(KIND_THREAD_REF);
    if !object.is_null() {
        (*object).tid.store(id, SeqCst);
    }
    object.cast()
}

pub(crate) unsafe extern "C" fn GetThreadTimes(
    thread: *mut c_void,
    created: *mut u64,
    exited: *mut u64,
    kernel: *mut u64,
    user: *mut u64,
) -> i32 {
    let clock = if thread as usize == PSEUDO_THREAD {
        c::CLOCK_THREAD_CPUTIME_ID
    } else {
        match object(thread) {
            // MAKE_THREAD_CPUCLOCK(tid, CPUCLOCK_SCHED): any thread of this process by its kernel id.
            Some(object) => ((!(object.tid.load(SeqCst) as c_int)) << 3) | 6,
            None => return fail(ERROR_INVALID_HANDLE, 0),
        }
    };
    let mut now = Timespec::default();
    if c::clock_gettime(clock, &mut now) != 0 {
        return fail(ERROR_INVALID_HANDLE, 0);
    }
    *created = 0;
    *exited = 0;
    *kernel = 0;
    *user = (now.seconds as u64) * 10_000_000 + (now.nanoseconds as u64) / 100;
    1
}

pub(crate) unsafe extern "C" fn Sleep(milliseconds: u32) {
    if milliseconds == 0 {
        c::sched_yield();
        return;
    }
    let mut left = Timespec {
        seconds: i64::from(milliseconds / 1000),
        nanoseconds: i64::from(milliseconds % 1000) * 1_000_000,
    };
    while c::nanosleep(&left, &mut left) != 0 && c::errno() == c::EINTR {}
}

pub(crate) unsafe extern "C" fn SwitchToThread() -> i32 {
    c::sched_yield();
    1
}

// ---- events, semaphores, timers ----

pub(crate) unsafe extern "C" fn CreateEventW(
    _attr: *mut c_void,
    manual: i32,
    initial: i32,
    _name: *const u16,
) -> *mut c_void {
    let object = new_object(KIND_EVENT);
    if !object.is_null() {
        (*object).manual = u32::from(manual != 0);
        (*object).state.store(u32::from(initial != 0), SeqCst);
    }
    object.cast()
}

pub(crate) unsafe extern "C" fn SetEvent(handle: *mut c_void) -> i32 {
    let Some(object) = object(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    object.state.store(1, SeqCst);
    signal_all();
    1
}

pub(crate) unsafe extern "C" fn ResetEvent(handle: *mut c_void) -> i32 {
    let Some(object) = object(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    object.state.store(0, SeqCst);
    1
}

pub(crate) unsafe extern "C" fn CreateSemaphoreW(
    _attr: *mut c_void,
    initial: i32,
    maximum: i32,
    _name: *const u16,
) -> *mut c_void {
    if initial < 0 || maximum <= 0 || initial > maximum {
        return fail(ERROR_INVALID_PARAMETER, null_mut());
    }
    let object = new_object(KIND_SEMAPHORE);
    if !object.is_null() {
        (*object).maximum = maximum;
        (*object).state.store(initial as u32, SeqCst);
    }
    object.cast()
}

pub(crate) unsafe extern "C" fn ReleaseSemaphore(handle: *mut c_void, count: i32, previous: *mut i32) -> i32 {
    let Some(object) = object(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let mut now = object.state.load(SeqCst);
    loop {
        if count <= 0 || i64::from(now) + i64::from(count) > i64::from(object.maximum) {
            return fail(298, 0); // ERROR_TOO_MANY_POSTS
        }
        match object.state.compare_exchange(now, now + count as u32, SeqCst, SeqCst) {
            Ok(_) => break,
            Err(seen) => now = seen,
        }
    }
    if !previous.is_null() {
        *previous = now as i32;
    }
    signal_all();
    1
}

pub(crate) unsafe extern "C" fn CreateWaitableTimerExW(
    _attr: *mut c_void,
    _name: *const u16,
    flags: u32,
    _access: u32,
) -> *mut c_void {
    let object = new_object(KIND_TIMER);
    if !object.is_null() {
        (*object).manual = flags & 1;
    }
    object.cast()
}

pub(crate) unsafe extern "C" fn SetWaitableTimer(
    timer: *mut c_void,
    due: *const i64,
    _period: i32,
    _completion: *mut c_void,
    _argument: *mut c_void,
    _resume: i32,
) -> i32 {
    let Some(object) = object(timer) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let now = clock_ns(c::CLOCK_MONOTONIC);
    let at = if *due < 0 {
        now + (-*due) as u64 * 100
    } else {
        let wall = clock_ns(c::CLOCK_REALTIME) / 100 + FILETIME_UNIX;
        now + (*due as u64).saturating_sub(wall) * 100
    };
    object.due.store(at.max(1), SeqCst);
    signal_all();
    1
}

// ---- critical sections, SRW locks, TLS ----

/// A recursive futex lock in the caller's 40 bytes (CRITICAL_SECTION's size), aligned inside them.
unsafe fn section_words(section: *mut c_void) -> &'static [AtomicU32; 3] {
    &*(((section as usize + 7) & !7) as *const [AtomicU32; 3])
}

pub(crate) unsafe extern "C" fn InitializeCriticalSection(section: *mut c_void) {
    for word in section_words(section) {
        word.store(0, SeqCst);
    }
}

pub(crate) unsafe extern "C" fn TryEnterCriticalSection(section: *mut c_void) -> i32 {
    let [state, owner, depth] = section_words(section);
    let me = gettid();
    if owner.load(SeqCst) == me {
        depth.fetch_add(1, SeqCst);
        return 1;
    }
    if state.compare_exchange(0, 1, SeqCst, SeqCst).is_ok() {
        owner.store(me, SeqCst);
        depth.store(1, SeqCst);
        return 1;
    }
    0
}

pub(crate) unsafe extern "C" fn EnterCriticalSection(section: *mut c_void) {
    if TryEnterCriticalSection(section) != 0 {
        return;
    }
    let [state, owner, depth] = section_words(section);
    while state.swap(2, SeqCst) != 0 {
        futex_wait(state.as_ptr(), 2, None);
    }
    owner.store(gettid(), SeqCst);
    depth.store(1, SeqCst);
}

pub(crate) unsafe extern "C" fn LeaveCriticalSection(section: *mut c_void) {
    let [state, owner, depth] = section_words(section);
    if depth.fetch_sub(1, SeqCst) != 1 {
        return;
    }
    owner.store(0, SeqCst);
    if state.swap(0, SeqCst) == 2 {
        futex_wake(state.as_ptr());
    }
}

const SRW_WRITER: u32 = 1 << 31;

unsafe fn srw(lock: *mut c_void) -> &'static AtomicU32 {
    &*(lock as *const AtomicU32)
}

pub(crate) unsafe extern "C" fn AcquireSRWLockExclusive(lock: *mut c_void) {
    let word = srw(lock);
    loop {
        match word.compare_exchange(0, SRW_WRITER, SeqCst, SeqCst) {
            Ok(_) => return,
            Err(seen) => futex_wait(word.as_ptr(), seen, None),
        }
    }
}

pub(crate) unsafe extern "C" fn ReleaseSRWLockExclusive(lock: *mut c_void) {
    let word = srw(lock);
    word.store(0, SeqCst);
    futex_wake(word.as_ptr());
}

pub(crate) unsafe extern "C" fn AcquireSRWLockShared(lock: *mut c_void) {
    let word = srw(lock);
    loop {
        let seen = word.load(SeqCst);
        if seen & SRW_WRITER == 0 {
            if word.compare_exchange(seen, seen + 1, SeqCst, SeqCst).is_ok() {
                return;
            }
            continue;
        }
        futex_wait(word.as_ptr(), seen, None);
    }
}

pub(crate) unsafe extern "C" fn ReleaseSRWLockShared(lock: *mut c_void) {
    let word = srw(lock);
    if word.fetch_sub(1, SeqCst) == 1 {
        futex_wake(word.as_ptr());
    }
}

pub(crate) unsafe extern "C" fn TlsAlloc() -> u32 {
    let mut key = 0u32;
    if c::pthread_key_create(&mut key, None) != 0 {
        return fail(8, u32::MAX);
    }
    key
}

pub(crate) unsafe extern "C" fn TlsGetValue(index: u32) -> *mut c_void {
    set_errno(0);
    c::pthread_getspecific(index)
}

pub(crate) unsafe extern "C" fn TlsSetValue(index: u32, value: *mut c_void) -> i32 {
    i32::from(c::pthread_setspecific(index, value) == 0)
}

// ---- errors, exceptions, unwinding ----

pub(crate) unsafe extern "C" fn GetLastError() -> u32 {
    c::errno() as u32
}

pub(crate) unsafe extern "C" fn SetLastError(code: u32) {
    set_errno(code as c_int);
}

/// Vectored handlers have no Linux form yet (signals come with the image layer): refused.
pub(crate) unsafe extern "C" fn AddVectoredExceptionHandler(
    _first: u32,
    _handler: *const c_void,
) -> *mut c_void {
    fail(ERROR_CALL_NOT_IMPLEMENTED, null_mut())
}

pub(crate) unsafe extern "C" fn RemoveVectoredExceptionHandler(_handle: *mut c_void) -> u32 {
    0
}

pub(crate) unsafe extern "C" fn SetUnhandledExceptionFilter(
    _filter: Option<crate::guard::Handler>,
) -> Option<crate::guard::Handler> {
    None
}

/// The debugger's thread-name exception (0x406D1388) is nothing on Linux; any other exception ends the process,
/// as an unhandled one does on Windows.
pub(crate) unsafe extern "C" fn RaiseException(
    code: u32,
    _flags: u32,
    _count: u32,
    _arguments: *const usize,
) {
    if code != 0x406D_1388 {
        c::abort();
    }
}

pub(crate) unsafe extern "C" fn RtlCaptureContext(_context: *mut c_void) {}

pub(crate) unsafe extern "C" fn RtlCaptureStackBackTrace(
    _skip: u32,
    _count: u32,
    _frames: *mut *mut c_void,
    hash: *mut u32,
) -> u16 {
    if !hash.is_null() {
        *hash = 0;
    }
    0
}

pub(crate) unsafe extern "C" fn RtlLookupFunctionEntry(
    _pc: u64,
    _base: *mut u64,
    _history: *mut c_void,
) -> *mut c_void {
    null_mut()
}

pub(crate) unsafe extern "C" fn RtlVirtualUnwind(
    _handler_type: u32,
    _image_base: u64,
    _pc: u64,
    _function: *mut c_void,
    _context: *mut c_void,
    _handler_data: *mut *mut c_void,
    _establisher_frame: *mut u64,
    _context_pointers: *mut c_void,
) -> *mut c_void {
    null_mut()
}

/// Our thunks' unwind tables: .pdata has no meaning on Linux; registering is a no-op that succeeds.
pub(crate) unsafe extern "system" fn RtlAddFunctionTable<F>(
    _function: *mut F,
    _count: u32,
    _base: u64,
) -> u8 {
    1
}

pub(crate) unsafe extern "system" fn RtlDeleteFunctionTable<F>(_function: *mut F) -> u8 {
    1
}

pub(crate) unsafe extern "C" fn FlushInstructionCache(
    _process: *mut c_void,
    _address: *const c_void,
    _size: usize,
) -> i32 {
    1
}

static MEMBARRIER_READY: AtomicI32 = AtomicI32::new(0);

pub(crate) unsafe extern "C" fn FlushProcessWriteBuffers() {
    // MEMBARRIER_CMD_REGISTER_PRIVATE_EXPEDITED once, then MEMBARRIER_CMD_PRIVATE_EXPEDITED; else the global one.
    if MEMBARRIER_READY.load(SeqCst) == 0 {
        let ready = if c::syscall(c::SYS_MEMBARRIER, 16, 0) == 0 { 1 } else { 2 };
        MEMBARRIER_READY.store(ready, SeqCst);
    }
    let command = if MEMBARRIER_READY.load(SeqCst) == 1 { 8 } else { 1 };
    c::syscall(c::SYS_MEMBARRIER, command, 0);
}

// ---- time ----

pub(crate) unsafe extern "C" fn QueryPerformanceFrequency(frequency: *mut i64) -> i32 {
    *frequency = 10_000_000;
    1
}

pub(crate) unsafe extern "C" fn QueryPerformanceCounter(count: *mut i64) -> i32 {
    *count = (clock_ns(c::CLOCK_MONOTONIC) / 100) as i64;
    1
}

pub(crate) unsafe extern "C" fn GetTickCount() -> u32 {
    (clock_ns(c::CLOCK_MONOTONIC) / 1_000_000) as u32
}

pub(crate) unsafe extern "C" fn GetTickCount64() -> u64 {
    clock_ns(c::CLOCK_MONOTONIC) / 1_000_000
}

pub(crate) unsafe extern "C" fn GetSystemTimeAsFileTime(time: *mut u64) {
    *time = clock_ns(c::CLOCK_REALTIME) / 100 + FILETIME_UNIX;
}

pub(crate) unsafe extern "C" fn FileTimeToSystemTime(time: *const u64, system: *mut [u16; 8]) -> i32 {
    let units = (*time).saturating_sub(FILETIME_UNIX);
    let seconds = units / 10_000_000;
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    // civil_from_days (Howard Hinnant's algorithm), days since 1970-01-01.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    *system = [
        year as u16,
        month as u16,
        ((days + 4).rem_euclid(7)) as u16,
        day as u16,
        (rest / 3600) as u16,
        (rest / 60 % 60) as u16,
        (rest % 60) as u16,
        ((units / 10_000) % 1000) as u16,
    ];
    1
}

pub(crate) unsafe extern "C" fn GetProcessTimes(
    _process: *mut c_void,
    created: *mut u64,
    exited: *mut u64,
    kernel: *mut u64,
    user: *mut u64,
) -> i32 {
    *created = 0;
    *exited = 0;
    *kernel = 0;
    *user = clock_ns(c::CLOCK_PROCESS_CPUTIME_ID) / 100;
    1
}

// ---- processes and the machine ----

pub(crate) unsafe extern "C" fn GetCurrentProcess() -> *mut c_void {
    PSEUDO_PROCESS as *mut c_void
}

pub(crate) unsafe extern "C" fn GetCurrentProcessId() -> u32 {
    c::getpid() as u32
}

pub(crate) unsafe extern "C" fn OpenProcess(_access: u32, _inherit: i32, id: u32) -> *mut c_void {
    if id as c_int == c::getpid() {
        return PSEUDO_PROCESS as *mut c_void;
    }
    if !process_alive(id as c_int) {
        return fail(ERROR_INVALID_PARAMETER, null_mut());
    }
    let object = new_object(KIND_PROCESS);
    if !object.is_null() {
        (*object).pid = id as c_int;
    }
    object.cast()
}

pub(crate) unsafe extern "C" fn GetExitCodeProcess(process: *mut c_void, code: *mut u32) -> i32 {
    let alive = match object(process) {
        Some(object) => process_alive(object.pid),
        None => process as usize == PSEUDO_PROCESS,
    };
    *code = if alive { STILL_ACTIVE } else { 0 };
    1
}

pub(crate) unsafe extern "C" fn GetActiveProcessorGroupCount() -> u16 {
    1
}

pub(crate) unsafe extern "C" fn GetProcessAffinityMask(
    _process: *mut c_void,
    process_mask: *mut usize,
    system_mask: *mut usize,
) -> i32 {
    let mut mask = [0u64; 16];
    if c::sched_getaffinity(0, size_of_val(&mask), mask.as_mut_ptr()) != 0 {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let online = c::sysconf(c::SC_NPROCESSORS_ONLN).clamp(1, 64) as u32;
    *process_mask = mask[0] as usize;
    *system_mask = if online == 64 { usize::MAX } else { (1usize << online) - 1 };
    1
}

/// Processor topology records have no Linux form yet: refused (callers fall back to the affinity mask).
pub(crate) unsafe extern "C" fn GetLogicalProcessorInformationEx(
    _relationship: u32,
    _buffer: *mut u8,
    _size: *mut u32,
) -> i32 {
    fail(ERROR_CALL_NOT_IMPLEMENTED, 0)
}

#[repr(C)]
struct SystemInfoLayout {
    architecture: [u16; 2],
    page_size: u32,
    application_range: [usize; 2],
    active_mask: usize,
    processors: u32,
    processor_type: u32,
    allocation_granularity: u32,
    level: u16,
    revision: u16,
}

pub(crate) unsafe extern "C" fn GetSystemInfo<T>(info: *mut T) {
    let processors = c::sysconf(c::SC_NPROCESSORS_ONLN).clamp(1, 64) as u32;
    (info as *mut SystemInfoLayout).write(SystemInfoLayout {
        architecture: [9, 0],
        page_size: c::sysconf(c::SC_PAGESIZE) as u32,
        application_range: [0x1_0000, 0x7FFF_FFFE_FFFF],
        active_mask: if processors == 64 { usize::MAX } else { (1usize << processors) - 1 },
        processors,
        processor_type: 8664,
        // Windows' 64 KiB: the core's near-code page search steps by it on both systems.
        allocation_granularity: 0x1_0000,
        level: 6,
        revision: 0,
    });
}

pub(crate) unsafe extern "C" fn IsProcessorFeaturePresent(feature: u32) -> i32 {
    use core::arch::x86_64::{__cpuid, __cpuid_count};
    #[allow(unused_unsafe)]
    let (one, seven) = unsafe { (__cpuid(1), __cpuid_count(7, 0)) };
    let present = match feature {
        6 | 10 => true,                   // SSE, SSE2
        13 => one.ecx & 1 != 0,           // SSE3
        14 => one.ecx & (1 << 13) != 0,   // PF_COMPARE_EXCHANGE128 (CMPXCHG16B)
        17 => one.ecx & (1 << 26) != 0,   // XSAVE
        36 => one.ecx & (1 << 9) != 0,    // SSSE3
        37 => one.ecx & (1 << 19) != 0,   // SSE4.1
        38 => one.ecx & (1 << 20) != 0,   // SSE4.2
        39 => one.ecx & (1 << 28) != 0,   // AVX
        40 => seven.ebx & (1 << 5) != 0,  // AVX2
        41 => seven.ebx & (1 << 16) != 0, // AVX-512F
        _ => false,
    };
    i32::from(present)
}

/// Read a whole /proc file into a C heap buffer (the caller frees it); the length in `length`.
unsafe fn read_proc(path: &core::ffi::CStr, length: &mut usize) -> *mut u8 {
    let fd = c::open(path.as_ptr(), c::O_RDONLY | c::O_CLOEXEC);
    if fd < 0 {
        return null_mut();
    }
    let mut capacity = 64 * 1024;
    let mut buffer = c::malloc(capacity) as *mut u8;
    let mut used = 0usize;
    while !buffer.is_null() {
        if used == capacity {
            capacity *= 2;
            buffer = c::realloc(buffer.cast(), capacity) as *mut u8;
            continue;
        }
        let got = c::read(fd, buffer.add(used).cast(), capacity - used);
        if got <= 0 {
            break;
        }
        used += got as usize;
    }
    c::close(fd);
    *length = used;
    buffer
}

fn parse_hex(text: &[u8]) -> (usize, usize) {
    let mut value = 0usize;
    let mut i = 0;
    while i < text.len() {
        let digit = match text[i] {
            b @ b'0'..=b'9' => b - b'0',
            b @ b'a'..=b'f' => b - b'a' + 10,
            _ => break,
        };
        value = value << 4 | usize::from(digit);
        i += 1;
    }
    (value, i)
}

fn parse_decimal(text: &[u8]) -> u64 {
    text.iter().take_while(|b| b.is_ascii_digit()).fold(0, |v, &b| v * 10 + u64::from(b - b'0'))
}

pub(crate) unsafe extern "C" fn K32GetProcessMemoryInfo(
    _process: *mut c_void,
    counters: *mut u8,
    size: u32,
) -> i32 {
    let mut length = 0;
    let text = read_proc(c"/proc/self/statm", &mut length);
    if text.is_null() {
        return fail(ERROR_ACCESS_DENIED, 0);
    }
    let line = core::slice::from_raw_parts(text, length);
    let page = c::sysconf(c::SC_PAGESIZE) as u64;
    let total = parse_decimal(line) * page;
    let second = line.iter().position(|&b| b == b' ').map_or(0, |i| i + 1);
    let resident = parse_decimal(&line[second.min(line.len())..]) * page;
    c::free(text.cast());
    core::ptr::write_bytes(counters, 0, size as usize);
    let words = counters as *mut u64;
    // PROCESS_MEMORY_COUNTERS(_EX): peak / working set at 8 / 16, page file at 56 / 64, private at 72.
    words.add(1).write_unaligned(resident);
    words.add(2).write_unaligned(resident);
    if size >= 72 {
        words.add(7).write_unaligned(total);
        words.add(8).write_unaligned(total);
    }
    if size >= 80 {
        words.add(9).write_unaligned(total);
    }
    1
}

pub(crate) unsafe extern "C" fn GlobalMemoryStatusEx(status: *mut u8) -> i32 {
    let page = c::sysconf(c::SC_PAGESIZE) as u64;
    let total = c::sysconf(c::SC_PHYS_PAGES) as u64 * page;
    let free = c::sysconf(c::SC_AVPHYS_PAGES) as u64 * page;
    let words = status as *mut u64;
    (status.add(4) as *mut u32).write_unaligned(if total == 0 {
        0
    } else {
        (100 - free * 100 / total) as u32
    });
    for (index, value) in
        [total, free, total, free, 0x7FFF_FFFE_0000, 0x7FFF_FFFE_0000, 0].into_iter().enumerate()
    {
        words.add(1 + index).write_unaligned(value);
    }
    1
}

pub(crate) unsafe extern "C" fn GetProcessIoCounters<T>(_process: *mut c_void, counters: *mut T) -> i32 {
    core::ptr::write_bytes(counters as *mut u8, 0, size_of::<T>());
    1
}

// ---- modules ----

/// GetModuleHandle's answer for Windows' system DLLs: GetProcAddress on it gives the functions of this file.
static SYSTEM_MODULE: u8 = 0;

const MAX_MODULES: usize = 512;

struct Modules {
    bases: [usize; MAX_MODULES],
    names: [*const c_char; MAX_MODULES],
    count: usize,
}

unsafe extern "C" fn collect_module(info: *mut c::PhdrInfo, _size: usize, data: *mut c_void) -> c_int {
    let modules = &mut *(data as *mut Modules);
    if modules.count == MAX_MODULES {
        return 1;
    }
    let info = &*info;
    let mut lowest = usize::MAX;
    for i in 0..usize::from(info.count) {
        let header = &*info.headers.add(i);
        if header.kind == 1 {
            lowest = lowest.min(header.virtual_address as usize);
        }
    }
    if lowest == usize::MAX {
        return 0;
    }
    modules.bases[modules.count] = info.bias + lowest;
    modules.names[modules.count] = info.name;
    modules.count += 1;
    0
}

unsafe fn modules() -> Modules {
    let mut modules = Modules { bases: [0; MAX_MODULES], names: [null(); MAX_MODULES], count: 0 };
    c::dl_iterate_phdr(collect_module, (&mut modules as *mut Modules).cast());
    modules
}

fn lower(byte: u8) -> u8 {
    byte.to_ascii_lowercase()
}

/// The base of a loaded module by a Windows DLL name (`name` ASCII, compared without case and without ".dll").
unsafe fn module_by_name(name: &[u8]) -> *mut c_void {
    let stem = name.strip_suffix(b".dll").or_else(|| name.strip_suffix(b".DLL")).unwrap_or(name);
    let stem = stem.strip_prefix(b"lib").unwrap_or(stem);
    let mut folded = [0u8; 64];
    let length = stem.len().min(64);
    for i in 0..length {
        folded[i] = lower(stem[i]);
    }
    let folded = &folded[..length];
    if matches!(folded, b"kernel32" | b"kernelbase" | b"ntdll" | b"bcrypt" | b"ws2_32" | b"psapi") {
        return (&SYSTEM_MODULE as *const u8).cast_mut().cast();
    }
    let modules = modules();
    // X4's Lua runtime is a DLL on Windows and part of the executable on Linux.
    if folded.starts_with(b"lua51") && modules.count != 0 {
        return modules.bases[0] as *mut c_void;
    }
    for i in 1..modules.count {
        let path = core::ffi::CStr::from_ptr(modules.names[i]).to_bytes();
        let file = path.rsplit(|&b| b == b'/').next().unwrap_or(path);
        let file = file.strip_prefix(b"lib").unwrap_or(file);
        if file.len() >= length && file[..length].iter().zip(folded).all(|(&a, &b)| lower(a) == b) {
            return modules.bases[i] as *mut c_void;
        }
    }
    fail(126, null_mut()) // ERROR_MOD_NOT_FOUND
}

unsafe fn module_by_address(address: *const c_void) -> usize {
    let mut info = c::DlInfo { file: null(), base: null_mut(), symbol: null(), address: null_mut() };
    if c::dladdr(address, &mut info) == 0 { 0 } else { info.base as usize }
}

/// A NUL-terminated UTF-16 text as UTF-8 into `out` (NUL-terminated; '\' becomes '/'); false when it does not fit.
unsafe fn wide_to_utf8(wide: *const u16, out: &mut [u8]) -> bool {
    let mut at = 0usize;
    let mut i = 0usize;
    loop {
        let unit = *wide.add(i);
        i += 1;
        if unit == 0 {
            break;
        }
        let mut code = u32::from(unit);
        if (0xD800..0xDC00).contains(&unit) {
            let low = *wide.add(i);
            if (0xDC00..0xE000).contains(&low) {
                i += 1;
                code = 0x1_0000 + ((code - 0xD800) << 10) + (u32::from(low) - 0xDC00);
            }
        }
        if code == u32::from(b'\\') {
            code = u32::from(b'/');
        }
        let character = char::from_u32(code).unwrap_or('\u{FFFD}');
        let needed = character.len_utf8();
        if at + needed + 1 > out.len() {
            return false;
        }
        character.encode_utf8(&mut out[at..at + needed]);
        at += needed;
    }
    out[at] = 0;
    true
}

/// UTF-8 bytes to UTF-16 in `out` (`capacity` units; 0 = only count); the units needed.
unsafe fn utf8_to_wide(text: &[u8], out: *mut u16, capacity: usize) -> usize {
    let mut count = 0usize;
    let mut put = |unit: u16| {
        if capacity != 0 && count < capacity {
            *out.add(count) = unit;
        }
        count += 1;
    };
    for character in text.utf8_chunks().flat_map(|chunk| {
        chunk.valid().chars().chain(if chunk.invalid().is_empty() { None } else { Some('\u{FFFD}') })
    }) {
        let mut units = [0u16; 2];
        for &unit in character.encode_utf16(&mut units).iter() {
            put(unit);
        }
    }
    count
}

macro_rules! path_or_fail {
    ($wide:expr, $buffer:ident, $failed:expr) => {
        let mut $buffer = [0u8; 4096];
        if $wide.is_null() || !wide_to_utf8($wide, &mut $buffer) {
            return fail(ERROR_INVALID_PARAMETER, $failed);
        }
    };
}

pub(crate) unsafe extern "C" fn GetModuleHandleW(name: *const u16) -> *mut c_void {
    if name.is_null() {
        let modules = modules();
        return if modules.count == 0 { null_mut() } else { modules.bases[0] as *mut c_void };
    }
    path_or_fail!(name, text, null_mut());
    let length = text.iter().position(|&b| b == 0).unwrap_or(0);
    module_by_name(&text[..length])
}

pub(crate) unsafe extern "C" fn GetModuleHandleA(name: *const c_char) -> *mut c_void {
    if name.is_null() {
        return GetModuleHandleW(null());
    }
    module_by_name(core::ffi::CStr::from_ptr(name).to_bytes())
}

/// GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS (4): the module holding the address; else `name` is a module name.
pub(crate) unsafe extern "C" fn GetModuleHandleExW<M>(flags: u32, name: *const u16, module: *mut M) -> i32 {
    let base = if flags & 4 != 0 { module_by_address(name.cast()) } else { GetModuleHandleW(name) as usize };
    core::ptr::write_bytes(module as *mut u8, 0, size_of::<M>());
    (module as *mut usize).write_unaligned(base);
    i32::from(base != 0)
}

pub(crate) unsafe extern "C" fn GetModuleHandleExA<M>(
    flags: u32,
    name: *const c_char,
    module: *mut M,
) -> i32 {
    let base = if flags & 4 != 0 { module_by_address(name.cast()) } else { GetModuleHandleA(name) as usize };
    (module as *mut usize).write_unaligned(base);
    i32::from(base != 0)
}

/// The module's file (0 = the executable) as UTF-8 into `out`; its length.
unsafe fn module_path<M>(module: M, out: &mut [u8; 4096]) -> usize {
    let base: usize = core::mem::transmute_copy(&module);
    if base != 0 {
        let modules = modules();
        for i in 1..modules.count {
            if modules.bases[i] == base {
                let path = core::ffi::CStr::from_ptr(modules.names[i]).to_bytes();
                let length = path.len().min(4095);
                out[..length].copy_from_slice(&path[..length]);
                return length;
            }
        }
        if modules.count == 0 || modules.bases[0] != base {
            return 0;
        }
    }
    let got = c::readlink(c"/proc/self/exe".as_ptr(), out.as_mut_ptr().cast(), 4095);
    got.max(0) as usize
}

pub(crate) unsafe extern "C" fn GetModuleFileNameW<M>(module: M, name: *mut u16, size: u32) -> u32 {
    let mut path = [0u8; 4096];
    let length = module_path(module, &mut path);
    if length == 0 || size == 0 {
        return fail(126, 0);
    }
    let needed = utf8_to_wide(&path[..length], null_mut(), 0);
    let written = utf8_to_wide(&path[..length], name, size as usize - 1).min(size as usize - 1);
    *name.add(written) = 0;
    if needed >= size as usize { fail(ERROR_INSUFFICIENT_BUFFER, size) } else { written as u32 }
}

pub(crate) unsafe extern "C" fn GetModuleFileNameA<M>(module: M, name: *mut c_char, size: u32) -> u32 {
    let mut path = [0u8; 4096];
    let length = module_path(module, &mut path);
    if length == 0 || size == 0 {
        return fail(126, 0);
    }
    let written = length.min(size as usize - 1);
    core::ptr::copy_nonoverlapping(path.as_ptr(), name.cast(), written);
    *name.add(written) = 0;
    if length >= size as usize { fail(ERROR_INSUFFICIENT_BUFFER, size) } else { written as u32 }
}

pub(crate) unsafe extern "C" fn K32EnumProcessModules(
    _process: *mut c_void,
    out: *mut usize,
    bytes: u32,
    needed: *mut u32,
) -> i32 {
    let modules = modules();
    let room = bytes as usize / size_of::<usize>();
    for i in 0..modules.count.min(room) {
        *out.add(i) = modules.bases[i];
    }
    *needed = (modules.count * size_of::<usize>()) as u32;
    1
}

pub(crate) unsafe extern "C" fn K32GetModuleBaseNameA(
    _process: *mut c_void,
    module: usize,
    name: *mut u8,
    size: u32,
) -> u32 {
    let mut path = [0u8; 4096];
    let length = module_path(module, &mut path);
    if length == 0 || size == 0 {
        return fail(126, 0);
    }
    let file = path[..length].rsplit(|&b| b == b'/').next().unwrap_or(&[]);
    let written = file.len().min(size as usize - 1);
    core::ptr::copy_nonoverlapping(file.as_ptr(), name, written);
    *name.add(written) = 0;
    written as u32
}

pub(crate) unsafe extern "C" fn LoadLibraryW(name: *const u16) -> *mut c_void {
    path_or_fail!(name, text, null_mut());
    let handle = c::dlopen(text.as_ptr().cast(), 2); // RTLD_NOW
    if handle.is_null() {
        return fail(126, null_mut());
    }
    let symbol = c::dlsym(handle, c"_init".as_ptr());
    let base = if symbol.is_null() { 0 } else { module_by_address(symbol) };
    if base == 0 { handle } else { base as *mut c_void }
}

pub(crate) unsafe extern "C" fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void {
    if module.is_null() || name.is_null() {
        return fail(ERROR_INVALID_HANDLE, null_mut());
    }
    if module as *const u8 == &SYSTEM_MODULE as *const u8 {
        let function: usize = match core::ffi::CStr::from_ptr(name).to_bytes() {
            b"VirtualProtect" => VirtualProtect as *const () as usize,
            b"VirtualAlloc" => VirtualAlloc as *const () as usize,
            b"VirtualFree" => VirtualFree as *const () as usize,
            b"ReadProcessMemory" => ReadProcessMemory as *const () as usize,
            _ => 0,
        };
        return if function == 0 { fail(127, null_mut()) } else { function as *mut c_void };
    }
    // RTLD_DEFAULT: every loaded object's exports (X4's own, the C library's).
    let function = c::dlsym(null_mut(), name);
    if function.is_null() { fail(127, null_mut()) } else { function }
}

// ---- input and windows (SDL's on Linux: none here yet) ----

pub(crate) unsafe extern "C" fn GetAsyncKeyState(_key: i32) -> i16 {
    0
}

pub(crate) unsafe extern "C" fn GetForegroundWindow() -> *mut c_void {
    null_mut()
}

pub(crate) unsafe extern "C" fn GetWindowThreadProcessId(_window: *mut c_void, process: *mut u32) -> u32 {
    if !process.is_null() {
        *process = 0;
    }
    0
}

pub(crate) unsafe extern "C" fn GetClassNameW(_window: *mut c_void, _name: *mut u16, _room: i32) -> i32 {
    0
}

pub(crate) unsafe extern "C" fn MapVirtualKeyW(_code: u32, _map: u32) -> u32 {
    0
}

pub(crate) unsafe extern "C" fn VkKeyScanW(_ch: u16) -> i16 {
    -1
}

// ---- memory ----

static HEAP: u8 = 0;

pub(crate) unsafe extern "C" fn GetProcessHeap() -> *mut c_void {
    (&HEAP as *const u8).cast_mut().cast()
}

pub(crate) unsafe extern "C" fn HeapAlloc(_heap: *mut c_void, flags: u32, bytes: usize) -> *mut c_void {
    if flags & 8 != 0 { c::calloc(1, bytes.max(1)) } else { c::malloc(bytes.max(1)) }
}

pub(crate) unsafe extern "C" fn HeapReAlloc(
    _heap: *mut c_void,
    _flags: u32,
    memory: *mut c_void,
    bytes: usize,
) -> *mut c_void {
    c::realloc(memory, bytes.max(1))
}

pub(crate) unsafe extern "C" fn HeapFree(_heap: *mut c_void, _flags: u32, memory: *mut c_void) -> i32 {
    c::free(memory);
    1
}

pub(crate) unsafe extern "C" fn LocalFree(memory: *mut c_void) -> *mut c_void {
    c::free(memory);
    null_mut()
}

fn linux_protection(protect: u32) -> c_int {
    match protect & 0xFF {
        0x02 => c::PROT_READ,
        0x04 | 0x08 => c::PROT_READ | c::PROT_WRITE,
        0x10 => c::PROT_EXEC,
        0x20 => c::PROT_READ | c::PROT_EXEC,
        0x40 | 0x80 => c::PROT_READ | c::PROT_WRITE | c::PROT_EXEC,
        _ => c::PROT_NONE,
    }
}

fn windows_protection(perms: &[u8]) -> u32 {
    match (perms.first() == Some(&b'r'), perms.get(1) == Some(&b'w'), perms.get(2) == Some(&b'x')) {
        (_, true, true) => 0x40,
        (true, false, true) => 0x20,
        (false, false, true) => 0x10,
        (_, true, false) => 0x04,
        (true, false, false) => 0x02,
        _ => 0x01,
    }
}

/// One line of /proc/self/maps: start, end, the protection as Windows names it, file-backed.
struct Mapping {
    start: usize,
    end: usize,
    protect: u32,
    image: bool,
}

unsafe fn for_each_mapping(mut visit: impl FnMut(&Mapping) -> bool) -> bool {
    let mut length = 0;
    let text = read_proc(c"/proc/self/maps", &mut length);
    if text.is_null() {
        return false;
    }
    let all = core::slice::from_raw_parts(text, length);
    for line in all.split(|&b| b == b'\n') {
        let (start, used) = parse_hex(line);
        if used == 0 || line.get(used) != Some(&b'-') {
            continue;
        }
        let rest = &line[used + 1..];
        let (end, used) = parse_hex(rest);
        let perms = rest.get(used + 1..used + 5).unwrap_or(&[]);
        let fields = rest.split(|&b| b == b' ').filter(|f| !f.is_empty()).count();
        let mapping = Mapping { start, end, protect: windows_protection(perms), image: fields >= 6 };
        if visit(&mapping) {
            break;
        }
    }
    c::free(text.cast());
    true
}

#[repr(C)]
struct MemoryInfoLayout {
    base: usize,
    allocation_base: usize,
    allocation_protect: u32,
    partition: u16,
    region: usize,
    state: u32,
    protect: u32,
    kind: u32,
}

pub(crate) unsafe extern "C" fn VirtualQuery<T>(
    address: *const c_void,
    info: *mut T,
    length: usize,
) -> usize {
    if length < size_of::<MemoryInfoLayout>() {
        return fail(ERROR_INSUFFICIENT_BUFFER, 0);
    }
    let at = address as usize & !0xFFF;
    let mut answer = MemoryInfoLayout {
        base: at,
        allocation_base: 0,
        allocation_protect: 0,
        partition: 0,
        region: 0x7FFF_FFFF_F000usize.saturating_sub(at),
        state: 0x1_0000, // MEM_FREE
        protect: 0x01,
        kind: 0,
    };
    let read = for_each_mapping(|mapping| {
        if mapping.end <= at {
            return false;
        }
        if mapping.start > at {
            answer.region = mapping.start - at;
            return true;
        }
        answer.allocation_base = mapping.start;
        answer.allocation_protect = mapping.protect;
        answer.region = mapping.end - at;
        answer.state = 0x1000; // MEM_COMMIT
        answer.protect = mapping.protect;
        answer.kind = if mapping.image { 0x100_0000 } else { 0x2_0000 };
        true
    });
    if !read {
        return fail(ERROR_ACCESS_DENIED, 0);
    }
    (info as *mut MemoryInfoLayout).write(answer);
    size_of::<MemoryInfoLayout>()
}

pub(crate) unsafe extern "C" fn VirtualProtect(
    address: *mut c_void,
    size: usize,
    protect: u32,
    old: *mut u32,
) -> i32 {
    let page = address as usize & !0xFFF;
    let mut before = 0x01;
    for_each_mapping(|mapping| {
        if mapping.start <= page && page < mapping.end {
            before = mapping.protect;
            return true;
        }
        false
    });
    if c::mprotect(
        page as *mut c_void,
        (address as usize + size - page).next_multiple_of(4096),
        linux_protection(protect),
    ) != 0
    {
        return fail(windows_error(c::errno()), 0);
    }
    if !old.is_null() {
        *old = before;
    }
    1
}

/// MEM_RESERVE (0x2000) without MEM_COMMIT (0x1000) maps no access; an address asks for exactly that place.
pub(crate) unsafe extern "C" fn VirtualAlloc(
    address: *mut c_void,
    size: usize,
    kind: u32,
    protect: u32,
) -> *mut c_void {
    let protection = if kind & 0x1000 == 0 { c::PROT_NONE } else { linux_protection(protect) };
    let mut flags = c::MAP_PRIVATE | c::MAP_ANONYMOUS | c::MAP_NORESERVE;
    if !address.is_null() {
        flags |= c::MAP_FIXED_NOREPLACE;
    }
    let size = size.next_multiple_of(4096);
    let memory = c::mmap(address, size, protection, flags, -1, 0);
    if memory == c::MAP_FAILED || (!address.is_null() && memory != address) {
        if memory != c::MAP_FAILED {
            c::munmap(memory, size);
        }
        return fail(487, null_mut()); // ERROR_INVALID_ADDRESS
    }
    memory
}

/// MEM_RELEASE: the whole mapping VirtualAlloc made (its size from the maps).
pub(crate) unsafe extern "C" fn VirtualFree(address: *mut c_void, _size: usize, _kind: u32) -> i32 {
    let mut end = 0usize;
    for_each_mapping(|mapping| {
        if mapping.start == address as usize {
            end = mapping.end;
            return true;
        }
        false
    });
    i32::from(end != 0 && c::munmap(address, end - address as usize) == 0)
}

/// A guarded read of our own memory: process_vm_readv fails instead of faulting on an unmapped page.
pub(crate) unsafe extern "C" fn ReadProcessMemory(
    _process: *mut c_void,
    address: *const u8,
    out: *mut u8,
    length: usize,
    done: *mut usize,
) -> i32 {
    let local = c::IoVec { base: out.cast(), length };
    let remote = c::IoVec { base: address.cast_mut().cast(), length };
    let got = c::syscall(c::SYS_PROCESS_VM_READV, c::getpid(), &local, 1, &remote, 1, 0);
    if !done.is_null() {
        *done = got.max(0) as usize;
    }
    if got as usize == length { 1 } else { fail(299, 0) } // ERROR_PARTIAL_COPY
}

static SELF_MEMORY: AtomicI32 = AtomicI32::new(-1);

/// Writes through /proc/self/mem, which the kernel allows into read-only pages (code), as WriteProcessMemory does.
pub(crate) unsafe extern "C" fn WriteProcessMemory(
    _process: *mut c_void,
    address: *mut c_void,
    data: *const c_void,
    length: usize,
    written: *mut usize,
) -> i32 {
    let mut fd = SELF_MEMORY.load(SeqCst);
    if fd < 0 {
        let opened = c::open(c"/proc/self/mem".as_ptr(), c::O_RDWR | c::O_CLOEXEC);
        if opened < 0 {
            return fail(ERROR_ACCESS_DENIED, 0);
        }
        fd = match SELF_MEMORY.compare_exchange(-1, opened, SeqCst, SeqCst) {
            Ok(_) => opened,
            Err(other) => {
                c::close(opened);
                other
            }
        };
    }
    let put = c::pwrite(fd, data, length, address as i64);
    if !written.is_null() {
        *written = put.max(0) as usize;
    }
    if put as usize == length { 1 } else { fail(299, 0) }
}

pub(crate) unsafe extern "C" fn CreateFileMappingW(
    _file: *mut c_void,
    _attributes: *mut c_void,
    _protect: u32,
    _size_high: u32,
    _size_low: u32,
    _name: *const u16,
) -> *mut c_void {
    fail(ERROR_CALL_NOT_IMPLEMENTED, null_mut())
}

pub(crate) unsafe extern "C" fn MapViewOfFile(
    _mapping: *mut c_void,
    _access: u32,
    _high: u32,
    _low: u32,
    _bytes: usize,
) -> *mut u8 {
    fail(ERROR_CALL_NOT_IMPLEMENTED, null_mut())
}

// ---- text ----

pub(crate) unsafe extern "C" fn MultiByteToWideChar(
    _page: u32,
    _flags: u32,
    text: *const u8,
    length: i32,
    wide: *mut u16,
    capacity: i32,
) -> i32 {
    let bytes = if length < 0 {
        core::slice::from_raw_parts(text, core::ffi::CStr::from_ptr(text.cast()).to_bytes().len() + 1)
    } else {
        core::slice::from_raw_parts(text, length as usize)
    };
    let needed = utf8_to_wide(bytes, null_mut(), 0);
    if capacity == 0 {
        return needed as i32;
    }
    if needed > capacity as usize {
        return fail(ERROR_INSUFFICIENT_BUFFER, 0);
    }
    utf8_to_wide(bytes, wide, capacity as usize) as i32
}

pub(crate) unsafe extern "C" fn GetEnvironmentVariableA(name: *const c_char, out: *mut u8, size: u32) -> u32 {
    let value = c::getenv(name);
    if value.is_null() {
        return fail(203, 0); // ERROR_ENVVAR_NOT_FOUND
    }
    let bytes = core::ffi::CStr::from_ptr(value).to_bytes();
    if bytes.len() + 1 > size as usize {
        return bytes.len() as u32 + 1;
    }
    core::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
    *out.add(bytes.len()) = 0;
    bytes.len() as u32
}

// ---- files ----

unsafe fn file_fd(handle: *mut c_void) -> Option<c_int> {
    object(handle).filter(|object| object.kind == KIND_FILE).map(|object| object.fd)
}

pub(crate) unsafe extern "C" fn CreateFileW(
    path: *const u16,
    access: u32,
    _share: u32,
    _security: *mut c_void,
    disposition: u32,
    _attributes: u32,
    _template: *mut c_void,
) -> *mut c_void {
    path_or_fail!(path, text, INVALID_HANDLE);
    let read = access & 0x8000_0000 != 0 || access & 1 != 0;
    let write = access & 0x4000_0000 != 0 || access & 2 != 0;
    let append = access & 4 != 0 && !write;
    let mut flags = match (read, write || append) {
        (true, true) => c::O_RDWR,
        (false, true) => c::O_WRONLY,
        _ => c::O_RDONLY,
    } | c::O_CLOEXEC;
    if append {
        flags |= c::O_APPEND;
    }
    flags |= match disposition {
        1 => c::O_CREAT | c::O_EXCL,  // CREATE_NEW
        2 => c::O_CREAT | c::O_TRUNC, // CREATE_ALWAYS
        4 => c::O_CREAT,              // OPEN_ALWAYS
        5 => c::O_TRUNC,              // TRUNCATE_EXISTING
        _ => 0,                       // OPEN_EXISTING
    };
    let fd = c::open(text.as_ptr().cast(), flags, 0o644u32);
    if fd < 0 {
        return fail(windows_error(c::errno()), INVALID_HANDLE);
    }
    let object = new_object(KIND_FILE);
    if object.is_null() {
        c::close(fd);
        return fail(8, INVALID_HANDLE);
    }
    (*object).fd = fd;
    set_errno(0);
    object.cast()
}

pub(crate) unsafe extern "C" fn WriteFile(
    file: *mut c_void,
    data: *const u8,
    length: u32,
    done: *mut u32,
    _ov: *mut c_void,
) -> i32 {
    let Some(fd) = file_fd(file) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let mut put = 0usize;
    while put < length as usize {
        let got = c::write(fd, data.add(put).cast(), length as usize - put);
        if got < 0 {
            if c::errno() == c::EINTR {
                continue;
            }
            break;
        }
        put += got as usize;
    }
    if !done.is_null() {
        *done = put as u32;
    }
    if put == length as usize { 1 } else { fail(windows_error(c::errno()), 0) }
}

pub(crate) unsafe extern "C" fn ReadFile(
    file: *mut c_void,
    data: *mut u8,
    length: u32,
    done: *mut u32,
    _ov: *mut c_void,
) -> i32 {
    let Some(fd) = file_fd(file) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let mut got_all = 0usize;
    while got_all < length as usize {
        let got = c::read(fd, data.add(got_all).cast(), length as usize - got_all);
        if got < 0 && c::errno() == c::EINTR {
            continue;
        }
        if got < 0 {
            return fail(windows_error(c::errno()), 0);
        }
        if got == 0 {
            break;
        }
        got_all += got as usize;
    }
    if !done.is_null() {
        *done = got_all as u32;
    }
    1
}

pub(crate) unsafe extern "C" fn GetFileSizeEx(file: *mut c_void, size: *mut i64) -> i32 {
    let Some(fd) = file_fd(file) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let mut stat = [0u64; 18];
    if c::syscall(c::SYS_FSTAT, fd, stat.as_mut_ptr()) != 0 {
        return fail(ERROR_ACCESS_DENIED, 0);
    }
    *size = stat[6] as i64; // st_size at byte 48
    1
}

pub(crate) unsafe extern "C" fn SetFilePointerEx(
    file: *mut c_void,
    at: i64,
    position: *mut i64,
    method: u32,
) -> i32 {
    let Some(fd) = file_fd(file) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let now = c::lseek(fd, at, method as c_int);
    if now < 0 {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    if !position.is_null() {
        *position = now;
    }
    1
}

pub(crate) unsafe extern "C" fn FlushFileBuffers(file: *mut c_void) -> i32 {
    match file_fd(file) {
        Some(fd) => i32::from(c::fsync(fd) == 0),
        None => fail(ERROR_INVALID_HANDLE, 0),
    }
}

pub(crate) unsafe extern "C" fn MoveFileExW(from: *const u16, to: *const u16, _flags: u32) -> i32 {
    path_or_fail!(from, source, 0);
    path_or_fail!(to, target, 0);
    if c::rename(source.as_ptr().cast(), target.as_ptr().cast()) != 0 {
        return fail(windows_error(c::errno()), 0);
    }
    1
}

pub(crate) unsafe extern "C" fn DeleteFileW(path: *const u16) -> i32 {
    path_or_fail!(path, text, 0);
    if c::unlink(text.as_ptr().cast()) != 0 {
        return fail(windows_error(c::errno()), 0);
    }
    1
}

pub(crate) unsafe extern "C" fn CreateDirectoryW(path: *const u16, _security: *mut c_void) -> i32 {
    path_or_fail!(path, text, 0);
    if c::mkdir(text.as_ptr().cast(), 0o755) != 0 {
        let error = c::errno();
        return fail(if error == c::EEXIST { ERROR_ALREADY_EXISTS } else { windows_error(error) }, 0);
    }
    1
}

pub(crate) unsafe extern "C" fn GetFileAttributesW(path: *const u16) -> u32 {
    path_or_fail!(path, text, u32::MAX);
    let mut stat = [0u64; 18];
    if c::syscall(c::SYS_NEWFSTATAT, c::AT_FDCWD, text.as_ptr(), stat.as_mut_ptr(), 0) != 0 {
        return fail(windows_error(c::errno()), u32::MAX);
    }
    let mode = (stat[3] & 0xFFFF_FFFF) as u32; // st_mode at byte 24
    if mode & 0o170000 == 0o040000 { 0x10 } else { 0x80 }
}

pub(crate) unsafe extern "C" fn GetVolumePathNameW(_path: *const u16, root: *mut u16, capacity: u32) -> i32 {
    if capacity < 2 {
        return fail(ERROR_INSUFFICIENT_BUFFER, 0);
    }
    *root = u16::from(b'/');
    *root.add(1) = 0;
    1
}

pub(crate) unsafe extern "C" fn GetDiskFreeSpaceExW(
    path: *const u16,
    caller: *mut u64,
    total: *mut u64,
    free: *mut u64,
) -> i32 {
    path_or_fail!(path, text, 0);
    let mut stat = [0u64; 14];
    if c::statvfs(text.as_ptr().cast(), &mut stat) != 0 {
        return fail(windows_error(c::errno()), 0);
    }
    let unit = stat[1];
    for (out, value) in [(caller, stat[4]), (total, stat[2]), (free, stat[3])] {
        if !out.is_null() {
            *out = value * unit;
        }
    }
    1
}

pub(crate) unsafe extern "C" fn DeviceIoControl(
    _device: *mut c_void,
    _code: u32,
    _input: *const c_void,
    _input_size: u32,
    _output: *mut c_void,
    _output_size: u32,
    _returned: *mut u32,
    _overlapped: *mut c_void,
) -> i32 {
    fail(ERROR_CALL_NOT_IMPLEMENTED, 0)
}

// ---- thread lists ----

pub(crate) unsafe extern "C" fn CreateToolhelp32Snapshot(_flags: u32, _process: u32) -> *mut c_void {
    let fd = c::open(c"/proc/self/task".as_ptr(), c::O_RDONLY | c::O_DIRECTORY | c::O_CLOEXEC);
    if fd < 0 {
        return fail(ERROR_ACCESS_DENIED, INVALID_HANDLE);
    }
    let object = new_object(KIND_SNAPSHOT);
    let mut capacity = 256usize;
    let mut list = c::malloc(capacity * 4) as *mut u32;
    let mut count = 0usize;
    let mut buffer = [0u64; 512];
    loop {
        let got = c::syscall(c::SYS_GETDENTS64, fd, buffer.as_mut_ptr(), size_of_val(&buffer));
        if got <= 0 || list.is_null() {
            break;
        }
        let bytes = core::slice::from_raw_parts(buffer.as_ptr() as *const u8, got as usize);
        let mut at = 0usize;
        while at + 19 < bytes.len() {
            let record = u16::from_le_bytes([bytes[at + 16], bytes[at + 17]]) as usize;
            let id = parse_decimal(&bytes[at + 19..]);
            if id != 0 {
                if count == capacity {
                    capacity *= 2;
                    list = c::realloc(list.cast(), capacity * 4) as *mut u32;
                    if list.is_null() {
                        break;
                    }
                }
                *list.add(count) = id as u32;
                count += 1;
            }
            at += record.max(1);
        }
    }
    c::close(fd);
    if object.is_null() || list.is_null() {
        return fail(8, INVALID_HANDLE);
    }
    (*object).list = list;
    (*object).count = count;
    object.cast()
}

unsafe fn snapshot_entry<E>(snapshot: *mut c_void, entry: *mut E, first: bool) -> i32 {
    let Some(object) = object(snapshot).filter(|object| object.kind == KIND_SNAPSHOT) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let object = object as *const Object as *mut Object;
    if first {
        (*object).cursor = 0;
    }
    if (*object).cursor >= (*object).count {
        return fail(18, 0); // ERROR_NO_MORE_FILES
    }
    let id = *(*object).list.add((*object).cursor);
    (*object).cursor += 1;
    // THREADENTRY32: size, usage, thread id, owner process id, base priority, delta priority, flags.
    let words = entry as *mut u32;
    words.add(1).write(0);
    words.add(2).write(id);
    words.add(3).write(c::getpid() as u32);
    words.add(4).write(8);
    words.add(5).write(0);
    words.add(6).write(0);
    1
}

pub(crate) unsafe extern "C" fn Thread32First<E>(snapshot: *mut c_void, entry: *mut E) -> i32 {
    snapshot_entry(snapshot, entry, true)
}

pub(crate) unsafe extern "C" fn Thread32Next<E>(snapshot: *mut c_void, entry: *mut E) -> i32 {
    snapshot_entry(snapshot, entry, false)
}

// ---- BCrypt (SHA-256, random) ----

static SHA256_PROVIDER: u8 = 0;
const STATUS_UNSUCCESSFUL: i32 = 0xC000_0001_u32 as i32;

pub(crate) unsafe extern "C" fn BCryptOpenAlgorithmProvider(
    algorithm: *mut *mut c_void,
    _id: *const u16,
    _implementation: *const u16,
    _flags: u32,
) -> i32 {
    *algorithm = (&SHA256_PROVIDER as *const u8).cast_mut().cast();
    0
}

pub(crate) unsafe extern "C" fn BCryptCloseAlgorithmProvider(_algorithm: *mut c_void, _flags: u32) -> i32 {
    0
}

pub(crate) unsafe extern "C" fn BCryptCreateHash(
    _algorithm: *mut c_void,
    hash: *mut *mut c_void,
    _object: *mut u8,
    _object_length: u32,
    _secret: *mut u8,
    _secret_length: u32,
    _flags: u32,
) -> i32 {
    let state = c::malloc(size_of::<Sha256>()) as *mut Sha256;
    if state.is_null() {
        return STATUS_UNSUCCESSFUL;
    }
    state.write(Sha256::new());
    *hash = state.cast();
    0
}

pub(crate) unsafe extern "C" fn BCryptHashData(
    hash: *mut c_void,
    data: *const u8,
    length: u32,
    _flags: u32,
) -> i32 {
    (*(hash as *mut Sha256)).update(core::slice::from_raw_parts(data, length as usize));
    0
}

pub(crate) unsafe extern "C" fn BCryptFinishHash(
    hash: *mut c_void,
    out: *mut u8,
    length: u32,
    _flags: u32,
) -> i32 {
    if length != 32 {
        return STATUS_UNSUCCESSFUL;
    }
    let digest = (*(hash as *mut Sha256)).finish();
    core::ptr::copy_nonoverlapping(digest.as_ptr(), out, 32);
    0
}

pub(crate) unsafe extern "C" fn BCryptDestroyHash(hash: *mut c_void) -> i32 {
    c::free(hash);
    0
}

pub(crate) unsafe extern "C" fn BCryptGenRandom(
    _algorithm: *mut c_void,
    buffer: *mut u8,
    length: u32,
    _flags: u32,
) -> i32 {
    let mut filled = 0usize;
    while filled < length as usize {
        let got = c::syscall(c::SYS_GETRANDOM, buffer.add(filled), length as usize - filled, 0);
        if got <= 0 {
            if c::errno() == c::EINTR {
                continue;
            }
            return STATUS_UNSUCCESSFUL;
        }
        filled += got as usize;
    }
    0
}

// ---- Winsock ----

/// errno as the WSAE code Winsock gives, stored as the last error (WSAGetLastError reads it back).
fn socket_failed<T>(value: T) -> T {
    let code = match c::errno() {
        c::EAGAIN => 10035,
        c::EINTR => 10004,
        c::ETIMEDOUT => 10060,
        90 => 10040,  // EMSGSIZE
        98 => 10048,  // EADDRINUSE
        99 => 10049,  // EADDRNOTAVAIL
        100 => 10050, // ENETDOWN
        101 => 10051, // ENETUNREACH
        102 => 10052, // ENETRESET
        103 => 10053, // ECONNABORTED
        104 => 10054, // ECONNRESET
        105 => 10055, // ENOBUFS
        111 => 10061, // ECONNREFUSED
        113 => 10065, // EHOSTUNREACH
        error => 10000 + error,
    };
    set_errno(code);
    value
}

pub(crate) unsafe extern "C" fn WSAGetLastError() -> i32 {
    c::errno()
}

pub(crate) unsafe extern "C" fn socket(family: i32, kind: i32, protocol: i32) -> usize {
    let fd = c::socket(family, kind | c::O_CLOEXEC, protocol);
    if fd < 0 { socket_failed(usize::MAX) } else { fd as usize }
}

pub(crate) unsafe extern "C" fn closesocket(socket: usize) -> i32 {
    if c::close(socket as c_int) != 0 { socket_failed(-1) } else { 0 }
}

/// FIONBIO (non-blocking on / off) and FIONREAD (bytes waiting).
pub(crate) unsafe extern "C" fn ioctlsocket(socket: usize, command: i32, argument: *mut u32) -> i32 {
    let fd = socket as c_int;
    match command as u32 {
        0x8004_667E => {
            let flags = c::fcntl(fd, c::F_GETFL);
            let flags = if *argument != 0 { flags | c::O_NONBLOCK } else { flags & !c::O_NONBLOCK };
            if c::fcntl(fd, c::F_SETFL, flags) != 0 { socket_failed(-1) } else { 0 }
        }
        0x4004_667F => {
            let mut waiting: c_int = 0;
            if c::ioctl(fd, c::FIONREAD, &mut waiting) != 0 {
                return socket_failed(-1);
            }
            *argument = waiting as u32;
            0
        }
        _ => fail(10045, -1), // WSAEOPNOTSUPP
    }
}

pub(crate) unsafe extern "C" fn bind<A>(socket: usize, address: *const A, length: i32) -> i32 {
    if c::bind(socket as c_int, address.cast(), length as u32) != 0 { socket_failed(-1) } else { 0 }
}

pub(crate) unsafe extern "C" fn connect<A>(socket: usize, address: *const A, length: i32) -> i32 {
    if c::connect(socket as c_int, address.cast(), length as u32) != 0 { socket_failed(-1) } else { 0 }
}

/// SO_RCVTIMEO alone (a DWORD of milliseconds, here a timeval); any other option fails.
pub(crate) unsafe extern "C" fn setsockopt(
    s: usize,
    level: i32,
    name: i32,
    value: *const u32,
    _: i32,
) -> i32 {
    if level != 0xffff || name != 0x1006 {
        return socket_failed(-1);
    }
    let time = [i64::from(*value / 1000), i64::from(*value % 1000) * 1000];
    let (own_level, own_name) = (1, 20); // SOL_SOCKET, SO_RCVTIMEO
    let failed = c::setsockopt(s as c_int, own_level, own_name, time.as_ptr().cast(), 16) != 0;
    if failed { socket_failed(-1) } else { 0 }
}

/// SIO_UDP_CONNRESET is Windows' own: nothing to do here.
#[expect(clippy::too_many_arguments, reason = "Winsock's own list")]
pub(crate) unsafe extern "C" fn WSAIoctl(
    _: usize,
    _: u32,
    _: *const i32,
    _: u32,
    _: *mut c_void,
    _: u32,
    _: *mut u32,
    _: *mut c_void,
    _: *mut c_void,
) -> i32 {
    0
}

pub(crate) unsafe extern "C" fn getpeername<A>(socket: usize, address: *mut A, length: *mut i32) -> i32 {
    if c::getpeername(socket as c_int, address.cast(), length.cast()) != 0 { socket_failed(-1) } else { 0 }
}

pub(crate) unsafe extern "C" fn getsockname<A>(socket: usize, address: *mut A, length: *mut i32) -> i32 {
    if c::getsockname(socket as c_int, address.cast(), length.cast()) != 0 { socket_failed(-1) } else { 0 }
}

pub(crate) unsafe extern "C" fn send(socket: usize, data: *const u8, length: i32, flags: i32) -> i32 {
    let put = c::send(socket as c_int, data.cast(), length as usize, flags | 0x4000); // MSG_NOSIGNAL
    if put < 0 { socket_failed(-1) } else { put as i32 }
}

pub(crate) unsafe extern "C" fn recv(socket: usize, buffer: *mut u8, length: i32, flags: i32) -> i32 {
    let got = c::recv(socket as c_int, buffer.cast(), length as usize, flags);
    if got < 0 { socket_failed(-1) } else { got as i32 }
}

pub(crate) unsafe extern "C" fn sendto<A>(
    socket: usize,
    data: *const u8,
    length: i32,
    flags: i32,
    to: *const A,
    size: i32,
) -> i32 {
    let put =
        c::sendto(socket as c_int, data.cast(), length as usize, flags | 0x4000, to.cast(), size as u32);
    if put < 0 { socket_failed(-1) } else { put as i32 }
}

/// A datagram longer than the buffer is cut and answered SOCKET_ERROR with WSAEMSGSIZE, as Winsock does.
pub(crate) unsafe extern "C" fn recvfrom<A>(
    socket: usize,
    buffer: *mut u8,
    length: i32,
    flags: i32,
    from: *mut A,
    size: *mut i32,
) -> i32 {
    let got = c::recvfrom(
        socket as c_int,
        buffer.cast(),
        length as usize,
        flags | c::MSG_TRUNC,
        from.cast(),
        size.cast(),
    );
    if got < 0 {
        return socket_failed(-1);
    }
    if got > length as isize {
        return fail(10040, -1);
    }
    got as i32
}

/// Winsock's fd_set (a count and up to 64 sockets) <-> Linux's bit set, around select.
pub(crate) unsafe extern "C" fn select<S, T>(
    _top: i32,
    readable: *mut S,
    writable: *mut S,
    failed: *mut S,
    wait: *const T,
) -> i32 {
    let mut sets = [[0u64; 16]; 3];
    let mut top = 0;
    for (set, windows) in sets.iter_mut().zip([readable, writable, failed]) {
        if windows.is_null() {
            continue;
        }
        let count = (*(windows as *const u32)).min(64) as usize;
        let sockets = (windows as *const u8).add(8) as *const usize;
        for i in 0..count {
            let fd = *sockets.add(i);
            if fd < 1024 {
                set[fd / 64] |= 1 << (fd % 64);
                top = top.max(fd as c_int + 1);
            }
        }
    }
    let mut limit = Timespec::default();
    let limit_pointer = if wait.is_null() {
        null_mut()
    } else {
        let parts = wait as *const i32;
        limit.seconds = i64::from(*parts);
        limit.nanoseconds = i64::from(*parts.add(1)); // microseconds: select's timeval
        &mut limit as *mut Timespec
    };
    let pointers = [readable.is_null(), writable.is_null(), failed.is_null()];
    let [read_set, write_set, fail_set] = &mut sets;
    let ready = c::select(
        top,
        if pointers[0] { null_mut() } else { read_set },
        if pointers[1] { null_mut() } else { write_set },
        if pointers[2] { null_mut() } else { fail_set },
        limit_pointer,
    );
    if ready < 0 {
        return socket_failed(-1);
    }
    for (set, windows) in sets.iter().zip([readable, writable, failed]) {
        if windows.is_null() {
            continue;
        }
        let count = (*(windows as *const u32)).min(64) as usize;
        let sockets = (windows as *mut u8).add(8) as *mut usize;
        let mut kept = 0usize;
        for i in 0..count {
            let fd = *sockets.add(i);
            if fd < 1024 && set[fd / 64] & (1 << (fd % 64)) != 0 {
                *sockets.add(kept) = fd;
                kept += 1;
            }
        }
        *(windows as *mut u32) = kept as u32;
    }
    ready
}

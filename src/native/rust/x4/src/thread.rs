//! Threads, events and semaphores as the C modules use them: the same Windows calls (CreateThread,
//! WaitForSingleObject, CloseHandle, SuspendThread, ResumeThread, SetThreadPriority, CreateEventW, SetEvent,
//! ResetEvent, CreateSemaphoreW, ReleaseSemaphore, Sleep) with C's arguments, in the order the module makes them.
//! A handle is kept in state as C keeps its HANDLE (`Cell<Option<Handle>>`, None = NULL).
use core::ffi::c_void;
use core::ptr::NonNull;

use crate::Address;

mod context;
mod find;
mod halt;
mod scoped;

pub use context::{CONTROL, Context, FLOATING_POINT, INTEGER};
pub use find::{Found, sample, tls_slot_by_name, yield_now};
pub use halt::HaltLock;
pub use scoped::{SCOPED_HELPERS_MAX, scoped};

/// A thread's entry, C's `DWORD WINAPI entry(LPVOID argument)`.
pub type Entry = extern "system" fn(Address) -> u32;

/// CreateThread's flag: the stack size is a reservation (STACK_SIZE_PARAM_IS_A_RESERVATION).
pub const STACK_RESERVATION: u32 = 0x0001_0000;
/// CreateThread's flag: the thread starts suspended (CREATE_SUSPENDED).
pub const START_SUSPENDED: u32 = 0x0000_0004;
/// A wait without a time limit (INFINITE).
pub const WAIT_FOREVER: u32 = u32::MAX;
/// A wait's answer when the object was signalled (WAIT_OBJECT_0).
pub const WAIT_SIGNALLED: u32 = 0;
/// A wait's answer when the time ran out (WAIT_TIMEOUT).
pub const WAIT_TIMED_OUT: u32 = 0x102;

#[cfg(windows)]
unsafe extern "system" {
    fn CreateThread(
        attributes: *mut c_void,
        stack: usize,
        entry: Entry,
        argument: Address,
        flags: u32,
        id: *mut u32,
    ) -> *mut c_void;
    fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn SuspendThread(handle: *mut c_void) -> u32;
    fn ResumeThread(handle: *mut c_void) -> u32;
    fn SetThreadPriority(handle: *mut c_void, priority: i32) -> i32;
    fn CreateEventW(
        attributes: *mut c_void,
        manual_reset: i32,
        initial: i32,
        name: *const u16,
    ) -> *mut c_void;
    fn SetEvent(handle: *mut c_void) -> i32;
    fn ResetEvent(handle: *mut c_void) -> i32;
    fn CreateSemaphoreW(attributes: *mut c_void, initial: i32, maximum: i32, name: *const u16)
    -> *mut c_void;
    fn ReleaseSemaphore(handle: *mut c_void, count: i32, previous: *mut i32) -> i32;
    fn Sleep(milliseconds: u32);
    fn OpenThread(access: u32, inherit: i32, id: u32) -> *mut c_void;
    fn GetThreadTimes(
        thread: *mut c_void,
        created: *mut u64,
        exited: *mut u64,
        kernel: *mut u64,
        user: *mut u64,
    ) -> i32;
    fn WaitForMultipleObjects(count: u32, handles: *const Handle, all: i32, milliseconds: u32) -> u32;
    fn GetCurrentThread() -> *mut c_void;
    fn CreateWaitableTimerExW(
        attributes: *mut c_void,
        name: *const u16,
        flags: u32,
        access: u32,
    ) -> *mut c_void;
    fn SetWaitableTimer(
        timer: *mut c_void,
        due: *const i64,
        period: i32,
        completion: *mut c_void,
        argument: *mut c_void,
        resume: i32,
    ) -> i32;
    fn SwitchToThread() -> i32;
    fn SetThreadIdealProcessor(thread: *mut c_void, number: u32) -> u32;
    fn SetThreadAffinityMask(thread: *mut c_void, mask: usize) -> usize;
    fn GetProcessIdOfThread(thread: *mut c_void) -> u32;
}
#[cfg(not(windows))]
use crate::platform::win32::{
    CloseHandle, CreateEventW, CreateSemaphoreW, CreateThread, CreateWaitableTimerExW, GetCurrentThread,
    GetThreadTimes, OpenThread, ReleaseSemaphore, ResetEvent, ResumeThread, SetEvent,
    SetThreadIdealProcessor, SetThreadPriority, SetWaitableTimer, Sleep, SuspendThread, SwitchToThread,
    WaitForMultipleObjects, WaitForSingleObject,
};

/// OpenThread's right to suspend and resume (THREAD_SUSPEND_RESUME).
pub const OPEN_SUSPEND_RESUME: u32 = 0x0002;
/// OpenThread's right to read the registers (THREAD_GET_CONTEXT).
pub const OPEN_GET_CONTEXT: u32 = 0x0008;
/// OpenThread's right to query (THREAD_QUERY_INFORMATION).
pub const OPEN_QUERY: u32 = 0x0040;
/// OpenThread's right to the limited queries (THREAD_QUERY_LIMITED_INFORMATION).
pub const OPEN_QUERY_LIMITED: u32 = 0x0800;
/// OpenThread's right to set information (THREAD_SET_INFORMATION: the ideal processor).
pub const OPEN_SET_INFORMATION: u32 = 0x0020;
/// OpenThread's right to the limited settings (THREAD_SET_LIMITED_INFORMATION: the selected CPU sets).
pub const OPEN_SET_LIMITED: u32 = 0x0400;

/// C's `OpenThread(access, FALSE, id)`: the thread's handle, None when it failed. Close it with `close`.
pub fn open(id: u32, access: u32) -> Option<Handle> {
    // SAFETY: a plain Windows call with value arguments.
    handle_of(unsafe { OpenThread(access, 0, id) })
}

/// A wait's answer when it failed (WAIT_FAILED).
pub const WAIT_FAILED: u32 = u32::MAX;

/// C's `WaitForMultipleObjects(n, handles, FALSE, milliseconds)`: WAIT_SIGNALLED + i for the first signalled
/// handle i, WAIT_TIMED_OUT, or Windows' other answers (WAIT_FAILED for an empty list or more than 64 handles,
/// as Windows refuses them).
pub fn wait_any(handles: &[Handle], milliseconds: u32) -> u32 {
    let Ok(count) = u32::try_from(handles.len()) else {
        return WAIT_FAILED;
    };
    // SAFETY: Handle is a transparent HANDLE; Windows reads `count` of them and checks the count itself.
    unsafe { WaitForMultipleObjects(count, handles.as_ptr(), 0, milliseconds) }
}

/// A Windows handle (a thread, an event, a semaphore) as C holds its HANDLE; `Option<Handle>` is C's HANDLE with
/// None for NULL.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Handle(NonNull<c_void>);

// SAFETY: a Handle is a transparent non-null pointer, so Option<Handle> is C's HANDLE with None as NULL.
unsafe impl crate::c::SameLayout<*mut c_void> for Option<Handle> {}

/// The handle of a Windows call's answer; None for NULL (the call failed).
fn handle_of(raw: *mut c_void) -> Option<Handle> {
    NonNull::new(raw).map(Handle)
}

/// C's `CreateThread(NULL, stack, entry, argument, flags, NULL)`: the new thread's handle, None when it failed.
pub fn start(stack: usize, entry: Entry, argument: Address, flags: u32) -> Option<Handle> {
    // SAFETY: a plain Windows call with C's arguments; the entry has the start routine's ABI.
    handle_of(unsafe {
        CreateThread(core::ptr::null_mut(), stack, entry, argument, flags, core::ptr::null_mut())
    })
}

/// C's `CreateEventW(NULL, manual_reset, initially_set, NULL)`: an unnamed event, None when it failed.
pub fn event_create(manual_reset: bool, initially_set: bool) -> Option<Handle> {
    // SAFETY: a plain Windows call.
    handle_of(unsafe {
        CreateEventW(
            core::ptr::null_mut(),
            i32::from(manual_reset),
            i32::from(initially_set),
            core::ptr::null(),
        )
    })
}

/// C's `CreateSemaphoreW(NULL, initial, maximum, NULL)`: an unnamed semaphore, None when it failed.
pub fn semaphore_create(initial: i32, maximum: i32) -> Option<Handle> {
    // SAFETY: a plain Windows call.
    handle_of(unsafe { CreateSemaphoreW(core::ptr::null_mut(), initial, maximum, core::ptr::null()) })
}

/// SetThreadPriority's lowest priority (THREAD_PRIORITY_LOWEST).
pub const PRIORITY_LOWEST: i32 = -2;
/// SetThreadPriority's above-normal priority (THREAD_PRIORITY_ABOVE_NORMAL).
pub const PRIORITY_ABOVE_NORMAL: i32 = 1;

/// Logical processor count in this process's processor group (`GetSystemInfo` on Windows, `sysconf` on Unix).
pub fn logical_processor_count() -> u32 {
    #[cfg(windows)]
    {
        crate::os::processors()
    }
    #[cfg(unix)]
    {
        // SAFETY: `_SC_NPROCESSORS_ONLN` is a read-only POSIX sysconf query with no pointer arguments.
        let count = unsafe { crate::platform::libc::sysconf(crate::platform::libc::SC_NPROCESSORS_ONLN) };
        u32::try_from(count).unwrap_or(0)
    }
    #[cfg(not(any(windows, unix)))]
    {
        crate::os::processors()
    }
}

/// Parse a Linux sysfs CPU list (e.g. `"0-7,16-23\n"`) into a group-0 64-bit bitmask; returns `0` on syntax error.
pub fn parse_linux_cpu_list(text: &[u8]) -> u64 {
    fn parse_decimal(slice: &[u8]) -> Option<u32> {
        if slice.is_empty() {
            return None;
        }
        let mut value = 0u32;
        for &byte in slice {
            if !byte.is_ascii_digit() {
                return None;
            }
            value = value.checked_mul(10)?.checked_add(u32::from(byte - b'0'))?;
        }
        Some(value)
    }

    let trimmed = text.trim_ascii();
    if trimmed.is_empty() {
        return 0;
    }
    let mut mask = 0u64;
    for part in trimmed.split(|&b| b == b',') {
        let token = part.trim_ascii();
        if token.is_empty() {
            return 0;
        }
        let (start, end) = match token.iter().position(|&b| b == b'-') {
            Some(dash) => {
                let Some(lo) = parse_decimal(&token[..dash]) else {
                    return 0;
                };
                let Some(hi) = parse_decimal(&token[dash + 1..]) else {
                    return 0;
                };
                if lo > hi {
                    return 0;
                }
                (lo, hi)
            }
            None => {
                let Some(id) = parse_decimal(token) else {
                    return 0;
                };
                (id, id)
            }
        };
        if start < 64 {
            let clamped_end = end.min(63);
            for cpu in start..=clamped_end {
                mask |= 1u64 << cpu;
            }
        }
    }
    mask
}

/// One physical processor core descriptor within processor group 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProcessorCoreRecord {
    /// Bitmask of logical processors (SMT siblings) belonging to this physical core in group 0.
    pub mask: u64,
    /// Relative performance tier from the OS (`EfficiencyClass` on Windows: higher = P-core, lower = E-core).
    pub efficiency_class: u8,
}

/// Format `/sys/devices/system/cpu/cpu{cpu}/{suffix}\0` into `out`, returning its byte length.
#[cfg(unix)]
fn format_sysfs_cpu_path(cpu: u32, suffix: &[u8], out: &mut [u8; 96]) -> usize {
    const PREFIX: &[u8] = b"/sys/devices/system/cpu/cpu";
    let mut digits = [0u8; 10];
    let mut at = digits.len();
    let mut value = cpu;
    loop {
        at -= 1;
        digits[at] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    let num = &digits[at..];
    let mut pos = 0usize;
    out[pos..pos + PREFIX.len()].copy_from_slice(PREFIX);
    pos += PREFIX.len();
    out[pos..pos + num.len()].copy_from_slice(num);
    pos += num.len();
    out[pos..pos + suffix.len()].copy_from_slice(suffix);
    pos + suffix.len()
}

/// Read a Linux sysfs CPU list file into a group-0 64-bit bitmask (`0` on error or missing file).
#[cfg(unix)]
fn read_sysfs_cpu_list(path: &[u8]) -> u64 {
    use crate::platform::libc;

    let mut buf = [0u8; 128];
    // SAFETY: `path` is NUL-terminated ASCII stack/static storage; `O_RDONLY | O_CLOEXEC` opens read-only.
    let fd = unsafe { libc::open(path.as_ptr().cast(), libc::O_RDONLY | libc::O_CLOEXEC) };
    if fd < 0 {
        return 0;
    }
    // SAFETY: `fd` is a valid open descriptor and `buf` is live writable stack storage.
    let got = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
    // SAFETY: `fd` was opened above and is closed exactly once here.
    unsafe { libc::close(fd) };
    if got <= 0 {
        return 0;
    }
    parse_linux_cpu_list(&buf[..got as usize])
}

/// Parse `SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX` `RelationProcessorCore` bytes into group-0 core records.
pub fn parse_processor_core_records(bytes: &[u8], out: &mut [ProcessorCoreRecord]) -> usize {
    const RELATION_PROCESSOR_CORE: u32 = 0;
    const AT_SIZE: usize = 4;
    const AT_EFFICIENCY: usize = 9;
    const AT_GROUP_COUNT: usize = 30;
    const AT_GROUP_MASK: usize = 32;
    const GROUP_AFFINITY_SIZE: usize = 16;
    const MIN_RECORD: usize = AT_GROUP_MASK + GROUP_AFFINITY_SIZE;

    if out.is_empty() {
        return 0;
    }
    let mut offset = 0usize;
    let mut count = 0usize;
    while offset + 8 <= bytes.len() && count < out.len() {
        let record = &bytes[offset..];
        let relation = u32::from_le_bytes([record[0], record[1], record[2], record[3]]);
        let length = u32::from_le_bytes([
            record[AT_SIZE],
            record[AT_SIZE + 1],
            record[AT_SIZE + 2],
            record[AT_SIZE + 3],
        ]) as usize;
        if length < 8 || offset.saturating_add(length) > bytes.len() {
            break;
        }
        if relation == RELATION_PROCESSOR_CORE && length >= MIN_RECORD {
            let efficiency_class = record[AT_EFFICIENCY];
            let group_count =
                u16::from_le_bytes([record[AT_GROUP_COUNT], record[AT_GROUP_COUNT + 1]]) as usize;
            let entries = group_count.max(1);
            for g in 0..entries {
                let base = AT_GROUP_MASK + g * GROUP_AFFINITY_SIZE;
                if base + 10 > length {
                    break;
                }
                let group = u16::from_le_bytes([record[base + 8], record[base + 9]]);
                let mask = u64::from_le_bytes([
                    record[base],
                    record[base + 1],
                    record[base + 2],
                    record[base + 3],
                    record[base + 4],
                    record[base + 5],
                    record[base + 6],
                    record[base + 7],
                ]);
                if group == 0 && mask != 0 && !out[..count].iter().any(|r| r.mask == mask) {
                    out[count] = ProcessorCoreRecord { mask, efficiency_class };
                    count += 1;
                    break;
                }
            }
        }
        offset += length;
    }
    count
}

/// Query physical core SMT masks and `EfficiencyClass` (`RelationProcessorCore` on Windows, sysfs on Unix).
pub fn query_processor_cores(out: &mut [ProcessorCoreRecord]) -> usize {
    #[cfg(windows)]
    {
        const RELATION_PROCESSOR_CORE: u32 = 0;
        const MAX_BYTES: u32 = 1 << 20;

        if out.is_empty() {
            return 0;
        }
        let mut size = 0u32;
        crate::os::logical_processor_information(RELATION_PROCESSOR_CORE, None, &mut size);
        if size == 0 || size > MAX_BYTES {
            return 0;
        }
        let Some(block) = crate::os::heap_alloc(size as usize) else {
            return 0;
        };
        let ptr = block.value() as *mut u8;
        let len = size as usize;
        // SAFETY: `block` is a live process-heap allocation of `len` bytes owned exclusively by this call.
        let buffer = unsafe {
            core::ptr::write_bytes(ptr, 0, len);
            core::slice::from_raw_parts_mut(ptr, len)
        };
        let ok = crate::os::logical_processor_information(RELATION_PROCESSOR_CORE, Some(buffer), &mut size);
        let found = if ok {
            let written = (size as usize).min(buffer.len());
            parse_processor_core_records(&buffer[..written], out)
        } else {
            0
        };
        crate::os::heap_free(block);
        found
    }
    #[cfg(unix)]
    {
        if out.is_empty() {
            return 0;
        }
        let p_mask = read_sysfs_cpu_list(b"/sys/devices/cpu_core/cpus\0");
        let e_mask = read_sysfs_cpu_list(b"/sys/devices/cpu_atom/cpus\0");
        let hybrid = p_mask != 0 && e_mask != 0;
        let limit = logical_processor_count().min(64);
        let mut count = 0usize;
        let mut path = [0u8; 96];
        for cpu in 0..limit {
            if count >= out.len() {
                break;
            }
            let _ = format_sysfs_cpu_path(cpu, b"/topology/thread_siblings_list\0", &mut path);
            let mask = read_sysfs_cpu_list(&path);
            if mask != 0 && !out[..count].iter().any(|r| r.mask == mask) {
                let efficiency_class = if hybrid && (mask & p_mask) != 0 { 1 } else { 0 };
                out[count] = ProcessorCoreRecord { mask, efficiency_class };
                count += 1;
            }
        }
        count
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = out;
        0
    }
}

/// Format `/sys/devices/system/cpu/cpu{cpu}/cache/index3/shared_cpu_list\0` into `out`, returning its byte length.
#[cfg(unix)]
fn format_sysfs_l3_path(cpu: u32, out: &mut [u8; 96]) -> usize {
    format_sysfs_cpu_path(cpu, b"/cache/index3/shared_cpu_list\0", out)
}

/// Parse `SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX` `RelationCache` bytes into unique group-0 L3 masks.
pub fn parse_l3_cache_masks(bytes: &[u8], out: &mut [u64]) -> usize {
    const RELATION_CACHE: u32 = 2;
    const AT_SIZE: usize = 4;
    const AT_LEVEL: usize = 8;
    const AT_MASK: usize = 40;
    const AT_GROUP: usize = 48;
    const MIN_RECORD: usize = 50;

    if out.is_empty() {
        return 0;
    }
    let mut offset = 0usize;
    let mut count = 0usize;
    while offset + 8 <= bytes.len() && count < out.len() {
        let record = &bytes[offset..];
        let relation = u32::from_le_bytes([record[0], record[1], record[2], record[3]]);
        let length = u32::from_le_bytes([
            record[AT_SIZE],
            record[AT_SIZE + 1],
            record[AT_SIZE + 2],
            record[AT_SIZE + 3],
        ]) as usize;
        if length < 8 || offset.saturating_add(length) > bytes.len() {
            break;
        }
        if relation == RELATION_CACHE && length >= MIN_RECORD && record[AT_LEVEL] == 3 {
            let group = u16::from_le_bytes([record[AT_GROUP], record[AT_GROUP + 1]]);
            let mask = u64::from_le_bytes([
                record[AT_MASK],
                record[AT_MASK + 1],
                record[AT_MASK + 2],
                record[AT_MASK + 3],
                record[AT_MASK + 4],
                record[AT_MASK + 5],
                record[AT_MASK + 6],
                record[AT_MASK + 7],
            ]);
            if group == 0 && mask != 0 && !out[..count].contains(&mask) {
                out[count] = mask;
                count += 1;
            }
        }
        offset += length;
    }
    count
}

/// Query unique group-0 L3 cache bitmasks (`GetLogicalProcessorInformationEx` on Windows, sysfs `index3` on Unix).
pub fn query_l3_cache_masks(out: &mut [u64]) -> usize {
    #[cfg(windows)]
    {
        const RELATION_CACHE: u32 = 2;
        const MAX_BYTES: u32 = 1 << 20;

        if out.is_empty() {
            return 0;
        }
        let mut size = 0u32;
        crate::os::logical_processor_information(RELATION_CACHE, None, &mut size);
        if size == 0 || size > MAX_BYTES {
            return 0;
        }
        let Some(block) = crate::os::heap_alloc(size as usize) else {
            return 0;
        };
        let ptr = block.value() as *mut u8;
        let len = size as usize;
        // SAFETY: `block` is a live process-heap allocation of `len` bytes owned exclusively by this call.
        let buffer = unsafe {
            core::ptr::write_bytes(ptr, 0, len);
            core::slice::from_raw_parts_mut(ptr, len)
        };
        let ok = crate::os::logical_processor_information(RELATION_CACHE, Some(buffer), &mut size);
        let found = if ok {
            let written = (size as usize).min(buffer.len());
            parse_l3_cache_masks(&buffer[..written], out)
        } else {
            0
        };
        crate::os::heap_free(block);
        found
    }
    #[cfg(unix)]
    {
        use crate::platform::libc;

        if out.is_empty() {
            return 0;
        }
        let limit = logical_processor_count().min(64);
        let mut count = 0usize;
        let mut path = [0u8; 96];
        let mut buf = [0u8; 128];
        for cpu in 0..limit {
            if count >= out.len() {
                break;
            }
            let _ = format_sysfs_l3_path(cpu, &mut path);
            // SAFETY: `path` is NUL-terminated ASCII stack storage; `O_RDONLY | O_CLOEXEC` opens read-only.
            let fd = unsafe { libc::open(path.as_ptr().cast(), libc::O_RDONLY | libc::O_CLOEXEC) };
            if fd < 0 {
                continue;
            }
            // SAFETY: `fd` is a valid open descriptor and `buf` is live writable stack storage.
            let got = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
            // SAFETY: `fd` was opened above and is closed exactly once here.
            unsafe { libc::close(fd) };
            if got <= 0 {
                continue;
            }
            let mask = parse_linux_cpu_list(&buf[..got as usize]);
            if mask != 0 && !out[..count].contains(&mask) {
                out[count] = mask;
                count += 1;
            }
        }
        count
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = out;
        0
    }
}

/// Pin the calling thread to `mask` (`SetThreadAffinityMask` on Windows, `sched_setaffinity` on Unix).
pub fn set_current_thread_affinity(mask: u64) -> bool {
    #[cfg(windows)]
    {
        let Ok(native_mask) = usize::try_from(mask) else {
            return false;
        };
        if native_mask == 0 {
            return false;
        }
        // SAFETY: GetCurrentThread returns the valid current-thread pseudo-handle and `native_mask` is nonzero.
        unsafe { SetThreadAffinityMask(GetCurrentThread(), native_mask) != 0 }
    }
    #[cfg(unix)]
    {
        if mask == 0 {
            return false;
        }
        let mut set = [0u64; 16];
        set[0] = mask;
        // SAFETY: `pid = 0` targets the calling thread; `set` is a valid 128-byte `cpu_set_t` buffer.
        unsafe {
            crate::platform::libc::sched_setaffinity(0, core::mem::size_of_val(&set), set.as_ptr()) == 0
        }
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = mask;
        false
    }
}

/// Let thread `id` of this process run on `mask` (`SetThreadAffinityMask` by its ID); false when it has ended, also
/// when Windows gave its ID to another program's thread since.
pub fn set_thread_affinity(id: u32, mask: u64) -> bool {
    #[cfg(windows)]
    {
        let Ok(native_mask) = usize::try_from(mask) else {
            return false;
        };
        let Some(handle) = open(id, OPEN_SET_INFORMATION | OPEN_QUERY) else {
            return false;
        };
        // SAFETY: a live handle just opened with the rights both calls ask for; Windows refuses a bad mask.
        let done = native_mask != 0
            && unsafe {
                GetProcessIdOfThread(handle.raw()) == crate::os::process_id()
                    && SetThreadAffinityMask(handle.raw(), native_mask) != 0
            };
        let _ = handle.close();
        done
    }
    #[cfg(not(windows))]
    {
        let _ = (id, mask);
        false
    }
}

/// Raise the calling thread's priority to `THREAD_PRIORITY_ABOVE_NORMAL`; true when Windows accepts it.
pub fn set_current_thread_priority_above_normal() -> bool {
    current().set_priority(PRIORITY_ABOVE_NORMAL)
}

/// C's `GetCurrentThread()`: the calling thread's pseudo-handle (for set_priority and the like; never close it).
pub fn current() -> Handle {
    // SAFETY: a plain Windows call; the pseudo-handle is a constant, never NULL.
    let raw = unsafe { GetCurrentThread() };
    Handle(NonNull::new(raw).unwrap_or(NonNull::dangling()))
}

/// C's `CreateWaitableTimerExW(NULL, NULL, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION or 0, TIMER_ALL_ACCESS)`
/// (core/tick's pacing nap): an unnamed timer, None when it failed (no high-resolution timer before Windows
/// 10).
pub fn waitable_timer_create(high_resolution: bool) -> Option<Handle> {
    let flags = if high_resolution { 0x2 } else { 0 };
    // SAFETY: a plain Windows call with C's arguments.
    handle_of(unsafe { CreateWaitableTimerExW(core::ptr::null_mut(), core::ptr::null(), flags, 0x1F_0003) })
}

/// C's `YieldProcessor()`: the `pause` instruction (a spin wait's hint), nothing else.
#[inline]
pub fn yield_processor() {
    core::hint::spin_loop();
}

/// C's `SwitchToThread()`: true when Windows ran another ready thread.
pub fn switch_to_thread() -> bool {
    // SAFETY: a plain Windows call.
    unsafe { SwitchToThread() != 0 }
}

/// C's `Sleep(milliseconds)`.
pub fn sleep(milliseconds: u32) {
    // SAFETY: a plain Windows call.
    unsafe { Sleep(milliseconds) }
}

impl Handle {
    /// The handle of a HANDLE C hands over (c_api.rs, a neighbour's handle); None for NULL.
    pub fn from_raw(raw: *mut c_void) -> Option<Handle> {
        handle_of(raw)
    }

    /// The raw HANDLE (a status row's hex, a C neighbour's argument).
    pub fn raw(self) -> *mut c_void {
        self.0.as_ptr()
    }

    /// C's `WaitForSingleObject(handle, milliseconds)`: WAIT_SIGNALLED, WAIT_TIMED_OUT or Windows' other answers.
    pub fn wait(self, milliseconds: u32) -> u32 {
        // SAFETY: a plain Windows call on a handle C would pass the same way.
        unsafe { WaitForSingleObject(self.raw(), milliseconds) }
    }

    /// C's `CloseHandle(handle)`: true when Windows closed it. The handle must not be used afterwards.
    pub fn close(self) -> bool {
        // SAFETY: as wait.
        unsafe { CloseHandle(self.raw()) != 0 }
    }

    /// C's `SetThreadIdealProcessor(handle, number)` (core/cpu_home): the previous ideal processor, u32::MAX
    /// ((DWORD)-1) when it failed.
    pub fn set_ideal_processor(self, number: u32) -> u32 {
        // SAFETY: as wait.
        unsafe { SetThreadIdealProcessor(self.raw(), number) }
    }

    /// C's `SuspendThread(handle)`: the previous suspend count (u32::MAX when it failed).
    pub fn suspend(self) -> u32 {
        // SAFETY: as wait.
        unsafe { SuspendThread(self.raw()) }
    }

    /// C's `ResumeThread(handle)`: the previous suspend count (u32::MAX when it failed).
    pub fn resume(self) -> u32 {
        // SAFETY: as wait.
        unsafe { ResumeThread(self.raw()) }
    }

    /// C's `SetThreadPriority(handle, priority)`: true when Windows took it.
    pub fn set_priority(self, priority: i32) -> bool {
        // SAFETY: as wait.
        unsafe { SetThreadPriority(self.raw(), priority) != 0 }
    }

    /// C's `GetThreadTimes(handle, ..)`: the thread's (kernel, user) time in 100 ns, None when it failed.
    pub fn times(self) -> Option<(u64, u64)> {
        let (mut created, mut exited, mut kernel, mut user) = (0u64, 0u64, 0u64, 0u64);
        // SAFETY: as wait; four FILETIMEs (read as counts of 100 ns) on the stack.
        let ok = unsafe { GetThreadTimes(self.raw(), &mut created, &mut exited, &mut kernel, &mut user) };
        (ok != 0).then_some((kernel, user))
    }

    /// C's `SetWaitableTimer(handle, &due, 0, NULL, NULL, FALSE)`, `due_100ns` = C's due.QuadPart (negative:
    /// that many 100 ns from now); wait for it with `wait`. True when Windows set it.
    pub fn set_timer_relative(self, due_100ns: i64) -> bool {
        // SAFETY: as wait; the due time lives on the stack for the call.
        unsafe {
            SetWaitableTimer(self.raw(), &due_100ns, 0, core::ptr::null_mut(), core::ptr::null_mut(), 0) != 0
        }
    }

    /// C's `SetEvent(handle)`: true when Windows set it.
    pub fn set(self) -> bool {
        // SAFETY: as wait.
        unsafe { SetEvent(self.raw()) != 0 }
    }

    /// C's `ResetEvent(handle)`: true when Windows reset it.
    pub fn reset(self) -> bool {
        // SAFETY: as wait.
        unsafe { ResetEvent(self.raw()) != 0 }
    }

    /// C's `ReleaseSemaphore(handle, count, NULL)`: true when Windows released it.
    pub fn release(self, count: i32) -> bool {
        // SAFETY: as wait.
        unsafe { ReleaseSemaphore(self.raw(), count, core::ptr::null_mut()) != 0 }
    }
}

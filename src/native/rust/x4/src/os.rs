//! The few Windows calls the gate's Rust makes, declared by hand (no crate, no import library of our own: the C
//! unit's link already brings kernel32's).
use core::ffi::c_void;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub(crate) const MEM_COMMIT: u32 = 0x1000;
pub(crate) const MEM_RESERVE: u32 = 0x2000;
pub(crate) const MEM_RELEASE: u32 = 0x8000;
pub(crate) const PAGE_READWRITE: u32 = 0x04;
pub(crate) const PAGE_EXECUTE_READ: u32 = 0x20;
pub(crate) const PAGE_EXECUTE_READWRITE: u32 = 0x40;

/// C's `VirtualAlloc(address, size, kind, protect)` as every C module of the gate makes it: mem_count's
/// counting wrapper (memc_virtual_alloc; the plain call without core/gate.c), so memory_status counts it.
///
/// # Safety
/// As Windows' VirtualAlloc: the caller owns what it maps at `address`.
#[allow(non_snake_case)]
pub(crate) unsafe fn VirtualAlloc(address: *mut c_void, size: usize, kind: u32, protect: u32) -> *mut c_void {
    // SAFETY: the C wrapper is VirtualAlloc with mem_count's interlocked counters around it.
    unsafe { crate::bridge::x4c_virtual_alloc(address, size, kind, protect) }
}

/// C's `VirtualFree(address, size, kind)` through mem_count's counting wrapper (memc_virtual_free: a released
/// allocation's committed bytes subtracted), as every C module of the gate makes it.
///
/// # Safety
/// As Windows' VirtualFree: nothing of ours uses the memory afterwards.
#[allow(non_snake_case)]
pub(crate) unsafe fn VirtualFree(address: *mut c_void, size: usize, kind: u32) -> i32 {
    // SAFETY: the C wrapper is VirtualFree with mem_count's counters around it.
    unsafe { crate::bridge::x4c_virtual_free(address, size, kind) }
}

#[cfg(windows)]
unsafe extern "system" {
    #[allow(dead_code)]
    fn GetCurrentThreadId() -> u32;
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    pub(crate) fn FlushInstructionCache(process: *mut c_void, address: *const c_void, size: usize) -> i32;
    pub(crate) fn GetCurrentProcess() -> *mut c_void;
    pub(crate) fn RtlCaptureStackBackTrace(
        skip: u32,
        count: u32,
        frames: *mut *mut c_void,
        hash: *mut u32,
    ) -> u16;
    pub(crate) fn InitializeCriticalSection(section: *mut c_void);
    pub(crate) fn EnterCriticalSection(section: *mut c_void);
    pub(crate) fn LeaveCriticalSection(section: *mut c_void);
    pub(crate) fn TryEnterCriticalSection(section: *mut c_void) -> i32;
    pub(crate) fn AddVectoredExceptionHandler(first: u32, handler: *const c_void) -> *mut c_void;
    pub(crate) fn RemoveVectoredExceptionHandler(handle: *mut c_void) -> u32;
    pub(crate) fn SetUnhandledExceptionFilter(
        filter: Option<crate::guard::Handler>,
    ) -> Option<crate::guard::Handler>;
    pub(crate) fn QueryPerformanceCounter(count: *mut i64) -> i32;
    pub(crate) fn QueryPerformanceFrequency(frequency: *mut i64) -> i32;
    #[allow(dead_code)]
    fn GetLastError() -> u32;
    pub(crate) fn RaiseException(code: u32, flags: u32, count: u32, arguments: *const usize);
    pub(crate) fn RtlCaptureContext(context: *mut c_void);
    pub(crate) fn RtlLookupFunctionEntry(pc: u64, image_base: *mut u64, history: *mut c_void) -> *mut c_void;
    pub(crate) fn RtlVirtualUnwind(
        handler_type: u32,
        image_base: u64,
        pc: u64,
        function: *mut c_void,
        context: *mut c_void,
        handler_data: *mut *mut c_void,
        establisher_frame: *mut u64,
        context_pointers: *mut c_void,
    ) -> *mut c_void;
    #[allow(dead_code)]
    fn SetLastError(code: u32);
}
#[cfg(not(windows))]
pub(crate) use crate::platform::win32::{
    AddVectoredExceptionHandler, EnterCriticalSection, FlushInstructionCache, GetCurrentProcess,
    InitializeCriticalSection, LeaveCriticalSection, QueryPerformanceCounter, QueryPerformanceFrequency,
    RaiseException, RemoveVectoredExceptionHandler, RtlCaptureContext, RtlCaptureStackBackTrace,
    RtlLookupFunctionEntry, RtlVirtualUnwind, SetUnhandledExceptionFilter, TryEnterCriticalSection,
};
#[cfg(not(windows))]
use crate::platform::win32::{GetCurrentThreadId, GetLastError, GetModuleHandleW, SetLastError};

/// This thread's id (on x64 Windows: `gs:[0x48]`, `TEB.ClientId.UniqueThread`, matching `GetCurrentThreadId`).
#[inline(always)]
pub fn thread_id() -> u32 {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        let id: u32;
        // SAFETY: `gs:[0x48]` is the calling thread's `TEB.ClientId.UniqueThread` on x64 Windows.
        unsafe {
            core::arch::asm!(
                "mov {id:e}, dword ptr gs:[0x48]",
                id = out(reg) id,
                options(nostack, readonly, preserves_flags),
            )
        };
        id
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        // SAFETY: no arguments, no failure.
        unsafe { GetCurrentThreadId() }
    }
}

/// A DLL of that name is loaded (`name` UTF-16 with a terminating 0).
#[inline]
pub fn module_loaded(name: &[u16]) -> bool {
    debug_assert!(name.last() == Some(&0));
    // SAFETY: a NUL-terminated wide string that lives for the call.
    unsafe { !GetModuleHandleW(name.as_ptr()).is_null() }
}

/// The base of a loaded DLL (C's `GetModuleHandleW(name)`, ui_lazy's lua51_64.dll; `name` UTF-16 with a terminating
/// 0, refused otherwise); None when it is not loaded. Its headers are then read through the gate's guarded read.
pub fn module_handle(name: &[u16]) -> Option<crate::Address> {
    if name.last() != Some(&0) {
        return None;
    }
    // SAFETY: a NUL-terminated wide string that lives for the call.
    let handle = unsafe { GetModuleHandleW(name.as_ptr()) };
    (!handle.is_null()).then(|| crate::Address::new(handle as usize))
}

/// The function `name` a loaded DLL exports (C's `GetProcAddress(GetModuleHandleW(module), name)`; `module` UTF-16
/// with a terminating 0, refused otherwise); None when the DLL is not loaded or has no such export. X4's Lua runtime
/// (`lua::export`), kernel32's and ntdll's calls a module looks up before it arms. The answer becomes a typed
/// function by `Address::as_c_fn::<F>()`.
pub fn export(module: &[u16], name: &core::ffi::CStr) -> Option<crate::Address> {
    if module.last() != Some(&0) {
        return None;
    }
    // SAFETY: a NUL-terminated wide string that lives for the call.
    let handle = unsafe { GetModuleHandleW(module.as_ptr()) };
    if handle.is_null() {
        return None;
    }
    // SAFETY: a module handle Windows just gave and a NUL-terminated name.
    let function = unsafe { GetProcAddress(handle, name.as_ptr()) };
    (!function.is_null()).then(|| crate::Address::new(function as usize))
}

/// C's `LoadLibraryW(name)` (core/timer_resolution's winmm.dll; `name` UTF-16 with a terminating 0, refused
/// otherwise): the DLL's base, loaded if it was not; None when Windows could not load it.
pub fn load_library(name: &[u16]) -> Option<crate::Address> {
    if name.last() != Some(&0) {
        return None;
    }
    // SAFETY: a NUL-terminated wide string that lives for the call.
    let handle = unsafe { LoadLibraryW(name.as_ptr()) };
    (!handle.is_null()).then(|| crate::Address::new(handle as usize))
}

/// C's `GetProcAddress(module, name)` on a DLL's base (`load_library`'s or `module_handle`'s answer); None
/// when it has no such export.
pub fn export_of(module: crate::Address, name: &core::ffi::CStr) -> Option<crate::Address> {
    // SAFETY: a module base Windows gave (GetProcAddress checks it) and a NUL-terminated name.
    let function = unsafe { GetProcAddress(module.as_c().cast(), name.as_ptr()) };
    (!function.is_null()).then(|| crate::Address::new(function as usize))
}

/// C's `GetCurrentProcess()`: this process's pseudo-handle (for SetProcessInformation and the like; never
/// close it).
pub fn current_process() -> crate::thread::Handle {
    // SAFETY: a plain Windows call; the pseudo-handle is a constant (-1), never NULL.
    let raw = unsafe { GetCurrentProcess() };
    crate::thread::Handle::from_raw(raw).unwrap_or_else(crate::thread::current)
}

#[cfg(windows)]
unsafe extern "system" {
    fn GetTickCount() -> u32;
    fn GetTickCount64() -> u64;
    fn FlushProcessWriteBuffers();
    fn OpenProcess(access: u32, inherit: i32, id: u32) -> *mut c_void;
    fn GetActiveProcessorGroupCount() -> u16;
    fn GetProcessAffinityMask(process: *mut c_void, process_mask: *mut usize, system_mask: *mut usize)
    -> i32;
    fn GetLogicalProcessorInformationEx(relationship: u32, buffer: *mut u8, size: *mut u32) -> i32;
    fn CreateFileMappingW(
        file: *mut c_void,
        attributes: *mut c_void,
        protect: u32,
        size_high: u32,
        size_low: u32,
        name: *const u16,
    ) -> *mut c_void;
    fn MapViewOfFile(
        mapping: *mut c_void,
        access: u32,
        offset_high: u32,
        offset_low: u32,
        bytes: usize,
    ) -> *mut u8;
}
#[cfg(not(windows))]
use crate::platform::win32::{
    CreateFileMappingW, FlushProcessWriteBuffers, GetActiveProcessorGroupCount,
    GetLogicalProcessorInformationEx, GetProcessAffinityMask, GetTickCount, GetTickCount64, MapViewOfFile,
    OpenProcess,
};

/// C's `GetCurrentProcessId()`.
pub fn process_id() -> u32 {
    // SAFETY: a plain Windows call.
    unsafe { GetCurrentProcessId() }
}

/// C's `GetTickCount()`: milliseconds since Windows started, the low 32 bits (wraps after 49.7 days).
pub fn tick_count() -> u32 {
    // SAFETY: a plain Windows call.
    unsafe { GetTickCount() }
}

/// C's `GetTickCount64()`: milliseconds since Windows started.
pub fn tick_count64() -> u64 {
    // SAFETY: a plain Windows call.
    unsafe { GetTickCount64() }
}

/// C's `FlushProcessWriteBuffers()`: every processor running a thread of this process serializes its pending
/// writes before this returns (navigation mesh installs: after a temporary loop and after a far-block
/// change).
pub fn flush_process_write_buffers() {
    // SAFETY: a plain Windows call without arguments.
    unsafe { FlushProcessWriteBuffers() }
}

/// C's `OpenProcess(SYNCHRONIZE, FALSE, pid)` (core/cpu_home: is another process alive?): a handle to wait on
/// (`wait(0) == WAIT_TIMED_OUT` while it runs), None when it failed. Close it with `close`.
pub fn open_process_to_wait(pid: u32) -> Option<crate::thread::Handle> {
    // SAFETY: a plain Windows call with value arguments.
    crate::thread::Handle::from_raw(unsafe { OpenProcess(0x0010_0000, 0, pid) })
}

/// C's `GetActiveProcessorGroupCount()`: the processor groups of this PC (1 up to 64 logical processors).
pub fn active_processor_groups() -> u16 {
    // SAFETY: a plain Windows call.
    unsafe { GetActiveProcessorGroupCount() }
}

/// C's `GetProcessAffinityMask(process, &process_mask, &system_mask)`: Some((process_mask, system_mask)),
/// None when it failed.
pub fn process_affinity_mask(process: crate::thread::Handle) -> Option<(usize, usize)> {
    let (mut process_mask, mut system_mask) = (0usize, 0usize);
    // SAFETY: a process handle and two locals that live for the call.
    let ok = unsafe { GetProcessAffinityMask(process.raw(), &mut process_mask, &mut system_mask) } != 0;
    ok.then_some((process_mask, system_mask))
}

/// GetLogicalProcessorInformationEx's every relation (RelationAll).
pub const RELATION_ALL: u32 = 0xFFFF;

/// C's `GetLogicalProcessorInformationEx(relationship, buffer, &size)` (core/cpu_home's two calls): `buffer`
/// None is C's NULL (the first call: `size` answers the bytes needed); with a buffer, `size` is its length on
/// the way in (at most `buffer.len()`) and the bytes written on the way out. True when Windows filled it.
pub fn logical_processor_information(relationship: u32, buffer: Option<&mut [u8]>, size: &mut u32) -> bool {
    let at = match buffer {
        Some(buffer) => {
            *size = (*size).min(u32::try_from(buffer.len()).unwrap_or(u32::MAX));
            buffer.as_mut_ptr()
        }
        None => core::ptr::null_mut(),
    };
    // SAFETY: NULL, or a buffer of at least `size` bytes that lives for the call; `size` the caller's.
    unsafe { GetLogicalProcessorInformationEx(relationship, at, size) != 0 }
}

/// C's `CreateFileMappingW(INVALID_HANDLE_VALUE, NULL, PAGE_READWRITE, 0, bytes, name)` (core/cpu_home's list
/// shared by the processes of this session; `name` UTF-16 with a terminating 0, refused otherwise): the
/// mapping (a new one, or the one of that name made earlier: `last_error()` says ERROR_ALREADY_EXISTS), None
/// when it failed. Close it with `close` when no view is needed any more.
pub fn file_mapping_create(bytes: u32, name: &[u16]) -> Option<crate::thread::Handle> {
    if name.last() != Some(&0) {
        return None;
    }
    let invalid = core::ptr::without_provenance_mut::<c_void>(usize::MAX);
    // SAFETY: the paging file (INVALID_HANDLE_VALUE), no attributes, a NUL-terminated name for the call.
    let raw = unsafe { CreateFileMappingW(invalid, core::ptr::null_mut(), 0x04, 0, bytes, name.as_ptr()) };
    crate::thread::Handle::from_raw(raw)
}

/// C's `MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, bytes)`: the view's first byte, None when it
/// failed. The view lives until the process ends (no UnmapViewOfFile: as core/cpu_home's).
pub fn map_view(mapping: crate::thread::Handle, bytes: usize) -> Option<crate::Address> {
    // SAFETY: a mapping handle Windows gave; the view is new memory of ours.
    let view = unsafe { MapViewOfFile(mapping.raw(), 0x000F_001F, 0, 0, bytes) };
    (!view.is_null()).then(|| crate::Address::new(view as usize))
}

/// A DLL of that name is loaded (C's `GetModuleHandleA(name) != NULL`).
#[inline]
pub fn module_loaded_c(name: &core::ffi::CStr) -> bool {
    // SAFETY: a NUL-terminated string that lives for the call.
    unsafe { !GetModuleHandleA(name.as_ptr()).is_null() }
}

/// Release memory this crate allocated (or a test's VirtualAlloc'd stand-in).
#[inline]
pub fn release(address: *mut u8) -> bool {
    // SAFETY: VirtualFree checks its argument; a pointer not from VirtualAlloc fails and changes nothing.
    unsafe { VirtualFree(address.cast(), 0, MEM_RELEASE) != 0 }
}

/// QueryPerformanceCounter's count.
#[inline]
pub fn performance_counter() -> i64 {
    let mut count = 0i64;
    // SAFETY: an out-parameter on the stack.
    unsafe { QueryPerformanceCounter(&mut count) };
    count
}

/// QueryPerformanceFrequency's counts per second.
#[inline]
pub fn performance_frequency() -> i64 {
    let mut frequency = 0i64;
    // SAFETY: an out-parameter on the stack.
    unsafe { QueryPerformanceFrequency(&mut frequency) };
    frequency
}

/// GetLastError (on x64 Windows: `gs:[0x68]`, `TEB.LastErrorValue`; a hook keeps X4's value across its own work).
#[inline(always)]
pub fn last_error() -> u32 {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        let code: u32;
        // SAFETY: `gs:[0x68]` is the calling thread's `TEB.LastErrorValue` on x64 Windows.
        unsafe {
            core::arch::asm!(
                "mov {code:e}, dword ptr gs:[0x68]",
                code = out(reg) code,
                options(nostack, readonly, preserves_flags),
            )
        };
        code
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        // SAFETY: no arguments.
        unsafe { GetLastError() }
    }
}

/// SetLastError (on x64 Windows: stores `code` into `gs:[0x68]`, `TEB.LastErrorValue`).
#[inline(always)]
pub fn set_last_error(code: u32) {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        // SAFETY: `gs:[0x68]` is the calling thread's own `TEB.LastErrorValue` on x64 Windows.
        unsafe {
            core::arch::asm!(
                "mov dword ptr gs:[0x68], {code:e}",
                code = in(reg) code,
                options(nostack, preserves_flags),
            )
        };
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        // SAFETY: a value argument.
        unsafe { SetLastError(code) }
    }
}

/// Nanoseconds a count of the performance counter where that is a whole number and `clock_short` asked for it, else 0.
static NS_PER_COUNT: AtomicU64 = AtomicU64::new(0);

/// `count` in nanoseconds by the 128-bit division.
fn ns_divided(count: i64, frequency: i64) -> u64 {
    ((count as i128 * 1_000_000_000) / frequency.max(1) as i128) as u64
}

/// Whole nanoseconds a count at `frequency`, 0 when a count is no whole number of them (Windows' 10 MHz: 100).
fn ns_whole(frequency: i64) -> u64 {
    if frequency > 0 && 1_000_000_000 % frequency == 0 { (1_000_000_000 / frequency) as u64 } else { 0 }
}

/// A performance-counter reading in nanoseconds (benchmarks).
pub fn now_ns() -> u64 {
    let per_count = NS_PER_COUNT.load(Relaxed);
    if per_count != 0 {
        return (performance_counter() as u64).wrapping_mul(per_count);
    }
    ns_divided(performance_counter(), performance_frequency())
}

/// `now_ns` by one multiplication (`on`) instead of asking for the frequency and a 128-bit division each time: the same
/// value; false when this PC's counter has no whole number of nanoseconds a count (the division stays).
pub fn clock_short(on: bool) -> bool {
    let per_count = if on { ns_whole(performance_frequency()) } else { 0 };
    NS_PER_COUNT.store(per_count, Relaxed);
    per_count != 0
}

/// Whether both ways give one reading the same nanoseconds; None where there is no short way.
pub fn clock_compared() -> Option<bool> {
    let (count, frequency) = (performance_counter(), performance_frequency());
    let per_count = ns_whole(frequency);
    (per_count != 0).then(|| (count as u64).wrapping_mul(per_count) == ns_divided(count, frequency))
}

#[cfg(test)]
mod clock_tests {
    use super::{clock_compared, clock_short, now_ns, ns_divided, ns_whole};

    /// The product is the division's result wherever a count is a whole number of nanoseconds.
    #[test]
    fn the_short_clock_is_the_long_one() {
        for frequency in [1i64, 1_000, 10_000_000, 25_000_000, 1_000_000_000] {
            let per_count = ns_whole(frequency);
            assert_ne!(per_count, 0);
            for count in [0i64, 1, 7, 9_999_999, 10_000_001, 123_456_789_012_345, 9_000_000_000_000_000] {
                assert_eq!((count as u64).wrapping_mul(per_count), ns_divided(count, frequency));
            }
        }
        assert_eq!((ns_whole(3_579_545), ns_whole(0), ns_whole(-1), ns_whole(3_000_000_000)), (0, 0, 0, 0));
    }

    /// The switch changes the way, not the clock: it goes on from the reading before.
    #[test]
    fn the_switch_keeps_the_clock() {
        assert_ne!(clock_compared(), Some(false));
        let before = now_ns();
        let _ = clock_short(true);
        let short = now_ns();
        let _ = clock_short(false);
        assert!(before <= short && short <= now_ns());
    }
}

/// The return addresses of this thread's stack by RtlCaptureStackBackTrace (stops at the gate's stub pages).
#[inline]
pub fn capture_rtl(skip: u32, frames: &mut [*mut c_void]) -> usize {
    // SAFETY: frames is a live buffer of frames.len() pointers.
    unsafe {
        RtlCaptureStackBackTrace(skip, frames.len() as u32, frames.as_mut_ptr(), core::ptr::null_mut())
            as usize
    }
}

#[cfg(windows)]
unsafe extern "system" {
    fn GetModuleHandleA(name: *const core::ffi::c_char) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const core::ffi::c_char) -> *mut c_void;
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetAsyncKeyState(key: i32) -> i16;
    fn GetForegroundWindow() -> *mut c_void;
    fn GetWindowThreadProcessId(window: *mut c_void, process: *mut u32) -> u32;
    fn GetClassNameW(window: *mut c_void, name: *mut u16, room: i32) -> i32;
    fn GetCurrentProcessId() -> u32;
    fn MapVirtualKeyW(code: u32, map: u32) -> u32;
    fn VkKeyScanW(ch: u16) -> i16;
}
#[cfg(not(windows))]
use crate::platform::win32::{
    GetAsyncKeyState, GetClassNameW, GetCurrentProcessId, GetForegroundWindow, GetModuleHandleA,
    GetProcAddress, GetWindowThreadProcessId, LoadLibraryW, MapVirtualKeyW, VkKeyScanW,
};

/// The CPU's time-stamp counter (rdtsc).
#[inline(always)]
pub fn timestamp_counter() -> u64 {
    // SAFETY: rdtsc reads a counter; it has no memory effects.
    unsafe { core::arch::x86_64::_rdtsc() }
}

/// GetAsyncKeyState(key): the key's state bits.
#[inline]
pub fn async_key_state(key: i32) -> i16 {
    // SAFETY: a value argument.
    unsafe { GetAsyncKeyState(key) }
}

/// Whose window is in front (C: core/front_window.h; the numbers are gate.ui_foreground()'s second answer).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Front {
    /// This process's.
    Ours,
    /// Another X4's on this PC.
    OtherX4,
    /// Our launcher's.
    Launcher,
    /// No window is.
    Nobody,
    /// Another program's.
    Other,
}

/// Whose a window of this class is: X4's are "X4", our launcher's loading window "X4Online..." (launcher/progresswin.py;
/// every other window of ours counts as another program's).
fn front_class(name: &[u16]) -> Front {
    let is_at = |text: &[u8]| text.iter().zip(name).all(|(a, b)| u16::from(*a) == *b);
    if name.len() >= 8 && is_at(b"X4Online") {
        Front::Launcher
    } else if name.len() == 2 && is_at(b"X4") {
        Front::OtherX4
    } else {
        Front::Other
    }
}

/// Whose window is in front.
pub fn front_window() -> Front {
    let mut process = 0u32;
    let mut name = [0u16; 16];
    // SAFETY: plain Windows calls; the process id and the name are out-parameters on the stack, the name with its room.
    let length = unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return Front::Nobody;
        }
        GetWindowThreadProcessId(window, &mut process);
        if process == GetCurrentProcessId() {
            return Front::Ours;
        }
        GetClassNameW(window, name.as_mut_ptr(), name.len() as i32)
    };
    front_class(&name[..(length.max(0) as usize).min(name.len())])
}

/// MapVirtualKeyW(code, map).
#[inline]
pub fn map_virtual_key(code: u32, map: u32) -> u32 {
    // SAFETY: value arguments.
    unsafe { MapVirtualKeyW(code, map) }
}

/// VkKeyScanW(ch): the virtual key that types the UTF-16 unit on the calling thread's keyboard layout (low byte) and
/// the Shift / Ctrl / Alt it needs (high byte: 1 / 2 / 4); -1 when no key types it.
#[inline]
pub fn vk_key_scan(ch: u16) -> i16 {
    // SAFETY: a value argument.
    unsafe { VkKeyScanW(ch) }
}

const PAGE_NOACCESS: u32 = 0x01;
const PF_COMPARE_EXCHANGE128: u32 = 14;
const CP_UTF8: u32 = 65001;
const MB_ERR_INVALID_CHARS: u32 = 0x08;
const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_SHARE_READ: u32 = 0x01;
const FILE_SHARE_DELETE: u32 = 0x04;
const CREATE_ALWAYS: u32 = 2;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
const GENERIC_READ: u32 = 0x8000_0000;
const OPEN_EXISTING: u32 = 3;
const FILE_FLAG_SEQUENTIAL_SCAN: u32 = 0x0800_0000;
const MOVEFILE_REPLACE_EXISTING: u32 = 0x01;
const MOVEFILE_WRITE_THROUGH: u32 = 0x08;
const FILE_BEGIN: u32 = 0;
const ERROR_ALREADY_EXISTS: u32 = 183;
const FILE_SHARE_WRITE: u32 = 0x02;
const FILE_APPEND_DATA: u32 = 0x04;
const OPEN_ALWAYS: u32 = 4;
const GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT: u32 = 0x02;
const GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS: u32 = 0x04;
/// CTL_CODE(IOCTL_STORAGE_BASE, 0x500, METHOD_BUFFERED, FILE_ANY_ACCESS).
const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002d_1400;
/// STORAGE_PROPERTY_ID's StorageDeviceSeekPenaltyProperty.
const STORAGE_DEVICE_SEEK_PENALTY_PROPERTY: u32 = 7;
/// STORAGE_QUERY_TYPE's PropertyStandardQuery.
const PROPERTY_STANDARD_QUERY: u32 = 0;

#[cfg(windows)]
unsafe extern "system" {
    fn IsProcessorFeaturePresent(feature: u32) -> i32;
    fn GetSystemInfo(info: *mut SystemInfo);
    fn GetProcessHeap() -> *mut c_void;
    fn HeapAlloc(heap: *mut c_void, flags: u32, bytes: usize) -> *mut c_void;
    fn HeapFree(heap: *mut c_void, flags: u32, memory: *mut c_void) -> i32;
    fn HeapReAlloc(heap: *mut c_void, flags: u32, memory: *mut c_void, bytes: usize) -> *mut c_void;
    fn MultiByteToWideChar(
        page: u32,
        flags: u32,
        text: *const u8,
        length: i32,
        wide: *mut u16,
        capacity: i32,
    ) -> i32;
    fn CreateFileW(
        path: *const u16,
        access: u32,
        share: u32,
        security: *mut c_void,
        disposition: u32,
        attributes: u32,
        template: *mut c_void,
    ) -> *mut c_void;
    fn WriteFile(
        file: *mut c_void,
        data: *const u8,
        length: u32,
        done: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn ReadFile(
        file: *mut c_void,
        data: *mut u8,
        length: u32,
        done: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    fn GetFileSizeEx(file: *mut c_void, size: *mut i64) -> i32;
    fn FlushFileBuffers(file: *mut c_void) -> i32;
    fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    fn SetFilePointerEx(file: *mut c_void, at: i64, position: *mut i64, method: u32) -> i32;
    fn DeleteFileW(path: *const u16) -> i32;
    fn CreateDirectoryW(path: *const u16, security: *mut c_void) -> i32;
    fn GetFileAttributesW(path: *const u16) -> u32;
    fn GetVolumePathNameW(path: *const u16, root: *mut u16, capacity: u32) -> i32;
    fn GetDiskFreeSpaceExW(path: *const u16, caller: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    fn DeviceIoControl(
        device: *mut c_void,
        code: u32,
        input: *const c_void,
        input_size: u32,
        output: *mut c_void,
        output_size: u32,
        returned: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
}
#[cfg(not(windows))]
use crate::platform::win32::{
    CloseHandle, CreateDirectoryW, CreateFileW, DeleteFileW, DeviceIoControl, FlushFileBuffers,
    GetDiskFreeSpaceExW, GetFileAttributesW, GetFileSizeEx, GetProcessHeap, GetSystemInfo,
    GetVolumePathNameW, HeapAlloc, HeapFree, HeapReAlloc, IsProcessorFeaturePresent, MoveFileExW,
    MultiByteToWideChar, ReadFile, SetFilePointerEx, WriteFile,
};

/// Windows' SYSTEM_INFO (x64 layout, 48 bytes).
#[repr(C)]
struct SystemInfo {
    /// wProcessorArchitecture, wReserved.
    architecture: [u16; 2],
    /// dwPageSize.
    page_size: u32,
    /// lpMinimumApplicationAddress, lpMaximumApplicationAddress.
    application_range: [usize; 2],
    /// dwActiveProcessorMask.
    active_mask: usize,
    /// dwNumberOfProcessors.
    processors: u32,
    /// dwProcessorType.
    processor_type: u32,
    /// dwAllocationGranularity.
    allocation_granularity: u32,
    /// wProcessorLevel, wProcessorRevision.
    level_revision: [u16; 2],
}

/// The logical processors of this process's group (C's `GetSystemInfo(&si); si.dwNumberOfProcessors`).
pub fn processors() -> u32 {
    let mut info = SystemInfo {
        architecture: [0; 2],
        page_size: 0,
        application_range: [0; 2],
        active_mask: 0,
        processors: 0,
        processor_type: 0,
        allocation_granularity: 0,
        level_revision: [0; 2],
    };
    // SAFETY: a SYSTEM_INFO-sized buffer of ours; GetSystemInfo cannot fail.
    unsafe { GetSystemInfo(&mut info) };
    info.processors
}

/// The CPU has a 16-byte compare-exchange (C's `IsProcessorFeaturePresent(PF_COMPARE_EXCHANGE128)`).
pub fn cpu_has_cmpxchg16b() -> bool {
    // SAFETY: a value argument.
    unsafe { IsProcessorFeaturePresent(PF_COMPARE_EXCHANGE128) != 0 }
}

/// C's `HeapAlloc(GetProcessHeap(), 0, bytes)`: a block of the process heap (contents undefined), None when it
/// failed. Give it back with `heap_free`.
pub fn heap_alloc(bytes: usize) -> Option<crate::Address> {
    // SAFETY: the process heap and a size; HeapAlloc answers NULL on failure.
    let block = unsafe { HeapAlloc(GetProcessHeap(), 0, bytes) };
    (!block.is_null()).then(|| crate::Address::new(block as usize))
}

/// C's `HeapFree(GetProcessHeap(), 0, block)`: true when the heap took it back. The block must come from
/// `heap_alloc` (or C's HeapAlloc on the process heap) and must not be used afterwards.
pub fn heap_free(block: crate::Address) -> bool {
    // SAFETY: the caller's block of the process heap (HeapFree checks and fails on a foreign pointer in debug heaps).
    unsafe { HeapFree(GetProcessHeap(), 0, block.value() as *mut c_void) != 0 }
}

/// C's `HeapReAlloc(GetProcessHeap(), 0, block, bytes)`: the block grown or shrunk (perhaps moved; its contents kept
/// up to the smaller size), None when it failed (the old block is then still the caller's).
pub fn heap_realloc(block: crate::Address, bytes: usize) -> Option<crate::Address> {
    // SAFETY: the caller's block of the process heap; HeapReAlloc answers NULL on failure and leaves it as it was.
    let grown = unsafe { HeapReAlloc(GetProcessHeap(), 0, block.value() as *mut c_void, bytes) };
    (!grown.is_null()).then(|| crate::Address::new(grown as usize))
}

/// C's `VirtualAlloc(NULL, bytes, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE)`: zeroed read-write pages (a table
/// whose length is known only at run time, C-visible as `T *`), None when it failed. Give them back with `release`.
pub fn alloc(bytes: usize) -> Option<crate::Address> {
    // SAFETY: a fresh allocation; VirtualAlloc answers NULL on failure.
    let pages =
        unsafe { VirtualAlloc(core::ptr::null_mut(), bytes, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) };
    (!pages.is_null()).then(|| crate::Address::new(pages as usize))
}

/// C's `VirtualAlloc(at, bytes, MEM_RESERVE, PAGE_NOACCESS)`: an address range reserved at `at` (Windows rounds
/// it down to 64 KiB; NULL = anywhere), None when it failed. Commit parts of it with `commit`.
pub fn reserve(at: crate::Address, bytes: usize) -> Option<crate::Address> {
    // SAFETY: a reservation only; no memory becomes reachable.
    let region = unsafe { VirtualAlloc(at.value() as *mut c_void, bytes, MEM_RESERVE, PAGE_NOACCESS) };
    (!region.is_null()).then(|| crate::Address::new(region as usize))
}

/// C's `VirtualAlloc(at, bytes, MEM_COMMIT, PAGE_READWRITE)` inside a range `reserve` gave: true when the pages
/// are committed (read-write; fresh pages are zero, pages committed before keep their bytes).
pub fn commit(at: crate::Address, bytes: usize) -> bool {
    // SAFETY: a commit inside the caller's reservation; Windows refuses one outside it.
    unsafe { !VirtualAlloc(at.value() as *mut c_void, bytes, MEM_COMMIT, PAGE_READWRITE).is_null() }
}

/// C's `_snwprintf(out, out.len(), format, ...)` (the CRT's legacy wide formatter, as
/// session/periodic_save's paths are built) one piece at a time: `wide` is a `%ls`, `ansi` a `%hs`,
/// `unsigned` a `%llu`, `unit` a `%c` (of a wchar_t), `text` the format's own characters. `finish` answers
/// as the CRT: the units of the whole text when it fits, with a terminating 0 only while there is room for
/// it (exactly `out.len()` units: none); -1 when it is longer (then `out` holds its first `out.len()`
/// units, no 0).
#[derive(Debug)]
pub struct WideFormat<'a> {
    out: &'a mut [u16],
    length: usize,
}

impl<'a> WideFormat<'a> {
    /// An empty text into `out`.
    pub fn new(out: &'a mut [u16]) -> WideFormat<'a> {
        WideFormat { out, length: 0 }
    }

    /// One unit (C's `%c` of a wchar_t, or a format character).
    pub fn unit(&mut self, unit: u16) -> &mut Self {
        if let Some(slot) = self.out.get_mut(self.length) {
            *slot = unit;
        }
        self.length += 1;
        self
    }

    /// The format's own characters (ASCII).
    pub fn text(&mut self, text: &str) -> &mut Self {
        text.bytes().fold(self, |format, byte| format.unit(u16::from(byte)))
    }

    /// C's `%ls`: the units up to the first 0 (or all of them).
    pub fn wide(&mut self, text: &[u16]) -> &mut Self {
        text.iter().take_while(|&&unit| unit != 0).fold(self, |format, &unit| format.unit(unit))
    }

    /// C's `%hs` in the CRT's "C" locale: each byte up to the first 0 becomes the unit of the same value.
    pub fn ansi(&mut self, text: &[u8]) -> &mut Self {
        text.iter().take_while(|&&byte| byte != 0).fold(self, |format, &byte| format.unit(u16::from(byte)))
    }

    /// C's `%llu`.
    pub fn unsigned(&mut self, value: u64) -> &mut Self {
        let mut digits = [0u8; 20];
        let mut at = digits.len();
        let mut rest = value;
        loop {
            at -= 1;
            digits[at] = b'0' + (rest % 10) as u8;
            rest /= 10;
            if rest == 0 {
                break;
            }
        }
        digits[at..].iter().fold(self, |format, &digit| format.unit(u16::from(digit)))
    }

    /// The CRT's answer: the units written (with a 0 after them while there is room), -1 when the text is
    /// longer than `out`.
    pub fn finish(&mut self) -> i32 {
        if self.length > self.out.len() {
            return -1;
        }
        if let Some(slot) = self.out.get_mut(self.length) {
            *slot = 0;
        }
        i32::try_from(self.length).unwrap_or(-1)
    }
}

/// C's `MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text, -1, wide, capacity)` for `text` WITHOUT its 0:
/// the UTF-16 units written into `wide` including the terminating 0, None when the text is not UTF-8, holds a 0
/// byte or does not fit with its 0 (C's answer 0).
pub fn utf8_to_utf16(text: &[u8], wide: &mut [u16]) -> Option<usize> {
    if text.contains(&0) || wide.is_empty() {
        return None;
    }
    if text.is_empty() {
        wide[0] = 0;
        return Some(1);
    }
    let length = i32::try_from(text.len()).ok()?;
    // room for one unit is too little for any text with its 0 (and a capacity of 0 would ask Windows the size)
    let capacity = i32::try_from(wide.len() - 1).unwrap_or(i32::MAX);
    if capacity == 0 {
        return None;
    }
    // SAFETY: `length` bytes of text and room for `capacity` units, both live for the call.
    let n = unsafe {
        MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text.as_ptr(), length, wide.as_mut_ptr(), capacity)
    };
    let n = usize::try_from(n).ok().filter(|&n| n > 0 && n < wide.len())?;
    wide[n] = 0;
    Some(n + 1)
}

/// A file opened by `File::create`, `create_private` or `open_read`; closed when dropped (C's CloseHandle).
pub struct File(*mut c_void);

impl File {
    /// C's `CreateFileW(path, GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_DELETE, NULL, CREATE_ALWAYS,
    /// FILE_ATTRIBUTE_NORMAL, NULL)`: the file made new or emptied; None when it failed or `path` (UTF-16) has no
    /// terminating 0.
    pub fn create(path: &[u16]) -> Option<File> {
        File::open_with(
            path,
            GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_DELETE,
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
        )
    }

    /// C's `CreateFileW(path, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL)`: the file made
    /// new or emptied and shared with nobody while open; None when it failed or `path` has no terminating 0.
    pub fn create_private(path: &[u16]) -> Option<File> {
        File::open_with(path, GENERIC_WRITE, 0, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL)
    }

    /// C's `CreateFileW(path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL
    /// [| FILE_FLAG_SEQUENTIAL_SCAN when sequential], NULL)`: None when it failed or `path` has no terminating 0.
    pub fn open_read(path: &[u16], sequential: bool) -> Option<File> {
        let scan = if sequential { FILE_FLAG_SEQUENTIAL_SCAN } else { 0 };
        File::open_with(path, GENERIC_READ, FILE_SHARE_READ, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL | scan)
    }

    /// C's `CreateFileW(path, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL,
    /// OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL)`: a read that lets another process replace or delete the file
    /// meanwhile (the launcher's early-start file); None when it failed or `path` has no terminating 0.
    pub fn open_read_shared(path: &[u16]) -> Option<File> {
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
        File::open_with(path, GENERIC_READ, share, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL)
    }

    /// C's `CreateFileW(path, FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL,
    /// OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL)` (crash_note's note file, opened per line): writes go to the end;
    /// None when it failed or `path` has no terminating 0. No heap is used.
    pub fn open_append(path: &[u16]) -> Option<File> {
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
        File::open_with(path, FILE_APPEND_DATA, share, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL)
    }

    /// CreateFileW with the given access, share mode, disposition and attributes (no security, no template).
    fn open_with(path: &[u16], access: u32, share: u32, disposition: u32, attributes: u32) -> Option<File> {
        if !path.contains(&0) {
            return None;
        }
        // SAFETY: a NUL-terminated wide path that lives for the call.
        let file = unsafe {
            CreateFileW(
                path.as_ptr(),
                access,
                share,
                core::ptr::null_mut(),
                disposition,
                attributes,
                core::ptr::null_mut(),
            )
        };
        // INVALID_HANDLE_VALUE is -1
        (file as isize != -1 && !file.is_null()).then_some(File(file))
    }

    /// C's `WriteFile(file, data, length, &done, NULL) && done == length`: every byte written (false for more than
    /// 4 GiB - 1 at once, which C's DWORD cannot say).
    pub fn write(&mut self, data: &[u8]) -> bool {
        let Ok(length) = u32::try_from(data.len()) else {
            return false;
        };
        let mut done = 0u32;
        // SAFETY: an open handle and a live buffer of `length` bytes.
        let ok = unsafe { WriteFile(self.0, data.as_ptr(), length, &mut done, core::ptr::null_mut()) };
        ok != 0 && done == length
    }

    /// C's `WriteFile(file, data, length, &put, NULL)`: Some(put), the bytes written (possibly fewer than asked),
    /// None when WriteFile failed. More than 4 GiB - 1 bytes: only the first 4 GiB - 1 are offered.
    pub fn write_some(&mut self, data: &[u8]) -> Option<u32> {
        let length = u32::try_from(data.len()).unwrap_or(u32::MAX);
        let mut put = 0u32;
        // SAFETY: an open handle and a live buffer of at least `length` bytes.
        let ok = unsafe { WriteFile(self.0, data.as_ptr(), length, &mut put, core::ptr::null_mut()) };
        (ok != 0).then_some(put)
    }

    /// C's `ReadFile(file, buffer, length, &got, NULL)`: Some(got), the bytes read into `buffer` (0 at the end of
    /// the file), None when ReadFile failed. A buffer over 4 GiB - 1 bytes: only the first 4 GiB - 1 are offered.
    pub fn read_some(&mut self, buffer: &mut [u8]) -> Option<u32> {
        let length = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
        let mut got = 0u32;
        // SAFETY: an open handle and a live, writable buffer of at least `length` bytes.
        let ok = unsafe { ReadFile(self.0, buffer.as_mut_ptr(), length, &mut got, core::ptr::null_mut()) };
        (ok != 0).then_some(got)
    }

    /// C's `GetFileSizeEx(file, &size)`: Some(size.QuadPart), None when the call failed.
    pub fn size(&self) -> Option<i64> {
        let mut size = 0i64;
        // SAFETY: an open handle and an out-parameter on the stack (LARGE_INTEGER = i64).
        let ok = unsafe { GetFileSizeEx(self.0, &mut size) };
        (ok != 0).then_some(size)
    }

    /// C's `FlushFileBuffers(file)`: true when the file's buffers reached the disk.
    pub fn flush(&mut self) -> bool {
        // SAFETY: an open handle.
        unsafe { FlushFileBuffers(self.0) != 0 }
    }

    /// C's `SetFilePointerEx(file, at, NULL, FILE_BEGIN)`: true when the next read or write starts at byte `at`.
    pub fn seek(&mut self, at: i64) -> bool {
        // SAFETY: an open handle; no out-parameter (NULL).
        unsafe { SetFilePointerEx(self.0, at, core::ptr::null_mut(), FILE_BEGIN) != 0 }
    }
}

/// C's `DeleteFileW(path)`: true when the file was deleted; false when it failed or `path` has no terminating 0.
pub fn delete_file(path: &[u16]) -> bool {
    if !path.contains(&0) {
        return false;
    }
    // SAFETY: a NUL-terminated wide path that lives for the call.
    unsafe { DeleteFileW(path.as_ptr()) != 0 }
}

/// C's `CreateDirectoryW(path, NULL) || GetLastError() == ERROR_ALREADY_EXISTS`: true when the folder was made or
/// was there already; false when it failed otherwise or `path` has no terminating 0.
pub fn create_directory(path: &[u16]) -> bool {
    if !path.contains(&0) {
        return false;
    }
    // SAFETY: a NUL-terminated wide path that lives for the call; no security attributes.
    let made = unsafe { CreateDirectoryW(path.as_ptr(), core::ptr::null_mut()) != 0 };
    made || last_error() == ERROR_ALREADY_EXISTS
}

/// C's `GetFileAttributesW(path)`: Some(the attributes) when the file or folder exists, None for
/// INVALID_FILE_ATTRIBUTES or a `path` without its terminating 0 (C's `!= INVALID_FILE_ATTRIBUTES` test).
pub fn file_attributes(path: &[u16]) -> Option<u32> {
    if !path.contains(&0) {
        return None;
    }
    // SAFETY: a NUL-terminated wide path that lives for the call.
    let attributes = unsafe { GetFileAttributesW(path.as_ptr()) };
    (attributes != u32::MAX).then_some(attributes)
}

/// C's `GetVolumePathNameW(path, root, capacity)` into `root` (capacity = root.len()): true when Windows wrote the
/// root of the volume that holds `path` (with its terminating 0, as `C:\`); false when it failed or `path` has no
/// terminating 0.
pub fn volume_path(path: &[u16], root: &mut [u16]) -> bool {
    if !path.contains(&0) {
        return false;
    }
    let capacity = u32::try_from(root.len()).unwrap_or(u32::MAX);
    // SAFETY: a NUL-terminated wide path that lives for the call; Windows writes at most `capacity` units of root.
    unsafe { GetVolumePathNameW(path.as_ptr(), root.as_mut_ptr(), capacity) != 0 }
}

/// C's `GetDiskFreeSpaceExW(path, &avail, NULL, NULL)`: Some(the bytes free for the calling user on the volume of
/// `path`), None when it failed or `path` has no terminating 0.
pub fn disk_free_for_caller(path: &[u16]) -> Option<u64> {
    if !path.contains(&0) {
        return None;
    }
    let mut avail = 0u64;
    let null = core::ptr::null_mut();
    // SAFETY: a NUL-terminated wide path that lives for the call; one out value, the two others NULL as in C.
    (unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut avail, null, null) } != 0).then_some(avail)
}

/// STORAGE_PROPERTY_QUERY (12 bytes: PropertyId, QueryType, AdditionalParameters[1], the padding zeroed).
#[repr(C)]
struct StoragePropertyQuery {
    property: u32,
    query: u32,
    additional: [u8; 4],
}

/// DEVICE_SEEK_PENALTY_DESCRIPTOR (12 bytes: Version, Size, IncursSeekPenalty BOOLEAN, padding).
#[repr(C)]
struct SeekPenaltyDescriptor {
    version: u32,
    size: u32,
    incurs: [u8; 4],
}

/// The seek-penalty query periodic_save makes of a drive (`device` as `\\.\C:` with its terminating 0), in C's
/// order: `CreateFileW(device, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, OPEN_EXISTING, 0, NULL)` (INVALID: None);
/// `DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, {StorageDeviceSeekPenaltyProperty, PropertyStandardQuery}, 12,
/// &descriptor, 12, &got, NULL)` with both zeroed first; `CloseHandle(h)`; Some(IncursSeekPenalty != 0) when the
/// call worked and `got >= 12`, else None. C's `ok && got >= sizeof(d) && !d.IncursSeekPenalty` is
/// `drive_seek_penalty(device) == Some(false)`.
pub fn drive_seek_penalty(device: &[u16]) -> Option<bool> {
    if !device.contains(&0) {
        return None;
    }
    let null = core::ptr::null_mut();
    // SAFETY: a NUL-terminated wide path that lives for the call; access 0 (a query handle), no template.
    let handle = unsafe {
        CreateFileW(device.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, null, OPEN_EXISTING, 0, null)
    };
    if handle as isize == -1 {
        return None;
    }
    let query = StoragePropertyQuery {
        property: STORAGE_DEVICE_SEEK_PENALTY_PROPERTY,
        query: PROPERTY_STANDARD_QUERY,
        additional: [0; 4],
    };
    let mut descriptor = SeekPenaltyDescriptor { version: 0, size: 0, incurs: [0; 4] };
    let mut got = 0u32;
    let size = size_of::<SeekPenaltyDescriptor>() as u32;
    // SAFETY: an open handle; the query and the descriptor live on this frame for their sizes; no overlapped I/O.
    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&raw const query).cast(),
            size_of::<StoragePropertyQuery>() as u32,
            (&raw mut descriptor).cast(),
            size,
            &mut got,
            null,
        ) != 0
    };
    // SAFETY: the handle CreateFileW gave; closed once (C ignores the answer).
    unsafe { CloseHandle(handle) };
    (ok && got >= size).then_some(descriptor.incurs[0] != 0)
}

/// C's `MoveFileExW(from, to, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)`: true when `from` replaced
/// `to`; false when it failed or a path (UTF-16) has no terminating 0. Close the file at `from` first.
pub fn move_file_replacing(from: &[u16], to: &[u16]) -> bool {
    if !from.contains(&0) || !to.contains(&0) {
        return false;
    }
    // SAFETY: two NUL-terminated wide paths that live for the call.
    unsafe {
        MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) != 0
    }
}

impl Drop for File {
    /// CloseHandle
    fn drop(&mut self) {
        // SAFETY: the handle CreateFileW gave; closed once.
        unsafe { CloseHandle(self.0) };
    }
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct MemoryBasicInformation {
    pub(crate) base: usize,
    pub(crate) allocation_base: usize,
    allocation_protect: u32,
    partition: u16,
    pub(crate) region: usize,
    pub(crate) state: u32,
    pub(crate) protect: u32,
    pub(crate) kind: u32,
}

#[cfg(windows)]
unsafe extern "system" {
    fn VirtualQuery(address: *const c_void, info: *mut MemoryBasicInformation, length: usize) -> usize;
}
#[cfg(not(windows))]
use crate::platform::win32::VirtualQuery;

/// Keep the byte count as well as the region. The code writer requires a full record, the page checks
/// and the audit only require a nonzero answer.
pub(crate) fn query_region(at: usize) -> Option<(usize, MemoryBasicInformation)> {
    let mut info = MemoryBasicInformation::default();
    // SAFETY: Windows inspects the address and writes up to the supplied size into our local record.
    let got = unsafe { VirtualQuery(at as *const c_void, &mut info, size_of::<MemoryBasicInformation>()) };
    (got != 0).then_some((got, info))
}

/// The committed bytes from `at` to the end of its allocation, whatever each page's protection (VirtualQuery region
/// by region while the allocation base stays the same and the pages are committed): a region of ours whose first
/// page became code (texture_find's) still counts its data pages.
pub fn allocation_bytes(at: crate::Address) -> usize {
    let mut info = MemoryBasicInformation {
        base: 0,
        allocation_base: 0,
        allocation_protect: 0,
        partition: 0,
        region: 0,
        state: 0,
        protect: 0,
        kind: 0,
    };
    let (mut total, mut next, mut allocation) = (0usize, at.value(), None);
    loop {
        // SAFETY: a query of an address; Windows writes the record on the stack.
        let n =
            unsafe { VirtualQuery(next as *const c_void, &mut info, size_of::<MemoryBasicInformation>()) };
        if n == 0
            || info.state != MEM_COMMIT
            || *allocation.get_or_insert(info.allocation_base) != info.allocation_base
        {
            return total;
        }
        let end = info.base + info.region;
        total += end.saturating_sub(next);
        next = end;
    }
}

/// How many times `committed_bytes` asked Windows (a test's proof that a hot path asks it nothing: VirtualQuery's
/// cost grows with the region's pages, so one call per census row stalled a joiner's first census for minutes).
static COMMITTED_QUERIES: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);

/// The count of `committed_bytes` calls so far.
pub fn committed_queries() -> u64 {
    COMMITTED_QUERIES.load(core::sync::atomic::Ordering::Relaxed)
}

/// The committed bytes from `at` on (VirtualQuery's RegionSize when the region at `at` is committed; 0 otherwise).
pub fn committed_bytes(at: crate::Address) -> usize {
    COMMITTED_QUERIES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    let mut info = MemoryBasicInformation {
        base: 0,
        allocation_base: 0,
        allocation_protect: 0,
        partition: 0,
        region: 0,
        state: 0,
        protect: 0,
        kind: 0,
    };
    // SAFETY: a query of an address; Windows writes the record on the stack.
    let n =
        unsafe { VirtualQuery(at.value() as *const c_void, &mut info, size_of::<MemoryBasicInformation>()) };
    if n == 0 || info.state != MEM_COMMIT {
        return 0;
    }
    (info.base + info.region).saturating_sub(at.value())
}

/// What Windows says of the page at `at`: "used", "reserved", "free", or "none" where it says nothing. For a crash's
/// address: memory that was given back is "reserved" or "free".
pub fn memory_state(at: crate::Address) -> &'static str {
    match query_region(at.value()).map(|(_, info)| info.state) {
        Some(MEM_COMMIT) => "used",
        Some(MEM_RESERVE) => "reserved",
        Some(_) => "free",
        None => "none",
    }
}

/// The process's memory (PROCESS_MEMORY_COUNTERS: step_watch's figures).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct ProcessMemory {
    /// WorkingSetSize
    pub working_set: u64,
    /// PeakWorkingSetSize
    pub peak_working_set: u64,
    /// PagefileUsage (the commit charge)
    pub pagefile: u64,
    /// PageFaultCount
    pub faults: u32,
}

/// The machine's memory (MEMORYSTATUSEX's ullAvailPhys and dwMemoryLoad).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct MemoryStatus {
    /// ullAvailPhys
    pub available_physical: u64,
    /// dwMemoryLoad (percent)
    pub load: u32,
}

/// The process's I/O (IO_COUNTERS, its layout).
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct IoCounters {
    /// ReadOperationCount
    pub reads: u64,
    /// WriteOperationCount
    pub writes: u64,
    /// OtherOperationCount
    pub others: u64,
    /// ReadTransferCount
    pub read_bytes: u64,
    /// WriteTransferCount
    pub write_bytes: u64,
    /// OtherTransferCount
    pub other_bytes: u64,
}

/// A UTC time (SYSTEMTIME without the weekday).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct UtcTime {
    /// wYear
    pub year: u16,
    /// wMonth
    pub month: u16,
    /// wDay
    pub day: u16,
    /// wHour
    pub hour: u16,
    /// wMinute
    pub minute: u16,
    /// wSecond
    pub second: u16,
    /// wMilliseconds
    pub milliseconds: u16,
}

#[cfg(windows)]
unsafe extern "system" {
    fn K32GetProcessMemoryInfo(process: *mut c_void, counters: *mut u8, size: u32) -> i32;
    fn GlobalMemoryStatusEx(status: *mut u8) -> i32;
    fn GetProcessIoCounters(process: *mut c_void, counters: *mut IoCounters) -> i32;
    fn GetProcessTimes(
        process: *mut c_void,
        created: *mut u64,
        exited: *mut u64,
        kernel: *mut u64,
        user: *mut u64,
    ) -> i32;
    fn GetSystemTimeAsFileTime(time: *mut u64);
    fn FileTimeToSystemTime(time: *const u64, system: *mut [u16; 8]) -> i32;
    fn K32EnumProcessModules(process: *mut c_void, modules: *mut usize, bytes: u32, needed: *mut u32) -> i32;
    fn K32GetModuleBaseNameA(process: *mut c_void, module: usize, name: *mut u8, size: u32) -> u32;
    fn GetModuleHandleExW(flags: u32, name: *const u16, module: *mut usize) -> i32;
    fn GetModuleFileNameW(module: usize, name: *mut u16, size: u32) -> u32;
    fn GetExitCodeProcess(process: *mut c_void, code: *mut u32) -> i32;
}
#[cfg(not(windows))]
use crate::platform::win32::{
    FileTimeToSystemTime, GetExitCodeProcess, GetModuleFileNameW, GetModuleHandleExW, GetProcessIoCounters,
    GetProcessTimes, GetSystemTimeAsFileTime, GlobalMemoryStatusEx, K32EnumProcessModules,
    K32GetModuleBaseNameA, K32GetProcessMemoryInfo,
};

/// A little-endian u64 of a Windows record.
fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap_or([0; 8]))
}

/// A little-endian u32 of a Windows record.
fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap_or([0; 4]))
}

/// C's `K32GetProcessMemoryInfo(GetCurrentProcess(), &m, sizeof(m))` with `m.cb = sizeof(m)`: None when it failed.
pub fn process_memory() -> Option<ProcessMemory> {
    let mut m = [0u8; 72]; // PROCESS_MEMORY_COUNTERS
    m[..4].copy_from_slice(&72u32.to_le_bytes());
    // SAFETY: a 72-byte record on the stack with its size set.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), m.as_mut_ptr(), 72) };
    (ok != 0).then(|| ProcessMemory {
        faults: u32_at(&m, 4),
        peak_working_set: u64_at(&m, 8),
        working_set: u64_at(&m, 16),
        pagefile: u64_at(&m, 56),
    })
}

/// The process's memory with its private bytes (PROCESS_MEMORY_COUNTERS_EX).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct ProcessMemoryEx {
    /// WorkingSetSize
    pub working_set: u64,
    /// PeakWorkingSetSize
    pub peak_working_set: u64,
    /// PrivateUsage
    pub private_usage: u64,
}

/// C's `K32GetProcessMemoryInfo(GetCurrentProcess(), (PROCESS_MEMORY_COUNTERS *)&m, sizeof(m))` with a
/// PROCESS_MEMORY_COUNTERS_EX `m` and `m.cb = 80` (mem_count's memory_status; C reaches the same kernel32 function
/// through GetProcAddress, a direct import is the same call): None when it failed.
pub fn process_memory_ex() -> Option<ProcessMemoryEx> {
    let mut m = [0u8; 80]; // PROCESS_MEMORY_COUNTERS_EX
    m[..4].copy_from_slice(&80u32.to_le_bytes());
    // SAFETY: an 80-byte record on the stack with its size set.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), m.as_mut_ptr(), 80) };
    (ok != 0).then(|| ProcessMemoryEx {
        working_set: u64_at(&m, 16),
        peak_working_set: u64_at(&m, 8),
        private_usage: u64_at(&m, 72),
    })
}

/// C's `GlobalMemoryStatusEx(&s)` with `s.dwLength = sizeof(s)`: None when it failed.
pub fn memory_status() -> Option<MemoryStatus> {
    let mut s = [0u8; 64]; // MEMORYSTATUSEX
    s[..4].copy_from_slice(&64u32.to_le_bytes());
    // SAFETY: a 64-byte record on the stack with its length set.
    let ok = unsafe { GlobalMemoryStatusEx(s.as_mut_ptr()) };
    (ok != 0).then(|| MemoryStatus { load: u32_at(&s, 4), available_physical: u64_at(&s, 16) })
}

/// C's `GetProcessIoCounters(GetCurrentProcess(), &io)`: None when it failed.
pub fn io_counters() -> Option<IoCounters> {
    let mut io = IoCounters::default();
    // SAFETY: IoCounters is IO_COUNTERS' layout (six ULONGLONGs), on the stack.
    let ok = unsafe { GetProcessIoCounters(GetCurrentProcess(), &mut io) };
    (ok != 0).then_some(io)
}

/// C's `GetProcessTimes(GetCurrentProcess(), ..)`: (kernel, user) in 100 ns, None when it failed.
pub fn process_times() -> Option<(u64, u64)> {
    let (mut created, mut exited, mut kernel, mut user) = (0u64, 0u64, 0u64, 0u64);
    // SAFETY: four FILETIMEs (8 bytes each, read as counts of 100 ns) on the stack.
    let ok =
        unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) };
    (ok != 0).then_some((kernel, user))
}

/// C's `GetSystemTimeAsFileTime(&f); FileTimeToSystemTime(&f, &s)`: now in UTC, None when the conversion failed.
pub fn utc_now() -> Option<UtcTime> {
    let mut file_time = 0u64;
    let mut s = [0u16; 8];
    // SAFETY: a FILETIME and a SYSTEMTIME on the stack.
    let ok = unsafe {
        GetSystemTimeAsFileTime(&mut file_time);
        FileTimeToSystemTime(&file_time, &mut s)
    };
    (ok != 0).then_some(UtcTime {
        year: s[0],
        month: s[1],
        day: s[3],
        hour: s[4],
        minute: s[5],
        second: s[6],
        milliseconds: s[7],
    })
}

/// C's `K32EnumProcessModules(GetCurrentProcess(), handles, sizeof(handles), &bytes)`: the modules' bases in
/// `out` (as many as fit) and how many the process has; None when it failed.
pub fn process_modules(out: &mut [crate::Address]) -> Option<usize> {
    let bytes = u32::try_from(out.len() * size_of::<usize>()).unwrap_or(!7);
    let mut needed = 0u32;
    // SAFETY: Address is a transparent usize (an HMODULE); Windows writes at most `bytes`.
    let ok =
        unsafe { K32EnumProcessModules(GetCurrentProcess(), out.as_mut_ptr().cast(), bytes, &mut needed) };
    (ok != 0).then_some(needed as usize / size_of::<usize>())
}

/// C's `K32GetModuleBaseNameA(GetCurrentProcess(), module, name, sizeof(name))`: the name's length in `out`
/// (0-terminated, cut to fit), 0 when it failed.
pub fn module_base_name(module: crate::Address, out: &mut [u8]) -> usize {
    let size = u32::try_from(out.len()).unwrap_or(u32::MAX);
    // SAFETY: a buffer of `size` bytes; Windows writes within it.
    unsafe { K32GetModuleBaseNameA(GetCurrentProcess(), module.value(), out.as_mut_ptr(), size) as usize }
}

/// C's `GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
/// (LPCWSTR)at, &module)`: the base of the module holding `at`, None when it failed or gave NULL.
pub fn module_of(at: crate::Address) -> Option<crate::Address> {
    let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    let mut module = 0usize;
    // SAFETY: with FROM_ADDRESS the "name" is only an address Windows looks up; it writes one HMODULE.
    let ok = unsafe { GetModuleHandleExW(flags, at.value() as *const u16, &mut module) };
    (ok != 0 && module != 0).then(|| crate::Address::new(module))
}

/// C's `GetModuleFileNameW(module, name, capacity)` into `out` (Windows cuts the path to fit and 0-terminates
/// it): the length Windows answers, 0 when it failed.
pub fn module_file_name(module: crate::Address, out: &mut [u16]) -> usize {
    let size = u32::try_from(out.len()).unwrap_or(u32::MAX);
    // SAFETY: a buffer of `size` UTF-16 units; Windows writes within it.
    unsafe { GetModuleFileNameW(module.value(), out.as_mut_ptr(), size) as usize }
}

/// C's `GetExitCodeProcess(GetCurrentProcess(), &code)`: Some(code) (STILL_ACTIVE, 259, while the process runs),
/// None when it failed (C's code then stays as it was).
pub fn exit_code() -> Option<u32> {
    let mut code = 0u32;
    // SAFETY: the pseudo handle of this process and one DWORD of ours.
    let ok = unsafe { GetExitCodeProcess(GetCurrentProcess(), &mut code) };
    (ok != 0).then_some(code)
}

/// C's call of NtQuerySystemInformation (resolved by `export` from ntdll.dll) as step_watch makes it:
/// `function(class, buffer, sizeof buffer, &need)`: (the NTSTATUS, the bytes it wanted). (-1, 0) when `function`
/// is not a function.
pub fn nt_query_system(function: crate::Address, class: u32, buffer: &mut [u8]) -> (i32, u32) {
    type Query = extern "C" fn(u32, *mut u8, u32, *mut u32) -> i32;
    let Some(query) = function.as_c_fn::<Query>() else {
        return (-1, 0);
    };
    let mut need = 0u32;
    let length = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
    (query(class, buffer.as_mut_ptr(), length, &mut need), need)
}

/// C's call of NtQueryInformationThread (resolved by `export`): `function(thread, class, buffer, sizeof buffer,
/// &got)`: (the NTSTATUS, the bytes written). (-1, 0) when `function` is not a function.
pub fn nt_query_thread(
    function: crate::Address,
    thread: crate::thread::Handle,
    class: u32,
    buffer: &mut [u8],
) -> (i32, u32) {
    type Query = extern "C" fn(*mut c_void, u32, *mut u8, u32, *mut u32) -> i32;
    let Some(query) = function.as_c_fn::<Query>() else {
        return (-1, 0);
    };
    let mut got = 0u32;
    let length = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
    (query(thread.raw(), class, buffer.as_mut_ptr(), length, &mut got), got)
}

/// The UNICODE_STRING at the start of `buffer` (an NT query's answer: Length at 0, Buffer at 8) when its text lies
/// inside `buffer` (step_watch's thread name check): its UTF-16 units copied into `out` (as many as fit); None
/// otherwise.
pub fn unicode_string_in(buffer: &[u8], out: &mut [u16]) -> Option<usize> {
    if buffer.len() < 16 {
        return None;
    }
    let bytes = u16::from_le_bytes([buffer[0], buffer[1]]) as usize;
    let text = u64_at(buffer, 8) as usize;
    let start = buffer.as_ptr() as usize;
    if text == 0 || text < start || text + bytes > start + buffer.len() {
        return None;
    }
    let at = text - start;
    let n = (bytes / 2).min(out.len());
    for (i, unit) in out.iter_mut().take(n).enumerate() {
        *unit = u16::from_le_bytes([buffer[at + 2 * i], buffer[at + 2 * i + 1]]);
    }
    Some(n)
}

const _: () =
    assert!(core::mem::size_of::<SystemInfo>() == 48 && core::mem::offset_of!(SystemInfo, processors) == 32);

#[cfg(all(test, windows, target_arch = "x86_64"))]
mod teb_tests {
    use super::*;

    /// Verify direct TEB reads/writes match kernel32 `GetCurrentThreadId`, `GetLastError`, and `SetLastError`.
    #[test]
    fn teb_thread_id_and_last_error_match_win32() {
        // SAFETY: plain Win32 query on the current thread.
        assert_eq!(thread_id(), unsafe { GetCurrentThreadId() });
        let saved = last_error();
        set_last_error(0x1357_2468);
        // SAFETY: plain Win32 query on the current thread.
        assert_eq!(unsafe { GetLastError() }, 0x1357_2468);
        assert_eq!(last_error(), 0x1357_2468);
        // SAFETY: plain Win32 setter on the current thread.
        unsafe { SetLastError(0x0000_0057) };
        assert_eq!(last_error(), 0x0000_0057);
        set_last_error(saved);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::{Front, front_class};

    #[test]
    fn whose_a_window_of_a_class_is() {
        let of = |name: &str| front_class(&name.encode_utf16().collect::<Vec<u16>>());
        assert_eq!(of("X4"), Front::OtherX4);
        assert_eq!(of("X4OnlineProgres"), Front::Launcher);
        for name in ["X4On", "X", "#32769", ""] {
            assert_eq!(of(name), Front::Other);
        }
    }
}

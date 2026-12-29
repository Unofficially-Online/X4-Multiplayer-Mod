//! Other threads of the process by their X4 name, and a look at one while it is suspended: the C modules'
//! Toolhelp32 walk (mass_traffic's mt_find_slot, gravidar's gravidar_find_slot) and mt_sample's
//! suspend / GetThreadContext / resume, call for call.
use core::ffi::c_void;

use super::Handle;
use super::context::Context;
use super::halt::HaltLock;
use crate::Address;

/// CreateToolhelp32Snapshot's kind: every thread of the system (TH32CS_SNAPTHREAD).
const SNAP_THREAD: u32 = 0x4;
/// OpenThread's right to read a thread's information (THREAD_QUERY_INFORMATION).
const QUERY_INFORMATION: u32 = 0x40;
/// OpenThread's rights of a sample: suspend and resume, its context, its information.
const SAMPLE_RIGHTS: u32 = 0x2 | 0x8 | QUERY_INFORMATION;
/// NtQueryInformationThread's class ThreadBasicInformation.
const BASIC_INFORMATION: i32 = 0;
/// THREAD_BASIC_INFORMATION's TebBaseAddress.
const BASIC_TEB: usize = 8;
/// The TEB's ThreadLocalStoragePointer (the thread's static TLS block list).
const TEB_TLS_POINTER: usize = 0x58;

/// THREADENTRY32, as Thread32First / Thread32Next fill it.
#[repr(C)]
#[derive(Default)]
struct ThreadEntry {
    size: u32,
    usage: u32,
    thread: u32,
    process: u32,
    base_priority: i32,
    delta_priority: i32,
    flags: u32,
}

/// GetThreadDescription (kernel32, looked up by name as C does).
type DescribeFn = unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> i32;
/// NtQueryInformationThread (ntdll, looked up by name as C does).
type QueryFn = unsafe extern "system" fn(*mut c_void, i32, *mut c_void, u32, *mut u32) -> i32;

#[cfg(windows)]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const core::ffi::c_char) -> *mut c_void;
    fn CreateToolhelp32Snapshot(flags: u32, process: u32) -> *mut c_void;
    fn Thread32First(snapshot: *mut c_void, entry: *mut ThreadEntry) -> i32;
    fn Thread32Next(snapshot: *mut c_void, entry: *mut ThreadEntry) -> i32;
    fn GetCurrentProcessId() -> u32;
    fn OpenThread(access: u32, inherit: i32, id: u32) -> *mut c_void;
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
    fn SwitchToThread() -> i32;
}
#[cfg(not(windows))]
use crate::platform::win32::{
    CreateToolhelp32Snapshot, GetCurrentProcessId, GetModuleHandleW, GetProcAddress, LocalFree, OpenThread,
    SwitchToThread, Thread32First, Thread32Next,
};

/// The answer of `tls_slot_by_name`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// The named thread's TLS slot 0, only when exactly one thread had the name and a slot (C's return value).
    pub slot: Option<Address>,
    /// The id of the LAST thread that matched (C's `*id`, written at every match); 0 when none matched, where C
    /// leaves `*id` as it was.
    pub id: u32,
}

/// An export of a loaded system DLL (`module` UTF-16 with its 0), as C's
/// `GetProcAddress(GetModuleHandleW(module), name)`; null when either is missing.
fn export(module: &[u16], name: &core::ffi::CStr) -> *mut c_void {
    // SAFETY: NUL-terminated names that live for the calls; GetProcAddress fails on a null module.
    unsafe { GetProcAddress(GetModuleHandleW(module.as_ptr()), name.as_ptr()) }
}

/// An ASCII name (with its 0) as UTF-16, C's `L"..."`.
const fn ascii_wide<const N: usize>(text: &[u8; N]) -> [u16; N] {
    let mut out = [0u16; N];
    let mut i = 0;
    while i < N {
        out[i] = text[i] as u16;
        i += 1;
    }
    out
}

/// `name` (UTF-16, no 0) equals the NUL-terminated wide string at `text` (C's `!wcscmp(text, name)`).
fn wide_equals(text: *const u16, name: &[u16]) -> bool {
    for (i, &want) in name.iter().enumerate() {
        // SAFETY: Windows' own NUL-terminated description; reading stops at the first difference or its 0.
        if unsafe { *text.add(i) } != want {
            return false;
        }
    }
    // SAFETY: as above: every earlier unit matched a nonzero unit of name, so this one is still in the string.
    unsafe { *text.add(name.len()) == 0 }
}

/// The TLS slot 0 of the one thread of this process whose description is `name` (UTF-16, no 0): C's
/// Toolhelp32 walk exactly (OpenThread, GetThreadDescription, NtQueryInformationThread, a guarded read of the
/// TEB's TLS list and its slot 0, LocalFree, CloseHandle per thread).
pub fn tls_slot_by_name(name: &[u16]) -> Found {
    let query = export(&ascii_wide(b"ntdll.dll\0"), c"NtQueryInformationThread");
    let describe = export(&ascii_wide(b"kernel32.dll\0"), c"GetThreadDescription");
    // SAFETY: a plain Windows call.
    let snapshot = unsafe { CreateToolhelp32Snapshot(SNAP_THREAD, 0) };
    let mut found = Found::default();
    if query.is_null() || describe.is_null() || snapshot as isize == -1 {
        return found;
    }
    // SAFETY: both are the named exports, with the signatures Windows documents.
    let (query, describe) = unsafe {
        (
            core::mem::transmute::<*mut c_void, QueryFn>(query),
            core::mem::transmute::<*mut c_void, DescribeFn>(describe),
        )
    };
    let mut matches = 0u32;
    let mut slot_found = None;
    let mut entry =
        ThreadEntry { size: core::mem::size_of::<ThreadEntry>() as u32, ..ThreadEntry::default() };
    // SAFETY: the snapshot just taken and an entry whose size field is set.
    let mut ok = unsafe { Thread32First(snapshot, &mut entry) };
    while ok != 0 {
        // SAFETY: a plain Windows call.
        if entry.process == unsafe { GetCurrentProcessId() }
            && let Some(slot) = named_slot(entry.thread, name, query, describe)
        {
            slot_found = Some(slot);
            matches += 1;
            found.id = entry.thread;
        }
        // SAFETY: as Thread32First.
        ok = unsafe { Thread32Next(snapshot, &mut entry) };
    }
    if let Some(handle) = Handle::from_raw(snapshot) {
        handle.close();
    }
    found.slot = if matches == 1 { slot_found } else { None };
    found
}

/// One thread of the walk: its slot 0 when its description is `name` and the TEB's list and slot read nonzero.
fn named_slot(id: u32, name: &[u16], query: QueryFn, describe: DescribeFn) -> Option<Address> {
    // SAFETY: a plain Windows call.
    let thread = Handle::from_raw(unsafe { OpenThread(QUERY_INFORMATION, 0, id) })?;
    let mut text: *mut u16 = core::ptr::null_mut();
    let mut basic = [0u8; 48];
    let mut slot = None;
    // SAFETY: the open handle, an out-pointer for Windows' string, and a 48-byte THREAD_BASIC_INFORMATION.
    let named =
        unsafe { describe(thread.raw(), &mut text) } >= 0 && !text.is_null() && wide_equals(text, name);
    // C evaluates the query only after the name matched.
    let queried = named && {
        // SAFETY: the open handle and a 48-byte THREAD_BASIC_INFORMATION of ours.
        let status = unsafe {
            query(thread.raw(), BASIC_INFORMATION, basic.as_mut_ptr().cast(), 48, core::ptr::null_mut())
        };
        status >= 0
    };
    if queried {
        let teb =
            Address::new(usize::from_le_bytes(basic[BASIC_TEB..BASIC_TEB + 8].try_into().unwrap_or([0; 8])));
        let slots = teb.offset(TEB_TLS_POINTER).read::<usize>().filter(|&s| s != 0).map(Address::new);
        slot = slots.and_then(|s| s.read::<usize>()).filter(|&s| s != 0).map(Address::new);
    }
    if !text.is_null() {
        // SAFETY: the string GetThreadDescription allocated for us.
        unsafe { LocalFree(text.cast()) };
    }
    thread.close();
    slot
}

/// C's mt_sample frame: OpenThread(suspend, context, information) on thread `id`, SuspendThread, a zeroed
/// CONTEXT with `parts` read by GetThreadContext (None to `body` when that failed), `body`, ResumeThread,
/// CloseHandle. None (body not run) when the thread did not open or did not suspend, or while another thread halts
/// them all (`HaltLock`). `body` runs while the thread
/// is suspended: guarded reads only (no heap, no locks, no Windows call that may wait on that thread).
pub fn sample<R>(id: u32, parts: u32, body: impl FnOnce(Option<&Context>) -> R) -> Option<R> {
    let _halting = HaltLock::try_take()?;
    // SAFETY: a plain Windows call.
    let thread = Handle::from_raw(unsafe { OpenThread(SAMPLE_RIGHTS, 0, id) })?;
    if thread.suspend() == u32::MAX {
        thread.close();
        return None;
    }
    let context = thread.context(parts);
    let result = body(context.as_ref());
    thread.resume();
    thread.close();
    Some(result)
}

/// C's `SwitchToThread()`: true when another thread ran.
pub fn yield_now() -> bool {
    // SAFETY: no arguments.
    unsafe { SwitchToThread() != 0 }
}

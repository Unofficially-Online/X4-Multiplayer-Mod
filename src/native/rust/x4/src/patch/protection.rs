//! The platform half of code_protect. C keeps one lock and binds the API below its VirtualProtect macro.
use core::ffi::c_char;
use core::sync::atomic::{AtomicU32, Ordering};

use crate::{Ptr, os, sync};

type Protect = unsafe extern "system" fn(Ptr, usize, u32, *mut u32) -> i32;

#[cfg(windows)]
unsafe extern "system" {
    /// Find the module containing the caller without taking a reference.
    fn GetModuleHandleExA(flags: u32, address: *const c_char, module: *mut Ptr) -> i32;
    /// Return the ANSI path used by the existing status row.
    fn GetModuleFileNameA(module: Ptr, path: *mut c_char, size: u32) -> u32;
}
#[cfg(not(windows))]
use crate::platform::win32::{GetModuleFileNameA, GetModuleHandleExA};

unsafe extern "C" {
    /// The selected policy receives the four API arguments followed by the caller.
    fn x4cprot_cprot_apply(at: Ptr, size: usize, protect: u32, old: *mut u32, caller: usize) -> i32;
}

// The existing framed entry passes the caller's return address after the four VirtualProtect arguments.
crate::return_address_hook!(code_protect, x4cprot_cprot_apply, 4);

/// The current owner may enter recursively. Only the outermost entry takes the SRW lock.
#[unsafe(no_mangle)]
extern "C" fn x4b5_enter(lock: Ptr, owner: *mut u32, depth: *mut u32) {
    let thread = os::thread_id();
    // SAFETY: the aligned owner word is shared, depth belongs to the owner of the one C lock.
    unsafe {
        let owner = AtomicU32::from_ptr(owner);
        if owner.load(Ordering::Relaxed) == thread {
            depth.write(depth.read().wrapping_add(1));
            return;
        }
        sync::AcquireSRWLockExclusive(lock);
        owner.store(thread, Ordering::Relaxed);
        depth.write(1);
    }
}

/// Clear the owner before unlocking on the final leave.
#[unsafe(no_mangle)]
extern "C" fn x4b5_leave(lock: Ptr, owner: *mut u32, depth: *mut u32) {
    // SAFETY: the calling thread holds the lock and exclusively owns its depth word.
    unsafe {
        let left = depth.read().wrapping_sub(1);
        depth.write(left);
        if left == 0 {
            AtomicU32::from_ptr(owner).store(0, Ordering::Relaxed);
            sync::ReleaseSRWLockExclusive(lock);
        }
    }
}

/// Pass all four arguments to the original API, even for an invalid request.
#[unsafe(no_mangle)]
extern "C" fn x4b5_passthrough(apply: Protect, at: Ptr, size: usize, protect: u32, old: *mut u32) -> i32 {
    // SAFETY: Windows or its test replacement checks the incoming pointers itself.
    unsafe { apply(at, size, protect, old) }
}

/// Change just the page containing this byte. The policy records the original access separately.
#[unsafe(no_mangle)]
extern "C" fn x4b5_set(apply: Protect, page: usize, protect: u32) -> i32 {
    let mut ignored = 0;
    // SAFETY: the policy supplies a page it has queried and the output word lives through the call.
    unsafe { apply(page as Ptr, 1, protect, &mut ignored) }
}

/// Only a complete record for a committed region may guide the policy.
#[unsafe(no_mangle)]
extern "C" fn cprot_query(page: usize, protect: *mut u32, end: *mut usize) -> i32 {
    let Some((got, m)) = os::query_region(page) else {
        return 0;
    };
    if got != size_of_val(&m) || m.state != os::MEM_COMMIT {
        return 0;
    }
    // SAFETY: the two outputs belong to this query's caller.
    unsafe {
        protect.write(m.protect);
        end.write(m.base.wrapping_add(m.region));
    }
    1
}

/// Resolve the caller using the ANSI path API without acquiring a reference to the DLL.
#[unsafe(no_mangle)]
extern "C" fn cprot_module(address: usize, path: *mut c_char, length: *mut u32) -> usize {
    const FROM_ADDRESS: u32 = 4;
    const UNCHANGED_REFCOUNT: u32 = 2;
    const MAX_PATH: u32 = 260;
    let mut module: Ptr = core::ptr::null_mut();
    // SAFETY: FROM_ADDRESS treats the address as a code pointer. The engine supplies MAX_PATH bytes.
    unsafe {
        if GetModuleHandleExA(FROM_ADDRESS | UNCHANGED_REFCOUNT, address as *const c_char, &mut module) == 0
            || module.is_null()
        {
            return 0;
        }
        length.write(GetModuleFileNameA(module, path, MAX_PATH));
    }
    module as usize
}

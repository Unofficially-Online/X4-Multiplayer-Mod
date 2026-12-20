//! Another thread's registers: C's `CONTEXT c; memset(&c, 0, sizeof(c)); c.ContextFlags = ..;
//! GetThreadContext(thread, &c)` and SetThreadContext, on a thread the caller has suspended (a frozen thread of
//! `patch::freeze`, or `thread::sample`'s).
#[cfg(windows)]
use core::ffi::c_void;

use super::Handle;

/// GetThreadContext's part: Rip, Rsp, the flags and the segment registers (CONTEXT_CONTROL).
pub const CONTROL: u32 = 0x0010_0001;
/// GetThreadContext's part: the general registers (CONTEXT_INTEGER).
pub const INTEGER: u32 = 0x0010_0002;
/// GetThreadContext's part: MXCSR and the x87/XMM save area (CONTEXT_FLOATING_POINT).
pub const FLOATING_POINT: u32 = 0x0010_0008;

/// The x64 CONTEXT's size.
const SIZE: usize = 0x4d0;
/// CONTEXT.ContextFlags.
const FLAGS: usize = 0x30;
/// CONTEXT.MxCsr.
const MXCSR: usize = 0x34;
/// CONTEXT.Rsp.
const RSP: usize = 0x98;
/// CONTEXT.Rip.
const RIP: usize = 0xf8;
/// CONTEXT.FltSave.MxCsr (the XMM_SAVE_AREA32 at 0x100, its MxCsr at 0x18).
const SAVE_MXCSR: usize = 0x118;

#[cfg(windows)]
unsafe extern "system" {
    fn GetThreadContext(thread: *mut c_void, context: *mut c_void) -> i32;
    fn SetThreadContext(thread: *mut c_void, context: *const c_void) -> i32;
}
#[cfg(not(windows))]
use crate::platform::win32::{GetThreadContext, SetThreadContext};

/// A thread's CONTEXT (16-aligned, as Windows wants it), zeroed but for the parts asked for.
#[repr(C, align(16))]
pub struct Context {
    bytes: [u8; SIZE],
}

impl Context {
    /// A u32 of the CONTEXT.
    fn get32(&self, offset: usize) -> u32 {
        u32::from_le_bytes(self.bytes[offset..offset + 4].try_into().unwrap_or([0; 4]))
    }

    /// A u64 of the CONTEXT.
    fn get64(&self, offset: usize) -> u64 {
        u64::from_le_bytes(self.bytes[offset..offset + 8].try_into().unwrap_or([0; 8]))
    }

    /// The thread's Rip (CONTROL).
    pub fn rip(&self) -> u64 {
        self.get64(RIP)
    }

    /// The thread's Rsp (CONTROL).
    pub fn rsp(&self) -> u64 {
        self.get64(RSP)
    }

    /// The thread's MXCSR (CONTROL or FLOATING_POINT).
    pub fn mxcsr(&self) -> u32 {
        self.get32(MXCSR)
    }

    /// A stack walk from these registers (step_watch's `CONTEXT` handed to its unwind loop; the thread's own
    /// stack, read while it may run again: the walk's reads are guarded).
    pub fn frames(&self) -> crate::guard::FrameWalk {
        crate::guard::FrameWalk::from_context(&self.bytes)
    }

    /// C's `c.MxCsr = value; c.FltSave.MxCsr = c.MxCsr;` before SetThreadContext.
    pub fn set_mxcsr(&mut self, value: u32) {
        self.bytes[MXCSR..MXCSR + 4].copy_from_slice(&value.to_le_bytes());
        self.bytes[SAVE_MXCSR..SAVE_MXCSR + 4].copy_from_slice(&value.to_le_bytes());
    }
}

impl Handle {
    /// C's zeroed CONTEXT with `ContextFlags = parts`, then `GetThreadContext(handle, &c)`: None when it failed.
    pub fn context(self, parts: u32) -> Option<Context> {
        let mut context = Context { bytes: [0; SIZE] };
        context.bytes[FLAGS..FLAGS + 4].copy_from_slice(&parts.to_le_bytes());
        // SAFETY: a 16-aligned CONTEXT-sized buffer of ours and a thread handle the caller holds.
        let ok = unsafe { GetThreadContext(self.raw(), context.bytes.as_mut_ptr().cast()) };
        (ok != 0).then_some(context)
    }

    /// C's `SetThreadContext(handle, &c)` with a context this thread read: true when Windows took it.
    pub fn set_context(self, context: &Context) -> bool {
        // SAFETY: as context; Windows reads the parts the context's own flags name.
        unsafe { SetThreadContext(self.raw(), context.bytes.as_ptr().cast()) != 0 }
    }
}

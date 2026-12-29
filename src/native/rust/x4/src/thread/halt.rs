//! The lock of whoever halts threads: the page-protection lock (x4/code_protect.h), which `patch::freeze` has from
//! before its first suspend until behind its last resume. Two threads that halt each other in the same moment both
//! stand for good, so nobody halts a thread without it.
use core::marker::PhantomData;

use crate::bridge;

/// The lock, this thread's until dropped (never sent to another one).
pub struct HaltLock(PhantomData<*const ()>);

impl HaltLock {
    /// The lock if it is free now, by its owner again as often as it likes. None: another thread halts them all, or a
    /// page's right is being changed; the look at a thread is left out then, it is never worth a wait.
    pub fn try_take() -> Option<Self> {
        // SAFETY: the C library's lock, without arguments; left in drop by the same thread.
        (unsafe { bridge::x4c_cprot_try_enter() } != 0).then_some(Self(PhantomData))
    }
}

impl Drop for HaltLock {
    fn drop(&mut self) {
        // SAFETY: the lock taken in try_take by this thread.
        unsafe { bridge::x4c_cprot_leave() };
    }
}

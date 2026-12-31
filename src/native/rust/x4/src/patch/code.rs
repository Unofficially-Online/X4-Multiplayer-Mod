//! A near page of our code (C's `unsigned char *` page of PVIEW_PAGE bytes: pilot_slots' pslot_page, a page from
//! pslot_alloc_page, a module's own page) and the write session that puts stubs, trampolines and jumps at fixed
//! offsets of it: the page made read-write through the gate's code_protect, the bytes written, the page made
//! execute-read and its instruction cache flushed, exactly as each C module's session does.
//!
//! DECLARED DEVIATION (approved): every `CodeWriter` write is checked against the page's size and refused (false,
//! nothing written) where the C would write past the page unchecked; a C caller never asks that.
use core::ptr::NonNull;

use super::page::{Anchor, Word, alloc_near};
use crate::address::Address;
use crate::hook::Code;
use crate::image;
use crate::os::{self, FlushInstructionCache, GetCurrentProcess};

/// `jmp [rip+0]` followed by the 8-byte target (C's pview_abs_jump).
pub const ABSOLUTE_JUMP: usize = 14;
/// The opcode bytes of `jmp [rip+0]`.
const JUMP_HEAD: [u8; 6] = [0xff, 0x25, 0, 0, 0, 0];
/// `sub rsp, 8; call [rip+2]; jmp +8`, then the thunk's address.
const CALL_HEAD: [u8; 12] = [0x48, 0x83, 0xec, 0x08, 0xff, 0x15, 2, 0, 0, 0, 0xeb, 0x08];
/// `add rsp, 8` behind it.
const CALL_TAIL: [u8; 4] = [0x48, 0x83, 0xc4, 0x08];
/// The bytes of `CodeWriter::call_first` before X4's own.
pub const CALL_FIRST: usize = CALL_HEAD.len() + 8 + CALL_TAIL.len();
/// `lock inc qword [rip+d32]; ret` (C's pres_warn_stub): 8 bytes of the increment, then `ret`.
const COUNT_AND_RETURN: usize = 9;
/// The bytes of the increment before its displacement.
const COUNT_HEAD: [u8; 4] = [0xf0, 0x48, 0xff, 0x05];
/// `int3`, what fills unused room.
const INT3: u8 = 0xcc;
/// `ret`.
const RET: u8 = 0xc3;

/// The 14 bytes of `jmp [rip+0]; dq target` (C's pview_abs_jump).
#[inline]
pub(crate) fn absolute_jump(target: usize) -> [u8; ABSOLUTE_JUMP] {
    let mut bytes = [0u8; ABSOLUTE_JUMP];
    bytes[..JUMP_HEAD.len()].copy_from_slice(&JUMP_HEAD);
    bytes[JUMP_HEAD.len()..].copy_from_slice(&(target as u64).to_le_bytes());
    bytes
}

/// A near page of our code, `SIZE` bytes. Pointer-sized: `Option<CodePage<N>>` is C's `unsigned char *` (null: no
/// page yet), so a module's state keeps it where the C kept its page pointer.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CodePage<const SIZE: usize>(NonNull<u8>);

impl<const SIZE: usize> CodePage<SIZE> {
    /// The nearest free page around `anchor` that `accept` takes (the module's own reach check, through
    /// `address_at(0)`); a refused page is released and the search goes on; nearer first, below before above, 64 KiB
    /// steps up to 0x70000000 (the C modules' search). An accepted page is never freed. None when none.
    pub fn near(anchor: impl Anchor, mut accept: impl FnMut(Self) -> bool) -> Option<Self> {
        const { assert!(SIZE > 0) };
        let page = alloc_near(image::p(anchor.rva()), SIZE, |candidate| {
            NonNull::new(candidate).is_some_and(|start| accept(Self(start)))
        });
        NonNull::new(page).map(Self)
    }

    /// The page given back to the system, for a test on a private copy of the image: no jump leads to it any more and
    /// nobody runs on it. A running game keeps its pages.
    pub fn free(self) {
        // SAFETY: the page is an allocation of its own (`near`), and the caller's contract above.
        unsafe { os::VirtualFree(self.0.as_ptr().cast(), 0, os::MEM_RELEASE) };
    }

    /// `near` as the modules that anchor at the image stand-in their tests may redirect: the search starts at
    /// `base` + the running build's RVA of `rva900` (C's `X4B(pnat_base, rva)`, player_settings' and own_throttle's
    /// searches) and its probes stop before `span` (0x70000000 for those two, 0x60000000 for cover_slots and
    /// pilot_travel); the same order, refusals and release as `near`.
    pub fn near_in(
        base: Address,
        rva900: u32,
        span: usize,
        mut accept: impl FnMut(Self) -> bool,
    ) -> Option<Self> {
        const { assert!(SIZE > 0) };
        let anchor = image::b(base.as_c().cast_const(), rva900);
        let page = super::page::alloc_near_within(anchor, SIZE, span, |candidate| {
            NonNull::new(candidate).is_some_and(|start| accept(Self(start)))
        });
        NonNull::new(page).map(Self)
    }

    /// One write session (C's): code_protect(page, SIZE, PAGE_READWRITE) [refused: false, nothing written]; `body`
    /// [false: false, the page left writable, as the C returns there]; code_protect(page, SIZE,
    /// PAGE_EXECUTE_READ) [refused: false, no flush]; FlushInstructionCache(page, SIZE); true.
    pub fn write(self, body: impl FnOnce(&mut CodeWriter<SIZE>) -> bool) -> bool {
        let page = self.0.as_ptr();
        let (mut old, mut ignored) = (0u32, 0u32);
        // SAFETY: the gate's one code_protect checks its range and answers failure; the page is ours (or C's).
        if unsafe { super::x4c_code_protect(page, SIZE, os::PAGE_READWRITE, &mut old) } == 0 {
            return false;
        }
        if !body(&mut CodeWriter { page: self.0 }) {
            return false;
        }
        // SAFETY: as above.
        if unsafe { super::x4c_code_protect(page, SIZE, os::PAGE_EXECUTE_READ, &mut ignored) } == 0 {
            return false;
        }
        // SAFETY: flushing our own page.
        unsafe { FlushInstructionCache(GetCurrentProcess(), page.cast_const().cast(), SIZE) };
        true
    }

    /// region_camera's session (rc_write_stubs): as `write`, but a refused `body` puts the page's old protection
    /// back (C's VirtualProtect(page, SIZE, old, &old), its answer ignored) and answers false without a flush.
    pub fn write_restoring(self, body: impl FnOnce(&mut CodeWriter<SIZE>) -> bool) -> bool {
        let page = self.0.as_ptr();
        let (mut old, mut ignored) = (0u32, 0u32);
        // SAFETY: the gate's one code_protect checks its range and answers failure; the page is ours (or C's).
        if unsafe { super::x4c_code_protect(page, SIZE, os::PAGE_READWRITE, &mut old) } == 0 {
            return false;
        }
        if !body(&mut CodeWriter { page: self.0 }) {
            // SAFETY: as above; the protection the page had before this session.
            unsafe { super::x4c_code_protect(page, SIZE, old, &mut ignored) };
            return false;
        }
        // SAFETY: as above.
        if unsafe { super::x4c_code_protect(page, SIZE, os::PAGE_EXECUTE_READ, &mut ignored) } == 0 {
            return false;
        }
        // SAFETY: flushing our own page.
        unsafe { FlushInstructionCache(GetCurrentProcess(), page.cast_const().cast(), SIZE) };
        true
    }

    /// The session of the modules that write a page whose other stubs may run meanwhile (pilot_aim_present's stub
    /// on the slots' page): VirtualProtect(page, SIZE, PAGE_EXECUTE_READWRITE) (the gate's code_protect, as every
    /// C VirtualProtect in the gate's unit; refused: false, nothing written); `body` [false: false, the page left
    /// read-write-execute];
    /// VirtualProtect(page, SIZE, PAGE_EXECUTE_READ) [refused: false, no flush]; FlushInstructionCache; true.
    pub fn write_executable(self, body: impl FnOnce(&mut CodeWriter<SIZE>) -> bool) -> bool {
        let page = self.0.as_ptr();
        let at = Address::new(page as usize);
        if super::protect_code(at, SIZE, os::PAGE_EXECUTE_READWRITE).is_none() {
            return false;
        }
        if !body(&mut CodeWriter { page: self.0 }) {
            return false;
        }
        if super::protect_code(at, SIZE, os::PAGE_EXECUTE_READ).is_none() {
            return false;
        }
        // SAFETY: flushing our own page.
        unsafe { FlushInstructionCache(GetCurrentProcess(), page.cast_const().cast(), SIZE) };
        true
    }

    /// The address of the byte at `offset` (what a site's rel32 targets, a trampoline's start); None past the page.
    #[inline]
    pub fn address_at(self, offset: u32) -> Option<Address> {
        ((offset as usize) < SIZE).then(|| Address::new(self.0.as_ptr() as usize + offset as usize))
    }

    /// The page holds `bytes` at `offset` (C's plain memcmp, e.g. a module's *_intact check); false past the page.
    #[inline]
    pub fn holds(self, offset: u32, bytes: &[u8]) -> bool {
        let offset = offset as usize;
        if offset.checked_add(bytes.len()).is_none_or(|end| end > SIZE) {
            return false;
        }
        // SAFETY: the range lies inside our page (checked above), which is always readable.
        let here =
            unsafe { core::slice::from_raw_parts(self.0.as_ptr().add(offset).cast_const(), bytes.len()) };
        here == bytes
    }

    /// The page holds `jmp [rip+0]; dq target` at `offset` (C's 14-byte compare with pview_abs_jump's bytes).
    #[inline]
    pub fn holds_jump(self, offset: u32, target: Code) -> bool {
        self.holds(offset, &absolute_jump(target.as_c() as usize))
    }

    /// A page C hands over (pslot_page, a pslot_alloc_page page, a test's stand-in): c_api.rs and the core only.
    #[inline]
    pub fn from_c(page: *mut u8) -> Option<Self> {
        NonNull::new(page).map(Self)
    }

    /// The page as C sees it (`unsigned char *`): c_api.rs and the core only.
    #[inline]
    pub const fn as_c(self) -> *mut u8 {
        self.0.as_ptr()
    }
}

// SAFETY: CodePage is a transparent non-null pointer, so Option<CodePage> is C's nullable `unsigned char *`.
unsafe impl<const SIZE: usize> crate::c::SameLayout<*mut u8> for Option<CodePage<SIZE>> {}

/// The writes of one session at fixed offsets of the page. Every write is checked against the page's size (the
/// declared deviation: refused, false, nothing written, where C would write past the page).
pub struct CodeWriter<const SIZE: usize> {
    page: NonNull<u8>,
}

impl<const SIZE: usize> CodeWriter<SIZE> {
    /// The page's bytes `offset .. offset + length`, or None past the page.
    fn room(&mut self, offset: u32, length: usize) -> Option<&mut [u8]> {
        let offset = offset as usize;
        let end = offset.checked_add(length)?;
        if end > SIZE {
            return None;
        }
        // SAFETY: the range lies inside our page, made read-write by the session this writer belongs to; the
        // writer is borrowed mutably, so this is the session's only view of the page.
        Some(unsafe { core::slice::from_raw_parts_mut(self.page.as_ptr().add(offset), length) })
    }

    /// `int3` over `length` bytes from `offset` (C's memset 0xcc).
    pub fn fill_int3(&mut self, offset: u32, length: u32) -> bool {
        self.room(offset, length as usize).map(|room| room.fill(INT3)).is_some()
    }

    /// `bytes` at `offset` (C's memcpy: stolen bytes, a prepared stub).
    pub fn copy(&mut self, offset: u32, bytes: &[u8]) -> bool {
        self.room(offset, bytes.len()).map(|room| room.copy_from_slice(bytes)).is_some()
    }

    /// `jmp [rip+0]; dq code` at `offset` (C's pview_abs_jump to our code).
    pub fn jump(&mut self, offset: u32, code: Code) -> bool {
        self.copy(offset, &absolute_jump(code.as_c() as usize))
    }

    /// `jmp [rip+0]; dq to` at `offset` (C's pview_abs_jump back into X4's code).
    pub fn jump_back(&mut self, offset: u32, to: Address) -> bool {
        self.copy(offset, &absolute_jump(to.value()))
    }

    /// A trampoline at `offset`: X4's `stolen` bytes, then the jump back to `resume` (C's memcpy + pview_abs_jump,
    /// pres_stop_install's). Checked whole before anything is written.
    pub fn trampoline(&mut self, offset: u32, stolen: &[u8], resume: Address) -> bool {
        let Some(room) = self.room(offset, stolen.len() + ABSOLUTE_JUMP) else {
            return false;
        };
        room[..stolen.len()].copy_from_slice(stolen);
        room[stolen.len()..].copy_from_slice(&absolute_jump(resume.value()));
        true
    }

    /// At `offset`, for an entry of X4's aimed at it: `thunk` (`register_thunk!`) is called with the stack as the ABI
    /// wants it, then X4's `stolen` bytes and the jump back to `resume`. Every register reaches X4's code as its caller
    /// left it. Checked whole before anything is written.
    pub fn call_first(&mut self, offset: u32, thunk: Code, stolen: &[u8], resume: Address) -> bool {
        let Some(room) = self.room(offset, CALL_FIRST + stolen.len() + ABSOLUTE_JUMP) else {
            return false;
        };
        let (head, rest) = room.split_at_mut(CALL_FIRST);
        head[..CALL_HEAD.len()].copy_from_slice(&CALL_HEAD);
        head[CALL_HEAD.len()..CALL_HEAD.len() + 8].copy_from_slice(&(thunk.as_c() as u64).to_le_bytes());
        head[CALL_HEAD.len() + 8..].copy_from_slice(&CALL_TAIL);
        rest[..stolen.len()].copy_from_slice(stolen);
        rest[stolen.len()..].copy_from_slice(&absolute_jump(resume.value()));
        true
    }

    /// `lock inc qword [counter]; ret` at `offset` (C's pres_warn_stub): false when the counter is not within a
    /// rel32 of the increment's end (C's `d < INT32_MIN || d > INT32_MAX`), nothing written.
    pub fn count_and_return(&mut self, offset: u32, counter: Word) -> bool {
        let at = self.page.as_ptr() as usize + offset as usize;
        let d = (counter.as_c() as usize as i64).wrapping_sub((at as i64).wrapping_add(8));
        if d < i64::from(i32::MIN) || d > i64::from(i32::MAX) {
            return false;
        }
        let Some(room) = self.room(offset, COUNT_AND_RETURN) else {
            return false;
        };
        room[..COUNT_HEAD.len()].copy_from_slice(&COUNT_HEAD);
        room[COUNT_HEAD.len()..8].copy_from_slice(&(d as i32).to_le_bytes());
        room[8] = RET;
        true
    }
}

/// x4/tests/test_x4_rust.c: `call_first` on 64 bytes the test may write and run.
///
/// # Safety
/// `page` is 64 writable bytes, `stolen` is `length` readable ones.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn x4_patch_selftest_call_first(
    page: *mut u8,
    thunk: unsafe extern "C" fn(),
    stolen: *const u8,
    length: usize,
    resume: *const u8,
) -> core::ffi::c_int {
    let Some(page) = NonNull::new(page) else { return 0 };
    // SAFETY: the caller's contract.
    let stolen = unsafe { core::slice::from_raw_parts(stolen, length) };
    let mut writer = CodeWriter::<64> { page };
    let thunk = Code::of::<unsafe extern "C" fn()>(thunk);
    let resume = Address::new(resume as usize);
    (writer.call_first(0, thunk, stolen, resume) && !writer.call_first(48, thunk, stolen, resume)).into()
}

//! One patch site: the C `x4_patch_site` record behind a typed face; every operation is x4/patch.h's own.
use core::cell::UnsafeCell;
use core::ffi::{CStr, c_char, c_void};
use core::ptr::{self, null, null_mut};

use super::block::{REL32_INSTRUCTION, jump_bytes, rel32};
use super::page::Word;
use crate::facts::{self, SiteKind};
use crate::hook::Code;
use crate::{Address, image};

/// The most bytes one site compares (C's X4_PATCH_BYTES).
const PATCH_BYTES: usize = 16;
/// Behind our jump over an entry, up to X4's next instruction.
const INT3: u8 = 0xcc;

/// C's `x4_patch_site` (x4/patch.h), field for field; the C test (x4/tests/test_x4_patch.c) compares every offset.
#[repr(C)]
pub(super) struct Record {
    /// The fact (C's `const x4_site *`; facts::Site has its layout).
    site: *const facts::Site,
    /// The module's name: logs, the registry.
    owner: *const c_char,
    /// The image written: null, X4's (the only one the library supports yet).
    base: *mut u8,
    /// The first byte compared, a 9.00 RVA.
    at: u32,
    /// Bytes compared, 1..16 (0: the fact did not fit its aim; every call refuses).
    length: u8,
    /// Leading bytes compared, never written (a load's opcode and ModRM).
    skip: u8,
    /// How the bytes go in (C's x4_patch_write; the C aim sets block compare-and-swap).
    write: u8,
    /// Code or data (C's x4_patch_memory).
    memory: u8,
    /// Ours is built (aimed at a target).
    aimed: u8,
    /// Ours went in and were not taken back.
    installed: u8,
    /// X4's bytes in the running build.
    original: [u8; PATCH_BYTES],
    /// Our bytes now.
    ours: [u8; PATCH_BYTES],
    /// The C library's list of installed sites.
    next: *mut Record,
}

const _: () = {
    assert!(size_of::<Record>() == 80 && align_of::<Record>() == 8);
    assert!(core::mem::offset_of!(Record, at) == 24 && core::mem::offset_of!(Record, installed) == 33);
    assert!(core::mem::offset_of!(Record, original) == 34 && core::mem::offset_of!(Record, ours) == 50);
    assert!(core::mem::offset_of!(Record, next) == 72);
};

/// The layout C compares (x4/tests/test_x4_patch.c): size, alignment, then each field's offset in order.
pub(super) const RECORD_LAYOUT: [u32; 15] = [
    size_of::<Record>() as u32,
    align_of::<Record>() as u32,
    core::mem::offset_of!(Record, site) as u32,
    core::mem::offset_of!(Record, owner) as u32,
    core::mem::offset_of!(Record, base) as u32,
    core::mem::offset_of!(Record, at) as u32,
    core::mem::offset_of!(Record, length) as u32,
    core::mem::offset_of!(Record, skip) as u32,
    core::mem::offset_of!(Record, write) as u32,
    core::mem::offset_of!(Record, memory) as u32,
    core::mem::offset_of!(Record, aimed) as u32,
    core::mem::offset_of!(Record, installed) as u32,
    core::mem::offset_of!(Record, original) as u32,
    core::mem::offset_of!(Record, ours) as u32,
    core::mem::offset_of!(Record, next) as u32,
];

/// What a site holds now (C's x4_patch_state: X4_PATCH_X4, X4_PATCH_OURS, X4_PATCH_FOREIGN).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SiteState {
    /// X4's bytes.
    X4,
    /// Ours.
    Ours,
    /// Anything else: someone else's bytes, or unreadable.
    Foreign,
}

impl SiteState {
    fn of(answer: core::ffi::c_int) -> Self {
        match answer {
            0 => Self::X4,
            1 => Self::Ours,
            _ => Self::Foreign,
        }
    }

    /// C's number for it (-1, 0, 1).
    pub const fn to_c(self) -> core::ffi::c_int {
        match self {
            Self::X4 => 0,
            Self::Ours => 1,
            Self::Foreign => -1,
        }
    }
}

/// One place the module writes in X4's code: C's `x4_patch_site`, so C code and the C tests see a Rust site as
/// their own (the same record, in the same list of installed sites).
///
/// A site lives in the module's state (`[const { Site::new() }; N]` for a run of them) and follows the module's
/// thread rule, as in C: aims, installs and restores on the thread that arms the module, `state`/`owned` at its
/// checks. Its alignment is C's (8); a module's state struct gives the 16 a C array of sites expects.
#[repr(transparent)]
pub struct Site(UnsafeCell<Record>);

// SAFETY: the record is changed only by the C library's calls on the module's own thread (its thread rule, as for
// the C module's static); other threads read the flags whose stale value the C module already tolerates.
unsafe impl Sync for Site {}

impl Site {
    /// A site never aimed (C's zeroed static).
    pub const fn new() -> Self {
        Self(UnsafeCell::new(Record {
            site: null(),
            owner: null(),
            base: null_mut(),
            at: 0,
            length: 0,
            skip: 0,
            write: 0,
            memory: 0,
            aimed: 0,
            installed: 0,
            original: [0; PATCH_BYTES],
            ours: [0; PATCH_BYTES],
            next: null_mut(),
        }))
    }

    pub(super) fn record(&self) -> *mut Record {
        self.0.get()
    }

    /// The record as C sees it (`x4_patch_site *`): c_api.rs and the core only.
    pub fn as_c(&self) -> *mut c_void {
        self.record().cast()
    }

    // ---- Aiming: X4's bytes and ours from the fact (nothing is written) ----

    /// `mov r64,[rip+d32]`: X4's load of the fact's global becomes a load of our pointer at `slot`. Without a slot
    /// only X4's bytes are built (the state can be checked, nothing installed). A fact of another kind leaves the
    /// site empty: every later call refuses.
    pub fn aim_load(&self, fact: &'static facts::Site, owner: &'static CStr, slot: Option<Word>) {
        let slot = slot.map_or(null(), Word::as_bytes);
        // SAFETY: the record is ours (the thread rule above); the fact and owner are 'static, as C keeps them.
        unsafe { super::x4c_patch_aim_load(self.record(), fact, owner.as_ptr(), slot) }
    }

    /// `call rel32`: X4's call of the fact's target becomes a call of `code` (which must be within reach:
    /// `reaches`). Without code only X4's bytes are built.
    pub fn aim_call(&self, fact: &'static facts::Site, owner: &'static CStr, code: Option<Code>) {
        let code = code.map_or(null(), Code::as_bytes);
        // SAFETY: as aim_load.
        unsafe { super::x4c_patch_aim_call(self.record(), fact, owner.as_ptr(), code) }
    }

    /// A 6-byte call (the fact's bytes) becomes `call [rip+d32]`: it calls the code stored in our `slot`.
    pub fn aim_call_through(&self, fact: &'static facts::Site, owner: &'static CStr, slot: Option<Word>) {
        let slot = slot.map_or(null(), Word::as_bytes);
        // SAFETY: as aim_load.
        unsafe { super::x4c_patch_aim_call_through(self.record(), fact, owner.as_ptr(), slot) }
    }

    /// An instruction with a rip-relative operand (`SiteKind::RipRef`, 5..16 bytes, its displacement at the
    /// fact's `modrm` offset) becomes `jmp rel32` to `stub` and int3 to its end: the stub does the
    /// instruction's work and jumps back past it. X4's bytes are the fact's with the running build's
    /// displacement to its target (`running_disp`). Without a stub, or with one beyond rel32 of the jump,
    /// only X4's bytes are built; a fact of another kind leaves the site empty: every later call refuses.
    pub fn aim_jump_over(&self, fact: &'static facts::Site, owner: &'static CStr, stub: Option<Code>) {
        let stub = stub.map_or(null(), Code::as_bytes);
        // SAFETY: as aim_load.
        unsafe { super::x4c_patch_aim_jump_over(self.record(), fact, owner.as_ptr(), stub) }
    }

    /// A function's first instructions (`SiteKind::Entry`; the fact's bytes: whole instructions, 5..16 bytes, none
    /// with a reference in it) become `jmp rel32` to `to` and int3 to their end: what stands there does their work
    /// and jumps back past them (`CodeWriter::trampoline`). Without `to`, or with one beyond rel32 of the jump, only
    /// X4's bytes are built; another fact leaves the site empty: every later call refuses.
    pub fn aim_entry(&self, fact: &'static facts::Site, owner: &'static CStr, to: Option<Address>) {
        let head = fact.original();
        let fits =
            matches!(fact.kind, SiteKind::Entry) && (REL32_INSTRUCTION..=PATCH_BYTES).contains(&head.len());
        let rel = to.map(|to| rel32(image::address(fact.rva), to)).filter(|&rel| i32::try_from(rel).is_ok());
        let (mut original, mut ours) = ([0; PATCH_BYTES], [0; PATCH_BYTES]);
        if fits {
            original[..head.len()].copy_from_slice(head);
            ours[..head.len()].fill(INT3);
            ours[..REL32_INSTRUCTION].copy_from_slice(&jump_bytes(rel.unwrap_or(0)));
        }
        let record = self.record();
        // SAFETY: plain stores into our record (the thread rule above); the installed state and the list link are
        // kept, as C's x4_patch_aim_span keeps them. 0 is C's X4_WRITE_BLOCKS and X4_MEMORY_CODE.
        unsafe {
            (*record).site = fact;
            (*record).owner = owner.as_ptr();
            (*record).base = null_mut();
            (*record).at = fact.rva;
            (*record).length = if fits { head.len() as u8 } else { 0 };
            (*record).skip = 0;
            (*record).write = 0;
            (*record).memory = 0;
            (*record).original = original;
            (*record).ours = ours;
            (*record).aimed = u8::from(fits && rel.is_some());
        }
    }

    /// A `SiteKind::RipRef` fact's displacement in the running build: from the instruction's end to its
    /// target. None for a fact of another kind or shape, or a target beyond rel32.
    pub fn running_disp(fact: &'static facts::Site) -> Option<i32> {
        let mut disp = 0i32;
        // SAFETY: the C function reads the 'static fact and writes the one i32.
        (unsafe { super::x4c_patch_running_disp(fact, &mut disp) } != 0).then_some(disp)
    }

    /// The site's instruction reaches `target` with its 32-bit displacement (choosing our page: `OwnPage::near`).
    pub fn reaches(&self, target: impl super::page::Reach) -> bool {
        // SAFETY: the C function only computes with the record's RVA and length.
        unsafe { super::x4c_patch_reaches(self.record(), target.address()) != 0 }
    }

    // ---- Install, state, restore ----

    /// Write ours where X4's bytes are; then the site is in the list of installed sites. False, and nothing
    /// written, when the site is not aimed or does not hold X4's bytes.
    pub fn install(&self) -> bool {
        // SAFETY: the C library's install on our record (the thread rule above).
        unsafe { super::x4c_patch_install(self.record()) != 0 }
    }

    /// What the site holds now, every byte of its span compared (raw memory, not the fingerprint view).
    pub fn state(&self) -> SiteState {
        // SAFETY: the C library reads X4's bytes through the guarded read.
        SiteState::of(unsafe { super::x4c_patch_state(self.record()) })
    }

    /// Installed and holding ours (the per-tick check).
    pub fn owned(&self) -> bool {
        // SAFETY: as state.
        unsafe { super::x4c_patch_owned(self.record()) != 0 }
    }

    /// Put X4's bytes back where ours are; true when X4's bytes are in (also when they already were), and the
    /// site leaves the list. A site someone else changed is left as it is, stays installed, and answers false.
    pub fn restore(&self) -> bool {
        // SAFETY: the C library's restore on our record (the thread rule above).
        unsafe { super::x4c_patch_restore(self.record()) != 0 }
    }

    /// Ours went in and were not taken back.
    pub fn installed(&self) -> bool {
        // SAFETY: a plain load of one byte of our record (the thread rule above).
        unsafe { ptr::addr_of!((*self.record()).installed).read() != 0 }
    }

    /// Ours is built: the site was aimed at a target.
    pub fn aimed(&self) -> bool {
        // SAFETY: as installed.
        unsafe { ptr::addr_of!((*self.record()).aimed).read() != 0 }
    }

    /// The fact it was last aimed from (None before the first aim).
    pub fn fact(&self) -> Option<&'static facts::Site> {
        // SAFETY: the record's fact pointer is null or a 'static fact (every aim stores one).
        unsafe { ptr::addr_of!((*self.record()).site).read().as_ref() }
    }

    // ---- Rewrite: an installed site from our bytes to new ones ----

    /// The installed call now calls `code` (a page aimed anew). False, nothing written, unless the site is
    /// installed and holds ours, and its fact is a call.
    pub fn rewrite_call(&self, code: Code) -> bool {
        let fresh = Site::new();
        let Some(fact) = self.fact() else { return false };
        // SAFETY: a scratch record of ours, aimed from the same fact and owner.
        unsafe { super::x4c_patch_aim_call(fresh.record(), fact, self.owner(), code.as_bytes()) };
        self.rewrite_to(&fresh)
    }

    /// The installed load now reads our pointer at `slot`. Refused as rewrite_call.
    pub fn rewrite_load(&self, slot: Word) -> bool {
        let fresh = Site::new();
        let Some(fact) = self.fact() else { return false };
        // SAFETY: as rewrite_call.
        unsafe { super::x4c_patch_aim_load(fresh.record(), fact, self.owner(), slot.as_bytes()) };
        self.rewrite_to(&fresh)
    }

    /// The installed call-through now calls the code stored in `slot`. Refused as rewrite_call.
    pub fn rewrite_call_through(&self, slot: Word) -> bool {
        let fresh = Site::new();
        let Some(fact) = self.fact() else { return false };
        // SAFETY: as rewrite_call.
        unsafe { super::x4c_patch_aim_call_through(fresh.record(), fact, self.owner(), slot.as_bytes()) };
        self.rewrite_to(&fresh)
    }

    fn owner(&self) -> *const c_char {
        // SAFETY: as installed.
        unsafe { ptr::addr_of!((*self.record()).owner).read() }
    }

    /// From ours to the fresh aim's ours, through x4/patch.h's own write (x4_patch_swap: the same block
    /// compare-and-swap and the same refusal of other write ways as install), then ours is the new bytes.
    fn rewrite_to(&self, fresh: &Site) -> bool {
        let record = self.record();
        // SAFETY: plain loads of our record's fields and of the scratch record (the thread rule above).
        let same_span = unsafe {
            (*record).length != 0
                && (*record).length == (*fresh.record()).length
                && (*record).skip == (*fresh.record()).skip
        };
        if !self.installed() || !fresh.aimed() || !same_span || self.state() != SiteState::Ours {
            return false;
        }
        // SAFETY: copies of the 16-byte arrays (plain loads, as above).
        let (ours, new) = unsafe { ((*record).ours, (*fresh.record()).ours) };
        // SAFETY: the C write reads the two 16-byte buffers from skip to length; the site holds ours (checked).
        if unsafe { super::x4c_patch_swap(record, ours.as_ptr(), new.as_ptr()) } == 0 {
            return false;
        }
        // SAFETY: a plain store into our record (the thread rule above).
        unsafe { ptr::addr_of_mut!((*record).ours).write(new) };
        true
    }
}

// SAFETY: every byte of a Site is inside its UnsafeCell, so C may write the record while Rust holds &Site.
unsafe impl crate::c::IsCell for Site {}

// SAFETY: a Site is C's x4_patch_site (transparent over the record), so a state field of sites is shown to C as its
// own records (c_api's state section: `view_slot_call: Site = STATE.sites.slot_call`).
unsafe impl crate::c::CField<Site> for Site {
    fn c_pointer(&self) -> *mut Site {
        (self as *const Site).cast_mut()
    }
}

// SAFETY: as above, for a run of sites (C's `x4_patch_site name[N]`).
unsafe impl<const N: usize> crate::c::CField<[Site; N]> for [Site; N] {
    fn c_pointer(&self) -> *mut [Site; N] {
        (self as *const [Site; N]).cast_mut()
    }
}

impl Default for Site {
    fn default() -> Self {
        Self::new()
    }
}

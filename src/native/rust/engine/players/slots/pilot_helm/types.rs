//! Pilot helm's own constants and records (C: the PHELM_* values of ours, phelm_due_entry, phelm_slot, the string
//! records phelm_post builds).
use core::ffi::{CStr, c_int};

use x4::{Address, AtomicI64, CText, Cell};

/// The digest's start, "PHELMSU" (PHELM_DOMAIN).
pub const DIGEST_DOMAIN: u64 = 0x0050_4845_4c4d_5355;
/// FNV-1a's 64-bit prime (the digest's fold).
pub const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
/// The stop reason a failure reports in pilot_inputs' row (PHELM_STOP_REASON).
pub const STOP_REASON: u32 = 225;
/// Signals queued per slot and pass (phelm_slot's due[2]).
pub const DUES: usize = 2;
/// MSVC std::string's inline capacity (C++ ABI): the category is copied into the record itself.
pub const INLINE_CAPACITY: u64 = 15;
/// The capacity our record of a pointed-to name states (X4 only tests it against the inline capacity).
pub const POINTER_CAPACITY: u64 = 0x1f;
/// The parameters' category X4's posts name (the image's text is pinned: script_parameters TEXT_NPCSTATEMACHINE).
pub const CATEGORY: &CStr = c"npcstatemachine";
/// The leave signal's parameter name (pinned: TEXT_SIGNAL_LEAVECHAIR).
pub const LEAVE_NAME: &CStr = c"signal_leavechair";
/// The return signal's parameter name (pinned: TEXT_SIGNAL_PILOTRETURNTOCHAIR).
pub const RETURN_NAME: &CStr = c"signal_pilotreturntochair";

x4::c_enum! {
    /// Which signal a due entry posts (PHELM_LEAVE, PHELM_RETURN).
    pub Signal: c_int {
        /// signal_leavechair: the NPC leaves the seat.
        LEAVE = 1,
        /// signal_pilotreturntochair: the NPC returns to it.
        RETURN = 2,
    }
}

impl Signal {
    /// The script parameter X4 posts for it: signal_leavechair for a leave, else signal_pilotreturntochair.
    pub fn parameter_name(self) -> &'static CStr {
        if self == Signal::LEAVE { LEAVE_NAME } else { RETURN_NAME }
    }
}

x4::c_enum! {
    /// A pilot's seat as one PC's world has it (PHELM_FREE, PHELM_TAKEN, PHELM_REFUSES).
    pub Seat: c_int {
        /// Not asked: nothing told, or not readable.
        UNKNOWN = 0,
        /// Nobody in it.
        FREE = 1,
        /// The ship's NPC in it.
        TAKEN = 2,
        /// The ship's NPC in it, and X4's click refuses.
        REFUSES = 3,
    }
}

/// A signal due at the flush (C: phelm_due_entry).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Due {
    /// The NPC entity the signal goes to.
    pub npc: Address,
    /// Its runtime ID when queued (the flush posts only to the same entity).
    pub id: u64,
    /// Which signal.
    pub kind: Signal,
    /// C's tail padding of the record.
    pub pad: u32,
}

/// One slot's counters and due signals (C: phelm_slot). Counters are Interlocked: the status reads them from any
/// thread; the dues are the frame thread's.
#[repr(C)]
pub struct HelmSlot {
    /// Leave signals posted.
    pub left: AtomicI64,
    /// Return signals posted.
    pub returned: AtomicI64,
    /// Sit-downs at the first click: the NPC was in the seat and is told to leave (slot 1: player 1's own clicks).
    pub first: AtomicI64,
    /// Sit-downs X4's click refuses (a critical order).
    pub refused: AtomicI64,
    /// Seats and sit-downs with nobody to send away, or an NPC gone before the flush.
    pub kept: AtomicI64,
    /// A joiner's rebuilt seats (phelm_hold).
    pub held: AtomicI64,
    /// The signals due at the flush, in the order they came.
    pub due: Cell<[Due; DUES]>,
    /// How many of `due` are set.
    pub dues: Cell<u32>,
}
x4::cell_struct!(HelmSlot { left, returned, first, refused, kept, held, due, dues });

impl HelmSlot {
    /// A zeroed slot (a static's initial value).
    pub const fn new() -> Self {
        Self {
            left: AtomicI64::new(0),
            returned: AtomicI64::new(0),
            first: AtomicI64::new(0),
            refused: AtomicI64::new(0),
            kept: AtomicI64::new(0),
            held: AtomicI64::new(0),
            due: Cell::new([Due { npc: Address::NULL, id: 0, kind: Signal(0), pad: 0 }; DUES]),
            dues: Cell::new(0),
        }
    }
}

/// A short text in X4's string record, its bytes inline (MSVC std::string with capacity <= 15).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct InlineText {
    /// The text, NUL-padded.
    pub bytes: [u8; 16],
    /// Its length.
    pub size: u64,
    /// The record's capacity.
    pub capacity: u64,
}

impl InlineText {
    /// The record of a 15-byte text (C copies exactly 15 bytes): size and capacity 15, the rest of the buffer 0.
    pub fn of_15(text: &CStr) -> Self {
        let inline = INLINE_CAPACITY as usize;
        let mut record = Self { size: INLINE_CAPACITY, capacity: INLINE_CAPACITY, ..Self::default() };
        record.bytes[..inline].copy_from_slice(&text.to_bytes_with_nul()[..inline]);
        record
    }
}

/// A longer text in X4's string record: a pointer to the bytes (MSVC std::string with capacity > 15).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PointerText {
    /// The text (our literal).
    pub text: CText,
    /// The rest of the 16-byte union, zero.
    pub pad: u64,
    /// Its length.
    pub size: u64,
    /// The record's capacity.
    pub capacity: u64,
}

impl PointerText {
    /// The record of our literal `text`: its address, its length, our capacity.
    pub fn of(text: &'static CStr) -> Self {
        Self { text: CText::of(text), pad: 0, size: text.count_bytes() as u64, capacity: POINTER_CAPACITY }
    }
}

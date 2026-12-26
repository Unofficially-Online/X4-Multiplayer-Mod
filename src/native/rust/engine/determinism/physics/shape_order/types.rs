//! Shape order's modes, limits and records (C: shape_order/types.h).

/// The mode 'off' (C's SORDER_OFF).
pub const OFF: i32 = 0;
/// 'place': a replaced child moves back to its stand-in's index (C's SORDER_PLACE).
pub const PLACE: i32 = 1;
/// 'wait': also every waiting request applied in its step (C's SORDER_WAIT).
pub const WAIT: i32 = 2;
/// 'sync': also a missing file loaded before the part is built (C's SORDER_SYNC).
pub const SYNC: i32 = 3;

/// The patched calls (C's SORDER_CALLS).
pub const CALLS: usize = 6;
/// The index of the removal call in the calls table (patched last, restored first).
pub const CALL_REMOVE: usize = 0;
/// The index of the append call.
pub const CALL_ADD: usize = 1;
/// The index of Scene::Step's pre-pass call.
pub const CALL_PREPASS: usize = 2;
/// The index of the shape builder's shape file lookup call.
pub const CALL_SHAPE_REQUEST: usize = 3;
/// The index of the shape builder's mesh file lookup call.
pub const CALL_MESH_REQUEST: usize = 4;
/// The index of the apply's NotifyShapeChanged call.
pub const CALL_NOTIFY: usize = 5;
/// How long a pre-pass or a synchronous load may wait (C's SORDER_WAIT_MS).
pub const WAIT_MS: u32 = 30_000;
/// The stop reason of a failure (C's SORDER_STOP_REASON).
pub const STOP_REASON: u32 = 135;
/// The most children a compound may have before the gate calls it broken (C's SORDER_MAX_CHILDREN).
pub const MAX_CHILDREN: u64 = 65536;
/// Rows kept of the moved children (C's SORDER_RING).
pub const RING: usize = 4096;
/// Bytes of the stub page (C's SORDER_STUB_SIZE).
pub const STUB_SIZE: usize = 4096;
/// Bytes from one stub to the next on the page.
pub const STUB_STRIDE: usize = 32;
/// Bytes of the stub's `jmp [rip+0]` before its target word.
pub const STUB_TARGET_AT: usize = 6;
/// The first two bytes of a stub's `jmp [rip+0]`.
pub const STUB_JUMP: [u8; 2] = [0xff, 0x25];
/// The opcode of `call rel32`.
pub const CALL_OPCODE: u8 = 0xe8;
/// Bytes of a `call rel32`.
pub const CALL_BYTES: u32 = 5;
/// Distinct files a session (a power of two; C's SORDER_SEEN).
pub const SEEN: usize = 65536;
/// Scenes the first step syncs at most (C's SORDER_SCENES).
pub const SCENES: usize = 16;
/// The asset manager's load queues the hang text reads (C's SORDER_QUEUES).
pub const QUEUES: usize = 4;
/// The asset types the hang text compares (C's SORDER_TYPES).
pub const TYPES: usize = 16;
/// Bytes of the copy a pin is hashed from (C's sorder_pins_ok `copy`).
pub const PIN_COPY: usize = 0x900;
/// The deepest the cache map lookup descends.
pub const LOOKUP_DEPTH: u32 = 128;
/// The low 24 bits of an asset key word: its index.
pub const KEY_INDEX_MASK: u32 = 0x00ff_ffff;
/// The multiplier of the file set's hash (Fibonacci hashing).
pub const SEEN_MULTIPLIER: u64 = 0x9e37_79b9_7f4a_7c15;
/// A file set entry's marker bit (an empty slot is 0).
pub const SEEN_USED_BIT: u32 = 40;
/// A file set flag: the builder asked for the file.
pub const ASKED: u8 = 1;
/// A file set flag: keep holds one reference on the file.
pub const HELD: u8 = 2;
/// The boot phase of admitted frames (gate.c's boot_phase 3).
pub const BOOT_ADMITTED: i32 = 3;
/// The boot phase of the snapshot's boot frames (gate.c's boot_phase 2).
pub const BOOT_FRAMES: i32 = 2;
/// The low byte of NotifyShapeChanged's update word: its mass-properties request.
pub const UPDATE_MASS_MASK: u64 = 0xff;
/// The pre-pass repeats without sleeping this many times, then sleeps 1 ms between passes.
pub const SPIN_PASSES: u64 = 64;
/// Microseconds per second.
pub const MICROS: i64 = 1_000_000;
/// WaitForSingleObject's answer when it failed (WAIT_FAILED), what a load that never waited keeps.
pub const WAIT_FAILED: u32 = u32::MAX;
/// The highest byte of the 9.00 code of the collector's test of a file's reference count (keep's layout pin).
pub const COLLECT_BYTES: [u8; 14] =
    [0x48, 0x8b, 0x43, 0x28, 0x8b, 0x48, 0x08, 0x48, 0x8b, 0x7b, 0x10, 0x83, 0xf9, 0x01];
/// The 9.00 code of the shape lookup's hit: the node's file from +0x28 (keep's layout pin).
pub const FILE_NODE_BYTES: [u8; 4] = [0x48, 0x8b, 0x7f, 0x28];
/// The 9.00 code of the builder's interlocked reference on the file it got (keep's layout pin).
pub const FILE_REF_BYTES: [u8; 10] = [0xb8, 0x01, 0x00, 0x00, 0x00, 0xf0, 0x0f, 0xc1, 0x47, 0x08];

/// A patched call: the call's 9.00 RVA and X4's callee (C's sorder_call).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Call {
    /// The 9.00 RVA of the `call rel32`.
    pub rva: u32,
    /// The 9.00 RVA of X4's callee.
    pub target: u32,
}

/// One child moved back to its stand-in's index (C's sorder_row).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MoveRow {
    /// The gate's frame (stats.issued).
    pub tick: u64,
    /// The index the appended child had.
    pub from: u32,
    /// The index it moved to.
    pub to: u32,
    /// The children of the compound.
    pub count: u32,
}

/// The removal of a stand-in waiting for its real child's append (C's sorder_current).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Removal {
    /// The compound the stand-in was removed from.
    pub compound: x4::Address,
    /// The stand-in's index.
    pub index: u32,
    /// A removal waits for its append.
    pub pending: i32,
}

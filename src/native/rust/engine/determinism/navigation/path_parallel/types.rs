//! Path parallel's X4 places and numbers (the macros of path_parallel/types.h, compared with C in c_api.rs's
//! constants) and its records (C's ppar_* types, their layouts checked there too).
use core::ffi::c_void;

use x4::Address;
use x4::data::{import, pathing_manager};
use x4::image;

/// The most batches one pass records (PPAR_MAX_BATCHES).
pub const MAX_BATCHES: usize = 64;
/// The most agents one pass lays out (PPAR_MAX_TASKS).
pub const MAX_TASKS: usize = 131_072;
/// The agent map's slots: open addressing, a power of two, twice the tasks (PPAR_MAP).
pub const MAP: usize = 262_144;
/// The most helper threads (PPAR_MAX_HELPERS).
pub const MAX_HELPERS: u32 = 31;
/// The helpers' tokens; one more is the pathing thread's own (PPAR_TOKENS).
pub const TOKENS: usize = 8;
/// What QueueJob copies of a payload (PPAR_PAYLOAD).
pub const PAYLOAD: usize = 0xa0;
/// Our page with the wait's pointer slot (PPAR_PAGE_SIZE).
pub const PAGE_SIZE: usize = 0x1000;
/// The gate's stop reason for this module (PPAR_STOP_REASON).
pub const STOP_REASON: u32 = 242;
/// Tasks per claimed piece of the key stage (PPAR_KEY_CHUNK).
pub const KEY_CHUNK: u32 = 512;
/// The key stage's prefetch distance, in tasks (PPAR_LOOK).
pub const LOOK: u32 = 8;
/// UpdateBatch: a kind 1 batch's first 101 agents (index <= 0x64) stay full (PPAR_KIND1_KEPT).
pub const KIND1_KEPT: u32 = 0x64;
/// The travel module's seed domain, "X4LTRAVE" (TRAVEL_DOMAIN): each batch's chain.
pub const TRAVEL_DOMAIN: u64 = 0x5834_4c54_5241_5645;
/// The longest keyed period P (PPAR_PERIOD_MAX).
pub const PERIOD_MAX: usize = 48;
/// The turns that are timed and shown in the row (PPAR_KEYED_MAX).
pub const KEYED_MAX: usize = 16;
/// The most alternative periods of the keyed test (PPAR_ALTS).
pub const ALTS: usize = 4;
/// The groups run largest first (PPAR_ORDER_SIZE).
pub const ORDER_SIZE: i32 = 0;
/// The groups run in task order (PPAR_ORDER_FORWARD; a test).
pub const ORDER_FORWARD: i32 = 1;
/// The groups run in reverse task order (PPAR_ORDER_REVERSE; a test).
pub const ORDER_REVERSE: i32 = 2;
/// A token's stage: the key stage (PPAR_PHASE_KEYS).
pub const PHASE_KEYS: i32 = 1;
/// A token's stage: the groups (PPAR_PHASE_GROUPS).
pub const PHASE_GROUPS: i32 = 2;
/// A token's stage: path_pass's tail stage (PPAR_PHASE_TAIL).
pub const PHASE_TAIL: i32 = 3;
/// The orders' names in the status row (C's ppar_order_names).
pub const ORDER_NAMES: [&str; 3] = ["size", "forward", "reverse"];
/// The wait's call `ff 15 rel32`: its bytes (C's literal 6).
pub const WAIT_CALL_BYTES: usize = 6;
/// The wait's call's first two bytes (`call [rip+rel32]`).
pub const WAIT_CALL_OPCODE: [u8; 2] = [0xff, 0x15];
/// The 8-byte word holding the wait's call (PPAR_WAIT_WORD): the call's own address.
pub const WAIT_WORD: u32 = pathing_manager::proposed::site::RUN_PASS_BARRIER_WAIT_CALL.rva;
/// The import slot the call goes through (PPAR_WAIT_IAT).
pub const WAIT_IAT: u32 = import::global::WAIT_FOR_SINGLE_OBJECT.rva;

/// The wait's call in the running image (C's `X4P(PPAR_WAIT_SITE)`).
pub fn wait_site() -> Address {
    image::address(WAIT_WORD)
}

/// X4's Agent update(agent, list, dt, time, cheap) (C's ppar_agent_fn).
pub type AgentFn = extern "C" fn(*mut c_void, *mut c_void, f32, f64, u8);
/// X4's UpdateBatch(manager, list, batch, kind) (C's ppar_update_fn).
pub type UpdateFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, u8);
/// A test's QueueJob(manager, payload, ..) (C's ppar_queue_override's type).
pub type QueueFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, u32, u32) -> i32;
/// A test's portable key of an agent (C's ppar_identity_override's type).
pub type IdentityFn = extern "C" fn(*const u8) -> u64;
/// A test's thread block of the calling thread (C's ppar_tls_override's type).
pub type TlsFn = extern "C" fn() -> *mut u8;

/// A 0x40-byte list node (C's ppar_node).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Node {
    /// The next node.
    pub next: usize,
    /// The previous node.
    pub prev: usize,
    /// X4's value.
    pub value: [u8; 0x30],
}
x4::plain_struct!(Node { next, prev, value });

/// A list {sentinel, size} (C's ppar_list).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct List {
    /// The sentinel node.
    pub head: usize,
    /// The nodes.
    pub size: u64,
}
x4::plain_struct!(List { head, size });

/// One batch of the pass (C's ppar_job).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Job {
    /// The batch in X4's vector.
    pub batch: usize,
    /// Its walk's first node.
    pub start: usize,
    /// The cursor UpdateBatch leaves (0: unchanged).
    pub cursor_after: usize,
    /// Its member count.
    pub members: u64,
    /// Its hash.
    pub hash: u64,
    /// Its chain.
    pub chain: u64,
    /// Its first task.
    pub first: u32,
    /// Its tasks.
    pub count: u32,
    /// Its first unmapped task.
    pub unmapped_first: u32,
    /// Its place in the pass, from 1.
    pub ordinal: u32,
    /// A batch of the second vector (flight model kind 3: path_pass).
    pub third: u8,
    /// C's tail padding.
    pub pad: [u8; 7],
}
x4::plain_struct!(Job {
    batch,
    start,
    cursor_after,
    members,
    hash,
    chain,
    first,
    count,
    unmapped_first,
    ordinal,
    third,
    pad
});

/// An empty batch record (C's memset of a ppar_job).
pub const JOB_EMPTY: Job = Job {
    batch: 0,
    start: 0,
    cursor_after: 0,
    members: 0,
    hash: 0,
    chain: 0,
    first: 0,
    count: 0,
    unmapped_first: 0,
    ordinal: 0,
    third: 0,
    pad: [0; 7],
};

/// One agent of the pass (C's ppar_task).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Task {
    /// The Agent.
    pub agent: usize,
    /// Its node in the batch.
    pub node: usize,
    /// The agent's own command list.
    pub list: List,
    /// The next task of its group (u32::MAX: none).
    pub next: u32,
    /// Its batch.
    pub batch: u16,
    /// Turned cheap.
    pub cheap: u8,
    /// Found in the map.
    pub mapped: u8,
}
x4::plain_struct!(Task { agent, node, list, next, batch, cheap, mapped });

/// One group of tasks run together (C's ppar_group).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Group {
    /// Its first task.
    pub first: u32,
    /// Its last task.
    pub last: u32,
    /// Its tasks.
    pub count: u32,
    /// C's padding field.
    pub pad: u32,
}
x4::plain_struct!(Group { first, last, count, pad });

/// One slot of the agent map (C's ppar_slot).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Slot {
    /// The Agent.
    pub agent: usize,
    /// Its task.
    pub task: u32,
    /// The pass that wrote it.
    pub epoch: u32,
}
x4::plain_struct!(Slot { agent, task, epoch });

/// A helper's token (C's ppar_token, 64-aligned): every field read and written interlocked by C's rule.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub struct Token {
    /// The next group to claim.
    pub next: i32,
    /// The groups done.
    pub done: i32,
    /// The workers holding it.
    pub refs: i32,
    /// The groups of the pass.
    pub total: i32,
    /// The pass it belongs to.
    pub pass: i64,
    /// The stage (KEYS 1, GROUPS 2, TAIL 3).
    pub phase: i32,
    /// The key stage's next piece.
    pub key_next: i32,
    /// The key stage's pieces done.
    pub key_done: i32,
    /// The key stage's pieces.
    pub key_chunks: i32,
    /// A key piece faulted.
    pub key_fault: i32,
    /// The pass is path_pass's own (its helpers wait for the tail stage).
    pub own: i32,
    /// The tail stage's next piece.
    pub tail_next: i32,
    /// The tail stage's pieces done.
    pub tail_done: i32,
    /// The tail stage's pieces.
    pub tail_chunks: i32,
    /// C's padding to 64 bytes.
    pub pad: i32,
}
x4::plain_struct!(Token {
    next,
    done,
    refs,
    total,
    pass,
    phase,
    key_next,
    key_done,
    key_chunks,
    key_fault,
    own,
    tail_next,
    tail_done,
    tail_chunks,
    pad
});

/// A token at rest.
pub const TOKEN_EMPTY: Token = Token {
    next: 0,
    done: 0,
    refs: 0,
    total: 0,
    pass: 0,
    phase: 0,
    key_next: 0,
    key_done: 0,
    key_chunks: 0,
    key_fault: 0,
    own: 0,
    tail_next: 0,
    tail_done: 0,
    tail_chunks: 0,
    pad: 0,
};

/// One task with commands in the splice (C's ppar_rank).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Rank {
    /// The agent's portable key (0: none).
    pub id: u64,
    /// The task.
    pub task: u32,
    /// C's tail padding.
    pub pad: u32,
}
x4::plain_struct!(Rank { id, task, pad });

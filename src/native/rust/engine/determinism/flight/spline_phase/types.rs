//! The spline phase's own numbers: the page's layout, the bounds, the hash basis, the entries' original bytes
//! (each a C macro of spline_phase/types.h, compared with C in c_api.rs's constants).

/// The gate's stop reason when a site changed, a queue was unreadable or a drain timed out (SCW_STOP_REASON).
pub const STOP_REASON: u32 = 199;
/// The route entry's stub on our page (SCW_STUB).
pub const STUB: u32 = 0x00;
/// The route entry's trampoline: X4's seven bytes, then the jump back (SCW_TRAMP).
pub const TRAMP: u32 = 0x20;
/// The steering path job's stub (SCW_STEER_STUB).
pub const STEER_STUB: u32 = 0x80;
/// The steering path job's trampoline (SCW_STEER_TRAMP).
pub const STEER_TRAMP: u32 = 0xa0;
/// The bytes of the page our code takes (SCW_CODE); the rest stays int3.
pub const CODE: usize = 0xc0;
/// The page's size (one allocation granule's first page).
pub const PAGE: usize = 0x1000;
/// The bytes an installed entry's patch takes: jmp rel32 and two int3.
pub const ENTRY_BYTES: usize = 7;
/// The first bytes of both entries (mov rax,rsp; mov [rax+8],rbx), what a trampoline replays (scw_original).
pub const ORIGINAL: [u8; ENTRY_BYTES] = [0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x08];
/// `jmp [rip+0]`, the head of a stub's absolute jump (safe_pos_order's spo_jump_to).
pub const ABSOLUTE_JUMP_HEAD: [u8; 6] = [0xff, 0x25, 0, 0, 0, 0];
/// `jmp rel32`.
pub const JUMP_OPCODE: u8 = 0xe9;
/// `call rel32`.
pub const CALL_OPCODE: u8 = 0xe8;
/// `int3`.
pub const INT3: u8 = 0xcc;
/// The patched entries: the route request's and the steering path job's (SCW_ENTRIES).
pub const ENTRIES: usize = 2;
/// A held job runs anyway after this long (SCW_PHASE_WAIT_MS).
pub const PHASE_WAIT_MS: u32 = 10000;
/// So many of them while steps run: longer than the relay waits for anybody, 120 s (SCW_PHASE_HOLDS).
pub const PHASE_HOLDS: u32 = 15;
/// A drain longer than this stops the gate (SCW_DRAIN_MS).
pub const DRAIN_MS: u32 = 25000;
/// The reach a stub keeps from the end of rel32's range (C's `INT32_MIN + 0x2000`, `INT32_MAX - 0x2000`).
pub const REACH_MARGIN: i64 = 0x2000;
/// Switch attempts before giving up (the thread freezer may find a thread inside a window).
pub const SWITCH_ATTEMPTS: u32 = 200;
/// WaitForSingleObject's answer when the event is set.
pub const WAIT_OBJECT_0: u32 = 0;
/// Maximum worker delay in the synthetic phase fixture.
pub const DELAY_MAX_MS: u32 = 200;
/// Maximum obstacle pointers sorted for one route request (SCW_OBSTACLES_MAX).
pub const OBSTACLES_MAX: usize = 65_536;
/// Stack buffer capacity before heap fallback when sorting obstacles (SCW_OBSTACLES_STACK).
pub const OBSTACLES_STACK: usize = 256;
/// Insertion sort cutoff before switching to UCRT qsort (SCW_OBSTACLES_INSERTION).
pub const OBSTACLES_INSERTION: usize = 32;
/// Key class for unmapped or null obstacles (C's WORLD_KEY_NONE).
pub const KEY_NONE: u32 = 2;

#[test]
fn drain_timeout_allows_late_game_cpu_spikes() {
    assert_eq!(DRAIN_MS, 25_000);
}

//! Step 2 on every thread of the pass: X4's per-agent sync for each agent with a list of its own, at the pass's game
//! time, and the batch test (C: ppass_kind3, ppass_agent, ppass_stage_enter, ppass_stage_leave).
use core::ffi::c_void;
use core::mem::offset_of;
use core::sync::atomic::AtomicU8;

use x4::data::{navigation_agent, pathing_manager, pathing_state, thread, thread_state};
use x4::{Address, Ordering, image};

use super::c_api;
use super::events_splice::record_event;
use super::state::STATE;
use crate::perf::pipe_far;
use super::types::{InitFn, Job, KIND3, KindFn, LIST_SIZE, MODEL, MODEL_KIND_SLOT, PairFn, TASK_LIST, Task};

/// Waypoint approaching threshold (`-0.9999f64`) verified from `QUEUE_WAYPOINT_EVENTS + 0x08`.
const APPROACHING_LIMIT: f64 = -0.9999;
/// Offset in `NavigationAgent` of the `f64` compared against `[agent + r_bank * 0x1a0 + 0x178]`.
const AGENT_TIME_4B8: usize = 0x4b8;
/// Offset in `NavigationAgent` of the `f64` in read bank `r_bank * 0x1a0 + 0x178`.
const AGENT_BANK_TIME_178: usize = 0x178;
/// Offset in `NavigationAgent` of the pointer tested non-zero (`+0xf50`) to set `+0xf58`.
const AGENT_FIELD_F50: usize = 0xf50;
/// Offset in `NavigationAgent` of the byte flag written by `QUEUE_WAYPOINT_EVENTS` (`+0xf58`).
const AGENT_FLAG_F58: usize = 0xf58;
/// Length of `QUEUE_WAYPOINT_EVENTS` byte window verified at runtime (`+0x00..+0x22d`).
const SYNC_VERIFY_LEN: usize = 0x22d;

/// Cached runtime verification of `QUEUE_WAYPOINT_EVENTS`: `0` unprobed, `1` unverified, `2` verified.
static SYNC_FAST_VERIFIED: AtomicU8 = AtomicU8::new(0);

/// Verify `QUEUE_WAYPOINT_EVENTS` machine code bytes and RIP-relative targets (`-0.9999`, write bank, read bank).
pub(super) fn verify_queue_waypoint_events_bytes(
    code: &[u8; SYNC_VERIFY_LEN],
    entry_addr: usize,
    read_f64: impl FnOnce(usize) -> Option<f64>,
    write_bank_addr: usize,
    read_bank_addr: usize,
) -> bool {
    // +0x08: f2 0f 10 05 <rel32> (movsd xmm0, [rip + const_-0.9999])
    if code[0x08..0x0c] != [0xf2, 0x0f, 0x10, 0x05] {
        return false;
    }
    let rel_c = i32::from_le_bytes([code[0x0c], code[0x0d], code[0x0e], code[0x0f]]);
    let const_addr = entry_addr.wrapping_add(0x10).wrapping_add(rel_c as isize as usize);
    if read_f64(const_addr).map(f64::to_bits) != Some(APPROACHING_LIMIT.to_bits()) {
        return false;
    }
    // +0x35: 8b 05 <rel32> (mov eax, [rip + STATE_BUFFER_INDEX_WRITE])
    // +0x3b: 48 69 c0 a0 01 00 00 (imul rax, rax, 0x1a0)
    // +0x48: 48 03 c1 (add rax, rcx)
    // +0x51: 66 0f 2f 80 20 0c 00 00 0f 83 b5 00 00 00 (comisd xmm0, [rax+0xc20]; jae +0x114)
    if code[0x35..0x37] != [0x8b, 0x05]
        || code[0x3b..0x42] != [0x48, 0x69, 0xc0, 0xa0, 0x01, 0x00, 0x00]
        || code[0x48..0x4b] != [0x48, 0x03, 0xc1]
        || code[0x51..0x5f]
            != [0x66, 0x0f, 0x2f, 0x80, 0x20, 0x0c, 0x00, 0x00, 0x0f, 0x83, 0xb5, 0x00, 0x00, 0x00]
    {
        return false;
    }
    let rel_w = i32::from_le_bytes([code[0x37], code[0x38], code[0x39], code[0x3a]]);
    if entry_addr.wrapping_add(0x3b).wrapping_add(rel_w as isize as usize) != write_bank_addr {
        return false;
    }
    // +0x114: cmp byte [rax+0xc29], r14b; je +0x1c2; cmp byte [rax+0xc2a], r14b; jne +0x1c2
    if code[0x114..0x12e]
        != [
            0x44, 0x38, 0xb0, 0x29, 0x0c, 0x00, 0x00, 0x0f, 0x84, 0xa1, 0x00, 0x00, 0x00, 0x44, 0x38,
            0xb0, 0x2a, 0x0c, 0x00, 0x00, 0x0f, 0x85, 0x94, 0x00, 0x00, 0x00,
        ]
    {
        return false;
    }
    // +0x1c2: 8b 05 <rel32> (mov eax, [rip + STATE_BUFFER_INDEX_READ])
    // +0x1c8: f2 0f 10 87 b8 04 00 00 (movsd xmm0, [rdi+0x4b8])
    if code[0x1c2..0x1c4] != [0x8b, 0x05]
        || code[0x1c8..0x1d0] != [0xf2, 0x0f, 0x10, 0x87, 0xb8, 0x04, 0x00, 0x00]
    {
        return false;
    }
    let rel_r = i32::from_le_bytes([code[0x1c4], code[0x1c5], code[0x1c6], code[0x1c7]]);
    if entry_addr.wrapping_add(0x1c8).wrapping_add(rel_r as isize as usize) != read_bank_addr {
        return false;
    }
    // +0x1f6: imul rdx, rax, 0x1a0; add rdx, rdi; comisd xmm0, [rdx+0x178]; jae +0x216
    // +0x216: cmp qword [rdi+0xf50], 0; setne al; mov [rdi+0xf58], al; add rsp, 0x60; pop rdi; ret
    code[0x1f6..0x20a]
        == [
            0x48, 0x69, 0xd0, 0xa0, 0x01, 0x00, 0x00, 0x48, 0x03, 0xd7, 0x66, 0x0f, 0x2f, 0x82, 0x78,
            0x01, 0x00, 0x00, 0x73, 0x0c,
        ]
        && code[0x216..0x22d]
            == [
                0x48, 0x83, 0xbf, 0x50, 0x0f, 0x00, 0x00, 0x00, 0x0f, 0x95, 0xc0, 0x88, 0x87, 0x58,
                0x0f, 0x00, 0x00, 0x48, 0x83, 0xc4, 0x60, 0x5f, 0xc3,
            ]
}

/// Check once per process whether X4's `QUEUE_WAYPOINT_EVENTS` matches the verified fast-path layout.
fn sync_fast_verified() -> bool {
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        false
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        let cached = SYNC_FAST_VERIFIED.load(Ordering::Relaxed);
        if cached != 0 {
            return cached == 2;
        }
        if image::base().is_null()
            || !image::mapped(pathing_manager::global::STATE_BUFFER_INDEX_WRITE.rva)
            || !image::mapped(pathing_manager::global::STATE_BUFFER_INDEX_READ.rva)
        {
            return false;
        }
        let entry = navigation_agent::function::QUEUE_WAYPOINT_EVENTS.entry();
        let mut code = [0u8; SYNC_VERIFY_LEN];
        let ok = !entry.is_null()
            && entry.read_slice(&mut code)
            && verify_queue_waypoint_events_bytes(
                &code,
                entry.value(),
                |addr| Address::new(addr).read::<f64>(),
                image::address(pathing_manager::global::STATE_BUFFER_INDEX_WRITE.rva).value(),
                image::address(pathing_manager::global::STATE_BUFFER_INDEX_READ.rva).value(),
            );
        SYNC_FAST_VERIFIED.store(if ok { 2 } else { 1 }, Ordering::Relaxed);
        ok
    }
}

/// Pass-invariant state hoisted once per key-stage chunk for direct Rust `path_pass` agent sync.
#[derive(Clone, Copy)]
pub struct SyncFast {
    /// Whether the inline fast check for `QUEUE_WAYPOINT_EVENTS` is verified and active.
    pub inline_sync: bool,
    /// Offset of `w_state + APPROACHING_WAYPOINT_TIME` (`0xad0 + W * 0x1a0 + 0x150`).
    pub write_eta_off: usize,
    /// Offset of `r_bank * 0x1a0 + 0x178`.
    pub read_time_off: usize,
    /// Resolved `QUEUE_WAYPOINT_EVENTS` (or test override) function pointer.
    pub sync_fn: PairFn,
}

impl SyncFast {
    /// Capture pass-invariant sync state once per `keys_range` chunk.
    pub fn capture() -> Self {
        let test_override = STATE.tests.agent.get();
        let sync_fn = test_override
            .unwrap_or_else(|| navigation_agent::function::QUEUE_WAYPOINT_EVENTS.as_c_fn::<PairFn>());
        if test_override.is_some() || !sync_fast_verified() {
            return Self { inline_sync: false, write_eta_off: 0, read_time_off: 0, sync_fn };
        }
        let w = image::load_value::<u32>(&pathing_manager::global::STATE_BUFFER_INDEX_WRITE);
        let r = image::load_value::<u32>(&pathing_manager::global::STATE_BUFFER_INDEX_READ);
        if w > 1 || r > 1 {
            return Self { inline_sync: false, write_eta_off: 0, read_time_off: 0, sync_fn };
        }
        let stride = pathing_state::BANK_SIZE as usize;
        Self {
            inline_sync: true,
            write_eta_off: navigation_agent::STATE_BANKS
                + w as usize * stride
                + pathing_state::APPROACHING_WAYPOINT_TIME,
            read_time_off: r as usize * stride + AGENT_BANK_TIME_178,
            sync_fn,
        }
    }

    /// Execute `QUEUE_WAYPOINT_EVENTS` with a bit-identical inline fast path for the ~99.9% no-event case.
    #[inline]
    pub fn run_sync(&self, agent: Address, list: Address) {
        if self.inline_sync {
            let eta = agent.offset(self.write_eta_off).load_plain::<f64>();
            let arrived = agent.offset(self.write_eta_off + 9).load_plain::<u8>();
            let notified = agent.offset(self.write_eta_off + 10).load_plain::<u8>();
            let t_4b8 = agent.offset(AGENT_TIME_4B8).load_plain::<f64>();
            let t_178 = agent.offset(self.read_time_off).load_plain::<f64>();
            // Exact NaN-safe match of x86 `comisd + jae` (`NaN` yields `false`, falling back to X4).
            if APPROACHING_LIMIT >= eta && (arrived == 0 || notified != 0) && t_4b8 >= t_178 {
                let flag = u8::from(agent.offset(AGENT_FIELD_F50).load_plain::<u64>() != 0);
                let at = agent.offset(AGENT_FLAG_F58);
                // X4MP_PIPE_FAR: a ship's line is not taken from the other cores to write what it holds
                if pipe_far::pass_mode() == 0 || at.load_plain::<u8>() != flag {
                    at.store_plain::<u8>(flag);
                }
                return;
            }
        }
        (self.sync_fn)(agent.as_c().cast::<c_void>(), list.as_c().cast::<c_void>());
    }
}

/// The agent's flight model is of kind 3 (its vtable's kind slot answers 3); false without a model.
#[inline]
fn is_kind3(agent: Address) -> bool {
    let model = agent.offset(MODEL).load_plain::<usize>();
    if model == 0 {
        return false;
    }
    let model = Address::new(model);
    let vtable = Address::new(model.load_plain::<usize>());
    let kind = Address::new(vtable.offset(MODEL_KIND_SLOT).load_plain::<usize>()).as_c_fn::<KindFn>();
    kind.is_some_and(|kind| kind(model.as_c().cast()) == KIND3)
}

/// Fast direct Rust entry from `path_parallel::keys_stage`, avoiding FFI calls, redundant `model`/`vtable`
/// loads, and indirect `GetKind()` vcalls for `LinearFlightControlModel` ships.
#[inline]
pub fn agent_fast(
    task_idx: u32,
    task: Address,
    agent: Address,
    batch_third: u8,
    known_linear: bool,
    sync: &SyncFast,
) {
    let kind3 = if known_linear { true } else { is_kind3(agent) };
    if kind3 != (batch_third != 0) {
        STATE.wrong.fetch_add(1, Ordering::SeqCst);
    }
    let list = task.offset(TASK_LIST);
    sync.run_sync(agent, list);
    if list.offset(LIST_SIZE).load_plain::<u64>() != 0 {
        record_event(task_idx);
    }
}

/// Task `task`'s agent: counted when its batch is not of its kind, then X4's sync (or the test's) into its list.
pub fn agent(task: Address) {
    let agent = Address::new(task.offset(offset_of!(Task, agent)).load_plain::<usize>());
    let batch = task.offset(offset_of!(Task, batch)).load_plain::<u16>();
    let third = c_api::job_at(u32::from(batch)).offset(offset_of!(Job, third)).load_plain::<u8>();
    if is_kind3(agent) != (third != 0) {
        STATE.wrong.fetch_add(1, Ordering::SeqCst);
    }
    let sync = STATE
        .tests
        .agent
        .get()
        .unwrap_or_else(|| navigation_agent::function::QUEUE_WAYPOINT_EVENTS.as_c_fn::<PairFn>());
    let list = task.offset(TASK_LIST);
    sync(agent.as_c().cast::<c_void>(), list.as_c().cast::<c_void>());
    if list.offset(LIST_SIZE).load_plain::<u64>() != 0 {
        // Compute task index from `tasks_base` if inside the table.
        let base = c_api::tasks_table().value();
        let addr = task.value();
        if addr >= base && (addr - base).is_multiple_of(size_of::<Task>()) {
            record_event(((addr - base) / size_of::<Task>()) as u32);
        }
    }
}

/// The calling thread's game time made the pass's (X4's thread block set up first: a thread X4 never set up would do
/// it inside the sync and lose the time); the time it had into `saved`. False: no thread block.
pub fn stage_enter(saved: Address) -> bool {
    let tls = c_api::tls_here();
    if tls.is_null() {
        return false;
    }
    if !c_api::tls_overridden()
        && tls.offset(thread_state::INITIALIZED).load_plain::<u8>() == 0
        && let Some(init) = image::address(thread::rva::STATE_INIT).as_c_fn::<InitFn>()
    {
        init();
    }
    let time = tls.offset(thread_state::GAME_TIME);
    saved.store_plain::<u64>(time.load_plain::<u64>());
    time.store_plain::<f64>(STATE.time.get());
    true
}

/// The calling thread's game time back to `saved`.
pub fn stage_leave(saved: u64) {
    let tls = c_api::tls_here();
    if !tls.is_null() {
        tls.offset(thread_state::GAME_TIME).store_plain::<u64>(saved);
    }
}

#[cfg(test)]
mod tests {
    use core::ffi::c_void;
    use core::sync::atomic::{AtomicU32, Ordering};

    use x4::Address;

    use super::{
        AGENT_BANK_TIME_178, AGENT_FIELD_F50, AGENT_FLAG_F58, AGENT_TIME_4B8, APPROACHING_LIMIT,
        SYNC_VERIFY_LEN, SyncFast, verify_queue_waypoint_events_bytes,
    };

    static FALLBACK_CALLS: AtomicU32 = AtomicU32::new(0);

    extern "C" fn mock_sync(_agent: *mut c_void, _list: *mut c_void) {
        FALLBACK_CALLS.fetch_add(1, Ordering::Relaxed);
    }

    /// Inline `QUEUE_WAYPOINT_EVENTS` fast path handles no-event agents bit-identically and falls back on any event.
    #[test]
    fn sync_fast_handles_no_event_and_falls_back_on_triggers() {
        let mut agent = [0u8; 0x1000];
        let sync = SyncFast {
            inline_sync: true,
            write_eta_off: 0xc20,
            read_time_off: AGENT_BANK_TIME_178,
            sync_fn: mock_sync,
        };
        // No-event baseline: eta = -1.0 (<= -0.9999), arrived = 0, t_4b8 = 10.0 >= t_178 = 5.0, +0xf50 = 1.
        agent[0xc20..0xc28].copy_from_slice(&(-1.0f64).to_le_bytes());
        agent[0xc29] = 0;
        agent[0xc2a] = 0;
        agent[AGENT_TIME_4B8..AGENT_TIME_4B8 + 8].copy_from_slice(&10.0f64.to_le_bytes());
        agent[AGENT_BANK_TIME_178..AGENT_BANK_TIME_178 + 8].copy_from_slice(&5.0f64.to_le_bytes());
        agent[AGENT_FIELD_F50..AGENT_FIELD_F50 + 8].copy_from_slice(&0x1234u64.to_le_bytes());
        agent[AGENT_FLAG_F58] = 0;

        FALLBACK_CALLS.store(0, Ordering::Relaxed);
        let a = Address::new(agent.as_ptr() as usize);
        sync.run_sync(a, Address::NULL);
        assert_eq!(FALLBACK_CALLS.load(Ordering::Relaxed), 0);
        assert_eq!(agent[AGENT_FLAG_F58], 1);

        // Zero +0xf50 clears +0xf58.
        agent[AGENT_FIELD_F50..AGENT_FIELD_F50 + 8].copy_from_slice(&0u64.to_le_bytes());
        sync.run_sync(a, Address::NULL);
        assert_eq!(FALLBACK_CALLS.load(Ordering::Relaxed), 0);
        assert_eq!(agent[AGENT_FLAG_F58], 0);

        // Trigger 1: eta > -0.9999 (or NaN) -> fallback.
        agent[0xc20..0xc28].copy_from_slice(&0.5f64.to_le_bytes());
        sync.run_sync(a, Address::NULL);
        assert_eq!(FALLBACK_CALLS.load(Ordering::Relaxed), 1);
        agent[0xc20..0xc28].copy_from_slice(&f64::NAN.to_le_bytes());
        sync.run_sync(a, Address::NULL);
        assert_eq!(FALLBACK_CALLS.load(Ordering::Relaxed), 2);
        agent[0xc20..0xc28].copy_from_slice(&(-1.0f64).to_le_bytes());

        // Trigger 2: arrived != 0 && notified == 0 -> fallback; arrived != 0 && notified != 0 -> fast path.
        agent[0xc29] = 1;
        agent[0xc2a] = 0;
        sync.run_sync(a, Address::NULL);
        assert_eq!(FALLBACK_CALLS.load(Ordering::Relaxed), 3);
        agent[0xc2a] = 1;
        sync.run_sync(a, Address::NULL);
        assert_eq!(FALLBACK_CALLS.load(Ordering::Relaxed), 3);
        agent[0xc29] = 0;
        agent[0xc2a] = 0;

        // Trigger 3: t_4b8 < t_178 (or NaN) -> fallback.
        agent[AGENT_TIME_4B8..AGENT_TIME_4B8 + 8].copy_from_slice(&4.0f64.to_le_bytes());
        sync.run_sync(a, Address::NULL);
        assert_eq!(FALLBACK_CALLS.load(Ordering::Relaxed), 4);
    }

    /// `verify_queue_waypoint_events_bytes` accepts X4 634655 opcodes and rejects mismatched globals/bytes.
    #[test]
    fn verify_queue_waypoint_events_checks_opcodes_and_globals() {
        let entry = 0x140e8_f140usize;
        let const_addr = 0x142cb_f108usize;
        let write_bank = 0x142f4_b6f4usize;
        let read_bank = 0x1438f_4eecusize;

        let mut code = [0u8; SYNC_VERIFY_LEN];
        code[0x08..0x0c].copy_from_slice(&[0xf2, 0x0f, 0x10, 0x05]);
        code[0x0c..0x10].copy_from_slice(&((const_addr as isize - (entry + 0x10) as isize) as i32).to_le_bytes());
        code[0x35..0x37].copy_from_slice(&[0x8b, 0x05]);
        code[0x37..0x3b].copy_from_slice(&((write_bank as isize - (entry + 0x3b) as isize) as i32).to_le_bytes());
        code[0x3b..0x42].copy_from_slice(&[0x48, 0x69, 0xc0, 0xa0, 0x01, 0x00, 0x00]);
        code[0x48..0x4b].copy_from_slice(&[0x48, 0x03, 0xc1]);
        code[0x51..0x5f].copy_from_slice(&[
            0x66, 0x0f, 0x2f, 0x80, 0x20, 0x0c, 0x00, 0x00, 0x0f, 0x83, 0xb5, 0x00, 0x00, 0x00,
        ]);
        code[0x114..0x12e].copy_from_slice(&[
            0x44, 0x38, 0xb0, 0x29, 0x0c, 0x00, 0x00, 0x0f, 0x84, 0xa1, 0x00, 0x00, 0x00, 0x44, 0x38,
            0xb0, 0x2a, 0x0c, 0x00, 0x00, 0x0f, 0x85, 0x94, 0x00, 0x00, 0x00,
        ]);
        code[0x1c2..0x1c4].copy_from_slice(&[0x8b, 0x05]);
        code[0x1c4..0x1c8].copy_from_slice(&((read_bank as isize - (entry + 0x1c8) as isize) as i32).to_le_bytes());
        code[0x1c8..0x1d0].copy_from_slice(&[0xf2, 0x0f, 0x10, 0x87, 0xb8, 0x04, 0x00, 0x00]);
        code[0x1f6..0x20a].copy_from_slice(&[
            0x48, 0x69, 0xd0, 0xa0, 0x01, 0x00, 0x00, 0x48, 0x03, 0xd7, 0x66, 0x0f, 0x2f, 0x82, 0x78,
            0x01, 0x00, 0x00, 0x73, 0x0c,
        ]);
        code[0x216..0x22d].copy_from_slice(&[
            0x48, 0x83, 0xbf, 0x50, 0x0f, 0x00, 0x00, 0x00, 0x0f, 0x95, 0xc0, 0x88, 0x87, 0x58, 0x0f,
            0x00, 0x00, 0x48, 0x83, 0xc4, 0x60, 0x5f, 0xc3,
        ]);

        assert!(verify_queue_waypoint_events_bytes(
            &code,
            entry,
            |addr| (addr == const_addr).then_some(APPROACHING_LIMIT),
            write_bank,
            read_bank
        ));
        assert!(!verify_queue_waypoint_events_bytes(
            &code,
            entry,
            |_| Some(-1.0),
            write_bank,
            read_bank
        ));
        assert!(!verify_queue_waypoint_events_bytes(
            &code,
            entry,
            |_| Some(APPROACHING_LIMIT),
            write_bank + 4,
            read_bank
        ));
    }
}

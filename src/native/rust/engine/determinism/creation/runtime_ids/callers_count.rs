//! The caller table (RUNTIME_IDS_CALLER): one entry per (phase, thread class, route, X4 return addresses[, cue]),
//! counted; a key's low 32 bits are the key= of the caller and tick rows.
use x4::Ordering;
use x4::c::c_char;
use x4::lockstep;

use super::state::STATE;
use super::types::{CALLERS, CALLERS_LATE, CUE, Caller, FRAMES, ROUTE_SHARED};

/// The bit a cue character's place starts at in the key's mix.
const CUE_PLACE_SHIFT: u32 = 40;

/// A caller's key (C's rid_caller_hash); `cue` is the name's bytes before its NUL, at most CUE.
#[inline]
pub fn caller_hash(frames: &[u32; FRAMES], phase: u32, thread: u32, route: u32, cue: Option<&[u8]>) -> u64 {
    let mut hash = lockstep::mix((u64::from(phase) << 16) | (u64::from(route) << 8) | u64::from(thread));
    for &frame in frames {
        hash = lockstep::mix(hash ^ u64::from(frame));
    }
    if let Some(cue) = cue {
        for (i, &byte) in cue.iter().take(CUE).enumerate() {
            hash = lockstep::mix(hash ^ u64::from(byte) ^ (((i + 1) as u64) << CUE_PLACE_SHIFT));
        }
    }
    hash
}

/// Write a new stack and its cue with the same padding as C.
fn store(
    c: &Caller,
    hash: u64,
    frames: &[u32; FRAMES],
    phase: u32,
    thread: u32,
    route: u32,
    cue: Option<&[u8]>,
) {
    c.hash.set(hash);
    c.phase.set(phase as u8);
    c.thread.set(thread as u8);
    c.route.set(route as u8);
    c.frames.set(*frames);
    c.count.set(1);
    let mut name = c.cue.get();
    name[0] = 0;
    if let Some(cue) = cue {
        // strncpy of CUE - 1 bytes: the name, then zeros; the last byte always 0.
        name = [0; CUE];
        for (to, &byte) in name.iter_mut().zip(cue.iter().take(CUE - 1)) {
            *to = byte as c_char;
        }
    }
    c.cue.set(name);
}

/// Use different hash bits from those used for the main table.
fn late_bucket(hash: u64) -> usize {
    (hash >> 32) as usize & (CALLERS_LATE - 1)
}

/// A shared stack can identify a split. A local stack must leave that evidence intact.
fn can_replace(entry: &Caller, route: u32) -> bool {
    entry.count.get() == 0 || u32::from(entry.route.get()) != ROUTE_SHARED || route == ROUTE_SHARED
}

/// Count one allocation under its key and return that key; a full half of the table counts an overflow.
fn caller_add_returning_hash(
    frames: &[u32; FRAMES],
    phase: u32,
    thread: u32,
    route: u32,
    cue: Option<&[u8]>,
) -> u64 {
    let hash = caller_hash(frames, phase, thread, route, cue);
    let done = STATE.callers_lock.with_exclusive(|| {
        let mut at = hash as usize & (CALLERS - 1);
        for _ in 0..CALLERS {
            let c = &STATE.callers[at];
            if c.count.get() == 0 {
                if STATE.caller_count.get() as usize >= CALLERS / 2 {
                    break;
                }
                store(c, hash, frames, phase, thread, route, cue);
                STATE.caller_count.set(STATE.caller_count.get() + 1);
                return true;
            }
            if c.hash.get() == hash {
                c.count.set(c.count.get() + 1);
                return true;
            }
            at = (at + 1) & (CALLERS - 1);
        }
        let late = &STATE.callers_late[late_bucket(hash)];
        if late.count.get() != 0 && late.hash.get() == hash {
            late.count.set(late.count.get() + 1);
        } else if can_replace(late, route) {
            if late.count.get() != 0 {
                STATE.caller_late_replaced.set(STATE.caller_late_replaced.get() + 1);
            } else {
                STATE.caller_late_count.set(STATE.caller_late_count.get() + 1);
            }
            store(late, hash, frames, phase, thread, route, cue);
        }
        false
    });
    if !done {
        STATE.caller_overflow.fetch_add(1, Ordering::SeqCst);
    }
    hash
}

/// Count one allocation under its key; a full half of the table counts an overflow (C's rid_caller_add_cue).
pub fn caller_add(frames: &[u32; FRAMES], phase: u32, thread: u32, route: u32, cue: Option<&[u8]>) {
    let _ = caller_add_returning_hash(frames, phase, thread, route, cue);
}

/// Count an allocation with these frames (the first FRAMES, zero-padded) and answer its key (C's
/// rid_note_caller_cue).
pub fn note_caller(frames: &[u32], route: u32, thread: u32, cue: Option<&[u8]>) -> u64 {
    let mut row = [0u32; FRAMES];
    let n = frames.len().min(FRAMES);
    row[..n].copy_from_slice(&frames[..n]);
    caller_add_returning_hash(&row, u32::from(STATE.sealed.get() != 0), thread, route, cue)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A UI or view allocation cannot replace a shared caller in a full table.
    #[test]
    fn local_stacks_preserve_shared_callers_in_the_same_bucket() {
        use super::super::types::{ROUTE_UI, ROUTE_VIEW};
        let c = Caller::new();
        assert!(can_replace(&c, ROUTE_UI));
        store(&c, 1, &[4; FRAMES], 1, 0, ROUTE_SHARED, None);
        assert!(!can_replace(&c, ROUTE_UI));
        assert!(!can_replace(&c, ROUTE_VIEW));
        assert!(can_replace(&c, ROUTE_SHARED));
        c.route.set(ROUTE_VIEW as u8);
        assert!(can_replace(&c, ROUTE_SHARED));
        assert!(can_replace(&c, ROUTE_UI));
    }

    /// The upper bits choose the late bucket independently of the row key.
    #[test]
    fn late_keys_use_the_high_word() {
        assert_eq!(late_bucket(0x0001_29ab_cdef_1234), 0xab);
        assert_eq!(late_bucket(0x0000_00ab_0000_0000), 0xab);
        let c = Caller::new();
        store(&c, 1, &[4; FRAMES], 1, 0, 0, Some(b"cue"));
        assert_eq!(c.cue.get()[0], b'c' as c_char);
        store(&c, 2, &[7; FRAMES], 1, 0, 0, None);
        assert_eq!(c.cue.get()[0], 0);
        assert_eq!(c.frames.get(), [7; FRAMES]);
        assert_eq!(c.hash.get(), 2);
    }

    /// Microbenchmark `routes_resolve::table_route` and `note_caller` over 10,000 realistic 12-frame MoveWorker stacks.
    #[test]
    fn ws_b_bench_runtime_ids_hot() {
        extern crate std;
        use x4::os;

        use super::super::routes_resolve;

        let frames: [u32; 12] = [
            0x0041_2340,
            0x0052_8810,
            0x0063_1004,
            0x0074_0220,
            0x0085_4410,
            0x0096_7720,
            0x00a1_1100,
            0x00b2_2200,
            0x00c3_3300,
            0x00d4_4400,
            0x00e5_5500,
            0x00f6_6600,
        ];
        let freq = os::performance_frequency() as f64;
        let n = 10_000usize;
        let mut r_sink = 0u32;
        let t0 = os::performance_counter();
        for i in 0..n {
            let mut f = frames;
            f[0] = frames[0].wrapping_add((i & 15) as u32);
            r_sink ^= routes_resolve::table_route(&f);
        }
        let t1 = os::performance_counter();
        let site_ns = (t1 - t0) as f64 * 1e9 / freq;
        assert_eq!(r_sink, 0);

        let mut h_sink = 0u64;
        let t2 = os::performance_counter();
        for i in 0..n {
            let mut f = frames;
            f[0] = frames[0].wrapping_add((i & 15) as u32);
            h_sink ^= note_caller(&f, ROUTE_SHARED, 1, None);
        }
        let t3 = os::performance_counter();
        let note_ns = (t3 - t2) as f64 * 1e9 / freq;
        assert_ne!(h_sink, 0);
        std::println!(
            "WS_B_BENCH runtime_ids_10k: table_route={:.0}ns ({:.1}ns/call) note_caller={:.0}ns ({:.1}ns/call)",
            site_ns,
            site_ns / n as f64,
            note_ns,
            note_ns / n as f64,
        );
    }
}

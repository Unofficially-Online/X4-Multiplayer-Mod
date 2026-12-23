//! The caller table (RUNTIME_IDS_CALLER): one entry per (phase, thread class, route, X4 return addresses[, cue]),
//! counted; a key's low 32 bits are the key= of the caller and tick rows.
use x4::Ordering;
use x4::c::c_char;

use super::c_api;
use super::state::STATE;
use super::types::{CALLERS, CALLERS_LATE, CUE, Caller, FRAMES, ROUTE_SHARED};

/// The bit a cue character's place starts at in the key's mix.
const CUE_PLACE_SHIFT: u32 = 40;

/// A caller's key (C's rid_caller_hash); `cue` is the name's bytes before its NUL, at most CUE.
pub fn caller_hash(frames: &[u32; FRAMES], phase: u32, thread: u32, route: u32, cue: Option<&[u8]>) -> u64 {
    let mut hash =
        c_api::lockstep_mix((u64::from(phase) << 16) | (u64::from(route) << 8) | u64::from(thread));
    for &frame in frames {
        hash = c_api::lockstep_mix(hash ^ u64::from(frame));
    }
    if let Some(cue) = cue {
        for (i, &byte) in cue.iter().take(CUE).enumerate() {
            hash = c_api::lockstep_mix(hash ^ u64::from(byte) ^ (((i + 1) as u64) << CUE_PLACE_SHIFT));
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
}

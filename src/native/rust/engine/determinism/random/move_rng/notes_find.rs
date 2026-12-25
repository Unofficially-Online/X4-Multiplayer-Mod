//! The clock's notes: a 4096-slot table probed 16 deep from a hash of body and motion; a note held under a body's
//! runtime key moves to its portable ID (C's bclk_motion_key, bclk_entry, bclk_find).
use x4::Ordering;

use super::c_api;
use super::state::STATE;
use super::types::{ENTRIES, Entry, GOLDEN, PROBES};

/// A new play of the body: the notes a join brought for it are the session's past and go; their numbers mean other
/// clips here (C's bclk_carry_end).
pub fn carried_end(npc: u64) {
    if STATE.clock.carried_left.get() == 0 {
        return;
    }
    let entries = &STATE.clock.entries;
    let alt = c_api::body_alt();
    for at in 0..ENTRIES {
        let e = entries.at(at);
        if e.used != 0 && e.carried != 0 && (e.id == npc || (alt != 0 && e.id == alt)) {
            entries.set_at(at, Entry { used: 0, ..e });
        }
    }
}

/// The motion's key: its 24-bit index and its type byte (C's bclk_motion_key; also the character's key).
pub fn motion_key(motion: u64) -> u32 {
    (motion & 0xff_ffff) as u32 | (((motion >> 32) & 0xff) as u32) << 24
}

/// The note of a body and motion as a slot index; with `make` a slot is taken (the first free of the probes,
/// else the one with the earliest start) and reset. None: not found and not made.
pub fn entry_find(id: u64, motion: u32, make: bool) -> Option<usize> {
    let entries = &STATE.clock.entries;
    let first =
        c_api::lockstep_mix(id ^ u64::from(motion).wrapping_mul(GOLDEN)) as u32 as usize & (ENTRIES - 1);
    let mut oldest: Option<usize> = None;
    for n in 0..PROBES {
        let at = (first + n) & (ENTRIES - 1);
        let e = entries.at(at);
        if e.used != 0 && e.id == id && e.motion == motion {
            return Some(at);
        }
        if make {
            let take = match oldest {
                None => true,
                Some(o) => {
                    let old = entries.at(o);
                    e.used == 0 || (old.used != 0 && e.start < old.start)
                }
            };
            if take {
                oldest = Some(at);
            }
        }
    }
    if !make {
        return None;
    }
    let at = oldest.expect("a probe slot");
    entries.set_at(at, Entry { id, motion, used: 1, start: 0.0, whole: -1.0, ..Entry::ZERO });
    Some(at)
}

/// The note of the body whose Move runs; a note under its runtime key moves to `npc` first (C's bclk_find).
pub fn note_find(npc: u64, motion: u32) -> Option<usize> {
    let entries = &STATE.clock.entries;
    let found = entry_find(npc, motion, false);
    let alt = c_api::body_alt();
    if found.is_some() || alt == 0 || alt == npc {
        return found;
    }
    let old = entry_find(alt, motion, false)?;
    let copy = entries.at(old);
    entries.set_at(old, Entry { used: 0, ..copy });
    let at = entry_find(npc, motion, true).expect("made");
    entries.set_at(at, Entry { id: npc, used: 1, ..copy });
    STATE.clock.rekeyed.fetch_add(1, Ordering::SeqCst);
    Some(at)
}

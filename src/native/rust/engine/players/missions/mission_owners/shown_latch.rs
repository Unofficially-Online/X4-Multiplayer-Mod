//! What a scene shown to one player starts elsewhere: X4 hands a scene's talk to a library's cue and that to a
//! root instance of another script (LIB_Dialog, NPC_UseCases), whose lines come in later frames. Those frames show
//! and say what the scene does. Presentation only, for players 1 to 8 alike: no scope, no claim.
use x4::data::cue;
use x4::{Address, Cell};

use super::c_api::{self, sample_u64};
use super::owners_find::{is_cue_at, slot_of};
use super::state::{STATE, count};
use super::trees_latch::shown_script;
use super::types::DEPTH;

/// Root instances remembered; the one not asked for the longest goes first. A scene of 24 spoken lines makes 40.
const MADE: usize = 64;

/// The root instances made while a frame showed for one player.
pub struct Talks {
    /// Their runtime IDs, 0 free.
    ids: Cell<[u64; MADE]>,
    /// The player each shows for.
    slots: Cell<[u32; MADE]>,
    /// When each was noted or found last (the count below).
    asked: Cell<[u64; MADE]>,
    /// Counts every note and every find.
    clock: Cell<u64>,
}

impl Talks {
    /// None yet.
    pub const fn new() -> Self {
        Self {
            ids: Cell::new([0; MADE]),
            slots: Cell::new([0; MADE]),
            asked: Cell::new([0; MADE]),
            clock: Cell::new(0),
        }
    }

    /// A new world has none.
    pub fn reset(&self) {
        self.ids.fill(0);
        self.slots.fill(0);
        self.asked.fill(0);
        self.clock.set(0);
    }

    /// Place `i` was asked for now.
    fn touch(&self, i: usize) {
        let now = self.clock.get() + 1;
        self.clock.set(now);
        self.asked.set_at(i, now);
    }

    /// Instance `id` shows for `slot`.
    fn note(&self, id: u64, slot: u32) {
        let known = (0..MADE).find(|&i| self.ids.at(i) == id);
        let i = known.or_else(|| (0..MADE).min_by_key(|&i| self.asked.at(i))).unwrap_or(0);
        self.ids.set_at(i, id);
        self.slots.set_at(i, slot);
        self.touch(i);
    }

    /// The player instance `id` shows for, 0 none. A talk that goes on stays known, however much the scene makes.
    fn slot(&self, id: u64) -> u32 {
        if id == 0 || self.clock.get() == 0 {
            return 0;
        }
        (0..MADE).find(|&i| self.ids.at(i) == id).map_or(0, |i| {
            self.touch(i);
            self.slots.at(i)
        })
    }
}

/// A root instance nobody owns, made inside a frame that shows for one player, shows for that player.
pub fn made(instance: Address) {
    let slot = STATE.shown_slot.get();
    if STATE.shown_depth.get() == 0 || slot == 0 || c_api::scope_slot() != 0 || slot_of(instance) != 0 {
        return;
    }
    if let Some(id) = sample_u64(instance.offset(cue::ID)).filter(|&id| id != 0) {
        STATE.talks.note(id, slot);
        count(&STATE.counts.talks_made);
    }
}

/// The player a frame of this cue shows for, 0 none: the cue's or its nearest ancestor's script is shown to a
/// player, or that ancestor was made in a frame that showed for one.
pub fn slot_shown(cue_at: Address) -> u32 {
    if (STATE.shown_count.get() == 0 && STATE.talks.clock.get() == 0) || !is_cue_at(cue_at) {
        return 0;
    }
    let mut at = cue_at;
    for up in 0..DEPTH {
        let mut slot = shown_script(at);
        if slot == 0 {
            slot = sample_u64(at.offset(cue::ID)).map_or(0, |id| STATE.talks.slot(id));
            if slot != 0 {
                count(&STATE.counts.talk_frames);
            }
        } else if up != 0 {
            count(&STATE.counts.talk_frames);
        }
        if slot != 0 {
            return slot;
        }
        at = match sample_u64(at.offset(cue::PARENT)) {
            Some(parent) if parent != 0 => Address::new(parent as usize),
            _ => return 0,
        };
    }
    0
}

/// The list of made instances alone; the frames' rule is in the C tests of the module.
#[cfg(test)]
mod tests {
    use super::{MADE, Talks};

    /// The one not asked for the longest goes first; noted again it changes its player in place.
    #[test]
    fn longest_unasked_goes_first() {
        let talks = Talks::new();
        assert_eq!(talks.slot(7), 0);
        talks.note(7, 2);
        talks.note(9, 8);
        assert_eq!((talks.slot(7), talks.slot(9), talks.slot(0)), (2, 8, 0));
        talks.note(7, 1);
        assert_eq!(talks.slot(7), 1);
        // The talk (7) is asked for with every line: it stays, whatever the scene makes beside it.
        for id in 100..100 + 3 * MADE as u64 {
            talks.note(id, 3);
            assert_eq!(talks.slot(7), 1);
        }
        assert_eq!((talks.slot(9), talks.slot(100)), (0, 0));
        assert_eq!(talks.slot(99 + 3 * MADE as u64), 3);
        talks.reset();
        assert_eq!(talks.slot(7), 0);
    }
}

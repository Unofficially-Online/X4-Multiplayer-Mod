//! What the scripts of this PC's sectors ask X4 to make: told to every PC, and until the record is done nobody asks for the
//! same twice.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Cell, gate};

use super::events::count;
use super::lacks;
use super::records::{self, FLEET, Numbers, WANTED};
use crate::determinism::attention::view_points;

/// Asks on their way, at most.
const ROOM: usize = 64;
/// Records that stay free for the ships and the sectors themselves.
const SPARE: usize = 256;
/// Which number of a record says whose the ship was, when it takes something from one (`hands`).
pub(super) const FROM: usize = 4;
/// Which number of a record tells two asks of one step apart.
pub(super) const SERIAL: usize = 5;

/// What this PC told and has not done yet.
pub(super) struct UnderWay([Cell<(u8, Numbers)>; ROOM]);

impl UnderWay {
    /// The kind of a free place.
    const FREE: u8 = 0;

    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new((Self::FREE, [0; records::NUMBERS])) }; ROOM])
    }

    /// The same was told already: a script asks for it again. Only ships of a job are two when two are asked for in one
    /// step.
    pub(super) fn has(&self, kind: u8, numbers: &Numbers) -> bool {
        let is_two = matches!(kind, WANTED | FLEET);
        self.0.iter().map(Cell::get).any(|(own, told)| {
            own == kind && told[..2] == numbers[..2] && !(is_two && told[lacks::STEP] == numbers[lacks::STEP])
        })
    }

    /// It is told now. False: no room.
    pub(super) fn add(&self, kind: u8, numbers: &Numbers) -> bool {
        let free = self.0.iter().find(|own| own.get().0 == Self::FREE);
        free.inspect(|own| own.set((kind, *numbers))).is_some()
    }

    /// It is done.
    pub(super) fn done(&self, kind: u8, numbers: &Numbers) {
        if let Some(own) = self.0.iter().find(|own| own.get() == (kind, *numbers)) {
            own.set((Self::FREE, [0; records::NUMBERS]));
        }
    }

    /// None any longer.
    fn clear(&self) {
        for own in &self.0 {
            own.set((Self::FREE, [0; records::NUMBERS]));
        }
    }
}

/// The numbers of an ask for `what` told in step `tick`, the `serial`-th.
pub(super) fn told([a, b, c, d]: [u64; 4], serial: u64, tick: u64) -> Numbers {
    let mut own = [a, b, c, d, 0, 0, 0, 0];
    (own[SERIAL], own[lacks::STEP]) = (serial, tick);
    own
}

/// The asks of one part.
pub(super) struct Asks {
    /// Those on their way.
    under_way: UnderWay,
    /// Those this PC has done.
    did: lacks::Did<{ lacks::CHANGES }>,
    /// Told by this PC.
    pub(super) told: AtomicU64,
    /// Asked again while the first was on its way: not told.
    pub(super) late: AtomicU64,
    /// About something only this PC has: not told.
    pub(super) strangers: AtomicU64,
    /// No room for it: not told.
    pub(super) unsent: AtomicU64,
    /// Records done, the same on every PC;
    pub(super) done: AtomicU64,
    /// records that made nothing, the same on every PC.
    pub(super) void: AtomicU64,
    /// Another PC made nothing where this one did. More than 0: out of step.
    pub(super) apart: AtomicU64,
}

impl Asks {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            under_way: UnderWay::new(),
            did: lacks::Did::new(),
            told: AtomicU64::new(0),
            late: AtomicU64::new(0),
            strangers: AtomicU64::new(0),
            unsent: AtomicU64::new(0),
            done: AtomicU64::new(0),
            void: AtomicU64::new(0),
            apart: AtomicU64::new(0),
        }
    }

    /// Another session begins.
    pub(super) fn forget(&self) {
        self.apart.store(0, Relaxed);
        self.under_way.clear();
        self.did.clear();
    }

    /// A script of this PC asks for `what`; None: not everybody can be told what it is.
    pub(super) fn ask(&self, kind: u8, what: Option<[u64; 4]>) {
        self.ask_from(kind, what, 0);
    }

    /// The same for what takes something from a ship of `whose` (`hands::whose`).
    pub(super) fn ask_from(&self, kind: u8, what: Option<[u64; 4]>, whose: u64) {
        let Some(what) = what else {
            return count(&self.strangers);
        };
        let mut numbers = told(what, self.told.load(Relaxed) + 1, gate::tick());
        numbers[FROM] = whose;
        if self.under_way.has(kind, &numbers) {
            return count(&self.late);
        }
        let is_told =
            records::free() > SPARE && self.under_way.add(kind, &numbers) && records::tell(kind, &numbers);
        count(if is_told { &self.told } else { &self.unsent });
    }

    /// Every PC, in the step of the record that `slot` told: `run` makes what was asked for. False: there was nothing to
    /// make it for, and that is told, so that a PC that made it knows.
    pub(super) fn go(&self, slot: u32, kind: u8, numbers: &Numbers, run: impl FnOnce(&Numbers) -> bool) {
        let own = lacks::what(slot, numbers);
        let tick = numbers[lacks::STEP];
        if lacks::is_lacking(numbers) {
            if self.did.has(own, tick) {
                count(&self.apart);
            }
            return;
        }
        count(&self.done);
        if slot == view_points::local_slot_now() {
            self.under_way.done(kind, numbers);
        }
        if run(numbers) {
            return self.did.add(own, tick);
        }
        count(&self.void);
        // Also when this PC's own script asked: one too few is not made good by a turn.
        lacks::tell(kind, (slot, numbers), false);
    }
}

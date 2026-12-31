//! What a record changes may not be there in its step. Mostly it has died meanwhile, and on every PC. But when one PC alone
//! does not have it, the others change it, and from then on the PCs part and nobody says so. A PC that lacks something
//! can not tell the two apart. So it tells every PC that it could not do the change (the same kind of record, marked), and
//! one that has done it counts it as lost, by the name of the part (`leave::lost_by_part`). The one who asked for the change
//! keeps silent: what is gone from its own sector goes from the others' with the next turn (`turns`).
//! What is lost never ends a session: a Resync would be impossible exactly when one is needed (measured 25 Dec, m69q-host:
//! the host's session ended while its Resync waited). From the first loss on this PC's word of each step is another one than
//! everybody else's (tools/dev/native_gate_probe.lua, `sector_lost`), so that the game is out of step as after an unequal
//! comparison: the same line, and the host's Resync.
//! What was done is remembered by who told it and all the record says (`what`). Two PCs can tell the same of a ship in one
//! step: one record was done by all, the ship died, and the other one, which nobody could do then, was taken for the first
//! (MEASURED, m67q-host at 1,978: both PCs stopped by it, also the one that could not do it).
//! X4 ends a thing and still finds it by its number while anybody holds it, on each PC some other number of steps. What a record
//! changes on such a thing is not remembered as done (`Did::add_to`): it is gone soon, and who has it no longer lacks nothing.
//! MEASURED (row153-0562-seta, 2,652): a building drone ended in 2,591 on both PCs, X4 had it to 2,596 on its owner's and to 2,592
//! on the other; a new leader for it came in between, was done on the owner's PC alone and put the game out of step. That X4 had
//! ended it on the owner's PC by then is INFERENCE. `sown_ld_ended` counts these, each PC's own.
//! Not covered: a PC on which the thing still lives while another one has lost it already.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Cell, lockstep, registry};

use super::records::{self, Numbers};
use super::{leave, turns};
use crate::determinism::attention::view_points;

/// Which number of a record says that its teller could not do the change it repeats.
const LACKS: usize = 6;
/// Above so many of its bits: the slot that told the change.
const WHOSE: u32 = 8;
/// The random word's domain of `what`, "X4LCHANG".
const DOMAIN: u64 = 0x5834_4c43_4841_4e47;
/// `LACKS`: X4 did not do it, which only the part itself can judge (`refused`).
const REFUSED: u64 = 2;
/// A test's session stops when more changes than this are lost. Unset: it never does.
const SWITCH: &CStr = c"X4MP_SECTOR_LOST";
/// How many changes a part remembers: more than are done in the steps such a record is on its way.
pub(super) const CHANGES: usize = 256;

/// The last `N` changes this PC has done.
pub(super) struct Did<const N: usize> {
    /// What was done (`what`, or an object alone), and the step it was told in.
    all: [Cell<(u64, u64)>; N],
    /// How many there were.
    count: AtomicUsize,
}

impl<const N: usize> Did<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new((0, 0)) }; N], count: AtomicUsize::new(0) }
    }

    /// `what`, told in step `tick`, is done.
    pub(super) fn add(&self, what: u64, tick: u64) {
        let count = self.count.fetch_add(1, Relaxed);
        self.all[count % N].set((what, tick));
    }

    /// `what`, told in step `tick`, is done to `thing`, unless X4 has ended that.
    pub(super) fn add_to(&self, what: u64, tick: u64, thing: Address) {
        if is_over(thing) {
            return;
        }
        self.add(what, tick);
    }

    /// It is one of them.
    pub(super) fn has(&self, what: u64, tick: u64) -> bool {
        let count = self.count.load(Relaxed).min(N);
        self.all[..count].iter().any(|own| own.get() == (what, tick))
    }

    /// `what`, told in step `tick`, is none of them any longer.
    pub(super) fn lets_go(&self, what: u64, tick: u64) {
        self.all.iter().filter(|own| own.get() == (what, tick)).for_each(|own| own.set((u64::MAX, u64::MAX)));
    }

    /// None.
    pub(super) fn clear(&self) {
        self.count.store(0, Relaxed);
    }
}

/// Changes for things X4 had ended here and still found.
static ENDED: AtomicU64 = AtomicU64::new(0);

/// X4 has ended `thing`, which a record is to change, and still finds it: that is counted.
pub(super) fn is_over(thing: Address) -> bool {
    let is_over = registry::is_dead(thing);
    ENDED.fetch_add(is_over.into(), Relaxed);
    is_over
}

/// See `ENDED`.
pub(super) fn ended() -> u64 {
    ENDED.load(Relaxed)
}

/// See `SWITCH`; `NEVER`: unset.
static MAY_BE: AtomicU64 = AtomicU64::new(NEVER);
/// More than can be lost.
const NEVER: u64 = u64::MAX;

/// Another session begins.
pub(super) fn forget() {
    MAY_BE.store(turns::number(SWITCH).unwrap_or(NEVER), Relaxed);
    ENDED.store(0, Relaxed);
}

/// `lost` changes are lost: how many of them stop a test's session, 0: it goes on.
pub(super) fn stops(lost: u64) -> u64 {
    beyond(lost, MAY_BE.load(Relaxed))
}

/// `lost`, when it is more than `may_be`.
pub(super) fn beyond(lost: u64, may_be: u64) -> u64 {
    if lost > may_be { lost } else { 0 }
}

/// Which number of a record of the parts that use `object` says in which step it was told.
pub(super) const STEP: usize = 7;

/// Every PC, in the step of the record `numbers` of `kind`, which slot `slot` told: the object it changes, by its first
/// number. None: there is nothing to do. It is not here, and `void` counts that; or the record says that its teller could
/// not do what this PC has done, and `lost` counts that.
pub(super) fn object<const N: usize>(
    did: &Did<N>,
    (slot, kind, numbers): (u32, u8, &Numbers),
    [void, lost]: [&AtomicU64; 2],
) -> Option<Address> {
    let step = numbers[STEP];
    if is_lacking(numbers) {
        lost.fetch_add(u64::from(did.has(what(slot, numbers), step)), Relaxed);
        return None;
    }
    let object = leave::here(numbers[0]);
    if object.is_some() {
        did.add(what(slot, numbers), step);
    } else {
        void.fetch_add(1, Relaxed);
        tell(kind, (slot, numbers), slot == view_points::local_slot_now());
    }
    object
}

/// `numbers` say only that its teller could not do the change.
pub(super) fn is_lacking(numbers: &Numbers) -> bool {
    numbers[LACKS] != 0
}

/// One number for the change slot `slot` tells with `numbers`; the same when another slot says that it could not do it.
pub(super) fn what(slot: u32, numbers: &Numbers) -> u64 {
    let &[a, b, c, d, e, f, lacks, h] = numbers;
    let whose = if is_lacking(numbers) { lacks >> WHOSE } else { slot.into() };
    lockstep::seed(lockstep::seed(DOMAIN, a, b, c, d, whose), e, f, h, 0, 0)
}

/// `numbers`, marked as a change that could not be done.
pub(super) fn lacking(numbers: &Numbers) -> Numbers {
    let mut own = *numbers;
    own[LACKS] = 1;
    own
}

/// The same of a change slot `slot` told.
pub(super) fn lacking_of(slot: u32, numbers: &Numbers) -> Numbers {
    let mut own = lacking(numbers);
    own[LACKS] |= u64::from(slot) << WHOSE;
    own
}

/// The change of `what` told in step `step`, as one that X4 did not do here though everything was there. It names nothing
/// else: what is looked up by its numbers (`records::are_about`) is not on its way again.
pub(super) fn refused(what: u64, step: u64) -> Numbers {
    let mut own = [0; records::NUMBERS];
    (own[0], own[LACKS], own[STEP]) = (what, REFUSED, step);
    own
}

/// `numbers` say only that.
pub(super) fn is_refused(numbers: &Numbers) -> bool {
    numbers[LACKS] == REFUSED
}

/// This PC could not do the change of `kind` slot `slot` told with `numbers`: every PC hears of it, unless its own script
/// asked (`is_own`).
pub(super) fn tell(kind: u8, (slot, numbers): (u32, &Numbers), is_own: bool) {
    if !is_own {
        records::tell(kind, &lacking_of(slot, numbers));
    }
}

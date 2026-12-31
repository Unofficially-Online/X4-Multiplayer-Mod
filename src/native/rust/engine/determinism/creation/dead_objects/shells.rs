//! Who died, in its order: counted and summed, and held by this PC for some steps. All PCs hold them for the same few
//! steps, so that all find them so long; a test lets one PC hold them longer, as a page or an explosion of its own would.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, universe_id};
use x4::facts::Slot;
use x4::sync::SrwLock;
use x4::{Address, Cell, Row, call};

use super::below;
use crate::determinism::creation::runtime_ids::routes_resolve::{block_of, local_of};
use crate::determinism::creation::runtime_ids::types::JOIN_BLOCK;

/// The dead of 300 steps in the largest fight: some 200 a step.
const ROOM: usize = 65_536;
/// `X4::RefCountableInterlockedMutable` inside a component; its first virtual function is called with the last hold.
const COUNTED: usize = 0x38;
/// The state of a count that nobody has held yet.
const NEW: i32 = 1;
/// Of one that is held.
const HELD: i32 = 2;
/// Of one whose last holder has let go.
const GONE: i32 = 3;
/// How a sum goes on.
const PRIME: u64 = 0x100_0000_01b3;
/// How one word is mixed that is added to others.
const MIX: [u64; 2] = [0xff51_afd7_ed55_8ccd, 0xc4ce_b9fe_1a85_ec53];
/// Deaths in one row at most.
const IN_ROW: usize = 16;
/// That row's bytes: a step of 20 digits, a number and a class of 16 each, for every one.
const ROW: usize = 1024;

/// Called when the last holder lets go: the number is free, the memory goes at X4's next drain.
type Last = extern "C" fn(Address) -> usize;

/// One dead object.
#[derive(Clone, Copy)]
struct Shell {
    /// Where it is, while we hold it.
    at: usize,
    /// Its number.
    id: u64,
    /// The step of its death.
    step: u64,
    /// Its class: where its virtual functions are; 0 for what died in another one.
    class: u64,
}

/// The dead of a session. Each count is of all since the first step.
pub(super) struct Shells {
    /// Those below.
    lock: SrwLock,
    /// The last `ROOM` of them.
    kept: Cell<[Shell; ROOM]>,
    /// All that were kept.
    died: AtomicU64,
    /// How many of them we hold no more.
    freed: AtomicU64,
    /// How many are in the rows.
    told: AtomicU64,
    /// How many of them are fresh no longer, whenever they died.
    past: AtomicU64,
    /// Objects that died and whose numbers all PCs share.
    shared: AtomicU64,
    /// Their steps and numbers in their order, in one number.
    sum: AtomicU64,
    /// The same whatever their order.
    set: AtomicU64,
    /// Their numbers alone, whatever their steps and their order.
    ids: AtomicU64,
    /// Objects that died and that this PC alone had.
    own: AtomicU64,
    /// No room was left, or X4 did it on another thread.
    missed: AtomicU64,
}

/// The number of `object`; 0: it has none.
pub(super) fn id_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// `word` as a part of a sum that is the same whatever the order of its parts.
pub(in crate::determinism::creation) fn mixed(word: u64) -> u64 {
    MIX.iter().fold(word ^ word >> 33, |word, by| {
        let word = word.wrapping_mul(*by);
        word ^ word >> 33
    })
}

/// Every PC gave this number to the same object.
pub(in crate::determinism::creation) fn is_shared(id: u64) -> bool {
    let slot = id as u32 & universe_id::INDEX_MASK;
    slot == 0 || block_of(slot) < JOIN_BLOCK || local_of(slot).is_none()
}

/// A hold more, as X4 takes one.
fn hold(object: Address) {
    object.offset(component::REFERENCE_STATE).compare_exchange_i32(NEW, HELD);
    object.offset(component::REFERENCE_COUNT).increment_i32();
}

/// Our hold back, as X4 gives one back.
fn let_go(object: Address) {
    let is_last = object.offset(component::REFERENCE_COUNT).decrement_i32() == 0;
    if is_last && object.offset(component::REFERENCE_STATE).compare_exchange_i32(HELD, GONE) == HELD {
        let counted = object.offset(COUNTED);
        call::vtable_entry_of_live::<Last>(counted.as_c().cast(), Slot(0))(counted);
    }
}

impl Shells {
    /// Nobody.
    pub(super) const fn new() -> Self {
        Self {
            lock: SrwLock::new(),
            kept: Cell::new([Shell { at: 0, id: 0, step: 0, class: 0 }; ROOM]),
            died: AtomicU64::new(0),
            freed: AtomicU64::new(0),
            told: AtomicU64::new(0),
            past: AtomicU64::new(0),
            shared: AtomicU64::new(0),
            sum: AtomicU64::new(0),
            set: AtomicU64::new(0),
            ids: AtomicU64::new(0),
            own: AtomicU64::new(0),
            missed: AtomicU64::new(0),
        }
    }

    /// A session begins: nobody is held any more by then.
    pub(super) fn forget(&self) {
        for count in [
            &self.died,
            &self.freed,
            &self.told,
            &self.past,
            &self.shared,
            &self.sum,
            &self.set,
            &self.ids,
            &self.own,
            &self.missed,
        ] {
            count.store(0, Relaxed);
        }
    }

    /// `object` is kept, and held by us where `is_held`. Under the lock.
    fn keep(&self, object: Address, step: u64, is_held: bool, class: u64) {
        let nth = self.died.load(Relaxed);
        if nth - self.freed.load(Relaxed) >= ROOM as u64 {
            self.missed.fetch_add(1, Relaxed);
            return;
        }
        if is_held {
            hold(object);
        }
        let at = if is_held { object.value() } else { 0 };
        self.kept.set_at(nth as usize % ROOM, Shell { at, id: id_of(object), step, class });
        self.died.store(nth + 1, Relaxed);
    }

    /// `object` of `class` (not 0) died in step `now`, X4 is about to take it apart; `held`: for how many steps this PC
    /// holds it, and what died in it.
    pub(super) fn died(&self, object: Address, class: u64, now: u64, held: u64) {
        self.lock.with_exclusive(|| {
            let id = id_of(object);
            self.keep(object, now, held != 0, class);
            if is_shared(id) {
                self.shared.fetch_add(1, Relaxed);
                let death = now.rotate_left(41) ^ id;
                let sum = self.sum.load(Relaxed) ^ death;
                self.sum.store(sum.wrapping_mul(PRIME).rotate_left(23), Relaxed);
                self.set.fetch_add(mixed(death), Relaxed);
                self.ids.fetch_add(mixed(id), Relaxed);
            } else {
                self.own.fetch_add(1, Relaxed);
            }
            below::each_dead_below(object, &mut |child| self.keep(child, now, held != 0, 0));
        });
    }

    /// Whoever has the number `id` died less than `span` steps before step `now`.
    pub(super) fn is_fresh(&self, id: u64, now: u64, span: u64) -> bool {
        self.lock.with_shared(|| {
            let died = self.died.load(Relaxed);
            (died.saturating_sub(ROOM as u64).max(self.past.load(Relaxed))..died)
                .rev()
                .map(|nth| self.kept.at(nth as usize % ROOM))
                .take_while(|shell| shell.step.saturating_add(span) > now)
                .any(|shell| shell.id == id)
        })
    }

    /// Whoever died until now is fresh no longer.
    pub(super) fn none_is_fresh(&self) {
        self.lock.with_exclusive(|| self.past.store(self.died.load(Relaxed), Relaxed));
    }

    /// `body` with the number of each that died in step `step`, and whether it died in another one.
    pub(super) fn each_of(&self, step: u64, mut body: impl FnMut(u64, bool)) {
        self.lock.with_shared(|| {
            let died = self.died.load(Relaxed);
            let all = (died.saturating_sub(ROOM as u64)..died).rev();
            all.map(|nth| self.kept.at(nth as usize % ROOM))
                .take_while(|shell| shell.step >= step)
                .filter(|shell| shell.step == step)
                .for_each(|shell| body(shell.id, shell.class == 0));
        });
    }

    /// X4 did it where we cannot look.
    pub(super) fn miss(&self) {
        self.missed.fetch_add(1, Relaxed);
    }

    /// The next one behind `cursor` whose `span` of steps is over when step `now` begins; it is behind it then.
    fn next(&self, cursor: &AtomicU64, span: u64, now: u64) -> Option<Shell> {
        self.lock.with_exclusive(|| {
            let nth = cursor.load(Relaxed);
            if nth >= self.died.load(Relaxed) {
                return None;
            }
            let shell = self.kept.at(nth as usize % ROOM);
            if shell.step.saturating_add(span) > now {
                return None;
            }
            cursor.store(nth + 1, Relaxed);
            Some(shell)
        })
    }

    /// Step `now` begins: whoever died before it and has a number that all PCs share, in rows and in their order: step,
    /// number and class. Before `let_go`, which gives their room away.
    pub(super) fn tell(&self, now: u64, mut write: impl FnMut(&[u8])) {
        loop {
            let (mut out, mut count) = ([0; ROW], 0);
            let mut row = Row::begin(&mut out);
            row.append_text("[X4LAN] NATIVE_GATE DEAD_ROW ").u64("tick", now);
            while count < IN_ROW
                && let Some(shell) = self.next(&self.told, 1, now)
            {
                if shell.class == 0 || !is_shared(shell.id) {
                    continue;
                }
                row.append_text(" ").append_u64(shell.step).append_text(":").append_hex_u64(shell.id);
                row.append_text(":").append_hex_u64(shell.class);
                count += 1;
            }
            row.append_text("\r\n");
            let length = row.len();
            if count != 0 && length < ROW {
                write(&out[..length]);
            }
            if count < IN_ROW {
                return;
            }
        }
    }

    /// Step `now` begins: whoever we held for `held` steps is let go.
    pub(super) fn let_go(&self, now: u64, held: u64) {
        while let Some(shell) = self.next(&self.freed, held.max(1), now) {
            if shell.at != 0 {
                let_go(Address::new(shell.at));
            }
        }
    }

    /// The session ends: nobody is held by us.
    pub(super) fn let_all_go(&self) {
        while let Some(shell) = self.next(&self.freed, 0, u64::MAX) {
            if shell.at != 0 {
                let_go(Address::new(shell.at));
            }
        }
    }

    /// `dead`, `dead_sum`, `dead_set`, `dead_ids`: the same on every PC; `dead_own`: each PC's own. `dead_missed` has to be
    /// 0. `dead_sum` unlike and `dead_set` alike: the same died in the same steps in another order. Both unlike and
    /// `dead_ids` alike: in another step. All three: somebody else died.
    pub(super) fn fields(&self, row: &mut Row<'_>) {
        let of = |count: &AtomicU64| count.load(Relaxed);
        row.u64("dead", of(&self.shared)).hex64("dead_sum", of(&self.sum));
        row.hex64("dead_set", of(&self.set)).hex64("dead_ids", of(&self.ids));
        row.u64("dead_own", of(&self.own)).u64("dead_missed", of(&self.missed));
    }
}

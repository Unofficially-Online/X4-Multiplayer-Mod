//! What this PC alone holds: how often each zone. X4's list does not know of it.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::sync::SrwLock;
use x4::{Cell, Row};

/// How many zones at once. A way has a few dozen places, and the map a few missions.
const ROOM: usize = 256;

/// The zones.
pub(super) struct Own {
    /// Those below: X4's menus may run beside the frame.
    lock: SrwLock,
    /// Each zone's number and how often it is held; no order.
    zones: Cell<[(u64, u32); ROOM]>,
    /// How many there are.
    used: Cell<usize>,
    /// Holds there was no room for: X4's list has them.
    full: AtomicU64,
}

impl Own {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            lock: SrwLock::new(),
            zones: Cell::new([(0, 0); ROOM]),
            used: Cell::new(0),
            full: AtomicU64::new(0),
        }
    }

    /// Where zone `id` stands.
    fn find(&self, id: u64) -> Option<usize> {
        (0..self.used.get()).find(|n| self.zones.at(*n).0 == id)
    }

    /// Zone `id` is held here.
    pub(super) fn has(&self, id: u64) -> bool {
        self.lock.with_exclusive(|| self.find(id).is_some())
    }

    /// Zone `id` is held once more; false: no room.
    pub(super) fn add(&self, id: u64) -> bool {
        self.lock.with_exclusive(|| {
            if let Some(n) = self.find(id) {
                self.zones.set_at(n, (id, self.zones.at(n).1 + 1));
                return true;
            }
            let used = self.used.get();
            if used == ROOM {
                self.full.fetch_add(1, Relaxed);
                return false;
            }
            self.zones.set_at(used, (id, 1));
            self.used.set(used + 1);
            true
        })
    }

    /// Zone `id` is let go once; false: it is not held here, so X4's list has it (from before the session, or for want
    /// of room).
    pub(super) fn take(&self, id: u64) -> bool {
        self.lock.with_exclusive(|| {
            let Some(n) = self.find(id) else { return false };
            let count = self.zones.at(n).1;
            if count > 1 {
                self.zones.set_at(n, (id, count - 1));
            } else {
                let last = self.used.get() - 1;
                self.zones.set_at(n, self.zones.at(last));
                self.used.set(last);
            }
            true
        })
    }

    /// A letting go of a zone that `take` did not find is not for X4's list either: this player's course ends, and it
    /// was in the save, so every PC's list has held its zone since the load, and goes on to. Not where a hold had found
    /// no room here: this PC's list alone has that one.
    pub(super) fn is_from_save(&self, is_course: bool) -> bool {
        is_course && self.full.load(Relaxed) == 0
    }

    /// None any more; `each` is told every hold there was.
    pub(super) fn empty(&self, mut each: impl FnMut(u64)) {
        self.lock.with_exclusive(|| {
            for n in 0..self.used.get() {
                let (id, count) = self.zones.at(n);
                (0..count).for_each(|_| each(id));
            }
            self.used.set(0);
            self.full.store(0, Relaxed);
        });
    }

    /// The row's part.
    pub(super) fn fields(&self, row: &mut Row<'_>) {
        row.u64("zh_own_now", self.lock.with_exclusive(|| self.used.get()) as u64);
        row.u64("zh_own_full", self.full.load(Relaxed));
    }
}

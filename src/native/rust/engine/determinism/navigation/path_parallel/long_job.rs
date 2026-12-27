//! The longest job of the pathing passes, for the `PATH_PARALLEL` row. A pass that stood for a second said only that its
//! threads were inside their jobs; this says how long the longest one was, how many groups it ran, and which stretch of
//! it took the time: the ship, when it was one ship's full update.
//!
//! Counts only. The clock is read behind each group with a full update; a job keeps its longest stretch to itself and
//! tells it once, at its end, when it was the longest job so far.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64};

use x4::thread::yield_processor;
use x4::{Address, Ordering, Row, gate, os};

use super::state::STATE;
use super::tables_make::us;
use super::types::Group;

/// A part of a job, from one reading of the clock to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Stretch {
    /// Its length in the clock's counts.
    counts: i64,
    /// The groups in it.
    groups: u32,
    /// The ships of its last group, the one with the full update; 0: only cheap updates, at the end of the job.
    ships: u32,
    /// The key of that group's first ship, the same on every PC; 0: none.
    key: u64,
}

/// The clock of one job.
pub(super) struct Watch {
    /// The ships' keys, by task.
    keys: Address,
    /// The job's beginning.
    began: i64,
    /// The last reading.
    read: i64,
    /// The groups run before it.
    before: u32,
    /// The groups run.
    groups: u32,
    /// The longest stretch.
    longest: Stretch,
}

impl Watch {
    /// The clock of a job that began at `now`.
    pub(super) fn begin(now: i64) -> Self {
        Self::with(Address::new(STATE.tables.ids.get() as usize), now)
    }

    /// The same, with the ships' keys at `keys`.
    const fn with(keys: Address, now: i64) -> Self {
        let none = Stretch { counts: 0, groups: 0, ships: 0, key: 0 };
        Self { keys, began: now, read: now, before: 0, groups: 0, longest: none }
    }

    /// `group` was run; call it before the pass hears that the group is done, the keys are the pass's own.
    #[inline]
    pub(super) fn ran(&mut self, group: Group) {
        self.groups += 1;
        if group.pad != 0 {
            self.read(os::performance_counter(), Some(group));
        }
    }

    /// The clock says `now` behind `group`; none: at the end of the job.
    fn read(&mut self, now: i64, group: Option<Group>) {
        let counts = now.wrapping_sub(self.read);
        if counts > self.longest.counts {
            let key = |group: Group| {
                let at = self.keys.offset(group.first as usize * size_of::<u64>());
                if self.keys.is_null() { 0 } else { at.load_plain::<u64>() }
            };
            self.longest = Stretch {
                counts,
                groups: self.groups - self.before,
                ships: group.map_or(0, |group| group.count),
                key: group.map_or(0, key),
            };
        }
        self.read = now;
        self.before = self.groups;
    }

    /// The job ends at `now`: into the row when no job was longer.
    pub(super) fn end(mut self, now: i64) {
        if self.groups != self.before {
            self.read(now, None);
        }
        LONGEST.keep(us(self.began, now), gate::tick(), &self);
    }
}

/// The longest job so far.
struct Longest {
    /// Held while the rest is written or read.
    busy: AtomicBool,
    /// Its length in microseconds; 0: none yet.
    us: AtomicU64,
    /// Its step.
    tick: AtomicU64,
    /// The groups it ran.
    groups: AtomicU32,
    /// Its longest stretch in microseconds.
    stretch_us: AtomicU64,
    /// The groups in that stretch.
    stretch_groups: AtomicU32,
    /// The ships of the group with the full update.
    ships: AtomicU32,
    /// The first ship's key.
    key: AtomicU64,
}

/// See `Longest`.
static LONGEST: Longest = Longest::new();

impl Longest {
    /// None yet.
    const fn new() -> Self {
        Self {
            busy: AtomicBool::new(false),
            us: AtomicU64::new(0),
            tick: AtomicU64::new(0),
            groups: AtomicU32::new(0),
            stretch_us: AtomicU64::new(0),
            stretch_groups: AtomicU32::new(0),
            ships: AtomicU32::new(0),
            key: AtomicU64::new(0),
        }
    }

    /// `work` while nobody else writes or reads.
    fn alone(&self, work: impl FnOnce()) {
        while self.busy.swap(true, Ordering::Acquire) {
            yield_processor();
        }
        work();
        self.busy.store(false, Ordering::Release);
    }

    /// The job of `watch` in step `tick`, `took` microseconds long, when it is the longest.
    fn keep(&self, took: u64, tick: u64, watch: &Watch) {
        if took <= self.us.load(Ordering::Relaxed) {
            return;
        }
        self.alone(|| {
            if took <= self.us.load(Ordering::Relaxed) {
                return;
            }
            let stretch = &watch.longest;
            self.us.store(took, Ordering::Relaxed);
            self.tick.store(tick, Ordering::Relaxed);
            self.groups.store(watch.groups, Ordering::Relaxed);
            self.stretch_us.store(us(0, stretch.counts), Ordering::Relaxed);
            self.stretch_groups.store(stretch.groups, Ordering::Relaxed);
            self.ships.store(stretch.ships, Ordering::Relaxed);
            self.key.store(stretch.key, Ordering::Relaxed);
        });
    }

    /// The row's fields.
    fn write(&self, row: &mut Row<'_>) {
        if self.us.load(Ordering::Relaxed) == 0 {
            return;
        }
        self.alone(|| {
            let wide = |of: &AtomicU64| of.load(Ordering::Relaxed);
            row.key("long_job").append_u64(wide(&self.tick)).append_text(":").append_u64(wide(&self.us));
            row.append_text(":").append_uint(self.groups.load(Ordering::Relaxed));
            row.key("long_part").append_u64(wide(&self.stretch_us)).append_text(":");
            row.append_uint(self.stretch_groups.load(Ordering::Relaxed)).append_text(":");
            row.append_uint(self.ships.load(Ordering::Relaxed)).append_text(":");
            row.append_hex_u64(wide(&self.key));
        });
    }
}

/// The row's fields: `long_job=` step:microseconds:groups of the longest job of a pass; `long_part=` its longest
/// stretch, microseconds:groups:ships:key of the first ship of the full update that ended it (0:0: cheap updates at the
/// job's end). Nothing before the first job.
pub(super) fn fields(row: &mut Row<'_>) {
    LONGEST.write(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A group of `count` ships whose first is task `first`, `full` of them with a full update.
    const fn group(first: u32, count: u32, full: u32) -> Group {
        Group { first, last: first + count - 1, count, pad: full }
    }

    /// The longest stretch is the one kept, with the ship whose full update ended it; cheap updates count to the stretch
    /// they stand in, and those at the end have no ship.
    #[test]
    fn the_longest_stretch_has_its_ship() {
        let keys = [0xa1_u64, 0xb2, 0xc3, 0xd4];
        let mut watch = Watch::with(Address::new(core::ptr::from_ref(&keys) as usize), 100);
        for (now, group) in [(110, group(0, 1, 1)), (160, group(1, 2, 1)), (170, group(3, 1, 1))] {
            watch.groups += 1;
            watch.read(now, Some(group));
        }
        assert_eq!(watch.longest, Stretch { counts: 50, groups: 1, ships: 2, key: 0xb2 });
        watch.groups += 3;
        watch.read(300, None);
        assert_eq!(watch.longest, Stretch { counts: 130, groups: 3, ships: 0, key: 0 });
    }

    /// A shorter job leaves the longest one as it is, and the row names it.
    #[test]
    fn a_shorter_job_changes_nothing() {
        let longest = Longest::new();
        let mut watch = Watch::with(Address::NULL, 0);
        watch.groups = 7;
        watch.longest = Stretch { counts: 0, groups: 2, ships: 1, key: 0xbe };
        longest.keep(1500, 42, &watch);
        watch.groups = 9;
        longest.keep(1499, 43, &watch);
        assert_eq!(longest.groups.load(Ordering::Relaxed), 7);
        let mut out = [0u8; 256];
        let mut row = Row::begin(&mut out);
        Longest::new().write(&mut row);
        assert!(row.is_empty());
        longest.write(&mut row);
        let length = row.len();
        let text = core::str::from_utf8(&out[..length]).unwrap_or("");
        assert!(text.contains("long_job=42:1500:7") && text.ends_with("long_part=0:2:1:be"), "{text}");
    }
}

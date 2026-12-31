//! How often each kind of due event came, how long X4 took over it and how long our own code around it (frame thread
//! only: plain numbers). A kind is the event's virtual table; the row names it by its 9.00 address. Two columns: the
//! steps with the cut off, and on. Also what the scripts' interrupt checks answered.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::image as x4_image;
use x4::{Address, Row, image, os};

use super::{add, half, now, touches};

/// Places for kinds (x1b's battle and the busy save together have 66).
pub(super) const KINDS: usize = 128;
/// Kinds a status row names, those that took longest.
const NAMED: usize = 14;

/// What one kind cost: by column, deliveries, X4's clock ticks and ours.
struct Kind {
    /// The event's virtual table, 0 free.
    table: AtomicU64,
    /// Deliveries.
    count: [AtomicU64; 2],
    /// Ticks inside X4's delivery.
    native: [AtomicU64; 2],
    /// Ticks of our code around it.
    around: [AtomicU64; 2],
}

/// The kinds; the last place takes what finds none.
static TABLE: [Kind; KINDS] = [const {
    Kind {
        table: AtomicU64::new(0),
        count: [const { AtomicU64::new(0) }; 2],
        native: [const { AtomicU64::new(0) }; 2],
        around: [const { AtomicU64::new(0) }; 2],
    }
}; KINDS];

/// The interrupt checks: by column, asked, answered yes, ticks.
static CHECKS: [[AtomicU64; 3]; 2] = [const { [const { AtomicU64::new(0) }; 3] }; 2];
/// The same for radar scans alone.
static SCANS: [[AtomicU64; 3]; 2] = [const { [const { AtomicU64::new(0) }; 3] }; 2];
/// `event_gravidar_has_scanned` in an event record's first word.
pub(super) const SCANNED: u32 = 0x506;

/// The clocks at the first step, for the ticks of a microsecond: the counter's and the system's.
static BEGAN: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// The place of `table` in a list of `tables`: its own, or the free one it takes, or the last.
pub(super) fn place(tables: usize, table: u64, at: impl Fn(usize) -> u64) -> usize {
    let start = (table >> 3) as usize % (tables - 1);
    (0..tables - 1)
        .map(|step| (start + step) % (tables - 1))
        .find(|&i| at(i) == table || at(i) == 0)
        .unwrap_or(tables - 1)
}

/// One delivery under the clock.
#[derive(Clone, Copy)]
pub(crate) struct Delivery {
    /// The clock when our code began; 0: not counted.
    began: u64,
    /// The clock when X4's began.
    native: u64,
    /// The kind's place.
    kind: usize,
}

/// Our code around a delivery begins.
#[inline(always)]
pub(crate) fn begin() -> Delivery {
    let is_counted = now() != 0 || touches::is_on();
    Delivery { began: if is_counted { os::timestamp_counter() } else { 0 }, native: 0, kind: 0 }
}

impl Delivery {
    /// X4's delivery of `event` begins.
    #[inline(always)]
    pub(crate) fn native_begins(&mut self, event: Address) {
        if self.began == 0 {
            return;
        }
        touches::comes(event);
        let table = if event.is_null() { 1 } else { event.load_plain::<u64>() };
        self.kind = place(KINDS, table, |i| TABLE[i].table.load(Relaxed));
        TABLE[self.kind].table.store(table, Relaxed);
        self.native = os::timestamp_counter();
    }

    /// X4's delivery has ended.
    #[inline(always)]
    pub(crate) fn native_ended(&mut self) {
        if self.began != 0 {
            let took = os::timestamp_counter().wrapping_sub(self.native);
            add(&TABLE[self.kind].native[half()], took);
            self.began = self.began.wrapping_add(took); // what is left is ours
        }
    }

    /// Our code around the delivery has ended.
    #[inline(always)]
    pub(crate) fn ended(self) {
        if self.began != 0 {
            let kind = &TABLE[self.kind];
            add(&kind.count[half()], 1);
            add(&kind.around[half()], os::timestamp_counter().wrapping_sub(self.began));
        }
    }
}

/// The C half's delivery, three words at `at` on its stack. `stage` 0: our code begins; 1: X4's delivery of `event`
/// begins; 2: X4's has ended; 3: ours has ended.
fn staged(at: Address, event: Address, stage: u32) {
    let [began, native, kind] = at.load_plain::<[u64; 3]>();
    let mut delivery = Delivery { began, native, kind: (kind as usize).min(KINDS - 1) };
    match stage {
        0 => delivery = begin(),
        1 => delivery.native_begins(event),
        2 => delivery.native_ended(),
        _ => return delivery.ended(),
    }
    at.store_plain([delivery.began, delivery.native, delivery.kind as u64]);
}

/// `staged` for the C half of `event_order`, the one the library links.
mod to_c {
    use x4::Address;

    x4::c_api_function! {
        [] x4v3ev clock(at: Address, event: Address, stage: u32) = super::staged(at, event, stage)
    }
}

/// An interrupt check for the event record's `word` took `ticks` and answered `yes`.
pub(super) fn checked(word: u32, yes: bool, ticks: u64) {
    let scans = (word == SCANNED).then_some(&SCANS[half()]);
    for sums in [Some(&CHECKS[half()]), scans].into_iter().flatten() {
        add(&sums[0], 1);
        add(&sums[1], u64::from(yes));
        add(&sums[2], ticks);
    }
}

/// A step begins: the clocks' start, once.
pub(super) fn step_begin() {
    if BEGAN[0].load(Relaxed) == 0 {
        BEGAN[0].store(os::timestamp_counter().max(1), Relaxed);
        BEGAN[1].store(os::now_ns(), Relaxed);
    }
}

/// Ticks of a millisecond, measured since the first step.
pub(super) fn ticks_per_ms() -> u64 {
    let ticks = os::timestamp_counter().wrapping_sub(BEGAN[0].load(Relaxed));
    let ns = os::now_ns().wrapping_sub(BEGAN[1].load(Relaxed));
    per_ms(ticks, ns)
}

/// Ticks of a millisecond when `ns` nanoseconds had `ticks`; never 0.
fn per_ms(ticks: u64, ns: u64) -> u64 {
    (ticks / (ns / 1_000_000).max(1)).max(1)
}

/// `ticks` in microseconds.
fn micros(ticks: &AtomicU64, per_ms: u64) -> u64 {
    ticks.load(Relaxed).saturating_mul(1000) / per_ms
}

/// `sums` in the row: count, answered yes and microseconds, both columns.
pub(super) fn sums_field(row: &mut Row<'_>, name: &str, sums: &[[AtomicU64; 3]; 2], per_ms: u64) {
    for (column, sums) in sums.iter().enumerate() {
        if column == 0 {
            row.u64(name, sums[0].load(Relaxed));
        } else {
            row.append_text("/").append_u64(sums[0].load(Relaxed));
        }
        row.append_text(":").append_u64(sums[1].load(Relaxed));
        row.append_text(":").append_u64(micros(&sums[2], per_ms));
    }
}

/// The row's part: checks, then the kinds that took longest as `address:count:us:our us` with the second column behind
/// a slash, then all others together.
pub(super) fn fields(row: &mut Row<'_>) {
    let per_ms = ticks_per_ms();
    let us = |ticks: &AtomicU64| micros(ticks, per_ms);
    sums_field(row, "v3ev_checks", &CHECKS, per_ms);
    sums_field(row, "v3ev_scans", &SCANS, per_ms);
    let cost = |i: usize| -> u64 {
        let kind = &TABLE[i];
        kind.native.iter().chain(&kind.around).map(|ticks| ticks.load(Relaxed)).sum()
    };
    let mut order: [usize; KINDS] = core::array::from_fn(|i| i);
    order.sort_unstable_by_key(|&i| core::cmp::Reverse(cost(i)));
    let mut rest = [[0u64; 3]; 2];
    let mut others = 0u64;
    for (rank, &i) in order.iter().enumerate() {
        let kind = &TABLE[i];
        let table = kind.table.load(Relaxed);
        if table == 0 && cost(i) == 0 {
            continue;
        }
        let sums: [[u64; 3]; 2] =
            core::array::from_fn(|c| [kind.count[c].load(Relaxed), us(&kind.native[c]), us(&kind.around[c])]);
        if rank >= NAMED {
            others += 1;
            for (all, one) in rest.iter_mut().flatten().zip(sums.iter().flatten()) {
                *all += one;
            }
            continue;
        }
        row.append_text(if rank == 0 { " v3ev_kinds=" } else { "," });
        row.append_hex_digits(image::rva900_in(table, x4_image::rva::END).unwrap_or(0), 1);
        write_sums(row, &sums);
    }
    row.append_text(" v3ev_rest=").append_u64(others);
    write_sums(row, &rest);
}

/// `:count:us:our us` of the first column, the second behind a slash.
fn write_sums(row: &mut Row<'_>, sums: &[[u64; 3]; 2]) {
    for (c, column) in sums.iter().enumerate() {
        for (n, value) in column.iter().enumerate() {
            row.append_text(if c == 1 && n == 0 { "/" } else { ":" }).append_u64(*value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clock of 3 ticks a nanosecond, and one that has only begun.
    #[test]
    fn ticks_become_microseconds() {
        assert_eq!(per_ms(30_000_000, 10_000_000), 3_000_000);
        assert_eq!((per_ms(5, 0), per_ms(0, 0)), (5, 1));
        assert_eq!(micros(&AtomicU64::new(7_500), 3_000_000), 2);
    }

    /// The C half's three words: without a clock nothing is counted, with one its delivery is counted once, by its kind.
    #[test]
    fn the_c_half_keeps_the_clock() {
        let event = [0x5a5a_5a50_u64];
        let event = Address::new(core::ptr::from_ref(&event) as usize);
        let deliveries = || {
            let own = TABLE.iter().filter(|kind| kind.table.load(Relaxed) == 0x5a5a_5a50);
            own.map(|kind| kind.count.iter().map(|count| count.load(Relaxed)).sum::<u64>()).sum::<u64>()
        };
        for (began, counted) in [(0, 0), (1, 1)] {
            let mut words = [began, 0u64, 0];
            let at = Address::new(core::ptr::from_mut(&mut words) as usize);
            for stage in 1..=3 {
                staged(at, event, stage);
            }
            assert_eq!(deliveries(), counted);
        }
    }

    /// A kind keeps its place, another gets the next free one, and a full list has one place for the rest.
    #[test]
    fn a_kind_has_one_place() {
        let mut tables = [0u64; 5];
        let first = place(5, 0x80, |i| tables[i]);
        tables[first] = 0x80;
        assert_eq!(place(5, 0x80, |i| tables[i]), first);
        let second = place(5, 0x80 + 4 * 8, |i| tables[i]); // the same start
        assert!(second != first && second < 4);
        tables = [1, 2, 3, 4, 0];
        assert_eq!(place(5, 0x80, |i| tables[i]), 4);
    }
}

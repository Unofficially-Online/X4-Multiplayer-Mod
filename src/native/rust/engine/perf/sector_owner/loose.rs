//! Passes over a sector that goes on meanwhile. Before an owner lets a sector stand still to hand it over (`travel`), it
//! tells what changed since the sector's last turn, each object as it is when it is read: two objects of one pass are
//! some steps apart. That harms nobody: on the other PCs the sector stands still, and nobody hears of it or looks there
//! before its turn (`turns`). The turn then tells what changed since the last pass only, so the sector stands still for
//! what a second changed and not for what twenty did.
//! `X4MP_SECTOR_LOOSE=0` leaves the passes out, for a comparison.
//! `flow` does the same for a sector's ordinary turns.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Row, net};

/// The switch: only 0 is off.
const SWITCH: &CStr = c"X4MP_SECTOR_LOOSE";
/// Passes over one sector, at most: the second one tells what changed while the first was on its way.
const MOST: u32 = 2;
/// A pass this small is the last one: its turn has little left to tell.
const SMALL: u64 = 8 << 10;

/// The passes over the sector that is handed over next.
pub(super) struct Passes {
    /// Those every PC has.
    done: AtomicU32,
    /// The bytes of the last one.
    bytes: AtomicU64,
    /// One is read or on its way.
    under_way: AtomicBool,
}

impl Passes {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self { done: AtomicU32::new(0), bytes: AtomicU64::new(0), under_way: AtomicBool::new(false) }
    }

    /// None any longer: another sector is next. `at_once`: it is to stand still without any.
    pub(super) fn clear(&self, at_once: bool) {
        self.done.store(if at_once { MOST } else { 0 }, Relaxed);
        self.bytes.store(0, Relaxed);
        self.under_way.store(false, Relaxed);
    }

    /// The sector goes on: a pass is under way, or another one is to come.
    pub(super) fn go_on(&self) -> bool {
        self.under_way.load(Relaxed) || self.are_due()
    }

    /// The next pass may begin.
    pub(super) fn are_due(&self) -> bool {
        let done = self.done.load(Relaxed);
        !self.under_way.load(Relaxed) && done < MOST && (done == 0 || self.bytes.load(Relaxed) > SMALL)
    }

    /// One begins.
    pub(super) fn begin(&self) {
        self.under_way.store(true, Relaxed);
    }

    /// It is read, and goes to the others with this many bytes.
    pub(super) fn sent(&self, bytes: u64) {
        self.bytes.store(bytes, Relaxed);
    }

    /// Every PC has it.
    pub(super) fn end(&self) {
        self.under_way.store(false, Relaxed);
        self.done.fetch_add(1, Relaxed);
    }
}

/// Of the sector this PC hands over.
pub(super) static PASSES: Passes = Passes::new();
/// The switch says so.
static IS_ON: AtomicBool = AtomicBool::new(true);

/// Passes every PC has, of every owner: the same everywhere.
static DONE: AtomicU64 = AtomicU64::new(0);
/// The bytes of this PC's passes,
static BYTES: AtomicU64 = AtomicU64::new(0);
/// and those of the longest second pass: what a sector changes while the first one is on its way.
static SECOND: AtomicU64 = AtomicU64::new(0);
/// Objects of the others' passes that are not here, or otherwise: the turn tells them again.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// The most microseconds one took to write into this world.
static WRITE_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) != Some(b"0"), Relaxed);
    PASSES.clear(false);
}

/// The sector this PC hands over goes on for now.
pub(super) fn go_on() -> bool {
    IS_ON.load(Relaxed) && PASSES.go_on()
}

/// This PC's pass has this many bytes.
pub(super) fn sent(bytes: u64) {
    if PASSES.done.load(Relaxed) > 0 {
        SECOND.fetch_max(bytes, Relaxed);
    }
    PASSES.sent(bytes);
    BYTES.fetch_add(bytes, Relaxed);
}

/// Every PC in the same step: a pass is done.
pub(super) fn count_done() {
    DONE.fetch_add(1, Relaxed);
}

/// A pass of another PC took this many microseconds here, and so many of its objects were not here or otherwise.
pub(super) fn count_written(us: u64, missing: u64) {
    WRITE_US.fetch_max(us, Relaxed);
    MISSING.fetch_add(missing, Relaxed);
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ls_done", DONE.load(Relaxed));
    row.u64("sown_ls_bytes", BYTES.load(Relaxed));
    row.u64("sown_ls_second", SECOND.load(Relaxed));
    row.u64("sown_ls_missing", MISSING.load(Relaxed));
    row.u64("sown_ls_us_max", WRITE_US.load(Relaxed));
}

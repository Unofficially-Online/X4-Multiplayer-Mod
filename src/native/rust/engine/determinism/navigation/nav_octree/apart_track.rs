//! The players have been in different sectors (sector loading): each PC asks for octrees of its own and shows
//! them when they are finished, by itself, until the session ends. Everything here is under the octree lock.
use x4::Cell;
use x4::c::Word;

use super::types::{NOCT_RECORDS, Record};
use super::{c_api as c, records_apply};

/// In the agreed count of the join's head: the saver's players were apart.
pub const HEAD: u64 = 1 << 63;
/// Keys finished between two joins; one more and the join looks through all records.
const KEYS: usize = 1024;

/// Whether the players were apart in this session.
static APART: Cell<bool> = Cell::new(false);
/// The keys finished since the last join.
static READY: [Cell<u64>; KEYS] = [const { Cell::new(0) }; KEYS];
/// How many of them; above `KEYS`: all records.
static COUNT: Cell<usize> = Cell::new(0);

/// Nothing is agreed on any more.
pub fn on() -> bool {
    APART.get()
}

/// A new session starts with the agreement.
pub fn reset() {
    APART.set(false);
    COUNT.set(0);
}

/// The first split: whatever is finished already shows at the next join.
pub fn begin() {
    if on() {
        return;
    }
    APART.set(true);
    COUNT.set(KEYS + 1);
    c::fresh_count.set(0);
    c::set_shown_index(c::next_index.get());
    c::local_w.set(c::next_index.get());
    c::set_enumerated(1);
    c::mark_count.set(0);
}

/// X4 has put the build of `key` into its cache.
pub fn ready(key: u64) {
    let count = COUNT.get();
    if !on() || count > KEYS {
        return;
    }
    if count < KEYS {
        READY[count].set(key);
    }
    COUNT.set(count + 1);
}

/// Hand the records finished since the last join to `each` (all records after an overflow), and forget them.
pub fn take(mut each: impl FnMut(Word<Record>)) {
    let count = COUNT.get();
    if count > KEYS {
        for index in 0..NOCT_RECORDS {
            each(c::entry(&c::records, index));
        }
    } else {
        for key in &READY[..count] {
            if let Some(slot) = records_apply::find(key.get()) {
                each(slot);
            }
        }
    }
    COUNT.set(0);
}

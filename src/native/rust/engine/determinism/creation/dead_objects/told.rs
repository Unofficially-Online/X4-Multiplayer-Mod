//! What an event tells a script: X4 looks up whom the event names (an attacker, say) and hands the script a value made
//! from what it found. One PC still holds a dead attacker, so its script gets the number, the other one's gets nothing:
//! and 'is there an attacker' has two answers. So such a value is nothing where the object is gone (`super::is_gone`),
//! before the script sees it.
//!
//! Only the values X4 made from an object (`words`). Others are a script's own words in a signal: the same number on
//! every PC, whoever still holds the object, and they stay.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row};

use super::words::HANDED;

/// The event's word in the script's event handler (`Scripts::ScriptEventHandler`).
const WORD: usize = 0x18;
/// Its first value.
const VALUES: usize = 0x20;
/// How many there are.
const COUNT: usize = 4;
/// A script's value: what it is, and at +8 its content.
const VALUE: usize = 0x10;
/// See `VALUE`.
const CONTENT: usize = 8;
/// It is nothing.
const NOTHING: u32 = 0;
/// It is an object's number.
const OBJECT: u32 = 0x0a;
/// It is a list.
const LIST: u32 = 0x56;
/// A list's first value; its end follows.
const BEGIN: usize = 0x18;
/// The bit of a word whose last value is a new list of objects, and how many there are in it at most.
const LISTED: u8 = 1 << COUNT;
/// See `LISTED`.
const LISTED_AT_MOST: usize = 2;

/// How many values were made nothing: each PC's own.
static SILENCED: AtomicU64 = AtomicU64::new(0);

/// Which values of an event with `word` are made from an object.
fn handed(word: u32) -> u8 {
    let known =
        u16::try_from(word).ok().and_then(|word| HANDED.binary_search_by_key(&word, |(of, _)| *of).ok());
    known.map_or(0, |place| HANDED[place].1)
}

/// The value at `at` is nothing where it names somebody who is gone; `find` finds an object by its number.
fn silence(at: Address, find: &mut impl FnMut(u64) -> Address) -> u64 {
    if at.load_plain::<u32>() != OBJECT {
        return 0;
    }
    let object = find(at.offset(CONTENT).load_plain::<u64>());
    if object.is_null() || !super::is_gone(object) {
        return 0;
    }
    if super::is_on() {
        at.store_plain::<u32>(NOTHING);
        at.offset(CONTENT).store_plain::<u64>(0);
    }
    1
}

/// The event that `handler` is about to act on names nobody who is gone. The answer: how many it did.
pub(super) fn clean(handler: Address, mut find: impl FnMut(u64) -> Address) -> u64 {
    let handed = handed(handler.offset(WORD).load_plain::<u32>());
    if handed == 0 {
        return 0;
    }
    let value = |n: usize| handler.offset(VALUES + n * VALUE);
    let mut silenced = 0;
    for n in (0..COUNT).filter(|n| handed >> n & 1 != 0) {
        silenced += silence(value(n), &mut find);
    }
    let list = value(COUNT - 1);
    if handed & LISTED != 0 && list.load_plain::<u32>() == LIST {
        let data = list.offset(CONTENT).load_plain::<Address>();
        if !data.is_null() {
            let [begin, end] = data.offset(BEGIN).load_plain::<[usize; 2]>();
            for at in (begin..end).step_by(VALUE).take(LISTED_AT_MOST) {
                silenced += silence(Address::new(at), &mut find);
            }
        }
    }
    silenced
}

/// See `clean`; counted.
pub(super) fn tell(handler: Address, find: impl FnMut(u64) -> Address) {
    let silenced = clean(handler, find);
    if silenced != 0 {
        SILENCED.fetch_add(silenced, Relaxed);
        super::trial::told(handler.offset(WORD).load_plain::<u32>());
    }
}

/// A session begins.
pub(super) fn forget() {
    SILENCED.store(0, Relaxed);
}

/// `dead_told`: how many values of events named somebody who is nobody. Each PC's own.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("dead_told", SILENCED.load(Relaxed));
}

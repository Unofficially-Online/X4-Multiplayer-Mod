//! A player joins (X4MP_JOIN_VISION, default `1`, `perf::stations`): from the joining one's first step on every PC knows
//! the same of who sees what (SIMULATION-AFFECTING).
//!
//! Company vision (`vision_apply`) keeps two tables that are in no save: which assets are a company's radar, and when each
//! company last saw a thing. The PCs that play have filled them since the round began, by an event that X4 sends for every
//! radar it makes. The PC that joins throws the events of its own load away for the session's, so its tables stayed all but
//! empty: a thing that came into sight was made known to other companies there than on the other PCs, or to none. By that
//! the offers a company remembers parted, and with them what its traders chose.
//!
//! X4's radars know it all: each belongs to an object, the object to a faction, and what the radar sees is in its lists. A
//! join hands these over. So right behind the step of the save every PC that plays empties both tables and fills them from
//! the radars alone (`tell`), and the PC that joins does the same before its first step. What only the tables knew, such as
//! a thing that went out of sight less than three seconds ago, is forgotten on all PCs alike. What a radar sees is made
//! known once more in the next step, which changes nothing where it is known.
//!
//! What could not be done is told by the row JOIN_VISION and changes nothing else: the join goes on as without this.
//! History: docs/native/history/faction_present.md
use core::ffi::{CStr, c_char};
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::data::{active_gravidar_unit, gravidar, gravidar_unit};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, image};

use super::status_write::companies;
use super::vision_apply::{self, SEEN, SOURCES};
use crate::determinism::scripts::radar::gravidar::contacts_read::contact_span;
use crate::determinism::scripts::radar::gravidar_digest::units_read::tree_walk;
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_JOIN_VISION";
/// The most radars in one of X4's lists.
const LIST_MAX: usize = 4096;
/// X4's radar thread has nothing to do.
const IDLE: u8 = 1;

/// The active radars of one list: where each is, and its object's runtime ID.
static FOUND: Cell<[(Address, u64); LIST_MAX]> = Cell::new([(Address::NULL, 0); LIST_MAX]);
/// How many active radars there were.
static RADARS: AtomicU32 = AtomicU32::new(0);
/// How this PC's tables came to be: see `fields`.
static STATE: AtomicU32 = AtomicU32::new(NOTHING);
/// Nothing was done.
const NOTHING: u32 = 0;
/// All is as it should be.
const DONE: u32 = 1;
/// X4's radar thread was still at work: nothing was done.
const BUSY: u32 = 2;
/// X4's radars were not as known, or too many: some or all are missing.
const UNREAD: u32 = 3;

/// The switch.
fn is_on() -> bool {
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    text.get(..length) == Some(&b"1"[..])
}

/// X4's radars, if they are as known.
fn radars() -> Option<Address> {
    let worker = image::load_global(&gravidar::global::INSTANCE);
    let vtable = if worker.is_null() { None } else { worker.read::<Address>() };
    (vtable == Some(image::address(gravidar::global::VTABLE.rva))).then_some(worker)
}

/// The active radars of X4's list `list` into `found`, how many; None: the list cannot be read, or is too long.
fn list(worker: Address, list: usize, found: &mut [(Address, u64)]) -> Option<usize> {
    let lock = worker.offset(gravidar::BUCKET_LOCKS + list * gravidar::proposed::BUCKET_LOCK_STRIDE as usize);
    let tree = worker.offset(gravidar::BUCKET_TREES + list * gravidar::BUCKET_TREE_STRIDE as usize);
    let active = image::address(active_gravidar_unit::global::VTABLE.rva);
    let mut count = 0;
    let mut note = |radar: Address| {
        if radar.read::<Address>() != Some(active) {
            return true; // it sees nothing
        }
        let id = radar.offset(gravidar_unit::OWNER_ID).read::<u64>();
        let (Some(id), Some(place)) = (id, found.get_mut(count)) else {
            return false;
        };
        *place = (radar, id);
        count += 1;
        true
    };
    let is_whole = X4Lock::at(lock).plain(|| tree_walk(tree, &mut note));
    is_whole.then_some(count)
}

/// What `radar` sees, told to `each` list by list: the first of the runtime IDs, how many.
fn contacts(radar: Address, mut each: impl FnMut(Address, usize)) {
    X4Lock::at(radar.offset(gravidar_unit::LOCK)).plain(|| {
        let second = radar.offset(active_gravidar_unit::SECOND_CONTACTS).read::<Address>();
        let second = second.filter(|list| !list.is_null());
        let first = Some(radar.offset(active_gravidar_unit::CONTACTS));
        for (ids, count) in [first, second].into_iter().flatten().filter_map(contact_span) {
            each(ids, count);
        }
    });
}

/// Both tables anew from X4's radars, as they are right behind step `tick`.
fn tell(tick: u64) -> u32 {
    if !is_on() || !vision_apply::on() || image::base().is_null() {
        return NOTHING;
    }
    let Some(worker) = radars() else {
        return UNREAD;
    };
    let state = || worker.offset(gravidar::IDLE).load_plain::<u8>();
    if X4Lock::at(worker.offset(gravidar::READY_LOCK)).plain(state) != IDLE {
        return BUSY;
    }
    let now = (tick as u32).wrapping_add(1).max(1); // as vision_apply's stamps
    vision_apply::clear();
    let mut is_whole = true;
    for k in 0..gravidar::UNIT_BUCKETS as usize {
        is_whole &= FOUND.with_mut(|found| {
            let count = list(worker, k, found);
            for &(radar, id) in &found[..count.unwrap_or(0)] {
                RADARS.fetch_add(1, Relaxed);
                if vision_apply::tell_source(id) {
                    contacts(radar, |ids, count| vision_apply::stamp_at(id, ids, count, now));
                }
            }
            count.is_some()
        });
    }
    if is_whole { DONE } else { UNREAD }
}

/// Right behind step `tick` of a join: every PC that plays, before the save; the PC that joins, before its first step.
fn even(tick: u64) {
    RADARS.store(0, Relaxed);
    STATE.store(tell(tick), Relaxed);
}

/// The row JOIN_VISION behind its step, on every PC: `state` 0: the switch or company vision is off, 1: done, 2: X4's radar
/// was at work, 3: its lists were not as known. Then, alike on all PCs: X4's active radars, for each company its sources and
/// what they see, how many finds the next step makes known, and `sum` of both tables.
fn fields(row: &mut Row<'_>) {
    row.uint("state", STATE.load(Relaxed)).uint("radars", RADARS.load(Relaxed));
    companies(row, "sources", &SOURCES);
    companies(row, "seen", &SEEN);
    row.uint("pending", vision_apply::pending()).hex_u64("sum", vision_apply::sum());
}

/// What C calls: session/join/join/saver.h and admit.h.
mod to_c {
    use super::{Row, c_char};
    x4::c_api_function! { [] x4vis join_even(tick: u64) = super::even(tick) }
    x4::c_api_function! { [] x4vis join_text(out: *mut c_char, room: u32) -> i32 = {
        let mut row = Row::continue_c(out, room as usize);
        super::fields(&mut row);
        row.end()
    } }
}

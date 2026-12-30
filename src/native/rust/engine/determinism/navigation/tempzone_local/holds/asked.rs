//! X4 asks an empty temporary zone whether it may go: what its list says of it, and who had it last.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{thread_state, timer_base, zone, zone_reference_node};
use x4::sync::{SrwLock, X4Lock};
use x4::{Address, Cell, Row, gate, image, tls};

use super::{id_of, mixed};
use crate::determinism::creation::world_identity;
use crate::diagnostics::crash_note::note_aside;

/// A zone's list of what is in it (0: nothing was ever), and how much that is.
const INSIDE: (usize, usize) = (0xa8, 0x20);
/// X4's list of held zones: from its head to the root; in a node the lower one, the higher one, the zone's number and
/// the time.
const ROOT: usize = 0x08;
/// See `ROOT`.
const LOWER: usize = 0x08;
/// See `ROOT`.
const HIGHER: usize = 0x10;
/// See `ROOT`.
const NUMBER: usize = 0x20;
/// See `ROOT`.
const TIME: usize = 0x30;
/// More steps down than any such tree has.
const DEEP: usize = 64;

/// How many zones' last holders are known.
const ROOM: usize = 512;
/// So many calls of a holder's stack.
const CALLS: usize = 5;
/// So many rows a session at most.
const ROWS: u64 = 1000;
/// A row's bytes.
const ROW: usize = 320;

/// What somebody does with a zone.
#[derive(Clone, Copy)]
pub(super) struct Doing {
    /// Hold it, not let it go.
    pub(super) is_hold: bool,
    /// On this PC alone.
    pub(super) is_own: bool,
}

/// Somebody who had a zone.
#[derive(Clone, Copy)]
struct Call {
    /// The step.
    tick: u64,
    /// The innermost of X4's calls.
    calls: [u32; CALLS],
    /// What: `h` held, `g` let go, `t` found; `H`, `G`, `T`: on this PC alone.
    what: u8,
}

/// Nobody.
const NOBODY: Call = Call { tick: 0, calls: [0; CALLS], what: 0 };

/// Who had a zone last.
#[derive(Clone, Copy)]
struct Last {
    /// The zone's number.
    id: u64,
    /// The last hold,
    held: Call,
    /// and the last of the others.
    left: Call,
}

/// No zone.
const NONE: Last = Last { id: 0, held: NOBODY, left: NOBODY };

/// The last ones, by the zone's number.
struct Lasts {
    /// Those below: scripts run beside the frame's thread.
    lock: SrwLock,
    /// Each at its number's lowest bits: a newer zone takes an older one's place.
    all: Cell<[Last; ROOM]>,
}

/// See `Lasts`.
static LASTS: Lasts = Lasts { lock: SrwLock::new(), all: Cell::new([NONE; ROOM]) };
/// Empty zones asked,
static EMPTY: AtomicU64 = AtomicU64::new(0);
/// those that stay,
static KEPT: AtomicU64 = AtomicU64::new(0);
/// and which, in which steps.
static KEPT_SUM: AtomicU64 = AtomicU64::new(0);

/// Rows of this session.
static TOLD: AtomicU64 = AtomicU64::new(0);

/// Another session.
pub(super) fn forget() {
    LASTS.lock.with_exclusive(|| (0..ROOM).for_each(|n| LASTS.all.set_at(n, NONE)));
    [&EMPTY, &KEPT, &KEPT_SUM, &TOLD].into_iter().for_each(|count| count.store(0, Relaxed));
}

/// Zone `id` is held or let go, by `frames`.
pub(super) fn note(id: u64, frames: &[u32], doing: Doing) {
    let what = if doing.is_hold { b'h' } else { b'g' };
    noted(id, frames, if doing.is_own { what.to_ascii_uppercase() } else { what });
}

/// Zone `id` was found by the call that returns to `back`.
pub(super) fn touch(id: u64, back: u32, is_own: bool) {
    noted(id, &[back], if is_own { b'T' } else { b't' });
}

/// `what` is done with zone `id`.
fn noted(id: u64, frames: &[u32], what: u8) {
    let mut calls = [0; CALLS];
    calls.iter_mut().zip(frames).for_each(|(call, frame)| *call = *frame);
    let call = Call { tick: gate::tick(), calls, what };
    let n = id as usize % ROOM;
    LASTS.lock.with_exclusive(|| {
        let mut last = LASTS.all.at(n);
        if last.id != id {
            last = Last { id, ..NONE };
        }
        *(if what.eq_ignore_ascii_case(&b'h') { &mut last.held } else { &mut last.left }) = call;
        LASTS.all.set_at(n, last);
    });
}

/// How many hold zone `id` by X4's list.
pub(super) fn count(id: u64) -> i32 {
    listed(id).map_or(0, |(count, _)| count)
}

/// What X4's list says of zone `id`, under X4's lock.
fn listed(id: u64) -> Option<(i32, f64)> {
    let head = image::address(zone::global::REFERENCE_TABLE.rva);
    X4Lock::at(image::address(zone::global::REFERENCE_LOCK.rva)).plain(|| entry(head, id))
}

/// What X4's list says of zone `id`: the count and the time; `head` is the list's.
pub(super) fn entry(head: Address, id: u64) -> Option<(i32, f64)> {
    let mut node = head.offset(ROOT).load_plain::<Address>();
    for _ in 0..DEEP {
        if node.is_null() {
            return None;
        }
        let number = node.offset(NUMBER).load_plain::<u64>();
        if number == id {
            let count = node.offset(zone_reference_node::proposed::COUNT).load_plain::<i32>();
            return Some((count, node.offset(TIME).load_plain::<f64>()));
        }
        node = node.offset(if number < id { HIGHER } else { LOWER }).load_plain::<Address>();
    }
    None
}

/// X4's rule at the time `now`: a zone with this entry stays, though it is empty. `speed` is the clock's.
pub(super) fn stays((count, time): (i32, f64), now: f64, speed: f64) -> bool {
    count > 0 || time + speed.max(1.0) > now
}

/// X4 asks `zone`, on the frame's thread. If it goes, `is_shown` says whether this PC still holds it for itself.
pub(super) fn look(zone: Address, is_shown: impl FnOnce() -> bool) {
    let inside = zone.offset(INSIDE.0).load_plain::<Address>();
    if !inside.is_null() && inside.offset(INSIDE.1).load_plain::<u32>() != 0 {
        return;
    }
    EMPTY.fetch_add(1, Relaxed);
    let id = id_of(zone);
    let now = tls::block_load::<f64>(thread_state::GAME_TIME).unwrap_or(0.0);
    let speed = image::address(timer_base::global::SPEED.rva).load_plain::<f64>();
    let held = listed(id);
    let is_kept = held.is_some_and(|held| stays(held, now, speed));
    if !is_kept && !is_shown() {
        return;
    }
    let held = held.unwrap_or((0, now));
    let (tick, key) = (gate::tick(), world_identity::portable_key(id));
    if is_kept {
        KEPT.fetch_add(1, Relaxed);
        KEPT_SUM.fetch_add(mixed(id, tick, 2), Relaxed);
    }
    if TOLD.fetch_add(1, Relaxed) < ROWS {
        let last = LASTS.lock.with_exclusive(|| LASTS.all.at(id as usize % ROOM));
        let mut out = [0; ROW];
        let name = if is_kept { "ZONE_KEPT" } else { "ZONE_WENT" };
        let length =
            tell(&mut out, name, (tick, key), (held.0, now - held.1), (last.id == id).then_some(last));
        note_aside::write(&out[..length]);
    }
}

/// One row: the step, the zone's key, how many hold it by X4's list, how long ago somebody last held it, let it go or
/// found it; then, when it is known, the last hold and the last of the others: `Call`'s letter, the step, X4's calls.
fn tell(
    out: &mut [u8; ROW],
    name: &str,
    (tick, key): (u64, u64),
    (count, ago): (i32, f64),
    last: Option<Last>,
) -> usize {
    let mut row = Row::begin(out);
    row.append_text("[X4LAN] NATIVE_GATE ").append_text(name).append_text(" ");
    row.u64("tick", tick).hex_u64("zone", key);
    row.i64("count", count.into()).key("ago_ms").append_i64(x4::float::to_i64_c(ago * 1000.0));
    if let Some(last) = last {
        for (name, call) in [("held", last.held), ("left", last.left)] {
            if call.what != 0 {
                row.key(name).append_char(call.what).append_u64(call.tick);
                call.calls.into_iter().filter(|at| *at != 0).for_each(|at| {
                    row.append_text(",").append_hex_u64(at.into());
                });
            }
        }
    }
    row.append_text("\r\n");
    row.len().min(ROW)
}

/// The row's part.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("zh_empty", EMPTY.load(Relaxed)).u64("zh_kept", KEPT.load(Relaxed));
    row.hex_u64("zh_kept_sum", KEPT_SUM.load(Relaxed));
}

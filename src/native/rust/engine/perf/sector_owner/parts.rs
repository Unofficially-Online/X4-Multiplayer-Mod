//! A sector's turn in parts. Three things of a turn were one go each: to list the sector, to put its piece together, and
//! on the others to take it in. For the largest sectors each took 12 to 13 ms of one step (24 Dec, a piece of 958 KB).
//! With `X4MP_SECTOR_PARTS` the owner does the first two in portions, as it reads, and the piece goes in parts of so many
//! KB of what changed. Each part is a piece of its own (`pieces`) with a record of its own, and a message takes no more
//! of turns than one part may have (`Load`): so no PC takes in more in one step. What stands in which part:
//! session/own_snap/turn.h. Scripts hear, look and are answered with the last part alone; until then the sector stands
//! still on every PC, or what is told goes over a sector the others have only as told (`loose`, `flow`).
//! A turn whose owner leaves, or gives the sector away, ends with that on every PC: no part of it is done afterwards. Who
//! owns the sector next asks one of the others for its sums before it tells anything, so what was half told does no harm.
//! A sector with a battle in it is many times as much as others: the first parts have the size of the switch, those behind
//! them more (turn.h). They wait, so that never more than `AT_ONCE` of a turn stand before what else this PC tells, nor more
//! bytes on the lane than it has room for (`may_go`).
//! No save for somebody who joins falls between two parts: it is made when no sector has an owner (`travel`).
//! Goal: no step takes 5 ms for a turn, however large the sector is.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, net};

use super::records::{Numbers, TURN};
use super::{pieces, plan, travel};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// KB of what changed in one part. Unset, 0: a turn is one piece, and each of the three one go. Only the owner reads it.
const SWITCH: &CStr = c"X4MP_SECTOR_PARTS";
/// `pieces::MORE` of a part that others follow,
pub(super) const FOLLOWED: u64 = 3;
/// and of such a part of a turn before a hand-over: the ships it told stand still on every PC from its step on (`paused`), not
/// only from that of the last part. MEASURED in three games: 435 of 595 turns went in parts, up to eleven, one a step.
pub(super) const CLOSES: u64 = 6;

/// So many parts of a turn have the first size, and go one right after the other: turn.h OWN_SNAP_TURN_FEW.
const AT_ONCE: u64 = 22;

/// Bytes of a part instead while all sectors go at once (`travel::hurries`), and a step takes in as many of each PC: with
/// parts of 64 KB, one a step, the turns of 70 sectors had needed a thousand steps.
const HURRIED: u64 = 1 << 20;

/// See `SWITCH`, in bytes.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Turns of this PC that went in parts,
static TURNS: AtomicU64 = AtomicU64::new(0);
/// their parts,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and those of the turn with the most.
static MOST: AtomicU64 = AtomicU64::new(0);
/// Parts of this PC behind the first `AT_ONCE` of their turns,
static MORE: AtomicU64 = AtomicU64::new(0);
/// and the steps in which one of these had to wait.
static HELD: AtomicU64 = AtomicU64::new(0);
/// Parts done that others followed, of every owner: the same on every PC.
static DONE: AtomicU64 = AtomicU64::new(0);

/// A record with this `pieces::MORE` is a part, and others follow it.
pub(super) const fn is_followed(more: u64) -> bool {
    matches!(more, FOLLOWED | CLOSES)
}

/// `pieces::MORE` of a part that others follow, of a turn that `closes` its sector or not.
pub(super) const fn kind_of(closes: bool) -> u64 {
    if closes { CLOSES } else { FOLLOWED }
}

/// The next part of a turn, `gone` of which have gone, may go. The first one when none of this PC's parts is among the
/// `waiting` ones and there is a way (`has_way`), and `AT_ONCE` of them then; one behind them when fewer than that wait for a
/// message and there is room for its bytes (`has_room`).
pub(super) const fn may_go(gone: u64, waiting: u64, has_way: bool, has_room: bool) -> bool {
    match gone {
        0 => waiting == 0 && has_way,
        1..AT_ONCE => true,
        _ => waiting < AT_ONCE && has_room,
    }
}

/// So many parts of a turn have gone, and the next one had to wait in this step.
pub(super) fn count_held(gone: u64) {
    HELD.fetch_add((gone > 0).into(), Relaxed);
}

/// Which part each slot told last, when others follow it: its sector and its place in the turn, from 1 on.
pub(super) struct Chain([Cell<(u64, u64)>; PLAYERS_MAX + 1]);

impl Chain {
    /// Nobody told one.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new((0, 0)) }; PLAYERS_MAX + 1])
    }

    /// Part `part` of a turn of the sector `key` is here from `slot`, 0: all of the turn; `is_followed`: it is not the last.
    /// False: the part before it did not come.
    pub(super) fn takes(&self, slot: u32, key: u64, part: u64, is_followed: bool) -> bool {
        let Some(last) = self.0.get(slot as usize) else {
            return false;
        };
        let before = last.get();
        last.set(if is_followed { (key, part) } else { (0, 0) });
        part <= 1 || before == (key, part - 1)
    }
}

/// See `Chain`: the same on every PC.
static CHAIN: Chain = Chain::new();

/// What a message has of turns so far, so that no step has more to take in than one part may have.
pub(super) struct Load {
    /// Bytes at most, 0: any number.
    most: u64,
    /// Bytes it has.
    taken: Cell<u64>,
}

impl Load {
    /// Nothing yet, `most`: see there.
    pub(super) const fn new(most: u64) -> Self {
        Self { most, taken: Cell::new(0) }
    }

    /// The next record goes with it. False: in the next message. The first piece always goes, however large.
    pub(super) fn takes(&self, kind: u8, numbers: &Numbers) -> bool {
        if self.most == 0 || kind != TURN {
            return true;
        }
        let taken = self.taken.get();
        let all = taken + numbers[pieces::BYTES_AT];
        let goes = taken == 0 || all <= self.most;
        if goes {
            self.taken.set(all);
        }
        goes
    }
}

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    FULL.store(text.get(..length).and_then(plan::number).unwrap_or(0) << 10, Relaxed);
    CHAIN.0.iter().for_each(|last| last.set((0, 0)));
    [&MORE, &HELD].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// After so many bytes of what changed a part ends; 0: there are no parts.
pub(super) fn full() -> u64 {
    FULL.load(Relaxed)
}

/// The same for what is read or told now.
pub(super) fn now() -> u64 {
    part_of(full(), travel::hurries())
}

/// The bytes of a part of which `full` are one, when all sectors go at once (`hurries`) or not.
pub(super) const fn part_of(full: u64, hurries: bool) -> u64 {
    if hurries && full != 0 && full < HURRIED { HURRIED } else { full }
}

/// Nothing of a turn is one go.
pub(super) fn are_on() -> bool {
    full() != 0
}

/// Every PC: a record of a turn is here from `slot`. False: the part before it did not come.
pub(super) fn takes(slot: u32, numbers: &Numbers) -> bool {
    let is_followed = is_followed(numbers[pieces::MORE]);
    DONE.fetch_add(is_followed.into(), Relaxed);
    CHAIN.takes(slot, numbers[pieces::KEY], numbers[pieces::PART], is_followed)
}

/// This PC's turn goes in so many parts, 1: it is one piece.
pub(super) fn count_told(parts: u64) {
    if parts > 1 {
        TURNS.fetch_add(1, Relaxed);
        TOLD.fetch_add(parts, Relaxed);
        MOST.fetch_max(parts, Relaxed);
        MORE.fetch_add(parts.saturating_sub(AT_ONCE), Relaxed);
    }
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_tp_kb", full() >> 10);
    row.u64("sown_tp_turns", TURNS.load(Relaxed));
    row.u64("sown_tp_told", TOLD.load(Relaxed));
    row.u64("sown_tp_most", MOST.load(Relaxed));
    row.u64("sown_tp_more", MORE.load(Relaxed));
    row.u64("sown_tp_held", HELD.load(Relaxed));
    row.u64("sown_tp_done", DONE.load(Relaxed));
}

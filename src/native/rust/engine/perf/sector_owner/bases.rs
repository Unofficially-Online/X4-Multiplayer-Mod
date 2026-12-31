//! The first of the last turns of a sector that flies through them, as it came, so that the last one says only what it has
//! otherwise. In flight nearly every object has moved between the two, so the last turn tells them all once more, but most of
//! what is told of one is as it was. MEASURED in near14-meet: 2.0 MB for the first, 2.4 MB for the last 110 steps later, 330 and
//! 280 KB packed, and a player waits while they go.
//!
//! The records of the first say that it is to be kept (`KEPT`), and every PC keeps its bytes in the step such a record is done,
//! the owner too: what stands in anybody's world has flown on since, the bytes are the same for all. The owner packs the parts of
//! the next last turn behind them (`pack::Base`), and their records name the first piece of what they are packed behind.
//!
//! One for each slot is enough: a sector flies through its last turns when its owner's own player is in it. A turn that is not
//! whole here, or has no room, is no base, on all PCs alike, and the last one goes whole. Nobody is told of one he lacks: who
//! joins comes when no sector has an owner (`travel`), a base counts while its sector has the owner it had, and as long as
//! nobody has come.
//!
//! `sown_bs_kept` and `_full`, turns kept and turns without room, are the same on every PC. `sown_bs_parts`: pieces of this PC
//! packed behind one, with `_raw` bytes and `_packed` ones; above 0 this stands. Goal 0: `_missing`, pieces that came here
//! without what they are packed behind.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::{slice, slice_mut};
use x4::{Cell, Row};

use super::records::Numbers;
use super::{pack, parts, pieces, turns};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// `pieces::BASE` of a turn that is to be kept.
pub(super) const KEPT: u64 = u64::MAX;
/// Bytes kept of one turn, at most. MEASURED (test-meets-0517, 0517): a sector's first turn had 8,951,988 in 12 parts, in an
/// ordinary meeting, and with room for 4 MB nine of the twelve had none, so its last turn went whole. Windows gives the
/// room only where something is written.
pub(super) const ROOM: usize = 1 << 24;

/// The turn of one slot that is kept.
pub(super) struct Kept {
    /// Its bytes,
    room: [Cell<u64>; ROOM / size_of::<u64>()],
    /// so many,
    used: Cell<usize>,
    /// the number of its first piece, 0: none is kept,
    first: Cell<u64>,
    /// and its next part, 0: it is whole.
    next: Cell<u64>,
}

impl Kept {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self {
            room: [const { Cell::new(0) }; ROOM / size_of::<u64>()],
            used: Cell::new(0),
            first: Cell::new(0),
            next: Cell::new(0),
        }
    }

    /// The first `bytes` of the room.
    fn bytes(&self, bytes: usize) -> &'static mut [u8] {
        slice_mut(self.room.as_ptr().cast::<u8>().cast_mut(), bytes)
    }

    /// The turn whose first piece has the number `first`, when it is whole.
    pub(super) fn whole(&self, first: u64) -> Option<&'static [u8]> {
        let is_whole = first != 0 && self.first.get() == first && self.next.get() == 0;
        is_whole.then(|| &*self.bytes(self.used.get()))
    }

    /// The next `piece` of a turn, with this `number`: its `part`, from 1 on, 0: all of it; `is_followed`: it is not the last.
    /// From which byte on it stands here; None: it has no room, or the part before it did not come, and nothing is kept.
    pub(super) fn takes(&self, number: u64, [part, is_followed]: [u64; 2], piece: &[u8]) -> Option<usize> {
        if part <= 1 {
            self.used.set(0);
            self.first.set(number);
            self.next.set(1);
        }
        let from = self.used.get();
        let end = from + piece.len();
        if self.first.get() == 0 || self.next.get() != part.max(1) || end > ROOM {
            self.first.set(0);
            return None;
        }
        self.bytes(end)[from..].copy_from_slice(piece);
        self.used.set(end);
        self.next.set(if is_followed != 0 { part + 1 } else { 0 });
        Some(from)
    }
}

/// See `Kept`, by slot.
static TURNS: [Kept; PLAYERS_MAX + 1] = [const { Kept::new() }; PLAYERS_MAX + 1];
/// What `pack::index` found in this PC's own.
static HEADS: [Cell<u32>; size_of::<pack::BaseHeads>() / 4] =
    [const { Cell::new(0) }; size_of::<pack::BaseHeads>() / 4];

/// What this PC told to be kept: of which sector,
static SECTOR: Cell<u64> = Cell::new(0);
/// the number of its first piece, 0: none went,
static FIRST: Cell<u64> = Cell::new(0);
/// and who was there.
static THERE: Cell<u32> = Cell::new(0);
/// How this PC's turn that is read or goes now is told.
static WAY: Cell<Way> = Cell::new(Way::Whole);

/// Turns that were kept,
static WHOLE: AtomicU64 = AtomicU64::new(0);
/// and those that had no room.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Pieces of this PC that were packed behind one,
static PARTS: AtomicU64 = AtomicU64::new(0);
/// their bytes,
static RAW: AtomicU64 = AtomicU64::new(0);
/// and those that went.
static PACKED: AtomicU64 = AtomicU64::new(0);
/// Pieces that came without what they are packed behind.
static MISSING: AtomicU64 = AtomicU64::new(0);

/// How a turn is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// As ever.
    Whole,
    /// So, and it is to be kept.
    ToKeep,
    /// Behind the one whose first piece has this number.
    Behind(u64),
}

/// How a last turn of the sector `key` is told: `flies`, it does so in flight; `told`, of which sector the kept one is and the
/// number of its first piece; `is_whole`, it is; `there`, who was there then and who is now.
pub(super) const fn way_of(key: u64, flies: bool, told: [u64; 2], is_whole: bool, there: [u32; 2]) -> Way {
    if !flies {
        Way::Whole
    } else if told[0] != key || told[1] == 0 {
        Way::ToKeep
    } else if is_whole && there[1] & !there[0] == 0 {
        Way::Behind(told[1])
    } else {
        Way::Whole
    }
}

/// This PC's own.
fn own() -> &'static Kept {
    &TURNS[(view_points::local_slot_now() as usize).min(PLAYERS_MAX)]
}

/// This PC begins to read a turn of its sector `key`: see `way_of`.
pub(super) fn begin(key: u64, flies: bool) {
    let first = FIRST.get();
    let there = [THERE.get(), turns::who_is_there()];
    let way = way_of(key, flies, [SECTOR.get(), first], own().whole(first).is_some(), there);
    if way == Way::ToKeep {
        SECTOR.set(key);
        FIRST.set(0);
        THERE.set(there[1]);
    }
    WAY.set(way);
}

/// The sector `key` has another owner, or none: what was kept of it counts no more for what this PC tells.
pub(super) fn ends(key: u64) {
    if SECTOR.get() == key {
        SECTOR.set(0);
    }
}

/// What a piece of this PC's turn of the `kind` is packed behind, if anything.
pub(super) fn behind(kind: u64) -> Option<pack::Base<'static>> {
    let Way::Behind(first) = WAY.get() else {
        return None;
    };
    let bytes = own().whole(first).filter(|_| turns::shuts(kind))?;
    Some(pack::Base { bytes, heads: slice(HEADS.as_ptr().cast::<u32>(), HEADS.len()).first_chunk()? })
}

/// `pieces::BASE` of the record of such a piece with this `number`, `raw` bytes and `packed` ones; `is_behind`: `behind` had
/// something for it.
pub(super) fn tells(kind: u64, number: u64, is_behind: bool, [raw, packed]: [u64; 2]) -> u64 {
    match WAY.get() {
        Way::Behind(first) if is_behind => {
            PARTS.fetch_add(1, Relaxed);
            RAW.fetch_add(raw, Relaxed);
            PACKED.fetch_add(packed, Relaxed);
            first
        }
        Way::ToKeep if turns::shuts(kind) => {
            if FIRST.get() == 0 {
                FIRST.set(number);
            }
            KEPT
        }
        _ => 0,
    }
}

/// Every PC, in the step of a turn's record: the piece these `numbers` of `slot` name, as `pieces::fetch`; it is kept when they
/// say so.
pub(super) fn fetch(slot: u32, numbers: &Numbers) -> Option<&'static [u8]> {
    let kept = TURNS.get(slot as usize)?;
    match numbers[pieces::BASE] {
        0 => pieces::fetch(slot, numbers),
        KEPT => {
            let piece = pieces::fetch(slot, numbers)?;
            keep(kept, slot, numbers, piece);
            Some(piece)
        }
        first => {
            let base = kept.whole(first);
            if base.is_none() {
                MISSING.fetch_add(1, Relaxed);
            }
            pieces::fetch_behind(base?, slot, numbers)
        }
    }
}

/// The owner, who does not write his own turn into his world: it is kept all the same, when it is to be.
pub(super) fn keep_own(slot: u32, numbers: &Numbers) {
    if numbers[pieces::BASE] == KEPT {
        fetch(slot, numbers);
    }
}

/// See `fetch`.
fn keep(kept: &Kept, slot: u32, numbers: &Numbers, piece: &[u8]) {
    let part = numbers[pieces::PART];
    let is_followed = parts::is_followed(numbers[pieces::MORE]);
    let Some(from) = kept.takes(numbers[0], [part, is_followed.into()], piece) else {
        FULL.fetch_add(1, Relaxed);
        return;
    };
    if !is_followed {
        WHOLE.fetch_add(1, Relaxed);
    }
    let heads = slice_mut(HEADS.as_ptr().cast::<u32>().cast_mut(), HEADS.len()).first_chunk_mut();
    if slot == view_points::local_slot_now()
        && let Some(heads) = heads
    {
        if from == 0 {
            heads.fill(0);
        }
        pack::index(kept.bytes(from + piece.len()), from, heads);
    }
}

/// Another session begins.
pub(super) fn forget() {
    TURNS.iter().for_each(|kept| kept.first.set(0));
    SECTOR.set(0);
    FIRST.set(0);
    WAY.set(Way::Whole);
}

/// The part of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_bs_kept", WHOLE.load(Relaxed));
    row.u64("sown_bs_full", FULL.load(Relaxed));
    row.u64("sown_bs_parts", PARTS.load(Relaxed));
    row.u64("sown_bs_raw", RAW.load(Relaxed));
    row.u64("sown_bs_packed", PACKED.load(Relaxed));
    row.u64("sown_bs_missing", MISSING.load(Relaxed));
}

//! A ship that leaves an owned sector, as every PC gets it. Between two steps the owner writes down the ship and all that
//! is docked in it: the crossing X4 asked for, the pilots' orders and what their scripts keep, what the holds hold, and
//! what moves it all. That is a piece. A message has no room for it, so it goes beside, and a record names it
//! (`records::PIECE`). In the record's step every PC, the owner too, makes the ship what the piece says and lets it cross
//! (`leave`). What the owner's sector did to the ship since then is as if it had not been. One with a player aboard may be told
//! before the sector it goes to lets it in, and lies aside until then (`meanwhile`).
//! A piece is written only while no record of this PC about the ship is on its way: what it tells is not in the ship yet.
//! Between two sectors of one owner only the crossing goes, with who is aboard (`aboard`): the ship stays the owner's. Not so
//! when it tows something: that crosses in the same step on every PC, so every PC must have it on the rope.
//! A sector's turn (`turns`) goes the same way: a piece beside the messages, and a record that names it.
//! A piece goes packed (`pack`), and that in short codes (`squeeze`), over the lane for big player data
//! (session/own_snap/piece_lane.h) or, in a test on one PC, through a folder. Its record leaves this PC once every PC has the
//! piece, so nobody ever waits for one, and what was told after it waits behind it. How long that takes says in which step the
//! record comes, and that is one for all.
//! Goal: what a sector sends out reaches the others in some steps, whoever works it out.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::{slice, slice_mut};
use x4::data::component;
use x4::{Address, Cell, Row, gate, guard, lockstep, os, registry, thread};

use super::leave::{self, Leaving};
use super::records::{self, Numbers};
use super::values::Reader;
use super::{
    aboard, absent, again, against, bases, bodies_along, borders, chased, equal, flies, hangs, known, level,
    local, meanwhile, mend, missed, onward, orders, pack, parts, pilot, region_things, resumes, saves,
    spaces, squeeze, standing, stepped, stores, trade, traffic, travel, turned, turns, waits, whereto,
};
use crate::determinism::attention::view_points;
use crate::perf::pipe_path;
use crate::perf::step_breakdown::{qpc_freq, qpc_to_us};

/// Bytes of a piece at most: a carrier with a hundred ships docked. One larger is lost.
pub(super) const ROOM: usize = 1 << 24;
/// Objects in one ship, with all that is docked in it, at most.
const OBJECTS: usize = 1 << 14;
/// Ships written down between two steps, at most; the others wait a step.
const EACH_STEP: usize = 4;
/// Seconds a PC waits for a piece that is on its way through a folder.
const PATIENCE_S: u64 = 60;
/// What `Doors::find` says of a piece nobody need wait for.
const NEVER: i64 = -2;
/// No sector is written down while more bytes of this PC are on their way than fill the line: whatever this PC tells
/// waits behind them, and more of them make nothing faster. At least so many, which a home line takes in half a second,
const SECTORS_WAIT: i64 = 64 << 10;
/// and at most so many. No ship while twice as many are, but never more than these.
const SHIPS_WAIT: i64 = 256 << 10;
/// At most so many of both kinds, whatever the line takes, while all sectors go at once (`travel::hurries`): the line is
/// never empty then, and what has to come behind a sector's turn does not wait for all the others.
const HURRIED_WAIT: i64 = 1 << 20;
/// No part of a turn behind its first ones goes while so many bytes are on their way: a lane has room for 32 MB of all PCs
/// (core/net/bulk_lane.h BLANE_STORE_MAX), and a piece without room is lost.
const PARTS_WAIT: i64 = 4 << 20;
/// After so many steps with no way for what this PC has to tell the lane counts as not there, and the game is out of step: three
/// minutes at 30 steps a second. What only comes late is not lost: every PC does it in the step its record names, whenever
/// that is, so nothing parts by it. MEASURED (row 643, three rounds of players on 1 January 2027): with 900 a game was called
/// out of step twice while the worlds were alike, for a piece some player far away confirmed after 934 and after 1,509 steps.
pub(super) const SHUT_STEPS: u64 = 5_400;
/// From here on a wait is counted as a long one (`sown_pc_late`).
const LATE_STEPS: u64 = 900;
/// While so many records that name a piece of this PC wait for a message it begins no new ones. All PCs have those pieces and
/// must keep them till their names come, and a store has room for 1,024 of all PCs (core/net/bulk_lane.h BLANE_RECORDS): of
/// seven others' each so many, and those on their way. A lane that goes never has as many: a message takes four of them.
const BEHIND_MOST: u64 = 96;
/// 0, the red game: it begins new ones all the same.
const UNREAD_SWITCH: &CStr = c"X4MP_LANE_UNREAD";
/// Where a piece's record has its bytes,
pub(super) const BYTES_AT: usize = 1;
/// and after which step it was written,
pub(super) const WRITTEN_AT: usize = 3;
/// and the key of what it is about.
pub(super) const KEY: usize = 4;
/// and what kind of a turn it is of (`turns`),
pub(super) const MORE: usize = 5;
/// and which part of it, from 1 on (`parts`); 0: all.
pub(super) const PART: usize = 6;
/// and what a turn is packed behind, or that it is to be kept for that (`bases`); 0: neither.
pub(super) const BASE: usize = 7;

/// Off, on every PC alike: what `pack` left goes as it is. Who reads a piece sees which way it came by its first byte.
const CODES_SWITCH: &CStr = c"X4MP_PIECE_CODES";
/// See `CODES_SWITCH`.
static HAS_CODES: Cell<bool> = Cell::new(true);

/// The highest bit of a piece's number: no record names it. The others are made of what it is about (`post_named`).
const NAMED: u64 = 1 << 63;

/// See `Doors::send`.
pub(super) type SendFn = extern "C" fn(u32, u64, *const u8, usize) -> i32;

/// What C does for a piece (session/own_snap/own_snap.h).
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Doors {
    /// The runtime IDs of an object, of all under it and, for a ship, of what it tows, into a list with this much room; how
    /// many there are, -1: X4 keeps them otherwise.
    pub(super) under: extern "C" fn(u64, *mut u64, usize) -> i64,
    /// What moves the object with this runtime ID and all under it, after this step; the bytes, -1: no room.
    pub(super) state: extern "C" fn(u64, u64, *mut u8, usize) -> i64,
    /// Write such a state into this world; how many of its objects are not here or otherwise, -1: it is none.
    pub(super) set: extern "C" fn(*const u8, usize) -> i64,
    /// What the ship is after its crossing, in one number, the same on every PC; it is noted for the log.
    pub(super) mark: extern "C" fn(u64, u64, u64) -> u64,
    /// Send this slot's piece with this number to every PC; 0: it did not go.
    pub(super) send: SendFn,
    /// The piece of that slot with that number; its bytes, -1: it is not here yet, `NEVER`: it will not come.
    pub(super) find: extern "C" fn(u32, u64, *mut u8, usize) -> i64,
    /// Every PC has this PC's piece with this number: 1; 0: not yet; -1: there is none.
    pub(super) held: extern "C" fn(u64) -> i32,
    /// Bytes of this PC's pieces that not every PC has yet; -1: none can go now.
    pub(super) on_way: extern "C" fn() -> i64,
    /// Bytes on their way that just fill this PC's line, 0 where nobody knows.
    pub(super) fills: extern "C" fn() -> i64,
    /// The ships in the docks of the object with this runtime ID, each with its dock, both by runtime ID, into a list with
    /// room for so many; how many, -1: more, or X4 keeps them otherwise.
    pub(super) aboard: extern "C" fn(u64, *mut u64, usize) -> i64,
    /// Aboard the object with this key are these ships, each with its dock, both by key, and nobody else; then how many
    /// were let go, were put aboard, are not here, are not as told. 1: it is a ship that is about to cross, and lets go of the
    /// dock it lies in; the last number is 1 when it did, and 2 when X4 left it there.
    pub(super) are_aboard: extern "C" fn(u64, *const u64, usize, i32, *mut u32),
    /// The ship with this key steers from now on, with a flight model, where it flies free; 1: it did not, or had none.
    pub(super) steers: extern "C" fn(u64) -> i32,
    /// The object with this key goes into the zone or the dock with that one. 1: it was elsewhere here, 0: it is there, -1:
    /// it can not go there.
    pub(super) into: extern "C" fn(u64, u64) -> i32,
    /// The same of a ship with a player in it, which `into` leaves alone: out of the dock it lies in here, and there.
    pub(super) moors: extern "C" fn(u64, u64) -> i32,
    /// The ship with this runtime ID tows something, in its own sector: 1.
    pub(super) tows: extern "C" fn(u64) -> i32,
    /// The way around others the autopilot at this address has is given back; what was found (`anew`).
    pub(super) anew: extern "C" fn(usize) -> u32,
    /// The scripts of the people of the ship with this runtime ID are about to end, 0, or have ended, 1 (`ends`). 0, or how many
    /// engines and, from bit 32 on, others were put back; -1: it could not be done.
    pub(super) ends: extern "C" fn(u64, i32) -> i64,
    /// The ship with this runtime ID and what it tows are in no highway's scene any longer (`tunnels`).
    pub(super) leaves_scene: extern "C" fn(u64),
    /// What the ship with this runtime ID can fly is worked out once more; a number of it before and one now go to the pointer. 1:
    /// it was something else, 0: the same, less: it could not be done (`powers`).
    pub(super) powers: extern "C" fn(u64, *mut u64) -> i32,
    /// A player waits for a sector this PC hands over, 1, or does not, 0: its pieces have the whole line, or their share of it.
    pub(super) hurry: extern "C" fn(i32),
    /// One number of the guns among the objects with these runtime IDs, so many, and two bits of its parts to the pointer; 0:
    /// they could not be read (session/own_snap/guns_of.h, `forts`).
    pub(super) guns: extern "C" fn(*const u64, usize, *mut u64) -> u32,
    /// The same guns written down after this step; the bytes, -1: no room, or there is none.
    pub(super) guns_state: extern "C" fn(*const u64, usize, u64, *mut u8, usize) -> i64,
    /// Guns are as such bytes say; how many of them are not here, -1: the bytes are none.
    pub(super) guns_set: extern "C" fn(*const u8, usize) -> i64,
    /// What somebody picks up just now among the objects with these runtime IDs, so many, holds still from now on where it is
    /// (session/own_snap/rests_of.h); how many there were.
    pub(super) rests: extern "C" fn(*const u64, usize) -> u32,
    /// The ship with this key lets go of the dock it lies in and is put into it again (session/own_snap/aboard_of.h); 1: it
    /// lies there, 0: it lies in none, is a player's or not whole, or X4 did not do it.
    pub(super) lies_anew: extern "C" fn(u64) -> i32,
    /// What the ship with this runtime ID tows begins from it in its next step, whatever it did here (`tows`). 1: it would have
    /// flown on, 0: it would have begun so anyway, -1: the ship tows nothing.
    pub(super) load_anew: extern "C" fn(u64) -> i32,
}

/// See `Doors`; None: nothing leaves an owned sector in this session.
static DOORS: Cell<Option<Doors>> = Cell::new(None);
/// The piece written or done now, on the frame thread.
static PIECE: [Cell<u64>; ROOM / 8] = [const { Cell::new(0) }; ROOM / 8];
/// The same piece packed, as it goes and comes.
static PACKED: [Cell<u64>; ROOM / 8] = [const { Cell::new(0) }; ROOM / 8];
/// The same in codes as it goes, or out of them as it came (`squeeze`).
static CODED: [Cell<u64>; ROOM / 8] = [const { Cell::new(0) }; ROOM / 8];
/// The same out of its codes again, before it goes (`comes_out`).
static PROOF: [Cell<u64>; ROOM / 8] = [const { Cell::new(0) }; ROOM / 8];
/// See `squeeze::Tables`.
static TABLES: [Cell<u16>; size_of::<squeeze::Tables>() / 2] =
    [const { Cell::new(0) }; size_of::<squeeze::Tables>() / 2];
/// See `pack::Heads`.
static HEADS: [Cell<u32>; size_of::<pack::Heads>() / 4] =
    [const { Cell::new(0) }; size_of::<pack::Heads>() / 4];
/// The runtime IDs of the ship written now.
static UNDER: [Cell<u64>; OBJECTS] = [const { Cell::new(0) }; OBJECTS];

/// Pieces of this PC in the session, sectors' too: the number of the last one.
static SENT: AtomicU64 = AtomicU64::new(0);
/// Those of them that were told while another one was read (`post_beside`).
static BESIDE: AtomicU64 = AtomicU64::new(0);
/// The bytes of the ships' pieces,
static BYTES: AtomicU64 = AtomicU64::new(0);
/// and those of the longest.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// Bytes a sector's turn brings into the line, packed: the mean of the last ones,
static TURN_BYTES: AtomicU64 = AtomicU64::new(0);
/// and of the one whose parts go now, so far.
static TURN_SO_FAR: AtomicU64 = AtomicU64::new(0);
/// Bytes of all pieces, packed,
static SENT_BYTES: AtomicU64 = AtomicU64::new(0);
/// and those that went for them, in codes.
static CODED_BYTES: AtomicU64 = AtomicU64::new(0);
/// Pieces that went without, for they are hardly smaller so.
static PLAIN: AtomicU64 = AtomicU64::new(0);
/// Pieces that did not come out of their codes as they were, so they went without. Goal 0.
static MISCODED: AtomicU64 = AtomicU64::new(0);
/// Pieces that came and could not be unpacked. Goal 0: more say that another PC sends them in another form.
static UNREAD: AtomicU64 = AtomicU64::new(0);
/// The longest time in microseconds one was packed, and put into codes.
static PACK_US: AtomicU64 = AtomicU64::new(0);
/// Steps a ship waited because a record about it was on its way,
static BUSY: AtomicU64 = AtomicU64::new(0);
/// and because the pieces before it were.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Steps in which no sector's turn began for the same reason.
static SECTORS_FULL: AtomicU64 = AtomicU64::new(0);
/// Steps since something of this PC went, while something waits,
static SHUT: AtomicU64 = AtomicU64::new(0);
/// at most,
static SHUT_MAX: AtomicU64 = AtomicU64::new(0);
/// and how often for `LATE_STEPS`: before row 643 each of them put the game out of step.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Pieces that did not go, did not come or were none. More than 0: out of step.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Records of this PC that wait and name a piece,
static BEHIND: AtomicU64 = AtomicU64::new(0);
/// at most,
static BEHIND_MAX: AtomicU64 = AtomicU64::new(0);
/// and so many there may be: `BEHIND_MOST`.
static BEHIND_MAY: AtomicU64 = AtomicU64::new(BEHIND_MOST);
/// So often something asked for a way and had none because of them.
static BEHIND_FULL: AtomicU64 = AtomicU64::new(0);
/// They (`told_whole`): each PC's own.
static WHOLE: AtomicU64 = AtomicU64::new(0);
/// Objects of a piece that are not here, or otherwise.
static APART: AtomicU64 = AtomicU64::new(0);
/// Steps from a piece to its record, at most.
static DELAY_MAX: AtomicU64 = AtomicU64::new(0);
/// The longest time in microseconds one was written,
static WRITE_US: AtomicU64 = AtomicU64::new(0);
/// waited for,
static WAIT_US: AtomicU64 = AtomicU64::new(0);
/// or done.
static DONE_US: AtomicU64 = AtomicU64::new(0);
/// Pieces done,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and the time all of them took: what leaves the traffic lanes, X4's own state of the ship, its holds and stores, those
/// docked in it, the crossing itself, the people and the rest.
static SPENT_US: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
/// The part of `SPENT_US` a ship's state takes.
const STATE_US: usize = 1;
/// Made of what every ship was after its crossing, in order: the same number on every PC.
static MARK: AtomicU64 = AtomicU64::new(0);

/// A piece as it is read.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Piece<'a> {
    /// What X4 asked for.
    pub(super) crossing: Leaving,
    /// See `orders::take`.
    pub(super) orders: &'a [u8],
    /// See `trade::holds::write`.
    pub(super) holds: &'a [u8],
    /// See `stores::write`.
    pub(super) stores: &'a [u8],
    /// See `travel::write_posts`.
    pub(super) people: &'a [u8],
    /// See `level::write`; nothing: no player flies it.
    pub(super) helm: &'a [u8],
    /// See `turned::write`.
    pub(super) turned: &'a [u8],
    /// See `Doors::state`; of a crossing between two sectors of one owner: see `aboard::write`.
    pub(super) state: &'a [u8],
}

impl<'a> Piece<'a> {
    /// The piece in `bytes`; None: they are none.
    pub(super) fn read(bytes: &'a [u8]) -> Option<Self> {
        let mut from = Reader(bytes);
        let crossing = Leaving::read(&mut from)?;
        let mut part = || {
            let bytes = from.word()? as usize;
            from.bytes(bytes)
        };
        Some(Self {
            crossing,
            orders: part()?,
            holds: part()?,
            stores: part()?,
            people: part()?,
            helm: part()?,
            turned: part()?,
            state: from.0,
        })
    }
}

/// A piece as it is written: the crossing first, then its parts.
pub(super) struct Writing<'a> {
    /// The room.
    room: &'a mut [u8],
    /// Bytes written.
    used: usize,
}

impl<'a> Writing<'a> {
    /// A piece without a crossing begins in `room`.
    pub(super) const fn bare(room: &'a mut [u8]) -> Self {
        Self { room, used: 0 }
    }

    /// The piece of `crossing` begins in `room`; None: too little.
    pub(super) fn begin(room: &'a mut [u8], crossing: &Leaving) -> Option<Self> {
        let used = crossing.write(room)?;
        Some(Self { room, used })
    }

    /// `write` writes the next part, which gets the count of its bytes in front; None: it had no room.
    pub(super) fn part(&mut self, write: impl FnOnce(&mut [u8]) -> Option<usize>) -> Option<()> {
        let (length, rest) = self.room.get_mut(self.used..)?.split_first_chunk_mut()?;
        let bytes = write(rest)?;
        *length = (bytes as u32).to_le_bytes();
        self.used += length.len() + bytes;
        Some(())
    }

    /// `write` writes the last part; the bytes of the piece, None: it had no room.
    pub(super) fn end(self, write: impl FnOnce(&mut [u8]) -> Option<usize>) -> Option<usize> {
        write(self.room.get_mut(self.used..)?).map(|bytes| self.used + bytes)
    }
}

/// A number made of `bytes`: a piece is the one its record names.
pub(super) fn digest(bytes: &[u8]) -> u64 {
    bytes.chunks(size_of::<u64>()).fold(bytes.len() as u64, |mark, part| {
        let mut long = [0; size_of::<u64>()];
        long[..part.len()].copy_from_slice(part);
        lockstep::mix(mark ^ u64::from_le_bytes(long))
    })
}

/// The room for a piece.
pub(super) fn room() -> &'static mut [u8] {
    slice_mut(PIECE.as_ptr().cast::<u8>().cast_mut(), ROOM)
}

/// What `write` leaves in the room for a piece, for this PC alone: its bytes. None: it had no room.
pub(super) fn with_room(write: impl FnOnce(&mut [u8]) -> Option<usize>) -> Option<&'static [u8]> {
    let bytes = write(room())?;
    let piece: &[u8] = room();
    piece.get(..bytes)
}

/// The room for a packed one.
fn packed_room() -> &'static mut [u8] {
    slice_mut(PACKED.as_ptr().cast::<u8>().cast_mut(), ROOM)
}

/// The room for one in codes, or for a packed one that came in them.
fn coded_room() -> &'static mut [u8] {
    slice_mut(CODED.as_ptr().cast::<u8>().cast_mut(), ROOM)
}

/// At the session's arm: whether pieces go in codes.
pub(super) fn begins() {
    HAS_CODES.set(turns::number(CODES_SWITCH) != Some(0));
}

/// `piece` packed, behind `base` if there is one, as it goes; None: it has no room.
fn packed(base: Option<pack::Base<'_>>, piece: &[u8]) -> Option<&'static [u8]> {
    let from = os::performance_counter();
    let heads = slice_mut(HEADS.as_ptr().cast::<u32>().cast_mut(), HEADS.len()).first_chunk_mut()?;
    let bytes = pack::pack(base, piece, heads, packed_room().get_mut(1..)?)?;
    let mut sent = squeeze::sent(packed_room().get_mut(..=bytes)?, coded_room(), HAS_CODES.get())?;
    if sent.first() == Some(&squeeze::CODED) && !comes_out(sent, packed_room().get(1..=bytes)?) {
        MISCODED.fetch_add(1, Relaxed);
        sent = squeeze::sent(packed_room().get_mut(..=bytes)?, coded_room(), false)?;
    }
    PACK_US.fetch_max(us_since(from), Relaxed);
    SENT_BYTES.fetch_add(bytes as u64, Relaxed);
    CODED_BYTES.fetch_add(sent.len() as u64, Relaxed);
    PLAIN.fetch_add((sent.first() == Some(&squeeze::PLAIN)).into(), Relaxed);
    Some(sent)
}

/// Where codes are looked up.
fn tables() -> Option<&'static mut squeeze::Tables> {
    slice_mut(TABLES.as_ptr().cast::<u16>().cast_mut(), TABLES.len()).first_chunk_mut()
}

/// `sent`, in codes, comes out of them as `packed`. Asked before it goes: one that nobody can read would be missed on every
/// other PC at once.
pub(super) fn comes_out(sent: &[u8], packed: &[u8]) -> bool {
    let proof = slice_mut(PROOF.as_ptr().cast::<u8>().cast_mut(), ROOM);
    tables().and_then(|tables| squeeze::opened(sent, tables, proof)).is_some_and(|came| came == packed)
}

/// The piece that came as `sent`, packed behind `base`, into the room for a piece; its bytes, None: it is no such form.
fn unpacked(base: &[u8], sent: &[u8]) -> Option<usize> {
    pack::unpack(base, squeeze::opened(sent, tables()?, coded_room())?, room())
}

/// For a test that weighs the parts of a piece: what `bytes` come to when they are packed alone; as they are without room.
fn packs_to(bytes: &[u8]) -> u64 {
    slice_mut(HEADS.as_ptr().cast::<u32>().cast_mut(), HEADS.len())
        .first_chunk_mut()
        .and_then(|heads| pack::pack(None, bytes, heads, packed_room()))
        .unwrap_or(bytes.len()) as u64
}

/// A record of `kind` names a piece. One that does and is not in this list leaves at once, and is lost on every PC the piece comes
/// to after it: so `post_part` counts it as lost.
pub(super) const fn has_one(kind: u8) -> bool {
    matches!(
        kind,
        records::PIECE
            | records::TURN
            | records::SUMS
            | records::PEOPLE
            | records::HANDED
            | records::LOT
            | records::EQUAL
            | records::AGAIN
            | records::MEND
            | records::SAVED
            | records::QUICK
            | records::NEWER
            | records::OCTREES
            | records::LISTS
            | records::TURNED
    )
}

/// The record names no piece.
pub(super) fn names_none(kind: u8, numbers: &Numbers) -> bool {
    match kind {
        records::AGAIN | records::QUICK => numbers[BYTES_AT] == 0,
        records::EQUAL => equal::is_mark(numbers),
        records::MEND => mend::names_none(numbers),
        records::SAVED => saves::names_none(numbers),
        records::SUMS => absent::is_bare(numbers),
        kind => !has_one(kind),
    }
}

/// The record leaves this PC: every PC has the piece it names, or it names none.
pub(super) fn is_held(kind: u8, numbers: &Numbers) -> bool {
    if names_none(kind, numbers) {
        return true;
    }
    let held = DOORS.get().map_or(-1, |doors| (doors.held)(numbers[0]));
    if held < 0 {
        LOST.fetch_add(1, Relaxed);
    }
    held > 0
}

/// After this PC's message of every step: its records `wait` for a piece, or no piece can go at all. When that lasts for
/// `SHUT_STEPS`, the lane is not there or somebody never got the piece: the game is out of step, and everybody hears so, until
/// the piece has come after all (`lost`). And the line hears whether a player waits for what goes over it.
pub(super) fn count_shut(wait: bool) {
    if let Some(doors) = DOORS.get() {
        (doors.hurry)(travel::is_quick_now().into());
    }
    // The question notes what every PC has by now, before the lane needs its room again.
    let on_way = DOORS.get().map_or(0, |doors| (doors.on_way)());
    let steps = steps_shut(SHUT.load(Relaxed), wait || has_no_way(on_way, travel::others_are_there()));
    SHUT.store(steps, Relaxed);
    SHUT_MAX.fetch_max(steps, Relaxed);
    if steps == LATE_STEPS {
        LATE.fetch_add(1, Relaxed);
    }
}

/// After this PC's message of every step: `many` of the records that wait name a piece.
pub(super) fn count_behind(many: u64) {
    BEHIND.store(many, Relaxed);
    BEHIND_MAX.fetch_max(many, Relaxed);
}

/// No piece can go: `on_way` is what the lane says. While nobody else plays there is no lane and nobody to tell, and that is no
/// loss: a host who was alone for `SHUT_STEPS` was out of step for good, and whoever joined him then was sent away in the
/// first step both had (MEASURED, line-late-0511: shut from step 1, lost in 901, joined in 3,579).
pub(super) const fn has_no_way(on_way: i64, others: bool) -> bool {
    on_way < 0 && others
}

/// The steps in a row it was shut, after `before` of them.
pub(super) const fn steps_shut(before: u64, shut: bool) -> u64 {
    if shut { before + 1 } else { 0 }
}

/// After so many `steps` in a row it is out of step; the first one in which something goes takes that back.
pub(super) const fn is_shut_for_good(steps: u64) -> bool {
    steps >= SHUT_STEPS
}

/// Fewer than `most` bytes are on their way and not too many pieces wait for their names, so that another may go.
fn has_way(most: i64) -> bool {
    if BEHIND.load(Relaxed) >= BEHIND_MAY.load(Relaxed) {
        BEHIND_FULL.fetch_add(1, Relaxed);
        return false;
    }
    DOORS.get().is_some_and(|doors| (0..most).contains(&(doors.on_way)()))
}

/// The bytes on their way from which on no sector's turn begins, on a line that so many `fill`.
/// Each PC has its own: it only says when an owner begins a turn, and the turn's record says the step for all.
pub(super) const fn sectors_wait(fill: i64) -> i64 {
    if fill < SECTORS_WAIT {
        SECTORS_WAIT
    } else if fill > SHIPS_WAIT {
        SHIPS_WAIT
    } else {
        fill
    }
}

/// The bytes on their way from which on no ship is written down, on such a line.
pub(super) const fn ships_wait(fill: i64) -> i64 {
    let most = 2 * sectors_wait(fill);
    if most < SHIPS_WAIT { most } else { SHIPS_WAIT }
}

/// The bytes on their way from which on no sector's turn begins now, and those from which on no ship is written down.
fn most_on_way() -> [i64; 2] {
    let fill = line_fills();
    let fills = travel::hurries() || travel::is_quick_now() || saves::is_hurried();
    if fills { [HURRIED_WAIT, 2 * HURRIED_WAIT] } else { [sectors_wait(fill), ships_wait(fill)] }
}

/// What fills this PC's line, 0: nobody knows.
fn line_fills() -> i64 {
    DOORS.get().map_or(0, |doors| (doors.fills)())
}

/// A sector's piece may go now; else its turn waits, and the round gets longer.
pub(super) fn sectors_have_way() -> bool {
    sectors_have_way_behind(0)
}

/// The same for one more, when so many turns of this PC have begun and told nothing yet: what they will bring counts as if
/// it were on its way. Without that one free moment let eight sectors begin, which then stood still for one another.
pub(super) fn sectors_have_way_behind(turns: usize) -> bool {
    has_way(left_behind(most_on_way()[0], turns, TURN_BYTES.load(Relaxed)))
}

/// What `most` leaves behind `turns` turns of `each` bytes.
pub(super) const fn left_behind(most: i64, turns: usize, each: u64) -> i64 {
    most.saturating_sub((turns as i64).saturating_mul(each as i64))
}

/// A turn, or its part `part` that others may `follow`, brought so many bytes into the line.
fn count_turn(bytes: usize, part: u64, follow: bool) {
    // One whose sector went away between two parts never came to its last.
    let so_far = if part <= 1 { 0 } else { TURN_SO_FAR.load(Relaxed) };
    let all = so_far + bytes as u64;
    TURN_SO_FAR.store(if follow { all } else { 0 }, Relaxed);
    if !follow {
        TURN_BYTES.store(mean(TURN_BYTES.load(Relaxed), all), Relaxed);
    }
}

/// The mean of the last ones, `before`, with one more; 0: there was none.
pub(super) const fn mean(before: u64, more: u64) -> u64 {
    if before == 0 { more } else { (3 * before + more) / 4 }
}

/// All parts of a turn may go now, one right after the other.
pub(super) fn parts_have_way() -> bool {
    has_way(i64::MAX)
}

/// The parts behind the first ones of a turn have room on the lane.
pub(super) fn parts_have_room() -> bool {
    has_way(PARTS_WAIT)
}

/// No sector's turn could begin in this step.
pub(super) fn count_sectors_full() {
    SECTORS_FULL.fetch_add(1, Relaxed);
}

/// Microseconds since the count `from`.
pub(super) fn us_since(from: i64) -> u64 {
    qpc_to_us(os::performance_counter().wrapping_sub(from) as u64, qpc_freq())
}

/// The runtime ID of `object`.
fn runtime(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// Another session begins.
pub(super) fn forget() {
    for own in [&LOST, &SHUT, &TURN_BYTES, &TURN_SO_FAR, &TOGETHER_US, &BEHIND] {
        own.store(0, Relaxed);
    }
    BEHIND_MAY.store(may_be_behind(turns::number(UNREAD_SWITCH)), Relaxed);
}

/// So many pieces may wait for their names, by what the switch says.
pub(super) const fn may_be_behind(said: Option<u64>) -> u64 {
    if matches!(said, Some(0)) { u64::MAX } else { BEHIND_MOST }
}

/// Ships that were told whole though the two sectors had one owner when they asked to go.
pub(super) fn told_whole() -> u64 {
    WHOLE.load(Relaxed)
}

/// Pieces that did not go or come, and one more while the way is shut for good. More than 0: out of step.
pub(super) fn lost() -> u64 {
    LOST.load(Relaxed) + u64::from(is_shut_for_good(SHUT.load(Relaxed)))
}

/// The runtime IDs of `ship` and all in it, until the next time somebody asks; None: X4 keeps them otherwise, or they are too many.
pub(super) fn objects_of(ship: Address) -> Option<&'static [u64]> {
    objects(&DOORS.get()?, ship)
}

/// The objects of `ship`; None: X4 keeps them otherwise, or there are more than there is room for.
fn objects(doors: &Doors, ship: Address) -> Option<&'static [u64]> {
    let count = (doors.under)(runtime(ship), UNDER.as_ptr().cast::<u64>().cast_mut(), OBJECTS);
    let count = usize::try_from(count).ok().filter(|&count| count <= OBJECTS)?;
    Some(slice(UNDER.as_ptr().cast::<u64>(), count))
}

/// The runtime IDs of the sector `sector` and of all in it into `room`; how many, None: X4 keeps them otherwise, or there
/// are more.
pub(super) fn under(sector: Address, room: &[Cell<u64>]) -> Option<usize> {
    let count = (DOORS.get()?.under)(runtime(sector), room.as_ptr().cast::<u64>().cast_mut(), room.len());
    usize::try_from(count).ok().filter(|&count| count <= room.len())
}

/// See `Doors::guns`; None: they could not be read.
pub(super) fn guns(runtimes: &[u64]) -> Option<(u32, u64)> {
    let mut parts = 0;
    let sum = (DOORS.get()?.guns)(runtimes.as_ptr(), runtimes.len(), &raw mut parts);
    Some((sum, parts)).filter(|_| sum != 0)
}

/// See `Doors::guns_state`, into `room`; None: no room, or there is none.
pub(super) fn guns_state(runtimes: &[u64], tick: u64, room: &mut [u8]) -> Option<usize> {
    let write = DOORS.get()?.guns_state;
    usize::try_from(write(runtimes.as_ptr(), runtimes.len(), tick, room.as_mut_ptr(), room.len())).ok()
}

/// See `Doors::guns_set`; None: the bytes are none.
pub(super) fn guns_set(state: &[u8]) -> Option<u64> {
    u64::try_from((DOORS.get()?.guns_set)(state.as_ptr(), state.len())).ok()
}

/// The ships in the docks of `object` into `room`, see `Doors::aboard`; how many, None: nobody can say, or there are more.
pub(super) fn aboard(object: Address, room: &[Cell<[u64; 2]>]) -> Option<usize> {
    let count = (DOORS.get()?.aboard)(runtime(object), room.as_ptr().cast::<u64>().cast_mut(), room.len());
    usize::try_from(count).ok().filter(|&count| count <= room.len())
}

/// See `Doors::tows`.
pub(super) fn tows(runtime: u64) -> bool {
    DOORS.get().is_some_and(|doors| (doors.tows)(runtime) != 0)
}

/// See `Doors::load_anew`.
pub(super) fn load_anew(runtime: u64) -> i32 {
    DOORS.get().map_or(-1, |doors| (doors.load_anew)(runtime))
}

/// See `Doors::anew`.
pub(super) fn anew(agent: Address) -> u32 {
    DOORS.get().map_or(0, |doors| (doors.anew)(agent.value()))
}

/// See `Doors::are_aboard`: the object with the key `key` stays where it is.
pub(super) fn are_aboard(key: u64, ships: &[Cell<[u64; 2]>]) -> [u32; 5] {
    has_aboard(key, ships, false)
}

/// The same of a ship that is about to cross.
pub(super) fn go_along(key: u64, ships: &[Cell<[u64; 2]>]) -> [u32; 5] {
    pipe_path::before_lock(); // a pass at work reads what ships hang on
    has_aboard(key, ships, true)
}

/// See `Doors::are_aboard`.
fn has_aboard(key: u64, ships: &[Cell<[u64; 2]>], goes: bool) -> [u32; 5] {
    let mut did = [0; 5];
    if let Some(doors) = DOORS.get() {
        (doors.are_aboard)(key, ships.as_ptr().cast::<u64>(), ships.len(), goes.into(), did.as_mut_ptr());
    }
    did
}

/// See `Doors::lies_anew`.
pub(super) fn lies_anew(key: u64) -> bool {
    pipe_path::before_lock(); // a pass at work reads what ships hang on
    DOORS.get().is_some_and(|doors| (doors.lies_anew)(key) != 0)
}

/// Every PC in the same step: the ships with these keys steer from now on, those that fly free. How many did not here.
pub(super) fn steer(ships: impl Iterator<Item = u64>) -> u64 {
    let Some(doors) = DOORS.get() else { return 0 };
    pipe_path::before_lock(); // a pass at work goes over what makes ships fly
    local::written(true); // what X4 makes for it has a number of this PC's own: elsewhere the ship may steer already
    guard::finally(|| ships.map(|key| u64::from((doors.steers)(key) > 0)).sum(), || local::written(false))
}

/// See `Doors::rests`: this PC between two steps, for its own sector.
pub(super) fn rests(objects: &[Cell<u64>]) {
    let Some(doors) = DOORS.get() else { return };
    pipe_path::before_lock(); // a pass at work reads what moves them
    local::written(true); // as in `steer`: X4's random word is as before, too
    let hold_still = || {
        (doors.rests)(objects.as_ptr().cast::<u64>(), objects.len()); // it counts them
    };
    guard::finally(hold_still, || local::written(false));
}

/// Every PC in the same step: the object with the key `key` goes into the zone or the dock with the key `place`. As
/// `Doors::into`; None: nothing goes to another PC in this session.
pub(super) fn into_place(key: u64, place: u64) -> Option<i32> {
    let doors = DOORS.get()?;
    pipe_path::before_lock(); // a pass at work reads what ships hang on
    local::written(true); // as in `steer`
    Some(guard::finally(|| (doors.into)(key, place), || local::written(false)))
}

/// The same of a ship with a player in it: see `Doors::moors`.
pub(super) fn moors(key: u64, place: u64) -> Option<i32> {
    let doors = DOORS.get()?;
    pipe_path::before_lock(); // as there
    local::written(true);
    Some(guard::finally(|| (doors.moors)(key, place), || local::written(false)))
}

/// The owner lets the ship with this key out of its bay, into the zone with the key `place`: as `into_place`, but it is its
/// own work, and whoever listens hears of it.
pub(super) fn lets_go(key: u64, place: u64) {
    if let Some(doors) = DOORS.get() {
        pipe_path::before_lock(); // as there
        (doors.into)(key, place);
    }
}

/// The ship of `crossing` can be written down now: no record of this PC about it or what is docked in it is on its way.
fn is_ready(doors: &Doors, crossing: &Leaving) -> bool {
    if crossing.has_one_owner() {
        return true;
    }
    let Some(ship) = leave::here(crossing.ship()) else {
        return false;
    };
    let ships = pilot::Pilots::of(ship, leave::key_with_drones).ships();
    ships.filter_map(leave::here).for_each(orders::end_trades);
    let busy = is_told_of(doors, ship);
    if busy {
        BUSY.fetch_add(1, Relaxed);
    }
    !busy
}

/// A record of this PC about `ship` or what is docked in it is on its way.
fn is_told_of(doors: &Doors, ship: Address) -> bool {
    objects(doors, ship)
        .is_some_and(|all| all.iter().filter_map(|&own| leave::key_with_drones(own)).any(records::are_about))
}

/// The ship with the key `ship`, in a sector that is everybody's, can be written down now (`mend`); so can one that is gone.
/// Unlike `is_free` it ends no deal: a deal nobody was told of would end on this PC alone. One with such a deal waits for X4
/// to end it.
pub(super) fn is_quiet(ship: u64) -> bool {
    let Some((doors, own)) = DOORS.get().zip(leave::here(ship)) else {
        return true;
    };
    let mut ships = pilot::Pilots::of(own, leave::key_with_drones).ships().filter_map(leave::here);
    !ships.any(orders::has_ended) && !is_told_of(&doors, own)
}

/// `write` a piece about `key` as it is after step `tick` into the room it gets; it goes to every PC, and a record of
/// `kind` names it. Its bytes, None: it could not be done.
pub(super) fn post(
    kind: u8,
    tick: u64,
    [key, more]: [u64; 2],
    write: impl FnOnce(&mut [u8]) -> Option<usize>,
) -> Option<usize> {
    post_part(kind, tick, [key, more, 0], write)
}

/// The same for a part of a turn; `part`: see `PART`.
pub(super) fn post_part(
    kind: u8,
    tick: u64,
    about: [u64; 3],
    write: impl FnOnce(&mut [u8]) -> Option<usize>,
) -> Option<usize> {
    post_with(kind, tick, about, |numbers| records::tell(kind, numbers), write)
}

/// The same with the record in the hands of `tell`, which says whether it is kept.
pub(super) fn post_with(
    kind: u8,
    tick: u64,
    [key, more, part]: [u64; 3],
    tell: impl FnOnce(&Numbers) -> bool,
    write: impl FnOnce(&mut [u8]) -> Option<usize>,
) -> Option<usize> {
    let doors = DOORS.get()?;
    if !has_one(kind) {
        LOST.fetch_add(1, Relaxed);
    }
    let is_turn = kind == records::TURN;
    let behind = is_turn.then(|| bases::behind(more)).flatten();
    let (named, packed) = send(&doors, tick, behind, write)?;
    if is_turn && more != turns::LOOSE {
        count_turn(packed, part, parts::is_followed(more));
    }
    let [number, bytes, mark, tick, ..] = named?;
    let base = if is_turn { bases::tells(more, number, behind.is_some(), [bytes, packed as u64]) } else { 0 };
    tell(&[number, bytes, mark, tick, key, more, part, base]).then_some(bytes as usize)
}

/// The same for a `piece` that lies elsewhere: the room keeps what is in it. For what is told while a piece is still read.
pub(super) fn post_beside(kind: u8, tick: u64, [key, more, part]: [u64; 3], piece: &[u8]) -> Option<usize> {
    let [number, bytes, mark, tick, ..] = go_out(DOORS.get()?.send, tick, None, piece)?.0?;
    let told = records::tell(kind, &[number, bytes, mark, tick, key, more, part, 0]);
    told.then(|| {
        BESIDE.fetch_add(1, Relaxed);
        piece.len()
    })
}

/// What `write` leaves in the room for a piece goes to every PC, packed behind `base` if there is one: the numbers that name it, None when it did not go, and the
/// bytes it has packed. None: there was no room.
fn send(
    doors: &Doors,
    tick: u64,
    base: Option<pack::Base<'_>>,
    write: impl FnOnce(&mut [u8]) -> Option<usize>,
) -> Option<(Option<Numbers>, usize)> {
    let bytes = write(room())?;
    go_out(doors.send, tick, base, &room()[..bytes])
}

/// See `send`: this `piece` goes.
pub(super) fn go_out(
    send: SendFn,
    tick: u64,
    base: Option<pack::Base<'_>>,
    piece: &[u8],
) -> Option<(Option<Numbers>, usize)> {
    let packed = packed(base, piece)?;
    let number = SENT.fetch_add(1, Relaxed) + 1;
    let sent = send(view_points::local_slot_now(), number, packed.as_ptr(), packed.len()) != 0;
    Some((sent.then(|| [number, piece.len() as u64, digest(piece), tick, 0, 0, 0, 0]), packed.len()))
}

/// Send what `write` writes as a piece no record names: one PC alone reads it, and looks for it by this `name`, which both make of
/// what it is about. So it need not wait until every PC has it, nor for a step all do something in. False: it did not go.
pub(super) fn post_named(name: u64, write: impl FnOnce(&mut [u8]) -> Option<usize>) -> bool {
    let packed = write(room()).and_then(|bytes| packed(None, &room()[..bytes]));
    DOORS.get().zip(packed).is_some_and(|(doors, packed)| {
        (doors.send)(view_points::local_slot_now(), NAMED | name, packed.as_ptr(), packed.len()) != 0
    })
}

/// The piece `slot` sent by this `name`, when it is here; None: not yet. It is read once.
pub(super) fn named(slot: u32, name: u64) -> Option<&'static [u8]> {
    let packed = packed_room();
    let found = (DOORS.get()?.find)(slot, NAMED | name, packed.as_mut_ptr(), packed.len());
    let bytes = unpacked(&[], packed.get(..usize::try_from(found).ok()?)?);
    UNREAD.fetch_add(bytes.is_none().into(), Relaxed);
    let piece: &[u8] = room();
    piece.get(..bytes?)
}

/// Something small may go beside the turns.
pub(super) fn small_ones_have_way() -> bool {
    has_way(most_on_way()[1].max(SHIPS_WAIT))
}

/// Send records that wait as a piece (`lots`); the numbers that name it. None: it did not go, and nothing is lost by it.
pub(super) fn send_lot(tick: u64, write: impl FnOnce(&mut [u8]) -> Option<usize>) -> Option<Numbers> {
    let doors = DOORS.get().filter(|_| small_ones_have_way())?;
    send(&doors, tick, None, write)?.0
}

/// The piece a record of `slot` with these numbers names, when it is here; None: it did not come.
pub(super) fn fetch(slot: u32, numbers: &Numbers) -> Option<&'static [u8]> {
    fetch_behind(&[], slot, numbers)
}

/// The same for one that was packed behind `base` (`bases`).
pub(super) fn fetch_behind(base: &[u8], slot: u32, numbers: &Numbers) -> Option<&'static [u8]> {
    let [number, bytes, mark, ..] = *numbers;
    wait_for(&DOORS.get()?, slot, base, [number, bytes, mark])
}

/// Write the piece of `crossing` as the ship is after step `tick` into `room`; its bytes, None: it could not be done. `helm`
/// writes what a player's ship has besides (`level`).
fn write(
    doors: &Doors,
    room: &mut [u8],
    mut crossing: Leaving,
    tick: u64,
    helm: impl FnOnce(Address, &mut [u8]) -> Option<usize>,
) -> Option<usize> {
    if crossing.has_one_owner() {
        let mut piece = Writing::begin(room, &crossing)?;
        for _ in 0..6 {
            piece.part(|_| Some(0))?;
        }
        return piece.end(|room| match leave::here(crossing.ship()) {
            Some(ship) => aboard::write(ship, room),
            None => Some(0),
        });
    }
    let ship = leave::here(crossing.ship())?;
    crossing.note_load(ship);
    let mut piece = Writing::begin(room, &crossing)?;
    piece.part(|room| {
        let ships = pilot::Pilots::of(ship, leave::key_with_drones).ships();
        orders::take(room, ships, region_things::key_told)
    })?;
    let objects = objects(doors, ship)?;
    piece.part(|room| trade::holds::write(objects, room))?;
    piece.part(|room| stores::write(objects, room))?;
    piece.part(|room| travel::write_posts(room, objects))?;
    piece.part(|room| helm(ship, room))?;
    piece.part(|room| turned::write(objects, room))?;
    piece.end(|room| usize::try_from((doors.state)(runtime(ship), tick, room.as_mut_ptr(), room.len())).ok())
}

/// The ship with the key `ship`, which stays where it is, can be written down now, as in `is_ready`; so can one that is gone.
pub(super) fn is_free(ship: u64) -> bool {
    let is_gone = leave::here(ship).is_none();
    is_gone || DOORS.get().is_some_and(|doors| is_ready(&doors, &Leaving::staying(ship, 0)))
}

/// Write the ship with the key `ship` as it is after step `tick` into `room`, with the zone or dock it is in, where it stays
/// (`again`); its bytes, None: it is not here, or it could not be done.
pub(super) fn write_staying(room: &mut [u8], ship: u64, tick: u64) -> Option<usize> {
    let doors = DOORS.get()?;
    let place = Some(hangs::parent_of(leave::here(ship)?)).filter(|own| !own.is_null());
    let place = place.and_then(|own| leave::key_by_all(runtime(own))).unwrap_or(0);
    write(&doors, room, Leaving::staying(ship, place), tick, |ship, room| {
        if borders::is_flown(ship) { level::write(ship, room) } else { Some(0) }
    })
}

/// A ship that was set as a piece says (`set_as`); its people and orders come behind it (`begins_as`).
#[derive(Clone, Copy)]
struct Set {
    /// The ship, for `onward`.
    carried: onward::Carried,
    /// It is in a sector that goes on.
    goes_on: bool,
    /// It was in another zone or dock here.
    moved: bool,
}

/// Every PC in the record's step: the ship of the piece these `numbers` of `slot` name is what is written there, and stays
/// where it is; where its sector flies, it is flown on to this step (`onward`). In a sector that goes on all aboard begin
/// anew at once (`resumes`), else when it opens. What it is then, in one number, and whether it was in another zone or dock
/// here (1); None: it is not here, or the piece is none.
pub(super) fn put_staying(slot: u32, numbers: &Numbers) -> Option<[u64; 2]> {
    let (doors, piece) = read_staying(slot, numbers)?;
    orders::go_on(piece.orders);
    let set = set_as(&doors, &piece, slot, numbers);
    if let Some(set) = &set {
        onward::carry(set.carried);
    }
    bodies_along::behind_a_put(set.iter().map(|set| set.carried.ship));
    let put = set.map(|set| begins_as(&doors, &piece, &set));
    orders::went_on(piece.orders);
    put
}

/// A ship's piece that waits until all of its sector are put in one step.
#[derive(Clone, Copy)]
pub(super) struct Waiting {
    /// Who told it,
    slot: u32,
    /// the numbers of its record,
    pub(super) numbers: Numbers,
    /// and the piece; none: it did not come.
    bytes: &'static [u8],
}

impl Waiting {
    /// Who told it.
    pub(super) const fn slot(&self) -> u32 {
        self.slot
    }

    /// The piece.
    pub(super) const fn bytes(&self) -> &'static [u8] {
        self.bytes
    }
}

/// The room for the pieces that wait: the lane they came over keeps none that was read, and not all that were not.
static ASIDE: [Cell<u64>; ROOM / 8] = [const { Cell::new(0) }; ROOM / 8];
/// So many of its words are used.
static ASIDE_USED: AtomicUsize = AtomicUsize::new(0);

/// Every PC in the record's step: the piece these `numbers` of `slot` name waits for `put_together`. None: there is no room
/// for it, on every PC alike, for the record says how long it is.
pub(super) fn lay_aside(slot: u32, numbers: &Numbers) -> Option<Waiting> {
    none_waits();
    let bytes = usize::try_from(numbers[BYTES_AT]).ok()?;
    let from = ASIDE_USED.load(Relaxed);
    let end = from.checked_add(bytes.div_ceil(size_of::<u64>()))?;
    let room = ASIDE.get(from..end)?;
    ASIDE_USED.store(end, Relaxed);
    let to = slice_mut(room.as_ptr().cast::<u8>().cast_mut(), bytes);
    let is_here = fetch(slot, numbers).filter(|piece| piece.len() == bytes);
    let mut waiting = Waiting { slot, numbers: *numbers, bytes: &[] };
    if let Some(piece) = is_here {
        to.copy_from_slice(piece);
        waiting.bytes = to;
    }
    Some(waiting)
}

/// Unless a piece waits still, of a round (`again`) or of a player's ship that was told ahead (`meanwhile`), the room is free. The
/// same on every PC.
pub(super) fn none_waits() {
    if !again::keeps_some() && !meanwhile::has_some() {
        ASIDE_USED.store(0, Relaxed);
    }
}

/// As `put_staying` for `all` these ships of the sector `sector` at once: first each is set, then they are flown on side by
/// side, then their people have their orders. So one that flies by another finds it as it is on every PC. One that has left
/// the sector since stays as it is. `each` hears what `put_staying` would say, in their order.
pub(super) fn put_together(
    sector: u64,
    all: impl Iterator<Item = Waiting> + Clone,
    mut each: impl FnMut(&Numbers, Option<[u64; 2]>),
) {
    let from = os::performance_counter();
    let read = |own: &Waiting| {
        let own = DOORS.get().zip(Piece::read(own.bytes));
        LOST.fetch_add(own.is_none().into(), Relaxed);
        own
    };
    let is_there = |piece: &Piece<'_>| {
        leave::here(piece.crossing.ship()).is_some_and(|ship| local::sector_key(ship.value()) == sector)
    };
    let set = |own: Waiting| {
        let (doors, piece) = read(&own)?;
        orders::go_on(piece.orders);
        if !is_there(&piece) {
            return None;
        }
        set_as(&doors, &piece, own.slot, &own.numbers)
    };
    let count = all.clone().zip(&SETS).fold(0, |count, (own, to)| {
        to.set(set(own));
        count + 1
    });
    let sets = &SETS[..count];
    let carried = sets.iter().filter_map(Cell::get).map(|set| set.carried);
    onward::carry_all(carried.clone());
    bodies_along::behind_a_put(carried.map(|own| own.ship));
    for (own, set) in all.zip(sets) {
        let begun = set.get().and_then(|set| {
            let (doors, piece) = read(&own)?;
            Some(begins_as(&doors, &piece, &set))
        });
        if let Some(piece) = Piece::read(own.bytes) {
            orders::went_on(piece.orders);
        }
        each(&own.numbers, begun);
    }
    TOGETHER_US.fetch_max(us_since(from), Relaxed);
}

/// Ships of `put_together`, at most as many as are flown on side by side.
static SETS: [Cell<Option<Set>>; onward::SHIPS_MAX] = [const { Cell::new(None) }; onward::SHIPS_MAX];
/// The longest time, in microseconds, ships were put together in one step on this PC.
static TOGETHER_US: AtomicU64 = AtomicU64::new(0);

/// See `TOGETHER_US`.
pub(super) fn together_us() -> u64 {
    TOGETHER_US.load(Relaxed)
}

/// The piece of a ship that stays where it is; None: it is none.
fn read_staying(slot: u32, numbers: &Numbers) -> Option<(Doors, Piece<'static>)> {
    let own = DOORS.get().zip(fetch(slot, numbers).and_then(Piece::read));
    LOST.fetch_add(own.is_none().into(), Relaxed);
    own
}

/// The first half: the ship of `piece`, which these `numbers` of `slot` name, flies and holds what is written there. None: it
/// is not here, or a player is aboard who did not write it and its sector does not stand (`resumes::is_a_players`).
fn set_as(doors: &Doors, piece: &Piece<'_>, slot: u32, numbers: &Numbers) -> Option<Set> {
    let [key, place] = [piece.crossing.ship(), piece.crossing.target()];
    let ship = leave::here(key)?;
    let goes_on = resumes::goes_on(ship);
    // By its own record that one comes to all (`flown`); set here it would jump back on that player's PC.
    let is_told = goes_on || flies::is_so(local::sector_key(ship.value()));
    if is_told && resumes::is_a_players(ship, if goes_on { None } else { Some(slot) }) {
        return None;
    }
    let told = numbers[WRITTEN_AT];
    if !piece.helm.is_empty() {
        level::leads(piece.helm, told);
        against::lets_go(ship);
    }
    let was = onward::stands(ship);
    let moved = if place == 0 { None } else { into_place(key, place) } == Some(1);
    make_as(doors, piece, slot == view_points::local_slot_now());
    turned::comes_with(slot, piece.turned);
    // X4 has no autopilot of a ship that is flown by hand, so `onward` leaves it: it is moved on here.
    if !piece.helm.is_empty() && !level::take(ship, piece.helm, gate::tick().saturating_sub(told)) {
        LOST.fetch_add(1, Relaxed);
    }
    if !piece.helm.is_empty() {
        stepped::begins(key);
    }
    Some(Set { carried: onward::Carried { ship, key, told, was }, goes_on, moved })
}

/// The other half: who is aboard, and their orders. See `put_staying`.
fn begins_as(doors: &Doors, piece: &Piece<'_>, set: &Set) -> [u64; 2] {
    let onward::Carried { ship, key, told, .. } = set.carried;
    let orders = orders::Written { bytes: piece.orders, behind: told };
    if set.goes_on {
        resumes::go(ship, key, orders, piece.people);
    } else {
        leave::stays(key, orders, piece.people);
    }
    [(doors.mark)(runtime(ship), key, gate::tick()), set.moved.into()]
}

/// What moves the ship of `piece`, and what is in its holds, is what is written there. `own`: this PC wrote it. The
/// microseconds X4's own state took.
fn make_as(doors: &Doors, piece: &Piece<'_>, own: bool) -> u64 {
    let from = os::performance_counter();
    local::written(true);
    let apart =
        guard::finally(|| (doors.set)(piece.state.as_ptr(), piece.state.len()), || local::written(false));
    let state_us = us_since(from);
    let held = trade::holds::set(piece.holds, own) && stores::set(piece.stores);
    if apart < 0 || !held {
        LOST.fetch_add(1, Relaxed);
    }
    APART.fetch_add(u64::try_from(apart).unwrap_or(0), Relaxed);
    state_us
}

/// After step `tick`, before this PC's message for its next input: write the ships down that wait to leave its sectors,
/// and tell of each.
pub(super) fn tell(tick: u64) {
    chased::look(tick);
    whereto::look(tick);
    let gone = |crossing: &Leaving| leave::here(crossing.ship()).is_none();
    if let Some(crossing) = leave::untold().find(gone) {
        leave::crossed(crossing.ship());
    }
    if leave::untold().next().is_none() {
        return;
    }
    if DOORS.get().is_some() && !has_way(most_on_way()[1]) {
        FULL.fetch_add(1, Relaxed);
        return;
    }
    let Some(doors) = DOORS.get() else {
        LOST.fetch_add(1, Relaxed);
        return;
    };
    let mut ready = [(Leaving::NOTHING, false); EACH_STEP];
    let mut count = 0;
    let has_tow =
        |own: &Leaving| leave::here(own.ship()).is_some_and(|ship| (doors.tows)(runtime(ship)) != 0);
    let waiting = leave::untold().filter(Leaving::has_name).map(|own| {
        let must = own.has_one_owner() && (!own.is_told_there() || has_tow(&own));
        (own.whole_when(must), must)
    });
    // One that was told once more and is not put yet would be fetched back from where it went.
    let may_go = |own: &Leaving| {
        // Both are asked in every step: a ship waits for its zone and at the border at one time.
        let [is_there, may_go] = [whereto::is_there_for_all(own, tick), borders::may_go(own, tick)];
        is_there && may_go && !again::waits(own.ship()) && is_ready(&doors, own)
    };
    for (to, crossing) in ready.iter_mut().zip(waiting.filter(|(own, _)| may_go(own))) {
        *to = crossing;
        count += 1;
    }
    for (crossing, must) in &ready[..count] {
        let from = os::performance_counter();
        // Told ahead: for which sector it is, and who is aboard (`meanwhile`).
        let about = match borders::ahead_for(crossing.ship()) {
            [sector, slots] if slots != 0 && !crossing.has_one_owner() => {
                meanwhile::is_told();
                [crossing.ship(), sector, slots]
            }
            _ => [crossing.ship(), u64::from(crossing.has_one_owner()), 0],
        };
        let helm = |ship: Address, room: &mut [u8]| {
            if borders::is_flown_across(ship, tick) { level::write_crossing(ship, room) } else { Some(0) }
        };
        let sent = post_part(records::PIECE, tick, about, |room| write(&doors, room, *crossing, tick, helm));
        WHOLE.fetch_add((*must).into(), Relaxed);
        match sent {
            Some(bytes) => {
                BYTES.fetch_add(bytes as u64, Relaxed);
                LONGEST.fetch_max(bytes as u64, Relaxed);
            }
            None => {
                LOST.fetch_add(1, Relaxed);
            }
        }
        leave::told(crossing.ship());
        WRITE_US.fetch_max(us_since(from), Relaxed);
    }
}

/// The piece `number` of `slot` with these bytes; None: it did not come.
fn wait_for(doors: &Doors, slot: u32, base: &[u8], [number, bytes, mark]: [u64; 3]) -> Option<&'static [u8]> {
    let from = os::performance_counter();
    let mut is_read = true;
    loop {
        let packed = packed_room();
        let found = (doors.find)(slot, number, packed.as_mut_ptr(), packed.len());
        let packed = usize::try_from(found).ok().and_then(|found| packed.get(..found));
        // One of the same name from a session before may lie there still.
        let long = packed.map(|packed| unpacked(base, packed));
        if long == Some(None) && is_read {
            is_read = false; // it counts once, however often it is looked at
            UNREAD.fetch_add(1, Relaxed);
        }
        let long = long.flatten().filter(|&long| long as u64 == bytes);
        let room: &'static [u8] = room();
        let own = long.map(|long| &room[..long]).filter(|piece| digest(piece) == mark);
        let waited = us_since(from);
        if own.is_some() || found == NEVER || waited > PATIENCE_S * 1_000_000 {
            WAIT_US.fetch_max(waited, Relaxed);
            return own;
        }
        thread::sleep(1);
    }
}

/// Do the record of a piece `slot` has sent: every PC, between two steps.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let [_, _, _, told, key, more, slots, _] = *numbers;
    let own = slot == view_points::local_slot_now();
    let laid = meanwhile::take(numbers);
    if laid.is_none() {
        DELAY_MAX.fetch_max(gate::tick().saturating_sub(told), Relaxed);
        if meanwhile::waits(slot, numbers) {
            return;
        }
    }
    if slots == 0 && more != 0 {
        leave::count_one_owner();
    }
    waits::ends(leave::runtime_of(key), key, gate::tick(), own);
    let bytes = laid.map_or_else(|| fetch(slot, numbers), |laid| Some(laid.bytes));
    let Some((doors, piece)) = DOORS.get().zip(bytes.and_then(Piece::read)) else {
        LOST.fetch_add(1, Relaxed);
        return;
    };
    let from = os::performance_counter();
    if own {
        leave::crossed(key);
    }
    if piece.crossing.has_one_owner() {
        return leave::follow(&piece.crossing, piece.state, own);
    }
    orders::go_on(piece.orders);
    let Some(ship) = leave::here(key) else {
        orders::went_on(piece.orders);
        return leave::gone([key, 0]);
    };
    DONE.fetch_add(1, Relaxed);
    let mut since = from;
    let mut spent = |part: usize| {
        SPENT_US[part].fetch_add(us_since(since), Relaxed);
        since = os::performance_counter();
    };
    traffic::leaves(ship, objects(&doors, ship).unwrap_or_default());
    (doors.leaves_scene)(runtime(ship));
    spent(0);
    if !piece.helm.is_empty() {
        level::leads(piece.helm, told);
        against::lets_go(ship);
    }
    let state_us = make_as(&doors, &piece, own);
    turned::comes_with(slot, piece.turned);
    level::crosses(ship, piece.helm);
    SPENT_US[STATE_US].fetch_add(state_us, Relaxed);
    SPENT_US[2].fetch_sub(state_us, Relaxed);
    spent(2);
    let docked = objects(&doors, ship).unwrap_or_default();
    docked.iter().filter_map(|&own| registry::find(own)).map(Address::of).for_each(|own| {
        standing::settle(own);
        spaces::settle(own);
        if pilot::is_ship(own) {
            known::leaves(runtime(own), slot);
        }
    });
    known::leaves(runtime(ship), slot);
    spent(3);
    let orders = orders::Written { bytes: piece.orders, behind: told };
    leave::let_cross(&piece.crossing, orders, piece.people);
    orders::went_on(piece.orders);
    borders::crossed(ship);
    traffic::crossed(ship, objects(&doors, ship).unwrap_or_default());
    level::crossed(ship, key);
    chased::came(runtime(ship));
    if !piece.helm.is_empty() {
        stepped::begins(key);
    }
    missed::came(key);
    spent(4);
    let after = (doors.mark)(runtime(ship), key, gate::tick());
    MARK.store(lockstep::mix(MARK.load(Relaxed) ^ after), Relaxed);
    spent(5);
    DONE_US.fetch_max(us_since(from), Relaxed);
}

/// See `Doors::powers`, for the live `ship`; None: nothing leaves an owned sector in this session.
pub(super) fn powers(ship: Address) -> Option<(i32, [u64; 2])> {
    let mut sums = [0; 2];
    DOORS.get().map(|doors| ((doors.powers)(runtime(ship), sums.as_mut_ptr()), sums))
}

/// See `Doors::ends`, for the live `ship`; None: nothing leaves an owned sector in this session.
pub(super) fn ends(ship: Address, over: bool) -> Option<i64> {
    DOORS.get().map(|doors| (doors.ends)(runtime(ship), over.into()))
}

/// What C asks (session/own_snap/own_snap.h, op 20).
mod to_c {
    x4::c_api_function! { [] x4sown pieces_by(doors: *const super::Doors) =
    super::DOORS.set(super::slice(doors, 1).first().copied()) }
    x4::c_api_function! { [] x4sown packs_to(bytes: *const u8, length: usize) -> u64 =
    super::packs_to(super::slice(bytes, length)) }
}

/// The part of the `PERF_UNLIKE` row: `SPENT_US`, by part. Each PC's own.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_pc_beside", BESIDE.load(Relaxed));
    row.key("sown_pc_spent");
    for (part, spent) in SPENT_US.iter().enumerate() {
        if part != 0 {
            row.append_char(b':');
        }
        row.append_u64(spent.load(Relaxed));
    }
}

/// The part of the `PERF_NOW` row: in which form pieces went and came. The row of `fields` is full.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_pc_coded", CODED_BYTES.load(Relaxed)).u64("sown_pc_plain", PLAIN.load(Relaxed));
    row.u64("sown_pc_miscoded", MISCODED.load(Relaxed)).u64("sown_pc_unread", UNREAD.load(Relaxed));
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_pc_sent", SENT.load(Relaxed));
    row.u64("sown_pc_bytes", BYTES.load(Relaxed));
    row.u64("sown_pc_longest", LONGEST.load(Relaxed));
    row.u64("sown_pc_packed", SENT_BYTES.load(Relaxed));
    row.u64("sown_pc_pack_us", PACK_US.load(Relaxed));
    row.u64("sown_pc_busy", BUSY.load(Relaxed));
    row.u64("sown_pc_full", FULL.load(Relaxed));
    row.u64("sown_tu_full", SECTORS_FULL.load(Relaxed));
    row.u64("sown_tu_each", TURN_BYTES.load(Relaxed));
    row.u64("sown_pc_shut", SHUT.load(Relaxed)).u64("sown_pc_shut_max", SHUT_MAX.load(Relaxed));
    row.u64("sown_pc_late", LATE.load(Relaxed));
    row.u64("sown_pc_lost", LOST.load(Relaxed));
    row.u64("sown_pc_behind_max", BEHIND_MAX.load(Relaxed));
    row.u64("sown_pc_behind_full", BEHIND_FULL.load(Relaxed));
    row.u64("sown_pc_apart", APART.load(Relaxed));
    row.u64("sown_pc_delay", DELAY_MAX.load(Relaxed));
    row.u64("sown_pc_write_us", WRITE_US.load(Relaxed));
    row.u64("sown_pc_wait_us", WAIT_US.load(Relaxed));
    row.u64("sown_pc_done_us", DONE_US.load(Relaxed));
    row.u64("sown_pc_done", DONE.load(Relaxed));
    row.u64("sown_pc_state_all_us", SPENT_US[..4].iter().map(|part| part.load(Relaxed)).sum());
    row.u64("sown_pc_cross_all_us", SPENT_US[4].load(Relaxed));
    row.u64("sown_pc_came_all_us", SPENT_US[5].load(Relaxed));
    row.hex64("sown_pc_mark", MARK.load(Relaxed));
}

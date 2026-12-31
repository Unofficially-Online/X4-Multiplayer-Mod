//! A few things in front of their sector's turn. In a place one PC works out for all the others have everything as it was told
//! last. That is seconds away, and by the rule `near` there is a player in it: what they click on, or what a script hears of,
//! is to be the same for everybody NOW. So the owner tells those few things by themselves, as they are after this step
//! (session/own_snap/quick.h): what moves them, how they fly for the scripts, how worn they are and who was attacked (`told`).
//! In the record's step every PC but the owner's takes that in, as it takes a turn. The owner's own world is some steps further
//! on by then, some eight of them, and is not set back.
//! Whom a script every PC runs has put somewhere since it was read stays where that put them (`put_stays`).
//! What a ship holds, its orders and its money are not in it: they come to all by records of their own.
//! A SECTOR THAT WAS HANDED OVER AND IS NOT OPEN YET (`equal`) TAKES NONE IN, on any PC (`takes`). It keeps its owner meanwhile,
//! but every PC has all of it by then, and by the rule `near` flies it (`flies`): a piece tells how a thing was some twenty steps
//! before, and would set it back on every PC but the owner's. MEASURED, in the looks behind a hand-over in flight (steps 1,100 to
//! 1,160): in near24-stay five pieces were done and PC 2 put the travel start of player 1 six times, PC 1 once; in near23-stay
//! fifteen were done, and it was sixteen times and once. INFERENCE: so the ship of a player who clicks is otherwise again behind each put of
//! the looks, which costs a round more each time, and a sector can open with it. The click has what it waits for all the same.
//! `sown_qk_level` counts such pieces, the same on every PC.
//! ITS PLACE IN THE LINE. It goes by the parts of a turn that still wait for their way (`passing`), or it would come as late as
//! they do. Nothing else of this PC that is about one of these things, or about what is in them, is overtaken, and nothing about
//! them overtakes it: so a piece of news that is told behind it finds them so. What a turn that waited has of them is older;
//! the next one tells them again (quick.h).
//! WHO ASKS: a click (`clicks_wait`), which hears from every PC in the same step that they are here, and whether all of them
//! are. `X4MP_SECTOR_QUICK=2`, the host's, for a test: every owner tells ships of its sectors so by itself, by the rule `far` too.
//! WHAT IS MISSING of a piece on a PC that takes it in (`sown_qk_missing`) is of four kinds: `_absent`, a thing that is not here
//! (it died since, or only its owner has it); `_astray`, one that is not in the zone it is told in; `_undriven`, one whose drive
//! could not be set; `_otherwise`, the rest, one that is here and did not take all it was told. `sown_qk_rest` names these by
//! what they did not take (`part:pieces:things:first step`, as C has it: own_snap_count_not_taken), and `sown_qk_rest_first`
//! the first thing of each such part and why. `_who` names the first pieces
//! that lacked something: the first step, the thing with the lowest key, in how many pieces so far, and how many were absent.
//! Equal on every PC: `sown_qk_done`, `_sum`, `_whole`, `_late`; 0 on all: `sown_qk_lost`. This PC's own: the rest.
//! Not here yet: events (`happened`), and the owner's answer to a look (`looks`), for which a thing need not be told at all.
//! Not covered: a thing nobody but its owner has yet, or whose zone the others do not have; the ships in a station's docks,
//! unless they are named; of a very large station what lies deepest in it. Then it is not whole.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Cell, Row, gate, guard, lockstep, net, os};

use super::events::count;
use super::pieces::{self, us_since};
use super::records::{self, Numbers};
use super::values::Reader;
use super::{
    Decides, PLAN, carry, clicks_wait, decides, equal, leave, local, owner_now, put_stays, told, travel,
};
use crate::determinism::attention::view_points;

/// The switch, which `alike` reads, too.
const SWITCH: &CStr = c"X4MP_SECTOR_QUICK";
/// Its value for the test.
const TEST: &[u8] = b"2";
/// Things one piece is about, at most (quick.h).
pub(super) const KEYS: usize = 16;
/// Pieces that wait to be written, at most.
const ASKS: usize = 64;
/// So many are written in one step.
const EACH_STEP: usize = 2;
/// Pieces told whose things `passing` can still name; in a record's PART stands how many were told before it, and in its MORE
/// the number of the click, 0: nobody waits for it.
const NAMED: usize = 64;
/// Steps between two of the test's.
const TEST_EVERY: u64 = 10;
/// So many parts that were not taken in are named in the log, `RESTS` letters of each first one.
pub(super) const PARTS: usize = 6;
/// See `PARTS`.
const RESTS: usize = 200;
/// So many things that were absent are named in the log.
pub(super) const WHO: usize = 12;
/// What C does for it (session/own_snap/quick.h).
#[repr(C)]
#[derive(Clone, Copy)]
struct Doors {
    /// Write these things of this PC's sector down, as they are after this step; the bytes, -1: it failed. The last is how many
    /// of them, or of what is in them, are left out.
    read: extern "C" fn(u64, *const u64, usize, u64, *mut u8, usize, *mut u32) -> i64,
    /// Take that slot's piece about a sector in; how many of its objects are not here or otherwise, -1: it is none.
    put: extern "C" fn(u64, *const u8, usize, u32) -> i64,
}

/// See `Doors`.
static DOORS: Cell<Option<Doors>> = Cell::new(None);

/// What is to be told.
#[derive(Clone, Copy)]
struct Ask {
    /// The sector,
    sector: u64,
    /// the things in it, by their keys (0: no more),
    keys: [u64; KEYS],
    /// and the click that waits for them.
    click: u64,
}

/// What waits, in a ring;
static ALL: [Cell<Ask>; ASKS] = [const { Cell::new(Ask { sector: 0, keys: [0; KEYS], click: 0 }) }; ASKS];
/// how many were asked for,
static ASKED: AtomicUsize = AtomicUsize::new(0);
/// and how many of them are told.
static TOLD: AtomicUsize = AtomicUsize::new(0);
/// The things of the last ones told, each with how many were told before.
static THINGS: [Cell<(usize, [u64; KEYS])>; NAMED] = [const { Cell::new((usize::MAX, [0; KEYS])) }; NAMED];
/// The test's value of the switch.
static IS_TEST: AtomicBool = AtomicBool::new(false);

/// What could not be asked for,
static FULL: AtomicU64 = AtomicU64::new(0);
/// steps in which the line had no way for it,
static WAITED: AtomicU64 = AtomicU64::new(0);
/// what was told without a piece,
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// and things left out of one.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Bytes told,
static BYTES: AtomicU64 = AtomicU64::new(0);
/// the most microseconds one took to write,
static US_MAX: AtomicU64 = AtomicU64::new(0);
/// and to take in.
static PUT_US_MAX: AtomicU64 = AtomicU64::new(0);
/// Objects that are not here or otherwise,
static MISSING: AtomicU64 = AtomicU64::new(0);
/// and which of the two: absent, astray, undriven, otherwise;
static KINDS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// and the first that were absent.
static ABSENT: Absent = Absent::new();
/// What was here and did not take all it was told.
static REST: Rest = Rest::new();
/// Records done: the same on every PC,
static DONE: AtomicU64 = AtomicU64::new(0);
/// one number made of them,
static SUM: AtomicU64 = AtomicU64::new(0);
/// those that had all they were asked for,
static WHOLE_DONE: AtomicU64 = AtomicU64::new(0);
/// and those whose sector had another owner by then.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Pieces nobody took in, for their sector was handed over by then: the same on every PC.
static LEVEL: AtomicU64 = AtomicU64::new(0);
/// Pieces that did not come, or are none. Must stay 0.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Steps from the writing to the record, at most, and of all together.
static STEPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Pieces that lacked something, by the first thing each of them lacked.
pub(super) struct Absent([Cell<Lack>; WHO]);

/// One of them.
#[derive(Clone, Copy, Default)]
struct Lack {
    /// Its key, 0: there is no more,
    key: u64,
    /// the first step,
    tick: u64,
    /// so many pieces lacked it,
    pieces: u32,
    /// and so many things together.
    things: u32,
}

impl Absent {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new(Lack { key: 0, tick: 0, pieces: 0, things: 0 }) }; WHO])
    }

    /// A piece taken in in step `tick` lacked `things`, `key` the first of them. Who has no room is not named.
    pub(super) fn add(&self, key: u64, things: u32, tick: u64) {
        let own = self.0.iter().find(|own| [0, key].contains(&own.get().key));
        if let Some(own) = own.filter(|_| key != 0) {
            let had = own.get();
            let tick = if had.key == 0 { tick } else { had.tick };
            own.set(Lack { key, tick, pieces: had.pieces + 1, things: had.things.saturating_add(things) });
        }
    }

    /// `step:key:pieces:things+..`, the key in hex.
    pub(super) fn show(&self, row: &mut Row<'_>, key: &str) {
        row.key(key);
        for (at, own) in self.0.iter().map(Cell::get).take_while(|own| own.key != 0).enumerate() {
            if at > 0 {
                row.append_char(b'+');
            }
            row.append_u64(own.tick).append_char(b':').append_hex_u64(own.key).append_char(b':');
            row.append_uint(own.pieces).append_char(b':').append_uint(own.things);
        }
    }

    /// Another session begins.
    fn forget(&self) {
        self.0.iter().for_each(|own| own.set(Lack::default()));
    }
}

/// What pieces told and this PC did not take in, by the part's name.
pub(super) struct Rest([Cell<Left>; PARTS]);

/// One such part.
#[derive(Clone, Copy)]
struct Left {
    /// Its name, all 0: there is no more,
    name: [u8; 16],
    /// the first step,
    tick: u64,
    /// so many pieces told it in vain,
    pieces: u32,
    /// of so many things together,
    things: u32,
    /// and what C said of the first such piece.
    first: [u8; RESTS],
}

impl Left {
    /// See `name`.
    const NONE: Self = Self { name: [0; 16], tick: 0, pieces: 0, things: 0, first: [0; RESTS] };
}

impl Rest {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new(Left::NONE) }; PARTS])
    }

    /// `text`, `part:things,part:things first=(why) none=keys`: a piece taken in in step `tick` left these out. Who has no room
    /// is not named.
    pub(super) fn add(&self, text: &[u8], tick: u64) {
        let (parts, why) = text.split_at(text.iter().position(|&own| own == b' ').unwrap_or(text.len()));
        for part in parts.split(|&own| own == b',') {
            let mut halves = part.split(|&own| own == b':');
            let (Some(own), Some(things)) = (halves.next(), halves.next()) else {
                continue;
            };
            let mut name = [0; 16];
            name.iter_mut().zip(own).for_each(|(to, &from)| *to = from);
            let Some(left) = self.0.iter().find(|left| [[0; 16], name].contains(&left.get().name)) else {
                continue;
            };
            let mut had = left.get();
            if had.pieces == 0 {
                (had.name, had.tick) = (name, tick);
                // A field of the row ends with a blank.
                let why = why.strip_prefix(b" first=").unwrap_or(why);
                let letters = why.iter().map(|&own| if own == b' ' { b'_' } else { own });
                had.first.iter_mut().zip(letters).for_each(|(to, from)| *to = from);
            }
            had.pieces += 1;
            let digits = things.iter().filter(|own| own.is_ascii_digit());
            let things =
                digits.fold(0u32, |all, own| all.saturating_mul(10).saturating_add((own - b'0').into()));
            had.things = had.things.saturating_add(things);
            left.set(had);
        }
    }

    /// `part:pieces:things:step+..`, and what C said of the first of each.
    pub(super) fn show(&self, row: &mut Row<'_>) {
        let lefts = || self.0.iter().map(Cell::get).take_while(|own| own.pieces != 0).enumerate();
        let between = |at: usize| if at > 0 { "+" } else { "" };
        row.key("sown_qk_rest");
        for (at, own) in lefts() {
            row.append_text(between(at)).append_chars(until_zero(&own.name)).append_char(b':');
            row.append_uint(own.pieces)
                .append_char(b':')
                .append_uint(own.things)
                .append_char(b':')
                .append_u64(own.tick);
        }
        row.key("sown_qk_rest_first");
        for (at, own) in lefts() {
            row.append_text(between(at)).append_chars(until_zero(&own.first));
        }
    }

    /// Another session begins.
    pub(super) fn forget(&self) {
        self.0.iter().for_each(|own| own.set(Left::NONE));
    }
}

/// The letters of `text` in front of its first 0.
fn until_zero(text: &[u8]) -> &[u8] {
    text.split(|&own| own == 0).next().unwrap_or(text)
}

/// The piece that is taken in lacked these: the things with `keys` and `over` more are not here, and so many are astray, not
/// driven, or otherwise.
fn is_apart(keys: &[u64], over: u32, rest: [u32; 3]) {
    let absent = keys.len() as u32 + over;
    for (kind, count) in KINDS.iter().zip([absent, rest[0], rest[1], rest[2]]) {
        kind.fetch_add(count.into(), Relaxed);
    }
    ABSENT.add(keys.first().copied().unwrap_or(0), absent, gate::tick());
}

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_TEST.store(text.get(..length) == Some(TEST), Relaxed);
    THINGS.iter().for_each(|own| own.set((usize::MAX, [0; KEYS])));
    for own in [&ASKED, &TOLD] {
        own.store(0, Relaxed);
    }
    SUM.store(0, Relaxed);
    ABSENT.forget();
    REST.forget();
}

/// `keys` by their sectors: calls `each` with one of these and its things, those in no sector (0) left out.
pub(super) fn by_sector(
    keys: &[u64; KEYS],
    sector_of: impl Fn(u64) -> u64,
    mut each: impl FnMut(u64, [u64; KEYS]),
) {
    let sectors = keys.map(|key| if key == 0 { 0 } else { sector_of(key) });
    for (at, &sector) in sectors.iter().enumerate() {
        if sector == 0 || sectors[..at].contains(&sector) {
            continue;
        }
        let (mut own, mut count) = ([0; KEYS], 0);
        for (&key, _) in keys.iter().zip(&sectors).filter(|&(_, &of)| of == sector) {
            own[count] = key;
            count += 1;
        }
        each(sector, own);
    }
}

/// This PC, after a step: those of the things `keys` (0: none) that are in its own sectors are told now, and the `click` with
/// this number (0: none) waits for them. So many records will say so, one for each sector.
pub(super) fn tell(keys: &[u64; KEYS], click: u64) -> u64 {
    let own_sector = |key| {
        let sector = leave::here(key).map_or(0, |own| local::sector_key(own.value()));
        if sector != 0 && decides(sector) == Decides::Here { sector } else { 0 }
    };
    let mut records = 0;
    by_sector(keys, own_sector, |sector, keys| {
        records += u64::from(ask(Ask { sector, keys, click }));
    });
    records
}

/// This PC, after a step: the `click` with this number waits for something this PC has not got any more. A record without a
/// piece says so.
pub(super) fn tell_none(click: u64) {
    ask(Ask { sector: 0, keys: [0; KEYS], click });
}

/// One more waits; false: there is no room.
fn ask(own: Ask) -> bool {
    let asked = ASKED.load(Relaxed);
    if asked - TOLD.load(Relaxed) == ASKS {
        count(&FULL);
        return false;
    }
    ALL[asked % ASKS].set(own);
    ASKED.store(asked + 1, Relaxed);
    true
}

/// After step `tick`, before this PC's message for its next input: write the next of them.
pub(super) fn write(tick: u64) {
    if IS_TEST.load(Relaxed) && tick.is_multiple_of(TEST_EVERY) && !travel::is_closed() {
        by_itself(tick / TEST_EVERY);
    }
    for _ in 0..EACH_STEP {
        let at = TOLD.load(Relaxed);
        if at == ASKED.load(Relaxed) {
            return;
        }
        if records::free() == 0 || !pieces::small_ones_have_way() {
            return count(&WAITED);
        }
        TOLD.store(at + 1, Relaxed);
        let own = ALL[at % ASKS].get();
        THINGS[at % NAMED].set((at, own.keys));
        write_one(tick, at as u64, &own);
    }
}

/// Write `own` down, before which so many were told. What can not be written is told, too, without a piece: its click waits.
fn write_one(tick: u64, before: u64, own: &Ask) {
    let from = os::performance_counter();
    let about = [own.sector, own.click, before];
    let sent = match DOORS.get().filter(|_| decides(own.sector) == Decides::Here) {
        Some(doors) => pieces::post_part(records::QUICK, tick, about, |room| piece(&doors, room, own, tick)),
        None => None,
    };
    if let Some(bytes) = sent {
        BYTES.fetch_add(bytes as u64, Relaxed);
    } else {
        count(&UNTOLD);
        let [sector, click, before] = about;
        records::tell(records::QUICK, &[0, 0, 0, tick, sector, click, before, 0]);
    }
    US_MAX.fetch_max(us_since(from), Relaxed);
}

/// What goes for `own` into `room`: how many of its things, or of what is in them, are left out, the bytes of what `quick.h`
/// writes, that, and what is told of them (`told`). The bytes.
fn piece(doors: &Doors, room: &mut [u8], own: &Ask, tick: u64) -> Option<usize> {
    let many = own.keys.iter().take_while(|&&key| key != 0).count();
    let (left_out, room) = room.split_first_chunk_mut()?;
    let (length, room) = room.split_first_chunk_mut()?;
    let mut left = 0;
    let bytes = told::beside(room, |room| {
        let bytes = (doors.read)(
            own.sector,
            own.keys.as_ptr(),
            many,
            tick,
            room.as_mut_ptr(),
            room.len(),
            &raw mut left,
        );
        let bytes = u32::try_from(bytes).ok()?;
        *length = bytes.to_le_bytes();
        Some(bytes as usize)
    })?;
    *left_out = left.to_le_bytes();
    LEFT.fetch_add(left.into(), Relaxed);
    Some(left_out.len() + length.len() + bytes)
}

/// The test: the owner tells a ship of one of its sectors, another one each time.
fn by_itself(time: u64) {
    let own = |place: &usize| PLAN.named(*place).is_some_and(|(key, _)| decides(key) == Decides::Here);
    let many = (0..PLAN.count()).filter(own).count();
    if many == 0 {
        return;
    }
    let place = (0..PLAN.count()).filter(own).nth(time as usize % many);
    let sector = place.and_then(|place| PLAN.named(place)).map_or(0, |(key, _)| key);
    let ship = told::a_ship(sector, time as usize / many).and_then(leave::key_told);
    if let Some(key) = ship {
        let mut keys = [0; KEYS];
        keys[0] = key;
        tell(&keys, 0);
    }
}

/// What `piece` wrote: whether nothing was left out, what `quick.h` wrote, and what is told of it (`told::parts`). None: it is
/// cut short.
pub(super) fn parts(piece: &[u8]) -> Option<(bool, &[u8], told::Parts<'_>)> {
    let mut from = Reader(piece);
    let is_whole = from.word()? == 0;
    let bytes = from.word()? as usize;
    let state = from.bytes(bytes)?;
    Some((is_whole, state, told::parts(from.0)?.0))
}

/// What the record with these `numbers`, which waits on this PC, is about, and whether it may go now; None: nobody can say.
pub(super) fn things(numbers: &Numbers) -> Option<([u64; KEYS], bool)> {
    let before = numbers[pieces::PART] as usize;
    let (_, keys) = Some(THINGS[before % NAMED].get()).filter(|&(at, _)| at == before)?;
    Some((keys, pieces::is_held(records::QUICK, numbers)))
}

/// Do the record of the owner, `slot`: every PC, between two steps.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let [sector, click, before] = [pieces::KEY, pieces::MORE, pieces::PART].map(|at| numbers[at]);
    count(&DONE);
    let steps = gate::tick().saturating_sub(numbers[pieces::WRITTEN_AT]);
    STEPS[0].fetch_max(steps, Relaxed);
    STEPS[1].fetch_add(steps, Relaxed);
    let sum = lockstep::seed(SUM.load(Relaxed), gate::tick(), numbers[2], sector, before, click);
    SUM.store(sum, Relaxed);
    let is_owners = owner_now(sector) == slot;
    LATE.fetch_add((sector != 0 && !is_owners).into(), Relaxed);
    let is_whole = is_owners && numbers[pieces::BYTES_AT] != 0 && take_in(slot, sector, numbers);
    WHOLE_DONE.fetch_add(is_whole.into(), Relaxed);
    if click != 0 {
        clicks_wait::told(click, is_whole);
    }
}

/// This PC takes a piece of a sector in: it is not the owner's own (`is_own`), and the sector was not handed over since
/// (`is_handed_over`), for then every PC has all of it, and newer.
pub(super) const fn takes(is_own: bool, is_handed_over: bool) -> bool {
    !is_own && !is_handed_over
}

/// These things are now as the piece these `numbers` name has them; whether nothing was left out.
fn take_in(slot: u32, sector: u64, numbers: &Numbers) -> bool {
    let from = os::performance_counter();
    let own = DOORS.get().zip(pieces::fetch(slot, numbers).and_then(parts));
    let Some((doors, (is_whole, state, told))) = own else {
        count(&LOST);
        return false;
    };
    let is_handed_over = PLAN.place_of(sector).is_some_and(equal::is_standing);
    LEVEL.fetch_add(is_handed_over.into(), Relaxed);
    if takes(slot == view_points::local_slot_now(), is_handed_over) {
        carry(true);
        let apart = guard::finally(
            || {
                put_stays::keeps(sector, numbers[pieces::WRITTEN_AT], || {
                    (doors.put)(sector, state.as_ptr(), state.len(), slot)
                })
            },
            || {
                carry(false);
                leave::as_is(true); // as every record is done
            },
        );
        leave::dead_stay();
        match u64::try_from(apart) {
            Ok(apart) => MISSING.fetch_add(apart, Relaxed),
            Err(_) => LOST.fetch_add(1, Relaxed),
        };
    }
    told::tell(sector, told);
    PUT_US_MAX.fetch_max(us_since(from), Relaxed);
    is_whole
}

/// What C asks (session/own_snap/quick.h), at the session's arm.
mod to_c {
    x4::c_api_function! { [] x4sown quick_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
    x4::c_api_function! { [] x4sown quick_apart(keys: *const u64, n: usize, over: u32, astray: u32, undriven: u32, otherwise: u32) =
    super::is_apart(x4::c::slice(keys, n), over, [astray, undriven, otherwise]) }
    x4::c_api_function! { [] x4sown quick_rest(text: *const u8, length: usize) =
    super::REST.add(x4::c::slice(text, length), x4::gate::tick()) }
}

/// The part of the `PERF_NEWER` row: `PERF_NEAR` is nearly full.
pub(super) fn more_fields(row: &mut Row<'_>) {
    REST.show(row);
}

/// The part of the newest row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_qk_level", LEVEL.load(Relaxed));
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_qk_test", IS_TEST.load(Relaxed).into());
    row.u64("sown_qk_asked", ASKED.load(Relaxed) as u64);
    row.u64("sown_qk_told", TOLD.load(Relaxed) as u64);
    row.u64("sown_qk_done", DONE.load(Relaxed));
    row.hex64("sown_qk_sum", SUM.load(Relaxed));
    row.u64("sown_qk_whole", WHOLE_DONE.load(Relaxed));
    row.u64("sown_qk_late", LATE.load(Relaxed));
    row.u64("sown_qk_lost", LOST.load(Relaxed));
    row.u64("sown_qk_untold", UNTOLD.load(Relaxed));
    row.u64("sown_qk_left", LEFT.load(Relaxed));
    row.u64("sown_qk_missing", MISSING.load(Relaxed));
    let kinds = ["sown_qk_absent", "sown_qk_astray", "sown_qk_undriven", "sown_qk_otherwise"];
    for (kind, count) in kinds.iter().zip(&KINDS) {
        row.u64(kind, count.load(Relaxed));
    }
    ABSENT.show(row, "sown_qk_who");
    row.u64("sown_qk_full", FULL.load(Relaxed));
    row.u64("sown_qk_waited", WAITED.load(Relaxed));
    row.u64("sown_qk_bytes", BYTES.load(Relaxed));
    row.u64("sown_qk_us_max", US_MAX.load(Relaxed));
    row.u64("sown_qk_put_us_max", PUT_US_MAX.load(Relaxed));
    row.u64("sown_qk_steps_max", STEPS[0].load(Relaxed));
    row.u64("sown_qk_steps", STEPS[1].load(Relaxed));
}

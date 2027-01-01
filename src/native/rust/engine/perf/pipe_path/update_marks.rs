//! `X4MP_UPDATE_MARKS` (1 unless it is set to 0, each PC's own; it changes nothing): what each full update of a ship's
//! flight began with, met and left, as sums over some hundred steps, so that two PCs whose game split can hold them side
//! by side: which ship was unlike first, in which step, and in which of its parts.
//!
//! A mark is a line of its own (`gate.path_parallel_status('marks', KEY, FROM, TO)`, the oldest first, as many as fit):
//! `UPDATE_MARK tick= key= class= sums=`, class 0 a linear flight model, 1 a curve's, 2 the steering's, 9 another. The
//! sums, in their order: 0 the time, the step's length, how its thread rounds and the random word it began with; 1 the
//! places it asked the world for; 2 to 13 the agent (`AGENT`); 14 its flight model; 15 its parents, and how many things
//! it was given; 16 the curve's requests and the points of the two curves it flies; 17 what it gives way to; 18 the way
//! points that wait; 19 those it flies; 20 to 22 what it left in its banks, the first with its random word; 23 the head
//! of its motion solver behind it; 24 the times of waiting events.
//! MEASURED (arms533-0595w4-red, 8,603, row 421) why a curve's points and what it gives way to are in it: a ship on a
//! curve began its update alike in every word there was and left it 1.4 m/s faster on one PC. Both hang on its model by
//! an address, and an address counts for nothing. NOT IN IT: the curves that wait behind these two.
//! A ship that brings its own random word has its batch's until it throws, and which ships are in a batch is each PC's own
//! where sectors have owners (MEASURED, crates2-0595r-a): that word counts for nothing, nor does it behind an update
//! that threw nothing.
//! Words are added up without their order, for a pair of banks stands crosswise on the other PC. Heap addresses are left
//! out, and the padding X4 never writes; a runtime ID counts as its object's key, and a zero has no sign. A float with
//! nothing behind it can look like an address, so two lines that are alike are a strong sign and no proof. `upd_marks`
//! counts them, alike on every PC; `upd_rounds` those whose thread did not calculate as every other does (another
//! rounding, denormals cut off): never above 0 unless something in the process changed a thread's floating-point control
//! after `fp_env` set it. Both stand in the PATH_PARALLEL row, and in PERF_NOW in a game whose sectors have owners.
//!
//! WHERE SECTORS HAVE OWNERS only the ships of those that every PC works out leave a mark (`sector_owner/everybodys`): a
//! ship in a sector with an owner is each PC's own between two turns, by design.
//! At a split every PC writes the marks of all these ships into its log, of the step before the first unlike one to the
//! one behind it (KEY 0: every ship; a fifth value says how many lines to pass over).
//! A FAR SHIP IS COMPARED IN ONE STEP OF 64 ALONE, so the step it went apart in is none of these three. MEASURED (row 479): in
//! try6-long-0594, try7-yard-0594 and find479b-0594 one far ship was alike in one such look and elsewhere in the next, and
//! nothing said what happened between. So behind those the marks of the far ships alone (KEY `far`: class 0) go out for the 64
//! steps before, five or six of a ship: X4 works one out in a step of twelve. A near ship has one in every step, and is not among
//! them.
//!
//! A busy world writes over its marks after some hundred steps, two seconds of a game that goes on. So a PC that hears
//! of a split stops them first (`gate.path_parallel_status('marks_hold')`, the step they ended at): no new ones for the
//! rest of the session, and time to ask for the old. A question goes through all of them: some milliseconds, one ship a
//! step.
use core::ops::Range;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{
    agent, component, composite_spline::proposed as curve, linear_flight_control_model as linear,
    navigation_agent, pathing_agent, spline_flight_control_model as spline, spline_request,
    steering_flight_control_model as steering,
};
use x4::tls::ThreadLocal;
use x4::{Address, Row, gate, image, lockstep, os};

use super::early;
use super::inputs_probe::AGENT_MODEL;
use super::{look_rays, update_asks};
use crate::determinism::creation::runtime_ids::routes_resolve::is_own;
use crate::determinism::creation::world_identity;
use crate::perf::sector_owner::{self, everybodys};

/// Marks kept: some hundred steps of a busy world, 16 MB.
const MARKS: usize = 1 << 17;
/// Words of a mark: its number (0 while it is written), the step, the key's halves, the class, the sums.
const WORDS: usize = 32;
/// Its bytes.
const BYTES: usize = WORDS * size_of::<u32>();
/// Its first sum.
const FIRST: usize = 5;
/// Its sums.
const SUMS: usize = 25;
/// The most bytes of a line.
const LINE: usize = 320;
/// Entries of one list looked at.
const LIST: usize = 256;
/// Requests of a curve looked at.
const REQUESTS: u64 = 8;
/// Words of a motion solver's head.
const SOLVER: usize = 0x60 / 8;
/// Words of a segment of a curve.
const SEGMENT: usize = 0xa0 / 8;
/// Words of a contact in the list of what a ship gives way to, and of a way point.
const ENTRY: [usize; 2] = [0x80 / 8, 0x90 / 8];
/// A place's words.
const PLACE: usize = 0x40 / 8;

/// The parts of an agent, each a sum of its own (offsets in bytes): both banks of a pair go into one. The deadline at
/// 0xac0 is each PC's own.
const AGENT: [&[Range<usize>]; 12] = [
    &[0x0..0x60, 0x1a0..0x200],
    &[0x60..0x150, 0x200..0x2f0],
    &[0x158..0x1a0, 0x2f8..0x340],
    &[0xad0..0xb30, 0xc70..0xcd0],
    &[0xb30..0xc20, 0xcd0..0xdc0],
    &[0xc28..0xc70, 0xdc8..0xe10],
    &[0x340..0x480],
    &[0x480..0x6a8],
    &[0x6a8..0x700],
    &[0x700..0xac0, 0xac8..0xad0],
    &[0xe10..0xed0],
    &[0xed0..0xf80],
];
/// Words of an agent.
const AGENT_WORDS: usize = 0xf80 / 8;
/// The times of waiting events in its four banks.
const TIMES: [usize; 4] = [0x150 / 8, 0x2f0 / 8, 0xc20 / 8, 0xdc0 / 8];
/// Words of a pathing bank, and those of its three parts.
const BANK: usize = 0x1a0 / 8;
/// See `BANK`.
const BANK_PARTS: [Range<usize>; 3] = [0..0x60 / 8, 0x60 / 8..0x150 / 8, 0x158 / 8..BANK];

/// The marks' memory, 0: none.
static RING: AtomicUsize = AtomicUsize::new(0);
/// Marks begun.
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// Updates whose thread's floating-point control was not X4's own.
static ROUNDS: AtomicU64 = AtomicU64::new(0);
/// MXCSR's control bits, and what they are on every thread of X4 (`fp_env`).
const CONTROL: [u32; 2] = [0xffc0, 0x1f80];
/// The step in which the marks were stopped, 0: they go on.
static HELD: AtomicU64 = AtomicU64::new(0);
/// The number of the mark this thread's update fills, 0: none.
static MINE: ThreadLocal<u64> = ThreadLocal::new(0);

/// The arm (before any pass). The memory is kept for the process's life.
pub(super) fn arm() {
    let mut value = [0; 4];
    let off = super::switches::setting(c"X4MP_UPDATE_MARKS", &mut value) == 1 && value[0] == b'0';
    if !off && RING.load(Relaxed) == 0 {
        RING.store(os::alloc(MARKS * BYTES).map_or(0, Address::value), Relaxed);
    }
    if !off {
        update_asks::arm();
        look_rays::arm();
    }
    BEGUN.store(0, Relaxed);
    ROUNDS.store(0, Relaxed);
    HELD.store(0, Relaxed);
}

/// The restore, behind the last pass: the memory goes back.
pub(super) fn restore() {
    let _ = look_rays::restore(); // false: another's patch stands there, and it goes on through ours
    update_asks::restore();
    let ring = RING.swap(0, Relaxed);
    if ring != 0 {
        let _ = os::release(ring as *mut u8);
    }
}

/// No new marks from now on. The step they ended at, None: there are none.
pub(crate) fn hold() -> Option<u64> {
    if RING.load(Relaxed) == 0 {
        return None;
    }
    let _ = HELD.compare_exchange(0, gate::tick().max(1), Relaxed, Relaxed);
    Some(HELD.load(Relaxed))
}

/// What the small numbers of an agent and of its lists are: a runtime ID (`sector_owner/steered::in_point`). X4 counts above them how
/// often a place was used before. What was made while its sector had an owner has a place of each PC's own, so such a number is
/// another one on each PC and wants its key, too. MEASURED (shipped95u, 6,164): until then the words 14 and 17 were unlike for 143
/// of 435 ships of one zone that flew alike. That it was this for all of them is INFERENCE.
const NUMBERS: Range<u64> = 1 << 16..1 << 25;

/// `word` as every PC has it: a runtime ID is the key of its object (0: it has none), a heap address 0, in Wine's low heap
/// as well, and a zero has no sign.
pub(super) fn said(word: u64, key_of: impl Fn(u64) -> u64) -> u64 {
    if NUMBERS.contains(&word) {
        return key_of(word);
    }
    if word >> 32 == 0 && word >= NUMBERS.end && is_own(word) {
        let key = key_of(word); // 0: a float with nothing behind it
        if key != 0 {
            return key;
        }
    }
    let far = (0x1_0000_0000..0x8000_0000_0000).contains(&word);
    let low = word & 7 == 0 && (0x10_0000..0x4_0000_0000).contains(&word);
    let half = |half: u32| u64::from(if half == 1 << 31 { 0 } else { half });
    if far || low { 0 } else { half(word as u32) | half((word >> 32) as u32) << 32 }
}

/// A word's share of a sum; 0 for none and for a heap address.
fn share(word: u64) -> u64 {
    let word = said(word, world_identity::portable_key);
    if word == 0 {
        return 0;
    }
    let mixed = (word ^ 0x7570_645f_6d61_726b).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    mixed ^ mixed >> 29
}

/// The sum of `words`.
fn sum<'a>(words: impl Iterator<Item = &'a u64>) -> u32 {
    let all = words.fold(0u64, |all, &word| all.wrapping_add(share(word)));
    (all ^ all >> 32) as u32
}

/// The object an agent's field points to.
fn at(thing: Address, field: usize) -> Address {
    thing.offset(field).load_plain::<Address>()
}

/// The words of `count` at `from`; none at all of a null address.
fn words<'a>(from: Address, count: usize) -> &'a [u64] {
    if from.is_null() { &[] } else { x4::c::slice(from.value() as *const u64, count) }
}

/// The runtime ID of `thing`, 0: none.
fn id(thing: Address) -> u64 {
    if thing.is_null() { 0 } else { thing.offset(component::RUNTIME_ID.offset).load_plain::<u64>() }
}

/// The sum over the vector {begin, end} at `head`, of entries of `wide` words: their second word, those from `skip` on
/// up to the 16th and the fourth float of each vector are padding.
fn list(head: Address, wide: usize, skip: usize) -> u32 {
    let [begin, end] = head.load_plain::<[usize; 2]>();
    let many = (end.saturating_sub(begin) / 8).min(LIST * wide);
    let all = words(Address::new(begin), many).iter().enumerate().fold(0u64, |all, (n, &word)| {
        let column = n % wide;
        let word = if column == 1 || (skip..16).contains(&column) { 0 } else { word };
        let half = (3..14).contains(&column) && column % 2 == 1;
        // the first word of a contact is its runtime ID, whatever it looks like
        let word = if column == 0 && wide == ENTRY[0] { world_identity::portable_key(word) } else { word };
        all.wrapping_add(share(if half { word & 0xffff_ffff } else { word }))
    });
    (all ^ all >> 32) as u32
}

/// The requests in the queue {proxy, map, map size, offset, count} of a curve's model: what each is worth now.
fn requests(queue: &[u64; 5]) -> u32 {
    let [_, map, size, offset, count] = *queue;
    if map == 0 || !size.is_power_of_two() {
        return 0;
    }
    let mut all = [0u64; REQUESTS as usize];
    for (n, out) in (0..count.min(REQUESTS)).zip(&mut all) {
        let place = offset + n;
        let block = at(Address::new(map as usize), 8 * ((place >> 1) & (size - 1)) as usize);
        let request = at(block, 8 * (place & 1) as usize);
        let word = |offset: usize| u64::from(request.offset(offset).load_plain::<u32>());
        let state = word(spline_request::DONE) | word(spline_request::proposed::FLAGS) << 32;
        let points = request.offset(8).load_plain::<u64>();
        *out = state ^ (word(spline_request::proposed::INDEX) | points << 32).rotate_left(20);
    }
    sum(all.iter())
}

/// The points of the two curves the curve's `model` flies.
fn curves(model: Address) -> u32 {
    let segments = |which: usize| {
        let own = model.offset(spline::proposed::SPLINES + which * curve::SIZE as usize + curve::SEGMENTS);
        let [begin, end] = own.load_plain::<[usize; 2]>();
        words(Address::new(begin), (end.saturating_sub(begin) / 8).min(LIST * SEGMENT))
    };
    sum([0, 1].into_iter().flat_map(segments))
}

/// The class of the flight model at `model`, and its bytes.
fn class(model: Address) -> (u32, usize) {
    if model.is_null() {
        return (9, 0);
    }
    let table = model.load_plain::<usize>();
    let is = |rva: u32| table == image::address(rva).value();
    if is(linear::global::VTABLE.rva) {
        (0, linear::proposed::SIZE as usize)
    } else if is(spline::global::VTABLE.rva) {
        (1, spline::proposed::SIZE_4C0 as usize)
    } else if is(steering::global::VTABLE.rva) {
        (2, steering::proposed::SIZE as usize)
    } else {
        (9, 0)
    }
}

/// Marks are made: the frame thread, before a pass (`everybodys`).
pub(crate) fn stands() -> bool {
    RING.load(Relaxed) != 0
}

/// A worker, right before a full update: of `agent`, whose ship's key is `key` (0: not known), at `time`, `dt` long, with
/// the random word `random`.
#[inline]
pub(crate) fn before(key: u64, agent: usize, time: f64, dt: f32, random: u64) {
    let ring = RING.load(Relaxed);
    let ship = || at(Address::new(agent), navigation_agent::COMPONENT);
    if ring == 0 || HELD.load(Relaxed) != 0 || !everybodys::has(ship()) {
        return;
    }
    let number = BEGUN.fetch_add(1, Relaxed) + 1;
    let to = Address::new(ring).offset(number as usize % MARKS * BYTES);
    to.store_plain::<u32>(0);
    let mark = marked(key, Address::new(agent), time, dt, random);
    to.offset(4).store_plain::<[u32; WORDS - 1]>(mark);
    let flown = Address::new(agent).offset(navigation_agent::PATH_FIRST).load_plain::<[usize; 2]>();
    let to_fly = flown[1].saturating_sub(flown[0]) >= ENTRY[1] * 8;
    let point = if to_fly { Address::new(flown[0]) } else { Address::NULL };
    update_asks::begin(number, Address::new(agent), point);
    MINE.set(number);
}

/// A mark's words behind its number, as the update of `agent` begins.
fn marked(key: u64, agent: Address, time: f64, dt: f32, random: u64) -> [u32; WORDS - 1] {
    let ship = at(agent, navigation_agent::COMPONENT);
    let key = if key != 0 { key } else { world_identity::portable_key(id(ship)) };
    let own = words(agent, AGENT_WORDS);
    let model = at(agent, AGENT_MODEL);
    let (class, size) = class(model);
    let mut mark = [0u32; WORDS - 1];
    mark[..FIRST - 1].copy_from_slice(&[early::tick() as u32, key as u32, (key >> 32) as u32, class]);
    let sums = &mut mark[FIRST - 1..FIRST - 1 + SUMS];
    let control = x4::float::mxcsr() & CONTROL[0];
    if control != CONTROL[1] {
        ROUNDS.fetch_add(1, Relaxed);
    }
    sums[0] = sum([time.to_bits(), u64::from(dt.to_bits()) | u64::from(control) << 32, random].iter());
    for (out, ranges) in sums[2..].iter_mut().zip(&AGENT) {
        *out = sum(ranges.iter().flat_map(|range| &own[range.start / 8..range.end / 8]));
    }
    sums[14] = sum(words(model, size / 8).iter());
    let parent = if ship.is_null() { ship } else { at(ship, component::PARENT.offset) };
    let above = if parent.is_null() { parent } else { at(parent, component::PARENT.offset) };
    let mut near = [id(parent), id(above), 0, 0];
    if class == 1 {
        let queue = model.offset(spline::REQUESTS).load_plain::<[u64; 5]>();
        near[2] = queue[4];
        sums[16] = requests(&queue).wrapping_add(curves(model));
        sums[17] = list(model.offset(spline::OBSTACLES_VECTOR), ENTRY[0], 14);
    } else if class == 2 {
        let [begin, end] = model.offset(steering::OBSTACLES).load_plain::<[usize; 2]>();
        near[3] = end.saturating_sub(begin) as u64 / 8;
        sums[17] = list(model.offset(steering::OBSTACLES), ENTRY[0], 14);
    }
    sums[15] = sum(near.iter());
    sums[18] = list(agent.offset(navigation_agent::PATH_PENDING), ENTRY[1], 15);
    sums[19] = list(agent.offset(navigation_agent::PATH_FIRST), ENTRY[1], 15);
    sums[24] = sum(TIMES.iter().map(|&time| &own[time]));
    mark
}

/// Where mark `number` is.
fn mark_at(number: u64) -> Address {
    Address::new(RING.load(Relaxed)).offset(number as usize % MARKS * BYTES)
}

/// The same worker, in between: the update asked from `site` where `thing` is in `space`, and got `place`.
#[inline]
pub(crate) fn read(site: u32, thing: Address, space: Address, place: Address) {
    let mine = MINE.get();
    if mine != 0 && !place.is_null() {
        let to = mark_at(mine).offset((FIRST + 1) * 4);
        // (the fourth float of each vector is padding)
        let words = words(place, PLACE).iter().enumerate();
        let all = words.fold(0u64, |all, (n, &word)| {
            all.wrapping_add(share(if n % 2 == 1 { word & 0xffff_ffff } else { word })) //
        });
        let all = (all ^ all >> 32) as u32;
        to.store_plain(to.load_plain::<u32>().wrapping_add(all));
        update_asks::add(mine, [site, id(thing) as u32, id(space) as u32, all]);
    }
}

/// The same worker, when the update of `agent` is over; `random` is the thread's random word now.
#[inline]
pub(crate) fn after(agent: usize, random: u64) {
    let mine = MINE.get();
    if mine == 0 {
        return;
    }
    MINE.set(0);
    let (to, agent) = (mark_at(mine), Address::new(agent));
    let banks = words(agent.offset(pathing_agent::proposed::STATE_SLOTS), 2 * BANK);
    let mut left = [0u32; 4];
    for (n, part) in BANK_PARTS.into_iter().enumerate() {
        let other = BANK + part.start..BANK + part.end;
        let random = (n == 0).then_some(&random);
        left[n] = sum(banks[part].iter().chain(&banks[other]).chain(random));
    }
    left[3] = sum(words(at(agent, agent::proposed::SOLVER), SOLVER).iter());
    to.offset((FIRST + 20) * 4).store_plain(left);
    to.store_plain::<u32>(NUMBERED);
}

/// A whole mark's first word.
const NUMBERED: u32 = 1;

/// Whose marks are asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Whose {
    /// Every ship's,
    Every,
    /// every far ship's,
    Far,
    /// or those of the ships with these keys, 0 behind the last.
    Of([u64; FEW]),
}

/// Ships a question can name.
const FEW: usize = 24;

/// What a question wants of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum What {
    /// The marks.
    Marks,
    /// The marks, and behind each what that update asked the world for (`update_asks`).
    Whole,
}

impl Whose {
    /// What a question says: `0`, `far`, or keys in hexadecimal with a comma between, the first `FEW` of them. None: none of these.
    pub(crate) fn of(text: &[u8]) -> Option<Self> {
        match text {
            b"0" => Some(Self::Every),
            b"far" => Some(Self::Far),
            _ => {
                let mut all = [0; FEW];
                for (to, own) in all.iter_mut().zip(core::str::from_utf8(text).ok()?.split(',')) {
                    *to = u64::from_str_radix(own, 16).ok().filter(|&key| key != 0)?;
                }
                Some(Self::Of(all))
            }
        }
    }

    /// The mark of the ship with `key`, whose flight model is of `class`, is one of them.
    fn has(&self, key: u64, class: u32) -> bool {
        match self {
            Self::Every => true,
            Self::Far => class == 0,
            Self::Of(all) => key != 0 && all.contains(&key),
        }
    }
}

/// Into `row`: the marks of `whose` in the steps `from` to `to`, those begun behind mark number `behind`
/// alone, a line each, the oldest first, as many as fit, and what else `what` says. The number a line ends with is the next question's
/// `behind`, and each PC's own.
pub(crate) fn lines(row: &mut Row<'_>, what: What, whose: &Whose, from: u32, to: u32, behind: u32) {
    let ring = RING.load(Relaxed);
    if ring == 0 {
        return;
    }
    let last = BEGUN.load(Relaxed);
    for number in last.saturating_sub(MARKS as u64 - 1).max(u64::from(behind) + 1)..=last {
        let at = Address::new(ring).offset(number as usize % MARKS * BYTES);
        let mark = at.load_plain::<[u32; WORDS]>();
        let its = u64::from(mark[2]) | u64::from(mark[3]) << 32;
        if mark[0] != NUMBERED || !whose.has(its, mark[4]) || !(from..=to).contains(&mark[1]) {
            continue;
        }
        let asks = what == What::Whole;
        if !row.has_room(LINE + if asks { update_asks::LINE } else { 0 }) {
            return;
        }
        line(row, &mark, number);
        if asks {
            let _ = update_asks::line(row, number, mark[1], its); // false: written over since
        }
    }
}

/// Which sums go into each of the numbers of a short mark: where the ship is and how it flies; what it was given: its flight's
/// limits, its formation, parents and way; what it asked the world for, and its curve's requests; what it gives way to.
const SHORT: [&[usize]; 4] = [&[5, 6, 7], &[2, 3, 4, 8, 9, 12, 15, 18, 19], &[1, 16], &[17]];
/// Short marks in a line, and the most bytes of one and of a line.
const SHORTS: [usize; 3] = [220, 22, 5000];

/// Into `row`: the marks of all ships in the steps `from` to `to` behind mark number `behind` in short, those of a step in a line or
/// more: `MARKS_SHORT tick= ships=`, then for each the lower half of its key, `:`, and three digits for each of `SHORT`. Two logs say by
/// them which ship was unlike first, when, and in what. The step check looks at ships far from every player in one step of 64, so the
/// one it names may be an echo. MEASURED (row 503, try12-fight-0595v-asout): it named a corvette in 9,319, and seven ships of the next
/// zone were unlike in 9,318 already; since when, and which of them first, no log said.
pub(crate) fn shorts(row: &mut Row<'_>, from: u32, to: u32, behind: u32) {
    let ring = RING.load(Relaxed);
    if ring == 0 {
        return;
    }
    let last = BEGUN.load(Relaxed);
    let (mut step, mut many, mut before) = (0, 0, 0);
    for number in last.saturating_sub(MARKS as u64 - 1).max(u64::from(behind) + 1)..=last {
        let at = Address::new(ring).offset(number as usize % MARKS * BYTES);
        let [whole, tick] = at.load_plain::<[u32; 2]>();
        if whole != NUMBERED || !(from..=to).contains(&tick) {
            continue;
        }
        if many == 0 || tick != step || many == SHORTS[0] {
            if many != 0 {
                row.append_text(" at=").append_u64(before);
                many = 0;
            }
            if !row.has_room(SHORTS[2]) {
                return;
            }
            if !row.is_empty() {
                row.append_char(b'\n');
            }
            row.append_text("MARKS_SHORT tick=").append_uint(tick).append_text(" ships=");
            step = tick;
        }
        let mark = at.load_plain::<[u32; WORDS]>();
        row.append_text(if many == 0 { "" } else { "," }).append_hex(mark[2]).append_text(":");
        for sums in SHORT {
            let all = sums.iter().fold(0, |all: u64, &sum| lockstep::mix(all ^ u64::from(mark[FIRST + sum])));
            row.append_hex_digits((all & 0xfff) as u32, 3);
        }
        many += 1;
        before = number;
    }
    if many != 0 {
        row.append_text(" at=").append_u64(before);
    }
}

/// The line of `mark`, which has this `number`. Its blanks are written here: a row sets none before its first field, so the
/// first line of an answer read `UPDATE_MARKtick=`, and who asked took it for the answer of a gate without marks.
fn line(row: &mut Row<'_>, mark: &[u32; WORDS], number: u64) {
    if !row.is_empty() {
        row.append_char(b'\n');
    }
    row.append_text("UPDATE_MARK tick=").append_uint(mark[1]);
    row.append_text(" key=").append_hex_u64(u64::from(mark[2]) | u64::from(mark[3]) << 32);
    row.append_text(" class=").append_uint(mark[4]).append_text(" sums=");
    for (n, sum) in mark[FIRST..FIRST + SUMS].iter().enumerate() {
        if n != 0 {
            row.append_char(b'.');
        }
        row.append_hex(*sum);
    }
    row.append_text(" at=").append_u64(number);
}

/// The PATH_PARALLEL row's part, which has no room for it in a game whose sectors have owners.
pub(super) fn status(row: &mut Row<'_>) {
    if !sector_owner::requested() {
        fields(row);
    }
}

/// Marks begun. The part of the PERF_NOW row.
pub(crate) fn fields(row: &mut Row<'_>) {
    if stands() {
        row.u64("upd_marks", BEGUN.load(Relaxed)).u64("upd_rounds", ROUNDS.load(Relaxed));
    }
    if look_rays::stands() {
        row.u64("upd_looks", look_rays::begun());
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::format;

    use super::*;

    /// A pair of banks may stand crosswise; an address counts for nothing, one unlike digit for all.
    #[test]
    fn a_sum_knows_a_digit_and_no_order() {
        assert_eq!(sum([5, 0x42bf_db65_396e_0000, 7].iter()), sum([7, 5, 0x42bf_db65_396e_0000].iter()));
        assert_eq!(sum([5, 0x1_2345_6780, 0x12aa_89a8].iter()), sum([5].iter()));
        assert_ne!(sum([0x42bf_db65_c96e_0001].iter()), sum([0x42bf_db65_c96e_0002].iter()));
    }

    /// One digit of one point of either curve makes another number; where the points lie in the memory says nothing.
    #[test]
    fn a_curve_is_told_by_its_points() {
        let points = [[0x3f80_0000_4000_0001_u64; SEGMENT]; 3];
        let (same, mut other) = (points, points);
        other[2][7] += 1;
        let told = |which: usize, own: &[[u64; SEGMENT]]| {
            let mut model = [0_u64; spline::proposed::SIZE_4C0 as usize / 8];
            let at = (spline::proposed::SPLINES + which * curve::SIZE as usize + curve::SEGMENTS) / 8;
            let begin = own.as_ptr() as u64;
            model[at..at + 2].copy_from_slice(&[begin, begin + size_of_val(own) as u64]);
            curves(Address::new(model.as_ptr() as usize))
        };
        assert_eq!([0, 1].map(|which| told(which, &points)), [told(0, &same); 2]);
        assert!([0, 1].iter().all(|&which| told(which, &other) != told(which, &points)));
        assert_ne!(told(0, &points), told(0, &points[..2]));
    }

    /// A question is for every ship, for the far ones, which a linear model flies, or for one.
    #[test]
    fn whose_marks_a_question_is_for() {
        let mut two = [0; FEW];
        two[..2].copy_from_slice(&[0x8_738c, 7]);
        let asked = [b"0".as_slice(), b"far", b"8738c,7", b"", b"fare", b"8738c,"].map(Whose::of);
        assert_eq!(asked, [Some(Whose::Every), Some(Whose::Far), Some(Whose::Of(two)), None, None, None]);
        let has =
            |whose: Whose| [(0x8_738c, 0), (0x8_738c, 2), (7, 0)].map(|(key, class)| whose.has(key, class));
        assert_eq!([Whose::Every, Whose::Far].map(has), [[true; 3], [true, false, true]]);
        assert_eq!(has(Whose::Of(two)), [true; 3]);
        assert!(!Whose::Of(two).has(8, 0) && !Whose::Of(two).has(0, 0));
    }

    /// A runtime ID is told by its key, an address and a zero by nothing.
    #[test]
    fn a_word_as_every_pc_has_it() {
        let key = |own: u64| if own == 0x1_2345 { 0xfeed_0000_0000_0001 } else { 0 };
        assert_eq!([0x1_2345, 0x2_0000].map(|own| said(own, key)), [0xfeed_0000_0000_0001, 0]);
        // the same drone on two PCs, each with a place of its own, one of them used before; and a float that looks like it
        let drone =
            |own: u64| if [65_187_921, 31_926_252].contains(&own) { 0xfeed_0000_0000_0002 } else { 0 };
        assert_eq!([65_187_921, 31_926_252].map(|own| said(own, drone)), [0xfeed_0000_0000_0002; 2]);
        assert_eq!(said(0x3fff_0001, drone), 0x3fff_0001);
        assert_eq!([0, 1 << 31, 1 << 63, 0x1_2345_6780].map(|own| said(own, key)), [0; 4]);
        assert_eq!([7, 0x3f80_0000_8000_0000].map(|own| said(own, key)), [7, 0x3f80_0000_0000_0000]);
    }

    /// Each line is as its readers want it (tools/dev: native_gate_probe.lua, native_gate_inputs_core.lua), the first, too.
    #[test]
    fn the_first_line_is_like_the_others() {
        let mut mark = [0u32; WORDS];
        mark[..FIRST].copy_from_slice(&[NUMBERED, 5018, 0x73fd_fb05, 0x8000_0257, 2]);
        mark[FIRST] = 0xab;
        let mut out = [0u8; 2 * LINE];
        let mut row = Row::begin(&mut out);
        line(&mut row, &mark, 1_282_562);
        line(&mut row, &mark, 7);
        let many = row.end() as usize;
        let text = core::str::from_utf8(&out[..many]).unwrap();
        let sums = [&["ab"][..], &["0"; SUMS - 1]].concat().join(".");
        let one = |at: u64| format!("UPDATE_MARK tick=5018 key=8000025773fdfb05 class=2 sums={sums} at={at}");
        assert_eq!(text, [one(1_282_562), one(7)].join("\n"));
    }

    /// The agent's parts hold each word once, but the deadline and the four event times.
    #[test]
    fn the_parts_hold_an_agent() {
        let mut held = [0u8; AGENT_WORDS];
        for range in AGENT.iter().flat_map(|ranges| ranges.iter()) {
            held[range.start / 8..range.end / 8].iter_mut().for_each(|word| *word += 1);
        }
        for (word, held) in held.iter().enumerate() {
            let out = word == 0xac0 / 8 || TIMES.contains(&word);
            assert_eq!(*held, u8::from(!out), "{:x}", word * 8);
        }
    }
}

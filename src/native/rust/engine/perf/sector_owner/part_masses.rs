//! FOR THE LOG OF A TEST: WHAT EACH PART OF A BODY SAYS IT WEIGHS. How hard a body is to turn X4 works out from its parts: where
//! each stands, what each weighs and how hard each is to turn by itself (0xb5a10 and what it calls, READING). A test's log says
//! where the parts stand and what came out, and nothing of the parts themselves.
//! MEASURED (r173-why-0562, rooms191-0566, hollow207-0568-rooms, wreck207-0570-rooms, all logs): the Xenon miner a2d00 had its
//! parts in the same places and in the same order on both PCs in all five posings of 98fcb, and weighed the same; how hard it is
//! to turn was bc31 on the PC of the sector's owner and b2fb on the other (line `I`), and `sown_ie_sum` stayed unlike. In five
//! more games both PCs had b2fb with those places, and in eight, up to step 2,465, both had bc31 with other ones.
//! So a line `H` for every 64th of all bodies names each with one bit and 15 more: 8000, THE BODY HAS OTHER PARTS THAN ITS
//! HOLDER SAYS, whose places the line `"` tells; and a number of what all parts say of themselves, in whatever order. And of a
//! thing named in `X4MP_SECTOR_WORDS_OF` each part is told by itself: its mass in two halves, a number of how hard it is to
//! turn, and what kind of shape it is.
//! MEASURED (turns309-0582, kit 0582, both logs): the four parts of a2d00 say the same on both PCs in all five posings, its body has
//! its holder's parts, and it is bc31 | b2fb hard to turn. X4 works that out from what the parts say, where each stands and how it is
//! turned, and the ship's weight (0x1423890, 0xb5a10, 0x147eaa0, READING), and all of these were alike as far as 16 bits of a
//! number say. So of a thing named so the body itself is told, too, each number whole: how hard it is to turn and what its shape
//! would have X4 make of it now (`whole`), so that a number that was not worked out anew is told from another one; and of each
//! part where it stands and how it is turned (`stands`).
//! Only in a test's log (check=true): X4 is asked and nothing is changed. Not the second body of a ship: see `inert`.
use x4::data::{jolt_body, jolt_motion_properties, jolt_shape, jolt_sub_shape, physics_record};
use x4::{Address, lockstep};

use super::{asks, inert, poses, whole_words};

/// What a shape says of its mass, as X4 hands it over: the mass, three that say nothing, and how hard it is to turn.
#[repr(C, align(16))]
pub(super) struct Masses(pub(super) [f32; 20]);
/// X4's own: (a shape, where that goes).
type MassesFn = extern "C" fn(Address, *mut Masses) -> Address;

/// The lines' letter,
const LETTER: u8 = b'H';
/// and where the number of a line of single parts stands in it, above the thing's key; the first has 1.
const LINES: u32 = 40;
/// Parts in such a line: with four things for each there is room for these (`asks::LONG`).
const IN_LINE: usize = 12;
/// Parts that are told one by one, at most.
const MOST: usize = 96;
/// The number of the line with the body's own numbers,
const WHOLE: u64 = 0x80;
/// and of the first one with where its parts stand,
const STAND: u64 = 0x90;
/// `IN_STAND` in each,
const IN_STAND: usize = 4;
/// `STAND_MOST` at most.
const STAND_MOST: usize = 64;
/// The bit of a body whose parts are not its holder's.
const ELSE: u16 = 0x8000;
/// What the number is made of, "X4LPARTM".
const DOMAIN: u64 = 0x5834_4c50_4152_544d;

/// What the live `shape` says of itself.
fn masses(shape: Address) -> Option<Masses> {
    let slot = shape.load_plain::<Address>().offset(jolt_shape::proposed::slot::MASSES.offset());
    let ask = slot.load_plain::<Address>().as_c_fn::<MassesFn>()?;
    let mut own = Masses([0.0; 20]);
    ask(shape, &raw mut own);
    Some(own)
}

/// One number of how hard that is to turn.
pub(super) fn turning(Masses(own): &Masses) -> u64 {
    own[4..].iter().fold(DOMAIN, |sum, value| lockstep::mix(sum ^ u64::from(value.to_bits())))
}

/// What a test's line says of a part: its mass in two halves, 16 bits of how hard it is to turn, and its `kind`.
pub(super) fn halves(own: &Masses, kind: u16) -> [u16; 4] {
    let mass = own.0[0].to_bits();
    [(mass >> 16) as u16, mass as u16, turning(own) as u16, kind]
}

/// What a test's line says of a body with these parts: see the head.
pub(super) fn word(is_holders: bool, parts: impl Iterator<Item = Masses>) -> u16 {
    let one = |own: Masses| lockstep::mix(turning(&own) ^ u64::from(own.0[0].to_bits()));
    let sum = parts.fold(0_u64, |sum, own| sum.wrapping_add(one(own)));
    lockstep::mix(sum) as u16 & !ELSE | if is_holders { 0 } else { ELSE }
}

/// What a test's line says of the body itself: how hard it is to turn (`hard`) and to move, the axes it is free in (`free`), what its
/// shape says now (the mass and how hard to turn, above its middle), and where the `middle` is.
pub(super) fn whole(hard: &inert::Hard, moves: u32, free: u8, own: &Masses, middle: [f32; 3]) -> [u32; 20] {
    let says = [0, 4, 5, 6, 9, 10, 14].map(|at: usize| own.0[at].to_bits());
    let mut all = [0; 20];
    all[..8].copy_from_slice(hard);
    (all[8], all[9]) = (moves, free.into());
    all[10..17].copy_from_slice(&says);
    all[17..].copy_from_slice(&middle.map(f32::to_bits));
    all
}

/// What a test's line says of where a part stands: three numbers of its place and three of how it is turned (`pose`), and whether it
/// counts as not turned.
pub(super) fn stands(pose: [u64; 3], is_unturned: u8) -> [u32; 7] {
    let [a, b, c] = pose.map(|two| [two as u32, (two >> 32) as u32]);
    [a[0], a[1], b[0], b[1], c[0], c[1], is_unturned.into()]
}

/// The `words` whole, each in two halves, from the number `from` on.
fn write_all(from: u64, words: &[u32], write: &mut dyn FnMut(u64, u64)) {
    for (at, &word) in (from..).step_by(2).zip(words) {
        write(at, (word >> 16).into());
        write(at + 1, (word & 0xffff).into());
    }
}

/// The lines of the live `body` of the named thing `key` that say each number whole; `its`: the shape with its parts.
fn name_whole(body: Address, its: Address, key: u64) {
    let motion = poses::pointer(body.offset(jolt_body::proposed::MOTION_PROPERTIES));
    let shape = poses::pointer(body.offset(jolt_body::proposed::SHAPE));
    if let Some((motion, shape)) = motion.zip(shape)
        && let Some((own, middle)) = masses(shape).zip(inert::middle_of(shape))
    {
        let hard =
            motion.offset(jolt_motion_properties::proposed::INVERSE_INERTIA).load_plain::<inert::Hard>();
        let moves = motion.offset(jolt_motion_properties::proposed::INVERSE_MASS).load_plain::<u32>();
        let free = motion.offset(jolt_motion_properties::proposed::ALLOWED_DOFS).load_plain::<u8>();
        let [x, y, z, _] = middle.0;
        let all = whole(&hard, moves, free, &own, [x, y, z]);
        asks::of_things(LETTER, key ^ WHOLE << LINES, |write| write_all(0, &all, write));
    }
    let mut parts = (0_u64..).zip(poses::records_in(Some(its)).1.take(STAND_MOST)).peekable();
    while let Some(&(first, _)) = parts.peek() {
        let line = STAND + first / IN_STAND as u64;
        asks::of_things(LETTER, key ^ line << LINES, |write| {
            for (at, part) in parts.by_ref().take(IN_STAND) {
                let pose = part.offset(jolt_sub_shape::proposed::POSE).read::<[u64; 3]>().unwrap_or_default();
                let is_unturned =
                    part.offset(jolt_sub_shape::proposed::IS_UNTURNED).read::<u8>().unwrap_or(u8::MAX);
                write_all(at << 4, &stands(pose, is_unturned), write);
            }
        });
    }
}

/// The kind of the live `shape`, and of the one in it if it is around one: a byte each, the subtypes.
fn kind_of(shape: Address) -> u16 {
    let subtype = |own: Address| own.offset(jolt_shape::proposed::SUBTYPE.offset).read::<u8>().unwrap_or(0);
    let is_around = |own: &Address| {
        let kind = own.offset(jolt_shape::proposed::TYPE).read::<u8>().map(u32::from);
        kind == Some(jolt_shape::proposed::TYPE_DECORATED)
    };
    let inner = Some(shape).filter(is_around);
    let inner = inner.and_then(|own| poses::pointer(own.offset(jolt_shape::proposed::DECORATED_INNER)));
    u16::from(subtype(shape)) << 8 | u16::from(inner.map_or(0, subtype))
}

/// The lines of the live `body` with this `record` of the thing with this `key`, among those of the `group`.
pub(super) fn name(record: Address, body: Address, key: u64, group: u64) {
    if inert::is_second(record) {
        return;
    }
    let holder = poses::pointer(record.offset(physics_record::proposed::SHAPE_HOLDER));
    let its = poses::pointer(body.offset(jolt_body::proposed::SHAPE))
        .and_then(|own| poses::with_parts(own, poses::DEPTH));
    let (Some(holder), Some(its)) = (holder, its) else { return };
    let is_holders = poses::shape_in(holder).is_some_and(|own| own.value() == its.value());
    let all = || poses::parts_in(its).filter(|own| !own.is_null());
    let number = word(is_holders, all().filter_map(masses));
    asks::of_things(LETTER, group, |write| write(key, number.into()));
    if !whole_words::is_named(key) {
        return;
    }
    let mut parts = (0_u64..).zip(all().take(MOST)).peekable();
    while let Some(&(first, _)) = parts.peek() {
        let line = first / IN_LINE as u64 + 1;
        asks::of_things(LETTER, key ^ line << LINES, |write| {
            for (at, part) in parts.by_ref().take(IN_LINE) {
                let Some(own) = masses(part) else { continue };
                let words = halves(&own, kind_of(part));
                (0..).zip(words).for_each(|(which, half)| write(at << 4 | which, half.into()));
            }
        });
    }
    name_whole(body, its, key);
}

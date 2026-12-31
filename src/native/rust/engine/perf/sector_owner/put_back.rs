//! A BODY THAT STANDS BESIDE ITS THING BY SOME LAST DIGITS. Behind each step of the physics X4 puts every body back where its
//! thing is, but it leaves one alone that has changed by less than a millionth since (READING: 0xbfb00 calls Jolt's
//! 0x14066f0). So a ship that drifts to rest has a body that is turned as the ship was some steps before, for as long as a PC
//! has it near. A PC that comes in makes the body anew, as the ship lies now. The ship itself is alike on both, and nothing puts
//! the body right.
//! MEASURED (gate30-ap-c, kit 0530): from the opening of 1,384 on, a mining ship at rest (5261f) was alike on both PCs, and its
//! body was turned otherwise, be1c6e74 | be1c6e68; every row of sums said so (`bodp`), and in 2,581 one of its drones flew
//! otherwise, 304 m from it, the first thing to part. That the drone met this body is INFERENCE.
//!
//! So where `poses::go` has the parts of a body posed (behind an opening, and for a ship that crosses into a sector that is
//! everybody's; twice), every PC has X4 put the body itself back too, whatever it has changed by. For that its turn is taken
//! away first: no turn is as near to none as a millionth. Nobody hears of a push by it, and what the step noted of the pushes
//! stays.
//! IT ALSO WAKES EVERY BODY THERE THAT CAN BE PUSHED, loose rock too (READING, share-audit): X4's setter puts one that sleeps
//! back among those that move, and its time to fall asleep begins anew. So a body that slept on the PC that had it near and was
//! awake on the one that made it anew is awake on both. What that costs is in `sown_po_us` and in the step after it.
//! `sown_pb_places`: a number of where all those bodies stand behind it that are in a place that is everybody's then, the same on
//! every PC; a thing without a key is not in it. `sown_pb_early`: the same number of those in a sector that was handed over and
//! flies until it opens, EACH PC'S OWN: the looks come behind that and find who stands otherwise. Until 29 Dec it was one
//! number, and it parted in most long games that stayed in step. MEASURED (walk52f-meet-b, kit 0552f, three worlds): the bodies
//! that stood elsewhere on the two PCs were in the steps 1,079 to 1,106 and 1,057 to 1,081, before the opening, and of ships the
//! look found otherwise and had put; behind each opening none did.
//! Each PC's own: `sown_pb_moved`, those that had stood elsewhere, unlike says that this was needed; `sown_pb_kept`, those
//! X4 leaves alone all the same (their thing carries what the scene stands on), which have what they had. `sown_pb_far`: pushed
//! bodies that were turned by more than X4 leaves alone, or stood more than a tenth of a metre off. X4 has just put these back,
//! so this must stay 0: else it is another moment here than in X4's step.
//!
//! WHICH BODY THAT WAS: `sown_pb_places` says that one stands elsewhere and not which. MEASURED (tbr-stand-0540-a, step 1,361):
//! the number was unlike behind an opening with every ship alike, and nothing in the log named the thing. So a test's log has a
//! second line for every 64th of all bodies, `P40` to `P7f`: behind each key three hex digits of where the body stands, and one
//! of what it is: 1, `adrift` reads how it moves, so the looks before an opening tell it; 2, it is of a ship, which these tell,
//! too; 4, it can be pushed. One that is unlike and has neither 1 nor 2 is told by nobody.
//! And the body of a ship that crosses has a line `E` with all of it (`whole`). MEASURED (s4-0557b-04-far4, kit 0557b, four
//! players): the number was unlike on PC 1 alone behind a crossing out of player 1's sector in 5,541 to 5,600, one body posed
//! twice, with its shape alike, and nothing said whether it stood beside its place by a last digit or by a mile.
use core::ops::Range;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{jolt_body, physics_body_record};
use x4::{Address, Row, lockstep};

use super::events::count;
use super::poses::NAMELESS;
use super::{adrift, asks, hangs};

/// X4's own: (the record of a body, the step's time, its seconds, whether bodies that never move by themselves go back, too). With
/// no seconds it only puts the body back.
type WriteBackFn = extern "C" fn(Address, f32, f32, u8);
/// Where a body stands: x, y, z and a fourth that says nothing; and its turn. As bits.
pub(super) type Place = [u32; 8];

/// The square of the turn X4 leaves alone,
const LEFT_ALONE: f32 = 1e-12;
/// and of the way that no rounding makes, 70 km from the middle of a scene: a tenth of a metre.
const NEAR_BY: f32 = 0.01;
/// What the number is made of, "X4LPUTBA".
const DOMAIN: u64 = 0x5834_4c50_5554_4241;

/// Where all bodies stand behind it, in a place that is everybody's,
static PLACES: AtomicU64 = AtomicU64::new(0);
/// and in a sector that is still an owner's;
static EARLY: AtomicU64 = AtomicU64::new(0);
/// how many had stood elsewhere,
static MOVED: AtomicU64 = AtomicU64::new(0);
/// how many X4 leaves alone,
static KEPT: AtomicU64 = AtomicU64::new(0);
/// and how many were further off than X4 leaves one: see the head.
static FAR: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&PLACES, &EARLY, &MOVED, &KEPT, &FAR].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the same step: the live `body` with this `record` stands where its thing is. All PCs know that by `key`, if it is
/// not `NAMELESS`. It is in a place that is everybody's (`is_open`), or the looks are still to come.
pub(super) fn one(record: Address, body: Address, key: u64, is_open: bool) {
    let (before, now) = again(record, body);
    let is_pushed = record.offset(physics_body_record::proposed::DYNAMIC.offset).load_plain::<u8>() != 0;
    match now {
        None => count(&KEPT),
        Some(now) if now != before => {
            count(&MOVED);
            FAR.fetch_add((is_pushed && is_far(&before, &now)).into(), Relaxed);
        }
        Some(_) => {}
    }
    if key != NAMELESS {
        let to = if is_open { &PLACES } else { &EARLY };
        to.fetch_add(number(key, &now.unwrap_or(before)), Relaxed);
    }
}

/// X4 puts the live `body` with this `record` where its thing is, whatever it has changed by: see `by`.
pub(super) fn again(record: Address, body: Address) -> (Place, Option<Place>) {
    let write_back = physics_body_record::function::WRITE_BACK.as_c_fn::<WriteBackFn>();
    by(record, body, |record| write_back(record, 0.0, 0.0, 1))
}

/// `back` puts the live `body` with this `record` back. Where it stood before and where it stands now; None: `back` left it alone.
pub(super) fn by(record: Address, body: Address, back: impl FnOnce(Address)) -> (Place, Option<Place>) {
    const NO_TURN: [u32; 4] = [0; 4];
    let place = body.offset(jolt_body::proposed::POSITION);
    let turn = body.offset(jolt_body::proposed::ROTATION);
    let noted = record.offset(physics_body_record::VELOCITY_DELTAS);
    let before = place.load_plain::<Place>();
    let pushes = noted.load_plain::<[u32; 8]>();
    turn.store_plain(NO_TURN);
    back(record);
    noted.store_plain(pushes);
    if turn.load_plain::<[u32; 4]>() == NO_TURN {
        place.store_plain(before);
        return (before, None);
    }
    (before, Some(place.load_plain()))
}

/// These two are turned further from each other than X4 leaves alone, or stand further from each other than rounding explains.
pub(super) fn is_far(one: &Place, other: &Place) -> bool {
    let apart = |at: usize| f32::from_bits(one[at]) - f32::from_bits(other[at]);
    let square = |those: Range<usize>| those.map(|at| apart(at) * apart(at)).sum::<f32>();
    square(4..8) > LEFT_ALONE || square(0..3) > NEAR_BY
}

/// One number of where a body of the thing with this `key` stands.
pub(super) fn number(key: u64, &[x, y, z, _, i, j, k, w]: &Place) -> u64 {
    let two = |a: u32, b: u32| u64::from(a) << 32 | u64::from(b);
    lockstep::seed(DOMAIN, key, two(x, y), z.into(), two(i, j), two(k, w))
}

/// What a test's line says of a body of the thing with this `key`, in hex: three digits of where it stands, and one of what
/// `is` true of it.
pub(super) fn word(key: u64, place: &Place, is: [bool; 3]) -> u16 {
    let kind = is.iter().rev().fold(0, |kind, &is| kind << 1 | u16::from(is));
    ((number(key, place) & 0xfff) as u16) << 4 | kind
}

/// The same of the live `body` with this `record` and `owner`.
pub(super) fn word_of(record: Address, body: Address, owner: Address, key: u64) -> u16 {
    let is_pushed = record.offset(physics_body_record::proposed::DYNAMIC.offset).load_plain::<u8>() != 0;
    let is = [adrift::of(owner).is_some(), hangs::ship_over(owner).is_some(), is_pushed];
    word(key, &body.offset(jolt_body::proposed::POSITION).load_plain(), is)
}

/// The letter of the line `whole` writes,
const WHOLE: u8 = b'E';
/// and where the number of the scene stands in it, above the ship's key.
const SCENE: u32 = 40;

/// What the line `E` says of a body: its place and its turn, seven numbers in two halves each, and 16 bits of what its ship hangs
/// in.
pub(super) fn halves(&[x, y, z, _, i, j, k, w]: &Place, hangs_in: u64) -> [u64; 15] {
    let all = [x, y, z, i, j, k, w];
    core::array::from_fn(|at| match all.get(at / 2) {
        Some(&own) if at % 2 == 0 => (own >> 16).into(),
        Some(&own) => (own & 0xffff).into(),
        None => lockstep::mix(hangs_in) & 0xffff,
    })
}

/// For the log of a test: all of where the live `body` stands, of a ship that crosses, by its `key`, in the scene `which`; the
/// ship hangs in what has the key `hangs_in`.
pub(super) fn whole(body: Address, key: u64, which: u64, hangs_in: u64) {
    let place = body.offset(jolt_body::proposed::POSITION).load_plain();
    asks::of_things(WHOLE, key ^ which << SCENE, |write| {
        (0..).zip(halves(&place, hangs_in)).for_each(|(at, half)| write(at, half));
    });
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.hex_u64("sown_pb_places", PLACES.load(Relaxed)).u64("sown_pb_moved", MOVED.load(Relaxed));
    row.u64("sown_pb_kept", KEPT.load(Relaxed)).u64("sown_pb_far", FAR.load(Relaxed));
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.hex_u64("sown_pb_early", EARLY.load(Relaxed));
}

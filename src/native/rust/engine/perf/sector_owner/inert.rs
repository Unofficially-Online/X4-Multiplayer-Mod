//! HOW HARD A SHIP IS TO TURN. X4 works that out once, when it makes the body of a ship, from where its parts stand in that moment
//! (0xb5a10, READING), and when the shape is refreshed later it moves the middle of the mass alone (0xbff80). A PC that had the
//! ship near all along made that body long ago, with the guns as they were turned then; one that comes in makes it anew, with
//! the guns at rest. So a push turned the ship otherwise, in the last digits, and nothing that is told said why.
//! MEASURED (six games of one scene, docks33-own1 to docks39-own1-ways, kits 0533 to 0539): behind the opening of b33f1 how
//! hard something in the group of player 1's big ship (92dab) is to turn (`bodi` of the row SECTOR_OWNER_SUMS) was another
//! number on the two PCs in docks33, 34, 37 and 39, only while that ship was in there, and alike in docks35 and 36. In the step in
//! which it hit something (2,264, 2,252, 2,269) the ship came to the same place on both PCs with another pitch and roll in docks34,
//! 37 and 39, by the seventh digit; in docks35 and 36 all stayed alike through the same hit. In docks33 it did, too, though the
//! number was unlike: so the one came of the other is INFERENCE. player 2's ship flies in the frame of that one and followed.
//!
//! So where every PC has the parts of a body posed in the same step (`poses`: behind an opening, a crossing and a hand-over
//! whose sector flies), X4 works this out anew, too, behind it. Our gate has X4 do so already for a body that got a part's real
//! shape late (determinism/physics/shape_order).
//! Not the second body of a ship: X4 makes that one before it has any parts and never looks at it again, so it is alike by
//! itself (determinism/physics/body_mass). And nothing without a mass of its own from X4's files (`SUBTYPE_DEFINED_MASS`).
//! `sown_ie_sum`: a number of how hard all those are to turn behind it that are in a place that is everybody's then, the same on
//! every PC; unlike, a part still stands elsewhere on one of them. `sown_ie_early`: the same number of those in a sector that was
//! handed over and flies until it opens, each PC's own, as `put_back` has it: the looks come behind that. Until kit 0564 it was
//! one number. MEASURED (row132-0563-red, kit 0563, both logs): it was unlike from 3,080 on by bodies of a sector that had been handed
//! over in 3,024 and opened in 3,624, and in four more games it became unlike in a row with such a posing. Each PC's own, too:
//! `sown_ie_other`, those that had another number before, unlike says that this was
//! needed; `sown_ie_odd` must stay 0: bodies that got another mass by it than their shape says.
//! MEASURED (cmp27-0553h-r2 and three more games of the scene 27-meet): `sown_ie_sum` was unlike behind an opening at which every
//! body had the same place, and no line said whose. So IN THE LOG OF A TEST (check=true) each body is named in 16 lines of
//! `asks`: `I` and a group, then its thing's key with 16 bits of its number.
//! WHAT A SHIP WEIGHS. X4 gives a body its mass once, when it makes it (0x51b730): the hull's, with a chassis of another weight,
//! and on top the weight of its cargo; nobody was found who sets it again when the cargo changes (READING). So a ship weighs what
//! it carried on the day its body was made, and that is another day on each PC. MEASURED (row130-0557-20, kit 0557): in a sector
//! that had just opened four ships weighed 23.115 | 16.795, 37.639 | 22.159, 20.746 | 18.466 and 38.000 | 66.400 on the two PCs,
//! with every part in the same place. The first two came near each other in 13,150 with the same place and speed on both PCs, left
//! with 874 | 893 and 903 | 921 m/s, just as those masses have it, and the game parted. Two sister ships of each of these two
//! weigh the smaller one on both PCs, and what is between the weights, 6.32, 15.48, 2.28 and 28.4, is a whole number of
//! hundredths each time, as a cargo weighs: that it was the cargo is INFERENCE.
//! So first a ship gets the mass X4 would give it now, on every PC in the same step; its cargo is alike then. Its second body
//! gets it, too: X4 made that one as a ball of that mass. `sown_ma_sum`: a number of what all ships weigh behind it in places
//! that are everybody's, the same on every PC. Each PC's own: `sown_ma_other`, bodies of ships that had another mass before,
//! unlike says that this was needed; `sown_ma_odd` must stay 0: X4 said no weight, or a second body was no such ball.
//! SO DOES WHAT IS LEFT OF A SHIP, though X4 says of a wreck that it is no ship (`pilot::is_or_was_ship`). MEASURED (turns309-0584,
//! kit 0584, row 309): a Xenon miner in a sector with an owner weighed 84.638 on the owner's PC and 46.638 on the other in all
//! five posings, and was as much harder to turn there. Between the two is what it carried in the save, 9,500 energy cells of 0.004;
//! in later saves of two other games from that save it is a wreck with an empty hold. INFERENCE: its owner's PC had made
//! the body while it lived, and the other PC when it came near the wreck. Until then nobody weighed a wreck anew, and it
//! was in no sum of weights. `sown_ma_wrecks`: bodies of wrecks that had another mass before, each PC's own; above 0 on one PC
//! says that this stands.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::r#macro::function::GET_DESTRUCTIBLE_DEFAULTS;
use x4::data::{
    component, container, destructible_defaults, jolt_body, jolt_body_interface, jolt_motion_properties,
    jolt_shape, object, physics_body_record, physics_record, physics_scene, physics_system,
};
use x4::{Address, Row, lockstep};

use super::events::count;
use super::poses::NAMELESS;
use super::{asks, pilot};

/// Four numbers as X4 hands them over.
#[repr(C, align(16))]
pub(super) struct Four(pub(super) [f32; 4]);
/// X4's own: (a shape, where the middle of its mass goes).
type MiddleFn = extern "C" fn(Address, *mut Four) -> Address;
/// X4's own: (the scene's way to its bodies, the body's number, where the middle of its mass was, whether its mass is worked out
/// anew, whether it stays asleep).
type ChangedFn = extern "C" fn(Address, Address, *const Four, u8, i32);
/// X4's own: what a thing weighs now, with its cargo.
type WeightFn = extern "C" fn(Address) -> f32;
/// X4's own: what a macro says of its things.
type DefaultsFn = extern "C" fn(Address) -> Address;
/// How hard a body is to turn, as X4 keeps it: about three axes, a fourth, and how these are turned. As bits.
pub(super) type Hard = [u32; 8];

/// X4 makes no body lighter than this.
const LEAST: f32 = 0.01;
/// X4's sign that the weight of a cargo is to be worked out anew.
const STALE: f32 = -1.0;
/// A ball of radius 1 is so many times easier to turn than to move.
const BALL: f32 = 2.5;

/// What the number is made of, "X4LINERT".
const DOMAIN: u64 = 0x5834_4c49_4e45_5254;

/// How hard all are to turn behind it, in a place that is everybody's,
static SUM: AtomicU64 = AtomicU64::new(0);
/// and in a sector that is still an owner's;
static EARLY: AtomicU64 = AtomicU64::new(0);
/// how many had another number before,
static OTHER: AtomicU64 = AtomicU64::new(0);
/// and how many got another mass.
static ODD: AtomicU64 = AtomicU64::new(0);
/// What all ships weigh behind it,
static WEIGHTS: AtomicU64 = AtomicU64::new(0);
/// how many of their bodies had another mass before,
static HEAVIER: AtomicU64 = AtomicU64::new(0);
/// and how many of these were a wreck's,
static WRECKS: AtomicU64 = AtomicU64::new(0);
/// and see `sown_ma_odd`.
static WEIGHTLESS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&SUM, &EARLY, &OTHER, &ODD, &WEIGHTS, &HEAVIER, &WRECKS, &WEIGHTLESS]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the same step, behind the refresh of its shape: how hard the live `body` with this `record` is to turn is worked out
/// anew, with what it weighs now. All PCs know its thing by `key`, if that is not `NAMELESS`; `is_open`: it is in a place that is
/// everybody's.
pub(super) fn anew(record: Address, body: Address, key: u64, is_open: bool) {
    let ship = record.offset(physics_record::proposed::OWNER).load_plain::<Address>();
    if is_weighed(ship) {
        let had_another = weighs(record, body, weight_now(ship), is_open.then_some(key));
        WRECKS.fetch_add((had_another && !pilot::is_ship(ship)).into(), Relaxed);
    }
    by(record, body, (key, is_open), |shape| {
        let Some(middle) = middle_of(shape) else { return };
        let scene = record.offset(physics_body_record::proposed::SCENE).load_plain::<Address>();
        let system = scene.offset(physics_scene::proposed::SYSTEM).load_plain::<Address>();
        let changed = jolt_body_interface::proposed::function::NOTIFY_SHAPE_CHANGED.as_c_fn::<ChangedFn>();
        let ways = system.offset(physics_system::proposed::BODY_INTERFACE);
        // The middle is where it was, so the body stays where it is; and `put_back` wakes it.
        changed(ways, body.offset(jolt_body::proposed::ID), &raw const middle, 1, 1);
    });
}

/// Where the live `shape` has the middle of its mass, as X4 says it.
pub(super) fn middle_of(shape: Address) -> Option<Four> {
    let slot = shape.load_plain::<Address>().offset(jolt_shape::proposed::slot::MIDDLE.offset());
    let ask = slot.load_plain::<Address>().as_c_fn::<MiddleFn>()?;
    let mut middle = Four([0.0; 4]);
    ask(shape, &raw mut middle);
    Some(middle)
}

/// The live thing at `own`, if it is any, gets the weight it has now: a ship, or what is left of one.
pub(super) fn is_weighed(own: Address) -> bool {
    !own.is_null() && pilot::is_or_was_ship(own)
}

/// What the live `ship`, or what is left of one, weighs now, as X4 works it out when it makes a body of it.
fn weight_now(ship: Address) -> f32 {
    ship.offset(container::proposed::CARGO_WEIGHT.offset).store_plain(STALE);
    let slot = ship.load_plain::<Address>().offset(object::proposed::slot::WEIGHT.offset());
    let Some(weight_of) = slot.load_plain::<Address>().as_c_fn::<WeightFn>() else { return f32::NAN };
    let of = ship.offset(component::MACRO).load_plain::<Address>();
    let defaults = GET_DESTRUCTIBLE_DEFAULTS.as_c_fn::<DefaultsFn>()(of);
    weight_of(ship) * defaults.offset(destructible_defaults::proposed::WEIGHT.offset).load_plain::<f32>()
}

/// How hard a ball of radius 1 is to turn that is moved by a push as `easily` as that: X4 gives this to a body without parts.
fn ball(easily: f32) -> Hard {
    let all = (BALL * easily).to_bits();
    [all, all, all, all, 0, 0, 0, 1.0_f32.to_bits()]
}

/// The live `body` of a ship, with this `record`, weighs `weight` from now on, as if X4 had made it with that. How hard its first
/// body is to turn, and the mass that one moves with, X4 works out from it (`by`). `key`: see `anew`, None: the number is not for
/// all. Whether it had another weight.
pub(super) fn weighs(record: Address, body: Address, weight: f32, key: Option<u64>) -> bool {
    let motion = body.offset(jolt_body::proposed::MOTION_PROPERTIES).load_plain::<Address>();
    let shape = body.offset(jolt_body::proposed::SHAPE).load_plain::<Address>();
    if motion.is_null() || shape.is_null() || !has_own_mass(shape) {
        return false;
    }
    if !weight.is_finite() {
        count(&WEIGHTLESS);
        return false;
    }
    let weight = if weight >= LEAST { weight } else { LEAST };
    let place = shape.offset(jolt_shape::proposed::WEIGHT.offset);
    let had_another = place.load_plain::<u32>() != weight.to_bits();
    if had_another {
        count(&HEAVIER);
        place.store_plain(weight);
        record.offset(physics_body_record::proposed::WEIGHT.offset).store_plain(weight);
        if is_second(record) {
            let hard = motion.offset(jolt_motion_properties::proposed::INVERSE_INERTIA);
            let moves = motion.offset(jolt_motion_properties::proposed::INVERSE_MASS);
            if hard.load_plain::<Hard>() == ball(moves.load_plain::<f32>()) {
                hard.store_plain(ball(weight.recip()));
            } else {
                count(&WEIGHTLESS);
            }
            moves.store_plain(weight.recip());
        }
    }
    if let Some(key) = key.filter(|&key| key != NAMELESS) {
        let number = lockstep::seed(DOMAIN, key, weight.to_bits().into(), is_second(record).into(), 0, 0);
        WEIGHTS.fetch_add(number, Relaxed);
    }
    had_another
}

/// `work` has X4 work it out anew for the live `body` with this `record` and the shape it gets, if that is a body it is done for.
pub(super) fn by(record: Address, body: Address, (key, is_open): (u64, bool), work: impl FnOnce(Address)) {
    let motion = body.offset(jolt_body::proposed::MOTION_PROPERTIES).load_plain::<Address>();
    let shape = body.offset(jolt_body::proposed::SHAPE).load_plain::<Address>();
    if motion.is_null() || shape.is_null() || !is_worked_out_once(record, shape) {
        return;
    }
    let hard = || motion.offset(jolt_motion_properties::proposed::INVERSE_INERTIA).load_plain::<Hard>();
    let moves = || motion.offset(jolt_motion_properties::proposed::INVERSE_MASS).load_plain::<u32>();
    let weighs = || shape.offset(jolt_shape::proposed::WEIGHT.offset).load_plain::<f32>();
    let before = hard();
    work(shape);
    let now = hard();
    OTHER.fetch_add((before != now).into(), Relaxed);
    if moves() != weighs().recip().to_bits() {
        count(&ODD);
    }
    if key != NAMELESS {
        let number = number(key, &now);
        let to = if is_open { &SUM } else { &EARLY };
        to.fetch_add(number, Relaxed);
        if asks::wanted() {
            asks::of_things(LETTER, lockstep::mix(key) % GROUPS, |write| write(key, number & 0xffff));
        }
    }
}
/// The lines' letter,
const LETTER: u8 = b'I';
/// and how many of them there are.
const GROUPS: u64 = 16;

/// The body with this `record` and this `shape` has parts, a mass from X4's files, and X4 worked out how hard it is to turn when it
/// made it.
fn is_worked_out_once(record: Address, shape: Address) -> bool {
    !is_second(record) && has_own_mass(shape)
}

/// This `shape` has a mass from X4's files.
fn has_own_mass(shape: Address) -> bool {
    let kind = shape.offset(jolt_shape::proposed::TYPE).load_plain::<u8>();
    let subtype = shape.offset(jolt_shape::proposed::SUBTYPE.offset).load_plain::<u8>();
    u32::from(kind) == jolt_shape::proposed::TYPE_DECORATED
        && u32::from(subtype) == jolt_shape::proposed::SUBTYPE_DEFINED_MASS
}

/// The body with this `record` is a ship's second one.
pub(super) fn is_second(record: Address) -> bool {
    record.offset(physics_body_record::NO_FEEDBACK.offset).load_plain::<u8>() != 0
}

/// One number of how hard a body of the thing with this `key` is to turn.
pub(super) fn number(key: u64, &[x, y, z, _, i, j, k, w]: &Hard) -> u64 {
    let two = |a: u32, b: u32| u64::from(a) << 32 | u64::from(b);
    lockstep::seed(DOMAIN, key, two(x, y), z.into(), two(i, j), two(k, w))
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.hex_u64("sown_ie_sum", SUM.load(Relaxed)).u64("sown_ie_other", OTHER.load(Relaxed));
    row.u64("sown_ie_odd", ODD.load(Relaxed));
}

/// Its part of the `PERF_FRESH` row, behind `young_fields`.
pub(super) fn fresh_fields(row: &mut Row<'_>) {
    row.hex_u64("sown_ie_early", EARLY.load(Relaxed));
}

/// Its part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_ma_wrecks", WRECKS.load(Relaxed));
}

/// Its part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.hex_u64("sown_ma_sum", WEIGHTS.load(Relaxed)).u64("sown_ma_other", HEAVIER.load(Relaxed));
    row.u64("sown_ma_odd", WEIGHTLESS.load(Relaxed));
}

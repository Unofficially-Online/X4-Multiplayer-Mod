//! X4MP_FIGHT_GUNS_LOG=1 (unset: 0), a measurement: what every gun that aims in a step aims with, one line a step in
//! the client's note file. Two clients' files side by side name the first step, the gun and the input that part.
//! `aim step=N <gun>:<p|s><words>,...`: p on a worker, s on the main thread; the words of `WORDS`, 16 bits each. It
//! reads only, and nothing reads it back. A gun that does not aim in a step is not in that step's line.
//! `ray step=N <gun>:<met>:<word><along>:<place>,...`: the guns that looked along their line of fire in this step. X4 does that
//! once a second with a ray through the physics of the PC itself, and keeps the word for that second (READING, 0x816d20): 1 free,
//! 2 something is in the way, 0 it asks once more, and then the gun is there twice. What was met goes by its key, 0: nothing;
//! its place is that in the gun's zone, 16 bits as above. MEASURED why (row 551, yard551-0595w11-2): two guns with every word
//! above alike shot in 7,696 on one PC and in 7,716, a second later to the step, on the other; in other games it were 40, 60 and
//! 120 steps. The numbers of each such cast by themselves: `cast step=` (cast_trace.rs).
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::data::jolt_mutable_compound_shape::proposed::{SUB_SHAPE_COUNT, SUB_SHAPE_SIZE};
use x4::data::{
    class_id, component, jolt_body, jolt_shape, physics_record, shape_holder, thread_state, weapon, zone,
};
use x4::lockstep::mix;
use x4::{Address, Cell, Row, image, registry, tls};

use super::batch::{self, Batch, CAP};
use super::{cast_trace, evasion, x4_needs as n};
use crate::diagnostics::crash_note::note_write;
use crate::perf::bank_writer::speeds;
use crate::perf::sector_owner::box_sizes;
use crate::perf::switches;
use crate::session::join::join_body::find_body;

/// The words of a gun: thread (view selector, bank, the two times); the gun's own published pose and speed; the same of
/// all above it, who they are, their poses, their speeds; the target's runtime ID (its low 32 bits, two words), its own
/// published pose and speed; the poses and the speeds of all above it; the speed the controller keeps; the joints before;
/// what the solver asks for (direction, angular velocity); how hard the target's ship is to hit and since when (evasion.rs;
/// they count only where the answer parts: a gun that did not ask may see them before or after another gun's ask). Behind
/// them what no word had as a fighter's gun was asked to aim elsewhere with all of those alike (row 551, yard552-0595w10-1,
/// 7,694): the barrels, the last one's and the next one's; the levels of the gun and of what it hangs on, a byte each as they
/// are (from 9 on X4 asks the simulation where the gun is, below that the published copies); the same of the target and what
/// it hangs on; how well it has its target and since when; the muzzle in the gun's frame; the direction and the angular
/// velocity, each by itself; the last shot, the rounds and the gun's three flags; where the gun and the target are in the gun's
/// zone as the simulation has them now, which is what X4 asks for the gun. And what the physics has for the target (row 551,
/// yard554-0595wt3-on: a ray met a destroyer in 7,478 on one PC and went past it on the other, and in 7,487 a gun shot at
/// it on one PC alone, all words above alike): its size as X4 asks for it, by which a gun aims well enough at something big
/// (READING, 0x816d20, 0x8169b0: the box of the shape of its body, not of its kind); the boxes of its first and of its second
/// body, each with how many parts wait to be loaded; when X4 refreshes these two next; and when the gun looked along its line of
/// fire last, with the word it got, and since when it has this target. Last, for each of these bodies, where the physics has it, in
/// which bounds it looks for it, and on which layer; and the places and the bounds of all parts of its shape.
/// And how fast the target can be, the high half of the number as it is: at what can move X4 lets a gun look further than it reaches,
/// and at what can not it looks to the point it aims at and no further (READING, 0x816d20, 0x34fce0). And which point of a large
/// target the gun's decision is about: X4 picks it as the gun gets the target (0x7e8330), and the turning does not go by it.
const WORDS: usize = 37;
/// Not read yet.
const UNREAD: u32 = u32::MAX;
/// Ancestors looked at.
const DEPTH: usize = 12;
/// Joints looked at in a group.
const JOINTS: usize = 8;
/// Rays of one gun in a step.
const RAYS: usize = 2;
/// A ray was there.
const WAS: u32 = 1 << 31;
/// The line goes out when this much is in it.
const FULL: usize = 1 << 17;
/// Room behind it for one more step.
const ROOM: usize = FULL + (1 << 18);

/// The switch.
static SWITCH: AtomicU32 = AtomicU32::new(UNREAD);
/// The step's guns, by their place in the list: 0 did not aim, 1 on a worker, 2 on the main thread.
static AIMED: Cell<[u8; CAP]> = Cell::new([0; CAP]);
/// Their words.
static SEEN: Cell<[[u16; WORDS]; CAP]> = Cell::new([[0; WORDS]; CAP]);
/// What their rays met, two at most: the key, and the word, the flag and the place.
static MET: Cell<[[(u64, u32); RAYS]; CAP]> = Cell::new([[(0, 0); RAYS]; CAP]);
/// Lines not written yet.
static TEXT: Cell<[u8; ROOM]> = Cell::new([0; ROOM]);
/// Their length.
static LENGTH: Cell<usize> = Cell::new(0);

/// Asked for.
#[inline]
pub(super) fn on() -> bool {
    let known = SWITCH.load(Relaxed);
    if known != UNREAD {
        return known == 1;
    }
    let mut text = [0u8; 4];
    let asked = switches::setting(c"X4MP_FIGHT_GUNS_LOG", &mut text) == 1 && text[0] == b'1';
    SWITCH.store(u32::from(asked), Relaxed);
    asked
}

/// `words` into `hash`.
fn add(hash: u64, words: &[u64]) -> u64 {
    words.iter().fold(hash, |hash, &word| mix(hash ^ word))
}

/// Four words at `at`.
fn four(at: Address) -> [u64; 4] {
    at.load_plain::<[u64; 4]>()
}

/// `object`'s published pose and speed in bank `bank` into the two hashes.
fn published(object: Address, bank: usize, pose: &mut u64, speed: &mut u64) {
    let view = object.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE);
    let block = view.offset(n::POSE_BLOCK).load_plain::<Address>();
    if !block.is_null() {
        *pose = add(add(*pose, &four(block)), &four(block.offset(0x20)));
        *speed = add(*speed, &four(block.offset(n::BLOCK_SPEED)));
    }
}

/// `object` and all above it as published in bank `bank`: who, poses, speeds.
fn chain(mut object: Address, bank: usize) -> [u64; 3] {
    let [mut who, mut pose, mut speed] = [1u64; 3];
    for _ in 0..DEPTH {
        if object.is_null() {
            break;
        }
        who = add(who, &[object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()]);
        published(object, bank, &mut pose, &mut speed);
        object = object.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE).load_plain();
    }
    [who, pose, speed]
}

/// What the gun's controller aims at.
fn target(controller: Address) -> Address {
    if controller.is_null() {
        return Address::NULL;
    }
    let table = controller.load_plain::<Address>();
    if table == image::address(n::MULTIPLE) {
        return controller.offset(n::LAST_TARGET).load_plain();
    }
    if n::AIMS_AT_TARGET.iter().any(|&own| image::address(own) == table) {
        return controller.offset(n::TARGET).load_plain();
    }
    let id = controller.offset(n::TARGET_ID).load_plain::<u64>();
    if id == 0 {
        return Address::NULL;
    }
    registry::map()
        .and_then(|map| registry::find_in(map, id, batch::FIND_MODE))
        .map_or(Address::NULL, Address::of)
}

/// The evasion of the ship `object` is or is on, as bank `bank` has it.
fn evasion_of(mut object: Address, bank: usize) -> [u64; 2] {
    for _ in 0..DEPTH {
        if object.is_null() {
            break;
        }
        if let Some(seen) = evasion::seen(object) {
            return seen;
        }
        object = object.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE).load_plain();
    }
    [0; 2]
}

/// A frame as X4 hands it over.
#[repr(C, align(16))]
struct Frame([u64; 8]);
/// X4's own: the muzzle of a gun in the gun's frame, into that.
type MuzzleFn = extern "C" fn(Address, *mut Frame);
/// In a gun: which barrel shot last, and which is the next.
const BARRELS: usize = 0x2e8;
/// In its controller: how well it has its target, and since when.
const HOW_WELL: usize = 0x30;

/// In the table of a thing's functions: its size, a box of 0x30 bytes (0x510610, 0x51be20).
const SIZE_SLOT: usize = 667 * 8;
/// In a shape's holder: the two counts of parts that are not loaded yet (READING, 0xbf2a0).
const NOT_LOADED: [usize; 2] = [0x58, 0x98];
/// In a controller: since when it has its target, and when it looked along the line of fire last.
const HAS_SINCE: usize = 0x28;
const LOOKED_AT: usize = 0x40;
/// Three bytes of it: the line is free, something is in the way, and one of its maker's.
const FREE: usize = 0x84;

/// The live `thing` is of a kind that has bodies.
pub(super) fn has_bodies(thing: Address) -> bool {
    thing.component().is_some_and(|own| own.is_class(class_id::proposed::DESTRUCTIBLE as i32) == Some(true))
}

/// X4's own: the size of a thing, into a box.
type SizeFn = extern "C" fn(Address, *mut Frame) -> usize;

/// The size X4 has for the live `thing`; 0: it has none.
fn size(thing: Address) -> u64 {
    if !has_bodies(thing) {
        return 0;
    }
    let mut own = Frame([0; 8]);
    let table = thing.load_plain::<Address>();
    if let Some(ask) = table.offset(SIZE_SLOT).load_plain::<Address>().as_c_fn::<SizeFn>() {
        ask(thing, &raw mut own);
    }
    let [half, half_z, middle, middle_z, far, rest, ..] = own.0;
    add(1, &box_sizes::written([half, half_z, middle, middle_z, far, rest]))
}

/// The box of the body `which` of the live `thing` and what waits there, when X4 refreshes it next, and `parts`; 0: it has none.
fn body(thing: Address, which: usize) -> [u64; 3] {
    let next =
        |own: Address, at: usize| Some(own.offset(at).load_plain::<Address>()).filter(|own| !own.is_null());
    let record = next(thing, n::HAS_BODY + which * size_of::<Address>());
    let Some(holder) = record.and_then(|own| next(own, physics_record::proposed::SHAPE_HOLDER)) else {
        return [0; 3];
    };
    let waits = NOT_LOADED.map(|at| holder.offset(at).load_plain::<u64>());
    let due = holder.offset(shape_holder::proposed::DUE_TIME).load_plain::<u64>();
    [add(add(1, &box_sizes::of(holder)), &waits), due, parts(holder)]
}

/// In a shape that holds others: the list of these with the places, 0x28 bytes each, and their bounds, 0x60 bytes for four
/// (READING, 0xc2c00 and 0x140c5c0).
const PART_PLACES: usize = 0x60;
const PART_BOUNDS: usize = 0x80;
/// Shapes in shapes, at most, and parts.
const DEEP: usize = 8;
const PARTS: usize = 1 << 12;

/// The shape in `holder` that holds others; None: it has none.
fn compound(holder: Address) -> Option<Address> {
    let to =
        |own: Address, at: usize| Some(own.offset(at).load_plain::<Address>()).filter(|own| !own.is_null());
    let kind = |own: Address| u32::from(own.offset(jolt_shape::proposed::TYPE).load_plain::<u8>());
    let mut shape = to(holder, shape_holder::proposed::BODY).and_then(|own| to(own, 8));
    for _ in 0..DEEP {
        let around = shape.filter(|&own| kind(own) == jolt_shape::proposed::TYPE_DECORATED);
        let Some(around) = around else { break };
        shape = to(around, jolt_shape::proposed::DECORATED_INNER);
    }
    shape.filter(|&own| kind(own) == jolt_shape::proposed::TYPE_COMPOUND)
}

/// The places and the bounds of all its parts; 0: it has none.
fn parts(holder: Address) -> u64 {
    let to =
        |own: Address, at: usize| Some(own.offset(at).load_plain::<Address>()).filter(|own| !own.is_null());
    let Some(own) = compound(holder) else { return 0 };
    let many = own.offset(SUB_SHAPE_COUNT).load_plain::<usize>().min(PARTS);
    let (Some(places), Some(bounds)) = (to(own, PART_PLACES), to(own, PART_BOUNDS)) else { return 0 };
    let hash = (0..many).fold(add(1, &[many as u64]), |hash, at| {
        add(hash, &places.offset(at * SUB_SHAPE_SIZE as usize + 8).load_plain::<[u64; 3]>())
    });
    (0..many.div_ceil(4))
        .fold(hash, |hash, at| add(hash, &bounds.offset(at * 0x60).load_plain::<[u64; 12]>()))
}

/// Of the body `which` of the live `thing`, 16 bits each: the kinds of all its parts, then `parts`; 0: it has none.
pub(super) fn parts_of(thing: Address, which: usize) -> u32 {
    let to =
        |own: Address, at: usize| Some(own.offset(at).load_plain::<Address>()).filter(|own| !own.is_null());
    let record = to(thing, n::HAS_BODY + which * size_of::<Address>());
    let Some(holder) = record.and_then(|own| to(own, physics_record::proposed::SHAPE_HOLDER)) else {
        return 0;
    };
    let kinds = compound(holder).map_or(0, |own| {
        let many = own.offset(SUB_SHAPE_COUNT).load_plain::<usize>().min(PARTS);
        let Some(places) = to(own, PART_PLACES) else { return 0 };
        (0..many).fold(add(1, &[many as u64]), |hash, at| {
            let part = to(places, at * SUB_SHAPE_SIZE as usize);
            let kind = part.map_or(0, |own| own.offset(jolt_shape::proposed::TYPE).load_plain::<u16>());
            add(hash, &[kind.into()])
        })
    });
    (kinds >> 48) as u32 * 0x1_0000 + (parts(holder) >> 48) as u32
}

/// Where the physics has the body `which` of the live `thing`: place, turning, the bounds around it, and its layers; 0: it has none.
fn stands(thing: Address, which: u32) -> u64 {
    find_body(thing, which).map_or(0, |own| {
        let layers = own.body.offset(jolt_body::proposed::OBJECT_LAYER).load_plain::<u32>();
        add(add(1, &own.body.load_plain::<[u64; 8]>()), &[layers.into()])
    })
}

/// How near somebody is to the live `thing` and to what it hangs on, a byte each; 0: there is none.
fn levels(thing: Address) -> u64 {
    let of = |own: Address| {
        if own.is_null() {
            0
        } else {
            u64::from(own.offset(component::ATTENTION.offset).load_plain::<u32>()) & 0xff
        }
    };
    let over =
        if thing.is_null() { thing } else { thing.offset(component::PARENT.offset).load_plain::<Address>() };
    of(thing) << 8 | of(over)
}

/// The zone the live `thing` is in; null: none.
fn zone_of(thing: Address) -> Address {
    let mut own = thing;
    for _ in 0..DEPTH {
        if own.is_null() || own.component().is_some_and(|it| it.is_class(zone::CLASS_ID) == Some(true)) {
            return own;
        }
        own = own.offset(component::PARENT.offset).load_plain();
    }
    Address::NULL
}

/// X4's own: where a thing is at a time in a space, into a frame that is set; the last: whether other ways up are looked at.
type PlaceFn = extern "C" fn(Address, *mut Frame, f64, Address, u8) -> usize;

/// In a ship: how fast it can be, as X4 worked it out last (0x6dc610).
const TOP_SPEED: usize = 0x3ac;

/// How fast the live `thing` can be, as the ship or the station itself has it, the bits; 0: it can not move, or it is neither.
fn how_fast(thing: Address) -> u64 {
    let can_tell = !thing.is_null()
        && thing.component().is_some_and(|own| own.is_class(class_id::proposed::OBJECT as i32) == Some(true));
    if can_tell { u64::from(thing.offset(TOP_SPEED).load_plain::<u32>()) } else { 0 }
}

/// In the controller for a large target: the point of it, from its middle, four floats.
const POINT: usize = 0xa0;

/// The point of a large target `controller` has; 0: it is of another kind.
fn point(controller: Address) -> u64 {
    let is_large =
        !controller.is_null() && controller.load_plain::<Address>() == image::address(n::AIMS_AT_TARGET[1]);
    if is_large { add(1, &controller.offset(POINT).load_plain::<[u64; 2]>()) } else { 0 }
}

/// Where the live `thing` is in `space` now, as the simulation has it; 0: there is no such.
pub(super) fn lives(thing: Address, space: Address) -> u64 {
    let now = tls::block_load::<f64>(thread_state::GAME_TIME);
    let Some(now) = now.filter(|_| !thing.is_null() && !space.is_null()) else { return 0 };
    let one = u64::from(1.0f32.to_bits());
    let mut place = Frame([0, 0, one, 0, one << 32, 0, 0, one]);
    component::function::TRANSFORM_RELATIVE_TO.as_c_fn::<PlaceFn>()(thing, &raw mut place, now, space, 0);
    add(1, &place.0)
}

/// The gun's turning joints: value, rate and target, time.
fn joints(gun: Address) -> u64 {
    let animations = gun.offset(n::ANIMATIONS).load_plain::<Address>();
    if animations.is_null() {
        return 0;
    }
    let skeleton = animations.offset(n::SKELETON).load_plain::<Address>();
    if skeleton.is_null() {
        return 0;
    }
    let [first, end] = skeleton.offset(n::JOINT_GROUPS).load_plain::<[usize; 2]>();
    let mut hash = 1;
    for group in (first..end).step_by(n::GROUP_STRIDE).take(JOINTS) {
        let [first, end] = Address::new(group).load_plain::<[usize; 2]>();
        for joint in (first..end).step_by(n::JOINT_STRIDE).take(JOINTS) {
            let at = Address::new(joint);
            hash = add(
                hash,
                &[
                    u64::from(at.offset(0x08).load_plain::<u32>()),
                    at.offset(0x10).load_plain::<u64>(),
                    at.offset(0x18).load_plain::<u64>(),
                ],
            );
        }
    }
    hash
}

/// The bank this thread reads what is published from.
fn bank_read() -> usize {
    let index = if tls::block_load::<u32>(thread_state::VIEW_SELECTOR).unwrap_or(0) != 0 {
        &component::global::VIEW_CACHE_LATEST_INDEX
    } else {
        &component::global::VIEW_CACHE_INDEX
    };
    image::read_global::<u32>(index).unwrap_or(0) as usize & 1
}

/// The gun with the portable key `key` aims now (any thread, the one that has it): with which speed of its target, for
/// the status row (`speeds::aimed`), with the log and without.
pub(super) fn count(gun: usize, key: u64) {
    let bank = bank_read();
    let theirs = target(Address::new(gun).offset(weapon::SHOOT_CONTROLLER).load_plain::<Address>());
    if theirs.is_null() {
        return;
    }
    let view = theirs.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE);
    let block = view.offset(n::POSE_BLOCK).load_plain::<Address>();
    if !block.is_null() {
        speeds::aimed(view.value(), add(key, &four(block.offset(n::BLOCK_SPEED))));
    }
}

/// The gun in place `i` aims now (any thread, the one that has it).
pub(super) fn note(i: usize, serial: bool, gun: usize, direction: usize, velocity: usize) {
    let gun = Address::new(gun);
    let selector = tls::block_load::<u32>(thread_state::VIEW_SELECTOR).unwrap_or(0);
    let bank = bank_read();
    let time = |at: usize| tls::block_load::<u64>(at).unwrap_or(0);
    let thread = add(
        1,
        &[u64::from(selector), bank as u64, time(thread_state::GAME_TIME), time(thread_state::PREVIOUS_TIME)],
    );
    let (mut pose, mut speed) = (1, 1);
    published(gun, bank, &mut pose, &mut speed);
    let above =
        gun.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE).load_plain::<Address>();
    let ours = chain(above, bank);
    let controller = gun.offset(weapon::SHOOT_CONTROLLER).load_plain::<Address>();
    let theirs = target(controller);
    let (mut id, mut their_pose, mut their_speed, mut higher) = (0, 1, 1, [1; 3]);
    if !theirs.is_null() {
        id = theirs.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        published(theirs, bank, &mut their_pose, &mut their_speed);
        higher = chain(
            theirs.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE).load_plain(),
            bank,
        );
    }
    let kept = if controller.is_null() {
        0
    } else {
        add(add(1, &four(controller.offset(n::KEPT))), &four(controller.offset(n::KEPT + 0x18)))
    };
    let [hard, since] = evasion_of(theirs, bank);
    let asked = add(
        add(1, &Address::new(direction).load_plain::<[u64; 2]>()),
        &Address::new(velocity).load_plain::<[u64; 2]>(),
    );
    let barrels = gun.offset(BARRELS).load_plain::<[u64; 2]>();
    let aimed = if controller.is_null() {
        0
    } else {
        add(
            1,
            &[
                controller.offset(HOW_WELL).load_plain::<u32>().into(),
                controller.offset(HOW_WELL + 8).load_plain::<u64>(),
            ],
        )
    };
    let looked = if controller.is_null() {
        0
    } else {
        let word = controller.offset(FREE).load_plain::<[u8; 3]>();
        let [since, looked] = [HAS_SINCE, LOOKED_AT].map(|at| controller.offset(at).load_plain::<u64>());
        add(1, &[since, looked, u64::from(word[0]) | u64::from(word[1]) << 8 | u64::from(word[2]) << 16])
    };
    let (mut their_size, mut first, mut second, mut bodies) = (0, [0; 3], [0; 3], [0; 2]);
    if !theirs.is_null() {
        their_size = size(theirs);
        if their_size != 0 {
            (first, second) = (body(theirs, 0), body(theirs, 1));
            bodies = [stands(theirs, 0), stands(theirs, 1)];
        }
    }
    let space = zone_of(gun);
    let mut muzzle = Frame([0; 8]);
    weapon::function::GET_LAUNCH_TRANSFORM.as_c_fn::<MuzzleFn>()(gun, &raw mut muzzle);
    let loaded = u64::from(gun.offset(weapon::MAGAZINE).load_plain::<u32>());
    let flags = u64::from(gun.offset(weapon::FLAGS).load_plain::<u32>()) & 0xff_ffff;
    // the hashes by their high 16 bits, the ID and the levels as they are
    let words = [
        thread,
        add(pose, &[speed]),
        ours[0],
        ours[1],
        ours[2],
        id << 32,
        id << 48,
        their_pose,
        their_speed,
        higher[1],
        higher[2],
        kept,
        joints(gun),
        asked,
        add(1, &[hard]),
        add(1, &[since]),
        add(1, &barrels),
        levels(gun) << 48,
        levels(theirs) << 48,
        aimed,
        add(1, &muzzle.0),
        add(1, &Address::new(direction).load_plain::<[u64; 2]>()),
        add(1, &Address::new(velocity).load_plain::<[u64; 2]>()),
        add(1, &[gun.offset(weapon::LAST_SHOT_TIME).load_plain::<u64>(), loaded, flags]),
        lives(gun, space),
        lives(theirs, space),
        their_size,
        first[0],
        second[0],
        add(1, &[first[1], second[1]]),
        looked,
        bodies[0],
        bodies[1],
        first[2],
        second[2],
        how_fast(theirs) << 32,
        point(controller),
    ];
    SEEN.set_at(i, words.map(|word| (word >> 48) as u16));
    AIMED.set_at(i, if serial { 2 } else { 1 });
}

/// The line of fire of the gun in place `i` met the thing at `met`, 0: nothing (any thread, the one that has the gun). `word`:
/// X4's; `along`: the ray went along the barrel.
pub(super) fn ruled(i: usize, gun: usize, met: usize, word: u32, along: u8) {
    let thing = Address::new(met);
    let (mut key, mut place) = (0, 0);
    if !thing.is_null() {
        key = batch::portable(thing);
        place = lives(thing, zone_of(Address::new(gun))) >> 48;
    }
    let mut all = MET.at(i);
    if let Some(free) = all.iter_mut().find(|own| own.1 == 0) {
        *free = (key, WAS | (word & 0xf) << 20 | u32::from(along != 0) << 16 | place as u32);
        MET.set_at(i, all);
    }
}

/// The step's rays into `row`, and they are forgotten.
fn rays(guns: &Batch, tick: u64, row: &mut Row<'_>) {
    let mut has_any = false;
    for i in 0..guns.listed() {
        let all = MET.at(i);
        for (key, said) in all.into_iter().filter(|own| own.1 != 0) {
            if has_any {
                row.append_text(",");
            } else {
                row.append_text("ray step=").append_u64(tick).append_text(" ");
            }
            has_any = true;
            row.append_hex_u64(guns.item(i).key).append_text(":").append_hex_u64(key).append_text(":");
            row.append_hex_digits(said >> 16 & 0xff, 2).append_text(":").append_hex_digits(said & 0xffff, 4);
        }
        if all[0].1 != 0 {
            MET.set_at(i, [(0, 0); RAYS]);
        }
    }
    if has_any {
        row.append_text("\n");
    }
}

/// Main thread, the guns' two parts over: the step's line.
pub(super) fn give(guns: &Batch, tick: u64) {
    let mut length = LENGTH.get();
    TEXT.with_mut(|text| {
        let mut row = Row::begin(&mut text[length..]);
        row.append_text("aim step=").append_u64(tick);
        let mut between = " ";
        for i in 0..guns.listed() {
            let aimed = AIMED.at(i);
            if aimed == 0 {
                continue;
            }
            AIMED.set_at(i, 0);
            row.append_text(between).append_hex_u64(guns.item(i).key).append_text(if aimed == 2 {
                ":s"
            } else {
                ":p"
            });
            for word in SEEN.at(i) {
                row.append_hex_digits(u32::from(word), 4);
            }
            between = ",";
        }
        row.append_text("\n");
        rays(guns, tick, &mut row);
        cast_trace::give(tick, &mut row);
        length += usize::try_from(row.end()).unwrap_or(0);
    });
    if length >= FULL {
        TEXT.with_mut(|text| note_write::write(&text[..length]));
        length = 0;
    }
    LENGTH.set(length);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hash takes every word and their order; nothing above an object is a hash of its own.
    #[test]
    fn hashes() {
        assert_ne!(add(1, &[2, 3]), add(1, &[3, 2]));
        assert_eq!(add(add(1, &[2]), &[3]), add(1, &[2, 3]));
        assert_eq!(chain(Address::NULL, 0), [1; 3]);
        assert_eq!(target(Address::NULL), Address::NULL);
        assert_eq!(evasion_of(Address::NULL, 0), [0; 2]);
        assert_eq!(levels(Address::NULL), 0);
        assert_eq!(zone_of(Address::NULL), Address::NULL);
        assert_eq!(lives(Address::NULL, Address::NULL), 0);
    }

    /// A thing whose second body alone is there: its box, what waits and its date count, and only for that one.
    #[test]
    fn a_body_is_read_by_its_holder() {
        let mut holder = [0_u64; 32];
        let mut record = [0_u64; 8];
        let mut thing = [0_u64; 96];
        record[physics_record::proposed::SHAPE_HOLDER / 8] = (&raw mut holder).addr() as u64;
        thing[n::HAS_BODY / 8 + 1] = (&raw mut record).addr() as u64;
        let own = Address::new((&raw const thing).addr());
        let empty = body(own, 1);
        assert_eq!(body(own, 0), [0; 3]);
        assert_eq!(empty[2], 0);
        let holds = Address::new((&raw mut holder).addr());
        holds.offset(shape_holder::proposed::BOX).store_plain(1_u64);
        assert_ne!(body(own, 1)[0], empty[0]);
        holds.offset(shape_holder::proposed::DUE_TIME).store_plain(7_u64);
        assert_eq!(body(own, 1)[1], 7);
    }

    /// A gun has room for two rays in a step; one that met nothing was there all the same.
    #[test]
    fn rays_met() {
        ruled(CAP - 1, 0, 0, 2, 1);
        ruled(CAP - 1, 0, 0, 0, 0);
        ruled(CAP - 1, 0, 0, 1, 0);
        assert_eq!(MET.at(CAP - 1), [(0, WAS | 0x21 << 16), (0, WAS)]);
    }
}

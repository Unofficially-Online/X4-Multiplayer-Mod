//! Guns at rest. X4 runs every gun's whole Move in every step, also for the many that have nothing to shoot at. Part 1
//! first looks at a few words of the gun: no shoot controller, not firing, not aiming, its joints back in place, no
//! animation going on, nothing that hangs on it. X4's Move would then change nothing (`stir` names what it asks on the
//! way), and the gun is left out of both parts.
//! The look is taken afresh in every step and nothing is kept for the next one: there is no wake-up that could be missed,
//! and a client may leave guns out beside one that does not (X4MP_AB_OF=guns_rest compares the two in one game).
//! A gun of a sector one PC works out alone is not listed; at rest it is left out in the walk (`guns::rests_in_walk`).
//! X4MP_FIGHT_GUNS bits 64 (left out) and 128 (counted, run all the same, and every word the Move could write compared).
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{component, missile_turret, thread_state, turret, weapon};
use x4::{Address, Row, gate, image, tls};

use super::batch;
use super::guns::charges;
use super::x4_needs as n;
use crate::determinism::physics::hit_native::access_read;
use crate::perf::ab;

/// Left out.
pub(super) const LEAVE: u32 = 64;
/// Run and compared.
pub(super) const PROVE: u32 = 128;
/// A gun's state: at rest.
pub(super) const REST: u32 = 1 << 21;
/// A gun's state, from this bit on (four): what stirs it (`Stir` + 1).
const STIR: u32 = 22;

/// The first thing found that X4's Move would do for a gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(super) enum Stir {
    /// It has a shoot controller.
    Controller = 0,
    /// It fires, or its firing ends.
    Firing = 1,
    /// It aims.
    Aiming = 2,
    /// It has a physics body, which follows its pose.
    Body = 3,
    /// Its movement controller moves it.
    Mover = 4,
    /// It has children, which have Moves of their own.
    Children = 5,
    /// A timeline of its other two lists runs.
    Sets = 6,
    /// It is on its way out of the world.
    Dying = 7,
    /// Its joints turn back to their places.
    Joints = 8,
    /// An animation goes on to another stage.
    Stage = 9,
    /// Its glow changes.
    Glow = 10,
    /// An effect of its ship is over: the ship's question whether its guns are jammed drops it.
    Effect = 11,
    /// A gun of a player's ship: our own hooks act in its Move.
    Player = 12,
    /// Nothing but that its bullet charges: it never starts on a worker, so nothing would prove it.
    Charge = 13,
}

/// Every Stir.
const STIRS: usize = 14;
/// Their field names.
const NAMES: [&str; STIRS] = [
    "fg_s_ctrl",
    "fg_s_fire",
    "fg_s_aim",
    "fg_s_body",
    "fg_s_mover",
    "fg_s_kids",
    "fg_s_sets",
    "fg_s_dying",
    "fg_s_joints",
    "fg_s_stage",
    "fg_s_glow",
    "fg_s_effect",
    "fg_s_player",
    "fg_s_charge",
];

/// 1: every gun's vtable is as `stir` takes it.
static ALLOWED: AtomicU32 = AtomicU32::new(0);
/// LEAVE and PROVE of this step (0: nobody looks).
static ASKED: AtomicU32 = AtomicU32::new(0);
/// Guns at rest.
static RESTING: AtomicU64 = AtomicU64::new(0);
/// Guns at rest that were not listed, left out in the walk itself (`guns::rests_in_walk`): each PC's own.
static IN_WALK: AtomicU64 = AtomicU64::new(0);
/// Of an owned sector's batch: turrets at rest that were left out on their helper (`guns::rests_on_helper`): each PC's own.
static ON_HELPER: AtomicU64 = AtomicU64::new(0);
/// Places for the turrets a helper would have left out while they are proved.
const EARLY_ROOM: usize = 1 << 14;
/// PROVE: those turrets (`early_mark`), each at the place its address gives; 0: none.
static EARLY: [AtomicU64; EARLY_ROOM] = [const { AtomicU64::new(0) }; EARLY_ROOM];
/// Of them, how many were at rest in their turn, and how many were not any more. The ship's zone check and the refresh of its
/// attention run between the two (READING, share-rig): a ship that comes nearer may stir its turret there, and that one
/// would move one step later, on this PC alone, which tells the others what it did. Any other cause is a fault.
static EARLY_RESTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The first that was not: its step, and what stirred it (`Stir`, from 1).
static EARLY_FIRST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The others, by what stirs them first.
static STIRRED: [AtomicU64; STIRS] = [const { AtomicU64::new(0) }; STIRS];
/// PROVE: Moves and tails that changed nothing, and that changed something.
static PROVED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The first that did: step, gun, word (`Picture`; `RANDOM` a random draw, `REACHED` something beyond the gun).
static FIRST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// The install: whether the guns' vtables are as `stir` takes them.
pub(super) fn allow(allowed: bool) {
    ALLOWED.store(u32::from(allowed), Relaxed);
}

/// Before the walk: `value` = X4MP_FIGHT_GUNS.
pub(super) fn before(value: u32) {
    let looks = ALLOWED.load(Relaxed) != 0 && ab::on(ab::Change::GunsRest);
    ASKED.store(if looks { value & (LEAVE | PROVE) } else { 0 }, Relaxed);
}

/// Every gun that is at rest runs all the same.
pub(super) fn proves() -> bool {
    ASKED.load(Relaxed) & PROVE != 0
}

/// Part 1, any participant: the gun's state bits after a look at it (0: nobody asked).
pub(super) fn look(gun: Address) -> u32 {
    if ASKED.load(Relaxed) == 0 {
        return 0;
    }
    let Some(now) = tls::block_load::<f64>(thread_state::GAME_TIME) else { return 0 };
    match stir(gun, now) {
        None => REST,
        Some(stir) => (stir as u32 + 1) << STIR,
    }
}

/// Any thread: a gun that was not listed is at rest.
pub(super) fn count_in_walk() {
    IN_WALK.fetch_add(1, Relaxed);
}

/// A helper of an owned sector's batch: a turret at rest was left out.
pub(super) fn count_on_helper() {
    ON_HELPER.fetch_add(1, Relaxed);
}

/// Where a turret stands in `EARLY`.
fn early_place(gun: Address) -> &'static AtomicU64 {
    &EARLY[batch::mix(gun.value() as u64) as usize % EARLY_ROOM]
}

/// The step of the proof's marks.
fn early_step() -> u64 {
    if cfg!(test) { 0 } else { gate::tick() } // a unit test has no gate
}

/// A turret in this step: one that is gone before its turn is not taken for a later one at its address.
fn early_mark(gun: Address) -> u64 {
    gun.value() as u64 | early_step() << 48
}

/// PROVE, a helper: this turret would have been left out. Two at one place: the later one is compared alone.
pub(super) fn note_early(gun: Address) {
    early_place(gun).store(early_mark(gun), Relaxed);
}

/// PROVE, the frame thread, in the turn of `gun`, where the look says `seen`: whether a helper that would have left it out
/// was right.
pub(super) fn compare_early(gun: Address, seen: u32) {
    if early_place(gun).compare_exchange(early_mark(gun), 0, Relaxed, Relaxed).is_err() {
        return;
    }
    let is_stirred = seen & REST == 0;
    if EARLY_RESTS[usize::from(is_stirred)].fetch_add(1, Relaxed) == 0 && is_stirred {
        EARLY_FIRST[0].store(early_step(), Relaxed);
        EARLY_FIRST[1].store(u64::from(seen >> STIR), Relaxed);
    }
}

/// Main thread, part 2: count a gun's state.
pub(super) fn count(state: u32) {
    let add = |sum: &AtomicU64| sum.store(sum.load(Relaxed) + 1, Relaxed);
    if state & REST != 0 {
        add(&RESTING);
    } else if let Some(stirred) = STIRRED.get((state >> STIR & 15).wrapping_sub(1) as usize) {
        add(stirred);
    }
}

/// The table of an object's virtual functions.
fn table(object: Address) -> Address {
    object.load_plain::<Address>()
}

/// The stage X4's sample of a timeline gives at time `now`; None: the sample would move the timeline on to its next
/// state. The sample's own note of what it gave (SAMPLED, SAMPLED_AT) only saves it the way next time.
fn stage(timeline: Address, now: f64) -> Option<usize> {
    let word = |offset: usize| timeline.offset(offset).load_plain::<usize>();
    let time = |offset: usize| timeline.offset(offset).load_plain::<f64>();
    let start = time(n::STARTS);
    if start.is_nan() || now < start {
        return Some(word(n::BEFORE_START));
    }
    if (now - time(n::SAMPLED_AT)).abs() < 1e-8 {
        return Some(word(n::SAMPLED));
    }
    let count = word(n::STAGE_COUNT);
    let list =
        if word(n::STAGE_ROOM) == n::ROOM_INSIDE { timeline.value() + n::STAGES } else { word(n::STAGES) };
    if count > n::MOST_STAGES {
        return None;
    }
    let (mut end, mut last) = (start, word(n::BEFORE_START));
    for i in 0..count {
        last = Address::new(list + i * size_of::<usize>()).load_plain();
        end += f64::from(Address::new(last + n::STAGE_LENGTH).load_plain::<f32>());
        if now < end {
            return Some(last);
        }
    }
    let unit = Address::new(word(n::UNIT));
    let over = unit.is_null()
        || table(unit) == image::address(n::SEQUENCE_UNIT)
            && unit.offset(n::UNIT_NEXT).load_plain::<usize>() == 0;
    over.then_some(last)
}

/// A timeline of the first list whose update does nothing at time `now`.
fn still(timeline: Address, now: f64) -> bool {
    timeline.offset(n::TIMELINE_FLAGS).load_plain::<u8>() & n::RUNS == 0
        || stage(timeline, now) == Some(timeline.offset(n::SHOWN_STAGE).load_plain::<usize>())
}

/// Every `stride` bytes between the two pointers at `ends`.
fn entries(block: Address, ends: [usize; 2], stride: usize) -> impl Iterator<Item = Address> {
    let [first, end] = ends.map(|k| block.offset(k).load_plain::<usize>());
    (first..end).step_by(stride).map(Address::new)
}

/// The gun is a turret.
pub(super) fn is_turret(gun: Address) -> bool {
    [turret::global::VTABLE.rva, missile_turret::global::VTABLE.rva]
        .iter()
        .any(|&rva| image::address(rva) == table(gun))
}

/// A gun that is no turret asks its ship whether its guns are jammed: that drops the ship's effects that are over.
fn effect_over(gun: Address, now: f64) -> bool {
    if gun.offset(component::ATTENTION.offset).load_plain::<i32>() < n::ASKS_ITS_SHIP || is_turret(gun) {
        return false;
    }
    let parent = |object: Address| object.offset(component::PARENT.offset).load_plain::<Address>();
    let up = |mut object: Address, class: u32| {
        while !object.is_null() {
            let is = table(object).offset(component::slot::IS_CLASS.offset()).load_plain::<Address>();
            if is.as_c_fn::<extern "C" fn(usize, u32) -> u8>().expect("IsClass")(object.value(), class) != 0 {
                break;
            }
            object = parent(object);
        }
        object
    };
    let over = |object: Address| {
        let map = if object.is_null() { object } else { object.offset(n::EFFECTS).load_plain::<Address>() };
        !map.is_null() && map.offset(n::NEXT_OVER).load_plain::<f64>() <= now
    };
    let ship = up(parent(gun), n::SHIP);
    over(ship) || over(up(ship, n::HOLDER))
}

/// The first thing X4's Move would do for this gun at time `now`; None: nothing. Read from Weapon::Move and what it
/// calls: without a controller the decision ends at once and nothing of target, heat and sound is asked; StopAiming works
/// for turned joints and an aim only; the tail (Destructible, Positional) follows the pose with a body, steps the
/// movement controller, the three lists of timelines, the glow, the children. A gun has no navigation mesh and no limbs
/// to place (`allow`).
fn stir(gun: Address, now: f64) -> Option<Stir> {
    let held = |offset: usize| gun.offset(offset).load_plain::<Address>();
    let set = |offset: usize| gun.offset(offset).load_plain::<u8>() != 0;
    if !held(weapon::SHOOT_CONTROLLER).is_null() {
        return Some(Stir::Controller);
    }
    if set(weapon::IS_FIRING) || set(n::FIRING_ENDS) {
        return Some(Stir::Firing);
    }
    if set(n::AIMING) {
        return Some(Stir::Aiming);
    }
    if !held(n::HAS_BODY).is_null() {
        return Some(Stir::Body);
    }
    match super::guns::company(gun) {
        0 => {}
        1 => return Some(Stir::Mover),
        2 => return Some(Stir::Children),
        _ => return Some(Stir::Sets),
    }
    if gun.offset(component::CREATION_MODE).load_plain::<u32>() != 0 {
        return Some(Stir::Dying);
    }
    let animations = held(n::ANIMATIONS);
    if !animations.is_null()
        && let Some(stir) = animated(gun, animations, now)
    {
        return Some(stir);
    }
    let bullet = gun.offset(n::BULLET_MACRO).load_plain::<usize>();
    if effect_over(gun, now) {
        return Some(Stir::Effect);
    }
    if access_read::slot_of(gun) != 0 {
        return Some(Stir::Player);
    }
    (bullet != 0 && charges(bullet)).then_some(Stir::Charge)
}

/// `stir`, for its animations.
fn animated(gun: Address, animations: Address, now: f64) -> Option<Stir> {
    let skeleton = animations.offset(n::SKELETON).load_plain::<Address>();
    if !skeleton.is_null() && skeleton.offset(n::IN_PLACE).load_plain::<u8>() == 0 {
        return Some(Stir::Joints);
    }
    let runs = |set: Address| set.offset(n::THIRD_FLAGS).load_plain::<u8>() & n::RUNS != 0;
    if entries(animations, n::THIRD_TIMELINES, n::THIRD_STRIDE).any(runs) {
        return Some(Stir::Sets);
    }
    if !entries(animations, n::TIMELINES, n::TIMELINE_STRIDE).all(|timeline| still(timeline, now)) {
        return Some(Stir::Stage);
    }
    let unarmed = gun.offset(n::BULLET_MACRO).load_plain::<usize>() == 0;
    let dark = gun.offset(n::GLOW_STATE).load_plain::<u32>() == n::GLOW_OFF;
    let steady = animations.offset(n::GLOW).load_plain::<f32>().to_bits() == 1.0f32.to_bits();
    (dark || !steady || unarmed).then_some(Stir::Glow)
}

/// Words of the gun itself.
const GUN_WORDS: usize = n::GUN_BYTES / 8;
/// Words of its animations' block.
const BLOCK_WORDS: usize = n::ANIMATIONS_BYTES / 8;
/// Words of a timeline.
const LINE_WORDS: usize = n::TIMELINE_STRIDE / 8;
/// Timelines looked at one by one.
const LINES: usize = 12;
/// Words of a Picture: the gun, its animations, their timelines, one sum over its joints.
const WORDS: usize = GUN_WORDS + BLOCK_WORDS + LINES * LINE_WORDS + 1;
/// Instead of a word: a random draw.
const RANDOM: u64 = 9_000;
/// Instead of a word: something beyond the gun (an event, a note, a sound).
const REACHED: u64 = 9_001;

/// Everything of a gun its Move could write, but two things: who holds the gun (its reference word, which any thread may
/// change) and the samples' own notes (`stage`).
pub(super) struct Picture([u64; WORDS]);

impl Picture {
    /// Now.
    pub(super) fn of(gun: Address) -> Self {
        let mut words = [0u64; WORDS];
        let read = |at: Address, word: usize| at.offset(word * 8).load_plain::<u64>();
        for (i, word) in words.iter_mut().take(GUN_WORDS).enumerate() {
            if i * 8 != component::REFERENCE_COUNT {
                *word = read(gun, i);
            }
        }
        let animations = gun.offset(n::ANIMATIONS).load_plain::<Address>();
        if animations.is_null() {
            return Self(words);
        }
        for i in 0..BLOCK_WORDS {
            words[GUN_WORDS + i] = read(animations, i);
        }
        for (k, line) in entries(animations, n::TIMELINES, n::TIMELINE_STRIDE).take(LINES).enumerate() {
            for i in (0..LINE_WORDS).filter(|i| ![n::SAMPLED, n::SAMPLED_AT].contains(&(i * 8))) {
                words[GUN_WORDS + BLOCK_WORDS + k * LINE_WORDS + i] = read(line, i);
            }
        }
        let skeleton = animations.offset(n::SKELETON).load_plain::<Address>();
        if !skeleton.is_null() {
            let ends = [n::JOINT_GROUPS, n::JOINT_GROUPS + 8];
            words[WORDS - 1] = entries(skeleton, ends, n::GROUP_STRIDE)
                .flat_map(|group| entries(group, [0, 8], n::JOINT_STRIDE))
                .flat_map(|joint| (0..n::JOINT_STRIDE / 8).map(move |i| read(joint, i)))
                .fold(u64::from(skeleton.offset(n::IN_PLACE).load_plain::<u8>()), |sum, word| {
                    batch::mix(sum ^ word)
                });
        }
        Self(words)
    }

    /// The first word that is another one in `now`.
    fn difference(&self, now: &Self) -> Option<u64> {
        self.0.iter().zip(&now.0).position(|(a, b)| a != b).map(|i| i as u64)
    }
}

/// PROVE: `run` (a Move, or its tail) of a gun at rest; `reached` tells afterwards whether it wanted to reach beyond the
/// gun. Any participant.
pub(super) fn prove(gun: Address, key: u64, run: impl FnOnce(), reached: impl FnOnce() -> bool) {
    let (word, before) = (tls::random_word(), Picture::of(gun));
    run();
    let changed = if tls::random_word() != word {
        Some(RANDOM)
    } else if reached() {
        Some(REACHED)
    } else {
        before.difference(&Picture::of(gun))
    };
    let Some(at) = changed else {
        PROVED[0].fetch_add(1, Relaxed);
        return;
    };
    if PROVED[1].fetch_add(1, Relaxed) == 0 {
        for (first, value) in FIRST.iter().zip([gate::tick(), key, at]) {
            first.store(value, Relaxed);
        }
    }
}

/// Fields fg_rest, fg_s_*, fg_proved*.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("fg_rest_allowed", u64::from(ALLOWED.load(Relaxed)));
    row.u64("fg_rest", RESTING.load(Relaxed));
    row.u64("fg_rest_walk", IN_WALK.load(Relaxed));
    row.u64("fg_rest_helper", ON_HELPER.load(Relaxed));
    for (name, stirred) in NAMES.iter().zip(&STIRRED) {
        row.u64(name, stirred.load(Relaxed));
    }
    if PROVED.iter().any(|count| count.load(Relaxed) != 0) {
        row.u64("fg_proved", PROVED[0].load(Relaxed));
        row.u64("fg_proved_wrong", PROVED[1].load(Relaxed));
        row.u64("fg_early", EARLY_RESTS[0].load(Relaxed));
        row.u64("fg_early_wrong", EARLY_RESTS[1].load(Relaxed));
        row.u64("fg_early_tick", EARLY_FIRST[0].load(Relaxed));
        row.u64("fg_early_stir", EARLY_FIRST[1].load(Relaxed));
        for (name, first) in ["fg_wrong_tick", "fg_wrong_gun", "fg_wrong_word"].iter().zip(&FIRST) {
            row.u64(name, first.load(Relaxed));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block of X4's memory.
    struct Block([u64; 128]);

    impl Block {
        /// Empty.
        fn new() -> Self {
            Self([0; 128])
        }

        /// The word at byte `offset` (a multiple of 8).
        fn set(&mut self, offset: usize, value: u64) -> &mut Self {
            self.0[offset / 8] = value;
            self
        }

        /// Where it is.
        fn at(&self) -> Address {
            Address::new(self.0.as_ptr() as usize)
        }
    }

    /// A stage of `length` seconds.
    fn stage_of(length: f32) -> Block {
        let mut stage = Block::new();
        stage.set(n::STAGE_LENGTH, u64::from(length.to_bits()));
        stage
    }

    /// A timeline that started at 10 s with two stages, 1 s and 2 s, and showed the second one last.
    fn timeline(first: &Block, second: &Block) -> Block {
        let mut line = Block::new();
        line.set(n::STARTS, 10.0f64.to_bits()).set(n::SAMPLED_AT, (-1.0f64).to_bits());
        line.set(n::STAGE_ROOM, n::ROOM_INSIDE as u64).set(n::STAGE_COUNT, 2);
        line.set(n::STAGES, first.at().value() as u64).set(n::STAGES + 8, second.at().value() as u64);
        line.set(n::SHOWN_STAGE, second.at().value() as u64).set(n::TIMELINE_FLAGS, u64::from(n::RUNS));
        line
    }

    /// As X4's sample: before the start, in each stage, behind the last one.
    #[test]
    fn a_timelines_stage() {
        let (first, second) = (stage_of(1.0), stage_of(2.0));
        let mut line = timeline(&first, &second);
        line.set(n::BEFORE_START, 7);
        let at = |now: f64| stage(line.at(), now);
        let (one, two) = (Some(first.at().value()), Some(second.at().value()));
        assert_eq!(
            [at(9.0), at(10.0), at(10.9), at(11.0), at(12.9), at(13.0)],
            [Some(7), one, one, two, two, two]
        );
    }

    /// Only a stage that has not been shown yet stirs a gun, and only on a timeline that runs.
    #[test]
    fn a_still_timeline() {
        let (first, second) = (stage_of(1.0), stage_of(2.0));
        let mut line = timeline(&first, &second);
        assert!(!still(line.at(), 10.5) && still(line.at(), 11.5) && still(line.at(), 99.0));
        line.set(n::TIMELINE_FLAGS, 0);
        assert!(still(line.at(), 10.5));
    }

    /// Each word that speaks against rest is found, before any function of X4's is asked.
    #[test]
    fn what_stirs_a_gun() {
        let of = |offset: usize, value: u64| {
            let mut gun = Block::new();
            gun.set(offset & !7, value << (offset % 8 * 8));
            stir(gun.at(), 1.0)
        };
        assert_eq!(of(weapon::SHOOT_CONTROLLER, 1), Some(Stir::Controller));
        assert_eq!(of(weapon::IS_FIRING, 1), Some(Stir::Firing));
        assert_eq!(of(n::FIRING_ENDS, 1), Some(Stir::Firing));
        assert_eq!(of(n::AIMING, 1), Some(Stir::Aiming));
        assert_eq!(of(n::HAS_BODY, 1), Some(Stir::Body));
        assert_eq!(of(component::CREATION_MODE, 2), Some(Stir::Dying));
        let mut animations = Block::new();
        let mut skeleton = Block::new();
        animations.set(n::SKELETON, skeleton.at().value() as u64);
        assert_eq!(of(n::ANIMATIONS, animations.at().value() as u64), Some(Stir::Joints));
        skeleton.set(n::IN_PLACE, 1);
        animations.set(n::SKELETON, skeleton.at().value() as u64);
        assert_eq!(of(n::ANIMATIONS, animations.at().value() as u64), Some(Stir::Glow)); // its glow is not 1
    }

    /// The proof sees a changed word, and not who holds the gun.
    #[test]
    fn a_picture_of_a_gun() {
        let mut gun = Block::new();
        let before = Picture::of(gun.at());
        gun.set(component::REFERENCE_COUNT, 5);
        assert_eq!(before.difference(&Picture::of(gun.at())), None);
        gun.set(weapon::MAGAZINE, 5);
        assert_eq!(before.difference(&Picture::of(gun.at())), Some(weapon::MAGAZINE as u64 / 8));
    }

    #[test]
    fn a_turret_left_out_early_is_compared_once() {
        let counts = || [0, 1].map(|at: usize| EARLY_RESTS[at].load(Relaxed));
        let [one, other] = [0x7_1000, 0x7_2000].map(Address::new);
        let before = counts();
        note_early(one);
        compare_early(other, REST); // nobody said anything of it
        assert_eq!(counts(), before);
        compare_early(one, REST);
        compare_early(one, REST);
        assert_eq!(counts(), [before[0] + 1, before[1]]);
        note_early(one);
        compare_early(one, (Stir::Body as u32 + 1) << STIR);
        assert_eq!(counts(), [before[0] + 1, before[1] + 1]);
        assert_eq!(EARLY_FIRST[1].load(Relaxed), Stir::Body as u64 + 1);
    }
}

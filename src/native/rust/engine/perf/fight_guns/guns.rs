//! The guns. In the galaxy's walk a weapon's Move only lists the weapon (any thread). After the walk, every pose of the
//! step final, the list is sorted by the session's keys and worked in two parts:
//! 1. parallel: each weapon runs X4's own Move on a worker with a random word keyed by weapon and step. Where it would
//!    reach beyond the weapon and its controller (fire, an event, a listener, a target let go) our stub abandons it and
//!    the weapon is due for part 2; a finished decision is kept for it.
//! 2. serial, in the order of the keys, main thread: a due weapon runs X4's Move through its usual entry (its decision answered
//!    from the record); a quiet one gets what was held back: its note in the player's target map and the tail of its
//!    Move (physics body, animation).
//!
//! What a weapon does depends on its own state and the poses after the walk: never on a worker count or a clock.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Relaxed, Release},
};

use x4::c::Opaque;
use x4::data::{component, thread_state, weapon};
use x4::hook::Code;
use x4::{Address, Cell, Row, gate, image, patch, registry, tls};

use crate::determinism::physics::hit_native::access_read;
use crate::perf::ab::{self, Change};
use crate::perf::fight_move::{batch::participating, owned};

use super::batch::{self, Batch, CAP, Part};
use super::escape::{self, Page};
use super::{aim_trace, hooks, listeners, noticed, rest, x4_needs as n};

/// X4's Move of a weapon.
type Move = extern "C" fn(Opaque);
/// The decision.
type Decision = extern "C" fn(usize, usize) -> u8;
/// StopFiring, StopAiming, Destructible::Move.
type One = extern "C" fn(usize);
/// NoteTarget(controller, runtime ID).
type Note = extern "C" fn(usize, usize);
/// Fire(weapon, time, 0).
type Fire = extern "C" fn(usize, f64, usize);
/// AimAt.
type AimAt = extern "C" fn(usize, usize, usize, usize);
/// A controller's DropTarget(controller, weapon, target).
type LetGo = extern "C" fn(usize, usize, usize) -> usize;
/// A macro's data block.
pub(super) type Data = extern "C" fn(usize) -> usize;
/// A controller's word on what the line of fire met (`n::RULE_SLOT`).
type Rule = extern "C" fn(usize, usize, usize, usize, u8) -> u32;

/// Seed domain of a weapon's part 1 and of a due Turret's Move.
const DOMAIN: u64 = 0x4647_5f47_554e_5331;

/// Decision recorded.
const DECIDED: u32 = 2;
/// The recorded decision: shoot.
const SHOOT: u32 = 4;
/// The recorded out byte.
const AIMABLE: u32 = 8;
/// A note for the player's target map is held back.
const NOTED: u32 = 16;
/// The Move's tail is held back.
const TAIL: u32 = 32;
/// The reload sound's start is held back.
const SOUND_ON: u32 = 64;
/// Its stop is held back.
const SOUND_OFF: u32 = 128;
/// The Move itself is over, its tail at work on the worker.
const IN_TAIL: u32 = 1 << 16;
/// Of the tail, Positional::Move is done: at most the physics body is left.
const MOVED: u32 = 1 << 17;

/// Why a weapon is due in part 2.
#[derive(Clone, Copy)]
#[repr(usize)]
enum Why {
    /// A controller of the players' or one we have not read.
    Controller = 0,
    /// A charging weapon.
    Charge = 1,
    /// Its target is gone.
    Stale = 2,
    /// The same weapon twice in the list.
    Twice = 3,
    /// It fires now (a missile kind: it wants to).
    Shoot = 4,
    /// A missile kind with a shot in progress.
    Firing = 5,
    /// It stops firing.
    Stop = 6,
    /// It starts aiming.
    Aim = 7,
    /// It stops aiming.
    Rest = 8,
    /// It lets a target go.
    Drop = 9,
    /// A gun of a player's ship: our aim and trigger hooks act on the main thread.
    Player = 10,
    /// An animation goes on to its next state under its samples (listeners).
    Animation = 11,
    /// An effect of its ship is over (the lookup drops it from the ship's map).
    Prune = 12,
    /// A continuous shot heats it.
    Heat = 13,
}

/// Field names of the reasons.
const REASONS: [&str; batch::REASONS] = [
    "fg_w_ctrl",
    "fg_w_charge",
    "fg_w_stale",
    "fg_w_twice",
    "fg_w_shoot",
    "fg_w_firing",
    "fg_w_stop",
    "fg_w_aim",
    "fg_w_rest",
    "fg_w_drop",
    "fg_w_player",
    "fg_w_anim",
    "fg_w_prune",
    "fg_w_heat",
];

/// The step's weapons.
static GUNS: Batch = Batch::new(DOMAIN, batch::portable);
/// A held-back note: controller, target's runtime ID.
static NOTES: Cell<[(usize, usize); CAP]> = Cell::new([(0, 0); CAP]);
/// The magazine (FILLED, ROUNDS) as the recorded decision left it.
static MAGAZINE: Cell<[(u64, u32); CAP]> = Cell::new([(0, 0); CAP]);
/// 1 verify, 2 on.
static MODE: AtomicU32 = AtomicU32::new(0);
/// The Move entries we hold (bits).
static ENTRIES: Cell<u32> = Cell::new(0);
/// The controller entries we hold (bits).
static DROPS: Cell<u32> = Cell::new(0);
/// And their rulings' entries.
static RULES: Cell<u32> = Cell::new(0);
/// The re-routed sites (bits).
static ROUTED: Cell<u32> = Cell::new(0);

/// Due weapons whose decision came from the record.
static ANSWERED: AtomicU64 = AtomicU64::new(0);
/// 1: a tail that only touches its weapon runs on the worker too.
static TAILS_ON: AtomicU32 = AtomicU32::new(0);
/// From this bit on (three): why the tail did not run on the worker (`company`; 4 not asked for).
const COMPANY: u32 = 18;
/// Tails left to part 2 because of a movement controller, children, a running timeline of the second list.
static LEFT: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Tails given in part 2 (quiet weapons), and of them those with a physics body / with animations / where only the body
/// was left.
static TAILS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// Tails done on the workers but for the body.
static MOVED_THERE: AtomicU64 = AtomicU64::new(0);
/// Notes given in part 2.
static NOTES_GIVEN: AtomicU64 = AtomicU64::new(0);
/// Verify: decisions equal / different, and the first difference (step, then weapon).
static SAME: AtomicU64 = AtomicU64::new(0);
/// See SAME.
static DIFFERENT: AtomicU64 = AtomicU64::new(0);
/// See SAME.
static FIRST_DIFFERENT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// X4's function at a 9.00 RVA.
pub(super) fn game<F: x4::facts::CFn>(rva: u32) -> F {
    image::address(rva).as_c_fn::<F>().expect("fight_guns function")
}

/// A weapon's Move was called (any thread): true when it is only listed now, or has nothing to do.
pub(crate) fn list(object: Opaque) -> bool {
    GUNS.list(object)
        || GUNS.is_open() && if participating() { rests_on_helper(object) } else { rests_in_walk(object) }
}

/// A weapon that is not listed moves in the walk: nearly always one of a sector this PC alone works out
/// (`sector_owner::local::stays_in_walk`). At rest it is left out here as part 1 leaves out a listed one, in its own place
/// of the walk, where X4's Move would change nothing either. MEASURED on kit 0499 (busy save, sectors shared by `near`):
/// 1,500 guns a step, 1,400 of them at rest, were listed until the sectors had owners, and 3 from then on: all others ran
/// X4's whole Move on the frame thread.
///
/// Not asked for a gun whose ship moves in a batch (`fight_move`, X4MP_SECTOR_HELPERS): X4's Move is put off there at its entry,
/// so `prove` would compare a gun that has not moved, and the look reads the effects of what the ship is docked at, which may
/// be moving on another helper. Behind the batch each such Move comes here again, on the frame thread, but for the turrets
/// `rests_on_helper` left out.
fn rests_in_walk(object: Opaque) -> bool {
    let gun = Address::new(object.value());
    let seen = rest::look(gun);
    if rest::proves() {
        rest::compare_early(gun, seen);
    }
    if seen & rest::REST == 0 {
        return false;
    }
    if rest::proves() {
        rest::prove(gun, batch::portable(gun), || weapon::function::MOVE.as_c_fn::<Move>()(object), || false);
    }
    rest::count_in_walk();
    true
}

/// A turret of a ship or a station that moves in the batch of an owned sector: at rest it is left out on its helper, and the
/// frame thread has one call less behind the batch. MEASURED on kit 0506 (oh3-rate, X4MP_SECTOR_HELPERS=3, player 2, test
/// machine with other games on it): 2,794 calls a step ran there, 2.6 ms. That most of them are guns at rest is INFERENCE
/// from their number, 2,100 a step (`fg_rest_walk`); `sown_oh_kinds` counts and times them by kind.
///
/// The look reads the turret and what is its own alone, and its ship moves on this very helper. A gun that is no turret may
/// ask the ship it is on, and that one's dock, for effects: it waits as before. Between here and the turret's turn only its own
/// ship's zone check and attention can stir it (READING, share-rig): then it moves one step later, on this PC alone. With
/// `prove` each one waits all the same and is looked at again in its turn (`fg_early_wrong`, and what stirred the first).
fn rests_on_helper(object: Opaque) -> bool {
    if owned::sector() == 0 || !ab::on(Change::GunsEarly) {
        return false;
    }
    let gun = Address::new(object.value());
    if !rest::is_turret(gun) || rest::look(gun) & rest::REST == 0 {
        return false;
    }
    if rest::proves() {
        rest::note_early(gun);
        return false;
    }
    rest::count_on_helper();
    true
}

/// C's weapon hook asks first.
extern "C" fn listed(object: Opaque) -> i32 {
    i32::from(list(object))
}

/// The Move of the entries we hold.
extern "C" fn weapon_move(object: Opaque) {
    if !list(object) {
        weapon::function::MOVE.as_c_fn::<Move>()(object);
    }
}

/// Part 1 only: due for this reason, and out of X4's Move; the magazine as after the decision (the may-fire test,
/// asked again in part 2, refills only once a time). In the tail: only the tail is left for part 2.
fn abandon(i: usize, why: Why) {
    if GUNS.state(i) & IN_TAIL != 0 {
        GUNS.note(i, TAIL);
        escape::escape();
    }
    if GUNS.state(i) & DECIDED != 0 && MODE.load(Relaxed) == 2 {
        let gun = Address::new(GUNS.item(i).object);
        let (filled, rounds) = MAGAZINE.at(i);
        gun.offset(n::FILLED).store_plain(filled);
        gun.offset(n::ROUNDS).store_plain(rounds);
    }
    GUNS.abandon(i, why as usize);
}

/// The animation clock, any thread, before a sampled animation goes on to its next state: a weapon in part 1 leaves
/// that to part 2.
extern "C" fn animation_goes_on() {
    if let Some(i) = GUNS.mine(Part::Parallel) {
        abandon(i, Why::Animation);
    }
}

/// The decision's call site.
extern "C" fn decision(gun: usize, aimable: usize) -> u8 {
    let original = game::<Decision>(n::DECISION);
    if let Some(i) = GUNS.mine(Part::Parallel) {
        let shoot = original(gun, aimable) != 0;
        let at = Address::new(gun);
        let magazine = (at.offset(n::FILLED).load_plain::<u64>(), at.offset(n::ROUNDS).load_plain::<u32>());
        MAGAZINE.set_at(i, magazine);
        keep(i, shoot, aimable);
        let firing = at.offset(weapon::IS_FIRING).load_plain::<u8>() != 0;
        let table = at.load_plain::<Address>();
        if (shoot || firing) && n::PLAIN.iter().all(|&v| image::address(v) != table) {
            abandon(i, if shoot { Why::Shoot } else { Why::Firing });
        }
        return u8::from(shoot);
    }
    if let Some(i) = GUNS.mine(Part::Serial) {
        let state = GUNS.state(i);
        if state & DECIDED != 0 {
            let (shoot, out) = (u8::from(state & SHOOT != 0), u8::from(state & AIMABLE != 0));
            if MODE.load(Relaxed) == 2 {
                ANSWERED.fetch_add(1, Relaxed);
                if state & NOTED != 0 {
                    give_note(i);
                }
                Address::new(aimable).store_plain(out);
                return shoot;
            }
            let real = original(gun, aimable);
            compare(i, (shoot, out), (u8::from(real != 0), Address::new(aimable).load_plain::<u8>()));
            return real;
        }
    }
    original(gun, aimable)
}

/// Record a decision.
fn keep(i: usize, shoot: bool, aimable: usize) {
    let out = Address::new(aimable).load_plain::<u8>() != 0;
    GUNS.note(i, DECIDED | if shoot { SHOOT } else { 0 } | if out { AIMABLE } else { 0 });
}

/// Verify: the worker's decision against X4's serial one.
fn compare(i: usize, ours: (u8, u8), real: (u8, u8)) {
    if ours == real {
        SAME.fetch_add(1, Relaxed);
    } else if DIFFERENT.fetch_add(1, Relaxed) == 0 {
        FIRST_DIFFERENT[0].store(gate::tick(), Relaxed);
        FIRST_DIFFERENT[1].store(GUNS.item(i).key, Relaxed);
    }
}

/// The ruling's entry, with the guns' log alone: what the line of fire of a gun met, and X4's word on it.
extern "C" fn rule(controller: usize, met: usize, target: usize, ship: usize, along: u8) -> u32 {
    let word = game::<Rule>(n::RULE)(controller, met, target, ship, along);
    if let Some(i) = GUNS.mine(Part::Serial).or_else(|| GUNS.mine(Part::Parallel)) {
        aim_trace::ruled(i, GUNS.item(i).object, met, word, along);
    }
    word
}

/// The key of the gun this thread is at work with.
pub(super) fn at_work() -> Option<u64> {
    GUNS.mine(Part::Serial).or_else(|| GUNS.mine(Part::Parallel)).map(|i| GUNS.item(i).key)
}

/// StopFiring's call sites (two in Move, one in the decision: the target is in another sector, dropped).
extern "C" fn stop_firing(gun: usize) {
    if let Some(i) = GUNS.mine(Part::Parallel) {
        abandon(i, Why::Stop);
    }
    game::<One>(n::STOP_FIRING)(gun);
}

/// AimAt's call site: only the first call of an aim posts.
extern "C" fn aim_at(gun: usize, direction: usize, velocity: usize, flag: usize) {
    if let Some(i) = GUNS.mine(Part::Parallel)
        && Address::new(gun + n::AIMING).load_plain::<u8>() == 0
    {
        abandon(i, Why::Aim);
    }
    let serial = GUNS.mine(Part::Serial);
    if let Some(i) = serial.or_else(|| GUNS.mine(Part::Parallel)) {
        aim_trace::count(gun, GUNS.item(i).key);
        if aim_trace::on() {
            aim_trace::note(i, serial.is_some(), gun, direction, velocity);
        }
    }
    game::<AimAt>(n::AIM_AT)(gun, direction, velocity, flag);
}

/// StopAiming's call site: only the end of an aim posts.
extern "C" fn stop_aiming(gun: usize) {
    if let Some(i) = GUNS.mine(Part::Parallel)
        && Address::new(gun + n::AIMING).load_plain::<u8>() != 0
    {
        abandon(i, Why::Rest);
    }
    game::<One>(n::STOP_AIMING)(gun);
}

/// X4's own idle step of `gun`, which aims at nobody: joints that are not in their places turn on by the length of this
/// thread's step. false: it has a controller, or its aim has yet to end, which would be posted; nothing was done.
pub(crate) fn turns_home(gun: Address) -> bool {
    let is_idle = is_idle(gun);
    if is_idle {
        game::<One>(n::STOP_AIMING)(gun.value());
    }
    is_idle
}

/// `gun` aims at nobody, and has no aim that has yet to end.
pub(crate) fn is_idle(gun: Address) -> bool {
    gun.offset(weapon::SHOOT_CONTROLLER).load_plain::<Address>().is_null()
        && gun.offset(n::AIMING).load_plain::<u8>() == 0
}

/// The target note's call site: held back in part 1.
extern "C" fn note_target(controller: usize, target: usize) {
    if let Some(i) = GUNS.mine(Part::Parallel) {
        NOTES.set_at(i, (controller, target));
        GUNS.note(i, NOTED);
        return;
    }
    notes(controller, target);
}

/// X4's note, and the same for every other player who steers that target (`noticed`).
fn notes(controller: usize, target: usize) {
    noticed::for_all(controller, || game::<Note>(n::NOTE_TARGET)(controller, target));
}

/// A target note held back in part 1.
fn give_note(i: usize) {
    let (controller, target) = NOTES.at(i);
    NOTES_GIVEN.fetch_add(1, Relaxed);
    notes(controller, target);
}

/// The effect lookups' first call: nothing to drop, or not on a worker.
extern "C" fn prune(map: usize) {
    if GUNS.mine(Part::Parallel).is_some() || super::bullets::casting() {
        let next = Address::new(map + n::NEXT_OVER).load_plain::<f64>();
        if tls::block_load::<f64>(thread_state::GAME_TIME).is_some_and(|now| next > now) {
            return;
        }
        if let Some(i) = GUNS.mine(Part::Parallel) {
            abandon(i, Why::Prune);
        }
        super::bullets::leave_prune();
    }
    game::<One>(n::PRUNE)(map);
}

/// A continuous shot would start: the test's answer decides, the start is part 2's.
extern "C" fn still_cooling(gun: usize, time: f64) -> u8 {
    let cooling = game::<extern "C" fn(usize, f64) -> u8>(n::STILL_COOLING)(gun, time);
    if cooling == 0
        && let Some(i) = GUNS.mine(Part::Parallel)
    {
        abandon(i, Why::Shoot);
    }
    cooling
}

/// A continuous shot goes on: its heat is part 2's.
extern "C" fn shot_heat(gun: usize) -> i32 {
    if let Some(i) = GUNS.mine(Part::Parallel) {
        abandon(i, Why::Heat);
    }
    game::<extern "C" fn(usize) -> i32>(n::SHOT_HEAT)(gun)
}

/// The multiple-target aim stops listening to a target: held back in part 1.
extern "C" fn remove_listener(source: usize, listener: usize, event: u32) {
    if let Some(i) = GUNS.mine(Part::Parallel) {
        listeners::hold_back(i, source, listener, event);
        return;
    }
    game::<listeners::Remove>(n::REMOVE_LISTENER)(source, listener, event);
}

/// Fire's call sites.
extern "C" fn fire(gun: usize, time: f64, none: usize) {
    if let Some(i) = GUNS.mine(Part::Parallel) {
        abandon(i, Why::Shoot);
    }
    game::<Fire>(n::FIRE)(gun, time, none);
}

/// Entry `slot` of a weapon's vtable.
fn entry(gun: usize, slot: usize) -> Address {
    Address::new(gun).load_plain::<Address>().offset(slot).load_plain::<Address>()
}

/// The weapon's `slot` function.
fn call_slot(gun: usize, slot: usize) {
    entry(gun, slot).as_c_fn::<One>().expect("weapon entry")(gun);
}

/// The reload sound's start: in part 1 held back when it would play.
extern "C" fn sound_start(gun: usize) {
    if let Some(i) = GUNS.mine(Part::Parallel) {
        if Address::new(gun + n::SOUND).load_plain::<u32>() == 0 {
            let name = entry(gun, n::SOUND_NAME_SLOT).as_c_fn::<Data>().expect("weapon entry")(gun);
            if Address::new(name).load_plain::<u64>() != n::NO_NAME {
                GUNS.note(i, SOUND_ON);
            }
        }
        return;
    }
    call_slot(gun, n::SOUND_START_SLOT);
}

/// The reload sound's stop: in part 1 held back when one plays.
extern "C" fn sound_stop(gun: usize) {
    if let Some(i) = GUNS.mine(Part::Parallel) {
        if Address::new(gun + n::SOUND).load_plain::<u32>() != 0 {
            GUNS.note(i, SOUND_OFF);
        }
        return;
    }
    call_slot(gun, n::SOUND_STOP_SLOT);
}

/// What the tail would move besides the weapon: 0 nothing, 1 its movement controller (one that moves), 2 children, 3 a running timeline
/// of the second list.
pub(super) fn company(gun: Address) -> u32 {
    let held = |offset: usize| gun.offset(offset).load_plain::<Address>();
    let mover = held(n::MOVEMENT);
    if !mover.is_null() && entry(mover.value(), n::CONTROLLER_STEP) != image::address(n::NOTHING) {
        return 1;
    }
    let children = |&list: &usize| {
        let list = held(list);
        !list.is_null() && list.offset(n::CHILD_COUNT).load_plain::<u32>() != 0
    };
    if n::CHILDREN.iter().any(children) {
        return 2;
    }
    let animations = held(n::ANIMATIONS);
    if animations.is_null() {
        return 0;
    }
    let [first, end] = n::SECOND_TIMELINES.map(|k| animations.offset(k).load_plain::<usize>());
    let runs = |at: usize| Address::new(at + n::SECOND_FLAGS).load_plain::<u8>() & n::RUNS != 0;
    if (first..end).step_by(n::SECOND_STRIDE).any(runs) { 3 } else { 0 }
}

/// Weapon::Move's tail jump: in part 1 held back, or (TAILS_ON) done but for the physics body: other workers' rays read
/// the bodies.
extern "C" fn tail(gun: usize) {
    if let Some(i) = GUNS.mine(Part::Parallel) {
        let company = if TAILS_ON.load(Relaxed) != 0 { company(Address::new(gun)) } else { 4 };
        GUNS.note(i, company << COMPANY);
        if company == 0 {
            GUNS.note(i, IN_TAIL);
            game::<One>(n::POSITIONAL_MOVE)(gun);
            GUNS.note(i, MOVED);
            if Address::new(gun + n::HAS_BODY).load_plain::<usize>() == 0 {
                return;
            }
        }
        GUNS.note(i, TAIL);
        return;
    }
    game::<One>(n::DESTRUCTIBLE_MOVE)(gun);
}

/// Destructible::Move's tail jump, after the physics body: nothing more for a weapon moved in part 1.
extern "C" fn after_body(object: usize) {
    if GUNS.mine(Part::Serial).is_some_and(|i| GUNS.state(i) & MOVED != 0) {
        return;
    }
    game::<One>(n::POSITIONAL_MOVE)(object);
}

/// An animation timeline is in another stage than a step ago: its effects start on the main thread.
extern "C" fn new_stage(handle: usize) -> usize {
    if let Some(i) = GUNS.mine(Part::Parallel) {
        abandon(i, Why::Animation);
    }
    game::<Data>(n::DRIVEN)(handle)
}

/// A controller lets its target go (listeners of the target).
extern "C" fn drop_target<const V: usize>(controller: usize, gun: usize, target: usize) -> usize {
    if let Some(i) = GUNS.mine(Part::Parallel) {
        abandon(i, Why::Drop);
    }
    game::<LetGo>(n::DROP_TARGET[V])(controller, gun, target)
}

/// The stub of each `n::SITES` entry.
pub(super) fn stubs() -> [Code; n::SITES.len()] {
    [
        Code::of::<Decision>(decision),
        Code::of::<One>(stop_firing),
        Code::of::<One>(stop_firing),
        Code::of::<One>(stop_firing),
        Code::of::<AimAt>(aim_at),
        Code::of::<One>(stop_aiming),
        Code::of::<Note>(note_target),
        Code::of::<One>(tail),
        Code::of::<Fire>(fire),
        Code::of::<Fire>(fire),
        Code::of::<One>(sound_start),
        Code::of::<One>(sound_stop),
        Code::of::<One>(prune),
        Code::of::<One>(prune),
        Code::of::<One>(prune),
        Code::of::<One>(prune),
        Code::of::<One>(prune),
        Code::of::<One>(prune),
        Code::of::<One>(prune),
        Code::of::<One>(prune),
        Code::of::<One>(after_body),
        Code::of::<Data>(new_stage),
        Code::of::<extern "C" fn(usize, f64) -> u8>(still_cooling),
        Code::of::<extern "C" fn(usize) -> i32>(shot_heat),
        Code::of::<listeners::Remove>(remove_listener),
        Code::of::<listeners::Remove>(remove_listener),
        Code::of::<listeners::Remove>(remove_listener),
        Code::of::<listeners::Remove>(remove_listener),
        Code::of::<listeners::Remove>(remove_listener),
        Code::of::<listeners::Remove>(remove_listener),
    ]
}

/// Our DropTarget for controller vtable `v`.
fn drop_stub(v: usize) -> Address {
    let f: LetGo = match v {
        0 => drop_target::<0>,
        1 => drop_target::<1>,
        2 => drop_target::<2>,
        _ => drop_target::<3>,
    };
    Address::new(f as *const () as usize)
}

/// Whether a gun with this bullet charges or shows a charge. It never starts on a worker, so nothing would prove it at
/// rest either (rest.rs).
pub(super) fn charges(bullet: usize) -> bool {
    let data = Address::new(game::<Data>(n::MODE_DATA)(bullet));
    let defaults = Address::new(game::<Data>(n::BULLET_DEFAULTS)(bullet));
    data.offset(n::CHARGE_TIME).load_plain::<f64>() > 0.0
        || defaults.offset(n::CHARGE_EFFECT).load_plain::<f64>() > -0.9999
}

/// Why a weapon cannot start on a worker at all.
fn refused(gun: Address, i: usize) -> Option<Why> {
    if GUNS.twice(i) {
        return Some(Why::Twice);
    }
    if access_read::slot_of(gun) != 0 {
        return Some(Why::Player);
    }
    if charges(gun.offset(n::BULLET_MACRO).load_plain()) {
        return Some(Why::Charge);
    }
    let controller = gun.offset(weapon::SHOOT_CONTROLLER).load_plain::<Address>();
    if controller.is_null() {
        return None;
    }
    let table = controller.load_plain::<Address>();
    if n::CONTROLLERS.iter().all(|&v| image::address(v) != table) {
        return Some(Why::Controller);
    }
    let target = controller.offset(n::TARGET_ID).load_plain::<u64>();
    let gone = target != 0
        && registry::map().is_none_or(|map| registry::find_in(map, target, batch::FIND_MODE).is_none());
    // A dead target's last reference would free it on the worker.
    let dead = table == image::address(n::MULTIPLE) && {
        let last = controller.offset(n::LAST_TARGET).load_plain::<Address>();
        !last.is_null() && last.offset(component::CREATION_MODE).load_plain::<u32>() == n::DEAD
    };
    (gone || dead).then_some(Why::Stale)
}

/// Part 1 for one weapon.
fn work(k: usize, i: usize) {
    let object = GUNS.item(i).object;
    let gun = Address::new(object);
    GUNS.clear(i);
    let look = rest::look(gun);
    GUNS.note(i, look);
    if look & rest::REST != 0 && !rest::proves() {
        GUNS.note(i, batch::QUIET);
        return;
    }
    if let Some(why) = refused(gun, i) {
        GUNS.due(i, why as usize);
        return;
    }
    GUNS.turn(i, || {
        let run = || {
            if escape::run(k, weapon::function::MOVE.entry(), object, 0) || GUNS.state(i) & IN_TAIL != 0 {
                GUNS.note(i, batch::QUIET);
            }
        };
        if MODE.load(Relaxed) != 2 {
            rehearse(k, i, gun);
        } else if look & rest::REST != 0 {
            const HELD: u32 = NOTED | SOUND_ON | SOUND_OFF;
            let reached = || GUNS.state(i) & (batch::QUIET | HELD) != batch::QUIET;
            rest::prove(gun, GUNS.item(i).key, run, reached);
        } else {
            run();
        }
    });
}

/// Verify: the decision alone, the weapon's and the controller's own words put back after it.
fn rehearse(k: usize, i: usize, gun: Address) {
    /// Weapon words 0x2e0..0x370 and controller words 0x20..0x60, 0x80..0xa0 (its counted handles stay).
    const PARTS: [(bool, usize, usize); 3] = [(false, 0x2e0, 18), (true, 0x20, 8), (true, 0x80, 4)];
    let controller = gun.offset(weapon::SHOOT_CONTROLLER).load_plain::<Address>();
    let bullet = gun.offset(n::BULLET_MACRO).load_plain::<usize>();
    if controller.is_null()
        || bullet == 0
        || game::<extern "C" fn(usize) -> u8>(n::IS_FUNCTIONAL)(gun.value()) == 0
    {
        return;
    }
    let mut held = [[0u64; 18]; 3];
    let of = |own: bool| if own { controller } else { gun };
    for (words, (own, first, count)) in held.iter_mut().zip(PARTS) {
        for (w, word) in words.iter_mut().take(count).enumerate() {
            *word = of(own).offset(first + w * 8).load_plain();
        }
    }
    let out = Cell::new(1u8);
    // The site's stub is not passed (the decision is called itself): its result is stored by `decided`.
    ANSWERS.set_at(i, 0);
    let done =
        escape::run(k, Address::new(decided as *const () as usize), gun.value(), out.as_ptr() as usize);
    for (words, (own, first, count)) in held.iter().zip(PARTS) {
        for (w, &word) in words.iter().take(count).enumerate() {
            of(own).offset(first + w * 8).store_plain(word);
        }
    }
    if done {
        keep(i, ANSWERS.at(i) != 0, out.as_ptr() as usize);
    }
}

/// Verify: a rehearsed decision's answer.
static ANSWERS: Cell<[u8; CAP]> = Cell::new([0; CAP]);

/// Verify: the decision, its answer kept.
extern "C" fn decided(gun: usize, aimable: usize) {
    let answer = game::<Decision>(n::DECISION)(gun, aimable);
    if let Some(i) = GUNS.mine(Part::Parallel) {
        ANSWERS.set_at(i, answer);
    }
}

/// Part 1's jobs.
fn jobs(k: usize, first: usize, end: usize) {
    for i in first..end {
        work(k, i);
    }
}

/// Moved to the end on the worker, or at rest, and nothing held back: no more to do for this weapon.
fn over(state: u32) -> bool {
    const HELD: u32 = NOTED | TAIL | SOUND_ON | SOUND_OFF;
    rest::count(state);
    let done = state & batch::QUIET != 0 && state & (MOVED | rest::REST) != 0 && state & HELD == 0;
    MOVED_THERE.fetch_add(u64::from(done && state & MOVED != 0), Relaxed);
    done
}

/// What of a state is the same on every client: not who did the end of a quiet Move, nor whether it was done at all.
fn told(state: u32) -> u32 {
    let quiet = if state & (SHOOT | NOTED) == 0 { DECIDED | AIMABLE } else { 0 };
    state & 0xffff & !(TAIL | quiet)
}

/// Part 2 for one weapon; true: it was quiet.
fn finish(i: usize) -> bool {
    let object = GUNS.item(i).object;
    let state = GUNS.state(i);
    if state & batch::QUIET == 0 {
        GUNS.turn(i, || run_move(object));
        return false;
    }
    if state & NOTED != 0 {
        give_note(i);
    }
    if state & SOUND_ON != 0 {
        call_slot(object, n::SOUND_START_SLOT);
    }
    if state & SOUND_OFF != 0 {
        call_slot(object, n::SOUND_STOP_SLOT);
    }
    if state & TAIL != 0 {
        let has = |offset: usize| u64::from(Address::new(object + offset).load_plain::<usize>() != 0);
        TAILS[0].fetch_add(1, Relaxed);
        TAILS[1].fetch_add(has(n::BODY), Relaxed);
        TAILS[2].fetch_add(has(n::ANIMATIONS), Relaxed);
        TAILS[3].fetch_add(u64::from(state & MOVED != 0), Relaxed);
        if let Some(left) = LEFT.get((state >> COMPANY & 7).wrapping_sub(1) as usize) {
            left.fetch_add(1, Relaxed);
        }
        let tail = || game::<One>(n::DESTRUCTIBLE_MOVE)(object);
        GUNS.turn(i, || {
            if state & rest::REST != 0 {
                rest::prove(Address::new(object), GUNS.item(i).key, tail, || false);
            } else {
                tail();
            }
        });
    }
    MOVED_THERE.fetch_add(u64::from(state & MOVED != 0), Relaxed);
    true
}

/// The object's Move through its vtable: our usual hooks in it run.
pub(super) fn run_move(object: usize) {
    let entry = Address::new(object).load_plain::<Address>().offset(component::slot::MOVE.offset());
    entry.load_plain::<Address>().as_c_fn::<Move>().expect("Move")(Opaque::of_value(object));
}

/// Before the walk: weapons list themselves. `tails`: their Moves' ends on the workers too.
pub(super) fn before(tails: bool) {
    if MODE.load(Relaxed) != 0 {
        TAILS_ON.store(u32::from(tails), Relaxed);
        GUNS.open();
    }
}

/// Both parts of a step over: X4MP_FIGHT_GUNS_LOG's line.
pub(super) fn trace() {
    if MODE.load(Relaxed) == 2 && aim_trace::on() {
        aim_trace::give(&GUNS, gate::tick());
    }
}

/// After the walk: what is to be done.
pub(super) const SIDE: batch::Side =
    batch::Side { batch: &GUNS, jobs, joined: listeners::give, over, told, finish };

/// A site's bytes and how many of them count.
type Bytes = ([u8; 6], usize);

/// The bytes of site `i`: X4's and ours.
fn bytes(page: Page, i: usize) -> Option<(Bytes, Bytes)> {
    let (site, target, kind) = n::SITES[i];
    let at = image::address(site);
    let of = |to: Address| {
        let rel = patch::rel32(at, to);
        i32::try_from(rel).ok()?;
        let code = if kind == n::Kind::Jump { patch::jump_bytes(rel) } else { patch::call_bytes(rel) };
        let mut six = [0x90; 6];
        six[..5].copy_from_slice(&code);
        Some((six, if kind == n::Kind::Slot { 6 } else { 5 }))
    };
    let x4 = if kind == n::Kind::Slot {
        let entry = target.to_le_bytes();
        ([0xff, 0x90, entry[0], entry[1], entry[2], entry[3]], 6) // call [rax + entry]
    } else {
        of(image::address(target))?
    };
    Some((x4, of(escape::jump_at(page, i)?)?))
}

/// Site `i` holds `from`, now `to`.
fn swap_site(site: u32, from: &Bytes, to: &Bytes) -> bool {
    patch::cas_bytes(site, &from.0[..from.1], &to.0[..to.1])
}

/// Every site, controller entry and Turret Move entry holds X4's own value.
fn intact(page: Page) -> bool {
    (0..n::SITES.len()).all(|i| {
        image::mapped(n::SITES[i].0)
            && bytes(page, i).is_some_and(|((x4, len), _)| {
                image::address(n::SITES[i].0).read::<[u8; 6]>().is_some_and(|now| now[..len] == x4[..len])
            })
    }) && (0..n::CONTROLLERS.len()).all(|v| {
        image::mapped(n::CONTROLLERS[v])
            && drop_entry(v).read::<Address>() == Some(image::address(n::DROP_TARGET[v]))
    }) && (0..n::MOVE_ENTRIES.len())
        .all(|e| image::mapped(n::MOVE_ENTRIES[e]) && (e >= n::TURRETS || free(e)))
}

/// The guns of the vtable `table` answer no where the look at a gun at rest takes it for granted.
fn never(table: u32) -> bool {
    n::NEVER.iter().all(|&slot| {
        let answer = image::address(table).offset(slot).read::<Address>();
        answer.and_then(|code| code.read::<[u8; 3]>()) == Some(n::NO)
    })
}

/// Move entry `e` holds X4's own Move.
fn free(e: usize) -> bool {
    image::address(n::MOVE_ENTRIES[e]).read::<Address>() == Some(weapon::function::MOVE.entry())
}

/// Controller vtable `v`'s DropTarget entry.
fn drop_entry(v: usize) -> Address {
    image::address(n::CONTROLLERS[v]).offset(n::DROP_TARGET_SLOT)
}

/// Controller vtable `v`'s ruling entry.
fn rule_entry(v: usize) -> Address {
    image::address(n::CONTROLLERS[v]).offset(n::RULE_SLOT)
}

/// Frame thread, between two steps, the page ready: take every site or none. `mode` 1 verify, 2 on.
pub(super) fn install(page: Page, mode: u32) -> bool {
    if !intact(page) {
        return false;
    }
    rest::allow(n::MOVE_ENTRIES.iter().all(|&entry| never(entry - component::slot::MOVE.offset() as u32)));
    let Some(held) = patch::freeze() else { return false };
    let mut ok = true;
    for (i, &(site, _, _)) in n::SITES.iter().enumerate() {
        ok = ok && bytes(page, i).is_some_and(|(x4, ours)| swap_site(site, &x4, &ours));
        if ok {
            ROUTED.set(ROUTED.get() | (1 << i));
        }
    }
    held.thaw();
    let hook = Address::new(weapon_move as *const () as usize);
    for v in 0..n::CONTROLLERS.len() {
        ok = ok && patch::swap_entry(drop_entry(v), image::address(n::DROP_TARGET[v]), drop_stub(v));
        if ok {
            DROPS.set(DROPS.get() | (1 << v));
        }
        if aim_trace::on()
            && image::mapped(n::CONTROLLERS[v])
            && patch::swap_entry(
                rule_entry(v),
                image::address(n::RULE),
                Address::new(rule as *const () as usize),
            )
        {
            RULES.set(RULES.get() | (1 << v));
        }
    }
    for (e, &entry) in n::MOVE_ENTRIES.iter().enumerate() {
        if !free(e) {
            continue; // the weapon module's hook: it asks `list` first
        }
        ok = ok && patch::swap_entry(image::address(entry), weapon::function::MOVE.entry(), hook);
        if ok {
            ENTRIES.set(ENTRIES.get() | (1 << e));
        }
    }
    if !ok {
        restore(page);
        return false;
    }
    MODE.store(mode, Release);
    hooks::set(hooks::WEAPON, listed as *const () as usize);
    hooks::set(hooks::ANIMATION, animation_goes_on as *const () as usize);
    true
}

/// The gate's stop (or a failed install): X4's values back.
pub(super) fn restore(page: Page) -> bool {
    MODE.store(0, Release);
    hooks::set(hooks::WEAPON, 0);
    hooks::set(hooks::ANIMATION, 0);
    let hook = Address::new(weapon_move as *const () as usize);
    for (e, &entry) in n::MOVE_ENTRIES.iter().enumerate() {
        let bit = 1 << e;
        if ENTRIES.get() & bit != 0
            && patch::swap_entry(image::address(entry), hook, weapon::function::MOVE.entry())
        {
            ENTRIES.set(ENTRIES.get() & !bit);
        }
    }
    for v in 0..n::CONTROLLERS.len() {
        let bit = 1 << v;
        if DROPS.get() & bit != 0
            && patch::swap_entry(drop_entry(v), drop_stub(v), image::address(n::DROP_TARGET[v]))
        {
            DROPS.set(DROPS.get() & !bit);
        }
        if RULES.get() & bit != 0
            && patch::swap_entry(
                rule_entry(v),
                Address::new(rule as *const () as usize),
                image::address(n::RULE),
            )
        {
            RULES.set(RULES.get() & !bit);
        }
    }
    if ROUTED.get() != 0 {
        let Some(held) = patch::freeze() else { return false };
        for (i, &(site, _, _)) in n::SITES.iter().enumerate() {
            let bit = 1 << i;
            if ROUTED.get() & bit != 0 && bytes(page, i).is_some_and(|(x4, ours)| swap_site(site, &ours, &x4))
            {
                ROUTED.set(ROUTED.get() & !bit);
            }
        }
        held.thaw();
    }
    ROUTED.get() == 0 && DROPS.get() == 0 && RULES.get() == 0 && ENTRIES.get() == 0
}

/// Fields fg_* of the guns.
pub(super) fn fields(row: &mut Row<'_>) {
    const NAMES: [&str; 12] = [
        "fg_steps",
        "fg_guns",
        "fg_quiet",
        "fg_gone",
        "fg_full",
        "fg_digest",
        "fg_ns_sort",
        "fg_ns_par",
        "fg_ns_ser",
        "fg_ns_due",
        "fg_no_key",
        "fg_alike",
    ];
    let load = |c: &AtomicU64| c.load(Relaxed);
    GUNS.fields(row, NAMES, &REASONS);
    row.u64("fg_answered", load(&ANSWERED));
    row.u64("fg_notes", load(&NOTES_GIVEN));
    noticed::fields(row);
    for (name, count) in ["fg_tails", "fg_bodies", "fg_animated", "fg_only_body"].iter().zip(&TAILS) {
        row.u64(name, load(count));
    }
    row.u64("fg_moved_there", load(&MOVED_THERE));
    for (name, count) in ["fg_left_ctrl", "fg_left_kids", "fg_left_list"].iter().zip(&LEFT) {
        row.u64(name, load(count));
    }
    listeners::fields(row);
    rest::fields(row);
    if MODE.load(Relaxed) == 1 {
        row.u64("fg_same", load(&SAME));
        row.u64("fg_diff", load(&DIFFERENT));
        row.u64("fg_diff_tick", load(&FIRST_DIFFERENT[0]));
        row.u64("fg_diff_id", load(&FIRST_DIFFERENT[1]));
    }
}

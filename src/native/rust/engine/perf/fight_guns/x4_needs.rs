//! What the guns' workers read, call and re-route of X4 (9.00 RVAs, relocated per build by `image::address`; read from
//! Weapon::Move 0x8132d0 and its shoot decision 0x816d20 with the atlas, 23 Dec). Every site is checked at the install
//! to hold X4's call of the named function in the running build; nothing is touched when one does not.
use x4::data::{basic_shoot_controller, bullet, component, missile_launcher, missile_turret, turret, weapon};

/// The shoot decision (weapon, out aimable) -> bool.
pub(super) const DECISION: u32 = 0x816d20;
/// U::Weapon::StopFiring: ends a shot in progress, posts its event.
pub(super) const STOP_FIRING: u32 = 0x819a90;
/// U::Weapon::AimAt(weapon, direction, angular velocity, flag): posts StartedAiming when the aiming flag is clear.
pub(super) const AIM_AT: u32 = 0x81c580;
/// U::Weapon::StopAiming(weapon): posts StoppedAiming when the aiming flag is set.
pub(super) const STOP_AIMING: u32 = 0x81c7a0;
/// Marks a target as shot at in the player's shared map (controller, target's runtime ID).
pub(super) const NOTE_TARGET: u32 = 0x7e6a50;
/// U::Destructible::Move (Weapon::Move's tail jump): the physics body, then Positional::Move.
pub(super) const DESTRUCTIBLE_MOVE: u32 = 0x516910;
/// U::Positional::Move (Destructible::Move's tail jump): movement controller, animation timelines, children.
pub(super) const POSITIONAL_MOVE: u32 = 0x748120;
/// The component an animation timeline drives (its handle) -> component. The timeline update asks only when the
/// timeline's stage has changed: from there on it starts effects.
pub(super) const DRIVEN: u32 = 0xcd480;
/// U::Destructible::IsFunctional(object) -> bool.
pub(super) const IS_FUNCTIONAL: u32 = 0x51e8b0;
/// The weapon mode data of a bullet macro (macro) -> block; +0x10 f64: charge time.
pub(super) const MODE_DATA: u32 = 0xd4b460;
/// The bullet defaults of a bullet macro (macro) -> block; +0x520 f64: charge effect time.
pub(super) const BULLET_DEFAULTS: u32 = 0x81f380;

/// U::Weapon::Fire(weapon, time, 0): the projectile, its events.
pub(super) const FIRE: u32 = 0x817d20;
/// How a site reaches its target.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// A call.
    Call,
    /// A tail jump.
    Jump,
    /// A call through this entry (byte offset) of the vtable in rax.
    Slot,
}
/// Weapon vtable entry (byte offset): starts the reload sound when none plays (+SOUND) and the macro has one.
pub(super) const SOUND_START_SLOT: usize = 0x1fb0;
/// Weapon vtable entry (byte offset): stops it.
pub(super) const SOUND_STOP_SLOT: usize = 0x1fc0;
/// Weapon vtable entry (byte offset) -> the hash of its reload sound's name.
pub(super) const SOUND_NAME_SLOT: usize = 0x1f78;
/// The hash of the empty name.
pub(super) const NO_NAME: u64 = 0x811c_9dc5;
/// Weapon: its reload sound's handle (u32, 0 none).
pub(super) const SOUND: usize = 0x320;
/// Weapon: when its magazine was filled (f64), rounds in it (u32). The may-fire test refills at most once a time.
pub(super) const FILLED: usize = 0x310;
/// See FILLED.
pub(super) const ROUNDS: usize = 0x350;
/// Vtables (Turret, Weapon) whose may-fire test (+0x1ee0, 0x816a90) and reload sounds only touch the weapon itself.
/// The missile kinds' test posts events: they are due as soon as they want to shoot.
pub(super) const PLAIN: [u32; 2] = [turret::global::VTABLE.rva, weapon::global::VTABLE.rva];

/// Drops the expired effects of an object's effect map once the first one is over (map). A ship's turrets ask the ship's
/// map, so its eight lookups are sites of ours.
pub(super) const PRUNE: u32 = 0xa213a0;
/// Effect map: when the next effect is over (f64).
pub(super) const NEXT_OVER: usize = 0x40;

/// Weapon::Move's test of a weapon with a continuous shot (weapon, time) -> bool: still cooling. False: it starts now
/// (its effect, its heat, the firing flag).
pub(super) const STILL_COOLING: u32 = 0x815b80;
/// The heat of one shot (weapon) -> i32. Weapon::Move's second call: a continuous shot goes on, its heat is added next
/// (that counts in the controller, may overheat the weapon and posts its cooling event).
pub(super) const SHOT_HEAT: u32 = 0x815800;

/// U::EventSource's removal of one listener (source, listener, event). The multiple-target aim calls it (six places in
/// its remove_if) for every target that is dead or elsewhere.
pub(super) const REMOVE_LISTENER: u32 = 0x999fb0;
/// Component: its counted base (vtable; entry 0: the last reference is gone). The count is at component +0x40.
pub(super) const COUNTED: usize = 0x38;
/// The multiple-target controller's vtable (CONTROLLERS).
pub(super) const MULTIPLE: u32 = 0x2b7cdf8;
/// That controller: the target it aimed at last (counted, NULL none).
pub(super) const LAST_TARGET: usize = 0xc0;
/// Component +CREATION_MODE of a dead one.
pub(super) const DEAD: u32 = 1;

/// Sites in Weapon::Move, the decision, the aim and the effect lookups: (site, X4's target or vtable entry, how).
pub(super) const SITES: [(u32, u32, Kind); 30] = [
    (0x813399, DECISION, Kind::Call),
    (0x813bdd, STOP_FIRING, Kind::Call),
    (0x813c37, STOP_FIRING, Kind::Call),
    (0x817269, STOP_FIRING, Kind::Call),
    (0x814576, AIM_AT, Kind::Call),
    (0x8146a7, STOP_AIMING, Kind::Call),
    (0x817ce5, NOTE_TARGET, Kind::Call),
    (0x814917, DESTRUCTIBLE_MOVE, Kind::Jump),
    (0x813457, FIRE, Kind::Call),
    (0x813588, FIRE, Kind::Call),
    (0x813baa, SOUND_START_SLOT as u32, Kind::Slot),
    (0x813bb8, SOUND_STOP_SLOT as u32, Kind::Slot),
    (0xa20a6c, PRUNE, Kind::Call),
    (0xa20b94, PRUNE, Kind::Call),
    (0xa20cb4, PRUNE, Kind::Call),
    (0xa20df4, PRUNE, Kind::Call),
    (0xa20f34, PRUNE, Kind::Call),
    (0xa21049, PRUNE, Kind::Call),
    (0xa21169, PRUNE, Kind::Call),
    (0xa21291, PRUNE, Kind::Call),
    (0x516ada, POSITIONAL_MOVE, Kind::Jump),
    (0x11656a4, DRIVEN, Kind::Call),
    (0x8135ae, STILL_COOLING, Kind::Call),
    (0x813ce2, SHOT_HEAT, Kind::Call),
    (0x7ea53b, REMOVE_LISTENER, Kind::Call),
    (0x7ea54c, REMOVE_LISTENER, Kind::Call),
    (0x7ea55d, REMOVE_LISTENER, Kind::Call),
    (0x86b55d, REMOVE_LISTENER, Kind::Call),
    (0x86b56e, REMOVE_LISTENER, Kind::Call),
    (0x86b57f, REMOVE_LISTENER, Kind::Call),
];

/// Shoot controllers whose decision a worker may run: Basic, Multiple, LargeTarget, Mindless (vtables). Any other (the
/// players' own) stays on the main thread.
pub(super) const CONTROLLERS: [u32; 4] = [0x2b7fcc0, MULTIPLE, 0x2b7d088, 0x2b7cf68];
/// A controller's vtable entry (byte offset): lets a target go (listener removal).
pub(super) const DROP_TARGET_SLOT: usize = 0xc0;
/// That entry's functions, per CONTROLLERS entry.
pub(super) const DROP_TARGET: [u32; 4] = [0x7e5e10, 0x7ea6e0, 0x7e5e10, 0x7e5e10];

/// A controller's vtable entry (byte offset): its word on what its gun's line of fire met (controller, what was met or NULL,
/// target, the target's ship, whether the ray went along the barrel) -> 1 free, 2 in the way, 0 ask once more at another point.
pub(super) const RULE_SLOT: usize = 0xe8;
/// That entry's function, the same for all of CONTROLLERS.
pub(super) const RULE: u32 = basic_shoot_controller::proposed::function::RULE_LINE_OF_FIRE.rva;

/// The Move entries with X4's Weapon::Move: Turret, MissileTurret, Weapon, MissileLauncher (the last two are usually
/// held by determinism/physics/weapon, whose hook asks us first).
pub(super) const MOVE_ENTRIES: [u32; 4] = [
    turret::global::VTABLE.rva + component::slot::MOVE.offset() as u32,
    missile_turret::global::VTABLE.rva + component::slot::MOVE.offset() as u32,
    weapon::global::VTABLE.rva + component::slot::MOVE.offset() as u32,
    missile_launcher::global::VTABLE.rva + component::slot::MOVE.offset() as u32,
];
/// Of them, the ones nobody else of ours takes.
pub(super) const TURRETS: usize = 2;
/// Bullet's Move entry (usually held by determinism/physics/bullet, whose hook asks us first).
pub(super) const BULLET_ENTRY: u32 = bullet::global::VTABLE.rva + component::slot::MOVE.offset() as u32;

/// Weapon: its bullet macro.
pub(super) const BULLET_MACRO: usize = 0x2e0;
/// Weapon: aiming (byte).
pub(super) const AIMING: usize = 0x354;
/// Destructible: its physics body's handle (pointer, NULL none).
pub(super) const BODY: usize = 0x268;
/// Component: its animations (pointer, NULL none).
pub(super) const ANIMATIONS: usize = 0x208;
/// Animations: its timelines (begin, end pointers), this far apart; a timeline's flags (byte, RUNS), the stage its last
/// update showed, and the sample's own note: the stage it gave last and for what time (f64).
pub(super) const TIMELINES: [usize; 2] = [0, 8];
/// See TIMELINES.
pub(super) const TIMELINE_STRIDE: usize = 0x90;
/// See TIMELINES.
pub(super) const TIMELINE_FLAGS: usize = 0x88;
/// See TIMELINES.
pub(super) const SHOWN_STAGE: usize = 0x70;
/// See TIMELINES.
pub(super) const SAMPLED: usize = 0x60;
/// See TIMELINES.
pub(super) const SAMPLED_AT: usize = 0x68;
/// The flag of a timeline, or of an entry of the other two lists, that says it runs.
pub(super) const RUNS: u8 = 4;
/// Timeline: when its first stage starts (f64), what it shows before that; its stages: pointers, inside the timeline when
/// STAGE_ROOM is ROOM_INSIDE, else behind the pointer there; how many; its control unit (pointer, NULL none).
pub(super) const STARTS: usize = 0x8;
/// See STARTS.
pub(super) const BEFORE_START: usize = 0x40;
/// See STARTS.
pub(super) const STAGES: usize = 0x10;
/// See STARTS.
pub(super) const STAGE_ROOM: usize = 0x30;
/// See STARTS.
pub(super) const ROOM_INSIDE: usize = 4;
/// See STARTS.
pub(super) const STAGE_COUNT: usize = 0x38;
/// See STARTS.
pub(super) const UNIT: usize = 0x50;
/// More stages than any timeline has.
pub(super) const MOST_STAGES: usize = 64;
/// Stage: its length (f32, seconds).
pub(super) const STAGE_LENGTH: usize = 0xa0;
/// The vtable of a control unit that goes from state to state, and in such a unit the state it goes to when every stage
/// is over (pointer, NULL: it stays).
pub(super) const SEQUENCE_UNIT: u32 = 0x2c80090;
/// See SEQUENCE_UNIT.
pub(super) const UNIT_NEXT: usize = 0x30;
/// Animations: a third list, of parts, its entries this far apart, an entry's flags (byte, RUNS).
pub(super) const THIRD_TIMELINES: [usize; 2] = [0x30, 0x38];
/// See THIRD_TIMELINES.
pub(super) const THIRD_STRIDE: usize = 0x40;
/// See THIRD_TIMELINES.
pub(super) const THIRD_FLAGS: usize = 0x30;
/// Animations: how strongly it glows (f32), set in every step: 1 for a gun without a charge, 0 for one in GLOW_OFF.
pub(super) const GLOW: usize = 0x78;
/// Destructible: its stage (u32); GLOW_OFF: it does not glow.
pub(super) const GLOW_STATE: usize = 0x244;
/// See GLOW_STATE.
pub(super) const GLOW_OFF: u32 = 1;
/// The animations' block.
pub(super) const ANIMATIONS_BYTES: usize = 0x80;
/// Skeleton: every joint is back in its place (byte).
pub(super) const IN_PLACE: usize = 0x8;
/// The part of a gun that every class of guns has.
pub(super) const GUN_BYTES: usize = 0x360;
/// Weapon: its firing ends (byte).
pub(super) const FIRING_ENDS: usize = 0x30e;
/// The attention from which a gun that is no turret asks its ship whether its guns are jammed.
pub(super) const ASKS_ITS_SHIP: i32 = 7;
/// The class of a ship, and of what holds one (IsClass).
pub(super) const SHIP: u32 = 0x23;
/// See SHIP.
pub(super) const HOLDER: u32 = 0x49;
/// Object: the map of the effects on it (pointer, NULL none).
pub(super) const EFFECTS: usize = 0x3d8;
/// Vtable entries (byte offsets) that answer no for every gun: it has limbs to place, it has a navigation mesh.
pub(super) const NEVER: [usize; 2] = [0x19d8, 0x1c08];
/// The code of a function that answers no.
pub(super) const NO: [u8; 3] = [0x32, 0xc0, 0xc3];
/// Animations: a second list of timelines (begin, end pointers), its entries this far apart, an entry's flags (byte,
/// RUNS).
pub(super) const SECOND_TIMELINES: [usize; 2] = [0x18, 0x20];
/// See SECOND_TIMELINES.
pub(super) const SECOND_STRIDE: usize = 0x20;
/// See SECOND_TIMELINES.
pub(super) const SECOND_FLAGS: usize = 0x18;
/// Positional: its movement controller (pointer, NULL none).
pub(super) const MOVEMENT: usize = 0x200;
/// A movement controller's vtable entry (byte offset): a step of it.
pub(super) const CONTROLLER_STEP: usize = 0x108;
/// X4's function that does nothing: that entry of a controller that only holds a place (most guns have one).
pub(super) const NOTHING: u32 = 0x963b0;
/// Destructible: its physics body (pointer, NULL none).
pub(super) const HAS_BODY: usize = 0x260;
/// Component: its two lists of children (pointers).
pub(super) const CHILDREN: [usize; 2] = [0xa8, 0xa0];
/// Such a list: how many (u32).
pub(super) const CHILD_COUNT: usize = 0x20;
/// Basic and LargeTarget (AIMS_AT_TARGET): the target the aim takes (counted, NULL none).
pub(super) const TARGET: usize = 0x10;
/// The controllers whose aim takes TARGET.
pub(super) const AIMS_AT_TARGET: [u32; 2] = [CONTROLLERS[0], CONTROLLERS[2]];
/// Controller: a target's runtime ID, 0 for many that have a TARGET (an attack order's guns).
pub(super) const TARGET_ID: usize = 0x18;
/// Controller: how often it looks at the target's speed, when it last did (f64), and (+0x60) that speed, linear, angular.
pub(super) const KEPT: usize = 0x48;
/// A component's published record (one a bank): its block with the pose (+0) and the speed.
pub(super) const POSE_BLOCK: usize = 0x28;
/// See POSE_BLOCK.
pub(super) const BLOCK_SPEED: usize = 0x50;
/// Animations: the skeleton (pointer), whose groups are a vector (begin, end) of vectors of joints.
pub(super) const SKELETON: usize = 0x48;
/// See SKELETON.
pub(super) const JOINT_GROUPS: usize = 0x10;
/// See SKELETON.
pub(super) const GROUP_STRIDE: usize = 0x18;
/// See SKELETON.
pub(super) const JOINT_STRIDE: usize = 0x680;
/// Mode data: charge time (f64).
pub(super) const CHARGE_TIME: usize = 0x10;
/// Bullet defaults: charge effect time (f64, below -0.9999: none).
pub(super) const CHARGE_EFFECT: usize = 0x520;

/// U::Bullet::OnHit's two call sites in UpdateFlight, X4's target last.
pub(super) const HIT_SITES: [u32; 2] = [0xd4fa3b, 0xd4ffac];
/// U::Bullet::OnHit(bullet, target, pose, normal, now).
pub(super) const ON_HIT: u32 = 0xd50500;
/// GetBulletDefaults(macro) -> block.
pub(super) const DEFAULTS_OF: u32 = 0xe645b0;
/// Component: macro.
pub(super) const MACRO: usize = 0x60;
/// Bullet defaults: damage over time (f64, below -0.9999: none).
pub(super) const OVER_TIME: usize = 0x328;
/// Bullet defaults: hits it can make (u32).
pub(super) const MAX_HITS: usize = 0x354;
/// Bullet defaults: ricochet chance (f32).
pub(super) const RICOCHET: usize = 0x358;
/// Bullet defaults: a beam (byte).
pub(super) const BEAM: usize = 0x4a0;

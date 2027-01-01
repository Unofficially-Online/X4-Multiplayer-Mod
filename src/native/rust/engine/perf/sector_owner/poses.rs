//! A PILOT'S CHAIR, AND WHERE A SHAPE HAS ITS MOVING PARTS. X4 turns the chair of whoever sits down by two events, once. And it
//! throws all part animations of a ship away when nobody is near, and builds them anew at rest: the chair looks backwards again,
//! and nobody tells it. Without sharing every PC holds every player's ship near, so that never comes. By the rule `near` another
//! player's ship is far as long as its sector is that player's, on every PC but one.
//! The second: the physics has the solid parts of a body where they stood when its shape was refreshed last, and each body has
//! its own next date for that, 0.5 to 5 s on. The dates are drawn alike, but from the last one, and behind an opening that was
//! another one on each PC. So whatever moves on a ship or a station (a turret, a dish, a chair) had another place in the shape.
//! MEASURED (docks20-pilot2, kit 0520, step 5,085): player 2 flew alone in a sector from 700 to 1,300; behind the opening the
//! chair of that ship stood turned by 180 degrees in the shape on player 2's PC and at rest on player 1's, the one thing unlike
//! in 588 bodies, and as another ship hit it in 5,084 it flew off otherwise on each PC. near15-shots had the same chair unlike,
//! and four stations' parts by a millimetre. What parted there was another thing (`level`, the last ship).
//!
//! So for a sector that opens, and for a ship that crosses into one that is everybody's, every PC does the same behind the step
//! in which X4 has looked at all of it anew (`attention::looks_anew`) and has built what it builds: the chair of every player who
//! sits there gets X4's two events once more, at once and without a movement (on one that is turned already they do nothing), and
//! then every body there has its parts posed as they are now and its next date drawn from this step. A late join does the
//! second for all bodies there are (session/join/join/shapes_hold.rs). `SECOND` steps later all of it once more: for a part
//! whose shape X4 had not loaded by then, and for a chair that was just turning.
//! `sown_po_times`: sectors and ships it was done for; `_sum`: a number of what and when; `_chairs`: chairs told. The same on
//! every PC. Each PC's own: `_bodies`, bodies posed; `_moved`, those of them whose parts had stood elsewhere, unlike says that this
//! was needed; `_shapes`, a number of where all parts stand behind it, in places that are everybody's then, and up to kit 0565
//! of their order in the shape, too, which has its own now, `_order` (`part_order`), and of what turns by itself on a ship, now
//! `_turning` (`part_turns`): unlike says that one still moves by a PC's own clock (BODY_PARTS names it); `_early`, the same of a
//! sector that still flies until it opens,
//! where the looks come behind it (`put_back` has what was measured); `_us`, the longest. `_gone`: those no longer there, or
//! in a sector with an owner by then (alike), and
//! `_full`: there was no room, for one that waits or for all that is in it, which must stay 0. `_far`: steps in which no player
//! was near any of those, so that X4 has no body of them and its list was not walked. MEASURED (near23-fly, kit 0523): 660 ships
//! that crossed had 4 bodies between them, and a walk for nothing took up to 1.3 ms.
//! WHAT HAS NO NAME FOR ALL PCs, a rock most often, is posed as ever, but is in neither `_shapes` nor `_order`: one PC may have it
//! alone, and `put_back` and `inert` leave it out as well. MEASURED (open-0565-gate-ap and rope-0567-26walk, both logs to the end):
//! one PC posed 4 and 12 bodies more, `_shapes` was unlike from the next opening on, and `sown_pb_places` and `sown_ie_sum`,
//! which are of all that has a name, stayed alike to the end; that those bodies were nameless is INFERENCE from that. In
//! `PERF_SINCE` `sown_po_nameless`: how many were posed in places that are everybody's. Unlike is no parting yet, but such a body
//! is something to fly into for one player alone, so the game is not clean until it is known whose it is. In the log of a test
//! `A`, the sector and a sixteenth: under the key of the next thing above it that all know, its class and `word`.
//! WHOSE PARTS ARE UNLIKE is told without a test's lines. `sown_po_all` (`PERF_NEXT`) adds up one number of the parts of every body
//! that is in `_shapes` and `_order`, and `sown_po_whose` the same number times the key of its thing: both the same on every PC.
//! Where one thing alone is unlike, however often it is posed, what two PCs differ by in `_whose` is its key times what they differ
//! by in `_all`, so a division names it: in numbers of 64 bits, less the lowest bits where the second ends in zeros. MEASURED
//! (try9-fight3-0595u, all three logs): from the first opening of 9e573 on, 1,860 steps before the PCs parted, `_shapes` and
//! `_order` were unlike on PC 1, and nothing said whose; the same scene once more with a test's lines did not show it.
//! OUR OWN SCENES: X4 has three physics scenes, and a sector with another player in it lies in one we made (`view_scenes`). Until
//! 28 Dec only X4's three were walked. MEASURED (docks23-pilot2, kit 0523): 5 of the 992 bodies of the sector that opened were
//! posed, and player 2's ship flew off otherwise behind a hit in 5,084, at the place where docks20-pilot2 had parted, though
//! the chair stood alike this time (the same other cause). `sown_po_ours`: bodies posed in scenes of ours, each PC's own; with
//! `_bodies` it is about twice what the row of sums says as `bodies`.
//! A GUN THAT CAME BACK FROM A TURN. X4 lets a joint that turns all round rest at the next whole turn, 2 pi k as a float and not 0
//! (0xe1f840, READING), so such a gun stands beside its base by some last digits for as long as the PC has it near. A PC that
//! builds it anew has it at 0. MEASURED (docks26e2-own1, kit 0526, step 2,270, before the sector opened): on player 1's PC 10 of
//! the 16 guns of that player's battleship stood beside their bases, by up to 46 last digits, and on player 2's none. The line of
//! this ship's parts was unlike behind every opening of three games. docks26b-own1 (0526) parted in 2,279, ten steps behind an
//! opening, in the last digits of the battleship's turning, while player 2's ship touched it; that it touched such a gun is
//! INFERENCE. So every PC puts the joints of each gun that is at rest there to 0 before the bodies are posed. `sown_po_guns`:
//! guns that stood beside it, each PC's own.
//! AND IT KEEPS THE SPEED IT CAME HOME WITH, at 0 as well (READING: 0xe1f840 ends a turn in the step that reaches its end), and
//! the time it last turned at. No sum sees that, for the joints of a gun at rest are in none, and its next aim begins with it.
//! MEASURED (gate33-dfw, kit 0533, both games' memory read while they played, just before four guns of two ships began to aim
//! at 1,782 and 1,807): with speed and time alike all 29 aims were alike; with another time alone, two guns, the first aim was
//! not; with another speed none of 54 was, and one of its joints came to its end in another step. From 5,387 on three guns of
//! player 1's own ship did the same for 137, 137 and 172 steps. So the speed and the time go, too (4,750 joints at rest that
//! never turned have time 0), and not only where bodies are posed and one step late: in the step a sector is handed over or
//! opens, and when a ship crosses, in far ones as well (`rests`). `sown_po_speeds`: guns at rest that had a speed, each PC's
//! own; `sown_po_rests` times, alike; `sown_po_rests_us` the longest.
//! A TURRET THAT FOLDED IN ON ITS OWNER'S PC ALONE. Its flag is told, but the other PCs only wrote it down, and there its
//! animation showed it "out" for good, with a part of a body in it: 32 of the 262 parts of player 1's battleship stood elsewhere
//! behind each opening of six gate scenes (MEASURED, gate42-peek and gate40-ap: `folds_of.h` has the numbers). So with the joints each
//! turret's animation goes to the end of the state its flag names. `sown_po_folds`: turrets for which that was needed, and
//! `sown_po_folds_left`, those let be because something waits for their animation, goal 0: each PC's own.
//! And a folding in that still waits for a turret whose flag says "out" is called off, as X4 does when it folds one out: it came
//! behind the opening on the other PCs, and the turret never aimed there again (row 113, `folds_of.h`). `sown_po_calls_off`: how many,
//! each PC's own: none at the owner, above 0 on another PC this was needed.
//! A GUN THAT AIMS AT NOBODY WITH ALL ITS JOINTS AT 0 rests, though X4 has not said so yet, and is put so, too (`aims_of.h` has what
//! was measured). `sown_po_late`: how many that were, each PC's own: above 0 on one PC alone says that this was needed.
//! IN THE LOG OF A TEST (check=true) each body that is posed is named, in 64 lines of `asks`: `"` and a group, then each body's key with
//! what `word` says of its parts now. MEASURED (docks23-pilot1, docks23-swap, near23-fly): behind the first opening `_shapes` was
//! not alike in some 1,000 bodies, and nothing said whose parts, or whether they only stood in another order in the shape.
//! A ship whose chair was told has a line of its own, part by part (`name_parts`). MEASURED (test-words-rocks40, kit 0540): in 76
//! posings the second body of a ship player 1 had taken had one word on that PC and another one in nearly each step on the
//! other's, and nothing said which of its seven parts that was, or how far off.
//! So has each ship of a player that is posed, however many parts it has, and each big one, that without the places. MEASURED
//! (cur27-0555f-check, kit 0555f): of some 500 bodies that of player 1's battleship was the only one with its parts elsewhere, in
//! all five posings around an opening, and `inert`'s number was unlike in the same rows. Which of the parts it was no line said.
//! And beside them stands what on it turns or folds by itself (`swivels`).
//! And the body itself is put back where its thing is (`put_back`), and how hard it is to turn is worked out anew (`inert`).
//! In the steps between the two times a ship whose chair was told is posed alone (`chairs`).
//! A SECTOR THAT FLIES (`flies`) has all this behind its hand-over already, for from then on every PC flies its ships: once behind
//! the hand-over, once when all PCs are at the same step (`equal::levels`), and as ever when it opens; and so has a ship that
//! crosses into one. MEASURED (docks37-own1 and docks39-own1-ways, kits 0537 and 0539): player 1's big ship crossed into b33f1
//! in 2,159 | 2,176, hit something in 2,252 | 2,269, and all of this was done in 2,261 | 2,281, behind the opening: too late, the
//! ship was turned otherwise by then. (The engines' sensors wait for the opening: `exhaust` is for places that are everybody's.)
//! `sown_po_flying`: so many of `sown_po_times` were in a sector that flew: the same on every PC.
//! A SECTOR'S BODIES ARE POSED IN TURNS, a quarter in each of `TURNS` steps, by their keys, so on every PC in the same step. All of
//! them in one step took 23 to 36 ms in four games of near-shots (kits 0543 to 0546f, 3,300 to 6,800 bodies) and up to 60 in
//! shot45-off (MEASURED); the owner's limit for a step is 15. A ship that crosses is posed at once, and so is one whose chair was
//! told. Guns and chairs are seen to in the first of the steps, before any body. `sown_po_guns_us`: the longest of that part.
//! What turns for ever by an event of X4's, a factory's parts, is put into the row of `loops` before its body is posed.
//! A ROOM SOMEBODY STILL WALKS IN BY ONE PC'S WORD (`underway`) has a door open for them on that PC alone, and shut a moment
//! later. MEASURED (doors140-0562, kit 0562): behind the opening in 2,419 one of the crew of player 1's battleship walked in the
//! room 92dbf on PC 1 and stood in 92dc0 on PC 2, and of the 527 bodies posed in 2,420 to 2,423 one was unlike, that of 92dbe,
//! on which these two rooms hang. That made `_shapes` unlike for good, though all bodies posed behind 2,447 were alike. Nothing
//! that flies touches such a room, for it has a body of its own inside the ship (INFERENCE). So as long as somebody is under way
//! like that the rooms in the same ship or station are posed as ever, but are not in `_shapes`. `sown_po_aside`: how many, the
//! same on every PC. A body stands where the middle of its parts is, so from kit 0565 on such a room is not in the numbers of
//! `put_back` and `inert` either. MEASURED (rooms63-cross, kit 0563): player 1's battleship crossed in 8,778 with nine on their
//! way, and `sown_pb_places` was unlike in the same row as `_shapes`.
//! THE DOORS OF A BAY are parts of the ship's second body, and the crew walk there, too. MEASURED (cur27-0555f-peek, kit 0555f,
//! both games' memory read): 2 of the 262 parts of player 1's battleship stood elsewhere, the two leaves of the door of its small
//! dock, both in that body. So as long as somebody is under way aboard that one is aside, too; the hull with its guns is not.
//! WHAT HAS A DOOR IN OR ON IT THAT X4 LOOKED AT in the first of the steps (`doorways`) is posed in each of the next three, too, also
//! a ship that crossed, for only then is that door on every PC where it is to be. It is in the numbers in the last of them alone,
//! and until then in `sown_po_aside`.
//! The chairs X4's scripts turn stand as they said on every PC, too (`script_chairs`). Not covered: one X4 turns when it puts
//! somebody of its own into the seat, near ones alone (READING), and no script has spoken to since.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::{
    body, component, jolt_mutable_compound_shape as compound, jolt_shape, jolt_sub_shape, physics_body,
    physics_record, physics_scene, physics_system, shape_holder,
};
use x4::facts::Global;
use x4::{Address, Cell, Row, gate, image, lockstep, os, registry};

use super::attention::{IN_SECTOR, chain, here, runtime_of};
use super::events::count;
use super::pieces::us_since;
use super::{
    Decides, adrift, asks, box_sizes, chairs, decides, decks, doorways, exhaust, far_parts, flies,
    hung_sizes, inert, known, leave, level, local, loops, mounts, near_parts, part_masses, part_order,
    part_turns, pieces, pilot, put_back, scans, script_chairs, swivels, travel, underway,
};
use crate::determinism::attention::view_points::PLAYERS_MAX;
use crate::players::factions::faction_present;
use crate::session::join::join_body::{BODIES_PER_OBJECT, find_body};

/// X4's three physics scenes; the others are ours (`view_scenes`).
const SCENES: [Global; 3] =
    [physics_scene::global::MAIN, physics_scene::global::CUTSCENE, physics_scene::global::THIRD];
/// Steps from an opening or a crossing to the first time,
const FIRST: u64 = 1;
/// and to the second, about a second.
const SECOND: u64 = 25;
/// Steps from the first time to the second.
pub(super) const BETWEEN: u64 = SECOND - FIRST;
/// The bodies of a sector are posed in so many steps, each in one.
pub(super) const TURNS: u64 = 4;
/// So many steps behind an opening, a hand-over or a crossing all bodies there have been posed once, on every PC.
pub(super) const POSED: u64 = FIRST + TURNS - 1;
/// Sectors and ships that wait, each one twice, at most,
pub(super) const ROOM: usize = 1 << 10;
/// bodies in a scene,
const SLOTS: u64 = 1 << 23;
/// parts in a shape,
const PARTS: u64 = 1 << 16;
/// and shapes around the one with the parts.
pub(super) const DEPTH: usize = 4;
/// The key of a thing that has none all PCs know.
pub(super) const NAMELESS: u64 = 1;
/// What the numbers are made of, "X4LPOSES".
const DOMAIN: u64 = 0x5834_4c50_4f53_4553;

/// What C does for this (session/own_snap/sums.h).
#[derive(Clone, Copy)]
#[repr(C)]
struct Doors {
    /// Where this player sits, the chair stands as X4 has it under somebody who sits, at once. The runtime ID of what has the
    /// chair; 0: that player sits nowhere.
    chair: extern "C" fn(Address) -> u64,
    /// The physics scenes that are ours, at most as many as the second says. How many.
    ours: extern "C" fn(*mut Address, u32) -> u32,
    /// The joints of this gun, if it is at rest, stand as if it had never turned. `BESIDE`: they stood beside that, `SPEED`:
    /// they had a speed; bit 4: only the time they last turned at. And a turret's animations show at once what its flag says:
    /// `FOLD`: they did not, `FOLD_LEFT`: nor do they now. `LATE`: it is at rest now, and had not been said to be.
    /// `CALLED_OFF`: it is out, and was to fold in some time from now, which it will not.
    settles: extern "C" fn(Address) -> u32,
    /// One number of where the joints of this gun are, when, how fast and where to; `homeward::NO_JOINTS`, `IN_PLACE`.
    joints: extern "C" fn(Address) -> u64,
    /// See `chair_kind`; 0: none.
    kind: extern "C" fn(Address) -> i32,
    /// See `chair_turns`; 0: no.
    turns: extern "C" fn(Address, Address, i32, i32) -> i32,
    /// One number of how the joints of this ship itself stand, and behind it what is done with them: `mounts::Puts`.
    mounts: extern "C" fn(Address, i32) -> u64,
}

/// What `Doors::settles` says (session/own_snap/aims_of.h, folds_of.h).
pub(super) const BESIDE: u32 = 1;
pub(super) const SPEED: u32 = 2;
pub(super) const FOLD: u32 = 8;
pub(super) const FOLD_LEFT: u32 = 16;
pub(super) const LATE: u32 = 32;
pub(super) const CALLED_OFF: u32 = 64;
/// Things in a ship that crosses, with all that is docked in it, at most.
const IN_SHIP: usize = 1 << 14;
/// So many scenes of ours at most (C has 14 places).
const OUR_SCENES: usize = 16;

/// See `Doors`; None: no chair is told.
static DOORS: Cell<Option<Doors>> = Cell::new(None);

/// X4's number of the event that gives a chair the kind somebody with this `config` has (may be null: the plain one); None: X4 has
/// the chairs to itself.
pub(super) fn chair_kind(config: Address) -> Option<i32> {
    DOORS.get().map(|doors| (doors.kind)(config)).filter(|&kind| kind != 0)
}

/// Between two steps: the chair whose part X4 names `name` in the live thing `on` stands at once as one of this `kind` that faces
/// its desk (`is_active`) or is turned away from it. False: X4 has the chairs to itself.
pub(super) fn chair_turns(on: Address, name: Address, kind: i32, is_active: bool) -> bool {
    DOORS.get().is_some_and(|doors| (doors.turns)(on, name, kind, is_active.into()) != 0)
}

/// X4's refresh of one body's shape: its record, "whatever the date".
type UpdateFn = extern "C" fn(Address, u8);
/// So many steps behind the first time a ship is put off for a door it is put off no more. The tests play 40 to 70 steps a
/// second, so that is 2 to 4 seconds; the slowest door of X4 moves for 2.
pub(super) const PATIENCE: u64 = 6 * SECOND;
/// Ships that are put off at one time, at most.
const PUT_OFF: usize = 32;
/// What waits: a sector's or a ship's runtime ID, and behind which step.
pub(super) type Waiting = (u64, u64);

/// What waits,
static WAITING: [Cell<Waiting>; ROOM] = [const { Cell::new((0, 0)) }; ROOM];
/// and how many.
static USED: AtomicUsize = AtomicUsize::new(0);
/// The same of the sectors that have some of their bodies yet to come,
static TURNING: [Cell<Waiting>; ROOM] = [const { Cell::new((0, 0)) }; ROOM];
/// and how many.
static TURNING_USED: AtomicUsize = AtomicUsize::new(0);
/// The ships that were put off, and the first step of that.
static SLIDING: [Cell<Waiting>; PUT_OFF] = [const { Cell::new((0, 0)) }; PUT_OFF];
/// The runtime IDs of what is in a ship that crosses.
static ABOARD: [Cell<u64>; IN_SHIP] = [const { Cell::new(0) }; IN_SHIP];
/// What is posed now for doors alone that only this PC may have in a list (`doorways::is_only_beside`): it is in no number.
static BY_DOORS: Cell<Address> = Cell::new(Address::NULL);

/// See the head.
static TIMES: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static CHAIRS: AtomicU64 = AtomicU64::new(0);
static BODIES: AtomicU64 = AtomicU64::new(0);
static MOVED: AtomicU64 = AtomicU64::new(0);
static SHAPES: AtomicU64 = AtomicU64::new(0);
static ORDER: AtomicU64 = AtomicU64::new(0);
static BY_ITSELF: AtomicU64 = AtomicU64::new(0);
static EARLY: AtomicU64 = AtomicU64::new(0);
static MAX_US: AtomicU64 = AtomicU64::new(0);
static GONE: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
static FAR: AtomicU64 = AtomicU64::new(0);
static OURS: AtomicU64 = AtomicU64::new(0);
static SETTLED: AtomicU64 = AtomicU64::new(0);
static SPEEDS: AtomicU64 = AtomicU64::new(0);
static FOLDS: AtomicU64 = AtomicU64::new(0);
static FOLDS_LEFT: AtomicU64 = AtomicU64::new(0);
static LATES: AtomicU64 = AtomicU64::new(0);
static CALLS_OFF: AtomicU64 = AtomicU64::new(0);
static RESTS: AtomicU64 = AtomicU64::new(0);
static RESTS_US: AtomicU64 = AtomicU64::new(0);
static GUNS_US: AtomicU64 = AtomicU64::new(0);
/// Those of `TIMES` in a sector that flew.
static FLYING: AtomicU64 = AtomicU64::new(0);
/// Bodies of rooms that are in no number, for somebody walks there by one PC's word.
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// See the head.
static WITHOUT_NAME: AtomicU64 = AtomicU64::new(0);
/// See `sown_po_all`,
static ALL: AtomicU64 = AtomicU64::new(0);
/// and `sown_po_whose`.
static WHOSE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&USED, &TURNING_USED].into_iter().for_each(|own| own.store(0, Relaxed));
    SLIDING.iter().for_each(|own| own.set((0, 0)));
    let all = [&TIMES, &SUM, &CHAIRS, &BODIES, &MOVED, &SHAPES, &MAX_US, &GONE, &FULL, &FAR, &OURS, &SETTLED];
    let more = [
        &SPEEDS,
        &FOLDS,
        &FOLDS_LEFT,
        &LATES,
        &CALLS_OFF,
        &RESTS,
        &RESTS_US,
        &FLYING,
        &GUNS_US,
        &EARLY,
        &ASIDE,
        &WITHOUT_NAME,
    ];
    [&ORDER, &BY_ITSELF, &ALL, &WHOSE].into_iter().for_each(|own| own.store(0, Relaxed));
    all.into_iter().chain(more).for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the same step: the sector or ship with the runtime ID `runtime` is everybody's from now on.
pub(super) fn begins(runtime: u64) {
    if runtime != 0 {
        [FIRST, SECOND].into_iter().for_each(|on| add(&WAITING, &USED, (runtime, gate::tick() + on)));
    }
}

/// The sector or ship with the runtime ID `runtime` has bodies to be posed in a step to come: until then a door there may move, or
/// stand elsewhere on another PC. The same on every PC.
pub(super) fn waits(runtime: u64) -> bool {
    is_among(&WAITING, &USED, runtime) || is_among(&TURNING, &TURNING_USED, runtime)
}

/// The ship `runtime` may be put off in step `tick`: `all` has those that were, and since when. It may be for `PATIENCE` steps, and
/// again when as many more have passed. False, too, if there is no room.
pub(super) fn may_wait(all: &[Cell<Waiting>], runtime: u64, tick: u64) -> bool {
    let is_old = |own: Waiting| own.0 == 0 || own.1 + 2 * PATIENCE <= tick;
    let known = all.iter().find(|own| own.get().0 == runtime);
    let Some(own) = known.or_else(|| all.iter().find(|own| is_old(own.get()))) else { return false };
    if own.get().0 != runtime || is_old(own.get()) {
        own.set((runtime, tick));
    }
    tick < own.get().1 + PATIENCE
}

/// `runtime` is one of the `used` ones of `all`, for whatever step.
pub(super) fn is_among(all: &[Cell<Waiting>], used: &AtomicUsize, runtime: u64) -> bool {
    all[..used.load(Relaxed)].iter().any(|own| own.get().0 == runtime)
}

/// Every PC in the same step, before X4's part of it: the sector with `things` in it was handed over, or is everybody's. Its guns
/// at rest stand as if they had never turned, near or far.
pub(super) fn rests(things: &[Cell<u64>]) {
    let from = os::performance_counter();
    settle(things);
    count(&RESTS);
    RESTS_US.fetch_max(us_since(from), Relaxed);
}

/// The same for the live `ship`, which crosses, and what is docked in it.
pub(super) fn rests_in(ship: Address) {
    match pieces::under(ship, &ABOARD) {
        Some(many) => rests(&ABOARD[..many]),
        None => count(&FULL),
    }
}

/// The bodies of the live `own`, or of something it is in, are posed as a whole once more in a step to come. The same on every PC.
pub(super) fn comes_again(own: Address) -> bool {
    chain(own).any(|at| is_among(&WAITING, &USED, runtime_of(at)))
}

/// `own` goes behind the `used` ones of `all`. Two of one thing for the same step are one.
pub(super) fn add(all: &[Cell<Waiting>], used: &AtomicUsize, own: Waiting) {
    let at = used.load(Relaxed);
    if all[..at].iter().any(|known| known.get() == own) {
        return;
    }
    match all.get(at) {
        Some(place) => {
            place.set(own);
            used.store(at + 1, Relaxed);
        }
        None => count(&FULL),
    }
}

/// Those that are due behind the step `tick` leave the `used` ones of `all` for `to`, once each; how many.
pub(super) fn due(all: &[Cell<Waiting>], used: &AtomicUsize, tick: u64, to: &mut [u64]) -> usize {
    let (mut left, mut many) = (0, 0);
    for at in 0..used.load(Relaxed) {
        let own = all[at].get();
        if own.1 > tick {
            all[left].set(own);
            left += 1;
        } else if !to[..many].contains(&own.0) {
            to[many] = own.0;
            many += 1;
        }
    }
    used.store(left, Relaxed);
    many
}

/// X4 has bodies of what lies in the sector with the key `sector` and has the nearness `level` here: only where a player is, whose
/// sectors `players` are.
pub(super) fn has_bodies(level: i32, sector: u64, mut players: impl Iterator<Item = u64>) -> bool {
    level >= IN_SECTOR || players.any(|own| own == sector)
}

/// The keys of the sectors the players are in.
fn sectors_of_players() -> impl Iterator<Item = u64> {
    let players = (1..=PLAYERS_MAX as u32).map(scans::player_in).filter(|own| !own.is_null());
    players.map(|own| local::sector_key(own.value()))
}

/// Whether every PC does the same to a sector: it is everybody's, or it `flies` and no PC has steps of it to make up for. Then
/// whether it flies; None: one PC alone works it out.
pub(super) fn by_all(decides: Decides, flies: impl FnOnce() -> bool) -> Option<bool> {
    if decides == Decides::Everyone { Some(false) } else { flies().then_some(true) }
}

/// Whether the body of the thing with this `key`, in a sector that is posed in turns, has its turn in step `tick`. It has one in any
/// `TURNS` steps, one behind the other.
pub(super) fn is_turn(key: u64, tick: u64) -> bool {
    lockstep::mix(key) % TURNS == tick % TURNS
}

/// The runtime ID of the outermost ship `player` is in, if one of the sectors `turning` around it has its last bodies posed in this
/// step; 0: none.
fn ship_in_last(player: Address, turning: &[u64]) -> u64 {
    let ship = chain(player).filter(|&own| pilot::is_ship(own)).last();
    ship.filter(|_| chain(player).any(|at| has_last(runtime_of(at), turning))).map_or(0, runtime_of)
}

/// `own` is one of the sectors `turning`, and has no bodies left to be posed in a step to come.
fn has_last(own: u64, turning: &[u64]) -> bool {
    turning.contains(&own) && !is_among(&TURNING, &TURNING_USED, own)
}

/// Which step this is for the doors of the sector or ship `own`: `those` are posed as a whole or begin, `turning` in turns. None: it
/// is neither.
fn turn_of(own: u64, those: &[u64], turning: &[u64]) -> Option<doorways::Turn> {
    let (is_now, in_turns) = (those.contains(&own), turning.contains(&own));
    let comes_again = is_among(&WAITING, &USED, own);
    let is_last = if in_turns { has_last(own, turning) } else { is_now && !comes_again };
    let is_over = is_last && !comes_again;
    (is_now || in_turns).then_some(doorways::Turn { is_first: is_now && comes_again, is_last, is_over })
}

/// What is in two that are posed: the first of the steps if it is that for one of them, and over when it is for both.
pub(super) fn both(one: doorways::Turn, other: doorways::Turn) -> doorways::Turn {
    doorways::Turn {
        is_first: one.is_first || other.is_first,
        is_last: one.is_last || other.is_last,
        is_over: one.is_over && other.is_over,
    }
}

/// Of the first `many` of `those` who wait for this step the ones every PC does the same to come first: how many, whether X4 has
/// bodies of any here, and how many are in a sector that flies.
fn open_ones(those: &mut [u64], many: usize) -> (usize, bool, u64) {
    let (mut open, mut is_near, mut flew) = (0, false, 0);
    for at in 0..many {
        let own = registry::find(those[at]).map(Address::of);
        let place = own.map(|own| (here(own), local::sector_key(own.value())));
        let by_all = place.map(|(_, sector)| by_all(decides(sector), || flies::lets_in(sector)));
        if let Some(((level, sector), flying)) = place.zip(by_all.flatten()) {
            is_near |= has_bodies(level, sector, sectors_of_players());
            flew += u64::from(flying);
            those[open] = those[at];
            open += 1;
        } else {
            count(&GONE);
        }
    }
    (open, is_near, flew)
}

/// Every PC after step `tick`: see the head.
pub(super) fn go(tick: u64) {
    mounts::glide(tick);
    let is_after = doorways::goes_on(tick);
    if USED.load(Relaxed) == 0 && TURNING_USED.load(Relaxed) == 0 && !is_after {
        return;
    }
    let (mut those, mut turning) = ([0; ROOM], [0; ROOM]);
    let many = due(&WAITING, &USED, tick, &mut those);
    let (open, is_near, flew) = open_ones(&mut those, many);
    TIMES.fetch_add(open as u64, Relaxed);
    FLYING.fetch_add(flew, Relaxed);
    let many = due(&TURNING, &TURNING_USED, tick, &mut turning);
    let (mut turns, are_near, _) = open_ones(&mut turning, many);
    if open + turns == 0 && !is_after {
        return;
    }
    let those = &those[..open];
    // A sector that begins now has a first quarter of its bodies posed in this step, and the others in the next ones.
    let is_sector = |own: &u64| {
        registry::find(*own).and_then(|own| own.is_class(component::CLASS_SECTOR as i32)) == Some(true)
    };
    for &own in those.iter().filter(|own| is_sector(own)) {
        (1..TURNS).for_each(|on| add(&TURNING, &TURNING_USED, (own, tick + on)));
        if !turning[..turns].contains(&own) {
            match turning.get_mut(turns) {
                Some(to) => (*to, turns) = (own, turns + 1),
                None => count(&FULL),
            }
        }
    }
    let turning = &turning[..turns];
    let is_any_near = is_near || are_near || is_after;
    let from = os::performance_counter();
    travel::between_steps(|| {
        let is_in = |own: Address| chain(own).any(|at| those.contains(&runtime_of(at)));
        hung_sizes::look(those);
        if is_near {
            decks::home(is_in);
            for own in those.iter().filter_map(|&own| registry::find(own)).map(Address::of) {
                if decides(local::sector_key(own.value())) == Decides::Everyone {
                    exhaust::behind(own);
                }
            }
            for own in those.iter().filter_map(|&own| registry::find(own)).map(Address::of) {
                match pieces::under(own, &travel::MET) {
                    Some(many) => settle(&travel::MET[..many]),
                    None => count(&FULL),
                }
            }
        }
        // The doors that open for whoever stands there are where they are to be, and stand in players' ships in the last step.
        let players = || (1..=PLAYERS_MAX as u32).map(scans::player_in).filter(|own| !own.is_null());
        let there = |own: Address| {
            chain(own).map(runtime_of).filter_map(|own| turn_of(own, those, turning)).reduce(both)
        };
        // They wait from behind this look on: which step it is for a door goes by who waits.
        let (put_off, many) = ([const { Cell::new(0) }; PUT_OFF], Cell::new(0));
        let later = |ship: Address| {
            let ship = runtime_of(ship);
            let place = put_off.get(many.get()).filter(|_| may_wait(&SLIDING, ship, tick));
            if let Some(place) = place {
                place.set(ship);
                many.set(many.get() + 1);
            }
            place.is_some()
        };
        doorways::rest(players, there, later);
        if asks::wanted() {
            for own in those.iter().filter_map(|&own| registry::find(own)).map(Address::of) {
                let many = pieces::under(own, &travel::MET).unwrap_or(0);
                let all = travel::MET[..many].iter().filter_map(|at| registry::find(at.get()));
                doorways::name_locked(own, all.map(Address::of));
            }
        }
        for ship in &put_off[..many.get()] {
            add(&WAITING, &USED, (ship.get(), tick + SECOND));
        }
        let mut ships = [0; PLAYERS_MAX];
        for (to, own) in ships.iter_mut().zip(players()) {
            *to = ship_in_last(own, turning);
        }
        script_chairs::go(is_in); // ahead of the players' own: where one sits, that counts
        let mut chairs = 0;
        let mut seats = [0; PLAYERS_MAX];
        for slot in 1..=PLAYERS_MAX as u32 {
            let player = scans::player_in(slot);
            if player.is_null() || !is_in(player) {
                continue;
            }
            let on = DOORS.get().map_or(0, |doors| (doors.chair)(player));
            if on != 0 {
                seats[chairs as usize] = on;
                chairs += 1;
                chairs::told(on, tick);
                mix(&SUM, [tick, slot.into(), leave::key_by_all(on).unwrap_or(0)]);
            }
        }
        CHAIRS.fetch_add(chairs, Relaxed);
        for &own in those {
            mix(&SUM, [tick, chairs, leave::key_by_all(own).unwrap_or(0)]);
        }
        GUNS_US.fetch_max(us_since(from), Relaxed);
        let is_one =
            |own: Address, of: &[u64]| !of.is_empty() && chain(own).any(|at| of.contains(&runtime_of(at)));
        let key = |own: Address| {
            let (in_turns, has_door) = (is_one(own, turning), doorways::has_after(own));
            let is_in_question = in_turns || is_one(own, those);
            if !is_in_question && !has_door {
                return None;
            }
            let key = leave::key_by_all(runtime_of(own)).unwrap_or(NAMELESS);
            let is_again = || is_one(own, &seats[..chairs as usize]) || is_one(own, &ships);
            let is_now = || is_turn(key, tick) || is_again();
            // A ship that crossed into such a sector, and waits for itself, has no turn.
            let alone =
                || chain(own).any(|at| those.contains(&runtime_of(at)) && !turning.contains(&runtime_of(at)));
            let is_open = || decides(local::sector_key(own.value())) == Decides::Everyone;
            let has_turn = is_in_question && (!in_turns || is_now() || alone());
            let is_by_doors = !has_turn && doorways::is_only_beside(own);
            BY_DOORS.set(if is_by_doors { own } else { Address::NULL });
            (has_turn || has_door).then(|| (key, is_open()))
        };
        let mut posed = Posed::default();
        if !is_any_near {
            count(&FAR);
        }
        let mut pose_in = |scene: Address| {
            let before = posed.bodies;
            pose(scene, key, anew, &mut posed);
            posed.bodies - before
        };
        let mut ours = [Address::NULL; OUR_SCENES];
        let mut count = 0;
        if is_any_near {
            SCENES.iter().for_each(|scene| {
                pose_in(image::load_global(scene));
            });
            count = DOORS.get().map_or(0, |doors| (doors.ours)(ours.as_mut_ptr(), OUR_SCENES as u32));
            OURS.fetch_add(ours.into_iter().take(count as usize).map(pose_in).sum(), Relaxed);
        }
        BODIES.fetch_add(posed.bodies, Relaxed);
        MOVED.fetch_add(posed.moved, Relaxed);
        WITHOUT_NAME.fetch_add(posed.nameless, Relaxed);
        ALL.fetch_add(posed.all, Relaxed);
        WHOSE.fetch_add(posed.whose, Relaxed);
        let open = posed.bodies - posed.early - posed.aside - posed.nameless;
        if open != 0 || !those.is_empty() || !turning.is_empty() {
            mix(&SHAPES, [tick, open, posed.shapes]);
            mix(&ORDER, [tick, open, posed.order]);
        }
        if posed.by_itself != 0 {
            mix(&BY_ITSELF, [tick, open, posed.by_itself]);
        }
        ASIDE.fetch_add(posed.aside, Relaxed);
        if posed.early != 0 {
            mix(&EARLY, [tick, posed.early, posed.early_shapes]);
        }
        MAX_US.fetch_max(us_since(from), Relaxed);
        if is_any_near && asks::wanted() {
            let all = SCENES.iter().map(image::load_global).chain(ours.into_iter().take(count as usize));
            for (which, scene) in (0..).zip(all) {
                let name = |record: Address, body, own, is_open| {
                    name(record, body, |own| key(own).map(|(key, _)| key));
                    let ship = pointer(record.offset(physics_record::proposed::OWNER));
                    if let Some(thing) = ship.filter(|_| own == NAMELESS && is_open) {
                        name_unnamed(record, thing);
                    }
                    if let Some(ship) = ship.filter(|&ship| those.contains(&runtime_of(ship))) {
                        let hangs_in = chain(ship).nth(1).and_then(|at| leave::key_by_all(runtime_of(at)));
                        put_back::whole(body, own, which, hangs_in.unwrap_or(0));
                    }
                };
                pose(scene, key, name, &mut Posed::default());
            }
        }
        BY_DOORS.set(Address::NULL);
    });
}

/// Every gun among `things` that is at rest stands as if it had never turned.
fn settle(things: &[Cell<u64>]) {
    let Some(doors) = DOORS.get() else { return };
    let all = things.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    let had = had(all.filter(|&own| level::is_gun(own)).map(|gun| (doors.settles)(gun)));
    for (all, more) in [&SETTLED, &SPEEDS, &FOLDS, &FOLDS_LEFT, &LATES, &CALLS_OFF].into_iter().zip(had) {
        all.fetch_add(more, Relaxed);
    }
}

/// See `Doors::joints`; without C's part no gun has any.
pub(super) fn joints(gun: Address) -> u64 {
    DOORS.get().map_or(0, |doors| (doors.joints)(gun))
}

/// See `Doors::mounts`; without C's part no ship has any.
pub(super) fn mounts(ship: Address, puts: mounts::Puts) -> u64 {
    DOORS.get().map_or(0, |doors| (doors.mounts)(ship, puts as i32))
}

/// The joints of the live `ship` that turn home go one of `steps` parts of their way.
pub(super) fn glide(ship: Address, steps: u64) -> u64 {
    let puts = mounts::Puts::Glide as i32 | (steps.min(0xffff) as i32) << 8;
    DOORS.get().map_or(0, |doors| (doors.mounts)(ship, puts))
}

/// The runtime ID of the live `thing`.
pub(super) fn runtime(thing: Address) -> u64 {
    runtime_of(thing)
}

/// Of what `Doors::settles` said of some guns: how many stood beside their places, had a speed, did not show what their flag
/// says, had to be let be with that, were at rest without a word, and were still to fold in though they are out.
pub(super) fn had(all: impl Iterator<Item = u32>) -> [u64; 6] {
    let bits = [BESIDE, SPEED, FOLD, FOLD_LEFT, LATE, CALLED_OFF];
    all.fold([0; 6], |many, own| core::array::from_fn(|at| many[at] + u64::from(own & bits[at] != 0)))
}

/// `refresh`, and before it what turns for ever on the thing is put into its row (`loops`).
fn anew(record: Address, own: Address, key: u64, is_open: bool) {
    let thing = pointer(record.offset(physics_record::proposed::OWNER));
    if let Some(thing) = thing {
        loops::behind(thing, key, is_open);
    }
    refresh(record, own, key, is_open);
}

/// The live body `own` of the thing with this `key`, which has this `record`, has the parts that go with how near somebody is
/// (`far_parts`, `near_parts`, `mounts`), in one order and where they are now,
/// weighs what a ship weighs now and is as hard to turn as all that makes it, and stands where its thing is.
pub(super) fn refresh(record: Address, own: Address, key: u64, is_open: bool) {
    let holder = pointer(record.offset(physics_record::proposed::SHAPE_HOLDER));
    let in_sums = if is_open && is_aside(record) { NAMELESS } else { key };
    let kept = mounts::settle(record, key, is_open);
    if let Some(holder) = holder.filter(|_| is_open) {
        far_parts::settle(record, holder, key);
        near_parts::settle(record, holder, in_sums);
    }
    if let Some(shape) = holder.and_then(shape_in) {
        part_order::settle(record, shape); // the refresh has X4 forget what was touched by the old order
    }
    body::function::UPDATE_SHAPE.as_c_fn::<UpdateFn>()(record, 1);
    if let Some(holder) = holder.filter(|_| is_open) {
        box_sizes::settle(holder, in_sums);
    }
    if let Some(ship) = kept {
        mounts::back(ship);
    }
    let key = in_sums;
    inert::anew(record, own, key, is_open);
    put_back::one(record, own, key, is_open); // behind it: the shape says where the middle of the mass is
}

/// Where the parts of the body with this `record` are is each PC's own: somebody walks by one PC's word in the same ship or
/// station, and it is that of a room, or the one with the doors of the ship's bays; or a door in or on it comes to rest in the
/// next steps only.
fn is_aside(record: Address) -> bool {
    let owner = pointer(record.offset(physics_record::proposed::OWNER));
    owner.is_some_and(|own| {
        doorways::is_settling(own)
            || BY_DOORS.get() == own
            || underway::is_room_by(own)
            || underway::is_by(own) && inert::is_second(record)
    })
}

/// The number `all` goes on with `words`.
fn mix(all: &AtomicU64, [one, two, three]: [u64; 3]) {
    all.store(lockstep::seed(all.load(Relaxed) ^ DOMAIN, one, two, three, 0, 0), Relaxed);
}

/// What was done to bodies.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Posed {
    /// So many were posed,
    pub(super) bodies: u64,
    /// so many had their parts elsewhere before,
    pub(super) moved: u64,
    /// and a number of where the parts are now, of those in places that are everybody's. The scene has its bodies in another
    /// order on each PC: it does not count, nor does that of the parts in a shape,
    pub(super) shapes: u64,
    /// which this is a number of.
    pub(super) order: u64,
    /// The parts of them that turn by themselves are in neither, but here.
    pub(super) by_itself: u64,
    /// So many of the bodies were in a sector that is still an owner's,
    pub(super) early: u64,
    /// and the same number of those.
    pub(super) early_shapes: u64,
    /// So many of the others are in neither, for where their parts are is each PC's own,
    pub(super) aside: u64,
    /// and so many, for not all PCs know their thing: `NAMELESS`.
    pub(super) nameless: u64,
    /// What is in `shapes` and `order` in one number, and the same with each body's times the key of its thing: see the head.
    pub(super) all: u64,
    pub(super) whose: u64,
}

impl Posed {
    /// One more, of the thing with this `key`: the `parts` it had and those it has now. `is_aside`: that is each PC's own.
    pub(super) fn adds(&mut self, key: u64, [before, now]: [[u64; 3]; 2], is_open: bool, is_aside: bool) {
        self.bodies += 1;
        self.moved += u64::from(before[0] != now[0]);
        let [one, order, by_itself] = now.map(|own| lockstep::seed(DOMAIN, key, own, 0, 0, 0));
        if is_open && is_aside {
            self.aside += 1;
        } else if is_open && key == NAMELESS {
            self.nameless += 1;
        } else if is_open {
            self.shapes = self.shapes.wrapping_add(one);
            self.order = self.order.wrapping_add(order);
            let both = one.wrapping_add(order);
            self.all = self.all.wrapping_add(both);
            self.whose = self.whose.wrapping_add(both.wrapping_mul(key));
            if now[2] != 0 {
                self.by_itself = self.by_itself.wrapping_add(by_itself);
            }
        } else {
            self.early += 1;
            self.early_shapes = self.early_shapes.wrapping_add(one);
        }
    }
}

/// Every body of X4's `scene` whose object has a `key` is given to `update`: its record, the body, that key, and what is said
/// with it, whether the object is in a place that is everybody's. As X4's own step does it: a scene that has its frame, a
/// record with its object and its shape.
pub(super) fn pose(
    scene: Address,
    key: impl Fn(Address) -> Option<(u64, bool)>,
    update: impl Fn(Address, Address, u64, bool),
    posed: &mut Posed,
) {
    each_in(scene, |record, own, owner| {
        if let Some(key) = key(owner) {
            pose_one([record, own], key, &update, posed);
        }
    });
}

/// The same with one live body alone, `own` with this `record`, whose object has this `key`.
pub(super) fn pose_one(
    [record, own]: [Address; 2],
    (key, is_open): (u64, bool),
    update: impl Fn(Address, Address, u64, bool),
    posed: &mut Posed,
) {
    let Some(holder) = pointer(record.offset(physics_record::proposed::SHAPE_HOLDER)) else { return };
    let ship = pointer(record.offset(physics_record::proposed::OWNER)).and_then(part_turns::Ship::of);
    let is_own = |part: Address| ship.as_ref().is_some_and(|ship| ship.is_own(part));
    let before = parts(holder, is_own);
    update(record, own, key, is_open);
    posed.adds(key, [before, parts(holder, is_own)], is_open, is_aside(record));
}

/// Every body of X4's `scene` that has an object goes to `visit`: its record, the body and that object.
fn each_in(scene: Address, mut visit: impl FnMut(Address, Address, Address)) {
    let Some((list, slots)) = bodies_of(scene) else { return };
    for at in 0..slots as usize {
        let own = pointer(list.offset(at * size_of::<Address>())).filter(|own| own.value() & 1 == 0);
        let record = own.and_then(|own| pointer(own.offset(physics_body::proposed::RECORD)));
        let owner = record.and_then(|record| pointer(record.offset(physics_record::proposed::OWNER)));
        if let Some(((own, record), owner)) = own.zip(record).zip(owner) {
            visit(record, own, owner);
        }
    }
}

/// The same for every scene there is, X4's and ours.
pub(super) fn each_body(mut visit: impl FnMut(Address, Address, Address)) {
    let mut ours = [Address::NULL; OUR_SCENES];
    let count = DOORS.get().map_or(0, |doors| (doors.ours)(ours.as_mut_ptr(), OUR_SCENES as u32));
    let all = SCENES.iter().map(image::load_global).chain(ours.into_iter().take(count as usize));
    all.for_each(|scene| each_in(scene, &mut visit));
}

/// The bodies of X4's `scene` and how many places their list has; None: it has none, or no frame.
fn bodies_of(scene: Address) -> Option<(Address, u64)> {
    let scene = Some(scene).filter(|scene| !scene.is_null())?;
    let system = pointer(scene.offset(physics_scene::proposed::SYSTEM))?;
    pointer(scene.offset(physics_scene::proposed::ANCHOR))?;
    let slots = system.offset(physics_system::SLOT_COUNT).read::<u64>().filter(|&slots| slots <= SLOTS)?;
    Some((pointer(system.offset(physics_system::BODIES))?, slots))
}

/// Three numbers of where the parts stand in the shape that `holder` holds: in whatever order, in that of the shape, and of those
/// that are each PC's own (`is_own`), which are in neither. 0: it has none.
pub(super) fn parts(holder: Address, is_own: impl Fn(Address) -> bool) -> [u64; 3] {
    let (many, places) = places(holder);
    places.fold([many, many, 0], |[any, order, own], (part, place)| {
        let one = place.iter().fold(DOMAIN, |sum, &word| lockstep::mix(sum ^ word));
        if is_own(part) {
            [any, order, own.wrapping_add(one)]
        } else {
            [any.wrapping_add(one), lockstep::mix(order ^ one), own]
        }
    })
}

/// The shape with the parts that `holder` holds.
pub(super) fn shape_in(holder: Address) -> Option<Address> {
    let all = pointer(holder.offset(shape_holder::proposed::BODY)).and_then(|own| pointer(own.offset(SHAPE)));
    all.and_then(|own| with_parts(own, DEPTH))
}

/// The shapes of all parts of the body with this `record`.
pub(super) fn shapes(record: Address) -> impl Iterator<Item = Address> {
    let holder = pointer(record.offset(physics_record::proposed::SHAPE_HOLDER));
    places(holder.unwrap_or(Address::NULL)).1.map(|own| own.0).filter(|own| !own.is_null())
}

/// The shapes of all parts of this `shape` with parts; null: nothing can be read there.
pub(super) fn parts_in(shape: Address) -> impl Iterator<Item = Address> {
    places_in(Some(shape)).1.map(|own| own.0)
}

/// How many parts the shape that `holder` holds has, each one's own shape, and where it stands.
fn places(holder: Address) -> (u64, impl Iterator<Item = (Address, [u64; 3])>) {
    places_in(shape_in(holder))
}

/// The same of this `shape` with parts.
fn places_in(shape: Option<Address>) -> (u64, impl Iterator<Item = (Address, [u64; 3])>) {
    let (many, records) = records_in(shape);
    let place = |part: Address| {
        let pose = part.offset(jolt_sub_shape::proposed::POSE).read::<[u64; 3]>().unwrap_or_default();
        (part.read::<Address>().unwrap_or(Address::NULL), pose)
    };
    (many, records.map(place))
}

/// How many parts this `shape` has, and what it keeps of each: the part's own shape, where that stands, and more.
pub(super) fn records_in(shape: Option<Address>) -> (u64, impl Iterator<Item = Address>) {
    let known = shape.and_then(|shape| {
        let many = shape.offset(compound::proposed::SUB_SHAPE_COUNT).read::<u64>();
        many.filter(|&many| many <= PARTS).zip(pointer(shape.offset(compound::proposed::SUB_SHAPES)))
    });
    let (many, list) = known.unwrap_or((0, Address::NULL));
    (many, (0..many as usize).map(move |at| list.offset(at * compound::proposed::SUB_SHAPE_SIZE as usize)))
}

/// What a test's line says of the parts of the shape that `holder` holds, in hex: a digit for how many there are, two of where they
/// stand in whatever order, and one of the same in the shape's own order. So only the last is unlike when only the order is.
pub(super) fn word(holder: Address) -> u16 {
    let (many, [any, order, _]) = (places(holder).0, parts(holder, |_| false));
    ((many & 0xf) << 12 | (lockstep::mix(any) & 0xff) << 4 | order & 0xf) as u16
}

/// The two lines for the log of a test, one of each for every 64th of all bodies: the `body` with this `record`, the `word` of
/// its parts, and the one of its place (`put_back`).
pub(super) fn name(record: Address, body: Address, key: impl Fn(Address) -> Option<u64>) {
    let owner = pointer(record.offset(physics_record::proposed::OWNER));
    let holder = pointer(record.offset(physics_record::proposed::SHAPE_HOLDER));
    if let Some((owner, holder)) = owner.zip(holder)
        && let Some(key) = key(owner)
    {
        let group = GROUPS + lockstep::mix(key) % GROUPS;
        asks::of_things(LETTER, group, |write| write(key, word(holder).into()));
        name_ships([record, body], owner, key, places(holder).0);
        asks::of_things(PLACED, group, |write| {
            write(key, put_back::word_of(record, body, owner, key).into())
        });
        adrift::name(owner, key, group);
        part_masses::name(record, body, key, group);
    }
}

/// The line for the log of a test that says whose a body is of a `thing` without a name for all: see the head.
fn name_unnamed(record: Address, thing: Address) {
    let Some(holder) = pointer(record.offset(physics_record::proposed::SHAPE_HOLDER)) else { return };
    let above = chain(thing).skip(1).find_map(|at| leave::key_by_all(runtime_of(at))).unwrap_or(0);
    let what = known::class_of(thing) << 16 | u64::from(word(holder));
    asks::in_parts(UNNAMED, local::sector_key(thing.value()), above, what);
}

/// What a test's line says of one part that stands at `place` in its shape: two digits of its exact place and two of the same to
/// about 4 mm. Two PCs with only the first two unlike have it apart by the last digits of a number, no more.
pub(super) fn of_part(place: [u64; 3]) -> u16 {
    let words = place.iter().flat_map(|&two| [two as u32, (two >> 32) as u32]);
    let add = |[exact, rough]: [u64; 2], word: u32| {
        let near = (f32::from_bits(word) * 256.0 + 0.37) as i32;
        [lockstep::mix(exact ^ u64::from(word)), lockstep::mix(rough ^ u64::from(near as u32))]
    };
    let [exact, rough] = words.fold([DOMAIN; 2], add);
    ((exact & 0xff) << 8 | rough & 0xff) as u16
}

/// Where the part at `place` is in its ship, for whoever looks for it in X4's files: metres to the right (a byte) and up (a byte),
/// both in fours, and metres ahead.
pub(super) fn where_is(place: [u64; 3]) -> [u16; 2] {
    let metres = |word: u64| (f32::from_bits(word as u32) + 0.37) as i32;
    let fours = |word: u64| (metres(word) >> 2) as u16 & 0xff;
    [fours(place[0]) << 8 | fours(place[0] >> 32), metres(place[1]) as u16]
}

/// The lines for the log of a test that name the first `most` parts of the body `which` with this `record` of the ship `key`: a
/// part's number in the shape's own order with `of_part`, and (`places_too`) that number and `ACROSS` and `AHEAD` with `where_is`.
/// `IN_LINE` parts have a line, whose number stands above the ship's key (`LINES`), behind that of the body.
pub(super) fn name_parts(record: Address, key: u64, which: usize, most: usize, places_too: bool) {
    let Some(holder) = pointer(record.offset(physics_record::proposed::SHAPE_HOLDER)) else { return };
    let mut all = (0..).zip(places(holder).1.map(|own| own.1).take(most)).peekable();
    while let Some(&(first, _)) = all.peek() {
        let line = (which as u64) << 8 | first / IN_LINE as u64;
        asks::of_things(LETTER, key ^ line << LINES, |write| {
            for (at, place) in all.by_ref().take(IN_LINE) {
                let part = (which as u64) << 12 | at;
                write(part, of_part(place).into());
                if places_too {
                    let [across, ahead] = where_is(place);
                    write(ACROSS | part, across.into());
                    write(AHEAD | part, ahead.into());
                }
            }
        });
    }
}

/// See `name_parts`.
const ACROSS: u64 = 0x1_0000;
const AHEAD: u64 = 0x2_0000;
const LINES: u32 = 40;
/// With three things for each part there is room for all of these in a line (`asks::LONG`).
const IN_LINE: usize = 20;
/// Parts that are named of the body of a ship that is posed again in each step, at most.
pub(super) const FEW: usize = 40;
/// The same where a ship is posed once: player 1's battleship of the test's save has 262.
const MANY: usize = 1 << 10;

/// The lines of a player's `ship`, or of one with `many` parts, whose body `own` has this `record` and was posed just now.
fn name_ships([record, own]: [Address; 2], ship: Address, key: u64, many: u64) {
    if !pilot::is_ship(ship) {
        return;
    }
    let is_players = faction_present::is_a_players(Opaque::of_value(ship.value()));
    if is_players || many > FEW as u64 {
        let is_it = |&which: &u32| find_body(ship, which).is_some_and(|body| body.body == own);
        let which = (0..BODIES_PER_OBJECT).find(is_it).unwrap_or(0) as usize;
        name_parts(record, key, which, MANY, is_players);
        if which == 0 {
            swivels::name(ship, key);
        }
    }
}

/// The lines' letters, of the parts and of the place,
const LETTER: u8 = b'"';
const PLACED: u8 = b'P';
const UNNAMED: u8 = b'A';
/// and how many of them there are: `"40` to `"7f`.
const GROUPS: u64 = 64;

/// In what a holder has: the shape.
const SHAPE: usize = 8;

/// The shape with the parts at `own` or at most `deep` further in: X4 wraps a ship's in one that has the mass.
pub(super) fn with_parts(own: Address, deep: usize) -> Option<Address> {
    let kind = own.offset(jolt_shape::proposed::TYPE).read::<u8>().map(u32::from)?;
    if kind == jolt_shape::proposed::TYPE_COMPOUND {
        return Some(own);
    }
    let is_around = kind == jolt_shape::proposed::TYPE_DECORATED && deep > 0;
    let inner = own.offset(jolt_shape::proposed::DECORATED_INNER);
    is_around.then(|| pointer(inner)).flatten().and_then(|inner| with_parts(inner, deep - 1))
}

/// The pointer at `at`; None: null, or nothing can be read there.
pub(super) fn pointer(at: Address) -> Option<Address> {
    at.read::<Address>().filter(|own| !own.is_null())
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_po_times", TIMES.load(Relaxed)).hex_u64("sown_po_sum", SUM.load(Relaxed));
    row.u64("sown_po_chairs", CHAIRS.load(Relaxed)).u64("sown_po_bodies", BODIES.load(Relaxed));
    row.u64("sown_po_moved", MOVED.load(Relaxed)).hex_u64("sown_po_shapes", SHAPES.load(Relaxed));
    row.u64("sown_po_gone", GONE.load(Relaxed)).u64("sown_po_full", FULL.load(Relaxed));
    row.u64("sown_po_us", MAX_US.load(Relaxed)).u64("sown_po_far", FAR.load(Relaxed));
    row.u64("sown_po_ours", OURS.load(Relaxed)).u64("sown_po_guns", SETTLED.load(Relaxed));
    row.u64("sown_po_speeds", SPEEDS.load(Relaxed)).u64("sown_po_rests", RESTS.load(Relaxed));
    row.u64("sown_po_rests_us", RESTS_US.load(Relaxed)).u64("sown_po_flying", FLYING.load(Relaxed));
    row.u64("sown_po_folds", FOLDS.load(Relaxed)).u64("sown_po_folds_left", FOLDS_LEFT.load(Relaxed));
    row.u64("sown_po_guns_us", GUNS_US.load(Relaxed));
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.hex_u64("sown_po_early", EARLY.load(Relaxed)).u64("sown_po_aside", ASIDE.load(Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.hex_u64("sown_po_all", ALL.load(Relaxed)).hex_u64("sown_po_whose", WHOSE.load(Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_po_nameless", WITHOUT_NAME.load(Relaxed));
    row.u64("sown_po_calls_off", CALLS_OFF.load(Relaxed));
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fresh_fields(row: &mut Row<'_>) {
    row.u64("sown_po_late", LATES.load(Relaxed)).hex_u64("sown_po_order", ORDER.load(Relaxed));
    row.hex_u64("sown_po_turning", BY_ITSELF.load(Relaxed));
    part_order::fields(row);
}

/// What C calls (session/own_snap/sums.h).
mod to_c {
    x4::c_api_function! { [] x4sown poses_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
}

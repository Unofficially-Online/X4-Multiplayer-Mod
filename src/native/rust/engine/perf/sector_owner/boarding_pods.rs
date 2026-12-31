//! A BOARDING GOES ON WITHOUT ITS SECTOR BEING OPENED FIRST. X4's script of a boarding runs on every PC. It lets each pod go
//! itself, on every PC in the same step, and each pod's own script, which the sector's owner alone runs, says a moment later that
//! the pod is on its way, and later that it hangs on the hull. That is told like everything a ship says to a mission (`events`),
//! so all PCs hear it in the same step, about a second behind the owner. X4's script does not allow for that second: once a
//! second it looks whether all marines have left and no pod is on its way, and then it takes them for landed.
//! MEASURED: board50-ways (0550f): twelve pods were made in 1,892 and 1,893, none had said a word when the script went on in
//! 1,913, and the boarding came to nothing in 1,954. The first cure let the whole boarding wait until its sector was everybody's
//! (`boarding_waits`): 209 and 402 steps from the order to the pods.
//!
//! So that look, X4's `Phase_Approach_Check_Conditions`, comes out as not true yet on every PC while a pod that was let go has not
//! been heard of; X4 asks again a second later, by its own clock. The sector stays its owner's until the pods have landed, and
//! is opened while the marines cut through the hull, which takes X4 some 40 s at least (`boarded`). The fight inside throws dice
//! and counts marines on every PC, so it begins behind that: `Phase_Infiltration_Check_Conditions` is held in the same way while
//! a target whose marines are through the hull still has an owner. Both holds are for all boardings at once.
//! What hangs on a hull does so on every PC when the sector opens: session/own_snap/hulls_of.h.
//!
//! `sown_bp_made`: pods let go; of these `_heard`, on their way; `_lost`, gone before; `_given_up`, never heard of: 0. Of those
//! heard of `_landed`, `_died`, and `_ended`, whose boarding was over first. `_now`: still followed. `_most`: the most steps from
//! letting go to word. `_held` and `_fight`: how often X4's looks were held. `_fight_up`: the fight began though the sector had an
//! owner: 0. `_full`: there was no room to follow one: 0. `_sum`: made of all of it. ALL ARE THE SAME ON EVERY PC. The red's own
//! mark: `_made` above 0 with `_landed` 0, or an order to board with 200 steps and more to its pods.
//! Not covered: a save written in the second between a pod and its word has the pod, but not that it is waited for: X4's script goes
//! on too early there. A target that flies into another sector with pods on its hull (`hulls_of.h`). A pod that is made in the few
//! steps behind its owner's last word about the people of a sector that is opened for somebody else.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, r#macro};
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::asks::NAME;
use super::commands::{self, Runs};
use super::events::count;
use super::{hangs, looks, values};

/// The name of the macro X4's script makes every pod of.
pub(super) const POD: &[u8] = b"ship_gen_xs_boardingpod_01_a_macro";
/// X4's look whether all pods have landed.
pub(super) const APPROACH: &[u8] = b"Boarding.Phase_Approach_Check_Conditions";
/// X4's look whether the marines are through the hull.
pub(super) const INFILTRATION: &[u8] = b"Boarding.Phase_Infiltration_Check_Conditions";
/// Pods followed at one time, at most.
const ROOM: usize = 256;
/// Steps a pod is waited for, at most: longer than the longest hand-over, in which its script stands (`equal`).
pub(super) const PATIENCE: u64 = 1500;
/// Steps the fight inside is held, at most.
pub(super) const FIGHT_PATIENCE: u64 = 2400;

/// How it stands with a pod.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pod {
    /// Let go in this step, and not heard of.
    Unheard(u64),
    /// On its way, for the boarding with this number.
    Flying(u64),
}

/// What a look at it finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Seen {
    /// Nothing new.
    AsBefore,
    /// It is on its way, for the boarding with this number.
    Heard(u64),
    /// It was gone before anybody heard of it.
    Lost,
    /// Nobody will hear of it.
    GivenUp,
    /// It hangs on the hull.
    Landed,
    /// It was shot on its way.
    Died,
    /// Its boarding is over.
    Ended,
}

/// One that is followed.
#[derive(Clone, Copy)]
struct Followed {
    /// Its runtime ID; 0: this place is free.
    runtime: u64,
    /// How it stands.
    pod: Pod,
}

/// All of them, the same on every PC.
static PODS: [Cell<Followed>; ROOM] =
    [const { Cell::new(Followed { runtime: 0, pod: Pod::Unheard(0) }) }; ROOM];
/// How many of them are followed, and how many are not heard of.
static NOW: AtomicU64 = AtomicU64::new(0);
/// See `NOW`.
static UNHEARD: AtomicU64 = AtomicU64::new(0);
/// The step of the last look. Where no sector may have an owner nobody looks, and nothing is held.
static LOOKED: AtomicU64 = AtomicU64::new(0);
/// The step from which a fight must not begin yet; 0: none is held.
static FIGHT: AtomicU64 = AtomicU64::new(0);

/// See the head, in the order of the row.
static MADE: AtomicU64 = AtomicU64::new(0);
/// See the head.
static HEARD: AtomicU64 = AtomicU64::new(0);
/// See the head.
static LOST: AtomicU64 = AtomicU64::new(0);
/// See the head.
static GIVEN_UP: AtomicU64 = AtomicU64::new(0);
/// See the head.
static LANDED: AtomicU64 = AtomicU64::new(0);
/// See the head.
static DIED: AtomicU64 = AtomicU64::new(0);
/// See the head.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// See the head.
static MOST: AtomicU64 = AtomicU64::new(0);
/// See the head.
static HELD: AtomicU64 = AtomicU64::new(0);
/// See the head.
static FIGHT_HELD: AtomicU64 = AtomicU64::new(0);
/// See the head.
static FIGHT_UP: AtomicU64 = AtomicU64::new(0);
/// See the head.
static FULL: AtomicU64 = AtomicU64::new(0);
/// See the head.
static SUM: AtomicU64 = AtomicU64::new(0);

/// All that a new session begins without.
static ALL: [&AtomicU64; 17] = [
    &NOW,
    &UNHEARD,
    &LOOKED,
    &FIGHT,
    &MADE,
    &HEARD,
    &LOST,
    &GIVEN_UP,
    &LANDED,
    &DIED,
    &ENDED,
    &MOST,
    &HELD,
    &FIGHT_HELD,
    &FIGHT_UP,
    &FULL,
    &SUM,
];

/// What a look in the step `tick` finds of a pod that is as `pod`: `flies_for`, the boarding that has it among those on their
/// way; `lives`, X4 has not ended it; `is_on`, whether the boarding with that number still runs.
pub(super) fn seen(
    pod: Pod,
    tick: u64,
    flies_for: Option<u64>,
    lives: bool,
    is_on: impl FnOnce(u64) -> bool,
) -> Seen {
    match (pod, flies_for) {
        (Pod::Unheard(_), Some(boarding)) => Seen::Heard(boarding),
        (Pod::Unheard(_), None) if !lives => Seen::Lost,
        (Pod::Unheard(since), None) if tick.saturating_sub(since) > PATIENCE => Seen::GivenUp,
        (Pod::Unheard(_), None) | (Pod::Flying(_), Some(_)) => Seen::AsBefore,
        (Pod::Flying(_), None) if !lives => Seen::Died,
        (Pod::Flying(boarding), None) => {
            if is_on(boarding) {
                Seen::Landed
            } else {
                Seen::Ended
            }
        }
    }
}

/// Another session begins.
pub(super) fn forget() {
    PODS.iter().for_each(|own| own.set(Followed { runtime: 0, pod: Pod::Unheard(0) }));
    ALL.iter().for_each(|own| own.store(0, Relaxed));
}

/// `what` became of the pod `runtime`, on every PC in this step.
fn sum(runtime: u64, what: u64) {
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), runtime, what, 0, 0), Relaxed);
}

/// The object at `object` is a boarding pod.
fn is_pod(object: Address) -> bool {
    let made_of = object.offset(component::MACRO).load_plain::<Address>();
    values::letters(made_of, r#macro::NAME).is_some_and(|name| name.bytes() == POD)
}

/// Somebody looked behind the step before this one.
fn is_looking() -> bool {
    let last = LOOKED.load(Relaxed);
    last != 0 && gate::tick().saturating_sub(last) <= 2
}

/// X4 starts a script of the pilot at `pilot`. One that every PC runs does so for a pod it lets go, and for no other: what a pod
/// is given by its owner's scripts does not count.
pub(super) fn started(pilot: Address) {
    if pilot.is_null() || !super::requested() || !is_looking() || commands::runs() != Runs::Everyone {
        return;
    }
    let Some(pod) = hangs::ship_over(pilot).filter(|&own| is_pod(own)) else { return };
    let runtime = pod.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    if PODS.iter().any(|own| own.get().runtime == runtime) {
        return;
    }
    let Some(free) = PODS.iter().find(|own| own.get().runtime == 0) else {
        count(&FULL);
        return;
    };
    free.set(Followed { runtime, pod: Pod::Unheard(gate::tick()) });
    count(&NOW);
    count(&UNHEARD);
    count(&MADE);
    sum(runtime, 0);
}

/// Every PC after each step. `flies_for`: the boarding that has the pod with this runtime ID among those on their way; `is_on`: the
/// boarding with this number still runs. `fight`: marines are through the hull of a target whose sector has an owner.
pub(super) fn look(flies_for: impl Fn(u64) -> Option<u64>, is_on: impl Fn(u64) -> bool, fight: bool) {
    let tick = gate::tick();
    LOOKED.store(tick, Relaxed);
    let first = FIGHT.load(Relaxed);
    let since = if first == 0 { tick } else { first };
    FIGHT.store(if fight { since } else { 0 }, Relaxed);
    if NOW.load(Relaxed) == 0 {
        return;
    }
    let [mut now, mut unheard] = [0; 2];
    for place in PODS.iter().filter(|own| own.get().runtime != 0) {
        let Followed { runtime, pod } = place.get();
        let lives = registry::find(runtime).is_some_and(|own| !registry::is_dead(Address::of(own)));
        let what = seen(pod, tick, flies_for(runtime), lives, &is_on);
        let next = match what {
            Seen::AsBefore => Some(pod),
            Seen::Heard(boarding) => Some(Pod::Flying(boarding)),
            _ => None,
        };
        note(runtime, pod, what);
        place.set(Followed { runtime: if next.is_some() { runtime } else { 0 }, pod: next.unwrap_or(pod) });
        now += u64::from(next.is_some());
        unheard += u64::from(matches!(next, Some(Pod::Unheard(_))));
    }
    NOW.store(now, Relaxed);
    UNHEARD.store(unheard, Relaxed);
}

/// Count `what` was found of the pod `runtime`, which was as `pod`.
fn note(runtime: u64, pod: Pod, what: Seen) {
    let (counter, number) = match what {
        Seen::AsBefore => return,
        Seen::Heard(_) => (&HEARD, 1),
        Seen::Lost => (&LOST, 2),
        Seen::GivenUp => (&GIVEN_UP, 3),
        Seen::Landed => (&LANDED, 4),
        Seen::Died => (&DIED, 5),
        Seen::Ended => (&ENDED, 6),
    };
    count(counter);
    sum(runtime, number);
    if let (Pod::Unheard(since), Seen::Heard(_)) = (pod, what) {
        MOST.fetch_max(gate::tick().saturating_sub(since), Relaxed);
    }
}

/// X4's two looks that can be held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    /// Whether all pods have landed.
    Approach,
    /// Whether the marines are through the hull.
    Infiltration,
}

/// Which of them the script with this name is; None: another script.
pub(super) fn look_of(name: &[u8; NAME]) -> Option<Look> {
    let is = |own: &[u8]| name.starts_with(own) && name.get(own.len()).is_none_or(|&next| next == 0);
    if is(APPROACH) { Some(Look::Approach) } else { is(INFILTRATION).then_some(Look::Infiltration) }
}

/// All conditions of the mission script `script` are true, on every PC in this step. True: X4 is to take them for not true yet.
pub(super) fn holds(script: Address) -> bool {
    let (unheard, fight) = (UNHEARD.load(Relaxed) != 0, FIGHT.load(Relaxed));
    if !unheard && fight == 0 || !is_looking() {
        return false;
    }
    let (is_held, counter) = match look_of(&looks::name_of(script)) {
        Some(Look::Approach) => (unheard, &HELD),
        Some(Look::Infiltration) if fight != 0 && gate::tick().saturating_sub(fight) > FIGHT_PATIENCE => {
            count(&FIGHT_UP);
            return false;
        }
        Some(Look::Infiltration) => (fight != 0, &FIGHT_HELD),
        None => return false,
    };
    counter.fetch_add(is_held.into(), Relaxed);
    is_held
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_bp_made", MADE.load(Relaxed));
    row.u64("sown_bp_heard", HEARD.load(Relaxed));
    row.u64("sown_bp_lost", LOST.load(Relaxed));
    row.u64("sown_bp_given_up", GIVEN_UP.load(Relaxed));
    row.u64("sown_bp_landed", LANDED.load(Relaxed));
    row.u64("sown_bp_died", DIED.load(Relaxed));
    row.u64("sown_bp_ended", ENDED.load(Relaxed));
    row.u64("sown_bp_now", NOW.load(Relaxed));
    row.u64("sown_bp_most", MOST.load(Relaxed));
    row.u64("sown_bp_held", HELD.load(Relaxed));
    row.u64("sown_bp_fight", FIGHT_HELD.load(Relaxed));
    row.u64("sown_bp_fight_up", FIGHT_UP.load(Relaxed));
    row.u64("sown_bp_full", FULL.load(Relaxed));
    row.hex_u64("sown_bp_sum", SUM.load(Relaxed));
}

//! Who is to have a cluster, by which players are near it (in it, or one jump away): what the two rules by which owners
//! change (`travel`) have for their own. The same on every PC in the same step.
//! - `far`: what is near a player is nobody's, every PC works it out in full detail.
//! - `near`: a player who is alone there has it, so each PC works out the place around its own player and a part of the
//!   rest. Where two players are near it is nobody's.
//!
//! What is nobody's must be the same on every PC, so everybody's view counts there: by `near` a player's view counts on
//! the other PCs as long as something near that player is nobody's or is about to be (`views`), and else on their own.
//! A player whose ship lies in no sector is on a super highway. That has no owner, and every PC works it out. But such a player's
//! PC tells no place, so the last one it told would count for the whole flight, a sector of that player's own: the ships beside
//! them would fly in full detail on one PC alone, and leave the highway in another step there (READING). So that player's view
//! counts everywhere (`between`). All PCs know it in the same step, for the way onto the highway is told. `sown_vi_between`: steps
//! of such views, the same on all PCs.
//! A SECTOR THE PLAN DOES NOT HAVE is nobody's for good, and every PC works it out: one X4 made as it loaded a save that did not
//! have it, as those a mod adds to an older save. It has a place in the plan from the next save on. A look passed over the
//! players in such a one, so their views counted on their own PCs alone. MEASURED (sectors172-0565-older, two players in two
//! added sectors): in the first step of the plan, 601, each PC let the other player's ship and its people fall from full detail,
//! and the worlds parted. Now the view of whoever is in one, or on the way into it, counts on every PC (`aside`), and who comes
//! from a sector with an owner waits until it does, as for any other that is nobody's. `sown_vi_aside`: how often a look found a
//! player there, the same on every PC; above 0 says that this stands. Not covered: the sectors around it are not kept for that
//! player, who waits at the gate for one another PC works out until it is handed over, and nothing on a super highway beside it
//! is in view.
//! WHO COMES INTO WHAT IS NOBODY'S FROM FAR AWAY, by a warp out of a place of their own, was seen on their own PC alone until
//! the next look (`travel::LOOK_EVERY`), and X4 takes its view points at the end of a step, for the next one. MEASURED
//! (docks06-walk, 0506): a ship was put into such a sector in step 795, in which 847 changes of nearness were heard on its
//! player's PC and none on the other. The ships beside it flew in full detail there and stood here, and the worlds parted. So
//! that player waits until their view is taken on every PC (`is_unseen`): `borders` for a ship, `arrivals` for a teleport.
//! A SHIP'S RECORD IS ON ITS WAY for some forty steps, and a view that counted when it was told may count no longer when it is
//! done, if it did so for another place alone. MEASURED (rocks37-meet, 0537): player 1 was put from a sector of their own into one
//! that was nobody's, far away, in step 4,740. Their view counted then, for something else near them was nobody's still. By 4,760
//! that had an owner, and in 4,784 the ship came in unseen (`sown_vi_unseen` 1 on both PCs). Where a player is, their PC tells
//! just as late: until about 4,820 player 2's PC took no view of them. It made the rocks around them 37 steps later, and the worlds
//! parted in 4,786. So a ship waits as well while its player is not known to be near the very place it goes to
//! (`goes_unseen`): one that waits is, from then on (`arrivals`), whatever else gets an owner. `sown_vi_elsewhere`: those who
//! waited for that alone, the same on every PC; above 0 says that this stands. Whoever flies through a gate is near what lies
//! behind it already, and waits no longer than before.
//! The same goes for a sector that has an owner still and flies on every PC (`flies::lets_in`): all work it out.
//! A VIEW THAT COUNTED ON EVERY PC GOES ON COUNTING FOR A WHILE (`stays`). Whether something near a player is about to be
//! nobody's hangs on where they may be soon (`reach`), and that comes and goes from look to look with the speed and the course of
//! whoever flies towards a gate. MEASURED (one2one-three-d, 0547h, three players far apart, player 2 on the autopilot): from
//! 6,091 to 7,071 the surroundings of player 2 were raised on player 1's PC twelve times, each time anew, and only three sectors
//! opened. Every time X4 made the walking mesh of that player's ship again and laid the small traffic of the stations there, for
//! which every PC waits: 17 steps of 0.3 to 1.2 seconds. Now the PCs keep them for `STAYS_SEEN` steps behind the last look that
//! asked for it. `sown_vk_again`: views asked for anew that counted still, which X4 would have raised once more; above 0 says
//! that this stands and was needed. `sown_vk_kept`: looks at which a view counted for that alone, what it costs. `sown_vk_turns`:
//! how often a view began or ceased to count. All three the same on every PC. Not covered: the first raising takes as long as it did.
//! By `near` a player's own place never stands still for a turn (`turns`), and nobody waits for it (`is_anothers`).
//! When another player comes near, it is handed over in flight (`flies`), and the other PCs fly the steps they missed (`missed`).
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::plan::NAMED_MAX;
use super::travel;
use super::{PLAN, flies, owner_now};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// The players whose ship lies in no sector that can have an owner, in the step running now: bit slot - 1.
static BETWEEN: AtomicU32 = AtomicU32::new(0);
/// So many steps each of them did, all added up.
static BETWEEN_STEPS: AtomicU64 = AtomicU64::new(0);
/// The players whose view counts on every PC for the step running now, bit slot - 1: as it was when X4's view points were
/// taken last. The same on every PC; all of them where no view is left out.
static TAKEN: AtomicU32 = AtomicU32::new(u32::MAX);
/// By a sector's place in the plan: the players who are near it or not known to be away, bit slot - 1, by the last look. The
/// same on every PC; all of them before the first one, and while all is everybody's.
static NEAR: [AtomicU32; NAMED_MAX] = [const { AtomicU32::new(u32::MAX) }; NAMED_MAX];
/// The players who are in a sector the plan does not have or on the way there, bit slot - 1, by the last look; as `NEAR` before.
static ASIDE: AtomicU32 = AtomicU32::new(u32::MAX);
/// By a sector's place in the plan: this PC's own player is in it or one jump away, or soon will be, by the last look. Each PC's own.
static BESIDE: [AtomicBool; NAMED_MAX] = [const { AtomicBool::new(false) }; NAMED_MAX];
/// How often a look found one, all added up; the same on every PC.
static ASIDE_LOOKS: AtomicU64 = AtomicU64::new(0);
/// So many steps a player's view goes on counting on every PC behind the last look that asked for it: as many as `reach` looks
/// ahead, so that whoever is on their way to a gate is not lost between two looks.
pub(super) const STAYS_SEEN: u64 = 600;
/// By a player's slot - 1: the step of the last look that asked for the view on every PC, 0 none. The same on every PC.
static ASKED: [AtomicU64; PLAYERS_MAX] = [const { AtomicU64::new(0) }; PLAYERS_MAX];
/// The views `ASKED` for at the last look, and those that counted by it, bit slot - 1.
static LAST: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// Views asked for anew that counted still; looks at which one counted for that alone; views that began or ceased to count.
static SEEN_ON: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Players who waited for that before they came into what is nobody's; the same on every PC.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// Those of them whose view counted, but for another place alone; the same on every PC.
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// Ships with a player aboard that came there unseen all the same: the worlds part. The same on every PC, and the goal is 0.
static UNSEEN: AtomicU64 = AtomicU64::new(0);

/// The rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rule {
    /// A player's surroundings are nobody's.
    Far,
    /// They are that player's, when no other is near.
    Near,
}

/// Who is to have a cluster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Due {
    /// Nobody: every PC works it out.
    Nobody,
    /// The player in this slot.
    Slot(u32),
    /// Who has it keeps it; one that is nobody's goes to the player whose sectors hold the least.
    Anyone,
}

/// What the PC in the slot `owner` works out (0: nobody does for all) is not for the player in `slot` to be in: by the rule
/// `far` nobody's own PC has what is near them, by `near` it does.
pub(super) fn is_anothers(rule: Option<Rule>, owner: u32, slot: u32) -> bool {
    owner != 0 && !(rule == Some(Rule::Near) && owner == slot)
}

/// Who is to have a cluster, when `near` says for each player, by the slot (0: one of a test, who has no PC), whether they
/// are near it (None: not known yet). None: too little is known, and all stays as it is.
pub(super) fn due(rule: Rule, near: impl Iterator<Item = (u32, Option<bool>)>) -> Option<Due> {
    let mut alone = None;
    let mut known = true;
    for (slot, is_near) in near {
        match is_near {
            Some(true) if rule == Rule::Far || slot == 0 || alone.is_some_and(|other| other != slot) => {
                return Some(Due::Nobody);
            }
            Some(true) => alone = Some(slot),
            Some(false) => {}
            None => known = false,
        }
    }
    known.then_some(alone.map_or(Due::Anyone, Due::Slot))
}

impl Due {
    /// The player in `slot`, who has it, is to hand it over.
    pub(super) fn leaves(self, slot: u32) -> bool {
        match self {
            Self::Nobody => true,
            Self::Slot(due) => due != slot,
            Self::Anyone => false,
        }
    }

    /// So many steps it is nobody's before somebody gets it. `shared`: two players were near it since it had an owner; they
    /// may well meet again, and it `stays` for them. `settles`: all that was told before is done then.
    pub(super) fn waits(self, shared: bool, settles: u64, stays: u64) -> u64 {
        if matches!(self, Self::Slot(_)) && !shared { settles } else { stays }
    }
}

/// The players whose view counts on every PC, bit slot - 1: `places` gives for each place its owner (0: nobody), who is to
/// have it, and those near it or not known to be away.
pub(super) fn views(places: impl Iterator<Item = (u32, Option<Due>, u32)>) -> u32 {
    let is_everyones =
        |&(owner, due, _): &(u32, Option<Due>, u32)| owner == 0 || due.is_none_or(|due| due.leaves(owner));
    places.filter(is_everyones).fold(0, |all, (_, _, near)| all | near)
}

/// Those of the `players`, each the slot (0: one of a test, who has no view) and the key of a sector they are in or go to, whose
/// sector has no place in the plan, bit slot - 1.
pub(super) fn aside(players: impl Iterator<Item = (u32, u64)>, has_place: impl Fn(u64) -> bool) -> u32 {
    let those = players.filter(|&(slot, key)| slot != 0 && key != 0 && !has_place(key));
    those.fold(0, |all, (slot, _)| all | 1 << (slot - 1))
}

/// Every PC, at the look of step `tick`: the views that count everywhere (bit slot - 1), when the look asks for those of
/// `asked`. None: all is everybody's, every view counts, and nothing of before is kept, for somebody may join who has not seen it.
pub(super) fn seen(asked: Option<u32>, tick: u64) -> u32 {
    let Some(asked) = asked else {
        forget_views();
        return u32::MAX;
    };
    let mut steps = [0; PLAYERS_MAX];
    steps.iter_mut().zip(&ASKED).for_each(|(step, own)| *step = own.load(Relaxed));
    let views = stays(asked, &mut steps, tick);
    steps.iter().zip(&ASKED).for_each(|(&step, own)| own.store(step, Relaxed));
    let [asked_last, counted] =
        [(&LAST[0], asked), (&LAST[1], views)].map(|(own, now)| own.swap(now, Relaxed));
    let bits = [asked & counted & !asked_last, views & !asked, views ^ counted];
    SEEN_ON.iter().zip(bits).for_each(|(own, bits)| _ = own.fetch_add(bits.count_ones().into(), Relaxed));
    views
}

/// The views that count at step `tick`: those `asked` for, and those asked for in the last `STAYS_SEEN` steps, by `steps` (by a
/// player's slot - 1: when it was last asked for, 0 never), which are brought up to date.
pub(super) fn stays(asked: u32, steps: &mut [u64; PLAYERS_MAX], tick: u64) -> u32 {
    (1..).zip(steps).fold(asked, |all, (slot, step)| {
        if has(asked, slot) {
            *step = tick;
        }
        let counts = *step != 0 && tick <= *step + STAYS_SEEN;
        all | u32::from(counts) << (slot - 1)
    })
}

/// No view is kept.
fn forget_views() {
    ASKED.iter().for_each(|own| own.store(0, Relaxed));
    LAST.iter().for_each(|own| own.store(0, Relaxed));
}

/// A new game.
pub(super) fn forget() {
    forget_views();
    SEEN_ON.iter().for_each(|own| own.store(0, Relaxed));
    BETWEEN.store(0, Relaxed);
    TAKEN.store(u32::MAX, Relaxed);
    NEAR.iter().chain([&ASIDE]).for_each(|own| own.store(u32::MAX, Relaxed));
    BESIDE.iter().for_each(|own| own.store(false, Relaxed));
    let all = [&BETWEEN_STEPS, &WAITED, &ELSEWHERE, &UNSEEN, &ASIDE_LOOKS];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC, at a look: the players near each place of the plan, bit slot - 1, and those `aside`. None: all is everybody's.
pub(super) fn looked(each: Option<&[u32; NAMED_MAX]>, aside: u32) {
    ASIDE.store(each.map_or(u32::MAX, |_| aside), Relaxed);
    ASIDE_LOOKS.fetch_add(aside.count_ones().into(), Relaxed);
    for (place, own) in NEAR.iter().enumerate() {
        own.store(each.map_or(u32::MAX, |each| each[place]), Relaxed);
    }
}

/// The players near the sector at `place`, bit slot - 1, as the last look found them, the same on every PC; 0 as well while all is
/// everybody's and nobody has looked.
pub(super) fn near_to(place: usize) -> u32 {
    let of = NEAR.get(place).map_or(0, |own| own.load(Relaxed));
    if of == u32::MAX { 0 } else { of }
}

/// This PC, at a look: the own player is known to be near the sector at `place`, or is not. See `BESIDE`.
pub(super) fn beside(place: usize, is_near: bool) {
    if let Some(own) = BESIDE.get(place) {
        own.store(is_near, Relaxed);
    }
}

/// This PC's own player may fly into the sector at `place` soon. Each PC's own answer.
pub(super) fn is_beside(place: usize) -> bool {
    BESIDE.get(place).is_some_and(|own| own.load(Relaxed))
}

/// Every PC in the same step: the ships of the players in `slots` (bit slot - 1) lie in no sector that can have an owner.
pub(super) fn between(slots: u32) {
    BETWEEN.store(slots, Relaxed);
    TAKEN.store(slots | travel::views(), Relaxed);
    BETWEEN_STEPS.fetch_add(slots.count_ones().into(), Relaxed);
}

/// See `TAKEN`.
pub(super) fn taken() -> u32 {
    TAKEN.load(Relaxed)
}

/// The view of the player in `slot` counts on every PC, for the ship lies in no sector.
pub(super) fn is_between(slot: u32) -> bool {
    has(BETWEEN.load(Relaxed), slot)
}

/// The player in `slot` must not come into the sector `sector` (0: none, as a super highway) yet: every PC works it out, and the
/// view points of the step running now have that player's on their own PC alone. The same on every PC.
pub(super) fn is_unseen(sector: u64, slot: u32) -> bool {
    sector != 0 && travel::is_there(slot) && {
        let by = worked_by(owner_now(sector), flies::lets_in(sector));
        misses(PLAN.rule(), by, TAKEN.load(Relaxed), slot)
    }
}

/// The same for a ship the player in `slot` is aboard, whose record goes over the line first: the view must count for the sector
/// itself, not only for something else near that player.
pub(super) fn goes_unseen(sector: u64, slot: u32) -> bool {
    is_unseen(sector, slot) || is_seen_elsewhere(sector, slot)
}

/// The view of the player in `slot`, who must not come into the sector `sector` for that, counts by another place alone.
fn is_seen_elsewhere(sector: u64, slot: u32) -> bool {
    sector != 0 && travel::is_there(slot) && {
        let by = worked_by(owner_now(sector), flies::lets_in(sector));
        let known = PLAN.place_of(sector).map_or(&ASIDE, |place| &NEAR[place]);
        is_far_off(PLAN.rule(), by, [known, &BETWEEN].map(|own| own.load(Relaxed)), slot)
    }
}

/// By the `rule`: a sector that the PC in the slot `owner` works out (0: every PC does) is not among what the player in `slot` is
/// near. `near`: the players near it, and those whose ship lies in no sector, who are seen everywhere.
pub(super) fn is_far_off(rule: Option<Rule>, owner: u32, near: [u32; 2], slot: u32) -> bool {
    misses(rule, owner, near[0] | near[1], slot)
}

/// Who works out a sector of the PC in the slot `owner`; 0: all do, for it is nobody's or `flies` on every PC before it opens.
pub(super) const fn worked_by(owner: u32, flies: bool) -> u32 {
    if flies { 0 } else { owner }
}

/// The same by the `rule`, for a sector that the PC in the slot `owner` works out (0: every PC does), with the views `taken`.
pub(super) fn misses(rule: Option<Rule>, owner: u32, taken: u32, slot: u32) -> bool {
    rule == Some(Rule::Near) && owner == 0 && !has(taken, slot)
}

/// Every PC in the same step: one more player waits for that.
pub(super) fn waits_to_be_seen() {
    WAITED.fetch_add(1, Relaxed);
}

/// Every PC in the same step: the player in `slot` waits to come into the sector `sector` with a ship.
pub(super) fn ship_waits(sector: u64, slot: u32) {
    if goes_unseen(sector, slot) {
        waits_to_be_seen();
        ELSEWHERE.fetch_add((!is_unseen(sector, slot)).into(), Relaxed);
    }
}

/// Every PC in the same step: a ship with the player in `slot` has come into the sector `sector`.
pub(super) fn has_come(sector: u64, slot: u32) {
    UNSEEN.fetch_add(goes_unseen(sector, slot).into(), Relaxed);
}

/// `slots` (bit slot - 1) has the player in `slot`.
pub(super) fn has(slots: u32, slot: u32) -> bool {
    slot.checked_sub(1).and_then(|at| slots.checked_shr(at)).is_some_and(|own| own & 1 == 1)
}

/// Add this file's counters to their row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_vi_between", BETWEEN_STEPS.load(Relaxed));
    row.u64("sown_vi_waited", WAITED.load(Relaxed));
    row.u64("sown_vi_unseen", UNSEEN.load(Relaxed));
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_vi_elsewhere", ELSEWHERE.load(Relaxed));
    for (name, own) in ["sown_vk_again", "sown_vk_kept", "sown_vk_turns"].into_iter().zip(&SEEN_ON) {
        row.u64(name, own.load(Relaxed));
    }
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fresh_fields(row: &mut Row<'_>) {
    row.u64("sown_vi_aside", ASIDE_LOOKS.load(Relaxed));
}

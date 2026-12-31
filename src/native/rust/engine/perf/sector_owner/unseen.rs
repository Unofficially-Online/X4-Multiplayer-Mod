//! WHO GOES OUT OF SIGHT STAYS WHERE THEY WERE TOLD LAST, ON EVERY PC. In a sector with an owner only the PC whose player is near
//! shows people walk step by step; on the others they are at the end of each way at once (`persons`). As long as somebody is near,
//! scripts hear from every PC what the owner told. When nobody is near any longer each PC asks its own person: and whoever X4 had
//! stopped on the way stands where they stopped on the owner's PC and at the end of that way on the others.
//! MEASURED (sr19-rocks, kit 0519): X4's script stopped somebody in step 2,678, and player 2 flew off. In 2,729 the script that clears
//! people away searched a dock for them: PC 1 found them there and PC 2 did not. They ended on both, but in another order, and the
//! numbers of the people were unlike from 2,730 to the end.
//!
//! So the owner tells how they are, too, when he tells that nobody is near them any longer, and in the step of that word every PC puts
//! its own person there (`goes`): silently, without an animation, with the place X4 keeps for them (every PC has that one),
//! and without the chair of the end they never came to. X4's script looks after whoever stands on a way every five seconds and sends
//! them off anew: on every PC from the same place now. Whoever stands where they were told to is only laid there to the last bit.
//! WHO WALKS STILL WHEN THEY GO OUT OF SIGHT is told of until they stand (`goes_on`): their walk is not cut off, for a script may wait
//! for its end. Only after `LONGEST` steps they are left as they are (`sown_ou_long`, the goal is 0).
//! Who stands is put so, too, when their sector is everybody's again, and at the end of what `underway` does (`clips`).
//! Whom a script every PC runs has sent off since is at the end of the new way on every PC, or walks: they are left alone.
//! WHO WALKS HERE STILL, THOUGH TOLD TO STAND, is put there as well, and that walk is over. X4 lets somebody walk without a body,
//! too, where this PC has them near by its own count, and then they hang where the walk began until a script puts them. They
//! were left alone, and a script heard how near somebody is by where they hung: MEASURED (rocks43-ore, 1,793 to 1,799), a pilot
//! on the way from a dock to his seat was in his cockpit on the owner's PC (5) and on the dock on the other one (9). That PC alone
//! went on with what is for people near a player, and the games parted in 1,806; rocks38-ore and rocks34-orered did the same.
//! The chair they were on the way to stays theirs, as at the end of X4's own walks (`seats`). It cuts off no walk that this PC's own
//! script has begun: people are sent off by mission scripts alone, which every PC runs, and by no ship's (READ: none of the four
//! actions that move people stands in a ship's script of X4, its expansions or the mods we have), and those are left alone.
//!
//! In `PERF_LATEST`, the same on every PC: `sown_ou` how many went out of sight, `sown_ou_long`, and `sown_ou_sum`, a number made
//! of both. Each PC's own: `sown_ou_put` those who were elsewhere here and are put there: above 0 on a PC that is not the owner says
//! that this stands. `sown_ou_failed`: those who could not be, for something moves them here, or what they were told to be in is no
//! room or is not here: the goal is 0. `sown_ou_walkers`: the owner's, who walked still when they went out of sight. In `PERF_NEWEST`,
//! each PC's own: `sown_ou_walked`, those among `_put` who walked here still; above 0 on a PC that is not the owner says that this
//! was needed and done.
//! Not covered: which numbered stop of a lift somebody stood at who was stopped there.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, gate, lockstep, registry};

use super::events::count;
use super::persons::{self, Person, Stand};
use super::struck::Times;
use super::{attention, local, seats, sent};

/// Nobody who walks out of sight is told of longer: a minute.
const LONGEST: f64 = 1_200.0;
/// A send-off that is older is behind what was told last.
const LATELY: f64 = 40.0;
/// No word of somebody takes so many steps.
const ON_THE_WAY: f64 = 2_000.0;
/// People of a list at most.
const PEOPLE: usize = 1 << 10;
/// `SENT` does not go by sectors.
const ANYWHERE: u64 = 1;

/// The owner's: since when somebody who walks is out of sight.
static AWAY: Times<PEOPLE> = Times::new();
/// Every PC's: in which step a script all of them run sent somebody off last.
static SENT: Times<PEOPLE> = Times::new();
/// See the counters above.
static ALL: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static LONG: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static PUT: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static FAILED: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static WALKED: AtomicU64 = AtomicU64::new(0);
/// See `ALL`.
static WALKERS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    AWAY.clear();
    SENT.clear();
    [&ALL, &LONG, &SUM, &PUT, &FAILED, &WALKED, &WALKERS].iter().for_each(|own| own.store(0, Relaxed));
}

/// Somebody who walks and is out of sight `since` that step is told of still in the step `now`.
pub(super) fn waits(since: f64, now: f64) -> bool {
    now < since + LONGEST
}

/// The owner of the sector `sector`: the person `runtime` there, whom nobody is near to any longer, `walks` still. Whether he goes on
/// telling of them.
pub(super) fn goes_on(runtime: u64, sector: u64, walks: bool) -> bool {
    let now = gate::tick() as f64;
    let since = AWAY.told(runtime, sector);
    if !walks || since.is_some_and(|since| !waits(since, now)) {
        AWAY.left(runtime);
        return false;
    }
    if since.is_some() {
        return true;
    }
    let is_kept = AWAY.tell((runtime, sector, now), |own| registry::find(own).is_none());
    WALKERS.fetch_add(is_kept.into(), Relaxed);
    is_kept
}

/// Somebody is near the person `runtime`, or a script has put them somewhere.
pub(super) fn is_seen(runtime: u64) {
    AWAY.left(runtime);
}

/// Every PC in the same step: the sector `sector` gets an owner, or is nobody's again.
pub(super) fn ends(sector: u64) {
    AWAY.forget(sector);
}

/// Every PC in the same step: a script all of them run sends the person `runtime` off.
pub(super) fn sent_off(runtime: u64) {
    let now = gate::tick() as f64;
    AWAY.left(runtime);
    // Without room the word that is under way counts, as if nobody had sent them off.
    SENT.tell((runtime, ANYWHERE, now), |own| SENT.of(own, ANYWHERE) + ON_THE_WAY < now);
}

/// A script every PC runs has sent the person `runtime` off since `said`, a step.
pub(super) fn is_off_since(runtime: u64, said: u32) -> bool {
    persons::is_old(said, SENT.told(runtime, ANYWHERE))
}

/// Those a script every PC runs has sent off, and in which step last.
pub(super) fn sent_lately() -> impl Iterator<Item = (u64, f64)> {
    SENT.all().map(|(runtime, _, step)| (runtime, step))
}

/// The same for the last steps: what was told last of them may be older than that.
pub(super) fn is_just_off(runtime: u64) -> bool {
    SENT.told(runtime, ANYWHERE).is_some_and(|own| own + LATELY > gate::tick() as f64)
}

/// Every PC in the same step: nobody is near the live `person` any longer, whom all know by `key` and who was `told` so in the end.
/// `is_off`: a script every PC runs has sent them off since then.
pub(super) fn goes(person: Address, key: u64, told: Person, is_off: bool) {
    let how = lockstep::mix(key ^ u64::from(told.walks()) ^ u64::from(is_off) << 1);
    SUM.fetch_add(lockstep::mix(how ^ gate::tick()), Relaxed);
    count(&ALL);
    if told.walks() {
        count(&LONG);
    } else if !is_off {
        stands(person, told);
    }
}

/// What becomes of somebody here who was told to stand somewhere.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Then {
    /// They stand there: they are only laid there to the last bit.
    Laid,
    /// X4 puts them there,
    Put,
    /// and their walk is over with it.
    Ended,
    /// Something moves them, a lift or the like.
    Left,
}

/// How somebody told to stand is `here`; `is_still`: nothing moves them.
pub(super) fn then(here: &Stand, is_still: bool) -> Then {
    match (here.walks, here.is_apart, is_still) {
        (true, ..) => Then::Ended, // the walk itself moves them
        (false, false, _) => Then::Laid,
        (false, true, true) => Then::Put,
        (false, true, false) => Then::Left,
    }
}

/// The live `person` stands where they were `told` to on this PC, and that way, wherever they were, and walks no longer.
/// Whether they lean: then only the place is alike for sure. None: something moves them, or there is no such room.
pub(super) fn stands(person: Address, told: Person) -> Option<bool> {
    let then = then(&persons::stands_now(person, told), persons::is_still(person));
    if then == Then::Laid {
        return persons::lays(person, told);
    }
    let room = registry::find(told.parent).map(Address::of).filter(|&own| attention::is_room(own));
    let is_put = room.filter(|_| then != Then::Left).is_some_and(|room| {
        let pose = persons::pose_of(told);
        let walked = then == Then::Ended;
        local::by_some(|| sent::unsaid(|| seats::moves(person, room, &pose, walked)))
    });
    count(if is_put { &PUT } else { &FAILED });
    WALKED.fetch_add(u64::from(is_put && then == Then::Ended), Relaxed);
    is_put.then_some(false)
}

/// Its part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ou", ALL.load(Relaxed));
    row.u64("sown_ou_long", LONG.load(Relaxed));
    row.hex_u64("sown_ou_sum", SUM.load(Relaxed));
    row.u64("sown_ou_put", PUT.load(Relaxed));
    row.u64("sown_ou_failed", FAILED.load(Relaxed));
    row.u64("sown_ou_walkers", WALKERS.load(Relaxed));
}

/// Its part of the `PERF_NEWEST` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_ou_walked", WALKED.load(Relaxed));
}

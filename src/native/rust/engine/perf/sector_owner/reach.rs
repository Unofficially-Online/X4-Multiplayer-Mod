//! Which sector ahead a player can be in first. The clusters one jump from a player are handed over sector by sector
//! (`travel`): MEASURED in m70r-both, the last of four was everybody's 37 seconds after the player came. Whoever flies
//! fast may be at the next gate before, and in a sector that still has an owner the ships are not at the same places on
//! each PC. So the sector behind the gate a player will be nearest to goes first.
//! The gates of a sector are read once, when a player has come into its cluster; they stand still. MEASURED from X4's
//! maps, 306 gates: from one to the nearest other it is 233 km in the middle, but under 100 km for one in ten; and the
//! side on which the next cluster lies names the nearest gate in three of four cases only, so that would not do.
//! Only the owner asks, about its own sectors, and it may hand them over in any order.
//! And who will be at a gate within twenty seconds, by the way of the last look, counts as being behind it already
//! (`next`): the clusters one jump from there are handed over from then on. Without that a cluster whose gates stand
//! near each other is crossed sooner than its neighbours are everybody's. This has to be the same on every PC, and is:
//! the players' ships are in sectors nobody owns, and every PC looks in the same steps.
//! A LOOK BETWEEN TWO OTHERS LEAVES ALONE WHAT WAS SEEN OF A FLIGHT (`is_due`). Where players are is looked at in one step of
//! `LOOK_EVERY`, and once more in a step in which somebody new waits for a sector (`travel::go`). Whoever is about to go into
//! another PC's sector is such a one from the look on that says so. So the next step looked again, found no look `LOOK_EVERY`
//! steps before it to hold the ship's way against, and forgot them: the sector ahead was never put first nor hurried. MEASURED
//! in four loops of highways from gate to gate (hl15, hl16, hl17, hl19): 606 of 648 waits (`sown_aw_waits`) lasted one step,
//! and 14 of 189 players who came through a gate stood there 10 to 192 steps, seen flying to it for 270 steps before.
//! `sown_re_kept`: such looks while somebody was about to go through a gate, the same on every PC. Above 0 says that this
//! stands and was needed. `sown_aw_longest` begins with the look that sees them come: how long they stood is `sown_ar_longest`.
//! HOW FAR ONE FLIES FROM ONE LOOK TO THE NEXT GOES BY THE GAME'S CLOCK (`flies`): who moved on by more than 20 km was held to be
//! put there. READING: while SETA runs ten steps are 2 seconds of the game or more, and who flies 7 to 10 km a second was never
//! seen to come to a gate. Now it is what somebody at `FASTEST` flies in that time, and 20 km at least. `sown_re_fast`: looks
//! at which a player had flown further than that and was seen as one who flies: the same on every PC.
//! SOMEBODY ON FOOT IS WHERE EVERYBODY WAS TOLD THEY ARE (`afoot::aboard`), not where this PC has them. MEASURED (seated-0593, both
//! logs): player 1 rode a transporter from one station to another; at the look of 1,440 their own PC had them on the second one,
//! the other PC between 1,441 and 1,444, so the two looks took another place (`sown_tv_sum`). READING: with that the sector ahead
//! may be another one on each PC until the next look.
//! Not covered: who flies to a gate that is not the nearest one ahead. How close it was is counted (sown_re_soonest).
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, gate};
use x4::float::to_u32_c;
use x4::math::sqrt;
use x4::{Address, Cell, Row, image, registry};

use super::events::count;
use super::plan::NAMED_MAX;
use super::travel::{LOOK_EVERY, MET};
use super::{Decides, PLAN, afoot, ahead, arrivals, decides, leave, local, melts, pieces, share, told};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// Gates of all sectors, at most: a big game has 323.
const GATES_MAX: usize = 1024;
/// X4's kind of the connection that ties a gate to the one it leads to.
const LEADS_TO: u32 = 5;
/// A player is looked for where the way of the last look ends, gone on for so many looks: ten seconds.
const LOOKS_AHEAD: f32 = 30.0;
/// Who is at a gate in fewer looks than this counts as being behind it: twenty seconds.
const LOOKS_TO_GO: f64 = 60.0;
/// Who comes nearer to a gate by less than this in one look, in metres, does not fly to it.
const COMES: f64 = 1.0;
/// Who moves on by less than this in one look has flown, in metres,
const A_WAY: f64 = 20_000.0;
/// and so has who was no faster than this, in metres a second: the fastest ships travel at a quarter of it.
const FASTEST: f64 = 40_000.0;
/// From the sector behind a gate to another one of its cluster, in kilometres: later than those behind the other gates.
const BEHIND: u32 = 300;
/// No gate is known, or no player: after all others.
const FAR: u32 = 1_000_000;

/// A gate that leads out of a cluster.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Way {
    /// The key of the cluster,
    pub(super) from: u64,
    /// the place of the sector it leads to in the plan,
    pub(super) to: usize,
    /// and where in the cluster it stands, in metres.
    pub(super) at: [f32; 3],
}

/// Where a player's ship was at one look.
#[derive(Clone, Copy)]
struct Seen {
    /// The place of the sector,
    home: usize,
    /// the step,
    tick: u64,
    /// the game's time, in seconds,
    time: f64,
    /// where in the cluster, in metres,
    at: [f32; 3],
    /// where it will be there soon,
    soon: [f32; 3],
    /// and the place of the sector behind the gate it is about to go through.
    next: Option<usize>,
}

/// All that are known.
static GATES: [Cell<Way>; GATES_MAX] = [const { Cell::new(Way { from: 0, to: 0, at: [0.0; 3] }) }; GATES_MAX];
/// How many.
static KNOWN: AtomicUsize = AtomicUsize::new(0);
/// The gates of the sector at this place in the plan are among them.
static READ: [AtomicBool; NAMED_MAX] = [const { AtomicBool::new(false) }; NAMED_MAX];
/// By slot.
static SEEN: [Cell<Option<Seen>>; PLAYERS_MAX + 1] = [const { Cell::new(None) }; PLAYERS_MAX + 1];
/// The last look at which the sector at this place had an owner; 0: none.
static OWNED: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];

/// Sectors whose gates could not be read, or not all.
static UNREAD: AtomicU64 = AtomicU64::new(0);
/// Sectors that went before one with a smaller number, for a player was nearer to them.
static AHEAD: AtomicU64 = AtomicU64::new(0);
/// Looks at which a player was about to go through a gate: the same on every PC.
static COMING: AtomicU64 = AtomicU64::new(0);
/// Looks between two others that left them so: the same on every PC.
static KEPT: AtomicU64 = AtomicU64::new(0);
/// Looks at which a player had flown further than `A_WAY`: the same on every PC.
static FAST: AtomicU64 = AtomicU64::new(0);
/// Players who came into a sector that had an owner before: how often,
static ENTERED: AtomicU64 = AtomicU64::new(0);
/// and the fewest steps it had none by then, by the look.
static SOONEST: AtomicU64 = AtomicU64::new(u64::MAX);

/// See `travel::look_anew`.
pub(super) fn look_anew() {
    KNOWN.store(0, Relaxed);
    READ.iter().for_each(|own| own.store(false, Relaxed));
    SEEN.iter().for_each(|own| own.set(None));
    OWNED.iter().for_each(|own| own.store(0, Relaxed));
}

/// Another session begins.
pub(super) fn forget() {
    look_anew();
    [&UNREAD, &AHEAD, &COMING, &KEPT, &FAST, &ENTERED].into_iter().for_each(|own| own.store(0, Relaxed));
    SOONEST.store(u64::MAX, Relaxed);
}

/// The look of step `tick` is one of those that lie `LOOK_EVERY` steps apart, and not one more because somebody waits.
pub(super) const fn is_due(tick: u64) -> bool {
    tick.is_multiple_of(LOOK_EVERY)
}

/// The look of step `tick`, with the players' slots and the places of their sectors, `homes`: where their ships are,
/// and the gates of one more sector near them.
pub(super) fn look(homes: impl Iterator<Item = (u32, usize)>, tick: u64) {
    if !is_due(tick) {
        if next().next().is_some() {
            count(&KEPT);
        }
        return;
    }
    let time = ahead::now().unwrap_or(0.0);
    for (slot, home) in homes.filter(|&(slot, _)| slot != 0) {
        let Some((seen, at)) = SEEN.get(slot as usize).zip(place_of(slot, home)) else {
            continue; // about to arrive there, or gone
        };
        let before = seen.get();
        // Who teleported has waited for the sector: that says nothing of a flight.
        let mut waited = arrivals::all().filter(|&(own, _)| own == slot).map(|(_, (key, _))| key);
        if before.is_none_or(|before| before.home != home)
            && waited.all(|key| PLAN.place_of(key) != Some(home))
        {
            enters(OWNED[home].load(Relaxed), tick);
        }
        let last = before.filter(|before| {
            PLAN.cluster(before.home) == PLAN.cluster(home)
                && before.tick + LOOK_EVERY == tick
                && flies(before.at, at, time - before.time)
        });
        if last.is_some_and(|last| !flies(last.at, at, 0.0)) {
            count(&FAST);
        }
        let soon = last.map_or(at, |last| soon(last.at, at));
        let next = last.and_then(|last| {
            ways(home).filter_map(|way| Some((looks_to_go(last.at, at, way.at)?, way.to))).min()
        });
        if next.is_some() {
            count(&COMING);
        }
        seen.set(Some(Seen { home, tick, time, at, soon, next: next.map(|(_, to)| to) }));
        let of_cluster = |&place: &usize| PLAN.cluster(place) == PLAN.cluster(home);
        if let Some(place) = (0..PLAN.count()).filter(of_cluster).find(|&place| !READ[place].load(Relaxed)) {
            READ[place].store(true, Relaxed);
            if read(place).is_none() {
                count(&UNREAD);
            }
        }
    }
    for (place, owned) in OWNED.iter().enumerate().take(PLAN.count()) {
        if PLAN.named(place).is_some_and(|(_, owner)| owner != 0) {
            owned.store(tick, Relaxed);
        }
    }
}

/// The slots of the players who are about to go through a gate, the keys of the sectors behind it and the step they
/// were seen in, as `travel` keeps where a player was seen.
pub(super) fn next() -> impl Iterator<Item = (u32, (u64, u64))> {
    let each = (1..).zip(&SEEN[1..]).filter_map(|(slot, seen)| Some((slot, seen.get()?)));
    each.filter_map(|(slot, seen)| Some((slot, (PLAN.named(seen.next?)?.0, seen.tick))))
}

/// The gates that lead out of the cluster of the sector at `home`.
fn ways(home: usize) -> impl Iterator<Item = Way> {
    let all = GATES[..KNOWN.load(Relaxed)].iter().map(Cell::get);
    all.filter(move |way| way.from == PLAN.cluster(home))
}

/// Whether somebody who was at `last` one look and `seconds` of the game ago and is at `now` flew there, or was put there.
pub(super) fn flies(last: [f32; 3], now: [f32; 3], seconds: f64) -> bool {
    let most = (FASTEST * seconds).max(A_WAY);
    share::distance(last, now) <= most * most
}

/// In how many looks somebody is at `gate` who flew from `last` to `now` since the last one. None: not soon.
pub(super) fn looks_to_go(last: [f32; 3], now: [f32; 3], gate: [f32; 3]) -> Option<u32> {
    let far = |at| sqrt(share::distance(at, gate));
    let comes = far(last) - far(now);
    let looks = far(now) / comes;
    (comes >= COMES && looks < LOOKS_TO_GO).then(|| to_u32_c(looks))
}

/// Somebody came into a sector that had an owner at the look of step `owned` last (0: at none), and is there at `tick`.
fn enters(owned: u64, tick: u64) {
    if owned != 0 {
        count(&ENTERED);
        SOONEST.fetch_min(tick.saturating_sub(owned), Relaxed);
    }
}

/// Where in its cluster the ship of the player in `slot` is; None: it is not in the sector at `home`.
fn place_of(slot: u32, home: usize) -> Option<[f32; 3]> {
    let ship = afoot::aboard(slot).or_else(|| view_points::player_ship(slot).map(Address::of))?;
    let (key, _) = PLAN.named(home)?;
    let sector = leave::here(key).filter(|_| local::sector_key(ship.value()) == key)?;
    if decides(key) == Decides::Everyone {
        return share::place_in(ship, cluster_of(sector));
    }
    // By the rule `near` one PC works that place out: they all go by what it told, from there on up.
    let parent = told::hung_on(ship, key)?;
    let ship = Address::new(told::hang(ship, parent));
    told::for_every_pc(|| share::place_in(ship, cluster_of(sector)))
}

/// The cluster `sector` is in.
pub(super) fn cluster_of(sector: Address) -> Address {
    sector.offset(component::PARENT.offset).load_plain::<Address>()
}

/// Where somebody who flew from `last` to `now` since the last look will be soon.
pub(super) fn soon(last: [f32; 3], now: [f32; 3]) -> [f32; 3] {
    core::array::from_fn(|i| now[i] + (now[i] - last[i]) * LOOKS_AHEAD)
}

/// The gates of the sector at `place` that lead out of its cluster are known from now on. None: not all of them.
fn read(place: usize) -> Option<()> {
    let (key, _) = PLAN.named(place)?;
    let sector = leave::here(key)?;
    let gates = image::address(gate::global::VTABLE.rva);
    let count = pieces::under(sector, &MET)?;
    let all = MET[..count].iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    for gate in all.filter(|own| own.load_plain::<Address>() == gates) {
        let other = melts::other_end(gate, LEADS_TO);
        let to = Some(other).filter(|other| !other.is_null()).map(|other| local::sector_key(other.value()));
        let Some(to) = to.and_then(|key| PLAN.place_of(key)) else {
            continue; // it leads nowhere yet
        };
        if PLAN.cluster(to) == PLAN.cluster(place) {
            continue;
        }
        let known = KNOWN.load(Relaxed);
        let at = share::place_in(gate, cluster_of(sector))?;
        GATES.get(known)?.set(Way { from: PLAN.cluster(place), to, at });
        KNOWN.store(known + 1, Relaxed);
    }
    Some(())
}

/// The turn of the sector at `place`, one jump from the players at `homes`: the smaller the sooner one can be there.
pub(super) fn turn(homes: impl Iterator<Item = (u32, usize)>, place: usize) -> u32 {
    let each = homes.filter_map(|(slot, home)| {
        let seen = SEEN.get(slot as usize)?.get().filter(|seen| seen.home == home)?;
        let there = ways(home).filter(|way| PLAN.cluster(way.to) == PLAN.cluster(place));
        nearest(seen.soon, there.map(|way| (way.to == place, way.at)))
    });
    each.min().unwrap_or(FAR)
}

/// How many kilometres it is from `at` to the nearest of these gates, by whether they lead to the very sector.
pub(super) fn nearest(at: [f32; 3], gates: impl Iterator<Item = (bool, [f32; 3])>) -> Option<u32> {
    let far = |gate| to_u32_c(sqrt(share::distance(at, gate)) / 1000.0);
    gates.map(|(is_there, gate)| far(gate) + if is_there { 0 } else { BEHIND }).min()
}

/// The owner hands over the sector at `place`; `first` is the one with the smallest number among those of its kind.
pub(super) fn goes(place: usize, first: Option<usize>) {
    if first.is_some_and(|first| first < place) {
        count(&AHEAD);
    }
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_re_fast", FAST.load(Relaxed));
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_re_gates", KNOWN.load(Relaxed) as u64);
    row.u64("sown_re_unread", UNREAD.load(Relaxed));
    row.u64("sown_re_ahead", AHEAD.load(Relaxed));
    row.u64("sown_re_coming", COMING.load(Relaxed));
    row.u64("sown_re_kept", KEPT.load(Relaxed));
    row.u64("sown_re_entered", ENTERED.load(Relaxed));
    row.u64("sown_re_soonest", Some(SOONEST.load(Relaxed)).filter(|&least| least != u64::MAX).unwrap_or(0));
}

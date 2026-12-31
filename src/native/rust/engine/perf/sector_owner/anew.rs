//! WHAT A SHIP'S AUTOPILOT KEEPS OF WHAT IS AROUND IT BEGINS ANEW wherever its radar does (`radars`): in the step a sector is
//! handed over and in the step it opens, when a ship crosses the border of one with an owner, when one is put once more: there
//! before X4 flies it on over the steps its record took (`onward`), else each PC flies it by what it had seen itself.
//! Four things decide how it flies past others. No turn and no record tells the first three, nor do the looks see them
//! (`equal`): how long the list is stands in a late join's record, and is left out there (own_snap/sums.h).
//! - THE LIST of what it gives way to. X4 makes it anew when the radar has looked at another time than the list is of. A radar
//!   that begins anew has not looked, and its last look is of a time that no list has (`radars::never`). So X4 makes the list in
//!   the next step out of what the radar was told, if anything, and again with the radar's first look. Nothing is to be done
//!   here, and to set the list's own time to the same would keep it (found by fight-move).
//! - THE WAY around it, worked out beside the step. One that is ready is given back unread, as at a late join
//!   (own_snap/anew_of.h).
//! - WHAT THE PROBE AHEAD HIT: up to 18 pushes away from it, the last thing hit and its point, in two banks. X4 carries them
//!   from step to step until the probe is due, every one to two seconds, and a ship without a scene around it keeps them for
//!   as long as it has none. Both banks are empty from now on, and a probe that is on looks some steps later, in the same one on
//!   every PC: behind the first posing of all bodies there (`poses`, `POSED`).
//!   THE FAULT, until 0555 it looked in the very next step: that is before the bodies are posed, so on a PC that had just made or
//!   moved them the ray met one where it did not stand on the others. MEASURED (share-audit, the logs of set 3): in
//!   s3-0553h-16-meet-resync two ships of the whole game had a probe that looked in the step behind the hand-over of 1,007,
//!   8de3f and 8de52, and these two parted, 8de3f in 1,031 by some last digits of its speed, about 8 steps after the first of
//!   them; in s3-0553h-19-mods 9b3e3 was one of six. In walk53f-meet-b five of 2,277 lists were unlike, all in what the probe had
//!   hit last, 0 to 33 steps behind an opening. No look sees that, so each of those sectors opened as alike. That the ray met a
//!   body not yet posed is INFERENCE.
//!   AND NOBODY ELSE MAKES IT DUE SOONER. `nav_cadence` makes a ship's probe due at once in the first step in which a PC flies it
//!   near, by a table each PC has for itself. MEASURED (share-audit, 37 games on 0553h): in 14 windows with an opening or a
//!   hand-over one PC had such ships and the other none, 0 and 24 in s3-0553h-27-meet. So a ship whose probe is set here counts
//!   as one that has been near, on every PC (`nav_cadence::probe_is_set`).
//!   `sown_an_later`: probes that wait for this, the same on every PC. `X4MP_PROBE_LATER=0`: in the next step, for a counter-proof.
//! - WHAT THE SHIP CAN DO, its speeds and turns, which X4 works out anew every one to two seconds. When that is due is told,
//!   but a PC that steers a ship of the save for the first time does it at once (`nav_cadence`), and what sat near one player
//!   alone was steered on their PC only. So it is due in the next step on every PC, as the probe is.
//! READING; no game has shown the fault with a sector that has an owner. Without one, a single probe in other steps on two PCs
//! was enough for a ship to part (docs/native/history/nav_cadence.md).
//! A LONG WAY that is asked for and not answered yet is called back (`sown_an_asks`, `sown_an_called`): at a hand-over the
//! owner alone has such a question, and its answer would come on that PC alone.
//! NOT COVERED: a way that is still worked on is there afterwards (`sown_an_left`).
use core::ffi::CStr;
use core::ops::Range;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{navigation_agent, navigation_controller, navigation_probe};
use x4::{Address, Cell, Row, gate, lockstep, net};

use super::ahead::now;
use super::pieces::us_since;
use super::{kept, leave, pieces, poses, wings};
use crate::core::gate::c_api::gate_step_dt_c;
use crate::determinism::navigation::nav_cadence;
use crate::perf::pipe_path;
use crate::session::join::join_world::avoidance_refresh;

/// What `pieces::anew` found (own_snap/anew_of.h): a way that was given back,
const BACK: u32 = 1;
/// one that was not ready and is there still,
const LEFT: u32 = 2;
/// a long way that is asked for,
const ASKS: u32 = 4;
/// and that this was called back.
const CALLED: u32 = 8;

/// In the probe's block, for each of two banks that take turns: 18 pushes of 16 bytes,
const PUSHES: Range<usize> = 0x50..0x290;
/// and the last thing that was hit: the numbers of both banks,
const HIT: Range<usize> = 0x3b0..0x3e0;
/// and behind them where, 16 bytes each, of which X4 leaves the last four as they were.
const WHERE: usize = 0x3c0;
/// So many seconds a probe that is not to look has till it does: longer than X4 flies any ship on at once.
pub(super) const RESTS: f64 = 3600.0;

/// See `waits`: longer than a sector is behind and makes up for that, 240 steps at the most (`missed`).
pub(super) const WAITS: f64 = 8.0;

/// The longest step a session has, in seconds: where steps grow meanwhile all bodies are posed by then all the same.
const LONGEST: f64 = 0.05;

/// The switch.
const SWITCH: &CStr = c"X4MP_PROBE_LATER";
/// See `SWITCH`.
static IS_LATER: AtomicBool = AtomicBool::new(true);
/// Probes that look behind the posing of the bodies around them: the same on every PC.
static LATER: AtomicU64 = AtomicU64::new(0);

/// Autopilots that began anew,
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// those of them whose probe is on,
static PROBES: AtomicU64 = AtomicU64::new(0);
/// those that work out in the next step what their ship can do,
static ABLE: AtomicU64 = AtomicU64::new(0);
/// and one number of which and when. The same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those whose probe had hit something: here two PCs could have parted.
static HAD: AtomicU64 = AtomicU64::new(0);
/// Ways that were given back,
static BACKS: AtomicU64 = AtomicU64::new(0);
/// were not ready,
static LEFTS: AtomicU64 = AtomicU64::new(0);
/// are asked for: each PC's own numbers, as the one before them,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and were called back: as many.
static CALLED_BACK: AtomicU64 = AtomicU64::new(0);
/// The longest time in microseconds.
static US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_LATER.store(!(length == 1 && text[0] == b'0'), Relaxed);
    [&LATER, &SHIPS, &PROBES, &ABLE, &SUM, &HAD, &BACKS, &LEFTS, &ASKED, &CALLED_BACK, &US]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// A probe that begins anew at `now`, with steps of `step` seconds, is due then: behind `poses::POSED` of the longest steps, or,
/// not `is_later`, over by the next one.
pub(super) fn looks_at(now: f64, step: f64, is_later: bool) -> f64 {
    if is_later { now + (poses::POSED as f64 + 0.5) * step.max(LONGEST) } else { now - step }
}

/// `looks_at` in this step.
fn looks(now: f64) -> f64 {
    looks_at(now, gate_step_dt_c(), IS_LATER.load(Relaxed))
}

/// Every PC in the same step, behind all that is put in it: the autopilots of the ships among `objects` begin anew.
pub(super) fn of(objects: &[Cell<u64>]) {
    let Some(now) = now() else { return };
    let from = x4::os::performance_counter();
    let due = now - gate_step_dt_c(); // over by the next step, as nav_cadence has it for a ship's first
    let looks = looks(now);
    pipe_path::before_lock(); // a pass at work reads what goes here
    for runtime in objects.iter().map(Cell::get) {
        let Some(agent) = wings::agent_of(runtime) else { continue };
        let found = pieces::anew(agent);
        let (is_on, had) = clears(agent.offset(navigation_agent::proposed::PROBE), looks);
        let is_able = kept::steered_by(agent).is_some_and(|(_, own)| {
            nav_cadence::probe_is_set(own);
            works_out(own, due)
        });
        for (is_so, counter) in [
            (found & BACK != 0, &BACKS),
            (found & LEFT != 0, &LEFTS),
            (found & ASKS != 0, &ASKED),
            (found & CALLED != 0, &CALLED_BACK),
            (had, &HAD),
        ] {
            counter.fetch_add(is_so.into(), Relaxed);
        }
        // What only this PC has is in no number that all of them have.
        if let Some(key) = leave::key_of(runtime).filter(|_| !leave::only_here(runtime)) {
            SHIPS.fetch_add(1, Relaxed);
            PROBES.fetch_add(is_on.into(), Relaxed);
            LATER.fetch_add((is_on && looks > now).into(), Relaxed);
            ABLE.fetch_add(is_able.into(), Relaxed);
            SUM.store(sum(SUM.load(Relaxed), key, is_on, gate::tick()), Relaxed);
        }
    }
    US.fetch_max(us_since(from), Relaxed);
}

/// Every PC in the same step: the ships of `agents` were on their way on their owner's PC alone till now, and are where that has
/// them (`missed`). What they can do, and what is ahead of them, X4 works out for all of them in the next step. How many ships
/// work out the first.
pub(super) fn again(agents: impl Iterator<Item = Address>) -> u64 {
    let Some(now) = now() else { return 0 };
    let due = now - gate_step_dt_c();
    let looks = looks(now);
    pipe_path::before_lock(); // as in `of`
    let works = |agent: Address| {
        clears(agent.offset(navigation_agent::proposed::PROBE), looks);
        kept::steered_by(agent).is_some_and(|(_, own)| {
            nav_cadence::probe_is_set(own);
            works_out(own, due)
        })
    };
    agents.map(|agent| u64::from(works(agent))).sum()
}

/// While the ships of a sector are further on on its owner's PC than on the others (`missed`): what the ship of `agent` can do is
/// not worked out until `again` says so. By itself this ends after `WAITS` seconds, whatever becomes of the sector.
pub(super) fn waits(agent: Address) {
    if let Some((now, (_, own))) = now().zip(kept::steered_by(agent)) {
        works_out(own, now + WAITS);
    }
}

/// Every PC, before X4 flies the ship of `agent` on over steps that are gone (`onward`): its probe hit nothing and does not
/// look, for what it would hit is what is around the ship on this PC now.
pub(super) fn is_blind(agent: Address) {
    if let Some(now) = now() {
        clears(agent.offset(navigation_agent::proposed::PROBE), now + RESTS);
    }
}

/// Behind that: it looks as one that begins anew does (`of`).
pub(super) fn sees_again(agent: Address) {
    if let Some(now) = now() {
        clears(agent.offset(navigation_agent::proposed::PROBE), looks(now));
        if let Some((_, own)) = kept::steered_by(agent) {
            nav_cadence::probe_is_set(own);
        }
    }
}

/// What the autopilot `agent` keeps of what is around its ship, for a test's row: how many things it gives way to, and a number each
/// for these, for the pushes away from what its probe hit, and for the last thing that was hit. 0: nothing. Which of the two banks
/// a thing is in makes no difference.
pub(super) fn sees(agent: Address) -> [u64; 4] {
    let probe = agent.offset(navigation_agent::proposed::PROBE);
    let one = |part: Range<usize>| {
        part.step_by(size_of::<u64>()).fold(0, |sum, word| {
            let own = probe.offset(word).load_plain::<u64>();
            if sum | own == 0 { 0 } else { lockstep::mix(sum ^ own) }
        })
    };
    let both = |part: Range<usize>| {
        let half = part.start + part.len() / 2;
        one(part.start..half).wrapping_add(one(half..part.end))
    };
    let (count, ways) = avoidance_refresh::contacts_of(agent).unwrap_or((0, 0));
    let bank = |which: usize| {
        let runtime = probe.offset(HIT.start + 8 * which).load_plain::<u64>();
        let key = if runtime == 0 { 0 } else { leave::key_of(runtime).unwrap_or(1) };
        hit(key, probe.offset(WHERE + 16 * which).load_plain::<[u32; 3]>())
    };
    [count.into(), if count == 0 { 0 } else { ways }, both(PUSHES), bank(0).wrapping_add(bank(1))]
}

/// One number of what a bank says was hit last: its key (0: nothing) and where. Until kit 0570 the second bank's went in by its
/// runtime ID, which is another one on each PC (READING; MEASURED in join70-friend: this number alone was unlike of four ships that
/// gave way to the same things on both PCs).
pub(super) fn hit(key: u64, place: [u32; 3]) -> u64 {
    if key == 0 {
        return 0;
    }
    place.into_iter().fold(lockstep::mix(key), |sum, own| lockstep::mix(sum ^ u64::from(own)))
}

/// What C asks (session/own_snap/solvers_of.h, sums.h).
mod to_c {
    use x4::Address;
    use x4::c::slice_mut;

    use super::avoidance_refresh::looked_of;

    x4::c_api_function! { [] x4sown sees(agent: usize, to: *mut u64) =
    slice_mut(to, 4).copy_from_slice(&super::sees(Address::new(agent))) }

    x4::c_api_function! { [] x4sown looked(agent: usize) -> u64 = looked_of(Address::new(agent)).unwrap_or(0) }
}

/// The probe with the block `probe` has hit nothing, and one that is on looks when it is `due`.
/// Whether it is on, and whether it had hit something.
pub(super) fn clears(probe: Address, due: f64) -> (bool, bool) {
    let mut had = false;
    for at in [PUSHES, HIT].into_iter().flat_map(|part| part.step_by(size_of::<u64>())) {
        let word = probe.offset(at);
        had |= word.load_plain::<u64>() != 0;
        word.store_plain::<u64>(0);
    }
    let is_on = probe.offset(navigation_probe::ENABLED).load_plain::<u8>() != 0;
    if is_on {
        probe.offset(navigation_probe::DUE).store_plain::<f64>(due);
    }
    (is_on, had)
}

/// What the ship of the controller `own` can do is worked out when it is `due`: in the next step, when that is over by then. True:
/// X4 does that for this one.
pub(super) fn works_out(own: Address, due: f64) -> bool {
    let is_on = own.offset(navigation_controller::PARAMS_ENABLED).load_plain::<u8>() != 0;
    if is_on {
        own.offset(navigation_controller::PARAMS_DUE).store_plain::<f64>(due);
    }
    is_on
}

/// `before` with one ship more, whose probe `is_on`, in step `tick`: in whatever order they come.
pub(super) const fn sum(before: u64, key: u64, is_on: bool, tick: u64) -> u64 {
    before.wrapping_add(lockstep::mix(lockstep::mix(lockstep::mix(key) ^ is_on as u64) ^ tick))
}

/// The part of the `PERF_NEWER` row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_an_able", ABLE.load(Relaxed));
    row.u64("sown_an_called", CALLED_BACK.load(Relaxed));
    row.u64("sown_an_later", LATER.load(Relaxed));
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_an_ships", SHIPS.load(Relaxed));
    row.u64("sown_an_probes", PROBES.load(Relaxed));
    row.hex64("sown_an_sum", SUM.load(Relaxed));
    row.u64("sown_an_had", HAD.load(Relaxed));
    row.u64("sown_an_backs", BACKS.load(Relaxed));
    row.u64("sown_an_left", LEFTS.load(Relaxed));
    row.u64("sown_an_asks", ASKED.load(Relaxed));
    row.u64("sown_an_us", US.load(Relaxed));
}

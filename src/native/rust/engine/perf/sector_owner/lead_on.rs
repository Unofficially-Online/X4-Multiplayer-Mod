//! WHEN A WAY TO A SHIP IS GOOD NO MORE.
//!
//! X4 keeps with the last point of a way to a ship where that ship was as the way was laid, a place in its sector (0xeaa410;
//! READING). In each full update of a pilot it looks whether the ship is still there (0xe8d850): in another cluster, or over 50 km
//! away, and also over 50 km from the pilot, and the whole way is thrown away. The pilot's ship stands still, and its script hears
//! that the target is no good. A ship of a sector with an owner lies elsewhere on each PC between two turns, so that place is
//! another on each, and so is the answer.
//!
//! MEASURED (0564, 0566 and 0568, the same scene at the same step each time; borders68-legs, both logs): the test's ship
//! 800002b8f15c5807, in a sector every PC works out, was sent after 1f0c0 in 3,008, when that one's flight had it 76 km apart on the
//! two PCs. In 3,028 1f0c0 crossed into another zone, on both in the same step. From its next full update, 3,032, the pursuer stood on
//! PC 2 and flew on on PC 1, until both had a new order in about 3,104. X4 had counted no 'no way' for it, and none of the numbers
//! its speed is made of was another. That it was this look is READING; `sown_yw_else` in such a game says yes or no.
//!
//! So for a ship that every PC works out, after any other ship, the answer goes by what is the same on every PC: the way is good as
//! long as the target is in the sector the way was laid to, and it ends when it is in another one. Ships change sectors in the same
//! step everywhere. Whether a sector has an owner now is not asked: one handed back to everybody after the way was laid had an
//! owner's place in it, and that would be compared with the common one (share-audit's find).
//! WHAT IS OTHERWISE THAN IN X4, from the first step in which sectors may have owners: a target that has gone more than 50 km within
//! one sector is still flown after on the old way. That way ends at the ship, not at the place it had, so the pilot gets there, but
//! X4 would have looked for a new one. And the way ends at a change of sector also when the pilot is within 50 km of the ship.
//! A way to a ship that is on a super highway, and was as the way was laid, is X4's: nobody owns that, the places are the same.
//!
//! X4 does this on the threads that work out the ways, several at once. Here its own look is kept: for the time of it the place is
//! taken from the point, when the way is to stay, or moved out of the world, when it is to end. So X4 itself throws the way away
//! and says so to the script. Nobody else reads the points of a ship while its way is looked at.
//! The point goes out a thousand times as far as the place it keeps. X4 turns the one with the ship and the other with the sector,
//! and measures between the two (0xeab2c0, READING): out equally far they were one and the same for a ship that is not turned
//! in its sector. MEASURED with both at `OUT_OF_THE_WORLD` (seen-0570-lead, both logs): X4 kept the way of 65274 to 8d3cb in 7,824,
//! 7,836 and 7,848, though it was to end. That it was this is INFERENCE; `sown_yw_kept_last` tells it if it comes again.
//! In `PERF_SINCE`: `sown_yw_ended`, ways that ended here, and `sown_yw_sum`, made of the step, the ship and its target, are the
//! same on every PC, and `sown_yw_last` names them, `step:ship:target`. `sown_yw_seen` counts the looks at such ways: above 0 says
//! that this stands. Each PC's own: `sown_yw_else`, looks in which the way stayed though this PC had the target over 50 km from
//! where it was laid to, with an owner of that sector now, above 0 on any PC: the case has come up; `sown_yw_else_last` names the
//! last, with the kilometres. `sown_yw_far` counts the same without an owner: alike on every PC but behind a handing back.
//! `sown_yw_lost`, ways X4 threw away for something else although this one was to stay, and `sown_yw_kept`, such it did not throw
//! away although they were to end: both goal 0; `sown_yw_kept_last` names the last of these, with the kilometres X4 saw from where
//! the way was laid to. `sown_yw_open`, looks left to X4 because the way does not say in which sector its
//! target was: above 0, and such a one could still end on one PC alone.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{flight_point, nav_point, navigation_agent};
use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Address, Cell, Row, gate, image, lockstep, registry};

use super::events::count;
use super::lasts::Lasts;
use super::wanted::x4s;
use super::{attention, chased, leave, local, owner_now, wings};

/// X4 looks at the points of a way: (the Agent, where what is to be said is put). What it answers nobody reads.
type LookFn = extern "C" fn(agent: Address, says: usize) -> u64;
const LOOK: Function = navigation_agent::function::CHECK_PATH_TARGETS;
/// `mov [rsp+10h], rdx`: what it begins with.
const HEAD: [u8; 5] = [0x48, 0x89, 0x54, 0x24, 0x10];
/// Our place in X4. The call in the update of an Agent is none: the world hash sums the bytes of that function in every look.
static FACT: facts::Site = facts::Site::new(LOOK.rva, &HEAD, None, 0, SiteKind::Entry, 0);
/// How far what a point hangs on is from where it was then, in square metres; less than 0: the point has no such place.
type AwayFn = extern "C" fn(point: Address) -> f32;
/// See `AwayFn`.
const AWAY: u32 = 0xea_b2c0;
/// From here on X4 takes it for too far: 50 km.
const TOO_FAR: f32 = 2.5e9;

/// A point of a way in bytes.
const POINT: usize = flight_point::proposed::SIZE as usize;
/// In a point, and in the one it keeps for where its target was: the place, x first.
const PLACE: usize = flight_point::proposed::DATA as usize;
/// More points than any way has.
const POINTS: usize = 256;
/// Metres. No place in a sector is as far out.
const OUT_OF_THE_WORLD: f32 = 1e9;
/// Metres. Beside this the one above is nothing, whichever way the ship is turned; its square still is a number.
const FAR_OUT_OF_IT: f32 = 1e12;
/// The random word's domain of `SUM`, "X4LLEADS".
const DOMAIN: u64 = 0x5834_4c4c_4541_4453;

/// See `sown_yw_seen`,
static SEEN: AtomicU64 = AtomicU64::new(0);
/// `sown_yw_ended`,
static ENDED: AtomicU64 = AtomicU64::new(0);
/// `sown_yw_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_yw_else`,
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// `sown_yw_far`,
static FAR: AtomicU64 = AtomicU64::new(0);
/// `sown_yw_open`,
static OPEN: AtomicU64 = AtomicU64::new(0);
/// `sown_yw_lost`,
static LOST: AtomicU64 = AtomicU64::new(0);
/// `sown_yw_kept`,
static KEPT: AtomicU64 = AtomicU64::new(0);
/// `sown_yw_last`
static LAST: Lasts<3, 8> = Lasts::new();
/// `sown_yw_else_last`
static ELSE_LAST: Lasts<4, 8> = Lasts::new();
/// and `sown_yw_kept_last`.
static KEPT_LAST: Lasts<4, 8> = Lasts::new();

/// What is to become of a way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// X4's own look says it.
    X4s,
    /// It is good.
    Stays,
    /// It is thrown away.
    Ends,
}

/// The way was laid to a ship in the sector at `laid`, null: on a super highway, none: X4 did not keep it. That ship is in the one
/// at `now`, null as above.
pub(super) fn becomes(laid: Option<Address>, now: Address) -> Way {
    match laid {
        None => Way::X4s,
        Some(laid) if laid != now => Way::Ends,
        Some(laid) if laid.is_null() => Way::X4s,
        Some(_) => Way::Stays,
    }
}

/// The points of the way an Agent flies, {begin, end}.
fn points(agent: Address) -> [usize; 2] {
    let list = agent.offset(navigation_agent::PATH_FIRST);
    [0, size_of::<usize>()].map(|at| list.offset(at).load_plain::<usize>())
}

/// The place `point` keeps for where its target was, null: none.
fn kept(point: Address) -> Address {
    point.offset(flight_point::SUB_POINT).load_plain::<Address>()
}

/// The last point of the way of `agent` that hangs on a ship and keeps where that one was, and the ship.
fn to_a_ship(agent: Address) -> Option<(Address, Address)> {
    let [begin, end] = points(agent);
    let many = if begin == 0 { 0 } else { end.saturating_sub(begin) / POINT };
    (0..many.min(POINTS)).rev().find_map(|i| {
        let point = Address::new(begin).offset(i * POINT);
        let target = point.offset(nav_point::REFERENCE).load_plain::<u64>();
        (!kept(point).is_null()).then(|| chased::flown_after(target)).flatten().map(|ship| (point, ship))
    })
}

/// What X4's look did with the way: its answer, and whether the way is still there.
pub(super) type Looked = (u64, bool);

/// X4's `look`, with `way` for the way whose last point is `point`. The points are as they were behind it when the way is still there.
pub(super) fn looked(point: Address, way: Way, look: impl FnOnce() -> Looked) -> Looked {
    let was = kept(point);
    match way {
        Way::X4s => look(),
        Way::Stays => {
            // Without such a place X4 asks nothing about this point but whether its target is there.
            point.offset(flight_point::SUB_POINT).store_plain(Address::NULL);
            let own = look();
            if own.1 {
                point.offset(flight_point::SUB_POINT).store_plain(was);
            }
            own
        }
        Way::Ends => {
            let places = [was, point].map(|own| own.offset(PLACE));
            let were = places.map(|own| own.load_plain::<f32>());
            places[0].store_plain(OUT_OF_THE_WORLD);
            places[1].store_plain(FAR_OUT_OF_IT);
            let own = look();
            if own.1 {
                places.iter().zip(were).for_each(|(own, x)| own.store_plain(x));
            }
            own
        }
    }
}

/// Of a distance in square metres, as X4 says it.
fn kilometres(squared: f32) -> u64 {
    ((squared / 1e6) as u64).isqrt()
}

/// X4 looks whether the way of `agent` is still good, on any thread that works out ways.
extern "C" fn on_look(agent: Address, says: usize) -> u64 {
    let Some(x4s_look) = X4S_OWN.get() else { return 0 }; // never: it is there before our place is
    let look = || x4s_look(agent, says);
    if !super::may_decide() || agent.is_null() || wings::side_of(agent) != 0 {
        return look();
    }
    let Some((point, ship)) = to_a_ship(agent) else {
        return look();
    };
    // The same way up from both, so that a sector X4 counts as one and we do not is none for both.
    let sector = |own: usize| local::sector_of(own).unwrap_or(Address::NULL);
    let place = registry::find(kept(point).offset(nav_point::REFERENCE).load_plain());
    let (laid, now) = (place.map(|own| sector(Address::of(own).value())), sector(ship.value()));
    let way = becomes(laid, now);
    if laid.is_none() && !now.is_null() {
        count(&OPEN);
    }
    if way == Way::X4s {
        return look();
    }
    count(&SEEN);
    let own = agent.offset(navigation_agent::COMPONENT).load_plain::<Address>();
    let who = || [own, ship].map(|one| leave::key_by_all(attention::runtime_of(one)).unwrap_or(0));
    if way == Way::Stays {
        let away = x4s::<AwayFn>(AWAY)(point);
        let is_far = away > TOO_FAR;
        let has_owner = is_far && owner_now(local::sector_key(now.value())) != 0;
        if is_far && !has_owner {
            count(&FAR);
        }
        if has_owner {
            count(&ELSEWHERE);
            let [ship, target] = who();
            ELSE_LAST.add([gate::tick(), ship, target, kilometres(away)]);
        }
    } else {
        count(&ENDED);
        let [ship, target] = who();
        SUM.fetch_add(lockstep::seed(DOMAIN, gate::tick(), ship, target, 0, 0), Relaxed);
        LAST.add([gate::tick(), ship, target]);
    }
    let (said, is_there) = looked(point, way, || {
        let before = points(agent);
        let said = look();
        let is_there = points(agent) == before;
        if is_there && way == Way::Ends {
            let [ship, target] = who();
            KEPT_LAST.add([gate::tick(), ship, target, kilometres(x4s::<AwayFn>(AWAY)(point))]);
        }
        (said, is_there)
    });
    match (way, is_there) {
        (Way::Stays, false) => count(&LOST),
        (Way::Ends, true) => count(&KEPT),
        _ => {}
    }
    said
}

/// See `FACT`.
static SITE: Site = Site::new();
/// The page with the way to `on_look`, and from `BACK` on X4's own function.
static PAGE: Cell<Option<CodePage<4096>>> = Cell::new(None);
/// See `PAGE`.
const BACK: u32 = 64;
/// X4's own function.
static X4S_OWN: Cell<Option<LookFn>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// The place is ours.
const OURS: u32 = 1;
/// It could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// The page is written, and our place points at it.
fn aim() -> bool {
    let aim_entry = |page: CodePage<4096>| {
        SITE.aim_entry(&FACT, c"sector_owner_lead_on", page.address_at(0));
        SITE.aimed()
    };
    let Some(page) = PAGE.get().or_else(|| CodePage::near(&FACT, aim_entry)) else { return false };
    PAGE.set(Some(page));
    let resume = image::address(FACT.rva).offset(HEAD.len());
    let written =
        page.write(|to| to.jump(0, Code::of(on_look as LookFn)) && to.trampoline(BACK, &HEAD, resume));
    X4S_OWN.set(page.address_at(BACK).and_then(|own| own.as_c_fn::<LookFn>()));
    written && X4S_OWN.get().is_some() && aim_entry(page)
}

/// The place is ours.
fn install() -> bool {
    if !image::mapped(LOOK.rva) || !image::mapped(AWAY) || !aim() {
        return false;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let is_in = SITE.installed() || SITE.install();
    frozen.thaw();
    is_in
}

/// At the start of a step, on the frame thread, when no way is being worked out: the place is ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    if STATE.swap(X4S, Relaxed) != OURS {
        return true;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let is_out = !SITE.installed() || SITE.restore();
    frozen.thaw();
    is_out
}

/// A way to a ship is thrown away by where this PC has that ship, though its sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// Another session begins.
pub(super) fn forget() {
    [&SEEN, &ENDED, &SUM, &ELSEWHERE, &FAR, &OPEN, &LOST, &KEPT]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
    [&ELSE_LAST, &KEPT_LAST].into_iter().for_each(Lasts::clear);
    LAST.clear();
}

/// The part of the `PERF_SINCE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_yw_seen", SEEN.load(Relaxed)).u64("sown_yw_ended", ENDED.load(Relaxed));
    row.hex64("sown_yw_sum", SUM.load(Relaxed)).u64("sown_yw_else", ELSEWHERE.load(Relaxed));
    row.u64("sown_yw_far", FAR.load(Relaxed)).u64("sown_yw_open", OPEN.load(Relaxed));
    row.u64("sown_yw_lost", LOST.load(Relaxed)).u64("sown_yw_kept", KEPT.load(Relaxed));
    LAST.field(row, "sown_yw_last");
    ELSE_LAST.field(row, "sown_yw_else_last");
    KEPT_LAST.field(row, "sown_yw_kept_last");
}

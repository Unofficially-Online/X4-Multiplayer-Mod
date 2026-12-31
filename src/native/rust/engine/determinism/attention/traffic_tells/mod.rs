//! X4MP_TRAFFIC_TELLS (default `1`): who is in a small traffic that is over hears it when its last flight is over, not when
//! this PC has drawn the last of it.
//!
//! A big ship that is being built, or gets its goods by drones, waits in its dock for X4's event that it is in no small traffic
//! any longer. X4 posts it as it takes the traffic away: in its pass, once in four steps, when the traffic's time is up, its
//! flights are over and a count in it is 0 (READING: 0x831440, 0x8bb8a0). That count is of what is drawn: the way of a ship of the
//! traffic, and each copy of that way X4 gives to an effect that goes on moving like the ship (0xd64820 adds one, 0xe33f10 takes
//! it off). How long an effect lives is each PC's own. So the event could come in another step on each.
//! MEASURED (lays79-aside, a test game with shared sectors on kit 0586, in a sector every PC worked out; player 2 stood there,
//! player 1 did not): a destroyer built in a yard heard it in step 6,428 on PC 1 and in 6,436 on PC 2, the script of its dock
//! began apart, took shared numbers, and the worlds parted. The traffic's groups, its dice and its drones were the same on both.
//! That an effect on PC 2 was what it waited for is INFERENCE: no row said so. `dq_held` does now. Nothing in it is of the shared
//! sectors, so every game can have it; no player's report shows it.
//!
//! So whoever is in such a traffic hears it from us, in the pass in which X4 would tell them if nothing were drawn, by X4's own
//! event, and then nobody is in it any longer (`who::let_go`): X4 takes it away when it likes and has nobody to tell. X4 asks for
//! the count for a reason, as the copies point to the traffic: so nothing is taken away sooner than before. What X4 waits for
//! besides, the drones themselves until they are gone, is the same on every PC: the event comes a pass or two earlier than in
//! X4 alone.
//!
//! In the status row: `dq_armed` 1: this stands, 2: refused. `dq_over`: traffic that was over with somebody in it, and `dq_told`,
//! who heard it, with `dq_sum`, made of who and when: the same on every PC, or the flights themselves were others. `dq_held`: X4
//! would have kept it here for what is drawn, each PC's own number: above 0 on one PC and not on another, this was needed.
//! `dq_last`: the last of the told, with the step and the count. `dq_other`: how often one that was over was left to X4 because a
//! group of it is in another traffic, each PC's own number: in a game that parted by such an event it says that this was the way.
//! 0: X4 tells them, as before, and `dq_held` counts passes; the same value on every client.
//! `dq_where` in the row `PERF_NOW`: the last three told, `step:who:zone:kind:age`, all but the first in hexadecimal: the zone whose
//! traffic it was, X4's class of what it is for (the 9.00 address of that class's table) and how many seconds ago it began.
//! MEASURED (lays84-ways, kit 0592, shared sectors): a big ship came by a record out of a sector of PC 1 into one of everybody's in
//! 5,665, and in 5,668 PC 1 alone told it, so `dq_sum` was unlike from then on; in its twin 5,432 and 5,436. Nothing parted by it.
//! Which traffic that was no row said.
//! X4MP_TEST_PICTURE_STAYS=1 (test only, on one PC): the count of such a traffic is one higher here for `STAYS` steps, as if an
//! effect were left. With the switch at 0 the worlds part as soon as a big ship waits for one.
//! Where a sector has an owner its ships' scripts run on that PC alone, and X4 tells them there as ever (`has_owner`). What is
//! over when a sector is handed over is let go of there (`sector_owner::traffic`).
//! NOT COVERED: one that is off and still in the list when a player comes back to its zone takes one turn of X4's switching on.
mod who;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::mass_traffic_object::proposed::{BEGINS, ENDS, MEMBERS, MEMBERS_END};
use x4::data::{thread_state, zone, zone_traffic_container};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, image, lockstep, net, registry, tls};

use super::traffic_rows;
use crate::determinism::creation::world_identity;
use crate::determinism::navigation::path_parallel::{readers_enter, readers_leave};
use crate::perf::{sector_owner, switches};

/// The switch.
const SWITCH: &CStr = c"X4MP_TRAFFIC_TELLS";
/// See the head.
const TEST: &CStr = c"X4MP_TEST_PICTURE_STAYS";
/// In a traffic: X4's number of it (0x4a6f60),
const NUMBER: usize = 0x8;
/// what it stands around, if that is no zone (the save's `space`),
const AROUND: usize = 0x108;
/// and how many things that are drawn move along with a ship of it.
const DRAWN: usize = 0x288;
/// What works it out: a thing of a class for each kind of traffic.
const WORKER: usize = 0x280;
/// At or below this a time is none (X4's own comparison, 0x831440).
const NEVER: f64 = -0.9999;
/// X4's event comes so many seconds after the traffic went (0x831440).
const LATER: f64 = 2.0;
/// So many steps an effect stays for a test.
const STAYS: u64 = 12;
/// The random word's domain of the sum, "X4DETACH".
const DOMAIN: u64 = 0x5834_4445_5441_4348;

/// 0: not looked at in this session; 1: ours; 2: this X4's functions are others.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The switch is on.
static TELLS: AtomicU32 = AtomicU32::new(0);
/// The test's switch is on.
static TESTS: AtomicU32 = AtomicU32::new(0);
/// The traffic with a count too high for a test: X4's number of it, and until which step. 0: none.
static KEPT: Cell<(u64, u64)> = Cell::new((0, 0));
/// X4's number of the last one that was.
static KEPT_LAST: AtomicU64 = AtomicU64::new(0);

/// See the head: `dq_over`,
static OVER: AtomicU64 = AtomicU64::new(0);
/// `dq_told`,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// `dq_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `dq_held`
static HELD: AtomicU64 = AtomicU64::new(0);
/// and `dq_last`: key, step, count.
static LAST: Cell<(u64, u64, i32)> = Cell::new((0, 0, 0));
/// `dq_where`: the last told, in a ring that goes on with `TOLD`: step, who, zone, kind, seconds since it began.
static WHERE: [Cell<[u64; 5]>; 3] = [const { Cell::new([0; 5]) }; 3];

/// The switch `name` is on.
fn is_on(name: &CStr) -> bool {
    let mut text = [0; 8];
    switches::setting(name, &mut text) == 1 && text[0] == b'1'
}

/// A step begins (frame thread): before the first pass of the session.
pub(crate) fn step_begin() {
    if ARMED.load(Relaxed) != 0 {
        return;
    }
    TELLS.store(is_on(SWITCH).into(), Relaxed);
    let mut text = [0; 4];
    TESTS.store((net::environment_variable(TEST, &mut text) == 1 && text[0] == b'1').into(), Relaxed);
    KEPT.set((0, 0));
    LAST.set((0, 0, 0));
    WHERE.iter().for_each(|one| one.set([0; 5]));
    [&KEPT_LAST, &OVER, &TOLD, &SUM, &HELD, &who::OTHERS].into_iter().for_each(|own| own.store(0, Relaxed));
    ARMED.store(if who::are_known() { 1 } else { 2 }, Relaxed);
}

/// This client's X4 has other functions there: its ships would hear it in another step.
pub(crate) fn refused() -> bool {
    TELLS.load(Relaxed) != 0 && ARMED.load(Relaxed) == 2
}

/// At the gate's stop.
pub(crate) fn restore() {
    ARMED.store(0, Relaxed);
}

/// The live `traffic` has an end, and `now` is not before it.
fn is_over(traffic: Address, now: f64) -> bool {
    let end = traffic.offset(ENDS).load_plain::<f64>();
    end > NEVER && now >= end
}

/// X4 would take the live `traffic`, which is over, away at `now` if nothing of it were drawn. `goes_off`: X4 switches it off
/// before it asks, and no flight is left then.
fn is_through(traffic: Address, now: f64, goes_off: bool) -> bool {
    let at = |place: usize| traffic.offset(place).load_plain::<usize>();
    let flies = !goes_off && at(MEMBERS) != at(MEMBERS_END);
    !flies && who::groups_are_past(traffic, at(NUMBER) as u64, now)
}

/// The runtime ID of what the live `traffic` stands around; 0: a zone, or nothing.
fn around(traffic: Address) -> u64 {
    let own = traffic.offset(AROUND).load_plain::<Address>();
    if own.is_null() { 0 } else { who::runtime_of(own) }
}

/// One hearer's part of the sum: whoever has the same ones at the same time has the same sum, in any order.
fn mark(key: u64, now: f64) -> u64 {
    lockstep::seed(DOMAIN, key, now.to_bits(), 0, 0, 0)
}

/// X4's own thread of the pass comes to the live `zone`, and has its lock on all traffic. `goes_off`: no player is near, so X4
/// switches the zone's traffic off next. Then it takes away what is through, and only then the flights go on.
pub(super) fn look(zone: Address, goes_off: bool) {
    if ARMED.load(Relaxed) != 1 || !gate::active() || zone.is_null() {
        return;
    }
    let network = zone.offset(zone::proposed::TRAFFIC_CONTAINER).load_plain::<Address>();
    let Some(now) = tls::block_load::<f64>(thread_state::GAME_TIME).filter(|_| !network.is_null()) else {
        return;
    };
    // The first one is the zone's own, which X4 never takes away here.
    let first = network.offset(zone_traffic_container::proposed::FIRST_OBJECT).load_plain::<Address>();
    traffic_rows::each_object(network, |own| {
        if own != first && is_over(own, now) {
            gives_back(own, gate::tick());
            if is_through(own, now, goes_off) && !sector_owner::has_owner(zone) {
                ends(zone, network, first, own, now);
            }
        }
    });
}

/// For the traffic rows' C half (`tp_near_task`), which the library is built from.
mod to_c {
    use super::Address;
    x4::c_api_function! { [] x4tells look(zone: Address, goes_off: i32) = super::look(zone, goes_off != 0) }
}

/// The live `traffic` is through: whoever is in it hears it. X4's two locks for that, in its order: the pictures' copies stay
/// as they are, and nobody else is at who is in it.
fn ends(zone: Address, network: Address, first: Address, traffic: Address, now: f64) {
    readers_enter();
    X4Lock::at(traffic.offset(who::LOCK)).plain(|| {
        if who::is_nobodys(traffic) {
            return;
        }
        stays(traffic, gate::tick());
        let drawn = traffic.offset(DRAWN).load_plain::<i32>();
        HELD.fetch_add((drawn != 0).into(), Relaxed);
        if TELLS.load(Relaxed) == 0 {
            return;
        }
        OVER.fetch_add(1, Relaxed);
        for runtime in who::hearers(traffic).filter(|&own| own != 0) {
            let mut elsewhere = false;
            traffic_rows::each_object(network, |own| {
                // X4 asks the zone's own in any case.
                let counts = own == first || own != traffic && around(own) != runtime;
                elsewhere = elsewhere || counts && who::is_in(own, runtime);
            });
            if !elsewhere && tells(runtime, now, drawn) {
                notes(zone, traffic, now);
            }
        }
        who::let_go(traffic);
    });
    readers_leave();
}

/// The thing with this runtime ID, if it lives, hears that it is in no traffic any longer. False: it does not.
fn tells(runtime: u64, now: f64, drawn: i32) -> bool {
    let is_told = registry::find(runtime).map(Address::of).is_some_and(|own| who::post(own, now + LATER));
    if is_told {
        let key = world_identity::portable_key(runtime);
        TOLD.fetch_add(1, Relaxed);
        SUM.fetch_add(mark(key, now), Relaxed);
        LAST.set((key, gate::tick(), drawn));
    }
    is_told
}

/// For the log: where the live `traffic` of the live `zone` was whose hearer was the last told, and what it was for.
fn notes(zone: Address, traffic: Address, now: f64) {
    let (key, tick, _) = LAST.get();
    let zone = world_identity::portable_key(who::runtime_of(zone));
    let one = [tick, key, zone, kind_of(traffic), age_of(traffic, now)];
    WHERE[(TOLD.load(Relaxed) % WHERE.len() as u64) as usize].set(one);
}

/// X4's class of what the live `traffic` is for, as the 9.00 address of its table; 0: nothing works it out.
fn kind_of(traffic: Address) -> u64 {
    let worker = traffic.offset(WORKER).load_plain::<Address>();
    if worker.is_null() { 0 } else { image::rva900_of(worker.load_plain()) as u64 }
}

/// How many whole seconds ago the live `traffic` began.
fn age_of(traffic: Address, now: f64) -> u64 {
    (now - traffic.offset(BEGINS).load_plain::<f64>()).max(0.0) as u64
}

/// The live `traffic` has a picture more from step `tick` on, once: see `TEST`.
fn stays(traffic: Address, tick: u64) {
    let number = traffic.offset(NUMBER).load_plain::<u64>();
    if TESTS.load(Relaxed) != 0 && KEPT.get().0 == 0 && KEPT_LAST.swap(number, Relaxed) != number {
        traffic.offset(DRAWN).increment_i32();
        KEPT.set((number, tick + STAYS));
    }
}

/// See `stays`: that picture is gone. X4 takes no traffic away while the count is above 0; if its zone went, so did the count.
fn gives_back(traffic: Address, tick: u64) {
    let (number, until) = KEPT.get();
    if number != 0 && tick >= until && traffic.offset(NUMBER).load_plain::<u64>() == number {
        traffic.offset(DRAWN).decrement_i32();
        KEPT.set((0, 0));
    }
}

/// The status row's fields.
pub(crate) fn fields(row: &mut Row<'_>) {
    let armed = ARMED.load(Relaxed);
    if armed == 0 {
        return;
    }
    row.uint("dq_armed", armed).u64("dq_over", OVER.load(Relaxed)).u64("dq_told", TOLD.load(Relaxed));
    row.hex64("dq_sum", SUM.load(Relaxed)).u64("dq_held", HELD.load(Relaxed));
    row.u64("dq_other", who::OTHERS.load(Relaxed)).key("dq_last");
    let (key, tick, drawn) = LAST.get();
    row.append_hex_u64(key).append_text("@").append_u64(tick);
    row.append_text(":").append_u64(drawn.max(0) as u64);
}

/// The part of the `PERF_NOW` row: `dq_where`, the oldest first.
pub(crate) fn now_fields(row: &mut Row<'_>) {
    if ARMED.load(Relaxed) == 0 {
        return;
    }
    let told = TOLD.load(Relaxed);
    let rings = WHERE.len() as u64;
    row.key("dq_where");
    for (i, number) in (told.saturating_sub(rings) + 1..=told).enumerate() {
        let [tick, rest @ ..] = WHERE[(number % rings) as usize].get();
        if i > 0 {
            row.append_text("+");
        }
        row.append_u64(tick);
        rest.into_iter().for_each(|one| {
            row.append_text(":").append_hex_u64(one);
        });
    }
}

#[cfg(test)]
mod tests;

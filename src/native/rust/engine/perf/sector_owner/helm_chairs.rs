//! THE CHAIR A PLAYER SITS IN IS NOT TURNED FOR SOMEBODY ELSE (row 524).
//! The owner, place 2 of a server's game, 31 Dec: "sometimes when I am in a ship the captains chair turns when I am sitting in it and
//! the npc captain goes in".
//! MEASURED (that game's rows): they stood up and sat down again 1.5 and 5.7 seconds later. Each time the ship's captain was told to
//! go back to his post and then to leave it (`helm2` of the row PILOT_INPUTS), and had the seat as his at the second click.
//! READING of X4's scripts (`npc_state_machines`, `PerformPath`): whoever gets out of a chair has it turned from its desk first,
//! whoever comes to one when he is within three metres, and then back. X4 lets its own player into a chair only when it is empty,
//! and its captain asks whether that player steers. We seat the players of places 2 to 8 in the step in which the captain is told
//! to go, and X4's scripts do not know them as somebody who steers. So the chair turned with the player in it.
//!
//! So what a script says to a chair a player of places 2 to 8 sits in is not done and not noted (`script_chairs`), when it is to
//! turn the chair from its desk, on every PC in the same step. That it is to face the desk X4 may say: it does so already.
//! Player 1 has X4's own way. THAT HE DOES NOT COME is the patches' of X4's scripts (tools/dev/native_gate_player_pilots.xml and
//! native_gate_player_askway.xml): a captain asks whether a player of places 2 to 8 steers, too.
//! `X4MP_CHAIR_HELD=0`, the host's word for all: the chair turns, to have the fault once more; all is counted.
//!
//! In `PERF_NEXT`. `sown_kx_held`: how often a chair was to be turned so, above 0 says that this was needed; `_held_sum`, made of the
//! step, the slot and the ship or room. A CAPTAIN BESIDE A PLAYER WHO STEERS, each PC's own, by X4's own questions: `sown_kx_seat`,
//! steps of places 2 to 8 in which somebody of X4's had the chair as his place, `_seat_most`, the most of them on end, and
//! `sown_kx_both` and `_both_most`, the same of steps in which the ship's captain was at work. `_last`, the last step of the longest
//! of them all, and `_ship`, that ship's key. He needs some steps to get up and go; more on end than that are the fault.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{animation, class_id, control_position, player, room, ship};
use x4::guard::{self, Filter};
use x4::{Address, Row, gate, image, lockstep, net};

use super::events::count;
use super::{attention, leave, pilot, scans, script_chairs};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// The switch.
const SWITCH: &CStr = c"X4MP_CHAIR_HELD";
/// X4: the seat of this kind in a ship or a room, the thing and the seat's connection, into the second. 0: it has none.
type SeatFn = extern "C" fn(Address, *mut [Address; 2], i32) -> u8;
/// X4: who has the seat of this kind in a ship or a room as their place, into the second.
type WhoFn = extern "C" fn(Address, *mut Address, i32) -> Address;
/// X4: this ship has a captain who is at work.
type AtWorkFn = extern "C" fn(Address) -> u8;
/// The kind of seat a ship is steered from.
const HELM: i32 = control_position::proposed::CONNECTION_TYPE_PILOT as i32;
/// The first place whose player X4's scripts do not know.
const FIRST: u32 = 2;

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See the head for all of these.
static HELD: AtomicU64 = AtomicU64::new(0);
static HELD_SUM: AtomicU64 = AtomicU64::new(0);
/// The steps in which somebody had the seat, and those in which a captain was at work,
static BESIDE: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// and the most of each on end.
static MOST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static LAST: AtomicU64 = AtomicU64::new(0);
static SHIP: AtomicU64 = AtomicU64::new(0);
/// For each slot, so many of each on end up to now.
static RUNS: [[AtomicU64; 2]; PLAYERS_MAX + 1] =
    [const { [const { AtomicU64::new(0) }; 2] }; PLAYERS_MAX + 1];

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    let own = [&HELD, &HELD_SUM, &LAST, &SHIP].into_iter().chain(&BESIDE).chain(&MOST);
    own.chain(RUNS.as_flattened()).for_each(|own| own.store(0, Relaxed));
}

/// X4's number `action` of an event turns a chair from its desk.
pub(super) const fn turns_away(action: u32) -> bool {
    action == animation::proposed::TRIGGER_DEACTIVATE_CHAIR
}

/// Two seats, each the thing it is in, its connection and where X4 has the name of its part, are one: X4 may have a connection of
/// its own for who steers and for who sits there, on the same part.
pub(super) fn is_one([on, seat, name]: [usize; 3], [other_on, other_seat, other_name]: [usize; 3]) -> bool {
    on == other_on && (seat == other_seat || name != 0 && name == other_name)
}

/// On every PC in the same step: a script says to the chair at the connection `seat` in the live thing `room` what `action` is.
/// True: a player steers from it, and nobody turns it.
pub(super) fn holds(room: Address, seat: Address, action: u32) -> bool {
    if !turns_away(action) {
        return false;
    }
    let of = |[on, seat]: [Address; 2]| {
        let name = script_chairs::name_at(seat).map_or(0, Address::value);
        [on.value(), seat.value(), name]
    };
    let chair = of([room, seat]);
    let sits = |&slot: &u32| helm_of(slot).is_some_and(|own| is_one(of(own), chair));
    let Some(slot) = (FIRST..=PLAYERS_MAX as u32).find(sits) else { return false };
    count(&HELD);
    let key = leave::key_by_all(attention::runtime_of(room)).unwrap_or(0);
    let one = [gate::tick(), slot.into(), key].into_iter().fold(1, |sum, own| lockstep::mix(sum ^ own));
    HELD_SUM.fetch_add(one, Relaxed);
    IS_ON.load(Relaxed)
}

/// The live object at `object` is of X4's class `class`.
fn is_class(object: Address, class: u32) -> bool {
    object.component().and_then(|own| own.is_class(class as i32)) == Some(true)
}

/// The ship the player in `slot` steers, and the room that player is in, if it is in one.
fn steers(slot: u32) -> Option<(Address, Option<Address>)> {
    let player = Some(scans::player_in(slot)).filter(|own| !own.is_null())?;
    let at = player.offset(player::CONTROL_POSITION).load_plain::<i32>();
    let helm = image::address(player::global::CONTROL_POSITION_PILOT.rva).load_plain::<i32>();
    let ship = view_points::player_ship(slot).filter(|_| helm != 0 && at == helm).map(Address::of)?;
    let room = || attention::chain(player).skip(1).find(|&own| is_class(own, class_id::proposed::ROOM));
    pilot::is_ship(ship).then(|| (ship, room()))
}

/// The chair the player in `slot` steers a ship from: the ship or the room it is in, and its connection. X4 asks the ship first.
fn helm_of(slot: u32) -> Option<[Address; 2]> {
    let (ship, room) = steers(slot)?;
    let asks = |ask: SeatFn, on: Address| {
        let mut seat = [Address::NULL; 2];
        let is_there = guard::catch(Filter::AccessViolation, || ask(on, &raw mut seat, HELM) != 0);
        is_there.unwrap_or(false).then_some(seat)
    };
    let in_ship = asks(ship::proposed::function::STAND_UP_CONNECTION.as_c_fn(), ship);
    let in_room = || asks(room::proposed::function::WALKABLE_STAND_UP_CONNECTION.as_c_fn(), room?);
    in_ship.or_else(in_room)
}

/// For the player in `slot`: the ship they steer, whether an NPC has its helm as their place, and whether its captain is at work.
fn beside(slot: u32) -> Option<(Address, [bool; 2])> {
    let (ship, room) = steers(slot)?;
    let npc = |ask: WhoFn, on: Address| {
        let mut who = Address::NULL;
        ask(on, &raw mut who, HELM);
        !who.is_null() && is_class(who, class_id::proposed::NPC)
    };
    let in_room =
        || room.is_some_and(|on| npc(room::proposed::function::CONTROL_POSITION_OCCUPANT.as_c_fn(), on));
    let asks = || {
        let in_ship = npc(ship::proposed::function::CONTROL_POSITION_OCCUPANT.as_c_fn(), ship);
        let at_work: AtWorkFn = ship::proposed::function::HAS_AIPILOT_AT_WORK.as_c_fn();
        [in_ship || in_room(), at_work(ship) != 0]
    };
    Some((ship, guard::catch(Filter::AccessViolation, asks).ok()?))
}

/// On the frame thread, after each step.
pub(super) fn go(tick: u64) {
    for slot in FIRST..=PLAYERS_MAX as u32 {
        let (ship, is_beside) = beside(slot).unwrap_or((Address::NULL, [false; 2]));
        for (at, is_so) in is_beside.into_iter().enumerate() {
            let run = &RUNS[slot as usize][at];
            if !is_so {
                run.store(0, Relaxed);
                continue;
            }
            count(&BESIDE[at]);
            let now = run.fetch_add(1, Relaxed) + 1;
            let most = MOST.iter().map(|own| own.load(Relaxed)).fold(0, u64::max);
            MOST[at].fetch_max(now, Relaxed);
            if now > most {
                LAST.store(tick, Relaxed);
                SHIP.store(leave::key_by_all(attention::runtime_of(ship)).unwrap_or(0), Relaxed);
            }
        }
    }
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_kx_held", HELD.load(Relaxed)).hex_u64("sown_kx_held_sum", HELD_SUM.load(Relaxed));
    row.u64("sown_kx_seat", BESIDE[0].load(Relaxed)).u64("sown_kx_seat_most", MOST[0].load(Relaxed));
    row.u64("sown_kx_both", BESIDE[1].load(Relaxed)).u64("sown_kx_both_most", MOST[1].load(Relaxed));
    row.u64("sown_kx_last", LAST.load(Relaxed)).hex_u64("sown_kx_ship", SHIP.load(Relaxed));
}

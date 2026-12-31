//! X4'S QUESTION FOR THE LEAST HULL OF A THING: our floor is not in the answer.
//! X4 takes whatever has a least hull for something that can not be destroyed. Its fight scripts then let go of it at the
//! first hit, an escort never goes for it, who is on an attack order does not turn on it, and the whole side of whoever hit
//! it leaves it alone for the rest of the game. So from the first step with two players on, X4's enemies did not fight a
//! player's ship.
//! X4 asks for it in one function (0x352030): for its own answer whether a thing can be destroyed (0x3521a0), and for
//! something it gives back a while later (0x524140), when our floor may not be there any more. What takes hull away reads the
//! number itself, so the floor goes on holding. Any thread may ask; the answer is one number read once more.
//! History: docs/native/history/ship_lost.md
use core::ffi::CStr;
use core::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};

use x4::data::destructible::proposed::function::{DAMAGE_HULL, LEAST_HULL};
use x4::hook::Code;
use x4::patch::{Door, Doors};
use x4::{Address, Row, pin_ok};

use super::world::FLOOR;
use crate::perf::switches;

/// (thing) -> its least hull, in points; 0: it has none.
type Least = extern "C" fn(Address) -> f64;

/// The switch: 0 X4's own answer; 2 without our floor, which it is when nothing is set; 3 a game of our tests, where a script
/// keeps the players' ships whole by a least hull and the enemies are to fight on: nothing has any.
const SWITCH: &CStr = c"X4MP_LEAST_HULL";
/// `MODE`: not read yet.
const UNREAD: u8 = 0xff;
/// `MODE`: no door.
const OFF: u8 = 0;
/// `MODE`: our floor is not in the answer.
const OURS: u8 = 2;
/// `MODE`: nor is any other.
const TESTS: u8 = 3;

/// The switch as it was when it was first wanted.
static MODE: AtomicU8 = AtomicU8::new(UNREAD);
/// X4's function.
static DOOR: Doors<1> = Doors::untaken();
/// How often X4 asked about a thing with a least hull,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and how often the answer was that it has none. Each PC's own: scripts of an owned sector run on one.
static NONE_SAID: AtomicU64 = AtomicU64::new(0);

/// Where, and X4's first instructions there.
fn door() -> [Door; 1] {
    let head = &[0x40, 0x53, 0x48, 0x83, 0xec, 0x20]; // push rbx; sub rsp, 0x20
    [Door { at: LEAST_HULL.rva, head, ours: Code::of::<Least>(least) }]
}

/// The mode in the switch's value.
fn parse(length: u32, first: u8) -> u8 {
    match (length, first) {
        (1, b'0') => OFF,
        (1, b'3') => TESTS,
        _ => OURS,
    }
}

/// See `SWITCH`.
fn mode() -> u8 {
    let mut value = MODE.load(Relaxed);
    if value == UNREAD {
        let mut text = [0u8; 4];
        value = parse(switches::setting(SWITCH, &mut text), text[0]);
        MODE.store(value, Relaxed);
    }
    value
}

/// Frame thread, before a step in which our floor lies under a ship: the door is ours (tried once a game).
pub(super) fn stands() {
    if mode() != OFF && DOOR.state() == 0 && pin_ok(&LEAST_HULL) {
        DOOR.take(&DAMAGE_HULL, door);
    }
}

/// The gate stops: X4's function back.
pub(super) fn restore() -> bool {
    DOOR.give_back(door)
}

/// What X4 is told of a thing with the least hull `least`.
fn answer(mode: u8, least: f64) -> f64 {
    if least == FLOOR || mode == TESTS { 0.0 } else { least }
}

/// X4 asks for the least hull of `thing`, on any thread.
extern "C" fn least(thing: Address) -> f64 {
    let own = DOOR.x4::<Least>(0).map_or(0.0, |x4| x4(thing));
    if own == 0.0 {
        return own;
    }
    ASKED.fetch_add(1, Relaxed);
    let told = answer(MODE.load(Relaxed), own);
    NONE_SAID.fetch_add((told == 0.0).into(), Relaxed);
    told
}

/// `least_hull`, in the status row: the mode; the door is ours (1) or could not be had (2); asked about a thing with a least
/// hull; answered that it has none.
pub(super) fn fields(row: &mut Row<'_>) {
    row.key("least_hull").append_uint(MODE.load(Relaxed).into());
    row.append_text("/").append_uint(DOOR.state());
    for count in [&ASKED, &NONE_SAID] {
        row.append_text("/").append_u64(count.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Our floor is none of X4's; another number, a story's of 20 per cent, stays what it is, also on a player's ship.
    #[test]
    fn only_our_floor_is_left_out() {
        assert_eq!([FLOOR, 840.0, 1.0].map(|own| answer(OURS, own)), [0.0, 840.0, 1.0]);
    }

    /// In a game of our tests nobody lets go of a ship that a script keeps whole.
    #[test]
    fn a_test_keeps_the_ship_and_its_enemies() {
        assert_eq!([FLOOR, 4200.0].map(|own| answer(TESTS, own)), [0.0; 2]);
    }

    /// Nothing set is the cure; whatever is no known value, too.
    #[test]
    fn the_switch_is_on_by_itself() {
        assert_eq!([parse(0, 0), parse(1, b'2'), parse(1, b'9')], [OURS; 3]);
        assert_eq!([parse(1, b'0'), parse(1, b'3')], [OFF, TESTS]);
    }
}

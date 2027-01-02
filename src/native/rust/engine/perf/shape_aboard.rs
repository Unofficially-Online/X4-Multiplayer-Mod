//! A DOOR STANDS OPEN FOR THE BODY AS IT STANDS OPEN FOR THE EYES, for every player on foot.
//!
//! A body's collision shape holds its moving parts (a door's two halves) where they were as it was last refreshed
//! (X4's 0xbff80, 0xc2c00). X4 refreshes in every step only what the player is aboard of: the object of class 0x49
//! the player's own one stands in, all that stands in it and all it stands in. Everything else gets a time of its
//! own: 0.4 to 0.5 s later where a view is near, 5 s where none is. That player is PLAYER 1, on every PC. So on a
//! ship or a station player 1 is not aboard of, the picture of a door opened and its halves stood in the way of the
//! others up to half a second longer: "the door animation opens but they still can't walk through it". Where place 1
//! is the server's own, that is everybody. (A lift's floor had the same for the one it carries: `ui_compslot`'s
//! `pflift_shape_latch`, and stays.)
//!
//! So what a walking player of place 2 to 8 is aboard of is due in every step as well: the due time is put to now and
//! X4 goes its own way from there, as it does for player 1. Who walks and where they stand are the simulation's, the
//! same on every PC; the next due time comes from a word of its own (`shape_interval_compute`), so nobody's throws move.
//! `sown_da_hurried`, in `PERF_NEXT`: so many refreshes came before their time; alike on the PCs that work it out.
//! `X4MP_DOORS_FREE=0`, the same on every PC: as before, for the red twin.
use core::ffi::CStr;
use core::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize};

use x4::data::{component, shape_holder, thread_state};
use x4::{Address, Row, net, tls};

use crate::determinism::attention::region_camera::ancestor;
use crate::players::on_foot::pilot_foot_doors::walker;

/// The switch: on, if it does not say 0.
const SWITCH: &CStr = c"X4MP_DOORS_FREE";
/// Not read yet in this session.
const UNREAD: u32 = u32::MAX;
/// See `SWITCH`.
static ON: AtomicU32 = AtomicU32::new(UNREAD);

/// The players X4 does not know of.
const PLACES: core::ops::RangeInclusive<u32> = 2..=8;
/// X4's class of what a player can be aboard of (its own walk in 0xc2c00).
const ABOARD_OF: u32 = 0x49;
/// The most parents looked at.
const DEPTH: usize = 24;
/// The most objects those stand in.
const MOST: usize = 64;

/// What the walking players are aboard of. Written on the frame thread between two steps, read by the steps' threads,
/// compared and never followed.
static HOLDS: [AtomicUsize; 7] = [const { AtomicUsize::new(0) }; 7];
/// Their number; 0 while the lists are written.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// What those stand in.
static ABOVE: [AtomicUsize; MOST] = [const { AtomicUsize::new(0) }; MOST];
/// Their number.
static ABOVE_COUNT: AtomicUsize = AtomicUsize::new(0);
/// Refreshes before their time.
static HURRIED: AtomicU64 = AtomicU64::new(0);

/// At the gate's stop: the next session asks the switch anew.
pub(crate) fn restore() -> bool {
    COUNT.store(0, Release);
    HURRIED.store(0, Relaxed);
    ON.store(UNREAD, Relaxed);
    true
}

/// The switch says so.
fn is_on() -> bool {
    let known = ON.load(Relaxed);
    if known != UNREAD {
        return known != 0;
    }
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    let on = text.get(..length) != Some(b"0");
    ON.store(on.into(), Relaxed);
    on
}

/// `value` is among the first `count` of `list`.
fn among(list: &[AtomicUsize], count: usize, value: usize) -> bool {
    list.iter().take(count).any(|one| one.load(Relaxed) == value)
}

/// Frame thread, after the step's orders were played: what the walking players are aboard of.
pub(crate) fn latch() {
    COUNT.store(0, Release);
    if !is_on() {
        return;
    }
    let (mut count, mut above) = (0, 0);
    for place in PLACES {
        let player = walker(place);
        let up = |at: Address| at.offset(component::PARENT.offset).read::<usize>().unwrap_or(0);
        if player.is_null() {
            continue;
        }
        let object = ancestor(Address::new(up(player)), ABOARD_OF);
        if object.is_null() || among(&HOLDS, count, object.value()) {
            continue;
        }
        HOLDS[count].store(object.value(), Relaxed);
        count += 1;
        let mut at = up(object);
        for _ in 0..DEPTH {
            if at == 0 || above == MOST {
                break;
            }
            if !among(&ABOVE, above, at) {
                ABOVE[above].store(at, Relaxed);
                above += 1;
            }
            at = up(Address::new(at));
        }
    }
    ABOVE_COUNT.store(above, Relaxed);
    COUNT.store(count, Release);
}

/// X4's three questions of a body's owner, for the walking players: it is what one is aboard of, or stands in it, or
/// holds it.
pub(crate) fn has(owner: Address) -> bool {
    let count = COUNT.load(Acquire);
    if count == 0 || owner.is_null() {
        return false;
    }
    let mut at = owner.value();
    for _ in 0..DEPTH {
        if at == 0 {
            break;
        }
        if among(&HOLDS, count, at) {
            return true;
        }
        at = Address::new(at).offset(component::PARENT.offset).load_plain();
    }
    among(&ABOVE, ABOVE_COUNT.load(Relaxed), owner.value())
}

/// A body of such an owner is due now, if it was later: X4's refresh goes its own way from there.
pub(crate) fn hurry(holder: Address, owner: Address) -> bool {
    if !has(owner) {
        return false;
    }
    let due = holder.offset(shape_holder::proposed::DUE_TIME);
    let now = tls::block_load::<f64>(thread_state::GAME_TIME).unwrap_or(0.0);
    let early = due.load_plain::<f64>() > now;
    if early {
        due.store_plain(now);
        HURRIED.fetch_add(1, Relaxed);
    }
    early
}

/// The part of the `PERF_NEXT` row.
pub(crate) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_da_hurried", HURRIED.load(Relaxed));
}

/// What the C half of the region camera's shape part asks (`region_camera/shape.h`).
#[allow(clippy::not_unsafe_ptr_arg_deref)]
mod c_api {
    use x4::Address;

    x4::c_api_function! { [] x4aboard latch() = super::latch() }
    x4::c_api_function! { [] x4aboard hurry(holder: Address, owner: Address) -> i32 =
        i32::from(super::hurry(holder, owner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The object itself, a part two levels down and the station round it are due; a neighbour and its part are not,
    /// and nobody is where nobody walks.
    #[test]
    fn what_a_walker_is_aboard_of_is_due() {
        // Six components by their parent word only.
        let mut parts = [[0u8; 0x100]; 6];
        let at: [usize; 6] = core::array::from_fn(|i| parts[i].as_ptr() as usize);
        let [station, ship, room, door, neighbour, its_door] = at;
        for (child, up) in [(1, station), (2, ship), (3, room), (4, station), (5, neighbour)] {
            let place = component::PARENT.offset;
            parts[child][place..place + 8].copy_from_slice(&up.to_le_bytes());
        }
        HOLDS[0].store(ship, Relaxed);
        ABOVE[0].store(station, Relaxed);
        ABOVE_COUNT.store(1, Relaxed);
        COUNT.store(0, Release);
        assert!(at.iter().all(|&one| !has(Address::new(one))));
        COUNT.store(1, Release);
        let due = at.map(|one| has(Address::new(one)));
        assert_eq!(due, [true, true, true, true, false, false], "{station:x} {door:x} {its_door:x}");
        assert!(!has(Address::NULL));
        assert!(restore());
        assert!(!has(Address::new(ship)));
    }
}

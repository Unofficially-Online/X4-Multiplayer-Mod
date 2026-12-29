//! For tests only, off in every game (X4MP_DODGE_TEST_HOLD=1, on ONE PC): this PC keeps a reference to everything that
//! stood in a ship's list once, as its picture, HUD or sound may keep one. So a neighbour that dies is freed on the
//! other PCs and found here for the rest of the game: with X4's own tests (X4MP_DODGE_DEAD=0) the ships' lists part,
//! with ours (dodge.rs) they do not. Nothing held is ever let go; the memory ends with the game.
use core::ffi::CStr;

use x4::data::component;
use x4::{Address, AtomicI64, AtomicU32, AtomicU64, Ordering};

use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_DODGE_TEST_HOLD";
/// Room for the runtime IDs held; what finds none is not held.
const ROOM: usize = 1 << 16;
/// Places looked at for one ID.
const LOOKS: usize = 64;

/// The runtime IDs held (0: a free place).
static HELD: [AtomicU64; ROOM] = [const { AtomicU64::new(0) }; ROOM];
/// How many are held.
static COUNT: AtomicI64 = AtomicI64::new(0);
/// The switch as read: 0 not yet, 1 off, 2 on.
static SWITCHED: AtomicU32 = AtomicU32::new(0);

/// This PC holds.
fn is_on() -> bool {
    let known = SWITCHED.load(Ordering::Relaxed);
    if known != 0 {
        return known == 2;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let on = text.get(..length) == Some(&b"1"[..]);
    SWITCHED.store(if on { 2 } else { 1 }, Ordering::Relaxed);
    on
}

/// `id` has a place in `held` now and had none before (any thread).
fn first_time(held: &[AtomicU64], id: u64) -> bool {
    let start = (id.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40) as usize;
    for k in 0..LOOKS.min(held.len()) {
        match held[(start + k) % held.len()].compare_exchange(0, id, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return true,
            Err(there) if there == id => return false,
            Err(_) => {}
        }
    }
    false
}

/// The things in the list `[begin, begin + count)`, each held by X4 while the list stands: one reference more on each
/// that has none of ours.
pub fn hold(begin: Address, count: usize) {
    if !is_on() {
        return;
    }
    for k in 0..count {
        let Some(object) = begin.offset(k * size_of::<u64>()).read::<Address>().filter(|it| !it.is_null())
        else {
            continue;
        };
        let id = object.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
        if id != 0 && first_time(&HELD, id) {
            object.offset(component::REFERENCE_COUNT).increment_i32();
            COUNT.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// How many things this PC holds.
pub fn held() -> i64 {
    COUNT.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One reference a thing, whatever the number of lists it stands in; without room none.
    #[test]
    fn a_thing_is_held_once() {
        let room = [const { AtomicU64::new(0) }; 4];
        assert!((1..=4).all(|id| first_time(&room, id)));
        assert!((1..=4).all(|id| !first_time(&room, id)));
        assert!(!first_time(&room, 5));
    }
}

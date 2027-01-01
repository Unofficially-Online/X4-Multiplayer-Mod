//! The walk over X4's list of octrees it has taken out, beside somebody who puts one in (`given_back`).
extern crate std;
use std::boxed::Box;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::thread;
use std::time::Duration;

use x4::Address;
use x4::data::nav_octree_cache::MAPS_LOCK;
use x4::sync::X4Lock;

use super::given_back::{has_no_room, walk_with};

/// A cache of octrees as far as this looks at it: its lock, and a list with one entry.
fn cache() -> Address {
    let own = Box::leak(Box::new([0_u64; 0x300 / 8]));
    own[0x220 / 8] = 0x1000;
    own[0x228 / 8] = 0x1008;
    let at = Address::new(own.as_mut_ptr() as usize);
    X4Lock::at(at.offset(MAPS_LOCK)).initialize();
    at
}

/// What the walk sees while another thread has the lock and puts something in: 1 in the middle of that, 2 behind it. None: it did
/// not walk. Behind it the lock is nobody's, and the next walk goes.
fn seen(holds: bool, waits: bool) -> Option<u32> {
    let stage: &'static AtomicU32 = Box::leak(Box::new(AtomicU32::new(0)));
    let at = cache();
    let lock = move || X4Lock::at(at.offset(MAPS_LOCK));
    let other = thread::spawn(move || {
        lock().plain(|| {
            stage.store(1, SeqCst);
            thread::sleep(Duration::from_millis(200));
            stage.store(2, SeqCst);
        });
    });
    while stage.load(SeqCst) == 0 {
        thread::yield_now();
    }
    let saw = AtomicU32::new(0);
    let walked = walk_with(holds, waits, at, || saw.store(stage.load(SeqCst), SeqCst));
    other.join().unwrap();
    let is_free = thread::spawn(move || lock().try_enter() && (lock().leave(), true).1);
    assert!(is_free.join().unwrap());
    assert!(walk_with(holds, waits, at, || {}), "the next one goes");
    let saw = saw.load(SeqCst);
    assert_eq!(walked, saw != 0);
    walked.then_some(saw)
}

/// THE FAULT (row 543): X4 walks the list while its octree thread is putting something in. The frame thread leaves the walk for its
/// next frame then and waits for nobody; X4's clearing of the whole cache, on another thread, walks behind it.
#[test]
fn nobody_walks_while_something_is_put_in() {
    assert_eq!(seen(false, false), Some(1), "as X4 does it: in the middle");
    assert_eq!(seen(true, false), None);
    assert_eq!(seen(true, true), Some(2));
}

/// The test game's list has no room left, but one of a page keeps what it has.
#[test]
fn a_tests_list_moves_with_the_next_thing() {
    let list = cache();
    let room = list.offset(0x230);
    for (before, behind) in [(0x1020_u64, 0x1008_u64), (0x1ff8, 0x1008), (0x2000, 0x2000)] {
        room.store_plain(before);
        has_no_room(list);
        assert_eq!(room.load_plain::<u64>(), behind);
    }
}

/// Whoever has the lock already walks on.
#[test]
fn whoever_has_the_lock_already_walks() {
    let at = cache();
    X4Lock::at(at.offset(MAPS_LOCK)).plain(|| assert!(walk_with(true, false, at, || {})));
    assert!(walk_with(true, false, at, || {}));
}

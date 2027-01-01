//! THE OCTREES X4 HAS TAKEN OUT OF ITS MAPS WHILE SOMEBODY HELD THEM lie in a list, and its frame thread walks that list in every
//! frame (0x1092e80) and frees those nobody holds any more. READING: X4's octree thread puts them in (0x1092920) when it has worked
//! the same object out anew, under the lock of the maps; the walk takes no lock. So the list may get another place in memory, for
//! it had no room left, while the frame thread goes through the old one, or an entry may be lost between the two.
//! In X4 alone hardly anything ever comes into that list. Here a station's old octree is held until every PC has the new one
//! (determinism/navigation/nav_octree/shapes.h), so it is filled whenever a station beside a player gains or loses a part.
//! MEASURED (row 543, yardwork535-0595w4-touch-d): player 2's X4 ended in step 713 in that walk at an entry that was 0, and the one
//! before it led to a word that is no count but an address right beside the list's present end. That the list had moved just
//! then is INFERENCE.
//!
//! So the walk has the lock of the maps now, as everybody else who touches that list. THE FRAME THREAD NEVER WAITS FOR IT: where it is
//! taken the walk is left for the next frame, which frees some memory a frame later and does nothing else. So no two locks can
//! stop each other there, whatever the frame thread has. Any other thread waits: X4's own clearing of the whole cache (0x1092f70),
//! which has the lock of the builds then, and that comes before this one on X4's octree thread, too. The walk itself takes no lock.
//! In every session, whether sectors are shared out or not. `X4MP_GIVEN_BACK=0`: without the lock, as X4 does it.
//! `gb_walks`: walks with something in the list. `gb_busy`: walks that found the lock taken; each of them could have been this
//! fault, also with `X4MP_GIVEN_BACK=0`, where that is asked and the lock is given back at once. `gb_us`: the longest walk that had
//! the lock: so long at most X4's octree thread and whoever looks an octree up waited for it. Each PC's own.
//!
//! `X4MP_GIVEN_BACK_TEST=MS`, for the red and the green game alone, each PC for itself: the frame thread walks over and over for so
//! many milliseconds of each step, and the list has room for what is in it only, so that it moves whenever something comes in.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::nav_octree_cache::MAPS_LOCK;
use x4::sync::X4Lock;
use x4::{Address, Row, gate, net, os};

/// The switch.
const SWITCH: &CStr = c"X4MP_GIVEN_BACK";
/// The one of the tests.
const TEST_SWITCH: &CStr = c"X4MP_GIVEN_BACK_TEST";
/// The list in X4's cache of octrees: where it begins, where it ends, and the end of its room.
const LIST: [usize; 3] = [0x220, 0x228, 0x230];
/// A switch was not read yet.
const UNREAD: u32 = u32::MAX;

/// 1: the walk has the lock.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Milliseconds of each step, in a test.
static TEST_MS: AtomicU32 = AtomicU32::new(UNREAD);
/// See the head.
static WALKS: AtomicU64 = AtomicU64::new(0);
static BUSY: AtomicU64 = AtomicU64::new(0);
static LONGEST_NS: AtomicU64 = AtomicU64::new(0);

/// The walk has the lock.
pub(super) fn is_on() -> bool {
    if MODE.load(Relaxed) == UNREAD {
        let mut text = [0; 4];
        let length = net::environment_variable(SWITCH, &mut text);
        MODE.store((!(length == 1 && text[0] == b'0')).into(), Relaxed);
    }
    MODE.load(Relaxed) == 1
}

/// Milliseconds of each step in which a test walks; 0: no test.
pub(super) fn test_ms() -> u32 {
    if TEST_MS.load(Relaxed) == UNREAD {
        let mut text = [0; 4];
        let length = net::environment_variable(TEST_SWITCH, &mut text) as usize;
        let is_number = |text: &&[u8]| (1..=2).contains(&text.len()) && text.iter().all(u8::is_ascii_digit);
        let own = text.get(..length).filter(is_number);
        let ms = own.map_or(0, |text| text.iter().fold(0, |all, own| all * 10 + u32::from(own - b'0')));
        TEST_MS.store(ms, Relaxed);
    }
    TEST_MS.load(Relaxed)
}

/// X4's `walk` over the list of its `cache` of octrees, on any thread.
pub(super) fn walk_alone(cache: Address, walk: impl Fn()) {
    let is_frame = gate::on_frame_thread();
    walk_with(is_on(), !is_frame, cache, &walk);
    let for_ns = u64::from(test_ms()) * 1_000_000;
    if for_ns == 0 || !is_frame {
        return;
    }
    let from = os::now_ns();
    while os::now_ns().saturating_sub(from) < for_ns {
        has_no_room(cache);
        for _ in 0..64 {
            walk_with(is_on(), false, cache, &walk);
        }
    }
}

/// The same once; `holds`: with the lock; `waits`: for the lock, else the walk is left where it is taken. False: it was left.
pub(super) fn walk_with(holds: bool, waits: bool, cache: Address, walk: impl Fn()) -> bool {
    let lock = X4Lock::at(cache.offset(MAPS_LOCK));
    if !lock.try_enter() {
        BUSY.fetch_add(1, Relaxed);
        if holds && !waits {
            return false;
        }
        if holds {
            lock.enter();
        }
    } else if !holds {
        lock.leave();
    }
    let [first, end, _] = LIST.map(|at| cache.offset(at).load_plain::<u64>());
    if first == end {
        walk();
    } else {
        WALKS.fetch_add(1, Relaxed);
        let from = os::now_ns();
        walk();
        LONGEST_NS.fetch_max(os::now_ns().saturating_sub(from), Relaxed);
    }
    if holds {
        lock.leave();
    }
    true
}

/// In a test: the list of this `cache` has room for what is in it and no more, so the next thing moves it. Not one of a page and more:
/// X4 gives the memory of such a list back in another way, which goes by its room.
pub(super) fn has_no_room(cache: Address) {
    X4Lock::at(cache.offset(MAPS_LOCK)).plain(|| {
        let [first, end, room] = LIST.map(|at| cache.offset(at).load_plain::<u64>());
        if room.wrapping_sub(first) < 0x1000 {
            cache.offset(LIST[2]).store_plain(end);
        }
    });
}

/// The part of the `PERF_NEXT` row.
pub(crate) fn next_fields(row: &mut Row<'_>) {
    row.u64("gb_walks", WALKS.load(Relaxed)).u64("gb_busy", BUSY.load(Relaxed));
    row.u64("gb_us", LONGEST_NS.load(Relaxed) / 1000);
}

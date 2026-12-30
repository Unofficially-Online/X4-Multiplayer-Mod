use core::sync::atomic::Ordering::Relaxed;

use x4::Address;
use x4::data::component;

use super::{
    Built, ENTRY, FLAGS, INSIDE, INTERVAL, LIST_COUNT, LIST_ROOM, MERGES, SWITCHED, WAITING, asking, settle,
};

/// A thing's words up to `PENDING_CACHE_FLAGS` and its list, with one entry in it.
struct Thing {
    words: [u64; 0x200 / 8],
    list: [u64; 0x90 / 8],
}

impl Thing {
    /// A thing with ID `id` and one entry.
    fn new(id: u64) -> Self {
        let mut thing = Self { words: [0; 0x200 / 8], list: [0; 0x90 / 8] };
        thing.words[component::RUNTIME_ID.offset / 8] = id;
        thing.list[LIST_ROOM / 8] = INSIDE;
        thing
    }

    /// Where it lies, its list in its place.
    fn at(&mut self) -> Address {
        self.words[component::CACHE_SPECIFICATIONS / 8] = self.list.as_ptr() as u64;
        Address::new(self.words.as_mut_ptr() as usize)
    }

    /// X4's own work with a request for one time: merged into the entry of its kind, or a new one.
    fn ask(&mut self, flags: u32) {
        let at = self.at();
        asking(at, 7, flags, -1.0);
        let entry = Address::new(self.list.as_mut_ptr() as usize);
        let held = if self.list[LIST_COUNT / 8] == 0 { 0 } else { entry.offset(FLAGS).load_plain::<u32>() };
        self.list[LIST_COUNT / 8] = 1;
        entry.store_plain::<[u32; 3]>([7, held | flags, 0x79]);
        entry.offset(INTERVAL).store_plain::<f64>(-1.0);
        at.offset(component::PENDING_CACHE_FLAGS).store_plain::<u32>(held | flags);
    }

    /// X4's build of it: what is published, the entry a half older or gone.
    fn build(&mut self) -> u32 {
        let entry = Address::new(self.list.as_mut_ptr() as usize);
        if self.list[LIST_COUNT / 8] == 0 {
            return 0;
        }
        let flags = entry.offset(FLAGS).load_plain::<u32>();
        let interval = entry.offset(INTERVAL).load_plain::<f64>();
        if interval < -0.5 {
            entry.offset(INTERVAL).store_plain::<f64>(interval + 0.5);
        } else {
            self.list[LIST_COUNT / 8] = 0;
        }
        flags
    }

    /// `built` for this thing alone, without X4's registry.
    fn settle(&mut self) {
        let at = self.at();
        for merge in MERGES.iter().filter(|merge| merge.thing.load(Relaxed) == at.value()) {
            if settle(at, merge.fresh.load(Relaxed)) != Built::NotYet {
                merge.thing.store(0, Relaxed);
                WAITING.fetch_sub(1, Relaxed);
            }
        }
    }
}

#[test]
fn a_request_is_built_twice_whatever_is_merged_into_it() {
    SWITCHED.store(1, Relaxed);
    assert_eq!(ENTRY, 0x20);
    // Places (0x19) asked for; a part of the picture goes in one of the steps behind it (4), on this PC alone.
    for step in 0..5 {
        let mut thing = Thing::new(0x9302a);
        let mut published = [0; 6];
        thing.ask(0x19);
        for (n, flags) in published.iter_mut().enumerate() {
            if n == step {
                thing.ask(4);
            }
            *flags = thing.build();
            thing.settle();
        }
        let places = published.map(|flags| flags & 0x19 != 0);
        assert_eq!(places, [true, true, false, false, false, false], "a part goes before build {step}");
        let at = thing.at().value();
        assert!(MERGES.iter().all(|merge| merge.thing.load(Relaxed) != at), "nothing is left behind");
        assert_eq!(published.iter().filter(|&&flags| flags & 4 != 0).count(), 2, "the parts, twice too");
    }
}

#[test]
fn a_new_request_for_places_lives_its_own_two_builds() {
    SWITCHED.store(1, Relaxed);
    let mut thing = Thing::new(0x93070);
    thing.ask(4);
    assert_eq!(thing.build() & 0x19, 0);
    thing.settle();
    thing.ask(0x19);
    for wanted in [0x19, 0x19, 0] {
        assert_eq!(thing.build() & 0x19, wanted);
        thing.settle();
    }
}

#[test]
fn an_entry_that_is_not_built_yet_waits() {
    let mut thing = Thing::new(1);
    thing.ask(0x1d);
    let at = thing.at();
    assert_eq!(settle(at, 4), Built::NotYet);
    thing.build();
    assert_eq!(settle(at, 4), Built::Cut(true));
    assert_eq!(at.offset(component::PENDING_CACHE_FLAGS).load_plain::<u32>(), 4);
    thing.build();
    assert_eq!(settle(at, 4), Built::Gone);
}

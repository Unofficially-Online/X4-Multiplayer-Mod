//! The events behind the one X4 is given now, brought into the processor's cache (X4MP_V3_EVENTS_AHEAD: 1 on, unset or 0
//! off, whatever X4MP_V3_EVENTS says; frame thread).
//!
//! Most due events are an object's that nobody has touched for seconds: a ship's engines are asked every eight to ten.
//! X4's delivery then waits for the memory, one pointer after the other. The batch names all its sources before the
//! first delivery, so each delivery asks for one link more of the next few: the object, its listener lists, the lists'
//! entries, the entry of the event's type, the listeners; and a ship's engines before they are asked.
//!
//! No result can change: nothing is written, and what is read here is used for nothing but the next address to ask for.
//! X4 clears a slot of the batch when its object ends, and everything read hangs on an object that is there; a pointer
//! that leads nowhere ends the look (counted, `v3ev_ahead`).
//!
//! Both halves of `determinism/scripts/event_order` ask for it at each delivery: `delivering`, C's as `x4v3ev_ahead`.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{
    component, due_event_slot, event_source, event_system, positional, update_engine_parameters_event,
};
use x4::guard::{self, Filter};
use x4::{Address, Row, image, mem};

use super::add;
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_V3_EVENTS_AHEAD";
/// The switch before it was read.
const UNREAD: u32 = u32::MAX;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// It looks ahead in this step.
static NOW: AtomicBool = AtomicBool::new(false);

/// Deliveries before its own at which an event's first link is asked for; one nearer, the next link.
const LINKS: u64 = 5;
/// Bytes that come together.
const LINE: usize = 64;

/// Bytes of an entry of a source's listener lists.
const ENTRY: usize = 0x28;
/// Its listeners' first and end.
const LISTENERS: usize = 8;
/// An event's type, virtual (a constant of its class).
const TYPE_SLOT: usize = 8;
/// More types of one source are no list of X4's.
const TYPES: usize = 4096;
/// Listeners of one event looked at.
const HEARD: usize = 4;

/// The blocks of an object's children, by kind.
const BLOCKS: usize = 8;
/// The block of the engines.
const ENGINES: usize = 2 * 0x20;
/// Engines of one ship looked at.
const ENGINES_MOST: usize = 8;
/// What the refresh reads of a ship behind its first lines (its controller, its mods, what it notes there).
const SHIP_LINES: [usize; 2] = [positional::MOVEMENT_CONTROLLER, 0x398];
/// The same of an engine: its macro and parent, its boost, its mods.
const ENGINE_LINES: [usize; 4] = [0, component::MACRO, 0x338, 0x398];

/// Deliveries with a look, lines asked for, looks that ended early.
static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// The switch, read once.
fn on() -> bool {
    let mut known = MODE.load(Relaxed);
    if known == UNREAD {
        let mut text = [0u8; 4];
        let used = switches::setting(SWITCH, &mut text) as usize;
        known = u32::from(text.get(..used) == Some(b"1".as_slice()));
        MODE.store(known, Relaxed);
    }
    known == 1
}

/// A step begins, with the comparison in one game at `live`; or the gate stops (false).
pub(super) fn step_begin(live: bool) {
    NOW.store(live && on(), Relaxed);
}

/// A source and its event, 0 for none.
type Due = (usize, usize);

/// The first element and how many of `bytes` each in X4's vector at `at`, if there are any.
fn elements(at: Address, bytes: usize) -> Option<(Address, usize)> {
    let (first, end) = (at.load_plain::<usize>(), at.offset(8).load_plain::<usize>());
    let count = end.wrapping_sub(first) / bytes;
    (first != 0 && first < end && count <= TYPES).then_some((Address::new(first), count))
}

/// The pointer at `at`, if it is one.
fn pointer(at: Address) -> Option<Address> {
    Some(at.load_plain::<Address>()).filter(|to| !to.is_null())
}

/// The listeners of `source` for events of type `kind`: where their pointers stand.
fn listeners(source: Address, kind: u32) -> Option<Address> {
    let (first, count) = elements(pointer(source.offset(event_source::LISTENERS))?, ENTRY)?;
    let entry = |i: usize| first.offset(i * ENTRY);
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = usize::midpoint(low, high);
        if entry(middle).load_plain::<u32>() < kind { low = middle + 1 } else { high = middle }
    }
    (low < count && entry(low).load_plain::<u32>() == kind).then(|| entry(low).offset(LISTENERS))
}

/// Link `link` of a due event, 1 the farthest from its delivery: its lines go to `fetch`, whose memory the link after
/// it reads.
fn ask(due: Due, link: u64, is_engines: bool, fetch: &mut impl FnMut(Address)) -> Option<()> {
    let (source, event) = (Address::new(due.0), Address::new(due.1));
    let children = source.offset(component::CHILDREN);
    match link {
        1 => {
            (0..3).for_each(|line| fetch(source.offset(line * LINE)));
            fetch(event);
        }
        2 => {
            if is_engines {
                SHIP_LINES.into_iter().for_each(|at| fetch(source.offset(at)));
                fetch(pointer(children)?);
            }
            fetch(pointer(source.offset(event_source::LISTENERS))?);
        }
        3 => {
            if is_engines {
                fetch(pointer(pointer(children)?.offset(BLOCKS))?.offset(ENGINES));
            }
            // where the search in the entries looks first
            let (first, count) = elements(pointer(source.offset(event_source::LISTENERS))?, ENTRY)?;
            [count / 2, count / 4, count / 4 * 3].into_iter().for_each(|i| fetch(first.offset(i * ENTRY)));
        }
        4 => {
            if is_engines {
                fetch(elements(pointer(pointer(children)?.offset(BLOCKS))?.offset(ENGINES), 8)?.0);
            }
            fetch(pointer(listeners(source, type_of(event)?)?)?);
        }
        _ => {
            if is_engines {
                let (first, count) =
                    elements(pointer(pointer(children)?.offset(BLOCKS))?.offset(ENGINES), 8)?;
                for engine in (0..count.min(ENGINES_MOST)).filter_map(|i| pointer(first.offset(i * 8))) {
                    ENGINE_LINES.into_iter().for_each(|at| fetch(engine.offset(at)));
                }
            }
            let (first, count) = elements(listeners(source, type_of(event)?)?, 8)?;
            for listener in (0..count.min(HEARD)).filter_map(|i| pointer(first.offset(i * 8))) {
                fetch(listener);
                fetch(listener.offset(LINE));
            }
        }
    }
    Some(())
}

/// The type of `event`.
fn type_of(event: Address) -> Option<u32> {
    let get = pointer(pointer(event)?.offset(TYPE_SLOT))?.as_c_fn::<extern "C" fn(usize) -> u32>()?;
    Some(get(event.value()))
}

/// The links of the events from place `next` of the batch on, which has `count`; `due` reads a place.
fn look(next: u64, count: u64, engines: u64, due: impl Fn(u64) -> Due, fetch: &mut impl FnMut(Address)) {
    for (place, link) in (next..count).zip((1..=LINKS).rev()) {
        let due = due(place);
        if due.0 != 0 && due.1 != 0 {
            // the event's own line comes with link 1: what it is, is known from link 2 on
            let is_engines = link != 1 && Address::new(due.1).load_plain::<u64>() == engines;
            ask(due, link, is_engines, fetch);
        }
    }
}

/// Place `place` of X4's batch.
fn slot(batch: Address, place: u64) -> Due {
    let slot = batch.offset(place as usize * event_system::DUE_EVENT_SLOT_SIZE as usize);
    (slot.offset(due_event_slot::SOURCE).load_plain(), slot.offset(due_event_slot::EVENT).load_plain())
}

/// X4 is given the event before place `next` of its batch of `count` now: the few behind it are looked at.
#[inline(always)]
pub(crate) fn delivering(batch: Address, next: u64, count: u64) {
    if !NOW.load(Relaxed) || next >= count {
        return;
    }
    let engines = image::address(update_engine_parameters_event::global::VTABLE.rva).value() as u64;
    let mut asked = 0;
    let looked = guard::catch(Filter::Any, || {
        look(next, count, engines, |place| slot(batch, place), &mut |line| {
            mem::prefetch(line);
            asked += 1;
        });
    });
    add(&COUNTS[0], 1);
    add(&COUNTS[1], asked);
    add(&COUNTS[2], u64::from(looked.is_err()));
}

/// `delivering` for the C half of `event_order`.
mod to_c {
    use x4::Address;

    x4::c_api_function! {
        [] x4v3ev ahead(batch: Address, next: u64, count: u64) = super::delivering(batch, next, count)
    }
}

/// The row's part, only with the switch on: deliveries with a look, lines asked for, looks that ended early.
pub(super) fn fields(row: &mut Row<'_>) {
    if !on() {
        return;
    }
    let [looks, lines, ended] = COUNTS.each_ref().map(|count| count.load(Relaxed));
    row.u64("v3ev_ahead", looks).append_text("/").append_u64(lines).append_text("/").append_u64(ended);
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::*;

    /// The type of the event used here.
    const KIND: u32 = 7;
    /// X4's answer to an event's type.
    extern "C" fn kind(_event: usize) -> u32 {
        KIND
    }

    /// Where `what` stands.
    fn at<T>(what: &T) -> u64 {
        core::ptr::from_ref(what) as u64
    }

    /// An object with listeners for the types 3, 7 and 9, and an engine; its event of type 7.
    struct World {
        /// The object.
        source: [u64; 128],
        /// Its lists: first, end.
        lists: [u64; 2],
        /// Their entries: the type, the listeners' first and end, two words more.
        entries: [[u64; 5]; 3],
        /// The listeners of type 7.
        heard: [u64; 2],
        /// Its children: a word, the blocks' first and end.
        children: [u64; 3],
        /// Three blocks: first, end, two words more.
        blocks: [[u64; 4]; 3],
        /// The engines.
        engines: [u64; 1],
        /// One engine.
        engine: [u64; 128],
        /// The event: its table.
        event: [u64; 1],
        /// The table: a word, the type's answer.
        table: [u64; 2],
    }

    impl World {
        /// All of it, tied together (where it stands, so it may not move).
        fn tie(&mut self) {
            self.source[event_source::LISTENERS / 8] = at(&self.lists);
            self.source[component::CHILDREN / 8] = at(&self.children);
            self.lists = [at(&self.entries), at(&self.entries) + size_of_val(&self.entries) as u64];
            for (entry, kind) in self.entries.iter_mut().zip([3, KIND, 9]) {
                entry[0] = u64::from(kind);
            }
            self.entries[1][1] = at(&self.heard);
            self.entries[1][2] = at(&self.heard) + 16;
            self.heard = [0x5_0000, 0x6_0000];
            self.children[1] = at(&self.blocks);
            self.blocks[2][0] = at(&self.engines);
            self.blocks[2][1] = at(&self.engines) + 8;
            self.engines[0] = at(&self.engine);
            self.event[0] = at(&self.table);
            self.table[1] = kind as *const () as u64;
        }

        /// Nothing in it yet.
        fn new() -> Self {
            Self {
                source: [0; 128],
                lists: [0; 2],
                entries: [[0; 5]; 3],
                heard: [0; 2],
                children: [0; 3],
                blocks: [[0; 4]; 3],
                engines: [0; 1],
                engine: [0; 128],
                event: [0; 1],
                table: [0; 2],
            }
        }

        /// The event as it is due.
        fn due(&self) -> Due {
            (at(&self.source) as usize, at(&self.event) as usize)
        }
    }

    /// What is asked for when place `next` of `count` is the next one and every place holds `due`.
    fn asked(next: u64, count: u64, engines: u64, due: Due) -> Vec<u64> {
        let mut lines = Vec::new();
        look(next, count, engines, |_| due, &mut |line| lines.push(line.value() as u64));
        lines
    }

    /// Each delivery nearer asks for the memory the last one's pointers name, down to the listeners of the event's type.
    #[test]
    fn each_delivery_asks_for_one_link_more() {
        let mut world = World::new();
        world.tie();
        let mut links = [1, 2, 3, 4, 5].map(|link| {
            let mut lines = Vec::new();
            let _: Option<()> = ask(world.due(), link, false, &mut |line| lines.push(line.value() as u64));
            lines
        });
        let source = at(&world.source);
        assert_eq!(links[0], [source, source + 64, source + 128, at(&world.event)]);
        assert_eq!(links[1], [at(&world.lists)]);
        links[2].sort_unstable();
        assert_eq!(links[2], [at(&world.entries), at(&world.entries), at(&world.entries[1])]);
        assert_eq!(links[3], [at(&world.heard)]);
        assert_eq!(links[4], [0x5_0000, 0x5_0040, 0x6_0000, 0x6_0040]);
    }

    /// A ship whose engines are asked: the way to them, too, and to nobody else's.
    #[test]
    fn a_ships_engines_are_asked_for() {
        let mut world = World::new();
        world.tie();
        let all = asked(0, LINKS, at(&world.table), world.due());
        let engine = at(&world.engine);
        for line in [at(&world.children), at(&world.blocks[2]), at(&world.engines), engine, engine + 0x398] {
            assert!(all.contains(&line));
        }
        assert!(!asked(0, LINKS, 1, world.due()).contains(&engine));
    }

    /// X4's own batch: a slot's source and event, at their places in it.
    #[test]
    fn a_place_of_the_batch_is_read() {
        let size = event_system::DUE_EVENT_SLOT_SIZE as usize / 8;
        let mut batch = std::vec![0u64; 3 * size];
        batch[2 * size + due_event_slot::SOURCE / 8] = 0x1230;
        batch[2 * size + due_event_slot::EVENT / 8] = 0x4560;
        let first = Address::new(batch.as_ptr() as usize);
        assert_eq!([slot(first, 1), slot(first, 2)], [(0, 0), (0x1230, 0x4560)]);
    }

    /// Nothing behind the batch's end, nothing of a place X4 has cleared, and an object without lists ends its own look only.
    #[test]
    fn it_ends_with_the_batch() {
        let mut world = World::new();
        world.tie();
        assert_eq!(asked(5, 5, 1, world.due()), []);
        assert_eq!(asked(0, 9, 1, (0, world.due().1)), []);
        assert_eq!(asked(4, 5, 1, world.due()).len(), 4); // the next one alone: its listeners
        world.source[event_source::LISTENERS / 8] = 0;
        assert_eq!(asked(0, 9, 1, world.due()).len(), 4); // the farthest one's first link
    }
}

//! Where people can stand and walk on the docks and piers of a station, as the scripts see it that put them there. With such a
//! module X4 keeps the places its plan of the floor reaches, those to stand in and those to walk by, from when the plan is there
//! until nobody is near any longer; before that a script that looks for a free place there finds none. Near a player whose own
//! PC works the place out (the rule `near`) no other PC makes a plan. The missions' scripts run on every PC, and hear on each of
//! them that the places are there (`happened`). READING: they would find them on the owner's PC alone, and make the shop
//! keepers, the crew of the dock and those who stand about there on that PC alone.
//!
//! So the owner tells the places, ahead of the event that says they are there, and every script all PCs run gets those, in the
//! owner's order, on the owner's PC too. When a sector gets an owner they are what every PC has there. When it is nobody's again
//! every PC has made the plan itself before (`plans`), and X4 looks in its own list again.
//! X4 reads a list of ours in place of the module's. The module keeps its own.
//! Rooms have no such list, and the dock of a big ship has one no script asks for: X4 does not ask there which places can be
//! reached. MEASURED in near11-meet: 1,072 questions of common scripts, none of them about the dock of player 1's ship.
//! That dock is kept here from when a sector gets an owner all the same. For its places say whether a PC has the floor of it,
//! which people walk by: `sown_fs_bare` counts the modules without on this PC when their sector is nobody's again, and the row
//! `SECTOR_OWNER_BARE` names each. MEASURED in six games with kits 0511 and 0512: one on the other player's PC alone. INFERENCE: it
//! was that dock every time.
//!
//! `sown_fs_told`, `_told_sum`, `_asked` and `_sum` are the same on every PC, the first above 0 says that this stands.
//! `sown_fs_begun_sum` and `_opens_sum` are made of what each PC has itself when a sector gets an owner and when it is nobody's
//! again: equal, too. By the rule `far` nobody is near anything that has an owner, and all of them stay 0.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, image, lockstep, registry};

use super::events::count;
use super::trade::sites::{self, Site};
use super::values::Reader;
use super::{Decides, attention, built, decides, leave, local, news, persons, pilot, records, told, wrote};

/// X4 copies one of the lists of a module: that, where to.
pub(super) type ListFn = extern "C" fn(Address, Address) -> usize;
/// X4 asks whether a place is in one: the module, the place. Yes or no.
pub(super) type HasFn = extern "C" fn(Address, Address) -> u8;
/// X4 fills both, the plan is there: the module, and whether it was there before.
pub(super) type FillFn = extern "C" fn(Address, usize) -> usize;
/// Where the first stands for the places to stand in (9.00),
pub(super) const STANDS: u32 = 0x6b_3410;
/// for those to walk by,
pub(super) const WALKS: u32 = 0x6b_3500;
/// and where the last does.
pub(super) const FILL: u32 = 0x6b_2c60;

/// In a module: its lists, each the first place, the end and the end of the room.
const LISTS_AT: usize = 0x320;
/// Words of a list there.
const LIST: usize = 3;
/// Two of them: to stand in, to walk by.
const KINDS: usize = 2;
/// In the description of a thing (`component::DEFINITION`): its places and all else that can be tied to it, from the first to the
/// end,
const TIES: usize = 0x170;
/// and the bytes of one.
const TIE: usize = 0x160;
/// X4's class number of a module one can walk in.
const WALKABLE: i32 = 0x78;
/// X4's level from which on somebody is near.
const NEARBY: i32 = 9;

/// Modules with somebody near in the sectors with an owner at most,
const MODULES: usize = 32;
/// and places of one kind in one of them.
const PLACES: usize = 512;
/// The first part of a list,
const FIRST: u32 = 2;
/// and a place that is of another thing than the one before, whose key follows.
const ANOTHER: u32 = 1 << 31;
/// Words a piece of news has for places: behind its length, the code, which kind, the sector, the module, the list and their
/// number.
const ROOM: usize = news::WORDS - 9;
/// So many records stay free for all else.
const SPARE: usize = records::ROOM / 2;

/// A place as X4 has it: the runtime ID of the thing it is of, and what the description says of it.
type Place = [u64; 2];

/// What every PC has of a module.
struct List {
    /// Its runtime ID, 0: this is free; its sector.
    module: Cell<(u64, u64)>,
    /// How many places of each kind,
    many: [Cell<usize>; KINDS],
    /// and which.
    places: [[Cell<Place>; PLACES]; KINDS],
}

/// The modules somebody is near to in the sectors with an owner, for everybody.
static LISTS: [List; MODULES] = [const {
    List {
        module: Cell::new((0, 0)),
        many: [const { Cell::new(0) }; KINDS],
        places: [const { [const { Cell::new([0; 2]) }; PLACES] }; KINDS],
    }
}; MODULES];
/// This PC's modules whose lists are to be told, by their runtime IDs,
static DUE: [Cell<u64>; MODULES] = [const { Cell::new(0) }; MODULES];
/// and how many.
static DUE_COUNT: AtomicUsize = AtomicUsize::new(0);
/// The places that are told now: the key of the thing, and which of what its description has.
static NAMED: [Cell<(u64, u32)>; PLACES] = [const { Cell::new((0, 0)) }; PLACES];
/// The lists of a module as X4 reads them, one after the other: it asks one thing at a time and keeps none.
static SHOWN: [Cell<[usize; LIST * KINDS]>; 4] = [const { Cell::new([0; LIST * KINDS]) }; 4];
/// The next one's number.
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// Lists that were told, and parts of them: the same on every PC,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and one number made of them.
static TOLD_SUM: AtomicU64 = AtomicU64::new(0);
/// Questions of scripts all PCs run: the same on every PC,
static ASKS: AtomicU64 = AtomicU64::new(0);
/// and one number made of them with how many places they got.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those that got others than this PC has: without this the scripts would have gone by that.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// What this PC has in the sectors that get an owner, all added up: the same on every PC,
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// and in those that are nobody's again.
static OPENED: AtomicU64 = AtomicU64::new(0);
/// Lists this PC did not have when their sector was nobody's again, though the owner had told them: must be none.
static BARE: AtomicU64 = AtomicU64::new(0);
/// The most places of one kind in one module.
static MOST: AtomicU64 = AtomicU64::new(0);
/// Places of something without a name for the others,
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// those that are not here though they were told,
static MISSING: AtomicU64 = AtomicU64::new(0);
/// and modules or places there was no room for: must be none.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Lists X4 filled on another thread than its own: must be none.
static OTHER_THREAD: AtomicU64 = AtomicU64::new(0);
/// Steps after which some had to wait.
static WAITS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    LISTS.iter().for_each(List::free);
    DUE_COUNT.store(0, Relaxed);
    for own in [&TOLD, &TOLD_SUM, &ASKS, &SUM, &BEGUN, &OPENED, &MISSING] {
        own.store(0, Relaxed);
    }
}

/// The runtime ID of the live object at `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// What can be tied to a thing, as its description has it: where that begins and ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ties {
    /// The first,
    pub(super) first: usize,
    /// the end.
    pub(super) end: usize,
}

impl Ties {
    /// Those of the live thing at `object`.
    pub(super) fn of(object: Address) -> Self {
        let [first, end] = object
            .offset(component::DEFINITION)
            .load_plain::<Address>()
            .offset(TIES)
            .load_plain::<[usize; 2]>();
        Self { first, end }
    }

    /// Which of them stands at `at`; None: none does.
    pub(super) fn number(self, at: usize) -> Option<u32> {
        let own = at.checked_sub(self.first).filter(|own| at < self.end && own.is_multiple_of(TIE))?;
        u32::try_from(own / TIE).ok()
    }

    /// Where the one with this `number` stands; None: there are not so many.
    pub(super) fn at(self, number: u32) -> Option<usize> {
        Some(self.first + number as usize * TIE).filter(|&at| at < self.end)
    }
}

impl List {
    /// It is no module's.
    fn free(&self) {
        self.module.set((0, 0));
        self.many.iter().for_each(|many| many.set(0));
    }

    /// One more place of the kind `kind`.
    fn add(&self, kind: usize, place: Place) {
        let many = self.many[kind].get();
        match self.places[kind].get(many) {
            Some(to) => {
                to.set(place);
                self.many[kind].set(many + 1);
                MOST.fetch_max(many as u64 + 1, Relaxed);
            }
            None => count(&FULL),
        }
    }

    /// As the module has them for X4.
    fn shown(&self) -> [usize; LIST * KINDS] {
        let mut shown = [0; LIST * KINDS];
        for ((to, places), many) in shown.chunks_exact_mut(LIST).zip(&self.places).zip(&self.many) {
            let first = places.as_ptr().expose_provenance();
            let end = first + many.get() * size_of::<Place>();
            to.copy_from_slice(&[first, end, end]);
        }
        shown
    }
}

/// What every PC has of the module `runtime`.
fn of(runtime: u64) -> Option<&'static List> {
    LISTS.iter().find(|own| own.module.get().0 == runtime && runtime != 0)
}

/// The same; it gets a place when it has none. None: there is no room.
fn made(runtime: u64, sector: u64) -> Option<&'static List> {
    let is_free = |own: &&List| {
        let old = own.module.get().0;
        old == 0 || registry::find(old).is_none()
    };
    let Some(own) = of(runtime).or_else(|| LISTS.iter().find(is_free)) else {
        count(&FULL);
        return None;
    };
    if own.module.get().0 != runtime {
        own.free();
    }
    own.module.set((runtime, sector));
    Some(own)
}

/// The places of the kind `kind` the live module at `module` has on this PC.
fn here(module: Address, kind: usize) -> impl Iterator<Item = Place> {
    let [first, end] = module.offset(LISTS_AT + kind * LIST * size_of::<usize>()).load_plain::<[usize; 2]>();
    let many = end.saturating_sub(first) / size_of::<Place>();
    (0..many).map(move |i| Address::new(first).offset(i * size_of::<Place>()).load_plain::<Place>())
}

/// Every place of the kind `kind` of the live module at `module`: the key of the thing it is of, by `key`, and its number there.
fn named(
    module: Address,
    kind: usize,
    key: impl Fn(u64) -> Option<u64>,
) -> impl Iterator<Item = Option<(u64, u32)>> {
    let mut last = (0, None);
    here(module, kind).map(move |[runtime, at]| {
        if last.0 != runtime {
            let thing = registry::find(runtime).map(Address::of);
            last = (runtime, key(runtime).zip(thing.map(Ties::of)));
        }
        let (thing, ties) = last.1?;
        Some((thing, ties.number(at as usize)?))
    })
}

/// One number made of what this PC has of the module at `module`, and in which order, for X4 shuffles a list and takes what stands at a
/// place; and how many places that are.
fn mark(module: Address) -> (u64, usize) {
    let key = leave::key_by_all(runtime_of(module)).unwrap_or(0);
    let mut all = (0u64, 0);
    for kind in 0..KINDS {
        for (at, own) in named(module, kind, leave::key_by_all).enumerate() {
            let (thing, number) = own.unwrap_or((0, 0));
            let place = lockstep::seed(key, gate::tick(), thing, number.into(), kind as u64, at as u64);
            all = (all.0.wrapping_add(place), all.1 + 1);
        }
    }
    all
}

/// The live module at `module` is a station's: one of a ship is asked without a list.
fn is_a_stations(module: Address) -> bool {
    !attention::chain(module).any(pilot::is_ship)
}

/// Somebody is near to the live thing at `object` on this PC.
fn is_near(object: Address) -> bool {
    object.offset(component::ATTENTION.offset).load_plain::<i32>() >= NEARBY
}

/// Every PC in the same step: the live station at `station` is in the sector `sector`, which gets an owner. Its modules begin
/// with what every PC has there. Of a space, too: with it come the docks of the ships that are in it. A ship by itself has nothing here.
pub(super) fn begin(sector: u64, station: Address) {
    if pilot::is_ship(station) {
        return;
    }
    let around = built::children(station).filter(|&own| is_near(own));
    let all =
        around.flat_map(|own| core::iter::once(own).chain(built::children(own).filter(|&own| is_near(own))));
    for module in all {
        let is_one = module.component().and_then(|own| own.is_class(WALKABLE)) == Some(true);
        if !is_one || (0..KINDS).all(|kind| here(module, kind).next().is_none()) {
            continue;
        }
        BEGUN.fetch_add(mark(module).0, Relaxed);
        let Some(list) = made(runtime_of(module), sector) else { continue };
        for (kind, many) in list.many.iter().enumerate() {
            many.set(0);
            here(module, kind).for_each(|place| list.add(kind, place));
        }
    }
}

/// Every PC in the same step: the sector `sector` gets an owner, or is nobody's again (`is_over`): X4 looks in its own lists.
pub(super) fn ends(sector: u64, is_over: bool) {
    for list in LISTS.iter().filter(|own| own.module.get().1 == sector && own.module.get().0 != 0) {
        // The dock of a ship that has left the sector since is not looked at.
        let is_here = |own: &Address| is_over && local::sector_key(own.value()) == sector;
        if let Some(module) = registry::find(list.module.get().0).map(Address::of).filter(is_here) {
            let (sum, many) = mark(module);
            OPENED.fetch_add(sum, Relaxed);
            let told = list.many.iter().map(Cell::get).sum::<usize>();
            if many == 0 && told != 0 {
                count(&BARE);
                name_bare(sector, module, told);
            }
        }
        list.free();
    }
}

/// A row for the log: the module at `module` in the sector `sector` had `told` places for everybody, and has none here.
fn name_bare(sector: u64, module: Address, told: usize) {
    wrote::write(|row| {
        row.append_text("SECTOR_OWNER_BARE ").u64("tick", gate::tick());
        row.hex64("sector", sector);
        row.hex64("module", leave::key_by_all(runtime_of(module)).unwrap_or(0));
        row.u64("told", told as u64);
        row.i64("level", module.offset(component::ATTENTION.offset).load_plain::<i32>().into());
        row.u64("station", is_a_stations(module).into());
        true
    });
}

/// Every PC in the same step: nobody is near the thing `runtime` any longer. X4 has let its places go.
pub(super) fn left(runtime: u64) {
    if let Some(own) = of(runtime) {
        own.free();
    }
}

/// X4 fills the lists of the module at `module`: its plan is there.
pub(super) extern "C" fn on_fill(module: Address, is_again: usize) -> usize {
    let done = image::address(FILL).as_c_fn::<FillFn>().expect("spots: X4's filling")(module, is_again);
    if !attention::is_on() {
        return done;
    }
    if !gate::on_frame_thread() {
        count(&OTHER_THREAD);
    } else if decides(local::sector_key(module.value())) == Decides::Here && is_a_stations(module) {
        due(runtime_of(module));
    }
    done
}

/// The owner: the lists of the module `runtime` are to be told.
fn due(runtime: u64) {
    let many = DUE_COUNT.load(Relaxed);
    if DUE[..many].iter().any(|own| own.get() == runtime) {
        return;
    }
    match DUE.get(many) {
        Some(to) => {
            to.set(runtime);
            DUE_COUNT.store(many + 1, Relaxed);
        }
        None => count(&FULL),
    }
}

/// The owner, after a step: the lists X4 has filled in it go now. False: some have to wait, and so has what happened in the step.
pub(super) fn say() -> bool {
    let all = DUE_COUNT.load(Relaxed);
    let sent = DUE[..all].iter().take_while(|own| tell(own.get())).count();
    for (to, from) in DUE.iter().zip(&DUE[sent..all]) {
        to.set(from.get());
    }
    DUE_COUNT.store(all - sent, Relaxed);
    WAITS.fetch_add((sent < all).into(), Relaxed);
    sent == all
}

/// Tell the lists of the module `runtime`, if it is this PC's still. False: there is no room now, and they are told once more
/// from the beginning.
fn tell(runtime: u64) -> bool {
    let Some(module) = registry::find(runtime).map(Address::of) else { return true };
    let sector = local::sector_key(module.value());
    if decides(sector) != Decides::Here {
        return true;
    }
    let Some(key) = leave::key_told(runtime) else {
        count(&NAMELESS);
        return true;
    };
    records::free() >= SPARE && (0..KINDS).all(|kind| send(sector, key, kind, name(module, kind)))
}

/// The places of the kind `kind` of the live module at `module` go into `NAMED`: how many.
fn name(module: Address, kind: usize) -> usize {
    let mut many = 0;
    for own in named(module, kind, leave::key_told) {
        match (own, NAMED.get(many)) {
            (Some(own), Some(to)) => {
                to.set(own);
                many += 1;
            }
            (None, _) => count(&NAMELESS),
            (_, None) => count(&FULL),
        }
    }
    many
}

/// Tell that the module `key` has the first `many` of `NAMED`.
fn send(sector: u64, key: u64, kind: usize, many: usize) -> bool {
    let mut rest = &NAMED[..many];
    let mut first = FIRST;
    loop {
        let (now, later) = rest.split_at(fitting(rest.iter().map(Cell::get)));
        let is_sent = news::send(|out| {
            out.word(persons::CODE);
            out.word(persons::SPOTS);
            out.long(sector);
            out.long(key);
            out.word(kind as u32 | first);
            out.word(now.len() as u32);
            let mut last = 0;
            for (thing, number) in now.iter().map(Cell::get) {
                if thing == last {
                    out.word(number);
                } else {
                    out.word(number | ANOTHER);
                    out.long(thing);
                    last = thing;
                }
            }
        });
        if !is_sent || later.is_empty() {
            return is_sent;
        }
        (rest, first) = (later, 0);
    }
}

/// How many of these places fit into one piece of news: one word each, and two more where the thing is another one than before.
pub(super) fn fitting(all: impl Iterator<Item = (u64, u32)>) -> usize {
    let words = all.scan((0, 0), |(last, words), (thing, _)| {
        *words += if thing == *last { 1 } else { 3 };
        *last = thing;
        Some(*words)
    });
    words.take_while(|&words| words <= ROOM).count()
}

/// Every PC in the same step: these are the places of a module in the sector `sector` for everybody, if that has an owner still
/// (`is_owned`).
pub(super) fn go(sector: u64, is_owned: bool, mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let (key, kind, many) = (from.long()?, from.word()?, from.word()?);
    let module = leave::here(key).filter(|_| is_owned);
    MISSING.fetch_add((module.is_none() && is_owned).into(), Relaxed);
    let list = module.and_then(|own| made(runtime_of(own), sector));
    let which = (kind & !FIRST) as usize % KINDS;
    if let Some(list) = list.filter(|_| kind & FIRST != 0) {
        list.many[which].set(0);
    }
    let mut last = (0, None);
    for _ in 0..many {
        let word = from.word()?;
        let number = word & !ANOTHER;
        if word & ANOTHER != 0 {
            let thing = from.long()?;
            last = (thing, leave::here(thing).map(|own| (runtime_of(own), Ties::of(own))));
        }
        let what = u64::from(kind) << 32 | u64::from(number);
        TOLD_SUM.store(lockstep::seed(TOLD_SUM.load(Relaxed), gate::tick(), key, last.0, what, 0), Relaxed);
        let Some(list) = list else { continue };
        let place = last.1.and_then(|(runtime, ties)| Some([runtime, ties.at(number)? as u64]));
        match place {
            Some(place) => list.add(which, place),
            None => count(&MISSING),
        }
    }
    Some(&TOLD)
}

/// X4 is about to look at the places of the live module at `module`. The one it looks at: for a script from outside, a module
/// that has nothing but the lists everybody has.
fn asked(module: Address) -> Address {
    if !attention::is_on() || !told::is_outside() {
        return module;
    }
    let sector = local::sector_key(module.value());
    if decides(sector) == Decides::Everyone {
        return module;
    }
    let runtime = runtime_of(module);
    let own = of(runtime);
    let many = own.map_or([0; KINDS], |own| [own.many[0].get(), own.many[1].get()]);
    if told::is_common() {
        count(&ASKS);
        let key = leave::key_by_all(runtime).unwrap_or(0);
        let next = lockstep::seed(SUM.load(Relaxed), gate::tick(), key, many[0] as u64, many[1] as u64, 0);
        SUM.store(next, Relaxed);
    }
    let is_other = (0..KINDS).any(|kind| here(module, kind).count() != many[kind]);
    OTHERWISE.fetch_add(is_other.into(), Relaxed);
    let place = &SHOWN[NEXT.fetch_add(1, Relaxed) % SHOWN.len()];
    place.set(own.map_or([0; LIST * KINDS], List::shown));
    Address::new(core::ptr::from_ref(place).expose_provenance() - LISTS_AT)
}

/// X4 copies a list of a module for a search, the one whose function stands at `AT`.
pub(super) extern "C" fn on_list<const AT: u32>(module: Address, to: Address) -> usize {
    image::address(AT).as_c_fn::<ListFn>().expect("spots: X4's lists")(asked(module), to)
}

/// X4 asks whether somebody can stand in a place of a module,
pub(super) extern "C" fn on_stands(module: Address, place: Address) -> u8 {
    sites::original::<HasFn>(Site::Stands)(asked(module), place)
}

/// or walk by it.
pub(super) extern "C" fn on_walks(module: Address, place: Address) -> u8 {
    sites::original::<HasFn>(Site::Walks)(asked(module), place)
}

/// Its part of the `PERF_UNLIKE` row. The first six are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_fs_told", TOLD.load(Relaxed));
    row.hex64("sown_fs_told_sum", TOLD_SUM.load(Relaxed));
    row.u64("sown_fs_asked", ASKS.load(Relaxed));
    row.hex64("sown_fs_sum", SUM.load(Relaxed));
    row.hex64("sown_fs_begun_sum", BEGUN.load(Relaxed));
    row.hex64("sown_fs_opens_sum", OPENED.load(Relaxed));
    for (name, value) in [
        ("sown_fs_otherwise", &OTHERWISE),
        ("sown_fs_bare", &BARE),
        ("sown_fs_most", &MOST),
        ("sown_fs_nameless", &NAMELESS),
        ("sown_fs_missing", &MISSING),
        ("sown_fs_full", &FULL),
        ("sown_fs_thread", &OTHER_THREAD),
        ("sown_fs_waits", &WAITS),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}

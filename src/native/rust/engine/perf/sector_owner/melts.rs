//! A tug sells a wreck to a station, and a module of it takes the wreck in and melts it down some seconds later. In an
//! owned sector the tug's script runs on the owner's PC alone, and so does the event that ends the melting. The sale is
//! told (`trade`), but what the wreck gives lay in the module of that PC only: it alone made wares of it from then on, and
//! the station's stock and offers were others there. So the owner tells the end (`records`), and in that record's step
//! every PC has X4 do it. On the others the wreck does not lie in the module yet: it is put there first, by the call X4's
//! own beginning of it makes, with numbers of the sector's own, as the owner's script made it (`berths` does it so).
//! What a player's own order or a mission's script has a module take in outside an owned sector goes X4's way on every PC.
//! When the sector is handed over a wreck can lie in a module still, on the owner's PC alone. Then nobody would hear of its
//! end elsewhere. So the owner ends the melting first (`end_all`), some seconds early and alike on every PC. X4's own event
//! for that wreck comes all the same where it had begun, and finds nothing or already the next wreck: it is left out there
//! (`EARLY`). X4 melts every wreck for the same time and one at a time, so the first event to come is the one meant.
//! A WRECK MADE WHILE ITS SECTOR HAD AN OWNER keeps a number of each PC's own, though a record told it and all call it the same.
//! It was taken for one only this PC has, so the end of its melting was told to nobody: its owner's PC alone got its wares, and
//! renewed the station's offers, for X4 does that with it (READING, 0x5773c0). MEASURED (s1-0550h-28-starts): so did three of
//! eight, in 14,678, 15,548 and 24,386, `sown_me_strangers` 2 | 1, with every wreck on a rope told (`sown_tk_strangers` 0 | 0).
//! X4 draws anew when it renews a station next. From then on two stations were renewed in other steps on each PC, and the people
//! of one were counted, and ate, in 18,156 on one and in 18,202 on the other. So what is told goes by the name all PCs know
//! (`names`). `sown_me_by_name` counts those told so that had been strangers: above 0 this stands. `sown_me_strangers` stays 0.
//! WHILE IT LIES THERE. X4 counts the wares of a wreck in a module as wares the station has when it works out what the
//! station is short of (0x42cb30, at every renewal of its offers). In an owned sector the wreck lies in the module on the
//! owner's PC alone until its end is told, up to 1,100 steps later: a renewal in between asked for one load less there.
//! MEASURED (recorded game H, kit 0552f): stations 53e95 and 36852 offered other amounts of raw scrap and scrap metal in
//! six renewals, all six between a wreck's going in on its owner's PC and the record of its end; alike in the next. So in an
//! owned sector such a wreck counts on no PC before it is melted (`on_lies`). The station asks for one load more in that
//! time than X4 would let it, the same on every PC. `sown_me_lying`, each PC's own, counts those left out: above 0 where
//! scrap is melted in a sector of this PC's.
//! Not covered: that a player's own module is done with a wreck is not shown when it ends early (one line of the game's);
//! who joins from a save with such an event in it has no list of them.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, processing_module};
use x4::{Address, Cell, Row, gate, image, registry};

use super::events::count;
use super::gives::key_at;
use super::records::{self, Numbers};
use super::trade::sites::{self, Site};
use super::wanted::{as_its, x4s};
use super::wishes::Asks;
use super::{Decides, built, decides, leave, local};

/// The melting of a wreck is over: the module, two numbers X4 does not look at, whether the universe hears of it.
pub(super) type MeltFn = extern "C" fn(Address, usize, usize, u8);
/// What of a list of connections is of some kind: where it goes, the list, the kind, how. `Found` is what it finds.
type FindFn = extern "C" fn(*mut Found, Address, u32, u8);
/// What X4 knows of all things of a macro.
type DefaultsFn = extern "C" fn(Address) -> Address;
/// Tie one object to another: the first, its connection, the other's, the other. Null: it could not be done.
type LinkFn = extern "C" fn(Address, Address, Address, Address) -> Address;

/// X4 looks for what an object is tied to: where it goes, the object's connections, the kind, how, and what suits. Gives
/// the first.
pub(super) type LiesFn = extern "C" fn(Address, Address, u32, u8, Address) -> Address;

/// `LiesFn`.
pub(super) const LIES: u32 = component::proposed::function::CONNECTIONS_FIND.rva;
/// See `FindFn`,
const FIND: u32 = 0x49_aac0;
/// `LinkFn`
const LINK: u32 = component::proposed::function::GET_OR_MAKE_CONNECTION.rva;
/// and `DefaultsFn`, of a module
const MODULE_DEFAULTS: u32 = 0x5a_5630;
/// and of a wreck.
const WRECK_DEFAULTS: u32 = 0x7a_93f0;
/// Their first 16 bytes but those of `LINK`, where session/join/join_ids stands; `trade::sites` looks at them before it
/// writes anything.
pub(super) const CALLED: [(u32, &CStr); 3] = [
    (FIND, c"493ada073dcc5359260033eda81f5953f187469f683efe829cb229f73153bd65"),
    (MODULE_DEFAULTS, DEFAULTS),
    (WRECK_DEFAULTS, DEFAULTS),
];
/// Both begin alike.
const DEFAULTS: &CStr = c"0d3b6ebcddbf4e7f253db52bef0537c042cc4bcc9183713a04e02b798b646730";
/// In an object: its macro
const MACRO: usize = 0x60;
/// and its connections, null: none.
const CONNECTIONS: usize = 0xc0;
/// The connection a module takes wrecks in with, in what X4 knows of its macro,
const TAKES_IN: usize = 0x9c0;
/// and the one a wreck is taken in by.
const TAKEN_IN: usize = 0x7d0;
/// In what `FindFn` finds: the other end of the connection,
const OTHER_END: usize = 0x20;
/// and in an end: the object it is of.
const ENDS_AT: usize = 0x18;
/// In what `LiesFn` finds: this end's object.
const OWN_OBJECT: usize = 0x28;
/// In a module that melts wrecks: how many kinds of wares lie in it.
const HELD: usize = 0x388;
/// The kind of what lies in a module.
const LIES_IN: u32 = 3;

/// What `FindFn` writes.
#[repr(C)]
struct Found {
    /// Null: nothing.
    list: Address,
    /// Where it stands, and one more word before it.
    at: Address,
    /// What was asked for, and the ends of the list.
    _more: [u64; 3],
}

/// Where `at` stands in it.
const AT: usize = core::mem::offset_of!(Found, at);

/// Modules at most that are remembered in one of the two lists below.
const MODULES: usize = 64;

/// Some modules, by their runtime IDs; 0: a free place.
pub(super) struct Modules<const N: usize>([Cell<u64>; N]);

impl<const N: usize> Modules<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new(0) }; N])
    }

    /// `module` is one of them from now on. False: there is no room.
    pub(super) fn add(&self, module: u64) -> bool {
        let place = |own: u64| self.0.iter().find(|at| at.get() == own);
        place(module).or_else(|| place(0)).map(|at| at.set(module)).is_some()
    }

    /// `module` is none of them any longer. True: it was one.
    pub(super) fn take(&self, module: u64) -> bool {
        self.0.iter().find(|at| at.get() == module && module != 0).map(|at| at.set(0)).is_some()
    }

    /// None is one of them any longer.
    fn clear(&self) {
        self.0.iter().for_each(|at| at.set(0));
    }
}

/// Modules whose melting was ended early on this PC, and X4's event for it is still to come.
static EARLY: Modules<MODULES> = Modules::new();
/// Modules in which a wreck lies whose event has come: the record of it is on its way.
static CAME: Modules<MODULES> = Modules::new();
/// Wrecks this PC told early, for the sector was handed over.
static TOLD_EARLY: AtomicU64 = AtomicU64::new(0);
/// Events of those that came later, here.
static STALE: AtomicU64 = AtomicU64::new(0);
/// Modules there was no room for in one of the lists.
static FULL: AtomicU64 = AtomicU64::new(0);

/// What this PC's modules melted down.
static ASKS: Asks = Asks::new();
/// Wrecks put into the module here first: 0 on the PC that told all of them.
static PUT_IN: AtomicU64 = AtomicU64::new(0);
/// Modules another wreck lay in than the one that was told.
static OTHERS: AtomicU64 = AtomicU64::new(0);
/// Ends on a PC that does not decide for the module: it hears of them.
static HEARD: AtomicU64 = AtomicU64::new(0);
/// Wrecks this PC told by the name all PCs know, though they have a number of its own list.
static BY_NAME: AtomicU64 = AtomicU64::new(0);
/// Wrecks in a module that were not counted as wares of its station yet, here.
static LYING: AtomicU64 = AtomicU64::new(0);
/// Every end, with the module and the wreck and what lies in the module then: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    ASKS.forget();
    EARLY.clear();
    CAME.clear();
    SUM.store(0, Relaxed);
}

/// The runtime ID of the live `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// `modules` has the live `module` from now on.
fn remember(modules: &Modules<MODULES>, module: Address) {
    if !modules.add(runtime_of(module)) {
        count(&FULL);
    }
}

/// The names of the live `module` and of the live `wreck` in it, for what this PC tells now; None: only this PC has one of them.
fn names(module: Address, wreck: Address) -> Option<(u64, u64)> {
    let name = |own: Address| leave::key_told(runtime_of(own));
    let both = name(module).zip(name(wreck));
    let is_new = both.is_some() && key_at(module).zip(key_at(wreck)).is_none();
    BY_NAME.fetch_add(is_new.into(), Relaxed);
    both
}

/// The owner hands over the sector with the `objects`, which stands still: what lies in its modules is melted down first,
/// on every PC.
pub(super) fn end_all(objects: &[Cell<u64>]) {
    let melts = image::address(processing_module::global::VTABLE.rva);
    let all = objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    for module in all.filter(|own| own.load_plain::<Address>() == melts) {
        let wreck = wreck_in(module);
        if !wreck.is_null() {
            count(&TOLD_EARLY);
            let what = names(module, wreck);
            ASKS.ask(records::MELTED, what.map(|(module, wreck)| [module, wreck, 0, 1]));
        }
    }
}

/// The wreck that lies in the live `module`; null: none.
fn wreck_in(module: Address) -> Address {
    other_end(module, LIES_IN)
}

/// What the live `object` is tied to by its first connection of the kind `kind`; null: nothing.
pub(super) fn other_end(object: Address, kind: u32) -> Address {
    let connections = object.offset(CONNECTIONS).load_plain::<Address>();
    if connections.is_null() {
        return Address::NULL;
    }
    let how = image::address(component::global::CONNECTION_FIND_FLAGS.rva).load_plain::<u8>();
    let mut found = Found { list: Address::NULL, at: Address::NULL, _more: [0; 3] };
    x4s::<FindFn>(FIND)(&raw mut found, connections, kind, how);
    if found.list.is_null() {
        return Address::NULL;
    }
    let other = found.at.offset(OTHER_END).load_plain::<Address>();
    if other.is_null() { Address::NULL } else { other.offset(ENDS_AT).load_plain::<Address>() }
}

/// Put the live `wreck` into the live `module`, with numbers of this PC's own, as the owner's script did. False: it can not
/// be.
fn put_in(module: Address, wreck: Address) -> bool {
    let of = |object: Address, defaults: u32, which: usize| {
        let known = x4s::<DefaultsFn>(defaults)(object.offset(MACRO).load_plain::<Address>());
        known.offset(which).load_plain::<Address>()
    };
    let (own, into) = (of(wreck, WRECK_DEFAULTS, TAKEN_IN), of(module, MODULE_DEFAULTS, TAKES_IN));
    if own.is_null() || into.is_null() {
        return false;
    }
    count(&PUT_IN);
    local::by_some(|| !x4s::<LinkFn>(LINK)(wreck, own, into, module).is_null())
}

/// X4 works out what a station is short of, and looks for the wreck that lies in one of its modules.
pub(super) extern "C" fn on_lies(
    found: Address,
    all: Address,
    kind: u32,
    how: u8,
    suits: Address,
) -> Address {
    let given = x4s::<LiesFn>(LIES)(found, all, kind, how, suits);
    if leave_out(given, |module| decides(local::sector_key(module.value()))) {
        count(&LYING);
    }
    given
}

/// What was `found` in a module of an owned sector is taken for nothing: only its owner's PC has it there. True: so it was.
pub(super) fn leave_out(found: Address, whose: impl FnOnce(Address) -> Decides) -> bool {
    if found.load_plain::<Address>().is_null() {
        return false;
    }
    let module = found.offset(AT).load_plain::<Address>().offset(OWN_OBJECT).load_plain::<Address>();
    if module.is_null() || whose(module) == Decides::Everyone {
        return false;
    }
    found.store_plain(Address::NULL);
    true
}

/// The event that ends the melting comes to `module`.
pub(super) extern "C" fn on_melted(module: Address, a: usize, b: usize, to_all: u8) {
    let as_x4 = || sites::original::<MeltFn>(Site::Melted)(module, a, b, to_all);
    if EARLY.take(runtime_of(module)) {
        return count(&STALE);
    }
    match decides(local::sector_key(module.value())) {
        Decides::Everyone => as_x4(),
        Decides::Elsewhere => {
            count(&HEARD);
            if !wreck_in(module).is_null() {
                remember(&CAME, module);
            }
        }
        Decides::Here => {
            let wreck = wreck_in(module);
            if wreck.is_null() {
                return as_x4(); // it does nothing
            }
            let what = names(module, wreck);
            ASKS.ask(records::MELTED, what.map(|(module, wreck)| [module, wreck, u64::from(to_all), 0]));
            if what.is_none() {
                as_x4(); // only this PC has one of them
            } else {
                remember(&CAME, module);
            }
        }
    }
}

/// Every PC, in the record's step: the wreck is melted down.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    ASKS.go(slot, kind, numbers, |&[module_key, wreck_key, to_all, is_early, ..]| {
        let Some((module, wreck)) = leave::here(module_key).zip(leave::here(wreck_key)) else {
            return false;
        };
        let module_runtime = runtime_of(module);
        let lies = wreck_in(module);
        if lies.is_null() && !put_in(module, wreck) {
            return false;
        }
        if !lies.is_null() && lies != wreck {
            count(&OTHERS);
        }
        // It began here, and its event is still to come.
        if !CAME.take(module_runtime) && is_early != 0 && !lies.is_null() {
            remember(&EARLY, module);
        }
        as_its(module, || {
            built::with_word(module_key, wreck_key, || {
                sites::original::<MeltFn>(Site::Melted)(module, 0, 0, to_all as u8);
                0
            });
        });
        let sum = built::more(SUM.load(Relaxed), module_key, wreck_key, gate::tick());
        SUM.store(built::more(sum, 0, held_in(module), 0), Relaxed);
        true
    });
}

/// How many kinds of wares lie in the live `module`.
fn held_in(module: Address) -> u64 {
    module.offset(HELD).load_plain::<u64>()
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_me_told", &ASKS.told),
        ("sown_me_late", &ASKS.late),
        ("sown_me_strangers", &ASKS.strangers),
        ("sown_me_unsent", &ASKS.unsent),
        ("sown_me_done", &ASKS.done),
        ("sown_me_void", &ASKS.void),
        ("sown_me_apart", &ASKS.apart),
        ("sown_me_put_in", &PUT_IN),
        ("sown_me_others", &OTHERS),
        ("sown_me_heard", &HEARD),
        ("sown_me_early", &TOLD_EARLY),
        ("sown_me_stale", &STALE),
        ("sown_me_full", &FULL),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_me_sum", SUM.load(Relaxed));
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_me_by_name", BY_NAME.load(Relaxed));
    row.u64("sown_me_lying", LYING.load(Relaxed));
}

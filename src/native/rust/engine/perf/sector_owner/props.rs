//! The small rooms and things X4 puts at the docks of a station or a large ship when somebody comes near to it, the corners
//! where traders stand, the drinks machines, the lockers, and takes away when nobody is near any longer. X4 goes by the level
//! of the station on this PC, and by the rule `near` a PC counts its own player's view alone. So they stood on the PC of
//! whoever was near and nowhere else, while every script that looks for a room or a free place at the station lists them, and
//! those scripts run on every PC. MEASURED: near99-land, step 743 of the second round: four such rooms and a trader's corner
//! on player 2's PC alone; near03-meet: at 958 14 things of one station on player 1's PC alone, 20 steps later a script looked
//! there on that PC only, and from 984 on the same question had 13 answers on one and 9 on the other; at 1,497 the same
//! the other way round.
//! Now the owner of the place tells what X4 is about to do there, and does it with all others in the record's step: the same
//! things, with X4's own functions, the shared numbers and the dice of that step. What X4 goes by comes along (how many people
//! are in the station, `Inputs`): the others may have another count. X4 makes nothing twice: it looks for each of them
//! whether it is there. In a place every PC works out X4 does it by itself, on all of them in one step.
//! WHERE A PLACE CHANGES HANDS. The owner may be far from a station while the player who comes is near to it: nobody has
//! its rooms, and X4 looks only when a level goes up or down. So while a sector settles that has just opened
//! (`octrees`), X4 does nothing of this there, and at the end every PC goes over all of it in one order: what is near
//! has them, what is not has none (`settles`). The same for a ship that comes out of a sector with an owner (`enters`).
//! A sector that gets an owner needs nothing: until then all had the same.
//! No room is taken from around somebody: a ship may fly in another PC's sector with a player aboard, until that opens.
//! The floor people walk on is laid out when a module is near; the owner's is asked for before the record comes, so
//! it is asked for once more, as X4 does when a script puts something there.
//! LATER THAN X4: the corners of a dock appear as many steps later as a record takes, and after an opening when it has settled.
//! WHAT TO READ (`PERF_NEAR`): `sown_dp_told`, `_sum`, `_done`, `_empty`, `_settled` and `_settled_sum` are the same on every
//! PC; `_done`, modules at which something was made or taken by a record, above 0 says that this works. `_empty`: X4 was to make
//! something and nothing came, as at a dock that has no such things. `_own`, `_others`, `_held`:
//! how often X4 was about to do it in a sector of this PC, of another one, in one that settles. `_late`: told, but everybody's by
//! then. `_missing`, `_full`: must be none. `_us`: the longest and all the time that making and taking took here.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{class_id, component, thread_state};
use x4::{Address, Cell, Row, gate, lockstep, os, registry, tls};

use super::attention::{NEARBY, chain, here, runtime_of};
use super::events::count;
use super::pieces::us_since;
use super::travel::MET;
use super::values::{Reader, Writer};
use super::wanted::x4s;
use super::{Decides, built, decides, leave, local, news, octrees, pieces, records, scans, travel};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// X4 makes what belongs to a module: its list of all such things, the module, two numbers of the sector, how full the station
/// is, some yes or no, where the dice begin.
pub(super) type MakeFn = extern "C" fn(Address, Address, f32, f32, f32, Address, Address);
/// Where that stands (9.00).
pub(super) const MAKE: u32 = 0x99_0fa0;
/// X4 takes all of it away again: nothing, the module. Whether there was something.
pub(super) type TakeFn = extern "C" fn(Address, Address) -> u64;
/// Where that stands.
pub(super) const TAKE: u32 = 0x99_1460;
/// A module hears X4's event that it is to have them: the module, whom the event is of, the module again. It works out what
/// `MakeFn` goes by, calls it, and asks for the floor people walk on when somebody is near.
type HearsFn = extern "C" fn(Address, Address);
/// Where that stands.
const HEARS: u32 = 0x80_e800;
/// X4 lays the floor of a module out anew: the module, the box in it.
type FloorFn = extern "C" fn(Address, Address);
/// Where that stands.
const FLOOR: u32 = 0x75_b440;
/// Their first 16 bytes, the same on 634655; `trade::sites` looks at them before it writes anything.
pub(super) const CALLED: [(u32, &CStr); 2] = [
    (HEARS, c"31963e3b84026e12e2e9ee5c30ff8ff3234cca299f711c249adb752ed7c6e1b7"),
    (FLOOR, c"c6893df26a5559e985323bb1135a7c280e5e1bc09b45a797de3dda7d273353ad"),
];

/// In the table of a thing's kind: is it one of these,
const IS_PROP: usize = 0x1830;
/// does what it is in have them at all,
const MAY_HAVE: usize = 0x1838;
/// and the box around it.
const BOX: usize = 0x1490;
/// X4 asks the first two of the thing alone,
type IsFn = extern "C" fn(Address) -> u8;
/// and the last one, too.
type BoxFn = extern "C" fn(Address) -> Address;
/// X4's class numbers of the modules that have such things: docks, and what is being built.
const MODULES: [i32; 2] = [0x27, 9];

/// Words of one module in the news: its key, what is done, five of what X4 goes by.
pub(super) const WORDS: usize = 9;
/// Modules in one piece of news: behind its length, `CODE` and their number.
pub(super) const EACH: usize = (news::WORDS - 3) / WORDS;
/// The word news of this kind begins with (`news`).
pub(super) const CODE: u32 = 14;
/// Modules that wait to be told, or are gone over in one step, at most.
const MANY: usize = 1 << 10;
/// Ships that have changed sectors a moment ago at most.
const SHIPS: usize = 256;
/// A ship settles so many steps after X4 was asked to look at it anew,
const SOON: u64 = 3;
/// and so many after it crossed when nobody asks: X4 looks by itself by then.
const AT_LAST: u64 = 90;
/// So many records stay free for all else.
const SPARE: usize = records::ROOM / 2;

/// What X4 goes by when it makes them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Inputs {
    /// Two numbers of the sector,
    pub(super) sector: [f32; 2],
    /// how full of people the station is,
    pub(super) full: f32,
    /// some yes or no about it,
    pub(super) flags: u32,
    /// and where the dice begin, by the module's place in it.
    pub(super) dice: u64,
}

/// What is done at one module: X4 makes what belongs there going by these, or, None, takes it away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Told {
    /// The module: its runtime ID here, in the news its key.
    pub(super) module: u64,
    /// See above.
    pub(super) makes: Option<Inputs>,
}

impl Told {
    /// Nothing.
    const NONE: Self = Self { module: 0, makes: None };

    /// Into the news.
    pub(super) fn write(&self, out: &mut Writer<'_>) {
        let own = self.makes.unwrap_or_default();
        out.long(self.module);
        out.word(self.makes.is_some().into());
        [own.sector[0], own.sector[1], own.full].iter().for_each(|own| out.word(own.to_bits()));
        out.word(own.flags);
        out.long(own.dice);
    }

    /// Out of the news; None: they are not whole.
    pub(super) fn read(from: &mut Reader<'_>) -> Option<Self> {
        let (module, makes) = (from.long()?, from.word()? != 0);
        let [one, two, full] = [from.word()?, from.word()?, from.word()?].map(f32::from_bits);
        let own = Inputs { sector: [one, two], full, flags: from.word()?, dice: from.long()? };
        Some(Self { module, makes: makes.then_some(own) })
    }

    /// One number made of it, with its `key`.
    fn mark(&self, key: u64) -> u64 {
        let own = self.makes.unwrap_or_default();
        let both = |one: u32, two: u32| u64::from(one) << 32 | u64::from(two);
        let what = both(own.full.to_bits(), own.flags);
        let sector = both(own.sector[0].to_bits(), own.sector[1].to_bits());
        let word =
            lockstep::seed(u64::from(CODE), gate::tick(), key, what, own.dice, self.makes.is_some().into());
        lockstep::mix(word ^ sector)
    }
}

/// Whose work it is when X4 comes to `on_make`.
#[derive(Clone, Copy)]
enum Hand {
    /// X4's own: see `on_make`.
    X4,
    /// Every PC's in this step, by what each has worked out,
    All,
    /// or by what the owner told.
    Told(Inputs),
}

/// See `Hand`.
static HAND: Cell<Hand> = Cell::new(Hand::X4);
/// What this PC has to tell, in order,
static DUE: [Cell<Told>; MANY] = [const { Cell::new(Told::NONE) }; MANY];
/// and how much of it.
static DUE_COUNT: AtomicUsize = AtomicUsize::new(0);
/// The ships that settle, each with the step in which it does: the same on every PC.
static SETTLING: Ships<SHIPS> = Ships::new();
/// The modules gone over in this step, each with its key and whether it is to have them.
static FOUND: [Cell<(u64, u64, bool)>; MANY] = [const { Cell::new((0, 0, false)) }; MANY];

/// Modules that were told of: the same on every PC,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// one number made of them with what was told,
static SUM: AtomicU64 = AtomicU64::new(0);
/// those at which something was made or taken by it,
static DONE: AtomicU64 = AtomicU64::new(0);
/// those at which X4 was to make something by it and nothing came,
static EMPTY: AtomicU64 = AtomicU64::new(0);
/// and by the end of a settling, in everybody's sectors,
static SETTLED: AtomicU64 = AtomicU64::new(0);
/// and one number made of these and of what X4 went by there.
static SETTLED_SUM: AtomicU64 = AtomicU64::new(0);
/// X4 was about to do something at a module in a sector of this PC,
static OWN: AtomicU64 = AtomicU64::new(0);
/// of another one,
static OTHERS: AtomicU64 = AtomicU64::new(0);
/// and in one that settles.
static HELD: AtomicU64 = AtomicU64::new(0);
/// Told, but everybody's by then,
static LATE: AtomicU64 = AtomicU64::new(0);
/// not here,
static MISSING: AtomicU64 = AtomicU64::new(0);
/// or without a key to tell it by: must be none.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// There was no room: must be none.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Not taken away, for a player is there.
static SPARED: AtomicU64 = AtomicU64::new(0);
/// Not on X4's own thread: must be none.
static OTHER_THREAD: AtomicU64 = AtomicU64::new(0);
/// Microseconds the longest module took, by a record or a settling,
static US_MOST: AtomicU64 = AtomicU64::new(0);
/// and all of them.
static US_ALL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    HAND.set(Hand::X4);
    DUE_COUNT.store(0, Relaxed);
    SETTLING.clear();
    for own in [&TOLD, &SUM, &DONE, &EMPTY, &SETTLED, &SETTLED_SUM] {
        own.store(0, Relaxed);
    }
}

/// Things that wait for a step of their own, by their runtime IDs.
pub(super) struct Ships<const N: usize> {
    /// Each with its step; 0: a free place.
    all: [Cell<(u64, u64)>; N],
    /// How many there are.
    many: AtomicUsize,
}

impl<const N: usize> Ships<N> {
    /// Nobody waits.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new((0, 0)) }; N], many: AtomicUsize::new(0) }
    }

    /// Nobody does any longer.
    pub(super) fn clear(&self) {
        self.all.iter().for_each(|own| own.set((0, 0)));
        self.many.store(0, Relaxed);
    }

    /// `ship` waits until the step `until`, whatever was said of it before. False: there is no room.
    pub(super) fn wait(&self, ship: u64, until: u64) -> bool {
        let is = |key: u64| self.all.iter().find(|own| own.get().0 == key);
        if let Some(own) = is(ship) {
            own.set((ship, until));
            return true;
        }
        let Some(own) = is(0) else { return false };
        own.set((ship, until));
        self.many.fetch_add(1, Relaxed);
        true
    }

    /// Somebody waits.
    pub(super) fn is_any(&self) -> bool {
        self.many.load(Relaxed) != 0
    }

    /// `ship` waits.
    pub(super) fn has(&self, ship: u64) -> bool {
        self.many.load(Relaxed) != 0 && ship != 0 && self.all.iter().any(|own| own.get().0 == ship)
    }

    /// One whose step has come by `tick`, which waits no longer.
    pub(super) fn next(&self, tick: u64) -> Option<u64> {
        if self.many.load(Relaxed) == 0 {
            return None;
        }
        let own = self.all.iter().find(|own| own.get().0 != 0 && own.get().1 <= tick)?;
        let ship = own.get().0;
        own.set((0, 0));
        self.many.fetch_sub(1, Relaxed);
        Some(ship)
    }
}

/// A module in something that is as near as `level`, and that `has` such things or none: Some(true): they are to be made,
/// Some(false): to be taken away.
pub(super) const fn lacks(level: i32, has: bool) -> Option<bool> {
    match (level >= NEARBY, has) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

/// This cure is at work: each PC counts the views of its own places alone.
fn is_on() -> bool {
    super::is_near()
}

/// The function in the place `slot` of the table of `object`'s kind.
fn in_table<F: x4::facts::CFn>(object: Address, slot: usize) -> F {
    let own = object.load_plain::<Address>().offset(slot).load_plain::<Address>();
    own.as_c_fn::<F>().expect("props: a function of a kind")
}

/// The live `object` is of X4's class `class`.
fn is(object: Address, class: i32) -> bool {
    object.component().and_then(|own| own.is_class(class)) == Some(true)
}

/// The station or ship the live `module` belongs to.
fn whose(module: Address) -> Option<Address> {
    chain(module).skip(1).find(|&own| is(own, class_id::proposed::CONTAINER as i32))
}

/// The live `module` has some of these things.
fn has_some(module: Address) -> bool {
    built::children(module).any(|own| in_table::<IsFn>(own, IS_PROP)(own) != 0)
}

/// Its sector, or a ship it is in, was opened a moment ago: what each PC has of the levels there is its own.
fn settles_now(module: Address, sector: u64) -> bool {
    octrees::settles(sector) || chain(module).any(|own| SETTLING.has(runtime_of(own)))
}

/// Whether X4 may do it now by itself: it may in a sector every PC works out. Else the owner tells `told`.
fn may(module: Address, told: impl FnOnce() -> Told) -> bool {
    if !gate::on_frame_thread() {
        count(&OTHER_THREAD);
        return true;
    }
    let sector = local::sector_key(module.value());
    match decides(sector) {
        Decides::Everyone if settles_now(module, sector) => count(&HELD),
        Decides::Everyone => return true,
        Decides::Here => {
            count(&OWN);
            due(told());
        }
        Decides::Elsewhere => count(&OTHERS),
    }
    false
}

/// The owner: `told` is to be told.
fn due(told: Told) {
    let at = DUE_COUNT.load(Relaxed);
    let Some(place) = DUE.get(at) else {
        return count(&FULL);
    };
    place.set(told);
    DUE_COUNT.store(at + 1, Relaxed);
}

/// X4 is about to make what belongs to the live `module`.
pub(super) extern "C" fn on_make(
    all: Address,
    module: Address,
    one: f32,
    two: f32,
    full: f32,
    flags: Address,
    dice: Address,
) {
    let make = x4s::<MakeFn>(MAKE);
    let hand = HAND.get();
    if let Hand::Told(own) = hand {
        let flags = Address::new((&raw const own.flags).expose_provenance());
        let dice = Address::new((&raw const own.dice).expose_provenance());
        return make(all, module, own.sector[0], own.sector[1], own.full, flags, dice);
    }
    let told = || {
        let own = Inputs {
            sector: [one, two],
            full,
            flags: flags.load_plain::<u32>(),
            dice: dice.load_plain::<u64>(),
        };
        Told { module: runtime_of(module), makes: Some(own) }
    };
    if matches!(hand, Hand::All) {
        // Each PC goes by its own people of the station here: were they unlike, this number says it.
        settled(told().mark(0));
    }
    if !is_on() || matches!(hand, Hand::All) || may(module, told) {
        make(all, module, one, two, full, flags, dice);
    }
}

/// `word` goes into the number of all that settled.
fn settled(word: u64) {
    SETTLED_SUM.store(lockstep::mix(SETTLED_SUM.load(Relaxed) ^ word), Relaxed);
}

/// X4 is about to take it away: nobody is near any longer.
pub(super) extern "C" fn on_take(nothing: Address, module: Address) -> u64 {
    if !is_on() || may(module, || Told { module: runtime_of(module), makes: None }) {
        return x4s::<TakeFn>(TAKE)(nothing, module);
    }
    0
}

/// Every PC in the same step, between two steps of X4's: it is done at the live `module` with the key `key`. Whether that has
/// changed anything.
fn does(module: Address, key: u64, hand: Option<Hand>) -> bool {
    let from = os::performance_counter();
    // Where X4 needs dice of its own it takes this step's; whoever runs this puts X4's word back.
    let word = tls::x4_block().offset(thread_state::RNG_STATE);
    word.store_plain::<u64>(lockstep::seed(u64::from(CODE), gate::tick(), key, 0, 0, 0));
    let many = || built::children(module).count();
    let before = many();
    if let Some(hand) = hand {
        HAND.set(hand);
        x4::guard::finally(|| x4s::<HearsFn>(HEARS)(module, module), || HAND.set(Hand::X4));
    } else {
        // Also where nothing is: X4 raises an event first, by which the scripts clear their people away.
        x4s::<TakeFn>(TAKE)(Address::NULL, module);
    }
    let has_changed = many() != before;
    if has_changed && hand.is_some() && here(module) >= NEARBY {
        lays_anew(module);
    }
    let us = us_since(from);
    US_MOST.fetch_max(us, Relaxed);
    US_ALL.fetch_add(us, Relaxed);
    has_changed
}

/// X4 is to lay the whole floor of the live `module` out anew. Whether it was asked: X4 knows how large the module is.
pub(super) fn lays_anew(module: Address) -> bool {
    let around = in_table::<BoxFn>(module, BOX)(module);
    if around.is_null() {
        return false;
    }
    x4s::<FloorFn>(FLOOR)(module, around);
    true
}

/// A player is in the station or ship the live `module` belongs to.
fn has_player(module: Address) -> bool {
    let Some(whose) = whose(module) else { return false };
    let players = (1..=PLAYERS_MAX as u32).map(scans::player_in);
    players.filter(|own| !own.is_null()).any(|own| chain(own).any(|at| at == whose))
}

/// The owner, after a step: what X4 was about to do goes now.
pub(super) fn say() {
    let all = DUE_COUNT.load(Relaxed);
    if all == 0 || records::free() < SPARE {
        return;
    }
    let mut named = [Told::NONE; EACH];
    let mut done = 0;
    while done < all {
        let (mut many, mut next) = (0, done);
        while next < all && many < EACH {
            let own = DUE[next].get();
            next += 1;
            let Some(module) = registry::find(own.module).map(Address::of) else { continue };
            if decides(local::sector_key(module.value())) != Decides::Here {
                continue; // everybody's by now: it settles
            }
            if own.makes.is_none() && has_player(module) {
                count(&SPARED);
                continue;
            }
            match leave::key_told(own.module) {
                Some(key) => {
                    named[many] = Told { module: key, ..own };
                    many += 1;
                }
                None => count(&NAMELESS),
            }
        }
        if many != 0 && !send(&named[..many]) {
            break;
        }
        done = next;
    }
    for at in done..all {
        DUE[at - done].set(DUE[at].get());
    }
    DUE_COUNT.store(all - done, Relaxed);
}

/// Tell `some`; false: there is no room now.
fn send(some: &[Told]) -> bool {
    news::send(|out| {
        out.word(CODE);
        out.word(some.len() as u32);
        some.iter().for_each(|own| own.write(out));
    })
}

/// Every PC in the same step: the owner's X4 was about to do this.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    for _ in 0..from.word()? {
        let told = Told::read(&mut from)?;
        SUM.store(lockstep::mix(SUM.load(Relaxed) ^ told.mark(told.module)), Relaxed);
        let Some(module) = leave::here(told.module) else {
            count(&MISSING);
            continue;
        };
        if decides(local::sector_key(module.value())) == Decides::Everyone {
            count(&LATE); // it settles
            continue;
        }
        let is_make = told.makes.is_some();
        let has_changed = does(module, told.module, told.makes.map(Hand::Told));
        DONE.fetch_add(has_changed.into(), Relaxed);
        EMPTY.fetch_add((is_make && !has_changed).into(), Relaxed);
    }
    Some(&TOLD)
}

/// Every PC in the same step: the ship at `ship` goes from the sector `before` into the sector `sector`.
pub(super) fn enters(ship: Address, before: u64, sector: u64) {
    if is_on() && before != sector && decides(before) != Decides::Everyone {
        waits(ship, AT_LAST);
    }
}

/// Every PC in the same step: X4 looks at the ship at `ship` in the next one.
pub(super) fn looks_anew(ship: Address) {
    if is_on() {
        waits(ship, SOON);
    }
}

/// The ship at `ship` settles in so many steps.
fn waits(ship: Address, steps: u64) {
    if !SETTLING.wait(runtime_of(ship), gate::tick() + steps) {
        count(&FULL);
    }
}

/// Some ship settles: nobody who joins gets the game as it is now. The same on every PC.
pub(super) fn is_settling() -> bool {
    SETTLING.is_any()
}

/// Every PC, after each step `tick`: the ships whose time has come settle.
pub(super) fn step(tick: u64) {
    while let Some(ship) = SETTLING.next(tick) {
        if let Some(ship) = registry::find(ship).map(Address::of) {
            settle(ship);
        }
    }
}

/// Every PC in the same step: the sector `sector` has settled.
pub(super) fn settles(sector: u64) {
    if let Some(sector) = leave::here(sector).filter(|_| is_on()) {
        settle(sector);
    }
}

/// Every PC in the same step: all modules in `place`, a sector or a ship, have what belongs to them when somebody is near, and
/// nothing when nobody is. In a sector with an owner that one tells it.
fn settle(place: Address) {
    let who = decides(local::sector_key(place.value()));
    if who == Decides::Elsewhere {
        return;
    }
    let Some(met) = pieces::under(place, &MET) else {
        return count(&FULL);
    };
    let mut many = 0;
    for module in MET[..met].iter().filter_map(|own| registry::find(own.get())).map(Address::of) {
        if !MODULES.iter().any(|&class| is(module, class)) {
            continue;
        }
        let Some(level) = whose(module).map(here) else { continue };
        let Some(makes) = lacks(level, has_some(module)) else { continue };
        if makes && in_table::<IsFn>(module, MAY_HAVE)(module) == 0 {
            continue;
        }
        let runtime = runtime_of(module);
        match (FOUND.get(many), leave::key_by_all(runtime)) {
            (Some(to), Some(key)) => {
                to.set((key, runtime, makes));
                many += 1;
            }
            (None, _) => count(&FULL),
            (_, None) => count(&NAMELESS),
        }
    }
    let found = x4::c::slice_mut(FOUND.as_ptr().cast::<(u64, u64, bool)>().cast_mut(), many);
    found.sort_unstable();
    if who == Decides::Here {
        for &(_, runtime, makes) in found.iter() {
            match registry::find(runtime).map(Address::of) {
                Some(module) if makes => x4s::<HearsFn>(HEARS)(module, module), // and so to `on_make`
                _ => due(Told { module: runtime, makes: None }),
            }
        }
        return;
    }
    travel::between_steps(|| {
        for &(key, runtime, makes) in found.iter() {
            let Some(module) = registry::find(runtime).map(Address::of) else { continue };
            if does(module, key, makes.then_some(Hand::All)) {
                count(&SETTLED);
                settled(lockstep::seed(u64::from(CODE), gate::tick(), key, makes.into(), 0, 0));
            }
        }
    });
}

/// The part of the `PERF_NEAR` row. The first six are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_dp_told", TOLD.load(Relaxed));
    row.hex64("sown_dp_sum", SUM.load(Relaxed));
    row.u64("sown_dp_done", DONE.load(Relaxed));
    row.u64("sown_dp_empty", EMPTY.load(Relaxed));
    row.u64("sown_dp_settled", SETTLED.load(Relaxed));
    row.hex64("sown_dp_settled_sum", SETTLED_SUM.load(Relaxed));
    for (name, value) in [
        ("sown_dp_own", &OWN),
        ("sown_dp_others", &OTHERS),
        ("sown_dp_held", &HELD),
        ("sown_dp_late", &LATE),
        ("sown_dp_missing", &MISSING),
        ("sown_dp_nameless", &NAMELESS),
        ("sown_dp_full", &FULL),
        ("sown_dp_spared", &SPARED),
        ("sown_dp_thread", &OTHER_THREAD),
        ("sown_dp_us", &US_MOST),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.append_text(":").append_u64(US_ALL.load(Relaxed));
}

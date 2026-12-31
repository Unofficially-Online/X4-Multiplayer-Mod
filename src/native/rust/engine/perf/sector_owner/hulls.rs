//! Where on the hull of a station or a ship a script puts something. X4 shoots rays at the collision shapes for it
//! (find_object_surface), and a PC has those only near its own player. The scripts of the data leaks run on every PC:
//! each asks whether the shapes are there (isphysicsready), looks for a place on a module and puts a leak there; when
//! there is none it tries again five seconds later, ten times. By the rule `near` that went two ways: the PC whose player
//! was beside the station put its leaks there, and the other one began its next tries. MEASURED (hl01-near, kit 0501): in
//! step 1,381 seven leaks here and seven tries there, which take as many of the numbers all PCs count together; in step
//! 1,641 the next seven tries on one PC alone, and out of step they were.
//!
//! So in a sector with an owner such a script finds no place at first, on every PC, the owner's too. The owner has X4
//! look for one all the same, for itself alone: with the script's own wishes, but with a table of ours where the script's
//! variables are. It tells the place (`news`), measured from the module, which every PC has. The next try of the same
//! script at the same module finds it, on every PC in the same step, and it is used up. Nearly all of X4's scripts that
//! look for a place try again, or do without: the leaks of the stations and of missions, a boarding, the camera's journeys.
//! Whether the shapes are there such a script hears as yes when somebody is near enough to see the thing, by what was
//! told of that (`attention`); a script's search for stations with shapes (physicsareready) hears the same.
//!
//! A few scripts ask once and put there what a player has to find, wherever that is: two of X4's stories, four times.
//! Without an answer it would lie in the middle of the ship, out of reach. They are those that want the place in the
//! space of the hull itself and name no part of it; none that tries again does. Such a script gets a place on top of the
//! hull's own box at once, by numbers every PC has alike (`on_top`). It is near the hull, not on it, and not where the
//! script may have wished it: where a bomb hangs need not be the same number on every PC. Where every PC works the sector
//! out, X4 finds the place on the hull. NOT PLAYED. `sown_hl_on_top` counts them, the same on every PC.
//! OPEN: a script that asks once and names no space either gets nothing in its first step, for so do those that look at the
//! answer and ask again. X4 has one, in a Timelines scenario: its engineers would begin in the middle of the station.
//! In a sector every PC works out all have the shapes, and X4 looks itself. A script that runs on one PC alone puts there
//! what that PC tells, as ever.
//!
//! `sown_hl_asked`, `_told`, `_given` and `_sum` are the same on every PC, the first above 0 says that this stands.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{class_id, component, value, variable};
use x4::facts::Function;
use x4::{Address, Cell, Row, gate, image, lockstep, mem, registry};

use super::doings::ActFn;
use super::events::count;
use super::gives::seen;
use super::searched::{self, FitsFn};
use super::trade::sites::{Site, original};
use super::values::{self, Fresh, NOTHING, Place, Reader, VALUE};
use super::{Decides, answers, attention, decides, leave, local, looks, news, shared_tables, skills, told};
use crate::determinism::scripts::md::script_rng::{self, Running};

/// The word news of this kind begins with (`news`).
pub(super) const CODE: u32 = 13;
/// X4's number for `isphysicsready`.
const READY: u32 = 0x2bb;
/// Where X4's filter for it has the answer it wants.
const WANTED: usize = 0x40;
/// In X4's action: on whose hull,
const WHOSE: usize = 0x28;
/// on which part of it, if not anywhere,
const PART: usize = 0x38;
/// in the space of what the place is to be,
const SPACE: usize = 0x58;
/// how high above the hull,
const HEIGHT: usize = 0x68;
/// how a thing there is to be turned from where it looks away from the hull,
const TURNED_BY: usize = 0x228;
/// and where the place goes, and how a thing there is turned: a script's table, and behind it the key in it.
pub(super) const RESULTS: [usize; 2] = [0x260, 0x280];
/// Words of the action.
pub(super) const ACTION: usize = 0x2a0 / 8;
/// X4's type of a value that says how something is turned: counted, three rows of four numbers.
const TURN_VALUE: u32 = 0x65;
/// The numbers in a counted place or turn.
const NUMBERS: usize = 0x20;
/// Places every PC keeps at most, the oldest one goes,
const PLACES: usize = 64;
/// for so many steps: what a mission tries again some minutes later finds it still.
const KEEPS: u64 = 20_000;
/// So long the owner does not look again for what it has told: its news is on its way.
const ON_WAY: u64 = 240;
/// Looks of the owner's in one step at most: a script may ask for each of a station's modules.
const MOST: u64 = 8;
/// The domain of `SUM`.
const HULLS: u64 = 0x4855_4c4c_5331;

/// X4 writes at a key of a table: the table, the script's frame, the key, the value.
type AssignFn = extern "C" fn(Address, usize, Address, Address) -> usize;
/// A value lets go what it held and holds a new turn.
type SetTurnFn = extern "C" fn(Address, *const Turned);
/// A value lets go what it held and holds a new place.
type SetPlaceFn = extern "C" fn(Address, *const Place);
/// A value lets go what it held and holds a new empty table.
type SetTableFn = extern "C" fn(Address) -> Address;
/// X4 works out a turn a script wishes: the wish, the turn, the script's frame.
type TurnFn = extern "C" fn(Address, *mut Turned, usize) -> usize;
/// X4 says how big a thing is by itself: half its sizes, and from 0x10 on its middle.
type BoxFn = extern "C" fn(Address) -> Address;
/// A counted value lets go what it held.
type ReleaseFn = extern "C" fn(Address);

/// X4's functions for the first two,
const ASSIGN: Function = variable::proposed::function::SCRIPT_VARIABLE_WORLD_VALUES_ASSIGN;
/// see above.
const SET_TURN: Function = value::proposed::function::SET_ROTATION;
/// and for the turn that is wished.
const TURN: Function = Function::new(0xc7_0180, 0, c"", c"action.wished_turn");
/// They are known by their first 16 bytes, on 9.00 and 634655: we stand in the middle of `ASSIGN` (`wing_notes`).
const FIRST: [(u32, &CStr); 3] = [
    (ASSIGN.rva, c"910387d611f5f9c79f433b80b3e779542995d6b5cc399da69b3b45f860bce871"),
    (SET_TURN.rva, c"99cccf7e498fc4f187d5e78dbba6d224ecad6a873afa1fb345fa8b35fd92dffe"),
    (TURN.rva, c"52dec34d5f191fdb7199117441cf4081699bcf2d7193c7c965e12c07decb9bb0"),
];

/// Three rows of four numbers, as X4 lays them out.
#[repr(C, align(16))]
struct Turned([u32; 12]);

/// A copy of X4's action.
#[repr(C, align(16))]
struct Copied([u64; ACTION]);

/// A place on a hull: the place, measured from what the hull is of, and how a thing there is turned; bit by bit as X4 has
/// them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Spot {
    /// Four numbers.
    pub(super) place: [u32; 4],
    /// Three rows of four.
    pub(super) turn: [u32; 12],
}

impl Spot {
    /// One number made of it.
    fn sum(&self) -> u64 {
        self.place.iter().chain(&self.turn).fold(1, |sum, &word| lockstep::mix(sum ^ u64::from(word)))
    }
}

/// A spot that was told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Told {
    /// On whose hull, by its key; 0: this place is free.
    key: u64,
    /// For which script.
    by: u64,
    /// In which step.
    tick: u64,
    /// The spot.
    spot: Spot,
}

/// A free place.
const FREE: Told = Told { key: 0, by: 0, tick: 0, spot: Spot { place: [0; 4], turn: [0; 12] } };

/// Spots, the last `N` that were told and not used up.
pub(super) struct Spots<const N: usize> {
    /// They.
    all: [Cell<Told>; N],
    /// Where the next one goes.
    next: AtomicUsize,
}

impl<const N: usize> Spots<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new(FREE) }; N], next: AtomicUsize::new(0) }
    }

    /// Forget them all.
    pub(super) fn clear(&self) {
        self.all.iter().for_each(|own| own.set(FREE));
        self.next.store(0, Relaxed);
    }

    /// The script `by` gets `spot` on the hull of `key`, told in step `tick`, in place of an older one.
    pub(super) fn tell(&self, key: u64, by: u64, tick: u64, spot: Spot) {
        let same = self.all.iter().find(|own| own.get().key == key && own.get().by == by);
        let to = same.unwrap_or_else(|| &self.all[self.next.fetch_add(1, Relaxed) % N]);
        to.set(Told { key, by, tick, spot });
    }

    /// The one for `by`, told less than `keeps` steps before `tick`, whose key `is_it`.
    fn find(&self, is_it: impl Fn(u64) -> bool, by: u64, tick: u64, keeps: u64) -> Option<&Cell<Told>> {
        self.all.iter().find(|own| {
            let own = own.get();
            own.key != 0 && own.by == by && tick.saturating_sub(own.tick) < keeps && is_it(own.key)
        })
    }

    /// There is one, see `find`.
    pub(super) fn has(&self, key: u64, by: u64, tick: u64, keeps: u64) -> bool {
        self.find(|own| own == key, by, tick, keeps).is_some()
    }

    /// See `find`: it is used up.
    pub(super) fn take(&self, is_it: impl Fn(u64) -> bool, by: u64, tick: u64, keeps: u64) -> Option<Spot> {
        self.find(is_it, by, tick, keeps).map(|own| {
            let spot = own.get().spot;
            own.set(FREE);
            spot
        })
    }
}

/// What every PC was told, the same on all of them.
static KEPT: Spots<PLACES> = Spots::new();
/// What this PC has told a short time ago.
static SENT: Spots<PLACES> = Spots::new();
/// The step this PC looked in last, and how often in it.
static LOOKED: Cell<(u64, u64)> = Cell::new((0, 0));
/// The step a script got a place on top in last, and how often in it: the same on every PC.
static TOPPED: Cell<(u64, u64)> = Cell::new((0, 0));

/// Looks for a place on a hull in a sector with an owner, by scripts every PC runs: the same on every PC,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// places told, the same,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// places such a script got, the same,
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// places on top of a hull's box, for a script that asks once, the same,
static ON_TOP: AtomicU64 = AtomicU64::new(0);
/// and one number made of all these: the same.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Questions whether the shapes are there that such a script got its answer to from here,
static READIES: AtomicU64 = AtomicU64::new(0);
/// and those this PC's own X4 would have answered otherwise.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Looks of this PC's as the owner,
static WORKED: AtomicU64 = AtomicU64::new(0);
/// and those that found nothing: the shapes are not there yet, or there is no room.
static EMPTY: AtomicU64 = AtomicU64::new(0);
/// Modules that had no key to tell them by.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Places there was no room for among the records: the script's next try looks again.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Places on something that is not here: the PCs are apart, or it is gone.
static MISSING: AtomicU64 = AtomicU64::new(0);

/// X4's functions this needs are those we know.
pub(super) fn prepared() -> bool {
    FIRST.iter().all(|&(rva, digest)| {
        image::mapped(rva)
            && image::address(rva).read::<[u8; 16]>().is_some_and(|bytes| mem::hash_ok(&bytes, digest))
    })
}

/// Another session begins.
pub(super) fn forget() {
    KEPT.clear();
    SENT.clear();
    LOOKED.set((0, 0));
    TOPPED.set((0, 0));
    [&ASKED, &TOLD, &GIVEN, &ON_TOP, &SUM].iter().for_each(|own| own.store(0, Relaxed));
}

/// One more goes into the number made of all.
fn add(key: u64, by: u64, what: u64) {
    SUM.store(lockstep::seed(HULLS ^ SUM.load(Relaxed), gate::tick(), key, by, what, 0), Relaxed);
}

/// A script asks for the property with X4's number `number`: whether the shapes are there.
pub(super) fn covers(number: u32) -> bool {
    number == READY
}

/// For everybody the shapes of the live thing at `object` are there; None: X4 says it, for every PC works the place out.
fn is_ready(object: Address) -> Option<bool> {
    let sector = local::sector_key(object.value());
    (decides(sector) != Decides::Everyone).then(|| attention::is_seen(object, sector))
}

/// A script from outside asks that of the live thing at `object`: X4's value it gets; None: X4 answers.
pub(super) fn answer(object: usize, is_common: bool) -> Option<[u64; 2]> {
    let is = is_ready(Address::new(object))?;
    if is_common {
        count(&READIES);
    }
    Some([value::proposed::TYPE_INTEGER.into(), is.into()])
}

/// X4 asks for a search whether the shapes of the object at `object` are there as `filter` wishes it.
pub(super) extern "C" fn on_fits(filter: Address, object: usize) -> u8 {
    let x4s = original::<FitsFn>(Site::Shapes)(filter, object);
    if object == 0 || !told::is_outside() {
        return x4s;
    }
    let own = Address::new(object);
    let has_shapes = own.component().and_then(|own| own.is_class(class_id::proposed::POSITIONAL as i32));
    let Some(is) = is_ready(own).filter(|_| has_shapes == Some(true)) else {
        return x4s;
    };
    let fits = u8::from(is == (filter.offset(WANTED).load_plain::<u8>() != 0));
    OTHERWISE.fetch_add((fits != x4s).into(), Relaxed);
    if told::is_common() && searched::is_everybodys(own) {
        count(&READIES);
    }
    fits
}

/// The script that runs, by a number that is the same on every PC.
fn asker() -> u64 {
    match script_rng::running() {
        Some(Running::Mission(cue)) => looks::path_of(cue),
        Some(Running::Ship(context)) => {
            script_rng::ship_script(context).map_or(0, |[whose, script]| lockstep::mix(whose) ^ script)
        }
        None => 0,
    }
}

/// A script looks for a place on a hull: X4's action, the script's state, its frame.
pub(super) extern "C" fn on_find(own: Address, state: usize, frame: usize) {
    let x4s = original::<ActFn>(Site::Surface);
    let is_work = super::requested() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if !is_work || !told::is_common() {
        return x4s(own, state, frame);
    }
    let whose = seen(own.offset(WHOSE), frame, |kind, held| (kind == value::TYPE_COMPONENT).then_some(held));
    let Some((runtime, thing)) = whose.and_then(|own| Some((own, registry::find(own).map(Address::of)?)))
    else {
        return x4s(own, state, frame);
    };
    let decides = decides(local::sector_key(thing.value()));
    if decides == Decides::Everyone {
        return x4s(own, state, frame);
    }
    let height = wished_height(own, frame);
    // One script may look for things of two sizes on one hull. The place it wishes is no part of it: see `on_top`.
    let (by, tick) = (asker() ^ lockstep::mix(height.to_bits().into()), gate::tick());
    let told = KEPT.take(|key| leave::runtime_of(key) == runtime, by, tick, KEEPS);
    let key = leave::key_by_all(runtime).unwrap_or(0);
    count(&ASKED);
    GIVEN.fetch_add(told.is_some().into(), Relaxed);
    let top = if told.is_none() { for_once(own, frame, [runtime, key, by], thing, height) } else { None };
    add(key, by, top.map_or_else(|| told.is_some().into(), |top| top.sum()));
    give(own, frame, told.or(top));
    if told.is_none() && decides == Decides::Here {
        look(own, state, frame, runtime, by, tick);
    }
}

/// How high above the hull the script's action at `own` wants the place.
fn wished_height(own: Address, frame: usize) -> f32 {
    let at = own.offset(HEIGHT);
    let is_wished = at.load_plain::<u32>() != NOTHING;
    is_wished.then(|| seen(at, frame, skills::number)).flatten().unwrap_or(0.0)
}

/// The place on top of the hull `thing`, for a script that asks once: it wants to have it in the space of that hull
/// (`runtime`), and on no part of it that it names.
fn for_once(
    own: Address,
    frame: usize,
    [runtime, key, by]: [u64; 3],
    thing: Address,
    height: f32,
) -> Option<Spot> {
    let has = |at: usize| own.offset(at).load_plain::<u32>() != NOTHING;
    let space =
        || seen(own.offset(SPACE), frame, |kind, held| (kind == value::TYPE_COMPONENT).then_some(held));
    if has(PART) || !has(SPACE) || space() != Some(runtime) {
        return None;
    }
    let mut wished = Turned([0; 12]);
    TURN.as_c_fn::<TurnFn>()(own.offset(TURNED_BY), &raw mut wished, frame);
    let slot = thing.load_plain::<Address>().offset(component::slot::OWN_BOX.offset());
    let size = slot.load_plain::<Address>().as_c_fn::<BoxFn>().map(|own_box| own_box(thing));
    let size = size.filter(|own| !own.is_null())?;
    let [half, middle] = [size, size.offset(0x10)].map(|own| own.load_plain::<[f32; 3]>());
    let tick = gate::tick();
    let (step, many) = TOPPED.get();
    let many = if step == tick { many + 1 } else { 0 };
    TOPPED.set((tick, many));
    count(&ON_TOP);
    let dice = lockstep::seed(HULLS, tick, key, by, many, 0);
    Some(on_top([half, middle], height, wished.0.map(f32::from_bits), dice))
}

/// The place `height` above the top of a box with the half sizes `half` around `middle`, by `dice` up to a quarter of
/// them off its middle. A thing there looks away from the box, turned by `wished`: three rows of four numbers, as X4 has
/// them and multiplies them with what looks straight up.
pub(super) fn on_top([half, middle]: [[f32; 3]; 2], height: f32, wished: [f32; 12], dice: u64) -> Spot {
    let off = |shift: u32| ((dice >> shift & 0xff) as f32 / 255.0 - 0.5) * 0.5;
    let at = [middle[0] + off(0) * half[0], middle[1] + half[1] + height, middle[2] + off(8) * half[2], 0.0];
    let turn = core::array::from_fn(|i| match i % 4 {
        0 => wished[i],
        1 => wished[i + 1],
        2 => -wished[i - 1],
        _ => 0.0,
    });
    Spot { place: at.map(f32::to_bits), turn: turn.map(f32::to_bits) }
}

/// The script's action at `own` gets `spot`, or, as X4 has it when it finds none, nothing.
fn give(own: Address, frame: usize, spot: Option<Spot>) {
    let assign = ASSIGN.as_c_fn::<AssignFn>();
    for (which, at) in RESULTS.into_iter().enumerate() {
        let to = own.offset(at);
        if to.load_plain::<u32>() == NOTHING {
            continue; // the script does not want to know it
        }
        let mut held = Fresh::new();
        if let Some(spot) = spot {
            if which == 0 {
                let set = value::proposed::function::SET_POSITION.as_c_fn::<SetPlaceFn>();
                set(held.at(), &Place(spot.place));
            } else {
                SET_TURN.as_c_fn::<SetTurnFn>()(held.at(), &Turned(spot.turn));
            }
        }
        assign(to, frame, to.offset(VALUE), held.at());
        release(&mut held);
    }
}

/// What a script's action gives back under the name at `to` holds nothing, as when X4 has nothing to give.
pub(super) fn gives_nothing(to: Address, frame: usize) {
    if to.load_plain::<u32>() != NOTHING {
        let mut held = Fresh::new();
        ASSIGN.as_c_fn::<AssignFn>()(to, frame, to.offset(VALUE), held.at());
    }
}

/// `held` lets go what it holds.
fn release(held: &mut Fresh) {
    if values::is_counted(held.at().load_plain::<u32>()) {
        value::proposed::function::SCRIPT_VALUE_RELEASE.as_c_fn::<ReleaseFn>()(held.at());
    }
}

/// The owner: X4 looks for a place, and it is told, if there is one.
fn look(own: Address, state: usize, frame: usize, runtime: u64, by: u64, tick: u64) {
    let (step, many) = LOOKED.get();
    let many = if step == tick { many } else { 0 };
    let Some(key) = leave::key_told(runtime) else {
        return count(&NAMELESS);
    };
    if many >= MOST || SENT.has(key, by, tick, ON_WAY) {
        return;
    }
    LOOKED.set((tick, many + 1));
    count(&WORKED);
    let Some(spot) = found(own, state, frame) else {
        return count(&EMPTY);
    };
    let is_told = news::send(|out| {
        out.word(CODE);
        out.long(key);
        out.long(by);
        spot.place.iter().chain(&spot.turn).for_each(|&word| out.word(word));
    });
    if is_told {
        SENT.tell(key, by, tick, spot);
    } else {
        count(&UNSENT);
    }
}

/// X4's action, whose words are `own`, writes what it finds into the table `table`, at the keys 0 and 1, and not into the
/// script's variables. What the script does not want to know stays nothing.
pub(super) fn turn_aside(own: &mut [u64; ACTION], table: [u64; 2]) {
    for (which, at) in RESULTS.into_iter().enumerate() {
        let at = at / 8;
        if own[at] as u32 != NOTHING {
            own[at..at + 2].copy_from_slice(&table);
            own[at + 2..at + 4].copy_from_slice(&[value::proposed::TYPE_INTEGER.into(), which as u64]);
        }
    }
}

/// What X4 finds for the action at `own`, for this PC alone: the script's variables and its dice stay as they are.
fn found(own: Address, state: usize, frame: usize) -> Option<Spot> {
    let mut all = Fresh::new();
    value::proposed::function::SET_EMPTY_TABLE.as_c_fn::<SetTableFn>()(all.at());
    let table = all.at().load_plain::<[u64; 2]>();
    if table[0] as u32 != value::proposed::TYPE_TABLE {
        return None;
    }
    let mut copied = Copied(own.load_plain::<[u64; ACTION]>());
    turn_aside(&mut copied.0, table);
    let at = Address::new(core::ptr::from_ref(&copied).expose_provenance());
    answers::for_us(|| original::<ActFn>(Site::Surface)(at, state, frame));
    let spot = read(Address::new(table[1] as usize));
    release(&mut all);
    spot
}

/// What X4 has written into the table at `table`.
fn read(table: Address) -> Option<Spot> {
    let (mut spot, mut is_there) = (Spot::default(), false);
    for (key, held) in shared_tables::places(table) {
        let which = key.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u32>();
        let numbers = held.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<Address>().offset(NUMBERS);
        match (which, held.load_plain::<u32>()) {
            (0, value::proposed::SCRIPT_VALUE_TAG_POSITION) => {
                spot.place = numbers.load_plain::<[u32; 4]>();
                is_there = true;
            }
            (1, TURN_VALUE) => spot.turn = numbers.load_plain::<[u32; 12]>(),
            _ => {}
        }
    }
    is_there.then_some(spot)
}

/// Every PC in the same step: this spot is told.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let (key, by) = (from.long()?, from.long()?);
    let mut spot = Spot::default();
    for word in spot.place.iter_mut().chain(&mut spot.turn) {
        *word = from.word()?;
    }
    add(key, by, spot.sum());
    if leave::here(key).is_none() {
        count(&MISSING);
    }
    KEPT.tell(key, by, gate::tick(), spot);
    Some(&TOLD)
}

/// Its part of the `PERF_UNLIKE` row: the first five are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_hl_asked", &ASKED),
        ("sown_hl_told", &TOLD),
        ("sown_hl_given", &GIVEN),
        ("sown_hl_on_top", &ON_TOP),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex64("sown_hl_sum", SUM.load(Relaxed));
    for (name, value) in [
        ("sown_hl_ready", &READIES),
        ("sown_hl_otherwise", &OTHERWISE),
        ("sown_hl_worked", &WORKED),
        ("sown_hl_empty", &EMPTY),
        ("sown_hl_nameless", &NAMELESS),
        ("sown_hl_unsent", &UNSENT),
        ("sown_hl_missing", &MISSING),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}

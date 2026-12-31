//! THE MARK ON AN ABANDONED SHIP by which a player claims it. X4 lays it in the Move of the ship itself (0x7d6b50, READING), only
//! while the ship is near on this PC, belongs to nobody, may be claimed and has none, and takes it off there (0x7d76f0) when the
//! ship is somebody's. It takes it off as well when a ship that is still nobody's is no longer near (0x7d5795, the ship's answer to
//! a change of attention). No script has a hand in it. In a sector with an owner the ship is far away for the others, so the owner's
//! PC alone laid it. MEASURED (tales63-first, 0563): 108 of 108 marks in sectors every PC works out were on both PCs, and 2 of 2 in
//! an owned one on its owner's alone (11,233 and 11,858). When a friend came near, his PC laid another one: with a number that
//! all PCs share, but on that PC alone.
//!
//! So in a sector with an owner nobody lays one or takes it off in the Move. The owner lets X4 look for the place, for its world
//! has the ship as it is, and tells it (`records::MARK`): the ship, the place on its hull, how the mark is turned. In the record's step
//! every PC, the owner too, has X4 make it there by X4's own function, with numbers all PCs share. To take it off goes the
//! same way. Where every PC works the sector out X4 does both as ever.
//! A mark on a ship that is still nobody's stays when the owner's player goes away: no PC would take it off, so nobody tells it.
//! So it is alike on all PCs, and there again when he comes back. X4 asks there for every ship that is no longer near, once, and
//! hardly one of them has a mark: that is not told either. MEASURED (shipped68, 0568): by step 1,460 46 were told for nothing (all
//! `_had`) and 270 found no room.
//! X4 asks again in each step until it is done. A ship the others do not know yet waits: it is told when they do. A sector may
//! open while a record is under way: X4 has laid the mark on every PC by then, in one step, and the record finds it (`_had`).
//! X4 looks on the threads of a fight, too, one ship behind the other: what it found is only noted there (`Notes`), and told
//! behind the step.
//!
//! In `PERF_FRESH`, THE SAME ON EVERY PC: `sown_ml_laid` and `sown_ml_off`, marks laid and taken off by a record, above 0 where
//! this was needed and stands; `sown_ml_had`, records that found it so already; `sown_ml_sum`, made of all of them.
//! EACH PC'S OWN: `sown_ml_told`; `sown_ml_waits`, looks at a ship the others did not know yet; `sown_ml_beside`, looks at one in
//! a sector that is another PC's. Goals 0: `sown_ml_unsent`, no room for the record or the note, X4 asks again in the next
//! step; `sown_ml_apart`, it was done on one PC and not on another.
//! Not covered: a mark a mission's script lays or takes. X4's scripts do that on every PC.
use core::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release};
use core::sync::atomic::{AtomicU32, AtomicU64};

use x4::data::{component, ship};
use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Set, Site, Stub};
use x4::{Address, Cell, Row, gate, image, mem, registry};

use super::events::count;
use super::flown::{turn_in, turn_of};
use super::records::{self, Numbers};
use super::wishes::{Asks, FROM};
use super::{Decides, built, decides, found, hands, leave, local, values};

/// X4 makes a thing on an object: the universe, where the answer goes, the object, the place in the list it hangs in there and
/// here, the kind of thing, and where on the object it sits (`Place`).
type MakeFn = extern "C" fn(Address, Address, Address, Address, Address, Address, Address) -> Address;
/// X4 makes a mark on an object: the object, where the answer goes, the kind of mark, and where it sits.
type LayFn = extern "C" fn(Address, Address, Address, Address) -> Address;
/// X4 takes all marks of that kind off a ship.
type OffFn = extern "C" fn(Address);
/// X4 lets an object go that an answer holds.
type LetGoFn = extern "C" fn(Address);
/// What X4 knows of the kind of a ship.
type KindFn = extern "C" fn(Address) -> Address;

/// See `MakeFn`.
const MAKE: Function = Function::new(0x5a_d1f0, 0, c"", c"universe.make_on");
/// X4's call for the mark, at the end of its look for a place.
static LAYS: facts::Site = facts::Site::new(0x7d_7657, &[], None, MAKE.rva, SiteKind::Call, 0);
/// Where `OffFn` begins,
const OFF_HEAD: [u8; 7] = [0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x08];
/// and stands: the Move of a ship alone calls it.
static TAKES_OFF: facts::Site = facts::Site::new(0x7d_76f0, &OFF_HEAD, None, 0, SiteKind::Entry, 0);
/// See `LayFn` and `LetGoFn`, with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &core::ffi::CStr); 2] = [
    (0x52_6720, c"452593b1f136c11909edde7abb8d74594122a285300d86be78b9f9dbdb3ff2e5"),
    (0x9_6940, c"f6fc8215ab6a2f2d78a085f01498c066ad88afdae548face34e48ef8c3243520"),
];
/// In what X4 knows of the kind of a ship: the kind of the mark laid on it, null: none.
const ITS_MARK: usize = 0x1420;
/// In a ship: whether it may be claimed,
const CLAIMABLE: usize = 0x6bc;
/// and in a mark what it is there for. 0: to claim what it is on.
const WHAT_FOR: usize = 0x2e4;
/// X4's class of all marks that something is to be had at a place.
const MARKS: i32 = 0x5f;
/// What X4 rolls while it makes one: the letters X4LMARKS.
const WORD: u64 = 0x5834_4c4d_4152_4b53;
/// Ships X4 may lay a mark on or take it off in one step: as many as `Asks` has on their way.
const NOTES: usize = 64;

/// Where a mark sits on its ship: X4's four rows of four.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place(pub(super) [f32; 16]);

/// What a record says besides its ship: what is to be done, the place as two numbers, and the turn.
pub(super) type Says = [u64; 4];
/// It is to be taken off.
pub(super) const OFF: Says = [2, 0, 0, 0];

impl Place {
    /// What the record says of it; None: X4 found no place in the world.
    pub(super) fn says(&self) -> Option<Says> {
        let own = &self.0;
        let row = |at: usize| [own[at], own[at + 1], own[at + 2]];
        let two = |low: f32, high: f32| u64::from(low.to_bits()) | u64::from(high.to_bits()) << 32;
        let is_one = own.iter().all(|number| number.is_finite());
        // A record's number 0 costs nothing, and the place in the middle of the ship is as good as any other.
        is_one.then(|| [1, two(own[0], own[1]), two(own[2], 0.0), turn_in([row(4), row(8), row(12)])])
    }

    /// The place `Place::says` told: the same on every PC, to the last bit.
    pub(super) fn of(says: &Says) -> Self {
        let &[_, first, second, turn] = says;
        let mut own = [0.0; 16];
        let bits = |number: u64| f32::from_bits(number as u32);
        [own[0], own[1], own[2]] = [bits(first), bits(first >> 32), bits(second)];
        for (at, row) in [4, 8, 12].into_iter().zip(turn_of(turn)) {
            own[at..at + 3].copy_from_slice(&row);
        }
        Self(own)
    }
}

/// What X4 wanted to do in the step that runs: the runtime ID of the ship and what the record is to say. X4 looks on several
/// threads; behind the step one takes all of it out.
pub(super) struct Notes<const N: usize>([[AtomicU64; 5]; N]);

impl<const N: usize> Notes<N> {
    /// A free place,
    const FREE: u64 = 0;
    /// and one somebody writes into.
    const TAKEN: u64 = u64::MAX;

    /// None.
    pub(super) const fn new() -> Self {
        Self([const { [const { AtomicU64::new(Self::FREE) }; 5] }; N])
    }

    /// The ship with the runtime ID `runtime`. False: there is no room.
    pub(super) fn add(&self, runtime: u64, says: &Says) -> bool {
        let is_free = |own: &&[AtomicU64; 5]| {
            own[0].compare_exchange(Self::FREE, Self::TAKEN, Acquire, Relaxed).is_ok()
        };
        let Some([ship, words @ ..]) = self.0.iter().find(is_free) else { return false };
        words.iter().zip(says).for_each(|(to, &own)| to.store(own, Relaxed));
        ship.store(runtime, Release);
        true
    }

    /// Each goes to `hear`, and is out.
    pub(super) fn take(&self, mut hear: impl FnMut(u64, Says)) {
        for [ship, words @ ..] in &self.0 {
            let runtime = ship.load(Acquire);
            if runtime == Self::FREE || runtime == Self::TAKEN {
                continue;
            }
            let says = words.each_ref().map(|own| own.load(Relaxed));
            ship.store(Self::FREE, Release);
            hear(runtime, says);
        }
    }

    /// None any longer.
    fn clear(&self) {
        self.0.iter().for_each(|[ship, ..]| ship.store(Self::FREE, Relaxed));
    }
}

/// What X4 wanted in this step.
static NOTED: Notes<NOTES> = Notes::new();
/// What was told.
static ASKS: Asks = Asks::new();
/// Marks laid by a record,
static LAID: AtomicU64 = AtomicU64::new(0);
/// taken off by one,
static TAKEN_OFF: AtomicU64 = AtomicU64::new(0);
/// and records that found it so already;
static HAD: AtomicU64 = AtomicU64::new(0);
/// one number made of all of them: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Looks at a ship the others did not know yet,
static WAITS: AtomicU64 = AtomicU64::new(0);
/// at one in a sector that is another PC's,
static BESIDE: AtomicU64 = AtomicU64::new(0);
/// and at one for which there was no room among the notes.
static NO_ROOM: AtomicU64 = AtomicU64::new(0);

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    ASKS.apart.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    ASKS.forget();
    NOTED.clear();
    [&LAID, &TAKEN_OFF, &HAD, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// What this PC does where X4 would lay a mark or take it off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Turn {
    /// As X4 does.
    Now,
    /// It tells all.
    Tells,
    /// Nothing: the others do not know the ship yet, and X4 asks again,
    Waits,
    /// or the sector's owner tells it.
    Another,
}

/// See `Turn`: whose the sector is, and whether the others know the ship.
pub(super) const fn turn(whose: Decides, is_known: bool) -> Turn {
    match (whose, is_known) {
        (Decides::Everyone, _) => Turn::Now,
        (Decides::Here, true) => Turn::Tells,
        (Decides::Here, false) => Turn::Waits,
        (Decides::Elsewhere, _) => Turn::Another,
    }
}

/// Whether X4's wish to take the marks off a ship is told: it has one (`has`), and it is somebody's or cannot be claimed any
/// more (not `is_free`). Else no PC would do anything in the record's step. Who takes the ship meanwhile finds the mark on every
/// PC, and X4 asks again in the ship's Move as soon as it is near.
pub(super) const fn is_off_told(has: bool, is_free: bool) -> bool {
    has && !is_free
}

/// The runtime ID of the live `ship`.
fn runtime_of(ship: Address) -> u64 {
    ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// X4 would do now what `says` tells, to the live `ship`. True: it does. False: every PC does it in a record's step, when there
/// is something to tell.
fn is_now(ship: Address, says: impl FnOnce() -> Option<Says>) -> bool {
    if !super::requested() || gate::boot_phase() != 3 {
        return true;
    }
    let runtime = runtime_of(ship);
    match turn(decides(local::sector_key(ship.value())), leave::key_told(runtime).is_some()) {
        Turn::Now => return true,
        Turn::Tells => {
            if says().is_some_and(|says| !NOTED.add(runtime, &says)) {
                count(&NO_ROOM);
            }
        }
        Turn::Waits => count(&WAITS),
        Turn::Another => count(&BESIDE),
    }
    false
}

/// X4 has found a place on `ship` and makes the mark there.
extern "C" fn on_lay(
    universe: Address,
    to: Address,
    ship: Address,
    there: Address,
    here: Address,
    kind: Address,
    place: Address,
) -> Address {
    let says = || {
        let own = place.read::<[f32; 16]>().and_then(|own| Place(own).says());
        own.is_none().then(|| count(&NO_ROOM)); // no place in the world: X4 looks again
        own
    };
    if is_now(ship, says) {
        return MAKE.as_c_fn::<MakeFn>()(universe, to, ship, there, here, kind, place);
    }
    to.store_plain::<Address>(Address::NULL); // X4 takes that for: it could not be made
    to
}

/// X4 takes the marks off `ship`: in its Move, when it is somebody's by now, and off every ship that is no longer near.
extern "C" fn on_off(ship: Address) {
    let has = has(ship);
    // Without one X4's own function finds nothing to do.
    if has && is_now(ship, || is_off_told(has, is_free(ship)).then_some(OFF)) {
        take_off(ship);
    }
}

/// X4's own way to take them off.
fn take_off(ship: Address) {
    X4S_OFF.get().into_iter().for_each(|own| own(ship)); // there before our place is
}

/// Behind a step: this PC tells what X4 wanted in it.
pub(super) fn tell_noted() {
    NOTED.take(|runtime, [what, first, second, turn]| {
        if registry::find(runtime).is_some() {
            let own = leave::key_told(runtime).map(|key| [key, what, first, second]);
            ASKS.ask_from(records::MARK, own, turn);
        }
    });
}

/// Every PC, in the record's step.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    ASKS.go(slot, kind, numbers, |numbers| {
        let &[key, what, first, second, ..] = numbers;
        let Some((ship, mark)) = leave::here(key).and_then(|own| Some(own).zip(mark_of(own))) else {
            return false;
        };
        let is_off = what == OFF[0];
        // Whose the ship is every PC knows. When that changed meanwhile, X4 asks for the other one.
        let is_due = is_free(ship) != is_off;
        let had = has(ship);
        if is_due && had == is_off {
            if is_off {
                take_off(ship);
                count(&TAKEN_OFF);
            } else {
                lay(ship, mark, key, &Place::of(&[what, first, second, numbers[FROM]]));
                count(&LAID);
            }
        } else {
            count(&HAD);
        }
        let marks = what | u64::from(is_due) << 8 | u64::from(had) << 9 | u64::from(has(ship)) << 10;
        SUM.store(built::more(SUM.load(Relaxed), key, marks, 0), Relaxed);
        true
    });
}

/// The live `ship` belongs to nobody and may be claimed.
fn is_free(ship: Address) -> bool {
    let owner = hands::owner_of(ship);
    ship.offset(CLAIMABLE).load_plain::<u8>() != 0 && (owner == 0 || owner == values::hash(found::NOBODY))
}

/// The kind of the mark that ships like the live `ship` get. None: they get none, on every PC.
fn mark_of(ship: Address) -> Option<Address> {
    let kind = ship.offset(component::MACRO).load_plain::<Address>();
    let of_ship = ship::proposed::function::MACRO_DATA.as_c_fn::<KindFn>()(kind);
    Some(of_ship.offset(ITS_MARK).load_plain::<Address>()).filter(|own| !own.is_null())
}

/// A mark to claim it by is on the live `ship`, of whatever kind: what X4 asks before it lays one or takes it off (0x490160). One a
/// script laid counts, too; else X4 would ask in every step and no record would find anything to do.
fn has(ship: Address) -> bool {
    built::children(ship).any(|own| {
        let is_mark = own.component().and_then(|own| own.is_class(MARKS)) == Some(true);
        is_mark && own.offset(WHAT_FOR).load_plain::<u32>() == 0
    })
}

/// A `mark` is laid on the live `ship`, which has the key `key`, at `place`, as X4 does it.
fn lay(ship: Address, mark: Address, key: u64, place: &Place) {
    let mut out = [0usize; 1];
    let to = Address::new(out.as_mut_ptr().expose_provenance());
    let at = Address::new(place.0.as_ptr().expose_provenance());
    built::with_word(key, WORD, || {
        called::<LayFn>(0)(ship, to, mark, at);
        0
    });
    let made = to.load_plain::<Address>();
    if !made.is_null() {
        made.offset(WHAT_FOR).store_plain::<u32>(0);
        called::<LetGoFn>(1)(to);
    }
}

/// The function of X4's at that place of `CALLED`.
fn called<F: facts::CFn>(at: usize) -> F {
    image::address(CALLED[at].0).as_c_fn::<F>().expect("claim_marks: X4's own function")
}

/// The place of X4's call,
static CALL: [Site; 1] = [const { Site::new() }; 1];
/// and the way from there to `on_lay`;
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// the place of `TAKES_OFF`,
static ENTRY: Site = Site::new();
/// and the page with the way to `on_off`, and from `BACK` on X4's own function.
static PAGE: Cell<Option<CodePage<4096>>> = Cell::new(None);
/// See `PAGE`.
const BACK: u32 = 64;
/// X4's own function.
static X4S_OFF: Cell<Option<OffFn>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// Both places are ours.
const OURS: u32 = 1;
/// They could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// Our way behind `TAKES_OFF` is written, and X4's place reaches it.
fn aim_entry() -> bool {
    let aim = |page: CodePage<4096>| {
        ENTRY.aim_entry(&TAKES_OFF, c"sector_owner_claim_marks_off", page.address_at(0));
        ENTRY.aimed()
    };
    let Some(page) = PAGE.get().or_else(|| CodePage::near(&TAKES_OFF, aim)) else { return false };
    PAGE.set(Some(page));
    let resume = image::address(TAKES_OFF.rva).offset(OFF_HEAD.len());
    let written =
        page.write(|to| to.jump(0, Code::of(on_off as OffFn)) && to.trampoline(BACK, &OFF_HEAD, resume));
    X4S_OFF.set(page.address_at(BACK).and_then(|own| own.as_c_fn::<OffFn>()));
    written && X4S_OFF.get().is_some() && aim(page)
}

/// Our way behind `LAYS` is written, and X4's call reaches it.
fn aim_call() -> bool {
    CALL[0].aim_call(&LAYS, c"sector_owner_claim_marks", None);
    let code = Code::of(on_lay as MakeFn);
    let way = || Stub::near(&LAYS, code, |code: Code| CALL[0].reaches(code));
    let Some(stub) = STUB.get().or_else(way) else { return false };
    STUB.set(Some(stub));
    CALL[0].aim_call(&LAYS, c"sector_owner_claim_marks", Some(stub.code()));
    true
}

/// Both places are ours, or none.
fn install() -> bool {
    let are_known = CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    });
    if !are_known || ![MAKE.rva, TAKES_OFF.rva, LAYS.rva].into_iter().all(image::mapped) {
        return false;
    }
    if !aim_entry() || !aim_call() || !Set::all_or_none(&CALL).install() {
        return false;
    }
    let is_in = in_peace(|| ENTRY.installed() || ENTRY.install());
    is_in || {
        Set::all_or_none(&CALL).restore();
        false
    }
}

/// `run` while no other thread of X4's goes on.
fn in_peace(run: impl FnOnce() -> bool) -> bool {
    let Some(frozen) = patch::freeze() else { return false };
    let is_done = run();
    frozen.thaw();
    is_done
}

/// At the start of a step, on the frame thread: the places are ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    if STATE.swap(X4S, Relaxed) != OURS {
        return true;
    }
    let is_call_out = Set::all_or_none(&CALL).restore();
    in_peace(|| !ENTRY.installed() || ENTRY.restore()) && is_call_out
}

/// One PC alone lays the marks of a sector with an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_ml_laid", &LAID),
        ("sown_ml_off", &TAKEN_OFF),
        ("sown_ml_had", &HAD),
        ("sown_ml_told", &ASKS.told),
        ("sown_ml_waits", &WAITS),
        ("sown_ml_beside", &BESIDE),
        ("sown_ml_apart", &ASKS.apart),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.u64("sown_ml_unsent", ASKS.unsent.load(Relaxed) + NO_ROOM.load(Relaxed));
    row.hex_u64("sown_ml_sum", SUM.load(Relaxed));
}

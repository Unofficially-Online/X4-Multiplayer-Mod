//! Whether a thing that dies leaves a wreck.
//!
//! X4 asks that of the thing itself in the step it dies (`BY_LOOKS`): it leaves one where a player looks on, and elsewhere
//! only when there is something in it to melt down. By the rule `near` one PC looks on and the others do not: a small ship,
//! a satellite or a laser tower that was shot beside a player lay there as a wreck on that player's PC and was gone on all
//! others. MEASURED (test-near97-goon): such a wreck was shot at again from step 1,443 on. The stories of every PC heard of
//! the attack and of its end; on the other PC they found no victim in it, so that only one PC counted the kill and gave the
//! crew what they learn from it. near97-first and near97-rate have one end more on one PC, too (`sown_lv_died`).
//!
//! So the owner of the sector asks when it tells the death (`word`), and every PC, the owner's too, hears that answer when X4
//! asks (`stays`). What becomes of the wreck then is told as of any other: where it drifts, and when it ends.
//!
//! Not covered: a death that was told for a later time, as of a drone whose ship is gone. Nobody knows yet who will look on
//! by then, so there is a wreck only of what can be melted down, on every PC (`sown_wr_unsaid`).
use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::call::vtable_entry_of_live;
use x4::data::component;
use x4::facts::{self, Function, SiteKind, Slot};
use x4::hook::Code;
use x4::math::fabs;
use x4::patch::{OwnPage, Site};
use x4::{Address, Cell, Row, gate, image, lockstep};

use super::events::count;
use super::{Decides, aboard, decides, leave, local};

/// X4's answer for an object: a player looks on, or there is something in it to melt down; and it has a wreck's looks.
const BY_LOOKS: Function = Function::new(0x6d_2d10, 0, c"", c"object.leaves_wreck");
/// Its place in the table of an object's functions,
const LEAVES: Slot = Slot(966);
/// and that of what there is to melt down in it.
const WORTH: Slot = Slot(982);
/// Less than this is nothing to X4.
const NOTHING: f64 = 1e-7;
/// Where X4 asks, of the thing that dies: `call [rax+0x1e30]`.
static ASKS: facts::Site =
    facts::Site::new(0x51_6d21, &[0xff, 0x90, 0x30, 0x1e, 0x00, 0x00], None, 0, SiteKind::CallThrough, 0);

/// X4's two questions.
type LeavesFn = extern "C" fn(*mut c_void) -> u8;
/// See `WORTH`.
type WorthFn = extern "C" fn(*mut c_void) -> f64;

/// In the reason of a death's record: a wreck stays,
const STAYS: u64 = 1 << 33;
/// or none does.
const GOES: u64 = 1 << 34;
/// Answers kept: more than things die in two steps.
const KEPT: usize = 64;

/// What was told of the last `N` that die: the key, the answer and the step of the record.
pub(super) struct Words<const N: usize> {
    /// See above.
    all: [Cell<(u64, bool, u64)>; N],
    /// How many there were.
    count: AtomicUsize,
}

impl<const N: usize> Words<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new((0, false, 0)) }; N], count: AtomicUsize::new(0) }
    }

    /// Another session begins.
    fn clear(&self) {
        self.all.iter().for_each(|own| own.set((0, false, 0)));
    }

    /// In step `tick` a record ends the one with the key `key`; `stays`: it leaves a wreck.
    pub(super) fn note(&self, key: u64, stays: bool, tick: u64) {
        self.all[self.count.fetch_add(1, Relaxed) % N].set((key, stays, tick));
    }

    /// What was told of the one with the key `key` that dies in step `tick`: X4 does it one step behind the record.
    pub(super) fn of(&self, key: u64, tick: u64) -> Option<bool> {
        let all = self.all.iter().map(Cell::get);
        all.filter(|&(own, _, since)| own == key && key != 0 && (since..=since + 1).contains(&tick))
            .max_by_key(|&(_, _, since)| since)
            .map(|(_, stays, _)| stays)
    }
}

/// Those of this session.
static WORDS: Words<KEPT> = Words::new();
/// Deaths this PC told with an answer.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Things that died with one, the same on every PC,
static DONE: AtomicU64 = AtomicU64::new(0);
/// those of them that left a wreck,
static LEFT: AtomicU64 = AtomicU64::new(0);
/// and a sum of all.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those X4 would have answered otherwise on this PC.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Things that died in a sector with an owner without such an answer.
static UNSAID: AtomicU64 = AtomicU64::new(0);

/// Not tried yet.
const X4S: u32 = 0;
/// The call is ours.
const OURS: u32 = 1;
/// It could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);
/// X4's call.
static SITE: Site = Site::new();
/// The page with the address of our function, kept for good.
static PAGE: Cell<Option<OwnPage<4096>>> = Cell::new(None);

/// X4's own answer of the live `victim`.
fn x4s_answer(victim: Address) -> bool {
    vtable_entry_of_live::<LeavesFn>(victim.as_c().cast(), LEAVES)(victim.as_c().cast()) != 0
}

/// Whether the live `victim` leaves a wreck hangs on who looks on: parts of a station and turrets have an answer of their
/// own, the same on every PC.
fn is_by_looks(victim: Address) -> bool {
    let table = victim.read::<Address>().unwrap_or(Address::NULL);
    !table.is_null()
        && table.offset(LEAVES.offset()).read::<usize>() == Some(image::address(BY_LOOKS.rva).value())
}

/// There is something in the live `victim` to melt down: its macro says so.
fn has_worth(victim: Address) -> bool {
    fabs(vtable_entry_of_live::<WorthFn>(victim.as_c().cast(), WORTH)(victim.as_c().cast())) >= NOTHING
}

/// The owner tells that the live `victim` dies now: what its record's reason says of the wreck, 0: nothing. A wreck that ends
/// leaves none, and X4 does not ask.
pub(super) fn word(victim: Address) -> u64 {
    let state = victim.offset(component::CREATION_MODE).read::<u32>();
    if STATE.load(Relaxed) != OURS || state == Some(WRECK) || !is_by_looks(victim) {
        return 0;
    }
    count(&TOLD);
    if x4s_answer(victim) { STAYS } else { GOES }
}

/// `component::CREATION_MODE` of a wreck.
const WRECK: u32 = 1;

/// What the reason `why` of a death's record says of the wreck; None: nothing.
pub(super) const fn said(why: u64) -> Option<bool> {
    match why & (STAYS | GOES) {
        0 => None,
        word => Some(word == STAYS),
    }
}

/// Every PC, in the step of the record: the one with the key `key` dies, for the reason `why`.
pub(super) fn note(key: u64, why: u64) {
    if let Some(stays) = said(why) {
        WORDS.note(key, stays, gate::tick());
    }
}

/// X4 asks whether the live `victim`, which dies now, leaves a wreck.
extern "C" fn stays(victim: Address) -> u8 {
    let own = x4s_answer(victim);
    if super::requested() && gate::on_frame_thread() && is_by_looks(victim) {
        answer(victim, own).into()
    } else {
        own.into()
    }
}

/// The same for all, where `own` is X4's answer on this PC.
fn answer(victim: Address, own: bool) -> bool {
    let runtime = victim.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
    let Some(key) = leave::key_by_all(runtime) else {
        return own;
    };
    aboard::killed(key, victim); // what hangs on it is next
    if let Some(stays) = WORDS.of(key, gate::tick()) {
        count(&DONE);
        LEFT.fetch_add(stays.into(), Relaxed);
        OTHERWISE.fetch_add((stays != own).into(), Relaxed);
        SUM.store(lockstep::mix(SUM.load(Relaxed) ^ key ^ u64::from(stays)), Relaxed);
        return stays;
    }
    if decides(local::sector_key(victim.value())) == Decides::Everyone {
        return own;
    }
    count(&UNSAID);
    own && has_worth(victim)
}

/// X4's call goes through our word.
fn install() -> bool {
    if !image::mapped(BY_LOOKS.rva) {
        return false;
    }
    SITE.aim_call_through(&ASKS, NAME, None);
    let near = || OwnPage::near(&ASKS, |page| SITE.reaches(page.word::<0>()));
    let Some(page) = PAGE.get().or_else(near) else { return false };
    PAGE.set(Some(page));
    let word = page.word::<0>();
    word.store_code(Code::of(stays as extern "C" fn(Address) -> u8));
    SITE.aim_call_through(&ASKS, NAME, Some(word));
    SITE.reaches(word) && SITE.install()
}

/// The owner of the call.
const NAME: &core::ffi::CStr = c"sector_owner_wrecks";

/// At the start of a step, on the frame thread: the call is ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.swap(X4S, Relaxed) != OURS || SITE.restore()
}

/// Each PC answers for itself, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// Another session begins.
pub(super) fn forget() {
    [&TOLD, &DONE, &LEFT, &SUM, &OTHERWISE, &UNSAID].iter().for_each(|own| own.store(0, Relaxed));
    WORDS.clear();
}

/// The part of the `PERF_NEWER` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wr_told", TOLD.load(Relaxed));
    row.u64("sown_wr_done", DONE.load(Relaxed));
    row.u64("sown_wr_left", LEFT.load(Relaxed));
    row.hex_u64("sown_wr_sum", SUM.load(Relaxed));
    row.u64("sown_wr_otherwise", OTHERWISE.load(Relaxed));
    row.u64("sown_wr_unsaid", UNSAID.load(Relaxed));
}

//! WHAT FALLS OUT OF A THING THAT BREAKS: the pieces of a rock, the wares in a wall of it.
//! X4 has one function for that (`FALLS`). It rolls what is to fall and makes it, each piece with a runtime ID. In a sector with
//! an owner things break on the owner's PC alone, or a little otherwise on each PC, so the pieces must have numbers of that PC's
//! own. They have, where X4 comes there by an event of the thing itself or in the Move of its sector (`local::here`).
//! MEASURED (test-goon-0507): that was not all. In steps 23,600 and 26,680 a rock broke on player 1's PC and on no other, and its
//! three and eight pieces took numbers all PCs share: from then on everything made had another number on the two PCs, and
//! nothing that was compared stayed alike. test-goon-0506a had the same in step 24,095, with eight. In three more steps (27,195,
//! 27,626 and 27,794) a rock broke on both PCs, with shared numbers too, and that was luck. What X4 was at then, the log did not
//! say: it was nothing that belongs to a sector with an owner, else the numbers had been own ones (READING).
//! So here it goes by where the thing itself lies, whatever X4 is at: what falls out of it in a sector with an owner has own
//! numbers on every PC, and X4's random word is as before afterwards (`local::of_thing`). So too inside a mission's script: every PC
//! runs that, but not every PC has the thing, or breaks it then. In a sector everybody works out nothing changes: there the same
//! things must break on every PC. `sown_fa_common` and `sown_fa_sum`, made of those, are the same on every PC, or a rock broke on
//! one alone. What a mission's script lets fall out of a ship has one name on every PC all the same: `let_fall`.
//! `sown_fa_put`, each PC's own: so often the numbers would have been shared. Above 0 this was needed and stands.
//! `sown_fa_aside` must stay 0: something fell on a thread beside the step's, where nothing says whose it is, so by shared numbers.
//! A THING THAT LIES NOWHERE. A rock that was mined ends, its pieces fall in its sector, and it is taken out of there. X4 may end
//! it once more, five minutes later: then it lies in nothing. MEASURED (near10-long): the rock of step 9,324 did so in step 24,885
//! on player 1's PC alone, and eight pieces took shared numbers there; two more did in 25,074 and 28,406 on both PCs, the latter
//! with eight pieces on each. No sector has no owner, so it had been taken for one everybody works out. But what falls out of such a
//! thing can lie nowhere either: X4 lays it into the zone the thing is in, or into none (READING). So nothing falls there, on any
//! PC: no number is taken, and X4's random word stays. `sown_fa_nowhere`, each PC's own, counts them.
//! A ship on a super highway is in no sector either, but it lies in the world: a cluster is above it. What falls out of it falls
//! as ever, by shared numbers, for every PC works such a highway out (`lies`).
//! A test's log names each rock that breaks, and all else out of which something falls by shared numbers (`note`).
//! WHAT A HIT BREAKS OFF A CRYSTAL in such a sector falls on every PC, by a record: `chipped`.
//! Not covered: why the rock broke on one PC alone, or ends once more on one alone: whoever listens hears of that end there only.
//! What X4 tells of the pieces while a mission's script breaks the thing: it is
//! heard as that script's word, as before (`events::raised_by`). And what falls out of a ship's or a station's hold: X4 has other
//! functions for that (`drops`).
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component, sector};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Address, Cell, Row, gate, image, lockstep};

use super::attention::chain;
use super::events::{VALUES, count};
use super::wrote::{self, Things};
use super::{
    Decides, asks, broken_ore, broken_since, chipped, decides, known, laid_out, leave, let_fall, local,
    region_things,
};
use crate::determinism::scripts::md::script_rng::{self, Running};

/// Why something falls: the thing ends.
const ENDS: u32 = 1;
/// X4 rolls what falls out of a thing, and makes it: the thing, what for (1: it ends, 2: it was hit, 5: a script says so), who
/// did it, and whether something falls even where nothing may (`MAY_FALL`).
type FallsFn = extern "C" fn(Address, u32, Address, u8);
/// Where that stands (9.00).
const FALLS: u32 = 0x52_36b0;
/// `mov [rsp+8], rbx`: what it begins with.
const HEAD: [u8; 5] = [0x48, 0x89, 0x5c, 0x24, 0x08];
/// In a thing: whether something may fall out of it.
pub(super) const MAY_FALL: usize = 0x2d0;
/// X4's class of a cluster.
pub(super) const CLUSTER: i32 = class_id::proposed::CLUSTER as i32;
/// Our place in X4.
static FACT: facts::Site = facts::Site::new(FALLS, &HEAD, None, 0, SiteKind::Entry, 0);
/// See `FACT`.
static SITE: Site = Site::new();
/// The page with the way to `falls`, and from `BACK` on X4's own function.
static PAGE: Cell<Option<CodePage<4096>>> = Cell::new(None);
/// See `PAGE`.
const BACK: u32 = 64;
/// X4's own function.
static X4S_OWN: Cell<Option<FallsFn>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// The place is ours.
const OURS: u32 = 1;
/// It could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// Things in a sector with an owner out of which something fell,
static OWN: AtomicU64 = AtomicU64::new(0);
/// and those of them whose pieces would have had shared numbers: each PC's own.
static PUT: AtomicU64 = AtomicU64::new(0);
/// Things in a sector everybody works out: the same on every PC,
static COMMON: AtomicU64 = AtomicU64::new(0);
/// and one number of which, when and why.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Things that lie nowhere: nothing falls out of them. Each PC's own.
static NOWHERE: AtomicU64 = AtomicU64::new(0);
/// Things out of which something may fall on a thread beside the step's: X4's own way, with shared numbers.
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// What a test's log says of a step.
static NOTES: Things<16> = Things::new();
/// Which step that is.
static STEP: AtomicU64 = AtomicU64::new(0);

/// Whose numbers the pieces have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum How {
    /// Everybody works the sector out.
    Common = 0,
    /// This PC's own, as X4 came there.
    Own = 1,
    /// This PC's own by what stands here.
    Put = 2,
    /// Nothing falls.
    Nothing = 3,
    /// Something would, but the thing is not in the world any more (`lies`): X4 is not asked.
    Nowhere = 4,
}

/// See `How`: whether something falls, whether the thing `lies` in the world, whether its sector `has_owner`, and whether what
/// X4 is at `is_own` work.
pub(super) const fn how(falls: bool, lies: bool, has_owner: bool, is_own: bool) -> How {
    match (falls, lies, has_owner, is_own) {
        (false, ..) => How::Nothing,
        (_, false, ..) => How::Nowhere,
        (.., false, _) => How::Common,
        (.., true) => How::Own,
        (.., false) => How::Put,
    }
}

/// Whether a thing lies in the world: on its `way` up, the thing and all it is in, there is a sector, or a cluster alone, as above
/// a super highway. `is` says whether one is of X4's class.
pub(super) fn lies(mut way: impl Iterator<Item = Address>, is: impl Fn(Address, i32) -> bool) -> bool {
    way.any(|own| [sector::CLASS_ID, CLUSTER].into_iter().any(|class| is(own, class)))
}

/// Another session begins.
pub(super) fn forget() {
    [&OWN, &PUT, &COMMON, &SUM, &NOWHERE, &ASIDE].into_iter().for_each(|own| own.store(0, Relaxed));
    let mut nowhere = [0u8; 2048];
    NOTES.take(&mut Row::begin(&mut nowhere));
}

/// Something may fall out of the thing at `victim`, for `why`, by `whom`.
extern "C" fn falls(victim: Address, why: u32, whom: Address, forced: u8) {
    let Some(x4s) = X4S_OWN.get() else { return }; // never: it is there before our place is
    let run = || x4s(victim, why, whom, forced);
    if victim.is_null() || !super::requested() || gate::boot_phase() != 3 {
        return run();
    }
    let may = victim.offset(MAY_FALL).load_plain::<u8>();
    if !gate::on_frame_thread() {
        ASIDE.fetch_add(u64::from(forced != 0 || may != 0), Relaxed);
        return run();
    }
    let sector = local::sector_key(victim.value());
    let who = decides(sector);
    // Without a key: a super highway, one of the few sectors X4 makes at every load, or nowhere.
    let lies = sector != 0 || lies(chain(victim), laid_out::is);
    let how = how(forced != 0 || may != 0, lies, who != Decides::Everyone, local::is_own_now());
    if asks::wanted() {
        note(victim, sector, [why, forced.into(), may.into(), how as u32, who as u32]);
    }
    if why == chipped::HIT && matches!(how, How::Own | How::Put) && chipped::hit(victim, who) {
        return;
    }
    match how {
        How::Nothing => run(),
        How::Nowhere => count(&NOWHERE),
        How::Common => {
            count(&COMMON);
            let sum = lockstep::seed(SUM.load(Relaxed), gate::tick(), name_of(victim), why.into(), sector, 0);
            SUM.store(sum, Relaxed);
            if why == ENDS {
                broken_since::notes(victim);
            }
            broken_ore::breaks(victim, why, false, run);
        }
        How::Own => {
            count(&OWN);
            broken_ore::breaks(victim, why, true, run);
        }
        How::Put => {
            count(&OWN);
            count(&PUT);
            let run = || broken_ore::breaks(victim, why, true, run);
            let_fall::out_of(victim, why, || local::of_thing(victim.value(), run));
        }
    }
}

/// X4's own function, for a thing out of which something is to fall by a record: see `FallsFn`.
pub(super) fn x4s(victim: Address, why: u32, whom: Address, forced: u8) {
    if let Some(x4s) = X4S_OWN.get() {
        x4s(victim, why, whom, forced);
    }
}

/// The key of the live `thing`, the same on every PC; 0: it has none.
fn name_of(thing: Address) -> u64 {
    leave::key_by_all(thing.offset(component::RUNTIME_ID.offset).load_plain::<u64>()).unwrap_or(0)
}

/// `all`, a digit each in hex, the first one in front.
pub(super) fn digits<const N: usize>(all: [u32; N]) -> u64 {
    all.into_iter().fold(0, |before, own| before << 4 | u64::from(own.min(15)))
}

/// A test's log names the live `thing` in the sector `sector`: key (its runtime ID with a high bit when it has none), sector,
/// class, and a digit for each of these: what for, forced, whether something may fall, `How`, who works the sector out, the source
/// of the event X4 delivers (0: none, 1: the thing, 2: another one), what runs (0: no script, 1: a mission's, 2: a ship's), and
/// whether X4 knows the region it is out of (`region_things::has_source`).
fn note(thing: Address, sector: u64, says: [u32; 5]) {
    let [why, forced, may, how, who] = says;
    let is_rare = [How::Put, How::Nowhere].iter().any(|&own| how == own as u32)
        || how == How::Common as u32 && super::may_decide();
    if !is_rare && !region_things::is_rock(thing) {
        return;
    }
    let source = match local::source() {
        0 => 0,
        own if own == thing.value() => 1,
        _ => 2,
    };
    let runs = match script_rng::running() {
        None => 0,
        Some(Running::Mission(_)) => 1,
        Some(Running::Ship(_)) => 2,
    };
    let runtime = thing.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let key = Some(name_of(thing)).filter(|&key| key != 0).unwrap_or(1 << 63 | runtime);
    let marks = digits([why, forced, may, how, who, source, runs, region_things::has_source(thing).into()]);
    let mut said = [0; VALUES];
    said.iter_mut().zip([key, sector, known::class_of(thing), marks]).for_each(|(to, own)| *to = own);
    NOTES.add(said);
    STEP.store(gate::tick(), Relaxed);
}

/// Our way there is written, and X4's place reaches it.
fn aim() -> bool {
    let aim_entry = |page: CodePage<4096>| {
        SITE.aim_entry(&FACT, c"sector_owner_fallen", page.address_at(0));
        SITE.aimed()
    };
    let Some(page) = PAGE.get().or_else(|| CodePage::near(&FACT, aim_entry)) else { return false };
    PAGE.set(Some(page));
    let resume = image::address(FACT.rva).offset(HEAD.len());
    let written =
        page.write(|to| to.jump(0, Code::of(falls as FallsFn)) && to.trampoline(BACK, &HEAD, resume));
    X4S_OWN.set(page.address_at(BACK).and_then(|own| own.as_c_fn::<FallsFn>()));
    written && X4S_OWN.get().is_some() && aim_entry(page)
}

/// The place is ours.
fn install() -> bool {
    if !image::mapped(FALLS) || !aim() {
        return false;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let is_in = SITE.installed() || SITE.install();
    frozen.thaw();
    is_in
}

/// At the start of a step, on the frame thread: the place is ours when some sector has an owner. What the log says of the step
/// before goes there.
pub(crate) fn step_begin() {
    if !super::requested() {
        return;
    }
    if STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
    if asks::wanted() {
        wrote::write(|row| {
            row.append_text("SECTOR_OWNER_FALLS ").u64("tick", STEP.load(Relaxed));
            NOTES.take(row)
        });
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    if STATE.swap(X4S, Relaxed) != OURS {
        return true;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let is_out = !SITE.installed() || SITE.restore();
    frozen.thaw();
    is_out
}

/// Pieces may take shared numbers on this PC alone, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// The part of the `PERF_NEWER` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_fa_own", OWN.load(Relaxed));
    row.u64("sown_fa_put", PUT.load(Relaxed));
    row.u64("sown_fa_common", COMMON.load(Relaxed));
    row.hex_u64("sown_fa_sum", SUM.load(Relaxed));
    row.u64("sown_fa_aside", ASIDE.load(Relaxed));
}

/// The part of the `PERF_NEAR` row.
pub(super) fn near_fields(row: &mut Row<'_>) {
    row.u64("sown_fa_nowhere", NOWHERE.load(Relaxed));
}

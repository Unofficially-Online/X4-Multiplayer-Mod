//! The small traffic around stations: X4 moves its pictures in a pass of its own, on a thread of its own, and where one comes
//! near a player its zone makes a real ship of it in the next step (`craft`). The pass goes through the zones a player is near
//! one after the other, and all of them throw from ONE random word, which the gate lays once a step
//! (determinism/physics/mass_traffic).
//! While all PCs have the same traffic that is the same everywhere. In a game whose sectors have owners each PC has traffic
//! the others do not have: that of its own player's sector. What a zone there throws moves the word for every zone behind it
//! in the pass, and there are zones of sectors all PCs work out among them. MEASURED (hl10-near): in step 5,236 both PCs
//! switched the traffic of a zone on that lies in nobody's sector, with the same 315 lanes; in the next one PC made two ships
//! of it and the other none, which took twenty numbers all PCs share, and the worlds were apart. That a zone had thrown before
//! it in that pass is INFERENCE: no row counted the throws of one zone.
//! So in such a game each zone throws from a word of its own in each step, made of the step's and its name (`begins`): what it
//! throws hangs on no other zone, and not on how many there are.
//! `sown_pi_zones`: how often a zone got its word, `sown_pi_drew`: how often it had thrown; both are each PC's own.
//! `sown_pi_all` and `sown_pi_sum`: how often a zone had in a sector every PC works out, and what it had thrown there, added
//! up. These two are the same on every PC, or the pictures there are not.
//! WHICH SHIP A PICTURE SHOWS, and so which one is made of it, X4 throws from another word: every job keeps one of its own,
//! which goes on with each picture that job gets. Where a sector has an owner only that PC has its pictures, so there the
//! word goes on alone, for good. MEASURED (near15-shot): the words of the small traffic's jobs parted behind step 1,460; in
//! 2,020 both PCs made one small ship at the same place in a zone they had just opened, one a pv_03, the other a pv_04, and
//! the worlds were apart. So in such a game each model comes from a word made of the thread's own (`drawn`), the zone's in
//! the pass, and the job's stays as it is. X4 throws from the thread's before each one, to pick the job: no two are the same.
//! `sown_pi_models`: how many came that way, each PC's own. That the jobs' words stay the same shows in `sown_aj_sum`. Who
//! flies the ship and what it carries came from the job's word, too: see `fitted`.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, image, lockstep, tls};

use super::events::count;
use super::{Decides, decides, leave, local, traffic};
use crate::presentation::render::render_rng;

/// What makes a zone's word another one than the step's: the letters X4PICTUR.
const DOMAIN: u64 = 0x5834_5049_4354_5552;
/// What makes the word of a model another one than the thread's: the letters X4MODELS.
const MODELS_DOMAIN: u64 = 0x5834_4d4f_4445_4c53;

/// The job's list of ships, where X4 puts the name of the model, two it does not look at, and between them the address of
/// the word it throws from. The name.
pub(super) type ModelFn = extern "C" fn(Address, Address, u64, Address, u64) -> Address;
/// X4 throws the model of a ship that a job has.
pub(super) const MODEL: u32 = 0xc8_4110;

/// How often a zone got a word of its own,
static ZONES: AtomicU64 = AtomicU64::new(0);
/// it had thrown from it,
static DREW: AtomicU64 = AtomicU64::new(0);
/// it had in a sector every PC works out,
static ALL: AtomicU64 = AtomicU64::new(0);
/// and what came of that.
static SUM: AtomicU64 = AtomicU64::new(0);
/// How many models came from a word of ours.
static MODELS: AtomicU64 = AtomicU64::new(0);

/// X4's pass over the zones.
static PASS: Pass = Pass::new();

/// One pass over the zones. X4's thread of it and the frame's have it in turn, never both.
pub(super) struct Pass {
    /// The word of its step; 0: the zones have none of their own.
    step: AtomicU64,
    /// What the zone X4 is at began with; 0: it is at none.
    began: AtomicU64,
    /// Every PC works out the sector of that zone.
    is_all: AtomicBool,
    /// Throws of the zones before it; `u64::MAX`: not known.
    thrown: AtomicU64,
}

impl Pass {
    /// No step has come yet.
    pub(super) const fn new() -> Self {
        Self {
            step: AtomicU64::new(0),
            began: AtomicU64::new(0),
            is_all: AtomicBool::new(false),
            thrown: AtomicU64::new(0),
        }
    }

    /// X4 comes to the zone named `key`, and its random word is at `word`.
    pub(super) fn begins(&self, word: Address, key: u64, is_all: bool) {
        let step = self.step.load(Relaxed);
        if step == 0 || word.is_null() {
            return;
        }
        self.ends(word.load_plain::<u64>());
        let own = lockstep::seed(DOMAIN, step, key, 0, 0, 0);
        word.store_plain::<u64>(own);
        self.began.store(own, Relaxed);
        self.is_all.store(is_all, Relaxed);
        count(&ZONES);
    }

    /// The zone X4 was at, if any, has left the word `word`.
    fn ends(&self, word: u64) {
        let began = self.began.swap(0, Relaxed);
        if began == 0 || began == word {
            return;
        }
        let thrown = render_rng::distance(began, word);
        self.thrown.store(self.thrown.load(Relaxed).saturating_add(thrown), Relaxed);
        count(&DREW);
        if self.is_all.load(Relaxed) {
            count(&ALL);
            SUM.fetch_add(lockstep::mix(began.rotate_left(32) ^ word), Relaxed);
        }
    }

    /// The pass is over and left the word `word`; the next one is that of the step whose word is `step`. How often its zones
    /// have thrown; `u64::MAX`: that is not known, or none had a word of its own.
    pub(super) fn next(&self, step: u64, word: u64) -> u64 {
        let had_own = self.began.load(Relaxed) != 0;
        self.ends(word);
        self.step.store(step, Relaxed);
        let thrown = self.thrown.swap(0, Relaxed);
        if had_own { thrown } else { u64::MAX }
    }
}

/// X4's own thread of the pass comes to the live `zone`, which a player is near. One without a name goes by its place, as for a
/// station's radar (`zone_place`): its ID may be from each PC's own list. What X4 switches on there next: `traffic::round`.
pub(crate) fn begins(zone: Address) {
    let step = PASS.step.load(Relaxed);
    if step == 0 || zone.is_null() {
        return;
    }
    let runtime = zone.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let name = leave::key_by_all(runtime).or_else(|| super::zone_place(runtime)).unwrap_or(0);
    let is_all = decides(local::sector_key(zone.value())) == Decides::Everyone;
    PASS.begins(tls::random_word_address(), name, is_all);
    traffic::round(zone, is_all.then(|| lockstep::mix(step ^ name)));
}

/// The frame's thread, while no pass runs. See `Pass::next`; `step` is 0 where the gate lays no word.
pub(crate) fn next(step: u64, word: u64) -> u64 {
    PASS.next(if super::requested() { step } else { 0 }, word)
}

/// X4 throws a model (`throw`, with the address of the word it throws from) for a job whose own word is at `kept`. `word` is
/// the thread's; 0: sectors have no owners.
pub(super) fn drawn<T>(word: u64, kept: Address, throw: impl FnOnce(Address) -> T) -> T {
    if word != 0 && !kept.is_null() {
        count(&MODELS);
    }
    from_own([MODELS_DOMAIN, 0], word, kept, throw)
}

/// X4 throws (`throw`, with the address of the word it throws from) for a job whose own word is at `kept`: from one made of
/// the thread's `word` and of `what` is thrown. The job's stays as it is. `word` 0: sectors have no owners, and X4 has its way.
pub(super) fn from_own<T>(what: [u64; 2], word: u64, kept: Address, throw: impl FnOnce(Address) -> T) -> T {
    if word == 0 || kept.is_null() {
        return throw(kept);
    }
    let own = Cell::new(lockstep::seed(what[0], word, what[1], 0, 0, 0));
    throw(Address::new(own.as_ptr() as usize))
}

/// The thread's random word in a session whose sectors have owners; 0 in any other.
pub(super) fn threads_word() -> u64 {
    let word = tls::random_word_address();
    if super::requested() && !word.is_null() { word.load_plain::<u64>() } else { 0 }
}

/// X4 picks the ship of a picture, on its thread of the pass or on the frame's, or one for a highway beside a player.
pub(super) extern "C" fn on_model(from: Address, to: Address, a: u64, kept: Address, b: u64) -> Address {
    let x4s = image::address(MODEL).as_c_fn::<ModelFn>().expect("pictures: X4's models");
    drawn(threads_word(), kept, |at| x4s(from, to, a, at, b))
}

/// Another session begins.
pub(super) fn forget() {
    [&PASS.step, &PASS.began, &PASS.thrown, &ALL, &SUM].iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_NEAR` row: `PERF_NEWER` is full.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_pi_zones", ZONES.load(Relaxed));
    row.u64("sown_pi_drew", DREW.load(Relaxed));
    row.u64("sown_pi_all", ALL.load(Relaxed));
    row.hex_u64("sown_pi_sum", SUM.load(Relaxed));
}

/// The part of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_pi_models", MODELS.load(Relaxed));
}

/// What C calls (determinism/attention/traffic_rows, determinism/physics/mass_traffic).
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown pictures_begins(zone: Address) = super::begins(zone) }
    x4::c_api_function! { [] x4sown pictures_next(step: u64, word: u64) -> u64 = super::next(step, word) }
}

//! A mission script does not only wait for events, it also looks for itself: every second it asks where a ship is, or
//! how much hull it has left. In a sector one PC works out for all, what it would see there is the same on every PC in
//! the step of a carry only. So when X4 checks the conditions of a script and one of them looks into such a sector, the
//! script is put off, on every PC: the look finds nothing (X4's own answer for an object that is gone), X4 takes the
//! check for neither true nor false, and after the sector's next carry the conditions are checked again, with the same
//! event. When they look into a second sector then, they wait for that one's carry, a few times at most.
//! With `X4MP_SECTOR_FLOW` what everybody was told is answered at once (`flow`): only other questions wait. Who answers a
//! player's talk never does (`clicks`). What never changes, or by a record alone, is answered at once, too (`alike`).
//! How much hull and shield a thing has left was told, too, and is no look at the thing at all (`hurt`, `give`).
//! With `truths` the sector's owner says how such a condition stands, and the check is made again long before the turn.
//! What a script does after its conditions held can not be put off: its looks and searches there are counted, by script.
//! Conditions that count objects read no property and never wait: they see what was told (`tallies`).
//! The script of a course on a player's map never waits, either, for not every PC runs it (`is_of_a_course`).
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::property_path::proposed as property_path;
use x4::data::{cue, cue_plan, md_scheduler, script, script_event_handler, thread_state, value};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, Answer, CodePage, Entry, Site, StubBytes, UnwindOp};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, require, tls};

use super::asks::{self, NAME};
use super::events::{self, FIRST, Kinds, VALUES, count};
use super::field_finds::{self, Finds};
use super::truths::{Nodes, Truths};
use super::values::{self, VALUE};
use super::{
    Decides, afoot, aimed, alike, answers, asked, attention, bails, boarding_pods, budgets, clicks, decides,
    deeds, dug, flow, flown, hangs, hulls, hurt, jams, leave, local, might, near_words, news, persons,
    picked, purse, quiet_looks, struck, supplied, takers, told, top_speeds, truths, turns, zones,
};
use crate::determinism::scripts::md::script_rng::{self, Running};
use crate::determinism::scripts::md::script_rng_md;
use crate::players::slots::pilot_death::in_name::Name;

/// Scripts put off at most: the busy save has about 5,000 in 600 steps when every far sector has an owner.
pub(super) const MOST: usize = 1 << 14;
/// The first type of a value that is counted by those who hold it: it starts with how many do.
const COUNTED: u32 = value::proposed::TYPE_TEXT;
/// The file of X4's mission scripts for the course on a player's map (`is_of_a_course`).
const COURSE: &[u8] = b"Guidance";
/// A property asked for by name, not by number: its kind in the row.
const BY_NAME: u32 = 0x1_0000;
/// How often one check is put off at most: once for each sector it looks into, and few look into two.
const TRIES_MAX: u32 = 3;
/// What X4 does when the conditions of a script do not hold (`cue_plan`): from this word on it checks them again.
const CHECKED_AGAIN: u32 = 2;
/// With `truths` a place that never stands still for a turn has checks put off, too: every so many steps those go whose script
/// is gone or no longer waits, and those that wait in vain.
const TIDY_EVERY: u64 = 512;
/// Scripts named at most, and shown in the row.
const NAMES: usize = 64;
/// See `NAMES`.
const NAMES_SHOWN: usize = 12;

/// X4's `MDScheduler::Unschedule(scheduler, cue, all)`.
type UnscheduleFn = extern "C" fn(Address, Address, u8);
/// X4's release of a value.
type ReleaseFn = extern "C" fn(Address);

/// Which of the sectors that have an owner are the same on every PC now: the last part of a carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Same {
    /// None: between two carries, also while an owner's record is done (`records`).
    None,
    /// All whose carry is one stop.
    Stop,
    /// The one with this key, whose turn ends.
    One(u64),
}

impl Same {
    /// The sector `key` is.
    pub(super) fn has(self, key: u64) -> bool {
        match self {
            Self::None => false,
            Self::Stop => !turns::has_turn(key),
            Self::One(own) => own == key,
        }
    }
}

/// See `Same`.
static SAME: Cell<Same> = Cell::new(Same::None);
/// The script whose conditions X4 checks now, on the frame thread; 0: none.
static CHECKED: AtomicUsize = AtomicUsize::new(0);
/// In whose name it hears the event it is checked for.
static CALLED: Cell<Name> = Cell::new(Name::of(0));
/// The first sector one of them looked into that another moment is right for; 0: none.
static TOUCHED: AtomicU64 = AtomicU64::new(0);
/// How often the check that is made now has been put off.
static TRIES: AtomicU32 = AtomicU32::new(0);
/// The scripts put off, in the order X4 checked them, on every PC the same.
static LATER: [Cell<Later>; MOST] = [const { Cell::new(Later::NONE) }; MOST];
/// How many.
static USED: AtomicUsize = AtomicUsize::new(0);
/// Those of them that looked on their own clock.
static KNOWN: Known = Known::new();
/// Those that are checked now.
static NOW: [Cell<Later>; MOST] = [const { Cell::new(Later::NONE) }; MOST];
/// The one of them that comes next.
static MADE_AGAIN: Cell<Option<Later>> = Cell::new(None);
/// The number of the check that is made now, when it has been put off before.
static NUMBER: Cell<Option<u32>> = Cell::new(None);
/// The script whose check, put off before, is made now, and the step it was put off in first; 0: it has been put off again.
static SINCE: Cell<(u64, u32)> = Cell::new((0, 0));
/// That script went on by this check, or is over.
static WENT_ON: AtomicBool = AtomicBool::new(false);
/// Owners told of conditions in the last step (`truths`): by most rules they do only while a save is due.
static WERE_TOLD: AtomicBool = AtomicBool::new(false);

/// Checks put off that came on a script's own clock.
static LOOKED: AtomicU64 = AtomicU64::new(0);
/// The same script again before the carry: it is put off once.
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// Checks put off that an event asked for.
static HEARD: AtomicU64 = AtomicU64::new(0);
/// Checks made at a carry.
static DONE: AtomicU64 = AtomicU64::new(0);
/// The script was gone or no longer waited.
static GONE: AtomicU64 = AtomicU64::new(0);
/// No room: the script looks again by itself, or misses its event, on every PC the same.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Checks that looked into too many sectors and saw nothing in the last, on every PC the same.
static APART: AtomicU64 = AtomicU64::new(0);
/// Checks for an event that waited in vain, on every PC the same,
static IN_VAIN: AtomicU64 = AtomicU64::new(0);
/// and whose the last one was.
static IN_VAIN_WHO: Cell<[u8; NAME]> = Cell::new([0; NAME]);
/// Looks of a course's conditions, answered at once from what this PC has. Each PC's own.
static COURSES: AtomicU64 = AtomicU64::new(0);
/// Looks of a script at work, which saw what this PC has.
static READS: AtomicU64 = AtomicU64::new(0);
/// Searches of a script at work that found something there.
static SEARCHES: AtomicU64 = AtomicU64::new(0);
/// Objects a search left out because only this PC has them.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Made of every script put off, in order: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Properties asked for in conditions.
static PROPERTIES: Kinds = Kinds::new();
/// Properties asked for by a script at work.
static READ_PROPERTIES: Kinds = Kinds::new();
/// The scripts at work that looked or searched there, on the frame thread.
static WHO: [Who; NAMES] = [const { Who::new() }; NAMES];

/// A script put off.
#[derive(Clone, Copy)]
pub(super) struct Later {
    /// Its runtime ID.
    pub(super) script: u64,
    /// The keyword of the event it was to hear; 0: it looked on its own clock.
    pub(super) keyword: u32,
    /// In whose name it was to hear it.
    pub(super) name: Name,
    /// The event's values as X4 had them, each held.
    pub(super) values: [[u64; 2]; VALUES],
    /// What was said of it beside them, of a player's hit (`aimed`).
    pub(super) meant: aimed::Meant,
    /// The sector whose carry it waits for.
    pub(super) sector: u64,
    /// How often it has been put off before.
    pub(super) tries: u32,
    /// The step it was put off in first (`delays`).
    pub(super) since: u32,
    /// Its number (`truths`), which it keeps when it is put off once more,
    pub(super) number: Option<u32>,
    /// what is known of its conditions,
    pub(super) nodes: Nodes,
    /// and that this may make a difference now.
    pub(super) is_due: bool,
    /// It was put off before `tidy` went through them last.
    pub(super) is_old: bool,
}

/// Which scripts are put off, by their runtime ID: a table with a place for each that is free most of the time.
pub(super) struct Known {
    /// A script, and the round it was put in; one of a round before is none.
    places: [Cell<(u64, u64)>; MOST * 2],
    /// Where each stands among those put off.
    at: [Cell<u32>; MOST * 2],
    /// The rounds that are over.
    over: Cell<u64>,
}

impl Known {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            places: [const { Cell::new((0, 0)) }; MOST * 2],
            at: [const { Cell::new(0) }; MOST * 2],
            over: Cell::new(0),
        }
    }

    /// The round.
    fn round(&self) -> u64 {
        self.over.get() + 1
    }

    /// The place `script` has, or the free one it would get.
    fn place(&self, script: u64) -> Option<usize> {
        let (first, round) = (lockstep::mix(script) as usize, self.round());
        (0..self.places.len()).map(|i| (first + i) % self.places.len()).find(|&place| {
            let own = self.places[place].get();
            own.1 != round || own.0 == script
        })
    }

    /// `script` is one of them: where it stands.
    pub(super) fn at(&self, script: u64) -> Option<usize> {
        let place = self.place(script).filter(|&own| self.places[own].get() == (script, self.round()))?;
        Some(self.at[place].get() as usize)
    }

    /// `script` is one from now on, and stands there.
    pub(super) fn add(&self, script: u64, at: usize) {
        if let Some(place) = self.place(script) {
            self.places[place].set((script, self.round()));
            self.at[place].set(at as u32);
        }
    }

    /// None is any longer.
    pub(super) fn clear(&self) {
        self.over.set(self.round());
    }
}

/// The type of a value as X4 lays it out.
fn kind_of(own: &[u64; 2]) -> u32 {
    own[0] as u32
}

impl Later {
    /// None.
    const NONE: Self = Self {
        script: 0,
        keyword: 0,
        name: Name::of(0),
        values: [[0; 2]; VALUES],
        meant: aimed::Meant::NONE,
        sector: 0,
        tries: 0,
        since: 0,
        number: None,
        nodes: Nodes::NONE,
        is_due: false,
        is_old: false,
    };

    /// What `script` was checked for.
    pub(super) fn of(script: Address) -> Self {
        let mut own = Self {
            script: script.offset(cue::ID).load_plain::<u64>(),
            keyword: script.offset(script_event_handler::EVENT_ID).load_plain::<u32>(),
            ..Self::NONE
        };
        if own.keyword != 0 {
            for (i, to) in own.values.iter_mut().enumerate() {
                *to = script.offset(FIRST + i * VALUE).load_plain::<[u64; 2]>();
            }
        }
        if own.keyword == aimed::HIT {
            own.meant = aimed::told_now();
        }
        own
    }

    /// The values that are counted.
    fn counted(&self) -> impl Iterator<Item = &[u64; 2]> {
        self.values.iter().filter(|own| kind_of(own) >= COUNTED && own[1] != 0)
    }

    /// The portable keys of the objects among the event's values; 0: only this PC has it.
    pub(super) fn objects(&self) -> impl Iterator<Item = u64> {
        let objects = self.values.iter().filter(|own| kind_of(own) == value::TYPE_COMPONENT && own[1] != 0);
        objects.map(|own| leave::key_by_all(own[1]).unwrap_or(0))
    }

    /// Hold the values: X4 lets its own go.
    pub(super) fn hold(&self) {
        for own in self.counted() {
            let holders = Address::new(own[1] as usize);
            holders.store_plain::<u32>(holders.load_plain::<u32>() + 1);
        }
    }

    /// The same, and nobody has told or tells how its conditions stand: it waits for its sector's turn. Owners tell of them no
    /// longer, and what they told would be old when they begin again; its number would then be a stranger's.
    pub(super) fn untold(self) -> Self {
        Self { number: None, nodes: Nodes::NONE, is_due: false, ..self }
    }

    /// The script is gone, or no longer waits.
    fn is_over(&self) -> bool {
        !events::mission_script(self.script).is_some_and(events::waits)
    }

    /// It is for an event, and has waited for long for the turn of a sector that has none, for `is_played` says yes to it. An
    /// owner's word comes much sooner. But nobody tells of a condition that sets a value from a thing there (in the ordinary
    /// game two of X4's scripts have one: a hint about cover, and what pays a player what a station of theirs has over, which
    /// `budgets` answers), nor of more conditions than `truths` has room for. A script waits once by its own clock, but for an
    /// event each time it happens, until there is no room for any other script's.
    pub(super) fn is_in_vain(&self, is_played: impl FnOnce(u64) -> bool) -> bool {
        self.is_old && self.keyword != 0 && is_played(self.sector)
    }

    /// Nobody checks it any longer: let its values go.
    fn let_go(&self) {
        let release = value::proposed::function::SCRIPT_VALUE_RELEASE.as_c_fn::<ReleaseFn>();
        for own in self.counted() {
            release(Address::new(own.as_ptr() as usize));
        }
    }

    /// Check the script now, which has been put off so often, with what is known of its conditions; what came of it.
    fn check_again(&self, tries: u32) -> &'static AtomicU64 {
        TRIES.store(tries, Relaxed);
        MADE_AGAIN.set(Some(*self));
        SINCE.set((self.script, self.since));
        WENT_ON.store(false, Relaxed);
        self.check()
    }

    /// The same. When the script goes on by it, or is over, this is the answer to what it asked, and how long it took is counted.
    fn answer(&self, tries: u32) -> &'static AtomicU64 {
        let what = self.check_again(tries);
        if core::ptr::eq(what, &DONE) && WENT_ON.load(Relaxed) {
            let name = || events::mission_script(self.script).map_or([0; NAME], name_of);
            super::delays::LOOKS.end(self.since, name);
        }
        what
    }

    /// Check the script now; what came of it. Its conditions are watched as in a check X4 makes itself, whether it hears an event
    /// (`events::hand`) or looks on its own clock. THE FAULT, found in near19-save, 10,300: on its own clock they were not. They
    /// passed for a script at work, so each PC took its own copy of what lies in an owned sector and nobody the owner's word that
    /// had just come; the PC whose copy said no went on a look later, by the word. MEASURED: a script without any action, that of
    /// a person who is ready for something else, had 2,561 looks at work there. `sown_yn_on_word` counts those that go on by it.
    fn check(&self) -> &'static AtomicU64 {
        let Some(script) = events::mission_script(self.script).filter(|&own| events::waits(own)) else {
            self.let_go();
            return &GONE;
        };
        if self.keyword == 0 {
            let scheduler = image::load_global(&md_scheduler::global::INSTANCE);
            md_scheduler::proposed::function::UNSCHEDULE.as_c_fn::<UnscheduleFn>()(scheduler, script, 0);
            watch(script.value(), || script_rng_md::check(script));
        } else {
            events::clear(script);
            for (i, own) in self.values.iter().enumerate() {
                script.offset(FIRST + i * VALUE).store_plain::<[u64; 2]>(*own);
            }
            script.offset(script_event_handler::EVENT_ID).store_plain::<u32>(self.keyword);
            aimed::again(self.meant, || events::hand(self.name, script));
        }
        &DONE
    }
}

/// Run `body` while the sectors `same` names are the same everywhere.
pub(super) fn while_same(same: Same, body: impl FnOnce()) {
    SAME.set(same);
    guard::finally(body, || SAME.set(Same::None));
}

/// Looks are watched now, on this thread.
fn active() -> bool {
    STATE.load(Relaxed) == OURS && gate::on_frame_thread() && gate::boot_phase() == 3
}

/// The object lies in a sector one PC works out for all, which is not the same everywhere now; its key.
fn apart(object: usize) -> Option<u64> {
    let key = local::sector_key(object);
    (decides(key) != Decides::Everyone && !SAME.get().has(key)).then_some(key)
}

/// X4 checks the conditions of a script now, on this thread.
pub(super) fn is_checking() -> bool {
    CHECKED.load(Relaxed) != 0 && gate::on_frame_thread()
}

/// The first sector they looked into that another moment is right for; 0: none.
pub(super) fn touched() -> u64 {
    TOUCHED.load(Relaxed)
}

/// See `touched`: it was so before a condition was tried that is known.
pub(super) fn touch(sector: u64) {
    TOUCHED.store(sector, Relaxed);
}

/// A check of `script` begins: what is known of its conditions, when it has been put off before.
fn know(script: Address) {
    let own = Later::of(script);
    let again = MADE_AGAIN.get().filter(|again| again.script == own.script);
    MADE_AGAIN.set(None);
    let waiting = || KNOWN.at(own.script).filter(|_| own.keyword == 0).map(|at| LATER[at].get());
    let before = again.or_else(waiting).unwrap_or(Later::NONE);
    NUMBER.set(before.number);
    truths::begin(before.nodes, own.keyword != 0);
}

/// Run X4's `check` of the conditions of `script`, and see where they look.
pub(crate) fn watch<R: Default>(script: usize, check: impl FnOnce() -> R) -> R {
    if !active() {
        return check();
    }
    TOUCHED.store(0, Relaxed);
    let outer = (CHECKED.swap(script, Relaxed), CALLED.get());
    CALLED.set(Name::now(Address::new(script)));
    if truths::is_on() {
        know(Address::new(script));
    }
    guard::finally(check, || {
        CHECKED.store(outer.0, Relaxed);
        CALLED.set(outer.1);
    })
}

/// The number of `property`.
fn number_of(property: Address) -> u32 {
    match property.load_plain::<u32>() {
        value::proposed::TYPE_PROPERTY => property.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u32>(),
        _ => BY_NAME,
    }
}

/// `read` has given the answer itself (`give`), so X4 has nothing to read. No object is there.
pub(super) const GIVEN: usize = 1;

/// A script gets `own`, a value as X4 lays it out, for the look that stands at `way`, as X4's own writers of an answer leave it
/// (0xd10040): `GIVEN`. None: it asks for something of the answer, which stands behind it on the way, so nobody but X4 can give
/// it.
pub(super) fn give(way: Address, own: [u64; 2]) -> Option<usize> {
    let [next, many] =
        [property_path::NEXT, property_path::MANY].map(|at| way.offset(at).load_plain::<usize>());
    if next < many {
        return None;
    }
    let to = way.offset(property_path::ANSWER).load_plain::<Address>();
    if !to.is_null() {
        if values::is_counted(to.load_plain::<u32>()) {
            value::proposed::function::SCRIPT_VALUE_RELEASE.as_c_fn::<ReleaseFn>()(to);
        }
        to.store_plain::<[u64; 2]>(own);
    }
    way.offset(property_path::DONE).store_plain::<u8>(1);
    Some(GIVEN)
}

/// X4 is about to read `property` of `object` for a script, on its way along `way`: see `answer`. Where that is none, and only a
/// condition or we ourselves asked, X4 writes no line about it (`quiet_looks`).
extern "C" fn read(object: usize, property: Address, way: Address) -> usize {
    let read = answer(object, property, way);
    if read == 0 && object != 0 && (CHECKED.load(Relaxed) != 0 || answers::asking()) {
        quiet_looks::hush(way);
    }
    read
}

/// The object X4 reads instead of `object`: none, when a condition looks into a sector one PC works out for all; or `GIVEN`.
fn answer(object: usize, property: Address, way: Address) -> usize {
    if object == 0 || hurt::asking() || answers::is_plain() || !active() {
        return object;
    }
    let object = flown::asked(object, || number_of(property));
    let is_budget = budgets::covers(number_of(property));
    if is_budget || hurt::covers(number_of(property)) {
        // it was told, so a check need not wait
        let checks = CHECKED.load(Relaxed) != 0;
        let is_common = (checks || told::is_common()) && !answers::asking();
        let own = if !checks && !told::is_outside() {
            None
        } else if is_budget {
            budgets::answer(object, is_common)
        } else {
            hurt::answer(object, number_of(property), is_common)
        };
        if let Some(given) = own.and_then(|own| give(way, own)) {
            return given;
        }
    }
    if might::covers(number_of(property)) {
        let checks = CHECKED.load(Relaxed) != 0; // it was told, so the check need not wait
        let is_common = (checks || told::is_common()) && !answers::asking();
        let own = if checks || told::is_outside() { might::answer(object, way, is_common) } else { None };
        if let Some(given) = own.and_then(|own| give(way, own)) {
            return given;
        }
    }
    if number_of(property) == purse::MONEY
        && let Some(given) = purse::promised(object).and_then(|own| give(way, own))
    {
        return given;
    }
    if number_of(property) == picked::CARGO && picked::has_told() {
        let checks = CHECKED.load(Relaxed) != 0; // it came with the event, so the check need not wait
        let is_common = (checks || told::is_common()) && !answers::asking();
        let own = if checks || told::is_outside() { picked::answer(object, way, is_common) } else { None };
        if let Some(given) = own.and_then(|own| give(way, own)) {
            return given;
        }
    }
    if number_of(property) == picked::CARGO
        && CHECKED.load(Relaxed) == 0
        && let Some(given) = dug::answer(object, way).and_then(|own| give(way, own))
    {
        return given;
    }
    if supplied::covers(number_of(property)) && CHECKED.load(Relaxed) == 0 && told::is_outside() {
        let is_common = told::is_common() && !answers::asking();
        match supplied::answer(object, property, way, is_common) {
            Some(true) => return GIVEN,
            Some(false) => return object,
            None => {}
        }
    }
    if attention::covers(number_of(property)) {
        let checks = CHECKED.load(Relaxed) != 0; // it was told, so the check need not wait
        let is_common = (checks || told::is_common()) && !answers::asking();
        return if checks || told::is_outside() { attention::seen(object, is_common) } else { object };
    }
    if jams::covers(number_of(property)) {
        let checks = CHECKED.load(Relaxed) != 0; // the same
        let is_common = (checks || told::is_common()) && !answers::asking();
        return if checks || told::is_outside() { jams::seen(object, is_common) } else { object };
    }
    if hulls::covers(number_of(property)) {
        let checks = CHECKED.load(Relaxed) != 0; // the same
        let is_common = (checks || told::is_common()) && !answers::asking();
        let own = if checks || told::is_outside() { hulls::answer(object, is_common) } else { None };
        if let Some(given) = own.and_then(|own| give(way, own)) {
            return given;
        }
    }
    if near_words::covers(number_of(property)) && CHECKED.load(Relaxed) == 0 && told::is_outside() {
        let is_common = told::is_common() && !answers::asking();
        let own = near_words::answer(Address::new(object), number_of(property), is_common);
        if let Some(given) = own.and_then(|own| give(way, own)) {
            return given;
        }
    }
    if top_speeds::covers(number_of(property)) && CHECKED.load(Relaxed) == 0 && told::is_outside() {
        let is_common = told::is_common() && !answers::asking();
        let own = top_speeds::answer(Address::new(object), number_of(property), is_common);
        if let Some(given) = own.and_then(|own| give(way, own)) {
            return given;
        }
    }
    if afoot::covers(number_of(property)) {
        let checks = CHECKED.load(Relaxed) != 0; // the same
        if checks || told::is_outside() {
            let is_common = (checks || told::is_common()) && !answers::asking();
            if let Some(read) = afoot::seen(object, number_of(property), is_common) {
                return hangs::seen(read, number_of(property));
            }
        }
    }
    if persons::may_cover(number_of(property)) {
        let checks = CHECKED.load(Relaxed) != 0; // the same
        if checks || told::is_outside() {
            let is_common = (checks || told::is_common()) && !answers::asking();
            if let Some(read) = persons::seen(object, number_of(property), is_common) {
                // whoever is in a ship has the station that ship was told to be at
                return hangs::seen(read, number_of(property));
            }
        }
    }
    if answers::asking() {
        let number = number_of(property);
        // further along the way: as the script gets it
        let read = takers::seen(struck::seen(hangs::seen(object, number), number), number);
        let is_outside = decides(local::sector_key(object)) == Decides::Everyone;
        return if is_outside { read } else { asked::seen(read, number, property) };
    }
    let at_work = match (CHECKED.load(Relaxed), script_rng::running()) {
        (0, Some(Running::Mission(script))) => Some(script),
        (0, Some(Running::Ship(context))) => {
            return news::count_read(context, object, number_of(property), property, way);
        }
        (0, None) => return object,
        _ => None,
    };
    let number = number_of(property);
    let script = at_work.unwrap_or(CHECKED.load(Relaxed));
    if at_work.is_none() && struck::covers(number) {
        return struck::answer(object, true); // it was told, so the check need not wait
    }
    let Some(sector) = apart(object) else {
        let read = asked::by_script(bails::seen(object, number, script), number, script, at_work.is_none());
        return takers::seen(struck::seen(read, number), number);
    };
    if at_work.is_none() {
        if is_of_a_course(Address::new(script)) {
            count(&COURSES);
            return object;
        }
        if asked::by_script(object, number, script, true) == 0 {
            return 0; // on every PC the same, so it need not wait
        }
        if flow::answers(Address::new(object), number) {
            return hangs::seen(object, number); // on its way up from what it was told to hang on
        }
        if alike::answers(Address::new(object), number, Address::new(script)) {
            let read = takers::seen(hangs::seen(object, number), number);
            write_down(script, [object, read], number, property, way);
            return read;
        }
        if events::looks_at_what_ended(Address::new(script), object) {
            write_down(script, [object, object], number, property, way);
            return object;
        }
        if clicks::answers_talk(Address::new(script)) {
            let read = struck::seen(hangs::seen(object, number), number);
            write_down(script, [object, read], number, property, way);
            return read;
        }
        if TOUCHED.load(Relaxed) == 0 {
            TOUCHED.store(sector, Relaxed);
        }
        truths::looked_into(sector);
        PROPERTIES.add(number);
        return 0;
    }
    count(&READS);
    READ_PROPERTIES.add(number);
    note(script, false);
    asked::by_mission(number);
    let own = asked::by_script(object, number, script, false);
    let read = takers::seen(struck::seen(hangs::seen(own, number), number), number);
    write_down(script, [object, read], number, property, way);
    read
}

/// A test's log gets what `script` is told of `property` of an object in an owned sector: from each PC's own copy, so two
/// logs side by side show where a script went two ways.
fn write_down(script: usize, objects: [usize; 2], number: u32, property: Address, way: Address) {
    if asks::wanted() {
        asks::looked(path_of(script), name_of(Address::new(script)), objects[0], number);
        answers::note(path_of(script), objects, number, property, way);
    }
}

/// X4 does not check `script` again when its conditions do not hold: it is over then, or done.
fn ends_when_false(script: Address) -> bool {
    let plan = script.offset(cue::proposed::PLAN).load_plain::<Address>();
    !plan.is_null() && plan.offset(cue_plan::proposed::ON_FAILURE).load_plain::<u32>() < CHECKED_AGAIN
}

/// X4 has tried the conditions of `script`, and `all_true` is what came of it. 1: it goes on as after a check that was not true
/// and has no consequence. So it does, too, when they are true and a boarding is not to go on yet (`boarding_pods`).
extern "C" fn outcome(script: Address, all_true: u32) -> usize {
    if script.is_null() || CHECKED.load(Relaxed) != script.value() {
        return 0;
    }
    CHECKED.store(0, Relaxed);
    let is_held = all_true != 0 && boarding_pods::holds(script);
    let all_true = if is_held { 0 } else { all_true };
    let (sector, tries) = (TOUCHED.swap(0, Relaxed), TRIES.load(Relaxed));
    let (number, nodes) = if truths::is_on() {
        let is_over = all_true == 0 && ends_when_false(script);
        (NUMBER.get(), truths::ended(all_true != 0, is_over, sector != 0))
    } else {
        (None, Nodes::NONE)
    };
    let own = || Later { sector, tries, number, name: CALLED.get(), nodes, ..Later::of(script) };
    let made_again = SINCE.get().0;
    let is_answer = made_again != 0 && (sector == 0 || tries == TRIES_MAX);
    if is_answer && script.offset(cue::ID).load_plain::<u64>() == made_again {
        WENT_ON.store(all_true != 0 || ends_when_false(script), Relaxed);
    }
    if sector == 0 {
        if nodes.is_some() {
            // Each of its conditions that look there is known. Put off by its own clock it stays so, and what changes is told.
            waits_on(&own());
        }
        return is_held.into();
    }
    if tries == TRIES_MAX {
        count(&APART);
        return is_held.into();
    }
    let own = own();
    put_off(own);
    if own.keyword != 0 && asks::wanted() {
        asks::hears_later(path_of(script.value()), name_of(script), own.keyword, sector, own.objects());
    }
    1
}

/// The script of `own` looks by its own clock, and has been put off before: what is known of its conditions is as this check
/// left it, what this PC found is told, and it waits for the sector it looked into now. False: it has not.
fn waits_on(own: &Later) -> bool {
    let Some(at) = KNOWN.at(own.script).filter(|_| own.keyword == 0) else {
        return false;
    };
    let before = LATER[at].get();
    if truths::is_on() {
        let nodes = truths::tell(before.number, own.nodes);
        let sector = if own.sector == 0 { before.sector } else { own.sector };
        LATER[at].set(Later { nodes, sector, ..before });
    }
    true
}

/// So many of the checks put off are for an event, and their script still waits. A save lacks them: X4 keeps no event for later,
/// and whoever goes on from it never hears of it. On every PC the same.
pub(super) fn events_wait() -> usize {
    of_events(&LATER[..USED.load(Relaxed)], Later::is_over)
}

/// See `events_wait`, for the checks in `all`.
pub(super) fn of_events(all: &[Cell<Later>], is_over: impl Fn(&Later) -> bool) -> usize {
    all.iter().map(Cell::get).filter(|own| own.keyword != 0 && !is_over(own)).count()
}

/// A script waits for the next carry of the sector `sector`.
pub(super) fn wait_for(sector: u64) -> bool {
    LATER[..USED.load(Relaxed)].iter().any(|own| own.get().sector == sector)
}

/// Put `own` off to the next carry of its sector.
fn put_off(own: Later) {
    let used = USED.load(Relaxed);
    if waits_on(&own) {
        count(&AGAIN);
        return;
    }
    let Some(place) = LATER.get(used) else {
        count(&LOST);
        return;
    };
    let (script, before) = SINCE.get();
    let since = if script == own.script { before } else { gate::tick() as u32 };
    if script == own.script {
        SINCE.set((0, 0));
    }
    let own = Later { since, ..own };
    own.hold();
    place.set(if truths::is_on() {
        let number = own.number.or_else(truths::number);
        Later { number, nodes: truths::tell(number, own.nodes), ..own }
    } else {
        own
    });
    if own.keyword == 0 {
        KNOWN.add(own.script, used);
    }
    USED.store(used + 1, Relaxed);
    count(if own.keyword == 0 { &LOOKED } else { &HEARD });
    let sum = SUM.load(Relaxed);
    SUM.store(lockstep::seed(sum, gate::tick(), own.script, u64::from(own.keyword), 0, 0), Relaxed);
}

/// So many checks wait for the sector `key`.
pub(super) fn waiting_for(key: u64) -> u64 {
    LATER[..USED.load(Relaxed)].iter().filter(|own| own.get().sector == key).count() as u64
}

/// After a carry, when the sectors `same` names are the same everywhere: check the scripts put off to it, in order, on
/// every PC. How many.
pub(super) fn go(same: Same) -> u64 {
    if tls::x4_block().is_null() || !gate::on_frame_thread() {
        return 0;
    }
    let now = take_out(|own| same.has(own.sector));
    between_steps(same, || {
        for own in &NOW[..now] {
            let own = own.get();
            let is_answered = own.keyword == 0 && own.nodes.is_any_known(); // by its owner, before (`hear`)
            let tries = own.tries + 1;
            count(if is_answered { own.check_again(tries) } else { own.answer(tries) });
        }
    });
    now as u64
}

/// Those of the checks put off that `chosen` says yes to go into `NOW`: how many.
fn take_out(chosen: impl Fn(&Later) -> bool) -> usize {
    let used = USED.load(Relaxed);
    let now = divide(&LATER[..used], &NOW, chosen);
    USED.store(used - now, Relaxed);
    if now > 0 {
        KNOWN.clear();
        let left = LATER[..used - now].iter().map(Cell::get).enumerate();
        left.filter(|(_, own)| own.keyword == 0).for_each(|(at, own)| KNOWN.add(own.script, at));
    }
    now
}

/// `body` checks scripts, while the sectors `same` names are the same everywhere: X4's functions run as they are, and the next
/// step draws what it would have drawn.
fn between_steps(same: Same, body: impl FnOnce()) {
    let word = tls::x4_block().offset(thread_state::RNG_STATE);
    let before = word.load_plain::<u64>();
    let as_is = leave::is_as_is();
    leave::as_is(true);
    while_same(same, || {
        guard::finally(body, || {
            TRIES.store(0, Relaxed);
            MADE_AGAIN.set(None);
            SINCE.set((0, 0));
            word.store_plain::<u64>(before);
            leave::as_is(as_is);
        });
    });
}

/// Every PC in the same step: an owner has told how some conditions of the check with this `number` stand. Whether that is the
/// first word about it; None: it is over.
pub(super) fn hear(number: u32, own: Truths) -> Option<bool> {
    let at = LATER[..USED.load(Relaxed)].iter().find(|at| at.get().number == Some(number))?;
    let mut later = at.get();
    let is_first = !later.nodes.is_any_known();
    let is_other = later.nodes.hear(own);
    later.is_due |= is_other || own.asks_again() || later.keyword != 0;
    at.set(later);
    Some(is_first)
}

/// Every PC in the same step, behind `hear`: make those checks again that may come to something else now, in their order. One
/// of a script's own clock stays put off when it does not hold, so what is known of it counts the next time, too; that of an
/// event is over, or put off again for what it looks at next.
pub(super) fn go_on() {
    let all = &LATER[..USED.load(Relaxed)];
    if tls::x4_block().is_null() || !all.iter().any(|at| at.get().is_due) {
        return;
    }
    between_steps(Same::None, || {
        for at in all.iter().filter(|at| at.get().is_due && at.get().keyword == 0) {
            let own = at.get();
            own.check_again(own.tries);
            if WENT_ON.load(Relaxed) {
                count(&truths::ON_WORD);
            }
            at.set(Later { is_due: own.is_over(), ..at.get() });
        }
        let now = take_out(|own| own.is_due);
        for own in NOW[..now].iter().map(Cell::get).filter(|own| own.keyword != 0) {
            own.answer(own.tries);
        }
    });
}

/// See `TIDY_EVERY`. What waits in vain is as if its script had not heard the event, on every PC from the same step on.
fn tidy() {
    let now = take_out(|own| own.is_over() || own.is_in_vain(turns::is_played));
    for own in NOW[..now].iter().map(Cell::get) {
        if let Some(script) = events::mission_script(own.script).filter(|&script| events::waits(script)) {
            IN_VAIN_WHO.set(name_of(script));
            own.let_go();
            count(&IN_VAIN);
        } else {
            count(own.check()); // that lets its values go
        }
    }
    LATER[..USED.load(Relaxed)].iter().for_each(|at| at.set(Later { is_old: true, ..at.get() }));
}

/// Those of `all` that `chosen` says yes to go into `to`, the others move to the front, both in their order. How many went.
pub(super) fn divide(all: &[Cell<Later>], to: &[Cell<Later>], chosen: impl Fn(&Later) -> bool) -> usize {
    let mut gone = 0;
    for (i, own) in all.iter().map(Cell::get).enumerate() {
        if chosen(&own) {
            to[gone].set(own);
            gone += 1;
        } else {
            all[i - gone].set(own);
        }
    }
    gone
}

/// A script searched; `found` are the objects it gets.
pub(crate) fn found(found: impl Iterator<Item = usize> + Clone) {
    if !active() {
        return;
    }
    let Some(at_work) = script_rng::running() else {
        return;
    };
    if !found.clone().any(|object| apart(object).is_some()) || told::finds_its_own() {
        return;
    }
    let found = found.map(|object| (object, apart(object).is_some()));
    match at_work {
        Running::Mission(script) => {
            count(&SEARCHES);
            note(script, true);
            if asks::wanted() {
                asks::searched(path_of(script), name_of(Address::new(script)), found);
            }
        }
        Running::Ship(context) => news::count_search(context, found),
    }
}

/// The search that ends now is one of a script every PC runs: it gets what every PC finds. Not so a test's own.
pub(crate) fn is_for_everyone() -> bool {
    active() && told::is_outside() && !told::finds_its_own()
}

/// Such a script does not get the live `thing` with runtime ID `runtime` and the key `key`, 0 for none: only this PC has it. A
/// ship a yard's own script has begun is finished on the owner's PC alone, and a mission that takes it would go on there
/// otherwise than elsewhere. Nor a zone its sector's owner may have let go since (`zones`). A rock of a field: `field_finds`.
pub(crate) fn leaves_out(thing: Address, runtime: u64, key: u64) -> bool {
    let alone = leave::only_here(runtime);
    match field_finds::finds(thing, key) {
        Finds::Rock => {
            field_finds::found(key, alone);
            false
        }
        Finds::None => {
            field_finds::left_out();
            true
        }
        Finds::ByNumber => {
            ALONE.fetch_add(alone.into(), Relaxed);
            alone || zones::is_passing(runtime)
        }
    }
}

/// How often one script looked and searched while at work.
struct Who {
    /// The key of its path; 0: nobody.
    path: Cell<u64>,
    /// `script.cue`, cut to its room.
    name: Cell<[u8; NAME]>,
    /// Looks and searches.
    times: Cell<[u32; 2]>,
}

impl Who {
    /// Nobody.
    const fn new() -> Self {
        Self { path: Cell::new(0), name: Cell::new([0; NAME]), times: Cell::new([0; 2]) }
    }
}

/// The key of the path of the script at `script`, the same on every PC.
pub(super) fn path_of(script: usize) -> u64 {
    script_rng::cue_path(script).unwrap_or(1)
}

/// A test's log gets who saw how `ship`, in an owned sector, flies: the script that runs, or X4 itself, without a name.
pub(super) fn flight_seen(ship: usize, number: u32) {
    let (path, name, whose) = match script_rng::running() {
        Some(Running::Mission(cue)) => (path_of(cue), name_of(Address::new(cue)), 0),
        Some(Running::Ship(context)) => {
            let [whose, script] = script_rng::ship_script(context).unwrap_or_default();
            (whose ^ script, script_rng::running_name(), whose)
        }
        None => (0, [0; asks::NAME], 0),
    };
    asks::flight_seen(path, name, [whose, deeds::last().into()], ship, number);
}

/// The script at `script` looked, or `searched`, once more.
fn note(script: usize, searched: bool) {
    let path = path_of(script);
    let Some(own) = WHO.iter().find(|own| matches!(own.path.get(), 0) || own.path.get() == path) else {
        return;
    };
    if own.path.get() == 0 {
        own.path.set(path);
        own.name.set(name_of(Address::new(script)));
    }
    let mut times = own.times.get();
    times[usize::from(searched)] += 1;
    own.times.set(times);
}

/// The mission script that `script` is one of, and its file.
fn first_and_file(script: Address) -> [Address; 2] {
    let first = script.offset(cue::DEFINITION).load_plain::<Address>();
    let first = if first.is_null() { script } else { first };
    [first, first.offset(cue::MD_SCRIPT).load_plain::<Address>()]
}

/// The mission script `script` is of the course on a player's map. One that came with the save runs on every PC, one that a
/// player sets on theirs alone, and nothing it does counts for the others, in any session (`guidance_local`). Whether the player
/// has arrived it asks once a second, by how far they are from the goal.
/// MEASURED (sr06-ride, steps 801 to 809): player 1 set a course into a sector with an owner. On their PC alone this look was put
/// off, and so the next script put off in that step had another number there than on player 2's PC. The owner's word about that
/// one, a person who was to go on, came to the course instead, and the person went on on one PC and not on the other.
pub(super) fn is_of_a_course(script: Address) -> bool {
    let [_, file] = first_and_file(script);
    values::letters(file, script::MD_SCRIPT_NAME).is_some_and(|own| own.bytes() == COURSE)
}

/// The name of the mission script `script`: its file's and its own.
pub(super) fn name_of(script: Address) -> [u8; NAME] {
    let mut name = [0; NAME];
    let [first, file] = first_and_file(script);
    let parts = [values::letters(file, script::MD_SCRIPT_NAME), values::letters(first, cue::OWN_NAME)];
    let [file, own] = &parts;
    let letters = |part: &Option<values::Letters>| part.as_ref().map_or(0, |own| own.bytes().len());
    let both = (0..letters(file))
        .filter_map(|i| file.as_ref()?.bytes().get(i).copied())
        .chain([b'.'])
        .chain((0..letters(own)).filter_map(|i| own.as_ref()?.bytes().get(i).copied()));
    for (to, letter) in name.iter_mut().zip(both) {
        *to = letter;
    }
    name
}

/// The two places in X4's code: into its read of an object's property, and in its check of a script's conditions, where
/// all of them are tried and nothing has come of it yet.
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// Their facts.
static FACTS: [&facts::Site; 2] = [&script::proposed::site::PROPERTY_ENTRY, &OUTCOME];
/// The place in the check, taken like an entry: a jump over whole instructions.
static OUTCOME: facts::Site = {
    let own = &cue::proposed::site::CHECK_CONDITIONS_OUTCOME;
    facts::Site::new(own.rva, own.original(), None, 0, SiteKind::Entry, 0)
};
/// The page with our two stubs, kept for good.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// See `PAGE`.
type Page = CodePage<4096>;
/// Room for one stub.
const ROOM: usize = 256;
/// Not tried yet.
const X4S: u32 = 0;
/// Both places are ours.
const OURS: u32 = 1;
/// At least one could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// `cmp rax, 1; jne +1; ret; mov rcx, rax`: with `GIVEN` it goes back to who asked, and that 1 is X4's own "there is one"; else
/// the object X4 reads is our answer. X4's own first instruction follows.
pub(super) const ANSWER_IS_OBJECT: [u8; 10] =
    [0x48, 0x83, 0xf8, GIVEN as u8, 0x75, 0x01, 0xc3, 0x48, 0x8b, 0xc8];
/// `mov rcx, rsi; movzx edx, bl`: the script whose conditions were tried, and whether all were true.
const SCRIPT: [u8; 6] = [0x48, 0x8b, 0xce, 0x0f, 0xb6, 0xd3];
/// `test al, al; jne +32; test bl, bl; je +14`: put off, to the third jump behind; not all true, to the second.
pub(super) const WAYS: [u8; 8] = [0x84, 0xc0, 0x75, 0x20, 0x84, 0xdb, 0x74, 0x0e];
/// From the place in the check: X4's work when all conditions held,
const ALL_TRUE: usize = 0x8;
/// when one did not,
const NOT_TRUE: usize = 0xfc;
/// and what follows a check without a consequence: the next one is planned.
const NEXT_CHECK: usize = 0xcb;

/// Our two stubs for the running build of X4.
fn stubs() -> Option<[StubBytes<ROOM>; 2]> {
    let [property, outcomes] = FACTS.map(|fact| image::address(fact.rva));
    let head = script::proposed::site::PROPERTY_ENTRY.original();
    let mut tail = [0; ANSWER_IS_OBJECT.len() + 5];
    let (answer, entry) = tail.split_at_mut(ANSWER_IS_OBJECT.len());
    if head.len() != entry.len() {
        return None;
    }
    answer.copy_from_slice(&ANSWER_IS_OBJECT);
    entry.copy_from_slice(head);
    let read = StubBytes::saving(
        &[],
        Code::of(read as extern "C" fn(usize, Address, Address) -> usize),
        Answer::SavedRax,
        Entry::FunctionStart,
        &tail,
        property.offset(head.len()),
    )?;
    let mut outcome = StubBytes::saving(
        &SCRIPT,
        Code::of(outcome as extern "C" fn(Address, u32) -> usize),
        Answer::SavedRax,
        Entry::Body,
        &WAYS,
        outcomes.offset(ALL_TRUE),
    )?;
    let ways = [NOT_TRUE, NEXT_CHECK].into_iter().all(|way| outcome.then_jump(outcomes.offset(way)));
    ways.then_some([read, outcome])
}

/// The jumps from X4's code to the page: both reach it.
fn aim(page: Page) -> bool {
    SITES.iter().zip(FACTS).enumerate().all(|(i, (site, fact))| {
        site.aim_entry(fact, c"sector_owner", page.address_at((i * ROOM) as u32));
        site.aimed()
    })
}

/// Our stubs on a page, X4 told how to unwind through them, and both places ours.
fn install() -> bool {
    let Some(stubs) = stubs() else { return false };
    let Some(page) = Page::near(&cue::function::CHECK_CONDITIONS, aim) else { return false };
    PAGE.set(Some(page));
    let written = page.write(|writer| {
        stubs.iter().enumerate().all(|(i, stub)| writer.copy((i * ROOM) as u32, stub.bytes()))
    });
    let entries = [Entry::FunctionStart, Entry::Body];
    let known = |i: usize| {
        page.address_at((i * ROOM) as u32).is_some_and(|start| {
            patch::add_unwind(
                Address::new(image::base() as usize),
                [c"sector_owner_look", c"sector_owner_outcome"][i],
                start,
                stubs[i].bytes().len() as u32,
                [0, FACTS[1].rva][i],
                &UnwindOp::saving_stub(entries[i]),
            )
        })
    };
    if !written || !(0..stubs.len()).all(known) {
        return false;
    }
    if !truths::install() {
        return false;
    }
    let Some(frozen) = patch::freeze() else {
        truths::restore();
        return false;
    };
    let all = SITES.iter().all(Site::install);
    if !all {
        truths::restore();
        for site in SITES.iter().filter(|site| site.installed()) {
            site.restore();
        }
    }
    frozen.thaw();
    all
}

/// At the start of a step, on the frame thread: both places are ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
    let are_told = truths::is_on();
    if WERE_TOLD.swap(are_told, Relaxed) && !are_told {
        LATER[..USED.load(Relaxed)].iter().for_each(|at| at.set(at.get().untold()));
    }
    if are_told && gate::tick().is_multiple_of(TIDY_EVERY) && USED.load(Relaxed) > 0 {
        tidy();
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    if STATE.swap(X4S, Relaxed) != OURS {
        return true;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let all = SITES.iter().fold(truths::restore(), |ok, site| site.restore() && ok);
    frozen.thaw();
    all
}

/// Nothing is put off any longer: another session begins.
pub(super) fn forget() {
    WERE_TOLD.store(false, Relaxed);
    USED.store(0, Relaxed);
    KNOWN.clear();
    CHECKED.store(0, Relaxed);
    TRIES.store(0, Relaxed);
    SAME.set(Same::None);
}

/// X4's functions this needs are those we know.
pub(super) fn prepared() -> bool {
    [
        &cue::function::CHECK_CONDITIONS,
        &md_scheduler::proposed::function::UNSCHEDULE,
        &value::proposed::function::SCRIPT_VALUE_RELEASE,
    ]
    .into_iter()
    .all(require::pin_ok)
}

/// Looks are not watched on this PC, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested()
        && (STATE.load(Relaxed) == REFUSED || STATE.load(Relaxed) == OURS && !script_rng_md::armed())
}

/// What C asks (session/own_snap/own_snap.h, op 16).
mod to_c {
    x4::c_api_function! { [] x4sown looks_go() -> u64 = super::go(super::Same::Stop) }
    x4::c_api_function! { [] x4sown looks_count(which: i32) -> u64 = match which {
        0 => super::DONE.load(super::Relaxed),
        1 => super::GONE.load(super::Relaxed),
        _ => super::SUM.load(super::Relaxed),
    } }
}

/// The part of the PERF_ENGINE row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("sown_lk_state", STATE.load(Relaxed));
    for (name, value) in [
        ("sown_lk_looked", &LOOKED),
        ("sown_lk_again", &AGAIN),
        ("sown_lk_alone", &ALONE),
        ("sown_lk_heard", &HEARD),
        ("sown_lk_done", &DONE),
        ("sown_lk_gone", &GONE),
        ("sown_lk_lost", &LOST),
        ("sown_lk_apart", &APART),
        ("sown_lk_reads", &READS),
        ("sown_lk_searches", &SEARCHES),
        ("sown_lk_courses", &COURSES),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_lk_sum", SUM.load(Relaxed));
}

/// The part of the `PERF_NEAR` row: how many checks are put off now, for how many steps the first of them, and whose it is. A
/// place that never stands still for a turn shows here what still waits for one. On every PC the same.
pub(super) fn waiting(row: &mut Row<'_>) {
    let used = USED.load(Relaxed);
    row.u64("sown_yn_waiting", used as u64);
    row.u64("sown_yn_in_vain", IN_VAIN.load(Relaxed));
    if IN_VAIN.load(Relaxed) > 0 {
        named(row, "sown_yn_in_vain_who", &IN_VAIN_WHO.get());
    }
    let first = LATER[..used].iter().map(Cell::get).find(|own| !own.is_over());
    let Some((own, number)) = first.and_then(|own| Some((own, own.number?))) else { return };
    row.u64("sown_yn_oldest", truths::steps_since(number).into());
    if let Some(script) = events::mission_script(own.script) {
        named(row, "sown_yn_oldest_who", &name_of(script));
    }
}

/// The script `name` under `key`.
pub(super) fn named(row: &mut Row<'_>, key: &str, name: &[u8; NAME]) {
    let end = name.iter().position(|&letter| letter == 0).unwrap_or(NAME);
    row.key(key).append_chars(&name[..end]);
}

/// The kinds and the names, a part of their own: they are the first to go when the row has no room.
pub(crate) fn kinds(row: &mut Row<'_>) {
    PROPERTIES.show(row, "sown_lk_kinds");
    READ_PROPERTIES.show(row, "sown_lk_read_kinds");
    row.key("sown_lk_who");
    for (i, own) in WHO.iter().take(NAMES_SHOWN).take_while(|own| own.path.get() != 0).enumerate() {
        let name = own.name.get();
        let end = name.iter().position(|&letter| letter == 0).unwrap_or(NAME);
        let [looks, searches] = own.times.get();
        if i > 0 {
            row.append_char(b'+');
        }
        row.append_chars(&name[..end])
            .append_char(b':')
            .append_uint(looks)
            .append_char(b':')
            .append_uint(searches);
    }
}

//! What the pilot of a ship thinks of a faction for a while, whatever the two think of each other as a rule: a ship
//! that was hit by a friend takes them for an enemy for some minutes, and so does one whose script lets it attack
//! somebody. Everybody who looks for friends and enemies asks the pilot first. In an owned sector that changed on the
//! owner's PC alone. A script outside that searched there found others on that PC, and when the sector was nobody's
//! again its ships went for each other on one PC and not on the next.
//! X4 has one function that sets such a standing and one that ends it, both of a person. X4 does neither for an owned
//! sector's work; the owner tells it (`records`): the ship the person flies, the faction, the standing, how it fades. In
//! the step of the record every PC does it, the owner's too, so it also fades alike. The owner's scripts see it before
//! (`ahead`). X4 sets the same anew with every hit that comes a second later: 4,308 of 4,310 records in a battle, and six
//! of ten bytes of all that was told (25 Dec, MEASURED). So the owner tells it again only when a twentieth of its time is
//! over (`same_for`), and never while the last record about the two is on its way: it may end that much earlier, on every
//! PC alike. And one that is what the pilot thinks as a rule is not told at all: X4 throws it away at the first look
//! (0x475650) and sets it anew with the next hit. Whoever fights the Xenon did that, twenty steps after the last one
//! again and again (m67q-host, MEASURED: 1,306 of 1,685 word for word the same).
//! WHAT X4 SETS WHERE NEITHER A SCRIPT NOR A SECTOR'S MOVE RUNS (row 558) is in nobody's name, so each PC did it at once for itself, and
//! nobody told it. MEASURED (fight558-0595w11, both logs): the sector opened in 1,745 with two people who thought otherwise on the two
//! PCs, for the nine minutes such a standing lasts. By the time it had left, a fighter's began in 1,442, in the step it was hit at its
//! owner, and a destroyer's at 4,667.19 s on the other PC alone, both while the sector had an owner. In 3,107 that destroyer was hit
//! on both PCs and began to mind on one alone, and the game parted in 3,109. That X4 set those two in this way is INFERENCE: no log
//! of that game says how. So it is the work of the sector the person is in (`of_whom`): its owner tells it, the others leave it.
//! Only a hit comes this way (share-audit, READING: X4 sets a standing in four places, two are scripts' and one its menus'). Somebody
//! without a name for all PCs, whose ship was made under an owner, can not be told of: there every PC does it for itself, as before.
//! `X4MP_MINDS_TOLD=0`: as before, and counted all the same, for the red twin of a test; the same on every PC. In `PERF_NEXT`, each
//! PC's own: `sown_mm_told` and `sown_mm_left`, how often that came at the owner and elsewhere. Both 0: X4 never goes this way.
//! WHOM ONLY THE OWNER HAS IS TOLD OF LATER (row 569). A ship made under an owner has no name for all PCs until they have it, and keeps
//! a number of each PC's own for good, so `leave::key_of` never knew it: what its pilot thought was set at the owner alone and told by
//! nobody, not when the others got the ship either. MEASURED (yard554-0595wt3-off, both logs, share-audit): a ship made in 3,393
//! came to the other PC in 4,063, and at the opening of its sector, 4,565, its pilot had an opinion on its owner's PC alone, to the
//! end of the game. So a person is named by what all PCs have by now (`known::key_for_all`), and for whom nobody else has yet the
//! owner keeps the pair (`STRANGE`) and tells it once they have the ship, with what is left of it by then (`tell_named`). In that
//! record's step every PC, the owner's too, has nothing of it first, quietly, and then sets it as X4 does, so that X4 raises the same
//! on all of them (`LATE`).
//! `X4MP_MINDS_LATER=0`: it is not told, and counted all the same, for the red twin of a test; the same on every PC. In `PERF_NEXT`,
//! each PC's own: `sown_st_caught`, how many came up so, `sown_st_waits`, how many wait, and `sown_st_noroom`, goal 0.
//! How often a friend has hit a ship, until the pilot minds, only the hit itself asks. The owner counts alone, and when a
//! ship or its sector is everybody's again, every PC forgets the count (`settle`), as X4 does some seconds later.
//! So it does with how many attackers a ship has: X4's scripts add to it when they choose the ship, it fades within some
//! seconds, and the next one that looks for a target takes another. An owned sector's scripts add to it on the owner's PC
//! alone, and a ship outside chose by it (READING; MEASURED in s58-long's saves, 240 on one PC and 416 on the other).
//! It chooses by it before that too: whoever leads a patrol does not come to help against one that enough attack already
//! (MEASURED, s65-fly, step 1,980: three patrols came on one PC only). So when a script outside asks, on every PC, nobody
//! has attacked the ship (`uncount`), and the owner's scripts go on counting from there.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::component;
use x4::facts::{CFn, Slot};
use x4::{Address, Cell, Row, gate, image, lockstep, net, registry};

use super::ahead::{self, Change, STORE};
use super::events::count;
use super::known::{Opens, key_for_all, named};
use super::lacks::{self, CHANGES, Did};
use super::records::{self, Numbers};
use super::relations::{is_told, work};
use super::trade::sites::{self, Site};
use super::{Decides, craft, decides, leave, local, minds, pilot, values};
use crate::determinism::attention::view_points;
use crate::determinism::scripts::md::script_rng::{self, Running};

/// X4 sets it: the person, the faction, the standing, the reason, how fast it fades (a second), after how many seconds,
/// whether nobody hears of it, whether the standing comes on top of the one of now.
pub(super) type SetFn = extern "C" fn(Address, Address, f32, u32, f32, f64, u8, u8);
/// X4 ends it: the person, the faction.
pub(super) type OverFn = extern "C" fn(Address, Address);
/// What an object thinks of a faction now: both, the game time.
type ThinksFn = extern "C" fn(Address, Address, f64) -> f32;
/// The person who thinks for an object (out).
type ThinkerFn = extern "C" fn(Address, *mut Address) -> usize;

/// `ThinksFn` in an object's class,
const THINKS: Slot = Slot(738);
/// and `ThinkerFn`.
const THINKER: Slot = Slot(717);
/// The ship or station a person flies or leads (out): the same form.
pub(super) const LEADS: (u32, &CStr) =
    (0x55_aeb0, c"cc42c0bc351fedeea108f928801f827376f07b4839781d742e1666b043fdbed9");
/// The hits a person has counted, by faction: a store like that of the standings.
pub(super) const HITS: usize = STORE + 8;
/// How many attackers a ship has, a number that fades: the number,
const ATTACKERS: usize = 0xc10;
/// and since when.
const ATTACKERS_SINCE: usize = 0xc18;

/// Records that stay free for the ships and the sectors themselves.
const SPARE: usize = 256;
/// Two standings are the same to X4 when they differ by less,
const SAME: f32 = 0.0001;
/// and when they begin to fade within a second,
const SAME_SECONDS: f64 = 1.0;
/// or, for the owner, within such a part of the time a standing lasts.
const SAME_PART: f64 = 0.05;
/// In so many steps nothing is told again.
const SAME_STEPS: u64 = 20;
/// How many of those told last are remembered.
const LATELY: usize = 256;
/// The random word's domain of `SUM`, "X4LSTAND".
const DOMAIN: u64 = 0x5834_4c53_5441_4e44;

/// Marks of a record above the reason: nobody hears of it,
const SILENT: u64 = 1 << 32;
/// the standing comes on top,
const MORE: u64 = 1 << 33;
/// it is over,
const OVER: u64 = 1 << 34;
/// and the key is the person's own, for they fly and lead nothing.
const PERSON: u64 = 1 << 35;
/// It was so at the owner already, when nobody else had the person: see the head.
pub(super) const LATE: u64 = 1 << 36;
/// Which number of a record the marks are.
pub(super) const MARKS: usize = 4;
/// So many such pairs wait at once.
const WAITING: usize = 64;
/// The switch of that: on, if it does not say 0.
const LATER: &CStr = c"X4MP_MINDS_LATER";

/// What a record says beside whom and what faction it is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Said {
    /// The standing, and how it fades; or it is over.
    pub(super) change: Change,
    /// Why, for whoever hears of it.
    pub(super) reason: u32,
    /// Nobody does.
    pub(super) is_silent: bool,
    /// The standing comes on top of the one there is.
    pub(super) is_more: bool,
}

impl Said {
    /// It is over.
    const OVER: Self = Self { change: Change::Over, reason: 0, is_silent: false, is_more: false };

    /// The record that this is so between `who` (a key, and whether it is a person's own) and the faction named
    /// `faction`, told in step `tick`.
    pub(super) fn numbers(self, (who, is_person): (u64, bool), faction: u64, tick: u64) -> Numbers {
        let mark = |is: bool, mark: u64| if is { mark } else { 0 };
        let (standing, rest, over) = match self.change {
            Change::Set(value, fades, rest) => {
                (u64::from(value.to_bits()) | u64::from(fades.to_bits()) << 32, rest.to_bits(), 0)
            }
            Change::Over => (0, 0, OVER),
        };
        let marks = u64::from(self.reason)
            | mark(self.is_silent, SILENT)
            | mark(self.is_more, MORE)
            | mark(is_person, PERSON)
            | over;
        [who, faction, standing, rest, marks, 0, 0, tick]
    }

    /// What such a record says.
    pub(super) fn of(numbers: &Numbers) -> Self {
        let [_, _, standing, rest, marks, ..] = *numbers;
        let change = if marks & OVER != 0 {
            Change::Over
        } else {
            Change::Set(
                f32::from_bits(standing as u32),
                f32::from_bits((standing >> 32) as u32),
                f64::from_bits(rest),
            )
        };
        Self { change, reason: marks as u32, is_silent: marks & SILENT != 0, is_more: marks & MORE != 0 }
    }
}

/// For so many seconds a standing that begins to fade after `rest` is not told again.
fn same_for(rest: f64) -> f64 {
    (rest * SAME_PART).max(SAME_SECONDS)
}

/// The standing X4 is to set is not worth a record beside what the store says: the standing of now, how that fades and in
/// how many seconds. `said` None: what is thought `now` is so as a rule.
pub(super) fn is_same(
    (value, fades, rest): (f32, f32, f64),
    now: f32,
    said: Option<(f32, f32, f64)>,
) -> bool {
    (value.clamp(-1.0, 1.0) - now).abs() < SAME
        && said.is_none_or(|(_, own_fades, own_rest)| {
            (own_fades - fades).abs() < SAME
                && own_rest - rest < SAME_SECONDS
                && rest - own_rest < same_for(rest)
        })
}

/// What was told lately: whom and what faction it is about, what it says, the step.
pub(super) struct Told<const N: usize> {
    /// Round and round.
    all: [Cell<(u64, u64, u64)>; N],
    /// How many there were.
    count: AtomicUsize,
}

impl<const N: usize> Told<N> {
    /// Nothing.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new((0, 0, 0)) }; N], count: AtomicUsize::new(0) }
    }

    /// The record `numbers` says no more than the last one about the two, which is not older than `SAME_STEPS` or still on
    /// its way: `is_done` says whether what was told up to a step is done. What comes on top of a standing adds up: then
    /// only the steps count.
    pub(super) fn has(&self, numbers: &Numbers, is_done: impl FnOnce(u64) -> bool) -> bool {
        let count = self.count.load(Relaxed);
        let (pair, what) = Self::sums(numbers);
        let last = (count.saturating_sub(N)..count).rev().map(|at| self.all[at % N].get());
        last.into_iter().find(|own| own.0 == pair).is_some_and(|own| {
            let is_new = numbers[lacks::STEP] - own.2 < SAME_STEPS;
            own.1 == what && (is_new || !Said::of(numbers).is_more && !is_done(own.2))
        })
    }

    /// It is told.
    pub(super) fn add(&self, numbers: &Numbers) {
        let (pair, what) = Self::sums(numbers);
        let at = self.count.fetch_add(1, Relaxed);
        self.all[at % N].set((pair, what, numbers[lacks::STEP]));
    }

    /// Whom it is about, and what it says, each as one number.
    fn sums(&[who, faction, standing, rest, marks, ..]: &Numbers) -> (u64, u64) {
        (lockstep::seed(DOMAIN, who, faction, 0, 0, 0), lockstep::seed(DOMAIN, standing, rest, marks, 0, 0))
    }

    /// Nothing.
    fn clear(&self) {
        self.count.store(0, Relaxed);
    }
}

/// What is left of such a standing: how it is now, how fast it fades and after how long. None: nothing, and there is nothing to tell.
pub(super) fn left_of(said: Option<(f32, f32, f64)>) -> Option<Said> {
    let (value, fades, rest) = said?;
    let change = Change::Set(value.clamp(-1.0, 1.0), fades, rest.max(0.0));
    Some(Said { change, reason: 0, is_silent: false, is_more: false })
}

/// The runtime IDs of people only this PC has, with the names of the factions X4 set something about.
static STRANGE: Opens<WAITING> = Opens::new();
/// See `LATER`.
static IS_LATER: AtomicBool = AtomicBool::new(true);
/// Such pairs all PCs have the person of by now,
static CAUGHT: AtomicU64 = AtomicU64::new(0);
/// and those there was no room for.
static NO_ROOM: AtomicU64 = AtomicU64::new(0);

/// What this PC told.
static LATEST: Told<LATELY> = Told::new();
/// What this PC has done.
static DID: Did<CHANGES> = Did::new();

/// Standings this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Left to the owner of the sector.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Not told, for it is so, or on its way.
static SO: AtomicU64 = AtomicU64::new(0);
/// Of somebody only this PC has: X4 changes it here at once.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// No room among the records: no PC does it.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Changed on another thread, where nobody knows whose work it is.
static OTHER_THREAD: AtomicU64 = AtomicU64::new(0);
/// Records done, the same on every PC,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and of these, those whose ship has nobody who thinks for it, or whose faction is not here.
static NOBODY: AtomicU64 = AtomicU64::new(0);
/// Records whose ship was gone.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Another PC could not do what this one did. More than 0: the PCs are apart.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Counts of hits forgotten.
static SETTLED: AtomicU64 = AtomicU64::new(0);
/// Ships whose attackers were forgotten. Not equal: each PC had its own.
static CALM: AtomicU64 = AtomicU64::new(0);
/// Made of every record done: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Changes this PC or another one could not do.
pub(super) fn lost() -> u64 {
    MISSING.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    MISSING.store(0, Relaxed);
    LATEST.clear();
    DID.clear();
    ahead::forget();
    SUM.store(0, Relaxed);
    STRANGE.clear();
    let mut text = [0; 4];
    let length = net::environment_variable(LATER, &mut text);
    IS_LATER.store(!(length == 1 && text[0] == b'0'), Relaxed);
}

/// X4 sets or ends here alone what `person` thinks of `faction`, for nobody else has the person. Who flies a ship of the mass traffic
/// or of a highway's tunnel is not kept: the others never get that one, and the places would be full of them in a long fight.
fn keep(person: Address, faction: Address) {
    let is_nobodys =
        |ship: Address| craft::ends_here(ship) || pilot::is_ship(ship) && craft::is_tunnels(ship);
    if led_by(person).is_some_and(is_nobodys) {
        return;
    }
    let runtime = person.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let Some(own) = values::name_hash(faction).map(|faction| [runtime, faction]) else { return };
    if !STRANGE.has(own) && !STRANGE.add(own) {
        count(&NO_ROOM);
    }
}

/// This PC, before its message: what is left of such a standing is told when all PCs have the person, and forgotten when the person
/// is gone or nothing is left.
pub(super) fn tell_named() {
    let mut place = 0;
    while let Some([runtime, whom]) = STRANGE.at(place) {
        let person = registry::find(runtime).map(Address::of).filter(|&own| !registry::is_dead(own));
        let said = person.zip(named(whom)).zip(ahead::now()).and_then(|((person, faction), now)| {
            left_of(ahead::said(person.offset(STORE).load_plain::<Address>(), faction, now)).zip(Some(person))
        });
        if let Some((said, person)) = said {
            let Some(name) = name_of(person) else {
                place += 1; // still nobody else's
                continue;
            };
            let mut numbers = said.numbers(name, whom, gate::tick());
            numbers[MARKS] |= LATE;
            if IS_LATER.load(Relaxed) {
                if records::free() <= SPARE || !records::tell(records::STANDING, &numbers) {
                    break; // in the next step, then
                }
                LATEST.add(&numbers);
            }
            count(&CAUGHT);
        }
        STRANGE.remove([runtime, whom]); // the last one stands at its place now
    }
}

/// The function of `object` in the slot `slot` of its class.
fn of_class<F: CFn>(object: Address, slot: Slot) -> F {
    let own = object.load_plain::<Address>().offset(slot.offset()).load_plain::<Address>();
    own.as_c_fn::<F>().expect("sector_owner: an object's class")
}

/// What `find` finds of `object`; None: nothing.
fn found(find: ThinkerFn, object: Address) -> Option<Address> {
    let mut own = Address::NULL;
    find(object, &mut own);
    Some(own).filter(|own| !own.is_null())
}

/// The person who thinks for `object`: a ship's pilot, a station's manager.
fn thinker(object: Address) -> Option<Address> {
    found(of_class::<ThinkerFn>(object, THINKER), object).filter(|&person| person != object)
}

/// The ship or station `person` flies or leads; None: nothing.
fn led_by(person: Address) -> Option<Address> {
    let leads = image::address(LEADS.0).as_c_fn::<ThinkerFn>().expect("sector_owner: what a person leads");
    found(leads, person).filter(|&own| thinker(own) == Some(person))
}

/// How every PC finds `person`: by the key of what they fly or lead, else by their own.
fn name_of(person: Address) -> Option<(u64, bool)> {
    let key = |object: Address| key_for_all(object).map(|(key, _)| key);
    match led_by(person) {
        Some(own) => key(own).map(|key| (key, false)),
        None => key(person).map(|key| (key, true)),
    }
}

/// X4 sets what `person` thinks of `faction`.
pub(super) extern "C" fn on_set(
    person: Address,
    faction: Address,
    value: f32,
    reason: u32,
    fades: f32,
    rest: f64,
    is_silent: u8,
    is_more: u8,
) {
    let said = Said {
        change: Change::Set(value, fades, rest),
        reason,
        is_silent: is_silent != 0,
        is_more: is_more != 0,
    };
    if !is_held(person, faction, said) {
        here(person, faction, said);
    }
}

/// X4 ends it.
pub(super) extern "C" fn on_over(person: Address, faction: Address) {
    if !is_held(person, faction, Said::OVER) {
        here(person, faction, Said::OVER);
    }
}

/// X4's own, at once on this PC (`minds`).
fn here(person: Address, faction: Address, said: Said) {
    let [_, _, what, rest, marks, ..] = said.numbers((0, false), 0, 0);
    let asked = lockstep::seed(DOMAIN, what, rest, marks, 0, 0);
    let does = || ahead::on_x4s(person, || x4s(person, faction, said));
    minds::around((person, faction), asked, || name_of(person), does);
}

/// X4's own.
fn x4s(person: Address, faction: Address, said: Said) {
    match said.change {
        Change::Set(value, fades, rest) => sites::original::<SetFn>(Site::Standing)(
            person,
            faction,
            value,
            said.reason,
            fades,
            rest,
            u8::from(said.is_silent),
            u8::from(said.is_more),
        ),
        Change::Over => sites::original::<OverFn>(Site::StandingOver)(person, faction),
    }
}

/// Whose work it is that changes what somebody thinks who is in a sector of `theirs`: `work` says so, but for what X4 does by itself
/// (`has_script`: none of a ship or a mission runs) outside every sector's Move. No `theirs`: nobody can tell the others who it is.
pub(super) fn of_whom(
    work: Option<Decides>,
    has_script: bool,
    theirs: impl FnOnce() -> Option<Decides>,
) -> Option<Decides> {
    match work {
        Some(Decides::Everyone) if !has_script => theirs().or(work),
        _ => work,
    }
}

/// The same for `person` and `faction`, now. For whom nobody else has X4 does it here alone, and the pair is kept.
fn whose_work(person: Address, faction: Address) -> Option<Decides> {
    let work = work();
    let theirs = || {
        let whose = decides(local::sector_key(person.value()));
        let is_known = name_of(person).is_some();
        if !is_known && whose == Decides::Here {
            keep(person, faction);
        }
        is_known.then_some(whose)
    };
    let whose = of_whom(work, script_rng::running().is_some(), theirs);
    if whose == work {
        return work;
    }
    if minds::are_told(whose == Some(Decides::Here)) { whose } else { work }
}

/// True: X4 does nothing now.
fn is_held(person: Address, faction: Address, said: Said) -> bool {
    if !super::requested() || gate::boot_phase() != 3 || leave::is_everybodys() {
        return false;
    }
    if !gate::on_frame_thread() {
        count(&OTHER_THREAD);
        return false;
    }
    match is_told(whose_work(person, faction)) {
        None => false,
        Some(false) => {
            count(&LEFT);
            true
        }
        Some(true) => ahead::now().is_some_and(|now| is_kept(person, faction, said, now)),
    }
}

/// This PC decides for the sector whose work this is. True: X4 does nothing now.
fn is_kept(person: Address, faction: Address, said: Said, now: f64) -> bool {
    let own = ahead::said(person.offset(STORE).load_plain::<Address>(), faction, now);
    let thinks = of_class::<ThinksFn>(person, THINKS)(person, faction, now);
    let change = match said.change {
        // There is nothing to end. X4 may still ask whoever leads this person.
        Change::Over if own.is_none() => return false,
        Change::Over => Change::Over,
        Change::Set(value, fades, rest) => {
            let value = if said.is_more { value + thinks } else { value };
            if is_same((value, fades, rest), thinks, own) {
                count(&SO);
                return true;
            }
            Change::Set(value.clamp(-1.0, 1.0), fades, rest)
        }
    };
    let Some(name) = name_of(person) else {
        count(&STRANGERS);
        keep(person, faction);
        return false;
    };
    let numbers = values::name_hash(faction).map(|faction| said.numbers(name, faction, gate::tick()));
    if numbers.is_some_and(|numbers| LATEST.has(&numbers, records::are_done_to)) {
        count(&SO);
        return true;
    }
    let told = numbers.filter(|_| records::free() > SPARE);
    let Some(numbers) = told.filter(|numbers| records::tell(records::STANDING, numbers)) else {
        count(&UNSENT);
        return true;
    };
    count(&TOLD);
    LATEST.add(&numbers);
    if matches!(script_rng::running(), Some(Running::Ship(_))) {
        ahead::sees(person, faction, change, now);
    }
    true
}

/// Every PC: do the record.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    if slot == view_points::local_slot_now() {
        ahead::is_over(numbers[lacks::STEP]);
    }
    let Some(object) = lacks::object(&DID, (slot, kind, numbers), [&GONE, &MISSING]) else {
        return;
    };
    count(&DONE);
    let [who, faction, standing, rest, marks, ..] = *numbers;
    let what = lockstep::seed(DOMAIN, who, faction, standing, rest, marks);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), what, 0, 0, 0), Relaxed);
    let person = if marks & PERSON != 0 { Some(object) } else { thinker(object) };
    match person.zip(named(faction)) {
        Some((person, faction)) => {
            if marks & LATE != 0 {
                ahead::wipe(person, faction);
            }
            x4s(person, faction, Said::of(numbers));
        }
        None => count(&NOBODY),
    }
}

/// Every PC, in the same step: the ship at `object` forgets how many attack it. Whether that is new on this PC.
pub(super) fn uncount(object: Address) -> bool {
    let is_new = pilot::is_ship(object) && object.offset(ATTACKERS).load_plain::<f32>() != 0.0;
    if is_new {
        // As X4 makes a ship.
        object.offset(ATTACKERS).store_plain::<f32>(0.0);
        object.offset(ATTACKERS_SINCE).store_plain::<f64>(0.0);
    }
    is_new
}

/// Every PC, in the same step: `object` is a ship or a station that is everybody's again. Its people forget who hit
/// them how often, and it how many attack it.
pub(super) fn settle(object: Address) {
    if uncount(object) {
        count(&CALM);
    }
    if !pilot::has_posts(object) {
        return;
    }
    for (_, person) in pilot::posts(object) {
        let hits = person.offset(HITS);
        let store = hits.load_plain::<Address>();
        if !store.is_null() {
            hits.store_plain::<Address>(Address::NULL);
            ahead::end(store);
            count(&SETTLED);
        }
    }
}

/// The part of the `PERF_REST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_st_told", &TOLD),
        ("sown_st_left", &LEFT),
        ("sown_st_so", &SO),
        ("sown_st_strangers", &STRANGERS),
        ("sown_st_unsent", &UNSENT),
        ("sown_st_thread", &OTHER_THREAD),
        ("sown_st_ahead", &ahead::MADE),
        ("sown_st_later", &ahead::LATER),
        ("sown_st_done", &DONE),
        ("sown_st_nobody", &NOBODY),
        ("sown_st_gone", &GONE),
        ("sown_st_missing", &MISSING),
        ("sown_st_settled", &SETTLED),
        ("sown_st_calm", &CALM),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_st_sum", SUM.load(Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_st_caught", CAUGHT.load(Relaxed)).u64("sown_st_waits", STRANGE.many());
    row.u64("sown_st_noroom", NO_ROOM.load(Relaxed));
}

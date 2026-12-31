//! A station's modules that were shot to pieces are taken away and built anew: the station's engineer finds them and gives
//! the build storage a task with the plan the station has. Its script runs in the sector's owner alone, so only there the
//! storage had that task and asked for wares, and only there the module stood again.
//! So the owner tells it (`records`): the storage and the station. X4's action finds no storage, and does nothing. In the
//! step of the record every PC, the owner too, runs the same action of X4's with the plan its own station has. The task's
//! number comes from the list all PCs share, and `built` tells how the building goes on. That a module is a wreck all PCs
//! know: they let it die in one step (`leave`).
//! A mission's script that has a station built runs on every PC, and X4 does it as it always did. So it does for a station
//! only this PC has. Told is what the engineer asks for: the whole plan of the station, without a price. Anything else is
//! refused and counted: then nobody gives the task, and the engineer asks again.
//!
//! A NEW STATION, AND A NEW MODULE, NEEDS A PLAN FIRST. A mission script asks X4 to lay one out and waits for the event that has it.
//! X4 lays it out at once (determinism/threads/area_jobs), and tells the script a step later, in the name of the station. In an
//! owned sector that was taken for something that came out of the sector: the owner told it with the next turn, and a plan is
//! nothing an event can carry. So every PC's script heard that there was none. MEASURED in the last saves of near18-long and
//! near19-save: 21 of 24 and 28 of 31 stations founded in the game had no plan and were never built, on both PCs, and none of 11 in
//! two games without owners. A faction counts such a station for nothing and founded two more every other minute. The same event
//! brings what the factions add to their stations, and the player's own headquarters in the stories.
//! A script that every PC runs asks, in the same step, for a station all have, and X4 lays out the same plan on each: all 946 plans
//! of near18-long were alike on both PCs, to the numbers of their modules (MEASURED). So each PC hears of its own plan at once
//! (`is_laid_out`), and nothing is sent. `sown_ex_plans` counts them, once for each script that hears it: above 0 says that this
//! stands. `sown_ex_plans_sum` is made of the stations, the steps and how many modules each plan has: both the same on every PC.
//! `sown_ex_plans_none`: X4 found no way to lay it out.
//! Not covered: a ship's script that asks, which would run on one PC alone. None of X4's does.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::add_build_to_expand_station_action::proposed as action;
use x4::data::construction_sequence::proposed as sequence;
use x4::data::script_ask::proposed::function::STATION;
use x4::data::script_event_record::proposed::CONSTRUCTION_SEQUENCE_CREATED as LAID_OUT;
use x4::data::{container, script_event_handler, value};
use x4::{Address, Row, gate, guard, registry, require};

use super::commands::{Runs, runs};
use super::events::{FIRST, count, thing};
use super::gives::{ExecuteFn, key_at, seen, task_for};
use super::records::{self, Numbers};
use super::values::{Fresh, VALUE};
use super::yards::NO_KEY;
use super::{Decides, built, decides, lacks, leave, local};
use crate::determinism::attention::view_points;
use crate::players::factions::faction_present;

/// X4's question for a station: the expression, where the answer goes, the frame and two more.
type AskFn = extern "C" fn(usize, Address, usize, usize, usize) -> usize;
/// The plan of a station, 0: it has none.
type PlanFn = extern "C" fn(Address) -> Address;
/// Two plans: a byte, whether they are the same.
type SameFn = extern "C" fn(Address, Address) -> u8;

/// Words of a plan.
const PLAN: usize = sequence::SIZE as usize / 8;
/// Words before it in what a script's value holds.
const BEFORE: usize = sequence::IN_VALUE as usize / 8;

/// What a script's value of a plan holds, made here: it reads the station's own list of modules, and X4 copies it from there.
/// Nobody but us holds it, so X4 never lets it go.
#[repr(C, align(16))]
pub(super) struct Held([u64; BEFORE + PLAN]);

impl Held {
    /// The plan of these words.
    pub(super) fn new(plan: [u64; PLAN]) -> Self {
        let mut own = [0; BEFORE + PLAN];
        own[0] = 1; // its one holder
        own[BEFORE..].copy_from_slice(&plan);
        Self(own)
    }

    /// Where it is.
    pub(super) fn at(&self) -> Address {
        Address::new(self.0.as_ptr().expose_provenance())
    }
}

/// The numbers of the record for the station with the key `station` and its build storage, whose plan has `modules`, told in
/// step `tick`.
pub(super) fn told(station: u64, storage: u64, modules: u64, tick: u64) -> Numbers {
    [station, storage, station | NO_KEY, modules | NO_KEY, 0, 0, 0, tick]
}

/// The action that runs now is a record's.
static DOING: AtomicBool = AtomicBool::new(false);
/// The tasks this PC has given for a record: the station, the step it was told in.
static DID: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();

/// Tasks this PC's scripts asked for and told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Records done, on every PC the same;
static DONE: AtomicU64 = AtomicU64::new(0);
/// tasks they gave, on every PC the same;
static MADE: AtomicU64 = AtomicU64::new(0);
/// X4 gave none, on every PC the same.
static VOID: AtomicU64 = AtomicU64::new(0);
/// Every task given: its number and how many modules its plan has, on every PC the same.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Asked for again while the first was on its way: not told.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Tasks scripts of all PCs gave for a station in an owned sector: the same on every PC.
static INWARD: AtomicU64 = AtomicU64::new(0);
/// Tasks for a station only this PC knows: X4 gave them.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Tasks that are not for the station's own plan, or have a price: nobody gave them.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// The station or the storage was not there in the record's step; one PC alone says so by `lacks`.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// The station had another plan in the record's step than when it was told: nobody gave the task. By `lacks` too.
static CHANGED: AtomicU64 = AtomicU64::new(0);
/// Another PC lacks what this one has given a task, or has another plan for it. More than 0: out of step.
static APART: AtomicU64 = AtomicU64::new(0);
/// Plans X4 laid out for a script of every PC that were heard of at once, on every PC the same: see the file's head,
static PLANS: AtomicU64 = AtomicU64::new(0);
/// those of them without a module,
static PLANS_NONE: AtomicU64 = AtomicU64::new(0);
/// and which ones, when, and how large.
static PLANS_SUM: AtomicU64 = AtomicU64::new(0);

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    APART.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    DOING.store(false, Relaxed);
    DID.clear();
    APART.store(0, Relaxed);
    PLANS_SUM.store(0, Relaxed);
}

/// X4's functions are those we know.
pub(super) fn known() -> bool {
    [&action::function::EXECUTE, &STATION, &sequence::function::IS_SAME].into_iter().all(require::pin_ok)
}

/// The plan of the station at `station`; None: it has none.
fn plan_of(station: Address) -> Option<Address> {
    let slot = station.load_plain::<Address>().offset(container::slot::PLANNED_SEQUENCE.offset());
    let own = slot.load_plain::<Address>().as_c_fn::<PlanFn>()?;
    Some(own(station)).filter(|plan| !plan.is_null())
}

/// How many modules `plan` has.
fn modules(plan: [u64; PLAN]) -> u64 {
    (plan[1] - plan[0]) / 8
}

/// How many modules the plan in the script's value at `at` has; 0: there is none in it.
pub(super) fn modules_in(at: Address) -> u64 {
    let [kind, held] = at.load_plain::<[u64; 2]>();
    if kind as u32 != value::proposed::TYPE_CONSTRUCTION_SEQUENCE || held == 0 {
        return 0;
    }
    modules(Address::new(held as usize).offset(sequence::IN_VALUE as usize).load_plain())
}

/// The script `handler` is about to hear of a plan X4 has laid out for a station that all PCs have: each hears of its own one
/// at once. See the file's head.
pub(super) fn is_laid_out(handler: Address) -> bool {
    if handler.offset(script_event_handler::EVENT_ID).read::<u32>() != Some(LAID_OUT) {
        return false;
    }
    let Some(station) = thing(handler).and_then(leave::key_told) else {
        return false;
    };
    let modules = modules_in(handler.offset(FIRST + VALUE));
    count(&PLANS);
    PLANS_NONE.fetch_add((modules == 0).into(), Relaxed);
    PLANS_SUM.store(built::more(PLANS_SUM.load(Relaxed), station, gate::tick(), modules), Relaxed);
    true
}

/// `plan` has as many modules as the record `numbers` says.
pub(super) fn is_told(plan: [u64; PLAN], numbers: &Numbers) -> bool {
    modules(plan) | NO_KEY == numbers[3]
}

/// X4's action asks for the build storage. It finds none when the task is told, or is not this PC's to give.
pub(super) extern "C" fn on_station(
    expression: usize,
    to: Address,
    frame: usize,
    more: usize,
    last: usize,
) -> usize {
    let answer = STATION.as_c_fn::<AskFn>()(expression, to, frame, more, last);
    let storage = to.load_plain::<Address>();
    if super::requested()
        && !storage.is_null()
        && !DOING.load(Relaxed)
        && is_not_x4s(Address::new(expression - action::STATION), frame, storage)
    {
        to.store_plain::<Address>(Address::NULL);
    }
    answer
}

/// See `on_station`: the script's action `own` in `frame` gives `storage` a task.
fn is_not_x4s(own: Address, frame: usize, storage: Address) -> bool {
    match runs() {
        Runs::Elsewhere => return true, // the owner's script tells it
        Runs::Everyone => {
            if decides(local::sector_key(storage.value())) != Decides::Everyone {
                count(&INWARD);
            }
            return false;
        }
        Runs::Here => {}
    }
    let station = seen(own.offset(action::OBJECT), frame, |kind, held| {
        Some(held).filter(|_| kind == value::TYPE_COMPONENT)
    });
    let keys = station.and_then(leave::key_of).zip(key_at(storage));
    let Some((keys, station)) = keys.zip(station.and_then(registry::find)) else {
        count(&STRANGERS);
        return false;
    };
    count(if records::are_about(keys.0 | NO_KEY) {
        &LATE
    } else if tell(own, frame, Address::of(station), keys).is_some() {
        &TOLD
    } else {
        &REFUSED
    });
    true
}

/// Tell that the action `own` gives the storage a task for `station`, by their keys, the station's first; None: that can
/// not be told.
fn tell(own: Address, frame: usize, station: Address, (key, storage): (u64, u64)) -> Option<()> {
    let is_given = |at: usize| own.offset(at).load_plain::<u32>() != 0;
    if [action::BOOKMARK, action::PRICE].into_iter().any(is_given) {
        return None;
    }
    let plan = plan_of(station)?;
    let is_same = sequence::function::IS_SAME.as_c_fn::<SameFn>();
    seen(own.offset(action::PLAN), frame, |kind, held| {
        let asked = Address::new(held as usize).offset(sequence::IN_VALUE as usize);
        (kind == value::proposed::TYPE_CONSTRUCTION_SEQUENCE && held != 0 && is_same(asked, plan) != 0)
            .then_some(())
    })?;
    let modules = modules(plan.load_plain());
    records::tell(records::EXPAND, &told(key, storage, modules, gate::tick())).then_some(())
}

/// X4's action, with values in the places of a script's expressions.
#[repr(C, align(16))]
struct Action([u64; action::SIZE as usize / 8]);

impl Action {
    /// The place at `at` holds `held` of type `kind`.
    fn put(&mut self, at: usize, kind: u32, held: u64) {
        self.0[at / 8] = u64::from(kind);
        self.0[at / 8 + 1] = held;
    }
}

/// Every PC, in the record's step: the storage is given the task.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    let [key, storage_key, ..] = *numbers;
    let tick = numbers[lacks::STEP];
    if lacks::is_lacking(numbers) {
        if DID.has(lacks::what(slot, numbers), tick) {
            count(&APART);
        }
        return;
    }
    count(&DONE);
    let Some((station, storage)) = leave::here(key).zip(leave::here(storage_key)) else {
        lacks::tell(kind, (slot, numbers), slot == view_points::local_slot_now());
        return count(&MISSING);
    };
    // On the way a plan may change for all PCs: a player builds on. Then nobody gives the task, and the engineer asks
    // again. When this PC alone has another plan, the others hear of it, also when its own script asked: no turn cures that.
    let plan = plan_of(station).map(|plan| plan.load_plain::<[u64; PLAN]>());
    let Some(plan) = plan.filter(|&plan| is_told(plan, numbers)) else {
        lacks::tell(kind, (slot, numbers), false);
        return count(&CHANGED);
    };
    DID.add_to(lacks::what(slot, numbers), tick, station);
    let held = Held::new(plan);
    let runtime = leave::runtime_of(key);
    let mut own = Action([0; action::SIZE as usize / 8]);
    own.put(action::STATION, value::TYPE_COMPONENT, leave::runtime_of(storage_key));
    own.put(action::OBJECT, value::TYPE_COMPONENT, runtime);
    own.put(action::PLAN, value::proposed::TYPE_CONSTRUCTION_SEQUENCE, held.at().value() as u64);
    let before = task_for(storage, runtime);
    let execute = || {
        let mut frame = Fresh::new(); // X4 only asks it for its name, for a line in its log
        let at = Address::new(own.0.as_ptr().expose_provenance());
        action::function::EXECUTE.as_c_fn::<ExecuteFn>()(at, 0, frame.at());
        0
    };
    DOING.store(true, Relaxed);
    // What stands in a player's own company is built as that player's, as its script does it.
    let is_players = faction_present::sim_enter(Opaque::of_value(station.value()));
    guard::finally(
        || built::with_word(key, tick, execute),
        || {
            if is_players {
                faction_present::sim_leave();
            }
            DOING.store(false, Relaxed);
        },
    );
    let after = task_for(storage, runtime);
    count(if after == before { &VOID } else { &MADE });
    SUM.store(built::more(SUM.load(Relaxed), key, after, modules(plan)), Relaxed);
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ex_told", TOLD.load(Relaxed));
    row.u64("sown_ex_done", DONE.load(Relaxed));
    row.u64("sown_ex_made", MADE.load(Relaxed));
    row.u64("sown_ex_void", VOID.load(Relaxed));
    row.hex64("sown_ex_sum", SUM.load(Relaxed));
    row.u64("sown_ex_late", LATE.load(Relaxed));
    row.u64("sown_ex_inward", INWARD.load(Relaxed));
    row.u64("sown_ex_strangers", STRANGERS.load(Relaxed));
    row.u64("sown_ex_refused", REFUSED.load(Relaxed));
    row.u64("sown_ex_missing", MISSING.load(Relaxed));
    row.u64("sown_ex_changed", CHANGED.load(Relaxed));
    row.u64("sown_ex_apart", APART.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_ex_plans", PLANS.load(Relaxed));
    row.u64("sown_ex_plans_none", PLANS_NONE.load(Relaxed));
    row.hex64("sown_ex_plans_sum", PLANS_SUM.load(Relaxed));
}

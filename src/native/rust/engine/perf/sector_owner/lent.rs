//! Tables a mission script lends a ship. A faction's mission script plans where mines and towers go: a table with the
//! places, how often somebody tried and how often it worked. It sends the table itself to a ship, whose script takes a
//! place, puts it last and counts, in the very table the mission script reads. In an owned sector the ship's script
//! runs on the owner's PC alone, so there alone the plan went on (MEASURED in the saves of s58-long and s58-fly: 18
//! tries on one PC and 17 on the other, 8 and 7). And when the ship told its mission script 'laid' or 'done' with the
//! table, the others heard 'nothing': no value of a table can be told (`values`).
//!
//! - A NAME: every PC runs mission scripts, so each knows which ship was lent which table: that ship's key names it.
//!   What a ship had before the first step with owners is looked up in its script's variables, which are everybody's
//!   then, and in its orders: a ship on its way to its place has the table there alone. MEASURED in the saves of
//!   near18-long: three ships of the busy save had, nobody knew their tables, and one of them stood at 21 tries on one
//!   PC and 26 on the other. `sown_le_ordered` counts those found in an order. A table two ships have goes by the lower
//!   key, for a PC that joined found them in an order of its own.
//! - THE CHANGE: when the ship's script has run for its sector's owner, its changes are taken back and told
//!   (`records`): so many tries, so many successes, so many places put last. In the record's step every PC makes them,
//!   the owner too. The script waits a second and more before it looks at the table again.
//! - THE TABLE ITSELF goes by its name when a value is told, and with the orders of a ship that is handed over
//!   (`sown_or_plans`).
//!
//! Only this kind of table is known. X4 has other scripts of ships that write into things of a mission script or of
//! another ship by a plain assignment: listed in our notes, not covered.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::value::proposed::function::SCRIPT_VALUE_RELEASE;
use x4::data::value_table_node::proposed as node;
use x4::data::{ai_script_context, value, value_list, value_text};
use x4::{Address, Cell, Row, gate, lockstep};

use super::events::count;
use super::hangs::ship_over;
use super::records::{self, Numbers};
use super::values::{self, Fresh, VALUE};
use super::{Decides, decides, gives, leave, local, news, orders, pilot};
use crate::determinism::scripts::md::script_rng::{self, Running};

/// Ships that have a table at one time, at most: X4 gives them to a faction's few ships that lay mines and towers.
const MOST: usize = 256;
/// Records that stay free for the ships and the sectors themselves.
const SPARE: usize = 256;
/// What such a table has.
const NAMES: [&[u8]; 3] = [b"$AttemptCount", b"$SuccessCount", b"$PositionsField"];
/// The three values of a signal, in X4's event of it: where each stands says a pointer.
pub(super) const OF_EVENT: [usize; 3] = [0x18, 0x20, 0x28];
/// The anchor of a script's named variables, in the script: X4's tree of them, by the hash of the name.
pub(super) const VARIABLES: usize = 0xe0;
/// The value in a node of it.
pub(super) const VARIABLE: usize = 0x48;
/// The random word's domain of `SUM`, "X4LLENT ".
const DOMAIN: u64 = 0x5834_4c4c_454e_5420;

/// A value is held once less: the value.
type ReleaseFn = extern "C" fn(Address);

/// What a ship's script changed in its table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Change {
    /// Tries more.
    pub(super) tries: u32,
    /// Successes more.
    pub(super) successes: u32,
    /// Places put last.
    pub(super) turned: u32,
}

impl Change {
    /// As one number of a record.
    pub(super) fn word(self) -> u64 {
        u64::from(self.tries as u16) | u64::from(self.successes as u16) << 16 | u64::from(self.turned) << 32
    }

    /// See `word`.
    pub(super) fn of(word: u64) -> Self {
        let half = |at: u32| u32::from((word >> at) as u16);
        Self { tries: half(0), successes: half(16), turned: (word >> 32) as u32 }
    }
}

/// A table's three values, where they stand.
#[derive(Clone, Copy)]
pub(super) struct Plan {
    /// The tries, a whole number,
    tries: Address,
    /// the successes, another,
    successes: Address,
    /// and the list of places.
    places: Address,
}

/// What stood in a table: the tries, the successes, and which place was first.
pub(super) type Stood = (u64, u64, Option<u64>);

impl Plan {
    /// The table at `own`; None: it is of another kind.
    pub(super) fn of(own: Address) -> Option<Self> {
        let mut found = [Address::NULL; 3];
        for at in gives::nodes(own) {
            let [kind, text] = at.offset(node::KEY).load_plain::<[u64; 2]>();
            if !matches!(kind as u32, value::proposed::TYPE_TEXT | value::proposed::TYPE_TEXT_OTHER) {
                continue;
            }
            let Some(name) = values::letters(Address::new(text as usize), value_text::proposed::TEXT) else {
                continue;
            };
            if let Some(i) = NAMES.iter().position(|own| *own == name.bytes()) {
                found[i] = at.offset(node::HELD);
            }
        }
        let [tries, successes, places] = found;
        let is = |at: Address, kind: u32| !at.is_null() && at.load_plain::<u32>() == kind;
        let whole = is(tries, value::proposed::TYPE_INTEGER) && is(successes, value::proposed::TYPE_INTEGER);
        (whole && is(places, value::proposed::TYPE_LIST)).then_some(Self { tries, successes, places })
    }

    /// The places: the first, and how many.
    fn list(&self) -> (Address, usize) {
        let list = Address::new(held(self.places) as usize);
        let [first, last] = list.offset(value_list::proposed::VALUES).load_plain::<[usize; 2]>();
        (Address::new(first), last.saturating_sub(first) / VALUE)
    }

    /// What holds the place `i`.
    fn place(&self, i: usize) -> u64 {
        held(self.list().0.offset(i * VALUE))
    }

    /// What stands there now.
    pub(super) fn stands(&self) -> Stood {
        let first = Some(0).filter(|_| self.list().1 > 0).map(|i| self.place(i));
        (held(self.tries), held(self.successes), first)
    }

    /// What was changed since `before` stood there; None: something else than a try, a success and a place put last.
    pub(super) fn since(&self, before: Stood) -> Option<Change> {
        let (_, count) = self.list();
        let at = match before.2 {
            Some(first) => (0..count).find(|&i| self.place(i) == first)?,
            None if count == 0 => 0,
            None => return None,
        };
        let more = |now: u64, before: u64| u16::try_from(now.checked_sub(before)?).ok().map(u32::from);
        Some(Change {
            tries: more(held(self.tries), before.0)?,
            successes: more(held(self.successes), before.1)?,
            turned: if at == 0 { 0 } else { (count - at) as u32 },
        })
    }

    /// `turned` places go from the front to the end.
    fn turn(&self, turned: usize) {
        let (first, count) = self.list();
        for _ in 0..if count == 0 { 0 } else { turned % count } {
            let own = first.load_plain::<[u64; 2]>();
            for i in 1..count {
                let next = first.offset(i * VALUE).load_plain::<[u64; 2]>();
                first.offset((i - 1) * VALUE).store_plain::<[u64; 2]>(next);
            }
            first.offset((count - 1) * VALUE).store_plain::<[u64; 2]>(own);
        }
    }

    /// Make `change`.
    pub(super) fn make(&self, change: Change) {
        for (at, more) in [(self.tries, change.tries), (self.successes, change.successes)] {
            let number = at.offset(value::SCRIPT_VALUE_PAYLOAD);
            number.store_plain::<u64>(number.load_plain::<u64>().wrapping_add(more.into()));
        }
        self.turn(change.turned as usize);
    }

    /// Take `change` back.
    pub(super) fn undo(&self, change: Change) {
        for (at, more) in [(self.tries, change.tries), (self.successes, change.successes)] {
            let number = at.offset(value::SCRIPT_VALUE_PAYLOAD);
            number.store_plain::<u64>(number.load_plain::<u64>().wrapping_sub(more.into()));
        }
        let (_, count) = self.list();
        if count > 0 {
            self.turn(count - change.turned as usize % count);
        }
    }
}

/// What the value at `at` holds.
fn held(at: Address) -> u64 {
    at.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>()
}

/// Which ship has which table: the ship's key, 0: none; the table, which is held as X4 holds it. On the frame thread, the
/// same on every PC.
static LENT: [Cell<(u64, usize)>; MOST] = [const { Cell::new((0, 0)) }; MOST];
/// Places of `LENT` that were ever used in this session.
static USED: AtomicUsize = AtomicUsize::new(0);
/// Whether the ships' scripts were looked through: 0, or 1.
static LOOKED: AtomicUsize = AtomicUsize::new(0);
/// The script that runs now for its sector's owner: its scope, 0: none; its ship; its table; what stood there.
static RUNS: Cell<(usize, u64, usize, Stood)> = Cell::new((0, 0, 0, (0, 0, None)));

/// Tables lent.
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// Tables found in the scripts' variables at the beginning.
static FOUND: AtomicU64 = AtomicU64::new(0);
/// Tables found then in the orders of ships whose scripts have none.
static ORDERED: AtomicU64 = AtomicU64::new(0);
/// Scripts looked through for them.
static SCRIPTS: AtomicU64 = AtomicU64::new(0);
/// Ships whose table found no room in the list.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Changes told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Changes with no room among the records: no PC makes them.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Changes of another kind: they stay on the owner's PC. More than 0: the PCs are apart.
static OTHERS: AtomicU64 = AtomicU64::new(0);
/// Records done, the same on every PC.
static DONE: AtomicU64 = AtomicU64::new(0);
/// Records about a ship without a table here. More than 0: the PCs are apart.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Made of every record done: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// The list, as far as it is used.
fn lent() -> &'static [Cell<(u64, usize)>] {
    &LENT[..USED.load(Relaxed).min(MOST)]
}

/// The table of the ship with the key `ship`.
fn table_of(ship: u64) -> Option<Address> {
    lent().iter().map(Cell::get).find(|own| own.0 == ship).map(|own| Address::new(own.1))
}

/// The name of the table at `own`: the lowest key of a ship it was lent to.
pub(super) fn name_of(own: Address) -> Option<u64> {
    lent().iter().map(Cell::get).filter(|lent| lent.0 != 0 && lent.1 == own.value()).map(|lent| lent.0).min()
}

/// The table with that name, held once more for the value it goes into; 0: none.
pub(super) fn hold(name: u64) -> u64 {
    table_of(name).filter(|_| name != 0).map_or(0, |own| {
        once_more(own);
        own.value() as u64
    })
}

/// One more holds the table at `own`.
fn once_more(own: Address) {
    own.store_plain::<u32>(own.load_plain::<u32>() + 1);
}

/// The ship with the key `ship` has the table at `own` now, on every PC.
pub(super) fn lend(ship: u64, own: Address) {
    let place = |is: &dyn Fn(u64) -> bool| lent().iter().find(|lent| is(lent.get().0));
    let next = || {
        let used = USED.load(Relaxed);
        LENT.get(used).inspect(|_| USED.store(used + 1, Relaxed))
    };
    let gone = |own: u64| own == 0 || leave::here(own).is_none();
    let Some(place) = place(&|own| own == ship).or_else(next).or_else(|| place(&gone)) else {
        return count(&FULL);
    };
    let (_, before) = place.get();
    if before == own.value() {
        return place.set((ship, before));
    }
    once_more(own);
    place.set((ship, own.value()));
    once_less(before);
}

/// One less holds the table at `own`; 0: none.
fn once_less(own: usize) {
    if own != 0 {
        let mut last = Fresh::new();
        let at = last.at();
        at.offset(value::SCRIPT_VALUE_PAYLOAD).store_plain::<u64>(own as u64);
        at.store_plain::<u32>(value::proposed::TYPE_TABLE);
        SCRIPT_VALUE_RELEASE.as_c_fn::<ReleaseFn>()(at);
    }
}

/// Every PC between two steps, behind a join: the one who joined has not heard of what was lent before, so all look through
/// the ships' scripts again, at the start of the next step.
pub(super) fn look_anew() {
    let_go();
    LOOKED.store(0, Relaxed);
}

/// No table is held here any longer. While the world stands: a table nobody else holds ends in this very call, and the
/// group in it goes to each of its objects then.
pub(super) fn let_go() {
    RUNS.set((0, 0, 0, (0, 0, None))); // a session may stop while a ship's script runs
    for lent in lent() {
        let (_, own) = lent.get();
        lent.set((0, 0));
        once_less(own);
    }
    USED.store(0, Relaxed);
}

/// The table of our kind in the value at `at`.
fn plan_in(at: Address) -> Option<Address> {
    let own = Address::new(held(at) as usize);
    let is_table = at.load_plain::<u32>() == value::proposed::TYPE_TABLE && !own.is_null();
    Some(own).filter(|_| is_table).filter(|&own| Plan::of(own).is_some())
}

/// The table of our kind among the variables of the script `context`.
pub(super) fn plan_of(context: Address) -> Option<Address> {
    gives::nodes_of(context.offset(VARIABLES)).find_map(|at| plan_in(at.offset(VARIABLE)))
}

/// The table of our kind among the parameters of the orders of `ship`, those it has when it has no other too.
pub(super) fn plan_ordered(ship: Address) -> Option<Address> {
    orders::queue(ship).chain(orders::default_of(ship)).find_map(|order| {
        let [first, end] = orders::parameters(order);
        (first..end).step_by(VALUE).find_map(|at| plan_in(Address::new(at)))
    })
}

/// The ship the script `context` runs on.
fn ship_of(context: Address) -> Option<Address> {
    let entity = context.offset(ai_script_context::ENTITY).load_plain::<Address>();
    Some(entity).filter(|own| !own.is_null()).and_then(ship_over)
}

/// X4's signal action posts `event` for the object at `source`. A mission script may lend a ship a table with it.
pub(super) fn posts(source: Address, event: Address) {
    let is_work = super::requested() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if !is_work || source.is_null() || !matches!(script_rng::running(), Some(Running::Mission(_))) {
        return;
    }
    let value = |at: usize| Some(event.offset(at).load_plain::<Address>()).filter(|own| !own.is_null());
    let Some(own) = OF_EVENT.into_iter().filter_map(value).find_map(plan_in) else {
        return;
    };
    if let Some(ship) = Some(source).filter(|&own| pilot::is_ship(own)).and_then(gives::key_at) {
        lend(ship, own);
        count(&GIVEN);
    }
}

/// At the start of a step, on the frame thread: what the ships have already, in the first step with owners.
pub(super) fn step_begin() {
    if LOOKED.load(Relaxed) != 0 || !super::requested() || gate::boot_phase() != 3 {
        return;
    }
    LOOKED.store(1, Relaxed);
    for context in news::scripts() {
        count(&SCRIPTS);
        let Some(found) = plan_of(context) else {
            continue;
        };
        if let Some(ship) = ship_of(context).and_then(gives::key_at) {
            lend(ship, found);
            count(&FOUND);
        }
    }
    // Behind all of those: what a script keeps is what it works with.
    for ship in news::scripts().filter_map(ship_of) {
        let own = plan_ordered(ship).and_then(|own| Some((gives::key_at(ship)?, own)));
        if let Some((key, own)) = own.filter(|&(key, _)| table_of(key).is_none()) {
            lend(key, own);
            count(&ORDERED);
        }
    }
}

/// On the frame thread: a script begins in the outermost scope `scope`; `context`: a ship's or a station's, 0: a
/// mission's.
pub(super) fn script_begins(scope: usize, context: usize) {
    if context == 0 || USED.load(Relaxed) == 0 || decides(local::context_sector(context)) != Decides::Here {
        return;
    }
    let ship = ship_of(Address::new(context)).and_then(gives::key_at);
    let own = ship.and_then(|ship| Some((ship, table_of(ship)?)));
    if let Some((ship, own)) = own
        && let Some(plan) = Plan::of(own)
    {
        RUNS.set((scope, ship, own.value(), plan.stands()));
    }
}

/// The scope `scope` ends, as it always does, also when X4 throws in it: what its script changed is taken back and told.
pub(super) fn script_ends(scope: usize) {
    let (own, ship, table, before) = RUNS.get();
    if own != scope || own == 0 {
        return;
    }
    RUNS.set((0, 0, 0, (0, 0, None)));
    // Lent another one meanwhile: what the script did to the last one, it did before.
    let Some(plan) = Plan::of(Address::new(table)) else {
        return count(&OTHERS);
    };
    let Some(change) = plan.since(before) else {
        return count(&OTHERS);
    };
    if change == Change::default() {
        return;
    }
    plan.undo(change);
    let numbers = [ship, change.word(), 0, 0, 0, 0, 0, gate::tick()];
    let is_sent = records::free() > SPARE && records::tell(records::LENT, &numbers);
    count(if is_sent { &TOLD } else { &UNSENT });
}

/// Every PC: do the record.
pub(super) fn go(_: u32, _: u8, numbers: &Numbers) {
    let [ship, word, ..] = *numbers;
    let Some(plan) = table_of(ship).and_then(Plan::of) else {
        return count(&MISSING);
    };
    plan.make(Change::of(word));
    count(&DONE);
    let (tries, successes, _) = plan.stands();
    let sum = lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), ship, word, tries, successes);
    SUM.store(sum, Relaxed);
}

/// Another session begins. What was held went when the last one stopped (`let_go`); after a stop on another thread X4 keeps
/// those tables for good, and the list only forgets them.
pub(super) fn forget() {
    for own in &LENT {
        own.set((0, 0));
    }
    USED.store(0, Relaxed);
    LOOKED.store(0, Relaxed);
    RUNS.set((0, 0, 0, (0, 0, None)));
    MISSING.store(0, Relaxed);
    SUM.store(0, Relaxed);
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_le_given", &GIVEN),
        ("sown_le_found", &FOUND),
        ("sown_le_ordered", &ORDERED),
        ("sown_le_scripts", &SCRIPTS),
        ("sown_le_full", &FULL),
        ("sown_le_told", &TOLD),
        ("sown_le_unsent", &UNSENT),
        ("sown_le_others", &OTHERS),
        ("sown_le_done", &DONE),
        ("sown_le_missing", &MISSING),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_le_sum", SUM.load(Relaxed));
}

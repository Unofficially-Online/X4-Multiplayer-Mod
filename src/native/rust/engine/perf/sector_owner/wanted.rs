//! A ship a script wants of X4's job engine. A station that lacks a miner or a trader asks for one, and the leader of a
//! fleet has the ships made that it has lost. X4 makes such a ship at once, outside the world, turns the dice of its job for
//! it and puts it on the job's list; some day a yard builds it. In an owned sector these scripts run on the owner's PC
//! alone: only there was the ship, and only there were the dice turned, so the job's next ship was another one on each PC.
//!
//! So the owner tells it (`records`), and the script gets nothing at that moment. In the record's step every PC, the owner
//! too, makes the ship with X4's own function. Who asked is there on every PC or on none, for a death is a record too; when
//! it is gone nobody makes one.
//!
//! A station that got nothing asks again. While its ask is on its way that is not told a second time, and after it the
//! station gets the ship that was made, once: X4 notes who asked for a ship, and which ones their scripts have got is told
//! too, for the sector may have another owner by the next ask. A fleet's leader does not ask again, for X4
//! counts what waits to be built as there.
//!
//! IN X4 HE HANDS THEM TO THE YARD HE HAS COME TO, IN THE SAME MOMENT, and the yard takes what its places and wares allow. Here
//! his script has none yet and is over. So the yard is asked in the record's step, in the same words (`ask`). Its own script
//! hears that on its owner's PC, and what it orders is told (`choices`). Without that all of a faction's new ships waited for
//! X4's mission script, which takes twenty a round at most: with owners a third fewer ships of the Xenon reached the world than
//! in X4 (MEASURED in near18-long, near19-save and near21-save, against three games without owners: 67 to 71 in 100 seconds, not
//! 98 to 106). And in the saves: without owners 56 of 66 such ships were ordered in the moment they were made, with owners none
//! of 51. X4's script reads as if he waited at the yard until they are built. He does not: in 160 saves with 692 such scripts not
//! one stood there, and the leaders of those 56 had other orders again 8 to 80 seconds later. So he flies on here too.
//!
//! What a fleet lacks X4 puts in the order of the jobs' addresses, which are others on each PC, and then takes from it by
//! dice, or gives it to a script. Here it comes in the order of the jobs' names, whoever asks.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::signal_objects_action::proposed::function::EXECUTE as SIGNALS;
use x4::data::{component, faction_tree_node, job_db, job_db_node, value};
use x4::{Address, Cell, Row, gate, guard, image, registry};

use super::commands::{Runs, tells};
use super::events::count;
use super::gives::{ExecuteFn, key_at, nodes_of};
use super::records::{self, Numbers};
use super::values::{self, Fresh, Maker};
use super::wishes::Asks;
use super::{built, lacks, leave, wishes};
use crate::players::factions::faction_present;

/// X4 makes a ship of a job: the job, where it goes, who asks, a zone, a ware. Where it went; there is none when nobody
/// asks who is in the world.
pub(super) type MakeFn = extern "C" fn(Address, Address, Address, Address, Address) -> Address;
/// X4 makes ships a fleet lacks: the job of its leader, the list they go to, the leader, a yard, whether the fleet is new,
/// how many at most (below 1: all).
pub(super) type FillFn = extern "C" fn(Address, Address, Address, Address, u8, i32);
/// What a fleet lacks: the job of its leader, the list of jobs it goes to, the leader, whether the fleet is new, whether
/// what was there before is taken out.
pub(super) type LacksFn = extern "C" fn(Address, Address, Address, u8, u8);

/// See `MakeFn`,
pub(super) const MAKE: u32 = 0xf0_7010;
/// `FillFn`
pub(super) const FILL: u32 = 0xef_e5b0;
/// and `LacksFn`. `trade::sites` stands where X4's scripts call them, and where `FILL` asks for the third.
pub(super) const LACKS: u32 = 0xef_df10;
/// X4's action that calls `FILL`: `create_replacement_subordinates`.
const FILLS: u32 = 0xbc_3410;

/// The action: the leader,
const LEADER: usize = 0x28;
/// the yard,
const YARD: usize = 0x38;
/// whether the fleet is new
const NEW: usize = 0x48;
/// and how many at most. Each is a value; without the names of its results it gives none.
const MOST: usize = 0x58;
/// X4's action `signal_objects`: whom it tells,
const WHOM: usize = 0x28;
/// and what, three values.
const SAYS: [usize; 3] = [0x48, 0x58, 0x68];
/// Words of either action, and more than X4 reads of it.
const WORDS: usize = 0x20;
/// What a leader says to a yard: here are ships to be built. The second value lists them, in the third, an empty list, the
/// yard's script puts the tasks it has made.
const REQUEST: &CStr = c"shiptrader_requestbuilds";
/// Ships a leader has made in one go, at most, by X4's order.
const FEW: usize = 10;

/// A job: its lists, which begin with the word of its dice.
const LISTS: usize = 0x528;
/// In them the tree of the ships asked for: the ship's runtime ID, then who asked.
const ASKED: usize = 0x90;
/// A node of X4's trees: what stands under its key.
const HELD: usize = faction_tree_node::proposed::KEY + 8;
/// A ship: what the job engine notes of it,
const NOTES: usize = 0x3e0;
/// and in that its job.
const JOB: usize = 8;
/// A component: how many hold it.
const HOLDERS: usize = 0x40;

/// The last number of an ask for one ship when it is none: a script has got the ship its first number names.
const HAS_IT: u64 = 1;
/// Kinds of ships a fleet lacks, at most.
const KINDS: usize = 64;

/// What scripts ask for.
static ASKS: Asks = Asks::new();
/// The ships scripts have got, by runtime ID.
static GIVEN: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();
/// Asked again when the ship was made: the script got it.
static GAVE: AtomicU64 = AtomicU64::new(0);
/// Ships scripts have got, by the records of it: the same on every PC.
static GOT: AtomicU64 = AtomicU64::new(0);
/// Ships every PC made for a script, by a record or because all of them run it: the same on every PC.
static MADE: AtomicU64 = AtomicU64::new(0);
/// Those ships, each with its job and the job's dice after it: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// The ships X4 made for a fleet last, by runtime ID, and how many: on the frame thread.
static JUST_MADE: Cell<([u64; FEW], usize)> = Cell::new(([0; FEW], 0));
/// Ships a yard was asked for in the name of who had them made: the same on every PC.
static ASKED_FOR: AtomicU64 = AtomicU64::new(0);
/// What a fleet lacks came in another order than that of the names; each PC has its own number.
static TURNED: AtomicU64 = AtomicU64::new(0);
/// A fleet lacks more kinds than are looked at: they stay in X4's order.
static LONG: AtomicU64 = AtomicU64::new(0);

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    ASKS.apart.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    ASKS.forget();
    SUM.store(0, Relaxed);
    ASKED_FOR.store(0, Relaxed);
    GIVEN.clear();
}

/// X4's own function at `rva`.
pub(super) fn x4s<F: x4::facts::CFn>(rva: u32) -> F {
    image::address(rva).as_c_fn::<F>().expect("sector_owner: a function of X4's")
}

/// X4's hash of the name of the job at `job`, the key of its node in the table of all jobs. 0: no job.
fn name_of(job: Address) -> u64 {
    if job.is_null() {
        return 0;
    }
    let node = Address::new(job.value() - job_db_node::proposed::JOB);
    node.offset(faction_tree_node::proposed::KEY).load_plain::<u64>()
}

/// The job whose name has this hash.
fn job_of(name: u64) -> Option<Address> {
    let jobs = image::load_global(&job_db::global::INSTANCE).offset(job_db::TREE_HEADER);
    values::entry(jobs, name).map(|node| node.offset(job_db_node::proposed::JOB))
}

/// Who does what the script that runs now asks for.
pub(super) fn who() -> Runs {
    let is_told =
        super::requested() && !leave::is_everybodys() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if is_told { tells() } else { Runs::Everyone }
}

/// A script asks for a ship of `job`.
pub(super) extern "C" fn on_make(
    job: Address,
    to: Address,
    asker: Address,
    zone: Address,
    ware: Address,
) -> Address {
    let who = who();
    if who == Runs::Everyone {
        let to = x4s::<MakeFn>(MAKE)(job, to, asker, zone, ware);
        note(to.load_plain::<Address>());
        return to;
    }
    let ship = if who == Runs::Here { answer(job, asker, zone, ware) } else { None };
    to.store_plain::<Address>(ship.unwrap_or(Address::NULL));
    to
}

/// The ship that was made since `asker` asked for one of `job`, held once more for the script. None: there is none, and
/// the ask is told.
fn answer(job: Address, asker: Address, zone: Address, ware: Address) -> Option<Address> {
    let runtime = asker.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
    let asked = job.offset(LISTS).load_plain::<Address>().offset(ASKED);
    let is_free = |ship| !GIVEN.has(ship, 0) && registry::find(ship).is_some();
    if let Some(ship) = made_for(asked, runtime, is_free) {
        GIVEN.add(ship, 0);
        count(&GAVE);
        if let Some(key) = leave::key_of(ship) {
            records::tell(records::WANTED, &got(key, gate::tick()));
        }
        let ship = registry::find(ship).map(Address::of)?;
        ship.offset(HOLDERS).increment_i32();
        return Some(ship);
    }
    let keys = key_at(asker).zip(key_at(zone)).filter(|_| ware.is_null());
    ASKS.ask(records::WANTED, keys.map(|(asker, zone)| [asker, name_of(job), zone, 0]));
    None
}

/// The numbers of the record that a script has got the ship with the key `ship`, told in step `tick`.
pub(super) fn got(ship: u64, tick: u64) -> Numbers {
    wishes::told([ship, 0, 0, HAS_IT], 0, tick)
}

/// The key of the ship a record says a script has got. None: it asks for one, or says that a PC could not make one.
pub(super) fn is_got(numbers: &Numbers) -> Option<u64> {
    (numbers[3] == HAS_IT).then_some(numbers[0])
}

/// The first ship in X4's tree `asked` that `asker` asked for and that `is_free`, all by runtime ID.
pub(super) fn made_for(asked: Address, asker: u64, is_free: impl Fn(u64) -> bool) -> Option<u64> {
    nodes_of(asked)
        .filter(|node| node.offset(HELD).load_plain::<u64>() == asker)
        .map(|node| node.offset(faction_tree_node::proposed::KEY).load_plain::<u64>())
        .find(|&ship| is_free(ship))
}

/// A script has the ships made that the fleet of `leader` lacks.
pub(super) extern "C" fn on_fill(
    job: Address,
    ships: Address,
    leader: Address,
    yard: Address,
    is_new: u8,
    most: i32,
) {
    match who() {
        Runs::Everyone => {
            x4s::<FillFn>(FILL)(job, ships, leader, yard, is_new, most);
            let [first, end] = ships.load_plain::<[usize; 2]>();
            let ships = || {
                let places = (first..end).step_by(size_of::<usize>());
                places.map(|at| Address::new(at).load_plain::<Address>()).filter(|ship| !ship.is_null())
            };
            ships().for_each(note);
            JUST_MADE
                .set(few(ships().map(|ship| ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>())));
        }
        Runs::Elsewhere => {}
        Runs::Here => {
            let keys = key_at(leader).zip(key_at(yard));
            ASKS.ask(records::FLEET, keys.map(|(leader, yard)| [leader, yard, marks(is_new != 0, most), 0]));
        }
    }
}

/// The first `FEW` of `all`, and how many these are.
pub(super) fn few(all: impl Iterator<Item = u64>) -> ([u64; FEW], usize) {
    let mut own = [0; FEW];
    let count = own.iter_mut().zip(all).map(|(to, ship)| *to = ship).count();
    (own, count)
}

/// `is_new` and `most` as one number.
pub(super) fn marks(is_new: bool, most: i32) -> u64 {
    u64::from(is_new) | u64::from(most.cast_unsigned()) << 1
}

/// They again.
pub(super) fn of_marks(marks: u64) -> (bool, i32) {
    (marks & 1 != 0, ((marks >> 1) as u32).cast_signed())
}

/// Every PC made `ship` for a script: note it, its job and the job's dice.
fn note(ship: Address) {
    if ship.is_null() {
        return;
    }
    count(&MADE);
    let job = ship.offset(NOTES).load_plain::<Address>().offset(JOB).load_plain::<Address>();
    let dice = job.offset(LISTS).load_plain::<Address>().load_plain::<u64>();
    let sum = built::more(SUM.load(Relaxed), key_at(ship).unwrap_or(0), name_of(job), dice);
    SUM.store(sum, Relaxed);
}

/// Every PC, in the record's step: the ships are made, or a script has got one.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    if let Some(ship) = is_got(numbers).filter(|_| kind == records::WANTED) {
        let ship = leave::runtime_of(ship);
        if !GIVEN.has(ship, 0) {
            GIVEN.add(ship, 0);
        }
        return count(&GOT);
    }
    ASKS.go(slot, kind, numbers, |numbers| {
        let before = MADE.load(Relaxed);
        if kind == records::FLEET {
            fill(numbers);
        } else {
            make(numbers);
        }
        MADE.load(Relaxed) != before
    });
}

/// See `go`: one ship of a job.
fn make(&[asker, job, zone, ..]: &Numbers) {
    let Some(((asker, zone), job)) = leave::here(asker).zip(leave::here(zone)).zip(job_of(job)) else {
        return;
    };
    let mut place = Fresh::new();
    let to = place.at();
    as_its(asker, || {
        x4s::<MakeFn>(MAKE)(job, to, asker, zone, Address::NULL);
    });
    let ship = to.load_plain::<Address>();
    note(ship);
    if !ship.is_null() {
        ship.offset(HOLDERS).decrement_i32(); // the list of the job's ships holds it too
    }
}

/// See `go`: ships of a fleet, by X4's whole action, which comes to `on_fill`.
fn fill(&[leader, yard, marks, ..]: &Numbers) {
    let Some(leads) = leave::here(leader).filter(|_| leave::here(yard).is_some()) else {
        return;
    };
    let (is_new, most) = of_marks(marks);
    let mut own = Action([0; WORDS]);
    own.put(LEADER, value::TYPE_COMPONENT, leave::runtime_of(leader));
    own.put(YARD, value::TYPE_COMPONENT, leave::runtime_of(yard));
    own.put(NEW, value::proposed::TYPE_INTEGER, u64::from(is_new));
    own.put(MOST, value::proposed::TYPE_INTEGER, u64::from(most.cast_unsigned()));
    JUST_MADE.set(few(core::iter::empty()));
    as_its(leads, || own.run(x4s::<ExecuteFn>(FILLS)));
    let (ships, count) = JUST_MADE.get();
    ask(yard, &ships[..count]);
}

/// Every PC, in the record's step: the yard with the key `yard` hears of the `ships` that were made for a guest of its. What it
/// does not take waits for X4's mission script, as in X4.
fn ask(yard: u64, ships: &[u64]) {
    if ships.is_empty() {
        return;
    }
    let maker = Maker::of_x4(leave::runtime_of);
    let mut values = [const { Fresh::new() }; SAYS.len()];
    let says = values.each_mut().map(Fresh::at);
    let [request, asked, taken] = says;
    maker.letters(request, REQUEST);
    maker.objects(asked, ships);
    maker.objects(taken, &[]);
    signal(leave::runtime_of(yard), says);
    says.into_iter().for_each(|said| maker.let_go(said));
    ASKED_FOR.fetch_add(ships.len() as u64, Relaxed);
}

/// X4's action `signal_objects`: the thing with the runtime ID `whom` hears the three values at `says`.
pub(super) fn signal(whom: u64, says: [Address; SAYS.len()]) {
    let mut own = Action([0; WORDS]);
    own.put(WHOM, value::TYPE_COMPONENT, whom);
    for (at, said) in SAYS.into_iter().zip(says) {
        let [kind, held] = said.load_plain::<[u64; 2]>();
        own.put(at, kind as u32, held);
    }
    own.run(SIGNALS.as_c_fn::<ExecuteFn>());
}

/// X4's action, with values in the places of a script's expressions.
#[repr(C, align(16))]
struct Action([u64; WORDS]);

impl Action {
    /// The place at `at` holds `held` of type `kind`.
    fn put(&mut self, at: usize, kind: u32, held: u64) {
        self.0[at / 8] = u64::from(kind);
        self.0[at / 8 + 1] = held;
    }

    /// X4 does it by its function `execute`.
    fn run(&self, execute: ExecuteFn) {
        let mut frame = Fresh::new(); // X4 only asks it for its name, for a line in its log
        execute(Address::new(self.0.as_ptr().expose_provenance()), 0, frame.at());
    }
}

/// `run`; what stands in a player's own company is done as that player's, as its script does it.
pub(super) fn as_its(object: Address, run: impl FnOnce()) {
    let is_players = faction_present::sim_enter(Opaque::of_value(object.value()));
    guard::finally(run, || {
        if is_players {
            faction_present::sim_leave();
        }
    });
}

/// X4 looks what a fleet lacks, for a script or to make it.
pub(super) extern "C" fn on_lacks(job: Address, list: Address, leader: Address, is_new: u8, out: u8) {
    x4s::<LacksFn>(LACKS)(job, list, leader, is_new, out);
    in_order(list, name_of);
}

/// What X4's tree `list` has put in the order of the jobs' addresses comes in that of what `name` says of them. The nodes
/// stay as they are, for X4 takes them out one by one: only what they hold changes places. From here on X4 looks no job up
/// in it.
pub(super) fn in_order(list: Address, name: impl Fn(Address) -> u64) {
    let mut all = [(0, 0, 0); KINDS];
    let mut length = 0;
    for node in nodes_of(list) {
        let Some(to) = all.get_mut(length) else {
            return count(&LONG);
        };
        let [job, held] = node.offset(faction_tree_node::proposed::KEY).load_plain::<[u64; 2]>();
        *to = (name(Address::new(job as usize)), job, held);
        length += 1;
    }
    let all = &mut all[..length];
    if all.is_sorted_by_key(|own| own.0) {
        return;
    }
    count(&TURNED);
    all.sort_unstable();
    for (node, &mut (_, job, held)) in nodes_of(list).zip(all) {
        node.offset(faction_tree_node::proposed::KEY).store_plain::<[u64; 2]>([job, held]);
    }
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_wa_asked", ASKED_FOR.load(Relaxed));
}

/// The part of the `PERF_REST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_wa_told", &ASKS.told),
        ("sown_wa_late", &ASKS.late),
        ("sown_wa_gave", &GAVE),
        ("sown_wa_got", &GOT),
        ("sown_wa_strangers", &ASKS.strangers),
        ("sown_wa_unsent", &ASKS.unsent),
        ("sown_wa_done", &ASKS.done),
        ("sown_wa_void", &ASKS.void),
        ("sown_wa_made", &MADE),
        ("sown_wa_apart", &ASKS.apart),
        ("sown_wa_turned", &TURNED),
        ("sown_wa_long", &LONG),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_wa_sum", SUM.load(Relaxed));
}

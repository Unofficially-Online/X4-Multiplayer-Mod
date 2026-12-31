//! A building site looks for a ship that builds, and ships in owned sectors are among those it asks.
//!
//! X4's script of a site signals one free ship after the other, and right behind each signal it looks at its own note of the
//! answer: the ship's script writes a yes there while it hears the signal. At the first yes the site asks nobody else. A ship
//! in an owned sector hears it on its owner's PC alone. MEASURED (gate24-ef, step 4,144): a site every PC works out had its yes
//! from the third ship on player 1's PC and asked no more; on player 2's PC that ship heard nothing, and the site asked 26
//! ships, looked through more sectors and turned its dice other times. And the other owner's ship could have said yes as well
//! (READING): then two ships had set out for one site.
//!
//! So in the step of the question no ship in an owned sector hears it, on no PC (`posts`): the site gets its yes from a ship
//! outside, the same on every PC, or none. Those ships are written down, the same list everywhere, and asked behind the step,
//! one owner after the other in the order the site had. The owner whose turn it is has X4 signal its own ships, one after the
//! other, to the first yes (`go`), and tells what came of it (`record`): a ship has said yes, and the question is over, or none
//! has, and the next owner asks. So never two of them set out.
//!
//! The site needs no answer (READING): with a yes or without it, it rests a minute or two and then looks whether its module has
//! a ship. That tie is the ship's own deed, told as ever (`doings`). So the site goes on as in X4, and the ship sets out as
//! many steps later as the records take. A site nobody said yes to asks again behind its rest, as in X4.
//!
//! What a ship answers over a border is written on no PC: it was there on the owner's PC alone, and nobody reads it any more.
//! Among all handlers of X4's ship scripts this is the only one that writes into who called it while it hears (READING of all
//! of them).
//!
//! Not covered: the script of a site in an owned sector hears no ship but those of its own owner in that step, asks all the
//! others by news (`news`), and several may say yes. X4 ties the first to the site and refuses the rest, whose script ends its
//! order at once when it sees that, or once it has come there.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{ai_script_context, component, value, value_text};
use x4::{Address, Cell, Row, gate, guard, lockstep, registry};

use super::commands::{Runs, runs};
use super::events::{count, of_script};
use super::reached::{Place, reached};
use super::records::{self, Numbers};
use super::values::{self, Fresh, Maker};
use super::{Decides, asked, decides, leave, lent, local, owner_now, pilot, wanted};
use crate::determinism::attention::view_points;
use crate::determinism::scripts::md::script_rng::{self, Running};

/// What a site says to a ship; the second value is the module that waits for one.
const REQUEST: &CStr = c"request construction vessel";
/// The site's note of the answer.
const ANSWER: &[u8] = b"$construction_vessel_response";
/// Questions open at one time, at most: a site asks once in a minute, and a question is over some steps later.
const QUESTIONS: usize = 16;
/// Ships in owned sectors a site asks at once, at most. X4's busy save has 94 that look for work, in the whole galaxy.
pub(super) const SHIPS: usize = 64;
/// Whoever has not answered within so many steps does not any more: they have left, or the sector is no longer theirs.
const PATIENCE: u64 = 400;
/// What the owner tells when none of its ships has said yes.
const NOBODY: u64 = 1;
/// The random word's domain of `SUM`, "X4LBUILD".
const DOMAIN: u64 = 0x5834_4c42_5549_4c44;

/// A site's question to the ships in owned sectors, the same on every PC but for the last two.
pub(super) struct Question {
    /// The key of the module that waits for a ship; 0: no question.
    site: Cell<u64>,
    /// The step it was asked in.
    since: Cell<u64>,
    /// The ships by their keys, and whose sector each was in then, in the order the site asked them.
    ships: [Cell<(u64, u32)>; SHIPS],
    /// How many.
    count: Cell<usize>,
    /// Owners none of whose ships said yes: bit slot - 1.
    none: Cell<u32>,
    /// Who asked, by the runtime ID here: whose note the answer would be.
    person: Cell<u64>,
    /// What came of it on this PC, and whether that is told: 0, a ship's key or `NOBODY`.
    came: Cell<(u64, bool)>,
}

impl Question {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            site: Cell::new(0),
            since: Cell::new(0),
            ships: [const { Cell::new((0, 0)) }; SHIPS],
            count: Cell::new(0),
            none: Cell::new(0),
            person: Cell::new(0),
            came: Cell::new((0, false)),
        }
    }

    /// `person` asks for the module `site` in step `tick`; nobody is asked yet.
    pub(super) fn begin(&self, site: u64, person: u64, tick: u64) {
        self.site.set(site);
        self.since.set(tick);
        self.count.set(0);
        self.none.set(0);
        self.person.set(person);
        self.came.set((0, false));
    }

    /// The ship with the key `ship` in a sector of the PC in `owner` is asked too. False: no room.
    pub(super) fn add(&self, ship: u64, owner: u32) -> bool {
        let count = self.count.get();
        let room = self.ships.get(count);
        if let Some(room) = room {
            room.set((ship, owner));
            self.count.set(count + 1);
        }
        room.is_some()
    }

    /// The ships, each with its owner.
    fn all(&self) -> impl Iterator<Item = (u64, u32)> + '_ {
        self.ships[..self.count.get()].iter().map(Cell::get)
    }

    /// The PC that asks its ships now; 0: none is left.
    pub(super) fn turn(&self) -> u32 {
        self.all().map(|own| own.1).find(|&slot| self.none.get() & bit(slot) == 0).unwrap_or(0)
    }

    /// The ships of the PC in `slot`, by their keys.
    pub(super) fn ships_of(&self, slot: u32) -> impl Iterator<Item = u64> + '_ {
        self.all().filter(move |own| own.1 == slot).map(|own| own.0)
    }

    /// None of the ships of the PC in `slot` said yes. True: nobody is left to ask, and the question is over.
    pub(super) fn has_none(&self, slot: u32) -> bool {
        self.none.set(self.none.get() | bit(slot));
        let is_over = self.turn() == 0;
        if is_over {
            self.end();
        }
        is_over
    }

    /// It is over.
    pub(super) fn end(&self) {
        self.site.set(0);
    }

    /// It is not over.
    pub(super) fn is_open(&self) -> bool {
        self.site.get() != 0
    }
}

/// The bit of the PC in `slot`; none for nobody.
const fn bit(slot: u32) -> u32 {
    if slot == 0 { 0 } else { 1 << (slot - 1) }
}

/// The question about `site` asked in step `tick`, begun when there is none yet: one site asks once in a step. None: too many
/// are open.
pub(super) fn question(all: &[Question], site: u64, person: u64, tick: u64) -> Option<&Question> {
    let same = all.iter().find(|own| own.site.get() == site);
    if let Some(own) = same.filter(|own| own.since.get() == tick) {
        return Some(own);
    }
    let own = same.or_else(|| all.iter().find(|own| !own.is_open()))?;
    own.begin(site, person, tick);
    Some(own)
}

/// On the frame thread.
static OPEN: [Question; QUESTIONS] = [const { Question::new() }; QUESTIONS];
/// X4 posts such a signal to a ship in an owned sector now.
static IS_PUT_OFF: AtomicBool = AtomicBool::new(false);
/// This PC asks one of its own ships now.
static IS_ASKING: AtomicBool = AtomicBool::new(false);
/// That ship has said yes.
static HAS_AGREED: AtomicBool = AtomicBool::new(false);

/// Questions that went to ships in owned sectors,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and how many ships those were: both the same on every PC.
static SHIPS_ASKED: AtomicU64 = AtomicU64::new(0);
/// Questions a ship outside said yes to in the same step,
static OUTSIDE: AtomicU64 = AtomicU64::new(0);
/// one in an owned sector did,
static AGREED: AtomicU64 = AtomicU64::new(0);
/// or nobody: the same on every PC.
static NONE: AtomicU64 = AtomicU64::new(0);
/// Steps from the question to the word of a yes, at most: the same on every PC.
static LATEST: AtomicU64 = AtomicU64::new(0);
/// Made of every word: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Ships and questions without a name or without room, and questions nobody answered in time. The same on every PC.
static LOST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    OPEN.iter().for_each(Question::end);
    SUM.store(0, Relaxed);
}

/// The script of a ship or a station that `whose` works out does not hear what X4 hands it now: the signal of a site to a ship in
/// an owned sector is for those outside alone, and the same one behind the step for those of the PC that asks. A helper
/// thread whose ship hears something meanwhile has nothing to do with it.
pub(super) fn is_silent(whose: impl FnOnce() -> Decides) -> bool {
    let heard_by = match (IS_PUT_OFF.load(Relaxed), IS_ASKING.load(Relaxed)) {
        (true, _) => Decides::Everyone,
        (_, true) => Decides::Here,
        _ => return false,
    };
    gate::on_frame_thread() && whose() != heard_by
}

/// This PC asks one of its own ships now: no mission's script hears that, for all of them heard the site itself.
pub(super) fn is_asking() -> bool {
    IS_ASKING.load(Relaxed)
}

/// X4's signal action has `post` give `event` to the object at `source`.
pub(super) fn posts(source: Address, event: Address, post: impl FnOnce()) {
    if !puts_off(source, event) {
        return post();
    }
    IS_PUT_OFF.store(true, Relaxed);
    guard::finally(post, || IS_PUT_OFF.store(false, Relaxed));
}

/// A site every PC works out asks a ship in an owned sector: it is written down for later.
fn puts_off(source: Address, event: Address) -> bool {
    let is_work = super::requested() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if !is_work || source.is_null() || !pilot::is_ship(source) {
        return false;
    }
    let Some(Running::Ship(context)) = script_rng::running() else {
        return false;
    };
    if of_script(context).0 != Decides::Everyone {
        return false;
    }
    let Some(site) = site_in(event) else {
        return false;
    };
    reached(Place::Site);
    let sector = local::sector_key(source.value());
    if decides(sector) == Decides::Everyone {
        return false;
    }
    count(&SHIPS_ASKED);
    let key = |runtime| leave::key_told(runtime).filter(|&key| key != 0);
    let person = runtime_at(Address::new(context).offset(ai_script_context::ENTITY).load_plain::<Address>());
    let own = key(site).and_then(|site| question(&OPEN, site, person, gate::tick()));
    let is_noted = own.zip(key(runtime_at(source))).is_some_and(|(own, ship)| {
        ASKED.fetch_add((own.count.get() == 0).into(), Relaxed);
        own.add(ship, owner_now(sector))
    });
    if !is_noted {
        count(&LOST);
    }
    true
}

/// The runtime ID of the object at `own`.
fn runtime_at(own: Address) -> u64 {
    own.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The module a signal in `event` asks a ship for, by its runtime ID; None: it says something else.
fn site_in(event: Address) -> Option<u64> {
    let [says, about, _] = lent::OF_EVENT.map(|at| event.offset(at).load_plain::<Address>());
    let value = |at: Address| (!at.is_null()).then(|| at.load_plain::<[u64; 2]>());
    let [kind, text] = value(says)?;
    if !matches!(kind as u32, value::proposed::TYPE_TEXT | value::proposed::TYPE_TEXT_OTHER) {
        return None;
    }
    let text = values::letters(Address::new(text as usize), value_text::proposed::TEXT)?;
    let [kind, module] = value(about)?;
    (text.bytes() == REQUEST.to_bytes() && kind as u32 == value::TYPE_COMPONENT).then_some(module)
}

/// A script writes `what` at the person with the runtime ID `who`, under a `name` in X4's own words. True: it is the answer of
/// a ship to somebody in another world (`is_over`), which is written on no PC.
pub(super) fn answers(who: u64, name: Address, what: Address, is_over: impl FnOnce() -> bool) -> bool {
    if !asked::is_note(name, ANSWER) {
        return false;
    }
    let is_yes = what.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>() != 0;
    if runs() == Runs::Everyone {
        // A ship outside, or the site itself, which writes no yes.
        if is_yes && let Some(own) = OPEN.iter().find(|own| own.is_open() && own.person.get() == who) {
            own.end();
            count(&OUTSIDE);
        }
        return false;
    }
    if is_yes {
        HAS_AGREED.store(true, Relaxed);
    }
    is_over()
}

/// Every PC behind the step `tick`: whose turn it is asks its ships.
pub(super) fn go(tick: u64) {
    for own in OPEN.iter().filter(|own| own.is_open()) {
        if tick > own.since.get() + PATIENCE {
            own.end();
            count(&LOST);
            continue;
        }
        let me = view_points::local_slot_now();
        let (came, is_told) = own.came.get();
        if own.turn() != me || is_told {
            continue;
        }
        let came = if came == 0 { asks(own, me) } else { came };
        let numbers = [own.site.get(), own.since.get(), came, 0, 0, 0, 0, tick];
        own.came.set((came, records::tell(records::BUILDER, &numbers)));
    }
}

/// This PC, in `slot`, asks its own ships, one after the other: the key of the first that says yes, or `NOBODY`. X4 looks
/// itself whether a ship is free, may build there and has it in its range.
fn asks(own: &Question, slot: u32) -> u64 {
    let site = leave::runtime_of(own.site.get());
    let is_there = registry::find(site).is_some();
    let agrees = |&key: &u64| {
        let ship = leave::here(key).filter(|own| decides(local::sector_key(own.value())) == Decides::Here);
        ship.is_some_and(|ship| is_agreed(ship, site))
    };
    own.ships_of(slot).filter(|_| is_there).find(agrees).unwrap_or(NOBODY)
}

/// The site's signal for the module `site`, by its runtime ID, goes to `ship`, one of this PC's own sectors: whether it says
/// yes.
fn is_agreed(ship: Address, site: u64) -> bool {
    let maker = Maker::of_x4(leave::runtime_of);
    let mut values = [const { Fresh::new() }; 3];
    let says = values.each_mut().map(Fresh::at);
    maker.letters(says[0], REQUEST);
    says[1].store_plain::<[u64; 2]>([value::TYPE_COMPONENT.into(), site]);
    HAS_AGREED.store(false, Relaxed);
    IS_ASKING.store(true, Relaxed);
    guard::finally(
        || local::of_thing(ship.value(), || wanted::signal(runtime_at(ship), says)),
        || IS_ASKING.store(false, Relaxed),
    );
    maker.let_go(says[0]);
    HAS_AGREED.load(Relaxed)
}

/// Every PC, in the record's step: what came of a question on the PC in `slot`.
pub(super) fn record(slot: u32, _: u8, &[site, since, came, ..]: &Numbers) {
    let sum = lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), site, since, came, slot.into());
    SUM.store(sum, Relaxed);
    let is_it = |own: &&Question| own.site.get() == site && own.since.get() == since;
    let Some(own) = OPEN.iter().find(is_it) else {
        return count(&LOST);
    };
    if came != NOBODY {
        own.end();
        count(&AGREED);
        LATEST.fetch_max(gate::tick().saturating_sub(since), Relaxed);
    } else if own.has_none(slot) {
        count(&NONE);
    }
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_bv_asked", ASKED.load(Relaxed));
    row.u64("sown_bv_ships", SHIPS_ASKED.load(Relaxed));
    row.u64("sown_bv_outside", OUTSIDE.load(Relaxed));
    row.u64("sown_bv_agreed", AGREED.load(Relaxed));
    row.u64("sown_bv_none", NONE.load(Relaxed));
    row.u64("sown_bv_late", LATEST.load(Relaxed));
    row.u64("sown_bv_lost", LOST.load(Relaxed));
    row.hex_u64("sown_bv_sum", SUM.load(Relaxed));
}

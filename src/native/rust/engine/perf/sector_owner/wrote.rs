//! For a test: what the scripts every PC runs write down in a step, and which events X4 hands them at once as everybody's.
//! A script goes two ways when a question of its has another answer on one PC. The log had the answers of the properties
//! (`answers`) and what a search found (`asks`). It had none of the other questions: what an action works out (a place on a
//! hull, a free chair, a way), what an event brought, whether it came at all. MEASURED in the logs of 17 games of kits 0494
//! to 0500: of 232 properties asked before the partings 3 were unlike by X4's own scripts, and of the causes most were
//! events and actions.
//! Nearly every answer a script goes on with it writes down first, in a variable, a note or a table, and all of that
//! comes through the one place where `wing_notes` stands. So here each value written by a script all PCs run is made a number,
//! with who wrote it and under what name, and the numbers of a step are added up: in `SCRIPTS` sums by script and in `NAMES`
//! by the name. Two PCs must have the same row. Where a row is unlike, the places of the two sums name the script and the
//! variable (rigs/share/sweep/wrote.py knows all names X4's scripts have), in the very step, whether the worlds part by it
//! or not.
//! What a mission script writes into itself is written at a cue, and a cue is known by its number. MEASURED (hl12-loop): in 36
//! of 486 steps everything one cue wrote was unlike, the ship it was about too, and in the one of them with a row of the
//! numbers taken those were alike. INFERENCE: two cues of a step had each other's. So the numbers have sums of their own, `c=`
//! by script, and `s=` and `v=` say only that it was a cue: where `c=` alone is unlike, what was written is the same.
//! An event a script hears at once is one that is not kept for the owner's word (`events::hold`): X4 raised it, and each PC
//! for itself. They stand by keyword, how many and one number of what they said and who heard it. One more on one PC is a
//! hole of the kind that parted near98-rate, near98-land and sells-buys-0498. Those raised while another script ran are one
//! number, `by=`, too. To the keyword is added 1000 where a sector's state was being written, 2000 where a thing in an owned
//! sector is named, 4000 where that thing is this PC's alone: those are the suspects, also in a game where both PCs were alike;
//! and 8000 where another script ran. (MEASURED: near14-meet, step 1,048, and near14-shot, 905, had one of these more on one
//! PC, and no row said which event it was.)
//! Added up, not one behind the other: the same things in another order give the same row.
//! What is written into the script of a ship, a station or one of its people is that one's: in a sector with an owner its PC alone
//! does it, whoever began that script. X4 begins some in the middle of a mission's script, and gives them their first values
//! there. MEASURED (near16-long): 18,273, two values for a patrol's ship; 23,030, 86 values of the three scripts of a new
//! station's people (the names of all of them fit); the shared numbers were alike. Such a value stands in no row.
//! NOT SEEN: what a script asks and does not write down, as in a condition or in the middle of an action; what an action
//! does without an answer. A value that only this PC can read (a group, a table without a name) goes as its kind.
//! Only while the log asks for the scripts' looks (`asks::wanted`). Nothing of X4's is changed by it. What one script wrote, value
//! by value: `writes`.
//!
//! A second row, `SECTOR_OWNER_LEVELS`, names the things a player came nearer to or went farther from in a place every PC
//! works out, with all the event says. MEASURED: near05-rate, in step for 8,120 steps, had that event with other values on
//! each PC in 10 of them, and hl05-near in 4 of 1,462; the list of ships and stations that change their level (`attention`)
//! was alike there, so it is about something else, and a script goes another way by it.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{ai_script_context, blackboard, script_event_handler, value};
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::asks::{self, NAME};
use super::events::{self, FIRST, VALUES};
use super::values::{self, VALUE, Writer};
use super::{
    Decides, answers, asked, at_once, dice, gives, just_put, leave, lent, local, looks, starts, told, wing_notes, woken,
    writes,
};
use crate::determinism::creation::runtime_ids::routes_resolve;
use crate::determinism::scripts::md::script_rng::{self, Running};
use crate::diagnostics::crash_note::note_aside;

/// Sums by script,
const SCRIPTS: usize = 128;
/// and by the name something is written under.
const NAMES: usize = 64;
/// Sums by script of the cues written at.
const CUES: usize = 32;
/// Kinds of events in a step, at most.
const KINDS: usize = 64;
/// Words of a value that are looked at, at most.
const WORDS: usize = 1 << 11;
/// The longest row: a sum needs 9 letters, a kind of events 22.
const LINE: usize = 200 + (SCRIPTS + NAMES + CUES) * 9 + KINDS * 22;
/// Added to the keyword of an event that came while a sector's state was written into this PC's world.
pub(super) const WRITTEN: u32 = 0x1000;
/// Added to that of an event that names a thing in an owned sector: whether every PC raises it is for the row to show.
const INSIDE: u32 = 0x2000;
/// Added to that of an event that names a thing only this PC has.
const ALONE: u32 = 0x4000;
/// Added to that of an event raised while another script ran: most of them by what that script did.
const BY_A_SCRIPT: u32 = 0x8000;

/// X4's event of a thing that a player is nearer to now, or farther from.
const NEARER: u32 = 0x4ed;
/// Things of a step the second row names, at most.
const THINGS: usize = 8;

/// Things with what an event said of each, in the order they came; the same said twice stands there once.
pub(super) struct Things<const N: usize> {
    /// The key (0: this place is free, and all behind it are) and the event's other values.
    all: [[AtomicU64; VALUES]; N],
    /// Events there was no place for, and those about nothing that has a key.
    more: AtomicU32,
}

impl<const N: usize> Things<N> {
    /// Nothing yet.
    pub(super) const fn new() -> Self {
        Self { all: [const { [const { AtomicU64::new(0) }; VALUES] }; N], more: AtomicU32::new(0) }
    }

    /// An event says `said`: the thing's key first. One script after another hears the same: once is enough.
    pub(super) fn add(&self, said: [u64; VALUES]) {
        let now = |own: &[AtomicU64; VALUES]| own.each_ref().map(|own| own.load(Relaxed));
        let place = self.all.iter().find(|own| now(own)[0] == 0 || now(own) == said);
        match place.filter(|_| said[0] != 0) {
            Some(own) => own.iter().zip(said).for_each(|(own, said)| own.store(said, Relaxed)),
            None => _ = self.more.fetch_add(1, Relaxed),
        }
    }

    /// ` of=key:value:value:value,.. left=` in hex, and all of it is empty again. False: it was.
    pub(super) fn take(&self, row: &mut Row<'_>) -> bool {
        let left = self.more.swap(0, Relaxed);
        let mut is_any = left != 0;
        row.key("of");
        for own in &self.all {
            let [key, said @ ..] = own.each_ref().map(|own| own.swap(0, Relaxed));
            if key == 0 {
                continue;
            }
            is_any = true;
            row.append_hex_u64(key);
            said.into_iter().for_each(|own| _ = row.append_text(":").append_hex_u64(own));
            row.append_text(",");
        }
        row.uint("left", left);
        is_any
    }
}

/// Sums of numbers, each in the place its name gives it; the order they come in does not matter.
pub(super) struct Sums<const N: usize>([AtomicU32; N]);

impl<const N: usize> Sums<N> {
    /// Nothing yet.
    pub(super) const fn new() -> Self {
        Self([const { AtomicU32::new(0) }; N])
    }

    /// `what` goes to the place of `name`.
    pub(super) fn add(&self, name: u32, what: u64) {
        self.0[name as usize % N].fetch_add(what as u32, Relaxed);
    }

    /// ` key=place:sum,place:sum..` of those that are not 0, in hex, and they are 0 again.
    pub(super) fn take(&self, row: &mut Row<'_>, key: &str) {
        row.key(key);
        for (place, own) in self.0.iter().enumerate() {
            let sum = own.swap(0, Relaxed) & 0xffff;
            if sum != 0 {
                row.append_hex(place as u32).append_text(":").append_hex(sum).append_text(",");
            }
        }
    }
}

/// Values written, by script
static BY_SCRIPT: Sums<SCRIPTS> = Sums::new();
/// and by name.
static BY_NAME: Sums<NAMES> = Sums::new();
/// The numbers of the cues they were written at, by script.
static BY_CUE: Sums<CUES> = Sums::new();
/// How many.
static WRITTEN_NOW: AtomicU32 = AtomicU32::new(0);
/// The step they are of.
static STEP: AtomicU64 = AtomicU64::new(0);
/// Events X4 raised: the keyword, how many, and their sum. A keyword of 0: this place is free, and all behind it are.
static EVENTS: [[AtomicU32; 3]; KINDS] = [const { [const { AtomicU32::new(0) }; 3] }; KINDS];
/// Those there was no place for.
static MORE: AtomicU32 = AtomicU32::new(0);
/// The things of the second row.
static LEVELS: Things<THINGS> = Things::new();
/// Events a script raised, and their sum.
static BY_SCRIPTS: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// The words of a value.
static ROOM: [Cell<u32>; WORDS] = [const { Cell::new(0) }; WORDS];

/// Which things and wares a script's named variables hold, X4's tree of them at `variables`, as one number whatever their
/// order: each by its name and the thing's portable key, or as a thing without one. The same on every PC whose scripts chose
/// alike. For the log.
pub(crate) fn things_in(variables: Address) -> u64 {
    gives::nodes_of(variables).fold(0, |sum: u64, node| {
        let at = node.offset(lent::VARIABLE);
        let held = at.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>();
        let own = match at.load_plain::<u32>() {
            _ if held == 0 => None,
            value::TYPE_COMPONENT => Some(leave::key_by_all(held).unwrap_or(1)),
            value::SCRIPT_VALUE_TYPE_WARE => values::name_hash(Address::new(held as usize)),
            _ => None,
        };
        let name = node.offset(blackboard::proposed::NODE_KEY).load_plain::<u64>();
        sum.wrapping_add(own.map_or(0, |own| lockstep::mix(lockstep::mix(name) ^ own)))
    })
}

/// Another session begins.
pub(super) fn forget() {
    let mut nowhere = [0u8; LINE];
    take(&mut Row::begin(&mut nowhere));
    LEVELS.take(&mut Row::begin(&mut nowhere));
}

/// The rows are wanted, and X4 is at a session's step on its own thread.
fn watches() -> bool {
    asks::wanted() && !answers::asking() && gate::on_frame_thread() && gate::boot_phase() == 3
}

/// The number of a name that ends at its first 0.
fn number(name: &[u8]) -> u32 {
    wing_notes::number(name.split(|&letter| letter == 0).next().unwrap_or(name))
}

/// The mission script `script` by the number of its name, the same on every PC.
pub(super) fn hearer(script: Address) -> u32 {
    number(&looks::name_of(script))
}

/// The script that runs, by the number of its name. None: none does.
pub(super) fn who() -> Option<u32> {
    Some(match script_rng::running()? {
        Running::Mission(cue) => number(&looks::name_of(Address::new(cue))),
        Running::Ship(_) => number(&script_rng::running_name::<NAME>()),
    })
}

/// The values `all` as one number, the same on every PC that has the same ones.
fn sum_of(all: impl Iterator<Item = Address>) -> u64 {
    let mut writer = Writer::new(&ROOM, leave::key_by_all, |_| ()).for_comparing();
    all.for_each(|own| {
        // That there is one of its kind can be seen all the same.
        writer.word(own.load_plain::<u32>());
        writer.value(own);
    });
    let words = writer.end().unwrap_or(WORDS);
    lockstep::mix(values::sum(&ROOM[..words]) ^ writer.count() as u64)
}

/// A script writes: at whom, under what name, and what, X4's three values. Only of a script every PC runs it is noted: not of
/// one that such a script, or X4 meanwhile, starts for a ship or station in an owned sector (`starts`). What that one notes down
/// before it runs came with the scope of who started it, and looked like everybody's, on its owner's PC alone. And not of the
/// script of a course on a player's map, which is that PC's own (`at_once::is_a_courses`).
pub(super) fn wrote(all: [Address; 3]) {
    if !watches() || !told::is_common() || starts::now() || is_an_owners(all[0]) || dice::is_in_a_course() {
        return;
    }
    let Some(who) = who() else { return };
    let under = asked::note(all[1]).map_or(0, |own| wing_notes::number(own.bytes()));
    // One made on this PC alone has a number of its own here: that it is one is all there is to say.
    let its_number = |cue| if routes_resolve::is_own(cue) { 1 } else { cue };
    let is_cue = all[0].load_plain::<u32>() == value::SCRIPT_VALUE_TYPE_CUE;
    if is_cue {
        let cue = all[0].offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>();
        BY_CUE.add(who, lockstep::mix(its_number(cue)));
    }
    let said = sum_of(all.into_iter().skip(usize::from(is_cue)));
    let sum = lockstep::seed(said, u64::from(who), u64::from(is_cue), 0, 0, 0);
    BY_SCRIPT.add(who, sum);
    BY_NAME.add(under, sum);
    writes::write_down(who, all);
    woken::wrote(sum);
    WRITTEN_NOW.fetch_add(1, Relaxed);
    STEP.store(gate::tick(), Relaxed);
}

/// The place of the script `who` in the sums by script.
pub(super) const fn place_of(who: u32) -> u32 {
    who % SCRIPTS as u32
}

/// The value at `at` in the words the sums are made of: its type first. They hold until the next value is looked at.
pub(super) fn words_of(at: Address) -> &'static [Cell<u32>] {
    let mut writer = Writer::new(&ROOM, leave::key_by_all, |_| ()).for_comparing();
    writer.word(at.load_plain::<u32>());
    writer.value(at);
    &ROOM[..writer.end().unwrap_or(WORDS)]
}

/// The value at `at` is the script of a ship, a station or a person in a sector with an owner.
fn is_an_owners(at: Address) -> bool {
    if at.load_plain::<u32>() != ai_script_context::SCRIPT_REF_TYPE {
        return false;
    }
    let its = at.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<usize>();
    let script = its.checked_sub(ai_script_context::SCRIPT_REF_BASE);
    script.is_some_and(|own| super::decides(local::context_sector(own)) != Decides::Everyone)
}

/// The value `n` of the event in `script`, as X4 holds it; that of a thing by its key. A text, a list or a table is an
/// address, another one on each PC: 0.
fn held(script: Address, n: usize) -> u64 {
    let its = script.offset(FIRST + n * VALUE);
    let is_address = values::is_counted(its.load_plain::<u32>());
    let raw = || if is_address { 0 } else { its.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>() };
    events::component_in(script, n).map_or_else(raw, |own| leave::key_by_all(own).unwrap_or(0))
}

/// What the things the event in `script` names add to its keyword.
fn marks(script: Address) -> u32 {
    (0..VALUES)
        .filter_map(|i| events::component_in(script, i))
        .filter_map(|runtime| registry::find(runtime).map(|at| (runtime, Address::of(at))))
        .map(|(runtime, own)| {
            let is_inside = super::decides(local::sector_key(own.value())) != Decides::Everyone;
            let inside = if is_inside { INSIDE } else { 0 };
            inside | if leave::key_by_all(runtime).is_none() { ALONE } else { 0 }
        })
        .fold(0, |all, own| all | own)
}

/// The mission script `script` hears its event at once; `how`: added to the keyword.
pub(super) fn heard(script: Address, how: u32) {
    if !watches() || at_once::is_a_courses(script) {
        return;
    }
    let keyword = script.offset(script_event_handler::EVENT_ID).load_plain::<u32>();
    let all = (0..VALUES).map(|i| script.offset(FIRST + i * VALUE));
    let hearer = hearer(script);
    let sum = lockstep::seed(sum_of(all), u64::from(keyword), u64::from(hearer), 0, 0, 0) as u32;
    STEP.store(gate::tick(), Relaxed);
    let is_by_one = script_rng::running().is_some();
    if is_by_one {
        BY_SCRIPTS[0].fetch_add(1, Relaxed);
        BY_SCRIPTS[1].fetch_add(sum, Relaxed);
    }
    let kind = keyword | how | marks(script) | if is_by_one { BY_A_SCRIPT } else { 0 };
    if kind == NEARER {
        let key = events::component_in(script, 0).and_then(leave::key_by_all).unwrap_or(0);
        LEVELS.add(core::array::from_fn(|i| if i == 0 { key } else { held(script, i) }));
    }
    let place = EVENTS.iter().find(|own| matches!(own[0].load(Relaxed), 0) || own[0].load(Relaxed) == kind);
    let Some([own, many, sums]) = place else {
        MORE.fetch_add(1, Relaxed);
        return;
    };
    own.store(kind, Relaxed);
    many.fetch_add(1, Relaxed);
    sums.fetch_add(sum, Relaxed);
}

/// Everything goes into `row`, and is 0 again. False: there was nothing.
fn take(row: &mut Row<'_>) -> bool {
    let written = WRITTEN_NOW.swap(0, Relaxed);
    let by = BY_SCRIPTS.each_ref().map(|own| own.swap(0, Relaxed));
    let is_any = written != 0 || by[0] != 0 || EVENTS[0][0].load(Relaxed) != 0;
    row.append_text("SECTOR_OWNER_WROTE").u64("tick", STEP.load(Relaxed)).uint("n", written);
    BY_SCRIPT.take(row, "s");
    BY_NAME.take(row, "v");
    BY_CUE.take(row, "c");
    row.key("e");
    for own in &EVENTS {
        let [kind, many, sum] = own.each_ref().map(|own| own.swap(0, Relaxed));
        if kind != 0 {
            row.append_hex(kind).append_text(":").append_uint(many).append_text(":");
            row.append_hex(sum & 0xffff).append_text(",");
        }
    }
    row.uint("more", MORE.swap(0, Relaxed)).uint("by", by[0]).hex("by_sum", by[1]);
    is_any
}

/// The next step is about to begin: the row of the one before goes into the log, by the watch's thread.
pub(crate) fn step_begin() {
    if !asks::wanted() || !super::requested() {
        return;
    }
    let step = STEP.load(Relaxed);
    writes::show();
    just_put::show();
    woken::show();
    write(take);
    write(|row| {
        row.append_text("SECTOR_OWNER_LEVELS ").u64("tick", step);
        LEVELS.take(row)
    });
}

/// A row of its own for what `take` puts in it. False: there was nothing, so there is no row.
pub(super) fn write(take: impl FnOnce(&mut Row<'_>) -> bool) {
    let mut text = [0u8; LINE];
    let mut row = Row::begin(&mut text);
    row.append_text("[X4LAN] NATIVE_GATE ");
    if take(&mut row) {
        row.append_text("\r\n");
        let length = usize::try_from(row.end()).unwrap_or(0);
        note_aside::write(&text[..length]);
    }
}

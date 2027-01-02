//! What comes out of a sector one PC works out for all, and a mission script waits for: a ship destroyed, docked, a
//! signal of its pilot. X4 hands every kind of event to a mission script in one form, the event's keyword and four
//! values, through one function (determinism/scripts/md/script_rng_hooks). An event from inside is not handed over
//! there, on no PC; the owner writes the form down, and at the sector's next carry, when it is the same everywhere, every
//! PC, the owner too, hands it to the same script in the same order.
//! Goal: a mission script never knows on which PC a sector is worked out.
//!
//! WHAT AN EVENT IS ABOUT stands in its first value, and where nobody in a sector has sent it that says whose it is
//! (`thing`). When a person comes into the physics X4 tells it in the name of the universe, leaves the first value empty and
//! puts the person into the second. So nobody was found, the event was everybody's, and each PC's scripts heard of every
//! person near its own player, in whosever sector. MEASURED (near93-first, rule `near`): in step 1,046 X4 made a small ship
//! of its mass traffic beside player 2, on that PC alone; the script that moves people began for its pilot there in step
//! 1,056, on no other PC, and from then on they numbered things differently.
//! Now somebody only one PC has is heard of on none (`sown_ev_persons_alone`), somebody all have on all of them in the same
//! step (`sown_ev_persons`, `_sum`: the same on every PC). That holds when the sector is everybody's again, too: another
//! PC's player comes near, and X4 tells of the person there and then on that PC alone.
//! X4 tells two more in this way, in the name of the player: a leak is repaired, or a part of a ship or a station. The
//! missions that ask for a repair wait for that (READING). `sown_ev_repairs` counts them, the same on every PC.
//! And what it tells a player of a deed of theirs or of a thing they own: posted on the player, so the player's sector
//! would have decided, wherever the fight was (`theirs`).
//! X4 has 29 kinds of events that leave the first value empty. All others come from a thing that lies in a sector, or X4
//! hands them over at once, in the Move of the sector or in a step all PCs share: there it is known whose they are.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::md_keyword::proposed::EVENT_NPC_CREATED;
use x4::data::{
    ai_script_context, component, cue, event_record, script_event_handler, script_event_record, value,
};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, registry};

use super::hearers::Lists;
use super::reached::{Place, reached};
use super::values::{self, Maker, Reader, VALUE, Writer};
use super::{
    Decides, afoot, aimed, answers, asks, at_once, attention, bails, boarding_waits, budgets, builders,
    clicks, crossed, decides, expands, handed_near, happened, hired, hulls, hurt, last_near, late, leave,
    local, looks, persons, picked, region_things, remains, script_ends, sent, sights, spoken, theirs,
    touched, tunnel_ends, turns, underway, waited, wrote, zones,
};
use crate::determinism::creation::runtime_ids::routes_resolve;
use crate::determinism::creation::world_created::CREATED_BIT;
use crate::determinism::scripts::md::script_rng::{self, Running};
use crate::determinism::scripts::md::script_rng_hooks;
use crate::players::slots::pilot_death::in_name::{Heard, Name};

/// The values of an event.
pub(super) const VALUES: usize = 4;
/// Where the first one stands in the script that hears it.
pub(super) const FIRST: usize = script_event_handler::EVENT_ID + script_event_record::FIRST_VALUE_TYPE;
/// A mission script that waits for its events.
const WAITING: u32 = 1;
/// Words kept back at most: 2 MB. The most in use so far is in the row.
/// MEASURED (q67-first): 23,000 events in 600 steps, nearly all of them signals to an object, 26 words each when they were
/// written once for every script that hears them. That ran over. X4 hands one signal to the galaxy to every script that
/// waits for any signal to it, so an event is written once, with its scripts behind it, and a list of them once (`hearers`).
const ROOM: usize = 1 << 19;
/// Words the events kept back may take at most once each has its scripts behind it, as a carry sends them: half of a
/// carry's room (`pieces::ROOM`). C's file, which takes those of sectors without a turn, has room for `ROOM` words.
const WHOLE: usize = 1 << 21;
/// Words of the lists of scripts.
const LISTS_ROOM: usize = 1 << 17;
/// Words before an event's values: how many follow in all, the sector it came from (two; 0: not known), the keyword, the
/// step it happened in, how many words the values take, with what stands in front of them (`hurt`, `picked`, `sights`, `aimed`).
pub(super) const HEAD: usize = 6;
/// Words that name a script that is to hear it: key (two), how and in whose name (`NAME`), path (two).
pub(super) const HEARER: usize = 5;
/// X4's events of a transfer that is over: for all who listen, and for one of the player's own. Who hears of it asks the
/// deal for its ware and its sides, and that goes with the end of its ship's order, long before the sector's turn.
pub(super) const OVER: [u32; 2] = [0x4f0, 0x4f3];
/// A player has repaired a leak, or a part of something.
const REPAIRED: [u32; 2] = [0x5e8, 0x5e9];
/// X4's event of a rock out of a region that was mined away: the sector, the rock, who mined it.
const ROCK_MINED: u32 = 0x52d;
/// X4's events of a thing that came into a space, and of one that left it: the space, the thing.
const PASSAGES: [u32; 2] = [0x4af, 0x4b0];
/// X4's events of a thing that a player is nearer to now, or farther from: the thing, how near (`attention`); that its rooms
/// go, for nobody is in it or beside it any more; and of a ship and a bay that was kept for it, which lets it go then, too.
/// X4 raises them all in one call (SetAttention, 0x3d5660), and at once.
const NEARNESS: [u32; 4] = [0x4ed, ROOMS_GO, 0x4da, 0x4db];
/// The one of them that says so of the rooms (`rooms_go`).
pub(super) const ROOMS_GO: u32 = 0x5d2;
/// X4's events of a bay: a ship has got one (for the ship, and for where the bay is), and has it no longer.
const BAYS: [u32; 4] = [0x4d8, 0x4d9, 0x4da, 0x4db];
/// The numbers the log has for these when every PC hears of them by itself (`asks`),
const HEARD: u32 = 0x4005;
/// and when that is while a sector's state is written into this PC's world, outside of that sector's Move.
const WRITTEN: u32 = 0x4006;
/// X4's number of the property `size`.
const SIZE: u32 = 0x4b1;
/// Kinds counted one by one, at most.
const KINDS: usize = 48;
/// Kinds named in the row, at most.
const KINDS_SHOWN: usize = 16;

/// How a mission script is named: by its portable key,
const BY_KEY: u32 = 0;
/// or by its runtime ID, for one made since the start: every PC makes the same ones in the same order.
const BY_NUMBER: u32 = 1;
/// Above it stands in whose name the script hears the event (`in_name`).
const NAME: u32 = 1;
const _: () = assert!(Name::BITS + NAME <= u32::BITS);

/// X4's release of an event's form.
type ClearFn = extern "C" fn(Address);

/// The events kept back, on the frame thread: for each the words of `HEAD`, how much hull and shield had been left of what it
/// is about (`hurt`) and in the holds (`picked`), the four values, then the scripts that are to hear it, in X4's order (`HEARER` each); for more than one
/// script the place of their list in `LISTS` instead, once the next event has come.
static KEPT: [Cell<u32>; ROOM] = [const { Cell::new(0) }; ROOM];
/// Words of it in use.
static USED: AtomicUsize = AtomicUsize::new(0);
/// There may be one of `OVER` in it.
static HAS_OVER: AtomicBool = AtomicBool::new(false);
/// See `is_telling`.
static TELLING: AtomicBool = AtomicBool::new(false);
/// Where the last event of it begins; `NONE`: there is none another script could be added to.
static LAST: AtomicUsize = AtomicUsize::new(NONE);
/// No event.
const NONE: usize = usize::MAX;
/// The lists of scripts the events name.
static LISTS: Lists<LISTS_ROOM> = Lists::new();
/// Words the events take with their scripts behind them.
static WIDE: AtomicUsize = AtomicUsize::new(0);
/// The most of them.
static WIDEST: AtomicU64 = AtomicU64::new(0);
/// The step of this world in which the events took more than half of their room for the first time, with their scripts or
/// without; 0: they never did.
static HALF: AtomicU64 = AtomicU64::new(0);

/// Words of it in use at most.
static FULLEST: AtomicU64 = AtomicU64::new(0);
/// Events kept back that another script before had been to hear: only the script was written down.
static JOINED: AtomicU64 = AtomicU64::new(0);

/// Events kept back by the owner in the session.
static HELD: AtomicU64 = AtomicU64::new(0);
/// Events of a sector another PC decides for, dropped here.
static DROPPED: AtomicU64 = AtomicU64::new(0);
/// Events handed over at a carry, on every PC the same.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Those of them that were heard in the name of a player, on every PC the same,
static NAMED: AtomicU64 = AtomicU64::new(0);
/// and those whose player's scope did not open, which must be none.
static UNSCOPED: AtomicU64 = AtomicU64::new(0);
/// Their script no longer waited, on every PC the same.
static DEAF: AtomicU64 = AtomicU64::new(0);
/// Their script was gone, on every PC the same.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Events about a thing only the owner has: nobody outside is told, on no PC.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Those of them, and of all kept back, about a person who came into the physics;
static PERSONS_ALONE: AtomicU64 = AtomicU64::new(0);
static PERSONS_HELD: AtomicU64 = AtomicU64::new(0);
/// those handed over, and what they said: the same on every PC.
static PERSONS: AtomicU64 = AtomicU64::new(0);
static PERSONS_SUM: AtomicU64 = AtomicU64::new(0);
/// Those of `REPAIRED` handed over: the same on every PC.
static REPAIRS: AtomicU64 = AtomicU64::new(0);
/// Events with no room or no script to name: nobody is told, on no PC.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Events of what a carry changes, heard by nobody.
static QUIET: AtomicU64 = AtomicU64::new(0);
/// Deaths handed over at once: every PC lets them go in the same step.
static DEATHS: AtomicU64 = AtomicU64::new(0);
/// Rocks of owned sectors that were mined away, heard of at once: every PC has X4 end them in the same step. The same on every PC.
static ROCKS: AtomicU64 = AtomicU64::new(0);
/// Which ones, and when: the same on every PC.
static ROCKS_SUM: AtomicU64 = AtomicU64::new(0);
/// The last such rock: its key, that of its miner (0: nobody), the bits of its size, and how much is in it of what there is
/// most. The same on every PC: the script makes Kha'ak come by all of that.
static ROCK_LAST: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// Events of `NEARNESS` in sectors with an owner: kept back by the owner, however X4 came to raise them,
static NEARNESS_KEPT: AtomicU64 = AtomicU64::new(0);
/// those of them raised while a record was done, which only the owner's scripts would have heard, and at once,
static NEARNESS_WRITTEN: AtomicU64 = AtomicU64::new(0);
/// those of the other PCs, dropped,
static NEARNESS_OTHERS: AtomicU64 = AtomicU64::new(0);
/// and those handed over, by their place in `NEARNESS`: the same on every PC.
static NEARNESS_TOLD: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// Events of `BAYS` about something that only this PC has: no script hears of them. Each PC's own.
static BAYS_ALONE: AtomicU64 = AtomicU64::new(0);
/// Events about a billboard, or what else X4 put up for this PC's player to see: no script hears of them. Each PC's own.
static SIGNS_ALONE: AtomicU64 = AtomicU64::new(0);
/// Looks of conditions at such a rock, answered at once: the same on every PC.
static ROCK_LOOKS: AtomicU64 = AtomicU64::new(0);
/// The same at a ship or a station that dies.
static DEAD_LOOKS: AtomicU64 = AtomicU64::new(0);
/// Those only their owner had, for all it knew: nobody hears of them, on no PC.
static ROCKS_ALONE: AtomicU64 = AtomicU64::new(0);
/// Things a told event named that this PC does not have, once for each script that heard it,
static LACKS: AtomicU64 = AtomicU64::new(0);
/// one number made of them, in no order: both the same on every PC, or a script heard of nothing on one of them alone,
static LACKS_SUM: AtomicU64 = AtomicU64::new(0);
/// and the last one: its key, the kind of the event, the step.
static LACK_LAST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// The kind of the event that is handed over now.
static TOLD_KIND: AtomicU32 = AtomicU32::new(0);
/// Events asked for on another thread, which nothing here looks at.
static OTHER_THREAD: AtomicU64 = AtomicU64::new(0);

/// X4's functions this needs are those we know.
pub(crate) fn prepared() -> bool {
    values::prepared() && looks::prepared() && hulls::prepared()
}

/// Nothing is kept back any longer: another session begins.
pub(super) fn forget() {
    USED.store(0, Relaxed);
    LAST.store(NONE, Relaxed);
    WIDE.store(0, Relaxed);
    HALF.store(0, Relaxed);
    HAS_OVER.store(false, Relaxed);
    PERSONS_SUM.store(0, Relaxed);
    ROCKS_SUM.store(0, Relaxed);
    ROCK_LAST.iter().chain(&LACK_LAST).chain([&LACKS, &LACKS_SUM]).for_each(|own| own.store(0, Relaxed));
    LISTS.clear();
    waited::forget();
}

/// How often each of some kinds came.
pub(super) struct Kinds([(AtomicU32, AtomicU32); KINDS]);

impl Kinds {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self([const { (AtomicU32::new(0), AtomicU32::new(0)) }; KINDS])
    }

    /// `kind` (not 0) came once more.
    pub(super) fn add(&self, kind: u32) {
        let own = self.0.iter().find(|(own, _)| matches!(own.load(Relaxed), 0) || own.load(Relaxed) == kind);
        if let Some((own, count)) = own {
            own.store(kind, Relaxed);
            count.fetch_add(1, Relaxed);
        }
    }

    /// `key=kind:count+kind:count..`, in hex and decimal, in the order they first came.
    pub(super) fn show(&self, row: &mut Row<'_>, key: &str) {
        row.key(key);
        for (i, (kind, count)) in self.0.iter().take(KINDS_SHOWN).enumerate() {
            let kind = kind.load(Relaxed);
            if kind == 0 {
                break;
            }
            if i > 0 {
                row.append_char(b'+');
            }
            row.append_hex(kind).append_char(b':').append_uint(count.load(Relaxed));
        }
    }
}

/// Keywords kept back.
static KEYWORDS: Kinds = Kinds::new();
/// Types of values that could not be sent.
static REFUSED: Kinds = Kinds::new();
/// Keywords of `LOST`.
static LOST_KINDS: Kinds = Kinds::new();
/// Keywords of the events a script every PC runs heard at once, or would have, about something that only this PC has.
static ALONE_KINDS: Kinds = Kinds::new();

/// One more.
pub(super) fn count(counter: &AtomicU64) {
    counter.fetch_add(1, Relaxed);
}

/// `run` on some PCs alone: the `counters`, which are the same on all of them, stay as they were.
pub(super) fn uncounted<const N: usize>(counters: [&AtomicU64; N], run: impl FnOnce()) {
    let before = counters.map(|counter| counter.load(Relaxed));
    run();
    counters.into_iter().zip(before).for_each(|(counter, before)| counter.store(before, Relaxed));
}

/// The runtime ID and the address of the object the event is about, in the script `handler` that hears it.
pub(super) fn about(handler: Address) -> Option<(u64, Address)> {
    let runtime = thing(handler)?;
    Some((runtime, Address::of(registry::find(runtime)?)))
}

/// The runtime ID of what the event is about, whether it is there still or not: in the first value, or in the second where
/// X4 leaves the first one empty.
pub(super) fn thing(handler: Address) -> Option<u64> {
    let keyword = handler.offset(script_event_handler::EVENT_ID).read::<u32>()?;
    let is_second = keyword == EVENT_NPC_CREATED || REPAIRED.contains(&keyword);
    component_in(handler, usize::from(is_second))
}

/// The runtime ID in the value `n` of the event in the script `handler`; None: it is no component.
pub(super) fn component_in(handler: Address, n: usize) -> Option<u64> {
    let its = handler.offset(FIRST + n * VALUE);
    let kind = its.read::<u32>()?;
    its.offset(value::SCRIPT_VALUE_PAYLOAD).read::<u64>().filter(|_| kind == value::TYPE_COMPONENT)
}

/// This PC's number of the trade in the value `n` of the event in the script `handler`; None: it is none.
pub(super) fn deal_in(handler: Address, n: usize) -> Option<u64> {
    let its = handler.offset(FIRST + n * VALUE);
    let kind = its.read::<u32>()?;
    its.offset(value::SCRIPT_VALUE_PAYLOAD).read::<u64>().filter(|_| kind == values::DEAL)
}

/// The number of the boarding in the value `n` of the event in the script `handler`; None: it is none.
pub(super) fn boarding_in(handler: Address, n: usize) -> Option<u64> {
    let its = handler.offset(FIRST + n * VALUE);
    let kind = its.read::<u32>()?;
    its.offset(value::SCRIPT_VALUE_PAYLOAD).read::<u64>().filter(|_| kind == values::OPERATION)
}

/// Who works out what raised the event `handler` is about to hear, and in which sector. A script that runs around it
/// decides alone: a mission script runs on every PC, a ship's script where its ship is worked out, whatever object it
/// signals. Else X4 raised it: the sector that moves, or the one the event's source or its object lies in. The end of a
/// line that every PC says is everybody's wherever the speaker is (`spoken`), and so are what a player does (`clicks`) and the
/// plan of a station that X4 has laid out on every PC (`expands`).
/// What X4 tells a player of a fight, a thing or a deal of theirs belongs to the sector it happened in (`theirs`), and what it
/// tells of a drive or a mode of theirs to the player's own, also when a script of every PC has started that. And what it says of
/// a person whose next animation such a script begins is told by whoever works that person out (`persons::begins`), and so is who
/// leaves what and who comes into what while such a script puts somebody somewhere (`sent`).
pub(super) fn raised_by(handler: Address) -> (Decides, u64) {
    if let Some(known) = theirs::of_a_drive(handler) {
        return known;
    }
    if let Some(known) = persons::begins() {
        return known;
    }
    if let Some(known) = sent::tells(|| handler.offset(script_event_handler::EVENT_ID).read::<u32>()) {
        return known;
    }
    match script_rng::running() {
        Some(Running::Mission(_)) => return (Decides::Everyone, 0),
        Some(Running::Ship(context)) => return of_script(context),
        None => {}
    }
    if clicks::is_ones_own(handler) {
        return (Decides::Everyone, 0); // as if nobody owned the place: heard at once, and here alone
    }
    if local::in_sector() {
        return (Decides::Here, local::moving());
    }
    if let Some(sector) = late::sender() {
        // Handed over meanwhile: only the PC that worked it out knows of the signal, so nobody hears it.
        return match in_sector(sector) {
            (Decides::Everyone, _) => (Decides::Elsewhere, sector),
            known => known,
        };
    }
    if spoken::is_everybodys(handler) || expands::is_laid_out(handler) {
        return (Decides::Everyone, 0);
    }
    if let Some(known) = theirs::raised_by(handler) {
        return known;
    }
    let known = match in_sector(local::source_sector()) {
        (Decides::Everyone, _) => {
            about(handler).map_or((Decides::Everyone, 0), |(_, object)| underway::who(object))
        }
        known => known,
    };
    if known.0 != Decides::Everyone && clicks::is_everybodys(handler) {
        return (Decides::Everyone, 0);
    }
    known
}

/// Who works out the sector `key`, and the sector.
pub(super) fn in_sector(key: u64) -> (Decides, u64) {
    (decides(key), key)
}

/// Who works out the script `context` of a ship or a station, and in which sector.
pub(super) fn of_script(context: usize) -> (Decides, u64) {
    let entity = Address::new(context).offset(ai_script_context::ENTITY).read::<usize>().unwrap_or(0);
    in_sector(local::sector_key(entity))
}

/// The event is a death every PC lets go in the same step (`leave`), or the end of one without a hull that all PCs were asked
/// for in the same step (`script_ends`).
pub(super) fn is_death(handler: Address) -> bool {
    let keyword = handler.offset(script_event_handler::EVENT_ID).read::<u32>();
    keyword == Some(script_event_record::proposed::DESTROYED)
        && about(handler).is_some_and(|(runtime, victim)| match leave::is_kept(victim) {
            true => leave::key_of(runtime).is_some(),
            false => script_ends::is_alike(runtime, victim),
        })
}

/// The key of the rock whose end `handler` is about to hear of; 0: it has none. None: the event is another one.
/// X4 posts it on the sector, in the step in which the rock ends, and the one script that waits for it asks how large the rock
/// is, where it lies and what is in it: for some Kha'ak come. Told like other events it came 20 steps later, and by then X4 had
/// taken the rock away on one PC and not on the other. MEASURED (near98-rate, step 7,153): the owner no longer had it, so only the
/// other PC's script went on, and the two parted. A rock ends by a record, in the same step on every PC, so they hear of it
/// at once, as of any death (`is_death`), while all of them still have it.
fn mined(handler: Address) -> Option<u64> {
    let keyword = handler.offset(script_event_handler::EVENT_ID).read::<u32>();
    (keyword == Some(ROCK_MINED)).then(|| component_in(handler, 1).and_then(leave::key_by_all).unwrap_or(0))
}

/// Every PC hears of the end of the rock with the key `rock`: what the script that hears it asks for. MEASURED (near99-long,
/// step 7,739): all heard of one rock in one step, and on player 2's PC the script did not go on. It asks whether the rock is
/// there, how large it is and who mined it.
fn note_rock(handler: Address, rock: u64) {
    let miner = component_in(handler, 2).and_then(leave::key_by_all).unwrap_or(0);
    let own = component_in(handler, 1).and_then(registry::find).map(Address::of);
    let size = own.and_then(|own| answers::plain(own, SIZE)).map_or(0, |[_, held]| held);
    let much = own.map_or(0, |own| region_things::much_in(own).into());
    ROCK_LAST.iter().zip([rock, miner, size, much]).for_each(|(to, own)| to.store(own, Relaxed));
    let sum = lockstep::seed(ROCKS_SUM.load(Relaxed), gate::tick(), rock, miner, size, much);
    ROCKS_SUM.store(sum, Relaxed);
}

/// The conditions of the script `script` look at the thing at `object`, the rock of whose end it hears: X4 answers at once.
/// The rock is there on every PC in this step (`mined`), and as large on each. MEASURED (test-goon-0503, near99-long): put off
/// like any other look into an owned sector the conditions were checked again 15 to 24 steps later, with the owner's word, and
/// by then X4 had taken the rock away on one PC: there the script stopped, on the other it went on and took two shared numbers.
/// The same of a ship or a station that dies (`is_death`): when the conditions were checked again it was gone everywhere, so the
/// script missed the death on every PC (READING; X4's own boarding asks a dying ship for its marines).
pub(super) fn looks_at_what_ended(script: Address, object: usize) -> bool {
    let Some(rock) = is_its_end(script, attention::runtime_of(Address::new(object))) else { return false };
    if !rock && !is_death(script) {
        return false;
    }
    count(if rock { &ROCK_LOOKS } else { &DEAD_LOOKS });
    true
}

/// The event in `script` is the end of the thing `runtime`: Some(true): of a rock that was mined; None: it is not.
pub(super) fn is_its_end(script: Address, runtime: u64) -> Option<bool> {
    let keyword = script.offset(script_event_handler::EVENT_ID).read::<u32>()?;
    let is_rock = keyword == ROCK_MINED;
    let is_end = is_rock || keyword == script_event_record::proposed::DESTROYED;
    (is_end && component_in(script, is_rock.into()) == Some(runtime)).then_some(is_rock)
}

/// The log's line for a ship that came into a space or left it, when a mission script hears of that at once. Which ship, and
/// of which space: `HEARD` or `WRITTEN` (`asks`). MEASURED (hl99-loop, steps 3,553 and 3,554): the script that follows the ships
/// around the player heard that one had left a step later on player 2's PC, and no row said which.
fn note_passage(handler: Address, how: u32) {
    let keyword = handler.offset(script_event_handler::EVENT_ID).load_plain::<u32>();
    if !PASSAGES.contains(&keyword) || !asks::wanted() {
        return;
    }
    let ship = component_in(handler, 1).and_then(registry::find).map(Address::of);
    if let Some(ship) = ship {
        let space = component_in(handler, 0).and_then(leave::key_by_all).unwrap_or(0);
        asks::answered(0, ship.value(), how, space << 1 | u64::from(keyword == PASSAGES[1]));
    }
}

/// Whether events are looked at now, on this thread.
pub(super) fn looks() -> bool {
    super::requested() && gate::boot_phase() == 3
}

/// X4 is about to hand an event to the mission script `script`. True: X4 must not, it goes with the next carry.
pub(crate) fn hold(script: Address) -> bool {
    if !looks() {
        return false;
    }
    if !gate::on_frame_thread() {
        count(&OTHER_THREAD);
        return false;
    }
    if builders::is_asking() {
        // every PC's heard the site itself
    } else if is_a_strangers(script) {
        count(&PERSONS_ALONE);
    } else if boarding_waits::lays_aside(script)
        || at_once::is_of_one_gone(script)
        || tunnel_ends::is_its_end(script)
    {
        // counted there
    } else if crossed::is_silent(script) {
        count(&crossed::SILENCED);
    } else if afoot::is_silent(script) || theirs::is_at_a_rock(script) {
        // counted there
    } else if let Some((who, sector)) = nearness(script) {
        NEARNESS_WRITTEN.fetch_add(leave::is_as_is().into(), Relaxed);
        if who == Decides::Here {
            count(&NEARNESS_KEPT);
            attention::raised(script);
            keep(script, sector);
        } else {
            count(&NEARNESS_OTHERS);
        }
    } else if let Some((who, sector)) = theirs::in_a_record(script) {
        if who == Decides::Here {
            keep(script, sector);
        } else {
            count(&DROPPED);
        }
    } else if leave::is_as_is() {
        if local::in_sector() {
            count(&QUIET);
        } else if !is_one_pcs(script) {
            last_near::settle(script);
            note_passage(script, WRITTEN);
            wrote::heard(script, wrote::WRITTEN);
            handed_near::heard(script);
            at_once::heard(script);
            zones::heard(script);
            return false;
        }
    } else {
        let rock = mined(script);
        match raised_by(script) {
            (Decides::Everyone, _) if is_one_pcs(script) => {}
            (Decides::Everyone, _) => {
                last_near::settle(script);
                note_passage(script, HEARD);
                wrote::heard(script, 0);
                touched::heard();
                handed_near::heard(script);
                at_once::heard(script);
                zones::heard(script);
                return false;
            }
            _ if is_death(script) => {
                count(&DEATHS);
                script_ends::heard(script);
                return false;
            }
            _ if rock.is_some_and(|key| leave::ended_for_all(key, gate::tick())) => {
                count(&ROCKS);
                note_rock(script, rock.unwrap_or(0));
                return false;
            }
            (Decides::Here, _) if rock.is_some() => count(&ROCKS_ALONE),
            (Decides::Here, sector) => {
                if script.offset(script_event_handler::EVENT_ID).read::<u32>()
                    == Some(script_event_record::proposed::DESTROYED)
                {
                    script_ends::is_kept_back(script);
                }
                keep(script, sector);
            }
            (Decides::Elsewhere, _) => count(&DROPPED),
        }
    }
    if script.offset(cue::STATE).read::<u32>() == Some(WAITING) {
        clear(script);
    }
    true
}

/// The event in `script` says how near a player is to a thing in a sector with an owner: who works that one out, and the sector.
/// X4 goes by the views that count on this PC, so this is the owner's to tell, whatever X4 was at when it raised it: also
/// while a record is done, when each PC's scripts hear all else by themselves. MEASURED (hl03-near, step 3,081): a yard beside
/// player 2 put a new ship into the world, on every PC in the same step; on player 2's PC alone it was near somebody, so the
/// script that follows the ships around the player began for it there and on no other PC, and took two numbers.
/// By the rule `far` every PC counts all players' views, and hears the same.
/// What else X4 raises in the same call goes the same way (READING: a ship and a station say there that their rooms go,
/// 0x4d4da0 and 0x464160, and a bay lets go of the ship it was kept for, 0x534690).
pub(super) fn nearness(script: Address) -> Option<(Decides, u64)> {
    let keyword = script.offset(script_event_handler::EVENT_ID).read::<u32>()?;
    if !NEARNESS.contains(&keyword) {
        return None;
    }
    let (_, object) = about(script)?;
    let sector = local::sector_key(object.value());
    // In the moment a sector changes hands it has nobody, and its owner tells all the same.
    let who = if crossed::SILENT.contains(&keyword) { handed_near::decides(sector) } else { decides(sector) };
    Some((who, sector)).filter(|&(who, _)| is_told(keyword, attention::is_on(), who))
}

/// See `nearness`: such an event is for the owner to tell; `is_apart`: each PC counts the views of its own places alone.
pub(super) fn is_told(keyword: u32, is_apart: bool, who: Decides) -> bool {
    NEARNESS.contains(&keyword) && is_apart && who != Decides::Everyone
}

/// A person came into the physics who was made under an owner: that one has a number of the PC's own list, on every PC and
/// for good. No script heard of it then (`keep`), so none does later, whoever works the sector out.
fn is_a_strangers(script: Address) -> bool {
    let keyword = script.offset(script_event_handler::EVENT_ID).read::<u32>();
    keyword == Some(EVENT_NPC_CREATED) && thing(script).is_some_and(leave::only_here)
}

/// The event in `script`, which every PC's scripts hear by themselves, is about something that this PC alone has: it has a
/// runtime ID of this PC's own and no name all know. No other PC can hear of it, so a script they all run must not, either.
/// MEASURED (test-goon-0503, steps 8,886 and 13,565): the script that looks for a bay's marshal heard at once on one PC alone
/// that a drone had got a bay. That X4 had laid out the drone for that PC's own player is INFERENCE: the log had no name for it.
/// The kinds of all such events are counted (`sown_ev_alone_kinds`); those of `BAYS` are kept from the script.
/// NOT EVERY ONE COUNTED IS ONE PC'S: a thing made under an owner has a number of its own on every PC, and while it lies in no
/// sector, as a ship between two, nothing says that the others have it (`known::all_have`). Then every PC that has it says the
/// same here (MEASURED, near06-meet: ships both PCs had, as they left a sector). So no other kind is kept back by this alone.
/// So are all about a BILLBOARD, which each PC puts up for its own player: he may shoot one, and the script that counts what a
/// player shot begins an instance of itself for it, with a shared number, on his PC alone (READING; no game has shown it). In
/// a sector with an owner nobody heard of that before, either (`keep`). His statistic of billboards shot does not count it.
fn is_one_pcs(script: Address) -> bool {
    let is_alone = |&runtime: &u64| leave::only_here(runtime) && leave::key_told(runtime).is_none();
    let keyword = script.offset(script_event_handler::EVENT_ID).read::<u32>().unwrap_or(0);
    let is_bays = BAYS.contains(&keyword);
    if is_bays {
        reached(Place::Bays);
    }
    let mut alone = (0..VALUES).filter_map(|i| component_in(script, i)).filter(is_alone).peekable();
    if alone.peek().is_none() {
        return false;
    }
    ALONE_KINDS.add(keyword);
    let is_sign = !is_bays && alone.any(routes_resolve::was_for_looks);
    BAYS_ALONE.fetch_add(is_bays.into(), Relaxed);
    SIGNS_ALONE.fetch_add(is_sign.into(), Relaxed);
    is_bays || is_sign
}

/// The form of the event in `script` is empty again, as X4 leaves it when the event was not the one waited for.
pub(super) fn clear(script: Address) {
    event_record::function::CLEAR.as_c_fn::<ClearFn>()(script.offset(script_event_handler::EVENT_ID));
}

/// Write down the event from the sector `sector` the mission script `script` was to hear.
fn keep(script: Address, sector: u64) {
    let keyword = script.offset(script_event_handler::EVENT_ID).read::<u32>().unwrap_or(0);
    KEYWORDS.add(keyword);
    let is_person = u64::from(keyword == EVENT_NPC_CREATED);
    if about(script).is_some_and(|(runtime, _)| leave::key_of(runtime).is_none()) {
        count(&STRANGERS);
        PERSONS_ALONE.fetch_add(is_person, Relaxed);
        return;
    }
    PERSONS_HELD.fetch_add(is_person, Relaxed);
    if bails::is_spared(script) {
        return;
    }
    let used = USED.load(Relaxed);
    let wide = WIDE.load(Relaxed);
    let most = if turns::is_all_by_turns() { WHOLE } else { ROOM };
    let Some(words) = write(&KEPT[used..], sector, keyword, script).filter(|&words| wide + words <= most)
    else {
        return lose(keyword);
    };
    let (last, now) = add(&KEPT, &LISTS, LAST.load(Relaxed), used, words);
    if now - last > words {
        count(&JOINED);
    }
    LAST.store(last, Relaxed);
    USED.store(now, Relaxed);
    FULLEST.fetch_max(now as u64, Relaxed);
    let wide = wide + if now - last > words { HEARER } else { words };
    WIDE.store(wide, Relaxed);
    WIDEST.fetch_max(wide as u64, Relaxed);
    if HALF.load(Relaxed) == 0 && (now > ROOM / 2 || wide > most / 2) {
        HALF.store(gate::tick(), Relaxed);
    }
    if OVER.contains(&keyword) {
        HAS_OVER.store(true, Relaxed);
    }
    count(&HELD);
}

/// An event of this kind is lost.
fn lose(keyword: u32) {
    count(&LOST);
    LOST_KINDS.add(keyword);
}

/// An event of `words` words stands behind the `used` ones of `kept`, for one script: `join`. Another event than the last
/// one, which begins at `last`, follows that one's list of scripts. Where the last event begins now, and the words in use.
pub(super) fn add<const N: usize>(
    kept: &[Cell<u32>],
    lists: &Lists<N>,
    last: usize,
    used: usize,
    words: usize,
) -> (usize, usize) {
    let (begins, now) = join(kept, last, used, words);
    if begins != used {
        return (begins, now);
    }
    let at = settle(kept, lists, last, used);
    if at != used {
        (0..words).for_each(|i| kept[at + i].set(kept[used + i].get()));
    }
    (at, at + words)
}

/// No other script hears the event of `kept` that begins at `last` and is the last of the `used` words: its scripts go,
/// if they are more than one, and the place of their list stands there. The words in use.
pub(super) fn settle<const N: usize>(
    kept: &[Cell<u32>],
    lists: &Lists<N>,
    last: usize,
    used: usize,
) -> usize {
    let own = kept.get(last..used).unwrap_or_default();
    let (event, scripts) = cut(own);
    if scripts.len() <= HEARER {
        return used;
    }
    let Some(place) = lists.place(scripts) else { return used };
    scripts[0].set(place as u32);
    own[0].set(event.len() as u32);
    last + event.len() + 1
}

/// The words of a kept event, and what names its scripts: they themselves or the place of their list.
fn cut(own: &[Cell<u32>]) -> (&[Cell<u32>], &[Cell<u32>]) {
    let values = own.get(HEAD - 1).map_or(own.len(), |length| length.get() as usize);
    own.split_at(own.len().min(HEAD + values))
}

/// The words of a kept event, and its scripts.
fn whole<'a, const N: usize>(
    own: &'a [Cell<u32>],
    lists: &'a Lists<N>,
) -> (&'a [Cell<u32>], &'a [Cell<u32>]) {
    match cut(own) {
        (event, [place]) => (event, lists.at(place.get() as usize)),
        known => known,
    }
}

/// Lists no event of `kept` names go.
pub(super) fn tidy<const N: usize>(kept: &[Cell<u32>], lists: &Lists<N>) {
    let naming = |at: usize| {
        let places = each(kept).filter_map(|own| <&[_; 1]>::try_from(cut(own).1).ok());
        places.map(|[place]| place).filter(move |place| place.get() as usize == at)
    };
    lists.tidy(|at| naming(at).next().is_some(), |from, to| naming(from).for_each(|own| own.set(to as u32)));
}

/// An event of `words` words stands behind the `used` ones of `kept`, for one script. Is it the same as the last one, which
/// begins at `last`, its script is added there and the event itself goes: X4 hands one event to one script after the
/// other. Where the last event begins now, and the words in use.
pub(super) fn join(kept: &[Cell<u32>], last: usize, used: usize, words: usize) -> (usize, usize) {
    let event = words - HEARER;
    let same = last < used && (1..event).all(|i| kept[last + i].get() == kept[used + i].get());
    if !same {
        return (used, used + words);
    }
    (0..HEARER).for_each(|i| kept[used + i].set(kept[used + event + i].get()));
    kept[last].set(kept[last].get() + HEARER as u32);
    (last, used + HEARER)
}

/// The runtime ID of the object the value `i` of the event in `script` names; 0: it names none.
fn named(script: Address, i: usize) -> u64 {
    let [kind, held] = script.offset(FIRST + i * VALUE).load_plain::<[u64; 2]>();
    if kind as u32 == value::TYPE_COMPONENT { held } else { 0 }
}

/// The name of the mission script with the runtime ID `runtime`, and which of the two kinds it is; None: only this PC has it.
pub(super) fn name_of(runtime: u64) -> Option<(u64, u32)> {
    match leave::key_of(runtime) {
        Some(key) => Some((key, BY_KEY)),
        None if leave::only_here(runtime) => None,
        None => Some((runtime, BY_NUMBER)),
    }
}

/// This PC's runtime ID of the mission script with this name (`name_of`); 0: none.
pub(super) fn called(key: u64, how: u32) -> u64 {
    if how == BY_KEY { leave::runtime_of(key) } else { key }
}

/// Write the event for this one script into `room`; the words written, None when there is no room or no name for it.
fn write(room: &[Cell<u32>], sector: u64, keyword: u32, script: Address) -> Option<usize> {
    let (key, how) = name_of(script.offset(cue::ID).read::<u64>()?)?;
    let path = script_rng::cue_path(script.value())?;
    let mut out = Writer::new(room, leave::key_told, |kind| REFUSED.add(kind)).for_event();
    out.word(0);
    out.long(sector);
    out.word(keyword);
    out.word(gate::tick() as u32);
    out.word(0);
    let things = core::array::from_fn(|i| named(script, i));
    budgets::happens(keyword, things);
    hurt::beside(&mut out, sector, things);
    picked::beside(&mut out, sector, keyword, things[0]);
    sights::beside(&mut out, sector, keyword, things[0]);
    aimed::beside(&mut out, keyword, script);
    for i in 0..VALUES {
        out.value(script.offset(FIRST + i * VALUE));
    }
    out.long(key);
    out.word(how | Name::now(script).bits() << NAME);
    out.long(path);
    let words = out.end()?;
    room.first()?.set(words as u32 - 1);
    room.get(HEAD - 1)?.set((words - HEAD - HEARER) as u32);
    Some(words)
}

/// The event the mission script `script` is about to hear, with it alone behind it: `tell_event` hands it over from the second
/// word on. The words in `room`; None: see `write`.
pub(super) fn written(room: &[Cell<u32>], script: Address) -> Option<usize> {
    write(room, 0, script.offset(script_event_handler::EVENT_ID).read::<u32>()?, script)
}

/// The scripts of the last event are in their list, too (`settle`): the words in use.
fn settled() -> usize {
    let used = settle(&KEPT, &LISTS, LAST.swap(NONE, Relaxed), USED.load(Relaxed));
    USED.store(used, Relaxed);
    used
}

/// The first of the sectors `of` names that an event kept back came from; None: there is no such event.
pub(super) fn left_over(of: impl Fn(u64) -> bool) -> Option<u64> {
    first_from(&KEPT[..settled()], of)
}

/// See `left_over`, for the events in `kept`. An event whose sector is not known (0) goes with any turn.
pub(super) fn first_from(kept: &[Cell<u32>], of: impl Fn(u64) -> bool) -> Option<u64> {
    each(kept).map(from).find(|&sector| sector != 0 && of(sector))
}

/// The sector the event `own` came from.
fn from(own: &[Cell<u32>]) -> u64 {
    u64::from(own[1].get()) | u64::from(own[2].get()) << 32
}

/// The sector the first one of `OVER` that is kept back came from; None: there is none.
pub(super) fn over_from() -> Option<u64> {
    if !HAS_OVER.load(Relaxed) {
        return None;
    }
    let found = each(&KEPT[..settled()]).find(|&own| OVER.contains(&keyword_of(own))).map(from);
    HAS_OVER.store(found.is_some(), Relaxed);
    found
}

/// What the event `own` is.
fn keyword_of(own: &[Cell<u32>]) -> u32 {
    own[3].get()
}

/// The step the event `own` happened in.
fn step_of(own: &[Cell<u32>]) -> u32 {
    own[4].get()
}

/// Write the events kept back from the sectors `of` names into `out`, as they came, and keep the others; the bytes, None
/// when `out` is too small.
pub(super) fn take(out: &mut [u8], of: impl Fn(u64) -> bool) -> Option<usize> {
    take_those(out, |sector, _| of(sector))
}

/// The same for those `which` names by the sector and the keyword.
pub(super) fn take_those(out: &mut [u8], which: impl Fn(u64, u32) -> bool) -> Option<usize> {
    take_from(settled(), out, |own| which(from(own), keyword_of(own)))
}

/// `each_one` gets the sector and the keyword of every event kept back.
pub(super) fn for_each_kept(mut each_one: impl FnMut(u64, u32)) {
    each(&KEPT[..settled()]).for_each(|own| each_one(from(own), keyword_of(own)));
}

/// There is an event.
pub(super) fn is_some_kept() -> bool {
    USED.load(Relaxed) != 0
}

/// Those `which` names by the sector, the keyword and the words before its scripts, from the oldest on, as far as `out` has
/// room for them; the others stay, and so do all behind the first one without room. The bytes.
pub(super) fn take_some(out: &mut [u8], which: impl Fn(u64, u32, usize) -> bool) -> usize {
    let used = settled();
    let goes = |own: &[Cell<u32>]| which(from(own), keyword_of(own), cut(own).0.len() - 1);
    let ends = have_room(&KEPT[..used], &LISTS, out.len(), goes);
    let end = KEPT[..ends].as_ptr_range().end;
    take_from(used, out, |own| own.as_ptr() < end && goes(own)).unwrap_or(0)
}

/// The oldest one `which` names (`take_some`), and how many words it has before its scripts, and how many of those.
pub(super) fn first(which: impl Fn(u64, u32, usize) -> bool) -> Option<(&'static [Cell<u32>], usize, usize)> {
    let goes = |own: &&[Cell<u32>]| which(from(own), keyword_of(own), cut(own).0.len() - 1);
    let own = each(&KEPT[..settled()]).find(goes)?;
    let (event, scripts) = whole(own, &LISTS);
    Some((own, event.len() - 1, scripts.len() / HEARER))
}

/// The event `own`, as `first` gave it, alone. The bytes.
pub(super) fn take_this(out: &mut [u8], own: &[Cell<u32>]) -> usize {
    take_from(USED.load(Relaxed), out, |other| other.as_ptr() == own.as_ptr()).unwrap_or(0)
}

/// Of the events in `kept` those `goes` names have room in `room` bytes, each with its scripts behind it, up to this word.
pub(super) fn have_room<const N: usize>(
    kept: &[Cell<u32>],
    lists: &Lists<N>,
    room: usize,
    goes: impl Fn(&[Cell<u32>]) -> bool,
) -> usize {
    let mut left = room / size_of::<u32>();
    let mut end = 0;
    for own in each(kept) {
        if goes(own) {
            let (event, scripts) = whole(own, lists);
            let Some(rest) = left.checked_sub(event.len() + scripts.len()) else {
                break;
            };
            left = rest;
        }
        end += own.len();
    }
    end
}

/// Of the `used` words those events that `goes` names go into `out`; the bytes, None when it is too small.
fn take_from(used: usize, out: &mut [u8], goes: impl Fn(&[Cell<u32>]) -> bool) -> Option<usize> {
    let tell_wait = |own: &[Cell<u32>]| {
        let (event, scripts) = whole(own, &LISTS);
        if happened::goes(keyword_of(own), event.len() - 1) {
            waited::add(step_of(own), gate::tick() as u32, keyword_of(own), scripts.len() / HEARER);
        }
    };
    each(&KEPT[..used]).filter(|&own| goes(own)).for_each(tell_wait);
    let (left, bytes) = split(&KEPT[..used], &LISTS, out, goes)?;
    USED.store(left, Relaxed);
    WIDE.store(WIDE.load(Relaxed).saturating_sub(bytes / size_of::<u32>()), Relaxed);
    if LISTS.is_half_full() {
        tidy(&KEPT[..left], &LISTS);
    }
    Some(bytes)
}

/// The events in `kept`, one after the other.
fn each(kept: &[Cell<u32>]) -> impl Iterator<Item = &[Cell<u32>]> {
    let mut rest = kept;
    core::iter::from_fn(move || {
        let words = rest.first()?.get() as usize + 1;
        let (own, behind) = rest.split_at_checked(words)?;
        rest = behind;
        Some(own)
    })
}

/// Of the events in `kept` those that `goes` names go into `out`, each with its scripts behind it, the others move to the
/// front: the words of the others and the bytes in `out`; None when it is too small, and then nothing has moved.
pub(super) fn split<const N: usize>(
    kept: &[Cell<u32>],
    lists: &Lists<N>,
    out: &mut [u8],
    goes: impl Fn(&[Cell<u32>]) -> bool,
) -> Option<(usize, usize)> {
    let sent = |own| {
        let (event, scripts) = whole(own, lists);
        (event.len() + scripts.len(), event.iter().skip(1).chain(scripts).map(Cell::get))
    };
    let all: usize = each(kept).filter(|&own| goes(own)).map(|own| sent(own).0 * size_of::<u32>()).sum();
    let mut to = out.get_mut(..all)?.chunks_exact_mut(size_of::<u32>());
    let mut left = 0;
    for own in each(kept) {
        if goes(own) {
            let (words, behind) = sent(own);
            // the event ends first: the other way round a place in `to` would be skipped at its end
            let all = core::iter::once(words as u32 - 1).chain(behind);
            all.zip(to.by_ref()).for_each(|(word, to)| to.copy_from_slice(&word.to_le_bytes()));
        } else {
            for word in own {
                kept[left].set(word.get());
                left += 1;
            }
        }
    }
    Some((left, all))
}

/// Events handed over in the session.
pub(super) fn told() -> u64 {
    TOLD.load(Relaxed)
}

/// Events are handed over now. Their bytes may lie in the room for a piece, so that nothing else is written there.
pub(super) fn is_telling() -> bool {
    TELLING.load(Relaxed)
}

/// Do `work`, which hands events over; see `is_telling`.
pub(super) fn while_telling(work: impl FnOnce()) {
    let before = TELLING.swap(true, Relaxed);
    guard::finally(work, || TELLING.store(before, Relaxed));
}

/// Hand the events in an owner's bytes to this PC's mission scripts.
pub(super) fn tell(bytes: &[u8]) {
    while_telling(|| tell_all(bytes));
}

/// See `tell`.
fn tell_all(bytes: &[u8]) {
    let maker = Maker::of_x4(here);
    let mut from = Reader(bytes);
    while let Some(words) = from.word() {
        tell_whole(&maker, from.bytes(words as usize * size_of::<u32>()).and_then(Event::read), false);
    }
}

/// Hand the one event `own`, the words behind its first one, to this PC's mission scripts. It came by itself, not with a turn,
/// so what it says of a thing's hull is the last that is known of it.
pub(super) fn tell_event(own: &[u8]) {
    while_telling(|| tell_whole(&Maker::of_x4(here), Event::read(own), true));
}

/// The runtime ID of the thing with the key `key`, which a told event names; 0: this PC has none. The scripts that hear the
/// event then hear "nothing" here. Who died by a record is found by them on every PC (`remains`). MEASURED (test-goon-0506a, steps
/// 10,674 and 15,114; near06-rate, 8,772): the script that looks for a bay's marshal looked at a ship in an owned sector on
/// player 2's PC alone, the events told were as many on both, and no row said which ship it was or whether PC 1 had it.
fn here(key: u64) -> u64 {
    let runtime = leave::runtime_of(key);
    let is_found = key == 0 || registry::find(runtime).is_some() || remains::is_named(runtime);
    if !is_found {
        let (kind, tick) = (TOLD_KIND.load(Relaxed).into(), gate::tick());
        count(&LACKS);
        LACKS_SUM.fetch_add(lockstep::seed(0, tick, key, kind, 0, 0), Relaxed);
        LACK_LAST.iter().zip([key, kind, tick]).for_each(|(to, own)| to.store(own, Relaxed));
    }
    as_named(key, runtime, is_found)
}

/// What an event names the thing with the key `key` and this PC's runtime ID `runtime`. One that was made in the game and is found no
/// more is nothing at once: how long its key is known is each PC's own, until its last holder has let go, and a script that looks for
/// it in a list asks for the number alone, found or not. MEASURED (shipped58): from 3,229 to 3,282 the hits of a dead attacker counted
/// on PC 2 alone. What the save had is never forgotten.
pub(super) const fn as_named(key: u64, runtime: u64, is_found: bool) -> u64 {
    if is_found || key & CREATED_BIT == 0 { runtime } else { 0 }
}

/// Hand `event` to its scripts, one after the other; `is_last`: see `tell_event`.
fn tell_whole(maker: &Maker, event: Option<Event<'_>>, is_last: bool) {
    let whole = event.and_then(|event| {
        let (left, rest) = hurt::split(event.values)?;
        let (holds, rest) = picked::split(event.keyword, rest)?;
        let (seen, rest) = sights::split(event.keyword, rest)?;
        Some((left, holds, seen, aimed::split(event.keyword, rest)?, event))
    });
    let Some((left, holds, seen, (meant, values), Event { keyword, since, mut hearers, .. })) = whole else {
        count(&LOST);
        return;
    };
    super::delays::EVENTS.end(since, || keyword);
    TOLD_KIND.store(keyword, Relaxed);
    if keyword == EVENT_NPC_CREATED {
        count(&PERSONS);
        PERSONS_SUM.store(lockstep::mix(PERSONS_SUM.load(Relaxed) ^ values::hash(values)), Relaxed);
    }
    REPAIRS.fetch_add(REPAIRED.contains(&keyword).into(), Relaxed);
    if let Some(place) = NEARNESS.iter().position(|&word| word == keyword) {
        count(&NEARNESS_TOLD[place]);
    }
    theirs::told(keyword);
    sights::hear(&seen);
    let all = || {
        let mut is_hired = keyword == hired::HIRED;
        while !hearers.0.is_empty() {
            match tell_one(maker, keyword, Reader(values), &mut hearers, &mut is_hired) {
                Some(what) => count(what),
                None => lose(keyword),
            }
        }
    };
    hurt::as_then(left, is_last, || picked::as_then(holds, || aimed::as_told(meant, all)));
}

/// An event as `write` and `join` leave it.
pub(super) struct Event<'a> {
    /// What happened.
    pub(super) keyword: u32,
    /// The step it happened in.
    pub(super) since: u32,
    /// How it stood with what it is about (`hurt`, `picked`, `sights`, `aimed`: `split`), and the four values.
    pub(super) values: &'a [u8],
    /// The scripts that are to hear it.
    pub(super) hearers: Reader<'a>,
}

impl<'a> Event<'a> {
    /// From the words behind the first one; None: they are no event.
    pub(super) fn read(own: &'a [u8]) -> Option<Self> {
        let mut from = Reader(own);
        let _sector = from.long()?;
        let keyword = from.word()?;
        let since = from.word()?;
        let length = from.word()? as usize * size_of::<u32>();
        let values = from.bytes(length)?;
        let whole = from.0.len().is_multiple_of(HEARER * size_of::<u32>());
        whole.then_some(Self { keyword, since, values, hearers: from })
    }
}

/// Hand an event to the next one of `hearers`; what came of it, None when the values are none. `is_hired`: it says who gets a
/// post, and nobody has looked at it yet (`hired`).
fn tell_one(
    maker: &Maker,
    keyword: u32,
    mut from: Reader<'_>,
    hearers: &mut Reader<'_>,
    is_hired: &mut bool,
) -> Option<&'static AtomicU64> {
    let (key, how, path) = (hearers.long()?, hearers.word()?, hearers.long()?);
    let (name, how) = (Name::of(how >> NAME), how & BY_NUMBER);
    let Some(script) =
        mission_script(called(key, how)).filter(|own| script_rng::cue_path(own.value()) == Some(path))
    else {
        return Some(&GONE);
    };
    if !waits(script) {
        return Some(&DEAF);
    }
    clear(script);
    let whole = (0..VALUES).try_for_each(|i| maker.value(&mut from, script.offset(FIRST + i * VALUE)));
    if whole.is_none() {
        clear(script);
        return None;
    }
    if core::mem::take(is_hired) {
        hired::heard(script.offset(FIRST));
    }
    script.offset(script_event_handler::EVENT_ID).store_plain::<u32>(keyword);
    hand(name, script);
    Some(&TOLD)
}

/// The mission script `script` hears the event written into it, in the name `name`. Its conditions are watched like those of
/// an event X4 raises itself: the state of a far sector is the same on every PC in the step of its own turn alone.
pub(super) fn hand(name: Name, script: Address) {
    match name.call(script, || looks::watch(script.value(), || script_rng_hooks::hand_to_cue(script))) {
        Heard::Plainly => {}
        Heard::InName => count(&NAMED),
        Heard::Unscoped => count(&UNSCOPED),
    }
}

/// The mission script `script` waits for what its conditions say, and is to go on waiting.
pub(super) fn waits(script: Address) -> bool {
    [cue::STATE, cue::TARGET_STATE].map(|at| script.offset(at).read::<u32>()) == [Some(WAITING); 2]
}

/// The mission script with this runtime ID.
pub(super) fn mission_script(runtime: u64) -> Option<Address> {
    let script = Address::of(registry::find_in(registry::map()?, runtime, 0)?);
    let table = image::address(cue::global::VTABLE.rva).value();
    let own = script.offset(component::RUNTIME_ID.offset).read::<u64>();
    (script.read::<usize>() == Some(table) && own == Some(runtime)).then_some(script)
}

/// The part of the PERF_ENGINE row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ev_held", HELD.load(Relaxed));
    row.u64("sown_ev_dropped", DROPPED.load(Relaxed));
    row.u64("sown_ev_told", TOLD.load(Relaxed));
    row.u64("sown_ev_named", NAMED.load(Relaxed));
    row.u64("sown_ev_unscoped", UNSCOPED.load(Relaxed));
    row.u64("sown_ev_deaf", DEAF.load(Relaxed));
    row.u64("sown_ev_gone", GONE.load(Relaxed));
    row.u64("sown_ev_strangers", STRANGERS.load(Relaxed));
    row.u64("sown_ev_lost", LOST.load(Relaxed));
    row.u64("sown_ev_joined", JOINED.load(Relaxed));
    row.u64("sown_ev_words", FULLEST.load(Relaxed));
    row.u64("sown_ev_whole", WIDEST.load(Relaxed));
    row.u64("sown_ev_now", USED.load(Relaxed) as u64);
    row.u64("sown_ev_half", HALF.load(Relaxed));
    let [made, most] = LISTS.counts();
    row.u64("sown_ev_lists", made);
    row.u64("sown_ev_list_words", most);
    row.u64("sown_ev_quiet", QUIET.load(Relaxed));
    row.u64("sown_ev_deaths", DEATHS.load(Relaxed));
    row.u64("sown_ev_thread", OTHER_THREAD.load(Relaxed));
}

/// The part of the `PERF_MORE` row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_ev_persons", PERSONS.load(Relaxed));
    row.hex64("sown_ev_persons_sum", PERSONS_SUM.load(Relaxed));
    row.u64("sown_ev_persons_held", PERSONS_HELD.load(Relaxed));
    row.u64("sown_ev_persons_alone", PERSONS_ALONE.load(Relaxed));
    row.u64("sown_ev_repairs", REPAIRS.load(Relaxed));
    for (name, own) in [
        ("sown_ev_nearness", &NEARNESS_TOLD[0]),
        ("sown_ev_rooms_go", &NEARNESS_TOLD[1]),
        ("sown_ev_let_go", &NEARNESS_TOLD[2]),
        ("sown_ev_bay_let_go", &NEARNESS_TOLD[3]),
        ("sown_ev_nearness_kept", &NEARNESS_KEPT),
        ("sown_ev_nearness_written", &NEARNESS_WRITTEN),
        ("sown_ev_nearness_others", &NEARNESS_OTHERS),
        ("sown_ev_bays_alone", &BAYS_ALONE),
        ("sown_ev_signs_alone", &SIGNS_ALONE),
    ] {
        row.u64(name, own.load(Relaxed));
    }
}

/// The part of the `PERF_NEWER` row.
pub(super) fn newer_fields(row: &mut Row<'_>) {
    row.u64("sown_ev_rocks", ROCKS.load(Relaxed));
    row.hex64("sown_ev_rocks_sum", ROCKS_SUM.load(Relaxed));
    let names = ["sown_ev_rock_last", "sown_ev_rock_miner", "sown_ev_rock_size", "sown_ev_rock_much"];
    for (name, own) in names.iter().zip(&ROCK_LAST) {
        row.hex64(name, own.load(Relaxed));
    }
    row.u64("sown_ev_rocks_alone", ROCKS_ALONE.load(Relaxed));
    row.u64("sown_ev_rock_looks", ROCK_LOOKS.load(Relaxed));
    row.u64("sown_ev_dead_looks", DEAD_LOOKS.load(Relaxed));
    row.u64("sown_ev_lacks", LACKS.load(Relaxed));
    row.hex64("sown_ev_lacks_sum", LACKS_SUM.load(Relaxed));
    for (name, own) in ["sown_ev_lack_last", "sown_ev_lack_kind", "sown_ev_lack_step"].iter().zip(&LACK_LAST)
    {
        row.hex64(name, own.load(Relaxed));
    }
}

/// The kinds, a part of their own: they are the first to go when the row has no room.
pub(crate) fn kinds(row: &mut Row<'_>) {
    KEYWORDS.show(row, "sown_ev_kinds");
    REFUSED.show(row, "sown_ev_refused");
    LOST_KINDS.show(row, "sown_ev_lost_kinds");
    ALONE_KINDS.show(row, "sown_ev_alone_kinds");
}

//! A pilot who speaks to a player begins a talk: whoever a player scans answers so, a scout says that it found nothing, and a
//! ship that has asked its player something goes on when they answer (X4's scripts interrupt.scanned, order.move.recon,
//! masstraffic.watchdog, player.interaction). X4 has one manager of talks, and every PC had the same one: mission scripts ask it
//! whether the player is in a talk, begin a cue with each word of it, and it keeps a player in the seat (docs/native/history/
//! conversation_owner.md).
//! READING: in an owned sector that script runs on the owner's PC alone. There alone the talk began, X4's own cue for it
//! (Conversations.Speak) began there alone, and for as long as it lasted a mission script that every PC runs went another way
//! there. No game with sharing had a talk in it until 27 December 2026, so none had shown it.
//!
//! So the owner tells the talk, beside the lines and messages for the players (`player_news`): who speaks, what the talk is
//! called, what goes with it, how urgent it is, whether it is dropped while another one goes on, and whose it is. In the step of
//! its record it goes into the line of every PC's manager, the owner's too: there X4 begins it in one step everywhere. The
//! script hears of it as before (`clicks`): the words of a talk are heard at once.
//!
//! A talk that can not be told, for want of room or of a name for who speaks: one that would be dropped beside another is
//! dropped, on every PC. The other kind a script waits for the end of, so it begins on the owner's PC alone. `sown_ta_alone`
//! counts those, goal 0.
//!
//! `sown_ta_done`, `_busy`, `_gone` and `_sum` are the same on every PC; `_done` above 0 says that this stands. `sown_ta_told`,
//! `_left`, `_dropped` and `_alone` are each PC's own.
//!
//! The question itself, a picture on the monitor of the player who is asked: `questions`.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{conversation_manager, value};
use x4::{Address, Row, gate, guard, image, lockstep, registry};

use super::attention::runtime_of;
use super::commands::{Runs, runs};
use super::events::count;
use super::values::{Fresh, Maker, Reader, Writer};
use super::wanted::x4s;
use super::{leave, news, values};
use crate::players::missions::mission_owners;
use crate::presentation::ui::replay::conversation_owner;

/// X4 puts a talk into the line of its manager: the manager, what the talk is called, who speaks (`Speaker`), how urgent it
/// is, whether it is dropped while another one goes on or waits, what goes with it (nothing: null), and the pattern of who
/// answers (none: null). Whether it is in the line.
pub(super) type StartFn = extern "C" fn(Address, Address, Address, u32, u8, Address, Address) -> u8;
/// A value lets go what it holds.
type ReleaseFn = extern "C" fn(Address);

/// See `StartFn`. X4's action start_conversation is the only one that calls it.
pub(super) const START: u32 = 0x117_9c80;
/// The first word of such news, where that for a script has its `news::Ear`.
pub(super) const CODE: u32 = 15;
/// Letters of a talk's name, at most: X4's longest has 34.
pub(super) const LETTERS: usize = 120;
/// The random word's domain of `SUM`, "X4LTALKS".
const DOMAIN: u64 = 0x5834_4c54_414c_4b53;

/// Talks this PC told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// those of a script that only ends here, whose owner tells them,
static LEFT: AtomicU64 = AtomicU64::new(0);
/// those that could not be told and were dropped,
static DROPPED: AtomicU64 = AtomicU64::new(0);
/// and those that could not and are on this PC alone.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Talks that went into the line,
static DONE: AtomicU64 = AtomicU64::new(0);
/// those X4 dropped beside another one,
static BUSY: AtomicU64 = AtomicU64::new(0);
/// and those of somebody who is gone: these three are the same on every PC.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Made of every talk told: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    for own in [&TOLD, &LEFT, &DROPPED, &ALONE, &DONE, &BUSY, &GONE, &SUM] {
        own.store(0, Relaxed);
    }
}

/// Who speaks, as X4 has it in memory: an object, or a member of a crew who is none.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Speaker {
    /// The object; 0: none.
    pub(super) object: usize,
    /// The runtime ID of what a member of a crew is aboard of,
    pub(super) aboard: u64,
    /// and their own number.
    pub(super) member: u64,
}

impl Speaker {
    /// Who stands at `at`.
    pub(super) fn of(at: Address) -> Self {
        let [object, aboard, member] = at.load_plain::<[u64; 3]>();
        Self { object: object as usize, aboard, member }
    }
}

/// A talk on its way, without its letters and what goes with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Talk {
    /// How urgent it is.
    pub(super) priority: u32,
    /// It is dropped while another one goes on.
    pub(super) is_unqueued: bool,
    /// The slot whose talk it is; 0: nobody's.
    pub(super) slot: u32,
    /// The key of who speaks, or of what they are aboard of,
    pub(super) key: u64,
    /// and their number there; 0: the key is their own.
    pub(super) member: u64,
}

impl Talk {
    /// Write it, then its name.
    pub(super) fn write(&self, out: &mut Writer<'_>, name: &[u8]) {
        out.word(CODE);
        out.word(self.priority);
        out.word(u32::from(self.is_unqueued) | self.slot << 1);
        out.long(self.key);
        out.long(self.member);
        out.letters(name);
    }

    /// Read it back, behind its first word, with its name.
    pub(super) fn read<'a>(from: &mut Reader<'a>) -> Option<(Self, &'a [u8])> {
        let (priority, marks) = (from.word()?, from.word()?);
        let own = Self {
            priority,
            is_unqueued: marks & 1 != 0,
            slot: marks >> 1,
            key: from.long()?,
            member: from.long()?,
        };
        Some((own, from.letters()?))
    }
}

/// The key every PC knows who speaks by, and a member's number; None: there is none.
pub(super) fn named(speaker: Speaker) -> Option<(u64, u64)> {
    let runtime = match Address::new(speaker.object) {
        none if none.is_null() => speaker.aboard,
        object => runtime_of(object),
    };
    Some((leave::key_told(runtime)?, if speaker.object == 0 { speaker.member } else { 0 }))
}

/// X4's action of a script begins a talk; all its values are ready.
pub(super) extern "C" fn on_start(
    manager: Address,
    name: Address,
    speaker: Address,
    priority: u32,
    is_unqueued: u8,
    with: Address,
    pattern: Address,
) -> u8 {
    let own = || x4s::<StartFn>(START)(manager, name, speaker, priority, is_unqueued, with, pattern);
    match runs() {
        Runs::Everyone => return own(),
        Runs::Elsewhere => {
            count(&LEFT);
            return 0;
        }
        Runs::Here => {}
    }
    if is_told(name, Speaker::of(speaker), (priority, is_unqueued != 0), with, pattern) {
        count(&TOLD);
        return 1; // X4's action does not look at it
    }
    if is_unqueued != 0 {
        count(&DROPPED);
        return 0;
    }
    count(&ALONE);
    own()
}

/// The talk is on its way to every PC.
fn is_told(
    name: Address,
    speaker: Speaker,
    (priority, is_unqueued): (u32, bool),
    with: Address,
    pattern: Address,
) -> bool {
    let letters = values::first_letters(name, LETTERS);
    let Some((key, member)) = named(speaker).filter(|_| pattern.is_null()) else { return false };
    let talk = Talk { priority, is_unqueued, slot: mission_owners::show_slot(), key, member };
    let mut nothing = Fresh::new();
    let with = if with.is_null() { nothing.at() } else { with };
    news::send(|out| {
        talk.write(out, letters.bytes());
        out.value(with);
    })
}

/// Every PC: the talk that `from` tells goes into the line. None: it is not whole.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let (talk, name) = Talk::read(&mut from)?;
    let sum = lockstep::seed(
        SUM.load(Relaxed) ^ DOMAIN,
        gate::tick(),
        talk.key,
        talk.member,
        values::hash(name),
        u64::from(talk.priority),
    );
    SUM.store(sum, Relaxed);
    let mut with = Fresh::new();
    let with = with.at();
    guard::finally(
        || {
            Maker::of_x4(leave::runtime_of).value(&mut from, with)?;
            Some(match begin(&talk, name, with) {
                None => &GONE,
                Some(false) => &BUSY,
                Some(true) => &DONE,
            })
        },
        || {
            if values::is_counted(with.load_plain::<u32>()) {
                value::proposed::function::SCRIPT_VALUE_RELEASE.as_c_fn::<ReleaseFn>()(with);
            }
        },
    )
}

/// See `named`, the way back. None: who speaks is gone here.
pub(super) fn who(key: u64, member: u64) -> Option<Speaker> {
    if member == 0 {
        return Some(Speaker { object: leave::here(key)?.value(), ..Speaker::default() });
    }
    let aboard = Some(leave::runtime_of(key)).filter(|&own| own != 0)?;
    registry::find(aboard)?;
    Some(Speaker { object: 0, aboard, member })
}

/// The talk `talk` with the name `name` goes into the line here, with the value at `with`. False: X4 dropped it, None: who
/// speaks is gone.
fn begin(talk: &Talk, name: &[u8], with: Address) -> Option<bool> {
    let speaker = who(talk.key, talk.member)?;
    let name = values::string(name);
    conversation_owner::told_next();
    let is_in_line = x4s::<StartFn>(START)(
        image::load_global(&conversation_manager::global::INSTANCE),
        Address::new(name.as_ptr().expose_provenance()),
        Address::new(core::ptr::from_ref(&speaker).expose_provenance()),
        talk.priority,
        talk.is_unqueued.into(),
        if with.load_plain::<u32>() == 0 { Address::NULL } else { with },
        Address::NULL,
    ) != 0;
    if is_in_line {
        conversation_owner::queued_for(talk.slot);
    }
    Some(is_in_line)
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_ta_told", &TOLD),
        ("sown_ta_left", &LEFT),
        ("sown_ta_dropped", &DROPPED),
        ("sown_ta_alone", &ALONE),
        ("sown_ta_done", &DONE),
        ("sown_ta_busy", &BUSY),
        ("sown_ta_gone", &GONE),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_ta_sum", SUM.load(Relaxed));
}

//! What a mission script has somebody say is said on every PC, by somebody in an owned sector, too: X4 speaks a line in
//! real time, wherever the speaker is, and every PC ends it in the same step. Yet its end was taken for something that
//! came out of that sector. The owner kept it back until the sector's next turn, and the others threw theirs away.
//! MEASURED (s73-new): a station in the players' sector calls an officer far away for help. His two lines ended at 1,739
//! and 2,591, his sector had its turns at 2,548 and 5,173, and only then did the call go on. On both PCs it stood open and
//! silent for 3,391 steps, and X4 saves no game while one is open. The second end came after the last turn before a
//! Resync: nobody would have heard it any more behind the load.
//! So who is to say which line is remembered when a script asks for it that every PC runs. The end of such a line is
//! everybody's (`events::raised_by`): each script hears it at once.
//!
//! WHAT THE SCRIPT OF AN OWNED SECTOR HAS ITS PEOPLE SAY IS SAID ON EVERY PC, TOO. It was said on the owner's PC alone: a player
//! whose ship was in another PC's sector did not hear their own pilot, and X4, which lets nobody say two things at once, had
//! that pilot say a mission script's line later on the owner's PC than on the others (READING). So the owner tells the request,
//! and in the record's step every PC has it said, the owner too, to the player it was meant for (presentation/ui/speech_local has
//! that rule). Its end is everybody's then. X4's ship scripts do so in five places: a pilot who answers a player, calls one or
//! waits for orders, a scan of somebody's hold, a boost, and ships called back to their miner.
//! `sown_say_done` and `_sum` are the same on every PC, `_done` above 0 says that this stands. `sown_say_told`, `_left` and `_alone` are
//! each PC's own; `_alone`: it could not be told, for want of room or of a name for who speaks, and was said here alone, goal 0.
//! `_mute`: who speaks was gone, the same on every PC.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::string::global::EMPTY_STRING as NO_TEXT;
use x4::data::{script_event_handler, script_event_record, speak_line, value};
use x4::{Address, Cell, Row, gate, image, lockstep};

use super::attention::runtime_of;
use super::commands::{Runs, runs};
use super::events::{FIRST, about, count, looks};
use super::values::{Reader, VALUE, Writer};
use super::wanted::x4s;
use super::{leave, news};
use crate::players::missions::mission_owners;
use crate::presentation::ui::speech_local;

/// X4 has somebody say lines: who, the list of the lines, how urgent it is, whether it cuts another line short, to whom, what
/// it is about, its marks, a text.
type SayFn = extern "C" fn(Address, Address, i32, u8, Address, Address, u32, Address) -> u8;
/// See `SayFn`.
const SAY: u32 = 0x55_c910;
/// The first word of news of a request, where that for a script has its `news::Ear`.
pub(super) const CODE: u32 = 19;
/// The random word's domain of `SUM`, "X4LSPOKE".
const DOMAIN: u64 = 0x5834_4c53_504f_4b45;
/// Words of a line in X4's list,
pub(super) const WORDS: usize = speak_line::SIZE as usize / size_of::<u32>();
/// those that are told, and where they stand: the page and the line, then what it does when its time comes. Between them stands
/// a list of moments in it, which no ship script gives.
const TOLD_WORDS: [usize; 6] = [0, 1, 8, 9, 10, 11];
/// See `TOLD_WORDS`: where that list begins and where it ends, in bytes.
const MOMENTS: usize = 8;
/// Of the third of them only three bytes are written.
const WRITTEN: u32 = 0xff_ffff;

/// Lines remembered: more than are asked for in the time one takes. The oldest goes first.
pub(super) const ROOM: usize = 128;
/// Lines of one request at most; X4's scripts ask for one or two.
pub(super) const LINES: usize = 16;
/// Instead of a page: so many milliseconds of silence.
const SILENCE: u32 = u32::MAX;

/// Who says what: the speaker's runtime ID, the page and the line. 0: a free place.
pub(super) type Line = (u64, [u32; 2]);

/// The last `N` lines every PC says.
pub(super) struct Lines<const N: usize> {
    /// They, each once.
    all: [Cell<Line>; N],
    /// Where the next one goes.
    next: AtomicUsize,
}

impl<const N: usize> Lines<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new((0, [0; 2])) }; N], next: AtomicUsize::new(0) }
    }

    /// The place of `line`.
    fn place(&self, line: Line) -> Option<&Cell<Line>> {
        self.all.iter().find(|own| own.get() == line)
    }

    /// Every PC says it.
    pub(super) fn has(&self, line: Line) -> bool {
        line.0 != 0 && self.place(line).is_some()
    }

    /// Somebody is asked to say it, on every PC or on this one alone.
    pub(super) fn asked(&self, line: Line, on_every_pc: bool) {
        match self.place(line) {
            Some(own) if !on_every_pc => own.set((0, [0; 2])),
            None if on_every_pc && line.0 != 0 => {
                self.all[self.next.fetch_add(1, Relaxed) % N].set(line);
            }
            _ => {}
        }
    }

    /// None any longer.
    fn clear(&self) {
        self.all.iter().for_each(|own| own.set((0, [0; 2])));
        self.next.store(0, Relaxed);
    }
}

/// This session's.
static SAID: Lines<ROOM> = Lines::new();
/// Lines asked for by scripts every PC runs,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and by those of this PC's own sectors.
static OWN: AtomicU64 = AtomicU64::new(0);
/// Requests this PC told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// those of a script that only ends here, whose owner tells them,
static LEFT: AtomicU64 = AtomicU64::new(0);
/// and those that could not be told, and were said on this PC alone.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Told requests that X4 was given,
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// and those whose speaker was gone: the same on every PC.
static MUTE: AtomicU64 = AtomicU64::new(0);
/// Made of both: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Ends of lines in owned sectors that were heard at once: one for each script that listened.
static HEARD: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    SAID.clear();
    [&ASKED, &OWN, &HEARD, &TOLD, &LEFT, &ALONE, &GIVEN, &MUTE, &SUM]
        .iter()
        .for_each(|counter| counter.store(0, Relaxed));
}

/// The lines of a request, X4's list at `list`: page and line of each, no silence.
pub(super) fn lines_of(list: Address) -> impl Iterator<Item = [u32; 2]> {
    let [begin, end] = list.read::<[usize; 2]>().unwrap_or([0; 2]);
    let size = speak_line::SIZE as usize;
    let count = end.saturating_sub(begin) / size;
    (0..count.min(LINES))
        .filter_map(move |i| Address::new(begin + i * size).read::<[u32; 2]>())
        .filter(|&[page, _]| page != SILENCE)
}

/// X4 is about to have `speaker` say the lines of the list at `list`.
pub(crate) fn asked(speaker: u64, list: Address) {
    if !looks() || speaker == 0 {
        return;
    }
    let on_every_pc = runs() == Runs::Everyone;
    for line in lines_of(list) {
        count(if on_every_pc { &ASKED } else { &OWN });
        SAID.asked((speaker, line), on_every_pc);
    }
}

/// What a script asks for: X4's list at `lines`, and all else X4's request is given.
#[derive(Clone, Copy)]
pub(crate) struct Speech {
    /// The runtime ID of who speaks.
    pub(crate) speaker: u64,
    /// The list of the lines.
    pub(crate) lines: Address,
    /// How urgent it is.
    pub(crate) priority: i32,
    /// It cuts another line short.
    pub(crate) cuts: bool,
    /// To whom it is said, null: to nobody named,
    pub(crate) to: Address,
    /// and what it is about.
    pub(crate) about: Address,
    /// X4's marks of the request,
    pub(crate) marks: u32,
    /// and its text.
    pub(crate) text: Address,
    /// Whose it is, and whose fleet's (`speech_local::as_told`); 0: nobody's.
    pub(crate) slots: [u32; 2],
    /// In whose scope the script ran: X4 asks how far its player is from who speaks. 0: in none, so it is player 1.
    pub(crate) scope: u32,
}

/// A script asks for `speech`. True: X4 is not given it here and now.
pub(crate) fn tells(speech: impl FnOnce() -> Speech) -> bool {
    if !looks() {
        return false;
    }
    match runs() {
        Runs::Everyone => return false,
        Runs::Elsewhere => {
            count(&LEFT);
            return true;
        }
        Runs::Here => {}
    }
    let is_told = tell(&speech()).is_some();
    count(if is_told { &TOLD } else { &ALONE });
    is_told
}

/// See `tells`. None: not every PC can be told.
fn tell(speech: &Speech) -> Option<()> {
    let name = |own: Address| if own.is_null() { Some(0) } else { leave::key_told(runtime_of(own)) };
    let (key, to, about) = (leave::key_told(speech.speaker)?, name(speech.to)?, name(speech.about)?);
    let [begin, end] = speech.lines.load_plain::<[usize; 2]>();
    let many = (end - begin) / speak_line::SIZE as usize;
    let line = |i: usize| Address::new(begin + i * speak_line::SIZE as usize);
    if speech.text.value() != image::address(NO_TEXT.rva).value()
        || many > LINES
        || (0..many).any(|i| has_moments(line(i)))
    {
        return None;
    }
    let is_sent = news::send(|out| {
        out.word(CODE);
        write_request(out, [key, to, about], speech);
        out.word(many as u32);
        for i in 0..many {
            let all = line(i).load_plain::<[u32; WORDS]>();
            write_line(out, &all);
        }
    });
    is_sent.then_some(())
}

/// The line at `line`, X4's own, has a list of moments.
pub(super) fn has_moments(line: Address) -> bool {
    let [from, to] = line.offset(MOMENTS).load_plain::<[usize; 2]>();
    from != to
}

/// All of `speech` but its lines, with the `keys` of who speaks, to whom and about what.
pub(super) fn write_request(out: &mut Writer<'_>, keys: [u64; 3], speech: &Speech) {
    keys.into_iter().for_each(|key| out.long(key));
    out.word(speech.priority as u32);
    out.word(speech.marks);
    out.word(u32::from(speech.cuts) | speech.slots[0] << 8 | speech.slots[1] << 16 | speech.scope << 24);
}

/// See `write_request`: the keys, and all else with nobody in it and no lines.
pub(super) fn read_request(from: &mut Reader<'_>) -> Option<([u64; 3], Speech)> {
    let keys = [from.long()?, from.long()?, from.long()?];
    let (priority, marks, last) = (from.word()? as i32, from.word()?, from.word()?);
    let none = Address::NULL;
    let slots = [last >> 8 & 0xff, last >> 16 & 0xff];
    let (cuts, scope) = (last & 1 != 0, last >> 24);
    Some((
        keys,
        Speech {
            speaker: 0,
            lines: none,
            priority,
            cuts,
            to: none,
            about: none,
            marks,
            text: none,
            slots,
            scope,
        },
    ))
}

/// One of X4's lines, `all` its words.
pub(super) fn write_line(out: &mut Writer<'_>, all: &[u32; WORDS]) {
    for at in TOLD_WORDS {
        out.word(if at == TOLD_WORDS[2] { all[at] & WRITTEN } else { all[at] });
    }
}

/// See `write_line`.
pub(super) fn read_line(from: &mut Reader<'_>) -> Option<[u32; WORDS]> {
    let mut all = [0; WORDS];
    for at in TOLD_WORDS {
        all[at] = from.word()?;
    }
    Some(all)
}

/// Every PC: what `from` tells is said. None: it is not whole.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let (keys, speech) = read_request(&mut from)?;
    let many = from.word()? as usize;
    let mut lines = [[0u32; WORDS]; LINES];
    for line in lines.get_mut(..many)? {
        *line = read_line(&mut from)?;
    }
    let sum = lockstep::seed(
        SUM.load(Relaxed) ^ DOMAIN,
        gate::tick(),
        keys[0],
        u64::from(lines[0][0]) << 32 | u64::from(lines[0][1]),
        many as u64,
        0,
    );
    SUM.store(sum, Relaxed);
    let [speaker, to, about] =
        keys.map(|key| if key == 0 { None } else { leave::here(key) }.unwrap_or(Address::NULL));
    if speaker.is_null() {
        return Some(&MUTE);
    }
    let begin = lines.as_ptr().expose_provenance();
    let end = begin + many * speak_line::SIZE as usize;
    let list = [begin, end, end];
    let say = || {
        x4s::<SayFn>(SAY)(
            speaker,
            Address::new(list.as_ptr().expose_provenance()),
            speech.priority,
            speech.cuts.into(),
            to,
            about,
            speech.marks,
            image::address(NO_TEXT.rva),
        );
    };
    speech_local::as_told(speech.slots, || {
        let has_said = Cell::new(false);
        let once = || {
            has_said.set(true);
            say();
        };
        // Whose scope it was may be gone, on every PC: then it is said to player 1 as anybody's.
        if speech.scope < 2 || mission_owners::as_player(speech.scope, once).is_none() && !has_said.get() {
            say();
        }
    });
    Some(&GIVEN)
}

/// The line whose end the script `handler` is about to hear. None: another event.
pub(super) fn ended(handler: Address, speaker: impl FnOnce() -> Option<u64>) -> Option<Line> {
    let keyword = handler.offset(script_event_handler::EVENT_ID).read::<u32>()?;
    if keyword != script_event_record::proposed::SPEAK_FINISHED {
        return None;
    }
    let number = |i: usize| handler.offset(FIRST + i * VALUE + value::SCRIPT_VALUE_PAYLOAD).read::<u32>();
    Some((speaker()?, [number(1)?, number(2)?]))
}

/// The script `handler` is about to hear the end of a line that every PC has said.
pub(super) fn is_everybodys(handler: Address) -> bool {
    let is_so =
        ended(handler, || about(handler).map(|(runtime, _)| runtime)).is_some_and(|line| SAID.has(line));
    if is_so {
        count(&HEARD);
    }
    is_so
}

/// The part of the PERF_MORE row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_sp_asked", ASKED.load(Relaxed));
    row.u64("sown_sp_own", OWN.load(Relaxed));
    row.u64("sown_sp_heard", HEARD.load(Relaxed));
}

/// The part of the PERF_HANDS row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_say_told", &TOLD),
        ("sown_say_left", &LEFT),
        ("sown_say_alone", &ALONE),
        ("sown_say_done", &GIVEN),
        ("sown_say_mute", &MUTE),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_say_sum", SUM.load(Relaxed));
}

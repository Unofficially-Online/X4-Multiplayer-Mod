//! What a ship tells its player: a line in the logbook, a message at the edge of the screen. Its script says it, and in an
//! owned sector that script runs on one PC alone. The logbook is one for all and stands in the save, but only the owner's
//! had the line; the message came on the owner's screen when the owner was meant, and else on nobody's.
//! So the owner tells both, beside the news for scripts (`news`). A line goes into the logbook of every PC in the step of
//! its record, the owner's too: X4's action has everything ready when it writes the line, and there it stops. A message
//! goes to the PCs of those who would see it if every PC ran that script (presentation/ui/menus/md_presentation has that
//! rule); the owner sees its own at once. X4's own action shows it there, with values in the places of the script's
//! expressions.
//! A talk that begins goes the same way (`talks`).
//! Not covered: what somebody says aloud, a message that asks for an answer, and the language: a text is in the owner's. A
//! line with more letters than a record has room for is cut.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::script_ask::proposed::function::VALUE as EVALUATE;
use x4::data::show_notification_action::function::EXECUTE;
use x4::data::show_notification_action::proposed as message;
use x4::data::{logbook, value};
use x4::{Address, Row, gate, guard, image, lockstep, registry, require};

use super::commands::{Runs, runs};
use super::events::count;
use super::values::{Fresh, Maker, Place, Reader, Writer};
use super::{leave, local, news, values};
use crate::determinism::attention::view_points;

/// X4 writes a line into its logbook: the logbook, the category, the title, what a click does, the object by runtime ID, 0,
/// a place, the text, who, whose, no text, 0, the money, more of it, no text, 0, whether it is marked, 1. The line.
pub(super) type LineFn = extern "C" fn(
    Address,
    usize,
    Address,
    u32,
    u64,
    usize,
    Address,
    Address,
    Address,
    Address,
    Address,
    usize,
    u64,
    u64,
    Address,
    Address,
    u8,
    usize,
) -> Address;
/// What an expression gives: the expression, the frame, an empty value. Whether it gives anything.
type EvaluateFn = extern "C" fn(Address, usize, Address) -> u8;
/// A value lets go what it holds.
type ReleaseFn = extern "C" fn(Address);
/// X4's action: the action, the state of the script, the frame.
type ExecuteFn = extern "C" fn(Address, usize, Address);

/// The first word of such news, where that for a script has its `news::Ear`: a line,
pub(super) const LINE: u32 = 3;
/// a message.
pub(super) const MESSAGE: u32 = 4;
/// Letters told of a line's title, its text, who and whose, at most: together they fit into one piece of news.
pub(super) const LETTERS: [usize; 4] = [160, 640, 80, 40];
/// The values of a message: its text first.
const VALUES: [usize; 4] = [message::TEXT, message::TIMEOUT, message::PRIORITY, message::SOUND];
/// Words of X4's action, past its last expression.
const ACTION: usize = 0x200 / size_of::<u64>();
/// The random word's domain of `SUM`, "X4LLINES".
const DOMAIN: u64 = 0x5834_4c4c_494e_4553;

/// Lines this PC told.
static LINES_TOLD: AtomicU64 = AtomicU64::new(0);
/// Lines written, on every PC the same.
static LINES: AtomicU64 = AtomicU64::new(0);
/// Messages this PC told.
static MESSAGES_TOLD: AtomicU64 = AtomicU64::new(0);
/// Messages of other PCs shown here,
static MESSAGES: AtomicU64 = AtomicU64::new(0);
/// and those for others.
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// Lines and messages of a script that only ends here: its owner tells them.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// No room among the records: a line is in this PC's logbook alone, a message on its screen.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Messages that ask for an answer.
static ASKING: AtomicU64 = AtomicU64::new(0);
/// Made of every line written: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    SUM.store(0, Relaxed);
}

/// X4's functions are those we know; md_presentation looks at the action that shows a message.
pub(super) fn known() -> bool {
    [&EVALUATE, &logbook::proposed::function::ADD_ENTRY, &value::proposed::function::SCRIPT_VALUE_RELEASE]
        .into_iter()
        .all(require::pin_ok)
}

/// A line of the logbook, without its letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Line {
    /// Its category, from 0.
    pub(super) category: u32,
    /// What a click on it does.
    pub(super) click: u32,
    /// It is marked.
    pub(super) is_marked: bool,
    /// The runtime ID of the object it is about, 0: none.
    pub(super) object: u64,
    /// The place it is about.
    pub(super) place: [u32; 4],
    /// The money, and more of it.
    pub(super) money: [u64; 2],
}

impl Line {
    /// Write it, then the letters of each of `texts`.
    pub(super) fn write(&self, out: &mut Writer<'_>, key: u64, texts: [&[u8]; 4]) {
        out.word(LINE);
        out.word(self.category & 0xff | (self.click & 0xff) << 8 | u32::from(self.is_marked) << 16);
        out.long(key);
        self.place.into_iter().for_each(|word| out.word(word));
        self.money.into_iter().for_each(|long| out.long(long));
        texts.into_iter().for_each(|text| out.letters(text));
    }

    /// Read it back, behind its first word: with the object's portable key in `object`.
    pub(super) fn read<'a>(from: &mut Reader<'a>) -> Option<(Self, [&'a [u8]; 4])> {
        let marks = from.word()?;
        let own = Self {
            category: marks & 0xff,
            click: marks >> 8 & 0xff,
            is_marked: marks >> 16 & 1 != 0,
            object: from.long()?,
            place: [from.word()?, from.word()?, from.word()?, from.word()?],
            money: [from.long()?, from.long()?],
        };
        let texts = [from.letters()?, from.letters()?, from.letters()?, from.letters()?];
        Some((own, texts))
    }
}

/// X4's action of a script writes a line into the logbook, all its values are ready.
#[allow(clippy::too_many_arguments)]
pub(super) extern "C" fn on_line(
    book: Address,
    category: usize,
    title: Address,
    click: u32,
    object: u64,
    zero: usize,
    place: Address,
    text: Address,
    who: Address,
    whose: Address,
    none: Address,
    zero_again: usize,
    money: u64,
    more: u64,
    none_again: Address,
    nothing: Address,
    is_marked: u8,
    one: usize,
) -> Address {
    let line = Line {
        category: category as u32,
        click,
        is_marked: is_marked != 0,
        object,
        place: place.load_plain::<[u32; 4]>(),
        money: [money, more],
    };
    if super::requested() && is_told(&line, [title, text, who, whose]) {
        return Address::NULL; // X4's action does not look at it
    }
    x4s_line()(
        book, category, title, click, object, zero, place, text, who, whose, none, zero_again, money, more,
        none_again, nothing, is_marked, one,
    )
}

/// X4's function that writes a line.
fn x4s_line() -> LineFn {
    logbook::proposed::function::ADD_ENTRY.as_c_fn::<LineFn>()
}

/// The script's line is told, or left to its owner: X4 does not write it now.
fn is_told(line: &Line, texts: [Address; 4]) -> bool {
    match runs() {
        Runs::Everyone => return false,
        Runs::Elsewhere => {
            count(&LEFT);
            return true;
        }
        Runs::Here => {}
    }
    let letters: [values::Letters; 4] = core::array::from_fn(|i| values::first_letters(texts[i], LETTERS[i]));
    let texts = letters.each_ref().map(values::Letters::bytes);
    // A line about something only this PC has is about nothing.
    let key = leave::key_of(line.object).unwrap_or(0);
    let is_sent = news::send(|out| line.write(out, key, texts));
    count(if is_sent { &LINES_TOLD } else { &UNSENT });
    is_sent
}

/// Every PC: the news with the first word `kind` are of a ship for its player. None: they are not whole.
pub(super) fn go(kind: u32, mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    match kind {
        LINE => {
            let (line, texts) = Line::read(&mut from)?;
            write_down(&line, texts);
            Some(&LINES)
        }
        MESSAGE => show(from),
        _ => None,
    }
}

/// Write the line into this PC's logbook.
fn write_down(line: &Line, texts: [&[u8]; 4]) {
    let sum = texts.into_iter().fold(line.object, |sum, text| lockstep::mix(sum ^ values::hash(text)));
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), sum, line.money[0], 0, 0), Relaxed);
    let object =
        Some(leave::runtime_of(line.object)).filter(|&own| own != 0 && registry::find(own).is_some());
    let [title, text, who, whose] = texts.map(values::string);
    let none = values::string(b"");
    let nothing = 0u64;
    let place = Place(line.place);
    let at = |own: &[u64; 4]| Address::new(own.as_ptr().expose_provenance());
    x4s_line()(
        image::load_global(&logbook::proposed::global::INSTANCE),
        line.category as usize,
        at(&title),
        line.click,
        object.unwrap_or(0),
        0,
        Address::new(core::ptr::from_ref(&place).expose_provenance()),
        at(&text),
        at(&who),
        at(&whose),
        at(&none),
        0,
        line.money[0],
        line.money[1],
        at(&none),
        Address::new(core::ptr::from_ref(&nothing).expose_provenance()),
        u8::from(line.is_marked),
        1,
    );
}

/// The slots a message goes to, bit slot - 1: those who `sees` says yes to, without `own`.
pub(super) fn others(own: u32, sees: impl Fn(u32) -> bool) -> u32 {
    (1..=view_points::PLAYERS_MAX as u32)
        .filter(|&slot| slot != own && sees(slot))
        .fold(0, |all, slot| all | 1 << (slot - 1))
}

/// X4's action at `own` is about to show a message in `frame`; `sees` says which player would see it. True: it is a script's
/// that only ends here, so its owner shows it.
pub(crate) fn message(own: Address, frame: usize, sees: impl Fn(u32) -> bool) -> bool {
    if !super::requested() {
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
    let to = others(view_points::local_slot_now(), sees);
    if to == 0 {
        return false;
    }
    if own.offset(message::KIND).load_plain::<u32>() == message::INTERACTIVE {
        count(&ASKING);
        return false;
    }
    let is_sent = news::send(|out| {
        out.word(MESSAGE);
        out.word(to);
        for place in VALUES {
            with_given(own.offset(place), frame, |value| out.value(value));
        }
    });
    count(if is_sent { &MESSAGES_TOLD } else { &UNSENT });
    false
}

/// `run` sees the value the expression at `at` gives.
pub(super) fn with_given(at: Address, frame: usize, run: impl FnOnce(Address)) {
    let mut own = Fresh::new();
    let to = own.at();
    if at.load_plain::<u32>() != 0 {
        EVALUATE.as_c_fn::<EvaluateFn>()(at, frame, to);
    }
    guard::finally(|| run(to), || release(to));
}

/// The value at `at` lets go what it holds.
pub(super) fn release(at: Address) {
    if values::is_counted(at.load_plain::<u32>()) {
        value::proposed::function::SCRIPT_VALUE_RELEASE.as_c_fn::<ReleaseFn>()(at);
    }
}

/// X4's action, with values in the places of a script's expressions.
#[repr(C, align(16))]
struct Action([u64; ACTION]);

/// Show the message, when the player here is one of those it is for.
fn show(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let to = from.word()?;
    let own = view_points::local_slot_now();
    if own == 0 || to & 1 << (own - 1) == 0 {
        return Some(&ASIDE);
    }
    let mut action = Action([0; ACTION]);
    let at = Address::new(action.0.as_mut_ptr().expose_provenance());
    let maker = Maker::of_x4(leave::runtime_of);
    guard::finally(
        || {
            VALUES.into_iter().try_for_each(|place| maker.value(&mut from, at.offset(place)))?;
            if at.offset(message::TEXT).load_plain::<u32>() != 0 {
                let mut frame = Fresh::new(); // X4 asks it whose script this is, for a line in its log
                local::by_some(|| EXECUTE.as_c_fn::<ExecuteFn>()(at, 0, frame.at()));
            }
            Some(&MESSAGES)
        },
        || VALUES.into_iter().for_each(|place| release(at.offset(place))),
    )
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_pn_line_told", &LINES_TOLD),
        ("sown_pn_lines", &LINES),
        ("sown_pn_told", &MESSAGES_TOLD),
        ("sown_pn_shown", &MESSAGES),
        ("sown_pn_aside", &ASIDE),
        ("sown_pn_left", &LEFT),
        ("sown_pn_unsent", &UNSENT),
        ("sown_pn_asking", &ASKING),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_pn_sum", SUM.load(Relaxed));
}

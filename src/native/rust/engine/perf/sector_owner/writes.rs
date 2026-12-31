//! For a test: what the scripts of ONE name write down, value by value. The sums of `wrote` say in which step a script wrote
//! something else on one PC, and under which name, but not what. MEASURED (docks17-stays and docks19-stays, two kits): behind
//! the Resync one value of X4's economy script was unlike in one step and two more some 330 steps later, each time by the same
//! numbers, with every question of these scripts answered alike; whether it is a shortage two factions plan by, no log told.
//!
//! `X4MP_WROTE_OF=NAME:FROM-TO`: the scripts whose names begin with NAME, in the steps from FROM to TO, on every PC that has the
//! switch. Unset: nothing. In a row `SECTOR_OWNER_WRITES` each value written is ` s:whom:name=value`, in the order they came:
//! `s`, the place of the script in the sums of `wrote`; whom: `c` and the number of the cue, or what else it was; the name, or in
//! brackets what stands for one (the key in a table); all but the name in the words the sums are made of, in hex. So two rows
//! differ where the sums do. rigs/share/sweep/writes1.py lays two logs side by side.
//! At most `MOST` values in a session. Nothing of X4's is changed by it, and it is no part of a game people play.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::value;
use x4::{Address, Cell, Row, gate, net};

use super::asks::NAME;
use super::{asked, looks, plan, wrote};
use crate::determinism::creation::runtime_ids::routes_resolve;
use crate::determinism::scripts::md::script_rng::{self, Running};

/// The switch.
const SWITCH: &core::ffi::CStr = c"X4MP_WROTE_OF";
/// Values written that are shown in a session, at most.
const MOST: u32 = 60_000;
/// Letters of a row, without its head.
const LETTERS: usize = 3000;
/// Letters of one value, at most.
const ONE: usize = 500;
/// Words of a value that are shown, at most.
const WORDS: usize = 9;

/// Whose values, and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Asked {
    /// How the name of the script begins,
    name: [u8; NAME],
    /// so many letters of it,
    length: usize,
    /// and the first and the last step.
    steps: [u64; 2],
}

impl Asked {
    /// `NAME:FROM-TO`; None: it is something else.
    pub(super) fn of(text: &[u8]) -> Option<Self> {
        let mut parts = text.split(|&letter| letter == b':');
        let (own, steps) = (parts.next()?, parts.next()?);
        let mut steps = steps.split(|&letter| letter == b'-').map(plan::number);
        let steps = [steps.next()??, steps.next()??];
        let mut name = [0; NAME];
        name.get_mut(..own.len())?.copy_from_slice(own);
        Some(Self { name, length: own.len(), steps }).filter(|own| own.length > 0 && parts.next().is_none())
    }

    /// The script `name` is one of them, in the step `step`.
    pub(super) fn has(&self, step: u64, name: impl FnOnce() -> [u8; NAME]) -> bool {
        (self.steps[0]..=self.steps[1]).contains(&step) && name()[..self.length] == self.name[..self.length]
    }
}

/// Whose are asked for; None: nobody's.
static ASKED: Cell<Option<Asked>> = Cell::new(None);
/// The switch was read.
static IS_READ: AtomicBool = AtomicBool::new(false);
/// Values shown in this session.
static SHOWN: AtomicU32 = AtomicU32::new(0);
/// The row that is being filled,
static TEXT: [Cell<u8>; LETTERS] = [const { Cell::new(0) }; LETTERS];
/// so many letters of it,
static LENGTH: AtomicUsize = AtomicUsize::new(0);
/// and its step.
static STEP: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    LENGTH.store(0, Relaxed);
    SHOWN.store(0, Relaxed);
}

/// See `ASKED`.
fn asked_for() -> Option<Asked> {
    if !IS_READ.swap(true, Relaxed) {
        let mut text = [0u8; NAME + 48];
        let length = net::environment_variable(SWITCH, &mut text) as usize;
        ASKED.set(text.get(..length).and_then(Asked::of));
    }
    ASKED.get()
}

/// What the value at `at` is in the sums, in hex.
fn show_value(row: &mut Row<'_>, at: Address) {
    let words = wrote::words_of(at);
    for (i, word) in words.iter().take(WORDS).enumerate() {
        row.append_text(if i == 0 { "" } else { "." }).append_hex(word.get());
    }
    if words.len() > WORDS {
        row.append_text("+").append_uint((words.len() - WORDS) as u32);
    }
}

/// The script that runs, `who` in the sums, which every PC runs, writes: at whom, under what name, and what, X4's three values.
/// On the frame thread.
pub(super) fn write_down(who: u32, [whom, name, what]: [Address; 3]) {
    let Some(wanted) = asked_for() else { return };
    let own = || match script_rng::running() {
        Some(Running::Mission(cue)) => looks::name_of(Address::new(cue)),
        _ => script_rng::running_name(),
    };
    if SHOWN.load(Relaxed) >= MOST || !wanted.has(gate::tick(), own) {
        return;
    }
    SHOWN.fetch_add(1, Relaxed);
    let mut text = [0u8; ONE];
    let mut row = Row::begin(&mut text);
    row.append_text(" ").append_hex(wrote::place_of(who)).append_text(":");
    if whom.load_plain::<u32>() == value::SCRIPT_VALUE_TYPE_CUE {
        let cue = whom.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>();
        row.append_text("c").append_hex_u64(if routes_resolve::is_own(cue) { 1 } else { cue });
    } else {
        show_value(&mut row, whom);
    }
    row.append_text(":");
    if let Some(letters) = asked::note(name) {
        row.append_chars(letters.bytes());
    } else {
        row.append_text("{");
        show_value(&mut row, name);
        row.append_text("}");
    }
    row.append_text("=");
    show_value(&mut row, what);
    let length = usize::try_from(row.end()).unwrap_or(0);
    if STEP.load(Relaxed) != gate::tick() || LENGTH.load(Relaxed) + length > LETTERS {
        show();
    }
    STEP.store(gate::tick(), Relaxed);
    let from = LENGTH.fetch_add(length, Relaxed);
    TEXT[from..from + length].iter().zip(&text[..length]).for_each(|(to, &letter)| to.set(letter));
}

/// The row as it is goes into the log, and another one begins.
pub(super) fn show() {
    let length = LENGTH.swap(0, Relaxed);
    if length == 0 {
        return;
    }
    let text: [u8; LETTERS] = core::array::from_fn(|i| if i < length { TEXT[i].get() } else { 0 });
    wrote::write(|row| {
        row.append_text("SECTOR_OWNER_WRITES").u64("tick", STEP.load(Relaxed));
        row.append_chars(&text);
        true
    });
}

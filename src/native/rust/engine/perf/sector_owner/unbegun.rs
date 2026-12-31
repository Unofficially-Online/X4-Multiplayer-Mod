//! A SCRIPT THAT HAS NOT RUN A LINE IS SAVED AS ONE THAT BEGINS. In a sector another PC works out nobody's script runs here
//! (`hold`): a copy's people began theirs when the sector got its owner, or for the save that is due (`saves`), and stand still
//! ahead of the first line. X4 has nobody like that in a save of its own, for there a script that begins gets to its first wait
//! in the same step. So its writer (0x10644c0) gives each script a place, counted in waits, and of one that has not begun
//! it says "at the first wait". Whoever loads that goes on BEHIND the first wait, and what the lines above it set is missing.
//! MEASURED (the autosave of shsave-1c-0563sv, gone on from in shsave-3c-0563sv): 7,802 of 37,769 scripts stood so, and in an
//! ordinary save none of 39,489. The 7,221 pilots among them logged an error each in the load's first step, all 288 engineers
//! did, and 91 ships without a list of what their turrets may do logged some 8,200 in five minutes.
//! READING: the first wait of a pilot's script is a minute long, so such a ship does nothing for up to a minute behind the load.
//! X4's reader knows a script that begins: one without a place whose wake says "returnfrominterrupt" starts at its first line in
//! the first step (0xb5a060, 0x1069000 and 0x106d250, READING). So X4 writes it with that wake here, and then its place is taken
//! out of the row. X4 itself writes that wake only for a script that was interrupted, and never one without a place; its reader
//! takes this too (READING, by a second reader as well), so such a save loads without us.
//! ONLY IN THE FILE: the script here stands as it stood. No PC tells another anything of this, for each writes its own file,
//! and everybody loads the same one. A Resync's save has none of these: all begin before it.
//! `sown_ub_saved`: scripts saved so, above 0 behind a save with owned sectors; `sown_ub_left`: rows that were not as we know
//! them and stayed X4's, the goal is 0. Both are each PC's own. `X4MP_SECTOR_BEGINS=0` leaves all to X4.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{ai_script_context, exec_state, std_string, xml_attribute, xml_node};
use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{Set, Site, Stub};
use x4::{Address, Cell, Row, image};

use super::events::count;
use super::turns;

/// The switch: `0` leaves it to X4.
const SWITCH: &CStr = c"X4MP_SECTOR_BEGINS";

/// X4's function that writes a script into its row of a save: the script, the row.
type WriteFn = extern "C" fn(usize, usize);
/// It.
const WRITE: Function = Function::new(0x106_44c0, 0, c"", c"ai_script_context.write");
/// Its only call.
static CALL: facts::Site = facts::Site::new(0x106_acf5, &[], None, WRITE.rva, SiteKind::Call, 0);

/// Where the label a script stands behind is in its state: a string.
const LABEL: usize = 0xa0;
/// The first of the two marks of a script that is interrupted.
const INTERRUPTED: usize = ai_script_context::proposed::IMPORT_FLAGS;
/// The time of a script that waits for nothing, and never has: -1.
const NEVER: u64 = 0xbff0_0000_0000_0000;
/// The wake of a script that starts.
const STARTING: u32 = 1;
/// "returnfrominterrupt".
const RETURNS: u32 = 0x80;
/// The attribute `index`: X4's number of the name, the same in both builds.
const PLACE: u32 = 0x20c;
/// An attribute, in words.
const WORDS: usize = xml_attribute::proposed::SIZE as usize / size_of::<u64>();
/// More attributes than a script's row has.
const MOST: usize = 64;

/// How a script stands.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stands {
    /// Its next line,
    pub(super) next: u64,
    /// the time it has waited since, as bits,
    pub(super) since: u64,
    /// the length of the label it is behind,
    pub(super) label: u64,
    /// what woke it,
    pub(super) wake: u32,
    /// whether it waits,
    pub(super) waits: bool,
    /// and whether it is interrupted.
    pub(super) is_interrupted: bool,
}

impl Stands {
    /// Of the script at `context`; None: it has no state.
    fn of(context: Address) -> Option<Self> {
        let state = context.offset(ai_script_context::CALL_FRAME).read::<Address>()?;
        if state.is_null() {
            return None;
        }
        Some(Self {
            next: state.offset(exec_state::PROGRAM_COUNTER).read()?,
            since: state.offset(exec_state::AI_EXEC_STATE_ACTION_START_TIME).read()?,
            label: state.offset(LABEL + std_string::SIZE).read()?,
            wake: context.offset(ai_script_context::WAKE_MASK).read()?,
            waits: state.offset(exec_state::FLAGS).read::<u8>()? != 0,
            is_interrupted: context.offset(INTERRUPTED).read::<u8>()? != 0,
        })
    }

    /// It has not run a line, and nothing but its start has woken it.
    pub(super) const fn has_not_begun(&self) -> bool {
        self.next == 0
            && self.since == NEVER
            && self.label == 0
            && self.wake & !STARTING == 0
            && !self.waits
            && !self.is_interrupted
    }
}

/// Scripts saved as such that begin,
static SAVED: AtomicU64 = AtomicU64::new(0);
/// and rows that were not as we know them.
static LEFT: AtomicU64 = AtomicU64::new(0);

/// X4 writes the script at `context` into the row at `row` of a save.
extern "C" fn write(context: usize, row: usize) {
    let own = Address::new(context);
    let write = WRITE.as_c_fn::<WriteFn>();
    if !Stands::of(own).is_some_and(|own| own.has_not_begun()) {
        return write(context, row);
    }
    let wake = own.offset(ai_script_context::WAKE_MASK);
    let before = wake.load_plain::<u32>();
    wake.store_plain(RETURNS);
    write(context, row);
    wake.store_plain(before);
    count(if has_no_place(Address::new(row)) { &SAVED } else { &LEFT });
}

/// The row at `row` loses its place. False: there was none, or another one than the first.
fn has_no_place(row: Address) -> bool {
    let word = |at: usize| row.offset(at).load_plain::<u64>() as usize;
    let own = row.offset(xml_node::proposed::ATTRIBUTES_WINDOWS);
    let is_inline =
        word(xml_node::proposed::ATTRIBUTE_CAPACITY_WINDOWS) == xml_node::proposed::VECTOR_INLINE_CAPACITY as usize;
    let first = if is_inline { own } else { own.load_plain::<Address>() };
    let had = word(xml_node::proposed::ATTRIBUTE_COUNT_WINDOWS);
    if first.is_null() || had > MOST {
        return false;
    }
    let at = |place: usize| first.offset(place * WORDS * size_of::<u64>());
    let mut rows = [[0u64; WORDS]; MOST];
    let rows = &mut rows[..had];
    for (place, own) in rows.iter_mut().enumerate() {
        *own = at(place).load_plain();
    }
    let Some(left) = without_place(rows) else {
        return false;
    };
    // An attribute's text is short enough to stand in it, or is held by its pointer: so one may be moved as it is.
    for (place, own) in rows[..left].iter().enumerate() {
        at(place).store_plain(*own);
    }
    row.offset(xml_node::proposed::ATTRIBUTE_COUNT_WINDOWS).store_plain(left as u64);
    true
}

/// The attributes `rows` without the place, in their order, and how many are left. None: there is not just one, or it is not "0".
pub(super) fn without_place(rows: &mut [[u64; WORDS]]) -> Option<usize> {
    let mut places = rows.iter().enumerate().filter(|(_, own)| own[0] as u32 == PLACE);
    let (at, own) = places.next()?;
    let is_first = own[1] as u8 == b'0' && own[3] == 1 && own[4] < 16;
    if places.next().is_some() || !is_first {
        return None;
    }
    rows[at..].rotate_left(1);
    Some(rows.len() - 1)
}

/// The place of `CALL`,
static SITE: [Site; 1] = [const { Site::new() }; 1];
/// and the way from there to `write`.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// The place is ours.
const OURS: u32 = 1;
/// It could not be taken, or the switch says no: X4 writes the scripts as ever.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// The place is ours.
fn install() -> bool {
    if turns::number(SWITCH) == Some(0) || !image::mapped(WRITE.rva) {
        return false;
    }
    SITE[0].aim_call(&CALL, c"sector_owner_unbegun", None);
    let code = Code::of(write as WriteFn);
    let way = || Stub::near(&CALL, code, |code: Code| SITE[0].reaches(code));
    let Some(stub) = STUB.get().or_else(way) else {
        return false;
    };
    STUB.set(Some(stub));
    SITE[0].aim_call(&CALL, c"sector_owner_unbegun", Some(stub.code()));
    Set::all_or_none(&SITE).install()
}

/// At the start of a step, on the frame thread: the place is ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.swap(X4S, Relaxed) != OURS || Set::all_or_none(&SITE).restore()
}

/// Another session begins.
pub(super) fn forget() {
    [&SAVED, &LEFT].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of `PERF_SINCE`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_ub_state", STATE.load(Relaxed));
    row.u64("sown_ub_saved", SAVED.load(Relaxed));
    row.u64("sown_ub_left", LEFT.load(Relaxed));
}

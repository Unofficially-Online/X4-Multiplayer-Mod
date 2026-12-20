//! The record at the apply (version 2, or version 1 still): the plan decoded into the state (run) or only walked
//! (check); loadouts and their arrays go into the arena in X4's UILoadout layout for X4's converter (C's
//! uicons_gplan and its parts).
use core::ffi::CStr;

use x4::{Address, CText};

use super::c_api::{self, Reader};
use super::plan_v2::{self, In};
use super::state::STATE;
use super::types::{
    ARENA_BYTES, ARRAY_MAX, ENTRIES_MAX, Entry, F_LOADOUT, Group1, LISTS, Loadout1, Macro1, NONE, PLAN_V1,
    PLAN_VERSION, PLOT_WORDS, TRANSFORM_WORDS,
};

impl In for Reader {
    type Text = CText;

    /// A byte.
    fn byte(&mut self) -> u32 {
        Reader::g8(*self)
    }

    /// Two bytes.
    fn half(&mut self) -> u32 {
        Reader::g16(*self)
    }

    /// Four bytes.
    fn word(&mut self) -> u32 {
        Reader::g32(*self)
    }

    /// A text of the batch's pool.
    fn text(&mut self, nullable: bool) -> CText {
        Reader::text(*self, nullable)
    }

    /// The text is NULL.
    fn none(text: CText) -> bool {
        text.is_null()
    }

    /// The record stopped.
    fn stopped(&self) -> bool {
        Reader::failed(*self)
    }

    /// The record stops for `why`, unless it stopped already.
    fn refuse(&mut self, why: &'static CStr) {
        if !Reader::failed(*self) {
            Reader::set_why(*self, why);
        }
    }
}

/// The macro lists of a loadout (weapons, turrets, shields, engines).
const MACRO_LISTS: usize = 4;
/// The software list.
const SOFTWARE_LIST: usize = 8;

/// The decoded plan's base, for the rows (C's uicons_rx_base).
pub fn base() -> u64 {
    STATE.plan_base.get()
}

/// `n` zeroed bytes of the arena at the run (16-byte steps); the check pass only walks and gets the arena's start;
/// NULL with "arena" when it is full (C's uicons_alloc).
fn arena_take(r: Reader, n: usize) -> Address {
    let need = (n + 15) & !15;
    if r.failed() {
        return Address::NULL;
    }
    if !r.run() {
        return c_api::arena_at();
    }
    let used = STATE.arena_used.get() as usize;
    if need > ARENA_BYTES - used {
        r.set_why(c"arena");
        return Address::NULL;
    }
    STATE.arena_used.set((used + need) as u32);
    STATE.arena.0.with_mut(|arena| arena[used..used + n].fill(0));
    c_api::arena_at().offset(used)
}

/// A loadout's macro list: its array in the arena (NULL at the check or when empty) and count (C's
/// uicons_gmacro1).
fn macros_read(r: Reader) -> (Address, u32) {
    let n = r.g16();
    let array = if n != 0 { arena_take(r, size_of::<Macro1>() * n as usize) } else { Address::NULL };
    if n as usize > ARRAY_MAX && !r.failed() {
        r.set_why(c"array");
    }
    for i in 0..n as usize {
        if r.failed() {
            break;
        }
        let macro_name = r.text_at(true);
        let kind = r.text_at(true);
        let slot = r.g32() as usize;
        let optional = r.g8() as u8;
        if r.run() && !array.is_null() {
            let entry = Macro1 { macro_name, kind, slot, optional, pad: [0; 7] };
            array.offset(i * size_of::<Macro1>()).store_plain(entry);
        }
    }
    (if r.run() { array } else { Address::NULL }, n)
}

/// A loadout's group list: its array in the arena (NULL at the check or when empty) and count (C's
/// uicons_ggroup1).
fn groups_read(r: Reader) -> (Address, u32) {
    let n = r.g16();
    let array = if n != 0 { arena_take(r, size_of::<Group1>() * n as usize) } else { Address::NULL };
    if n as usize > ARRAY_MAX && !r.failed() {
        r.set_why(c"array");
    }
    for i in 0..n as usize {
        if r.failed() {
            break;
        }
        let macro_name = r.text_at(true);
        let path = r.text_at(true);
        let group = r.text_at(true);
        let count = r.g32();
        let optional = r.g8() as u8;
        if r.run() && !array.is_null() {
            let entry = Group1 { macro_name, path, group, count, optional, pad: [0; 3] };
            array.offset(i * size_of::<Group1>()).store_plain(entry);
        }
    }
    (if r.run() { array } else { Address::NULL }, n)
}

/// A whole loadout into the arena: its address at the run, NULL at the check (C's uicons_gloadout).
fn loadout_read(r: Reader) -> Address {
    let at = arena_take(r, size_of::<Loadout1>());
    let mut loadout = Loadout1::default();
    let mut lists = [(Address::NULL, 0u32); LISTS];
    for list in &mut lists[..MACRO_LISTS] {
        *list = macros_read(r);
    }
    for list in &mut lists[MACRO_LISTS..MACRO_LISTS + 2] {
        *list = groups_read(r);
    }
    // Ammo and units come from the batch arena (reset per record).
    for list in &mut lists[MACRO_LISTS + 2..SOFTWARE_LIST] {
        *list = r.ammo();
    }
    let software_count = r.g16();
    let software =
        if software_count != 0 { arena_take(r, 8 * software_count as usize) } else { Address::NULL };
    lists[SOFTWARE_LIST] = (software, software_count);
    if software_count as usize > ARRAY_MAX && !r.failed() {
        r.set_why(c"array");
    }
    for e in 0..software_count as usize {
        if r.failed() {
            break;
        }
        let ware = r.text_at(true);
        if r.run() && !software.is_null() {
            software.offset(e * 8).store_plain(ware);
        }
    }
    loadout.thruster.macro_name = r.text_at(true);
    loadout.thruster.optional = r.g8() as u8;
    for (list, (array, count)) in loadout.lists.iter_mut().zip(lists) {
        list.at = array;
        list.count = count;
    }
    if !r.run() {
        return Address::NULL;
    }
    if !at.is_null() {
        at.store_plain(loadout);
    }
    at
}

/// The record into the state's plan (run) or only walked (check): true, or false with the reader's why (C's
/// uicons_gplan).
pub fn plan_read(r: Reader) -> bool {
    if r.run() {
        STATE.arena_used.set(0);
        STATE.plan_base.set(0);
        STATE.plan_plot.set([0; PLOT_WORDS]);
        STATE.plan_bookmark.set(0);
        STATE.plan_sequence_flag.set(0);
        STATE.plan_count.set(0);
        STATE.plan_entries.fill(Entry::EMPTY);
    }
    let version = r.g8();
    if version != PLAN_VERSION && version != PLAN_V1 && !r.failed() {
        r.set_why(c"plan_version");
    }
    let v1 = version == PLAN_V1;
    let base = r.g64();
    let mut plot = [0u32; PLOT_WORDS];
    for word in &mut plot {
        *word = r.g32();
    }
    let mut input = r;
    let limit = u64::from(u32::MAX);
    let bookmark = if v1 { r.g32() } else { plan_v2::varint_read(&mut input, limit) as u32 };
    let flag = r.g8();
    let count = if v1 { r.g16() } else { plan_v2::varint_read(&mut input, limit) as u32 };
    if count as usize > ENTRIES_MAX && !r.failed() {
        r.set_why(c"entries");
    }
    if r.run() {
        STATE.plan_base.set(base);
        STATE.plan_plot.set(plot);
        STATE.plan_bookmark.set(bookmark);
        STATE.plan_sequence_flag.set(flag as u8);
        STATE.plan_count.set(count);
    }
    let mut previous = 0;
    let mut flags = [0u8; ENTRIES_MAX];
    for index in 0..count {
        if r.failed() {
            break;
        }
        let entry =
            if v1 { entry_read(r, index) } else { entry2_read(r, index as usize, &mut previous, &mut flags) };
        if r.run() {
            STATE.plan_entries.set_at(index as usize, entry);
        }
    }
    !r.failed()
}

/// Entry `index` of a version 2 record; `previous`: the last present ID; `flags`: the entries' flags so far, a
/// loadout may be an earlier entry's (the run gets that entry's; C's uicons_gentry2).
fn entry2_read(r: Reader, index: usize, previous: &mut u64, flags: &mut [u8; ENTRIES_MAX]) -> Entry {
    let mut input = r;
    let row = plan_v2::entry_read(&mut input, previous, index);
    let mut entry = Entry::EMPTY;
    entry.id = row.id;
    entry.macro_name = row.macro_name;
    entry.connection = row.connection;
    entry.predecessor = row.predecessor;
    entry.predecessor_connection = row.predecessor_connection;
    entry.transform = row.transform;
    entry.flags = row.flags;
    flags[index] = row.flags;
    if row.flags & F_LOADOUT != 0 {
        entry.loadout = match plan_v2::loadout_back_read(&mut input, index, &flags[..]) {
            Some(0) => loadout_read(r),
            Some(back) if r.run() => STATE.plan_entries.at(index - back).loadout,
            _ => Address::NULL,
        };
    }
    entry
}

/// Entry `index` of a version 1 record.
fn entry_read(r: Reader, index: u32) -> Entry {
    let mut entry = Entry::EMPTY;
    entry.id = r.g64();
    entry.macro_name = r.text(false);
    entry.connection = r.text(true);
    entry.predecessor = r.g16();
    entry.predecessor_connection = r.text(true);
    if entry.predecessor != NONE && entry.predecessor >= index && !r.failed() {
        r.set_why(c"order");
    }
    if entry.predecessor == NONE && !entry.predecessor_connection.is_null() && !r.failed() {
        r.set_why(c"order");
    }
    let mask = r.g16();
    for (k, word) in entry.transform.iter_mut().enumerate().take(TRANSFORM_WORDS) {
        *word = if (mask >> k) & 1 != 0 { r.g32() } else { 0 };
    }
    entry.flags = r.g8() as u8;
    if entry.flags > 15 && !r.failed() {
        r.set_why(c"flags");
    }
    if entry.flags & F_LOADOUT != 0 {
        entry.loadout = loadout_read(r);
    }
    entry
}

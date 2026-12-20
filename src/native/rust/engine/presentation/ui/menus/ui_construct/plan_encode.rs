//! The capture of the confirm claim's 'Q' argument: the holomap's edited sequence as one record (version 2), each
//! entry's names, predecessor, transform, flags and loadout (C's uicons_plan_out and its parts).
use x4::Address;
use x4::data::{
    component, construction_entry, construction_map_behavior, construction_sequence, container, holo_map,
    map_behavior,
};

use super::c_api::{self, Writer};
use super::names_read::{connection_name, find_connection, find_macro, macro_name};
use super::plan_v2::{self, Entry2, LOADOUT_KEY_MAX, Loadouts, Out, Rewind};
use super::pointers_read::pointer_at;
use super::sequences_read::{entries, fingerprint, index_of, is, known_id, planned, plot};
use super::state::{AMMO_EMPTY, GROUP_EMPTY, MACRO_EMPTY, STATE};
use super::types::{
    ARRAY_MAX, Counts1, ENTRIES_MAX, F_BOOKMARK, F_FIXED, F_FLAG, F_LOADOUT, Group1, LISTS, Loadout1, Macro1,
    NONE, Name, PLAN_VERSION, TRANSFORM_WORDS,
};

/// The lists of a loadout that hold macro entries (weapons, turrets, shields, engines).
const MACRO_LISTS: usize = 4;
/// The first list of group entries (turret groups, shield groups follow the macro lists).
const GROUP_LISTS: usize = MACRO_LISTS;
/// The ammo list, then the units list.
const AMMO_LIST: usize = 6;
/// The software list.
const SOFTWARE_LIST: usize = 8;

impl Out for Writer {
    type Text = Address;

    /// A byte.
    fn byte(&mut self, value: u32) {
        Writer::u8(*self, value);
    }

    /// Two bytes.
    fn half(&mut self, value: u32) {
        Writer::u16(*self, value);
    }

    /// Four bytes.
    fn word(&mut self, value: u32) {
        Writer::u32(*self, value);
    }

    /// The C text at `text` through the batch's pool.
    fn text(&mut self, text: Address, nullable: bool) {
        Writer::text_at(*self, text, nullable);
    }
}

impl Rewind for Writer {
    /// The bytes written.
    fn length(&self) -> usize {
        Writer::written(*self)
    }

    /// The texts in the batch's pool.
    fn strings(&self) -> usize {
        Writer::pooled(*self)
    }

    /// The written bytes `from..to` copied into `room`.
    fn bytes<'k>(&self, from: usize, to: usize, room: &'k mut [u8; LOADOUT_KEY_MAX]) -> Option<&'k [u8]> {
        let key = room.get_mut(..to.checked_sub(from)?)?;
        if Writer::bytes_at(*self).offset(from).read_into(key) { Some(&*key) } else { None }
    }

    /// The bytes from `n` on are taken back.
    fn rewind(&mut self, n: usize) {
        Writer::take_back(*self, n);
    }

    /// The bytes from `n` on and the refusal are taken back.
    fn clear(&mut self, n: usize) {
        Writer::take_back_refusal(*self, n);
    }

    /// The record is refused.
    fn refused(&self) -> bool {
        Writer::failed(*self)
    }
}

/// A version 2 record being written: the edited sequence, the station's planned sequence, the last present ID and
/// the loadouts so far.
struct Capture<'a> {
    /// The holomap whose sequence it is.
    holomap: u64,
    /// The station's planned sequence (known IDs).
    planned: Address,
    /// The edited sequence's entry vector.
    begin: Address,
    /// Its entries.
    count: usize,
    /// The last present ID.
    previous: u64,
    /// The distinct loadouts so far.
    loadouts: Loadouts<'a>,
}

/// One entry's loadout as X4's converter makes it (its lists: the capture's arrays); None with the writer's why
/// (C's uicons_loadout_get).
fn loadout_get(w: Writer, holomap: u64, index: usize) -> Option<Loadout1> {
    let functions = c_api::functions();
    let (Some(counts_of), Some(loadout_of)) = (functions.counts, functions.loadout) else {
        w.set_why(c"loadout");
        return None;
    };
    let mut counts: Counts1 = [0; LISTS];
    c_api::call_counts(counts_of, &mut counts, holomap, index);
    if counts.iter().any(|&n| n as usize > ARRAY_MAX) {
        w.set_why(c"array");
        return None;
    }
    let mut loadout = Loadout1::default();
    for (list, count) in loadout.lists.iter_mut().zip(counts) {
        list.count = count;
    }
    for k in 0..MACRO_LISTS {
        loadout.lists[k].at = c_api::capture_macros_at(k);
    }
    for k in 0..2 {
        loadout.lists[GROUP_LISTS + k].at = c_api::capture_groups_at(k);
        loadout.lists[AMMO_LIST + k].at = c_api::capture_ammo_at(k);
    }
    loadout.lists[SOFTWARE_LIST].at = c_api::capture_software_at();
    STATE.capture_macros.store([[MACRO_EMPTY; ARRAY_MAX]; 4]);
    STATE.capture_groups.store([[GROUP_EMPTY; ARRAY_MAX]; 2]);
    STATE.capture_ammo.store([[AMMO_EMPTY; ARRAY_MAX]; 2]);
    STATE.capture_software.fill(Address::NULL);
    c_api::call_loadout(loadout_of, &mut loadout, holomap, index);
    Some(loadout)
}

/// A loadout as version 1 lays it out, version 2 after its 0 (C's uicons_loadout_put).
fn loadout_put(w: Writer, loadout: &Loadout1) {
    for list in &loadout.lists[..MACRO_LISTS] {
        if w.failed() {
            break;
        }
        w.u16(w.count(u64::from(list.count)));
        for e in 0..list.count as usize {
            if w.failed() {
                break;
            }
            let entry = list.at.offset(e * size_of::<Macro1>()).load_plain::<Macro1>();
            w.text_at(entry.macro_name, true);
            w.text_at(entry.kind, true);
            if entry.slot as u64 > u64::from(u32::MAX) {
                w.set_why(c"slot");
            }
            w.u32(entry.slot as u32);
            w.u8(u32::from(entry.optional));
        }
    }
    for list in &loadout.lists[GROUP_LISTS..GROUP_LISTS + 2] {
        if w.failed() {
            break;
        }
        w.u16(w.count(u64::from(list.count)));
        for e in 0..list.count as usize {
            if w.failed() {
                break;
            }
            let entry = list.at.offset(e * size_of::<Group1>()).load_plain::<Group1>();
            w.text_at(entry.macro_name, true);
            w.text_at(entry.path, true);
            w.text_at(entry.group, true);
            w.u32(entry.count);
            w.u8(u32::from(entry.optional));
        }
    }
    w.ammo(loadout.lists[AMMO_LIST].at, loadout.lists[AMMO_LIST].count);
    w.ammo(loadout.lists[AMMO_LIST + 1].at, loadout.lists[AMMO_LIST + 1].count);
    let software = loadout.lists[SOFTWARE_LIST];
    w.u16(w.count(u64::from(software.count)));
    for e in 0..software.count as usize {
        if w.failed() {
            break;
        }
        w.text_at(software.at.offset(e * 8).load_plain::<Address>(), true);
    }
    w.text_at(loadout.thruster.macro_name, true);
    w.u8(u32::from(loadout.thruster.optional));
}

/// The head every plan record starts with: the version, the station's planned sequence's fingerprint (the base)
/// and the plot as they are now; the station, NULL when it is refused (C's uicons_head_out).
pub fn head_write(w: Writer, container: u64) -> Address {
    let object = c_api::component_of(container);
    if object.is_null() {
        w.set_why(c"unmapped");
        return Address::NULL;
    }
    if !is(object, component::slot::IS_REAL_CLASS, container::proposed::CLASS_CONTAINER) {
        w.set_why(c"container");
        return Address::NULL;
    }
    let plot = plot(container);
    w.u8(PLAN_VERSION);
    w.u64(fingerprint(planned(object)));
    for word in plot {
        w.u32(word);
    }
    object
}

/// The confirm's whole sequence into the record; the writer's why says why when it is refused (C's
/// uicons_plan_out).
pub fn plan_write(w: Writer, container: u64, holomap: u64) {
    if w.failed() {
        return;
    }
    if c_api::ready() == 0 {
        w.set_why(c"plan_off");
        return;
    }
    let object = head_write(w, container);
    if object.is_null() {
        return;
    }
    let map = c_api::functions().holomap.map_or(Address::NULL, |holomap_of| holomap_of(holomap));
    let behavior =
        if map.is_null() { Address::NULL } else { pointer_at(map.offset(holo_map::HOLOMAP_BEHAVIOR)) };
    if behavior.is_null()
        || c_api::call_class_test(
            behavior,
            map_behavior::proposed::slot::IS_KIND,
            map_behavior::proposed::KIND_CONSTRUCTION_MAP,
        ) == 0
    {
        w.set_why(c"holomap");
        return;
    }
    let sequence = pointer_at(behavior.offset(construction_map_behavior::SEQUENCE));
    let planned = planned(object);
    let (begin, count) = entries(sequence);
    if sequence.is_null() || begin.is_null() {
        w.set_why(c"sequence");
        return;
    }
    if count > ENTRIES_MAX {
        w.set_why(c"entries");
        return;
    }
    let Some(bookmark) = sequence.offset(construction_sequence::proposed::CURRENT_BOOKMARK).read::<u32>()
    else {
        w.set_why(c"sequence");
        return;
    };
    let Some(flag) = sequence.offset(construction_sequence::proposed::FLAG).read::<u8>() else {
        w.set_why(c"sequence");
        return;
    };
    let mut out = w;
    plan_v2::varint_write(&mut out, u64::from(bookmark));
    w.u8(u32::from(flag));
    plan_v2::varint_write(&mut out, count as u64);
    STATE.loadout_classes.with_mut(|classes| {
        let keys = STATE.loadout_keys.bytes_mut();
        let loadouts = Loadouts { classes, keys, count: 0, used: 0 };
        let mut capture = Capture { holomap, planned, begin, count, previous: 0, loadouts };
        for index in 0..count {
            if w.failed() || !entry_write(w, &mut capture, index) {
                return;
            }
        }
    });
}

/// A name buffer's text as the writer reads it.
fn text_of(name: &Name) -> Address {
    Address::new(name.as_ptr() as usize)
}

/// The name of `connection` (of `macro_at`) into `name`, when it finds the same connection again by the lookup the
/// apply makes.
fn connection_found(macro_at: Address, connection: Address, name: &mut Name) -> bool {
    connection_name(connection, name).is_some_and(|n| find_connection(macro_at, &name[..n]) == connection)
}

/// Entry `index` of the edited sequence into the record: false when it is refused (the writer's why is set).
fn entry_write(mut w: Writer, c: &mut Capture<'_>, index: usize) -> bool {
    let entry = pointer_at(c.begin.offset(index * 8));
    let mut transform = [0u32; TRANSFORM_WORDS];
    let mut flags = [0u8; 3];
    let id =
        if entry.is_null() { None } else { entry.offset(construction_entry::proposed::ID).read::<u64>() };
    let Some(id) = id.filter(|_| {
        entry.offset(construction_entry::proposed::TRANSFORM).read_slice(&mut transform)
            && entry.offset(construction_entry::proposed::FIXED).read_into(&mut flags)
    }) else {
        w.set_why(c"memory");
        return false;
    };
    let macro_at = pointer_at(entry.offset(construction_entry::proposed::MACRO));
    let connection = pointer_at(entry.offset(construction_entry::proposed::CONNECTION));
    let predecessor = pointer_at(entry.offset(construction_entry::proposed::PREDECESSOR));
    let predecessor_connection =
        pointer_at(entry.offset(construction_entry::proposed::PREDECESSOR_CONNECTION));
    // Each name must find the same object again, by the lookup the apply makes.
    let mut names: [Name; 3] = [[0; _]; 3];
    let [macro_text, connection_text, predecessor_text] = &mut names;
    if macro_name(macro_at, macro_text).is_none_or(|n| find_macro(&macro_text[..n]) != macro_at) {
        w.set_why(c"macro");
        return false;
    }
    if !connection.is_null() && !connection_found(macro_at, connection, connection_text) {
        w.set_why(c"connection");
        return false;
    }
    let p = if predecessor.is_null() { NONE } else { index_of(c.begin, c.count, predecessor) };
    // A predecessor is built earlier.
    if !predecessor.is_null() && (p == NONE || p as usize >= index) {
        w.set_why(c"order");
        return false;
    }
    if !predecessor_connection.is_null() {
        let predecessor_macro = if predecessor.is_null() {
            Address::NULL
        } else {
            pointer_at(predecessor.offset(construction_entry::proposed::MACRO))
        };
        if !connection_found(predecessor_macro, predecessor_connection, predecessor_text) {
            w.set_why(c"connection");
            return false;
        }
    }
    let loadout = c_api::functions().upgrade_empty.is_some_and(|empty| {
        c_api::call_upgrade_empty(empty, entry.offset(construction_entry::proposed::UPGRADE_PLAN)) == 0
    });
    let converted = if loadout { loadout_get(w, c.holomap, index) } else { None };
    if loadout && converted.is_none() {
        return false;
    }
    let bit = |set: bool, flag: u8| if set { flag } else { 0 };
    let text = |set: bool, name: &Name| if set { text_of(name) } else { Address::NULL };
    let row = Entry2 {
        // An entry new to the station: every client draws its ID.
        id: if known_id(c.planned, id) { id } else { 0 },
        macro_name: text_of(macro_text),
        connection: text(!connection.is_null(), connection_text),
        predecessor: p,
        predecessor_connection: text(!predecessor_connection.is_null(), predecessor_text),
        transform,
        flags: bit(flags[0] != 0, F_FIXED)
            | bit(flags[1] != 0, F_FLAG)
            | bit(flags[2] != 0, F_BOOKMARK)
            | bit(loadout, F_LOADOUT),
    };
    plan_v2::entry_write(&mut w, &mut c.previous, index, &row);
    if let Some(converted) = converted {
        plan_v2::loadout_write(&mut w, &mut c.loadouts, index, |w| loadout_put(*w, &converted));
    }
    true
}

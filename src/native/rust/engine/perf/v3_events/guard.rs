//! A script asks how many radar contacts of a class, and maybe of an owner, a ship has, "at least one". X4 builds a
//! filter object from the condition's attributes, copies the ship's contacts into a list and runs the filter over it;
//! nearly always nothing is left (a lock box, an abandoned ship). Here the contacts are looked over first: when none is
//! of the class and the owner, the count is 0 whatever the other attributes say, and the answer is X4's "no".
//!
//! `contacts` adds two kinds of question to it: a list of classes, and neither class nor owner.
//!
//! Left to X4, always: a condition with an attribute that draws a random number or that this module cannot read, no
//! constant "at least one", an object that is not there, and any contact that could count; and every question of the
//! scripts that run beside the radar's pass, which X4 answers from the radar's copies (X4MP_V4_RADAR), while the units
//! read here are being written. X4 sets the condition's result variable only with a "yes", so a "no" from here leaves
//! nothing out.
//!
//! `rejects` asks the same before a handler's other conditions: a radar scan's handler checks a few values first and
//! counts last, and all of its conditions have to be true. Only where the ones in front of the count do nothing but
//! answer, and no condition is left to chance.
use core::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{active_gravidar_unit, component, gravidar, gravidar_unit, universe_id, universe_id_map};
use x4::sync::X4Lock;
use x4::{Address, Row, gate, image, os, tls};

use super::contacts::{self, Classes, Kind};
use super::kinds::{sums_field, ticks_per_ms};
use super::{COMPARED, CUT, add, half, now, sites};
use crate::perf::v3_scripts::radar;

/// The condition's attributes: a value holding a list of keyword and value in turn.
const GROUP: usize = 0x20;
/// The condition's object: a value.
const OBJECT: usize = 0x30;
/// The count asked for: its kind, then its first value.
const RANGE: usize = 0x40;
/// The range "at least".
const AT_LEAST: u32 = 2;
/// A counted payload's list (first and end) behind its own counters.
const LIST: usize = 0x18;
/// Bytes of a script value: the type, then eight bytes.
pub(super) const VALUE: usize = 0x10;

/// Value types: a whole number, a keyword, a class, a faction, a list of attributes, an expression.
const NUMBER: u32 = 1;
/// A keyword.
const KEYWORD: u32 = 0x19;
/// A component class.
pub(super) const CLASS: u32 = 0x1c;
/// A faction.
const FACTION: u32 = 0x49;
/// The first type whose payload is counted memory.
const COUNTED_FIRST: u32 = 0x54;
/// The last one.
const COUNTED_LAST: u32 = 0x66;
/// A list of attributes.
pub(super) const ATTRIBUTES: u32 = 0x56;
/// An expression: a list of operands and operators.
const EXPRESSION: u32 = 0x5b;

/// Attribute `class`.
const KEY_CLASS: u32 = 0x9d;
/// Attribute `owner`.
const KEY_OWNER: u32 = 0x28e;
/// Attribute `negate`, and the owner's own one behind it.
const KEY_NEGATE: [u32; 2] = [0x24e, 0x24f];
/// The word `random`: the one property that draws.
const WORD_RANDOM: u32 = 0x9f2;
/// Values in one list, and lists in lists, that are read.
const LONGEST: usize = 256;
/// Lists in lists.
const DEEPEST: u32 = 4;

/// The owner a component shows (its cover's, else its own), virtual.
const SHOWN_OWNER: usize = 706 * 8;
/// Whether a unit's radar is on, virtual.
const UNIT_ACTIVE: usize = 2 * 8;

/// The virtual tables of the conditions known here: a contact count, a value checked, an object's event.
const COUNT_TABLE: u32 = 0x2c09c28;
/// Its answer is a comparison of two values.
const VALUE_TABLE: u32 = 0x2c09a70;
/// Its answer is a comparison with the event record.
const EVENT_TABLE: u32 = 0x2c09c50;
/// A condition's chance: a value, type 0 for none.
const CHANCE: usize = 8;
/// A condition's answer turned round.
const TURNED: usize = 0x1c;
/// The values a value check works out: what is checked, the range's two.
const CHECKED_VALUES: [usize; 3] = [0x20, 0x38, 0x48];
/// The values an event condition works out.
const EVENT_VALUES: [usize; 3] = [0x38, 0x48, 0x58];
/// Conditions of one handler that are read.
const CONDITIONS: usize = 24;

/// X4's `ComponentRegistry::Find`: the map, a runtime ID, the kind.
type Find = extern "C" fn(usize, u64, u32) -> usize;
/// A component's class number.
type ClassOf = extern "C" fn(usize) -> u32;
/// Whether a component is of a class.
type IsClass = extern "C" fn(usize, u32) -> u8;
/// A component's pointer answer.
type Owner = extern "C" fn(usize) -> usize;
/// The radar's unit of a runtime ID.
type FindUnit = extern "C" fn(usize, u64) -> usize;

/// Why a question went to X4.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Why {
    /// A contact may count.
    Candidate,
    /// The attributes cannot be read here.
    Attributes,
    /// Not "at least" a constant number from 1 up.
    Range,
    /// Neither one class nor one owner is named.
    Unnamed,
    /// Something may draw a random number, or its type is unknown here.
    Draws,
    /// The object is not there.
    Object,
    /// X4 answers from the radar's copies now, not from the units (perf/v3_scripts/radar).
    Copies,
}

/// How many there are.
const WHYS: usize = 7;
/// What the guard says.
type Answer = Result<(), Why>;

/// The questions: by column, asked, answered here (under 1: would be), ticks of the whole question.
static ASKED: [[AtomicU64; 3]; 2] = [const { [const { AtomicU64::new(0) }; 3] }; 2];
/// Questions left to X4, by `Why`.
static LEFT: [AtomicU64; WHYS] = [const { AtomicU64::new(0) }; WHYS];
/// Compared with X4: "no" here, of them X4 "yes", of them with X4's random word moved.
static COMPARISONS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Handlers of a scan: asked here first, answered "no" here (under 1: would be), of those X4 said yes.
static HANDLERS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// The count `rejects` has just left to X4: not asked again inside the same handler (0: none).
static ASKED_BEFORE: AtomicU64 = AtomicU64::new(0);
/// Contacts looked at, those whose class was known, owners read.
static LOOKED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Classes known by runtime ID (an object keeps both for its life).
const KNOWN: usize = 8192;
/// The IDs.
static KNOWN_ID: [AtomicU64; KNOWN] = [const { AtomicU64::new(0) }; KNOWN];
/// Their classes.
static KNOWN_CLASS: [AtomicU8; KNOWN] = [const { AtomicU8::new(0) }; KNOWN];
/// X4's class numbers end below this (0x79).
const CLASSES: usize = 128;
/// Whether class `[a * CLASSES + b]`: a is a b: 0 not asked yet, 1 no, 2 yes. X4 answers from a table of the class.
static IS: [AtomicU8; CLASSES * CLASSES] = [const { AtomicU8::new(0) }; CLASSES * CLASSES];

/// Conditions the row describes.
const SEEN: usize = 48;
/// Their addresses.
static SEEN_AT: [AtomicU64; SEEN] = [const { AtomicU64::new(0) }; SEEN];
/// Asked, and answered here.
static SEEN_COUNT: [[AtomicU32; 2]; SEEN] = [const { [const { AtomicU32::new(0) }; 2] }; SEEN];
/// The next one a row describes.
static SEEN_NEXT: AtomicU32 = AtomicU32::new(0);

/// Runtime IDs may mean other objects now: what is known by ID goes.
pub(super) fn forget() {
    for id in &KNOWN_ID {
        id.store(0, Relaxed);
    }
}

/// A value's type and payload.
pub(super) fn value(at: Address) -> (u32, u64) {
    (at.load_plain::<u32>(), at.offset(8).load_plain::<u64>())
}

/// The first value and the number of values of the list in a counted payload.
pub(super) fn list(payload: u64) -> Option<(Address, usize)> {
    if payload == 0 {
        return None;
    }
    let at = Address::new(payload as usize).offset(LIST);
    let (first, end) = (at.load_plain::<usize>(), at.offset(8).load_plain::<usize>());
    let count = end.wrapping_sub(first) / VALUE;
    (count <= LONGEST).then_some((Address::new(first), count))
}

/// The value draws nothing when it is worked out, and all of it can be read here.
fn silent(at: Address, depth: u32) -> bool {
    match value(at) {
        (KEYWORD, word) => word as u32 != WORD_RANDOM,
        (0..COUNTED_FIRST, _) => true,
        (ATTRIBUTES | EXPRESSION, payload) if depth < DEEPEST => list(payload)
            .is_some_and(|(first, count)| (0..count).all(|i| silent(first.offset(i * VALUE), depth + 1))),
        _ => false,
    }
}

/// Where the condition names its class and its owner.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Named {
    /// The value of `class`.
    class: Option<Address>,
    /// The value of `owner`.
    owner: Option<Address>,
}

/// The attributes read: every one silent, none turned round. They may name neither a class nor an owner.
fn named(condition: Address) -> Result<Named, Why> {
    let (kind, payload) = value(condition.offset(GROUP));
    let read = if kind == ATTRIBUTES { list(payload) } else { None };
    let Some((first, count)) = read else { return Err(Why::Attributes) };
    let mut named = Named { class: None, owner: None };
    for pair in 0..count / 2 {
        let key = first.offset(2 * pair * VALUE);
        let at = key.offset(VALUE);
        let (kind, word) = value(key);
        if kind != KEYWORD || KEY_NEGATE.contains(&(word as u32)) {
            return Err(Why::Attributes);
        }
        if !silent(at, 0) {
            return Err(Why::Draws);
        }
        match word as u32 {
            KEY_CLASS => named.class = Some(at),
            KEY_OWNER => named.owner = Some(at),
            _ => {}
        }
    }
    Ok(named)
}

/// "At least" a constant number from 1 up: without a contact that counts the answer is no.
fn asks_for_one(condition: Address) -> bool {
    let (kind, number) = value(condition.offset(RANGE + 8));
    condition.offset(RANGE).load_plain::<u32>() == AT_LEAST && kind == NUMBER && number as i64 >= 1
}

/// The value worked out by X4 in the script's `context`, as `read` takes it (type and payload); a counted answer is
/// given back behind it.
pub(super) fn worked_out<T>(at: Address, context: usize, read: impl FnOnce((u32, u64)) -> T) -> T {
    let known = value(at);
    if known.0 != EXPRESSION && known.0 < COUNTED_FIRST {
        return read(known);
    }
    let mut out = [0u64; 2];
    let answer = Address::new(&raw mut out as usize);
    sites::work_out(at.value(), answer.value(), context);
    let worked = value(answer);
    let taken = read(worked);
    if (COUNTED_FIRST..=COUNTED_LAST).contains(&worked.0) {
        sites::give_back(answer.value());
    }
    taken
}

/// The virtual function at byte `slot` of an X4 object.
fn virtual_at<F: x4::facts::CFn>(object: Address, slot: usize) -> F {
    object
        .load_plain::<Address>()
        .offset(slot)
        .load_plain::<Address>()
        .as_c_fn::<F>()
        .expect("an X4 object's virtual function")
}

/// The object of a runtime ID, NULL when it is gone.
fn object_of(id: u64) -> Address {
    let map = image::load_global(&universe_id::global::MAP);
    let find = universe_id_map::function::FIND.as_c_fn::<Find>();
    Address::new(find(map.value(), id, universe_id_map::proposed::FIND_COMPONENT_FLAG))
}

/// The class number of the object with runtime ID `id`, from the known ones or from the object; None: gone.
fn class_of(id: u64) -> Option<usize> {
    let at = (id ^ (id >> 25)) as usize % KNOWN;
    if KNOWN_ID[at].load(Relaxed) == id {
        add(&LOOKED[1], 1);
        return Some(usize::from(KNOWN_CLASS[at].load(Relaxed)));
    }
    let object = object_of(id);
    if object.is_null() {
        return None;
    }
    let class =
        virtual_at::<ClassOf>(object, component::slot::CLASS_ID_VSLOT.offset())(object.value()) as usize;
    if class < CLASSES {
        KNOWN_CLASS[at].store(class as u8, Relaxed);
        KNOWN_ID[at].store(id, Relaxed);
    }
    Some(class)
}

/// Whether the contact `id` is of one of the classes `wanted`.
fn is_of(id: u64, wanted: &Classes) -> bool {
    class_of(id).is_some_and(|class| wanted.any(|wanted| is_a(id, class, wanted)))
}

/// Whether the object `id`, of class `class`, is a `wanted` too (numbers outside the table: maybe).
fn is_a(id: u64, class: usize, wanted: usize) -> bool {
    if class >= CLASSES || wanted >= CLASSES {
        return true;
    }
    let known = &IS[class * CLASSES + wanted];
    match known.load(Relaxed) {
        1 => return false,
        2 => return true,
        _ => {}
    }
    let object = object_of(id);
    if object.is_null() {
        return false;
    }
    let is =
        virtual_at::<IsClass>(object, component::slot::IS_REAL_CLASS.offset())(object.value(), wanted as u32);
    known.store(1 + u8::from(is != 0), Relaxed);
    is != 0
}

/// Whether the contact `id` shows `owner`.
fn is_owned_by(id: u64, owner: u64) -> bool {
    let object = object_of(id);
    if object.is_null() {
        return false;
    }
    add(&LOOKED[2], 1);
    virtual_at::<Owner>(object, SHOWN_OWNER)(object.value()) as u64 == owner
}

/// Whether the ship `id` has a contact that could count, asked under the radar's own locks, as X4 does.
fn has_candidate(id: u64, classes: Option<&Classes>, owner: Option<u64>) -> bool {
    let worker = image::load_global(&gravidar::global::INSTANCE);
    if worker.is_null() {
        return true;
    }
    let stride = gravidar::proposed::BUCKET_LOCK_STRIDE as usize;
    X4Lock::at(worker.offset(gravidar::BUCKET_LOCKS + (id & 255) as usize * stride)).plain(|| {
        let unit = Address::new(gravidar::function::FIND_UNIT.as_c_fn::<FindUnit>()(worker.value(), id));
        if unit.is_null() || virtual_at::<extern "C" fn(usize) -> u8>(unit, UNIT_ACTIVE)(unit.value()) == 0 {
            return false; // X4 counts an empty list then
        }
        X4Lock::at(unit.offset(gravidar_unit::LOCK)).plain(|| {
            let contacts = unit.offset(active_gravidar_unit::CONTACTS);
            let (first, end) = (contacts.load_plain::<usize>(), contacts.offset(8).load_plain::<usize>());
            let count = end.wrapping_sub(first) / 8;
            add(&LOOKED[0], count as u64);
            (0..count).any(|i| {
                let contact = Address::new(first).offset(i * 8).load_plain::<u64>();
                contact != 0
                    && classes.is_none_or(|classes| is_of(contact, classes))
                    && owner.is_none_or(|owner| is_owned_by(contact, owner))
            })
        })
    })
}

/// "No" without X4 (`Ok`), or why X4 has to be asked.
fn answer(condition: Address, context: usize) -> Answer {
    if radar::answers_from_copies() {
        return Err(Why::Copies);
    }
    let named = named(condition)?;
    if named.class.is_none() && named.owner.is_none() && !contacts::on() {
        return Err(Why::Unnamed);
    }
    if !asks_for_one(condition) {
        return Err(Why::Range);
    }
    let object = condition.offset(OBJECT);
    if !silent(object, 0) {
        return Err(Why::Draws);
    }
    let classes = named.class.and_then(|at| contacts::classes(at, context));
    let faction = |(kind, owner): (u32, u64)| (kind == FACTION && owner != 0).then_some(owner);
    let owner = named.owner.and_then(|at| worked_out(at, context, faction));
    let kind = contacts::kind(classes.as_ref(), owner);
    if kind == Kind::Nothing && !contacts::on() {
        return Err(Why::Unnamed); // a list of classes, or nothing
    }
    let id = sites::runtime_id(object.value(), context);
    if id == 0 || object_of(id).is_null() {
        return Err(Why::Object); // X4 writes a line about it
    }
    let no = !has_candidate(id, classes.as_ref(), owner);
    contacts::counted(kind, no);
    if no { Ok(()) } else { Err(Why::Candidate) }
}

/// The count among a handler's conditions, when everything in front of it only answers; None: X4 goes through them.
fn count_of(conditions: Address, table_at: impl Fn(u32) -> usize) -> Option<Address> {
    let (first, end) = (conditions.load_plain::<usize>(), conditions.offset(8).load_plain::<usize>());
    let count = end.wrapping_sub(first) / 8;
    if count > CONDITIONS {
        return None;
    }
    let is = |table: usize, rva: u32| table == table_at(rva);
    for i in 0..count {
        let condition = Address::new(first).offset(i * 8).load_plain::<Address>();
        if condition.offset(CHANCE).load_plain::<u32>() != 0 {
            return None;
        }
        let table = condition.load_plain::<usize>();
        if is(table, COUNT_TABLE) {
            return (condition.offset(TURNED).load_plain::<u8>() == 0).then_some(condition);
        }
        let values = if is(table, VALUE_TABLE) {
            CHECKED_VALUES
        } else if is(table, EVENT_TABLE) {
            EVENT_VALUES
        } else {
            return None;
        };
        if !values.iter().all(|&at| silent(condition.offset(at), 0)) {
            return None;
        }
    }
    None
}

/// A radar scan's handler is false whatever X4 finds in front of its contact count.
pub(super) fn rejects(conditions: Address, context: usize) -> bool {
    let table_at = |rva: u32| image::address(rva).value();
    let Some(condition) = count_of(conditions, table_at) else { return false };
    add(&HANDLERS[0], 1);
    let no = answer(condition, context).is_ok();
    add(&HANDLERS[1], u64::from(no));
    if no && let Some(at) = seen(condition.value()) {
        let count = &SEEN_COUNT[at];
        count[0].store(count[0].load(Relaxed).wrapping_add(1), Relaxed);
        count[1].store(count[1].load(Relaxed).wrapping_add(1), Relaxed);
    }
    ASKED_BEFORE.store(if no { 0 } else { condition.value() as u64 }, Relaxed);
    no
}

/// The handler has been gone through.
pub(super) fn handler_ends() {
    ASKED_BEFORE.store(0, Relaxed);
}

/// X4 said yes to a handler that `rejects` would have refused: must not happen.
pub(super) fn contradicted() {
    add(&HANDLERS[2], 1);
}

/// The condition's place among those seen.
fn seen(condition: usize) -> Option<usize> {
    let start = (condition >> 4) % SEEN;
    let at = (0..SEEN).map(|step| (start + step) % SEEN).find(|&i| {
        let known = SEEN_AT[i].load(Relaxed);
        known == condition as u64 || known == 0
    })?;
    SEEN_AT[at].store(condition as u64, Relaxed);
    Some(at)
}

/// X4's check of a contact count (condition, event record, frame, context), called through its virtual table.
pub(super) extern "C" fn check(condition: usize, record: usize, frame: usize, context: usize) -> u8 {
    let native = || sites::native_check(condition, record, frame, context);
    let mode = now();
    if mode == 0 || !gate::on_frame_thread() || !gate::active() {
        return native();
    }
    let began = os::timestamp_counter();
    let before = mode == CUT && ASKED_BEFORE.load(Relaxed) == condition as u64;
    let said = if (mode == CUT && !before) || mode == COMPARED {
        let said = answer(Address::new(condition), context);
        if let Err(why) = said {
            add(&LEFT[why as usize], 1);
        }
        Some(said)
    } else {
        None
    };
    let no = said == Some(Ok(()));
    let result = if no && mode == CUT {
        0
    } else {
        let word = tls::random_word();
        let result = native();
        if no {
            add(&COMPARISONS[0], 1);
            add(&COMPARISONS[1], u64::from(result != 0));
            add(&COMPARISONS[2], u64::from(tls::random_word() != word));
        }
        result
    };
    let sums = &ASKED[half()];
    add(&sums[0], 1);
    add(&sums[1], u64::from(no));
    add(&sums[2], os::timestamp_counter().wrapping_sub(began));
    if let Some(at) = seen(condition) {
        let count = &SEEN_COUNT[at];
        count[0].store(count[0].load(Relaxed).wrapping_add(1), Relaxed);
        count[1].store(count[1].load(Relaxed).wrapping_add(u32::from(no)), Relaxed);
    }
    result
}

/// The row's part: questions (asked, "no" from here, microseconds, both columns), why the others went to X4, the
/// comparison, and what was looked at.
pub(super) fn fields(row: &mut Row<'_>) {
    sums_field(row, "v3ev_counts", &ASKED, ticks_per_ms());
    let mut group = |name: &str, numbers: &[AtomicU64]| {
        for (i, number) in numbers.iter().enumerate() {
            if i == 0 {
                row.u64(name, number.load(Relaxed));
            } else {
                row.append_text("/").append_u64(number.load(Relaxed));
            }
        }
    };
    group("v3ev_left", &LEFT);
    group("v3ev_compared", &COMPARISONS);
    group("v3ev_handlers", &HANDLERS);
    group("v3ev_looked", &LOOKED);
}

/// One value for the log: its type and the low half of its payload, a list's values in brackets.
fn describe(row: &mut Row<'_>, at: Address, depth: u32) {
    let (Some(kind), Some(payload)) = (at.read::<u32>(), at.offset(8).read::<u64>()) else {
        row.append_text("?");
        return;
    };
    row.append_hex_digits(kind, 1);
    if kind < COUNTED_FIRST {
        row.append_text(".").append_hex_digits(payload as u32, 1);
    } else if matches!(kind, ATTRIBUTES | EXPRESSION) && depth < DEEPEST {
        let bounds = Address::new(payload as usize).offset(LIST).read::<[usize; 2]>().unwrap_or([0; 2]);
        row.append_text("(");
        for i in 0..(bounds[1].wrapping_sub(bounds[0]) / VALUE).min(12) {
            if i != 0 {
                row.append_text("+");
            }
            describe(row, Address::new(bounds[0]).offset(i * VALUE), depth + 1);
        }
        row.append_text(")");
    }
}

/// Two of the conditions seen, in turn: asked, "no" from here, the range's kind and value, the object, the attributes.
pub(super) fn seen_fields(row: &mut Row<'_>) {
    let known = SEEN_AT.iter().filter(|at| at.load(Relaxed) != 0).count();
    row.u64("v3ev_seen", known as u64);
    let mut left = 2;
    for _ in 0..SEEN {
        let i = SEEN_NEXT.load(Relaxed) as usize % SEEN;
        SEEN_NEXT.store(i as u32 + 1, Relaxed);
        let at = Address::new(SEEN_AT[i].load(Relaxed) as usize);
        if at.is_null() {
            continue;
        }
        row.append_text(" v3ev_c").append_u64(i as u64).append_text("=");
        row.append_uint(SEEN_COUNT[i][0].load(Relaxed)).append_text(":");
        row.append_uint(SEEN_COUNT[i][1].load(Relaxed)).append_text(":r");
        row.append_uint(at.offset(RANGE).read::<u32>().unwrap_or(99)).append_text(".");
        describe(row, at.offset(RANGE + 8), 0);
        row.append_text(":o");
        describe(row, at.offset(OBJECT), 0);
        row.append_text(":a");
        describe(row, at.offset(GROUP), 0);
        left -= 1;
        if left == 0 {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A script value.
    type Value = [u64; 2];
    /// A counted payload: two words of its own, a third, then the list's first and end.
    type Payload = [u64; 5];

    /// The payload of a list of `values`.
    fn payload(values: &[Value]) -> Payload {
        let first = values.as_ptr() as u64;
        [1, 0, 0, first, first + 16 * values.len() as u64]
    }

    /// The address of `value`.
    fn at<T>(value: &T) -> Address {
        Address::new(core::ptr::from_ref(value) as usize)
    }

    /// A condition with these attributes and this range, 0x60 bytes of it.
    fn condition(attributes: &Payload, range: [u64; 3]) -> [u64; 12] {
        let mut words = [0u64; 12];
        words[4] = u64::from(ATTRIBUTES);
        words[5] = at(attributes).value() as u64;
        words[8..11].copy_from_slice(&range);
        words
    }

    /// The lock box question: its class is found, and a missing or turned attribute leaves it to X4.
    #[test]
    fn the_attributes_name_a_class_and_an_owner() {
        let key = |word: u32| [u64::from(KEYWORD), u64::from(word)];
        let mut attributes = [key(KEY_CLASS), [u64::from(CLASS), 0x41], key(0x170), [2, 1]];
        let list = payload(&attributes);
        let words = condition(&list, [2, 1, 1]);
        let found = named(at(&words)).unwrap();
        assert_eq!((found.class, found.owner), (Some(at(&attributes[1])), None));
        attributes[0] = key(0x213);
        assert_eq!(named(at(&words)), Ok(Named { class: None, owner: None }));
        attributes[2] = key(KEY_NEGATE[1]);
        assert_eq!(named(at(&words)), Err(Why::Attributes));
        assert_eq!(named(at(&[0u64; 12])), Err(Why::Attributes));
    }

    /// Only "at least" a whole number from 1 up.
    #[test]
    fn only_at_least_one_can_be_answered() {
        let none = payload(&[]);
        let asks = |range| asks_for_one(at(&condition(&none, range)));
        assert_eq!([asks([2, 1, 1]), asks([2, 1, 3])], [true, true]);
        assert_eq!(
            [asks([2, 1, 0]), asks([2, 1, u64::MAX]), asks([3, 1, 1]), asks([2, 0x5b, 1])],
            [false; 4]
        );
    }

    /// The count is found behind silent checks only, and not where chance or a turned answer has a say.
    #[test]
    fn the_count_is_found_behind_silent_checks() {
        let mut check = [0u64; 12];
        check[0] = u64::from(VALUE_TABLE);
        let mut count = [0u64; 12];
        count[0] = u64::from(COUNT_TABLE);
        let find = |list: &[u64]| {
            let first = list.as_ptr() as u64;
            count_of(at(&[first, first + 8 * list.len() as u64]), |table| table as usize)
        };
        let address = |condition: &[u64; 12]| at(condition).value() as u64;
        assert_eq!(find(&[address(&check), address(&count)]), Some(at(&count)));
        assert_eq!(find(&[address(&check)]), None);
        let other = [7u64; 12];
        assert_eq!(find(&[address(&other), address(&count)]), None);
        let mut chance = check;
        chance[1] = 1;
        assert_eq!(find(&[address(&chance), address(&count)]), None);
        let mut turned = count;
        turned[3] = 1 << 32;
        assert_eq!(find(&[address(&check), address(&turned)]), None);
        let mut draws = check;
        (draws[4], draws[5]) = (u64::from(KEYWORD), u64::from(WORD_RANDOM));
        assert_eq!(find(&[address(&draws), address(&count)]), None);
    }

    /// A draw anywhere in an expression, or a type that is not read here, is not silent.
    #[test]
    fn a_draw_is_found_inside() {
        let plain = [[u64::from(KEYWORD), 0x147], [0x15, 3]];
        let draws = [[0x20, 7], [u64::from(KEYWORD), u64::from(WORD_RANDOM)], [0x15, 3]];
        let (plain, draws) = (payload(&plain), payload(&draws));
        let inside = [[u64::from(EXPRESSION), at(&draws).value() as u64]];
        let inside = payload(&inside);
        let expression = |list: &Payload| [u64::from(EXPRESSION), at(list).value() as u64];
        assert!(silent(at(&expression(&plain)), 0));
        assert!(!silent(at(&expression(&draws)), 0));
        assert!(!silent(at(&expression(&inside)), 0));
        assert!(!silent(at(&[0x54u64, 0]), 0));
    }
}

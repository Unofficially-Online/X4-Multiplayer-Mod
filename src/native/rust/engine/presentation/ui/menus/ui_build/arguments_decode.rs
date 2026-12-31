//! The arguments of one claimed call (C's decode part): the claim's spec letters walked in order, each taking its
//! argument out of the record; the check pass walks them (nothing lands), the run builds them, the stock structs
//! in the arena. A component that is gone, or an earlier answer that is missing, skips the record (the same on
//! every client); identities that differ stop the batch.
use x4::{Address, CText};

use super::c_api::{self, RecordReader};
use super::loadout_read::{
    ammo_read, crew_read, group2_read, macro2_read, software_read, transfer_read, transfer2_read,
    type_ids_read,
};
use super::record_read::{alloc, bytes, bytes_to, component, string, u8, u16, u32, u64};
use super::types::{ARRAY_MAX, Actor, List, Loadout2, Task6Info, Transfer, TransferInfo2, VirtualMacro};

/// The bytes of a 'P' argument (a position: three floats and three angles).
const POSITION_BYTES: u32 = 24;
/// The bytes of a 'C' argument (a coordinate: three floats).
const COORD_BYTES: u32 = 12;

/// What a decode leaves besides the arguments: the float's bits ('f') and why the record is skipped (1 a component
/// is gone, 2 an earlier answer it names is missing; 0 neither).
pub struct Marks {
    /// The float argument's bits, None without one.
    pub float_bits: Option<u32>,
    /// 1 gone, 2 an earlier answer missing, 0 untouched.
    pub gone: i32,
}

impl Marks {
    /// Nothing set.
    pub const NONE: Marks = Marks { float_bits: None, gone: 0 };
}

/// A list of the arena: its block and count as C's `{T *x; uint32_t nx;}`.
fn list(block: (Address, u32)) -> List {
    List { at: block.0, count: block.1, pad: 0 }
}

/// The arguments of `spec` out of `r` into `a` (record `record` of the batch): 1, 0 skip (`marks.gone`), -1 stop
/// (the reader's why, or identities that differ).
pub fn decode(spec: &[u8], r: &mut RecordReader, record: u32, a: &mut [u64], marks: &mut Marks) -> i32 {
    // W/w: the n slots a count was set in.
    let mut arrays_seen = 0u32;
    let mut i = 0usize;
    while i < spec.len() && r.why.is_null() {
        match spec[i] {
            b'h' => {
                a[i] = c_api::hidden_address().value() as u64;
                c_api::hidden_clear();
            }
            b'Q' => {
                // the plan is ui_construct's received plan (the run); the holomap stays this client's
                c_api::plan_read(r);
                a[i] = 0;
            }
            b'k' => a[i] = 0,
            b'n' => {} // set by the array in front of it
            b'I' | b'i' | b'B' | b't' => {
                let (answer, value) = component(r, record, &mut marks.gone);
                a[i] = value;
                if answer < 0 {
                    return -1;
                }
            }
            b'K' => {
                let byte = u8(r);
                let marked = byte & super::x4_needs::TASK_MARKED != 0;
                let list = byte & !super::x4_needs::TASK_MARKED;
                let index = u32(r);
                let mark = if marked { u32(r) } else { 0 };
                if r.why.is_null() && (list >= super::x4_needs::TASK_LISTS || (marked && mark == 0)) {
                    r.why = CText::of(c"task");
                }
                if r.why.is_null() && r.run != 0 {
                    // a marked record: only a task with its mark, never the place's other task (gone instead)
                    let mark_of = |id: u64| c_api::task_mark(id, core::ptr::null());
                    a[i] = if a[0] == 0 {
                        0
                    } else if marked {
                        super::tasks_find::pick(c_api::component_of(a[0]), list, index, mark, mark_of)
                    } else {
                        super::tasks_find::at(c_api::component_of(a[0]), list, index)
                    };
                    if a[i] == 0 && marks.gone == 0 {
                        marks.gone = 1;
                    }
                }
            }
            b'U' | b'u' => a[i] = u64(r),
            b'b' => a[i] = u64::from(u8(r)),
            b's' => a[i] = string(r, false).value() as u64,
            b'z' => a[i] = string(r, true).value() as u64,
            b'f' => {
                let bits = u32(r);
                marks.float_bits = Some(bits);
                a[i] = u64::from(bits);
            }
            b'F' => a[i] = u64::from(u32(r)),
            b'P' => a[i] = block_read(r, POSITION_BYTES).value() as u64,
            b'C' => a[i] = block_read(r, COORD_BYTES).value() as u64,
            b'L' => a[i] = loadout_read(r).value() as u64,
            b'T' => {
                let block = alloc(r, size_of::<TransferInfo2>());
                let removed = list(transfer2_read(r));
                let added = list(transfer2_read(r));
                let transferred = list(transfer2_read(r));
                if r.run != 0 && !block.is_null() {
                    block.store_plain(TransferInfo2 { lists: [removed, added, transferred] });
                }
                a[i] = block.value() as u64;
            }
            b'X' => {
                let present = u8(r);
                if !r.why.is_null() || present == 0 {
                    // C's own test: present is 0 here (a failed read answers 0), so "tag" is never set
                    if present > 1 {
                        r.why = CText::of(c"tag");
                    }
                    a[i] = 0;
                } else {
                    let block = alloc(r, size_of::<Task6Info>());
                    let blacklists = list(type_ids_read(r));
                    let fight_rules = list(type_ids_read(r));
                    let paint = string(r, true);
                    if r.run != 0 && !block.is_null() {
                        block.store_plain(Task6Info { lists: [blacklists, fight_rules], paint });
                    }
                    a[i] = block.value() as u64;
                }
            }
            b'G' => {
                let block = alloc(r, size_of::<Actor>());
                let (answer, entity) = component(r, record, &mut marks.gone);
                if answer < 0 {
                    return -1;
                }
                let (answer, person_controllable) = component(r, record, &mut marks.gone);
                if answer < 0 {
                    return -1;
                }
                let seed = u64(r);
                if r.run != 0 && !block.is_null() {
                    block.store_plain(Actor { entity, person_controllable, seed });
                }
                a[i] = block.value() as u64;
            }
            b'N' => {
                let n = u16(r);
                let seeds = if n != 0 { alloc(r, size_of::<u64>() * n as usize) } else { Address::NULL };
                if n > ARRAY_MAX && r.why.is_null() {
                    r.why = CText::of(c"array");
                }
                let mut e = 0;
                while e < n && r.why.is_null() {
                    let seed = u64(r);
                    if r.run != 0 && !seeds.is_null() {
                        seeds.offset(e as usize * size_of::<u64>()).store_plain(seed);
                    }
                    e += 1;
                }
                a[i] = if r.run != 0 { seeds.value() as u64 } else { 0 };
                count_next(spec, i, n, r, a);
            }
            b'R' => {
                let n = u16(r);
                let block = if n != 0 { alloc(r, size_of::<Transfer>() * n as usize) } else { Address::NULL };
                if n > ARRAY_MAX && r.why.is_null() {
                    r.why = CText::of(c"array");
                }
                let mut e = 0;
                while e < n && r.why.is_null() {
                    let entry = transfer_read(r);
                    if r.run != 0 && !block.is_null() {
                        block.offset(e as usize * size_of::<Transfer>()).store_plain(entry);
                    }
                    e += 1;
                }
                a[i] = if r.run != 0 { block.value() as u64 } else { 0 };
                count_next(spec, i, n, r, a);
            }
            b'W' | b'w' => {
                // the spec's next n takes the count; every array before it must have the same
                let count_at = spec[i..].iter().position(|&letter| letter == b'n').map(|k| i + k);
                let n = u16(r);
                let block = if n != 0 { alloc(r, size_of::<u32>() * n as usize) } else { Address::NULL };
                if count_at.is_none() && r.why.is_null() {
                    r.why = CText::of(c"spec");
                }
                if n > ARRAY_MAX && r.why.is_null() {
                    r.why = CText::of(c"array");
                }
                let mut e = 0;
                while e < n && r.why.is_null() {
                    let value = u32(r);
                    if r.run != 0 && !block.is_null() {
                        block.offset(e as usize * size_of::<u32>()).store_plain(value);
                    }
                    e += 1;
                }
                if r.why.is_null()
                    && let Some(k) = count_at
                {
                    if arrays_seen & (1u32 << k) != 0 {
                        if a[k] != u64::from(n) {
                            r.why = CText::of(c"array");
                        }
                    } else {
                        a[k] = u64::from(n);
                        arrays_seen |= 1u32 << k;
                    }
                }
                a[i] = if r.run != 0 { block.value() as u64 } else { 0 };
            }
            _ => r.why = CText::of(c"spec"),
        }
        i += 1;
    }
    if r.why.is_null() { 1 } else { -1 }
}

/// An 'N' or 'R' array's count into the spec's next letter, which must be 'n' ("spec" otherwise).
fn count_next(spec: &[u8], i: usize, n: u32, r: &mut RecordReader, a: &mut [u64]) {
    if spec.get(i + 1) == Some(&b'n') {
        a[i + 1] = u64::from(n);
    } else if r.why.is_null() {
        r.why = CText::of(c"spec");
    }
}

/// `n` raw bytes into a zeroed arena block (a 'P' or 'C' struct): the block (the arena's start at the check pass).
fn block_read(r: &mut RecordReader, n: u32) -> Address {
    let block = alloc(r, n as usize);
    if r.run != 0 {
        bytes_to(r, block, n);
    } else {
        bytes(r, None, n);
    }
    block
}

/// The stock UI's loadout ('L') into an arena block: the block (the arena's start at the check pass).
fn loadout_read(r: &mut RecordReader) -> Address {
    let block = alloc(r, size_of::<Loadout2>());
    let weapons = list(macro2_read(r));
    let turrets = list(macro2_read(r));
    let shields = list(macro2_read(r));
    let engines = list(macro2_read(r));
    let turret_groups = list(group2_read(r));
    let shield_groups = list(group2_read(r));
    let ammo = list(ammo_read(r));
    let units = list(ammo_read(r));
    let software = list(software_read(r));
    let thruster_macro = string(r, true);
    let thruster_optional = u8(r) as u8;
    let (crew, crew_count) = crew_read(r);
    let has_crew_experience = u8(r) as u8;
    if r.run != 0 && !block.is_null() {
        block.store_plain(Loadout2 {
            equipment: [weapons, turrets, shields, engines],
            groups: [turret_groups, shield_groups],
            stock: [ammo, units],
            software,
            thruster: VirtualMacro { macro_name: thruster_macro, optional: thruster_optional, pad: [0; 7] },
            crew_count,
            pad: 0,
            crew,
            has_crew_experience,
            pad_end: [0; 7],
        });
    }
    block
}

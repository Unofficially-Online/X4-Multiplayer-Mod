//! One object's census row: what reads as absent, then topology, health, motion and the common tail of every
//! domain (C: world_dead_zone, world_hash_record).
use x4::data::{component, positional, zone};
use x4::{Address, image};

use crate::perf::sector_owner::{self, Counts};

use super::buffers_write::{add, read};
use super::c_api::{created_enabled, reader, shield_state_at};
use super::classes_read::{flags as class_flags, image_start};
use super::motion_read::{motion, reference};
use super::state::{STATE, stage};
use super::statics_write::{row_write, space};
use super::types::{
    CLASS_DESTRUCTIBLE, CLASS_OBJECT, CLASS_POSITIONAL, CLASS_UNKNOWN, DOMAINS, Data, FLAG_CLASS_UNKNOWN,
    FLAG_HEALTH, FLAG_MOTION, FLAG_MOTION_UNKNOWN, FLAG_PRESENT, FLAG_REFERENCE_UNKNOWN, Item,
};

/// A temp zone without a parent: X4 has detached it and deletes it later, so it counts as gone. In a game (created
/// identities on) a zone of the save too; without them only a zone made at runtime (created key, bit 63), because
/// a saved zone without a parent is the census fixtures' top level (C: world_dead_zone).
pub fn dead_zone(kind: u32, parent_is_null: bool, saved: u64) -> bool {
    kind == zone::global::VTABLE.rva && parent_is_null && ((saved >> 63) != 0 || created_enabled())
}

// Such an object is a story call's speaker, made for the call and never placed: X4 poses it for the
// call's picture, which only its owner draws, so its controller is per client; nothing simulated reads it.
/// A runtime-made object (created key, bit 63) without a parent is in no space: its motion is not hashed
/// (its presence, class and parent still are; C: world_unplaced).
pub fn unplaced(parent_is_null: bool, saved: u64) -> bool {
    parent_is_null && (saved >> 63) != 0
}

/// Whether `vtable` lies inside the image.
fn in_image(vtable: usize) -> bool {
    vtable >= image_start() && vtable < image::address(x4::data::image::rva::END).value()
}

/// Parse a sixteen-digit word from the shield text in the health hash input.
fn raw_hex(bytes: &[u8]) -> Option<u64> {
    let mut value = 0;
    for &byte in bytes {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            _ => return None,
        };
        value = (value << 4) | u64::from(digit);
    }
    Some(value)
}

/// Retain the exact health inputs for display without reading the object again.
fn raw_health(item: &mut Item, health: &Data) {
    if health.length < 8 {
        return;
    }
    item.raw_hull = u64::from_le_bytes(health.data[..8].try_into().expect("hull"));
    item.raw = 1;
    if health.length >= 40
        && let Some(value) = raw_hex(&health.data[8..24])
    {
        item.raw_shield = value;
        if let Some(changed) = raw_hex(&health.data[24..40]) {
            item.raw_shield_changed = changed;
            item.raw = 3;
        }
    }
}

/// A shorter capture must never publish shield words from an earlier one.
#[test]
fn health_words_use_only_the_bytes_of_this_capture() {
    let mut item = Item::row(1, 1);
    let mut input = Data::EMPTY;
    input.data[..8].copy_from_slice(&123u64.to_le_bytes());
    input.data[8..40].copy_from_slice(b"0123456789abcdef0908070605040302");
    raw_health(&mut item, &input);
    assert_eq!(item.raw, 0);
    input.length = 8;
    raw_health(&mut item, &input);
    assert_eq!((item.raw, item.raw_hull), (1, 123));
    input.length = 40;
    raw_health(&mut item, &input);
    assert_eq!(item.raw, 3);
    assert_eq!(item.raw_shield, 0x0123_4567_89ab_cdef);
    assert_eq!(item.raw_shield_changed, 0x0908_0706_0504_0302);
    input.data[39] = b'G';
    raw_health(&mut item, &input);
    assert_eq!(item.raw, 1);
}

/// Only a runtime-made object without a parent skips its motion: a placed one, or a saved one without a
/// parent (the census fixtures' top level), keeps it.
#[test]
fn only_runtime_made_objects_without_a_parent_skip_motion() {
    const CREATED: u64 = 0x8000_8219_624d_4e47;
    const SAVED: u64 = 0x0000_0000_0012_109e;
    assert!(unplaced(true, CREATED));
    assert!(!unplaced(false, CREATED));
    assert!(!unplaced(true, SAVED));
    assert!(!unplaced(false, SAVED));
}

/// Append absence, class and reference fields (16 bytes) to every domain buffer.
fn append_tail(item: &Item, data: &mut [Data; DOMAINS]) -> bool {
    let mut tail = [0u8; 16];
    tail[0..4].copy_from_slice(&item.r#type.to_le_bytes());
    tail[4..8].copy_from_slice(&item.flags.to_le_bytes());
    tail[8..16].copy_from_slice(&item.parent.to_le_bytes());
    for domain in data.iter_mut() {
        if !add(domain, &tail) {
            return false;
        }
    }
    true
}

/// Fill `item`'s row and the four domains' inputs from `object` (NULL: absent); false fails the capture
/// (C: world_hash_record).
pub fn record(item: &mut Item, data: &mut [Data; DOMAINS], object: Address) -> bool {
    let reader = reader();
    stage(c"topology");
    item.r#type = 0;
    item.flags = 0;
    item.ctl = 0;
    item.parent = 0;
    item.nav_raw_length = 0;
    item.raw = 0;
    item.raw_hull = 0;
    item.raw_shield = 0;
    item.raw_shield_changed = 0;
    if !object.is_null() {
        // Read vtable (+0) and runtime ID (+8) in a single 16-byte guarded copy.
        let Some(head) = reader.read::<[u64; 2]>(object) else {
            return false;
        };
        let vtable = head[0] as usize;
        if !in_image(vtable) {
            return false;
        }
        // What lies in a sector that has an owner reads as absent on every PC: the others hold it as it was at the
        // last carry.
        let kind = image::rva900_of(Address::new(vtable)) as u32;
        let counts = sector_owner::counts(object.value(), kind);
        if counts == Counts::Not {
            return append_tail(item, data);
        }
        let mut prefetched_parent = None;
        if kind == zone::global::VTABLE.rva
            && let Some(up) = reader.read::<usize>(object.offset(component::PARENT.offset))
        {
            if dead_zone(kind, up == 0, item.saved) {
                STATE.census.dead_zones.set(STATE.census.dead_zones.get() + 1);
                return append_tail(item, data);
            }
            prefetched_parent = Some(up);
        }
        let has_level = counts == Counts::Whole;
        if !present(item, data, object, vtable, head[1], kind, prefetched_parent, has_level) {
            return false;
        }
    }
    // Absence, class and reference coverage are part of every domain.
    append_tail(item, data)
}

/// A present object's topology, health and motion, its identity checked before and after; `has_level`: and how near it is
/// looked at.
#[expect(clippy::too_many_arguments, reason = "what `record` has read of it")]
fn present(
    item: &mut Item,
    data: &mut [Data; DOMAINS],
    object: Address,
    vtable: usize,
    runtime: u64,
    kind: u32,
    prefetched_parent: Option<usize>,
    has_level: bool,
) -> bool {
    let reader = reader();
    if runtime != item.runtime {
        return false;
    }
    const { assert!(component::CREATION_MODE + 8 == component::PARENT.offset) };
    let (mode, parent) = match prefetched_parent {
        Some(up) => {
            let Some(mode) = reader.read::<u32>(object.offset(component::CREATION_MODE)) else {
                return false;
            };
            (mode, up)
        }
        None => {
            // Read creation_mode (+0x68) and parent pointer (+0x70) in a single 16-byte guarded copy.
            let Some(pair) = reader.read::<[u64; 2]>(object.offset(component::CREATION_MODE)) else {
                return false;
            };
            (pair[0] as u32, pair[1] as usize)
        }
    };
    item.r#type = kind;
    item.flags = FLAG_PRESENT;
    let classes = class_flags(vtable);
    if classes & CLASS_UNKNOWN != 0 {
        item.flags |= FLAG_CLASS_UNKNOWN;
        STATE.census.class_unknown.set(STATE.census.class_unknown.get() + 1);
    }
    if parent != 0 {
        let Some(parent_id) = reader.read::<u64>(Address::new(parent).offset(component::RUNTIME_ID.offset))
        else {
            return false;
        };
        let mut flags = item.flags;
        item.parent = reference(parent_id, &mut flags);
        item.flags = flags;
    }
    let [topology, health, motion_data, timing] = data;
    if !add(topology, &mode.to_le_bytes())
        || !read(topology, reader, object.offset(component::LIFECYCLE), 1)
        || has_level && !read(timing, reader, object.offset(component::ATTENTION.offset), 4)
    {
        return false;
    }
    if classes & CLASS_DESTRUCTIBLE != 0 {
        stage(c"health");
        item.flags |= FLAG_HEALTH;
        let mut shield = [0u8; 192];
        if !read(health, reader, object.offset(component::proposed::HULL), 8)
            || !shield_state_at(object, &mut shield)
        {
            return false;
        }
        let length = shield.iter().position(|&b| b == 0).unwrap_or(shield.len());
        if !add(health, &shield[..length]) {
            return false;
        }
        raw_health(item, health);
    }
    if classes & CLASS_POSITIONAL != 0 && !unplaced(parent == 0, item.saved) {
        item.flags |= FLAG_MOTION;
        let Some(controller) = reader.read::<usize>(object.offset(positional::MOVEMENT_CONTROLLER)) else {
            return false;
        };
        let mut flags = item.flags;
        let ok = motion(object, Address::new(controller), motion_data, timing, &mut flags, Some(&mut *item));
        item.flags = flags;
        if !ok {
            return false;
        }
    }
    stage(c"identity_recheck");
    if reader.read::<u64>(object.offset(component::RUNTIME_ID.offset)) != Some(item.runtime) {
        return false;
    }
    STATE.census.alive.set(STATE.census.alive.get() + 1);
    if item.flags & FLAG_MOTION_UNKNOWN != 0 {
        STATE.census.motion_unknown.set(STATE.census.motion_unknown.get() + 1);
    }
    // CLASS_OBJECT: class 73, the controllables.
    if STATE.statics.now.get() != 0
        && (item.flags & FLAG_MOTION_UNKNOWN != 0 || classes & CLASS_OBJECT != 0 || space(item.r#type))
    {
        row_write(item, object);
    }
    if item.flags & FLAG_REFERENCE_UNKNOWN != 0 {
        STATE.census.parent_unknown.set(STATE.census.parent_unknown.get() + 1);
    }
    true
}

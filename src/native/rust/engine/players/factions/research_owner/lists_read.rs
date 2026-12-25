//! A slot's research or blueprint list (the probe's frame, no scope open): its count, an FNV-1a hash of its ware
//! IDs and the IDs comma-separated. Reads only.
use x4::Address;
use x4::c::Opaque;
use x4::data::player;
use x4::v3_probe::{self, Count, RESEARCH};

use super::c_api;
use super::lists_kept;
use super::state::STATE;
use super::types::{ENTRIES_MAX, HASH_BASIS, HASH_PRIME, HASH_SEPARATOR};

/// Slot k's list at `list` with entries of `entry` bytes: false when unreadable; `names` (empty: none) gets the IDs
/// (rsch_read_at). `count` and `hash` are written on every path, as C's out-parameters.
fn read_at(k: u32, list: usize, entry: usize, count: &mut u32, hash: &mut u64, names: &mut [u8]) -> bool {
    let player_at = c_api::player(k);
    if let Some(first) = names.first_mut() {
        *first = 0;
    }
    *count = 0;
    *hash = HASH_BASIS;
    if player_at.is_null() || STATE.open.get() != 0 {
        return false;
    }
    let Some([begin, end, _]) = player_at.offset(list).read::<[usize; 3]>() else {
        return false;
    };
    if begin == 0 && end == 0 {
        return true;
    }
    if end < begin || (end - begin) % entry != 0 || (end - begin) / entry > ENTRIES_MAX {
        return false;
    }
    let blueprints = list == player::BLUEPRINTS;
    let kept = if names.is_empty() && (v3_probe::on(RESEARCH) || v3_probe::compares(RESEARCH)) {
        lists_kept::answer(k, blueprints, begin, end, entry)
    } else {
        None
    };
    if let (Some((n, h)), true) = (kept, v3_probe::on(RESEARCH)) {
        v3_probe::count(RESEARCH, Count::Done, 1);
        (*count, *hash) = (n, h);
        return true;
    }
    let mut used = 0usize;
    let mut at = begin;
    while at < end {
        let Some(ware) = Address::new(at).read::<usize>() else {
            return false;
        };
        let (id, length) = c_api::ware_id(Opaque::of_value(ware));
        let id = &id[..length];
        for &c in id {
            *hash = (*hash ^ u64::from(c)).wrapping_mul(HASH_PRIME);
        }
        *hash = (*hash ^ HASH_SEPARATOR).wrapping_mul(HASH_PRIME);
        if !names.is_empty() && used + id.len() + 2 < names.len() {
            used += append_name(&mut names[used..], used != 0, id);
        }
        *count += 1;
        at += entry;
    }
    if let Some(answer) = kept {
        v3_probe::compared(RESEARCH, answer == (*count, *hash));
    } else if names.is_empty() && (v3_probe::on(RESEARCH) || v3_probe::compares(RESEARCH)) {
        lists_kept::keep(k, blueprints, begin, end, entry, *hash);
    }
    true
}

/// C's `snprintf(names + used, room, "%s%s", used ? "," : "", id)` where it is known to fit: the bytes and the NUL;
/// the count written.
fn append_name(room: &mut [u8], comma: bool, id: &[u8]) -> usize {
    let mut n = 0;
    if comma {
        room[0] = b',';
        n = 1;
    }
    room[n..n + id.len()].copy_from_slice(id);
    n += id.len();
    room[n] = 0;
    n
}

/// Slot k's research list (rsch_read).
pub fn read(k: u32, count: &mut u32, hash: &mut u64, names: &mut [u8]) -> bool {
    read_at(k, player::RESEARCH, player::proposed::RESEARCH_ENTRY_SIZE as usize, count, hash, names)
}

/// Slot k's blueprint list (rsch_read_blueprints).
pub fn read_blueprints(k: u32, count: &mut u32, hash: &mut u64, names: &mut [u8]) -> bool {
    read_at(k, player::BLUEPRINTS, player::proposed::BLUEPRINT_ENTRY_SIZE as usize, count, hash, names)
}

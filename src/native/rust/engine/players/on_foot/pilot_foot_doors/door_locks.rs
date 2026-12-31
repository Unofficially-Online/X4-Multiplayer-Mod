//! A walking guest inherits the canonical player's lock on the same component and connection only.
//! The game still refreshes every player's own trigger memory before the comparison.
use x4::guard::{Filter, catch};
use x4::{Address, Cell};

use super::types::LAST_SLOT;
use super::{c_api, x4_needs as fields};

/// Sentinel of the player's trigger memory.
pub const MEMORY: usize = x4::data::player::INTERACTABLES;
/// Maximum number of room nodes in a single scan.
pub const NODES: usize = 4096;
/// Maximum number of records across all nodes.
pub const RECORDS: usize = 65536;
/// Maximum number of canonical records kept for matching.
pub const CAPACITY: usize = 4096;

/// A lock is specific to the connection on this instance of the component.
#[derive(Clone, Copy)]
struct Entry {
    /// Component owning the connection.
    component: Address,
    /// Connection record in the component template.
    connection: Address,
    /// State after the canonical refresh.
    locked: u8,
}

/// Shared storage is used only under the same exclusive lock as the C implementation.
static TABLE: [Cell<Entry>; CAPACITY] =
    [const { Cell::new(Entry { component: Address::NULL, connection: Address::NULL, locked: 0 }) }; CAPACITY];

/// Match the first record, including when the same component and connection appear more than once.
fn replacement(entries: &[Cell<Entry>], component: Address, link: Address, mine: u8) -> Option<u8> {
    if link.is_null() {
        return None;
    }
    entries
        .iter()
        .map(Cell::get)
        .find(|entry| entry.component == component && entry.connection == link)
        .map(|entry| entry.locked)
        .filter(|&value| value != mine)
}

/// Walk the game's linked rooms and nested vectors under the caller's access violation guard: `visit` is given each component and
/// each record of it. None: there are more than anybody expects.
pub(crate) fn walk(player: Address, mut visit: impl FnMut(Address, Address)) -> Option<usize> {
    let head = player.offset(MEMORY).load_plain::<Address>();
    if head.is_null() {
        return Some(0);
    }
    let mut nodes = 0;
    let mut records = 0;
    let mut node = head.load_plain::<Address>();
    while !node.is_null() && node != head {
        nodes += 1;
        if nodes > NODES {
            return None;
        }
        let (key, vector) = fields::room_entries(node);
        if !key.is_null() && !vector.is_null() {
            let end = fields::entries_end(vector);
            let mut entry = vector.load_plain::<Address>();
            while !entry.is_null() && entry < end {
                let component = entry.load_plain::<Address>();
                let last = fields::records_end(entry);
                if !component.is_null() {
                    let mut record = fields::first_record(entry);
                    while !record.is_null() && record < last {
                        records += 1;
                        if records > RECORDS {
                            return None;
                        }
                        visit(component, record);
                        record = fields::next_record(record);
                    }
                }
                entry = fields::next_entry(entry);
            }
        }
        node = node.load_plain();
    }
    Some(records)
}

/// A truncated canonical walk never changes a guest. Preserve unrelated fields and partial changes on a fault.
fn mirror(player: Address, truth: Address) -> i64 {
    let mut changed = 0;
    c_api::lock_table();
    let result = catch(Filter::AccessViolation, || {
        let mut count = 0;
        let total = walk(truth, |component, record| {
            if count < CAPACITY {
                TABLE[count].set(Entry {
                    component,
                    connection: record.load_plain(),
                    locked: fields::lock_byte(record).load_plain(),
                });
                count += 1;
            }
        });
        if total.is_some_and(|n| n > 0) {
            let _ = walk(player, |component, record| {
                let link = record.load_plain::<Address>();
                let at = fields::lock_byte(record);
                if let Some(value) = replacement(&TABLE[..count], component, link, at.load_plain()) {
                    at.store_plain(value);
                    changed += 1;
                }
            });
        }
    });
    c_api::release_table();
    if result.is_err() {
        c_api::count_lock_fault();
    }
    changed
}

/// Called by Player's update immediately before the trigger pass.
pub fn refresh(player: Address) {
    c_api::refresh_locks(player);
    let truth = c_api::canonical();
    if truth.is_null() || player.is_null() {
        return;
    }
    if player == truth {
        // X4LS_DOOR_TRACE: the first player's own records while it walks
        if c_api::entry_on() != 0 && c_api::first_walking() != 0 {
            c_api::entry_sample(1, player);
        }
        return;
    }
    if let Some(k) = (2..=LAST_SLOT).find(|&k| c_api::slot_player(k) == player) {
        c_api::count_lock_update();
        let changed = mirror(player, truth);
        if changed != 0 {
            c_api::count_changes(changed);
        }
        let _ = c_api::memory_rest(player);
        if c_api::entry_on() != 0 && c_api::walker_of(k) == player {
            c_api::entry_sample(k, player);
        }
    }
}

/// X4LS_DOOR_TRACE: each of player k's own trigger records in `room` noted by C's pfentry_record (C's
/// pfentry_walk): the records walked, -1 for a cut or faulted walk.
pub fn entry_walk(k: u32, player: Address, room: Address, now: f64) -> i32 {
    let walked = catch(Filter::AccessViolation, || {
        walk(player, |component, record| c_api::entry_record(k, player, room, now, component, record))
    });
    match walked {
        Ok(Some(n)) => i32::try_from(n).unwrap_or(i32::MAX),
        _ => -1,
    }
}

#[cfg(test)]
/// A different room or a missing connection cannot change a guest's lock.
mod tests {
    use super::*;

    /// Both keys are required. A duplicate cannot override the first match.
    #[test]
    fn match_the_first_record_and_change_only_the_lock() {
        let component = Address::new(1);
        let connection = Address::new(2);
        let entries = [0, 1].map(|locked| Cell::new(Entry { component, connection, locked }));
        assert_eq!(replacement(&entries, component, connection, 1), Some(0));
        assert_eq!(replacement(&entries, component, connection, 0), None);
        assert_eq!(replacement(&entries, connection, connection, 1), None);
        assert_eq!(replacement(&entries, component, Address::NULL, 1), None);
        assert_eq!(replacement(&entries[1..], component, connection, 0), Some(1));
    }
}

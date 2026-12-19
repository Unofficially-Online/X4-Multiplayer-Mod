//! Capture a construction task by list and index. Resolve it with the local container at replay.
use x4::Address;
use x4::c::Reader;

use super::x4_needs::{TASK_LISTS, TASK_MAX, TASK_STRIDE, TASKS};

/// Reject reversed, partial and unreasonably large vectors.
fn count(begin: u64, end: u64) -> Option<u32> {
    let bytes = end.checked_sub(begin)?;
    (bytes.is_multiple_of(8) && bytes / 8 <= u64::from(TASK_MAX)).then_some((bytes / 8) as u32)
}

/// The vector on this container. A missing task block denotes two empty lists.
fn vector(container: Address, list: u32) -> Option<(Address, u32)> {
    if container.is_null() || list >= TASK_LISTS {
        return None;
    }
    let tasks = Reader::GATE.read::<u64>(container.offset(TASKS))?;
    if tasks == 0 {
        return Some((Address::new(0), 0));
    }
    let base = Address::new(tasks as usize).offset(list as usize * TASK_STRIDE);
    let [begin, end] = Reader::GATE.read::<[u64; 2]>(base)?;
    Some((Address::new(begin as usize), count(begin, end)?))
}

/// Look for the local ID in the queued list first, then the running list.
pub fn find(container: Address, id: u64) -> Option<(u32, u32)> {
    if id == 0 {
        return None;
    }
    for list in 0..TASK_LISTS {
        let (begin, len) = vector(container, list)?;
        for index in 0..len {
            if Reader::GATE.read::<u64>(begin.offset(index as usize * 8)) == Some(id) {
                return Some((list, index));
            }
        }
    }
    None
}

/// Zero means the task is gone and the batch skips this record.
pub fn at(container: Address, list: u32, index: u32) -> u64 {
    let Some((begin, len)) = vector(container, list) else { return 0 };
    if index >= len {
        return 0;
    }
    Reader::GATE.read::<u64>(begin.offset(index as usize * 8)).unwrap_or(0)
}

/// The nearest task with the mark in a list (`len` IDs, `id_at`), the lower place on a tie; `index` None: the
/// list a queued task moved to when it started (its first). Zero: no task with the mark.
fn nearest(
    len: u32,
    id_at: impl Fn(u32) -> u64,
    index: Option<u32>,
    mark: u32,
    mark_of: impl Fn(u64) -> u32,
) -> u64 {
    let mut best: Option<(u32, u64)> = None;
    for i in 0..len {
        let d = match index {
            Some(at) => i.abs_diff(at),
            None => i,
        };
        if best.is_none_or(|(b, _)| d < b) {
            let id = id_at(i);
            if id != 0 && mark_of(id) == mark {
                best = Some((d, id));
            }
        }
    }
    best.map_or(0, |(_, id)| id)
}

/// The task a marked record names (C's uibuild_task_pick), from what every PC in sync has alike; zero: gone.
pub fn pick(container: Address, list: u32, index: u32, mark: u32, mark_of: impl Fn(u64) -> u32) -> u64 {
    if mark == 0 {
        return 0;
    }
    for l in list..TASK_LISTS {
        let Some((begin, len)) = vector(container, l) else { return 0 };
        let id_at = |i: u32| Reader::GATE.read::<u64>(begin.offset(i as usize * 8)).unwrap_or(0);
        let id = nearest(len, id_at, (l == list).then_some(index), mark, &mark_of);
        if id != 0 {
            return id;
        }
    }
    0
}

/// Task vector boundary cases, independent of the game process.
#[cfg(test)]
mod tests {
    use super::*;

    /// Counts measure IDs. Reject partial or reversed spans before indexing.
    #[test]
    fn vector_bounds() {
        assert_eq!(count(24, 16), None);
        assert_eq!(count(8, 8), Some(0));
        assert_eq!(count(8, 32), Some(3));
        assert_eq!(count(8, 33), None);
        assert_eq!(count(0, u64::from(TASK_MAX) * 8), Some(TASK_MAX));
        assert_eq!(count(0, u64::from(TASK_MAX + 1) * 8), None);
    }

    /// "Cancel all" on two orders of one company: after the first is gone the second's place holds another
    /// company's order; the record takes its own company's nearest order, never the other one.
    #[test]
    fn marked_pick() {
        let mark_of = |id: u64| if id >= 0x500 { 7 } else { 9 };
        let near = |ids: &[u64], index: Option<u32>, mark: u32| {
            nearest(ids.len() as u32, |i| ids[i as usize], index, mark, mark_of)
        };
        assert_eq!(near(&[0x501, 0x502, 0x30], Some(1), 7), 0x502);
        assert_eq!(near(&[0x502, 0x30], Some(1), 7), 0x502);
        assert_eq!(near(&[0x30, 0x31], Some(1), 7), 0);
        assert_eq!(near(&[0x501, 0x30, 0x502], Some(1), 7), 0x501);
        assert_eq!(near(&[0x30, 0x502], None, 7), 0x502);
        assert_eq!(nearest(2, |i| [0, 0x30][i as usize], Some(0), 7, |_| 7), 0x30);
    }
}

//! Bidirectional segment search with the same two direct-mapped memos shared by C callers.
use super::c_api;
use super::types::{Segment, lower_bound};

/// A reverse lookup has no equivalent in the original build.
pub const NO_RVA: usize = 0xffff_fff0;
/// Slots in each direction's memo.
pub const MEMO_WORDS: usize = 8192;
/// The PE header range is common to all builds.
const FIRST_SECTION: usize = 4096;
/// The original image's size (x4_builds[0].image_size).
const ORIGINAL_SIZE: usize = ::x4::image::IMAGE_SPAN as usize;

/// Select the table, memo, counter and missing-address result as one direction.
#[derive(Clone, Copy)]
pub enum Direction {
    /// From the original image to the running one.
    Forward,
    /// From the running image to the original one.
    Back,
}

/// First segment whose end is above this RVA, if the RVA is inside it.
fn segment(rows: &[Segment], rva: usize) -> Option<&Segment> {
    let i = lower_bound(rows, |row| row.end as usize <= rva);
    rows.get(i).filter(|row| row.start as usize <= rva && rva < row.end as usize)
}

/// Build and original query packed into the high half of an occupied word.
pub fn key(rva: usize) -> u32 {
    (c_api::current() << 28) | rva as u32
}

/// The high 13 bits of the wrapping product select a memo slot.
fn slot(key: u32) -> u32 {
    key.wrapping_mul(0x9e37_79b1) >> 19
}

/// Find a translation and publish only a complete key and result in one volatile store.
fn miss(direction: Direction, rva: usize) -> usize {
    let rows = c_api::segments(direction);
    let Some(found) = segment(rows, rva) else {
        c_api::note_gap(direction, rva as u32);
        return match direction {
            Direction::Forward => rva,
            Direction::Back => NO_RVA,
        };
    };
    let mapped = rva.wrapping_add_signed(found.delta as isize);
    let key = key(rva);
    if let Ok(low) = u32::try_from(mapped) {
        c_api::store(direction, slot(key), (u64::from(key) << 32) | u64::from(low));
    }
    mapped
}

/// Behind the image an RVA keeps its distance from the image's end (GOG's image ends 0xd000 sooner); an address below
/// the image, which wraps, keeps its value.
fn behind(rva: usize, end: usize, other_end: usize) -> usize {
    if rva > u32::MAX as usize { rva } else { rva - end + other_end }
}

/// Identity on the original build and in the headers. Never memoize a gap.
pub fn map(direction: Direction, rva: usize) -> usize {
    if c_api::current() == 0 || rva < FIRST_SECTION {
        return rva;
    }
    let (end, other_end) = match direction {
        Direction::Forward => (ORIGINAL_SIZE, c_api::image_size()),
        Direction::Back => (c_api::image_size(), ORIGINAL_SIZE),
    };
    if rva >= end {
        return behind(rva, end, other_end);
    }
    let key = key(rva);
    let word = c_api::load(direction, slot(key));
    if (word >> 32) as u32 == key { word as u32 as usize } else { miss(direction, rva) }
}

/// Read the running displacement first, then translate the instruction end and its target.
pub fn relative_target(end: usize, field: usize) -> usize {
    let displacement = c_api::image().offset(map(Direction::Forward, field)).load_plain::<i32>();
    let end = map(Direction::Forward, end);
    map(Direction::Back, end.wrapping_add_signed(displacement as isize))
}

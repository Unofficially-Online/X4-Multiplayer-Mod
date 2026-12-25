//! The saver's capture inside the world walk: an object's BODY records into the package tables (C's
//! join_capture_body).
use core::ffi::c_int;

use x4::Address;

use super::bodies_read::read_body;
use super::c_api::{Tables, note_memory};
use super::types::{BODIES_PER_OBJECT, BodyRecord};

/// The records of `object` (bodies 0 to 2 that read) pushed onto the tables' BODY list: 1, or the join's note
/// "memory" (0) when the list cannot grow.
pub fn write_records(tables: Tables, object: Address, portable: u64, capacity: &mut u32) -> c_int {
    for which in 0..BODIES_PER_OBJECT {
        let mut record = BodyRecord::ZERO;
        if !read_body(object, which, portable, &mut record) {
            continue;
        }
        if !tables.push_body(capacity, &record) {
            return note_memory();
        }
    }
    1
}

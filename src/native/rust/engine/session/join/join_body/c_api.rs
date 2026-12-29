//! What the C unit sees of join body while C code still reads it (tools/dev/rust_shell.py), and what join body
//! takes from the join: its reader, the package tables (join_tables, C's), its notes and world rows, the objects.
use x4::Address;
use x4::c::*;
use x4::data::destructible;

use super::state::STATE;
use super::types::{BodyRecord, MOTION_BYTES, SENSOR};
use super::{bodies_apply, bodies_find, bodies_read, records_verify, records_write};

/// The join's package tables (C's `join_tables *`, the join's own struct): only their BODY list is used here.
#[derive(Clone, Copy)]
pub struct Tables(*const JoinTables);

impl Tables {
    /// The BODY records (C's t->body[0 .. t->nbody]).
    pub fn bodies(self) -> &'static [BodyRecord] {
        refer_slice(bodies_c(self.0).cast_const(), body_count_c(self.0) as usize)
    }

    /// The BODY records to sort in place (the saver's own tables, main thread).
    pub fn bodies_mut(self) -> &'static mut [BodyRecord] {
        let records = bodies_c(self.0);
        if records.is_null() { &mut [] } else { slice_mut(records, body_count_c(self.0) as usize) }
    }

    /// `record` appended to the BODY list (C's JOIN_PUSH: grows by realloc): false when it cannot grow.
    pub fn push_body(self, capacity: &mut u32, record: &BodyRecord) -> bool {
        push_body_c(self.0.cast_mut(), capacity, record) != 0
    }

    /// The runtime ID these tables give a portable ID (C's join_runtime_of).
    pub fn runtime_of(self, portable: u64) -> u64 {
        runtime_of_c(self.0, portable)
    }
}

/// The join's reader (C's join_read: the guarded copy unless a test set another).
pub fn reader() -> Reader {
    Reader(reader_c())
}

x4::c_api! {
    module "session/join/join_body" prefix x4jbd;
    state {
        join_body_written: u64 = STATE.written;
        join_body_equal: u64 = STATE.equal;
        join_body_pose: u64 = STATE.pose;
        join_body_motion: u64 = STATE.motion;
        join_body_record: u64 = STATE.record;
        join_body_missing: u64 = STATE.missing;
        join_body_shape: u64 = STATE.shape;
        join_body_sensor: u64 = STATE.sensor;
        join_body_cap: u32 = STATE.cap;
        join_body_make_on: c_int = STATE.make_on;
        join_body_named: u64 = STATE.named;
    }
    functions {
        fn join_body_locate(object: Address, which: c_uint, record: &mut Address, body: &mut Address,
                            motion: &mut Address) -> c_int = {
            match bodies_find::find_body(object, which) {
                Some(found) => {
                    *record = found.record;
                    *body = found.body;
                    *motion = found.motion;
                    1
                }
                None => 0,
            }
        };
        fn join_body_read(object: Address, which: c_uint, portable: u64, out: &mut BodyRecord) -> c_int =
            flag(bodies_read::read_body(object, which, portable, out));
        fn join_capture_body(t: *mut JoinTables, object: Address, portable: u64, cap: &mut u32) -> c_int =
            records_write::write_records(Tables(t.cast_const()), object, portable, cap);
        fn join_body_sort(t: *mut JoinTables) -> c_int = records_verify::verify_records(Tables(t.cast_const()));
        fn join_body_make(object: Address) = bodies_apply::apply_make(object);
        fn join_body_touch(body: Address, own: u32, session: u32) -> c_int =
            flag(bodies_apply::apply_sensor(body, own, session));
        fn join_admit_body(s: *const JoinTables, mine: *const JoinTables) =
            bodies_apply::apply_bodies(Tables(s), Tables(mine));
    }
    imports {
        fn reader_c() -> Option<extern "C" fn(*const void, *mut void, usize) -> c_int> = "join_read";
        fn bodies_c(t: *const JoinTables) -> *mut BodyRecord = "t->body";
        fn body_count_c(t: *const JoinTables) -> u32 = "t->nbody";
        fn push_body_c(t: *mut JoinTables, cap: &mut u32, r: &BodyRecord) -> c_int =
            "JOIN_PUSH(t->body, t->nbody, *cap, *r)";
        fn runtime_of_c(mine: *const JoinTables, portable: u64) -> u64 = "join_runtime_of(mine, portable)";
        fn note_memory() -> c_int = "join_note(\"memory\")";
        fn note_duplicate(id: u64) -> c_int = "join_note(\"body_duplicate,id=%llx\", (unsigned long long)id)";
        fn object_of(runtime: u64) -> Address = "join_object(runtime)";
        fn rid_body_add(object: Address) -> c_int = "rid_body_add(object)";
        fn rid_body_clear() = "rid_body_clear()";
        fn row_missing(rows: &mut c_uint, id: u64, which: u32) =
            "join_world_row(rows, \"body side=session id=%016llx which=%u why=missing\", (unsigned long long)id, which)";
        fn row_motion(rows: &mut c_uint, id: u64, which: u32, joiner: c_int, session: u32) =
            "join_world_row(rows, \"body side=joiner id=%016llx which=%u why=motion joiner=%d session=%u\", (unsigned long long)id, which, joiner, session)";
        fn row_written(rows: &mut c_uint, id: u64, which: u32, pose: c_int, motion: c_int, record: c_int,
                       sensor: c_int) =
            "join_world_row(rows, \"body side=joiner id=%016llx which=%u why=written pose=%d motion=%d record=%d sensor=%d\", (unsigned long long)id, which, pose, motion, record, sensor)";
    }
    constants {
        JOIN_BODY_RECORD = destructible::PHYSICS_RECORDS;
        JOIN_BODY_MOTION_BYTES = MOTION_BYTES;
        JOIN_BODY_SENSOR = SENSOR;
    }
    layouts {
        type join_body_rec = BodyRecord { portable: portable, which: which, flags: flags, pose: pose, motion: motion,
            pad: pad, pre: pre, delta: delta };
    }
    opaque {
        type join_tables = JoinTables;
    }
}

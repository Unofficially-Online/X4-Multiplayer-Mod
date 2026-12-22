//! What the C unit sees of join sref while C code still reads it (tools/dev/rust_shell.py), and what join sref takes
//! from the kept C part (join_sref/c_kept.h: X4's four calls taken and given back; c_shared.h: the two buffers'
//! pointers) and from the join (the package tables, C's join_tables).
use x4::Address;
use x4::c::*;
use crate::win_ffi::{c_long, c_ulong};

use super::state::STATE;
use super::types::{AHEAD, KIND_POSITION, KIND_ROTATION, NOTES_CAPACITY, SrefRecord, value_bytes};
use super::{calls_arm, notes_apply, notes_find, notes_write, package_write};

/// The join's package tables (C's `join_tables *`, the join's own struct): only their SREF list and version.
#[derive(Clone, Copy)]
pub struct Tables(*const JoinTables);

impl Tables {
    /// The package's version (C's s->version).
    pub fn version(self) -> u32 {
        package_version_c(self.0)
    }

    /// The package's SREF notes (C's s->nsref).
    pub fn note_count(self) -> u32 {
        package_count_c(self.0)
    }

    /// The saver's first `count` notes copied into these tables (C's malloc, memcpy, t->nsref = n); false when the
    /// copy cannot be allocated (the count stays).
    pub fn store_notes(self, count: u32) -> bool {
        let copy = package_allocate_c(self.0.cast_mut(), count);
        if copy.is_null() {
            return false;
        }
        let records = count as usize;
        slice_mut(copy, records).copy_from_slice(&notes_buffer()[..records]);
        package_count_set_c(self.0.cast_mut(), count);
        true
    }
}

/// The saver's notes buffer exists (C's join_sref_buf != NULL).
pub fn notes_present() -> bool {
    !buffer_c().is_null()
}

/// The saver's notes buffer made (C's malloc of JOIN_SREF_CAP records); it stays NULL when that fails.
pub fn notes_allocate() {
    let _ = buffer_allocate_c();
}

/// The saver's notes buffer, all NOTES_CAPACITY records (empty while it is NULL).
pub fn notes_buffer() -> &'static [SrefRecord] {
    slice(buffer_c().cast_const(), NOTES_CAPACITY as usize)
}

/// `record` stored at `place` of the saver's buffer (C's join_sref_buf[at], written in place).
pub fn note_store(place: usize, record: &SrefRecord) {
    slice_mut(buffer_c(), NOTES_CAPACITY as usize)[place] = *record;
}

/// The package's notes the joiner's load takes (C's join_sref_rx[0 .. join_sref_rx_n]).
pub fn notes_received() -> &'static [SrefRecord] {
    slice(received_c(), STATE.received_count.get() as usize)
}

/// The package's notes become the ones the reads take (C's join_sref_rx = s->sref).
pub fn received_set(tables: Tables) {
    received_set_c(package_notes_c(tables.0));
}

/// No package notes (C's join_sref_rx = NULL).
pub fn received_clear() {
    received_set_c(core::ptr::null());
}

/// X4's two writers' (side 0) or readers' (side 1) calls taken; true: both taken (kept C join_sref_install).
pub fn calls_install(side: u32) -> bool {
    is(install_c(side))
}

/// X4's four calls given back where taken (kept C join_sref_restore).
pub fn calls_restore() {
    restore_c();
}

/// join_sref_fits for C: the two values' bytes of their kind.
fn fits_c(kind: c_uint, mine: *const u8, note: *const u8) -> c_int {
    let bytes = value_bytes(kind);
    flag(notes_find::verify_fit(kind, slice(mine, bytes), slice(note, bytes)))
}

x4::c_api! {
    module "session/join/join_sref" prefix x4jsr;
    state {
        join_sref_on: c_int = STATE.on;
        join_sref_n: Volatile<c_long> = STATE.count;
        join_sref_over: Volatile<c_long> = STATE.over;
        join_sref_thread: Volatile<c_ulong> = STATE.saver_thread;
        join_sref_saved: c_int = STATE.saved;
        join_sref_rx_n: u32 = STATE.received_count;
        join_sref_rx_at: [u32; 2] = STATE.received_at;
        join_sref_reading: Volatile<c_long> = STATE.reading;
        join_sref_read: [u64; 2] = STATE.read;
        join_sref_set: [u64; 2] = STATE.set;
        join_sref_apart: u64 = STATE.apart;
        join_sref_short: u64 = STATE.short;
        join_sref_skipped: u64 = STATE.skipped;
    }
    functions {
        fn join_sref_note(kind: c_uint, value: *const void) =
            notes_write::write_note(kind, Address::new(value as usize));
        fn join_sref_fits(kind: c_uint, mine: *const u8, note: *const u8) -> c_int = fits_c(kind, mine, note);
        fn join_sref_take(kind: c_uint, out: *mut void) = notes_apply::apply_note(kind, Address::new(out as usize));
        fn join_capture_sref(t: *mut JoinTables) = package_write::write_package(Tables(t.cast_const()));
        fn join_sref_save_begin() -> c_int = flag(calls_arm::arm_save());
        fn join_sref_save_end(saved: c_int) = calls_arm::arm_save_end(is(saved));
        fn join_sref_load_begin(s: *const JoinTables) = calls_arm::arm_load(Tables(s));
        fn join_sref_load_end() = calls_arm::arm_load_end();
    }
    imports {
        fn install_c(side: c_uint) -> c_int = "join_sref_install(side)";
        fn restore_c() = "join_sref_restore()";
        fn buffer_c() -> *mut SrefRecord = "join_sref_buf";
        fn buffer_allocate_c() -> *mut SrefRecord =
            "(join_sref_buf = malloc((size_t)JOIN_SREF_CAP * sizeof(join_sref_rec)))";
        fn received_c() -> *const SrefRecord = "join_sref_rx";
        fn received_set_c(notes: *const SrefRecord) = "(join_sref_rx = notes)";
        fn package_version_c(s: *const JoinTables) -> u32 = "s->version";
        fn package_count_c(s: *const JoinTables) -> u32 = "s->nsref";
        fn package_notes_c(s: *const JoinTables) -> *const SrefRecord = "s->sref";
        fn package_allocate_c(t: *mut JoinTables, n: u32) -> *mut SrefRecord =
            "(t->sref = malloc((size_t)n * sizeof(*t->sref)))";
        fn package_count_set_c(t: *mut JoinTables, n: u32) = "(t->nsref = n)";
    }
    constants {
        JOIN_SREF_ROT = KIND_ROTATION;
        JOIN_SREF_POS = KIND_POSITION;
        JOIN_SREF_CAP = NOTES_CAPACITY;
        JOIN_SREF_AHEAD = AHEAD;
    }
    layouts {
        type join_sref_rec = SrefRecord { kind: kind, pad: pad, value: value };
    }
    c_includes {
        "session/join/join_sref/c_kept.h";
    }
    opaque {
        type join_tables = JoinTables;
    }
}

//! X4's import of a saved object's ID, through the jump at its entry: X4's original runs exactly once with
//! the same arguments and result; during the load the object's runtime ID -> saved ID is recorded (or, for a
//! hot joiner, the session's portable key is), and the snapshot and portable captures see it.
use x4::c::Opaque;
use x4::thunk::Slot;
use x4::{Address, Ordering};

use super::c_api;
use super::ids_record::record;
use super::state::{CALLS, FAILURES, LATE};
use super::text_parse::parse;
use super::types::{ImportFn, ORIGINAL_SLOT_OFFSET, RUNTIME_ID_OFFSET};

/// X4's import through its copied prologue.
pub const ORIGINAL_SLOT: Slot = Slot::at(ORIGINAL_SLOT_OFFSET);

/// The object's runtime ID (its component ID field), None when unreadable.
fn runtime_of(object: Opaque) -> Option<u64> {
    let mut bytes = [0u8; 8];
    let addr = Address::new(object.value()).offset(RUNTIME_ID_OFFSET);
    (!object.is_null() && x4::guard::catch_copy(&mut bytes, addr)).then(|| u64::from_le_bytes(bytes))
}

/// One import: X4's `original` for `object` and the ID text at `source`; recorded only while `loading`
/// (C's world_identity_observe).
pub fn observe(original: ImportFn, object: Opaque, source: Opaque, loading: bool) -> u8 {
    if !loading {
        LATE.fetch_add(1, Ordering::SeqCst);
        return original(object, source);
    }
    let parsed = parse(Address::new(source.value()));
    let result = original(object, source);
    CALLS.fetch_add(1, Ordering::Relaxed);
    let mut saved = parsed.unwrap_or(0);
    if result != 0 && parsed.is_some() {
        // A hot joiner's saved IDs (session/join/join_ids.h).
        c_api::join_ids_imported(object, saved);
    }
    // A hot joiner (session/join/join.h) records the session's portable key for the save's ID instead.
    let joined = result != 0
        && parsed.is_some()
        && c_api::join_import_active()
        && runtime_of(object).is_some_and(|runtime| c_api::join_import(saved, runtime, &mut saved));
    if joined {
        return result;
    }
    let runtime = if result != 0 && parsed.is_some() { runtime_of(object) } else { None };
    match runtime.filter(|&runtime| record(runtime, saved)) {
        Some(runtime) => {
            c_api::snapshot_import_capture(object, runtime, saved);
            c_api::portable_import_capture(object, runtime, saved);
        }
        None => {
            FAILURES.fetch_add(1, Ordering::SeqCst);
        }
    }
    result
}

/// X4 calls this through the thunk on the loading thread (C's world_identity_import).
pub fn import(object: Opaque, source: Opaque) -> u8 {
    let original = ORIGINAL_SLOT.original::<ImportFn>().expect("world identity thunk slot 944");
    observe(original, object, source, c_api::loading())
}

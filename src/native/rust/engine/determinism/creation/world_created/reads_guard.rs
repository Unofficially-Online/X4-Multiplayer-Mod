//! Guarded reads of X4's memory, the hook's thread class and an object's macro name (C's created_read,
//! created_thread_class and created_macro).
use x4::data::{component, connection, r#macro, std_string, thread_state};
use x4::{Address, guard, image, os, tls};

use super::c_api;
use super::ids_compute::text_hash;
use super::types::{
    MACRO_HASH_NONE, MACRO_HASH_UNREADABLE, MACRO_NAME, MACRO_NAMED, MACRO_NONE, MACRO_UNREADABLE,
    SHORT_STRING, THREAD_MAIN, THREAD_MOVEWORKER, THREAD_OTHER,
};

/// C's created_read: copy `dest.len()` bytes from `source` under an access-violation guard; false for NULL or a
/// fault (then `dest` may be partly written).
pub fn read_bytes(source: Address, dest: &mut [u8]) -> bool {
    !source.is_null() && guard::catch_copy(dest, source)
}

/// A guarded 8-byte word (C's created_read of 8 bytes into a uint64_t or a pointer).
pub fn read_u64(source: Address) -> Option<u64> {
    let mut bytes = [0u8; 8];
    read_bytes(source, &mut bytes).then(|| u64::from_le_bytes(bytes))
}

/// A guarded pointer-sized word as an address.
pub fn read_address(source: Address) -> Option<Address> {
    read_u64(source).map(|word| Address::new(word as usize))
}

/// The thread a creation runs on: main, a MoveWorker (X4's thread state says view 1) or other (C's
/// created_thread_class; the TEB's slot array read plainly: the TEB is always mapped).
pub fn thread_class() -> u32 {
    if os::thread_id() == c_api::main_thread() {
        return THREAD_MAIN;
    }
    let slot = tls::x4_block();
    if slot.is_null() {
        return THREAD_OTHER;
    }
    if slot.offset(thread_state::VIEW_SELECTOR).read::<u8>() == Some(1) {
        return THREAD_MOVEWORKER;
    }
    THREAD_OTHER
}

/// The macro of `object` has the name `name`.
pub fn has_macro(object: Address, name: &[u8]) -> bool {
    let (mut own, mut hash) = ([0u8; MACRO_NAME], 0);
    let is_named = macro_of(object, &mut own, &mut hash) == MACRO_NAMED;
    is_named && own.split(|&letter| letter == 0).next() == Some(name)
}

/// An object's macro: MACRO_NAMED (name and hash), MACRO_NONE (hash 0) or MACRO_UNREADABLE (hash 1, name empty).
/// U::Macro's vtable and name getter must be X4's; the name is 1..95 bytes of [a-z0-9_] (C's created_macro).
pub fn macro_of(object: Address, name: &mut [u8; MACRO_NAME], hash: &mut u64) -> i32 {
    name[0] = 0;
    *hash = MACRO_HASH_UNREADABLE;
    let Some(record) = read_address(object.offset(component::MACRO)) else {
        return MACRO_UNREADABLE;
    };
    if record.is_null() {
        *hash = MACRO_HASH_NONE;
        return MACRO_NONE;
    }
    let readable =
        read_address(record).filter(|vtable| *vtable == image::address(r#macro::global::VTABLE.rva));
    let getter_ok = readable
        .and_then(|vtable| read_address(vtable.offset(r#macro::slot::NAME.0 as usize * 8)))
        .is_some_and(|getter| getter == image::address(r#macro::proposed::rva::NAME_GETTER));
    if !getter_ok {
        return MACRO_UNREADABLE;
    }
    let Some(length) =
        read_u64(record.offset(r#macro::NAME_LENGTH)).filter(|n| *n != 0 && *n < MACRO_NAME as u64)
    else {
        return MACRO_UNREADABLE;
    };
    let Some(capacity) =
        read_u64(record.offset(r#macro::NAME_CAPACITY)).filter(|capacity| *capacity >= length)
    else {
        return MACRO_UNREADABLE;
    };
    let mut data = record.offset(r#macro::NAME);
    if capacity >= SHORT_STRING {
        match read_address(data) {
            Some(pointer) if !pointer.is_null() => data = pointer,
            _ => return MACRO_UNREADABLE,
        }
    }
    let length = length as usize;
    if !read_bytes(data, &mut name[..length]) {
        name[0] = 0;
        return MACRO_UNREADABLE;
    }
    name[length] = 0;
    if !name[..length].iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_') {
        name[0] = 0;
        return MACRO_UNREADABLE;
    }
    *hash = text_hash(&name[..length]);
    MACRO_NAMED
}

/// The name hash of the parent connection `object` hangs on (X4 sets it at every parent change); 0 when it has none
/// or its name is not 1..95 bytes of [a-z0-9_] (C's created_connection).
pub fn connection_of(object: Address) -> u64 {
    let record = read_address(object.offset(component::PARENT_CONNECTION)).filter(|r| !r.is_null());
    record.map_or(0, record_name)
}

/// The name hash of the connection record `record`, as `connection_of` has it.
pub fn record_name(record: Address) -> u64 {
    let text = record.offset(connection::NAME);
    let Some(length) = read_u64(text.offset(std_string::SIZE)).filter(|n| *n != 0 && *n < MACRO_NAME as u64)
    else {
        return 0;
    };
    let Some(capacity) = read_u64(text.offset(std_string::CAPACITY)).filter(|capacity| *capacity >= length)
    else {
        return 0;
    };
    let mut data = text;
    if capacity >= SHORT_STRING {
        match read_address(data) {
            Some(pointer) if !pointer.is_null() => data = pointer,
            _ => return 0,
        }
    }
    let mut name = [0u8; MACRO_NAME];
    let length = length as usize;
    if !read_bytes(data, &mut name[..length])
        || !name[..length].iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
    {
        return 0;
    }
    text_hash(&name[..length])
}

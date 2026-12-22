//! The exporter shares the C gate's import index, frame banks, diagnostics and both locks.
use core::ffi::CStr;
use x4::c::{Opaque, c_char, c_int, c_uint, flag, get, put, slice};
use crate::win_ffi::{c_long, c_ulong};
use x4::{Address, CText, OwnTable};

use super::types::{
    ACTORS, Actor, Bank, Banks, Boundary, CAPACITY, COVERAGE, ENTRIES, Frame, Hold, Identity, Inverse,
    MANIFEST_BYTES, PROBES, RATE, TICK_LIMIT,
};
use super::{actor_read, config_apply, frame_read, hold_read, identity_set, lua_export};

/// The lookup and map are supplied together by the gate or the actor test.
#[derive(Clone, Copy)]
pub struct Finder {
    /// Pinned registry entry or test callback.
    lookup: Option<extern "C" fn(Opaque, u64, c_uint) -> Opaque>,
    /// Map captured at this sample.
    map: Opaque,
}

impl Finder {
    /// Bind the registry read for this sample.
    pub fn live(entry: Address, map: Address) -> Self {
        Self { lookup: entry.as_c_fn(), map: Opaque::of_value(map.value()) }
    }

    /// Return the pointer as an address so the subsequent guarded reads may fail independently.
    pub fn find(self, runtime: u64, flags: u32) -> Address {
        Address::new(self.lookup.expect("portable registry")(self.map, runtime, flags).value())
    }
}

/// The first encoding goes directly into the supplied buffer, even on a later guard failure.
pub struct Buffer(*mut u8, usize);

impl Buffer {
    /// Use a private buffer for the second encoding.
    pub fn new(bytes: &mut [u8]) -> Self {
        Self(bytes.as_mut_ptr(), bytes.len())
    }

    /// Borrow the destination pointer without holding a Rust slice across the sample.
    pub fn published(index: usize) -> Self {
        Self(frame_bytes(index), CAPACITY)
    }

    /// Run the encoder selected by the portable state switch.
    pub fn encode(&self, frame: &Frame) -> usize {
        encode_frame(frame, self.0, self.1)
    }

    /// Only compare the successful encoding prefix.
    pub fn matches(&self, bytes: &[u8]) -> bool {
        slice(self.0, bytes.len()) == bytes
    }
}

/// Provide a view only after the publication counter and the stored length have been checked.
pub fn published(index: usize) -> Option<&'static [u8]> {
    let length = frame_length(index) as usize;
    (1..=CAPACITY).contains(&length).then(|| slice(frame_bytes(index), length))
}

/// Keep a static diagnostic label in the same C pointer used by status.
pub fn stage(name: &'static CStr) {
    set_stage(CText::of(name));
}

/// Allocate exactly one pair of words per entry and publish the address even on failure.
pub fn allocate_index() -> bool {
    let table = OwnTable::<[u64; 2], ENTRIES>::allocate();
    install_table(table.map_or(core::ptr::null_mut(), |t| t.as_ptr().cast()));
    if table.is_some() {
        keep_table();
    }
    table.is_some()
}

/// Match the exact supplied prefixes, excluding their spare terminators.
pub fn matches(manifest: &[u8], contract: &[u8]) -> bool {
    same_manifest(manifest.as_ptr()) != 0 && same_contract(contract.as_ptr()) != 0
}

/// Copy sorted identities followed by both binary and textual contract data.
pub fn publish(ids: &[Identity; ACTORS], digest: &[u8; 32], manifest: &[u8], contract: &[u8]) {
    save_ids(ids.as_ptr());
    save_digest(digest);
    save_manifest(manifest.as_ptr());
    save_contract(contract.as_ptr());
}

/// Reject the wrong length before borrowing bytes from either input.
fn configure(ids: *const c_char, n: usize, hash: *const c_char, m: usize, last: u32) -> bool {
    !ids.is_null()
        && n == MANIFEST_BYTES
        && !hash.is_null()
        && m == 64
        && (1..=TICK_LIMIT).contains(&last)
        && config_apply::configure(slice(ids.cast(), n), slice(hash.cast(), m), last)
}

/// Keep Lua nil distinct from an empty string when calling the selected transport.
pub fn configure_wire(agent: Option<&[u8]>, startup: u32) -> bool {
    let (text, length) = agent.map_or((core::ptr::null(), 0), |s| (s.as_ptr().cast(), s.len()));
    transport_config(text, length, startup) != 0
}

/// The C decoder consumes full pairs, retaining the previous output on a bad digit.
fn hex(text: *const c_char, length: u32, out: *mut u8) -> bool {
    assert!(length == 0 || !text.is_null(), "portable hex input");
    config_apply::decode(
        length as usize,
        |i| get(text.wrapping_add(i)) as u8,
        |i, byte| {
            assert!(!out.is_null(), "portable hex output");
            put(out.wrapping_add(i), byte);
        },
    )
    .is_some()
}

/// Do not overwrite the caller's hold on a refused sample.
fn sample(frame: &mut Frame, tick: u64, hold: &mut Hold, at: Boundary) -> bool {
    let Some(initial) = frame_read::sample(frame, tick, at) else {
        return false;
    };
    *hold = initial;
    true
}

x4::c_api! {
    module "core/net/portable_windows" prefix x4pwindows;
    functions {
        fn portable_native_clock_pins() -> c_int = flag(hold_read::pins());
        fn portable_native_hold_read(hold: &mut Hold, frame: Opaque, loading: u8) -> c_int =
            flag(hold_read::read(hold, Boundary { frame, loading }));
        fn portable_native_hold_same(a: &Hold, b: &Hold) -> c_int = flag(a == b);
        fn portable_native_hold_current(held: &Hold, frame: Opaque, loading: u8) -> c_int =
            flag(hold_read::current(held, Boundary { frame, loading }));
        fn portable_native_inverse_record(saved: u64, runtime: u64) -> c_int =
            flag(identity_set::record(saved, runtime));
        fn portable_native_hex(text: *const c_char, length: c_uint, bytes: *mut u8) -> c_int =
            flag(hex(text, length, bytes));
        fn portable_native_config(ids: *const c_char, n: usize, hash: *const c_char,
                                  m: usize, last: c_uint) -> c_int =
            flag(configure(ids, n, hash, m, last));
        fn portable_import_capture(object: Opaque, runtime: u64, saved: u64) =
            identity_set::capture(Address::new(object.value()), runtime, saved);
        fn portable_native_actor(i: c_uint, lookup: Option<extern "C" fn(Opaque, u64, c_uint) -> Opaque>,
                                 map: Opaque, phase: &Banks, out: &mut Actor) -> c_int =
            flag(actor_read::read(i as usize, Finder { lookup, map }, phase, out).is_some());
        fn portable_native_sample(frame: &mut Frame, tick: u64, hold: &mut Hold,
                                  caller: Opaque, loading: u8) -> c_int =
            flag(sample(frame, tick, hold, Boundary { frame: caller, loading }));
        fn portable_native_two_pass(tick: u64, bytes: *mut u8, capacity: usize, hold: &mut Hold,
                                    frame: Opaque, loading: u8) -> usize =
            frame_read::two_pass(tick, Buffer(bytes, capacity), hold, Boundary { frame, loading })
                .unwrap_or(0);
        fn portable_native_capture(tick: u64, frame: Opaque, loading: u8) -> c_int =
            flag(frame_read::capture(tick, Boundary { frame, loading }));
    }
    lua {
        lua_portable_config = lua_export::config;
        lua_portable_ready = lua_export::ready;
        lua_portable_transport = lua_export::transport;
        lua_portable_cancel = lua_export::cancel;
        lua_portable_status = lua_export::status;
        lua_portable_frame = lua_export::frame;
    }
    imports {
        fn unpatch_tick(copy: *mut u8, size: usize) = "foreign_unpatch_tick(copy, size)";
        fn keep_table() = "SESSION_BUFFER(portable_native_inverse_ids)";
        fn installed() -> c_int = "installed";
        fn dt_installed() -> c_int = "dt_installed";
        fn dt_restored() -> c_int = "dt_restored";
        fn fixed_bits() -> u64 = "fixed_dt_bits";
        fn patched_word() -> u64 = "patched_word";
        fn identity_installed() -> c_int = "world_identity_installed";
        fn identity_restored() -> c_int = "world_identity_restored";
        fn identity_word() -> u64 = "world_identity_patched_word";
        fn identity_count() -> i64 = "world_identity_count";
        fn identity_failures() -> i64 = "world_identity_failures";
        fn clear_hold(hold: &mut Hold) = "memset(hold, 0, sizeof(*hold))";
        fn clear_frame(frame: &mut Frame) = "memset(frame, 0, sizeof(*frame))";
        fn read_banks(out: &mut Banks) -> c_int = "world_banks_read(out)";
        fn finite(value: u64, positive: c_int) -> c_int = "portable_finite64(value, positive)";
        fn game() -> f64 = "stats.game";
        fn real() -> f64 = "stats.real";
        fn tick_rate() -> c_uint = "gate_tick_hz";
        fn active() -> c_uint = "stats.active";
        fn boot_mode() -> c_int = "boot_mode";
        fn boot_phase() -> c_int = "boot_phase";
        fn issued() -> u64 = "stats.issued";
        fn completed() -> u64 = "stats.completed";
        fn reason() -> c_uint = "stats.reason";
        fn pair() -> c_int = "wire_pair()";
        fn main_thread() -> c_ulong = "main_thread";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
        fn used() -> c_int = "used";
        fn restored() -> c_int = "stats.restored";
        fn disconnected() -> c_int = "connection == INVALID_SOCKET";
        fn finish(reason: c_uint) = "finish(reason)";
        fn proposal_empty() -> c_int = "!strcmp(proposal, \"00000000\")";
        fn input_empty(i: usize) -> c_int = "!strcmp(inputs[i], \"00000000\")";
        fn same_manifest(text: *const u8) -> c_int = "!memcmp(text, portable_native_manifest, 203)";
        fn same_contract(text: *const u8) -> c_int = "!memcmp(text, portable_native_contract_text, 64)";
        fn save_ids(ids: *const Identity) = "memcpy(portable_native_ids, ids, sizeof(portable_native_ids))";
        fn save_digest(bytes: &[u8; 32]) = "memcpy(portable_native_contract, *bytes, 32)";
        fn save_manifest(text: *const u8) = "memcpy(portable_native_manifest, text, 203)";
        fn save_contract(text: *const u8) = "memcpy(portable_native_contract_text, text, 64)";
        fn copy_contract(out: &mut [u8; 32]) = "memcpy(*out, portable_native_contract, 32)";
        fn install_table(table: *mut Inverse) = "(portable_native_inverse_ids = table)";
        fn index_present() -> c_int = "portable_native_inverse_ids != NULL";
        fn bucket(saved: u64) -> c_uint = "world_identity_bucket(saved)";
        fn key(i: usize) -> u64 = "portable_native_inverse_ids[i].saved";
        fn value(i: usize) -> u64 = "portable_native_inverse_ids[i].runtime";
        fn store_entry(i: usize, saved: u64, runtime: u64) =
            "(portable_native_inverse_ids[i] = (portable_native_inverse){saved, runtime})";
        fn lock_import() = "AcquireSRWLockExclusive(&portable_native_import_lock)";
        fn unlock_import() = "ReleaseSRWLockExclusive(&portable_native_import_lock)";
        fn saved(i: usize) -> u64 = "portable_native_ids[i].saved";
        fn runtime(i: usize) -> u64 = "portable_native_ids[i].runtime";
        fn object(i: usize) -> Address = "portable_native_ids[i].object";
        fn imports_for(i: usize) -> c_uint = "portable_native_ids[i].imports";
        fn slot(i: usize) -> c_uint = "portable_native_ids[i].slot";
        fn save_object(i: usize, ship: Address) = "(portable_native_ids[i].object = ship)";
        fn save_runtime(i: usize, value: u64) = "(portable_native_ids[i].runtime = value)";
        fn imported(i: usize) = "(portable_native_ids[i].imports = 1)";
        fn world_lookup(runtime: u64) -> u64 = "world_identity_lookup(runtime)";
        fn set_stage(name: CText) = "(portable_native_stage = name)";
        fn current_stage() -> CText = "portable_native_stage";
        fn count() -> c_long = "portable_native_count";
        fn calls() -> i64 = "portable_native_calls";
        fn returns() -> i64 = "portable_native_returns";
        fn failures() -> i64 = "portable_native_failures";
        fn count_failure() = "InterlockedIncrement64(&portable_native_failures)";
        fn count_frame() = "InterlockedIncrement(&portable_native_count)";
        fn frame_count() -> c_long = "InterlockedCompareExchange(&portable_native_count, 0, 0)";
        fn frame_calls() -> i64 = "InterlockedCompareExchange64(&portable_native_calls, 0, 0)";
        fn frame_returns() -> i64 = "InterlockedCompareExchange64(&portable_native_returns, 0, 0)";
        fn frame_failures() -> i64 = "InterlockedCompareExchange64(&portable_native_failures, 0, 0)";
        fn frame_bytes(i: usize) -> *mut u8 = "portable_native_bytes[i]";
        fn frame_length(i: usize) -> c_uint = "portable_native_lengths[i]";
        fn publish_hold(i: usize, hold: &Hold) = "(portable_native_holds[i] = *hold)";
        fn publish_length(i: usize, n: c_uint) = "(portable_native_lengths[i] = n)";
        fn encode_frame(frame: &Frame, out: *mut u8, n: usize) -> usize =
            "portable_encode_frame(frame, out, n)";
        fn schema() -> CText = "PORTABLE_SCHEMA_SHA";
        fn transport_config(agent: *const c_char, n: usize, ms: c_uint) -> c_int =
            "portable_transport_config(agent, n, ms)";
        fn lock_wire() = "AcquireSRWLockShared(&portable_wire_lock)";
        fn unlock_wire() = "ReleaseSRWLockShared(&portable_wire_lock)";
        fn enabled() -> c_uint = "portable_wire_enabled";
        fn draining() -> c_uint = "portable_wire_draining";
        fn closed() -> c_uint = "portable_wire_closed";
        fn finishing() -> c_uint = "portable_wire_finish_started";
        fn terminal_restored() -> c_uint = "portable_wire_terminal_restored";
        fn wire_stage() -> CText = "portable_wire_stage";
    }
    c_vars {
        configured: c_uint = "portable_native_configured";
        limit: c_uint = "portable_native_limit";
        index_count: c_uint = "portable_native_inverse_count";
        failure_id: u64 = "portable_native_failure_id";
    }
    constants {
        PORTABLE_ACTORS = ACTORS;
        PORTABLE_FRAME_CAPACITY = CAPACITY;
        PORTABLE_COVERAGE = COVERAGE;
        PORTABLE_CAPTURE_LIMIT = TICK_LIMIT;
        GATE_TICK_HZ_DEFAULT = RATE;
        WORLD_IDENTITY_CAPACITY = ENTRIES;
        WORLD_IDENTITY_PROBES = PROBES;
    }
    layouts {
        type world_bank_phase = Banks { read: read, write: write };
        type portable_native_hold = Hold { game: game, real: real, unpaused: unpaused, speed: speed,
                                          frame: frame, table: table, loading: loading, banks: banks };
        type portable_native_identity = Identity { saved: saved, runtime: runtime, object: object,
                                                   slot: slot, imports: imports };
        type portable_native_inverse = Inverse { saved: saved, runtime: runtime };
        type portable_bank = Bank { transform: transform, refs: refs };
        type portable_actor = Actor {
            saved: saved, parent: parent, hull: hull, fixture_slot: fixture_slot, present: present,
            kind: kind, controller: controller, coverage: coverage, macro: macro_name, owner: owner,
            active: active, other: other
        };
        type portable_frame = Frame {
            contract: contract, tick: tick, game: game, calls: calls, returns: returns,
            receipt_tick: receipt_tick, commands: commands, actors: actors
        };
    }
}

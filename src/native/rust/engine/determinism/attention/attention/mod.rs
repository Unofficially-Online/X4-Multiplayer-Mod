//! Attention timer: X4's periodic attention refresh of an object, on the same ticks on every client.
//! A jump at X4's timer entry leads here through thunk slot 576; in admitted frames a fixture actor's call runs
//! with a random word seeded from (tick, actor, call), any other object with a portable key from (tick, key), its
//! first call refreshing at once; the word is put back in a __finally. Limits: objects without a portable key keep
//! X4's schedule; a full key table stops the gate (reason 54). History: docs/native/history/attention.md
mod c_api;
mod entry_install;
mod fixture_apply;
mod keys_find;
mod lua_export;
mod objects_apply;
mod objects_arm;
mod refresh_resolve;
mod state;
mod status_write;
mod timer_apply;
mod types;

use x4::Ordering;

pub(crate) use refresh_resolve::refresh as refresh_now;
use state::STATE;

/// One failed call (C's plain `++attention_failures` on the frame thread; the __finally's count is Interlocked).
fn failure_count() {
    let failures = STATE.failures.load(Ordering::Relaxed);
    STATE.failures.store(failures.wrapping_add(1), Ordering::Relaxed);
}

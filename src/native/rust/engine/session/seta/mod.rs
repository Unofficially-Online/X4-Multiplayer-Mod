//! SETA by vote: X4's time acceleration for every player, at the same speed on every PC. Each player votes with
//! X4's own SETA key; at each step boundary the gate decides the speed by the session's rule and ramps it in
//! ticks; any cancel ends every vote. Six of X4's calls go to stubs of ours (the stubs and sites stay C).
//! Turn on: native_gate_seta = 'all' (default) | 'majority' | 'host' | false; needs the stock slots and the UI
//! replay's travel family. Stop 243. History: docs/native/history/seta.md (design: docs/SETA.md)
mod c_api;
mod cancels_apply;
mod conditions_read;
mod lua_export;
mod own_tell;
mod session_arm;
mod slots_find;
mod speed_compute;
mod state;
mod status_write;
mod types;
mod votes_verify;

use core::sync::atomic::Ordering;

use x4::CText;

pub(crate) use slots_find::is_present;
use state::STATE;

/// Records a failure: the first reason kept while the reason is "-" or "armed", the failure counted (the next
/// check stops the gate); always false, the caller's "not done" (seta_fail).
pub fn fail(why: CText) -> bool {
    let now = STATE.why.get().bytes().expect("seta_why");
    if now == b"-" || now == b"armed" {
        STATE.why.set(why);
    }
    STATE.failures.fetch_add(1, Ordering::SeqCst);
    false
}

//! The interpreter entry: X4's run of an ExecState inside the keyed script RNG's scope, closed however the run
//! leaves; with the NPC diagnostics on, the pilot, provenance and trigger observers around it in C's order (C's
//! npc_exec_entry, npc_exec_run).
use x4::c::Opaque;
use x4::data::image as x4_image;
use x4::guard::{self, Flow};
use x4::{Address, Cell, image, script_cuts};

use super::c_api::{self, ExecFn};
use super::runs_observe::run_selected;
use super::types::{FrameScope, OPTION_NPC_DIAG};

/// X4's entry of ExecState_Run through the slot's dispatch (C's npc_exec_run): `ret` is X4's return address,
/// handed on as the caller's image offset (0 outside the image).
pub fn run(exec: Opaque, ret: Address) {
    let caller = if c_api::boot_options() & OPTION_NPC_DIAG != 0 {
        let base = image::base() as usize;
        let end = image::address(x4_image::rva::END).value();
        if ret.value() >= base && ret.value() < end { image::rva900_of(ret) as u64 } else { 0 }
    } else {
        0
    };
    entry(Some(run_selected), exec, c_api::interrupt_rng(), caller);
}

/// The routing, testable without X4's thread data and thunk (C's npc_exec_entry): the script RNG's scope
/// encloses it all; only the diagnostics bit enters the observers.
pub fn entry(selected: ExecFn, exec: Opaque, rng: Address, caller: u64) {
    let frame = FrameScope(Cell::new([0; 264]));
    let scoped = c_api::scope_enter(&frame, exec, rng);
    if scoped == 0 && script_cuts::on(script_cuts::DICE) {
        if c_api::boot_options() & OPTION_NPC_DIAG != 0 {
            c_api::observers_around(selected, exec, rng, caller);
        } else {
            c_api::exec_call(selected, exec);
        }
        return;
    }
    guard::finally_flow(
        || {
            if c_api::boot_options() & OPTION_NPC_DIAG != 0 {
                c_api::observers_around(selected, exec, rng, caller);
            } else {
                c_api::exec_call(selected, exec);
            }
            Flow::Done(())
        },
        |abnormal| c_api::scope_leave(&frame, scoped, rng, abnormal),
    );
}

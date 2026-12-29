//! The crash line: "[X4LAN] NATIVE_GATE <label> tick= code= at= access= data= thread= <registers> pilot=
//! chain=", ended by CR LF (C's crash_note_text_as).
use x4::guard::{self, ExceptionInfo, Filter, FrameWalk};
use x4::{Address, Ordering, Register, Row, gate, os};

use super::c_api;
use super::state::STATE;
use super::types::{CHAIN, FRAME_ROOM, WHERE_BYTES};
use super::where_write;

/// The line for `info` under `label` into `row`: code, place, registers, pilot stage and chain.
pub fn text_as(label: &str, info: &ExceptionInfo, row: &mut Row<'_>) {
    let thread = os::thread_id();
    let mut place = [0u8; WHERE_BYTES];
    where_write::at(info.address(), &mut place);
    row.word("[X4LAN]").word("NATIVE_GATE").word(label);
    row.u64("tick", gate::tick());
    row.hex_digits("code", info.code(), 8);
    row.chars("at", &place);
    row.u64("access", if info.parameter_count() > 0 { info.parameter(0) as u64 } else { 0 });
    row.hex_u64("data", if info.parameter_count() > 1 { info.parameter(1) as u64 } else { 0 });
    row.text("thread", thread_name(thread));
    row.hex_u64("rax", info.register(Register::Rax));
    row.hex_u64("rbx", info.register(Register::Rbx));
    row.hex_u64("rcx", info.register(Register::Rcx));
    row.hex_u64("rdx", info.register(Register::Rdx));
    row.hex_u64("rsi", info.register(Register::Rsi));
    row.hex_u64("rdi", info.register(Register::Rdi));
    row.hex_u64("r8", info.register(Register::R8));
    row.hex_u64("r9", info.register(Register::R9));
    row.hex_u64("rsp", info.register(Register::Rsp));
    row.hex_u64("rbp", info.register(Register::Rbp));
    row.hex_u64("r10", info.register(Register::R10));
    row.hex_u64("r11", info.register(Register::R11));
    row.hex_u64("r12", info.register(Register::R12));
    row.hex_u64("r13", info.register(Register::R13));
    row.hex_u64("r14", info.register(Register::R14));
    row.hex_u64("r15", info.register(Register::R15));
    let of_data = info.parameter_count() > 1;
    row.text("mem", if of_data { os::memory_state(Address::new(info.parameter(1))) } else { "-" });
    row.ctext("pilot", c_api::pilot_stage());
    chain_write(info, row);
    if row.has_room(2) {
        row.append_text("\r\n");
    }
}

/// Which thread asked: X4's frame thread, the gate's main thread, or another.
fn thread_name(thread: u32) -> &'static str {
    if thread == gate::frame_thread() {
        "frame"
    } else if thread == c_api::main_thread() {
        "main"
    } else {
        "other"
    }
}

/// "chain=" and the places of the frames, each while a long one still fits.
fn chain_write(info: &ExceptionInfo, row: &mut Row<'_>) {
    row.key("chain");
    let mut walk = info.frames();
    let mut place = [0u8; WHERE_BYTES];
    let mut frame = 0;
    while frame < CHAIN && row.has_room(FRAME_ROOM) && walk.rip() != 0 {
        where_write::at(Address::new(walk.rip() as usize), &mut place);
        row.append_text(if frame != 0 { ">" } else { "" });
        row.append_chars(&place);
        if !step_guarded(&mut walk) {
            break;
        }
        frame += 1;
    }
}

/// One frame up under a guard; false when the step failed or faulted (where C's unguarded walk would fault).
fn step_guarded(walk: &mut FrameWalk) -> bool {
    // A context that no longer matches the stack (a test's saved one, a corrupt stack) can hand Windows' unwinder a
    // wild stack pointer. Meanwhile this thread is the walking one: its own fault writes no first-chance line and
    // uses no budget (first_chance_filter::run).
    let me = os::thread_id().cast_signed();
    let outer = STATE.walking.swap(me, Ordering::SeqCst);
    let stepped = guard::catch(Filter::AccessViolation, || walk.step()).unwrap_or(false);
    STATE.walking.store(outer, Ordering::SeqCst);
    stepped
}

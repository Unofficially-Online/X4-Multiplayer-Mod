//! Crash note: one line in the gate's log when X4 crashes, and the shared file the gate's watches write to.
//! Armed, X4's last-chance filter first writes a CRASH line (code, place, registers, call chain, tick,
//! thread), then X4's own crash handling runs; a vectored handler adds first-chance lines with budgets; the
//! process end adds an EXIT_NOTE line. No heap: each line is built in a state buffer, the file is appended.
//! Turn on: native_gate_crash_note, on in every session (the probe arms it with gate.crash_note).
//! History: docs/native/history/crash_note.md
mod c_api;
mod crash_filter;
mod exit_write;
mod first_chance_filter;
mod line_write;
mod lua_export;
mod note_arm;
pub(crate) mod note_aside;
pub(crate) mod note_write;
mod state;
mod teardown_find;
mod types;
mod where_write;

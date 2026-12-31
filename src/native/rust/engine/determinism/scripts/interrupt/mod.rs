//! Interrupt: hooks on X4's AI interrupt runs (ExecState's run-range function, patched to our thunk) and its
//! script event handler (AIScriptContext::HandleScriptEvent, its vtable entry swapped), and their INTERRUPT rows.
//! The keyed script RNG opens its scope around both; the NPC pilot, the registry origin and the NPC trigger
//! observers nest inside; fixture actors get one row per run; keyed fixture runs seed the thread's RNG word per
//! actor, tick and run. X4 decides as before.
//! C: determinism/scripts/interrupt.h (its parts interrupt_faults, interrupt_origin, interrupt_step and
//! npc/nested_action stay where they are); card RESHAPE/inventory/port/cards/determinism-scripts-interrupt.md.
mod c_api;
mod entry_install;
mod event_observe;
mod lua_export;
mod range_observe;
mod sample_begin;
mod state;
mod types;

pub(crate) use event_observe::hand_to_script;

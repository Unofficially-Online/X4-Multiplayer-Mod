//! The audited core of the gate's Rust (docs/NATIVE-RUST.md).
//!
//! Every `unsafe` line of the gate's Rust lives in this crate. Modules are safe Rust on top of it: they reach X4's
//! memory, X4's functions, code patches, Windows and the C gate only through the functions here.
//! Rules this crate keeps for everyone:
//! - X4 memory is read through the gate's one guarded read (`mem`), never by a plain dereference, except where
//!   X4 itself just handed us the object (documented per function).
//! - X4 functions are called at the addresses the facts name, with the Windows x64 C ABI (`call`).
//! - Code is changed only through `patch`: compare-and-swap of aligned 16-byte blocks, and the plain protected
//!   write (`patch::write_code`) only where the C module made one.
//! - Module state is one struct of `Cell<T>` fields (C's plain statics, same layout) and atomics where C used
//!   Interlocked*; never a reference into it.
//! - Floating point follows C's rules: no fast-math, no FMA contraction, SSE2 only (`float`).
#![no_std]
// X4 addresses are values here: a function taking one is safe because it reads through the gate's guard or keeps a
// contract documented at it (a C prototype's, a fact's pin). That set of functions is the audited boundary.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

pub mod address;
pub mod ahead;
pub mod bridge;
pub mod c;
pub mod call;
pub mod crt;
pub mod crypto;
pub mod exports;
pub mod facts;
pub mod ffi;
pub mod float;
pub mod gate;
#[rustfmt::skip] // x4gen's generator output, byte for byte (x4_facts.py --check)
pub mod generated;
pub mod global;
pub mod guard;
pub mod guard_small;
pub mod handle;
pub mod heap_search;
pub mod hook;
pub mod image;
pub mod lanes;
pub mod lockstep;
pub mod lua;
pub mod math;
pub mod mem;
pub mod module;
pub mod net;
pub mod os;
pub mod own;
pub mod own_trim;
pub mod patch;
pub mod perf_hooks;
#[cfg(not(windows))]
pub(crate) mod platform;
pub mod register;
pub mod registry;
pub mod require;
pub mod row;
pub mod script_cuts;
pub mod selftest;
pub mod stack;
pub mod state;
pub mod sync;
pub mod thread;
pub mod thunk;
pub mod tls;
pub mod v3_probe;
pub mod wall;

pub use address::Address;
/// Atomics for the state C changes with Interlocked* (`volatile LONG` = AtomicI32, `volatile LONG64` = AtomicI64).
pub use core::sync::atomic::{AtomicI32, AtomicI64, AtomicU8, AtomicU32, AtomicU64, Ordering};
pub use generated as data;
pub use generated::Component;
pub use global::{Cell, Global};
pub use module::Needs;
pub use own::{GrowCells, OwnCells, OwnTable, RunTable};
pub use register::Register;
pub use require::{PinBuffer, pin_ok, require};
pub use row::Row;
pub use state::{CText, FixedList, Flag};
pub use tls::ThreadLocal;

/// A C `int`.
pub type CInt = core::ffi::c_int;
/// An untyped pointer as C passes it (X4 objects arrive so from X4 and from the C gate).
pub type Ptr = *mut core::ffi::c_void;

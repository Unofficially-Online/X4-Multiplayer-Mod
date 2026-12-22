//! The gate's engine in Rust: every ported module, at the path of its C twin under src/native/engine
//! (docs/NATIVE-RUST.md). Safe Rust only: every X4 address, pointer, patch and unsafe line lives in the core crate
//! `x4`. While a module's C twin exists, its `c_api.rs` is the one file that maps C names onto it.
#![no_std]
#![forbid(unsafe_code)]
// Every item, private ones included, has a doc comment: one line saying what it does (RESHAPE\PORT.md 2.1).
#![deny(missing_docs, clippy::missing_docs_in_private_items)]

// The #[test] binary links without C: stand-ins for the core's C imports (RESHAPE/state/rust-tests.md).
#[cfg(test)]
extern crate cstubs;

/// Win32 fixed-width 32-bit `LONG` and `DWORD`/`ULONG` aliases that preserve the `c_long`/`c_ulong`
/// spelling expected by `tools/dev/rust_shell.py`: on Windows (LLP64) they are `core::ffi::c_long`
/// (`i32`) and `core::ffi::c_ulong` (`u32`); on LP64 Linux they are `i32` and `u32`, matching
/// `gate_platform.h` (`typedef int32_t LONG; typedef uint32_t DWORD;`) and `x4::c::CField<i32>`.
pub(crate) mod win_ffi {
    /// Win32 `LONG`: 32-bit signed (`core::ffi::c_long` on Windows LLP64, `i32` on Linux LP64).
    #[cfg(windows)]
    #[allow(non_camel_case_types)]
    pub type c_long = ::core::ffi::c_long;

    /// Win32 `LONG`: 32-bit signed (`core::ffi::c_long` on Windows LLP64, `i32` on Linux LP64).
    #[cfg(not(windows))]
    #[allow(non_camel_case_types)]
    pub type c_long = i32;

    /// Win32 `DWORD`/`ULONG`: 32-bit unsigned (`core::ffi::c_ulong` on Windows LLP64, `u32` on Linux LP64).
    #[cfg(windows)]
    #[allow(non_camel_case_types)]
    pub type c_ulong = ::core::ffi::c_ulong;

    /// Win32 `DWORD`/`ULONG`: 32-bit unsigned (`core::ffi::c_ulong` on Windows LLP64, `u32` on Linux LP64).
    #[cfg(not(windows))]
    #[allow(non_camel_case_types)]
    pub type c_ulong = u32;
}

// `core` is the gate core folder; Rust's own core library is `::core` in this file.
pub mod core;
pub mod determinism;
pub mod diagnostics;
pub mod perf;
pub mod players;
pub mod presentation;
pub mod session;
pub mod x4;

# Native Linux Port Audit, Compatibility Plan & Cross-OS Determinism Blueprint

**Status:** Engineering Audit & Architecture Blueprint  
**Scope:** Full repository audit of existing Linux/Proton infrastructure, concrete porting gaps for True Native Linux ELF64 (`libx4lan_gate_64.so`), `perf_engine` 20-module Linux portability audit, Cross-OS (`Windows ↔ Linux`) determinism proof, and phased roadmap.

---

## Executive Summary: The Two-Track Reality

An audit of this repository reveals two critical facts that govern any Linux engineering decision:

1. **Linux support is NOT starting from scratch — huge pieces of BOTH Proton and Native Linux already exist in-tree.**
   - **Track 1 (Linux via Steam Proton)** is already implemented and packaged (`src/lockstep/launcher/linuxplat.py`, `tools/linux/{install.sh,uninstall.sh,x4-online}`, `tools/make_linux_package.py`, `docs/LINUX-PROTON.md`). It ships the exact byte-for-byte Windows release kit (`x4lan_gate_64.dll` + `perf_engine`), runs `X4.exe` under Proton 11+, and already matches Windows bit-for-bit.
   - **Track 2 (True Native Linux ELF64)** already has:
     - A 2,187-line `no_std` Linux platform layer inside the Rust core (`src/native/rust/x4/src/platform/{win32.rs,libc.rs,crt.rs,sha256.rs,selftest.rs}`), complete with futex synchronization, `/proc/self/maps` virtual memory, BSD-backed Winsock, MSVC-identical `qsort_s`/`bsearch_s`, and `luaopen_x4lan_gate` self-test.
     - A production-tested Linux `LD_PRELOAD` math library (`libx4mp_portable_math.so`, C and standalone Rust `src/native/rust/portable_math_preload.rs`) interposing all 28 Linux `libm` transcendental symbols plus the 2 decimal readers and all 1,185 `RCPSS`/`RSQRTSS` sites.
     - A frozen C native Linux gate (`src/native/engine/linux/gate_linux.c`, 74 module headers, built by `tools/dev/build_native_gate_linux.py`) validated up to 42,000 ticks in Linux-to-Linux rolling comparisons (`docs/LINUX-VALIDATION.md`).
     - **18 of 20 `perf_engine` modules** (`#![no_std]`, `#![forbid(unsafe_code)]`) already 100% OS-agnostic and ready to compile for `x86_64-unknown-linux-gnu` today.

2. **Honest Cross-Play Verdict: Only Track 1 (Proton) delivers Windows ↔ Linux cross-play against stock X4.**
   - As statically proven in `reports/LOCKSTEP-CROSSPLATFORM-FP-INVENTORY-20261029.txt`, stock Windows `X4.exe` (MSVC 14.29, `/fp:fast`-style optimizations) and native Linux `X4` ELF64 (GCC 14.2, strict IEEE-754 + `-fmath-errno`) diverge in **Class C compiler FP code generation across ~3,000 simulation functions** (≥438 constant-division reciprocal substitutions, reassociation, factoring, f32-vs-f64 widening, ~870 NaN-blind compares, plus MSVC vs. Itanium C++ struct/vtable layouts).
   - `libx4mp_portable_math.so` + `portable_decimal` + `exact_reciprocal` completely solve cross-OS math libraries (Classes M, P, A, D, E), which is **mandatory for Linux ↔ Linux lockstep across different CPUs and glibc versions**, but cannot override compiler-inlined FP rewrites inside 3,000 stock X4 functions.

| Dimension | Track 1: Linux via Proton (`X4.exe`) | Track 2: True Native Linux (`X4` ELF64 + `libx4lan_gate_64.so`) |
|---|---|---|
| **Game Binary** | Windows PE64 `X4.exe` via Steam Proton 11+ | Native Linux ELF64 `X4` (`ET_EXEC`, base `0x400000`, GCC 14.2) |
| **Gate Library** | Existing `x4lan_gate_64.dll` (zero port needed) | New `libx4lan_gate_64.so` (SysV AMD64 ABI + ELF64 build table) |
| **Windows ↔ Linux Cross-Play** | **100% Bit-Identical (Supported Today)** | **Not possible against stock `X4.exe`** (Class C compiler FP divergence) |
| **Linux ↔ Linux / Dedicated Server** | Supported (~25% Proton CPU overhead) | **Native 0% Wine overhead** (ideal for dedicated/headless servers & Linux-only play) |
| **Feature Parity (UI Replay, On-Foot, Hot-Join, SETA, 60 Hz `perf_engine`)** | **100% Parity Immediately** | Frozen C gate has simulation subset only; full parity requires porting ~200+ hooks to SysV/Itanium |
| **Effort to Ship** | **~1–1.5 weeks** (hardware/Deck QA + polish) | **~1 week** for `perf_engine`/`x4` Linux compile; **~4–6 weeks** for headless/core `.so`; **~12–16 weeks** for full playable client |

---

## 1. Repository Audit: What Linux/POSIX Support ALREADY Exists

### 1.1 Component Readiness Matrix

| Subsystem | Key Files | Current Linux Status | Notes / Gaps |
|---|---|---|---|
| **Proton Launcher & Installer** | `src/lockstep/launcher/linuxplat.py`, `src/lockstep/launcher/__init__.py`, `tools/make_linux_package.py`, `tools/linux/{install.sh,uninstall.sh,x4-online}`, `docs/LINUX-PROTON.md` | **Built & Packaged** | Handles native/Flatpak/snap Steam, Proton discovery, `/proc` process lists, Wayland/X11 clipboards, reproducible `.tar.gz`/`.run`. Needs live player-PC & Steam Deck QA. |
| **Wine/CrossOver Adapter** | `src/lockstep/launcher/wineplat.py`, `docs/MAC-CROSSOVER.md` | **Built** | Replaces PowerShell/tasklist/netsh via Win32 Toolhelp32/PEB APIs inside Wine bottles. |
| **Portable Math Preload (`libx4mp_portable_math.so`)** | `src/native/portable_math/preload/x4mp_portable_math.c`, `src/native/rust/portable_math_preload.rs`, `tools/dev/build_portable_math_preload.py`, `src/native/rust/engine/determinism/float/portable_math/shared/{mod.rs,decimal_round.rs}` | **Production Ready (C & Rust)** | Interposes all 28 Linux `libm` transcendental imports (2,276 PLT + 13 `GLOB_DAT` slots), plus `X4MP_PORTABLE_DECIMAL=1` (2 readers) & `X4MP_EXACT_RECIPROCAL=1` (1,185 sites). Compiles cleanly for `x86_64-linux-gnu.2.17` & `x86_64-unknown-linux-gnu`. |
| **Frozen C Linux Gate (`x4lan_gate.so`)** | `src/native/engine/linux/{gate_linux.c,gate_platform.h,gate_sites.h,gate_*.h}` (74 headers), `src/native/engine/x4/{builds_linux.h,tls.h}`, `tools/dev/build_native_gate_linux.py`, `tools/dev/linux_gate_live.py`, `docs/LINUX-VALIDATION.md` | **Frozen (X4 9.00 build 611726 only)** | Proved 42,000-tick Linux-Linux rolling sync. Includes `SIGSEGV`/`SIGBUS` fast `gate_fetch_copy`, `mprotect` CAS patching, `fs:[0]` static TLS. No player input, UI replay, hot-join, SETA, 634655 support, or Rust/60 Hz `perf_engine`. |
| **Rust Core (`x4`) Linux Platform Layer** | `src/native/rust/x4/src/platform/{mod.rs,win32.rs,libc.rs,crt.rs,sha256.rs,selftest.rs}` | **~75% Implemented (2,187 LOC)** | Implements futex threads/events/semaphores/timers/CS/SRW, `pthread_key` TLS, `/proc/self/maps` Virtual* APIs, `process_vm_readv`/`/proc/self/mem`, `dl_iterate_phdr`/`dlsym`, pure-Rust SHA-256 + `getrandom` BCrypt, BSD Winsock, MSVC-exact `qsort_s`/`bsearch_s`, `x4_linux_selftest`. Several stubs remain (see §2.1). |
| **Rust `engine` Crate** | `src/native/rust/modules.txt` (303 total: **204 Rust, 99 C**) | **Windows-only build/RVAs** | Safe Rust logic is mostly portable, but depends on Windows 9.00 RVAs (`x4/src/generated.rs`), Win64 hook macros (`hook.rs`), and 99 remaining C headers. |
| **Rust `gate` Staticlib** | `src/native/rust/gate/src/lib.rs`, `tools/dev/build_native_gate.py` | **Windows-only target** | Hardcodes `x86_64-pc-windows-msvc`, `int 0x29` panic handler, and unconditional `_fltused`. |
| **Rust `perf_engine` Crate** | `src/native/rust/perf_engine/src/**` (**20 modules**, 21 w/ in-flight `split_attention`) | **90% Linux-Ready (18/20 pure)** | `#![no_std]`, `#![forbid(unsafe_code)]`. Only `load_fast/patch_hook.rs` (PE64 IAT + `FindFirstFileW`) and `x4::thread` backing `affinity_pages` need Linux counterparts (see §3). |
| **Python Relay, Resync & Master** | `tools/dev/native_gate_relay.py`, `tools/dev/resync_fast_pack.py`, `tools/dev/native_gate_crypto.py`, `src/lockstep/launcher/milestone.py`, `src/lockstep/master/` | **100% POSIX/Linux Ready** | Pure Python; `build_native_gate_linux.py` already builds `libx4mp_wire_crypto.so` for Linux relays. `resync_fast_pack.py` emits cross-OS deterministic RFC-1952 gzip (`MTIME=0, OS=0xff`). |

### 1.2 Historical Linux Git Branches (Read-Only Inventory)

The repository preserves 17 Linux/Proton development branches capturing prior research and prototypes:
- **Proton track:** `contrib/ferrite-proton-1`, `contrib/ferrite-proton-2`, `contrib/ferrite-proton-2-proof`, `contrib/ferrite-steamplay-flake`, `contrib/ferrite-vpsproton`, `proton-2-first` (merged into `linuxplat.py` and `tools/make_linux_package.py`).
- **Native Linux gate & mapping track:** `contrib/ferrite-linux-1`, `contrib/ferrite-linux-catchup`, `contrib/ferrite-linux-dup-test`, `contrib/ferrite-linux-gate`, `contrib/ferrite-linux-people`, `contrib/ferrite-lockstep-linux`, `remotes/origin/contrib/astra-linux-hook-map`, `remotes/origin/contrib/ferrite-linux-client`, `remotes/origin/contrib/ferrite-linux-preload`, `remotes/origin/contrib/ferrite-linux-server`.

---

## 2. Concrete Porting Gaps for Native Linux ELF64 (`libx4lan_gate_64.so`)

### 2.1 OS, Threading, Memory, Signals & Concrete Bugs in `x4` / `gate`

While `src/native/rust/x4/src/platform/win32.rs` already translates most Win32 primitives onto Linux syscalls, the audit identified **3 immediate bugs** and **8 concrete missing capabilities**:

#### Immediate Bugs / Compile Blockers
1. **Missing `PF_COMPARE_EXCHANGE128` (`14`) in `platform/win32.rs:886-903`:** `x4::os::cpu_has_cmpxchg16b()` passes `PF_COMPARE_EXCHANGE128 = 14` (`os.rs:402`), which falls through to `_ => false` in `IsProcessorFeaturePresent`. Must add `14 => one.ecx & (1 << 13) != 0` (`CPUID.01H:ECX.CMPXCHG16B[bit 13]`), or every 16-byte CAS code patch refuses to arm on Linux.
2. **LP64 `c_long` mismatch in `x4/src/math.rs:53,65`:** `lrint(x: f64) -> i32` and `lrintf(x: f32) -> i32` assume Win64 32-bit `long`. On Linux x86-64 (LP64), `libc` `lrint`/`lrintf` return 64-bit `c_long` (`i64`). Must type as `core::ffi::c_long` (with explicit checked conversion).
3. **Windows-only panic handler and `_fltused` in `gate/src/lib.rs:154-164`:** `#[panic_handler]` executes `int 0x29` (Win32 `__fastfail`), and `pub static _fltused: i32 = 0` is emitted unconditionally. Guard `int 0x29` with `#[cfg(windows)]`, add `#[cfg(not(windows))]` calling `libc::abort()` (or `ud2`, matching `portable_math_preload.rs:57-60`), and gate `_fltused` behind `#[cfg(target_env = "msvc")]`.

#### Missing OS / Runtime Primitives for Native Linux
| Area | Current Behavior on `#[cfg(not(windows))]` | Required Linux Implementation |
|---|---|---|
| **L3 / Dual-CCD & Hybrid Topology** (`x4/src/thread.rs:228-267`, `win32.rs:849`) | `query_l3_cache_masks` returns `0`; `GetLogicalProcessorInformationEx` returns `ERROR_CALL_NOT_IMPLEMENTED`. | Parse `/sys/devices/system/cpu/cpu*/cache/index3/shared_cpu_list` (or `shared_cpu_map`) into unique 64-bit group-0 L3 masks (AMD Dual-CCD 7950X/7950X3D/9950X3D). Optionally read `topology/core_cpus_list` (SMT siblings) and `cpu_capacity` / `cpufreq/cpuinfo_max_freq` for Intel hybrid P+E `EfficiencyClass`. |
| **Thread Affinity & Priority** (`x4/src/thread.rs:270-287`, `win32.rs:336-342`) | `set_current_thread_affinity` returns `false`; `SetThreadPriority` & `SetThreadIdealProcessor` are no-ops. | Add `sched_setaffinity(pid: c_int, size: usize, mask: *const u64) -> c_int` to `platform/libc.rs` and call `sched_setaffinity(0, 8, &mask)` in `set_current_thread_affinity` (or `pthread_setaffinity_np`). Map `PRIORITY_ABOVE_NORMAL` to `setpriority(PRIO_PROCESS, tid, -5)` (fail-soft if unprivileged). |
| **Fast Guarded Reads** (`x4/src/guard.rs:68-155`) | `copy()` falls back to `ReadProcessMemory` → `SYS_PROCESS_VM_READV` (~106 µs/call; measured +47 ms/frame in `Region::Move` in `reports/LOCKSTEP-LINUX-PORT-PLAN-20261030.txt`). | Port `gate_platform.h:311-462`'s proven `SIGSEGV`/`SIGBUS` `SA_SIGINFO | SA_ONSTACK` handler that rewrites `ucontext_t.uc_mcontext.gregs[REG_RIP]` from `x4_guard_fault_point` to `x4_guard_recovery_point` (note: `guard.rs:68-83` **already has** the SysV `naked_asm` `copy_raw`!). Keep `process_vm_readv` as fallback if a third-party signal handler overwrites ours. |
| **Structured Exception Handling (`__try`/`__except`/`__finally`)** (`x4/src/guard.rs:570-795`) | Delegates to C bridge `x4c_try` / `x4c_try_finally` (MSVC/MinGW SEH). | Implement a thread-local `sigjmp_buf` recovery stack paired with the `SIGSEGV`/`SIGBUS` handler for `Filter::AccessViolation`/`Any`, and user-space `siglongjmp` dispatch for `guard::raise(code)` / `Filter::Code(code)`. |
| **X4 Per-Thread Static TLS** (`x4/src/tls.rs:218-302`) | `teb()` and `static_block()` return `Address::new(0)`; `x4_block()`, `random_word()`, and `set_random_word()` all fail on Linux. | Read Linux x86-64 thread pointer `mov %fs:0, reg` and index X4's pinned static TLS offsets already documented in `src/native/engine/x4/tls.h`: `GATE_TLS_LINUX_RNG = -0x2720`, `TIME = -0x2728`, `PREVIOUS_TIME = -0x2628`, `VIEW = -0x2620`. (`ThreadLocal<T>` already works via `pthread_key_create`!) |
| **Stop-the-World Thread Freeze & MXCSR Sync** (`x4/src/patch/freeze.rs`, `win32.rs:324-334`) | `SuspendThread`, `GetThreadContext`, `SetThreadContext` return `ERROR_CALL_NOT_IMPLEMENTED`; `NtGetNextThread` missing. | Enumerate `/proc/self/task` TIDs (`SYS_GETDENTS64`, already implemented in `CreateToolhelp32Snapshot` at `win32.rs:1848`), send `tgkill(pid, tid, SIGUSR2)`, park target threads on an atomic futex barrier inside the signal handler, and read/write `ucontext_t->uc_mcontext.fpregs->mxcsr` from the signal context before releasing the barrier. |
| **Shared Memory (`core/cpu_home`)** (`win32.rs:1565-1584`) | `CreateFileMappingW` / `MapViewOfFile` return `ERROR_CALL_NOT_IMPLEMENTED`. | Back named mappings with `shm_open` (or `/dev/shm/x4mp_<name>`) + `ftruncate` + `mmap(MAP_SHARED)`. |
| **Stack Unwinding & Crash Diagnostics** (`win32.rs:640-699`) | `AddVectoredExceptionHandler`, `RtlCaptureStackBackTrace`, `RtlLookupFunctionEntry`, `RtlVirtualUnwind` return null/0. | Use `sigaction` crash handler + `_Unwind_Backtrace` / libunwind or DWARF `.eh_frame` cursor for `FrameWalk` and `crash_note`. |
| **Storage Seek Penalty & Input/Window APIs** (`win32.rs:1289-1310, 1833`) | `DeviceIoControl`, `GetAsyncKeyState`, `GetForegroundWindow`, `MapVirtualKeyW`, `VkKeyScanW` return error/0/-1. | Read `/sys/block/<dev>/queue/rotational` for SSD detection; hook X4's SDL2 / X11 / Wayland event queue for player input & foreground focus checks. |

---

### 2.2 ABI & Trampoline Layer: Win64 MSVC vs. System V AMD64 (`x4/src/hook.rs`)

This is a **first-order architectural boundary** separating Windows `X4.exe` from Native Linux `X4`:

| ABI Property | Windows x64 (MSVC `X4.exe`) | Native Linux x86-64 (GCC `X4` ELF64) |
|---|---|---|
| **Integer / Pointer Arg Registers** | `rcx, rdx, r8, r9` (4 regs; `this` in `rcx`) | `rdi, rsi, rdx, rcx, r8, r9` (6 regs; `this` in `rdi`) |
| **Float / SIMD Arg Registers** | `xmm0..xmm3` (positional, shared with int slots); `__m128` passed by reference | `xmm0..xmm7` (independent of integer slots); `__m128` passed by value in XMM |
| **Shadow Space & Red Zone** | Mandatory 32-byte caller shadow space; no red zone | No shadow space; **128-byte red zone below `rsp`** (trampolines MUST drop `rsp` by `>= 144` bytes — see `XRCP_LINUX_DROP` in `x4mp_portable_math.c:210`) |
| **Callee-Saved GPRs** | `rbx, rbp, rdi, rsi, r12..r15` (+ `xmm6..xmm15`) | `rbx, rbp, r12..r15` (`rdi`, `rsi`, and ALL `xmm0..xmm15` are volatile!) |
| **Unwind Metadata** | PE `.pdata` / `.seh_proc` / `RtlAddFunctionTable` | ELF `.eh_frame` / DWARF `.cfi_*` directives |

**Concrete traps audited in `src/native/rust/x4/src/hook.rs`:**
- `return_address_hook!` (`hook.rs:176-188, 343-354`): For `N = 0..3`, unconditionally emits Win64 `mov rcx/rdx/r8/r9, [rsp]` without `#[cfg(windows)]`! On Linux SysV, `N = 0..5` must emit `mov rdi/rsi/rdx/rcx/r8/r9, [rsp]` (note: if any prior arg is float, integer arg slot count differs from total arg count — macro needs integer-arg-index awareness on SysV!).
- `return_address_hook!` for `N = 4..10` (`hook.rs:275-339`) and `rbx_entry!` (`hook.rs:448-497`): Already emit a deliberate `ud2` trap (`@refuse`) on `#[cfg(not(windows))]`. Must be replaced with SysV framed stubs (`sub rsp, ...` without 32-byte shadow space, `.cfi_startproc`/`.cfi_def_cfa_offset`, forwarding stack args starting at arg 7).
- `vtable_router!` (`hook.rs:409-431`): Hardcodes `cmp rcx, qword ptr [rip + ...]` (Win64 `this`). Must use `cmp rdi, ...` under `#[cfg(not(windows))]`.
- `register_note!` (`hook.rs:512-528`): Captures MSVC-specific live register assignments (`rdi`, `r12` at specific call sites); every invocation must be verified against GCC 14.2 register allocation.

---

### 2.3 Image Format, ELF64 Build Table & Struct/Vtable Layout

- **PE64 vs. ELF64 Binary Metadata:**
  - Windows `X4.exe` 9.00 (611726) is PE64 (`55,412,768` B, SHA `19750a65...6891`, image base `0x140000000`, `.pdata` unwind table, MSVC RTTI). `tools/dev/x4_build_table.py` maps 9.00 RVAs to hotfixes (e.g. `634655`) automatically via `.pdata`, RTTI, and SHA-256 pin proofs into `src/native/engine/x4/build_table.h`.
  - Native Linux `X4` 9.00 (611726) is ELF64 `ET_EXEC` (`60,459,280` B, SHA `113f73d7...045f20`, GNU build ID `77cf7ac0...b711d`, fixed base `0x400000`, `.text` at `0x656000..0x2c730a9`, GCC 14.2, Itanium C++ ABI RTTI `_ZTI*`/`_ZTV*`).
  - `src/native/engine/x4/builds_linux.h` currently uses identity macros (`#define x4_rva(rva) ((size_t)(rva))`), pinning only build 611726 in `linux/gate_sites.h`.
- **Pervasive Struct & Vtable Offset Divergence (MSVC vs. Itanium ABI + `libstdc++` vs. MSVC STL):**
  - Concrete verified examples from `src/native/engine/linux/gate_sites.h` and `reports/`:
    - `U::Region::Move` / `U::Ship::Move` / `U::Sector::Move` vtable slot: Linux `+0x1558` vs. Windows `+0x1510`.
    - `PathingManager` batch budget: Linux `+0x3a8` vs. Windows `+0x218`.
    - `PeriodicAttentionRefresh` next-due offset: Linux `+0x2d8` vs. Windows `+0x2e0`.
    - `U::Universe` player pointer: Linux `+0x238` vs. Windows `+0x230`.
    - `Jolt::SphereShape` radius: Linux `+0x2c` vs. Windows `+0x30`.
    - `std::deque` (`Spline` requests) and `std::map` (`ImportMap`, `LoadoutOrder`) use `libstdc++` layouts on Linux instead of MSVC STL.
  - **Consequence:** A single RVA translation table (`x4_build_table.py`) can map Linux `611726 -> 634655+` automatically once extended for ELF64/Itanium RTTI/DWARF `.eh_frame`, **but `x4/src/generated.rs` MUST maintain a Linux fact table (`#[cfg(target_os = "linux")]`) separate from the Windows 9.00 fact table** for struct offsets, vtable slots, and pinned byte hashes.
- **Lua Runtime Loading (Already Cleaner on Linux):**
  - Windows X4 loads LuaJIT from `lua51_64.dll`; Linux X4 links LuaJIT directly into the `X4` ELF executable and exports `lua_*` symbols dynamically. Both `x4/src/platform/win32.rs:1063` (`GetModuleHandle("lua51")` → main executable base) and `selftest.rs:342` (`dlsym(RTLD_DEFAULT, ...)`) already handle this cleanly.

---

### 2.4 Build System & Packaging Gaps

- `tools/dev/build_native_gate.py` hardcodes:
  - `RUST_TARGET = 'x86_64-pc-windows-msvc'` (line 132) → produces `x4mp_gate.lib`
  - `zig cc -target x86_64-windows-gnu ... -lbcrypt -lws2_32 -o x4lan_gate_64.dll` (lines 283, 320–323)
  - Test fixtures building `lua51_64.dll` and `.exe` test runners.
- `tools/dev/build_native_gate_linux.py` builds only the frozen C `gate_linux.c` (`-target x86_64-linux-gnu.2.17 -ldl -lpthread -o x4lan_gate.so`) and `libx4mp_wire_crypto.so` — it does **not** invoke Cargo or link `x4` / `engine` / `perf_engine`.
- **Required unification for Track 2:** Add `--target linux` to `build_native_gate.py` (or extend `build_native_gate_linux.py`):
  1. `cargo build --locked -p gate --target x86_64-unknown-linux-gnu --release` with `RUSTFLAGS="-C target-feature=-fma"` → `libx4mp_gate.a`.
  2. Link with `zig cc -target x86_64-linux-gnu.2.17 -shared -fPIC -fvisibility=hidden -mcx16 -ffp-contract=off` + `libx4mp_gate.a` + Monocypher + `-ldl -lpthread -lm` → `libx4lan_gate_64.so` (and link/bundle `libx4mp_portable_math.so` for `LD_PRELOAD`).

---

### 2.5 Launcher, Single-Instance Lock & Parallel Boot (`src/lockstep/launcher/`)

| File | Windows Mechanism | Track 1 (Proton) Status | Track 2 (Native Linux) Requirement |
|---|---|---|---|
| `instance.py` | Closes X4's `EGOSOFT_X4_INSTANCE` kernel mutant via `NtQuerySystemInformation` + `DuplicateHandle(DUPLICATE_CLOSE_SOURCE)` for parallel local boot (`parallel_boot=True`). | Stubbed to `0` (`linuxplat.py:665`); Proton runs 1 X4 per prefix. | Native Linux X4 uses a POSIX lockfile/IPC in `$HOME`/`/tmp` (or XDG profile); `tools/dev/linux_gate_live.py` **already runs 2 parallel Native Linux X4 instances** cleanly via `bwrap` private `HOME`/`XDG` mounts (`docs/LINUX-VALIDATION.md`). |
| `session.py` | `x4_running()` invokes Windows `tasklist`; `client_command()` launches `X4.exe`. | Overridden cleanly by `linuxplat.py` (`/proc/<pid>/cmdline` + Proton `_v2-entry-point`). | Add `X4ONLINE_PLATFORM=linux-native` mode in `linuxplat.py`: detect native `X4` ELF binary (no `X4.exe`), launch directly (or inside Steam Linux Runtime / `bwrap`) with `LD_PRELOAD=libx4mp_portable_math.so` + `X4MP_PORTABLE_DECIMAL=1` + `X4MP_EXACT_RECIPROCAL=1`. |
| `milestone.py`, `resync_fast_pack.py`, `native_gate_relay.py`, `src/lockstep/master/` | Pure Python (XML/gzip/UDP/TCP). | **100% POSIX-ready** (zero changes needed). | **100% POSIX-ready** (zero changes needed). `resync_fast_pack.py` explicitly sets RFC-1952 `MTIME=0, OS=0xff` for cross-OS byte-identical compressed saves. |

---

## 3. Complete `perf_engine` Linux Portability Audit (All 20 Modules)

`src/native/rust/perf_engine` is `#![no_std]` and `#![forbid(unsafe_code)]`, with zero external crate dependencies beyond `x4`.

### 3.1 Floating-Point & Architecture Purity Verification

A complete scan of every `.rs` file in `src/native/rust/perf_engine/src/` confirms:
- **Zero `unsafe` blocks** (`#![forbid(unsafe_code)]`).
- **Zero `core::arch` intrinsics** and **zero `#[cfg(windows)]` attributes** anywhere inside `perf_engine/src/`.
- **Zero transcendental `libm` calls** (`sin`, `cos`, `tan`, `atan2`, `exp`, `log`, `pow`, `hypot`) and **zero `mul_add` / FMA calls**.
- **Only 4 `x4::math` functions called anywhere in `perf_engine`:** `math::sqrt`, `math::sqrtf`, `math::fabs`, `math::fabsf` — all 100% exact IEEE-754 SSE2/bitwise operations (`SQRTSD`, `SQRTSS`, sign-bit clear), guaranteed bit-identical across Windows MSVC/Zig and Linux GCC/Clang/Rust under `-C target-feature=-fma`!
- **`sim_store/simd.rs`:** Uses portable fixed-lane `[f64; 4]` / `[f32; 8]` loops auto-vectorized to AVX2 `vaddps`/`vmulps`/`vaddpd`/`vmulpd` under `-C target-cpu=x86-64-v3 -C target-feature=-fma` with unit-tested 100% scalar bit-identity.

### 3.2 Module-by-Module Linux Readiness Table

| # | `perf_engine` Module | OS / Binary Dependencies | Compiles on Linux Today? | Required Linux Work |
|---|---|---|---|---|
| 1 | `cadence_120` | Pure `no_std` Rust (`x4::{Cell, Row}`) | **Yes (100% portable)** | None |
| 2 | `cow_save` | Pure `no_std` Rust + `x4::os::now_ns()` (already on `CLOCK_MONOTONIC` in `win32.rs`) | **Yes (100% portable)** | None |
| 3 | `dirty_pages` | Pure `no_std` bitmap (`4 KB` page granularity = identical on Linux x86-64) | **Yes (100% portable)** | None |
| 4 | `merkle_resync` | Pure `no_std` Merkle tree, wire codec, patcher (`X4MR` frames) | **Yes (100% portable)** | None |
| 5 | `own_economy` | Pure `no_std` integer/ledger matcher | **Yes (100% portable)** | None |
| 6 | `own_events` | Pure `no_std` deterministic event queue & listener dispatch | **Yes (100% portable)** | None |
| 7 | `own_path` | Pure `no_std` + `math::{sqrt, fabs}` + `float::to_u64_c` | **Yes (100% portable)** | None |
| 8 | `own_viewcache` | Pure `no_std` SoA matrix batching | **Yes (100% portable)** | None |
| 9 | `own_wakewheel` | Pure `no_std` hierarchical timing wheel | **Yes (100% portable)** | None |
| 10 | `physics_scenes` | Pure `no_std` + `math::sqrt` | **Yes (100% portable)** | None |
| 11 | `pres_context` | Pure `no_std` triple-buffered bank handoff + `math::sqrtf` | **Yes (100% portable)** | None |
| 12 | `present_pace` | Pure `no_std` presentation pacer | **Yes (100% portable)** | None |
| 13 | `rate_cadence` | Pure `no_std` adaptive 60 Hz cadence controller | **Yes (100% portable)** | None |
| 14 | `script_vm` | Pure `no_std` AOT/VM + `math::sqrt` + `x4::lockstep` | **Yes (100% portable)** | None |
| 15 | `search_index` | Pure `no_std` spatial/trade index + `x4::float::floor` | **Yes (100% portable)** | None |
| 16 | `sim_store` | Pure `no_std` SoA banks + `simd.rs` + `math::{sqrt, sqrtf, fabs}` + `x4::os::now_ns()` | **Yes (100% portable)** | None |
| 17 | `speculate` | Pure `no_std` GGPO rollback/speculation ring | **Yes (100% portable)** | None |
| 18 | `traffic_par` | Pure `no_std` parallel mass-traffic lanes + `math::sqrt` + `x4::os::now_ns()` | **Yes (100% portable)** | None |
| 19 | **`affinity_pages`** | Pure Rust planner (`topology.rs`, `large_pages.rs`), delegates OS calls to `x4::thread` & `x4::os`. | **Compiles cleanly, no-ops on Linux** | **0 lines changed in `affinity_pages` itself!** Implement `query_l3_cache_masks` (`/sys/devices/system/cpu/cpu*/cache/index3/shared_cpu_list`) and `set_current_thread_affinity` (`sched_setaffinity`) in `x4/src/thread.rs`. Wire `large_pages` allocator to `MAP_HUGETLB` / `MADV_HUGEPAGE` with 4 KB fallback. |
| 20 | **`load_fast`** (`patch_hook.rs`) | `patch_index.rs`, `tail_parse.rs`, `template_cache.rs`, `nav_octree_par.rs` are 100% pure Rust. **ONLY `patch_hook.rs`** is Windows-specific: walks PE64 Import Directory (`MZ`/`PE\0\0`) for `KERNEL32.dll!GetFileAttributesW`, strips `\\?\`, and calls `FindFirstFileW`/`FindNextFileW`/`FindClose`. | **Compiles cleanly, fails closed (returns `false`) on ELF** | Add `#[cfg(unix)]` sibling inside `load_fast/patch_hook.rs` (or `patch_hook_unix.rs`): walk `extensions/` via `x4::os` POSIX dir iterator (`SYS_GETDENTS64`), and hook X4 Linux's ELF64 `.got.plt` / `LD_PRELOAD` `stat`/`__xstat`/`newfstatat`/`access` on UTF-8 paths (preserving X4 Linux's case-folding / lowercase VFS rules). |
| *(21)* | *`split_attention` (in-flight)* | Sibling agent work; safe `no_std` Rust on `x4`. | *Audit on merge* | Expected 100% OS-agnostic unless adding live X4 hooks. |

**Bottom line:** Out of **20 `perf_engine` modules**, **18 require zero edits**, **`affinity_pages` requires zero edits inside `perf_engine`** (just ~80 LOC in `x4/src/thread.rs`), and **`load_fast/patch_hook.rs` is the ONLY file in `perf_engine`** needing a `#[cfg(unix)]` ELF/POSIX counterpart!

---

## 4. Cross-OS Determinism Blueprint (`Windows ↔ Linux`)

### 4.1 Complete FP & Ordering Class Audit

Based on `reports/LOCKSTEP-CROSSPLATFORM-FP-INVENTORY-20261029.txt` and code verification:

| Class | Source of Drift | Status | Mechanism |
|---|---|---|---|
| **M — `libm` Transcendentals** | UCRT vs. glibc `libm` (0.03%–15.8% ULP drift; Windows packed `sincos` 81% drift) | **SOLVED** | `src/native/portable_math/` + `portable_math_preload.rs` (`libx4mp_portable_math.so` interposes all 28 Linux `libm` imports; Windows gate redirects CRT entries to identical code). **Audit note:** verify `x4::math` in Rust engine modules does not call un-interposed host `hypot`/`fmod` directly on divergent inputs. |
| **P — Save XML Decimal Parsing** | Windows `* 0.1` vs. Linux `/ 10` + glibc `pow` | **SOLVED** | `portable_decimal.c` & `decimal_round.rs` (132-limb integer-only exact IEEE-754 rounding) patched into both Windows & Linux X4 binary32/binary64 parsers (`X4MP_PORTABLE_DECIMAL=1`). |
| **A — `RCPSS`/`RSQRTSS` Approximations** | Intel vs. AMD CPU-specific hardware approximation tables (1,337 Win / 1,188 Linux sites) | **SOLVED** | `exact_reciprocal_emit.h` + `exact_reciprocal_linux_sites.h` rewrite all 1,185 Linux sites (including 462 `rsqrtss+rcpss` chains) to exact IEEE `DIVSS`/`SQRTSS` (`X4MP_EXACT_RECIPROCAL=1`). |
| **O — Sort Tie-Breaking** | MSVC `qsort_s` vs. glibc `qsort_r` / `std::sort` introsort ties | **SOLVED (Gate) / Partial (X4)** | `x4/src/platform/crt.rs` reimplements Microsoft's exact median-of-three quicksort + 8-element selection sort so gate sorts produce identical tie order on Linux and Windows. |
| **D — CPU-Dependent FMA / ISA Dispatch** | CRT FMA3 dispatch / glibc IFUNC FMA / Rust/C compiler FMA contraction | **SOLVED** | Zig C compiled with `-ffp-contract=off`; Rust compiled with `-C target-feature=-fma`; `libx4mp_portable_math.so` bypasses glibc IFUNC completely. |
| **E — MXCSR Environment** | Windows sets FTZ on main thread; Linux leaves MXCSR default | **PATCHABLE** | Synchronized via `fp_env` on Windows; on Native Linux requires signal-based thread freeze (`§2.1`) to normalize MXCSR across all worker threads. |
| **C — Compiler FP Codegen in Stock X4** | MSVC `/fp:fast` vs. GCC 14.2 strict IEEE across ~3,000 X4 simulation functions | **UNPATCHABLE IN STOCK BINARIES** | Cannot be bridged between `X4.exe` and Linux `X4` ELF64 by hooks alone. **Workaround 1:** Proton (run `X4.exe` everywhere). **Workaround 2 (Long-term):** Migrate hot simulation loops into `perf_engine` (owned Rust code compiled with identical LLVM non-FMA flags on both OSes). |

### 4.2 Mandatory Cross-OS Bit-Identity Verification Gate (CI)

Before declaring any Linux native build deterministic, enforce these 3 automated CI checks on both `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`:

1. **Zero-FMA Disassembly Gate:** Disassemble `x4lan_gate_64.dll`, `libx4lan_gate_64.so`, and `libx4mp_portable_math.so` (`objdump -d` / `llvm-objdump -d`) and fail CI if **any** `vfmadd*`, `vfmsub*`, `vfnmadd*`, `vfnmsub*`, `rcpss`, or `rsqrtss` instruction appears in `perf_engine` or `portable_math` symbols.
2. **Cross-OS Golden Digest Gate:** Run deterministic test harnesses for `portable_math`, `decimal_round`, `resync_fast_pack`, and `perf_engine` (`sim_store`, `own_path`, `traffic_par`, `script_vm`, `merkle_resync`, `own_economy`) on both Windows and Linux (WSL / GitHub Actions `ubuntu-latest`) and assert **byte-identical SHA-256 digests**.
3. **World-Hash Golden Parity:** Keep `build_native_gate.py`'s existing check comparing Windows `test_world_golden.exe` output against `src/native/engine/linux/test_gate_world_golden.txt` (line 404).

---

## 5. Phased Engineering Roadmap & Honest Effort Estimates

### Track 1: Linux via Proton — Fastest Path to Windows ↔ Linux Cross-Play (RECOMMENDED FIRST)

**Goal:** Ship rock-solid, zero-desync Windows ↔ Linux multiplayer (including all 60 Hz `perf_engine` wins) to Linux desktop & Steam Deck players using the existing Windows DLL.

| Phase | Scope & Concrete Tasks | Effort | Deliverable |
|---|---|---|---|
| **1A — Real-Hardware QA & Wave-2 Validation** | 1. Run `tools/make_linux_package.py --run` on Wave-2 release kit (including `perf_engine` DLL).<br>2. Validate `./install.sh` and `./install.sh --steam-entry` on native Steam, Flatpak Steam, and Steam Deck under Proton 11.<br>3. Verify `X4MP_LOAD_FAST=1/2` (PE IAT `GetFileAttributesW` hook under Wine/Proton) and `X4MP_CORE_ISOLATION=2` (`GetLogicalProcessorInformationEx` under Proton) against Windows host in a 1-hour cross-OS soak test. | **2–4 days** | Verified `X4-Online-<ver>-linux-proton.{tar.gz,run}` with Wave-2 `perf_engine` active & 0 desyncs vs. Windows. |
| **1B — Proton UX & Performance Polish** | 1. Benchmark Proton CPU overhead (~25% baseline) with `esync`/`fsync` and `perf_engine` switches enabled; document optimal Steam launch flags.<br>2. Verify `WINE_CPU_TOPOLOGY` / AMD Dual-CCD L3 mask reporting under Proton 11.<br>3. Add automated Linux CI job running `make_linux_package.py --check` + `tests/test_linux_proton.py`. | **3–5 days** | Production-grade Linux (Proton) release alongside Windows MSI. |
| **Track 1 Total** | **Full Windows ↔ Linux cross-play, 100% feature parity.** | **~1–1.5 weeks** | Ready for public Linux release immediately. |

---

### Track 2: True Native Linux ELF64 (`libx4lan_gate_64.so`) — Full Native Port & Headless Server

**Goal:** Eliminate Wine/Proton overhead for Linux ↔ Linux play and headless dedicated Linux servers, while making the entire Rust `x4` + `perf_engine` codebase first-class on `x86_64-unknown-linux-gnu`.

| Phase | Scope & Concrete Tasks | Effort | Deliverable |
|---|---|---|---|
| **2A — `x4` + `perf_engine` Linux Compilation & Quick Fixes** *(High ROI, Zero Risk to Windows)* | 1. Fix `PF_COMPARE_EXCHANGE128` (`14`) in `x4/src/platform/win32.rs:886`.<br>2. Fix `lrint`/`lrintf` return type to `c_long` in `x4/src/math.rs:53,65`.<br>3. Gate `int 0x29` panic handler & `_fltused` in `gate/src/lib.rs:154-164`.<br>4. Implement `query_l3_cache_masks` (`/sys/.../cache/index3/shared_cpu_list`) and `set_current_thread_affinity` (`sched_setaffinity`) in `x4/src/thread.rs`.<br>5. Add `#[cfg(unix)]` POSIX `extensions/` walker + ELF `.got.plt` `stat`/`newfstatat` hook in `perf_engine/src/load_fast/patch_hook.rs`.<br>6. Add CI job: `cargo test -p perf_engine --target x86_64-unknown-linux-gnu` + cross-OS bit-identity & zero-FMA check (`§4.2`). | **3–5 days** | All 20+ `perf_engine` modules + `x4` compile, pass unit tests, and prove Windows↔Linux bit-identity on Linux CI. |
| **2B — `x4` Core Linux Runtime & SysV ABI Completion** | 1. Port `SIGSEGV`/`SIGBUS` fast guarded copy (`gate_platform.h` design) into `x4/src/guard.rs` + `sigsetjmp`/`siglongjmp` catch/finally.<br>2. Wire `x4/src/tls.rs` to `fs:[0]` + `GATE_TLS_LINUX_*` (`x4/tls.h`).<br>3. Implement `tgkill(SIGUSR2)` thread freeze + `ucontext_t` MXCSR sync in `x4/src/patch/freeze.rs`.<br>4. Implement SysV AMD64 trampolines in `x4/src/hook.rs` (`return_address_hook!` N=0..10 with integer-reg mapping & `.cfi_*`, `vtable_router!` using `rdi`, `rbx_entry!`).<br>5. Implement `shm_open`+`mmap` for `CreateFileMappingW`/`MapViewOfFile` (`cpu_home`) and `/sys/block/.../rotational`. | **1.5–2 weeks** | `x4` core passes full `x4_linux_selftest` + SysV hook/freeze/guard test suite on Linux. |
| **2C — Unified Build & ELF64 Multi-Build Table (`libx4lan_gate_64.so`)** | 1. Extend `tools/dev/x4_build_table.py` to parse ELF64 headers, Itanium RTTI (`_ZTI*`/`_ZTV*`), and DWARF `.eh_frame` so Linux X4 hotfixes (`611726 -> 634655+`) map automatically.<br>2. Add Linux fact tables to `x4/src/generated.rs` (`#[cfg(target_os = "linux")]`).<br>3. Unify `build_native_gate.py --target linux` to link `libx4mp_gate.a` + Monocypher into `libx4lan_gate_64.so` alongside `libx4mp_portable_math.so`.<br>4. Add `X4ONLINE_PLATFORM=linux-native` launcher support in `linuxplat.py` (with `LD_PRELOAD` + `bwrap` multi-instance support). | **2–3 weeks** | Working native `libx4lan_gate_64.so` booting Linux X4 (611726 & 634655) with core lockstep + `perf_engine` active (headless/Linux-Linux server milestone). |
| **2D — Full Playable Client Parity (Linux ↔ Linux)** | 1. Port remaining ~200+ gameplay/UI/presentation hooks to Linux ELF64 sites & Itanium struct layouts (pilot controls, on-foot, UI replay/guards, hot-join, SETA, presentation hooks, SDL2/X11/Wayland input).<br>2. Port or replace the remaining 99 C modules in `modules.txt` that embed Win32/PE64 assumptions.<br>3. Validate 2-player & 4-player Linux ↔ Linux playable soak runs (combat, docking, save/continue, hot-join, resync). | **6–10 weeks** | Full feature-parity Native Linux playable client (Linux ↔ Linux only; ~25% faster CPU than Proton). |
| **Track 2 Totals** | - **Phase 2A (`perf_engine` Linux + Cross-OS FP CI):** ~1 week<br>- **Phases 2A–2C (Native Linux Core + `perf_engine` / Headless Server `.so`):** ~4–6 weeks<br>- **Phases 2A–2D (Full Playable Native Linux Client):** ~12–16 weeks | **1 wk / 4–6 wks / 12–16 wks** | Phased off-ramps with standalone value at every milestone. |

---

## 6. Recommended Immediate Execution Order

1. **This week (Track 1A):** Build and field-test the **Linux Proton** package (`tools/make_linux_package.py --run`) with the Wave-2 `x4lan_gate_64.dll` on real Linux hardware / Steam Deck to ship **Windows ↔ Linux cross-play** immediately.
2. **Immediately in parallel (Track 2A — 3–5 days):** Land the small, zero-risk Linux fixes (`PF_COMPARE_EXCHANGE128`, `lrint`/`lrintf` `c_long`, `gate` panic handler, `x4::thread` `/sys/.../index3/shared_cpu_list` + `sched_setaffinity`, `load_fast/patch_hook.rs` `#[cfg(unix)]`, and Linux CI bit-identity + zero-FMA check). This guarantees all **20+ `perf_engine` modules** stay permanently Linux-clean and cross-OS deterministic as new Wave-3/4 features land.
3. **Next decision gate (Track 2B–2C vs. 2D):** Only invest in Phases 2B–2C once a native Linux headless/dedicated server or Linux-only native play is prioritized, and treat Phase 2D (full playable native client) explicitly as **Linux ↔ Linux only** unless Egosoft aligns Windows/Linux FP compiler flags or simulation logic is moved into `perf_engine`.

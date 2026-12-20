# M5-B Audit: X4 `lua51_64.dll` LuaJIT 2.1 ABI Compatibility & Rust SIMD HUD Batcher

> **Scope:** Read-only PE metadata inspection of `C:\x4-hotfix-634655\lua51_64.dll` and `X4.exe`'s Lua import table, audit of our repository's `presentation/ui/` Lua boundary, ABI compatibility & risk analysis for testing a modern rolling LuaJIT 2.1 drop-in DLL, and architectural specification for the companion **M5-B Rust SIMD HUD Projection Batcher**.
> **Lockstep Impact:** Presentation-only (client-local UI thread). Zero simulation state mutation when `ui_lazy` frame classification is preserved.

---

## 1. Executive Finding: X4 Already Ships an Aged LuaJIT `2.1.0-beta3` (2020)

Read-only PE inspection of `C:\x4-hotfix-634655\lua51_64.dll` establishes that X4 does **not** ship PUC-Rio Lua 5.1; it already embeds **LuaJIT 2.1.0-beta3** compiled on **2020-06-30**:

| Property | Observed Value (`C:\x4-hotfix-634655\lua51_64.dll`) |
|---|---|
| File size | `973,312` bytes (`~950 KiB`) |
| Architecture | PE32+ `x86_64` (`Machine = 0x8664`) |
| PE Link Timestamp | `1593550543` (`2020-06-30T21:15:43Z`) |
| Internal DLL Name | `lua51_64.dll` |
| PDB / Version Strings | `Lua 5.1`, `LuaJIT 2.1.0-beta3`, `LuaJIT\src\lua51_64.pdb` |
| PE Sections | `.text` (`777 KB`), `.rdata` (`135 KB`), `.data` (`20 KB`), `.pdata` (`38 KB`), `.gfids` (`216 B`), `.reloc` (`3 KB`) |
| External Imports | **1 DLL only:** `KERNEL32.dll` (`99` symbols — statically linked MSVC CRT `/MT`) |
| Total Exports | **`324` symbols:** `5` `luaJIT_*`, `44` `luaL_*`, `87` `lua_*`, `11` `luaopen_*`, `177` MSVC CRT stdio symbols |

### Why X4's UI Still Hits 6–14 ms Cliffs Despite Shipping LuaJIT

1. **6-year-old `beta3` build (2020):** Misses 6 years of upstream LuaJIT `v2.1` rolling fixes — including `LJ_GC64` maturity (removing the legacy 2 GB lower-4 GB virtual memory cap that causes allocator pressure in large saves), x64 trace-compiler codegen improvements, table-rehash/GC pause fixes, and NYI trace-abort reductions.
2. **Per-entity Lua C-API round-trip aborts (NYI):** Hot HUD target-box and map loops cross the Lua-to-C boundary hundreds of times per frame via classic `lua_CFunction` APIs. Classic C-API calls cannot be trace-compiled by LuaJIT (`NYI: C function`), aborting traces back to the bytecode interpreter on every entity.
3. **JIT control not opened to UI scripts:** `X4.exe` imports `luaopen_ffi` and `luaopen_bit`, but **does not** import `luaopen_jit`, `luaJIT_setmode`, or `luaJIT_profile_*`, and strips `ffi.load` inside the UI sandbox.

---

## 2. Exact PE Import / Export Boundary Audit

### 2.1 `X4.exe` Imports from `lua51_64.dll` (`81` Symbols)

`X4.exe` binds exclusively through standard Lua 5.1 C-API + LuaJIT `bit`/`ffi` openers:

- **Auxiliary (`24`):** `luaL_addlstring`, `luaL_argerror`, `luaL_buffinit`, `luaL_checkinteger`, `luaL_checklstring`, `luaL_checknumber`, `luaL_checktype`, `luaL_checkudata`, `luaL_error`, `luaL_findtable`, `luaL_loadbuffer`, `luaL_loadfile`, `luaL_loadstring`, `luaL_newmetatable`, `luaL_newstate`, `luaL_openlibs`, `luaL_optlstring`, `luaL_prepbuffer`, `luaL_pushresult`, `luaL_ref`, `luaL_register`, `luaL_traceback`, `luaL_unref`, `luaL_where`.
- **Core C-API (`49`):** `lua_call`, `lua_checkstack`, `lua_close`, `lua_cpcall`, `lua_createtable`, `lua_equal`, `lua_gc`, `lua_getfield`, `lua_getinfo`, `lua_getmetatable`, `lua_getstack`, `lua_gettable`, `lua_gettop`, `lua_isnumber`, `lua_isstring`, `lua_isuserdata`, `lua_load`, `lua_newuserdata`, `lua_next`, `lua_objlen`, `lua_pcall`, `lua_pushboolean`, `lua_pushcclosure`, `lua_pushfstring`, `lua_pushinteger`, `lua_pushlightuserdata`, `lua_pushlstring`, `lua_pushnil`, `lua_pushnumber`, `lua_pushstring`, `lua_pushvalue`, `lua_rawequal`, `lua_rawget`, `lua_rawgeti`, `lua_rawset`, `lua_rawseti`, `lua_setfield`, `lua_setmetatable`, `lua_settable`, `lua_settop`, `lua_toboolean`, `lua_tocfunction`, `lua_tointeger`, `lua_tolstring`, `lua_tonumber`, `lua_tothread`, `lua_touserdata`, `lua_type`, `lua_typename`.
- **Library Openers (`8`):** `luaopen_base`, `luaopen_bit`, `luaopen_debug`, `luaopen_ffi`, `luaopen_math`, `luaopen_package`, `luaopen_string`, `luaopen_table`.
- **Notable Non-Imports:** `X4.exe` does **not** import `luaJIT_version_2_1_0_beta3`, `luaJIT_setmode`, `luaopen_jit`, `luaopen_io`, `luaopen_os`, or any of the `177` CRT stdio exports.

### 2.2 Repository `presentation/ui/` & Gate Lua Boundary

Every touchpoint in `X4-Multiplayer-60hz` resolves exports dynamically by name from `GetModuleHandleW(L"lua51_64.dll")` (zero static import library dependency):

| Module | File | Lua Exports Resolved / Used | Special Requirements |
|---|---|---|---|
| Core Gate ABI | `src/native/rust/x4/src/lua.rs`, `src/native/rust/engine/core/gate/luaopen.rs`, `src/native/engine/core/gate_lua_abi.h` | `lua_createtable`, `lua_pushcclosure`, `lua_pushlstring`, `lua_pushnil`, `lua_pushnumber`, `lua_rawseti` (opt), `lua_setfield`, `lua_tolstring`, `lua_tonumber`, `lua_touserdata` (opt) | Standard Lua 5.1 C-API; `luaopen_x4lan_gate` entry point |
| HUD Boxes | `src/native/rust/engine/presentation/ui/hud_boxes/boxes_inject.rs`, `src/native/engine/presentation/ui/hud_boxes/c_kept.h` | `lua_getupvalue`, `lua_setfield`, `luaL_ref`, `lua_tonumber`, `lua_newuserdata`, `lua_createtable`, `lua_pushcclosure`, `lua_setmetatable`, `lua_touserdata`, `lua_cpcall` | Uses Lua 5.1 `lua_getfenv`/`lua_setfenv` (via `player_colours`) + `__gc` userdata sentinel |
| Player Colours | `src/native/engine/players/player_colours/c_kept.h` | `lua_gettop`, `lua_settop`, `lua_getstack`, `lua_getinfo`, `lua_getfenv`, `lua_setfenv`, `lua_getfield`, `lua_type`, `lua_pushvalue`, `lua_rawgeti`, `luaL_loadbuffer`, `lua_pcall`, `lua_tolstring` | **Passes stack-allocated `lua_Debug`** to `lua_getstack`/`lua_getinfo` |
| Own Throttle | `src/native/engine/presentation/render/own_throttle/c_kept.h` | `lua_gettop`, `lua_toboolean`, `lua_replace`, `lua_pushboolean` | Hooks X4's `GetPlayerSpeed` `lua_CFunction` on UI thread |
| Network Lua Module | `src/native/net.c` (`luaopen_x4lan_net`) | `luaL_checklstring`, `luaL_checknumber`, `luaL_checkudata`, `luaL_error`, `luaL_newmetatable`, `lua_createtable`, `lua_getfield`, `lua_newuserdata`, `lua_pushboolean`, `lua_pushcclosure`, `lua_pushlstring`, `lua_pushnil`, `lua_pushvalue`, `lua_setfield`, `lua_setmetatable`, `lua_settop` | Standard Lua 5.1 C-API |
| **UI Lazy Guard** | `src/native/engine/presentation/ui/replay/ui_lazy/c_kept_module.h` | **PE image range `[ul_lua_base, ul_lua_base + SizeOfImage)`** | Walks call stack to detect UI-originating calls into X4 lazy caches |

---

## 3. ABI Compatibility & Risk Assessment for Rolling LuaJIT 2.1 Drop-In

| Area | Compatibility | Risk Level | Mitigation / Verification |
|---|---|---|---|
| Exported `lua_*` / `luaL_*` / `luaopen_ffi` / `luaopen_bit` symbols | **100% compatible** with LuaJIT 2.1 rolling (`v2.1` HEAD) built with default Lua 5.1 ABI | Low | Verify all `81` `X4.exe` imports + `29` gate exports exist via PE export checker script before launch |
| `luaJIT_version_2_1_0_beta3` symbol rename (`_ROLLING`) | Safe for `X4.exe` & gate DLL (neither imports it) | Low | Only affects external native Lua modules compiled specifically against beta3 version guard; confirm zero third-party mods fail to load |
| **`lua_Debug` struct layout (`LUA_IDSIZE = 60`)** | Identical in LuaJIT 2.1 rolling unless custom `LUA_IDSIZE` or incompatible `LJ_52` flags are set | **Medium** | Build rolling LuaJIT 2.1 with default `LUA_IDSIZE=60` and standard `DLUAJIT_ENABLE_LUA52COMPAT` matching shipped exports (`luaL_setfuncs`, `lua_copy`, `lua_tonumberx`, `luaL_traceback` are present in X4's DLL) |
| **`ui_lazy` PE-range stack check vs. JIT `mcode` pages** | **Potential edge case** when JIT traces invoke FFI functions directly | **High (Lockstep)** | JIT-compiled machine code lives in `VirtualAlloc` pages **outside** `[ul_lua_base, ul_lua_end)`. Verify that an ancestor `lua51_64.dll` frame (`lua_pcall` / `lj_vm_pcall`) remains inside `ui_lazy`'s walk depth, OR extend `ui_lazy` to also classify the dedicated UI thread / FFI trampoline frames before enabling JIT in multiplayer |
| `LJ_GC64` vs. legacy 32-bit GC | Transparent to C-API callers (`lua_State*` is opaque), **breaks precompiled `.luac` bytecode** if any exist | Medium | Check whether X4's `.cat/.dat` UI scripts are pure `.lua` source (expected) or precompiled LuaJIT bytecode; test both GC64-enabled and non-GC64 builds if bytecode chunks exist |
| Static CRT (`/MT`) linkage | Shipped DLL imports only `KERNEL32.dll` | Low | Build via MSVC `msvcbuild.bat` with `/MT` so `lua51_64.dll` adds zero `vcruntime140`/`ucrtbase` version coupling |
| `lua_getfenv` / `lua_setfenv` (`hud_boxes`, `player_colours`) | Supported in LuaJIT 2.1 rolling (even with `LUA52COMPAT`) | Low | Smoke-test `gate.player_colours` and `gate.hud_boxes` arming + injection on live launch |

---

## 4. M5-B Companion Design: Rust SIMD HUD Projection Batcher (`own_ui_native`)

Upgrading `lua51_64.dll` alone recovers GC64 memory headroom, trace-compiler fixes, and pure-Lua UI layout speed, but **cannot** eliminate the hundreds of per-entity `lua_CFunction` round trips that abort LuaJIT traces during map-open and dense-battle HUD updates.

### Architecture (Presentation-Only, Zero Lockstep Risk)

1. **Data Sources (Read-Only):**
   - World positions from frozen `Bank[N-1]` / `perf/own_viewcache` SoA arrays (`[f32; 3]` world translation extracted directly from `world_mat[i][12..15]`).
   - Per-client camera view-projection matrix (`[f32; 16]`) and viewport `(width, height)` from `perf/pres_context`.
2. **4-Wide Non-FMA Rust SIMD Kernel (`#![no_std]`, `#![forbid(unsafe_code)]`):**
   - Processes 4 HUD targets per iteration (`[f32; 4]` SoA lanes):
     - Clip-space multiply `clip = vp * [wx, wy, wz, 1.0]` using explicit non-FMA arithmetic.
     - Branchless frustum & near-plane culling (`w > 0.0 && |x| <= w && |y| <= w && 0 <= z <= w`) producing a 4-bit visibility mask.
     - Reciprocal perspective divide and viewport transform into packed screen coordinates `[sx, sy, ndc_z, visible]`.
3. **Single-Call Lua/FFI Handoff:**
   - Replace `N` per-target Lua C-API projection calls inside `hud_boxes`'s injected update chunk with **one** native `gate.hud_project_batch(...)` call filling a pre-allocated reusable buffer (zero per-frame Lua table allocations, zero per-entity trace aborts).
   - Target saving: **`-1.5 to -4.0 ms/step`** on dense HUD and map-open frames, compounding cleanly with Phase 5's UI thread offload.

---

## 5. Safe Rollout & Proof Plan

1. **Stage 0 — Baseline Capture (Stock `lua51_64.dll`):**
   - Measure 186-ship battle and late-game map-open `UI Move` (`slot 6`) and `hud_boxes` timings on both `611726` and `634655`.
   - Attach read-only sampling via `luaJIT_profile_start("f", ...)` in a single-player dev run to record top Lua UI hot frames and trace-abort reasons.
2. **Stage 1 — ABI-Verified Rolling LuaJIT 2.1 Drop-In (Single-Player & 2-Client Sync):**
   - Build rolling LuaJIT 2.1 (`msvcbuild.bat`, `/MT`, `DLUAJIT_ENABLE_LUA52COMPAT`, default `LUA_IDSIZE=60`).
   - Run automated PE export verification confirming 100% of `X4.exe`'s `81` imports and all `29` gate/net Lua exports are present.
   - Verify `player_colours`, `hud_boxes`, `own_throttle`, and **`ui_lazy` (`ul_hits` / `ul_misses` parity)** in a 2-client sync run — confirming zero desyncs from JIT mcode stack frames.
3. **Stage 2 — Rust SIMD HUD Projection Batcher (Default-OFF Switch `X4MP_HUD_BATCH=0|1|2`):**
   - `mode=1` (verify): compare Rust 4-wide batched screen projections against X4's per-target Lua projections (`max_px_err < 0.01 px`, `0` visibility mismatches).
   - `mode=2` (replace): serve `hud_boxes` coordinates from the single batched Rust pass; confirm `-1.5 to -4.0 ms` reduction in quiet swapped-schedule brackets before enabling by default.

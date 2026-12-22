# Native Linux ELF64 Build `634655` Audit & Mapping

**Updated:** 2026-12-21  
**Branch:** `feat/native-linux-playable`  
**Status:** **Mapped & Verified (100% pass on both `611726` and `634655`)**

---

## 1. Verified Linux ELF64 Binaries

| Build | Steam Build / Depot | Size (bytes) | Whole-File SHA-256 | GNU Build ID (`NT_GNU_BUILD_ID`) |
|---|---|---|---|---|
| **9.00 (`611726`)** | `23660954` / `392164` | `60,459,280` | `113f73d74570084f6ce18a659b365009eccf579fb66dbabb5dad2b1718045f20` | `77cf7ac0ff32d88ffd3db7eb6ea2e025aecb711d` |
| **9.00 hotfix `634655`** | `27093066` / `392164` (`162989508476007315`) | `60,459,280` | `f7e9f8f2035506d64fcefa535a72424a32cfeeb9078f529d7affe118c36e97df` | `74509410c996918796e0c57d629a517553f09c3e` |

### ELF64 Layout Equivalence (`611726` -> `634655`)
- **Fixed `ET_EXEC` base:** `0x400000` (identical)
- **`PT_LOAD` executable `.text` segment:** `0x656000 .. 0x2c730a9` (`0x261d0a9` bytes, identical start and size)
- **`PT_TLS` segment:** `vaddr = 0x3aac780`, `filesz = 0x8`, `memsz = 0x2740`, `align = 0x10` (identical)
- **All 4 `GATE_TLS_LINUX_*` static TLS offsets (`src/native/engine/x4/tls.h`):** Verified unchanged on `634655`:
  - `GATE_TLS_LINUX_RNG` = `-0x2720`
  - `GATE_TLS_LINUX_TIME` = `-0x2728`
  - `GATE_TLS_LINUX_PREVIOUS_TIME` = `-0x2628`
  - `GATE_TLS_LINUX_VIEW` = `-0x2620`
- **`.data.rel.ro`, `.data`, `.bss`, `.tdata`, `.tbss`:** Identical section starts and sizes (delta `0x0` for all globals and vtables; only function pointers into `.text` and string/constant pointers into `.rodata` shifted).
- **`.rodata`:** `0x2c74000` grew by `+0x40` bytes (`0x831acc -> 0x831b0c`), shifting constants past `0x2ccce40` (including `LX_ONE_SIXTIETH_VA`: `0x2e24578 -> 0x2e245b8`) by `+0x40`.

---

## 2. Automated ELF64 Diff & Build-Table Results (`tools/dev/x4_build_table.py --elf`)

| Metric | Count / Result |
|---|---|
| `.eh_frame` FDE functions (`611726 -> 634655`) | `99,494 -> 99,496` (`99,486` aligned 1-to-1; `9` changed ops / `2` inserted functions) |
| Decoded RIP-relative & branch anchors | `101,279` (`0` conflicts, `0` `.text` disagreements) |
| Itanium C++ ABI RTTI vtables matched | `4,994 / 4,994` (`0` problems) |
| RVA segment rows (`forward` & `back`) | `22` (all `.text` deltas are multiples of 16: `+0x0..+0x100`, non-overlapping in both directions) |
| Linux gate VA constants mapped | `1,070 / 1,070` (`0` unmapped, `0` overlapping changed functions) |
| Linux gate SHA-256 pins proven equivalent | `278 / 278` (`262` `lx_sites[]` + `16` inline pins: `92` unchanged + `186` rehashed; `0` problems) |
| Shifted byte literals proven equivalent | `5` (`gate_pursuit_speed.h`, `gate_weave_phase.h` x2, `gate_flight_limits.h`, `LX_DT_LOAD_ORIGINAL`); `46` unchanged |
| Exact-reciprocal windows (`RCPSS`/`RSQRTSS`) | `765 / 765` windows (`1,185 / 1,185` instructions): `764` identical bytes + `1` rehashed (window `#673`, `0x1ed25aa -> 0x1ed26aa`, `.rodata` disp `-0xc0` -> `0x1f2f8a8c0c6445d0ULL`) |
| Portable decimal readers (`portable_decimal.c`) | `read64`: `0x1a3b1a0 -> 0x1a3b2a0` (`+0x39f`, FNV-1a `0xb3f77d618159df2bULL`); `read32`: `0x1a3ac40 -> 0x1a3ad40` (`+0x3bf`, FNV-1a `0x275ce9bf2b60865eULL`) |

---

## 3. Wired Runtime Components

| File | Capability |
|---|---|
| `tools/dev/x4_build_table.py` | Added `--elf` mode (`.eh_frame` FDE alignment, Capstone instruction anchor decoding, Itanium RTTI vtable matching, pin/literal/XRCP/decimal equivalence proving) generating `src/native/engine/x4/build_table_linux.h`. |
| `src/native/engine/x4/build_table_linux.h` | Generated build table for Linux ELF64 `611726` and `634655` (`22` RVA segments, `186` rehashed pins, `5` shifted literals, `1` XRCP digest override, both decimal readers). |
| `src/native/engine/x4/builds_linux.h` | Runtime Build-ID & file SHA-256 dispatch (`x4_linux_select_image`, `x4_linux_select_file_sha`, `x4_rva`/`x4_rva900`, `x4_pin_sha`/`x4_pin_sha_copy`, `X4EXPECT`). |
| `src/native/engine/linux/gate_linux.c` & `gate_*.h` | `LX(va)` routed through `X4P`, `hash_ok()` translates direct and stack-copy pins, `dt_load_original()`/`dt_fixed_load()` and shifted literals routed through `X4EXPECT`, remaining `image + ...` calls routed through `X4P`. |
| `src/native/portable_math/preload/x4mp_portable_math.c` | Consumes `build_table_linux.h` (`X4_LINUX_TABLE_PRELOAD_ONLY`) to dispatch GNU Build ID (`611726` or `634655`), decimal readers, and all `765` exact-reciprocal windows. |
| `tools/dev/check_lockstep_gate_linux_sites.py` | Detects Build ID against `build_table_linux.h` and verifies all `538` checks (all `262` `lx_sites[]`, `4` TLS offsets, `765` XRCP window digests, both decimal readers, and all instruction/vtable pins) on both `611726` and `634655`. |
| `tools/linux/install-native.sh` | Accepts both `77cf7ac0ff32d88ffd3db7eb6ea2e025aecb711d` (`611726`) and `74509410c996918796e0c57d629a517553f09c3e` (`634655`). |

---

## 4. Verification Commands

```powershell
python tools/dev/x4_build_table.py --elf --base <611726-X4> --build <634655-X4> --name "9.00 hotfix 634655" --number 634655 --steam 27093066 --write
python tools/dev/check_lockstep_gate_linux_sites.py --linux <611726-X4>
python tools/dev/check_lockstep_gate_linux_sites.py --linux <634655-X4>
$env:PYTEST_DISABLE_PLUGIN_AUTOLOAD="1"; python -m pytest tests/test_native_linux_package.py tests/test_x4_build_table_sources.py
```

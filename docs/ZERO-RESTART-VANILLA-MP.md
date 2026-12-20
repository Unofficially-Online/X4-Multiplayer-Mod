# Zero-Restart Hosting, Zero-Restart Resyncs & Vanilla X4 Multiplayer Extension

> **Goal:** Eliminate unnecessary `X4.exe` restarts during hosting, joining, and mid-session resyncs, and ship a drop-in vanilla X4 extension (`extensions/x4_multiplayer/`) that puts a **Multiplayer** button directly on vanilla X4's Start Menu with **zero native patching in singleplayer**.

---

## 1. Complete Audit: Why Hosting & Resyncs Currently Restart X4

Every exact blocker found in the current codebase (verified statically against `X4.exe` 9.00 build `611726`, Steam hotfix `634655`, `reports/INPLACE-STUDY-20261126.txt`, and `tools/dev/inplace_proto/proto.py`):

### A. Hosting / Joining from Vanilla (Steam-Started) X4

| # | Blocker | Exact File / Line Citation | Status Today |
|---|---|---|---|
| **H1** | **Protected UI Mode blocks `ffi.load` & `package.loadlib`** | `reports/INPLACE-STUDY-20261126.txt:147-167`, `tools/dev/native_gate_lobby.lua:18-19,37-45`, `tools/dev/inplace_proto/proto.py:51-52,383-384` | X4's UI state init (`0xaf7d70`) wraps `ffi.C` (whitelisted X4 exports only, rejecting `ffi.load` / Win32 FFI) and sets `package = nil` whenever `uisafemode` is true (default). `SetUISafeModeOption(false)` is blocked for extensions. **Proven workarounds:** (a) with Protected UI Mode OFF, lazy `package.loadlib('./extensions/x4_multiplayer/bin/x4lan_gate_64.dll', 'luaopen_x4lan_gate')` works directly on click with 0 hooks in singleplayer; (b) with Protected UI Mode ON, the helper bridge applies a pinned 2-byte compare-and-write (`0xaf8089: 74 1f -> eb 1f` on 9.00, restored immediately after load) so the session UI state keeps `package`. |
| **H2** | **Player's Own Profile vs. Disposable Profile** | `tools/dev/native_gate_probe.lua:84-88`, `reports/INPLACE-STUDY-20261126.txt:16-36,65-71`, `tools/dev/inplace_proto/proto.py:44,368-372` | `native_gate_probe.lua` fail-closes unless `GetSaveFolderPath()` ends in a disposable profile (`45841`, `45850..45870`) so saves, `config.xml`, `uidata.xml`, `userdata.xml`, and `pipelinecache.bin` never touch the player's personal profile. Redirecting `g_FileIO+0x28` (`FileIO*` at `0x6cf1558`) + `ReloadSaveList()` before `LoadGame` was proven to redirect 100% of writes cleanly. |
| **H3** | **Negative Existence Cache for Stock `<diff>` Patches (`g_FileIO+0xc0`)** | `reports/INPLACE-STUDY-20261126.txt:87-100,220-227`, `src/lockstep/launcher/netlobby.py:345-382,423-435`, `src/lockstep/launcher/extension.py:39-62` | X4 rescans `md/`, `aiscripts/`, `libraries/`, and `ui.xml` live on every `LoadGame`, **except** `<diff>` patches of stock XML files (`aiscripts/*.xml`, `libraries/*.xml`, DLC `md/*.xml`) are negatively cached in `g_FileIO+0xc0` once seen missing. **Solved today** by uniform after-DLCs load order (`X4MP_HOST_ONE_ORDER=1`) + shipping empty no-op `<diff/>` placeholder files in the extension (0 effect in singleplayer!). |
| **H4** | **Hardcoded Extension Path `./extensions/x4_lan_lab/`** | `tools/dev/native_gate_probe.lua:292,323`, `tools/dev/native_gate_lobby.lua:56`, `src/lockstep/launcher/extension.py:18` | Probe and lobby currently hardcode `./extensions/x4_lan_lab/` instead of reading a configurable `X4LAN_CONFIG.extension_dir` (needed for `./extensions/x4_multiplayer/`). |
| **H5** | **Missing CLI Switches in Vanilla Steam X4** | `src/lockstep/launcher/x4mem.py:21-34,157-185`, `reports/INPLACE-STUDY-20261126.txt:168-170` | `-seed:` is **already solved in-process** for both 9.00 (`0x6a1eaded`) and hotfix 634655 (`0x6b0ef151`) via `x4mem.force_seed` (`GameClient+0x218/+0x220`). Remaining 3 CLI flags (`-logfile`, `-debug scripts`, `-nocputhrottle`) need 3 tiny runtime calls inside `gate.boot()` (Wave 7). |
| **H6** | **Same-X4 Capture + Keep Switches Default OFF** | `src/lockstep/launcher/netlobby.py:91-136,592-593,1288-1299`, `src/native/engine/determinism/creation/runtime_ids/map.h:100,123-148` | `X4MP_HOST_SAME_X4` (capture inside the waiting X4) and `X4MP_HOST_SAME_X4_KEEP` (`native_gate_again_foreign = true`) already exist and work, but were individually default OFF. Now unified under opt-in `X4MP_ZERO_RESTART=1`. |

### B. Mid-Session Resyncs After a Desync

| # | Blocker | Exact File / Line Citation | Status Today |
|---|---|---|---|
| **R1** | **Gate DLL is One-Shot (`used` flag + `GET_MODULE_HANDLE_EX_FLAG_PIN`)** | `src/native/engine/core/gate/state.h:86`, `src/native/engine/core/gate/boot.h:52`, `src/native/engine/core/gate.c:66-78,1147-1271`, `src/native/rust/engine/core/gate/session_reuse.rs:32-131` | A single DLL instance never clears `used` and pins itself via `GET_MODULE_HANDLE_EX_FLAG_PIN`. Today `native_gate_again` works around this cleanly by loading up to **`INPLACE_COPIES = 8`** byte-identical copies (`x4lan_gate_64_2..9.dll`) after `gate.unhook()` (`session/image_restore.h:137-200`), `gate.players_drop()`, `gate.again_values()`, `gate.release()` (frees ~0.55 GB of session tables), and `gate.again_clock_reset()`. After 8 resyncs in one process, X4 restarts cleanly. |
| **R2** | **Memory Growth Ceiling Across In-Place Reloads** | `src/lockstep/launcher/netlobby.py:73-84,2362-2399` | Each in-place X4 world reload leaves ~1.4–1.6 GB of X4 engine teardown residue (even after `gate.release()`). `inplace_memory_refusal` guards against OOM by restarting only the PC that lacks headroom. |
| **R3** | **`inplace.py` (`x4ls play`) Was Opt-In OFF & Lacked Preflight/Auto-Copy** | `src/lockstep/launcher/inplace.py:22-37,70-89,204-234` | **Fixed today:** `inplace.on()` now defaults ON whenever the overlay has DLL copies (`X4LS_PLAY_INPLACE=0` disables), auto-provisions missing `x4lan_gate_64_2..9.dll` copies (`ensure_copies`), runs `preflight_refusal()` (alive procs, DLL copies, host RAM), and supports `sync_seeds()` via `x4mem.force_seed`. |
| **R4** | **Drop-In Join-Resync (`X4MP_INPLACE_JOIN`) Default OFF** | `src/lockstep/launcher/netlobby.py:174-179,2628-2641` | Kept X4s closed on drop-in join-resync unless `X4MP_INPLACE_JOIN=1`. Now enabled cleanly under the `X4MP_ZERO_RESTART=1` umbrella (while keeping empty-env defaults 100% compatible with existing tests), and `hand_over()` self-heals missing DLL copies + checks `ids_spent` cleanly. |
| **R5** | **True Zero-Reload Micro-Desync Repair (M4 Merkle Resync)** | `src/native/rust/engine/perf/merkle_resync/wire.rs` | For localized desyncs (`<= 32` dirty sectors + AI wake-timer drift), M4 streams compact `SectorPatchChunk` + `WakePatchBatch` frames and applies atomically at `T_apply` with **0 pause ticks and 0 `LoadGame` reloads**. Only divergences exceeding 32 sectors escalate to `EscalateFullSave` -> in-place `LoadGame` (0 X4 restarts)! |

---

## 2. What Was Implemented & Verified Today (BUILDS=0 Safe)

1. **`tools/dev/build_vanilla_mp_extension.py`** — Self-contained drop-in vanilla X4 extension packager producing `extensions/x4_multiplayer/`:
   - `content.xml` (optional DLC dependencies matching `X4MP_HOST_ONE_ORDER=1` -> no load-order restarts)
   - `ui.xml` + `ui/mp_vanilla_config.lua` + `ui/mp_vanilla_entry.lua`:
     - Injects **Multiplayer** above **Settings** on vanilla X4's Start Menu (`OptionsMenu` when `isStartmenu`).
     - Performs **zero native patching**, **zero DLL loads**, and **zero pipe polling** while idle or in singleplayer.
     - On explicit click, connects lazily over `\\.\pipe\x4mp-vanilla-*` (works even with Protected UI Mode ON), supports an explicit **"Probe Bundled Gate DLL"** lazy `package.loadlib` check when Protected UI Mode is OFF, handles `phase == 'inplace_load'` directly via `ReloadSaveList()` + `LoadGame()`, and falls back gracefully on `phase == 'restart'`.
   - Empty no-op `<diff/>` placeholders for every stock `<diff>` patch path (so X4's negative cache never blocks late-copied multiplayer patches).
   - Bundled `helper/vanilla_mp_bridge.py` named-pipe bridge with `--inspect` and `--dry-run` modes + `manifest.json` SHA-256 verification.
2. **`src/lockstep/launcher/inplace.py`**:
   - Default-ON `on()` (matching `netlobby.inplace_on()`; `X4LS_PLAY_INPLACE=0` opts out), `ensure_copies()`, `preflight_refusal()`, `sync_seeds()` (`x4mem.force_seed`), and graceful restart fallback logging in `next_game()`.
3. **`src/lockstep/launcher/netlobby.py`**:
   - Added `X4MP_ZERO_RESTART=1` umbrella switch enabling `same_x4_on`, `same_x4_keep`, and `again_join_on` together while keeping every individual switch's empty-env default unchanged.
   - Added `make_copies()` self-healing in `hand_over()`, `ids_spent` check in `inplace_refusal()`, and `zero_restart_status()` diagnostic report.

---

## 3. Exact Small Native C/Rust Changes Needed in Wave 7 (for 100% Zero-Restart Vanilla Live Run)

Only **4 small, surgical Wave 7 additions** remain before clicking **Multiplayer** in a freshly launched vanilla Steam X4 can host/join completely in-place with **0 restarts**:

1. **Configurable extension directory in Lua probe/lobby (~15 lines Lua):**
   - Replace hardcoded `'./extensions/x4_lan_lab/'` in `tools/dev/native_gate_probe.lua:292,323` and `tools/dev/native_gate_lobby.lua:56` with `(cfg.extension_dir or './extensions/x4_lan_lab/')` (and `bin/` vs `native/` DLL path override).
2. **Runtime CLI-equivalent init inside `gate.boot()` (~60 lines C/Rust, pinned RVAs):**
   - For Steam-started X4s launched without `-logfile`, `-debug scripts`, or `-nocputhrottle`:
     - Open the session log in the redirected disposable profile via X4's logger (`0x14b9b30` on 9.00; pin 634655 delta in `x4_builds`).
     - Enable `"scripts"` debug filter (`0x14b9210` on 9.00) and clear CPU throttle byte (`0x2f4b9d2` on 9.00).
   - Optional: clear X4's negative file-existence cache set (`g_FileIO+0xc0` under lock `g_FileIO+0x98`) so even brand-new release patch paths need no pre-shipped `<diff/>` placeholder.
3. **Hotfix `634655` pin for the 2-byte `package` branch + `g_FileIO` redirect helper (~40 lines Python in `x4mem.py`):**
   - Extend `x4mem.py` (which already pins both 9.00 `0x6a1eaded` and hotfix 634655 `0x6b0ef151` for `force_seed`) with `redirect_profile()` (`g_FileIO+0x28`) and `unlock_package_once()` (`0xaf8089: 74 1f -> eb 1f` on 9.00 + corresponding pinned RVA on 634655), always fail-closed with SHA-256 verification and read-back.
4. **Optional Wave 7+ True Single-DLL Re-Arm (`gate.reset()`):**
   - Today's 8-copy `native_gate_again` already gives **8 zero-restart resyncs per X4 process** with zero extra risk. Eliminating the 8-copy ceiling later only requires clearing `used = 0` + resetting the per-session Rust/C `State` structs after `imr_unhook()` + `gate_release()` confirm `ranges == 0` and `threads == 0`.

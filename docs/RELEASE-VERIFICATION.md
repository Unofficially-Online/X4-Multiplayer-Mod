# X4 Online Pre-Release Verification Gate

Unified pre-release desync, crash, performance, privacy, and gameplay-behavior regression suite composed on top of the existing harnesses (`action_tests.py`, `feature_matrix.py`, `station_walk_test.py`, `station_build_test.py`, `test_missions.py`, `x4ls.py`, `check_gate_options.py`, `probe_globals_check.py`, `check.py`, and `make_linux_package.py`).

## Entry Points

- **Runner:** `tools/dev/verify_release_gate.py`
- **Assertions Library:** `tools/dev/verify_release_checks.py`
- **Unit Tests:** `tests/test_verify_release_gate.py`

## Verification Tiers

### Tier 1 — Fast (`--tier fast`, ~1–3 min, headless, no X4 required)

Run on every change before launching live X4 sessions:

```bash
python tools/dev/verify_release_gate.py --tier fast
```

With exhaustive `portable_math` verification and JSON report output:

```bash
python tools/dev/verify_release_gate.py --tier fast --exhaustive-math --json-report .local/verify-gate/fast.json
```

Includes:
1. **`rust_workspace_tests`** — `cargo test --workspace` (in `src/native/rust`).
2. **`rust_exhaustive_math`** *(opt-in via `--exhaustive-math`)* — `X4MP_PM_EXHAUSTIVE=1 cargo test --release -p engine portable_math`.
3. **`python_pytest_suite`** — `PYTEST_DISABLE_PLUGIN_AUTOLOAD=1 pytest` covering launcher, master, linux-proton, tick-rate, split-attention, zero-restart, lobby-first, resync, stand-in, and `test_verify_release_gate.py`.
4. **`static_and_probe_checks`** — `check_gate_options.py`, `probe_globals_check.py`, and `check.py`.
5. **`privacy_leak_scan`** — Scans all git-tracked files (or `--privacy-dir`) asserting zero private server IPs, local user home paths, or credentials/private keys.

### Tier 2 — Live (`--tier live`, ~5–10 min, 2P/3P X4 on Desktop 2)

```bash
python tools/dev/verify_release_gate.py --tier live --gate-dll .local/native-lockstep/build/x4lan_gate_64.dll --json-report .local/verify-gate/live.json
```

Run a single scenario or preview commands safely with `--dry-run`:

```bash
python tools/dev/verify_release_gate.py --tier live --scenario live_satt_split_merge_perf --dry-run
```

Includes:
1. **`live_satt_split_merge_perf`** — Dynamic Sector Loading (`satt_mode=2`, `brm_mode=2`) Split + Merge + Puppet + 60 Hz Engine Invariants + Co-op Credit Parity.
2. **`live_autopilot`** — Shift+A engages autopilot and closes distance toward target without stalling (`apdock`).
3. **`live_teleport_chair_crew`** — Teleport, captain's chair stand-up / sit-down without floor phasing, and crew fire with zero duplicate captains (`dockseat` + `crew`).
4. **`live_dock_onfoot_trader`** — Dock/undock, exit to station platform, on-foot UI active, Player 2 opens trader dialogue (`station_walk_test` + `itemtrader`).
5. **`live_missions_station_build`** — P1 & P2 mission accept, station build parity, and named stations / Gravidar visibility (`station_build_test`).
6. **`live_resync_lifecycle`** — Mid-session `/resync` with zero `0xbeb5a` teardown crashes, host auto-start without manual Start click, intact Gravidar & station names, clean `LOAD_FAST` catalog reset, and 3-player partial-lobby `stand_in` slot 3 non-blocking check.

### Tier 3 — Soak (`--tier soak`, ~20–30 min, pre-stable)

Runs **Tier 1 + Tier 2** plus extended stability, A/B determinism, and packaging checks:

```bash
python tools/dev/verify_release_gate.py --tier soak --soak-ticks 3600 --dist-dir dist/ --json-report .local/verify-gate/soak.json
```

Additional soak scenarios:
1. **`soak_extended_3600`** — 3,600-tick highway / combat / split-merge stress run on Desktop 2.
2. **`soak_ab_fast_cheap_linear`** — Paired A/B census parity check (`X4MP_OWN_PATH=2` ON vs `0` OFF) asserting bit-identical `x4lan-census-*.txt` roots.
3. **`soak_ab_perf_pipeline`** — Paired A/B census parity check (`X4MP_BACKGROUND`/`X4MP_PICTURE`/`X4MP_UI_THREAD` ON vs OFF) asserting bit-identical census roots.
4. **`soak_linux_package_check`** *(when `--dist-dir` or `--package` is provided)* — `tools/make_linux_package.py --check` + dist privacy audit.

## Offline Log Analysis (`--analyze-run`)

Re-run all structured assertions on any existing run directory without launching X4:

```bash
python tools/dev/verify_release_gate.py --analyze-run .local/runs/<run-id> --analyze-profile satt --strict-60hz
```

Available `--analyze-profile` modes: `satt`, `autopilot`, `teleport_chair_crew`, `dock_onfoot_trader`, `missions_station_build`, `resync`, `soak`, `all`.

## Mandatory Machine Hygiene (Enforced by Runner)

Every live X4 launch validates and enforces:
- **Desktop 2 isolation:** `X4MP_VIRTUAL_DESKTOP=2` (values `< 2` are rejected with exit code `2`).
- **Disposable profiles only:** `X4LS_FIRST_PROFILE=4` (`45855`, `45856`, `45857`). Any configuration overlapping protected user profiles (`45850–45854`) is refused before launch.
- **Dedicated lanes folder:** `.local/verify-gate/lanes/<scenario>`.
- **Non-intrusive window flags:** `--display 3 --never-focus --parallel-boot --close-when-over`.
- **Silent telemetry:** `X4MP_AUTO_REPORTS=0`.
- **User lock respected:** Refuses live X4 start when `C:/x4ls-locks/USER-PLAYING.txt` exists.
- **PID-only process cleanup:** `ProcessTracker` tracks only PIDs spawned by this runner and terminates only those exact child PID trees (never kills `X4.exe` by image name).

## Interpreting Failures

| Assertion | Category | Meaning / Typical Root Cause |
| --- | --- | --- |
| `zero_desyncs` | `sync` | `DESYNC` log row, relay mismatch, or `DIGEST_PARTS` divergence before relay's last released tick. |
| `zero_crashes` | `crash` | `CRASH` row or fatal NTSTATUS exit code in `x4lan-crash.txt`, or `0xbeb5a` teardown fault. |
| `no_reason_164_ui_ref_mismatch` | `sync` | Gate stopped with `reason=164` (`ui_ref_mismatch`) during UI replay or split-attention transition. |
| `satt_mode_2` / `brm_mode_2` | `satt` | Dynamic Sector Loading or Bubble Remerge did not arm at mode `2`, or `brm_escalated > 0`. |
| `ui_ref_split_apart` | `satt` | Split-attention test did not exercise `UI_REF_SPLIT state=apart` across clients. |
| `nav_mesh_observe_zero_join_builds` | `satt` | `NAV_MESH` left `mode=observe` or performed synchronous `join_builds > 0`. |
| `world_hash_skipped` | `satt` | Full `WORLD_HASH` ran (`scans != 0`) while `satt_mode=2` expected scan skip. |
| `zone_pending_installed` | `satt` | `ZONE_PENDING` did not install `2/2` sites or `evq` mask `7` (3/3 event-guard hooks). |
| `pres_hooks_prh_v_diffs_zero` | `perf60` | `prh_v_diffs > 0` indicates Client 2 presentation hook HUD disagreement. |
| `own_path_fast_cheap_hits` | `perf60` | `fast_cheap_hits == 0` under `X4MP_OWN_PATH=2` or `PATH_PARALLEL failures > 0`. |
| `path_stamp_within_budget` | `perf60` | `PATH_STAMP` exceeded microsecond budget or reported `failures`/`stamp_mismatch > 0`. |
| `coop_credit_parity` | `credits` | Silent `R-VNEQ`-style co-op company credit drift between Client 1 and Client 2. |
| `gameplay_autopilot` | `gameplay` | Shift+A failed to engage autopilot or ship stalled (< 1 km progress). |
| `gameplay_teleport_chair_crew` | `gameplay` | Teleport failed, stand/sit chair failed, floor phasing detected, or duplicate captain spawned. |
| `gameplay_dock_undock_onfoot_trader` | `gameplay` | Dock/undock failed, on-foot UI error occurred, or P2 failed to open trader dialogue. |
| `gameplay_missions_station_build` | `gameplay` | Mission accept missing for P1/P2, `UI_BUILD_REFUSED`, or `station_look` diverged. |
| `station_names_and_gravidar` | `gameplay` | Nearby station rendered as `"Unknown Station"` or Gravidar reported missing/unknown stations. |
| `resync_*` | `resync` | `0xbeb5a` teardown crash, missing host auto-start, `LOAD_FAST` mismatch/no reset, or stand-in slot blocked. |
| `soak_ab_*` | `census` | A/B census roots or per-object hashes diverged between feature ON and OFF runs. |
| `privacy_and_secret_scan` | `privacy` | Tracked file or dist artifact contains a private IP, local home directory path, or credential token. |

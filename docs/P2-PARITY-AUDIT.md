# Player-2 Feature Parity Audit & Fix Roadmap

**Branch audited:** `contrib/ferrite-60hz` (`HEAD` at `af79ea3e0`, branched from `contrib/ferrite-patch2-p5` base `792c7ceab`)  
**Sources:** `RESHAPE/KNOWN-ISSUES.md`, `RESHAPE/state/ISSUES-20261218.md`, `RESHAPE/state/owncompany-ledger.md`, `docs/P1_ONLY_CONTENT.md`, unmerged `contrib/ferrite-*` git branches, and direct source audit of `src/native/{engine,rust/engine}/{players,presentation/ui}/` and `tools/dev/native_gate_ui_*.lua`.

**User problem statement:** *"also just simple things that work on player 1 but don't on player 2 for a variety of reasons"*

---

## Executive Summary — Top Immediate Wins

Player 2 currently suffers from **two distinct classes of everyday breakage** that make basic single-player actions silently fail or act strangely compared to Player 1:

1. **11 ready-to-cherry-pick fix groups already committed in local git branches** (ahead of our `792c7ceab` fork point) — including P2 autopilot/Plot Course on continued saves, P2 bought ships getting pilots & waiting docked instead of flying off on NPC Patrol, P2 station docking (missing defence officers), P2 station plan edits actually applying, dynamic research unlocks reaching P2, clicking `X` on failed orders, isolating Live Stream banners/muffled audio, multi-crew transfers, and CP2 own-company AI frames.
2. **Shockingly simple hardcoded `slot >= 2` / `id <= 2` / allowlist gates on `HEAD`** that flat-out block everyday P2 actions in own-companies mode even though the replay plumbing already exists:
   - **Renaming ships & stations (`SetComponentName`)** — refused for P2+ (`id <= 2` check in `ui_build`).
   - **Shipyard hull repairs (`SignalObject 'repairs_initiate'`)** — refused for P2+ (`id <= 2` check in `ui_build`).
   - **Storing / retrieving docked ships (`PutShipIntoStorage` / `RequestShipFromInternalStorage2` / `TakeShipFromInternalStorage`) & claiming derelict ships (`ClaimShip`)** — hard-refused with `why="factions"` (omitted from `uibuild_scoped_names[]`), directly explaining **Known-Issue #15**.
   - **Installing / dismantling ship equipment mods & paint mods (`Install*Mod` / `Dismantle*Mod` / `buttonInstallMod`)** — hard-refused with `why="factions"`, even though `record_apply.rs` already implements per-slot inventory scopes for them.
   - **Cancelling station/build-storage ware reservations (`cancel_deal`) & Terraforming** — hard-refused in `K.PLAYER_FACTION`.
   - **Seated C++ inventory reads (`PRES_FOOT_INVENTORY` `0x398`)** — only swapped while walking (`pilot_present/foot.h`), never while seated in a ship.

> **Already merged on `HEAD` (do NOT re-pick):** `contrib/ferrite-bug-diplo` (`436fd235c`), `contrib/ferrite-bug-price` (`5ddd7d2b6`), `contrib/ferrite-bug-suitdeath` (`cd15ddab2`), `contrib/ferrite-bug-fasttravel` code fixes (`cfc19be1c`/`3a06e48bd`), and `contrib/ferrite-bug-mapvision-10` core commits (only test-rig commits remain unmerged on `bug-mapvision-p5`).

---

## Bucket A — Ready-to-Cherry-Pick Fixes Already in Git

Every commit below was verified via `git cherry -v HEAD <branch>` and `git log --grep` to be **absent from `contrib/ferrite-60hz` (`HEAD`)**. Ordered by everyday Player-2 impact and lowest merge risk first.

| Priority | Branch | Commit SHA(s) | Player-2 Bug Fixed | Scope | Risk |
|---|---|---|---|---|---|
| **A1** | `contrib/ferrite-bug-plotcourse-4` | `6bac9ffed` | **Autopilot (`Shift+A`) & Plot Course broken on P2 in continued games (Known-Issue #21).** Saved `md.Guidance` cue was claimed for slot 1 at tick 32 restore, so every course P2 plotted afterward was refused as another player's (`guidance=0/4`). Leaves `'guidance'` cues unowned. | Lua only (`tools/dev/native_gate_probe.lua`, 22 lines + test) | **Very Low** |
| **A2** | `contrib/ferrite-patch2-p5` | `82ebf7a2a`, `8f716cb3d` | **Ships P2 buys at wharfs/shipyards get NO pilot, or immediately undock on NPC Patrol instead of waiting docked (Known-Issue #14).** Gives own-company bought ships a pilot (`bug-shipyard-4`) and default Wait order (`bug-shipyard-6`). | MD XML + defaults + tests (`native_gate_player_refit.xml`, `native_gate_player_defaultorder.xml`) | **Very Low** |
| **A3** | `contrib/ferrite-patch2-p5` | `86766f913`, `eca2e8082` | **Host's & NPC ships cannot dock at P2's stations (approach and stick forever — Known-Issue #13).** P2 stations lacked defence officer & engineer computers; X4 only grants another faction docking pads through a defence officer. Retries if station cannot hold officers yet. | MD XML + tests (`native_gate_player_identity.xml`) | **Very Low** |
| **A4** | `contrib/ferrite-patch2-p5` | `b92df0c43`, `b827156a6`, `258bbe8fd` | **P2's station plan edits are never applied (Known-Issue #11).** Copied/own-company build storages lacked a manager; creates build storage managers, drops stale waiting plans on first load, and applies the newest confirmed plan. | MD XML + tests (`native_gate_player_identity.xml`) | **Very Low** |
| **A5** | `contrib/ferrite-copy-audit` (also `contrib/ferrite-rel-p6`) | `006858895` (or `258da1551`) | **P2's copied start stations have an unpaid build plot (charging full price on any edit), lower manager/pilot skills, and missing coop defence officer/engineer (Known-Issue #40).** Fixes both new session starts and existing saves via one-pass `StartCopyStations` cue. | MD XML + Python start copy + tests | **Very Low** |
| **A6** | `contrib/ferrite-bug-research-unlock` | `f016670ab`, `ce8d5384f` | **Research unlocked during play (Timelines, story rewards, ships, blueprints) never reaches P2's company (Known-Issue #12 open half).** Routes earned research unlocks to the earning player's company live, with DLC macro guard for Cypher. | Lua + Python + tests (`native_gate_research_unlocks.py`, `native_gate_probe.lua`, `native_gate_ui_replay_core.lua`) | **Low** |
| **A7** | `contrib/ferrite-transfer` | `04c583258`, `ed4883632`, `3e0b78771` | **Transferring 2+ crew members between players silently fails as `too_long`.** Splits crew transfers into one request per person, separates wanted role flag, and reports per-person refusal reasons. | Lua + tests (`native_gate_transfer*.lua`, `native_gate_ui_replay_core.lua`) | **Low** |
| **A8** | `contrib/ferrite-bug-joinerui-p5b` (also `rel-p6`) | `732c425b3`, `3ba0c6a59`, `1becf04ad` (skip `2025900e2` or include test op) | **Clicking `X` to dismiss a FAILED order or failed behaviour does nothing (Known-Issue #33).** Adds `RemoveOrderFailure` and `RemoveDefaultOrderFailure` to the UI replay `queue` family in both C and Rust. | C + Rust engine (`ui_replay`, `ui_guard_table`) | **Low–Med** (needs DLL rebuild; coordinate with sibling Wave-2 edits) |
| **A9** | `contrib/ferrite-bug-livestream` | `54d243cc5`, `87b524091` | **Live Stream banner & muffled sound hit BOTH players' screens whenever either player opens Live Stream (Known-Issue #22).** Adds `show_overlay_text`, `remove_overlay_text`, and `muffle_sound` to `md_presentation` owner-only rules, including P1's streams. | C + Rust engine (`md_presentation`, `mission_owners`) | **Low–Med** (needs DLL rebuild) |
| **A10** | `contrib/ferrite-bug-getup` | `426c617b5` | **Standing up, walking, sitting back down in a docked ship breaks "Get Up" (`GetUp is not shared between the players yet` — Known-Issue #20).** Transitions `PFOOT_WALKING` -> `PFOOT_DOCKED` when seated at a docked ship's pilot post after grace. | C + Rust engine (`pilot_foot/state_check.h`, `check_resolve.rs`) | **Low** (tiny 16-line diff; needs DLL rebuild) |
| **A11** | `contrib/ferrite-owncompany` | `ec8775a7b`, `4edcab447` (+ test `6375b2599`) | **P2's unseated fleet ships & stations run as NPCs (ignoring P2's blacklists, fight rules, restock/resupply settings, trader logic, mining probes — Known-Issue #19 / Ledger CP2).** Runs AI frames of company `k`'s ships/stations in slot `k`'s scope. *(Ships behind default-off switch `native_gate_company_ai_frames`; needs perf + live soak before defaulting ON.)* | C + Rust engine (`mission_owners/ai.h`, `ai_frames_resolve.rs`) | **Medium** (sim-affecting, default-off switch) |
| **A12** | `contrib/ferrite-bulk-p5b` (also `rel-p6`) | `72beb9826`..`3d8177212` + `d6e597787` | **Confirming a large station plan stalls EVERY P2 action (orders, autopilot, dock) for 124+ steps behind a 252-item queue (Known-Issue #32).** Plan record v2 + dynamic section fill + UDP bulk lane cuts a 129-module plan from 124 steps to 14 steps. | C + Rust engine + relay + Lua | **Medium–High** (multi-component wire change) |
| **A13** | `contrib/ferrite-doors2` | Re-apply `a1acaee08`..`552f50929` (reverted on `HEAD` by `b84cf0ad0`) | **Station/ship doors stay invisible-wall blocked for several seconds after opening for P2 (Known-Issue #26).** Ends door `'opening'` state when the door animation ends; `552f50929` fixed the TLS compile issue that caused the earlier revert. *(Not yet live-proven in a game.)* | C engine (`pilot_foot_doors/listen.h`, `x4/doors/door_listener.h`) | **Medium** (was reverted once; needs live verification) |

*(Note: Skip `d3f51bddd` from `contrib/ferrite-patch2-p5` because `HEAD` `af79ea3e0` already implements `--parallel-boot` early mutex release.)*

---

## Bucket B — Quick Surgical Fixes (High-Impact Simple P2 Things)

Every item below was found directly in `HEAD`'s source code with exact file paths and line numbers. Items **B1–B6** are trivial-to-small surgical fixes that immediately restore everyday X4 actions for Player 2.

### B1. Renaming Ships/Stations (`SetComponentName`) & Shipyard Hull Repairs (`repairs_initiate`) Blocked for P2 in Own-Companies Mode
- **Files & lines:**
  - `src/native/rust/engine/presentation/ui/menus/ui_build/calls_capture.rs:228-234` (C twin: `src/native/engine/presentation/ui/menus/ui_build/decide.h:155-158`)
  - `src/native/rust/engine/presentation/ui/menus/ui_build/record_apply.rs:126-140` (C twin: `src/native/engine/presentation/ui/menus/ui_build/records.h:70-86`)
  - `tools/dev/native_gate_ui_build_core.lua:14, 752-765`
- **Root cause & fix:** `K.LUA` defines four Lua records: `1=TransferPlayerMoneyTo`, `2=TransferMoneyToPlayer`, `3=SetComponentName`, `4=SignalObject` (`repairs_initiate`). In own-companies mode (`factions == 1`), both capture (`add_lua`) and apply (`record_apply`) reject every `slot >= 2` Lua record unless `scoped && id <= 2 && trade_wanted()`. That silently refuses **`SetComponentName` (`id=3`)** — so P2 cannot rename their own ships or stations at all — and refuses **`SignalObject('repairs_initiate')` (`id=4`)** inside `ShipConfigurationMenu.buttonConfirm`, so P2's hull repair pays credits (`id=1`) while the repair signal is skipped with `skipped=factions`!  
  **Fix:** Allow `id == 3` (`SetComponentName`, which already checks `K.other_ship` and needs no faction swap) for `slot >= 2` unconditionally, and allow `id == 4` (`repairs_initiate`) when `scoped && trade_wanted()` (running inside the slot's faction scope or after `TransferPlayerMoneyTo`). Update both Rust and C twins + `ui_build_core.lua:755`.

### B2. Storing/Retrieving Docked Ships from Internal Storage (Known-Issue #15) & Claiming Abandoned Ships Blocked for P2
- **Files & lines:**
  - `src/native/engine/presentation/ui/menus/ui_build/c_shared.h:49-58` vs `116-138` (`uibuild_scoped_names[]`)
  - `src/native/rust/engine/presentation/ui/menus/ui_build/claims_refuse.rs:17-21` (C twin: `src/native/engine/presentation/ui/menus/ui_build/capture.h:240`)
- **Root cause & fix:** `claims_refuse.rs:18` refuses every `ui_build` FFI claim for `slot >= 2` in own-companies mode with `why="factions"` unless `c_api::claim_scoped(claim)` is true (i.e. listed in `uibuild_scoped_names[]`). `uibuild_claims[]` registers `ClaimShip`, `PutShipIntoStorage`, `TakeShipFromInternalStorage`, and `RequestShipFromInternalStorage2`, **but all four were left out of `uibuild_scoped_names[]`**! Whenever X4 puts P2's docked ship into a station's internal storage (or P2 clicks store/retrieve/claim), the click is immediately rejected with `why="factions"` — directly explaining **Known-Issue #15** (*"Docked ship put into storage, cannot get it back"*).  
  **Fix:** Add `"ClaimShip"`, `"PutShipIntoStorage"`, `"TakeShipFromInternalStorage"`, and `"RequestShipFromInternalStorage2"` to `uibuild_scoped_names[]` in `ui_build/c_shared.h:116-138` (and verify the Rust `claim_scoped` wrapper reads that shared table). Test storing + retrieving a docked P2 ship in own-companies mode to verify whether any deeper docking vfunc also checks `g_PlayerFaction`.

### B3. Installing & Dismantling Ship Equipment Mods and Paint Mods Blocked for P2 in Own-Companies Mode
- **Files & lines:**
  - `tools/dev/native_gate_ui_build_core.lua:21, 30-33, 782-786` (`K.SCOPES` vs `K.CONSTRUCTION`)
  - `src/native/engine/presentation/ui/menus/ui_build/c_shared.h:61-82, 116-138` (`uibuild_claims[]` vs `uibuild_scoped_names[]`)
  - `src/native/rust/engine/presentation/ui/menus/ui_build/record_apply.rs:216-230` (already implements `own_enter(slot)`!)
- **Root cause & fix:** All 11 mod claims (`InstallWeaponMod`, `InstallEngineMod`, `InstallShieldMod`, `InstallGroupedWeaponMod`, `InstallShipMod`, `InstallPaintMod`, `DismantleWeaponMod`, `DismantleEngineMod`, `DismantleShieldMod`, `DismantleGroupedWeaponMod`, `DismantleShipMod`) ALREADY have per-slot player inventory scope logic (`UIBUILD_SLOTS_INVENTORY` -> `own_enter(slot)`) implemented in `record_apply.rs:218-230` and `records.h:157-160`. Yet in own-companies mode they are double-blocked: (1) `'ShipConfigurationMenu.buttonInstallMod'` is missing from `K.CONSTRUCTION` (`ui_build_core.lua:30`), so `scope_refusal()` aborts the click before it runs; and (2) all 11 FFI names are missing from `uibuild_scoped_names[]` (`c_shared.h:116-138`), so `claims_refuse.rs:18` rejects them with `why="factions"`.  
  **Fix:** Add `'ShipConfigurationMenu.buttonInstallMod'=true` to `K.CONSTRUCTION` and add all 11 `Install*Mod`/`Dismantle*Mod` names to `uibuild_scoped_names[]` (running inside both the slot's faction scope for ownership/money and `own_enter(slot)` for inventory).

### B4. Cancelling Station/Build-Storage Ware Reservations & Terraforming Blocked for P2 in Own-Companies Mode
- **Files & lines:**
  - `tools/dev/native_gate_ui_inventory_core.lua:158, 163, 496-499, 1032-1033, 1108-1123, 1132-1148`
- **Root cause & fix:** `K.PLAYER_FACTION` includes `cancel_deal=true`, `terraform=true`, `terraform_abort=true`, while `K.RESEARCH` only exempts `research`, `research_cancel`, `purchase`. As a result, P2 cannot click the `Cancel` button on a station or build-storage ware delivery reservation (`StationConfigurationMenu.buttonCancelTrade` / `Helper.buttonCancelTrade`), nor start/abort terraforming projects at P2's own HQ.  
  **Fix:** Remove `cancel_deal` from `K.PLAYER_FACTION` (or add `cancel_deal=true` to the own-faction allowed set when `p.trade` is active) and pass `true` as the `own` argument to `player_faction(slot, ..., true)` in `run_cancel_deal` (`line 1147`), `run_terraform` (`line 1114`), and `run_terraform_abort` (`line 1122`). `owned(container)` inside `player_faction()` already enforces that P2 can only cancel reservations on P2's own company's stations.

### B5. C++ Player Inventory Pointer (`0x398`) Not Swapped for Seated Player 2 in `pilot_present`
- **Files & lines:**
  - `src/native/engine/players/slots/pilot_present/foot.h:23-45` (`pres_foot_enter` / `pres_foot_leave`)
  - `src/native/engine/players/slots/pilot_present/scope.h:119, 153` (`pres_enter` / `pres_leave`)
- **Root cause & fix:** `pres_foot_enter()` swaps `p1 + PRES_FOOT_INVENTORY` (`0x398`, `U::Player::inventory`) ONLY when `s->walking` is true AND `p1 + PEYE_MOVEMENT` is a `FirstPersonController`. Two bugs follow: (1) whenever P2 is **seated in a ship**, C++ HUD/UI checks that read `p1->inventory` (e.g. SETA availability indicator, spacesuit upgrades, illegal-ware icon, workbench/inventory badges) read **Player 1's inventory** instead of Player 2's; and (2) if `p1 + PEYE_MOVEMENT` is not an FPC while P1 is seated and P2 is walking on a station, `pres_foot_enter()` returns early at line 32 and skips swapping BOTH `PRES_FOOT_LIST` (interactables!) and `PRES_FOOT_INVENTORY`.  
  **Fix:** Move the 4-line `PRES_FOOT_INVENTORY` (`0x398`) pointer swap directly into `pres_enter()` / `pres_leave()` unconditionally for any `pres_slot >= 2`, and decouple `PRES_FOOT_LIST` (`0x8a698`) from the `p1 + PEYE_MOVEMENT` FPC check in `pres_foot_enter()` (only gate `PRES_FOOT_FLOOR` on `ctl` being an FPC).

### B6. Menu-Started Conversations (`gTrade_offerselect`, `gMain_propertyResult`) Dropped for P2+
- **Files & lines:**
  - `tools/dev/native_gate_ui_replay_core.lua:2497-2516` (`StartConversationFromMenu` apply)
  - `tools/dev/native_gate_ui_replay.xml:4652-4699` (`ConversationStart` vs `ConversationStartSlot`)
- **Root cause & fix:** For Player 1, `ConversationStart` accepts `default`, `gTrade_offerselect`, `gMain_propertyResult`, and `X4LAN_Talk` with arbitrary `convparam`. For Player 2+, line 2505 hardcodes `(args[1]~='default' and args[1]~='X4LAN_Talk')` and drops any non-component `convparam`, returning `slot_conversation:<name>`. Any menu flow that starts `gTrade_offerselect` or `gMain_propertyResult` works on P1 and silently fails on P2.  
  **Fix:** Mirror `ConversationStart`'s four conversation names in `ConversationStartSlot` (`native_gate_ui_replay.xml:4679`) and allow them in `ui_replay_core.lua:2505`.

### B7. Everyday Ship Hotkeys Refused in Lockstep (`DEPLOY_COUNTERMEASURE` Flares, Deployables, Comm Key, Wingman Keys)
- **Files & lines:**
  - `src/native/engine/players/input/pilot_stock/c_kept_verdict.h:39-44` (`pstk_refuse_actions[]`)
  - `src/native/engine/players/input/pilot_native/c_shared.h:19-38, 67-73` (ID names)
  - `src/native/engine/players/input/pilot_stock/verdict.h:40-66`
- **Root cause & fix:** Several everyday flight hotkeys remain in `pstk_refuse_actions[]` (affecting both players, though hitting P2 especially hard when menus feel less responsive): **`0x133 DEPLOY_COUNTERMEASURE` (flares!)**, `0x13f TOGGLE_GUIDANCE`, `0x149 TOGGLE_DRONE_LAUNCH`, `0x157/0x158 SQUAD_ATTACK_TARGET / SQUAD_RESUME_ASSIGNMENT`, `0x159..0x160 DEPLOY_SATELLITE/NAVBEACON/RESOURCEPROBE/MINE/LASERTOWER/REPEAT_*`, `0x81 COMM_ACTION`, `0x176 TOGGLE_REDUCED_SPEED_MODE`, and `0x16c/0x16d TELEPORT_ACTION`. Notably, deployables, drones, turrets, and comm *already* work via menus (`UIREP_FAMILY_FLIGHT` / `buttonComm`), and `DEPLOY_COUNTERMEASURE` (`0x133`) is a pure player-ship action handler just like weapon group cycling (`0x8..0xb`, `0x8b..0x9e`) and `TOGGLE_FLIGHT_ASSIST` (`0xdd`).  
  **Fix:** Route `0x133 DEPLOY_COUNTERMEASURE` (and `0x149 TOGGLE_DRONE_LAUNCH`, `0x176 TOGGLE_REDUCED_SPEED_MODE`) into `PSTK_REPLAY` when `UIREP_FAMILY_FLIGHT` is armed (verifying deterministic countermeasure RNG under `weapon_fire_rng`/`actor_rng_all`), and map `0x81 COMM_ACTION` on the local UI dispatch to the same `buttonComm` path used by `ui_replay_core.lua:2294`.
- **24 Dec 2026:** flares, drones, the deploy keys with their repeat keys, the comm key and the open map's own keys (Shift+A, travel mode, SETA, remove order), the guidance key and the two wing keys work for every player (`docs/native/history/pilot_stock.md`). Still refused: the teleport keys; the reduced speed mode for good (it slows the whole game).

### B8. Missing Everyday P2 Sensory/Gameplay Cues (`docs/P1_ONLY_CONTENT.md`)
- **Files & X4 RVAs (9.00):**
  - **Asteroid mining nodes (F9):** `Asteroid::vfunc674` (`0x36d5e0`) calls `0x735cf0(player)` — if P1 is docked or on foot, **no mining nodes spawn on asteroids for P2!** Fix: patch that check to answer true when *any* seated slot pilots (deterministic from `pslots[]`).
  - **Signal leak ping in scan mode (L3):** `SignalLeak::vfunc674` (`0x651310`) checks `p1 + 0x6ab4 == 3` — P2 gets **no visual/audio signal-leak pings** when flying in scan mode. Fix: check the nearest seated slot in `scan_mode` in the leak's sector from sim transforms.
  - **Incoming missile warning beep (A6):** `0x4e7090` only checks P1's ship and throttles on `p1 + 0x73b0` — P2 gets **no incoming missile beep**! Fix: run/duplicate the local beep check for client `k`'s seated ship with a local cooldown (same pattern as `native_gate_attack_alert`).
  - **Damage-field cockpit effects (F4) & Fight music edges (A2):** P2 takes Tide/radiation damage without seeing cockpit distortion/audio (`0xee1fa7`), and misses combat-music transitions (`0x70d070`/`0x70d210`).

### B9. Explored Sectors Leak Between Own Companies (Known-Issue #16)
- **Files & lines:**
  - `src/native/rust/engine/players/factions/faction_present/vision_apply.rs:35-36` (`SPACES = [CLASS_ZONE, CLASS_SECTOR, CLUSTER]`)
  - `src/native/rust/engine/players/factions/faction_present/answers_resolve.rs:20-34` (`known_to` calls `either_allowed(set)`)
- **Root cause & fix:** Even with `native_gate_company_vision = true`, `either_allowed(set)` deliberately allows fallback to `canonical()` (Player 1's knowledge) for `CLASS_ZONE`, `CLASS_SECTOR`, and `CLUSTER` — causing sectors P1 explores to leak onto P2's map (and breaking fog-of-war separation).  
  **Fix:** Gate `either_allowed(set)` behind `!on()` (disable shared space fallback when `company_vision` is active, now that `faction_discover` + `company_vision` credit sector discovery per company).

### B10. Player 2's Spacesuit Appears ~84 km From Its Ship on Exit (Known-Issue #35 — Investigation Lead)
- **Files & lines:**
  - `src/native/engine/players/slots/pilot_death/c_kept_suit_kit_launch.h:486-502, 557-586` (`pvehk_motion`, `pvehk_launch`)
- **Root cause lead & fix:** `pvehk_launch()` resolves `zone = pvehk_zone_of(ship)` (`line 566`) and calls `pvehk_lf.place(ship, pose, velocity, PVEHK_PUSH, zone, now)` (`line 492`), which returns `pose` in **`ship`'s zone coordinates**, then assigns a `LinearVelocityController` with that `pose` directly onto `suit` (`line 498`). However, MD created `suit` 1+ ticks earlier (`PDEATH_SUIT_LAG`), and if `suit`'s parent zone (`pvehk_zone_of(suit)`) is a *different* temporary zone or the sector origin (e.g. ship moved across a temp-zone boundary or docked at a station whose zone differs from the suit's spawn zone), applying `ship`'s zone-local `pose` inside `suit`'s zone offsets the suit by the inter-zone vector (~tens of km, e.g. 84 km!).  
  **Fix:** Compute `zone = pvehk_zone_of(suit)` (pass `suit`'s actual parent zone to `pvehk_lf.place()` instead of `pvehk_zone_of(ship)`), or re-parent `suit` to `ship`'s zone before applying the `LinearVelocityController`.

### B11. Cross-Player Audio & Notification Leaks (Known-Issues #17 & #23)
- **Files & lines:**
  - **Known-Issue #23 (Player 1 hears station sound when Player 2 is at a station):** `docs/P1_ONLY_CONTENT.md:107` notes that station hum / bay machinery (`PlayRandomNoiseEvent`, `0x754770 -> 0x759c10/0x759f80`) triggers purely by component attention level (which `view_points` raises to high around P2's station on P1's PC too), and `pilot_present/sound_play.h:54` ONLY defers/filters voices on clients `2..N` (`!pres_slot`), never filtering P2's station ambient/attention voices on client 1!  
    **Fix:** On client 1 (or via `local_audio.h` / `sound_play.h`), suppress non-3D/ambient `PlayRandomNoiseEvent` voices whose emitter lies in a sector/station different from client 1's own camera sector (presentation-only, sound RNG already split).
  - **Known-Issue #17 (Player 1's trades/transactions appear in Player 2's notification list):** `src/native/engine/players/factions/faction_notices.h:5, 163-179` routes notices only for the 19 hooked question sites; trade/money transaction posts without a paired question site (or MD `md/notifications.xml` frames posted outside a scope) default to "nobody's" -> broadcast to every client's ticker. *(Note: `contrib/ferrite-bug-livestream` already includes `b6887e9c5` `action test tradeticker` to measure and pinpoint the exact remaining site!)*

---

## Bucket C — Structural P2 Limitations (Fixed by `PresContext` / `ui_replay` / Choke-Point Architecture)

These issues are **not** isolated one-line bugs — they stem from X4's single-player global architecture (`g_Universe+0x230` and `g_PlayerFaction 0x38f4bd0`) and are systematically resolved by two architectural tracks already designed/in-flight:

### C1. Unlocked by Wave 2's Unified `PresContext` / `present(k)` Scope (`contrib/ferrite-p1-scope-c2`)
`contrib/ferrite-p1-scope-c2` (15 commits, tip `56f03f5cd`) consolidates the fragmented per-subsystem presentation swaps into a single guarded `present(k)` entry across **all** clients (including client 1) with a 15-row step-boundary invariant checker:
- **Eliminates scattered "partially swapped" P2 HUD/menu glitches:** Currently `pilot_present`, `faction_present`, `research_owner`, `mission_owners`, `scan_long`, `scan_mode`, `player_settings`, `pilot_eye`, `pilot_walk_camera`, and `foot` each enter/leave independently and several UI draw paths (tooltips, relation colors, map clicks, Lua `viewed` calls) run outside `pres_enter()`. Unified `present(k)` (`PRESENT_VIEW` + step guard) ensures every UI/render/pick frame sees a consistent slot-`k` view and guarantees zero leaked state into simulation steps.
- **Unlocks safe per-slot UI hooks for remaining menus:** Cleanly supports opening the remaining UI presentation gaps (e.g. target monitor updates, encyclopedia/player-info statistics, company-scoped map vision without cross-company leaks, and client-2 HUD prediction parity).

### C2. Unlocked by the 3 Own-Company Simulation Choke Points (`owncompany-ledger.md`)
In own-companies mode, X4 has ~3,900 player-faction checks across MD/AI/UI/engine (`faction.player` 1,912; `isplayerowned` 697; inline `g_PlayerFaction` 872). Three architectural choke points clear the entire remaining own-company parity backlog at once:

1. **CP1 — Un-fold `faction.player` in MD/AI script engine (2 engine sites: `0xca3530` `ExprParser_IsFoldableOperand` + `0xcd64b5` `Scripts::EvaluateKeywordProperty`):**
   - Today X4 constant-folds `faction.player` at XML load to Player 1's faction pointer, ignoring slot `k`'s scope. Reading the simulation scope's own cell (never the UI-swapped global!) fixes:
     - **Hire NPC by conversation (`md/conversations.xml`):** lets us safely open `hire_scope` for P2+ in own-companies mode without hired crew becoming P1's!
     - **Mission & story hand-overs / ship & station rewards / `set_relation_boost` / `find_*_by_true_owner`:** rewards go to P2's company instead of P1's.
     - **Boarding prize ownership (`md/boarding.xml`):** boarded ships transfer to P2's company.
     - **Shipyard price top-up/refunds & P2-owned wharf income (`md/build.shiptrader.xml`).**
     - **Finished station setup (`build.buildstorage.xml`).**
2. **CP2 — Owner Scope for AI Frames of Company `k`'s Property (`mission_owners/ai.h` — ALREADY CODED on `contrib/ferrite-owncompany` `ec8775a7b`!):**
   - Automatically fixes P2's unseated fleet ships & stations acting like NPCs: **blacklists, fight rules, standing orders, automatic restock/resupply/repair, auto-traders, mining probes/hostile-region avoidance, construction vessel jobs, and docking queue priority** (Known-Issues #19 & #38).
3. **CP3 — `U::IsPlayerOwned` (`0xf08b0`) + Script Property (`0xcf3fde`) = "Any Player Company" Outside Scopes:**
   - Fixes NPC-context parity: **police scans & smuggling hails, NPC retaliation when P2 shoots neutrals, Kha'ak / crisis targeting P2's assets, and P2 station trade-offer updates (`Container::UpdateTradeOffers` `0x4079e0`)**.

### C3. Remaining Structural / Per-Company MD & UI-Guard Gaps (Outside CP1–CP3)
- **Player 2 HQ, Office Room & Mentor Story (Known-Issue #39 / Ledger Row 2):** Hosted sessions need a per-company HQ plot copy + `CanResearch` (`0x1775b0`, player-entity flag) & `IsHQ` (`0x1ee6a0`) per company; HQ office room & Boso Ta mentor story currently bind only to P1's HQ.
- **Rank Licences from Reputation (Ledger Row 16):** `md/playerreputation.xml` (`CalculateLicences`) runs once for `faction.player` — needs a per-company cue instance so P2 earns police/friend/ally rank licences automatically on rep milestones (purchasing licences at a rep already works).
- **Station Upkeep Missions (Known-Issue #37):** X4's upkeep mission generator only scans P1's stations.
- **Uncovered Fleet/Sync-Point/Diplomacy-Agent UI Guard Entries (`tools/dev/ui_guard_inventory.py`):** Fleet replacement units (`SetFleetUnit*`, `AddFleetUnitSubordinate`, `ReassignControllableToFleetUnit`), formation shapes (`SetFormationShape`), order sync points (`*OrderSyncPoint*`), diplomacy agent operations (`StartDiplomacyActionOperation`, `SetAgentDiplomacyShip`, etc.), and `ClearTradeQueue` / `MakeRepairPriority` remain blocked by the UI guard for all players until added to `ui_replay` / `ui_faction`.
- **Per-Player UI Localization on Mixed-Language Sessions (`contrib/ferrite-bug-language` `e142287a7`):** WIP `savetext` branch addresses saved component names reverting to the host's language on P2.
- **Mission Restore Count/Owner Mismatch on Continue (Known-Issue #3):** Open; needs mission-restore audit after resync/sync stabilization.

---

## Recommended Execution Order

1. **Immediate (zero-DLL-risk Lua/MD picks — 15 min):** Cherry-pick **A1** (`6bac9ffed` Plot Course/Shift+A), **A2–A5** (`patch2-p5` + `copy-audit`: bought ship pilots, Wait default order, station defence officers, build storage managers, start copy paid plots/skills), **A6** (`bug-research-unlock`), and **A7** (`transfer` per-person crew splits).
2. **Immediate Surgical Patch Set (Bucket B1–B6 — 1–2 hrs, huge everyday P2 win):**
   - Unblock **B1** (`SetComponentName` + `repairs_initiate`), **B2** (`PutShipIntoStorage`/`TakeShipFromInternalStorage`/`RequestShipFromInternalStorage2`/`ClaimShip`), **B3** (`Install*Mod`/`Dismantle*Mod`/`buttonInstallMod`), **B4** (`cancel_deal`/`terraform`), **B5** (`PRES_FOOT_INVENTORY` while seated), and **B6** (`ConversationStartSlot` `gTrade_offerselect`/`gMain_propertyResult`).
3. **Next Engine Cherry-Pick Batch (with Wave-2 DLL rebuild):** Pick **A8** (failed-order `X`), **A9** (Live Stream banner/audio isolation), **A10** (docked Get Up), and evaluate **A11** (CP2 AI frames, behind switch) + **A13** (`doors2`, live-test) + **B7** (`DEPLOY_COUNTERMEASURE` flare key) + **B8** (mining nodes, signal-leak ping, incoming-missile beep) + **B9** (sector vision leak) + **B10** (spacesuit 84 km zone fix).
4. **Wave 2 / Structural:** Land `PresContext` (`contrib/ferrite-p1-scope-c2`), enable **A11** (CP2) after perf/sync soak, and implement **CP1** + **CP3** + **A12** (bulk station-plan lane).

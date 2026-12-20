# In-Game Multiplayer UI & Loading-Bar Polish (19 Dec 2026)

Summary of visual clutter cleanup and progress-bar polish across X4's in-game multiplayer menus, HUD overlays, and the launcher progress window. Every existing request, state field, no-banners invariant, and unit test contract is preserved.

## 1. Launcher Progress Window & Loading Bars (`src/lockstep/launcher/progresswin.py`)

**Clutter found:**
- Stacked bold blue lines (`resync` + `starts`) competed with the title and repeated the subtitle above the bar, while the current step label and status line occupied separate stacked rows below it.
- The bar shimmer drew 10 vertical `FillRect` slices that produced boxy rectangular edges inside the rounded pill track.
- Window controls (`_`, `X`) floated without button frames against the dark background, and the window lacked left/right/top outer borders.
- `STEPS`, `PLAYERS`, and `EVERY PLAYER'S LOAD` floated on raw background with disconnected dots, uneven column spacing, and a hardcoded `400 px` compact left accent bar.

**Improvements:**
- **Crisp bordered pill bar (`draw_bar`):** Added a bordered track (`BAR_BORDER`), subtle top sheen, and a smooth inset pill shimmer clamped strictly inside the rounded ends.
- **Cleaner header hierarchy:** Placed the live resync phase line in a compact bordered callout strip (`draw_resync_strip`), toned `starts` down to calm secondary `DIM` text, and aligned the ETA/elapsed `status_line` right-aligned on the same row as the active `step_label`.
- **Card containers & connected timelines:** Grouped `STEPS` / `PLAYERS` and `EVERY PLAYER'S LOAD` into subtle rounded cards (`CARD_BG` + `BORDER`) with vertical connector rails between step circles and horizontal connector rails between per-player load-phase dots.
- **Controls & framing:** Added subtle rounded button frames around `_` and `X`, full 4-side 1 px window borders, a subtle separator above the bottom support log footer, and exact-height accent stripes in compact banner mode.

## 2. In-Game Multiplayer Pages (`tools/dev/native_gate_lobby.lua`, `tools/dev/native_gate_probe.lua`)

**Clutter found:**
- `UI.session_page` jammed 9 sections edge-to-edge with no vertical spacers, showed raw `Player N` instead of chat names, placed `Restart from the last save` without spacing/grouping, and always displayed the full block of technical `Sync & network` diagnostics.
- `native.progress_view` lacked an active-step icon or step counter, left the active bar row unhighlighted, and `UI.bar` sawtoothed abruptly back to 0% every 1.6 s when indeterminate.
- `native.start_view` cramped the `Players` column (16%) in the games list and clipped long right-column labels (26%) while blending all form sections and multiple saved games together without dividers.
- `native.restart_view` stacked `Restart now` and `Cancel` on two separate unstyled rows.

**Improvements:**
- **In-session page (`UI.session_page`, `UI.sync_rows`, `ended_view`):**
  - Added consistent `UI.spacer` vertical rhythm between all sections and `optionsmenu_cell_background` card highlights on the status bar, join code row, leave confirmation, and ended notice.
  - Displayed player chat names (`Player 1 · Ana`) and right-aligned player count (`2 / 3`) on the `Players` section header.
  - Reordered player-first actions (`Players`, `Chat`, `Save`, `Send credits`) ahead of recovery (`Resync` / `Restart`) and `Connection` / `Sync & network`.
  - Added a `Hide details` / `Show details` toggle button on the `Sync & network` header (`UI.sync_compact_lines` + `mp_menu.sync_compact`) so players can collapse technical `Step`/`Digests`/`This PC`/`Network`/`Session` rows down to `Sync`, `Speed`, and `Players`.
- **Unified in-game progress view (`UI.bar`, `native.progress_view`):**
  - Replaced the abrupt indeterminate sawtooth in `UI.bar` with a smooth triangle-wave pulse.
  - Added a right-aligned `Step X / Y` counter on the `Getting ready` header, an `order_wait` active-step icon beside completed `widget_tick_01` icons, and an `optionsmenu_cell_background` card highlight around the active step and progress bar.
- **Lobby start, waiting room, and restart notice (`native.start_view`, `native.game_view`, `native.restart_view`):**
  - Rebalanced `games_table` (`Players` 16% -> 21%) and `form_table` (label col 26% -> 30%) column widths, added `UI.line` section dividers, and highlighted each saved game's header row with separators between entries.
  - Highlighted the `Join code` row and added clean spacers in `native.game_view`.
  - Placed `native.restart_view` into a clean notification card with `Cancel` and `Restart now` aligned side-by-side on one action row.

## 3. In-Game HUD Overlays (`tools/dev/native_gate_chat.lua`, `tools/dev/native_gate_syncview.lua`)

- Raised chat `M.BOTTOM` from `0.74` to `0.71` for extra clearance above X4's lower-left ticker/event monitor and added clean inner frame padding (`x = 6`, `y = 4`) so chat lines and the edit box do not hug the background edges.
- Added inner horizontal padding (`x = 8`, `width = width - 16`) and slightly taller row height (`16 px`) + margin (`16 px`) on the `Ctrl+Shift+S` sync overlay while keeping its 73-character width and height contract intact.

## 4. Corner Network-Health Status Icon (`tools/dev/native_gate_syncview.lua`)

- **Zero clutter when healthy (`ok`):** Completely invisible during normal play (zero widget frames created). Controlled by `cfg.native_gate_net_icon` (default ON; set `false` to disable) and strictly compliant with `NO BANNERS` (uses X4's HUD helper layer 1, yields to `Ctrl+Shift+S`, X4's `HelpTextMenu`, and the start menu).
- **Compact top-right badge (`92 × 24 px` at 1080p, non-interactive):** Appears only after sustained network degradation (`3.0 s` show hysteresis, `3.0 s` healthy hide hysteresis, `1.0 s` `warn → bad` escalation, `2.0 s` `bad → warn` de-escalation):
  - **Amber (`warn`):** Sustained RTT `160–279 ms` (`workshop_error` + `210ms`) or moderate resend/packet loss `≥ 5%` with `≥ 10` resends in a `6 s` window (`Loss`).
  - **Red (`bad`):** Sustained RTT `≥ 280 ms` (`320ms`), heavy loss `≥ 12%` with `≥ 20` resends in a `6 s` window (`Loss`), network permit wait `≥ 1.5 s` (`order_wait` + `Wait`), or relay silence `> 5 s` (`Wait`).
  - **Localhost / CPU-busy suppression:** `Loss` is suppressed when another player is reported CPU-busy (`NGBUSY`) or on localhost/LAN (`RTT ≤ 20 ms`) with `< 20` resends so shared-PC step hiccups never false-trigger.
  - Hover tooltip reports the exact cause/metric and points to `Ctrl+Shift+S` for full diagnostics.

# UI reload hold: history

The module: `players/ui_reload_hold.h` (one of stock piloting's native pieces). Newest last.

## 11 Nov: a UI reload ended a client's session

What X4 does (pinned 9.00): one byte (`0x3d19908`) asks for a reload of the whole UI. It is set by
- the Lua call ScheduleReloadUI (`0x2bc080`; the stock helper.lua calls it when a menu's view cannot be made),
- SetHUDScaleOption (`0x24d930`) and SetMenuWidthScale (`0x24f9a0`), the "uiscale" option (`0xb46270`),
- the input action that toggles controller mode (`0x122c8ed`, which also flips the byte MD reads as
  player.input.controller),
- the /reloadui chat command (`0xac019f`),
- a graphics event of type 1 in the queue `0x9fdc20` drains (a device or window change).
UniverseFrameUpdate acts on it at `0x9fe75a`: `cmp byte,0 / je 9fe771 / call ab1c40` (the reload) `/ mov byte,0`.

A reload ends the Lua state the probe lives in. The probe then booted a second time inside the session, its arming
was refused and the client left (the relay's stall drop). Two sessions were lost to a window resize the same day.

The fix: from the first live pass of the pilot window (take + 1, when every reload a start needs is long over) to the
stop, the `je` is a `jmp` (two bytes at `0x9fe761`): X4 neither acts on the flag nor clears it. With the other native
pieces at stop + 1, and on any abort, the bytes go back before X4 runs on, so a held reload happens in X4's first frame
after the session. No resume of the probe is attempted. The second flag next to it (`0x3d19909`, `0xab2600`) is left
alone. A session default since then.

## 28 Dec: the hold begins with the first step

A player's game on 0.29.5.4: step 1 was made at 7.10 s, X4 loaded its menus anew at 7.13 s, the
scripts started a second time, `gate.join_pctl` refused because a step had been issued, the frame handler was never
registered and the gate left (reason 4). The player went on alone without a word. MEASURED in that log; the hold began
at take + 1, about step 38, so the steps before it were open. In 3,373 logs of players 6,604 of 6,605 starts of the
scripts lie at step 0; nothing needs one behind step 1 (v3-cuts).

Now `pnat_pass` puts the jump in at its first pass, step 1. That pass runs in the same frame before X4's test of the
flag (READING: the pathing release lies in front of `0x9fe75a`). Native Linux has always done so (`lx_uirep_pass`).
The six arming calls that asked only 'has a step been issued' (`join_pctl`, `join_passes_admit`, `conversation_ends`,
`mpp_waypoint`, `mpp_discovery`, `pilot_join_slotk_words`) answer yes when they are armed already. That alone would
not carry a session on: the scripts' own memory of the game is new after a reload, and nobody has shown a session that
goes on with it. `X4LS_TEST_UI_RELOAD_TICK=2` asks for a reload in step 2; held = `reload_hold=1:1:1:2:N`.

## 28 Dec, later: the hold begins in the load

MEASURED on real Windows (soak, shapes5-0296m20, busy save): player 1's window was minimised, brought back and made larger
in the common wait. X4 loaded its menus at step 0, the scripts started a third time (AGAIN boot=1/2), step 1 came after
it, and from step 3 on player 1's own ship was turned otherwise on his PC, without a word. His row LOAD_STEER of step 1
has passed=0 models=62; every common start without such a load has passed=2 models=63 on both PCs: the ship was left
without its steering model. The hold of step 1 comes too late for that. Now it goes in when the scripts start in the
load (`gate.ui_reload_hold` again, boot phase 1 or later): X4 has made its menus for this game by then. In the start
menu nothing is held. `X4LS_TEST_UI_RELOAD_TICK=0` asks for a reload in the wait; held = `reload_hold=1:1:1:1:N`. A window
changed in the wait keeps the menus' old size until the session ends, as one changed later always has. Not played yet.

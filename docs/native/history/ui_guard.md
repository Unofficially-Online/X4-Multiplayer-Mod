# UI guard: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/ui/replay/ui_guard.h`, its table `ui_guard_table.h` and
its Lua surface `presentation/ui/replay/ui_guard/ui_guard_lua.h`. Report: reports/LOCKSTEP-UI-GUARD-20261101.txt. Newest last.

## Why a guard (early Nov)

The UI replay captures the stock UI actions family by family. Everything it does not take yet is containment's job:
every world-changing stock UI entry point of the inventory (tools/dev/ui_guard_inventory.py, generated into
ui_guard_table.h against the pinned X4.exe: FFI exports and the Lua C functions the engine registers as globals, P0
left-overs to P3) is refused while a person's UI runs it on one client, unless an armed replay family captures it
below the entry.

## When a call is refused

Only in the local phases, by the replay's own rule (uirep_local_phase: slot 6, render slot 10, the slot 4 dispatch of
presentation ids, an open presentation scope); not in the probe's own frame (rid_probe_frame,
gate.runtime_ids_probe), and not while the replay applies (uirep_replaying). Simulation code (MD, AI, jobs) calling
the same functions passes untouched. A call with its check-only flag set is a query and passes.

## What a refusal returns

The function does not run. It returns zero (false, 0, NULL, 0.0), an empty string for const char*, a zeroed struct
with empty strings for a struct returned through the hidden pointer, and no Lua results for a Lua C function. Each
refusal is counted per entry (status), queued for the probe's log (UI_GUARD_REFUSED) and its info line.

## The hook

A five-byte jump at the entry (one compare-and-swap in its 16-byte block) to a stub that loads the entry's index and
jumps to one shared routine. The routine saves the argument registers and xmm0..3, asks uiguard_decide, restores them,
and either jumps to the entry's trampoline or returns the refusal value. The trampoline is the prefix copied with its
RIP-relative displacements moved and a conditional branch pointed at an absolute jump to its target, then a jump
behind the prefix; an entry that is a tail jump goes to its target. Nothing of ours is on the stack while X4's function
runs, and the shared routine has an unwind entry. The region is allocated near the image so every entry reaches its
stub with a rel32 jump.

## Named rows

A row of AddUITriggeredEvent names its screen and control, one of SignalObject its signal. They are read from the Lua
call's stack the way the stock function reads them (lua_tolstring of arguments 1 and 2, or 2).

## UI-only events

AddUITriggeredEvent of a (screen, control) pair in uiguard_ui_only belongs to one client: no MD cue of the base game
or a DLC listens for it (tools/dev/ui_guard_inventory.py UI_ONLY_EVENTS). In a session the Lua wrapper logs it and hands
it to nobody (X4 gives a UI event to scripts alone, 0xcb83f0): a cue that names no screen would run on that PC only. A
call that comes past the wrapper runs, is counted (allowed=) and logged.
TopLevelMenu '' is Helper's show of the HUD's top level menu: every client at the first game plan change after a load
(menu_toplevel.lua), after an undock, and whenever a menu closes in flight (helper.lua closeMenu).

## Lifetime

Armed after the replay (gate.ui_guard). The pins of every entry are checked first (prefix bytes and a SHA-256 of the
function's first bytes); any mismatch refuses the arming. Installed with the replay at its first pass, checked intact
every pass (a lost patch stops with 164), removed behind the window.

## Claims

Replay families that capture in this hook claim entries (ui_build: build, assets; ui_missions: missions,
conversation; ui_compslot, ui_inventory, ui_faction, pilot_foot_guard; docs/LOCKSTEP-REGISTRY.txt section 3). Each
entry holds at most one family's handler. A claimed entry is installed whatever the groups say; in a local phase its
handler answers first (1: handled, its value returned), otherwise the guard's own rule applies. A family claims at its
arming, before the install, and never an entry another family holds (claim_taken) or one an armed family covers with
its own hook (claim_covered: two patches at one entry).

## What only a mod's page could call (26 Dec)

Counted over X4's export table and its Lua globals: 24 functions write to the world, were in no list of ours, and no page
of X4's calls one (its 81 pages, the compiled ones too): old forms of a function whose newest form is an order, and a few
nobody uses. A mod's page that calls one did it on its player's PC alone. They are the group `mods`: refused as the rest,
but quietly (a row, no line on the screen), one row a function and run of X4 (none again behind a Resync), and the row names who called: the mod's folder and
the file, from the nearest file on Lua's stack (`caller.h`, `caller_find.rs`). Whoever calls is refused, X4's own pages too,
since none of them does and the seven DLCs bring none (their catalogues, counted): a pass for "X4's page" would have been a
mod's, when X4's page calls a function of a mod back that has no file name. The name serves the row alone. X4's pages come
compiled and carry the name they were built under, `P:\SVN\temp\menu_map.lua` (in the row `x4/menu_map.lua`); a mod's
carry the path they were loaded by, also a page that stands in for one of X4's. The answer is 0, which for all 24 reads as
"did not happen" (READING of each).
While LuaJIT runs a page as machine code, Lua's stack stands where that code was entered: the row may then name the page
that called the caller. Its own mark of the stack may be old then, so the walk is guarded: a fault leaves the row without a name.

## Readers (27 Dec)

The group `reads` holds functions that change nothing and are here only so that a family can claim them: the six readers of a
rule by its number (docs/native/history/ui_faction.md). Its bit counts in the mask as the others' do, but it selects nothing: an
entry of it is installed by a claim alone, and what the claim leaves runs as X4's.

## A person put on a place past the guard (30 Dec)

The guard stands at X4's functions for menus. In a players' game of 0.29.6 a mod's page put a pilot on a place without any of them:
one pair of shared numbers was taken on that PC alone, under the page's own script, and the games were out of step from there on
(MEASURED). By which way the page got there is not known. The door for it is no entry of the guard's table but stands at X4's own
function, `players/on_foot/person_door`: called by a page in a session it refuses a person all PCs share, and anybody put into
a room or ship all PCs share, and counts it (`pd_refused=`, `pd_by=` in the `BACKGROUND` row). Steps and applied calls go
through, and a page's own person in a room of its own, whose link's numbers then come from this PC's own lists (`pd_own=`).

## The wait before the first step (30 Dec)

While a world loads, and until every PC is ready for step 1, X4's interface is already up: 50 to 85 seconds are usual. Its
Lua runs in the loading frames, and neither the guard nor the replay was in yet: both went in at the session's first pass. A
test mod that ordered a ship by the clock did it in the load's last part on player 2's PC alone, before X4's line about the
save's signature, and the two games were out of step at step 2 (MEASURED, in the released 0.29.7 too).

A person's hand does not get there at a new start (MEASURED, 30 Dec, both PCs): through 80 seconds of it 57 key presses and
mouse clicks opened no menu, and X4's own display was not up; the same key opened the map 17 s behind step 1. The same through
the load of a Resync, 60 presses. In 836 reports of players none is explained by it. So this is for mods and scripts that go by the clock.

The guard now goes in when the load is asked for and has not begun (`uiguard_admit_wait` in `gate.load_requested`), and the
first pass ends the wait. By then every module that hashes one of these functions has done so, once, at its arming. All 27 order
functions, and 74 others of flight, trade and fleet, are hooked by the replay itself at the first pass; for the wait the guard stands in
for them, and gives them back before the replay's install (`uiguard_end_wait`, stop reason `ui_guard_wait`). In between a
rule of its own stands before all others: every call of X4's Lua is counted by name, and the groups orders, fleet,
trade, assets, build and conflict are refused, with X4's own sound for what cannot be done and nothing on the screen. The rest
runs as before, since X4's own pages call into it on every PC while a world comes up. In the loading frames X4 runs its Lua on
the main thread, and its MoveWorker, the menus' thread in a running game, is inside the load: the rule asks for the main
thread and a boot that still loads, and what the load calls itself passes. The round of the MoveWorker that held the load goes
on behind it and runs the Lua once more, in the finished world, where a page that waits for "game loaded" would act: there a
call from outside X4's image is the Lua's, and is counted apart too (`late=`). Then no Lua runs before the first pass.
`gate.*` does not take the main thread for the menus' (`accept_ui`), so the wait's status can be read from any thread.

- `native_gate_ui_guard_wait`: true, the default | `'count'`: nothing refused, the row counts | a list of groups | false: as before.
- Rows: `UI_GUARD_WAIT_BEGUN`, `_REFUSED` (at most 20) and `_OVER`, each `wait= in= groups= refused= late= by=NAME:calls:refused,...`.
- What the count showed (31 Dec, kit 0298q8t, two PCs, MEASURED): in a new start, a Continue, the load behind a Resync, with seven of X4's
  menus open one after the other, and with the map held open, nothing was refused. The chat line does open by its key in the
  wait. A test mod's order was refused on its PC, and the game stayed in step to its end; so did a page that orders by itself. What
  such a page only LOOKS at is `ui_lazy.md`, 31 December.
- Not covered: the native Linux gate, which has no such wait yet. No game has
  shown it with the fast join, which is off.

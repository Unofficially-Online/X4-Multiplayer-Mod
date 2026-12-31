# Players: actions and identities

Scope of the player side of lockstep (3 November 2026). Hotjoin and player presence
(seeing each other, walking around stations) are Silver's; this document covers what
players *do* and *who* they are.

## Principle

Lockstep keeps the world identical on every machine. That world contains several
players: each is a separate entity (ship, faction, money, reputation), and every machine
simulates all of them. A player's action is an input: it crosses the relay and is
applied on every client at the same tick. Anything a UI changes directly on one machine
is a desync.

## What exists

| Area | State | Where |
|---|---|---|
| Identity per slot | Slot k's ship is owned by `x4lan_player<k>` (16 pool factions, allied to `player`) or by `player` (coop, at most one slot). A session plan applies faction, ship, start, relations through MD at gated ticks; tested natively with three clients (factions and coop) | `tools/dev/native_gate_player_identity*.{lua,py,xml}`, `src/lockstep/base/libraries/factions.xml`, `reports/LOCKSTEP-PLAYER-IDENTITY-20261029.txt` |
| Input wire | Protocol 3: one blob (up to 240 bytes) per client per tick, sections multiplexed: pilot, hits, octree, orders `P`, stock piloting `S`, UI replay `U` | `docs/LOCKSTEP-NSLOT-WIRE.txt`, `tools/dev/native_gate_inputs_core.lua` |
| Player orders | move, attack, follow, protect, dock, hold, buy, sell, assign: captured from the interact/map menus, relayed, executed as MD `create_order` | `tools/dev/native_gate_player_orders*.{lua,xml}`, `reports/LOCKSTEP-PLAYER-ORDERS-20261029.txt` |
| UI replay | travel, soft target, autopilot, dock/undock, weapon groups, order queue edits: X4's own functions captured and replayed in the slot's scope | `src/native/engine/presentation/ui/replay/ui_replay*.h`, `tools/dev/native_gate_ui_replay_core.lua`, `reports/LOCKSTEP-UI-REPLAY-20261030.txt` |
| Virtual players | X4's own player control path run once per slot with that slot's player block: steps 1-4 and 7 built (flying, own camera and HUD), 5 partial (weapons), 6 open (MD activities) | `src/native/engine/players/slots/virtual_players.h`, `players/slots/pilot_slots.h`, `players/slots/pilot_present.h`, `reports/LOCKSTEP-VIRTUAL-PLAYERS-RE-20261029.txt` |
| UI write census | **new**: every non-query `X4.exe` export the UI calls through FFI, outside the relayed-input bracket, counted with rows | `src/native/engine/presentation/ui/replay/ui_exports.h` (`native_gate_ui_exports = 'observe'`) |

## The surface

X4's Lua UI reaches the engine only through FFI exports of `X4.exe` (and through a few
Lua globals such as `AddUITriggeredEvent`, which feeds MD cues). 9.00 exports 2,378
named functions: 1,576 read as queries (Get/Is/Has/...), 802 do not. Of these, about 306
are presentation (maps, menus, camera, sound, options); the rest change the game:

| Family | Exports | Examples |
|---|---|---|
| Orders, fleet | 51 | `CreateOrder*`, `AdjustOrder`, `AddFleetUnitSubordinate`, `AssignHiredActor` |
| Build, stations | 45 | `AddBuildTask*`, construction plans, `Dismantle*` |
| Ships, equipment | 74 | loadouts, `ClaimShip`, crew, drones, turret modes |
| Trade, wares | 30 | `AddTradeWare`, `CreateTradeRule`, buy/sell limits, `DropCargo` |
| Missions, relations | 27 | `AbortMission`, guidance, diplomacy |
| Player control | 40 | `MakePlayerOwnerOf`, `MovePlayerToSectorPos`, player alerts |
| Money | 6 | `AddPlayerMoney`, `TransferPerson` |
| Other | ~200 | research, boarding, terraforming, sectors |

`tools/dev/ui_export_census.py` reads the installed game read-only (export table, UI Lua
unpacked to a temporary directory) and maps every non-query export to the UI scripts
that call it (full map in `.local/ui-export-census.json`). Of 804 such exports the 81 UI
scripts call 668: about 406 presentation, 62 unclassified, and the relay worklist:

| Family | Called by the UI | Mostly from |
|---|---|---|
| Orders | 48 | map, interact menu, helper, player info |
| Ships, equipment | 46 | map, docked menu, interact menu, ship configuration |
| Missions, relations, boarding, research | 30 | map, diplomacy, interact menu, player info |
| Trade, wares | 28 | helper, station overview, player info, map |
| Player control | 23 | player info, interact menu, docked menu, platform undock |
| Build | 21 | station and ship configuration, map, station overview |
| Money | 4 | map, blueprint/licence trader, inventory trader |

Of those 262, the existing relay code (UI replay, player orders) names 28: the order
queue (`CreateOrder*`, `AdjustOrder`, `EnableOrder`, `RemoveOrder*`, loops, planned
default orders), docking (`QuickDock`, `RequestDockAt*`, `UndockPlayerShip`), guidance,
weapon groups and modes, soft target, autopilot, flight assist, player activities. The
other 234 are uncovered; some of them are pure functions with query-like effects
(`Filter*`, `Generate*Text`) that the name rule misses and the runtime census will drop.

The first native run of the census (600 ticks, scripted pilots, no human input) saw the
idle UI call 10 non-query exports, all presentation: `SetWidgetAssociatedElement`,
`SetMonitorExtents`, `SetCrosshairMessage`, `MarkIndicatorShown`, `TrackMenu`, ...

## The guard and the generic relay

`native_gate_ui_exports` (`presentation/ui/replay/ui_exports.h`) redirects the export table entries of
every non-query code export (802 on 9.00) to 16-byte stubs; the common handler records
the call and tail-jumps to the original, so engine functions run with no stub frame.

- `'observe'`: every UI call outside the relay bracket in an admitted frame is counted,
  first calls as `UI_EXPORT_ROW` (name, tick, thread).
- `'block'`: exports named in `native_gate_ui_exports_block` are refused (the handler
  returns 0 without calling them). `tools/build_soak_overlay.py --ui-guard` blocks every
  game write the static census finds that the relay does not carry (234 on 9.00).
- relay (`native_gate_ui_relay = {Name='kinds'}`, with `'block'`): the call is refused and
  captured. Kinds come from the export's FFI declaration (U UniverseID, q 64-bit, i 32-bit,
  b bool, f float, d double, s string); UniverseIDs become portable keys (saved, or created).
  The probe sends the records in input section `0x58 'X'` (Lua, Python, C mirrors); at the
  apply tick every client, the caller too, maps keys back to its runtime IDs
  (`gate.runtime_of`) and calls the export through its original entry with a pointer typed
  from the kinds. X4 refuses some FFI symbols to extension code ("Access to FFI function ...
  is restricted!"); the pointer avoids symbol resolution.

Native check (3 November 2026, two clients, `native_gate_ui_exports_test`): client 1's UI
calls `AddPlayerMoney(100000)` at tick 600. `'observe'` counts it on client 1 only (and
the money then differs); `'block'` refuses it (`blocked=1`); with the relay
(`native_gate_ui_relay = {AddPlayerMoney='q'}`) it is captured on client 1, crosses the
relay, and both clients run it at tick 602 (`FFI_RELAY tick=602 slot=1 ... ok=true` on
each): 10,000 -> 11,000 credits on both at tick 605, session in sync.

`tools/dev/ui_export_census.py` derives the kinds from the UI's cdefs: 199 of the UI's
game writes take only scalars (`size_t` included), IDs and strings, and
`tools/build_soak_overlay.py --ui-relay` relays them (the 28 the relay code already carries
excepted) and blocks the rest. The rest take structs; only 14 of those are plain data
(`UIPosRot`, `Coord3D`: map editor spawns, build plots), the others carry pointers
(`UILoadout2`, `CrewTransferInfo2`, `TradeRuleInfo`, ...) and need per-type marshalling.
The return value of a relayed call is 0 on the calling client at the time of the click (the
action happens a few ticks later on every client); menus that use the return value (a
new build task's ID, say) need a follow-up read.

The UI also calls C functions registered as Lua globals (`GetPlayerMoney`,
`TransferPlayerMoneyTo`, `AddUITriggeredEvent`, ...). They do not pass the export table;
the UI looks them up by name on every call, so a Lua wrapper on the global is the guard
for them (the probe already wraps `AddUITriggeredEvent` for the census). X4's UI Lua has
no debug library, so the census lists all global functions and the C ones are told apart
offline (names the UI scripts do not define).

With `--ui-relay` the Lua-global writes are relayed too (`native_gate_ui_lua_relay`). The
wrapper encodes the call and returns nil. Every client then makes the call at the apply tick,
carried in the 'ffi' section as a record with index 0xffff and the global's name
(`tools/dev/native_gate_ffi_relay_core.lua`). Each argument carries a tag. A LuaID userdata
or a uint64 cdata is a component wherever it appears and travels as its portable key
(`gate.key_of`). The receiving client rebuilds it in the same form from its own ID
(`gate.runtime_of`). A plain number is a component only where the global's kind string has
`c`: in `TransferPlayerMoneyTo(fee, container)` both are numbers, and the kind string is
`-c`. `LUA_RELAY_KINDS` in `tools/build_soak_overlay.py` lists 19 globals with kinds taken
from the 9.00 call sites. `AddTradeToShipQueue` and `RaisePlayerInteractionEvent` stay
blocked: their trade offer and interaction IDs are not components. So does
`StartDiplomacyActionOperation`, which takes a table. A call that cannot be encoded is
refused and counted (`relay_refused=`). One gap remains: a component passed as a plain
number in a place not marked `c`, such as one of SetOrderParam's values, would arrive as that
client's runtime number. The Lua write test (`native_gate_ui_exports_test={tick=T,
slot='pK', via='lua'}`) calls `TransferPlayerMoneyTo(500, ship)` with the ship as a plain
number. Native check (3 November 2026, two clients, seed snapshot, `--ui-relay`): client 2's
call was queued (`relayed=1`) and both clients ran it at tick 602 (`FFI_RELAY ...
lua=TransferPlayerMoneyTo ok=true`); the session passed. Money and the ship's account both
read 10,000 before and after on both clients: the player's own ship has no account of its
own, so a transfer to it moves nothing. A visible check needs a container with its own
account (a player station or a managed ship).

## Stage A: a human census session

Both clients run on one PC (two windows); one person can play each window in turn.
Shared faction (`coop`), ships flown by wire, both guard layers observing:

```
python tools/build_soak_overlay.py --snapshot .local/snapshots/seed276944566.xml.gz --gate-dll .local/native-lockstep/build/x4lan_gate_64.dll --out .local/overlays/human-census --play-mode --drop native_gate_camera_anchor --set "native_gate_ui_exports='observe'" --set "native_gate_ui_lua='observe'" --players coop --players-arg=--source --players-arg=wire --players-arg=--orders --players-arg=none --window 216000
python tools/x4ls.py session --clients 2 --overlay .local/overlays/human-census --snapshot .local/snapshots/seed276944566.xml.gz --ticks 216002 --observe --lookahead 1 --timeout 12000 --steam-fix
```

Then, in each window: fly, dock, open the trade menu and buy, accept a mission, give a
ship an order, open the map. The logs (`clientK/engine-output.log`) list every UI write as
`UI_EXPORT_ROW` / `UI_LUA_ROW` with its tick; what is not presentation goes on the relay
list (or stays blocked).

## Player-activity soak

`tools/build_soak_overlay.py --players factions` (identities, script pilots, scripted orders
through the relay, the soak profile's determinism keys) on the seed snapshot: slot 1 keeps
`player` (the occupied ship), slot 2 owns its ship as `x4lan_player2`. 3 November 2026:
36,003 ticks (20 game minutes) in sync on two native clients; slot 1's attack order for slot
2's ship was refused on both (`refused_not_owner`), slot 2's own applied on both at tick 43;
the UI write census saw only presentation calls.

## Gaps

1. **Struct-argument writes.** The guard blocks or relays every game write the UI makes
   through the export table or a Lua global. The writes that take structs with pointers
   (`UILoadout2`, `CrewTransferInfo2`, `TradeRuleInfo`, ...) stay blocked until they have
   per-type marshalling.
2. **Missions, conversations, trade menus, research, diplomacy:** not captured.
3. **Money.** One `player` wallet, slot 1's. Pool factions' accounts are unused, so buy
   and sell for slots 2..N fail (deterministically).
4. **Player-centric MD.** Missions, encounters and notoriety centre on `faction.player`
   and `player.entity`, i.e. slot 1.
5. **About 1,041 engine functions read the player singleton** (virtual players report).
6. **Client-local reads in MD conditions.** MD runs on every client, but a few `player.*` properties answer from
   the PC it runs on; in the conditions of an instantiating cue that makes a runtime ID on some clients only, in a
   completing cue a cue state apart. Audit of 30 Nov (stock and DLC md/, every cue's conditions; issue 120):
   - fixed: md/setup.xml's two kill achievements, `player.camera.external` and `player.camera.zoom` (the
     showcase's cap4 split at 1,005; `native_gate_player_groups.xml`: neither fires in a session, the
     external-view stat is not counted, the zoomed achievement comes from an instance every client makes);
     `player.isinfullscreenmenu`, which the gate answers false in every session (`presentation/ui/menus/md_presentation.h`);
   - not local: `player.isscreenshotmode` (35 conditions: call videos, stories) reads a static string of X4.exe
     9.00 that only its destructor writes, false everywhere (it is not the HUD-off key); `player.isinconversation`,
     `player.isinfullscreencutscene` and `player.conversationactor` read the simulation; `player.debug` is constant;
   - fixed: `player.autosave.factor`, `player.autosave.available` and `event_game_saved` in md/notifications.xml's
     AutoSave tree (each PC's own autosave option; a save or a load on one client resets it there):
     `native_gate_quiet_notifications.xml` cancels the tree in a session, which saves by its own periodic saves;
   - open: `player.computer.isspeaking` in md/npc_usecases.xml;
   - tutorial starts only (none is offered in a session): md/scenario_tutorials.xml and md/tutorial_*.xml read
     `player.camera.yaw/pitch/zoom`, `player.holomap.*` (map open, targets, filters, editors), `player.input.*`
     (controller, mouse steering, first person, joystick, shoot at cursor) and `player.isdockuiactive`;
     md/scenario_combat.xml (the X4ep1 tutorial start) and the timelines' scenario_spacesuit_4 read
     `player.input.flight.*`, the local stick and throttle.

## Plan

| Stage | Goal | Work |
|---|---|---|
| A | Census of real play | Run the UI write census during a human session on each client (fly, dock, trade, accept a mission, order a ship). Classify every export seen: presentation (allowlist) or simulation (must be relayed). |
| B | Guard | `native_gate_ui_exports = 'block'`: a simulation export called outside the relay bracket fails (returns its failure value), counted. Turns every missing relay into a visible refusal instead of a silent desync. |
| C | Co-op actions | One shared faction (`coop`): relay the families stage A finds, in order of use: orders (exists), trade (buy/sell menus), docking services, mission accept/abort, money transfers. Each as a `P`/`U` section op executed through X4's own function in the slot's scope. |
| D | Separate factions | Per-slot faction with its own account: wallet operations on the slot's faction; relations already per faction. |
| E | Per-player missions and reputation | Through virtual players (step 6: MD activities per slot) or per-slot mission ownership; the hardest stage. |
| Test | Player-activity soak | Both clients run scripted actions through the command path (trades, docking, mission accepts, orders) at different ticks, with the census on: any write outside the bracket or any digest difference names the hole. |

Stage A needs a person at each client; B and the test soak can be built and run
unattended.

### Stage D: per-slot wallets (done on main)

Silver's trade work (main, 3 November 2026) gives every pool faction `x4lan_player<k>` its own
money account: `<account amount="0" />` in the pool library (here
`src/lockstep/base/libraries/factions.xml`) and the account created once at the fleet tick on
every client. Without one, X4 answers a faction's money from a dummy account holding a large
random sum. Live trade runs moved the slot's wallet exactly as planned on both clients
(5,000,000 -> 4,900,000 -> 4,925,000 cents). Missions (offers, briefings, accept, abort) replay
the same way (`native_gate_ui_replay`). What stays open is the generic relay's money globals
(`TransferPlayerMoneyTo` and the like): they still move the `player` wallet, not slot K's.

### Each player's own inventory (family `inventory`, 11 November 2026)

Every slot has its own player entity, and with it its own inventory. X4's inventory functions take "the
player" from the universe's player singleton, and slot k's scope makes slot k's entity that singleton on every
client. The family `inventory` (`tools/dev/native_gate_ui_inventory_core.lua`, native part
`src/native/engine/players/inventory/ui_inventory.h`; on in the session defaults, it needs the UI guard and, for slots
2..N, missions per player) turns each click on these stock buttons into one event of the client's slot. At the
apply tick every client checks the click against the world of that tick and then runs it whole, or not at all.

| Stock button | What runs at the apply | Where |
|---|---|---|
| Craft (inventory page, crafting bench) | resources out, product in, after X4's own resource check | the slot's scope |
| Confirm of an NPC trader or a lockbox | the price, then the wares each way; trader's stock, player's stock and money checked first | wares in the slot's scope, money in the slot's faction scope |
| Drop (inventory page) | X4's `DropInventory` for the slot's player, amounts checked first | the slot's scope |
| Install / dismantle an equipment mod | the build family's record, now also for slots 2..N | the slot's scope |
| Confirm of the blueprint or licence trader | everything bought and the price, after the money check | player faction (coop: every slot); factions: the slot's own company (its faction scope, its library, licences to x4lan_player<k>) |
| Research: start, cancel | `StartResearch` / `ClearProductionItems` on a module of the player's | as above |
| Terraforming: start, abort | X4's own `Can...` check, then the call | as above |
| Cancel on a station's ware reservation | the reservation both clients see (ship, ware, amount, direction) is found again and cancelled | as above |
| The embassy: an agent's ship, a diplomatic action's start and abort, an event's agent and answer | X4's own call after the page's own checks; the wares come from the headquarters' store, then from the player who clicked | player faction (one company: every player; own companies: each player for its own) |

A start's own inventory (kit part `inventory`) is added to the player who took the start: eight ticks into the
session, or twelve ticks after the hand-over for a player who joins. On a client of slots 2..N the menus read
that slot's own inventory (the presentation scope keeps slot 1's entity, so the two Lua readers answer per
slot there). An encyclopedia entry a menu or the HUD adds for what a player has seen (`AddKnownItem`) is sent once
and added on every client: one library, whoever saw it.

A player who joins a running session gets the others' inventories with the join data: the player entities of slots
2..N are the gate's own and in no save, so what each holds at the save tick rides the join package and the joiner
gives it to its own new entities before any inventory event runs.

Refused with an info line, nothing happens anywhere: the PAUSE, QUICKSAVE and QUICKLOAD keys and the save and
load menu keys while a session is live; a trader click in factions mode without the trade family; a trade of more than
60 different wares in one click (a trade of up to 60 goes out in parts that change nothing by themselves and runs whole
with its last event). Terraforming, diplomacy, blueprints, licences and research are each company's own for every player.

What nobody shares yet, with its reason: `REFUSED` in tools/dev/ui_guard_inventory.py. A menu call that no family of
ours sends has to stand there (tests/test_ui_refused_list.py).

Crew of slots 2..N in factions mode (18 Dec, a player's report "i cant reasign people to other ships as captains"):
the crew claims (`AssignHiredActor`, `PerformCrewExchange2`, `ReassignPeople`, `RemovePerson`,
`ReleasePersonFromCrewTransfer`) run in the slot's faction scope, as a ship's purchase, upgrade, repair and sale do since
30 Nov; before, every one of them was refused (`why=factions`). The personnel page's "Promote to captain" on a ship that
has one (`SignalObjectWithNPCSeed` with the old pilot, MD makes the swap) is the inventory family's kind 13 with a fourth
field, applied for every slot. In coop the players share one company: a crew claim is refused (`other_slot_ship`, its
own notice) only on a ship another player holds a post on right now (`uirep_ship_held_other`: at its helm or another
control post); the ship a player flew earlier and left (it stays that slot's ship until the player takes another) is
free to crew for everyone. In factions mode another player's ship stays refused for crew claims too.

No stock menu of X4 9.00 calls `ClearTradeQueue`, `MakeRepairPriority`, `ToggleFactionTradeRestriction`,
`SetNPCSkill` or `AddUnits` (the UI Lua has no caller), so there is nothing to share there; the guard keeps
refusing them. Still open:
`CreateNPCFromPerson` (a crew member made pilot of a
ship without one: it needs `SetEntityToPost` of the fleet entries in the same click) and the paint mod list of the ship configuration on clients 2..N (the native reader
`GetInventoryPaintMods` answers slot 1's there; the equipment mods use the Lua reader and are per slot).

Evidence. Run inv1 (11 Nov, two X4 on one PC, slots 1 and 2 of the ns8 session, scripted clicks through the
same capture a person's click takes): the two player entities were 432020 and 1447949 on both clients; seeds
into each reached only that player; slot 2's craft of two first aid kits ran on both clients, slot 1's craft
without the resources was skipped on both and its next one ran; each client's Drop was captured in the guard's
hook and ran for its own player on both; the amounts read at the end were equal on both clients; 0 digest
mismatches to tick 900. The same run showed the two faults fixed afterwards: the PAUSE key stopped the pressing
client's gate (reason 3) and with it the session, and client 2's own menu read answered slot 1's inventory.

Run inv2 (11 Nov, the same two clients, the fixes in): the same steps gave the same amounts; client 2's own menu
read answered slot 2's inventory (3 bandages after the seed, where inv1 had shown slot 1's 1); real key presses of
Pause, F5 and F9 into each game window arrived as the input actions PAUSE, QUICKSAVE and QUICKLOAD and were refused
on that client (six `PILOT_NATIVE_REFUSED` rows), no save file appeared in either profile, and the session ran to
its end at tick 7240 with 0 digest mismatches and 0 drops.

The trade menu's amount sliders. A slider of the map's trade menu plans on the ship's virtual cargo: it calls
`AddCargo` / `RemoveCargo` with the fourth argument true (`AddAmmo` / `RemoveAmmo` with the fifth) and computes
with the answer. The guard refused those like every cargo change of a menu, a refused Lua function answers
nothing, and the slider's handler then failed on the missing number, so a person could not set a trade amount.
The family runs the virtual calls, and the craft button's room check, at once on the asking client. Run inv3
(11 Nov, two X4): after the trade menu's open (`SetVirtualCargoMode`, the trade family's event) a virtual
`AddCargo` of 5 and of 7 answered 5 and 7, one of 100000 answered the 536 that still fitted; each client's
planning copy differed from the other's for some 2,300 ticks until its close, and the session ended at tick
3640 with 0 digest mismatches. Not run: a person's own hand on a slider, and the real menu from open to
Confirm.

A start's inventory. Every stock start gives its player the spacesuit's repair laser and the object scanner
through the start's inventory (the intro start also five limpet mines and the demolition tool); with the part
left out of every kit, as it had to be, players 2..N had neither. Run inv4 (11 Nov, two X4, the ns8 session with
its kits made again by `native_gate_session_start.py kits`, the published DLL build-st32): at tick 44 slot 2 held
no repair laser and slot 1 one (the save's); `KIT_INVENTORY tick=48 slot=2 why=window wares=2 applied=1` on both
clients; at tick 100 slot 2 held one laser and one scanner on both and client 2's own menu read showed them;
0 digest mismatches to the end (tick 3640). Not run: the same for a player who joins (twelve ticks after the
hand-over).

The join hand-over's calls. Run inv5 (11 Nov, two X4, no join): the saver's state text listed slot 2's wares (the
kit's laser and scanner, then two seeded bandages); a catch-up from a text asking for five bandages and a needle
gave slot 2's own player entity the three bandages and the needle it lacked, on both clients, slot 1 untouched;
0 digest mismatches to the end. So reading and filling a slot's player entity by its ID works on the gate's own
entities. A real join with it (a player present with items, another one joining) needs three X4 and has not run.

Not run in the real game yet: the trader, the blueprint and licence trader, research, terraforming, a cancelled
trade deal, the mods of
slots 2..N, a trade in parts, the shared encyclopedia entries (mocked tests and the C tests
only), and any of it across a hot join (the inventories' ride in the join data is mocked-test only too: it needs
three X4, one more than this PC runs).

### Several players on one ship (5 December 2026, in progress)

Coop: every player's ship belongs to the one player faction, so X4's own permission checks pass for another
player's ship. What works:

- **Boarding by anyone.** The map's boarding context (create the operation, add an attacker ship with its marines
  per tier, start, update, abort) is a claim of the UI replay's assets family (`presentation/ui/menus/ui_build.h`): captured on
  the client that makes it and run by every client. A pilot and a player on foot or at a post start it the same
  way. In factions mode it runs in the slot's faction scope. A boarding ship that is another player's is refused,
  like every claim on another player's ship. Live 5 Dec (b1d): two operations, pilot and on foot, in sync.
- **A post of another player's ship.** A slot 2..N on foot in another ship of its faction may sit at that ship's
  secondary posts (gunner, engineering, navigation, comms) while its owner flies it (`players/on_foot/pilot_foot_slots.h`
  `pfslot_sit_post_aboard`; the seat's `aboard` ship). Its own ship stays its own. Player 1 takes such a post too:
  its click is X4's own seat action, run by every client, and the gate keeps player 1's own ship as its ship
  (`presentation/ui/menus/ui_compslot.h` "post aboard", `players/on_foot/pilot_foot.h` `pfoot_post_other`). Live 5 Dec (g3, 3 players,
  150 ms, in sync 16,240 ticks): player 1 went aboard player 3's docked yacht by Go to Ship, sat at its gunner post
  and kept it through player 3's undock and flight until it got up. The pilot seat of another player's ship stays
  refused for everybody.
- **Getting aboard.** X4's transporter takes a walking slot between rooms and ships of one container tree (a
  docked fighter's cockpit, the carrier's bridge: `players/on_foot/pilot_foot_transport.h`). A walking slot that sits in
  another ship of its faction that no player holds is seated there and that ship becomes its own (`pfslot_reseat`).
- **Go to Ship.** On foot at a station, the docked menu's "Go to Ship" (and the undock key with more than one ship
  there) lists the player faction's ships docked at that station: in coop also another player's ship. Picking it
  is X4's `TeleportPlayerTo`, captured for player 1 on foot and for a walking player 2..N and run by every client
  (`presentation/ui/menus/ui_compslot.h`, header "go to"): the player stands in that ship's cockpit or bridge where X4 puts its
  own player, never in the pilot seat. Live 5 Dec (g1 and g1b, 3 players, 150 ms, in sync 16,240 ticks, player 1
  far away): player 2 left its docked scout this way into player 3's docked yacht, took the gunner post, and kept it
  while player 3 undocked and flew 14 km. Player 1 boards the same way (g2b: player 1 into player 3's docked yacht,
  aboard on foot through the undock and the flight), and a player may go to its own docked ship this way too. The map's remote teleport (it needs research; X4 fades and moves the player later) stays refused.

Open: a save or a hot join while a slot sits aboard another player's ship (refused as on foot for now), the pilot
seat of another player's ship with the owner's priority, turret groups per player, factions mode.

### Menu latency (7 December 2026)

The 0.26.3 playtest found the menus slow to answer, and a ware chosen in a popup slow to show. A menu's
world-changing call (an order, an order's parameter, a default behaviour, a trade, a mission's accept) is an input of
the clicking player's slot: every client makes it at the same step, the input delay D after the click (about 0.2 s at
a 150 ms round trip). The stock menus read the world back right after the call and draw it, so in a session they drew
the world from before the click, and most panels are not drawn again until something else asks: the map's ship
information and behaviour pages never by themselves (its object list every 2 s). A click's result showed at the
player's next click; a new default behaviour was lost from view altogether (the behaviour page leaves its planning mode
when it finds no planned order), which is why the playtest's friend chose the mining routine twice.

`native_gate_ui_menu_catchup` (a session default; display only, each client for its own player's clicks, every slot;
`X4LAN_UI_MENUS` in `tools/dev/native_gate_ui_replay_core.lua`):

- **Catch-up.** When a record of this client's own slot has run at its apply (applied or refused), the open map's left
  and right panels and the dock menu are drawn again in that frame, by their own refresh (the map's in its own
  onUpdate, never while one of its sliders or drop-downs is held). So are the research, diplomacy, terraforming,
  player information (rules, accounts, standing orders, themes, personnel) and crafting menus (a sweep of 9.00's stock
  menus for a read of the world right after a deferred call: about 40 such handlers, most of them stale until the
  player's next click). An events-family record (a mission's accept) is drawn again 15 steps later too, when MD has
  made what it makes.
- **The behaviour page** gets its planning mode back when it reads the planned order its click made (where the orders
  page module `K.order_page` of contrib/ferrite-orderbtn is armed, that module keeps the planning page itself and this
  part stands aside).
- **A chosen ware shows at the click.** Until the record of an order parameter (a ware, a ware basket) has run here,
  `GetOrderParams` answers this client's menus with the chosen value laid over the world's; the apply ends it, and the
  catch-up then draws the world's value, so a refused choice is corrected in view. Other parameter kinds wait for
  their apply.
- **One helper for a page that waits for its own call** (`S.menus.wait{...}`, `R.menus.wait` from another core): a
  page that reads the world back at the click names the call it waits for (a pattern of the landed record, a key such
  as a station or a container, optionally a world read that must hold after the apply, for calls X4 takes a step
  later), its pending view (on at the click, off at the end) and its redraw (the map's or the dock menu's own, or a
  function of the page, run once where a person's click runs). It ends when that call of this client's own slot has
  run here, or after 10 s (drawn anyway: the world decides); `any=true` takes another player's call, `landed=false`
  opens it at a call's own apply for its world read alone. Rows `UI_MENUS_WAIT name= state= ticks= landed=`. The
  station plan and the ware exchange (contrib/ferrite-stationbuild) wait this way; the orders page's redraw
  (`K.order_page`) is to move onto it at the merge.

View-only actions (the map's tabs, its selection, the information pages, the right click, the trade menu and its
slider) never went through the relay: they changed nothing in the world and showed at once already. What cannot be
removed is D for a change of the world: every client must make it at the same step. With the catch-up a world change
shows D steps after the click (plus the frame that draws it), not at the next click; the chosen ware shows at once.
Nothing of it enters an input, the receipt or the digest.

Measured live by `tools/dev/action_tests.py menulat` (each player in turn, player 2 in another cluster, 150 ms round
trip; `--set native_gate_ui_menu_catchup=false` is the run without it). 7 Dec, the second test PC, hotfix X4, all DLCs:
before (run mloff2, catch-up off: 0.6-0.7x real time, about 22 steps a second, in sync 10,805 steps) and after (run mlon3:
0.85-0.93x real time, in sync 10,806 steps, six world captures equal). Steps from the click to the frame the menu's own
data shows the result, player 1 / player 2 (world: the world had it; D: the click's own record ran here; never: not
within 300 steps, 15 s). X4 alone draws all of these in the click's own frame.

| Action | Before | After |
|---|---|---|
| The map's tabs, a fleet miner selected, its behaviour page, the right click | 0 / 0 | 0 / 0 |
| The trade menu opened / its amount slider | 1 / 0 | 1 / 0 |
| A new default behaviour (mining routine) | never / never (world 5) | 7 / 7 (D 6) |
| The same clicked again (the friend's way round it) | 0 / 0 | 0 / 0 |
| Its ware from the parameter's popup (the playtest's tooltip) | 42 / 66 (world 5) | 0 / 0 (world 6) |
| The behaviour page's Confirm | 59 / 50 (world 5) | 7 / 7 (D 6) |
| An order from the right click (Dock at) | 6 / 6 (D 5) | 7 / 6 (D 6 / 5) |
| The trade menu's Confirm (the menu closes; the trade lands at D) | 0 / 0 | 0 / 0 (D 7 / 5) |
| A mission offer accepted (the mission list's data) | 5 / 5 (D 5) | 7 / 5 (D 7 / 5) |


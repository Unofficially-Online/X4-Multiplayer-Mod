# UI inventory family: history

What was found, and why the code is the way it is. The modules: `players/inventory/ui_inventory.h` and its Lua
surface `players/inventory/lua/ui_inventory_lua.h`; the family's Lua half is `tools/dev/native_gate_ui_inventory_core.lua`. Newest last.

## 11 Nov 2026: each player's own inventory

The family is Lua: a click on a stock button becomes one Lua-run event of the client's slot (op `UIINV_OP_CLICK`:
a kind, then the Lua codec's arguments) and runs on every client. The inventory kinds run inside that slot's scope,
where X4's "the player" is the slot's own player entity, so the inventory is its own.

What Lua cannot capture is here, as claims on the UI guard's entries (ui_guard.h; docs/LOCKSTEP-REGISTRY.txt
section 3):
- Drop: the inventory menu's Drop calls the FFI export `DropInventory(entity, lockbox, wares, count)`
  (menu_playerinfo.lua `buttonInventoryDrop` and its drop-all). In a local phase of the capturing client the call
  becomes a kind 3 event of its slot in the codec's own bytes (count; the lockbox macro or nil; then ware, amount
  pairs). The menu gets true, and X4's function does not run on that client. The Lua half checks the amounts
  against the slot's inventory at the apply and calls the export for the slot's player inside its scope.
- The menus of players 2..N read "the player's" inventory in the presentation scope, whose player singleton stays
  slot 1's entity. The Lua half reads slot k's entity by its runtime ID instead (`gate.ui_inventory_player`).

The same day: blueprints and licences, research, terraforming, and a trader on the player's own station; then a
station's ware reservation can be cancelled.

The recorder: the exports the stock buttons of the Lua half's scopes call (`AddPlayerMoney`, `LearnBlueprint`,
`StartResearch`, `ClearProductionItems`, the terraforming start and abort, all void; and
`CancelPlayerInvolvedTradeDeal`, whose check-only form the guard passes as a query). While a scope is open on this
client (`gate.ui_inventory_scope(1)`, the UI thread) such a call does not run: it becomes a row of the record,
`name<tab>argument...<newline>` (a UniverseID and an int64 in decimal, a string as it is), which the scope's end
hands to Lua; the click's event carries it. The menu gets nothing for the void calls and "done" for the cancelled
deal, which then hides the row until its next refresh, as after X4's own true. With no scope open the claim declines
and the guard's own rule applies (refused, as before the family). If a call does not fit the record, the whole click
is refused.

At the apply the guard passes, so the Lua half calls the exports itself. Slots 2..N need missions per player, whose
call scope is the slot's scope; without it, with a call that does not fit, or for another entity's inventory, the
call is refused here (a row, and the info line through the replay's refusals) and nothing runs.

## 29 Dec 2026: the embassy's page (kind 15)

Two players of 0.29.5.6 clicked on the embassy's page and nothing happened: X4's five diplomacy calls change the player
faction's own agents and operations on the PC that clicked, so the UI guard refused them for every player.

What X4 keeps (9.00). One operations manager for the whole game holds the running and the ended operations; each has an
owner faction, and every list and every wait is read by "the owner is the player faction". The agents, the influence and
the known gifts are in X4's player object. Two stock scripts do the rest (`md/diplomacy.xml`, `md/npc_agent.xml`): the
price at the start, the roll of the dice, the wait, the reward. They act on every operation, whoever owns it, for
`faction.player`.

So for one shared company the calls only have to run on every PC in the same step. `SetAgentDiplomacyShip`,
`AbortActiveDiplomacyActionOperation`, `SetDiplomacyEventOperationAgent` and `SetDiplomacyEventOperationOption` are
exports: the recorder has them (the ship's check-only question passes the guard as before). `StartDiplomacyActionOperation`
is a Lua function: the scope records it as it does the inventory ones. The Lua half makes the events and the checks:

- An event's operation number comes from the registry that numbers the orders too, so it is each PC's own. The wire has
  its start time, its kind and its place among those alike.
- X4's call itself asks nothing (a busy agent, a wait not over: only the page asks). Two players of one company see one
  page and may click in the same second, so the apply asks all of it again.
- The script takes the price behind the step the operation begins in, and an abort gives nothing back. Two clicks of one step
  are paid from one purse: the apply counts what the step's earlier clicks cost (`D.cost`; asked for by the second reader).
- X4's script takes the wares from the headquarters' store first and the rest from `player.entity`, player 1 on every
  PC. What the store lacks goes into it from the player who clicked, before X4's call.
- Start takes its agent off an event first. In a scope's list the exports stand behind the Lua calls, whatever came
  first; `finish.diplomacy` puts the release before the start (found by the unit test).
- With two headquarters in one company our menus list the player's own first; X4's diplomacy knows the company's first
  one alone (`player.headquarters`), so this page keeps X4's order.

A ship that is any player's own is not given to an agent: every PC knows each player by it.

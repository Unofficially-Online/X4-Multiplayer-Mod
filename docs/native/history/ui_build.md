# UI build: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/ui/menus/ui_build.h`. Newest last.
The study: reports/LOCKSTEP-UI-BUILD-20261101.txt. Lua half: tools/dev/native_gate_ui_build_core.lua.

## Claims instead of refusals (Nov 2026)

The UI guard (ui_guard) hooks every inventoried entry already. The build and assets families claim some of its FFI
entries by name (`uibuild_claims`): in a local phase a claimed call is encoded into this client's open batch instead of
being refused, the menu gets a predicted answer and X4's function does not run. Simulation, MD, the probe's own frame
and the apply pass untouched (the guard's rule).

## Batches

Every claimed call one client's UI makes between two probe frames (a click handler runs inside one frame), together
with the Lua C globals the Lua core adds (gate.ui_build_add: money inside a commit scope, SetComponentName, a repair
signal), is one batch. An event of another family closes the open batch first (uirep_push), so every event of a slot
stays in call order. A batch goes out as parts (op 0x50, at most UIBUILD_PART_DATA bytes each) through the replay's
queue, all of them or none; every client runs it when its last part applies, in the probe's frame, canonical, record by
record (Lua records by the Lua core). A batch whose parts arrive torn is dropped on every client alike.

## Predicted answers

What the menu reads in the same frame: void nothing; bool true; a call that has a check-only flag answers with X4's own
answer to the same call as a query (PerformCrewExchange2, AssignHiredActor, TakeShipFromInternalStorage). AddBuildTask6
answers a token that only SetBuildTaskTransferredMoney takes (in the same batch it becomes the real build task ID at the
apply, and is skipped when X4 answered 0). ReserveBuildPlot answers 0 (the map then selects nothing; a PayBuildPlotSize(0)
in the same batch takes the new plot). A PayBuildPlotSize right behind ExtendBuildPlot runs only if that answered true at
the apply, and with the plot's size and centre read at the apply (the menu read them before the extension ran).

## Which slots may use what

Coop: every slot (the player faction's wallet and ships are shared). Factions mode: slot 1, and for slots 2..N the
claims that run in the trade family's faction scope (X4's player faction = the owner of slot k's ship for the length of
the call): the station construction, the plot, its money, and (30 Nov) a ship's purchase, upgrade and repair (the ship
configuration's build task and its money) and a ship's sale; a player 2 company could not buy or sell a ship before.
Every other claim stays slot 1's there.

Mods from the inventory: X4 takes the mod's parts from "the player" (the eleven mod exports read the universe's player
singleton), so slot k's record runs inside slot k's scope (mission_owners `mpp_call_enter`, missions per player's call
scope: the singleton is slot k's own player, the parts its own inventory's); without missions per player slot 1 only.

Another player's ship is never this player's to rename, crew, sell, store, upgrade or mod: a manual test of 0.24.0
found its menus offered it as the player's own. Such a claim is refused at capture and skipped at the apply by every
client (`uibuild_other_ship`); the menus grey it out now (native_gate_ui_replay_core.lua K.other_ship_menus).

Refused at capture means nothing ran anywhere, with a row and the info line; a batch that breaks the rule anyway is
skipped record by record by every client alike.

## Boarding (5 Dec)

Nobody's boarding was captured: the guard refused these exports in its conflict group. Now the boarding context of the
map (buttonUpdateBoardingOperation, addShipToBoardingOperation, the abort) is claimed: the operation on a target for a
boarder faction, its attackers (a ship and its marines per tier: two arrays with one count after both), its start. The
faction is the call's: "player" in coop; in factions mode the calls run in the slot's faction scope. A boarding ship
that is another player's is refused.

## Wire format

batch = version | record count | records; record = kind ('N' a claimed call, 'L' a Lua record) | id | flags (1: runs
only if the record before answered nonzero; 2 for 'L': made inside a construction scope) | length u16 | payload.
Strings are kept once per batch (0xff literal, 0xfe NULL, else the index of an earlier literal). Components are tagged:
0 zero, 1 runtime ID + portable check (UIREP_REF), 2 the answer of an earlier record of the batch.

## Receipt

UIBUILD_1:tick:batches:hash folds every completed batch and every record's answer; it joins the pilot receipt. With the
station plans' ID counter kept canonical, `:C<counter>` follows (ui_construct).

## Fail closed

A claim the guard table does not hold, a pin that differs, a stock struct layout that differs (Lua checks the cdefs with
ffi.offsetof at the arming), a malformed batch, references that differ, a fault in a replayed call: arming refused or
stop 164.

## A plot's size (29 December 2026)

The station's build menu fell at every opening (row 242; players' games on 0.29.5.6 and 0.29.6, player 2's PC alone:
X4's rows "Start value is bigger than max select value" and "Failed to create view for menu StationConfigurationMenu").
X4's plot sliders send a change (the new kilometres less the size the menu read last) through `ExtendBuildPlot`, which
only adds and knows no limit; the 20 km an axis stand in the menus. Each time a slider is let go the menu reads the plot
again: in a session the size was still the old one, the slider jumped back, the player drew it there once more, and the
same growth was added twice. Once both halves of an axis are more than 20 km together no slider can show it and X4
throws the menu away. Now the capture sends the size to reach (record flag 4, `plot_size.rs`), the menus read this
player's own size until it has landed (`gate.ui_build_plot` behind `Helper.getPlotData`, `K.plot_reader`), and the apply
works out X4's addition from the plot as it stands on every PC and holds growth at X4's own limit. Counters in
UI_BUILD_STATUS: `plot=` sizes asked for / counted from an own size on its way / axes held at the limit, `plot_at=` the
halves of the plot resized last. Not covered: two players of one company at the same plot in the same moment, one making
it smaller while the other's building plan is on its way (the smallest size is asked in the menu alone, as in X4). The
native Linux half sends X4's own call as before.

## The loadout of a lost ship (30 December 2026)

"Edit" of a ship that waits to be built again opens the ship configuration in the mode upgradefleetunit; its Confirm calls
SetFleetUnitLoadout (0x2000a0: the unit's number, the macro's name, a UILoadout2). No family had it: thrown out by the UI guard
for every player. It is the last claim of this family (`UsL`), in the slot's faction scope as a build is. `U` is the unit's
number, alike on every PC; the company is the one whose fleet lists it in X4's map of the fleets (the faction family's
`uifac_unit_company`): no such unit at the click is refused (unmapped), at the apply skipped (gone, or owner for another
company's).

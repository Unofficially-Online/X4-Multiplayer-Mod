# HUD zone: history

What was found, and why the code is the way it is. The module: `players/camera/pilot_hud_zone.h` and its Lua surface
`players/camera/lua/pilot_hud_zone_lua.h`. Newest last.

## How X4 makes the HUD's target elements (9.00, read in the image)

The HUD's target elements are UI messages (`UI::ICom::Message`) that the UI's message manager (`CMessageManager`,
global 0x6cf2788; `UI::CUIController::Init` copies it to 0x38f4c38, where its sources read it) makes from its
sources. The manager keeps "the player" at +0x60, set through 0xaea500, which tells every source (their vtable slot
570, with the old player). Its sources sit in a map: header node at +0x20, first node at +0x40; a node has +0 parent,
+8 left, +0x10 right, and its sources as a vector at +0x28..+0x30.

The sources of the objects in space are `UI::ICom::AdjacentZoneScanner` (vtable 0x2beea08) and its three subclasses
`BasicMessageSource`, `FastObjectSource`, `PlayerCapShipSource` (vtables 0x2bec628, 0x2be59a0, 0x2be7d78), each with
the scanner's slot 570 (0xad8dc0) and 569 (0xad8f00). Slot 569 runs once (flag +0x18) and calls slot 570. Slot 570
moves the scanner's listeners of `changedzone` (0x57) and `changedhighwaysection` (0x4b) from the old player to the
manager's player and runs the rescan 0xad8f30 with the thread's time (thread record +0x300).

The rescan walks from the manager's player up the parents (+0x70) to the first zone (IsOfClass 0x6d, vtable
+0x11e8). That ONE zone is kept at the scanner's +0x28. It drops the old zone and its adjacent zones (zone +0xc0,
kind 6), listens for `tempzoneadded` / `tempzoneremoved` on the new zone's sector, and adds the new zone and its
adjacent zones: every object in them gets its message (0xada4b0 -> 0xada9f0 -> 0xada7a0), and the HUD shows a target
element for it while its conditions hold. Gates and mission objectives come from other sources (points of interest,
`UI::ICom::MissionObjectiveScanner`) that do not ask the player's zone.

## 24 Nov 2026: player 2 could not target ships

In a game continued from a save, player 2 could not target ships, and the boxes were missing around nearby objects,
while gates and the mission's target ship kept theirs. A fresh session targeted fine.

The manager's player is X4's own player on every client (the on-foot module puts it back every pass), and the rescan
runs from X4's events on that player, outside any presentation scope. So on client k the scanners held slot 1's zone
and its neighbours, never slot k's. Ships around player 2 had no message: no box, nothing to target. The fresh
session had started both players 300 m apart in one zone; the continued game had them in two zones of one sector,
and player 2 then flew to another system.

Fix: on client k (k = 2..N, its own slot), every UI frame inside its presentation scope (pilot_present's UI move,
after the scope opens, before X4's UI move), the zone of X4's player there is compared with each scanner's +0x28.
In the scope that player's parent is slot k's room, so X4's own walk finds slot k's zone. A scanner holding another
zone is rescanned by X4's own slot 570, with the manager's player as the old one: no listener moves, the rescan alone.
A rescan X4 makes outside the scope is put right at the next UI frame. Only started scanners (+0x18), only while the
manager's player is X4's own; the scanners are collected first, then rescanned. The scope routes every runtime ID
the rescan takes to the UI's local list, and the thread's simulation random word is held around each call, so the
simulation does not change: the messages, their listeners and the HUD are this client's own. A fault in X4's rescan
ends the module on that client (`faults=`, the HUD as before), not the session.

## 3 Dec 2026: X4's own rescans from events

In a live three-player game with player 1 parked in another sector, player 3 had no station or ship boxes.

The scanner's handlers of `changedzone` (slot 114, called by `U::ChangedZoneEvent`'s dispatch 0x9b5020 through
vtable +0x390: listener, sender, time, new zone, old zone) and `changedhighwaysection` (slot 118, called by
`U::ChangedHighwaySectionEvent`'s dispatch 0x5be230 through +0x3b0: listener, sender, time) are both 0xad92e0, the
rescan. The highway's update 0x5f7a50 posts `changedhighwaysection` to X4's player (universe +0x230) for ANY highway
whose attention is 8 or more when the view's offset along it crosses a section, with no highway in the event. Stock,
only the player's own highway has that attention. With every player's highway at that attention
(`native_gate_highway_players`, the view points), every client's scanners got the event whenever any player flew a
highway, and on client k each one rescanned to slot 1's zone outside the scope; the fix above put slot k's zone back
at the next UI frame. Each rescan removes every message and adds them again, with their target elements. Client 3's
log showed rescans from slot 1's zone a few times a minute, then at 40 of 60 UI frames; the HUD's target elements
stopped and player 3 had no box at all from then on. Player 1 itself rescans its own zone at every such event.

Fix (armed on every client): slots 114 and 118 of the four vtables point at this module's handlers (compare-and-swap,
checked against 0xad92e0):
- On client k (k >= 2), outside its scope, with X4's own player in the manager: X4's rescan is not run (`deferred=`).
  The scope pass compares the zone as above. A deferred section event while slot k is in a highway (class 0x33)
  rescans every started scanner on slot k's highway, at most once per 30 UI frames (`forced=`).
- Otherwise a section event while the manager's player is not in a highway is not run (`skipped=`: no highway of its
  own moved; stock never posts it then). Everything else runs X4's handler as before.
- Every handler call that runs X4's rescan holds the thread's simulation random word (`rng=` counts the calls it
  moved), on every client alike, so no client's choice of rescans moves the simulation.

Not covered: client 1 rescans at every section event while player 1 is in a highway, as stock does for its own.

Pins (they refuse the arming; the probe asserts): 0xad8dc0, 0xad8f30, 0xad8f00, 0xaea500, 0xad92e0, the section
event's dispatch 0x5be230, the four vtables' slot 570, and their slots 114/118 (0xad92e0).

## 24 December: the rooms of a dock player 1 reached in another player's ship

A host could click on nothing and talk to nobody on a station, for 5,783 steps, after riding there as a passenger in
player 2's ship (0.29.0.2; no target in 13 room changes; it ended when that player flew off in a ship of its own).

X4's three room scanners on foot (0x2be8f70, 0x2bed820, 0x2be47b8) know a room only by PlayerVisibleRoomAddedEvent
(0x167), posted to X4's player (universe +0x230) and only for a room that was not near before. "Near" (0x772190) is
every room of the outermost container: a docked ship's passenger is near all rooms of the station. Two places post it:
- U::Player's change of parent (0x702f40): the player walks.
- U::Ship's change of parent (0x7ccdf0): the ship with the player in it docks or leaves.
X4 docks a player's ship from that player's own Move (0x7113e0: 0x731560, 0x7d0de0, 0x540530, the connect). The Move of
player k runs in slot k's scope (player_timer.h), so "X4's player" is player k there and the rooms are told to player
k. Player 1, walking in that ship, is not told; when it walks out nothing is new, so it never is.

On the PCs of players 2..N the room pass (pilot_hud_rooms.h) finds such rooms by itself. It now runs on player 1's PC
too, in its UI move outside any scope, and adds what X4 did not tell. No presentation is installed on that PC, so the
UI entry there is `ophud_ui_move` (own_predict_hud), never `pres_ui_move`: the first version hung in the latter and was
never called (found by reading, before a game). The test goes through the installed entry. Local to that PC. X4MP_FIRST_ROOMS=0: off.
Status: `hud_rooms=` of the pilot_present row, fourth number: listeners added.

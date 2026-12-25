# Pilot room attention: history

What was found, and why the code is the way it is. The module:
`src/native/engine/players/slots/pilot_room_attention.h` (today `lockstep_pilot_room_attention.h`).
Newest last.

## Players 2..N's autopilot ended unheard at zone changes (24 Nov)

Players 2..N's autopilot ended by itself, unheard, at some zone changes: the drop out of travel, a gate, an arrival.
The ship cruised on until the player pressed Shift+A again. The mission sweep reproduced it for both players
(gm:GM_DeployInPlace), always at the same tick, with the pilot AI diagnostic rows on: a zone change of player 2's ship
set its cockpit's attention 9 -> 5 -> 9 within one tick. The cockpit passed each level down to player 2's player
object and on to its ship computer (the chain 0x83afe8 -> 0x3d6fc2 -> SetAttention 0x3d5660 -> the room's notifier
0x76e6da -> the propagation 0x3d5880). move.autopilot runs only from attention "visible", so its stack heard its
entity's change (AICallStackContext 0x1062e30), AIDirector::Move switched the context to the level-5 block, which
holds nothing, and the script ended without its own end (at 0x106e629): autopilot on, nobody listening.

## What X4 does for its own player (9.00)

A room's attention (0x76e520, slot 703 of U::Room, U::Cockpit and U::ControlRoom) is inroom (11) when the room is an
ancestor of X4's player (Universe +0x230), else 10 on that player's ship, else what its ship has. An entity
(0x753350) takes the attention of its first class 0x16 ancestor, and the propagation hands an entity child its
parent's level as it is. X4's player sits in an inroom room, so its computer stays at 11 through every zone change
(the watch rows showed slot 1's computer at 11, slot 2's at 9).

## The fix

A room that is an ancestor of a seated player 2..N (the player's parent chain, +0x70 upwards: its seat, or the room
it walks in) is inroom too, as X4 makes its own player's. The other rooms of that ship keep X4's answer: there is no
adjacent-room rule for players 2..N. Every input is simulation state (the slots, the player's parent chain), the same
on every client.

The hooks are the three vtable entries of slot 703 (data, written by compare-and-swap), pinned with the compute's
bytes and the entries. They go in at the seat with the slots' hooks and come out with them. U::DockingBay shares the
compute but not the notifier and holds no player, so it is not hooked (wrong, and mended on 25 Dec: see the end).

The pass (frame thread, no scope open): a seated player's room below inroom is recomputed once by X4's own
SetAttention (0x3d5660(room, 1), pinned). Only a room X4 itself recomputes (+0xd1 set) is asked. So the player and
its computer start inroom at the seat and wherever it walks.

## With view points

native_gate_view_points rewrites the compute's g_Universe load (0x76e572) and SetAttention's call of slot 703
(0x3d567d, to view_attention, which runs the object's slot 703 once per view point and keeps the highest). The hook
here is that slot, so view points ask it too. The pins read those two sites as X4's (view_as_original).

## The booth of a landing pad had no floor (25 Dec)

A player who came to a small landing pad by transporter stood for about a second in the booth at its edge and then
fell through its floor, 51 m down to the dock below: 15 of 15 arrivals of player 2 in the logs of three test
machines. In a player's log they came to rest inside the booth under its floor: the panel out of reach, the door
above them, no way back to their ship.

A landing pad (U::DockingBay) is a room as well and has the same slot 703, but it was left out of the hook above. X4
makes the pad under its own player inroom; for our players it stayed at the level their ship or the station gives it
(7 in those logs), and at that level the booth has no body to stand on. The cure of 14 Dec for this fall (view points,
evaluate.h `view_arrival_level`) stands in the C half only, and the library is built from the Rust half.

Now the pad's entry is hooked like the other three, for every player and every way in (transporter, map, on foot).
Its notifier (0x534690) calls the room's first and adds the pad's own effects and lift, as for X4's player. The row
names how often it answered: `ratbay=`.

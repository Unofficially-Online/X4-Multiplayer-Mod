# Foot transport: history

What was found, and why the code is the way it is. The module: `players/on_foot/pilot_foot_transport.h`, a part of
the foot bodies' room change (`pilot_foot_body.h`). Newest last.

## How X4 carries its player (9.00, pinned)

The transporter menu's "Travel to" is the export TransportPlayerToTarget (0x1bcc70) -> the execute of
U::TransportPlayerToTargetAction (0xef3bf0). For a place (not a zone) it reads the floor under X4's player from its
FirstPersonController (the component +0x390 and its part +0x398, whose connection is +0x170), finds the target's
connection by its name, starts the two transporters' effects on the player (0x73b410, 0x73b390), and posts
U::PerformTransporterTransitionEvent to the container (class 0x6f) a setting's delay later. The event: vtable
0x2baa770, dispatch 0x9ab1d0 (vtable slot 2), the source's ID +0x18 and connection name +0x20, the target's ID +0x48
and name +0x50.

The container's handler (U::Container vtable slot 25, 0x3f67d0) calls 0x445bf0(container, out, source, its
connection, target, its connection, entity = none, time) -> 0x445fc0. Every entity in the container's tree that
stands on the source transporter gets a U::ChangeRoomEvent with the target's room and a place: the entity's transform
in the source's room, taken relative to the source transporter (0x74be30 for the connection, then
Component::GetTransformRelativeTo 0x3db8a0 into the room), and put at the target transporter the same way, flags 1/1.
U::Entity vtable slot 24 (0x55d2a0) then connects it to that room with the place or, in the same room, sets the
place (its vtable offset 0x1468) and posts TransportedToOffsetEvent and EntityTransportationFinishedEvent.

0x445fc0 takes an entity only when the connection of the part under it (+0x170) is of the source connection's group
(+0x120) and carries the transporter tag (bit 59 of the connection flags +0xf0).

The room a transporter's entities stand in, as 0x445bf0 finds it: the nearest walkable room (class 0x54) from the
transporter's component up to its container (class 0x6f), else the container's own room (+0x410, a class 0x19 room:
a small ship's cockpit).

## Why players 2..N were not carried

A walking slot's player is not in the container's tree (its parent is the gate's upward pointer), so X4's carry does
not find it.

## The fix

For a slot 2..N that walks:
- capture (`ui_compslot.h`): the menu's "Travel to" of a walking slot is the same event as slot 1's (the command's
  class, the target and its transporter connection's name).
- apply: X4's own export in the slot's scope, where its player is X4's player: the floor under the slot's player, the
  effects, the event to the container, all X4's. The gate notes (slot, target ID) for the event. Slot 1's own travel
  is noted too, so its event is not taken for a slot's that goes to the same place.
- dispatch: the event's dispatch entry points at a wrapper; an event whose target ID a slot noted is that slot's.
- carry: for a slot's event the handler's call of 0x445bf0 points at a wrapper that carries the slot's player instead
  of X4's search, which would carry whoever else stands there and never the slot's player. The two transporters'
  transforms come from X4's own two routines, the player's own from GetTransformRelativeTo, and the same
  re-expression (`pftr_place`). Then the upward pointer goes to the target's room and X4's own handler 0x55d2a0 runs
  with (room, place, 1, 1); it finds the player in that room already and does the rest (the place, the two events).
  MD hears the change of object and room as for a walk (`pfbody_room_notice`).

A noted travel whose event never came is forgotten after 900 ticks; eight are kept at most (the oldest goes).

Stopgaps, named as such: nobody else who stands on the transporter with the slot is carried by the slot's event; a
slot's player that stands on a transporter when another player travels is not carried.

Status (the bodies row): `travel=installed/noted/carried/skipped/idle`. Idle: the slot did not stand on the source
transporter, so nobody was to be carried; in a small ship the menu's only target is its own cockpit.

## The ship's pilot took a seated player along (29 Dec 2026)

Player 1 came back from the spacesuit into a battleship and clicked the pilot's seat from the place where he had come
aboard, which is the ship's transporter. X4's click told the captain to leave. The captain walked to that transporter
and used it (the script action activate_transporter, which calls the same 0x445bf0), and X4 carries everybody who stands
on it: the player was in the crew's quarters 7 s later, and from there no click finds the seat. The same happened with
the player already in the seat: X4 leaves the player where they stood when the seat is taken from afar.

Somebody on foot on the transporter is taken along as X4 has it. A player at the pilot's seat stays: the Player's room
handler drops a change of room with an offset for them (pilot_foot_body, `room_sat=`). Players 2 to 8 are not in the
container's tree and were never taken along.

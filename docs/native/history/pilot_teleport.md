# Pilot teleport: history

What was found, and why the code is the way it is. The module: `src/native/engine/players/slots/pilot_teleport.h`
and its parts in `players/slots/pilot_teleport/`. Newest last.

## 24 Nov: a crash when player 2 got up in a docked fighter

Player 2 got up in a fighter docked inside a war transport; both clients stopped with 185 and crashed 30 s later.

## What X4 does (9.00, pinned)

- Decision. U::Player's update (vfunc674 `0x7113e0`, `0x7135b0..0x713711`), for a player on foot (control position
  none, `+0x6ab8 == [0x6d113d0]`): from its first positional ancestor (`0x481610`) up to the limit `0x75b5f0` names,
  every level's macro connections (level `+0x58` -> `+0x170..+0x178`, 0x160 bytes each) with bit 40 in their flags
  (`+0xf0`) and a shape (`+0x128`) are asked whether the player's transform relative to the level (`0x3db8a0`) lies
  inside the shape's box (`0x74cd30`). Bit 40 is the connection tag 'trigger_invalid_character_position' (`0x88a9c3`;
  the tag's ID at `0x395cf44`): a volume where no character may stand. On the first hit: the level's ship (`0x3d9160`,
  class 0x70, the level itself included) and Player::TeleportTo `0x7154b0(player, ship, 0, 1, 0, 1, now, NULL, NULL,
  0)` (the room and the offset are rbx, zero since `0x711952`). When that succeeds the screen fades (`0x713c3f`:
  `0xfa7330`, its handle kept at `[0x6cf1578]+0x1d0`).
- Target. `0x7154b0` -> `0x7143c0(player, &out, ship, 0)`: for a ship (class 0x75) whose control room (`+0x410`,
  class 0x19) is a cockpit (class 0x10), the connection of the room's macro (or the ship's) that carries both tags
  'transporter' (ID at `0x395cf34`) and 'location_cockpit' (`0x395ccf4`): the bridge's transporter. The place is
  `0x74be30` of that connection relative to the room: a fixed spot, not where the player walked. `0x7143c0`'s draw
  (`0x714508`, cand_rng_pcg `0x4512f0`) belongs to a control-position teleport (its fourth argument: here `0x7136d6`
  xor r8d, `0x7154fa` movzx ebx,r8b, `0x715b4b` r9d=bl, `0x714463` test bl,bl / je `0x714587`): on this path nothing
  is drawn.
- Event. U::TeleportEvent (vtable `0x2ba9890`, 0x70 bytes: the room's ID `+0x18`, the place `+0x20..+0x5f` as a PosRot,
  `+0x60` 'into control' 0, `+0x61` 1, `+0x62` 'no offset' 0), posted deferred to the player at now.
- Handler. Its dispatch `0x9b1f80` resolves the room (class 0x54 by `+0x11e0`) and calls the listener's vtable slot 76
  (U::Player's entry `0x2b32c08` -> `0x7052f0`) with (player, target, time, room, place, `+0x60`, `+0x61`, `+0x62`). A
  room that is none, flagged (`+0x68`) or refuses (vfunc `0x1398`) gets a TeleportFailedEvent; nobody moves. Else:
  `0x716e20(player, 0, ..)` (the stand-up: StopControl, the UI's playerGetUp, process-global contexts), ConnectTo
  `0x3d8420(player, slot filter, room, place)`, `0x99a870` (pending GetUpEvents, type 0xcf, dropped), an old suit
  killed, `0x70eee0`, the UI's ship notice (`0x705581`), the container's sound refresh (vfunc `0x1c50`, `0xbff80`),
  `0xd828f0` on the first-person controller, and U::TeleportSuccessfulEvent (0x30 bytes: old room ID `+0x18`, new
  `+0x20`, `+0x61` at `+0x28`) at once.

So the plain game puts a player who stands where no character may stand at its ship's bridge transporter, with a fade.
Where a dock can be walked no such volume holds the player: it walks off its ship and X4's room change moves it between
rooms as it walks (pilot_foot_body); no teleport, no fade. This module is about the first case only.

## Why it broke for slot k

P_k walks parked (an upward pointer, off X4's tree) and its Move runs in its scope, so X4's decision and its TeleportTo
were the same on every client (both stopped at the same tick). The handler then ran X4's stand-up and ConnectTo on
P_k: P_k went into the bridge's child list, a camera was made for it (P_k had none) and made X4's camera on every
client; the scope's exit check stopped both clients with 185 (drive_leave), and the release wrote `P_k+0x70 = NULL`
behind X4's back.

## The design: slot 76 points at our handler

The entry at `0x2b32c08` points at ptele_handler (as the room wrapper's at slot 24):
- Slot k (P_k of a seated, walking, parked, live slot; a room X4's handler takes; not into control, `+0x60` 0; with a
  place, `+0x62` 0): in slot k's scope (the delivery's, or opened here), no stand-up and no ConnectTo. The upward
  pointer to the room and walk_room, then X4's `0x55d2a0(P_k, P_k, time, room, place, 1, 1)`, which finds P_k in that
  room and sets the place (its vfunc `0x1468`, TransportedToOffsetEvent, EntityTransportationFinishedEvent): the
  transporter carry's recipe (pilot_foot_transport). P_k stands where X4 puts its own player and walks on from there
  (its room changes, doors and the bridge's transporter as in any room). MD hears what a walk into another room tells
  it (the room notice: object, room) and U::TeleportSuccessfulEvent with X4's flag, at once, in the scope. Every
  client, the same tick.
- Held: any other event for a slot's player (seated, in a suit, dead, its body in the tree, into control, without a
  place, its parent not its seat's pointer, no scope). X4's handler on P_k always breaks the seat (the stand-up and
  ConnectTo on an upward-pointer seat). Counted and named in the row; X4 asks again next frame.
- X4's own: P_1, every other entity, and a room X4's handler refuses (it posts its failure and touches nobody).
- Presentation: the fade of `0x713c3f` shows only on the client whose slot moved (pilot_death's fade hook knows the
  site by its return address `0x713c44`: slot 1's on client 1, slot k's on client k); no camera changes on any client
  (client k's eye follows P_k's room, pilot_eye). Left out for slot k, by name: the stand-up (the slot stands
  already), the GetUpEvent drop (P_k has none), AutopilotStop (`0x72bb10`, a walking slot has none running), the suit
  kill (a walking slot has no suit), the ship notice and the sound refresh (presentation), `0xd828f0` (the carry does
  without it).

Every applied move folds (tick, slot, room ID, the place's position) into the module's digest, which is the same on
every client; a PILOT_TELEPORT row (gate.pilot_teleport_frame) names every event that reaches a player of the session:
slot, tick, the room's ID, the old room's ID, the place's position, the three flags, and applied / held:<why> /
refused / x4 (slot 1's, X4's own handler).

## The fail-safe

- Detect: every pass from take to stop, for every seated slot: P_k with a camera (`+0x4e8`, not the bodies' stand-in),
  or, its body not in the tree, P_k in its parent's child table (X4 connected it): stop 222, why slot_camera /
  slot_connected (`teleport_slot=` names the slot). A failed parent check at a scope's exit asks the same at once
  (pslot_moved_note), so the stop says what happened rather than drive_leave.
- Restore at an abnormal stop (before the seats' release): this client's cameras back to its own player's when they
  are a slot player's (X4's setter `0x97df60` for `+0x3c8`, `+0x3d0` written as `0x71a560` writes it at `0x71a744`); a
  P_k that X4 holds in a child table taken off with X4's own call under the bodies' guard (held, no new camera), in its
  scope, the seat's upward pointer back for its release. Where that cannot be done P_k stays where X4 put it: `+0x70`
  is never set to NULL over a parent that lists P_k. A stop leaves a running game.

## 24 Nov: the board (a suit docked at a ship)

Player 2's suit docked at a capital ship it did not own; the way home of pilot_death sat it at the controls of the ship
it had left, a fighter stored in that capital ship: no controller, stop 161 (take_controller).

What X4 does for its own player: once its suit is docked at a ship (any ship: its own, an NPC's, a claimable one; X4's
dock request decides whether the suit may dock there at all), U::Player's update (`0x731560`: no TeleportEvent
pending, type 0x1d6) or the dock key (`0x730ff0` at `0x7313e6`) calls `0x710390(player, suit, room, ..)`: the ship
above the room (or, without a room, the ship the suit's dock belongs to; class 0x6f), the fade (`0xfa7330` at
`0x71050d` without a room; the event then due after it), `0x10b2d60` with the suit's ID, and TeleportTo
`0x7154b0(player, ship, 0, 1, 0, 1, time, room, ..)` with the place `0x7143c0` picks (the bridge's transporter of a
ship that has one). Its handler stands the player up there, kills the old suit, makes the first-person controller:
X4's player stands on foot at that spot, never at the controls, and walks or takes the transporter from there.

For slot k: `0x710390` runs for P_k in slot k's scope (the fade on client k only) and its event reaches this entry:
noted (room, ID, place, X4's flag), nothing done in the dispatch. The death module's pass (the next tick, outside every
scope) boards: the body off the suit, the suit's seat released, the suit killed as the way home kills it, slot k
seated without a take in the ship it left (its own ship and faction stay its own; pslot_seat_untaken), stood up at
once without X4's stand-up placement (pfslot_stand), then put where X4 puts its player: the upward pointer to the
room, walk_room, `0x55d2a0` with the event's place. The ship's NPC pilot keeps its seat (pilot_helm's board flag).
MD: the object and the room (deferred, from the suit to the ship and room it stands in), U::TeleportSuccessfulEvent
(the suit's room to that room, X4's flag) and ControlStopped of the suit, in X4's order. A sit-down from there is the
walking slot's (its own ship's seat: the docked seat where that ship is docked or stored, never a take of another
ship). Left out, by name: the UI's ship notice and the container's sound refresh (presentation), `0xd828f0`. No home
(the ship it left is gone): X4's entry is not run (pilot_death), the suit stays docked (counted board_no_home there).

## 24 Nov: the undock key on foot (Shift+D, UNDOCK 0xd3)

Until then a walking slot's dock keys took it out through its ship's airlock into a spacesuit (a stopgap in
pilot_death): Shift+D on foot put player 2 into a spacesuit. What X4 does for its own player: `0x71bac0` runs
`0x71b190` for 0xd3. In a ship it controls: the undock request (`0x72fe40`). On foot: from the player up to the first
container (class 0x6f) its filter takes; nothing while a conversation runs (`0x38ee230 +0x1a0` not 1); the player
faction's ships docked there (`0x3f7370` under the container, owner g_PlayerFaction `0x38f4bd0`), and the container
itself when it is such a ship (class 0x75), that X4 may take the player into (`0x715330 == 1`). None: nothing at all
(no notice). One: the UI's notice of the action (`0x1257950`: 0xd3, 8, 0x4d) and TeleportTo(player, ship, 0, 1, 0, 1,
now, NULL, NULL, 0), on foot, not into control: its event as above, the place `0x7143c0` picks there (the bridge's
transporter, or a small ship's own spot). More than one: the PlatformUndockMenu to choose.

For slot k (in its scope): the ship is its own (its seat's ship: the slot's ship and faction), docked or stored under
the container P_k stands in, or that container itself; `0x715330` for P_k; then the notice on client k only and X4's
TeleportTo for P_k, whose event this module applies as any walking slot's. Differences, by name: the container's
filter (`0x993c10`, vtable `0x31bda30`) is not asked, only its class; the other players' ships of the player faction
are no candidates (in coop X4's list would hold them too, and their menu), so there is never the menu. DOCK_ACTION
(0xaf) on foot is pilot_death's.

## 26 Dec: a story that moves the player (add_actor_to_room, leave_control_position)

A test game with a story of X4's own (0.29.4) stopped on both PCs at a scene: the story had put the player into another
ship's room. X4's scripts do that in 50 places, with `add_actor_to_room` for the player: `0xbe9550` calls `0x55b840` at
`0xbe9ab2`, a bare connect to the room with the place, no teleport event and no question whether the room takes teleports.
Where the player may sit they say `leave_control_position` first (`0x11336b0`: `0x716d80`, then the stand-up `0x716e20`).
Player 1's half is in pilot_foot.md. A story owned by slot k runs in slot k's scope, so there both meant P_k: connected by
X4 (stop 222, or 185 at the scope's end), or stood up behind the seat module's back.

Both are taken over for P_k (story.h). On foot the move is done at once: `0x55b840` itself for P_k, in its scope, with the
source connection and the guard of the room entry (`ptele_enter_room`). So the room's own events are player 1's, there is no
teleport event, and a talk that the same block of the script begins finds the player there. From a seat both are only noted:
at the head of the next step, on every client alike and whether slot k's PC is there or not, the bodies are parked, slot k
gets out of its seat as by the get-up key, and then the move. A script that begins a talk in the same block finds that player
one step too early, still in their seat. In a suit: the board, as a teleport into that room would do it (that one does
raise the teleport's event, a difference by name). A move that cannot be done yet waits 200 steps; then, and when the room
is gone, the player stays where they are and the session goes on. Status `story=installed/asked/moved/boarded/left`; the
rows PILOT_TELEPORT name each with `story:done` or why it was left.

Not covered: a late joiner whose save falls between the note and the move; a native Linux PC (no such hooks there).

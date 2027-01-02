# Foot bodies: history

What was found, and why the code is the way it is. The module: `players/on_foot/pilot_foot_body.h` (stage 1 of slots
2..N in X4's world tree). Its parts, each with its own history: `pilot_foot_transport`, `pilot_foot_doors`,
`pilot_foot_agent`, `pilot_foot_people`. Reports: reports/LOCKSTEP-ON-FOOT-20261101.txt sections 8, 9, 12, 13.
Newest last. Bare hex below are 9.00 RVAs.

## 1 Nov 2026: why a body at the seat

A slot's player P_k (`pilot_slots.h`) is X4's own U::Player built by the factory, seated through upward pointers
only: its parent +0x70 is slot k's cockpit room, but the room's child list does not hold it. So nothing that walks
the tree (the render walks, the census, the room's own walks) reaches it, and no client can draw slot k.

X4 seats its own player with 716670: 3d8420(player, &filter 2f60e70 = TemplateConnectionFilterByIsPlayerSlot, room,
0), that is U::Component::ConnectTo (3d6e50) at the room's player slot connection, then the control position and
70eee0 (its FirstPersonController). 3d8420 with no target is 3d8240(component, 0x15): off its parent, with no kill of
its own.

Stage 1 connects P_k the same way, on every client, at the same step:
- take-1: after the seats' upward pointers are set (`pslot_seat_all`), in scope k (the player singleton = P_k), the
  upward pointer cleared and 3d8420(P_k, filter, room, 0) called through `pfbody_call`. P_k's parent must then be the
  room; else it goes off again, the upward pointer comes back, and the session stops (body_connect). A seat without a
  cockpit room gets no body (counted `roomless`).
- live: every pass, each body still has the room as its parent (body_moved) and its seat still holds.
- stop+1: before the seats' release, in scope k, 3d8420(P_k, filter, NULL, 0), the upward pointer back (the state the
  seat's release expects). An abnormal stop does the same on the frame thread outside any scope.

No FirstPersonController for P_k yet, no control position change, no walking: P_k sits where X4 seats a pilot. The
live questions (report section 9, B1): is a U::Player that is not the singleton drawn; does a second Player in a
room's child list keep the census and receipts equal; and what X4 does with it (events, attention).

## A ship's death and the kill guard

The hull at zero (518210) kills the ship at once. U::Component::KillRecursive (3e5240) asks each component it reaches
whether to spare it (vtable +0x1408, at 3e525b; a Player answers 0), marks it dying (+0xd3), tells its killer
(vfunc 680), posts its KilledEvent with immediate dispatch (99a3f0, r9b 1; a Player's event handler vfunc 9, 7046e0,
with itself is X4's game over) and walks its children (+0xa8). A body in the cockpit room is one of them, long before
any pass of ours.

So the call at 3e525b is re-pointed while bodies are armed (take-1 to stop+1, from the slots' near page +0xc0).
Asked about a slot's seat ship or cockpit room, the guard takes that slot's body off the room in its scope first, as
X4 ejects its own player before the kill, then answers what X4 answers. Asked about a connected body when no scope
could open (another thread, a scope open, inside d95180), it spares it (1: KillRecursive returns at once) and the
death pass takes it off before it ends the seat (counted late). The death module also takes a body off before any
seat it ends. A dead slot, one in its suit, a walking one and a roomless seat have no body. A seat a respawn gives
gets its body 24 ticks later (PFBODY_SETTLE), while nobody is up.

X4's call there is 6 bytes (`ff 90 08 14 00 00`), ours 5 (`e8` to the near page); the entry stub moves the return one
byte further, keeps X4's argument registers, and either continues into the component's vtable +0x1408 (which returns
to X4's `test al,al`) or answers 1.

## Parked while anyone is off its seat

In a live run bodies plus slot 1's GET_UP ended both X4s with 0xC0000005 in the frame of the stand-up, right after
70e0f0's last log line; without bodies the same stand-up walked. Which X4 code faults was not found offline. The
inference: a walk of the tree that reaches P_k once the player is on foot; P_k is a factory player whose helmet
controller (Player vfunc 578, 6fb230) poses from the singleton's PlayerController or FPC (d9f190 -> 9fc550 / 9fc670),
and slot 1's controllers change during 716e20.

Until then every body leaves the tree in the pass that replays a get-up (slot 1's GET_UP; slot k's in
`pilot_foot_slots.h`), before X4's event phase stands anyone up, and comes back 24 ticks after everyone sits again.
The tree only ever holds P_k in the state the B1 test ran (both seated). Status `bodies=parked`, `parks=`.

Docked counts as seated: player 1 in its seat in a docked ship parks nobody. A parked player and its children (the
ship computer that runs the autopilot script) get no updates from X4. With the bodies parked for as long as player 1
sat docked, player 2's autopilot took its target and never flew (16 Nov).

A join save parks every body too (`pilot_join.h`): X4 loads a save with one player only
(reports/LOCKSTEP-JOIN-IN-WINDOW-20261104.txt W1b), so every body leaves the tree in that pass as for a get-up, and
comes back 24 ticks later the same way.

## What X4's connect and disconnect do to a Player (report section 13g-13i)

Why every call of 3d8420 here goes through `pfbody_call`:
- removed: 3d8420 without a target is 3d8240(P_k, 0x15). No kill there, but Player vfunc 624 (702f40) -> 553660 ->
  748790 -> U::Component's parent change 3d7010, which kills a component left with no parent (3d7253 -> 3d7830) that
  was in the tree, is alive (+0xd3) and has no hold (+0xd4 == 0, read at 3d7851): Kill(component, 13 'removed') at
  3d78b7, a deferred KillEvent, KillRecursive, the KilledEvent, Player vfunc 9 with itself: "Game Over - Player has
  died (killmethod=removed)". So every body that left its room was killed: at stop+1 (stop 163 player_killed in the
  teardown, no death), at each park (at slot 1's GET_UP), at the kill guard and at the death module's take-off.
  +0xd4 is X4's own hold count (MD's cue actors take one; 3e5680 drops one and kills the same way at 0). P_k holds one
  more for the length of the call, so X4 takes it out of the tree as it moves a held component, and nothing else
  changes: the count is back to what it was afterwards.
- camera: the first connect of a Player without a camera (+0x4e8 NULL; 703051) runs 71a560: a new camera for it,
  Universe +0x3c8 and +0x3d0 (X4's camera on this client) set to it (97df60, 71a744), camera_anchor_scene moved under
  it, and a cockpit head controller made by d895a0 for 9fc550's PlayerController: in scope k that is slot k's. Live,
  from take-1 every client's camera was P_2's. X4 drops a head controller only from the camera at +0x3d0 when a
  PlayerController dies (d84730 -> d89840). So when X4 stood slot 1 up (its PlayerController deleted), the head
  controller of slot 1's own camera stayed bound to the freed controller, and the camera loop's next refill (9fe573 ->
  979ce0 -> 9799f0 -> 97a300 -> 988bac) read it: 0xC0000005 at ea75e1 on both clients (tick 3803). P_k now holds a
  zeroed stand-in camera (0x920 bytes, the allocation size in 71a560) for the length of the call, so 702f40 skips
  71a560; +0x4e8 is NULL again afterwards.

`pfbody_call` fails loudly (stop 185) when X4 did any of it anyway: P_k dying (body_killed), the Universe's cameras or
the stand-in changed (body_camera), the hold count moved (body_hold).

## 11 Nov: a parked body keeps its place for the scripts

In a hand test slot 2 was off its seat and its story's cue ApproachObject_Success_V4 logged "Property lookup failed:
$ApproachObject.distanceto" on both clients ($ApproachObject = player.entity = P_2 in slot 2's scope); the mission
went on without the ship having moved. MD's distanceto for a component (the component evaluator 0xcedeb0, case at
0xcf2409) first asks 3d9620: the component's byte +0xd1, "in the universe". U::Component's parent change 3d7010 sets
it from the new parent's (3d9460, down the component's own children) and clears it for no parent. A body in its room
has it; the park cleared it, with the seat's upward pointer put back by a write. So for as long as anyone walked, no
slot's player had a place a script could take a distance from, the walker's own included.

Now the park marks P_k again with X4's own setter when its room is in the universe, and the seat's end (the upward
pointer gone) takes the mark off. A body that is not parked is X4's own business as before. Status `placed=marks/
unmarks`.

A slot seated where no body sits (a seat without a cockpit room) never gets the byte from a connect, and MD's distance
of the slot's player failed the same way (11 Nov, the slot in its own suit). The same mark is set from the ship; the
seat's end takes it off (`pslot_unplace`).

## 15 Nov: the mark from the tick of the seat

A seat with a cockpit room gets its body 24 ticks after the seat, and only while nobody walks; a cue that started in
between and asked whether its player exists was told no. The cadet story's approach check after the suit exit,
started by the room event the death module posts right after the seat, cancelled itself there: the wingmate's lines
never came, with the suit 3 m from the satellite. The same second after a home gave "$ApproachObject.distanceto ...
invalid context". So the mark is set from the tick of the seat too; X4's connect sets the same byte again later.

## 16 Nov: every slot's player has X4's per-frame Move, in its own scope

U::Player vfunc 674 (0x7113e0, `player_timer.h`) is what X4 runs for a player every frame: the dock it asked for (the
arrival's docking 0x731560, the permission's time-out), the autopilot's upkeep, timers. X4 reaches a player through
the world tree (Positional::Move of what it sits in). Two things made that wrong for a slot 2..N:
- it ran outside every scope, so it read X4's own player's flight bank: the whole docking part sits behind the flight
  control byte (0x712160), slot 1's;
- it ran only while P_k's body was in the tree, and every body was parked while anybody was off its seat or docked (since then
  docked counts as seated, see above: a player on foot alone parks them).

Two scripted clients: with player 1 docked, player 2's autopilot took a target and the ship never moved (its Move did
not run at all: the timer module counted one player object a tick); with player 1 parked in space, player 2's ship
reached its pad and was not docked until player 1 happened to fly.

Now a Move X4 runs for P_k runs inside slot k's scope, and after X4's own player's Move the gate runs the same routine
for every seated slot whose body is not in the tree, each in its scope, on every client alike (the frame thread,
inside X4's own movement of the frame). A scope that cannot open leaves a tree call as it was (counted plain) and
leaves a parked player out for that frame. Status `moves=scoped/parked/plain`.

## 16-17 Nov: a walking slot's controller step and its room

What X4 does: the per-object driver 748120 runs, for an object in the world tree with a movement controller (+0x200)
and attention +0x1ec >= 5, the controller's vfunc 33 with the thread's game time, then the object's Move (vfunc 674).
For a FirstPersonController vfunc 33 is d81340: it puts the walk's pose into the controller's final transform
(+0x20..+0x5f, with the parent's matrices +0x2a0..+0x2df) and, when the floor under the player (+0x380) belongs to
another walkable room than the player's parent, posts a U::ChangeRoomEvent (vtable 0x2baa7a8) to the player (d81986 ->
99a3f0). The event's execute 9aa8d0 calls the target's vfunc 24 (55d2a0 for a Player), which reparents it (3d8420 ->
ConnectTo 3d6e50). That is how X4's own player gets from a docked ship's cockpit onto the dock: by walking, with no
teleport.

A slot's player is outside the tree while anyone walks: the gate ran d7f8d0 and Move for it but never vfunc 33. Seen
live (16 Nov, two clients): outside its cockpit slot 2 kept its cockpit as parent, its transform kept a pitch of 68
degrees (its own client looked at the sky), and it could not strafe there.

(1) Before a parked walking slot's Move the gate runs vfunc 33 on its controller, in its scope, with the thread's game
time, as 748120 does. The +0x1ec test is not made: X4's own walking player is always at that level; the value seen is
in the status.

(2) The room change (17 Nov; until then the event was dropped and a slot's player walked the dock as a child of its
cockpit). X4's handler 55d2a0 with (room, no offset) does nothing for an entity in the Universe's set +0x240, nothing
when the room is the entity's nearest class 0x54 ancestor already, else 3d8420(entity, the filter of the entity's
connection tag, room, NULL) = ConnectTo keeping the place in the world (its vfunc 624 gets offset == NULL as that
flag): Component vfunc 624 (3d7010) moves it between the rooms' child lists; Positional vfunc 624 (748790) tells its
movement controller (vfunc 36, 10b940 -> vfunc 34; a FirstPersonController's is d81b00: its pose, +0x20 while it
walks, and its velocity +0x280 go from the old parent's frame into the new one's by GetTransformRelativeTo); and
Entity vfunc 624 (553660) posts the room and object notices (to the two rooms, a ChangedRoomEvent to the entity, and
more).

A parked walking slot's player is not in the tree, so the list part has nothing to do. The Player's vfunc 24 entry
points at a wrapper; for a walking, parked slot's player and a room without an offset it does the rest in the slot's
scope: the upward pointer to the new room, then X4's own d81b00 on its controller with the two rooms (the walk goes on
at the same place in the world), and the slot remembers the room (walk_room; NULL again when the room is its seat's).
The scope's exit check, the walking check, the presented eye and the presentation scope take the slot's room from
there (`pslot_at`). A sit-down puts the pointer back to the seat's room first (the walk back to the seat is not
replayed); the seat's end clears it with the pointer; a room that X4 kills while a slot stands in it sends the pointer
home in the kill guard.

What the scripts hear: of 553660's notices, the two on the entity itself, U::ChangedObjectEvent (when the object above
the room changes: ship to station and back) and U::ChangedRoomEvent, old and new ID, posted deferred on P_k by the
death module's poster (MD's event_object_changed_object / event_object_changed_room on player.entity: 12 and 35 uses
in the stock base scripts; the same two a slot's suit exit posts). The sit-down from another room posts them too
(station to ship).

Stopgaps, named as such:
- 553660's notices to the rooms, the zone and the other ancestors are not posted (no stock base script listens to them
  for a player);
- a room change with an offset that X4 itself posts for a slot's player is still dropped (a slot's travel by the
  transporter is made by `pilot_foot_transport.h`, which never posts one), and so is one for a slot that is not
  walking or whose body is in the tree (counted held);
- the Universe's set +0x240 is not asked.

Without the wrapper (pin mismatch) step (1) is not run either: X4's handler would connect a slot's player into a room
with no guard. Status `drive=installed/steps/skipped room=held/passed/moved/home/notices attn=<+0x1ec of the last
driven player>`.

## 17 Nov: a parked player's attention

Off the tree X4 leaves a component at the lowest attention. The player's own Move still runs, but what hangs on it
runs as for something nobody is near: with player 1 on foot, player 2's autopilot to its assigned dock was started
and the ship never moved (a scripted transport test: player 1 up, player 2 2545 m from its dock for the next 10,000
ticks; with player 1 in its seat the same approach docks). So right after a park X4's own attention routine
(0x3d5660(component, 1), SetAttention, the one ConnectTo ends with) runs on P_k in its scope, with its upward pointer
back in place: its level is then what its seat's room gives it. Its entry is called as it stands (the attention module
hooks it when armed). Status `park_attn=<in the tree>/<parked>/<after the routine>/<runs>`.

## 6 Dec: a slot at a post aboard another ship has no body seat

A slot at a post aboard another ship (`pilot_foot_slots.h` pfslot_sit_post_aboard) stays in the room of the ship it
walked to, not under its seat's room, so it stays parked there as while it walked (its Move still runs) until it gets
up. Until 6 Dec its body was put back after 24 ticks and the parent check stopped the session (185 body_parent: a
hand test, player 2 at the gunner's post of the ship it had claimed).

## 24 Dec: with sector loading on, the parked players' Moves no longer hang on player 1's

While anybody walks, every body of slots 2..N is off the tree, and their Moves ran behind X4's own player's Move. With
dynamic sector loading X4 reaches that one only on the PCs whose world player 1 is in. Measured in three kept games of
two players in different sectors: in 13,920 steps with the bodies parked player 2's Move ran 13,919 times on player 1's
PC and 2,254 times on its own; in 7,860 steps 7,859 and 538 times. What hangs on the Move (the dock it asked for, the
autopilot's upkeep, its timers, the hazard warning, the end of SETA) stood still there, and ran on the PC that has only a
rough picture of its ship.

With sector loading on the Moves now run at the slots' updates (`pslot_update_slots`, once a step on every PC), and only
for a slot whose view point this PC has: the same PCs that reach a body in the tree. The place in the step is later than
player 1's Move: after the swap of the path pass, before the slots' controllers. With sector loading off nothing changes.
Status `moves=<scoped>/<parked>/<plain>`: with the bodies parked `parked` rises by one a step on a player's own PC.

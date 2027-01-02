# Foot (slot 1 on foot): history

What was found, and why the code is the way it is. The module: `players/on_foot/pilot_foot.h`. Report:
reports/LOCKSTEP-ON-FOOT-20261101.txt (sections 10c, 14). Newest last. Bare hex below are 9.00 RVAs.

## 1 Nov 2026: what X4 does (pinned 9.00)

- input: 9ed1f0 registers U::FirstPersonController's handlers in the input object's multimaps (+0x63e0): states
  FP_MOVE_FORWARD 0x1a .. FP_JUMP 0x24 and FP_RUN_FORWARD 0x57 -> d7d3b0; ranges FP_YAW 0xd, FP_PITCH 0xe, FP_WALK 0xf,
  FP_STRAFE 0x10 and MOUSELOOK_YAW/PITCH 7/8 -> d7d5c0; action FP_RUN 0xdc -> d7d690. Each writes one process global
  of the walking bank 0x38f4e40..0x38f4e93 (first a lock byte of MD's input locks 0x38f4db7/dc8/dcb/dcc), as the
  PlayerController's handlers write the flight bank. Ranges 7/8 have a second handler, the camera's 122d970.
- context: 9ed1f0 also pushes d7d6c0 into the input object's context callback vector (+0x10, next to the SPACE
  callback d88710). For INPUT_CONTEXT_FIRST_PERSON (0xd) it resets the bank (0x38f4e70 = -1.0, 0x38f4e7d = active,
  the rest zero), flags the singleton player (+0x6a0d) with its event (70ecf0 on, 70ed50 off) and copies 0x38f4e7d to
  the input object's +0x9063 (this client's own).
- update: U::UniverseFrameUpdate 9fe5f7: 9fc670 finds the singleton player's movement controller of class 0x16
  (U::FirstPersonController at +0x200) and d7f8d0 runs it on the bank, once per frame on the frame thread, as d95180
  runs the PlayerController at 9fe2d7 (which 9fe2b4 skips while the player has none).
- get up: the GetUp export 1aba30 (the docked menu's button) and 71bac0's GET_UP case (71bd80) do the same: 716d80
  (can stand up), no GetUpEvent pending (99a210, 0xcf), then a U::GetUpEvent posted to the player at the thread's game
  time + 0.01 s (99a3f0). The key also wants the conversation manager idle (+0x1a0 == 1).
- interact: FP_INTERACTION_MENU_MOUSECLICK 0x78 -> 71c640 -> 8c2830: what the camera pick (the player's
  +0x6c08..+0x6cd0, this client's camera) points at is used (a seat, a console, a person). FP_INTERACTION_MENU 0x17 ->
  af3e70: the UI's interact menu (its world changes are guarded or replayed Lua/FFI calls).

## What the module does (slot 1, the stock record)

- walk ids: the FP states, ranges and FP_RUN above, and GET_UP 0x115, are slot 1's replay ids: recorded on its client
  and run through the stock handlers on every client at the apply tick. The handlers they may reach are d7d3b0,
  d7d5c0, d7d690 (and 71bac0). Slots 2..N: refused unless native_gate_pilot_foot_slots.
- mouselook: ranges 7/8 while this client's FIRST_PERSON context is on or slot 1 walks (the replayed state). Locally
  every handler but d7d5c0 runs (the camera); slot 1's client records the value and the replay runs d7d5c0 only.
- interact: 0x78 is refused for every slot (the pick is this client's), unless native_gate_ui_compslot is armed. Then
  the click is this client's own (local, as 0x17 is): 8c2830 only talks to the UI, and the action the menu ends in
  (PerformCompSlotPlayerAction) is captured or refused by `ui_compslot.h`.
- context: the vector entry d7d6c0 is swapped for `pfoot_context`. This client's own edge runs the input side only
  (+0x9063) and slot 1's client records it (SPACE kind, id 0xd); the replay runs d7d6c0 itself and puts this client's
  +0x9063 back.
- Get Up: the docked menu's GetUp() is claimed in the UI guard (entry GetUp, group flight). On slot 1's client it
  becomes the GET_UP key in the record and answers true; slots 2..N: the guard refuses (info line).
- pass: after a replayed GET_UP slot 1's player may have no PlayerController. Walking (9fc550 answers none) is a valid
  pass state, with flight control 0 once the replayed SPACE edge says so (a grace of 24 ticks covers the edge's
  delay). A PlayerController again on slot 1's ship is adopted (sat down). Slots 2..N then update the frame after
  (`pilot_slots.h`, as with a dead slot 1). A GET_UP X4 did not take (still seated) is over after 90 ticks.
- receipt: `|W<state>.<on>:<bank>` joins PSTOCK_1: the walking bank and the player's +0x6a0d are hashed while slot 1
  walks, so a walk that took on one client only differs at once.

Not in this module: slots 2..N on foot, interactions through the pick, transporter and teleport, MD's player.entity
for slots 2..N (each has its own module now).

## The swap of the context vector entries

X4 pushes d7d6c0 into the vector once at GameClient::Init (9ed1f0) and once more for every FirstPersonController it
constructs (d7c530: at a world load, a seat, a teleport); the destructor d7cc30 removes none. A client with a loaded
world therefore holds two or more entries, and a different number than another client. A live run refused the install
under the first rule "exactly one entry" at take+1 (stop 185 at tick 37, before the window). Every entry is swapped
now, a later one at the next pass (an FPC built during the session). `pfoot_context` acts once per edge (X4 calls each
entry); the replay calls X4's callback once on every client.

## The run's double-tap clock (W9; report section 14)

FP_MOVE_FORWARD pressed (d7d3b0's case 0x1a, d7d48f): e9f90 reads TimerBase's real time (0x6b60e40, under the time
lock 0x6b60e10), the bank keeps it in 0x38f4e70 and sets the run flag 0x38f4e79 when the press before is less than
0.4 s (0x2cbe7c0) older. Real time is the process's own: under the gate it advances by the session's fixed dt, but its
value is the boot's real time at tick 0 plus that (5.679 s on one client, 5.508 s on the other). So slot 1's first
replayed forward press parted 0x38f4e70 and with it `|W2.1` at its apply tick, and two presses close to 0.4 s apart
could set the run flag on one client only.

Every replayed call of the walking state handler now runs with the time lock held and the real time set to the
session's clock (the replay thread's game time, the clock the replay's other events read): the same on every client,
advancing as real time does under the gate. The real time is put back before the lock is left. X4 reads it only under
that lock (every reference of 0x6b60e40 in the image sits between EnterCriticalSection and LeaveCriticalSection of
0x6b60e10, FrameTick's writes included), so no other thread sees the session clock. A CRITICAL_SECTION is recursive:
e9f90 enters it again on this thread. Slots 2..N (their banks swapped in their scopes) take the same path.

## Diagnostic rows (report section 10c)

The `|W2.1` bank hash agreed while slot 1 stood and parted from the first walking input, then each client kept its own
bank at rest. Written with the PILOT_INPUTS row while slot 1 is off its seat or its context is on:
- foot_bank: the walking bank as the receipt hashes it (0x38f4e7c and the counter 0x38f4e80 zeroed), 0x54 bytes;
- foot_fpc: the canonical player's FirstPersonController blocks d7f8d0 integrates: +0x20..+0x60 (head), +0x80..+0xe0
  (first-update flag, last update time +0x88, the look and move fields +0x90..+0xdc), +0x100..+0x1a0 (its transforms),
  +0x2e0; '-' when the controller is another class;
- foot_parent: the player's parent's portable key and class (the room it stands in);
- foot_locals: every client-local value d7f8d0 and its callees read: ext (9fc0e0: Universe +0x3d0 +0x868; d7f8d0 then
  skips the head and look step), cut (the cutscene manager's camera +0xb0: d7f8d0 skips the update), dev (d7f0c0's
  device branch: input +0x9053, input +0x64a0 set, *0x6cf1578, [*0x6cf1568+8]+0x197), sens (d7ed80: input +0x6380
  sensitivities of FP_YAW 0xd and FP_PITCH 0xe, '-' when unset), view (0x38f4ee0, the MoveWorker's view-cache read
  bank, object +0xe0 + view*0x80: a double-buffer parity per process by design, not the slot a client presents; no
  instruction of the FPC's code d7c000..d83000, d7f8d0 and the handlers included, references it).

Two clients must print the same bank and FPC blocks; a local value that differs names an input of the walk. Per client
by design in the FPC blocks: +0x83..+0x87 (padding after the two flags) and the pointer at +0xa8 (set on client 1
only; no read of it found in d7f8d0 or its local callees). The only difference found in the bank was 0x38f4e70, the
double-tap clock.

## 11-14 Nov: K1, this client's input contexts follow its own slot

The input contexts are one set per process. The PlayerController requests SPACE, SHIP and FLIGHT (8, 0xf, 0x10,
requester 6) through d9cc30/d8d9d0 and withdraws them (1252850) when "the player has a controller" is false; the
FirstPersonController requests FIRST_PERSON and FIRST_PERSON_INTERACTION (0xd, 0xe, requester 5) through d81d20 and
withdraws them through d81ce0. X4 asks both about the canonical player, slot 1: when slot 1 gets up (716e20 -> 70e0f0
-> d9cc30(0), d81d20(1)) or dies, every client loses its flight contexts and gains the walking ones, and d9ccc0 (a
menu closed) withdraws them again on every client while slot 1 walks. On client k that took slot k's flight: the SPACE
edge went into slot k's record (its flight control off on every client) and client k's keys became walking ids.

Now, on a client whose own slot is 2..N: pstk_space refreshes with "this client's slot holds its controls"; a SPACE
off edge while it does (enabled, no menu share) is the canonical player's, so it is not recorded, nor the on edge that
answers it; every live pass puts both sets back to what this client's own slot wants (d9cc30 and d81d20 with its
answers: X4's own request and withdraw). Client 1 is X4's own: unchanged.

Other players' stand-ups and sit-downs (12 Nov, the input records of five runs): the same two X4 functions run on
every client for every slot, the stand-up 70e0f0 (d9cc30(0): the flight contexts withdrawn, then the controls' enabled
byte 0x2f4b7e0 cleared at 70e48b) and the sit-down 70dc50 (the byte set at 70dff4, d9cc30(1)), for slot 1 outside any
scope and for slot k inside scope k; the contexts and the byte are the process's. So:
- slot 2 stood up: client 1's SPACE context went off and client 1 recorded it as slot 1's (every run: `s1 08c000` three
  ticks after slot 2's GET_UP): player 1's flight control was off on every client for as long as player 2 walked, and
  came back with player 2's sit-down, also while player 1 itself walked;
- slot 1 stood up: client 2's byte was cleared; this module's own refresh (d9cc30(1) with the byte clear takes the
  withdrawing branch) then took client 2's flight contexts, the off edge passed as "a lock" and was recorded as slot
  2's: player 2 had no ship keys at all (no SPACE, SHIP, FLIGHT context, no GET_UP) until it stood up another way.

Now, on every client that has a slot once slots can walk: an edge inside another slot's scope is that slot's and is
not recorded. On a client of slot 2..N an off edge outside any scope while it holds its controls and slot 1 is off its
seat is slot 1's stand-up; an on edge outside any scope while it does not hold them is slot 1's sit-down. X4 tells of
a context change at its next input poll, so the edge of another slot's stand-up arrives outside every scope (12 Nov:
client 1 recorded `08c001` at slot 2's sit-down with the scope rule alone); what tells them apart is who holds controls
now. The edge that answers an unrecorded one is not recorded either. The pass puts the byte back for this client's own
slot (set while it holds its controls and an off edge is open or slot 1 walks; cleared when an on edge is open and it
does not hold them), then the contexts; an open edge that this client's slot meanwhile made true (it stood up, it sat
down) is recorded then. Whatever clears the enabled byte outside a scope is X4 acting for its own player (the stand-up,
also the eject of a transport or an airlock: slot 1 into its suit, client 2 recorded `08c000` because slot 1 no longer
counted as walking), so the byte is asked of client 1 only. Status `k1=ignored/fixed`, `k1_en=<bytes put back>`.

X4's "contexts requested" byte (0x2f4b829) against an open edge: another slot's stand-up or seat ran with its own byte
(the scope's) and moved this process's contexts, so this client's byte still says what was before and X4's refresh
would do nothing. With the byte turned, the refresh asks for the contexts (or withdraws them) through X4's own calls.
Status `k1_en=<bytes put back>/<bytes turned>/<the open edge>`.

The walking set and X4's count 0x38f4e80: d81d20 requests FIRST_PERSON only while that count is zero, and the count
holds one for a seated player (70dc50 adds it when the player sits, 70e0f0 takes it back), next to the conversation's
and the menus'. On a client of slot k that one is the canonical player's seat: with it the request never came while
slot 1 sat, and a person on client k who stood up could not walk (11 Nov: slot 2 up for 850 ticks, no walking id in any
of its records). So while this client's own slot walks and the canonical player sits, the refresh sees the count
without that one; everything else in it (a menu, a conversation on this client) still withdraws the set.

A hold left over and another player's talk (29 Dec): a hold that stays in the count behind a menu (seen behind a teleport
from the map) is found after eight passes and the keys are asked for once (`K1_FP_STALE`); X4 keeps them from then on,
because nothing asks again. While another player talks to somebody the refresh does run on every pass, to take the
talk's own hold off, and saw the left-over again: player 1 on foot had his walking keys in one pass of nine and could
neither walk nor turn until the talk was over. MEASURED (r6-foot5-0296s6, 5,650 to 6,337: 78 rounds, `k1_fp=0/2`, the turn
of 0.35 without effect in 300 steps). Now the holds found stay known until the count goes below them; one hold more (a
menu, the own talk) still takes the keys. `k1_kept=` counts the passes of a talk in which that held them.

Only the pilot's seat is in that count (1 Jan 2027). Players of 0.29.8 told that player 2, out of the seat, had no cursor
on the open map in the inside view (F1) and had it in the outside view (F2), also behind a restart. Their own logs: in
173 of 174 rows with the walking keys on under the open map, a hold had just been taken off for player 1's seat while the
count held one alone, the map's. X4 adds that hold for the pilot's seat only (`0x716670` calls `0x70dc50` when the
position is the pilot's); for a gunner's post, a passenger chair or the captain's quarters it adds none, and we took one
off for any seat. X4 hides the cursor in the inside view while the walking mark (input `+0x9063`) is on. Who then keeps the
outside view to see the cursor cannot walk or look: X4's walking update (`0xd7f8d0`) stands still in it.
Now the hold comes off only for the pilot's seat, and not once the count was at nothing while they sat there. A hold that is
left over beside another seat with no menu open (our save at a post says 'controls on', and the load adds one) is taken for
the seat's. `k1_chair=` counts the passes on foot beside a seat that the count does not hold.

An open menu and another player's talk from a seat (1 Jan): the pass took one hold off for every talk of another player.
READING: X4's setup of a talk (0x117ae90) adds one to the count for a talk on foot only (kinds 2 and 3); a talk from a
ship's seat (1) or beside another view (4) adds none. The hold taken off was then the player's own open menu or map, and
its walking keys and mouse look stayed on under it until the talk was over, on every client. Seen as a player's report
(a talk a script began with the other player in their seat, this one on foot); no game has shown it yet. Now a talk
without a hold is not counted. `unheld=` in the row CONVERSATION_OWNER counts the passes on foot in which that decided.

The eject's hold on the controls: X4's eject (70efd0, at 710249) sets Player +0x6a0e and adds one to the controls'
deactivation count 0x2f4b7e4 (the count the menus use) until its transition is over (about two seconds); d9cc30 then
withdraws SPACE, SHIP and FLIGHT. The player is the canonical one on every client: when slot 1 left through the
transporter (12 and 13 Nov) client 2 recorded `08c000` three ticks later and `08c001` 64 ticks after that, with slot 2
at its controls the whole time: its ship without flight control on every client for two seconds, its own keys dead.
On a client of slot 2..N that one deactivation is not its own: the edge rule and the refresh count without it. Read
outside every scope only (inside one the singleton is the scope's player). Status `k1_lock=`.

The UI's half (14 Nov): d7d6c0 tells this process's UI when X4's own player starts and stops walking: 70ecf0 (on:
COMM_ACTION and INFO_ACTION withdrawn, UI controller vfunc +0x178 = b3ccd0: its first-person flag +0x6f, the soft
target manager activated) and 70ed50 (off: the two contexts back, vfunc +0x180 = b3cd30). On a client of slot k that
ran for slot 1's walk only, never for its own slot's: the soft target manager stayed off while client k's player
walked, so the target system chose nothing under the crosshair and the pilot's seat got no "Take Command of Ship".
Every live pass the controller's flag is compared with this client's own slot and X4's own function for the missing
edge runs (client local, UI and input contexts only). The flag is not only the walk's: X4 calls the same two functions
for flight control (70eb10, Player +0x6a0c, ends in 70ecf0; 70ec00 in 70ed50), each unless the other mode (+0x6a0d)
holds it. The manager is on while its player walks or flies, and off in between (a menu). The first form asked for the
walk alone, so a client of slot 2..N had it off for as long as its player flew: the message manager's click (b3fa30 ->
aeab50 -> aeb150) answered "not active" and nothing in space could be selected or opened with the mouse, its own empty
ship from the suit included (playtest reports of 12 to 14 Nov). Wanted now: this client's own slot walks, or this
client's SPACE context is on. Client 1 as well: a slot 2..N's walk and flight edges run the two functions too, in that
slot's scope and on this process's one UI (14 Nov: player 2 left for its suit while player 1 walked to its transporter
keypad; client 1's flag read 0 from then on, the keypad showed no "Use Transporter Room" and the radar stood in the
walking view).

The get-up key (12 Nov): X4 keeps one more context for its own player's seat, 0x47 (requester 6), asked for by 730f30
when the player takes a control position (716670, at 716753) and withdrawn when it stands up (716e20, at 7173c0); the
GET_UP action is bound in it. On a client of slot k it followed slot 1's seat: with slot 1 on foot client k's Ctrl+D
did nothing. Every pass on a client of slot 2..N the request is there exactly while this client's own slot has a seat
(sitting, walking in its ship, or in its suit, whose GET_UP is the way home), through X4's own two calls. The set is
read first (input +0x4c50: +8 root, +0x28 count; node links +0, +8, +0x10, context and requester at +0x1c): X4 logs a
second request, and a blind withdrawal every pass would be noise. Status `k1_gu=<asked>/<withdrawn>/<unreadable>`.

The UI's message manager (12 Nov): the manager (UI controller +0x20) keeps "the player" at +0x60; its sources (the
target elements around a walking player, the messages a ship registers for its seat and consoles) work from it. X4
sets it through aea500(manager, player) from the UI controller's handlers with the singleton, and some of those run
inside another slot's scope (its seat's take at the start: the singleton is P_k there). Seen: client 1 with both
players seated from the start had manager player = P_2 and slot 1's own ship without any registered message, so
player 1 on foot got no "Take Command of Ship" and no terminal. Every pass, outside any scope, a manager whose player
is not X4's own singleton gets it back through aea500 itself. Client local, UI only. Status `k1_mgr=<put back>/
<faults>`.

The dock key and the UNDOCK key's context (13 Nov): DOCK_ACTION (0xaf, context SPACE) and UNDOCK (0xd3, its own
context UNDOCK_ACTION 0x46, which shuts SPACE's assignment of the same key out while it is requested) are both Shift+D
in the stock map. X4 keeps the context through 730df0(player, withdraw): requested when the player has no ship, a
docked ship, or the controls' enabled byte is clear; withdrawn for an undocked ship with the controls enabled. It
calls it from its sit-down, its stand-up and three more places, always for the player it is handling: in a session
that is the canonical one or whichever slot's scope the call ran in. Two clients, both flying undocked, one in its
suit: both held the request, so Shift+D gave UNDOCK on every client, whose handler 71b190 does nothing for an undocked
ship: nobody could ask for docking by key. Every pass, outside any scope, X4's own routine is asked again with this
client's own player. The routine keeps its own byte for "requested" (0x38f0719) and does nothing against a request it
does not know of; on both clients the request set held (0x46, requester 6) while that byte said no (where the two part
was not found), so the first form changed nothing. Such a request is now withdrawn first through X4's own withdrawal
(1252850), then the routine decides. Status `k1_ud=<calls that changed the request>/<faults>/<stale withdrawn>`.

## 11 Nov: K3, mouse look without this process's device state

The look step d7f0c0 of the walking update d7f8d0 adds the bank's mouse look (0x38f4e48 yaw, 0x38f4e54 pitch; d7f8d0
consumes them) to the FirstPersonController's pose only when, besides simulation state (the bank's FIRST_PERSON flag,
a player without a control position, the FPC's +0x2e0), four values of this process allow it (d7f2ed..d7f33e): the
input object's +0x9053, its device at +0x64a0 answering vfunc +0x50, the byte at *0x6cf1578, and no
[*0x6cf1568+8]+0x197. The bank is replayed and equal on every client; the device state is not. Live, with a real
mouse over client 2's window while slot 2 walked: the bank half equal, the pose half apart from the first mouse look
to the sit-down, 310 mismatching ticks.

With the module live the four device tests are jumped over (d7f2ed: `jmp d7f340`, two bytes), so a replayed mouse look
turns the walker on every client alike. What they decided moves to the capture: the walker's own client records a
mouse look value only while its own four values allow it, so on that client nothing changes. The site's 8-byte word
holds a RIP-relative displacement that differs per build; it is mapped to the running build. Status
`look=patched/held`.

## 12-14 Nov: a negative zero in the look values

With a menu open on slot 1's own client its mouse still passes the walking look for a frame scaled to nothing: -0.0
where every other client has 0.0. Added to the pose it is the same number, but the receipt's hash parted for that one
tick (single-tick digest mismatches, pilot part, `|W2.0`, whenever the mouse moved over slot 1's transporter menu; the
byte 0x38f4e57 = 0x80 on client 1 only). The hash now counts a negative zero as zero.

## 16 Nov: docked (PFOOT_DOCKED)

X4 gives a docking ship its docking controller in place of whatever moved it (0x540530: a U::DockMovementController
built and handed to the ship's set-movement-controller with "delete the old one"), so a player's PlayerController goes
at that moment, on every client, in the simulation (seen with execute breakpoints: the controller's destructor 0xd84730
under 0x745fd9, the tick the ship reported docked; until then every session stopped there with
stock_controller_changed). From there the pass is the walking pass (no PlayerController, flight control the replayed
SPACE state) with the player in its seat; a get-up goes on to leaving and walking, and a PlayerController on slot 1's
ship again (the undocking's end) is adopted as after a sit-down. Like leaving and walking it counts as off the controls
for everyone who asks `pfoot_walking()`. The ship keeps X4's undocking controller after the undocking is over, until
someone gives it another: X4's undock routine (5423c0) gives a PlayerController only to the ship of X4's own player
(5426a6).

## 26 Dec: put out of the seat (the ship they sit in is sold)

A test had the host sell the ship they sat in by X4's own menu, for the first time: both games stopped with 155
stock_controller_changed in the step of the sale. X4's sale changes the ship's owner, and the owner change (0x44cb00)
stands X4's own player up (0x716e20, the routine behind the get-up key too) and takes their PlayerController; any other
pilot gets the new owner instead. So a seated pass that finds no PlayerController, X4's player off the pilot's position
and still inside the pass's ship is a stand-up X4 made itself: walking from there, as after a GET_UP. All three are
simulation state, the same on every client. In the seat without a controller, or outside that ship, stops as before.
Status `put_outs=`. X4's own order for a sold ship (order.build.recycle) waits for a player aboard and then puts them
off by a forced teleport.

A slot 2..N's ship has a stand-in pilot, which X4 does not take for its player: that player stays at the controls of the
sold ship until they get up. Not changed here.

## 26 Dec: put into another room by a story (add_actor_to_room)

Two seconds into its second chapter the Oberth story puts the player into the research ship's control room. A test mod
brought that chapter on while player 1 flew: both games stopped with 155 stock_controller_changed in that step. In the
ordinary course the player stands aboard by then; no player's report has this stop. X4's action (Execute `0xbe9550`)
moves a player by a bare connect (`0x55b840` -> ConnectTo `0x3d6e50`). Nobody stands them up: the control position
(`+0x6ab8`) is set to none by the stand-up `0x716e20` alone, whose four callers are the owner change, the teleport, the
get-up key and the script word leave_control_position. X4's own scripts say that word first where the player may sit.
So the player stands in the other ship's room and still counts as its pilot, while X4's controller lookup (`0x9fc550`,
up from where the player is) finds none.

A seated pass without a PlayerController, X4's player in a room, but in no part of the pass's ship, is that move: the
state is docked (in a seat without a controller: the get-up key stays, as X4 leaves it) until X4's position changes,
or walking when the script stood them up first. While the position is the stale one the other ship's seat is not
adopted, docked or not (`pfoot_script_seat`). In the seat of the pass's own ship without a controller stops as before.
Simulation state, the same on every client. Status `moved_outs=`. The ship left behind keeps its PlayerController,
which X4 does not update while its player is elsewhere.

## 5 Dec: at a secondary post (PFOOT_POST)

Slot 1 sits at a secondary control post of its ship (gunner, engineering, navigation, comms, defence and the other
consoles: Player +0x6ab8 neither the pilot position 0x395cdb0 nor none 0x6d113d0). X4 gives such a player no
PlayerController (the ship is its pilot's) and opens the docked menu itself (menu_docked.lua, helper.lua: a control
post other than "pilotcontrol" is a secondary post), whose share holds the controls. Seen with a save made at a
yacht's gunner post: X4's player had no PlayerController, its parents the cockpit and the ship. As docked: the pass is
the walking pass with the player at its post; the docked menu's Get Up goes on to leaving and walking; a
PlayerController on slot 1's ship again (the pilot seat taken) is adopted as after a sit-down; a walking player that
X4 seats at a post (the console's control position action) is at a post again. A session or a resume from a save made
at a post starts in this state (at take+1).

Several players on one ship (5 Dec): X4's player at a secondary post of another player's ship (the ship a slot 2..N
flies), where X4's console action seats it (`ui_compslot.h`, "post aboard"), is at a post as on slot 1's own ship; slot
1's own ship stays its ship. Any other ship's post: it walks, as before.

## 7 Dec: sessions from saves made docked or on foot

A save made with player 1 in its seat in its corvette at a wharf continued with stop 155 stock_slot_not_occupied at
take+1: a docked ship has X4's docking controller and no PlayerController. The session now starts docked, as a running
one is once its ship has docked; the undocking's PlayerController is adopted as then. Status `docked_starts=`.

A save resumes every player where it was, standing included; until 7 Dec no session started from a save made on foot.
X4 loads its own player walking in the room it stood in, with its FirstPersonController and no PlayerController, the
same on every client. The session starts walking, as a running one is after a get-up, with the native install on slot
1's ship (no controller, as at a post). A sit-down later is adopted as always. Status `walking_starts=`.

## 7 Dec: player 1 left without flight control after an undock

After a refit at a wharf and an undock, player 1 sat in its seat with no flight control for good: every pass a control
hold, and every save after it with `<flightcontrols enabled="0"/>`, so a continue started frozen too. While slot 1 sat
docked (no PlayerController) an on edge came that was not its own, and the K1 rule cleared the enabled byte; X4 sets it
again only at a sit-down, so the undocking's PlayerController never asked for the flight contexts (d9cc30 asks only
with the byte set). Now slot 1 seated in its docked ship or at a post keeps the byte, and slot 1 seated with X4's own
PlayerController has it set: X4 itself never leaves it clear while its player holds that controller. The refresh then
asks for the contexts and the SPACE edge is slot 1's, recorded.

Only while this client's window is the active one: in a hand test the repair's SPACE edge came at tick 46 with the
person in another window. X4 sets up its cursor capture at a context change only for an active window (0x1252320
un-clips and returns otherwise), and nothing set it up again when the window came back: keys worked, the mouse did
nothing until X4's own stand-up and sit-down changed the contexts again. The edge now comes when the person is in the
window, as a sit-down's does.

## A guest's seat at the start (25 Dec)

A game saved while player 1 sat in a second seat of a ship another player flies stopped at the take of its next start, for
everybody (`stock_slot_not_occupied`): the start asked for a post of slot 1's own ship alone, while playing has counted a
post of any player's ship since 5 Dec (see there). The start now asks the same question (`pfoot_at_post`), a post of a ship that no
player flies starts walking, and nobody starts at a pilot's seat this way. A late joiner takes slot 1's state from the same
three functions, so it is no longer refused there either. The launcher's half (whose ship it is) is a commit of its own.

## A save where a script put the player (26 Dec)

A story moves its player into another ship's room without a stand-up, so X4's position still says pilot; X4 writes that word
into the player's line of the save (0x6fe650) and reads it back (0x6fba43). Read from X4's code, not yet played: a save or a
Resync made there would have named player 1 as seated, the launcher would have made the ship around them theirs (issue 47),
and the gate refused the start for everybody (`stock_slot_not_occupied`). Now the save's row says they are on foot
(`pfoot_stands`, what `gate.pilot_foot_walking(1)` answers), and the start takes the state the move left: `docked`, no
controller, that ship's seat nobody's to adopt, until the player gets up (`stage=moved`, counted in `moved_outs=`). The same for
a late joiner. Not covered: the ship around them is the players' own already.

## A ship shot down around player 1 on foot (27 Dec)

Game 315e78 stopped for everybody (185, `foot_controller`): player 1 stood aboard player 2's ship, their own parked and
whole, and player 2's ship was shot down. X4 put its player into a spacesuit in that step, as it does for a pilot, and the
next pass met a controller on a vehicle nobody had asked for. Aboard their own ship the same shot is a death of slot 1's
ship and has its own way; the walking pass knew other vehicles only behind an airlock or a control action. A living
spacesuit X4's player controls is now slot 1's vehicle whatever they flew before (`pveh_thrown`, event `thrown:1` in
front of `suit1:1`). Their own ship stays theirs, as after an airlock. Any other vehicle without an action before it still
stops the game.

## A chair that is no post (29 Dec)

Player 1 sat down in the captain's quarters of a parked ship and could not get up; a fast travel was refused with "not
shared between the players yet", and only a Resync freed them (0.29.5.6). Any other ship's post has counted as walking
since 5 Dec: so K1 took the get-up key's context back, the docked menu's Get Up was refused, and the fast travel asks X4
whether its player sits. Player 1 now sits there for these questions (`pfoot_in_chair`: the state says walking, X4's
player holds a control position): the key and the menu's Get Up are theirs, their walking keys stay off, the map's
Teleport gets up first, and a fast travel out of a seat says so. The state itself stays walking, so receipts, saves,
resumes and the rule of a dead ship are as before. Counted in `chair_leaves=`.
